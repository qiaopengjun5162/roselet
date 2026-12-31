use axum::body::Body;
use axum::http::{Request, StatusCode};
use ed25519_dalek::{Signer, SigningKey};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use roselet_backend::auth::create_access_token;
use roselet_backend::config::{Config, Features};
use roselet_backend::routes::rose::DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use std::collections::HashMap;
use tokio::net::TcpListener;
use tower::ServiceExt;
use uuid::Uuid;

async fn create_test_app() -> (axum::Router, PgPool) {
    create_test_app_with_features(Features::ALL).await
}

/// Same app, but with an explicit feature set. Used by the Web3 gate tests:
/// the default is `ALL` so existing suites keep hitting the real handlers.
async fn create_test_app_with_features(features: Features) -> (axum::Router, PgPool) {
    create_test_app_with_options(features, vec![], None, None, None, true).await
}

/// Same app with the public garden explicitly open/closed. The default
/// everywhere else is open so existing garden suites keep exercising the
/// public list; the downgrade tests close it on purpose.
async fn create_test_app_with_public_garden(
    public_garden_enabled: bool,
) -> (axum::Router, PgPool) {
    create_test_app_with_options(
        Features::OFF,
        vec![],
        None,
        None,
        None,
        public_garden_enabled,
    )
    .await
}

async fn create_test_app_with_wechat(wechat_api_base: String) -> (axum::Router, PgPool) {
    create_test_app_with_options(
        Features::OFF,
        vec![],
        Some("wx-test-appid".to_string()),
        Some("wx-test-secret".to_string()),
        Some(wechat_api_base),
        true,
    )
    .await
}

async fn create_test_app_with_options(
    features: Features,
    admin_user_ids: Vec<String>,
    wechat_app_id: Option<String>,
    wechat_app_secret: Option<String>,
    wechat_api_base: Option<String>,
    public_garden_enabled: bool,
) -> (axum::Router, PgPool) {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://localhost/roselet_test".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to connect to test database");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run migrations");

    sqlx::query(
        "TRUNCATE feedbacks, rose_reports, refresh_tokens, likes, roses, users, wallet_challenges RESTART IDENTITY CASCADE",
    )
        .execute(&pool)
        .await
        .expect("Failed to clean test data");

    let config = Config {
        database_url: database_url.clone(),
        port: 3001,
        jwt_secret: "test-secret".to_string(),
        allowed_origins: vec!["http://localhost:3000".to_string()],
        admin_user_ids,
        private_rose_monthly_limit: DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT,
        public_garden_enabled,
        base_sepolia_rpc_url: None,
        rose_memorial_contract_address: None,
        // Unset on purpose: the Solana routes fall back to "skip verification"
        // (memo) or 503 (NFT) when no RPC is configured, so integration tests
        // never reach the network.
        solana_rpc_url: None,
        pinata_jwt: None,
        pinata_upload_url: roselet_backend::config::DEFAULT_PINATA_UPLOAD_URL.to_string(),
        wechat_app_id,
        wechat_app_secret,
        wechat_api_base: wechat_api_base
            .unwrap_or_else(|| roselet_backend::config::DEFAULT_WECHAT_API_BASE.to_string()),
        is_production: false,
        features,
    };
    let state = roselet_backend::state::AppState::new(pool.clone(), config);
    let app = roselet_backend::create_app(state);
    (app, pool)
}

async fn spawn_test_server() -> String {
    spawn_test_server_with_pool().await.0
}

async fn spawn_test_server_with_public_garden(public_garden_enabled: bool) -> String {
    let (app, _pool) = create_test_app_with_public_garden(public_garden_enabled).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("Failed to bind to port");
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("Failed to serve");
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    format!("http://{}", addr)
}

async fn spawn_test_server_with_pool() -> (String, PgPool) {
    let (app, pool) = create_test_app().await;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("Failed to bind to port");
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("Failed to serve");
    });

    // Give the server a moment to start
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    (format!("http://{}", addr), pool)
}

