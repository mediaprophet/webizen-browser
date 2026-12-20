// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Local-first Personalisation Host backed by `.q42`-compatible semantic bookmark & preference
//! records, `serene-hospitality-default`, multi-lens & hardware-tier preferences, canonical
//! v1.9 Turtle/N3 (`https://ns.civics.au/*`) export, and hot-updatable `.qap` / VibeScript
//! quarantine enforcement (`collect != activate`).

pub mod q42_preferences_n3;
pub mod quarantine_bridge;

use std::collections::BTreeSet;

use browser_core::{
    FaunaSensoriumProfile, HardwareTierEmulator, HospitalityProfile, LABEL_SPATIAL_LENS,
    MICRO_LENS_DEFAULT_SCALE_M, PresentationLens, TabId, TabKind, TabManager,
};
use browser_ext_abi::{
    BROWSER_EXT_ABI_VERSION, CapabilityScope, ExtensionDomain, ExtensionModuleManifest,
    ExtensionSlotCard, SanctuaryQuarantineManager, UiSlot,
};
pub use q42_preferences_n3::{
    NS_ANVIL_HARDWARE, NS_QUALIADB_CORE, NS_QUALIADB_RELATIONS, NS_WEBIZEN_FIDUCIARY, NS_XSD,
    N3ExportError, export_preferences_to_v19_turtle,
};
pub use quarantine_bridge::{
    MAX_READER_FONT_SCALE, MIN_READER_FONT_SCALE, PersonalisationHostError,
    PersonalisationPreferenceDelta, PersonalisationSnapshot, apply_qap_preference_update,
    apply_validated_delta, export_v19_turtle_for_tab, read_preferences_for_tab,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HomeSurfacePreference {
    Webizen3dSanctuary,
    Traditional2dDashboard,
    DualSplit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeProfile {
    pub id: String,
    pub label: String,
    pub chrome_bg_hex: String,
    pub chrome_fg_hex: String,
    pub accent_hex: String,
    pub high_contrast: bool,
}

impl Default for ThemeProfile {
    fn default() -> Self {
        Self {
            id: "qualia-midnight".to_string(),
            label: "Qualia Midnight".to_string(),
            chrome_bg_hex: "#0f172a".to_string(),
            chrome_fg_hex: "#e2e8f0".to_string(),
            accent_hex: "#38bdf8".to_string(),
            high_contrast: false,
        }
    }
}

/// Semantic bookmark entry uniting traditional Web URLs and `qualia://` Characterized Places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticBookmark {
    pub uri: String,
    pub title: String,
    pub kind: TabKind,
    pub tags: Vec<String>,
    pub semantic_entity_id: Option<u64>,
}

const fn default_preferred_lens() -> PresentationLens {
    PresentationLens::spatial()
}

const fn default_micro_lens_scale_m() -> f64 {
    MICRO_LENS_DEFAULT_SCALE_M
}

/// Core local-first personalisation state stewarded for the natural person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonalisationHost {
    pub active_theme: ThemeProfile,
    pub home_preference: HomeSurfacePreference,
    pub epistemic_3d_lens_enabled: bool,
    pub reader_font_scale: f32,
    pub bookmarks: Vec<SemanticBookmark>,
    #[serde(default)]
    pub hospitality_profile: HospitalityProfile,
    #[serde(default = "default_preferred_lens")]
    pub preferred_lens: PresentationLens,
    #[serde(default = "default_micro_lens_scale_m")]
    pub default_micro_lens_scale_m: f64,
    #[serde(default)]
    pub preferred_fauna_sensorium: FaunaSensoriumProfile,
    #[serde(default)]
    pub assistive_cross_spectrum_overlay: bool,
    #[serde(default)]
    pub preferred_hardware_tier: HardwareTierEmulator,
    #[serde(default)]
    pub source_whisper_opt_in: bool,
}

impl Default for PersonalisationHost {
    fn default() -> Self {
        Self::new()
    }
}

