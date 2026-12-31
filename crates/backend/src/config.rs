use std::env;

/// Default Pinata v3 upload endpoint. Override with `PINATA_UPLOAD_URL` if the
/// provider changes its API (the classic endpoint returns `IpfsHash` while v3
/// returns `data.cid`; the upload route accepts both response shapes).
pub const DEFAULT_PINATA_UPLOAD_URL: &str = "https://uploads.pinata.cloud/v3/files";

/// Default WeChat mini-program API host. Overridable for integration tests so
/// code2session / access_token / msgSecCheck never need the real network.
pub const DEFAULT_WECHAT_API_BASE: &str = "https://api.weixin.qq.com";

/// Which optional capabilities this deployment exposes.
///
/// Web3 is one product surface made of several independent pieces (wallet
/// login, on-chain proof, NFT minting, IPFS upload, Aleo vault). Shipping it
/// means shipping five things that each need an RPC endpoint, a contract, a
/// credential or a wallet extension to be present. Keeping them behind one
/// switch lets a deployment run the plain "plant a rose" app with zero Web3
/// surface — no nav entry, no wallet tab, and no reachable endpoint.
///
/// `web3` is the master gate: turning it off forces every sub-feature off,
/// because a half-open surface is worse than a closed one (a visible member
/// button whose endpoints answer 503 is exactly the confusing state this
/// avoids). Individual sub-features can still be closed while the rest stays
/// open — e.g. keep wallet login, pause NFT minting.
///
/// Read once at startup from the environment; changing it needs a restart,
/// which is deliberate: a feature flag that flips mid-process makes the
/// behaviour of an in-flight request depend on timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Features {
    /// Master switch. `false` = this deployment has no Web3 surface at all.
    pub web3: bool,
    /// Wallet login / wallet binding (`/api/auth/wallet/*`).
    pub membership: bool,
    /// On-chain proof of a rose: Solana Memo and the Base memorial contract.
    pub onchain: bool,
    /// Token-2022 rose NFT.
    pub nft: bool,
    /// Image upload to IPFS (`/api/ipfs/upload`).
    pub ipfs: bool,
    /// Aleo private vault (client-side only, but its entry points are UI).
    pub aleo: bool,
}

impl Features {
    /// Default for a deployment that says nothing: **all Web3 off**.
    ///
    /// The plain app (register with a nickname, plant roses, browse the
    /// garden) is the product; Web3 is an optional layer that needs external
    /// infrastructure. Defaulting to off means a fresh checkout or a new
    /// server never accidentally exposes a half-configured chain surface.
    pub const OFF: Self = Self {
        web3: false,
        membership: false,
        onchain: false,
        nft: false,
        ipfs: false,
        aleo: false,
    };

    /// Everything on. Tests use it so the existing Web3 suites keep exercising
    /// the real handlers instead of the gate.
    pub const ALL: Self = Self {
        web3: true,
        membership: true,
        onchain: true,
        nft: true,
        ipfs: true,
        aleo: true,
    };

    pub fn from_env() -> Self {
        let web3 = env_flag("WEB3_ENABLED", false);
        if !web3 {
            return Self::OFF;
        }
        Self {
            web3,
            membership: env_flag("WEB3_MEMBERSHIP", true),
            onchain: env_flag("WEB3_ONCHAIN", true),
            nft: env_flag("WEB3_NFT", true),
            ipfs: env_flag("WEB3_IPFS", true),
            aleo: env_flag("WEB3_ALEO", true),
        }
    }

    /// Whether any Web3 capability is reachable. Used by the request gate and
    /// by `/api/features` so the frontend and backend never disagree.
    pub fn any_enabled(&self) -> bool {
        self.web3 && (self.membership || self.onchain || self.nft || self.ipfs || self.aleo)
    }
}

