//! OpenAI-compatible reply generation.
//!
//! 外部调用的三条硬规则（见 `CLAUDE.md`「外部调用规范」）：
//! 1. 必须有超时，不能让一次种花永久挂住后台任务；
//! 2. 错误必须结构化，不能用 `.ok()?` 把所有失败压成 `None`；
//! 3. 只对可恢复错误做有限重试 + 指数退避，业务错误（400/401）立即失败。

use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;
use tracing::warn;

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ChatMessageContent,
}

#[derive(Debug, Deserialize)]
struct ChatMessageContent {
    content: String,
}

/// 外部 AI 调用的可调参数。从环境变量读取；测试里直接构造，避免进程级
/// 环境变量互相干扰。
#[derive(Debug, Clone)]
pub struct AiClientConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub timeout: Duration,
    /// 总尝试次数（含首次）。限制在 1..=5，避免配置错误导致无限重试。
    pub max_attempts: u32,
    pub backoff: Duration,
}

/// AI 回复显式开关。默认关：个人主体小程序无法申请微信「深度合成」
/// 类目，上线版本必须能整体关掉 AI 生成；非个人主体拿到类目后再开。
/// 只有 `1/true/yes/on`（不分大小写）算开，其余一律关（fail-closed）。
pub fn parse_enabled(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

pub fn enabled() -> bool {
    parse_enabled(std::env::var("AI_REPLY_ENABLED").ok().as_deref())
}

/// 开关关时历史 AI 回复也不下发，避免提审版本仍展示 AI 生成内容。
pub fn visible_reply(reply: Option<String>) -> Option<String> {
    if enabled() { reply } else { None }
}

impl AiClientConfig {
    /// 开关关或没配 `OPENAI_API_KEY` 返回 `None` —— AI 回复是可选增强。
    pub fn from_env() -> Option<Self> {
        if !enabled() {
            return None;
        }
        let api_key = std::env::var("OPENAI_API_KEY").ok()?;
        if api_key.is_empty() {
            return None;
        }
        Some(Self {
            api_key,
            base_url: positive_env("OPENAI_BASE_URL")
                .unwrap_or_else(|| "https://api.openai.com/v1".to_string()),
            model: positive_env("OPENAI_MODEL").unwrap_or_else(|| "gpt-4o-mini".to_string()),
            timeout: Duration::from_secs(
                positive_env("OPENAI_TIMEOUT_SECS")
                    .and_then(|v| v.parse().ok())
                    .filter(|v: &u64| *v > 0)
                    .unwrap_or(10),
            ),
            max_attempts: positive_env("OPENAI_MAX_ATTEMPTS")
                .and_then(|v| v.parse().ok())
                .unwrap_or(2)
                .clamp(1, 5),
            backoff: Duration::from_millis(
                positive_env("OPENAI_BACKOFF_MS").and_then(|v| v.parse().ok()).unwrap_or(300),
            ),
        })
    }
}

fn positive_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// 结构化错误：调用方和日志能区分「没配置」「超时」「上游 500」「返回脏数据」。
#[derive(Debug, Error)]
pub enum AiError {
    #[error("AI 服务未配置")]
    NotConfigured,
    #[error("AI 请求超时")]
    Timeout,
    #[error("AI 服务返回 HTTP {0}")]
    HttpStatus(u16),
    #[error("AI 响应格式错误: {0}")]
    MalformedResponse(String),
    #[error("AI 请求失败: {0}")]
    Transport(String),
    #[error("AI 返回空回复")]
    EmptyReply,
}

impl AiError {
    /// 只有网络抖动、超时、429、5xx 值得重试；4xx 是请求本身的问题。
    fn is_retryable(&self) -> bool {
        match self {
            AiError::Timeout | AiError::Transport(_) => true,
            AiError::HttpStatus(code) => *code == 429 || (*code >= 500 && *code < 600),
            _ => false,
        }
    }
}

/// 第 `retry_index` 次重试的等待时间：base, 2×base, 4×base … 上限 32×base。
fn backoff_for(config: &AiClientConfig, retry_index: u32) -> Duration {
    let exponent = retry_index.saturating_sub(1).min(5);
    let multiplier = 1u32.checked_shl(exponent).unwrap_or(u32::MAX);
    config.backoff.saturating_mul(multiplier)
}

fn build_prompt(
    color: &str,
    gratitude: Option<&str>,
    anxiety: Option<&str>,
    hope: Option<&str>,
) -> String {
    let color_name = match color {
        "red" => "红玫瑰（感恩）",
        "white" => "白玫瑰（纯洁）",
        "yellow" => "黄玫瑰（温暖）",
        _ => "玫瑰",
    };

    let mut parts = Vec::new();
    if let Some(g) = gratitude {
        parts.push(format!("感恩：{}", g));
    }
    if let Some(a) = anxiety {
        parts.push(format!("焦虑：{}", a));
    }
    if let Some(h) = hope {
        parts.push(format!("期待：{}", h));
    }

    format!(
        "用户在社区花圃种下了一朵{}，内容如下：\n{}\n\n请用温暖、真诚的语气回复一段话（50-100字），表达对用户的共鸣和支持。不要重复用户的话，要有新意。用中文回复。",
        color_name,
        parts.join("\n"),
    )
}

/// 把 HTTP 响应体解析成回复文本。单独抽成纯函数，便于不依赖网络地测试。
fn parse_reply_body(body: &str) -> Result<String, AiError> {
    let parsed: ChatResponse =
        serde_json::from_str(body).map_err(|e| AiError::MalformedResponse(e.to_string()))?;
    parsed
        .choices
        .first()
        .map(|c| c.message.content.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or(AiError::EmptyReply)
}

async fn call_once(
    client: &reqwest::Client,
    config: &AiClientConfig,
    prompt: &str,
) -> Result<String, AiError> {
    let response = client
        .post(format!(
            "{}/chat/completions",
            config.base_url.trim_end_matches('/')
        ))
        .header("Authorization", format!("Bearer {}", config.api_key))
        .json(&ChatRequest {
            model: config.model.clone(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens: 200,
        })
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                AiError::Timeout
            } else {
                AiError::Transport(e.to_string())
            }
        })?;

    let status = response.status();
    if !status.is_success() {
        return Err(AiError::HttpStatus(status.as_u16()));
    }

    let body = response.text().await.map_err(|e| AiError::MalformedResponse(e.to_string()))?;
    parse_reply_body(&body)
}

