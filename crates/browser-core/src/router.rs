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

/// Declarative native Webizen world contract discovered from an HTML page's
/// `<canvas id="native-world" data-boot-vibe=... data-boot-q42=... data-hmc-zone=...>` element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeWorldDeclaration {
    pub env_version: Option<String>,
    pub boot_vibe: Option<String>,
    pub boot_q42: Option<String>,
    pub scene: Option<String>,
    pub construct_graph: Option<String>,
    pub construct: Option<String>,
    pub construct_dir: Option<String>,
    pub hmc_zone: Option<String>,
    pub default_spawn: Option<String>,
    pub default_epoch: Option<String>,
    pub place_uri: Option<String>,
}

impl NativeWorldDeclaration {
    pub fn has_world_contract(&self) -> bool {
        self.boot_vibe.is_some()
            || self.boot_q42.is_some()
            || self.scene.is_some()
            || self.hmc_zone.is_some()
            || self.place_uri.is_some()
            || self.construct.is_some()
    }
}

/// Inspects raw HTML for a `<canvas id="native-world" ...>` element declaring native Webizen
/// world boot assets (`data-boot-vibe`, `data-boot-q42`, `data-hmc-zone`, `data-place-uri`, etc.).
pub fn detect_native_world_in_html(html: &str) -> Option<NativeWorldDeclaration> {
    let lower = html.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(rel_start) = lower[search_from..].find("<canvas") {
        let start = search_from + rel_start;
        let rest = &html[start..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let tag_slice = &rest[..tag_end];
        search_from = start + tag_end + 1;

        let id = extract_html_attr(tag_slice, "id");
        if id
            .as_deref()
            .is_some_and(|v| v.eq_ignore_ascii_case("native-world"))
        {
            let decl = NativeWorldDeclaration {
                env_version: extract_html_attr(tag_slice, "data-env-version"),
                boot_vibe: extract_html_attr(tag_slice, "data-boot-vibe"),
                boot_q42: extract_html_attr(tag_slice, "data-boot-q42"),
                scene: extract_html_attr(tag_slice, "data-scene"),
                construct_graph: extract_html_attr(tag_slice, "data-construct-graph"),
                construct: extract_html_attr(tag_slice, "data-construct"),
                construct_dir: extract_html_attr(tag_slice, "data-construct-dir"),
                hmc_zone: extract_html_attr(tag_slice, "data-hmc-zone"),
                default_spawn: extract_html_attr(tag_slice, "data-default-spawn"),
                default_epoch: extract_html_attr(tag_slice, "data-default-epoch"),
                place_uri: extract_html_attr(tag_slice, "data-place-uri"),
            };
            if decl.has_world_contract() {
                return Some(decl);
            }
        }
    }
    None
}

fn extract_html_attr(tag: &str, attr_name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{attr_name}=");
    let mut pos = 0usize;
    while let Some(idx) = lower[pos..].find(&needle) {
        let abs = pos + idx;
        let boundary_ok = abs == 0
            || lower.as_bytes()[abs - 1].is_ascii_whitespace()
            || lower.as_bytes()[abs - 1] == b'<';
        pos = abs + needle.len();
        if !boundary_ok {
            continue;
        }
        let after = tag[pos..].trim_start();
        if let Some(first) = after.as_bytes().first().copied() {
            if first == b'"' || first == b'\'' {
                let quote = first as char;
                if let Some(end) = after[1..].find(quote) {
                    let val = after[1..1 + end].trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            } else {
                let end = after
                    .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                    .unwrap_or(after.len());
                let val = after[..end].trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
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
    #[serde(default)]
    pub native_world: Option<NativeWorldDeclaration>,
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
        self.resolve_with_html(raw_input, content_type, None)
    }

    /// Resolves a URI with optional fetched HTML for declarative `<canvas id="native-world">` discovery.
    pub fn resolve_with_html(
        &self,
        raw_input: &str,
        content_type: Option<&str>,
        html: Option<&str>,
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
                native_world: None,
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
                native_world: None,
            });
        }

        if matches!(scheme.as_str(), "http" | "https" | "file") {
            // Declarative native Webizen world detection from HTML `<canvas id="native-world" ...>`
            // (zero hostname hardcoding: works for webizen.au, localhost, or any custom Webizen host).
            if let Some(decl) = html.and_then(detect_native_world_in_html) {
                return Ok(DualStackRoute {
                    normalized_uri: parsed.to_string(),
                    tab_kind: TabKind::World3D,
                    surface_kind: ViewportSurfaceKind::Webizen3dEtalon,
                    security_badge: SecurityBadge::QualiaHumanCentric,
                    allows_vibescript_host: false,
                    is_solid_resource: false,
                    native_world: Some(decl),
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
                native_world: None,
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
        assert!(route.native_world.is_none());
    }

    #[test]
    fn detects_declarative_native_world_on_any_origin_without_hostname_hardcoding() {
        let router = DualStackRouter::new();
        // Without HTML inspection, even webizen.au starts as standard Web2D until discovered.
        let initial = router.resolve("https://webizen.au/", None).unwrap();
        assert_eq!(initial.tab_kind, TabKind::Web2D);

        // With declarative `<canvas id="native-world" ...>` HTML on ANY host (e.g. 127.0.0.1),
        // it promotes cleanly to native 3D Etalon World viewport.
        let html = r#"<!doctype html><html><body>
            <canvas id="native-world" data-env-version="0.0.3.4+r7"
              data-boot-vibe="/realms/public-construct.vibe"
              data-boot-q42="/data/ewm/realms/public-construct.q42"
              data-hmc-zone="/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc"
              data-place-uri="qualia://construct/webizen/field-studio/riparian-creek"></canvas>
        </body></html>"#;
        let detected = router
            .resolve_with_html("http://127.0.0.1:8080/", Some("text/html"), Some(html))
            .unwrap();
        assert_eq!(detected.tab_kind, TabKind::World3D);
        assert_eq!(detected.surface_kind, ViewportSurfaceKind::Webizen3dEtalon);
        assert!(!detected.allows_vibescript_host);
        let decl = detected.native_world.expect("native world declaration");
        assert_eq!(
            decl.boot_vibe.as_deref(),
            Some("/realms/public-construct.vibe")
        );
        assert_eq!(
            decl.boot_q42.as_deref(),
            Some("/data/ewm/realms/public-construct.q42")
        );
        assert_eq!(
            decl.hmc_zone.as_deref(),
            Some("/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc")
        );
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
