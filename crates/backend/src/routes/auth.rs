use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use chrono::Utc;
use serde::Serialize;
use uuid::Uuid;

use crate::auth;
use crate::config::Features;
use crate::error::AppError;
use crate::models::user::{AuthResponse, DeactivateAccountResponse, RegisterRequest, User};
use crate::state::AppState;

/// 绑过钱包的账号只能走钱包签名，不能用昵称进门。
///
/// 提示语要跟着部署状态走：Web3 收起之后，让用户「切到钱包登录」是在指向一个
/// 不存在的页签。那种情况下要把话说完整——这个账号为什么进不来、现在该找谁。
fn wallet_only_account_error(features: &Features, recovery: bool) -> AppError {
    let wallet_login_open = features.any_enabled() && features.membership;
    if wallet_login_open {
        let message = if recovery {
            "这个账号已绑定钱包，请用钱包登录恢复"
        } else {
            "这个昵称已绑定钱包，请用钱包登录"
        };
        return AppError::Auth(message.into());
    }
    AppError::Auth(
        "这个账号绑定了钱包，但本站正在暂停钱包登录，暂时无法用昵称进入；请联系管理员".into(),
    )
}

/// 绑过微信的账号只能走 `wx.login()` 换 openid，不能用公开昵称进门。
fn wechat_only_account_error(wechat_configured: bool, recovery: bool) -> AppError {
    if wechat_configured {
        let message = if recovery {
            "这个账号已绑定微信，请用微信登录恢复"
        } else {
            "这个昵称已绑定微信，请用微信登录"
        };
        return AppError::Auth(message.into());
    }
    AppError::Auth(
        "这个账号绑定了微信，但本站暂未开启微信登录，暂时无法用昵称进入；请联系管理员".into(),
    )
}

fn hash_passphrase(p: &str) -> String {
    use argon2::{
        Argon2, PasswordHasher, password_hash::SaltString, password_hash::rand_core::OsRng,
    };
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(p.as_bytes(), &salt)
        .expect("Argon2 hashing should not fail")
        .to_string()
}

fn verify_passphrase(p: &str, hash: &str) -> bool {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    PasswordHash::new(hash)
        .ok()
        .and_then(|parsed| Argon2::default().verify_password(p.as_bytes(), &parsed).ok())
        .is_some()
}