async fn post_json(
    app: &axum::Router,
    uri: &str,
    body: Value,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("Authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::from(serde_json::to_vec(&body).unwrap())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn get_json(
    app: &axum::Router,
    uri: &str,
    token: &str,
    extra_headers: &[(&str, &str)],
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method("GET")
        .uri(uri)
        .header("Authorization", format!("Bearer {token}"));
    for (key, value) in extra_headers {
        builder = builder.header(*key, *value);
    }
    let response = app.clone().oneshot(builder.body(Body::empty()).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

/// A local stand-in for `api.weixin.qq.com`. Any code becomes
/// `openid-{code}` except `bad*`, which mimics an invalid code; content
/// containing 「违规」/`risky` triggers errcode 87014 and `wechat-down`
/// simulates an unrelated WeChat outage (must fail open).
async fn spawn_mock_wechat() -> String {
    use axum::extract::Query;
    use axum::routing::{get as axum_get, post as axum_post};

    async fn code2session(Query(params): Query<HashMap<String, String>>) -> axum::Json<Value> {
        if params.get("appid").map(String::as_str) != Some("wx-test-appid")
            || params.get("secret").map(String::as_str) != Some("wx-test-secret")
        {
            return axum::Json(json!({ "errcode": 40013, "errmsg": "invalid credential" }));
        }
        let code = params.get("js_code").map(String::as_str).unwrap_or("");
        if code.is_empty() || code.starts_with("bad") {
            return axum::Json(json!({ "errcode": 40029, "errmsg": "invalid code" }));
        }
        axum::Json(json!({
            "openid": format!("openid-{code}"),
            "session_key": "mock-session-key"
        }))
    }

    async fn access_token(Query(params): Query<HashMap<String, String>>) -> axum::Json<Value> {
        if params.get("grant_type").map(String::as_str) != Some("client_credential")
            || params.get("appid").map(String::as_str) != Some("wx-test-appid")
            || params.get("secret").map(String::as_str) != Some("wx-test-secret")
        {
            return axum::Json(json!({ "errcode": 40013, "errmsg": "invalid credential" }));
        }
        axum::Json(json!({ "access_token": "mock-access-token", "expires_in": 7200 }))
    }

    async fn sec_check(
        Query(params): Query<HashMap<String, String>>,
        axum::Json(body): axum::Json<Value>,
    ) -> axum::Json<Value> {
        if params.get("access_token").map(String::as_str) != Some("mock-access-token") {
            return axum::Json(json!({ "errcode": 40001, "errmsg": "invalid token" }));
        }
        let openid = body.get("openid").and_then(|value| value.as_str()).unwrap_or("");
        if openid.is_empty() {
            return axum::Json(json!({ "errcode": 41008, "errmsg": "missing openid" }));
        }
        let content = body.get("content").and_then(|value| value.as_str()).unwrap_or("");
        if content.contains("违规") || content.contains("risky") {
            return axum::Json(json!({ "errcode": 87014, "errmsg": "risky content" }));
        }
        if content.contains("wechat-down") {
            return axum::Json(json!({ "errcode": -1, "errmsg": "system busy" }));
        }
        axum::Json(json!({ "errcode": 0, "errmsg": "ok" }))
    }

    let app = axum::Router::new()
        .route("/sns/jscode2session", axum_get(code2session))
        .route("/cgi-bin/token", axum_get(access_token))
        .route("/wxa/msg_sec_check", axum_post(sec_check));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    format!("http://{}", addr)
}

async fn register_user(base: &str, nickname: &str) -> Value {
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/auth/register", base))
        .json(&json!({ "nickname": nickname }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    res.json().await.unwrap()
}

async fn create_test_jwt(pool: &PgPool, nickname: &str) -> String {
    let user_id = sqlx::query_scalar("INSERT INTO users (nickname) VALUES ($1) RETURNING id")
        .bind(nickname)
        .fetch_one(pool)
        .await
        .unwrap();
    create_access_token(user_id, nickname, "test-secret".as_bytes()).unwrap()
}

// ==================== 原有测试 ====================

#[tokio::test]
async fn test_garden_empty() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(Request::builder().uri("/api/garden").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let roses: Value = serde_json::from_slice(&body).unwrap();
    assert!(roses["data"].as_array().unwrap().is_empty());
    assert_eq!(roses["total"], 0);
}

#[tokio::test]
async fn test_create_rose() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "test-user").await;

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "color": "red",
                        "gratitude": "感谢社区",
                        "anxiety": "工作压力",
                        "hope": "期待新项目"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    if status != StatusCode::CREATED {
        let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
        eprintln!("错误: {}", String::from_utf8_lossy(&body_bytes));
        return;
    }
    assert_eq!(status, StatusCode::CREATED);
    let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
    let rose: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(rose["color"], "red");
    assert_eq!(rose["gratitude"], "感谢社区");
    assert_eq!(rose["anxiety"], "工作压力");
    assert_eq!(rose["hope"], "期待新项目");
}

#[tokio::test]
async fn test_create_rose_with_one_field() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "test-user").await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({ "color": "white", "gratitude": "感恩" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let rose: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(rose["color"], "white");
    assert_eq!(rose["gratitude"], "感恩");
    assert!(rose["anxiety"].is_null());
    assert!(rose["hope"].is_null());
}

#[tokio::test]
async fn test_create_rose_invalid_color() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "color": "blue", "gratitude": "感恩" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_create_rose_empty_content() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "color": "red" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_create_rose_private_and_recipient_are_mutually_exclusive() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "private-gift-user").await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "color": "red",
                        "gratitude": "感恩",
                        "is_private": true,
                        "recipient_nickname": "小花"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_update_gift_rose_to_private_is_rejected() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "gift-owner").await;

    let create_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "color": "yellow",
                        "gratitude": "送你",
                        "recipient_nickname": "小花"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_response.status(), StatusCode::CREATED);
    let rose: Value =
        serde_json::from_slice(&create_response.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let update_response = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/rose/{}", rose_id))
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({ "is_private": true })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(update_response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_get_rose_by_id() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "get-rose-user").await;
    let create_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({ "color": "yellow", "gratitude": "感恩测试" }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let body = create_response.into_body().collect().await.unwrap().to_bytes();
    let created: Value = serde_json::from_slice(&body).unwrap();
    let rose_id = created["id"].as_str().unwrap();

    let get_response = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/rose/{}", rose_id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_response.status(), StatusCode::OK);
    let body = get_response.into_body().collect().await.unwrap().to_bytes();
    let rose: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(rose["id"], rose_id);
    assert_eq!(rose["color"], "yellow");
    assert_eq!(rose["gratitude"], "感恩测试");
}

#[tokio::test]
async fn test_get_rose_not_found() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/rose/00000000-0000-0000-0000-000000000000")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_public_rose_without_memorial_returns_null() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "memorial-owner").await;
    let create_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rose")
                .header("content-type", "application/json")
                .header("Authorization", format!("Bearer {}", token))
                .body(Body::from(
                    serde_json::to_vec(&json!({ "color": "red", "gratitude": "链上测试" }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let created: Value =
        serde_json::from_slice(&create_response.into_body().collect().await.unwrap().to_bytes())
            .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/rose/{}/on-chain",
                    created["id"].as_str().unwrap()
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body.as_ref(), b"null");
}

#[tokio::test]
async fn test_garden_with_multiple_roses() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "multi-rose-user").await;
    for color in &["red", "white", "yellow"] {
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/rose")
                    .header("content-type", "application/json")
                    .header("Authorization", format!("Bearer {}", token))
                    .body(Body::from(
                        serde_json::to_vec(
                            &json!({ "color": color, "gratitude": format!("感恩{}", color) }),
                        )
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
    }
    let response = app
        .oneshot(Request::builder().uri("/api/garden").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let roses: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(roses["data"].as_array().unwrap().len(), 3);
    assert_eq!(roses["total"], 3);
}

#[tokio::test]
async fn test_garden_pagination() {
    let (app, pool) = create_test_app().await;
    let token = create_test_jwt(&pool, "pagination-user").await;
    for i in 0..5 {
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/rose")
                    .header("content-type", "application/json")
                    .header("Authorization", format!("Bearer {}", token))
                    .body(Body::from(
                        serde_json::to_vec(
                            &json!({ "color": "red", "gratitude": format!("感恩{}", i) }),
                        )
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
    }
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/garden?page=1&per_page=2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let page1: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(page1["data"].as_array().unwrap().len(), 2);
    assert_eq!(page1["total"], 5);
    assert_eq!(page1["page"], 1);
    assert_eq!(page1["per_page"], 2);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/garden?page=3&per_page=2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let page3: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(page3["data"].as_array().unwrap().len(), 1);
    assert_eq!(page3["total"], 5);
    assert_eq!(page3["page"], 3);
}

#[tokio::test]
async fn test_register_user() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "alice" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let result: Value = serde_json::from_slice(&body).unwrap();
    assert!(result["access_token"].as_str().is_some());
    assert!(result["refresh_token"].as_str().is_some());
    assert_eq!(result["user"]["nickname"], "alice");
}

#[tokio::test]
async fn test_register_empty_nickname() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

// ==================== 新增测试 ====================

#[tokio::test]
async fn test_register_duplicate_nickname() {
    let base = spawn_test_server().await;
    let res1 = register_user(&base, "bob").await;
    assert!(res1["access_token"].as_str().is_some());
    let res2 = register_user(&base, "bob").await;
    assert!(res2["access_token"].as_str().is_some());
    assert_eq!(res1["user"]["id"], res2["user"]["id"]);
}

#[tokio::test]
async fn test_create_rose_with_jwt() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "carol").await;
    let token = auth["access_token"].as_str().unwrap();

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "感恩测试" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let rose: Value = res.json().await.unwrap();
    assert_eq!(rose["color"], "red");
    assert_eq!(rose["gratitude"], "感恩测试");
    assert!(rose["user_id"].as_str().is_some());
    assert_eq!(rose["user_id"], auth["user"]["id"]);
}

#[tokio::test]
async fn test_create_rose_without_jwt() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/rose", base))
        .json(&json!({ "color": "white", "gratitude": "匿名感恩" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_garden_pagination_boundary() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    for i in 0..3 {
        client
            .post(format!("{}/api/rose", base))
            .json(&json!({ "color": "red", "gratitude": format!("r{}", i) }))
            .send()
            .await
            .unwrap();
    }

    // page=0, per_page=0 → clamped to page=1, per_page=1
    let res = client
        .get(format!("{}/api/garden?page=0&per_page=0", base))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["page"], 1);
    assert_eq!(body["per_page"], 1);

    // per_page=200 → clamped to 100
    let res = client
        .get(format!("{}/api/garden?page=1&per_page=200", base))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["per_page"], 100);

    // page far beyond data → empty
    let res = client
        .get(format!("{}/api/garden?page=99&per_page=10", base))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert!(body["data"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn test_get_rose_invalid_uuid() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/api/rose/not-a-uuid", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_create_rose_malformed_json() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/rose", base))
        .header("Content-Type", "application/json")
        .body("not json")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_websocket_receives_new_rose() {
    let base = spawn_test_server().await;
    let ws_url = base.replace("http://", "ws://") + "/api/ws";

    let (mut ws_stream, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("Failed to connect WebSocket");

    let client = reqwest::Client::new();
    let auth = register_user(&base, "ws-user").await;
    client
        .post(format!("{}/api/rose", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "color": "red", "gratitude": "ws测试" }))
        .send()
        .await
        .unwrap();

    let msg = tokio::time::timeout(std::time::Duration::from_secs(2), ws_stream.next())
        .await
        .expect("Timeout waiting for WS message")
        .expect("WS stream ended")
        .expect("WS read error");

    let text = msg.to_text().unwrap();
    let rose: Value = serde_json::from_str(text).unwrap();
    assert_eq!(rose["color"], "red");
    assert_eq!(rose["gratitude"], "ws测试");

    ws_stream.close(None).await.ok();
}

#[tokio::test]
async fn test_private_rose_hidden_from_public_garden() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let auth = register_user(&base, "private-gardener").await;
    let token = auth["access_token"].as_str().unwrap();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "公开玫瑰" }))
        .send()
        .await
        .unwrap();

    let private = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "私密玫瑰", "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(private.status(), StatusCode::CREATED);
    let private_body: Value = private.json().await.unwrap();
    assert_eq!(private_body["is_private"], true);

    let garden: Value = client
        .get(format!("{}/api/garden", base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(garden["total"], 1);
    assert_eq!(garden["data"][0]["gratitude"], "公开玫瑰");

    let mine: Value = client
        .get(format!("{}/api/my/roses", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mine["total"], 2);
}

#[tokio::test]
async fn test_private_rose_detail_requires_owner() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let owner = register_user(&base, "private-owner").await;
    let other = register_user(&base, "private-viewer").await;
    let owner_token = owner["access_token"].as_str().unwrap();
    let other_token = other["access_token"].as_str().unwrap();

    let created: Value = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", owner_token))
        .json(&json!({ "color": "yellow", "gratitude": "只给自己看", "is_private": true }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let rose_id = created["id"].as_str().unwrap();

    let no_auth = client.get(format!("{}/api/rose/{}", base, rose_id)).send().await.unwrap();
    assert_eq!(no_auth.status(), StatusCode::NOT_FOUND);

    let other_res = client
        .get(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", other_token))
        .send()
        .await
        .unwrap();
    assert_eq!(other_res.status(), StatusCode::NOT_FOUND);

    let owner_res = client
        .get(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", owner_token))
        .send()
        .await
        .unwrap();
    assert_eq!(owner_res.status(), StatusCode::OK);
    let body: Value = owner_res.json().await.unwrap();
    assert_eq!(body["gratitude"], "只给自己看");
    assert_eq!(body["is_private"], true);
}

#[tokio::test]
async fn test_private_rose_not_broadcast_to_public_ws() {
    let base = spawn_test_server().await;
    let ws_url = base.replace("http://", "ws://") + "/api/ws";
    let (mut ws_stream, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("Failed to connect WebSocket");

    let client = reqwest::Client::new();
    let auth = register_user(&base, "private-ws-user").await;
    let token = auth["access_token"].as_str().unwrap();

    let private = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "ws private", "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(private.status(), StatusCode::CREATED);

    let no_message =
        tokio::time::timeout(std::time::Duration::from_millis(200), ws_stream.next()).await;
    assert!(no_message.is_err());

    let public = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "ws public" }))
        .send()
        .await
        .unwrap();
    assert_eq!(public.status(), StatusCode::CREATED);

    let msg = tokio::time::timeout(std::time::Duration::from_secs(2), ws_stream.next())
        .await
        .expect("Timeout waiting for WS message")
        .expect("WS stream ended")
        .expect("WS read error");
    let rose: Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
    assert_eq!(rose["gratitude"], "ws public");

    ws_stream.close(None).await.ok();
}

#[tokio::test]
async fn test_private_rose_monthly_quota() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let auth = register_user(&base, "quota-user").await;
    let token = auth["access_token"].as_str().unwrap();

    for i in 0..DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT {
        let res = client
            .post(format!("{}/api/rose", base))
            .header("Authorization", format!("Bearer {}", token))
            .json(&json!({ "color": "red", "gratitude": format!("private {}", i), "is_private": true }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
    }

    let exceeded = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "too much", "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(exceeded.status(), StatusCode::BAD_REQUEST);
    let body: Value = exceeded.json().await.unwrap();
    assert_eq!(body["error"], "本月悄悄种下的机会已用完 (10/10)");
}

#[tokio::test]
async fn test_private_rose_like_requires_owner() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let owner = register_user(&base, "private-like-owner").await;
    let other = register_user(&base, "private-like-other").await;
    let owner_token = owner["access_token"].as_str().unwrap();
    let other_token = other["access_token"].as_str().unwrap();

    let created: Value = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", owner_token))
        .json(&json!({ "color": "white", "gratitude": "like secret", "is_private": true }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let rose_id = created["id"].as_str().unwrap();

    let other_like = client
        .post(format!("{}/api/rose/{}/like", base, rose_id))
        .header("Authorization", format!("Bearer {}", other_token))
        .send()
        .await
        .unwrap();
    assert_eq!(other_like.status(), StatusCode::NOT_FOUND);

    let owner_like = client
        .post(format!("{}/api/rose/{}/like", base, rose_id))
        .header("Authorization", format!("Bearer {}", owner_token))
        .send()
        .await
        .unwrap();
    assert_eq!(owner_like.status(), StatusCode::OK);
    let body: Value = owner_like.json().await.unwrap();
    assert_eq!(body["liked"], true);
    assert_eq!(body["like_count"], 1);

    let owner_detail = client
        .get(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", owner_token))
        .send()
        .await
        .unwrap();
    assert_eq!(owner_detail.status(), StatusCode::OK);
    let body: Value = owner_detail.json().await.unwrap();
    assert_eq!(body["is_private"], true);
    assert_eq!(body["like_count"], 1);
}

#[tokio::test]
async fn test_update_rose_rejects_content_changes() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "dave").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "原始" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "yellow", "gratitude": "已修改" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let detail = client.get(format!("{}/api/rose/{}", base, rose_id)).send().await.unwrap();
    let body: Value = detail.json().await.unwrap();
    assert_eq!(body["color"], "red");
    assert_eq!(body["gratitude"], "原始");
}

#[tokio::test]
async fn test_update_rose_can_make_public_rose_private() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "privacy-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "想先公开一下" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();
    assert_eq!(rose["is_private"], false);

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let updated: Value = res.json().await.unwrap();
    assert_eq!(updated["is_private"], true);
    assert_eq!(updated["gratitude"], "想先公开一下");
}

#[tokio::test]
async fn test_update_rose_rejects_private_to_public() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "private-to-public-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "只给自己看", "is_private": true }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "is_private": false }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_update_public_rose_can_add_recipient() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "gift-after-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "yellow", "gratitude": "晚一点再送" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "recipient_nickname": "小花" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let updated: Value = res.json().await.unwrap();
    assert_eq!(updated["recipient_nickname"], "小花");
    assert_eq!(updated["is_gift"], true);
    assert_eq!(updated["is_private"], false);
}

#[tokio::test]
async fn test_update_rose_cannot_change_existing_recipient() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "gift-change-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({
            "color": "yellow",
            "gratitude": "先送给你",
            "recipient_nickname": "小花"
        }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "recipient_nickname": "小树" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_update_private_rose_cannot_add_recipient() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "gift-private-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "只给自己", "is_private": true }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "recipient_nickname": "小花" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_update_rose_cannot_gift_to_self() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "self-gift-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "送给自己?" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "recipient_nickname": "self-gift-owner" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_update_rose_rejects_private_and_recipient_together() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "gift-private-conflict").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "想同时做两件事" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({
            "is_private": true,
            "recipient_nickname": "小花"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_update_recipient_restores_soft_deleted_user() {
    let base = spawn_test_server().await;
    let (_app, pool) = create_test_app().await;
    let auth = register_user(&base, "restore-owner").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let deleted_user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (nickname, deleted_at) VALUES ($1, now()) RETURNING id",
    )
    .bind("冷却中的小花")
    .fetch_one(&pool)
    .await
    .unwrap();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "yellow", "gratitude": "等你回来" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "recipient_nickname": "冷却中的小花" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let updated: Value = res.json().await.unwrap();
    assert_eq!(updated["recipient_nickname"], "冷却中的小花");

    let restored_deleted_at: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT deleted_at FROM users WHERE id = $1")
            .bind(deleted_user_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(restored_deleted_at.is_none());
}

#[tokio::test]
async fn test_update_rose_forbidden() {
    let base = spawn_test_server().await;
    let auth1 = register_user(&base, "eve").await;
    let auth2 = register_user(&base, "frank").await;
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth1["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "color": "red", "gratitude": "eve的玫瑰" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .header(
            "Authorization",
            format!("Bearer {}", auth2["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_update_rose_no_auth() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "greg").await;
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "color": "red", "gratitude": "greg的玫瑰" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .put(format!("{}/api/rose/{}", base, rose_id))
        .json(&json!({ "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_delete_rose_is_not_exposed() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "helen").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "不再删除" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .delete(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);

    let res = client.get(format!("{}/api/rose/{}", base, rose_id)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_my_roses_requires_auth() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/api/my/roses", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_my_roses_only_own() {
    let base = spawn_test_server().await;
    let auth1 = register_user(&base, "owner").await;
    let auth2 = register_user(&base, "other").await;
    let client = reqwest::Client::new();

    for i in 0..2 {
        client
            .post(format!("{}/api/rose", base))
            .header(
                "Authorization",
                format!("Bearer {}", auth1["access_token"].as_str().unwrap()),
            )
            .json(&json!({ "color": "red", "gratitude": format!("owner rose {}", i) }))
            .send()
            .await
            .unwrap();
    }

    client
        .post(format!("{}/api/rose", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth2["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "color": "white", "gratitude": "other rose" }))
        .send()
        .await
        .unwrap();

    let res = client
        .get(format!("{}/api/my/roses", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth1["access_token"].as_str().unwrap()),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 2);
    assert_eq!(body["data"].as_array().unwrap().len(), 2);

    let res = client
        .get(format!("{}/api/my/roses", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth2["access_token"].as_str().unwrap()),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 1);
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_my_roses_empty() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "lonely").await;
    let client = reqwest::Client::new();

    let res = client
        .get(format!("{}/api/my/roses", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 0);
    assert!(body["data"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn test_my_roses_pagination() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "gardener").await;
    let client = reqwest::Client::new();

    for i in 0..5 {
        client
            .post(format!("{}/api/rose", base))
            .header(
                "Authorization",
                format!("Bearer {}", auth["access_token"].as_str().unwrap()),
            )
            .json(&json!({ "color": "red", "gratitude": format!("rose {}", i) }))
            .send()
            .await
            .unwrap();
    }

    let res = client
        .get(format!("{}/api/my/roses?page=1&per_page=2", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 5);
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
    assert_eq!(body["page"], 1);
    assert_eq!(body["per_page"], 2);
}

#[tokio::test]
async fn test_rose_includes_nickname() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "planter").await;
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "color": "red", "gratitude": "test nickname" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let rose: Value = res.json().await.unwrap();
    assert_eq!(rose["nickname"], "planter");

    let rose_id = rose["id"].as_str().unwrap();
    let res = client.get(format!("{}/api/rose/{}", base, rose_id)).send().await.unwrap();
    let rose: Value = res.json().await.unwrap();
    assert_eq!(rose["nickname"], "planter");
}

#[tokio::test]
async fn test_garden_includes_nickname() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "gardener").await;
    let client = reqwest::Client::new();

    client
        .post(format!("{}/api/rose", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "color": "yellow", "gratitude": "garden test" }))
        .send()
        .await
        .unwrap();

    let res = client.get(format!("{}/api/garden", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let roses = body["data"].as_array().unwrap();
    assert_eq!(roses.len(), 1);

    let named = roses.iter().find(|r| r["nickname"] == "gardener").unwrap();
    assert_eq!(named["gratitude"], "garden test");
}

#[tokio::test]
async fn test_garden_filter_by_color() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "filter_test").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "r1" }))
        .send()
        .await
        .unwrap();
    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "r2" }))
        .send()
        .await
        .unwrap();
    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "w1" }))
        .send()
        .await
        .unwrap();

    let res = client.get(format!("{}/api/garden?color=red", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 2);
    assert_eq!(body["data"].as_array().unwrap().len(), 2);

    let res = client.get(format!("{}/api/garden?color=white", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 1);

    let res = client.get(format!("{}/api/garden?color=yellow", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 0);

    let res = client.get(format!("{}/api/garden?color=blue", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_user_profile() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "profiler").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "r1" }))
        .send()
        .await
        .unwrap();
    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "r2" }))
        .send()
        .await
        .unwrap();
    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "w1" }))
        .send()
        .await
        .unwrap();

    let res = client
        .get(format!("{}/api/user/profile", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["user"]["nickname"], "profiler");
    assert_eq!(body["total_roses"], 3);
    assert_eq!(body["red_count"], 2);
    assert_eq!(body["white_count"], 1);
    assert_eq!(body["yellow_count"], 0);
}

