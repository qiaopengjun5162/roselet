use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth;
use crate::error::AppError;
use crate::state::AppState;

const DEFAULT_REPORT_REASON: &str = "其他";

#[derive(Debug, Deserialize)]
pub struct ReportRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ReportResponse {
    pub id: i64,
}

pub async fn create_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(rose_id): Path<Uuid>,
    Json(input): Json<ReportRequest>,
) -> Result<(StatusCode, Json<ReportResponse>), AppError> {
    let reporter_id =
        auth::require_active_user_id(&state.pool, &headers, &state.jwt_secret).await?;

    let rate_key = format!("report:{}", reporter_id);
    if !state.rate_limiter.check(&rate_key) {
        return Err(AppError::BadRequest("举报太频繁，请稍后再试".into()));
    }

    let reason = input
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_REPORT_REASON);
    if reason.chars().count() > 200 {
        return Err(AppError::BadRequest("举报原因不超过 200 字".into()));
    }

    let is_private: Option<bool> = sqlx::query_scalar("SELECT is_private FROM roses WHERE id = $1")
        .bind(rose_id)
        .fetch_optional(&state.pool)
        .await?;
    match is_private {
        Some(false) => {}
        // Private roses are not public content; do not even confirm they exist.
        _ => return Err(AppError::NotFound),
    }

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO rose_reports (rose_id, reporter_id, reason) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(rose_id)
    .bind(reporter_id)
    .bind(reason)
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(ReportResponse { id })))
}

#[derive(Debug, Deserialize)]
pub struct AdminReportQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Debug, sqlx::FromRow)]
struct AdminReportRow {
    id: i64,
    rose_id: Uuid,
    rose_owner_nickname: Option<String>,
    rose_color: String,
    rose_gratitude: Option<String>,
    rose_anxiety: Option<String>,
    rose_hope: Option<String>,
    reporter_id: Uuid,
    reporter_nickname: Option<String>,
    reason: String,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AdminReportItem {
    pub id: i64,
    pub rose_id: Uuid,
    pub rose_owner_nickname: Option<String>,
    pub rose_color: String,
    pub rose_gratitude: Option<String>,
    pub rose_anxiety: Option<String>,
    pub rose_hope: Option<String>,
    pub reporter_id: Uuid,
    pub reporter_nickname: Option<String>,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct AdminReportResponse {
    pub data: Vec<AdminReportItem>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}

pub async fn list_admin_reports(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminReportQuery>,
) -> Result<Json<AdminReportResponse>, AppError> {
    let user_id = auth::require_active_user_id(&state.pool, &headers, &state.jwt_secret).await?;
    if !crate::routes::stats::is_admin_user(user_id, &state, &headers) {
        return Err(AppError::Forbidden);
    }

    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 50);
    let offset = (page - 1) * per_page;

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rose_reports")
        .fetch_one(&state.pool)
        .await?;

    let rows = sqlx::query_as::<_, AdminReportRow>(
        r#"
        SELECT r.id,
               r.rose_id,
               owner.nickname AS rose_owner_nickname,
               rose.color AS rose_color,
               rose.gratitude AS rose_gratitude,
               rose.anxiety AS rose_anxiety,
               rose.hope AS rose_hope,
               r.reporter_id,
               reporter.nickname AS reporter_nickname,
               r.reason,
               r.created_at
        FROM rose_reports r
        JOIN roses rose ON rose.id = r.rose_id
        LEFT JOIN users owner ON owner.id = rose.user_id AND owner.deleted_at IS NULL
        LEFT JOIN users reporter ON reporter.id = r.reporter_id AND reporter.deleted_at IS NULL
        ORDER BY r.created_at DESC, r.id DESC
        LIMIT $1 OFFSET $2
        "#,
    )
    .bind(per_page)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    let total_pages = if total == 0 {
        0
    } else {
        (total + per_page - 1) / per_page
    };

    Ok(Json(AdminReportResponse {
        data: rows
            .into_iter()
            .map(|row| AdminReportItem {
                id: row.id,
                rose_id: row.rose_id,
                rose_owner_nickname: row.rose_owner_nickname,
                rose_color: row.rose_color,
                rose_gratitude: row.rose_gratitude,
                rose_anxiety: row.rose_anxiety,
                rose_hope: row.rose_hope,
                reporter_id: row.reporter_id,
                reporter_nickname: row.reporter_nickname,
                reason: row.reason,
                created_at: row.created_at,
            })
            .collect(),
        total,
        page,
        per_page,
        total_pages,
    }))
}