pub async fn register(
    State(state): State<AppState>,
    Json(input): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), AppError> {
    input.validate().map_err(AppError::BadRequest)?;

    let nickname = input.nickname.trim().to_string();
    let rate_key = format!("register:{}", nickname);
    if !state.rate_limiter.check(&rate_key) {
        return Err(AppError::BadRequest("请求太频繁，请稍后再试".into()));
    }
    let passphrase = input.passphrase.as_deref().map(|p| p.trim()).filter(|p| !p.is_empty());

    // 查用户是否已存在
    #[derive(sqlx::FromRow)]
    struct UserAuth {
        id: Uuid,
        passphrase_hash: Option<String>,
        deleted_at: Option<chrono::DateTime<Utc>>,
        /// 有的账号绑了钱包。昵称是**公开展示**的（花圃列表里就带着它），
        /// 所以它不能是这类账号的凭证——见下面的两道闸。
        wallet_address: Option<String>,
        /// 微信小程序带来的 openid，同样是一道不能靠昵称越过的门。
        wechat_openid: Option<String>,
    }

    let existing: Option<UserAuth> = sqlx::query_as::<_, UserAuth>(
        "SELECT id, passphrase_hash, deleted_at, wallet_address, wechat_openid FROM users WHERE nickname = $1",
    )
    .bind(&nickname)
    .fetch_optional(&state.pool)
    .await?;

    let user = match existing {
        Some(UserAuth {
            id,
            passphrase_hash,
            deleted_at: Some(deleted_at),
            wallet_address,
            wechat_openid,
        }) => {
            if auth::deletion_is_restorable(deleted_at, Utc::now()) {
                // 冷却期内凭昵称恢复，前提是「昵称曾经是这个人唯一的凭证」。
                // 一旦账号绑了钱包，它就有了更强的凭证：钱包签名。
                // 不设这道闸的话，任何人从花圃里抄一个昵称，就能在冷却期内
                // 接管这个账号——连同它已绑定的会员身份一起。
                if passphrase_hash.is_none() && wallet_address.is_some() {
                    return Err(wallet_only_account_error(&state.config.features, true));
                }
                if passphrase_hash.is_none() && wechat_openid.is_some() {
                    return Err(wechat_only_account_error(
                        state.wechat.is_configured(),
                        true,
                    ));
                }
                if let Some(stored_hash) = passphrase_hash {
                    let is_valid =
                        passphrase.map(|p| verify_passphrase(p, &stored_hash)).unwrap_or(false);
                    if !is_valid {
                        return Err(AppError::Auth(
                            if passphrase.is_some() {
                                "密码错误"
                            } else {
                                "该昵称正在冷却期内，请输入原密码恢复账号"
                            }
                            .into(),
                        ));
                    }
                }

                sqlx::query(
                    "UPDATE users
                     SET deleted_at = NULL,
                         deletion_reason = NULL,
                         nickname = $1
                     WHERE id = $2",
                )
                .bind(&nickname)
                .bind(id)
                .execute(&state.pool)
                .await?;

                sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
                    .bind(id)
                    .fetch_one(&state.pool)
                    .await?
            } else {
                auth::finalize_deleted_user(&state.pool, id).await?;

                let hash = passphrase.map(hash_passphrase);
                sqlx::query_as::<_, User>(
                    "INSERT INTO users (nickname, passphrase_hash) VALUES ($1, $2) RETURNING *",
                )
                .bind(&nickname)
                .bind(&hash)
                .fetch_one(&state.pool)
                .await?
            }
        }
        // 用户存在且有密码 → 必须验证密码（Argon2id 验证）
        Some(UserAuth {
            id,
            passphrase_hash: Some(stored_hash),
            deleted_at: None,
            wallet_address: _,
            wechat_openid: _,
        }) => {
            let is_valid = passphrase.map(|p| verify_passphrase(p, &stored_hash)).unwrap_or(false);
            if !is_valid {
                return Err(AppError::Auth(
                    if passphrase.is_some() {
                        "密码错误"
                    } else {
                        "该昵称已设置密码，请输入密码"
                    }
                    .into(),
                ));
            }
            sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
                .bind(id)
                .fetch_one(&state.pool)
                .await?
        }
        // 用户存在但无密码 → 如果提供了密码就设上，否则直接登录
        //
        // 例外：账号绑过钱包时不再允许「报个昵称就进」。昵称在花圃里是公开的，
        // 而会员身份（链上记录 / NFT / IPFS）挂在钱包上——凭公开昵称换来这些
        // 权限，等于把签名这道门拆了。钱包登录走的是 SIWS 验签，是更强的凭证。
        Some(UserAuth {
            wallet_address: Some(_),
            passphrase_hash: None,
            deleted_at: None,
            ..
        }) => {
            return Err(wallet_only_account_error(&state.config.features, false));
        }
        Some(UserAuth {
            wechat_openid: Some(_),
            passphrase_hash: None,
            deleted_at: None,
            wallet_address: None,
            ..
        }) => {
            return Err(wechat_only_account_error(
                state.wechat.is_configured(),
                false,
            ));
        }
        Some(UserAuth {
            id,
            passphrase_hash: None,
            deleted_at: None,
            wallet_address: None,
            wechat_openid: None,
        }) => {
            if let Some(p) = passphrase {
                sqlx::query("UPDATE users SET passphrase_hash = $1 WHERE id = $2")
                    .bind(hash_passphrase(p))
                    .bind(id)
                    .execute(&state.pool)
                    .await?;
            }
            sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
                .bind(id)
                .fetch_one(&state.pool)
                .await?
        }
        // 新用户
        None => {
            let hash = passphrase.map(hash_passphrase);
            sqlx::query_as::<_, User>(
                "INSERT INTO users (nickname, passphrase_hash) VALUES ($1, $2) RETURNING *",
            )
            .bind(&nickname)
            .bind(&hash)
            .fetch_one(&state.pool)
            .await?
        }
    };

    let access_token = auth::create_access_token(user.id, &user.nickname, &state.jwt_secret)?;
    let refresh_token = auth::create_refresh_token(&state.pool, user.id).await?;

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            access_token,
            refresh_token,
            user,
        }),
    ))
}

