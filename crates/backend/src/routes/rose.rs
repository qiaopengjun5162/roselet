use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth;
use crate::error::AppError;
use crate::models::rose::{CreateRose, Rose, RoseResponse, UpdateRose};
use crate::state::AppState;

pub const DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT: i64 = 10;

/// Who may see a rose's detail. A private rose is always author/recipient
/// only; while the public garden is closed (downgrade, spec:
/// docs/sdd/public-garden-downgrade) every rose is treated the same way,
/// so unreviewed content is never reachable by guessing/sharing an id.
pub fn can_access_rose(
    is_private: bool,
    public_garden_enabled: bool,
    user_id: Option<Uuid>,
    author_id: Option<Uuid>,
    recipient_id: Option<Uuid>,
) -> bool {
    if !is_private && public_garden_enabled {
        return true;
    }
    match user_id {
        Some(uid) => Some(uid) == author_id || Some(uid) == recipient_id,
        None => false,
    }
}

/// New roses are broadcast to online users only while the public garden
/// is open; a private rose is never broadcast.
pub fn should_broadcast(is_private: bool, public_garden_enabled: bool) -> bool {
    !is_private && public_garden_enabled
}

fn private_quota_exceeded_message(limit: i64) -> String {
    format!("本月悄悄种下的机会已用完 ({}/{})", limit, limit)
}

async fn resolve_recipient_user_id(
    pool: &PgPool,
    sender_user_id: Uuid,
    nickname: &str,
) -> Result<Option<Uuid>, AppError> {
    let trimmed = nickname.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let sender_nickname: Option<String> =
        sqlx::query_scalar("SELECT nickname FROM users WHERE id = $1 AND deleted_at IS NULL")
            .bind(sender_user_id)
            .fetch_optional(pool)
            .await?;

    if sender_nickname.as_deref() == Some(trimmed) {
        return Err(AppError::BadRequest(
            "花是送人的哦，送给自己直接种花就好".into(),
        ));
    }

    #[derive(sqlx::FromRow)]
    struct RecipientUser {
        id: Uuid,
        deleted_at: Option<chrono::DateTime<chrono::Utc>>,
    }

    let recipient = sqlx::query_as::<_, RecipientUser>(
        "SELECT id, deleted_at FROM users WHERE nickname = $1 LIMIT 1",
    )
    .bind(trimmed)
    .fetch_optional(pool)
    .await?;

    match recipient {
        Some(RecipientUser {
            id,
            deleted_at: Some(deleted_at),
        }) => {
            if auth::deletion_is_restorable(deleted_at, chrono::Utc::now()) {
                sqlx::query(
                    "UPDATE users
                     SET deleted_at = NULL,
                         deletion_reason = NULL,
                         nickname = $1
                     WHERE id = $2",
                )
                .bind(trimmed)
                .bind(id)
                .execute(pool)
                .await?;
                Ok(Some(id))
            } else {
                auth::finalize_deleted_user(pool, id).await?;
                let created: (Uuid,) =
                    sqlx::query_as("INSERT INTO users (nickname) VALUES ($1) RETURNING id")
                        .bind(trimmed)
                        .fetch_one(pool)
                        .await?;
                Ok(Some(created.0))
            }
        }
        Some(RecipientUser {
            id,
            deleted_at: None,
        }) => Ok(Some(id)),
        None => {
            let created: (Uuid,) =
                sqlx::query_as("INSERT INTO users (nickname) VALUES ($1) RETURNING id")
                    .bind(trimmed)
                    .fetch_one(pool)
                    .await?;
            Ok(Some(created.0))
        }
    }
}

