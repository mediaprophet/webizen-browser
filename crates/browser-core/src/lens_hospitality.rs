// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Multi-lens presentation modes, `serene-hospitality-default` presentation
//! defaults, canonical v1.9 nomenclature labels, and fail-closed dual-stack
//! isolation guards for Webizen Browser.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::router::DualStackRoute;
use crate::tab::{SecurityBadge, TabKind, ViewportSurfaceKind};

/// Canonical landscape scale (`10^2 m`) for Assistive Micro Lens uplift.
pub const MICRO_LENS_MACRO_SCALE_M: f64 = 100.0;
/// Canonical human-scale spatial reference (`1 m`).
pub const MICRO_LENS_DEFAULT_SCALE_M: f64 = 1.0;
/// Canonical micro-organism scale (`10^-3 m`, `hostsMicroOrganism`).
pub const MICRO_LENS_MESO_ORGANISM_SCALE_M: f64 = 1e-3;
/// Canonical cellular sample scale (`10^-6 m`, `hasCellularSample`).
pub const MICRO_LENS_CELLULAR_SCALE_M: f64 = 1e-6;

/// Canonical v1.9 user-facing surface labels.
pub const LABEL_CHARACTERIZED_PLACE: &str = "Characterized Place";
pub const LABEL_CHARACTERIZED_FORM: &str = "Characterized Form";
pub const LABEL_ENGINEERED_TWIN: &str = "Engineered Twin";
pub const LABEL_SPATIAL_LENS: &str = "Spatial Lens";
pub const LABEL_ASSISTIVE_MICRO_LENS: &str = "Assistive Micro Lens";
pub const LABEL_PAGE_LENS: &str = "Page Lens";
pub const LABEL_MAP_LENS: &str = "Map Lens";
pub const LABEL_CHRONICLE: &str = "Chronicle";
pub const LABEL_WEAVE: &str = "Weave";

/// Fail-closed validation and isolation errors for presentation lenses.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum LensError {
    #[error("micro-lens scale must be finite and strictly positive, got {0}")]
    InvalidMicroLensScale(f64),
    #[error("micro-lens uplift blend factor must be finite within [0.0, 1.0], got {0}")]
    InvalidUpliftBlend(f64),
    #[error("dual-stack isolation violation: {surface:?} cannot access {capability:?}")]
    LegacyWebIsolationViolation {
        surface: ViewportSurfaceKind,
        capability: NativeSurfaceCapability,
    },
    #[error("native Qualia/Webizen/Solid route '{uri}' cannot downgrade to legacy compatibility")]
    NativeDowngradeProhibited { uri: String },
}

/// Multi-scale meronymy observation band for the Assistive Micro Lens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MicroLensScaleBand {
    LandscapeMacro,
    StructuralMeso,
    MicroOrganism,
    CellularSample,
}

impl MicroLensScaleBand {
    pub fn from_scale_m(scale_m: f64) -> Result<Self, LensError> {
        let valid = validate_micro_lens_scale(scale_m)?;
        Ok(if valid >= 10.0 {
            Self::LandscapeMacro
        } else if valid >= 1e-2 {
            Self::StructuralMeso
        } else if valid >= 1e-4 {
            Self::MicroOrganism
        } else {
            Self::CellularSample
        })
    }

    pub const fn meronymy_relation(self) -> &'static str {
        match self {
            Self::LandscapeMacro | Self::StructuralMeso => "hasStructuralPart",
            Self::MicroOrganism => "hostsMicroOrganism",
            Self::CellularSample => "hasCellularSample",
        }
    }
}

/// Validates that an Assistive Micro Lens physical scale is finite and strictly `> 0`.
pub fn validate_micro_lens_scale(scale_m: f64) -> Result<f64, LensError> {
    if scale_m.is_finite() && scale_m > 0.0 {
        Ok(scale_m)
    } else {
        Err(LensError::InvalidMicroLensScale(scale_m))
    }
}