/// 带结构化错误的调用入口。网络/上游不稳定时重试，业务错误立即返回。
pub async fn generate_reply_detailed(
    config: &AiClientConfig,
    color: &str,
    gratitude: Option<&str>,
    anxiety: Option<&str>,
    hope: Option<&str>,
) -> Result<String, AiError> {
    let client = reqwest::Client::builder()
        .timeout(config.timeout)
        .build()
        .map_err(|e| AiError::Transport(e.to_string()))?;

    let prompt = build_prompt(color, gratitude, anxiety, hope);
    let mut last_error = AiError::NotConfigured;

    for attempt in 0..config.max_attempts.max(1) {
        if attempt > 0 {
            tokio::time::sleep(backoff_for(config, attempt)).await;
        }
        match call_once(&client, config, &prompt).await {
            Ok(reply) => return Ok(reply),
            Err(err) => {
                warn!(
                    attempt = attempt + 1,
                    error = %err,
                    "AI reply attempt failed"
                );
                if !err.is_retryable() {
                    return Err(err);
                }
                last_error = err;
            }
        }
    }

    Err(last_error)
}

/// 兼容原有调用点：AI 是可选增强，失败只记日志，不阻断种花。
pub async fn generate_reply(
    color: &str,
    gratitude: Option<&str>,
    anxiety: Option<&str>,
    hope: Option<&str>,
) -> Option<String> {
    let config = AiClientConfig::from_env()?;
    match generate_reply_detailed(&config, color, gratitude, anxiety, hope).await {
        Ok(reply) => Some(reply),
        Err(err) => {
            warn!(error = %err, "AI reply unavailable, leaving rose without reply");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn config(url: &str, max_attempts: u32) -> AiClientConfig {
        AiClientConfig {
            api_key: "test-key".to_string(),
            base_url: url.to_string(),
            model: "test-model".to_string(),
            timeout: Duration::from_secs(2),
            max_attempts,
            backoff: Duration::from_millis(1),
        }
    }

    /// 极简本地 HTTP 服务：按给定顺序回复，返回实际收到的请求数。
    async fn mock_ai(responses: Vec<(u16, &'static str)>) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        tokio::spawn(async move {
            for (status, body) in responses {
                if let Ok((mut socket, _)) = listener.accept().await {
                    seen.fetch_add(1, Ordering::SeqCst);
                    let mut buf = [0u8; 4096];
                    let _ = socket.read(&mut buf).await;
                    let reason = if status == 200 { "OK" } else { "ERR" };
                    let response = format!(
                        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        status,
                        reason,
                        body.len(),
                        body
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                }
            }
        });
        (format!("http://{}", addr), count)
    }

    #[test]
    fn test_ai_reply_switch_defaults_off_and_fails_closed() {
        assert!(!parse_enabled(None));
        assert!(!parse_enabled(Some("")));
        assert!(!parse_enabled(Some("false")));
        assert!(!parse_enabled(Some("maybe")));
        assert!(parse_enabled(Some("true")));
        assert!(parse_enabled(Some(" ON ")));
        assert!(parse_enabled(Some("1")));
    }

    #[test]
    fn test_build_prompt_red_with_gratitude() {
        let prompt = build_prompt("red", Some("感谢家人"), None, None);
        assert!(prompt.contains("红玫瑰（感恩）"));
        assert!(prompt.contains("感恩：感谢家人"));
    }

    #[test]
    fn test_build_prompt_white_with_anxiety() {
        let prompt = build_prompt("white", None, Some("工作压力"), None);
        assert!(prompt.contains("白玫瑰（纯洁）"));
        assert!(prompt.contains("焦虑：工作压力"));
    }

    #[test]
    fn test_build_prompt_yellow_with_hope() {
        let prompt = build_prompt("yellow", None, None, Some("期待旅行"));
        assert!(prompt.contains("黄玫瑰（温暖）"));
        assert!(prompt.contains("期待：期待旅行"));
    }

    #[test]
    fn test_build_prompt_all_fields() {
        let prompt = build_prompt("red", Some("感恩"), Some("焦虑"), Some("期待"));
        assert!(prompt.contains("感恩：感恩"));
        assert!(prompt.contains("焦虑：焦虑"));
        assert!(prompt.contains("期待：期待"));
    }

    #[test]
    fn test_build_prompt_unknown_color() {
        let prompt = build_prompt("blue", Some("test"), None, None);
        assert!(prompt.contains("玫瑰"));
        assert!(!prompt.contains("红玫瑰"));
    }

    #[test]
    fn test_parse_reply_body_trims_whitespace() {
        let body = r#"{"choices":[{"message":{"content":"  温暖的回复  "}}]}"#;
        assert_eq!(parse_reply_body(body).unwrap(), "温暖的回复");
    }

    #[test]
    fn test_parse_reply_body_rejects_empty_and_malformed() {
        assert!(matches!(
            parse_reply_body(r#"{"choices":[]}"#),
            Err(AiError::EmptyReply)
        ));
        assert!(matches!(
            parse_reply_body(r#"{"choices":[{"message":{"content":"  "}}]}"#),
            Err(AiError::EmptyReply)
        ));
        assert!(matches!(
            parse_reply_body("not json"),
            Err(AiError::MalformedResponse(_))
        ));
    }

    #[test]
    fn test_retryable_error_classification() {
        assert!(AiError::Timeout.is_retryable());
        assert!(AiError::Transport("connection reset".into()).is_retryable());
        assert!(AiError::HttpStatus(429).is_retryable());
        assert!(AiError::HttpStatus(500).is_retryable());
        assert!(AiError::HttpStatus(503).is_retryable());
        assert!(!AiError::HttpStatus(400).is_retryable());
        assert!(!AiError::HttpStatus(401).is_retryable());
        assert!(!AiError::MalformedResponse("x".into()).is_retryable());
        assert!(!AiError::EmptyReply.is_retryable());
    }

    #[test]
    fn test_backoff_is_exponential_and_capped() {
        let cfg = config("http://localhost", 5);
        assert_eq!(backoff_for(&cfg, 1), Duration::from_millis(1));
        assert_eq!(backoff_for(&cfg, 2), Duration::from_millis(2));
        assert_eq!(backoff_for(&cfg, 3), Duration::from_millis(4));
        assert_eq!(backoff_for(&cfg, 99), Duration::from_millis(32));
    }

    #[tokio::test]
    async fn test_retries_server_error_then_succeeds() {
        let (url, count) = mock_ai(vec![
            (500, r#"{"error":"upstream"}"#),
            (
                200,
                r#"{"choices":[{"message":{"content":"今天也要好好生活"}}]}"#,
            ),
        ])
        .await;
        let reply = generate_reply_detailed(&config(&url, 2), "red", None, None, None)
            .await
            .unwrap();
        assert_eq!(reply, "今天也要好好生活");
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn test_business_error_is_not_retried() {
        let (url, count) = mock_ai(vec![(401, r#"{"error":"bad key"}"#)]).await;
        let err = generate_reply_detailed(&config(&url, 3), "red", None, None, None)
            .await
            .unwrap_err();
        assert!(matches!(err, AiError::HttpStatus(401)));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_exhausted_retries_return_last_error() {
        let (url, count) = mock_ai(vec![
            (503, r#"{"error":"down"}"#),
            (503, r#"{"error":"down"}"#),
        ])
        .await;
        let err = generate_reply_detailed(&config(&url, 2), "red", None, None, None)
            .await
            .unwrap_err();
        assert!(matches!(err, AiError::HttpStatus(503)));
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn test_timeout_returns_structured_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                tokio::time::sleep(Duration::from_millis(400)).await;
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
            }
        });
        let mut cfg = config(&format!("http://{}", addr), 1);
        cfg.timeout = Duration::from_millis(50);
        let err = generate_reply_detailed(&cfg, "red", None, None, None).await.unwrap_err();
        assert!(matches!(err, AiError::Timeout));
    }
}