impl PersonalisationHost {
    pub fn new() -> Self {
        Self {
            active_theme: ThemeProfile::default(),
            home_preference: HomeSurfacePreference::Webizen3dSanctuary,
            epistemic_3d_lens_enabled: true,
            reader_font_scale: 1.0,
            bookmarks: vec![
                SemanticBookmark {
                    uri: "qualia://chora/universe".to_string(),
                    title: "Chora Spatial Universe".to_string(),
                    kind: TabKind::World3D,
                    tags: vec!["spatial-lens".to_string(), "sanctuary".to_string()],
                    semantic_entity_id: None,
                },
                SemanticBookmark {
                    uri: "https://example.org".to_string(),
                    title: "Example Traditional Web".to_string(),
                    kind: TabKind::Web2D,
                    tags: vec!["web".to_string()],
                    semantic_entity_id: None,
                },
            ],
            hospitality_profile: HospitalityProfile::SereneHospitalityDefault,
            preferred_lens: default_preferred_lens(),
            default_micro_lens_scale_m: default_micro_lens_scale_m(),
            preferred_fauna_sensorium: FaunaSensoriumProfile::HumanTrichromatic,
            assistive_cross_spectrum_overlay: false,
            preferred_hardware_tier: HardwareTierEmulator::H3Desktop,
            source_whisper_opt_in: false,
        }
    }

    pub fn add_bookmark(&mut self, bookmark: SemanticBookmark) {
        if !self.bookmarks.iter().any(|b| b.uri == bookmark.uri) {
            self.bookmarks.push(bookmark);
        }
    }

    /// Applies a validated preference delta directly for the local natural person.
    pub fn apply_preference_delta(
        &mut self,
        delta: &PersonalisationPreferenceDelta,
    ) -> Result<(), PersonalisationHostError> {
        apply_validated_delta(self, delta)
    }

    /// Applies a `.qap` preference update guarded by `SanctuaryQuarantineManager`
    /// (`collect != activate`) and strict `http://`/`https://` dual-stack isolation.
    pub fn apply_qap_preference_update(
        &mut self,
        quarantine: &SanctuaryQuarantineManager,
        tabs: &TabManager,
        module_id: &str,
        target_tab_id: TabId,
        delta: &PersonalisationPreferenceDelta,
    ) -> Result<(), PersonalisationHostError> {
        apply_qap_preference_update(self, quarantine, tabs, module_id, target_tab_id, delta)
    }

    /// Reads personalisation preferences for an authorized native tab (blocked on `http(s)`).
    pub fn read_preferences_for_tab(
        &self,
        quarantine: &SanctuaryQuarantineManager,
        tabs: &TabManager,
        module_id: &str,
        target_tab_id: TabId,
    ) -> Result<PersonalisationSnapshot, PersonalisationHostError> {
        read_preferences_for_tab(self, quarantine, tabs, module_id, target_tab_id)
    }

    /// Synchronizes calm hospitality and hardware-tier preferences into `TabManager`.
    pub fn sync_to_tab_manager(
        &self,
        tabs: &mut TabManager,
    ) -> Result<(), PersonalisationHostError> {
        tabs.set_default_hardware_tier(self.preferred_hardware_tier)
            .map_err(|e| PersonalisationHostError::InvalidHardwareTier(e.to_string()))?;
        tabs.set_hospitality_profile(self.hospitality_profile);
        Ok(())
    }

    /// Deterministically exports personalisation preferences as canonical v1.9 Turtle/N3
    /// (`https://ns.civics.au/*`) anchored to `webizen:InformaticsFiduciary`.
    pub fn to_v19_q42_turtle(&self, fiduciary_uri: &str) -> Result<String, N3ExportError> {
        export_preferences_to_v19_turtle(self, fiduciary_uri)
    }

    /// Exports v1.9 Turtle/N3 preferences exclusively for an authorized native tab.
    pub fn export_v19_turtle_for_tab(
        &self,
        quarantine: &SanctuaryQuarantineManager,
        tabs: &TabManager,
        module_id: &str,
        target_tab_id: TabId,
        fiduciary_uri: &str,
    ) -> Result<String, PersonalisationHostError> {
        export_v19_turtle_for_tab(self, quarantine, tabs, module_id, target_tab_id, fiduciary_uri)
    }

    pub fn starter_qap_manifest() -> ExtensionModuleManifest {
        ExtensionModuleManifest {
            module_id: "org.webizen.personalisation.starter".to_string(),
            version: "0.1.0".to_string(),
            abi_version: BROWSER_EXT_ABI_VERSION,
            domain: ExtensionDomain::Personalisation,
            display_name: "Personalisation Studio (.qap)".to_string(),
            description: "Hot-updatable serene hospitality, accessibility, semantic bookmarks, and Spatial Lens preferences."
                .to_string(),
            requested_capabilities: BTreeSet::from([
                CapabilityScope::ReadPersonalPreferences,
                CapabilityScope::WritePersonalPreferences,
                CapabilityScope::ReadBookmarksGraph,
                CapabilityScope::WriteBookmarksGraph,
            ]),
            ui_slots: vec![UiSlot::LeftRail, UiSlot::SpatialLensHud, UiSlot::World3dHud],
            vibe_entrypoint: "qaps/personalisation-starter/vibe/main.vibe".to_string(),
            qecp_verified: true,
        }
    }

