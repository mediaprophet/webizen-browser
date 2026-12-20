// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Dual-stack browser core: unified tab lifecycle (`Web2D`, `World3D`, `Hybrid`),
//! deterministic fail-closed routing, multi-lens presentation & serene hospitality,
//! zero-rebuild live Look-Dev session state, and `M0-M3` epistemic diagnostics.

use serde::{Deserialize, Serialize};

pub mod epistemic_surface;
pub mod lens_hospitality;
pub mod lookdev_session;
pub mod router;
pub mod tab;

pub use epistemic_surface::{
    AssistiveDiagnostic, AssistiveDiagnosticCode, CommonsMaturityTier, DiagnosticSeverity,
    EMPIRICAL_M64_RANGE_HINTS, EpistemicBadge, EpistemicSurfaceError, M64EmpiricalRangeHint,
    PcPaydownAttribution, SourceWhisperAnnotation, SourceWhisperState,
    evaluate_assistive_diagnostics, is_maturity_gate_satisfied,
    validate_spectral_energy_conservation,
};
pub use lens_hospitality::{
    HospitalityBehavior, HospitalityProfile, LABEL_ASSISTIVE_MICRO_LENS, LABEL_CHARACTERIZED_FORM,
    LABEL_CHARACTERIZED_PLACE, LABEL_CHRONICLE, LABEL_ENGINEERED_TWIN, LABEL_MAP_LENS,
    LABEL_PAGE_LENS, LABEL_SPATIAL_LENS, LABEL_WEAVE, LensError, MICRO_LENS_CELLULAR_SCALE_M,
    MICRO_LENS_DEFAULT_SCALE_M, MICRO_LENS_MACRO_SCALE_M, MICRO_LENS_MESO_ORGANISM_SCALE_M,
    MicroLensScaleBand, NativeSurfaceCapability, PresentationLens, default_lens_for_route,
    guard_native_capability, guard_presentation_lens, interpolate_micro_lens_scale_m,
    is_legacy_web_isolated, is_native_non_downgrade_target, validate_micro_lens_scale,
};
pub use lookdev_session::{
    CameraLensParams, DisplayRigSummary, FaunaSensoriumProfile, HardwareTierEmulator,
    LookDevDeltaReceipt, LookDevError, LookDevLiveDelta, LookDevSessionState,
    MaterialDagParamValue, TonemapperCurve,
};
pub use router::{
    DualStackRoute, DualStackRouter, NativeWorldDeclaration, RoutingError,
    detect_native_world_in_html, normalize_omnibox_input,
};
pub use tab::{
    EngineOverride, NavigationEntry, SecurityBadge, TabId, TabKind, TabManager, TabSnapshot,
    TabSurfaceError, ViewportSurfaceKind,
};

/// Serializable browser session state with full `#[serde(default)]` backward compatibility.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub active_tab: Option<TabId>,
    #[serde(default)]
    pub tabs: Vec<TabSnapshot>,
    #[serde(default)]
    pub hospitality_profile: HospitalityProfile,
    #[serde(default)]
    pub default_hardware_tier: HardwareTierEmulator,
}

impl SessionState {
    pub fn from_tab_manager(manager: &TabManager) -> Self {
        Self {
            active_tab: manager.active_tab_id(),
            tabs: manager.snapshots(),
            hospitality_profile: manager.hospitality_profile(),
            default_hardware_tier: manager.default_hardware_tier(),
        }
    }
}