/// Smooth logarithmic scale interpolation across `10^2 m -> 10^-3 m -> 10^-6 m`.
pub fn interpolate_micro_lens_scale_m(
    from_scale_m: f64,
    to_scale_m: f64,
    blend_t: f64,
) -> Result<f64, LensError> {
    let from = validate_micro_lens_scale(from_scale_m)?;
    let to = validate_micro_lens_scale(to_scale_m)?;
    if !blend_t.is_finite() || !(0.0..=1.0).contains(&blend_t) {
        return Err(LensError::InvalidUpliftBlend(blend_t));
    }
    let interpolated = (from.ln() + (to.ln() - from.ln()) * blend_t).exp();
    validate_micro_lens_scale(interpolated)
}

/// One-click presentation lens for a browser tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum PresentationLens {
    SpatialLens {
        micro_lens_active: bool,
        micro_lens_scale_m: f64,
    },
    #[default]
    PageLens,
    MapLens,
}

impl PresentationLens {
    pub const fn spatial() -> Self {
        Self::SpatialLens {
            micro_lens_active: false,
            micro_lens_scale_m: MICRO_LENS_DEFAULT_SCALE_M,
        }
    }

    pub fn assistive_micro_lens(scale_m: f64) -> Result<Self, LensError> {
        Ok(Self::SpatialLens {
            micro_lens_active: true,
            micro_lens_scale_m: validate_micro_lens_scale(scale_m)?,
        })
    }

    pub fn validate(&self) -> Result<(), LensError> {
        if let Self::SpatialLens {
            micro_lens_scale_m, ..
        } = *self
        {
            validate_micro_lens_scale(micro_lens_scale_m)?;
        }
        Ok(())
    }

    /// Performs smooth log-space Assistive Micro Lens uplift toward `target_scale_m`.
    pub fn uplift_micro_lens(&self, target_scale_m: f64, blend_t: f64) -> Result<Self, LensError> {
        let current = match *self {
            Self::SpatialLens {
                micro_lens_scale_m, ..
            } => validate_micro_lens_scale(micro_lens_scale_m)?,
            Self::PageLens | Self::MapLens => MICRO_LENS_MACRO_SCALE_M,
        };
        Ok(Self::SpatialLens {
            micro_lens_active: true,
            micro_lens_scale_m: interpolate_micro_lens_scale_m(current, target_scale_m, blend_t)?,
        })
    }

    pub fn micro_lens_scale_band(&self) -> Option<MicroLensScaleBand> {
        match *self {
            Self::SpatialLens {
                micro_lens_active: true,
                micro_lens_scale_m,
            } => MicroLensScaleBand::from_scale_m(micro_lens_scale_m).ok(),
            _ => None,
        }
    }

    pub const fn label(&self) -> &'static str {
        match *self {
            Self::SpatialLens {
                micro_lens_active: true,
                ..
            } => LABEL_ASSISTIVE_MICRO_LENS,
            Self::SpatialLens {
                micro_lens_active: false,
                ..
            } => LABEL_SPATIAL_LENS,
            Self::PageLens => LABEL_PAGE_LENS,
            Self::MapLens => LABEL_MAP_LENS,
        }
    }
}

/// Calm, non-coercive hospitality presentation profile (`serene-hospitality-default`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HospitalityProfile {
    #[default]
    SereneHospitalityDefault,
    FocusedStudy,
    HighContrastAssistive,
}

impl HospitalityProfile {
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::SereneHospitalityDefault => "serene-hospitality-default",
            Self::FocusedStudy => "focused-study",
            Self::HighContrastAssistive => "high-contrast-assistive",
        }
    }

    pub const fn behavior(self) -> HospitalityBehavior {
        let harding_flash_limit_hz = match self {
            Self::SereneHospitalityDefault => 3.0,
            Self::FocusedStudy | Self::HighContrastAssistive => 2.0,
        };
        HospitalityBehavior {
            autoplay_motion_suppressed: true,
            coercive_prompts_blocked: true,
            unobtrusive_epistemic_badges: true,
            source_whisper_opt_in: true,
            harding_flash_limit_hz,
        }
    }
}