/// Parse a boolean-ish env var. Accepts the spellings people actually write
/// in `.env` files; anything unrecognised is treated as false rather than
/// silently keeping a feature on.
///
/// An empty value counts as **unset**, not as `false`. Docker Compose injects
/// `KEY=` for `KEY: ${KEY:-}` — without this rule, listing a sub-feature in
/// the compose file would silently overrule its default.
fn env_flag(name: &str, default: bool) -> bool {
    match env::var(name) {
        Ok(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            "" => default,
            other => {
                eprintln!("WARNING: {name}={other:?} is not a boolean, treating as false");
                false
            }
        },
        Err(_) => default,
    }
}

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub jwt_secret: String,
    pub allowed_origins: Vec<String>,
    pub admin_user_ids: Vec<String>,
    pub private_rose_monthly_limit: i64,
    /// Whether the public garden (other people's roses) is exposed.
    ///
    /// Default **off**, fail-closed like the AI reply switch: the
    /// personal-subject mini-program cannot use public-UGC categories,
    /// so unreviewed user content must not appear in a public list.
    /// Off means every rose is visible only to its author/recipient
    /// (garden list empty, detail 404 for others, no activity feed,
    /// no WebSocket broadcast). Spec:
    /// `docs/sdd/public-garden-downgrade/spec.md`.
    pub public_garden_enabled: bool,
    pub base_sepolia_rpc_url: Option<String>,
    pub rose_memorial_contract_address: Option<String>,
    pub solana_rpc_url: Option<String>,
    /// Optional IPFS pinning credential, server-side only (never exposed to
    /// the browser). When unset, image upload returns 503 and users can still
    /// enter a CID manually.
    pub pinata_jwt: Option<String>,
    pub pinata_upload_url: String,
    /// WeChat mini-program AppID / AppSecret. Server-side only; both must be
    /// present or WeChat login stays disabled (503) instead of half-working.
    pub wechat_app_id: Option<String>,
    pub wechat_app_secret: Option<String>,
    pub wechat_api_base: String,
    pub is_production: bool,
    /// Which optional product surfaces are exposed. See [`Features`].
    pub features: Features,
}

impl Config {
    pub fn from_env() -> Self {
        dotenvy::dotenv().ok();
        let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| {
            eprintln!("WARNING: JWT_SECRET not set, using insecure default");
            "roselet-dev-secret".to_string()
        });

        if jwt_secret.len() < 32 {
            eprintln!("WARNING: JWT_SECRET is too short (< 32 bytes), security risk!");
        }

        let is_production = env::var("NODE_ENV").map(|v| v == "production").unwrap_or(false);

        if is_production && jwt_secret == "roselet-dev-secret" {
            panic!(
                "PRODUCTION SAFETY: JWT_SECRET must be set to a strong random value. Do NOT use the default secret in production."
            );
        }

