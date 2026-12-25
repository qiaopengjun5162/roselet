//! WeChat mini-program server-side calls.
//!
//! Two responsibilities, both needing the AppSecret and therefore never done
//! in the mini-program:
//!
//! 1. `code2session` — turn a one-time `wx.login()` code into the caller's
//!    openid. The openid is the account credential; a client-supplied openid
//!    would be forgeable, so it is never accepted.
//! 2. `msgSecCheck` — content safety check for public user-generated text.
//!    Only active when credentials are configured. A WeChat API outage fails
//!    open (logged) rather than blocking the whole app; the "risky content"
//!    verdict itself (errcode 87014) always rejects.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::error::AppError;

const REQUEST_TIMEOUT_SECS: u64 = 10;
const RISKY_CONTENT_ERRCODE: i64 = 87014;
const INVALID_TOKEN_ERRCODES: [i64; 2] = [40001, 42001];

#[derive(Clone)]
pub struct WechatService {
    app_id: Option<String>,
    app_secret: Option<String>,
    api_base: String,
    client: reqwest::Client,
    token: Arc<Mutex<Option<CachedToken>>>,
}

#[derive(Clone)]
struct CachedToken {
    value: String,
    expires_at: Instant,
}

#[derive(Debug, Deserialize)]
struct Code2SessionResponse {
    openid: Option<String>,
    #[serde(default)]
    errcode: Option<i64>,
    #[serde(default)]
    errmsg: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AccessTokenResponse {
    access_token: Option<String>,
    expires_in: Option<i64>,
    #[serde(default)]
    errcode: Option<i64>,
    #[serde(default)]
    errmsg: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SecCheckResponse {
    #[serde(default)]
    errcode: i64,
    #[serde(default)]
    errmsg: String,
}

impl WechatService {
    pub fn new(app_id: Option<String>, app_secret: Option<String>, api_base: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            app_id: app_id.filter(|value| !value.trim().is_empty()),
            app_secret: app_secret.filter(|value| !value.trim().is_empty()),
            api_base: api_base.trim_end_matches('/').to_string(),
            client,
            token: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.app_id.is_some() && self.app_secret.is_some()
    }

    /// Exchange a `wx.login()` code for the caller's openid.
    pub async fn code2session(&self, code: &str) -> Result<String, AppError> {
        let (Some(app_id), Some(app_secret)) = (self.app_id.as_deref(), self.app_secret.as_deref())
        else {
            return Err(AppError::ServiceUnavailable("微信登录暂未配置".into()));
        };

        let url = format!("{}/sns/jscode2session", self.api_base);
        let response = self
            .client
            .get(&url)
            .query(&[
                ("appid", app_id),
                ("secret", app_secret),
                ("js_code", code),
                ("grant_type", "authorization_code"),
            ])
            .send()
            .await
            .map_err(|error| {
                // reqwest 的 Display 会带上完整 URL，其中包含 AppSecret / code。
                tracing::warn!(error = %error.without_url(), "wechat code2session request failed");
                AppError::ServiceUnavailable("微信登录暂时不可用，请稍后再试".into())
            })?;

        let body: Code2SessionResponse = response.json().await.map_err(|error| {
            tracing::warn!(%error, "wechat code2session returned invalid json");
            AppError::ServiceUnavailable("微信登录暂时不可用，请稍后再试".into())
        })?;

        if let Some(errcode) = body.errcode.filter(|code| *code != 0) {
            tracing::warn!(errcode, errmsg = ?body.errmsg, "wechat code2session rejected");
            return Err(AppError::Auth("微信登录失败，请重试".into()));
        }

        body.openid
            .filter(|openid| !openid.trim().is_empty())
            .ok_or_else(|| AppError::Auth("微信登录失败，请重试".into()))
    }

    /// Check user-generated content with WeChat's `msgSecCheck` v2.
    ///
    /// Requires an openid because v2 rejects requests without one; callers
    /// without a WeChat identity (Web nickname accounts, anonymous feedback)
    /// skip this and keep their previous behaviour.
    pub async fn msg_sec_check(&self, openid: &str, content: &str) -> Result<(), AppError> {
        if !self.is_configured() || openid.trim().is_empty() || content.trim().is_empty() {
            return Ok(());
        }

        for attempt in 0..2 {
            let Some(token) = self.access_token().await else {
                tracing::warn!("wechat access_token unavailable; skipping content check");
                return Ok(());
            };
            match self.post_sec_check(&token, openid, content).await {
                Ok(0) => return Ok(()),
                Ok(code) if code == RISKY_CONTENT_ERRCODE => {
                    return Err(AppError::BadRequest(
                        "内容含有违规信息，请修改后再试".into(),
                    ));
                }
                Ok(code) if INVALID_TOKEN_ERRCODES.contains(&code) && attempt == 0 => {
                    self.invalidate_token();
                }
                Ok(code) => {
                    tracing::warn!(
                        errcode = code,
                        "wechat msg_sec_check failed; allowing content"
                    );
                    return Ok(());
                }
                Err(error) => {
                    tracing::warn!(%error, "wechat msg_sec_check request failed; allowing content");
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    async fn post_sec_check(
        &self,
        token: &str,
        openid: &str,
        content: &str,
    ) -> Result<i64, String> {
        let url = format!("{}/wxa/msg_sec_check", self.api_base);
        let response = self
            .client
            .post(&url)
            .query(&[("access_token", token)])
            .json(&serde_json::json!({
                "content": content,
                "version": 2,
                "scene": 2,
                "openid": openid,
            }))
            .send()
            .await
            .map_err(|error| error.without_url().to_string())?;
        let body: SecCheckResponse = response.json().await.map_err(|error| error.to_string())?;
        if body.errcode != 0 {
            tracing::debug!(errcode = body.errcode, errmsg = %body.errmsg, "msg_sec_check non-zero");
        }
        Ok(body.errcode)
    }

    async fn access_token(&self) -> Option<String> {
        {
            let guard = self.token.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(cached) = guard.as_ref() {
                if cached.expires_at > Instant::now() {
                    return Some(cached.value.clone());
                }
            }
        }

        let (Some(app_id), Some(app_secret)) = (self.app_id.as_deref(), self.app_secret.as_deref())
        else {
            return None;
        };
        let url = format!("{}/cgi-bin/token", self.api_base);
        let response = self
            .client
            .get(&url)
            .query(&[
                ("grant_type", "client_credential"),
                ("appid", app_id),
                ("secret", app_secret),
            ])
            .send()
            .await
            .ok()?;
        let body: AccessTokenResponse = response.json().await.ok()?;
        if let Some(errcode) = body.errcode.filter(|code| *code != 0) {
            tracing::warn!(errcode, errmsg = ?body.errmsg, "wechat access_token rejected");
            return None;
        }
        let token = body.access_token?;
        let ttl = body.expires_in.unwrap_or(7200).max(60) as u64;
        // Refresh five minutes early so an in-flight check never uses a token
        // that expires mid-request.
        let refresh_after = ttl.saturating_sub(300).max(60);
        let mut guard = self.token.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(CachedToken {
            value: token.clone(),
            expires_at: Instant::now() + Duration::from_secs(refresh_after),
        });
        Some(token)
    }

    fn invalidate_token(&self) {
        let mut guard = self.token.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_requires_both_credentials() {
        let missing_secret = WechatService::new(Some("wx-id".into()), None, "http://x".into());
        assert!(!missing_secret.is_configured());

        let configured = WechatService::new(
            Some("wx-id".into()),
            Some("secret".into()),
            "http://x".into(),
        );
        assert!(configured.is_configured());
    }

    #[tokio::test]
    async fn test_code2session_requires_configuration() {
        let service = WechatService::new(None, None, "http://x".into());
        let error = service.code2session("code").await.unwrap_err();
        assert!(matches!(error, AppError::ServiceUnavailable(_)));
    }

    #[tokio::test]
    async fn test_msg_sec_check_skips_without_credentials() {
        let service = WechatService::new(None, None, "http://x".into());
        assert!(service.msg_sec_check("openid", "内容").await.is_ok());
    }
}