/// Normative behavioral guarantees derived from the active `HospitalityProfile`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HospitalityBehavior {
    pub autoplay_motion_suppressed: bool,
    pub coercive_prompts_blocked: bool,
    pub unobtrusive_epistemic_badges: bool,
    pub source_whisper_opt_in: bool,
    pub harding_flash_limit_hz: f32,
}

/// Native Qualia/Webizen capabilities strictly withheld from legacy `http://`/`https://` tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NativeSurfaceCapability {
    SpatialLensViewport,
    MapLensSpatialOverlay,
    AssistiveMicroLensMeronymy,
    LookDevStudioSession,
    SourceWhisperQ42,
}

/// Returns `true` when the tab runs in isolated legacy compatibility mode (`viewport-chora-2d`)
/// and must NEVER access `.q42` `Source Whisper`, `LookDevStudioSession`, or `.hmc` meronymy.
pub fn is_legacy_web_isolated(
    route: &DualStackRoute,
    effective_kind: TabKind,
    effective_surface: ViewportSurfaceKind,
) -> bool {
    if effective_surface == ViewportSurfaceKind::Chora2dEtalon || effective_kind == TabKind::Web2D {
        return true;
    }
    if matches!(
        route.security_badge,
        SecurityBadge::TraditionalTls
            | SecurityBadge::TraditionalInsecure
            | SecurityBadge::SolidPodAuthenticated
    ) {
        return true;
    }
    let lower = route.normalized_uri.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && route.native_world.is_none()
}

/// Returns `true` when the URI belongs to native Qualia/Webizen/Solid ecosystems
/// that must NEVER downgrade to legacy compatibility tabs.
pub fn is_native_non_downgrade_target(normalized_uri: &str) -> bool {
    let lower = normalized_uri.to_ascii_lowercase();
    let base = lower.split(['?', '#']).next().unwrap_or(lower.as_str());
    lower.starts_with("qualia://")
        || lower.starts_with("webizen://")
        || lower.starts_with("sanctuary://")
        || lower.starts_with("solid://")
        || base.ends_with(".10d")
        || base.ends_with(".hmc")
        || base.ends_with(".q42")
        || base.ends_with(".qap")
        || base.ends_with(".vibe")
}

/// Fail-closed guard verifying whether a tab may invoke a native capability.
pub fn guard_native_capability(
    route: &DualStackRoute,
    effective_kind: TabKind,
    effective_surface: ViewportSurfaceKind,
    capability: NativeSurfaceCapability,
) -> Result<(), LensError> {
    if is_legacy_web_isolated(route, effective_kind, effective_surface) {
        return Err(LensError::LegacyWebIsolationViolation {
            surface: effective_surface,
            capability,
        });
    }
    Ok(())
}

/// Fail-closed guard validating a requested `PresentationLens` against dual-stack isolation.
pub fn guard_presentation_lens(
    route: &DualStackRoute,
    effective_kind: TabKind,
    effective_surface: ViewportSurfaceKind,
    lens: PresentationLens,
) -> Result<PresentationLens, LensError> {
    lens.validate()?;
    let required = match lens {
        PresentationLens::PageLens => None,
        PresentationLens::SpatialLens {
            micro_lens_active: true,
            ..
        } => Some(NativeSurfaceCapability::AssistiveMicroLensMeronymy),
        PresentationLens::SpatialLens {
            micro_lens_active: false,
            ..
        } => Some(NativeSurfaceCapability::SpatialLensViewport),
        PresentationLens::MapLens => Some(NativeSurfaceCapability::MapLensSpatialOverlay),
    };
    if let Some(cap) = required {
        guard_native_capability(route, effective_kind, effective_surface, cap)?;
    }
    Ok(lens)
}