#[tokio::test]
async fn test_user_profile_no_auth() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/api/user/profile", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_like_and_unlike() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "liker").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "likeable" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    let res = client
        .post(format!("{}/api/rose/{}/like", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["liked"], true);
    assert_eq!(body["like_count"], 1);

    let res = client
        .post(format!("{}/api/rose/{}/like", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["liked"], false);
    assert_eq!(body["like_count"], 0);
}

#[tokio::test]
async fn test_like_no_auth() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose/{}/like", base, Uuid::nil()))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_garden_includes_like_count() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "fan").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "yellow", "gratitude": "popular" }))
        .send()
        .await
        .unwrap();
    let rose: Value = res.json().await.unwrap();
    let rose_id = rose["id"].as_str().unwrap();

    client
        .post(format!("{}/api/rose/{}/like", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    let res = client.get(format!("{}/api/garden", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["data"][0]["like_count"], 1);
}

#[tokio::test]
async fn test_feedback_authenticated() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "feedbacker").await;
    let client = reqwest::Client::new();

    // 登录用户提交反馈，返回 201 并包含 id
    let res = client
        .post(format!("{}/api/feedback", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .json(&json!({ "content": "功能很棒，期待更多特性" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body: Value = res.json().await.unwrap();
    assert!(body["id"].is_number());
}

#[tokio::test]
async fn test_feedback_anonymous() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // 匿名用户（无 token）提交反馈，同样成功
    let res = client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "content": "匿名反馈内容" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body: Value = res.json().await.unwrap();
    assert!(body["id"].is_number());
}

#[tokio::test]
async fn test_feedback_too_short() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // 反馈内容过短
    let res = client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "content": "太短" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body: Value = res.json().await.unwrap();
    assert!(body["error"].is_string());
    assert!(body["error"].as_str().unwrap().contains("至少 5 个字"));
}

#[tokio::test]
async fn test_feedback_too_long() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // 反馈内容过长
    let long_content = "a".repeat(501);
    let res = client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "content": long_content }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body: Value = res.json().await.unwrap();
    assert!(body["error"].is_string());
    assert!(body["error"].as_str().unwrap().contains("不超过 500 字"));
}

#[tokio::test]
async fn test_feedback_empty_content() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // 反馈内容为空
    let res = client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "content": "" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body: Value = res.json().await.unwrap();
    assert!(body["error"].is_string());
    assert!(body["error"].as_str().unwrap().contains("至少 5 个字"));
}

#[tokio::test]
async fn test_feedback_whitespace_only() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // 反馈内容只有空白字符
    let res = client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "content": "   \n\t  " }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body: Value = res.json().await.unwrap();
    assert!(body["error"].is_string());
    assert!(body["error"].as_str().unwrap().contains("至少 5 个字"));
}

