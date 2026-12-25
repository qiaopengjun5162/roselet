use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::HeaderValue;
use axum::middleware;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

pub mod ai;
pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod rate_limit;
pub mod routes;
pub mod state;
pub mod wechat;

use state::AppState;

pub fn create_app(state: AppState) -> Router {
    let origins: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|o| o.parse::<HeaderValue>().ok())
        .collect();
    let cors = if origins.is_empty() {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods(Any)
            .allow_headers(Any)
    };

    Router::new()
        .route("/health", get(routes::health::health_check))
        // Capability discovery: what this deployment actually offers. Public
        // and never gated — the login page needs it before sign-in, and the
        // answer itself is the map of what is off.
        .route("/api/features", get(routes::features::get_features))
        .route("/api/auth/register", post(routes::auth::register))
        .route(
            "/api/auth/wechat-login",
            post(routes::wechat_auth::wechat_login),
        )
        .route("/api/auth/refresh", post(routes::auth::refresh))
        .route("/api/auth/logout", post(routes::auth::logout))
        .route(
            "/api/auth/deactivate",
            post(routes::auth::deactivate_account),
        )
        // Wallet login (Sign-In With Solana). `verify` doubles as "bind this
        // wallet to the signed-in account" when a valid bearer token is sent.
        .route(
            "/api/auth/wallet/challenge",
            post(routes::wallet_auth::create_challenge),
        )
        .route("/api/auth/wallet/verify", post(routes::wallet_auth::verify))
        .route("/api/garden", get(routes::garden::get_garden))
        .route(
            "/api/activity/recent",
            get(routes::activity::get_recent_activity),
        )
        .route("/api/rose", post(routes::rose::create_rose))
        .route(
            "/api/rose/{id}",
            get(routes::rose::get_rose).put(routes::rose::update_rose),
        )
        .route(
            "/api/rose/{id}/on-chain",
            get(routes::on_chain::get_mint).post(routes::on_chain::verify_mint),
        )
        .route(
            "/api/rose/{id}/solana",
            get(routes::solana_onchain::get_solana_mint)
                .post(routes::solana_onchain::record_solana_mint),
        )
        // Token-2022 NFT path: verified from chain state (mint account), not
        // from a transaction signature.
        .route(
            "/api/rose/{id}/solana/nft",
            get(routes::solana_nft::get_rose_nft).post(routes::solana_nft::record_rose_nft),
        )
        // Membership image upload: allow up to 6 MiB of multipart body so a
        // 5 MiB image plus form overhead isn't rejected by axum's 2 MiB default.
        .route(
            "/api/ipfs/upload",
            post(routes::ipfs::upload_image).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route("/api/my/roses", get(routes::my::get_my_roses))
        .route("/api/user/profile", get(routes::auth::profile))
        .route("/api/rose/{id}/like", post(routes::like::toggle_like))
        .route("/api/rose/{id}/report", post(routes::report::create_report))
        .route("/api/feedback", post(routes::feedback::submit_feedback))
        .route(
            "/api/admin/feedback",
            get(routes::feedback::list_admin_feedback),
        )
        .route(
            "/api/admin/reports",
            get(routes::report::list_admin_reports),
        )
        .route("/api/stats", get(routes::stats::get_usage_stats))
        .route("/api/ws", get(routes::ws::ws_handler))
        .route("/swagger", get(routes::docs::swagger_ui))
        .route("/api/openapi.json", get(openapi_json))
        // Server-side boundary for optional surfaces. Inside CORS (which is
        // applied below, i.e. outermost) so preflight still succeeds and the
        // browser can read the 503 body instead of an opaque network error.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            routes::features::web3_gate,
        ))
        .layer(cors)
        .with_state(state)
}

async fn openapi_json() -> impl IntoResponse {
    match serde_json::from_str::<serde_json::Value>(include_str!("routes/openapi.json")) {
        Ok(json) => axum::response::Json(json).into_response(),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to parse openapi.json: {}", e),
        )
            .into_response(),
    }
}