/// Canonical default lens for a newly resolved route.
pub fn default_lens_for_route(
    route: &DualStackRoute,
    effective_kind: TabKind,
    effective_surface: ViewportSurfaceKind,
) -> PresentationLens {
    if is_legacy_web_isolated(route, effective_kind, effective_surface) {
        PresentationLens::PageLens
    } else {
        PresentationLens::spatial()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::router::DualStackRouter;

    #[test]
    fn micro_lens_uplift_spans_landscape_to_cellular_and_rejects_invalid_scales() {
        let start = PresentationLens::assistive_micro_lens(MICRO_LENS_MACRO_SCALE_M).unwrap();
        assert_eq!(start.micro_lens_scale_band(), Some(MicroLensScaleBand::LandscapeMacro));
        let meso = start.uplift_micro_lens(MICRO_LENS_MESO_ORGANISM_SCALE_M, 1.0).unwrap();
        assert_eq!(meso.micro_lens_scale_band(), Some(MicroLensScaleBand::MicroOrganism));
        let mid = meso.uplift_micro_lens(MICRO_LENS_CELLULAR_SCALE_M, 0.5).unwrap();
        match mid {
            PresentationLens::SpatialLens { micro_lens_active, micro_lens_scale_m } => {
                assert!(micro_lens_active);
                assert!((micro_lens_scale_m - 3.16227766e-5).abs() < 1e-8);
            }
            other => panic!("expected SpatialLens, got {other:?}"),
        }
        let cellular = meso.uplift_micro_lens(MICRO_LENS_CELLULAR_SCALE_M, 1.0).unwrap();
        assert_eq!(cellular.micro_lens_scale_band(), Some(MicroLensScaleBand::CellularSample));
        assert_eq!(MicroLensScaleBand::CellularSample.meronymy_relation(), "hasCellularSample");

        for bad in [0.0, -1e-3, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(PresentationLens::assistive_micro_lens(bad).is_err());
        }
        for bad_t in [-0.1, 1.1, f64::NAN] {
            assert!(start.uplift_micro_lens(1e-3, bad_t).is_err());
        }
    }

    #[test]
    fn legacy_http_tabs_are_strictly_isolated_from_native_capabilities() {
        let router = DualStackRouter::new();
        let route = router.resolve("https://example.org", None).unwrap();
        assert!(is_legacy_web_isolated(&route, route.tab_kind, route.surface_kind));
        assert_eq!(
            guard_presentation_lens(&route, route.tab_kind, route.surface_kind, PresentationLens::PageLens)
                .unwrap(),
            PresentationLens::PageLens
        );
        for cap in [
            NativeSurfaceCapability::SourceWhisperQ42,
            NativeSurfaceCapability::LookDevStudioSession,
            NativeSurfaceCapability::AssistiveMicroLensMeronymy,
            NativeSurfaceCapability::SpatialLensViewport,
            NativeSurfaceCapability::MapLensSpatialOverlay,
        ] {
            assert!(matches!(
                guard_native_capability(&route, route.tab_kind, route.surface_kind, cap),
                Err(LensError::LegacyWebIsolationViolation { .. })
            ));
        }
        let micro = PresentationLens::assistive_micro_lens(1e-3).unwrap();
        assert!(guard_presentation_lens(&route, route.tab_kind, route.surface_kind, micro).is_err());
    }

    #[test]
    fn serene_hospitality_default_and_native_non_downgrade_hold() {
        let profile = HospitalityProfile::default();
        assert_eq!(profile, HospitalityProfile::SereneHospitalityDefault);
        assert_eq!(profile.identifier(), "serene-hospitality-default");
        let b = profile.behavior();
        assert!(b.autoplay_motion_suppressed && b.coercive_prompts_blocked && b.source_whisper_opt_in);
        assert!(b.harding_flash_limit_hz <= 3.0);

        for uri in [
            "qualia://chora/universe",
            "webizen://places/cotter-bend",
            "sanctuary://vault/home",
            "solid://alice.pod.local/profile/card",
            "qualia://local/place.10d",
            "qualia://local/chronicle.hmc",
            "qualia://local/graph.q42",
            "qualia://local/app.qap",
            "qualia://local/script.vibe",
        ] {
            assert!(is_native_non_downgrade_target(uri), "expected native: {uri}");
        }
        assert!(!is_native_non_downgrade_target("https://example.org/index.html"));
    }
}
