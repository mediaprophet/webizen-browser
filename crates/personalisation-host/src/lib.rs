// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Local-first Personalisation Host backed by `.q42`-compatible semantic bookmark & preference
//! records, designed to evolve over time via hot-updatable `.qap` / VibeScript modules.

use std::collections::BTreeSet;

use browser_core::TabKind;
use browser_ext_abi::{
    BROWSER_EXT_ABI_VERSION, CapabilityScope, ExtensionDomain, ExtensionModuleManifest,
    ExtensionSlotCard, UiSlot,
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

/// Semantic bookmark entry uniting both traditional 2D URLs and 3D `qualia://` entities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticBookmark {
    pub uri: String,
    pub title: String,
    pub kind: TabKind,
    pub tags: Vec<String>,
    pub semantic_entity_id: Option<u64>,
}

/// Core local-first personalisation state owned by the natural person.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersonalisationHost {
    pub active_theme: ThemeProfile,
    pub home_preference: HomeSurfacePreference,
    pub epistemic_3d_lens_enabled: bool,
    pub reader_font_scale: f32,
    pub bookmarks: Vec<SemanticBookmark>,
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
                    title: "Chora 3D Universe".to_string(),
                    kind: TabKind::World3D,
                    tags: vec!["3d".to_string(), "sanctuary".to_string()],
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
        }
    }

    pub fn add_bookmark(&mut self, bookmark: SemanticBookmark) {
        if !self.bookmarks.iter().any(|b| b.uri == bookmark.uri) {
            self.bookmarks.push(bookmark);
        }
    }

    pub fn starter_qap_manifest() -> ExtensionModuleManifest {
        ExtensionModuleManifest {
            module_id: "org.webizen.personalisation.starter".to_string(),
            version: "0.1.0".to_string(),
            abi_version: BROWSER_EXT_ABI_VERSION,
            domain: ExtensionDomain::Personalisation,
            display_name: "Personalisation Studio (.qap)".to_string(),
            description: "Hot-updatable themes, accessibility profiles, semantic bookmarks, and 3D epistemic lenses."
                .to_string(),
            requested_capabilities: BTreeSet::from([
                CapabilityScope::ReadPersonalPreferences,
                CapabilityScope::WritePersonalPreferences,
                CapabilityScope::ReadBookmarksGraph,
                CapabilityScope::WriteBookmarksGraph,
            ]),
            ui_slots: vec![UiSlot::LeftRail, UiSlot::World3dHud],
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
                "{} saved bookmarks · 3D Epistemic Lens: {}",
                self.bookmarks.len(),
                if self.epistemic_3d_lens_enabled {
                    "ON"
                } else {
                    "OFF"
                }
            ),
            action_label: Some("Toggle 3D Lens".to_string()),
            action_command: Some("personalisation:toggle_lens".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let manifest = PersonalisationHost::starter_qap_manifest();
        assert_eq!(manifest.abi_version, BROWSER_EXT_ABI_VERSION);
        assert!(manifest.qecp_verified);
    }
}