        let allowed_origins = env::var("ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_string())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let admin_user_ids = env::var("ADMIN_USER_IDS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let private_rose_monthly_limit = env::var("PRIVATE_ROSE_MONTHLY_LIMIT")
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|limit| *limit > 0)
            .unwrap_or(crate::routes::rose::DEFAULT_PRIVATE_ROSE_MONTHLY_LIMIT);
        let base_sepolia_rpc_url =
            env::var("BASE_SEPOLIA_RPC_URL").ok().filter(|url| !url.is_empty());
        let rose_memorial_contract_address = env::var("ROSE_MEMORIAL_CONTRACT_ADDRESS")
            .ok()
            .filter(|address| !address.is_empty());
        let solana_rpc_url = env::var("SOLANA_RPC_URL").ok().filter(|url| !url.is_empty());
        let pinata_jwt = env::var("PINATA_JWT").ok().filter(|jwt| !jwt.is_empty());
        let pinata_upload_url = env::var("PINATA_UPLOAD_URL")
            .ok()
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| DEFAULT_PINATA_UPLOAD_URL.to_string());
        let wechat_app_id = env::var("WECHAT_APP_ID")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let wechat_app_secret = env::var("WECHAT_APP_SECRET")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let (wechat_app_id, wechat_app_secret) = match (wechat_app_id, wechat_app_secret) {
            (Some(id), Some(secret)) => (Some(id), Some(secret)),
            (Some(_), None) | (None, Some(_)) => {
                eprintln!(
                    "WARNING: WECHAT_APP_ID and WECHAT_APP_SECRET must be set together; WeChat login stays disabled"
                );
                (None, None)
            }
            (None, None) => (None, None),
        };
        let wechat_api_base = env::var("WECHAT_API_BASE")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_WECHAT_API_BASE.to_string());

        Self {
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://localhost/roselet".to_string()),
            port: env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3001),
            jwt_secret,
            allowed_origins,
            admin_user_ids,
            private_rose_monthly_limit,
            public_garden_enabled: env_flag("PUBLIC_GARDEN_ENABLED", false),
            base_sepolia_rpc_url,
            rose_memorial_contract_address,
            solana_rpc_url,
            pinata_jwt,
            pinata_upload_url,
            wechat_app_id,
            wechat_app_secret,
            wechat_api_base,
            is_production,
            features: Features::from_env(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    // Global env vars are process-wide; serialize env-mutating tests so they
    // don't race each other under `cargo test`'s default multi-threaded runner.
    // Use a poison-tolerant lock: `test_production_rejects_default_jwt` panics
    // (it's a `#[should_panic]` test), which would otherwise poison the mutex
    // and fail the subsequent tests' `.unwrap()`.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn env_lock() -> MutexGuard<'static, ()> {
        match ENV_LOCK.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    #[test]
    fn test_from_env_defaults() {
        let _guard = env_lock();
        std::env::remove_var("DATABASE_URL");
        std::env::remove_var("PORT");
        std::env::remove_var("JWT_SECRET");
        std::env::remove_var("NODE_ENV");
        std::env::remove_var("ALLOWED_ORIGINS");
        std::env::remove_var("ADMIN_USER_IDS");
        std::env::remove_var("PRIVATE_ROSE_MONTHLY_LIMIT");
        std::env::remove_var("PUBLIC_GARDEN_ENABLED");
        std::env::remove_var("BASE_SEPOLIA_RPC_URL");
        std::env::remove_var("ROSE_MEMORIAL_CONTRACT_ADDRESS");
        std::env::remove_var("SOLANA_RPC_URL");
        std::env::remove_var("PINATA_JWT");
        std::env::remove_var("PINATA_UPLOAD_URL");
        std::env::remove_var("WECHAT_APP_ID");
        std::env::remove_var("WECHAT_APP_SECRET");
        std::env::remove_var("WECHAT_API_BASE");
        std::env::remove_var("WEB3_ENABLED");
        std::env::remove_var("WEB3_MEMBERSHIP");
        std::env::remove_var("WEB3_ONCHAIN");
        std::env::remove_var("WEB3_NFT");
        std::env::remove_var("WEB3_IPFS");
        std::env::remove_var("WEB3_ALEO");

        let config = Config::from_env();
        assert_eq!(config.database_url, "postgres://localhost/roselet");
        assert_eq!(config.port, 3001);
        assert_eq!(config.jwt_secret, "roselet-dev-secret");
        assert!(!config.is_production);
        assert!(config.allowed_origins.contains(&"http://localhost:3000".to_string()));
        assert!(config.admin_user_ids.is_empty());
        assert_eq!(config.private_rose_monthly_limit, 10);
        // Silence means the public garden stays closed (fail-closed).
        assert!(!config.public_garden_enabled);
        assert!(config.base_sepolia_rpc_url.is_none());
        assert!(config.rose_memorial_contract_address.is_none());
        assert!(config.solana_rpc_url.is_none());
        assert!(config.pinata_jwt.is_none());
        assert_eq!(config.pinata_upload_url, DEFAULT_PINATA_UPLOAD_URL);
        assert!(config.wechat_app_id.is_none());
        assert!(config.wechat_app_secret.is_none());
        assert_eq!(config.wechat_api_base, DEFAULT_WECHAT_API_BASE);
        // Silence means "no Web3 surface". A deployment has to opt in.
        assert_eq!(config.features, Features::OFF);
    }

    #[test]
    fn test_from_env_custom() {
        let _guard = env_lock();
        std::env::remove_var("WEB3_ENABLED");
        std::env::remove_var("NODE_ENV");
        std::env::set_var("DATABASE_URL", "postgres://custom/testdb");
        std::env::set_var("PORT", "8080");
        std::env::set_var("JWT_SECRET", "my-secret-key-with-sufficient-length-32bytes");
        std::env::set_var("ALLOWED_ORIGINS", "https://roselet.example.com");
        std::env::set_var("ADMIN_USER_IDS", " user-1, user-2 ");
        std::env::set_var("PRIVATE_ROSE_MONTHLY_LIMIT", "15");
        std::env::set_var("PUBLIC_GARDEN_ENABLED", "true");
        std::env::set_var("BASE_SEPOLIA_RPC_URL", "https://sepolia.base.org");
        std::env::set_var(
            "ROSE_MEMORIAL_CONTRACT_ADDRESS",
            "0x0000000000000000000000000000000000000001",
        );
        std::env::set_var("SOLANA_RPC_URL", "https://api.devnet.solana.com");
        std::env::set_var("PINATA_JWT", "test-pinata-jwt");
        std::env::set_var(
            "PINATA_UPLOAD_URL",
            "https://api.pinata.cloud/pinning/pinFileToIPFS",
        );
        std::env::set_var("WECHAT_APP_ID", "wx-test-appid");
        std::env::set_var("WECHAT_APP_SECRET", "wx-test-secret");
        std::env::set_var("WECHAT_API_BASE", "http://127.0.0.1:9999");

        let config = Config::from_env();
        assert_eq!(config.database_url, "postgres://custom/testdb");
        assert_eq!(config.port, 8080);
        assert_eq!(
            config.jwt_secret,
            "my-secret-key-with-sufficient-length-32bytes"
        );
        assert_eq!(config.allowed_origins, vec!["https://roselet.example.com"]);
        assert_eq!(config.admin_user_ids, vec!["user-1", "user-2"]);
        assert_eq!(config.private_rose_monthly_limit, 15);
        assert!(config.public_garden_enabled);
        assert_eq!(
            config.base_sepolia_rpc_url.as_deref(),
            Some("https://sepolia.base.org")
        );
        assert_eq!(
            config.rose_memorial_contract_address.as_deref(),
            Some("0x0000000000000000000000000000000000000001")
        );
        assert_eq!(
            config.solana_rpc_url.as_deref(),
            Some("https://api.devnet.solana.com")
        );
        assert_eq!(config.pinata_jwt.as_deref(), Some("test-pinata-jwt"));
        assert_eq!(
            config.pinata_upload_url,
            "https://api.pinata.cloud/pinning/pinFileToIPFS"
        );
        assert_eq!(config.wechat_app_id.as_deref(), Some("wx-test-appid"));
        assert_eq!(config.wechat_app_secret.as_deref(), Some("wx-test-secret"));
        assert_eq!(config.wechat_api_base, "http://127.0.0.1:9999");

        std::env::remove_var("DATABASE_URL");
        std::env::remove_var("PORT");
        std::env::remove_var("JWT_SECRET");
        std::env::remove_var("ALLOWED_ORIGINS");
        std::env::remove_var("ADMIN_USER_IDS");
        std::env::remove_var("PRIVATE_ROSE_MONTHLY_LIMIT");
        std::env::remove_var("PUBLIC_GARDEN_ENABLED");
        std::env::remove_var("BASE_SEPOLIA_RPC_URL");
        std::env::remove_var("ROSE_MEMORIAL_CONTRACT_ADDRESS");
        std::env::remove_var("SOLANA_RPC_URL");
        std::env::remove_var("PINATA_JWT");
        std::env::remove_var("PINATA_UPLOAD_URL");
        std::env::remove_var("WECHAT_APP_ID");
        std::env::remove_var("WECHAT_APP_SECRET");
        std::env::remove_var("WECHAT_API_BASE");
    }

    #[test]
    fn test_wechat_requires_both_app_id_and_secret() {
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        std::env::set_var("WECHAT_APP_ID", "wx-only-id");
        std::env::remove_var("WECHAT_APP_SECRET");

        let config = Config::from_env();
        assert!(config.wechat_app_id.is_none());
        assert!(config.wechat_app_secret.is_none());

        std::env::remove_var("WECHAT_APP_ID");
    }

    #[test]
    #[should_panic(expected = "JWT_SECRET must be set")]
    fn test_production_rejects_default_jwt() {
        let _guard = env_lock();
        std::env::set_var("NODE_ENV", "production");
        std::env::remove_var("JWT_SECRET");
        let _ = Config::from_env();
        std::env::remove_var("NODE_ENV");
    }

    #[test]
    fn test_web3_master_switch_opens_every_sub_feature() {
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        std::env::set_var("WEB3_ENABLED", "true");
        std::env::remove_var("WEB3_MEMBERSHIP");
        std::env::remove_var("WEB3_ONCHAIN");
        std::env::remove_var("WEB3_NFT");
        std::env::remove_var("WEB3_IPFS");
        std::env::remove_var("WEB3_ALEO");

        let features = Features::from_env();
        assert!(features.web3);
        assert!(features.membership);
        assert!(features.onchain);
        assert!(features.nft);
        assert!(features.ipfs);
        assert!(features.aleo);
        assert!(features.any_enabled());

        std::env::remove_var("WEB3_ENABLED");
    }

    #[test]
    fn test_web3_master_switch_off_forces_sub_features_off() {
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        // Sub-features are asked for, but the master switch is absent: the
        // deployment must stay entirely off rather than expose one door.
        std::env::set_var("WEB3_MEMBERSHIP", "true");
        std::env::set_var("WEB3_NFT", "1");
        std::env::remove_var("WEB3_ENABLED");

        let features = Features::from_env();
        assert_eq!(features, Features::OFF);
        assert!(!features.any_enabled());

        std::env::remove_var("WEB3_MEMBERSHIP");
        std::env::remove_var("WEB3_NFT");
    }

    #[test]
    fn test_web3_partial_rollout_keeps_only_named_features() {
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        std::env::set_var("WEB3_ENABLED", "on");
        std::env::set_var("WEB3_NFT", "false");
        std::env::set_var("WEB3_IPFS", "off");

        let features = Features::from_env();
        assert!(features.web3);
        assert!(
            features.membership,
            "unspecified sub-features follow the master"
        );
        assert!(!features.nft);
        assert!(!features.ipfs);

        std::env::remove_var("WEB3_ENABLED");
        std::env::remove_var("WEB3_NFT");
        std::env::remove_var("WEB3_IPFS");
    }

    #[test]
    fn test_unparseable_flag_is_treated_as_off() {
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        std::env::set_var("WEB3_ENABLED", "maybe");
        assert!(!Features::from_env().web3);
        std::env::remove_var("WEB3_ENABLED");
    }

    #[test]
    fn test_public_garden_invalid_value_stays_closed() {
        // Planted negative: a typo must never open the public garden.
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        for raw in ["maybe", "enabled", "2", ""] {
            std::env::set_var("PUBLIC_GARDEN_ENABLED", raw);
            assert!(
                !Config::from_env().public_garden_enabled,
                "PUBLIC_GARDEN_ENABLED={raw:?} must stay closed"
            );
        }
        std::env::set_var("PUBLIC_GARDEN_ENABLED", " ON ");
        assert!(Config::from_env().public_garden_enabled);
        std::env::remove_var("PUBLIC_GARDEN_ENABLED");
    }

    #[test]
    fn test_empty_flag_means_unset_not_false() {
        // Compose renders `KEY: ${KEY:-}` as an empty string when the operator
        // did not set it. That must not override the sub-feature default, or
        // listing a key in the compose file would silently disable it.
        let _guard = env_lock();
        std::env::remove_var("NODE_ENV");
        std::env::set_var("WEB3_ENABLED", "true");
        std::env::set_var("WEB3_NFT", "");
        let features = Features::from_env();
        assert!(features.web3);
        assert!(features.nft, "empty sub-flag should keep the default (on)");
        std::env::remove_var("WEB3_ENABLED");
        std::env::remove_var("WEB3_NFT");
    }
}
