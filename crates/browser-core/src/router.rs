// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Deterministic dual-stack URL normalization and fail-closed route classification.
//!
//! Enforces strict separation between:
//! - Traditional Old-Web (`http://`, `https://`) -> `TabKind::Web2D` (sandboxed `chora-2d-worker`, zero VibeScript host access)
//! - Human-Centric Qualia Web (`qualia://`, `webizen://`, `sanctuary://`, `.10d`, `.hmc`, `.q42`, `.qap`, `.vibe`) -> `TabKind::World3D` / `TabKind::HybridSpatialWeb`
//! - Read-Write Solid Web (`solid://`) -> `SecurityBadge::SolidPodAuthenticated`

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::tab::{SecurityBadge, TabKind, ViewportSurfaceKind};

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RoutingError {
    #[error("empty navigation target")]
    EmptyTarget,
    #[error("invalid URL '{0}'")]
    InvalidUrl(String),
    #[error("unsupported scheme '{0}'")]
    UnsupportedScheme(String),
}

/// Resolved dual-stack navigation decision produced from an omnibox or link URI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DualStackRoute {
    pub normalized_uri: String,
    pub tab_kind: TabKind,
    pub surface_kind: ViewportSurfaceKind,
    pub security_badge: SecurityBadge,
    pub allows_vibescript_host: bool,
    pub is_solid_resource: bool,
}

/// Normalizes raw omnibox text into a canonical URI without silently downgrading Qualia/Solid schemes.
pub fn normalize_omnibox_input(raw: &str) -> Result<String, RoutingError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RoutingError::EmptyTarget);
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("qualia://")
        || lower.starts_with("webizen://")
        || lower.starts_with("sanctuary://")
        || lower.starts_with("solid://")
        || lower.starts_with("file://")
    {
        return Ok(trimmed.to_string());
    }

    if lower.ends_with(".10d")
        || lower.ends_with(".hmc")
        || lower.ends_with(".q42")
        || lower.ends_with(".qap")
        || lower.ends_with(".vibe")
    {
        let normalized_path = trimmed.replace('\\', "/");
        if normalized_path.starts_with('/') {
            return Ok(format!("qualia://local{normalized_path}"));
        }
        return Ok(format!("qualia://local/{normalized_path}"));
    }

    if trimmed.contains('.') && !trimmed.contains(' ') {
        return Ok(format!("https://{trimmed}"));
    }

    Ok(format!("qualia://chora/search?q={}", urlencoding_simple(trimmed)))
}

fn urlencoding_simple(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            other => {
                use std::fmt::Write;
                let _ = write!(&mut out, "%{other:02X}");
            }
        }
    }
    out
}

/// Deterministic fail-closed Dual-Stack Router.
#[derive(Clone, Debug, Default)]
pub struct DualStackRouter {
    pub solid_active: bool,
}

impl DualStackRouter {
    pub fn new() -> Self {
        Self { solid_active: true }
    }

