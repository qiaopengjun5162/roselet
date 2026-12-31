//! Capability discovery and the Web3 request gate.
//!
//! Two jobs that must stay in one place:
//!
//! 1. `GET /api/features` tells the browser what this deployment actually
//!    offers. The frontend has no build-time knowledge of the flags, so
//!    turning Web3 off is an env change plus a restart — not a rebuild of two
//!    Docker images that could drift out of sync.
//! 2. [`web3_gate`] refuses the matching endpoints server-side. Hiding a button
//!    is presentation; this is the boundary. Without it, "Web3 is off" would
//!    only mean "the UI is polite about it".

use axum::Json;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::json;

use crate::config::Features;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct Web3Capabilities {
    /// Master switch, already folded together with the sub-features: `true`
    /// only when at least one Web3 endpoint is actually reachable. The
    /// frontend can gate on this single field.
    pub enabled: bool,
    pub membership: bool,
    pub onchain: bool,
    pub nft: bool,
    pub ipfs: bool,
    pub aleo: bool,
}

#[derive(Debug, Serialize)]
pub struct FeaturesResponse {
    pub web3: Web3Capabilities,
    /// Whether other people's roses are publicly listed. Default off
    /// (public-garden downgrade); clients must not promise a public
    /// garden while this is false.
    pub public_garden: bool,
}

impl FeaturesResponse {
    fn from_features(features: &Features, public_garden: bool) -> Self {
        let any = features.any_enabled();
        Self {
            web3: Web3Capabilities {
                enabled: any,
                // Individual entries are also ANDed with the master switch so
                // the response never claims a capability the gate would refuse.
                membership: any && features.membership,
                onchain: any && features.onchain,
                nft: any && features.nft,
                ipfs: any && features.ipfs,
                aleo: any && features.aleo,
            },
            public_garden,
        }
    }
}

/// `GET /api/features` — public on purpose: it describes the deployment, not
/// the caller, and the login page needs it before anyone is signed in.
pub async fn get_features(State(state): State<AppState>) -> Json<FeaturesResponse> {
    Json(FeaturesResponse::from_features(
        &state.config.features,
        state.config.public_garden_enabled,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gated {
    Membership,
    Onchain,
    Nft,
    Ipfs,
}

impl Gated {
    fn name(self) -> &'static str {
        match self {
            Gated::Membership => "membership",
            Gated::Onchain => "onchain",
            Gated::Nft => "nft",
            Gated::Ipfs => "ipfs",
        }
    }

    fn enabled_in(self, features: &Features) -> bool {
        if !features.any_enabled() {
            return false;
        }
        match self {
            Gated::Membership => features.membership,
            Gated::Onchain => features.onchain,
            Gated::Nft => features.nft,
            Gated::Ipfs => features.ipfs,
        }
    }
}

/// Match a request path to the capability it needs.
///
/// Suffix matching is used for rose sub-resources because the id sits in the
/// middle (`/api/rose/{id}/solana/nft`). `/api/rose/{id}` and
/// `/api/rose/{id}/like` deliberately match nothing — planting and liking are
/// the plain app and must keep working with Web3 off.
fn required_feature(path: &str) -> Option<Gated> {
    if path.starts_with("/api/auth/wallet/") {
        return Some(Gated::Membership);
    }
    if path.starts_with("/api/ipfs/") {
        return Some(Gated::Ipfs);
    }
    if path.starts_with("/api/rose/") {
        // Longest suffix first: `/solana/nft` also ends with neither `/solana`
        // nor `/on-chain`, but keeping the order explicit avoids a future
        // suffix pair where it would matter.
        if path.ends_with("/solana/nft") {
            return Some(Gated::Nft);
        }
        if path.ends_with("/solana") || path.ends_with("/on-chain") {
            return Some(Gated::Onchain);
        }
    }
    None
}

/// Refuse gated endpoints when the capability is off.
///
/// 503 (not 404) because the route exists in this build — it is intentionally
/// not available on this deployment. That distinction matters when reading
/// logs: a 404 says "wrong URL", a 503 says "turned off here".
pub async fn web3_gate(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if let Some(gated) = required_feature(req.uri().path()) {
        if !gated.enabled_in(&state.config.features) {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "error": "Web3 功能暂未开放",
                    "code": "web3_disabled",
                    "feature": gated.name(),
                })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gates_wallet_login_but_not_nickname_login() {
        assert_eq!(
            required_feature("/api/auth/wallet/challenge"),
            Some(Gated::Membership)
        );
        assert_eq!(
            required_feature("/api/auth/wallet/verify"),
            Some(Gated::Membership)
        );
        assert_eq!(required_feature("/api/auth/register"), None);
        assert_eq!(required_feature("/api/auth/wechat-login"), None);
        assert_eq!(required_feature("/api/auth/refresh"), None);
    }

    #[test]
    fn gates_chain_resources_by_suffix() {
        assert_eq!(
            required_feature("/api/rose/abc/on-chain"),
            Some(Gated::Onchain)
        );
        assert_eq!(
            required_feature("/api/rose/abc/solana"),
            Some(Gated::Onchain)
        );
        assert_eq!(
            required_feature("/api/rose/abc/solana/nft"),
            Some(Gated::Nft)
        );
        assert_eq!(required_feature("/api/ipfs/upload"), Some(Gated::Ipfs));
    }

    #[test]
    fn leaves_the_plain_app_alone() {
        for path in [
            "/health",
            "/api/garden",
            "/api/features",
            "/api/rose",
            "/api/rose/abc",
            "/api/rose/abc/like",
            "/api/rose/abc/report",
            "/api/my/roses",
            "/api/user/profile",
            "/api/feedback",
            "/api/admin/reports",
            "/api/stats",
            "/api/ws",
        ] {
            assert_eq!(required_feature(path), None, "{path} must not be gated");
        }
    }

    #[test]
    fn master_switch_forces_every_sub_feature_off() {
        let all_on = Features {
            web3: true,
            membership: true,
            onchain: true,
            nft: true,
            ipfs: true,
            aleo: true,
        };
        let response = FeaturesResponse::from_features(&all_on, true);
        assert!(response.public_garden);
        assert!(response.web3.enabled);
        assert!(response.web3.membership);
        assert!(response.web3.nft);

        // Sub-features left true on a struct, but the master switch is off:
        // the response must not advertise anything, and the gate must refuse.
        let master_off = Features {
            web3: false,
            ..all_on
        };
        let response = FeaturesResponse::from_features(&master_off, false);
        assert!(!response.public_garden);
        assert!(!response.web3.enabled);
        assert!(!response.web3.membership);
        assert!(!response.web3.ipfs);
        assert!(!Gated::Onchain.enabled_in(&master_off));
    }

    #[test]
    fn a_single_open_sub_feature_keeps_web3_visible() {
        let only_login = Features {
            web3: true,
            membership: true,
            onchain: false,
            nft: false,
            ipfs: false,
            aleo: false,
        };
        let response = FeaturesResponse::from_features(&only_login, false);
        assert!(
            response.web3.enabled,
            "wallet login alone is a usable surface"
        );
        assert!(response.web3.membership);
        assert!(!response.web3.nft);
        assert!(!Gated::Nft.enabled_in(&only_login));
        assert!(Gated::Membership.enabled_in(&only_login));
    }
}
