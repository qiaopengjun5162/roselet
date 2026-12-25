pub mod activity;
pub mod auth;
pub mod docs;
pub mod features;
pub mod feedback;
pub mod garden;
pub mod health;
pub mod ipfs;
pub mod like;
pub mod my;
pub mod on_chain;
pub mod report;
pub mod rose;
pub mod solana_nft;
pub mod solana_onchain;
pub mod stats;
pub mod wallet_auth;
pub mod wechat_auth;
pub mod ws;

use std::collections::HashMap;

use sqlx::PgPool;
use uuid::Uuid;

use crate::models::rose::{Rose, RoseResponse};

async fn resolve_nicknames(pool: &PgPool, roses: Vec<Rose>) -> Vec<RoseResponse> {
    let rose_ids: Vec<Uuid> = roses.iter().map(|r| r.id).collect();
    let user_ids: Vec<Uuid> = roses.iter().filter_map(|r| r.user_id).collect();

    let nicknames: HashMap<Uuid, String> = if user_ids.is_empty() {
        HashMap::new()
    } else {
        sqlx::query_as::<_, (Uuid, String)>(
            "SELECT id, nickname FROM users WHERE id = ANY($1) AND deleted_at IS NULL",
        )
        .bind(&user_ids)
        .fetch_all(pool)
        .await
        .ok()
        .map(|rows| rows.into_iter().collect())
        .unwrap_or_default()
    };

    let like_counts: HashMap<Uuid, i64> = if rose_ids.is_empty() {
        HashMap::new()
    } else {
        sqlx::query_as::<_, (Uuid, i64)>(
            "SELECT rose_id, COUNT(*) FROM likes WHERE rose_id = ANY($1) GROUP BY rose_id",
        )
        .bind(&rose_ids)
        .fetch_all(pool)
        .await
        .ok()
        .map(|rows| rows.into_iter().collect())
        .unwrap_or_default()
    };

    roses
        .into_iter()
        .map(|rose| {
            let nickname = rose.user_id.and_then(|uid| nicknames.get(&uid).cloned());
            let like_count = like_counts.get(&rose.id).copied().unwrap_or(0);
            RoseResponse::from_rose(rose, nickname, like_count)
        })
        .collect()
}
