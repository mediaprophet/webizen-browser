// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Stable, versioned Host Extension Contract (`BROWSER_EXT_ABI_VERSION = 1`) allowing
//! Personalisation and Social-Web capabilities to be installed, upgraded, or rolled back
//! over time as QECP-signed `.qap` / VibeScript modules without rebuilding the browser binary.

use std::collections::{BTreeMap, BTreeSet};

use browser_core::{TabId, TabKind};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical ABI version checked fail-closed before activating any `.qap` browser extension.
pub const BROWSER_EXT_ABI_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ExtHostError {
    #[error("ABI version mismatch: host supports v{host}, module requires v{module}")]
    AbiMismatch { host: u32, module: u32 },
    #[error("extension '{0}' is not staged in quarantine")]
    NotStaged(String),
    #[error("extension '{0}' failed QECP signature verification")]
    UnverifiedSignature(String),
    #[error("capability '{0:?}' was not explicitly granted by the natural person")]
    CapabilityDenied(CapabilityScope),
    #[error("no previous version available to roll back for '{0}'")]
    NoRollbackTarget(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ExtensionDomain {
    Personalisation,
    SocialWeb,
    WorldLens,
    Inspector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UiSlot {
    LeftRail,
    RightRail,
    OmniboxAction,
    World3dHud,
    ContextMenu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CapabilityScope {
    ReadPersonalPreferences,
    WritePersonalPreferences,
    ReadBookmarksGraph,
    WriteBookmarksGraph,
    ReadSolidPod,
    WriteSolidPod,
    QdnfPeerChannel,
    ReadActiveTabMetadata,
    Read3dPickSelection,
}

/// Declarative UI card emitted by an active `.qap` extension and rendered natively in Aether RSX.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionSlotCard {
    pub module_id: String,
    pub slot: UiSlot,
    pub title: String,
    pub summary: String,
    pub action_label: Option<String>,
    pub action_command: Option<String>,
}

/// Browser lifecycle events dispatched to active extensions that hold the required capability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrowserEvent {
    TabNavigated {
        tab_id: TabId,
        uri: String,
        kind: TabKind,
    },
    EntityPicked3d {
        tab_id: TabId,
        semantic_id: u64,
        label: Option<String>,
    },
    ThemeChanged {
        theme_id: String,
    },
}

/// Versioned manifest for an updatable browser extension `.qap`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionModuleManifest {
    pub module_id: String,
    pub version: String,
    pub abi_version: u32,
    pub domain: ExtensionDomain,
    pub display_name: String,
    pub description: String,
    pub requested_capabilities: BTreeSet<CapabilityScope>,
    pub ui_slots: Vec<UiSlot>,
    pub vibe_entrypoint: String,
    pub qecp_verified: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModuleLifecycleState {
    Quarantined,
    Active,
    Disabled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManagedExtensionRecord {
    pub manifest: ExtensionModuleManifest,
    pub state: ModuleLifecycleState,
    pub granted_capabilities: BTreeSet<CapabilityScope>,
    pub previous_version: Option<Box<ExtensionModuleManifest>>,
}

/// Host-side registry enforcing `collect != activate`, QECP verification, explicit capability
/// grants, live in-place `.qap` upgrades, and deterministic rollback.
#[derive(Clone, Debug, Default)]
pub struct ExtensionHostRegistry {
    modules: BTreeMap<String, ManagedExtensionRecord>,
}

impl ExtensionHostRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage a `.qap` module in quarantine (`collect != activate`).
    pub fn stage_module(&mut self, manifest: ExtensionModuleManifest) -> Result<(), ExtHostError> {
        if manifest.abi_version != BROWSER_EXT_ABI_VERSION {
            return Err(ExtHostError::AbiMismatch {
                host: BROWSER_EXT_ABI_VERSION,
                module: manifest.abi_version,
            });
        }

        let previous = self
            .modules
            .get(&manifest.module_id)
            .map(|rec| Box::new(rec.manifest.clone()));

        self.modules.insert(
            manifest.module_id.clone(),
            ManagedExtensionRecord {
                manifest,
                state: ModuleLifecycleState::Quarantined,
                granted_capabilities: BTreeSet::new(),
                previous_version: previous,
            },
        );
        Ok(())
    }

    /// Explicitly activate a staged `.qap` after natural-person approval of its capability scopes.
    pub fn activate_module(
        &mut self,
        module_id: &str,
        approved_capabilities: BTreeSet<CapabilityScope>,
    ) -> Result<(), ExtHostError> {
        let rec = self
            .modules
            .get_mut(module_id)
            .ok_or_else(|| ExtHostError::NotStaged(module_id.to_string()))?;

        if !rec.manifest.qecp_verified {
            return Err(ExtHostError::UnverifiedSignature(module_id.to_string()));
        }

        for req in &rec.manifest.requested_capabilities {
            if !approved_capabilities.contains(req) {
                return Err(ExtHostError::CapabilityDenied(*req));
            }
        }

        rec.granted_capabilities = approved_capabilities;
        rec.state = ModuleLifecycleState::Active;
        Ok(())
    }

    /// Roll back an upgraded module to its previously verified manifest version.
    pub fn rollback_module(&mut self, module_id: &str) -> Result<String, ExtHostError> {
        let rec = self
            .modules
            .get_mut(module_id)
            .ok_or_else(|| ExtHostError::NotStaged(module_id.to_string()))?;

        let prev = rec
            .previous_version
            .take()
            .ok_or_else(|| ExtHostError::NoRollbackTarget(module_id.to_string()))?;
        let restored_version = prev.version.clone();
        rec.manifest = *prev;
        rec.state = ModuleLifecycleState::Active;
        Ok(restored_version)
    }

    pub fn active_modules(&self) -> Vec<&ManagedExtensionRecord> {
        self.modules
            .values()
            .filter(|m| m.state == ModuleLifecycleState::Active)
            .collect()
    }

    pub fn active_modules_for_domain(&self, domain: ExtensionDomain) -> Vec<&ManagedExtensionRecord> {
        self.active_modules()
            .into_iter()
            .filter(|m| m.manifest.domain == domain)
            .collect()
    }

    pub fn all_records(&self) -> Vec<&ManagedExtensionRecord> {
        self.modules.values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest(version: &str, verified: bool) -> ExtensionModuleManifest {
        ExtensionModuleManifest {
            module_id: "org.webizen.personalisation.starter".to_string(),
            version: version.to_string(),
            abi_version: BROWSER_EXT_ABI_VERSION,
            domain: ExtensionDomain::Personalisation,
            display_name: "Personalisation Starter".to_string(),
            description: "Local .q42 themes and lenses".to_string(),
            requested_capabilities: BTreeSet::from([CapabilityScope::ReadPersonalPreferences]),
            ui_slots: vec![UiSlot::LeftRail],
            vibe_entrypoint: "vibe/personalisation.vibe".to_string(),
            qecp_verified: verified,
        }
    }

    #[test]
    fn enforces_quarantine_qecp_and_supports_live_upgrade_rollback() {
        let mut reg = ExtensionHostRegistry::new();

        // Unverified module stages, but activation fails closed.
        reg.stage_module(sample_manifest("0.1.0", false))
            .expect("stage unverified");
        assert!(matches!(
            reg.activate_module(
                "org.webizen.personalisation.starter",
                BTreeSet::from([CapabilityScope::ReadPersonalPreferences])
            ),
            Err(ExtHostError::UnverifiedSignature(_))
        ));

        // Verified v0.1.0 activates cleanly.
        reg.stage_module(sample_manifest("0.1.0", true))
            .expect("stage v0.1.0");
        reg.activate_module(
            "org.webizen.personalisation.starter",
            BTreeSet::from([CapabilityScope::ReadPersonalPreferences]),
        )
        .expect("activate v0.1.0");
        assert_eq!(reg.active_modules().len(), 1);

        // Upgrade to v0.2.0 and roll back to v0.1.0.
        reg.stage_module(sample_manifest("0.2.0", true))
            .expect("stage v0.2.0");
        reg.activate_module(
            "org.webizen.personalisation.starter",
            BTreeSet::from([CapabilityScope::ReadPersonalPreferences]),
        )
        .expect("activate v0.2.0");
        let restored = reg
            .rollback_module("org.webizen.personalisation.starter")
            .expect("rollback");
        assert_eq!(restored, "0.1.0");
    }
}