#[derive(Debug, Serialize)]
pub struct UserProfile {
    pub user: User,
    pub total_roses: i64,
    pub red_count: i64,
    pub white_count: i64,
    pub yellow_count: i64,
}

pub async fn profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserProfile>, AppError> {
    let user_id = auth::require_active_user_id(&state.pool, &headers, &state.jwt_secret).await?;

    let user =
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1 AND deleted_at IS NULL")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or(AppError::NotFound)?;

    let (total_roses, red_count, white_count, yellow_count) = sqlx::query_as::<_, (i64, i64, i64, i64)>(
        "SELECT COUNT(*), COUNT(*) FILTER (WHERE color = 'red'), COUNT(*) FILTER (WHERE color = 'white'), COUNT(*) FILTER (WHERE color = 'yellow') FROM roses WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(UserProfile {
        user,
        total_roses,
        red_count,
        white_count,
        yellow_count,
    }))
}

#[derive(Debug, serde::Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Serialize)]
pub struct RefreshResponse {
    pub access_token: String,
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(input): Json<RefreshRequest>,
) -> Result<Json<RefreshResponse>, AppError> {
    let user_id = auth::verify_refresh_token(&state.pool, &input.refresh_token)
        .await?
        .ok_or_else(|| AppError::Auth("invalid or expired refresh token".into()))?;

    let user =
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1 AND deleted_at IS NULL")
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or(AppError::NotFound)?;

    let access_token = auth::create_access_token(user.id, &user.nickname, &state.jwt_secret)?;

    Ok(Json(RefreshResponse { access_token }))
}

#[derive(Debug, Serialize)]
pub struct LogoutResponse {
    pub success: bool,
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<LogoutResponse>, AppError> {
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(AppError::Auth("missing or invalid token".into()))?;

    if let Some(user_id) = auth::extract_user_id(&headers, &state.jwt_secret) {
        auth::revoke_refresh_tokens(&state.pool, user_id).await?;
    } else if !auth::revoke_refresh_token_by_value(&state.pool, bearer).await? {
        return Err(AppError::Auth("missing or invalid token".into()));
    }

    Ok(Json(LogoutResponse { success: true }))
}

#[derive(Debug, serde::Deserialize)]
pub struct DeactivateAccountRequest {
    pub reason: Option<String>,
}

pub async fn deactivate_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<DeactivateAccountRequest>,
) -> Result<Json<DeactivateAccountResponse>, AppError> {
    let user_id = auth::require_active_user_id(&state.pool, &headers, &state.jwt_secret).await?;
    let deleted_at = Utc::now();
    let reason = input.reason.as_deref().map(str::trim).filter(|value| !value.is_empty());

    sqlx::query(
        "UPDATE users
         SET deleted_at = $1,
             deletion_reason = $2
         WHERE id = $3",
    )
    .bind(deleted_at)
    .bind(reason)
    .bind(user_id)
    .execute(&state.pool)
    .await?;

    auth::revoke_refresh_tokens(&state.pool, user_id).await?;

    Ok(Json(DeactivateAccountResponse {
        success: true,
        restore_deadline: auth::deletion_restore_deadline(deleted_at),
    }))
}