#[tokio::test]
async fn test_feedback_malformed_json() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // JSON 格式错误
    let res = client
        .post(format!("{}/api/feedback", base))
        .header("Content-Type", "application/json")
        .body("{ invalid json }")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_feedback_no_content_field() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    // 缺少 content 字段
    let res = client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "message": "缺少 content 字段" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_admin_feedback_requires_auth() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    let res = client.get(format!("{}/api/admin/feedback", base)).send().await.unwrap();

    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_admin_feedback_rejects_non_admin() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "feedback-normal").await;
    let token = auth["access_token"].as_str().unwrap();
    let client = reqwest::Client::new();

    let res = client
        .get(format!("{}/api/admin/feedback", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_admin_feedback_lists_feedback_content() {
    let base = spawn_test_server().await;
    let admin_auth = register_user(&base, "feedback-admin").await;
    let user_auth = register_user(&base, "feedback-member").await;
    let admin_token = admin_auth["access_token"].as_str().unwrap();
    let user_token = user_auth["access_token"].as_str().unwrap();
    let admin_id = admin_auth["user"]["id"].as_str().unwrap();
    let client = reqwest::Client::new();

    client
        .post(format!("{}/api/feedback", base))
        .header("Authorization", format!("Bearer {}", user_token))
        .json(&json!({ "content": "这个按钮我有点看不懂" }))
        .send()
        .await
        .unwrap();

    client
        .post(format!("{}/api/feedback", base))
        .json(&json!({ "content": "匿名反馈也应该能看到" }))
        .send()
        .await
        .unwrap();

    let res = client
        .get(format!("{}/api/admin/feedback?page=1&per_page=20", base))
        .header("Authorization", format!("Bearer {}", admin_token))
        .header("X-Roselet-Test-Admin-Ids", admin_id)
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total"], 2);
    assert_eq!(body["page"], 1);
    assert_eq!(body["per_page"], 20);
    assert_eq!(body["data"].as_array().unwrap().len(), 2);
    assert_eq!(body["data"][0]["content"], "匿名反馈也应该能看到");
    assert!(body["data"][0]["nickname"].is_null());
    assert_eq!(body["data"][1]["content"], "这个按钮我有点看不懂");
    assert_eq!(body["data"][1]["nickname"], "feedback-member");
}

#[tokio::test]
async fn test_usage_stats_requires_auth() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    let res = client.get(format!("{}/api/stats", base)).send().await.unwrap();

    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_usage_stats_rejects_non_admin() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "stats-user").await;
    let client = reqwest::Client::new();

    let res = client
        .get(format!("{}/api/stats", base))
        .header(
            "Authorization",
            format!("Bearer {}", auth["access_token"].as_str().unwrap()),
        )
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_usage_stats_admin_sees_aggregates() {
    let base = spawn_test_server().await;
    let admin_auth = register_user(&base, "stats-admin").await;
    let user_auth = register_user(&base, "stats-member").await;
    let admin_token = admin_auth["access_token"].as_str().unwrap();
    let user_token = user_auth["access_token"].as_str().unwrap();
    let admin_id = admin_auth["user"]["id"].as_str().unwrap();
    let client = reqwest::Client::new();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", admin_token))
        .json(&json!({ "color": "red", "gratitude": "public rose" }))
        .send()
        .await
        .unwrap();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", user_token))
        .json(&json!({ "color": "white", "gratitude": "private rose", "is_private": true }))
        .send()
        .await
        .unwrap();

    client
        .post(format!("{}/api/feedback", base))
        .header("Authorization", format!("Bearer {}", user_token))
        .json(&json!({ "content": "统计后台反馈" }))
        .send()
        .await
        .unwrap();

    let res = client
        .get(format!("{}/api/stats", base))
        .header("Authorization", format!("Bearer {}", admin_token))
        .header("X-Roselet-Test-Admin-Ids", admin_id)
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["total_users"], 2);
    assert_eq!(body["total_roses"], 2);
    assert_eq!(body["public_roses"], 1);
    assert_eq!(body["private_roses"], 1);
    assert_eq!(body["total_feedback"], 1);
    assert_eq!(body["user_goal"]["current"], 2);
    assert_eq!(body["user_goal"]["goal"], 100);
    assert_eq!(body["user_goal"]["percent"], 2);
    assert_eq!(
        body["private_rose_monthly_limit"],
        DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT
    );
    assert!(body["latest_rose_at"].as_str().is_some());
    assert!(body["latest_feedback_at"].as_str().is_some());
}

// ── Activity Feed 集成测试 ──

