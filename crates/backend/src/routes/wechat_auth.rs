use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth;
use crate::error::AppError;
use crate::models::user::{AuthResponse, User};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct WechatLoginRequest {
    pub code: String,
    #[serde(default)]
    pub nickname: Option<String>,
}

#[derive(sqlx::FromRow)]
struct WechatAccount {
    id: Uuid,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct NicknameRow {
    id: Uuid,
    deleted_at: Option<DateTime<Utc>>,
}

fn normalize_nickname(raw: &Option<String>) -> Result<String, AppError> {
    let nickname = raw.as_deref().map(str::trim).unwrap_or("");
    if nickname.is_empty() {
        return Err(AppError::BadRequest("首次微信登录需要先取一个昵称".into()));
    }
    if nickname.chars().count() > 50 {
        return Err(AppError::BadRequest("昵称不能超过 50 个字符".into()));
    }
    Ok(nickname.to_string())
}

async fn fetch_user_by_id(pool: &PgPool, id: Uuid) -> Result<User, AppError> {
    sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1 AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(AppError::NotFound)
}

/// A nickname may be reused only once its previous owner's cooldown has
/// elapsed and the old account is anonymised; otherwise it is still someone's
/// credential.
async fn release_expired_nickname(pool: &PgPool, nickname: &str) -> Result<(), AppError> {
    let existing = sqlx::query_as::<_, NicknameRow>(
        "SELECT id, deleted_at FROM users WHERE nickname = $1 LIMIT 1",
    )
    .bind(nickname)
    .fetch_optional(pool)
    .await?;

    match existing {
        Some(row) => match row.deleted_at {
            Some(deleted_at) if !auth::deletion_is_restorable(deleted_at, Utc::now()) => {
                auth::finalize_deleted_user(pool, row.id).await?;
                Ok(())
            }
            _ => Err(AppError::BadRequest("这个昵称已被使用，请换一个".into())),
        },
        None => Ok(()),
    }
}

async fn create_new_wechat_user(
    state: &AppState,
    openid: &str,
    raw_nickname: &Option<String>,
) -> Result<User, AppError> {
    let nickname = normalize_nickname(raw_nickname)?;
    state.wechat.msg_sec_check(openid, &nickname).await?;
    release_expired_nickname(&state.pool, &nickname).await?;

    match sqlx::query_as::<_, User>(
        "INSERT INTO users (nickname, wechat_openid) VALUES ($1, $2) RETURNING *",
    )
    .bind(&nickname)
    .bind(openid)
    .fetch_one(&state.pool)
    .await
    {
        Ok(user) => Ok(user),
        Err(error) if crate::error::is_unique_violation(&error) => {
            // Two first-logins with the same code race here (or a concurrent
            // registration took the nickname). If the openid won, reuse it.
            if let Some(user) =
                sqlx::query_as::<_, User>("SELECT * FROM users WHERE wechat_openid = $1")
                    .bind(openid)
                    .fetch_optional(&state.pool)
                    .await?
            {
                Ok(user)
            } else {
                Err(AppError::BadRequest("这个昵称已被使用，请换一个".into()))
            }
        }
        Err(error) => Err(error.into()),
    }
}

pub async fn wechat_login(
    State(state): State<AppState>,
    Json(input): Json<WechatLoginRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), AppError> {
    let code = input.code.trim();
    if code.is_empty() || code.len() > 512 {
        return Err(AppError::BadRequest("微信登录凭证无效".into()));
    }

    let openid = state.wechat.code2session(code).await?;
    let existing = sqlx::query_as::<_, WechatAccount>(
        "SELECT id, deleted_at FROM users WHERE wechat_openid = $1",
    )
    .bind(&openid)
    .fetch_optional(&state.pool)
    .await?;

    let user = match existing {
        Some(WechatAccount {
            id,
            deleted_at: Some(deleted_at),
        }) if auth::deletion_is_restorable(deleted_at, Utc::now()) => {
            sqlx::query(
                "UPDATE users
                 SET deleted_at = NULL,
                     deletion_reason = NULL
                 WHERE id = $1",
            )
            .bind(id)
            .execute(&state.pool)
            .await?;
            fetch_user_by_id(&state.pool, id).await?
        }
        Some(WechatAccount {
            id,
            deleted_at: Some(_),
        }) => {
            auth::finalize_deleted_user(&state.pool, id).await?;
            create_new_wechat_user(&state, &openid, &input.nickname).await?
        }
        Some(WechatAccount {
            id,
            deleted_at: None,
        }) => fetch_user_by_id(&state.pool, id).await?,
        None => create_new_wechat_user(&state, &openid, &input.nickname).await?,
    };

    let access_token = auth::create_access_token(user.id, &user.nickname, &state.jwt_secret)?;
    let refresh_token = auth::create_refresh_token(&state.pool, user.id).await?;

    Ok((
        StatusCode::OK,
        Json(AuthResponse {
            access_token,
            refresh_token,
            user,
        }),
    ))
}