    pub fn render_rail_card(&self) -> ExtensionSlotCard {
        ExtensionSlotCard {
            module_id: "org.webizen.personalisation.starter".to_string(),
            slot: UiSlot::LeftRail,
            title: format!("Personalisation · {}", self.active_theme.label),
            summary: format!(
                "{} saved bookmarks · {} · {}: {}",
                self.bookmarks.len(),
                self.hospitality_profile.identifier(),
                LABEL_SPATIAL_LENS,
                if self.epistemic_3d_lens_enabled { "ON" } else { "OFF" }
            ),
            action_label: Some(format!("Toggle {LABEL_SPATIAL_LENS}")),
            action_command: Some("personalisation:toggle_lens".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use browser_core::{MICRO_LENS_CELLULAR_SCALE_M, MICRO_LENS_MESO_ORGANISM_SCALE_M};
    use browser_ext_abi::{ExtHostError, ModuleLifecycleState, QecpKeypair, build_signed_extension_qap};

    #[test]
    fn stores_dual_stack_bookmarks_and_emits_starter_qap_manifest() {
        let mut host = PersonalisationHost::new();
        host.add_bookmark(SemanticBookmark {
            uri: "qualia://life/memory".to_string(),
            title: "Memory Domain".to_string(),
            kind: TabKind::World3D,
            tags: vec!["life-domain".to_string()],
            semantic_entity_id: Some(42),
        });
        assert_eq!(host.bookmarks.len(), 3);
        assert_eq!(host.hospitality_profile, HospitalityProfile::SereneHospitalityDefault);
        assert!(!host.source_whisper_opt_in);
        let manifest = PersonalisationHost::starter_qap_manifest();
        assert_eq!(manifest.abi_version, BROWSER_EXT_ABI_VERSION);
        assert!(manifest.qecp_verified);
    }

    #[test]
    fn deserializes_legacy_personalisation_json_with_serene_defaults() {
        let legacy_json = r##"{
            "active_theme": {
                "id": "qualia-midnight",
                "label": "Qualia Midnight",
                "chrome_bg_hex": "#0f172a",
                "chrome_fg_hex": "#e2e8f0",
                "accent_hex": "#38bdf8",
                "high_contrast": false
            },
            "home_preference": "Webizen3dSanctuary",
            "epistemic_3d_lens_enabled": true,
            "reader_font_scale": 1.15,
            "bookmarks": []
        }"##;
        let host: PersonalisationHost =
            serde_json::from_str(legacy_json).expect("legacy JSON must deserialize cleanly");
        assert_eq!(host.hospitality_profile, HospitalityProfile::SereneHospitalityDefault);
        assert_eq!(host.preferred_lens, PresentationLens::spatial());
        assert_eq!(host.default_micro_lens_scale_m, MICRO_LENS_DEFAULT_SCALE_M);
        assert_eq!(host.preferred_fauna_sensorium, FaunaSensoriumProfile::HumanTrichromatic);
        assert!(!host.assistive_cross_spectrum_overlay);
        assert_eq!(host.preferred_hardware_tier, HardwareTierEmulator::H3Desktop);
        assert!(!host.source_whisper_opt_in);
    }

    #[test]
    fn exports_deterministic_v19_turtle_without_owl_same_as_or_owl_thing() {
        let mut host = PersonalisationHost::new();
        host.apply_preference_delta(&PersonalisationPreferenceDelta {
            preferred_lens: Some(
                PresentationLens::assistive_micro_lens(MICRO_LENS_MESO_ORGANISM_SCALE_M).unwrap(),
            ),
            default_micro_lens_scale_m: Some(MICRO_LENS_CELLULAR_SCALE_M),
            preferred_fauna_sensorium: Some(FaunaSensoriumProfile::PollinatorAvianUv300_400nm),
            assistive_cross_spectrum_overlay: Some(true),
            preferred_hardware_tier: Some(
                HardwareTierEmulator::h6_multi_display(3, 6, 24).unwrap(),
            ),
            ..Default::default()
        })
        .unwrap();

        let fiduciary = "urn:webizen:fiduciary:natural-person-local";
        let ttl_a = host.to_v19_q42_turtle(fiduciary).unwrap();
        let ttl_b = host.to_v19_q42_turtle(fiduciary).unwrap();
        assert_eq!(ttl_a, ttl_b);
        assert!(ttl_a.contains("https://ns.civics.au/webizen/fiduciary#"));
        assert!(ttl_a.contains("webizen:InformaticsFiduciary"));
        assert!(ttl_a.contains("serene-hospitality-default"));
        assert!(ttl_a.contains("qdb:PollinatorAvianUv300_400nm"));
        assert!(ttl_a.contains("anvil:displayCount 24"));
        assert!(ttl_a.contains("webizen:sourceWhisperOptIn false"));
        assert!(!ttl_a.contains("owl:sameAs"));
        assert!(!ttl_a.contains("owl:Thing"));
        assert!(host.to_v19_q42_turtle("not a valid iri").is_err());
    }

    #[test]
    fn quarantine_and_dual_stack_guards_block_unactivated_qaps_and_legacy_http_tabs() {
        let keys = QecpKeypair::generate().unwrap();
        let mut manifest = PersonalisationHost::starter_qap_manifest();
        manifest.qecp_verified = false;
        let qap = build_signed_extension_qap(
            &manifest,
            "let pref = \"serene-hospitality-default\";\n",
            &keys,
            "did:qi:zNaturalPersonAuthor",
        )
        .unwrap();

        let mut quarantine = SanctuaryQuarantineManager::new();
        let staged = quarantine
            .collect_signed_qap_bytes(&qap, Some(keys.public_key()))
            .unwrap();

        let mut tabs = TabManager::new();
        let native = tabs.open_tab("qualia://places/cotter-bend").unwrap();
        let legacy = tabs.open_tab("https://example.org").unwrap();
        let mut host = PersonalisationHost::new();

        let delta = PersonalisationPreferenceDelta {
            source_whisper_opt_in: Some(true),
            preferred_hardware_tier: Some(HardwareTierEmulator::H5Cinema),
            ..Default::default()
        };

        // Collected in quarantine (`collect != activate`): read & write both fail closed.
        assert!(matches!(
            host.apply_qap_preference_update(&quarantine, &tabs, &staged.module_id, native, &delta),
            Err(PersonalisationHostError::ExtHost(
                ExtHostError::ExtensionNotActivated { state: ModuleLifecycleState::Quarantined, .. }
            ))
        ));
        assert!(matches!(
            host.read_preferences_for_tab(&quarantine, &tabs, &staged.module_id, native),
            Err(PersonalisationHostError::ExtHost(
                ExtHostError::ExtensionNotActivated { state: ModuleLifecycleState::Quarantined, .. }
            ))
        ));

        // Activate by natural person.
        quarantine
            .activate_module(&staged.module_id, staged.requested_capabilities.clone())
            .unwrap();

        // Legacy https:// tab must NEVER read, export, or mutate personalisation state.
        assert!(matches!(
            host.read_preferences_for_tab(&quarantine, &tabs, &staged.module_id, legacy),
            Err(PersonalisationHostError::ExtHost(ExtHostError::LegacyWebIsolationViolation { .. }))
        ));
        assert!(matches!(
            host.apply_qap_preference_update(&quarantine, &tabs, &staged.module_id, legacy, &delta),
            Err(PersonalisationHostError::ExtHost(ExtHostError::LegacyWebIsolationViolation { .. }))
        ));
        assert!(matches!(
            host.export_v19_turtle_for_tab(
                &quarantine,
                &tabs,
                &staged.module_id,
                legacy,
                "urn:webizen:fiduciary:local"
            ),
            Err(PersonalisationHostError::ExtHost(ExtHostError::LegacyWebIsolationViolation { .. }))
        ));

        // Authorized native tab updates cleanly and syncs into TabManager.
        host.apply_qap_preference_update(&quarantine, &tabs, &staged.module_id, native, &delta)
            .unwrap();
        let snap = host
            .read_preferences_for_tab(&quarantine, &tabs, &staged.module_id, native)
            .unwrap();
        assert!(snap.source_whisper_opt_in);
        assert_eq!(snap.preferred_hardware_tier, HardwareTierEmulator::H5Cinema);
        host.sync_to_tab_manager(&mut tabs).unwrap();
        assert_eq!(tabs.default_hardware_tier(), HardwareTierEmulator::H5Cinema);
    }
}