impl TabManager {
    pub fn session_state(&self) -> SessionState {
        SessionState::from_tab_manager(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::value::{MapDeserializer, StrDeserializer};
    use serde::de::{self, Deserialize, IntoDeserializer};

    #[derive(Clone, Debug)]
    enum MiniVal {
        U64(u64),
        Bool(bool),
        Str(&'static str),
        None,
    }

    impl<'de> IntoDeserializer<'de, de::value::Error> for MiniVal {
        type Deserializer = MiniValDe;
        fn into_deserializer(self) -> Self::Deserializer {
            MiniValDe(self)
        }
    }

    struct MiniValDe(MiniVal);

    impl<'de> de::Deserializer<'de> for MiniValDe {
        type Error = de::value::Error;

        fn deserialize_any<V: de::Visitor<'de>>(self, v: V) -> Result<V::Value, Self::Error> {
            match self.0 {
                MiniVal::U64(n) => v.visit_u64(n),
                MiniVal::Bool(b) => v.visit_bool(b),
                MiniVal::Str(s) => v.visit_str(s),
                MiniVal::None => v.visit_none(),
            }
        }

        fn deserialize_newtype_struct<V: de::Visitor<'de>>(
            self,
            _name: &'static str,
            v: V,
        ) -> Result<V::Value, Self::Error> {
            v.visit_newtype_struct(self)
        }

        fn deserialize_option<V: de::Visitor<'de>>(self, v: V) -> Result<V::Value, Self::Error> {
            match self.0 {
                MiniVal::None => v.visit_none(),
                other => v.visit_some(MiniValDe(other)),
            }
        }

        fn deserialize_enum<V: de::Visitor<'de>>(
            self,
            _name: &'static str,
            _variants: &'static [&'static str],
            v: V,
        ) -> Result<V::Value, Self::Error> {
            match self.0 {
                MiniVal::Str(s) => {
                    let sde: StrDeserializer<de::value::Error> = s.into_deserializer();
                    v.visit_enum(sde)
                }
                _ => Err(de::Error::custom("expected enum variant string")),
            }
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf
            unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
        }
    }

    #[test]
    fn legacy_tab_snapshot_and_session_state_deserialize_with_serde_defaults() {
        let legacy_fields = vec![
            ("id", MiniVal::U64(7)),
            ("title", MiniVal::Str("Example")),
            ("uri", MiniVal::Str("https://example.org/")),
            ("kind", MiniVal::Str("Web2D")),
            ("surface_kind", MiniVal::Str("Chora2dEtalon")),
            ("security_badge", MiniVal::Str("TraditionalTls")),
            ("native_world", MiniVal::None),
            ("engine_override", MiniVal::None),
            ("can_go_back", MiniVal::Bool(false)),
            ("can_go_forward", MiniVal::Bool(false)),
            ("loading", MiniVal::Bool(false)),
            ("active", MiniVal::Bool(true)),
        ];
        let snap = TabSnapshot::deserialize(MapDeserializer::new(legacy_fields.into_iter()))
            .expect("legacy TabSnapshot must deserialize cleanly via #[serde(default)]");
        assert_eq!(snap.id, TabId(7));
        assert_eq!(snap.presentation_lens, PresentationLens::PageLens);
        assert_eq!(
            snap.hospitality_profile,
            HospitalityProfile::SereneHospitalityDefault
        );
        assert!(snap.lookdev_session.is_none());
        assert!(snap.epistemic_badge.is_none());
        assert!(!snap.source_whisper.enabled);

        let empty_session: Vec<(&'static str, MiniVal)> = Vec::new();
        let session = SessionState::deserialize(MapDeserializer::new(empty_session.into_iter()))
            .expect("empty SessionState must deserialize cleanly via #[serde(default)]");
        assert_eq!(
            session.hospitality_profile,
            HospitalityProfile::SereneHospitalityDefault
        );
        assert_eq!(session.default_hardware_tier, HardwareTierEmulator::H3Desktop);
        assert!(session.tabs.is_empty());
    }

    #[test]
    fn session_state_captures_dual_stack_tabs_and_hospitality_defaults() {
        let mut mgr = TabManager::new();
        let native = mgr.open_tab("qualia://places/cotter-bend").unwrap();
        let _legacy = mgr.open_tab("https://example.org").unwrap();
        mgr.set_active(native);
        mgr.set_default_hardware_tier(HardwareTierEmulator::H5Cinema)
            .unwrap();

        let state = mgr.session_state();
        assert_eq!(state.active_tab, Some(native));
        assert_eq!(state.tabs.len(), 2);
        assert_eq!(
            state.hospitality_profile,
            HospitalityProfile::SereneHospitalityDefault
        );
        assert_eq!(state.default_hardware_tier, HardwareTierEmulator::H5Cinema);
    }
}
