use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// 单个 key 的令牌桶状态。
#[derive(Clone, Copy)]
struct Bucket {
    tokens: f64,
    last_refill: Instant,
    last_seen: Instant,
}

/// 全部桶 + 清理节流时间戳。
struct Buckets {
    map: HashMap<String, Bucket>,
    last_cleanup: Instant,
}

impl Buckets {
    /// 删除超过 idle_timeout 未访问的桶，防止用户可控的 key 无限堆积。
    fn reap(&mut self, idle_timeout: Duration, now: Instant) {
        self.map.retain(|_, bucket| now.duration_since(bucket.last_seen) < idle_timeout);
    }
}

/// per-key 令牌桶限流器。
///
/// 算法借鉴 Tyr Chen `system-texture-lite-code` 的 TokenBucket（懒填充）：
/// 令牌以 `max_requests / window_secs` 的速率持续补充，桶容量 `max_requests`。
/// 相比固定窗口计数器，不会出现窗口交界处瞬间通过两倍流量的问题。
///
/// 针对本项目 per-key 的场景额外做了两处加固：
/// - 空闲 key 定期回收：限流键来自用户输入（昵称 / 钱包地址），若永不清理会无限增长。
/// - 锁中毒恢复：持锁线程 panic 后仍继续服务，不让一条坏路径拖垮所有请求。
#[derive(Clone)]
pub struct RateLimiter {
    buckets: Arc<Mutex<Buckets>>,
    burst: f64,
    refill_rate: f64,
    cleanup_interval: Duration,
    idle_timeout: Duration,
}

impl RateLimiter {
    /// `max_requests` 是窗口内允许的最大次数，`window_secs` 是窗口秒数。
    /// 语义与旧的固定窗口实现一致，调用方无需改动。
    pub fn new(max_requests: u32, window_secs: u64) -> Self {
        // 防御非法配置：0 秒窗口会让补充速率除零。
        let window = window_secs.max(1);
        Self {
            buckets: Arc::new(Mutex::new(Buckets {
                map: HashMap::new(),
                last_cleanup: Instant::now(),
            })),
            burst: f64::from(max_requests),
            refill_rate: f64::from(max_requests) / window as f64,
            // 超大窗口也至少每小时扫一次，避免 key 堆积一整天。
            cleanup_interval: Duration::from_secs(window.min(3600)),
            idle_timeout: Duration::from_secs(window.saturating_mul(2)),
        }
    }

    /// 锁中毒时取回内部数据继续服务：桶状态是自洽的值类型，中毒不会破坏逻辑。
    fn lock(&self) -> MutexGuard<'_, Buckets> {
        self.buckets.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 检查 key 是否允许本次请求；允许则消费一个令牌并返回 true。
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut guard = self.lock();

        // 按窗口节流全表扫描：高频请求下最多每 cleanup_interval 扫一次，
        // 避免攻击者用海量不同 key 把每次 check 都变成 O(n)。
        if now.duration_since(guard.last_cleanup) >= self.cleanup_interval {
            guard.reap(self.idle_timeout, now);
            guard.last_cleanup = now;
        }

        let bucket = guard.map.entry(key.to_string()).or_insert_with(|| Bucket {
            tokens: self.burst,
            last_refill: now,
            last_seen: now,
        });

        // 懒填充：只在访问时按经过时间补充，不需要后台任务。
        let elapsed = now.duration_since(bucket.last_refill).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * self.refill_rate).min(self.burst);
        bucket.last_refill = now;
        bucket.last_seen = now;

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// 当前跟踪的 key 数量（监控 / 测试用）。
    #[cfg(test)]
    fn len(&self) -> usize {
        self.lock().map.len()
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(30, 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allows_within_limit() {
        let limiter = RateLimiter::new(5, 60);
        for _ in 0..5 {
            assert!(limiter.check("test"));
        }
    }

    #[test]
    fn test_blocks_over_limit() {
        let limiter = RateLimiter::new(3, 60);
        assert!(limiter.check("test"));
        assert!(limiter.check("test"));
        assert!(limiter.check("test"));
        assert!(!limiter.check("test"));
    }

    #[test]
    fn test_independent_keys() {
        let limiter = RateLimiter::new(1, 60);
        assert!(limiter.check("user-a"));
        assert!(limiter.check("user-b"));
        assert!(!limiter.check("user-a"));
    }

    #[test]
    fn test_refills_over_time() {
        // 2 次 / 1 秒：用尽后等 600ms 应补回约 1.2 个令牌，可再放行一次。
        let limiter = RateLimiter::new(2, 1);
        assert!(limiter.check("k"));
        assert!(limiter.check("k"));
        assert!(!limiter.check("k"));
        std::thread::sleep(Duration::from_millis(600));
        assert!(limiter.check("k"));
    }

    #[test]
    fn test_tokens_capped_at_burst() {
        // 等待超过一个窗口后，令牌数也不能超过桶容量。
        let limiter = RateLimiter::new(3, 1);
        assert!(limiter.check("k"));
        std::thread::sleep(Duration::from_millis(1100));
        let guard = limiter.lock();
        let bucket = &guard.map["k"];
        assert!(
            bucket.tokens <= 3.0 + f64::EPSILON,
            "tokens {} exceeded burst",
            bucket.tokens
        );
    }

    #[test]
    fn test_reaps_idle_keys() {
        let now = Instant::now();
        let mut buckets = Buckets {
            map: HashMap::new(),
            last_cleanup: now,
        };
        buckets.map.insert(
            "stale".to_string(),
            Bucket {
                tokens: 1.0,
                last_refill: now - Duration::from_secs(10),
                last_seen: now - Duration::from_secs(10),
            },
        );
        buckets.map.insert(
            "fresh".to_string(),
            Bucket {
                tokens: 1.0,
                last_refill: now,
                last_seen: now,
            },
        );
        buckets.reap(Duration::from_secs(5), now);
        assert_eq!(buckets.map.len(), 1);
        assert!(buckets.map.contains_key("fresh"));
    }

    #[test]
    fn test_check_reaps_stale_keys_periodically() {
        // cleanup_interval = 1s，idle_timeout = 2s；等待足够时间后 stale key 应被回收。
        let limiter = RateLimiter::new(2, 1);
        assert!(limiter.check("k"));
        assert_eq!(limiter.len(), 1);
        std::thread::sleep(Duration::from_millis(2300));
        assert!(limiter.check("another"));
        assert_eq!(limiter.len(), 1, "idle key should have been reaped");
    }

    #[test]
    fn test_poisoned_lock_recovers() {
        let limiter = RateLimiter::new(2, 60);
        let clone = limiter.clone();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = clone.buckets.lock().unwrap();
            panic!("simulate a poisoned lock");
        }));
        assert!(result.is_err(), "the simulated panic should be caught");
        // 中毒后仍能正常服务，不会 panic。
        assert!(limiter.check("k"));
        assert!(limiter.check("k"));
        assert!(!limiter.check("k"));
    }

    #[test]
    fn test_zero_quota_never_allows() {
        let limiter = RateLimiter::new(0, 60);
        assert!(!limiter.check("k"));
    }

    #[test]
    fn test_zero_window_does_not_panic() {
        // 0 秒窗口被夹到 1 秒，补充速率不会除零。
        let limiter = RateLimiter::new(2, 0);
        assert!(limiter.check("k"));
        assert!(limiter.check("k"));
        assert!(!limiter.check("k"));
    }
}