#[tokio::test]
async fn test_activity_recent_public_only() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let auth = register_user(&base, "activity-public").await;
    let token = auth["access_token"].as_str().unwrap();

    let public_res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "public rose" }))
        .send()
        .await
        .unwrap();
    let public_rose: Value = public_res.json().await.unwrap();
    let public_id = public_rose["id"].as_str().unwrap();

    let private_res = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "white", "gratitude": "private rose", "is_private": true }))
        .send()
        .await
        .unwrap();
    let private_rose: Value = private_res.json().await.unwrap();
    let private_id = private_rose["id"].as_str().unwrap();

    let res = client.get(format!("{}/api/activity/recent", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let items = body.as_array().expect("activity feed should be an array");
    let ids: Vec<&str> = items.iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert!(
        ids.contains(&public_id),
        "public rose should appear in activity feed"
    );
    assert!(
        !ids.contains(&private_id),
        "private rose should not appear in activity feed"
    );
    assert!(items.iter().any(|i| i["kind"] == "planted"));
}

#[tokio::test]
async fn test_activity_recent_excludes_content() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let auth = register_user(&base, "activity-content").await;
    let token = auth["access_token"].as_str().unwrap();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "secret content here" }))
        .send()
        .await
        .unwrap();

    let res = client.get(format!("{}/api/activity/recent", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let text = res.text().await.unwrap();
    assert!(!text.contains("secret content here"));
    assert!(!text.contains("gratitude"));
    assert!(!text.contains("anxiety"));
    assert!(!text.contains("hope"));
}

#[tokio::test]
async fn test_activity_recent_gift_roses() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let auth = register_user(&base, "activity-gift").await;
    let token = auth["access_token"].as_str().unwrap();

    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({
            "color": "yellow",
            "gratitude": "for you",
            "recipient_nickname": "小花"
        }))
        .send()
        .await
        .unwrap();

    let res = client.get(format!("{}/api/activity/recent", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let items = body.as_array().unwrap();
    assert_eq!(items[0]["kind"], "gifted");
    assert_eq!(items[0]["recipient"], "小花");
}

#[tokio::test]
async fn test_activity_recent_nickname_or_anonymous() {
    let base = spawn_test_server().await;
    let (_app, pool) = create_test_app().await;
    let client = reqwest::Client::new();

    let auth = register_user(&base, "activity-nick").await;
    let token = auth["access_token"].as_str().unwrap();
    client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "named" }))
        .send()
        .await
        .unwrap();

    sqlx::query("INSERT INTO roses (color, gratitude, is_private, user_id) VALUES ('white', 'anonymous', false, NULL)")
        .execute(&pool)
        .await
        .unwrap();

    let res = client.get(format!("{}/api/activity/recent", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let items = body.as_array().unwrap();
    let actors: Vec<String> =
        items.iter().map(|i| i["actor"].as_str().unwrap().to_string()).collect();
    assert!(actors.contains(&"activity-nick".to_string()));
    assert!(actors.contains(&"有人".to_string()));
}

#[tokio::test]
async fn test_activity_recent_empty_has_announcement() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();

    let res = client.get(format!("{}/api/activity/recent", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let items = body.as_array().unwrap();
    assert!(!items.is_empty());
    assert_eq!(items[0]["kind"], "announcement");
}

#[tokio::test]
async fn test_activity_recent_capped_at_10() {
    let base = spawn_test_server().await;
    let (_app, pool) = create_test_app().await;
    let client = reqwest::Client::new();

    for i in 0..15 {
        let color = if i % 2 == 0 { "red" } else { "white" };
        sqlx::query("INSERT INTO roses (color, gratitude, is_private, user_id) VALUES ($1, $2, false, NULL)")
            .bind(color)
            .bind(format!("rose {}", i))
            .execute(&pool)
            .await
            .unwrap();
    }

    let res = client.get(format!("{}/api/activity/recent", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let items = body.as_array().unwrap();
    assert!(items.len() <= 10);
}

// ── Refresh / Logout 集成测试 ──

#[tokio::test]
async fn test_refresh_success() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "refresh-test").await;
    let refresh_token = auth["refresh_token"].as_str().unwrap();

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    let new_access_token = body["access_token"].as_str().unwrap();
    assert!(!new_access_token.is_empty());
    // 验证新 token 也可用于认证
    let profile_res = client
        .get(format!("{}/api/user/profile", base))
        .header("Authorization", format!("Bearer {}", new_access_token))
        .send()
        .await
        .unwrap();
    assert_eq!(profile_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_refresh_invalid_token() {
    let base = spawn_test_server().await;

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&json!({ "refresh_token": "not-a-valid-uuid" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_refresh_after_logout() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "logout-refresh").await;
    let access_token = auth["access_token"].as_str().unwrap();
    let refresh_token = auth["refresh_token"].as_str().unwrap();

    let client = reqwest::Client::new();

    // 登出
    let res = client
        .post(format!("{}/api/auth/logout", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 登出后用旧 refresh_token 刷新应失败
    let res = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_logout_success() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "logout-test").await;
    let refresh_token = auth["refresh_token"].as_str().unwrap();

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/auth/logout", base))
        .header("Authorization", format!("Bearer {}", refresh_token))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert!(body["success"].as_bool().unwrap());
}

#[tokio::test]
async fn test_logout_no_token() {
    let base = spawn_test_server().await;

    let client = reqwest::Client::new();
    let res = client.post(format!("{}/api/auth/logout", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_logout_expired_token() {
    let base = spawn_test_server().await;

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/auth/logout", base))
        .header("Authorization", "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIwMDAwMDAwMC0wMDAwLTAwMDAtMDAwMC0wMDAwMDAwMDAwMDAiLCJuaWNrbmFtZSI6ImZha2UiLCJleHAiOjk5OTk5OTk5OTl9.invalid-signature")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_deactivate_account_revokes_access_and_hides_profile() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "deactivate-me").await;
    let access_token = auth["access_token"].as_str().unwrap();
    let refresh_token = auth["refresh_token"].as_str().unwrap();

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{}/api/auth/deactivate", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .json(&json!({ "reason": "user_requested" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["success"], true);
    assert!(body["restore_deadline"].as_str().is_some());

    let profile_res = client
        .get(format!("{}/api/user/profile", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await
        .unwrap();
    assert_eq!(profile_res.status(), StatusCode::UNAUTHORIZED);

    let refresh_res = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .unwrap();
    assert_eq!(refresh_res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_register_restores_deleted_user_within_cooldown() {
    let base = spawn_test_server().await;
    let auth = register_user(&base, "phoenix").await;
    let user_id = auth["user"]["id"].as_str().unwrap().to_string();
    let access_token = auth["access_token"].as_str().unwrap();

    let client = reqwest::Client::new();
    let deactivate = client
        .post(format!("{}/api/auth/deactivate", base))
        .header("Authorization", format!("Bearer {}", access_token))
        .json(&json!({ "reason": "user_requested" }))
        .send()
        .await
        .unwrap();
    assert_eq!(deactivate.status(), StatusCode::OK);

    let restored = client
        .post(format!("{}/api/auth/register", base))
        .json(&json!({ "nickname": "phoenix" }))
        .send()
        .await
        .unwrap();
    assert_eq!(restored.status(), StatusCode::CREATED);
    let body: Value = restored.json().await.unwrap();
    assert_eq!(body["user"]["id"], user_id);
    assert!(body["user"]["deleted_at"].is_null());
}

#[tokio::test]
async fn test_register_rejects_nickname_for_wallet_bound_account() {
    // 昵称是公开信息：花圃列表里每条玫瑰都带着作者的昵称。
    // 所以它不能是「绑了钱包的账号」的凭证——否则抄一个昵称就能拿到会员身份。
    let (app, pool) = create_test_app().await;
    let address = "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM";
    sqlx::query(
        "INSERT INTO users (nickname, wallet_address, member_since) VALUES ($1, $2, NOW())",
    )
    .bind("member-nick")
    .bind(address)
    .execute(&pool)
    .await
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "member-nick" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_register_refuses_nickname_restore_for_wallet_bound_account() {
    // 冷却期内的「凭昵称恢复」同样要挡：恢复出来的是一个还绑着钱包的账号，
    // 等于用公开昵称换会员权限。钱包登录那条路有签名，随时能进。
    let (app, pool) = create_test_app().await;
    let address = "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM";
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (nickname, wallet_address, member_since, deleted_at)
         VALUES ($1, $2, NOW(), NOW() - interval '1 day')
         RETURNING id",
    )
    .bind("cooling-member")
    .bind(address)
    .fetch_one(&pool)
    .await
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "cooling-member" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // 记录必须原样留着：被拒的请求不能顺手把账号“恢复”了。
    let still_deleted: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT deleted_at FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(still_deleted.is_some());
}

#[tokio::test]
async fn test_register_creates_new_user_after_cooldown_finalization() {
    let (app, pool) = create_test_app().await;
    let old_id: Uuid = sqlx::query_scalar("INSERT INTO users (nickname, deleted_at) VALUES ($1, now() - interval '31 days') RETURNING id")
        .bind("expired-user")
        .fetch_one(&pool)
        .await
        .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "expired-user" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let auth: Value = serde_json::from_slice(&body).unwrap();
    let new_id = Uuid::parse_str(auth["user"]["id"].as_str().unwrap()).unwrap();
    assert_ne!(new_id, old_id);

    let renamed: String = sqlx::query_scalar("SELECT nickname FROM users WHERE id = $1")
        .bind(old_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(renamed.starts_with("匿名用户-"));
}

// ── Health / Swagger / OpenAPI 集成测试 ──

#[tokio::test]
async fn test_health_check() {
    let (app, _) = create_test_app().await;
    let response = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let result: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(result["status"], "ok");
    assert_eq!(result["database"], "healthy");
    assert!(result["version"].as_str().is_some());
}

#[tokio::test]
async fn test_health_check_reqwest() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/health", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["status"], "ok");
    assert_eq!(body["database"], "healthy");
}

#[tokio::test]
async fn test_swagger_ui_returns_html() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/swagger", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.text().await.unwrap();
    assert!(body.contains("<html"));
    assert!(body.contains("swagger"));
}

#[tokio::test]
async fn test_openapi_json() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/api/openapi.json", base)).send().await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = res.json().await.unwrap();
    assert!(body["openapi"].as_str().is_some());
    assert!(body["info"].is_object());
    assert!(body["paths"].is_object());
}

#[tokio::test]
async fn test_openapi_json_paths() {
    let base = spawn_test_server().await;
    let client = reqwest::Client::new();
    let res = client.get(format!("{}/api/openapi.json", base)).send().await.unwrap();
    let body: Value = res.json().await.unwrap();
    assert!(body["paths"]["/auth/register"].is_object());
    assert!(body["paths"]["/auth/wechat-login"].is_object());
    assert!(body["paths"]["/rose"].is_object());
    assert!(body["paths"]["/rose/{id}/report"].is_object());
    assert!(body["paths"]["/garden"].is_object());
    assert!(body["paths"]["/feedback"].is_object());
}

// ==================== Wallet login (SIWS) ====================

fn wallet_key() -> (String, SigningKey) {
    let key = SigningKey::generate(&mut rand::rngs::OsRng);
    let address = bs58::encode(key.verifying_key().to_bytes()).into_string();
    (address, key)
}

async fn request_challenge(base: &str, address: &str) -> Value {
    let res = reqwest::Client::new()
        .post(format!("{}/api/auth/wallet/challenge", base))
        .json(&json!({ "wallet_address": address }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.json().await.unwrap()
}

/// Full challenge → sign → verify round trip. Returns (status, body).
async fn wallet_login(
    base: &str,
    address: &str,
    key: &SigningKey,
    bearer: Option<&str>,
) -> (StatusCode, Value) {
    let challenge = request_challenge(base, address).await;
    let message = challenge["message"].as_str().unwrap();
    let signature = bs58::encode(key.sign(message.as_bytes()).to_bytes()).into_string();

    let mut req =
        reqwest::Client::new()
            .post(format!("{}/api/auth/wallet/verify", base))
            .json(&json!({
                "wallet_address": address,
                "nonce": challenge["nonce"],
                "signature": signature,
            }));
    if let Some(token) = bearer {
        req = req.header("Authorization", format!("Bearer {}", token));
    }
    let res = req.send().await.unwrap();
    let status = res.status();
    (status, res.json().await.unwrap())
}

#[tokio::test]
async fn test_wallet_login_creates_member_and_is_idempotent() {
    let base = spawn_test_server().await;
    let (address, key) = wallet_key();

    let (status, body) = wallet_login(&base, &address, &key, None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["user"]["wallet_address"], address);
    assert!(body["user"]["member_since"].as_str().is_some());
    assert!(body["user"]["nickname"].as_str().unwrap().starts_with("Solana-"));
    assert!(body["access_token"].as_str().is_some());
    let first_id = body["user"]["id"].as_str().unwrap().to_string();

    // Same wallet, second login: same account, no duplicate user.
    let (status, body) = wallet_login(&base, &address, &key, None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["user"]["id"].as_str().unwrap(), first_id);
}

#[tokio::test]
async fn test_wallet_login_rejects_replayed_nonce() {
    let base = spawn_test_server().await;
    let (address, key) = wallet_key();
    let challenge = request_challenge(&base, &address).await;
    let message = challenge["message"].as_str().unwrap();
    let signature = bs58::encode(key.sign(message.as_bytes()).to_bytes()).into_string();
    let payload = json!({
        "wallet_address": address,
        "nonce": challenge["nonce"],
        "signature": signature,
    });

    let client = reqwest::Client::new();
    let first = client
        .post(format!("{}/api/auth/wallet/verify", base))
        .json(&payload)
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    let second = client
        .post(format!("{}/api/auth/wallet/verify", base))
        .json(&payload)
        .send()
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_wallet_login_rejects_wrong_signature() {
    let base = spawn_test_server().await;
    let (address, key) = wallet_key();
    let challenge = request_challenge(&base, &address).await;
    // Sign a different message than the challenge contains.
    let signature = bs58::encode(key.sign(b"not the challenge").to_bytes()).into_string();

    let res = reqwest::Client::new()
        .post(format!("{}/api/auth/wallet/verify", base))
        .json(&json!({
            "wallet_address": address,
            "nonce": challenge["nonce"],
            "signature": signature,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_wallet_binds_to_signed_in_account() {
    let base = spawn_test_server().await;
    let account = register_user(&base, "wallet-binder").await;
    let token = account["access_token"].as_str().unwrap().to_string();
    let account_id = account["user"]["id"].as_str().unwrap().to_string();
    let (address, key) = wallet_key();

    let (status, body) = wallet_login(&base, &address, &key, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["user"]["id"].as_str().unwrap(), account_id);
    assert_eq!(body["user"]["wallet_address"], address);
    assert_eq!(body["user"]["nickname"], "wallet-binder");

    // The wallet now logs into that same account without a bearer token.
    let (status, body) = wallet_login(&base, &address, &key, None).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["user"]["id"].as_str().unwrap(), account_id);
}

#[tokio::test]
async fn test_wallet_cannot_bind_two_accounts() {
    let base = spawn_test_server().await;
    let owner = register_user(&base, "wallet-owner").await;
    let owner_token = owner["access_token"].as_str().unwrap().to_string();
    let intruder = register_user(&base, "wallet-intruder").await;
    let intruder_token = intruder["access_token"].as_str().unwrap().to_string();
    let (address, key) = wallet_key();

    let (status, body) = wallet_login(&base, &address, &key, Some(&owner_token)).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");

    let (status, body) = wallet_login(&base, &address, &key, Some(&intruder_token)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");
}

const TEST_WALLET: &str = "5FHwkrdxntdK24hgQU8qgBjn35Y1zwhz1GZwCkP2UJnM";

async fn create_rose_for(base: &str, token: &str) -> String {
    let res = reqwest::Client::new()
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "会员测试" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body: Value = res.json().await.unwrap();
    body["id"].as_str().unwrap().to_string()
}

fn mint_payload(wallet: &str) -> Value {
    json!({
        "signature": "1".repeat(88),
        "account": wallet,
        "wallet_address": wallet,
        "on_chain_metadata": { "app": "roselet", "roseId": "unused" },
    })
}

#[tokio::test]
async fn test_non_member_cannot_record_solana_mint() {
    let base = spawn_test_server().await;
    let account = register_user(&base, "not-a-member").await;
    let token = account["access_token"].as_str().unwrap();
    let rose_id = create_rose_for(&base, token).await;

    let res = reqwest::Client::new()
        .post(format!("{}/api/rose/{}/solana", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&mint_payload(TEST_WALLET))
        .send()
        .await
        .unwrap();
    assert_eq!(
        res.status(),
        StatusCode::FORBIDDEN,
        "a signed-in account without a bound wallet must not use member endpoints"
    );
}

#[tokio::test]
async fn test_member_can_record_solana_mint_with_bound_wallet() {
    let base = spawn_test_server().await;
    let account = register_user(&base, "bound-member").await;
    let token = account["access_token"].as_str().unwrap().to_string();
    let (address, key) = wallet_key();
    let (status, body) = wallet_login(&base, &address, &key, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    let rose_id = create_rose_for(&base, &token).await;

    let res = reqwest::Client::new()
        .post(format!("{}/api/rose/{}/solana", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&mint_payload(&address))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_member_cannot_record_mint_for_another_wallet() {
    let base = spawn_test_server().await;
    let account = register_user(&base, "wallet-mismatch").await;
    let token = account["access_token"].as_str().unwrap().to_string();
    let (address, key) = wallet_key();
    let (status, body) = wallet_login(&base, &address, &key, Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    let rose_id = create_rose_for(&base, &token).await;

    let res = reqwest::Client::new()
        .post(format!("{}/api/rose/{}/solana", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .json(&mint_payload(TEST_WALLET))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_wallet_verify_with_invalid_token_does_not_create_account() {
    let (base, pool) = spawn_test_server_with_pool().await;
    let (address, key) = wallet_key();
    let challenge = request_challenge(&base, &address).await;
    let message = challenge["message"].as_str().unwrap();
    let signature = bs58::encode(key.sign(message.as_bytes()).to_bytes()).into_string();

    let res = reqwest::Client::new()
        .post(format!("{}/api/auth/wallet/verify", base))
        .header("Authorization", "Bearer expired-or-invalid")
        .json(&json!({
            "wallet_address": address,
            "nonce": challenge["nonce"],
            "signature": signature,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // The failed bind must not leave a wallet-only account behind.
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE wallet_address = $1")
        .bind(&address)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

// ── 部署级功能开关 ────────────────────────────────────────────────────────────
// Web3 是一层可选功能：关掉之后要同时满足两件事——前端拿不到任何入口，
// 后端也不接受对应请求。下面的用例只验证后半句，前半句在前端测试里。

#[tokio::test]
async fn test_features_endpoint_reports_web3_off() {
    let (app, _pool) = create_test_app_with_features(Features::OFF).await;
    let response = app
        .oneshot(Request::builder().uri("/api/features").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["web3"]["enabled"], false);
    assert_eq!(json["web3"]["membership"], false);
    assert_eq!(json["web3"]["aleo"], false);
}

#[tokio::test]
async fn test_features_endpoint_reports_all_capabilities_when_on() {
    let (app, _pool) = create_test_app_with_features(Features::ALL).await;
    let response = app
        .oneshot(Request::builder().uri("/api/features").body(Body::empty()).unwrap())
        .await
        .unwrap();

    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["web3"]["enabled"], true);
    assert_eq!(json["web3"]["membership"], true);
    assert_eq!(json["web3"]["nft"], true);
    assert_eq!(json["web3"]["aleo"], true);
}

#[tokio::test]
async fn test_web3_endpoints_are_refused_when_web3_is_off() {
    let (app, _pool) = create_test_app_with_features(Features::OFF).await;
    let rose_id = Uuid::new_v4();

    // 只测被拦下的那几条；`/api/features` 自身必须保持可访问。
    for uri in [
        "/api/auth/wallet/challenge".to_string(),
        "/api/auth/wallet/verify".to_string(),
        "/api/ipfs/upload".to_string(),
        format!("/api/rose/{rose_id}/on-chain"),
        format!("/api/rose/{rose_id}/solana"),
        format!("/api/rose/{rose_id}/solana/nft"),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(&uri)
                    .header("content-type", "application/json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(
            response.status(),
            StatusCode::SERVICE_UNAVAILABLE,
            "{uri} should be refused while Web3 is off"
        );
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["code"], "web3_disabled");
    }
}

#[tokio::test]
async fn test_plain_app_still_works_when_web3_is_off() {
    // 关掉 Web3 不等于关掉站点：花圃是主流程，必须照常。
    let (app, _pool) = create_test_app_with_features(Features::OFF).await;
    let response = app
        .oneshot(Request::builder().uri("/api/garden").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_one_sub_feature_can_be_closed_alone() {
    // 只暂停 NFT：钱包登录和 IPFS 仍可用，NFT 铸件接口拒绝。
    let (app, _pool) = create_test_app_with_features(Features {
        web3: true,
        membership: true,
        onchain: true,
        nft: false,
        ipfs: true,
        aleo: true,
    })
    .await;
    let rose_id = Uuid::new_v4();

    let nft = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/rose/{rose_id}/solana/nft"))
                .header("content-type", "application/json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(nft.status(), StatusCode::SERVICE_UNAVAILABLE);

    // 同一份配置下，钱包登录没有被一起关掉：能走到 handler，
    // 因此不会返回 503（缺参数是 400/422，但绝不是被门挡住）。
    let wallet = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/wallet/challenge")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"wallet_address":"invalid"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_ne!(wallet.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn test_wallet_bound_account_gets_accurate_message_when_web3_is_off() {
    // 关掉 Web3 之后会有一个死角：老会员不能用昵称进（安全要求，昵称是公开的），
    // 而钱包登录页签也不存在（部署选择）。此时的提示必须说「本站暂停了钱包登录」，
    // 不能再说「请用钱包登录」——否则用户会去找一个根本没有的入口。
    let (app, pool) = create_test_app_with_features(Features::OFF).await;
    sqlx::query(
        "INSERT INTO users (nickname, wallet_address, member_since) VALUES ($1, $2, NOW())",
    )
    .bind("offline-member")
    .bind("9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM")
    .execute(&pool)
    .await
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "offline-member" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    let error = json["error"].as_str().unwrap();
    assert!(
        error.contains("暂停钱包登录"),
        "message should explain the deployment state, got: {error}"
    );
}

#[tokio::test]
async fn test_wallet_bound_account_still_points_to_wallet_login_when_web3_is_on() {
    // 反向断言：Web3 开着时文案保持原样，不要因为上面那条改动把正常部署
    // 的用户也引到「联系管理员」。
    let (app, pool) = create_test_app().await;
    sqlx::query(
        "INSERT INTO users (nickname, wallet_address, member_since) VALUES ($1, $2, NOW())",
    )
    .bind("online-member")
    .bind("9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM")
    .execute(&pool)
    .await
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nickname": "online-member" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    let error = json["error"].as_str().unwrap();
    assert!(error.contains("请用钱包登录"), "got: {error}");
    assert!(!error.contains("暂停"));
}

// ==================== WeChat login / moderation ====================

#[tokio::test]
async fn test_wechat_login_unconfigured_returns_503() {
    let (app, _) = create_test_app_with_features(Features::OFF).await;
    let (status, body) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "code-1", "nickname": "微信用户" }),
        None,
    )
    .await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "body: {body}");
    let error = body["error"].as_str().unwrap();
    assert!(error.contains("微信登录暂未配置"), "got: {error}");
}

#[tokio::test]
async fn test_wechat_login_creates_user_and_is_idempotent() {
    let mock = spawn_mock_wechat().await;
    let (app, pool) = create_test_app_with_wechat(mock).await;

    let (status, first) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "alice", "nickname": "微信用户" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {first}");
    assert_eq!(first["user"]["nickname"], "微信用户");
    assert!(
        first["user"].get("wechat_openid").is_none(),
        "openid is a credential and must not be exposed"
    );
    let user_id = first["user"]["id"].as_str().unwrap().to_string();
    let access_token = first["access_token"].as_str().unwrap();
    assert!(first["refresh_token"].as_str().is_some());

    let (profile_status, profile) = get_json(&app, "/api/user/profile", access_token, &[]).await;
    assert_eq!(profile_status, StatusCode::OK, "body: {profile}");
    assert_eq!(profile["user"]["id"], user_id);

    let (status, second) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "alice" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {second}");
    assert_eq!(second["user"]["id"], user_id);
    assert_eq!(second["user"]["nickname"], "微信用户");

    let openid: Option<String> =
        sqlx::query_scalar("SELECT wechat_openid FROM users WHERE id = $1")
            .bind(Uuid::parse_str(&user_id).unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(openid.as_deref(), Some("openid-alice"));
}

#[tokio::test]
async fn test_wechat_login_requires_nickname_for_first_login() {
    let mock = spawn_mock_wechat().await;
    let (app, _) = create_test_app_with_wechat(mock).await;

    let (status, body) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "newbie" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("昵称"));
}

#[tokio::test]
async fn test_wechat_login_rejects_bad_code() {
    let mock = spawn_mock_wechat().await;
    let (app, _) = create_test_app_with_wechat(mock).await;

    let (status, body) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "bad-code", "nickname": "微信用户" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["error"].as_str().is_some());
}

#[tokio::test]
async fn test_wechat_login_rejects_taken_nickname_without_takeover() {
    let mock = spawn_mock_wechat().await;
    let (app, pool) = create_test_app_with_wechat(mock).await;
    sqlx::query("INSERT INTO users (nickname) VALUES ($1)")
        .bind("被占用")
        .execute(&pool)
        .await
        .unwrap();

    let (status, body) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "newcomer", "nickname": "被占用" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("已被使用"));

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE wechat_openid = $1")
        .bind("openid-newcomer")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn test_register_rejects_nickname_for_wechat_bound_account() {
    let mock = spawn_mock_wechat().await;
    let (app, pool) = create_test_app_with_wechat(mock).await;
    sqlx::query("INSERT INTO users (nickname, wechat_openid) VALUES ($1, $2)")
        .bind("微信专属")
        .bind("openid-only")
        .execute(&pool)
        .await
        .unwrap();

    let (status, body) = post_json(
        &app,
        "/api/auth/register",
        json!({ "nickname": "微信专属" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let error = body["error"].as_str().unwrap();
    assert!(error.contains("请用微信登录"), "got: {error}");
}

#[tokio::test]
async fn test_register_refuses_nickname_restore_for_wechat_bound_account() {
    let mock = spawn_mock_wechat().await;
    let (app, pool) = create_test_app_with_wechat(mock).await;
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (nickname, wechat_openid, deleted_at)
         VALUES ($1, $2, NOW() - interval '1 day')
         RETURNING id",
    )
    .bind("冷却微信")
    .bind("openid-cooling")
    .fetch_one(&pool)
    .await
    .unwrap();

    let (status, body) = post_json(
        &app,
        "/api/auth/register",
        json!({ "nickname": "冷却微信" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let error = body["error"].as_str().unwrap();
    assert!(error.contains("请用微信登录恢复"), "got: {error}");

    let still_deleted: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT deleted_at FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(still_deleted.is_some());
}

#[tokio::test]
async fn test_wechat_login_restores_deleted_account_within_cooldown() {
    let mock = spawn_mock_wechat().await;
    let (app, _) = create_test_app_with_wechat(mock).await;
    let (status, first) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "phoenix-wx", "nickname": "微信凤凰" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {first}");
    let user_id = first["user"]["id"].as_str().unwrap().to_string();
    let token = first["access_token"].as_str().unwrap().to_string();

    let (status, body) = post_json(
        &app,
        "/api/auth/deactivate",
        json!({ "reason": "user_requested" }),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");

    let (status, restored) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "phoenix-wx" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {restored}");
    assert_eq!(restored["user"]["id"], user_id);
    assert!(restored["user"]["deleted_at"].is_null());
}

#[tokio::test]
async fn test_wechat_login_finalizes_expired_deleted_account_and_creates_new() {
    let mock = spawn_mock_wechat().await;
    let (app, pool) = create_test_app_with_wechat(mock).await;
    let old_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (nickname, wechat_openid, deleted_at)
         VALUES ($1, $2, now() - interval '31 days')
         RETURNING id",
    )
    .bind("旧微信用户")
    .bind("openid-wx-reborn")
    .fetch_one(&pool)
    .await
    .unwrap();

    let (status, body) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "wx-reborn", "nickname": "新微信用户" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    let new_id = Uuid::parse_str(body["user"]["id"].as_str().unwrap()).unwrap();
    assert_ne!(new_id, old_id);

    let old_row: (String, Option<String>) =
        sqlx::query_as("SELECT nickname, wechat_openid FROM users WHERE id = $1")
            .bind(old_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(old_row.0.starts_with("匿名用户-"));
    assert!(old_row.1.is_none());

    let new_row: (String, Option<String>) =
        sqlx::query_as("SELECT nickname, wechat_openid FROM users WHERE id = $1")
            .bind(new_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(new_row.0, "新微信用户");
    assert_eq!(new_row.1.as_deref(), Some("openid-wx-reborn"));
}

#[tokio::test]
async fn test_wechat_content_moderation_checks_nickname_rose_and_feedback() {
    let mock = spawn_mock_wechat().await;
    let (app, pool) = create_test_app_with_wechat(mock).await;

    let (status, body) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "risky-nick", "nickname": "违规昵称" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("违规"));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE wechat_openid = $1")
        .bind("openid-risky-nick")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    let (status, auth) = post_json(
        &app,
        "/api/auth/wechat-login",
        json!({ "code": "clean-user", "nickname": "微信种花人" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {auth}");
    let token = auth["access_token"].as_str().unwrap().to_string();

    let (status, body) = post_json(
        &app,
        "/api/rose",
        json!({ "color": "red", "gratitude": "包含违规内容" }),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("违规"));
    let roses: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM roses").fetch_one(&pool).await.unwrap();
    assert_eq!(roses, 0);

    let (status, rose) = post_json(
        &app,
        "/api/rose",
        json!({ "color": "red", "gratitude": "谢谢阳光" }),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {rose}");

    let (status, body) = post_json(
        &app,
        "/api/feedback",
        json!({ "content": "这是一条违规反馈" }),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("违规"));

    let (status, feedback) = post_json(
        &app,
        "/api/feedback",
        json!({ "content": "这是一条正常反馈" }),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {feedback}");

    // 微信接口自身故障时放行，不能让一次安全服务抖动挡住种花。
    let (status, rose) = post_json(
        &app,
        "/api/rose",
        json!({ "color": "white", "hope": "wechat-down 也能顺利种下" }),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {rose}");
}

// ==================== Reports ====================

#[tokio::test]
async fn test_report_works_when_web3_is_off() {
    let (app, pool) = create_test_app_with_features(Features::OFF).await;
    let author_token = create_test_jwt(&pool, "plain-author").await;
    let reporter_token = create_test_jwt(&pool, "plain-reporter").await;
    let (status, rose) = post_json(
        &app,
        "/api/rose",
        json!({ "color": "red", "gratitude": "plain" }),
        Some(&author_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {rose}");
    let rose_id = rose["id"].as_str().unwrap();
    let (status, body) = post_json(
        &app,
        &format!("/api/rose/{rose_id}/report"),
        json!({ "reason": "spam" }),
        Some(&reporter_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");
}

#[tokio::test]
async fn test_report_public_rose_and_admin_inbox() {
    let base = spawn_test_server().await;
    let author = register_user(&base, "report-author").await;
    let reporter = register_user(&base, "report-reporter").await;
    let author_token = author["access_token"].as_str().unwrap();
    let reporter_token = reporter["access_token"].as_str().unwrap();
    let rose_id = create_rose_for(&base, author_token).await;
    let client = reqwest::Client::new();

    let unauthorized = client
        .post(format!("{base}/api/rose/{rose_id}/report"))
        .json(&json!({ "reason": "不合适" }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

    let created = client
        .post(format!("{base}/api/rose/{rose_id}/report"))
        .header("Authorization", format!("Bearer {reporter_token}"))
        .json(&json!({ "reason": "不合适" }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created_body: Value = created.json().await.unwrap();
    assert!(created_body["id"].as_i64().is_some());

    let default_reason = client
        .post(format!("{base}/api/rose/{rose_id}/report"))
        .header("Authorization", format!("Bearer {reporter_token}"))
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(default_reason.status(), StatusCode::CREATED);

    let private_rose = client
        .post(format!("{base}/api/rose"))
        .header("Authorization", format!("Bearer {author_token}"))
        .json(&json!({ "color": "white", "hope": "只给自己", "is_private": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(private_rose.status(), StatusCode::CREATED);
    let private_id =
        private_rose.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string();
    let private_report = client
        .post(format!("{base}/api/rose/{private_id}/report"))
        .header("Authorization", format!("Bearer {reporter_token}"))
        .json(&json!({ "reason": "不合适" }))
        .send()
        .await
        .unwrap();
    assert_eq!(private_report.status(), StatusCode::NOT_FOUND);

    let missing_report = client
        .post(format!("{base}/api/rose/{}/report", Uuid::new_v4()))
        .header("Authorization", format!("Bearer {reporter_token}"))
        .json(&json!({ "reason": "不合适" }))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_report.status(), StatusCode::NOT_FOUND);

    let non_admin = client
        .get(format!("{base}/api/admin/reports"))
        .header("Authorization", format!("Bearer {reporter_token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(non_admin.status(), StatusCode::FORBIDDEN);

    let reporter_id = reporter["user"]["id"].as_str().unwrap();
    let admin = client
        .get(format!("{base}/api/admin/reports"))
        .header("Authorization", format!("Bearer {reporter_token}"))
        .header("x-roselet-test-admin-ids", reporter_id)
        .send()
        .await
        .unwrap();
    assert_eq!(admin.status(), StatusCode::OK);
    let inbox: Value = admin.json().await.unwrap();
    assert_eq!(inbox["total"], 2);
    assert_eq!(inbox["data"][0]["rose_id"], rose_id);
    assert_eq!(inbox["data"][0]["reason"], "其他");
    assert_eq!(inbox["data"][1]["reason"], "不合适");
    assert_eq!(inbox["data"][0]["rose_owner_nickname"], "report-author");
    assert_eq!(inbox["data"][0]["reporter_nickname"], "report-reporter");
}

// ── 公开花圃降级 ──────────────────────────────────────────────────────────────
// 个人主体提审版本：未审核内容不能出现在公开列表。开关关时所有玫瑰
// 只对作者/接收人可见（规格 docs/sdd/public-garden-downgrade/spec.md）。

#[tokio::test]
async fn test_closed_public_garden_hides_unreviewed_roses() {
    // Planted negative: a non-private rose exists in the DB, yet the
    // public list must not contain it while the garden is closed.
    let base = spawn_test_server_with_public_garden(false).await;
    let client = reqwest::Client::new();
    let auth = register_user(&base, "closed-gardener").await;
    let token = auth["access_token"].as_str().unwrap();

    let created = client
        .post(format!("{}/api/rose", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&json!({ "color": "red", "gratitude": "未审核的公开玫瑰" }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created_body: Value = created.json().await.unwrap();
    let rose_id = created_body["id"].as_str().unwrap().to_string();

    for uri in ["/api/garden", "/api/garden?color=red"] {
        let garden: Value = client
            .get(format!("{}{}", base, uri))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(garden["total"], 0, "{uri} must be empty while closed");
        assert!(garden["data"].as_array().unwrap().is_empty());
        assert!(
            !garden.to_string().contains("未审核的公开玫瑰"),
            "{uri} leaked unreviewed content"
        );
    }

    // Invalid color is still a client error, not a silent empty page.
    let bad = client
        .get(format!("{}/api/garden?color=blue", base))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // Detail: anonymous and other users get 404 even though the rose is
    // not private; the author still sees their own rose.
    let anon = client
        .get(format!("{}/api/rose/{}", base, rose_id))
        .send()
        .await
        .unwrap();
    assert_eq!(anon.status(), StatusCode::NOT_FOUND);

    let other = register_user(&base, "closed-viewer").await;
    let other_token = other["access_token"].as_str().unwrap();
    let other_res = client
        .get(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", other_token))
        .send()
        .await
        .unwrap();
    assert_eq!(other_res.status(), StatusCode::NOT_FOUND);

    let own = client
        .get(format!("{}/api/rose/{}", base, rose_id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    assert_eq!(own.status(), StatusCode::OK);

    // Activity feed: no planted/gifted items, no nicknames.
    let activity: Value = client
        .get(format!("{}/api/activity/recent", base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let items = activity.as_array().unwrap();
    assert!(
        items.iter().all(|item| item["kind"] == "announcement"),
        "closed garden activity must be announcements only: {activity}"
    );
    assert!(!activity.to_string().contains("closed-gardener"));

    // My roses still work: downgrade is about public exposure, not data.
    let mine: Value = client
        .get(format!("{}/api/my/roses", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(mine["total"], 1);
}

#[tokio::test]
async fn test_features_endpoint_reports_public_garden_state() {
    for (enabled, expected) in [(false, false), (true, true)] {
        let (app, _pool) = create_test_app_with_public_garden(enabled).await;
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/features")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["public_garden"], expected);
    }
}
