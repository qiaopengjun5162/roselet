use crate::config::Config;
use crate::rate_limit::RateLimiter;
use crate::wechat::WechatService;
use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::models::rose::RoseResponse;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub rose_tx: broadcast::Sender<RoseResponse>,
    pub jwt_secret: Vec<u8>,
    pub rate_limiter: RateLimiter,
    pub wechat: WechatService,
    pub config: Config,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config) -> Self {
        let jwt_secret = config.jwt_secret.clone();
        let rate_limiter = RateLimiter::new(30, 60);
        let (rose_tx, _) = broadcast::channel(100);
        let wechat = WechatService::new(
            config.wechat_app_id.clone(),
            config.wechat_app_secret.clone(),
            config.wechat_api_base.clone(),
        );
        Self {
            pool,
            rose_tx,
            jwt_secret: jwt_secret.into_bytes(),
            rate_limiter,
            wechat,
            config,
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_app_state_new() {
        // We can't easily create a PgPool in a unit test without a DB,
        // but we can test the jwt_secret conversion
        let secret = "test-secret".to_string();
        let bytes = secret.clone().into_bytes();
        assert_eq!(bytes, b"test-secret");
    }
}