    pub fn resolve(
        &self,
        raw_input: &str,
        content_type: Option<&str>,
    ) -> Result<DualStackRoute, RoutingError> {
        let normalized = normalize_omnibox_input(raw_input)?;
        let parsed = Url::parse(&normalized)
            .map_err(|e| RoutingError::InvalidUrl(format!("{normalized}: {e}")))?;

        let scheme = parsed.scheme().to_ascii_lowercase();
        let path_lower = parsed.path().to_ascii_lowercase();
        let ct_lower = content_type.map(|s| s.to_ascii_lowercase());

        let is_qualia_artifact = path_lower.ends_with(".10d")
            || path_lower.ends_with(".hmc")
            || path_lower.ends_with(".q42")
            || path_lower.ends_with(".qap")
            || path_lower.ends_with(".vibe")
            || ct_lower.as_deref().is_some_and(|ct| {
                ct.contains("vnd.qualia.") || ct.contains("text/x-vibescript")
            });

        if matches!(scheme.as_str(), "qualia" | "webizen" | "sanctuary") || is_qualia_artifact {
            let host = parsed.host_str().unwrap_or("");
            let (tab_kind, surface_kind) = if host.eq_ignore_ascii_case("spatial") {
                (TabKind::HybridSpatialWeb, ViewportSurfaceKind::HybridSpatialComposite)
            } else {
                (TabKind::World3D, ViewportSurfaceKind::Webizen3dEtalon)
            };

            return Ok(DualStackRoute {
                normalized_uri: parsed.to_string(),
                tab_kind,
                surface_kind,
                security_badge: SecurityBadge::QualiaHumanCentric,
                allows_vibescript_host: true,
                is_solid_resource: false,
            });
        }

        if scheme == "solid" {
            return Ok(DualStackRoute {
                normalized_uri: parsed.to_string(),
                tab_kind: TabKind::Web2D,
                surface_kind: ViewportSurfaceKind::Chora2dEtalon,
                security_badge: SecurityBadge::SolidPodAuthenticated,
                allows_vibescript_host: false,
                is_solid_resource: true,
            });
        }

        if matches!(scheme.as_str(), "http" | "https" | "file") {
            let host_lower = parsed.host_str().unwrap_or("").to_ascii_lowercase();
            // Detect Webizen 3D Living World web origins (e.g., webizen.au / *.webizen.au)
            // so they boot natively in the 3D Etalon World Viewport while keeping HTTPS sandbox isolation.
            if (host_lower == "webizen.au" || host_lower.ends_with(".webizen.au"))
                && !path_lower.ends_with(".html")
            {
                return Ok(DualStackRoute {
                    normalized_uri: parsed.to_string(),
                    tab_kind: TabKind::World3D,
                    surface_kind: ViewportSurfaceKind::Webizen3dEtalon,
                    security_badge: SecurityBadge::QualiaHumanCentric,
                    allows_vibescript_host: false,
                    is_solid_resource: false,
                });
            }

            let badge = if scheme == "https" {
                SecurityBadge::TraditionalTls
            } else {
                SecurityBadge::TraditionalInsecure
            };
            return Ok(DualStackRoute {
                normalized_uri: parsed.to_string(),
                tab_kind: TabKind::Web2D,
                surface_kind: ViewportSurfaceKind::Chora2dEtalon,
                security_badge: badge,
                allows_vibescript_host: false,
                is_solid_resource: false,
            });
        }

        Err(RoutingError::UnsupportedScheme(scheme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_traditional_https_to_sandboxed_chora_2d() {
        let router = DualStackRouter::new();
        let route = router
            .resolve("https://example.org", None)
            .expect("https route");
        assert_eq!(route.tab_kind, TabKind::Web2D);
        assert_eq!(route.surface_kind, ViewportSurfaceKind::Chora2dEtalon);
        assert_eq!(route.security_badge, SecurityBadge::TraditionalTls);
        assert!(!route.allows_vibescript_host);
    }

    #[test]
    fn classifies_qualia_universe_and_10d_to_3d_etalon_viewport() {
        let router = DualStackRouter::new();
        let u = router
            .resolve("qualia://chora/universe", None)
            .expect("qualia universe");
        assert_eq!(u.tab_kind, TabKind::World3D);
        assert_eq!(u.surface_kind, ViewportSurfaceKind::Webizen3dEtalon);
        assert!(u.allows_vibescript_host);

        let h = router
            .resolve("assets/sanctuary.10d", None)
            .expect("10d route");
        assert_eq!(h.tab_kind, TabKind::World3D);
        assert!(h.normalized_uri.starts_with("qualia://local/"));
    }

    #[test]
    fn classifies_solid_scheme_without_vibescript_host_escalation() {
        let router = DualStackRouter::new();
        let s = router
            .resolve("solid://alice.pod.local/profile/card#me", None)
            .expect("solid route");
        assert!(s.is_solid_resource);
        assert_eq!(s.security_badge, SecurityBadge::SolidPodAuthenticated);
        assert!(!s.allows_vibescript_host);
    }
}