async fn lookup_nickname(pool: &PgPool, user_id: Option<Uuid>) -> Option<String> {
    let uid = user_id?;
    sqlx::query_scalar("SELECT nickname FROM users WHERE id = $1 AND deleted_at IS NULL")
        .bind(uid)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

pub async fn create_rose(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateRose>,
) -> Result<(StatusCode, Json<RoseResponse>), AppError> {
    input.validate().map_err(AppError::BadRequest)?;

    let user_id = match auth::require_active_user_id(&state.pool, &headers, &state.jwt_secret).await
    {
        Ok(user_id) => user_id,
        Err(AppError::Auth(_)) => return Err(AppError::Auth("请先登录再种花".into())),
        Err(other) => return Err(other),
    };

    let rate_key = format!("plant:{}", user_id);
    if !state.rate_limiter.check(&rate_key) {
        return Err(AppError::BadRequest("种花太频繁了，休息一下再来吧".into()));
    }

    if let Some(openid) = auth::user_wechat_openid(&state.pool, user_id).await? {
        let content = [
            input.gratitude.as_deref(),
            input.anxiety.as_deref(),
            input.hope.as_deref(),
            input.recipient_nickname.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
        state.wechat.msg_sec_check(&openid, &content).await?;
    }

    let is_private = input.is_private.unwrap_or(false);
    let has_recipient = input
        .recipient_nickname
        .as_deref()
        .map(|n| !n.trim().is_empty())
        .unwrap_or(false);

    // 私密玫瑰只给自己看；送礼意味着对方也要看到，因此两者互斥。
    if is_private && has_recipient {
        return Err(AppError::BadRequest(
            "私密玫瑰只能留给自己，送礼请保持公开".into(),
        ));
    }

    // 私密是安全感，但仍需要一个温和上限，避免公共资源被无边界占用。
    if is_private {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM roses WHERE user_id = $1 AND is_private = true AND date_trunc('month', created_at) = date_trunc('month', now())",
        )
        .bind(user_id)
        .fetch_one(&state.pool)
        .await?;
        let limit = state.config.private_rose_monthly_limit;
        if count >= limit {
            return Err(AppError::BadRequest(private_quota_exceeded_message(limit)));
        }
    }

    let recipient_user_id = match input.recipient_nickname.as_deref() {
        Some(nickname) => resolve_recipient_user_id(&state.pool, user_id, nickname).await?,
        None => None,
    };

    let rose = sqlx::query_as::<_, Rose>(
        "INSERT INTO roses (color, gratitude, anxiety, hope, user_id, is_private, recipient_nickname, recipient_user_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *",
    )
    .bind(&input.color)
    .bind(&input.gratitude)
    .bind(&input.anxiety)
    .bind(&input.hope)
    .bind(user_id)
    .bind(is_private)
    .bind(input.recipient_nickname.as_deref().map(|n| n.trim()).filter(|n| !n.is_empty()))
    .bind(recipient_user_id)
    .fetch_one(&state.pool)
    .await?;

    let nickname = lookup_nickname(&state.pool, rose.user_id).await;
    let response = RoseResponse::from_rose(rose.clone(), nickname, 0);

    if should_broadcast(is_private, state.config.public_garden_enabled) {
        let _ = state.rose_tx.send(response.clone());
    }

    let pool = state.pool.clone();
    let rose_id = rose.id;
    let color = input.color.clone();
    let gratitude = input.gratitude.clone();
    let anxiety = input.anxiety.clone();
    let hope = input.hope.clone();
    tokio::spawn(async move {
        if let Some(reply) = crate::ai::generate_reply(
            &color,
            gratitude.as_deref(),
            anxiety.as_deref(),
            hope.as_deref(),
        )
        .await
        {
            let _ = sqlx::query("UPDATE roses SET ai_reply = $1 WHERE id = $2")
                .bind(&reply)
                .bind(rose_id)
                .execute(&pool)
                .await;
        }
    });

    Ok((StatusCode::CREATED, Json(response)))
}

pub async fn get_rose(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<RoseResponse>, AppError> {
    let rose = sqlx::query_as::<_, Rose>("SELECT * FROM roses WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(AppError::NotFound)?;

    if rose.is_private || !state.config.public_garden_enabled {
        let user_id = auth::get_active_user_id(&state.pool, &headers, &state.jwt_secret).await?;
        if !can_access_rose(
            rose.is_private,
            state.config.public_garden_enabled,
            user_id,
            rose.user_id,
            rose.recipient_user_id,
        ) {
            return Err(AppError::NotFound);
        }
    }

    let nickname = lookup_nickname(&state.pool, rose.user_id).await;
    let like_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM likes WHERE rose_id = $1")
        .bind(rose.id)
        .fetch_one(&state.pool)
        .await
        .unwrap_or(0);
    Ok(Json(RoseResponse::from_rose(rose, nickname, like_count)))
}

pub async fn update_rose(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(raw_input): Json<serde_json::Value>,
) -> Result<Json<RoseResponse>, AppError> {
    let input: UpdateRose =
        serde_json::from_value(raw_input).map_err(|e| AppError::BadRequest(e.to_string()))?;
    input.validate().map_err(AppError::BadRequest)?;
    let user_id = auth::require_active_user_id(&state.pool, &headers, &state.jwt_secret).await?;

    let existing = sqlx::query_as::<_, Rose>("SELECT * FROM roses WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(AppError::NotFound)?;

    if existing.user_id != Some(user_id) {
        return Err(AppError::Forbidden);
    }

    if input.is_private == Some(true) && input.wants_recipient() {
        return Err(AppError::BadRequest(
            "私密玫瑰只能留给自己，送礼请保持公开".into(),
        ));
    }

    if let Some(recipient_nickname) = input.recipient_target().map_err(AppError::BadRequest)? {
        if existing.is_private {
            return Err(AppError::BadRequest(
                "私密玫瑰只能留给自己，不能再送礼".into(),
            ));
        }
        if existing.recipient_nickname.is_some() {
            return Err(AppError::BadRequest(
                "这朵玫瑰已经送出，不能再修改接收人".into(),
            ));
        }

        if let Some(openid) = auth::user_wechat_openid(&state.pool, user_id).await? {
            state.wechat.msg_sec_check(&openid, recipient_nickname).await?;
        }

        let recipient_user_id =
            resolve_recipient_user_id(&state.pool, user_id, recipient_nickname).await?;

        let rose = sqlx::query_as::<_, Rose>(
            "UPDATE roses
             SET recipient_nickname = $1, recipient_user_id = $2
             WHERE id = $3
             RETURNING *",
        )
        .bind(recipient_nickname)
        .bind(recipient_user_id)
        .bind(id)
        .fetch_one(&state.pool)
        .await?;

        let nickname = lookup_nickname(&state.pool, rose.user_id).await;
        let like_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM likes WHERE rose_id = $1")
            .bind(rose.id)
            .fetch_one(&state.pool)
            .await
            .unwrap_or(0);
        return Ok(Json(RoseResponse::from_rose(rose, nickname, like_count)));
    }

    let target_private = input.target_private().map_err(AppError::BadRequest)?;

    // 已有接收人的玫瑰不能再设为私密，否则会变成“私密礼物”，与“私密=仅自己可见”的语义冲突。
    if target_private && !existing.is_private && existing.recipient_nickname.is_some() {
        return Err(AppError::BadRequest(
            "已送给别人的玫瑰不能再设为私密".into(),
        ));
    }

    if target_private && !existing.is_private {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM roses WHERE user_id = $1 AND is_private = true AND date_trunc('month', created_at) = date_trunc('month', now())",
        )
        .bind(user_id)
        .fetch_one(&state.pool)
        .await?;
        let limit = state.config.private_rose_monthly_limit;
        if count >= limit {
            return Err(AppError::BadRequest(private_quota_exceeded_message(limit)));
        }
    }

    let rose =
        sqlx::query_as::<_, Rose>("UPDATE roses SET is_private = $1 WHERE id = $2 RETURNING *")
            .bind(target_private)
            .bind(id)
            .fetch_one(&state.pool)
            .await?;

    let nickname = lookup_nickname(&state.pool, rose.user_id).await;
    let like_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM likes WHERE rose_id = $1")
        .bind(rose.id)
        .fetch_one(&state.pool)
        .await
        .unwrap_or(0);
    Ok(Json(RoseResponse::from_rose(rose, nickname, like_count)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_can_access_rose_public_garden_open() {
        let author = Uuid::new_v4();
        // Open garden: a non-private rose is public, a private one is not.
        assert!(can_access_rose(false, true, None, Some(author), None));
        assert!(!can_access_rose(true, true, None, Some(author), None));
        assert!(can_access_rose(
            true,
            true,
            Some(author),
            Some(author),
            None
        ));
    }

    #[test]
    fn test_can_access_rose_public_garden_closed_hides_unreviewed() {
        // Planted negative: garden closed, rose itself is not private,
        // yet anonymous/other users must not reach it.
        let author = Uuid::new_v4();
        let recipient = Uuid::new_v4();
        let other = Uuid::new_v4();
        assert!(!can_access_rose(false, false, None, Some(author), None));
        assert!(!can_access_rose(
            false,
            false,
            Some(other),
            Some(author),
            Some(recipient)
        ));
        assert!(can_access_rose(
            false,
            false,
            Some(author),
            Some(author),
            Some(recipient)
        ));
        assert!(can_access_rose(
            false,
            false,
            Some(recipient),
            Some(author),
            Some(recipient)
        ));
    }

    #[test]
    fn test_should_broadcast_only_open_public_garden() {
        assert!(should_broadcast(false, true));
        assert!(!should_broadcast(false, false));
        assert!(!should_broadcast(true, true));
        assert!(!should_broadcast(true, false));
    }

    #[test]
    fn test_private_quota_message_uses_current_limit() {
        assert_eq!(DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT, 10);
        assert_eq!(
            private_quota_exceeded_message(DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT),
            "本月悄悄种下的机会已用完 (10/10)"
        );
    }
}
