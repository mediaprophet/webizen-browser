// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Stable, versioned Host Extension Contract (`BROWSER_EXT_ABI_VERSION = 1`) allowing
//! Personalisation and Social-Web capabilities to be installed, upgraded, or rolled back
//! over time as QECP-signed `.qap` / VibeScript modules without rebuilding the browser binary.

pub mod native_surface_abi;
#[cfg(test)]
mod native_surface_abi_tests;

use std::collections::{BTreeMap, BTreeSet};

use browser_core::{
    AssistiveDiagnostic, CommonsMaturityTier, TabId, TabKind, TabManager, ViewportSurfaceKind,
};
pub use native_surface_abi::{
    NativeSurfaceRequest, NativeSurfaceResponse, SanctuaryQuarantineManager,
};
pub use qap_format_core::{QecpKeypair, QecpPublicKey};
use qap_format_core::{QapContainerReader, QapContainerWriter, QapEntrySectionKind};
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
    #[error("extension '{module_id}' is not activated (state={state:?}; collect != activate)")]
    ExtensionNotActivated {
        module_id: String,
        state: ModuleLifecycleState,
    },
    #[error("extension '{0}' failed QECP signature verification")]
    UnverifiedSignature(String),
    #[error("invalid .qap container: {0}")]
    InvalidQapContainer(String),
    #[error("capability '{0:?}' was not explicitly granted by the natural person")]
    CapabilityDenied(CapabilityScope),
    #[error("no previous version available to roll back for '{0}'")]
    NoRollbackTarget(String),
    #[error("target tab {0:?} not found")]
    TabNotFound(TabId),
    #[error(
        "dual-stack isolation violation: tab {tab_id:?} on {surface:?} cannot grant {capability:?}"
    )]
    LegacyWebIsolationViolation {
        tab_id: TabId,
        surface: ViewportSurfaceKind,
        capability: CapabilityScope,
    },
    #[error("epistemic annotation validation failed: {0}")]
    EpistemicValidationFailed(String),
    #[error("commons maturity gate rejected tier {tier:?} with {} diagnostic(s)", diagnostics.len())]
    MaturityGateRejected {
        tier: CommonsMaturityTier,
        diagnostics: Vec<AssistiveDiagnostic>,
    },
    #[error("invalid live Look-Dev delta: {0}")]
    InvalidLookDevDelta(String),
    #[error("invalid presentation lens request: {0}")]
    InvalidLensRequest(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ExtensionDomain {
    Personalisation,
    SocialWeb,
    WorldLens,
    Inspector,
    LookDevStudio,
    AssistiveDiagnostics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UiSlot {
    LeftRail,
    RightRail,
    OmniboxAction,
    World3dHud,
    ContextMenu,
    SpatialLensHud,
    LookDevDrawer,
    SourceWhisperOverlay,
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
    ReadEpistemicDiagnostics,
    PublishSourceWhisper,
    ProposeLookDevDelta,
    RequestPresentationLensSwitch,
}

impl CapabilityScope {
    /// Returns `true` when this capability is restricted strictly to native Qualia/Webizen
    /// tabs and must NEVER be granted on isolated `http://`/`https://` tabs.
    pub const fn requires_native_tab(self) -> bool {
        matches!(
            self,
            Self::Read3dPickSelection
                | Self::ReadEpistemicDiagnostics
                | Self::PublishSourceWhisper
                | Self::ProposeLookDevDelta
                | Self::RequestPresentationLensSwitch
        )
    }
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
    PresentationLensChanged {
        tab_id: TabId,
        lens_label: String,
    },
    LookDevRevisionUpdated {
        tab_id: TabId,
        revision: u64,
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

        rec.granted_capabilities = approved_capabilities
            .intersection(&rec.manifest.requested_capabilities)
            .copied()
            .collect();
        rec.state = ModuleLifecycleState::Active;
        Ok(())
    }

    /// Roll back an upgraded module to its previously verified manifest version.
    pub fn rollback_module(&mut self, module_id: &str) -> Result<String, ExtHostError> {
        let rec = self
            .modules
            .get_mut(module_id)
            .ok_or_else(|| ExtHostError::NotStaged(module_id.to_string()))?;

        let prev_ref = rec
            .previous_version
            .as_ref()
            .ok_or_else(|| ExtHostError::NoRollbackTarget(module_id.to_string()))?;
        if !prev_ref.qecp_verified {
            return Err(ExtHostError::UnverifiedSignature(module_id.to_string()));
        }

        let prev = rec
            .previous_version
            .take()
            .ok_or_else(|| ExtHostError::NoRollbackTarget(module_id.to_string()))?;
        let restored_version = prev.version.clone();
        rec.granted_capabilities
            .retain(|cap| prev.requested_capabilities.contains(cap));
        rec.manifest = *prev;
        rec.state = ModuleLifecycleState::Active;
        Ok(restored_version)
    }

    /// Disables a staged or active module, revoking runtime invocation until re-activated.
    pub fn disable_module(&mut self, module_id: &str) -> Result<(), ExtHostError> {
        let rec = self
            .modules
            .get_mut(module_id)
            .ok_or_else(|| ExtHostError::NotStaged(module_id.to_string()))?;
        rec.state = ModuleLifecycleState::Disabled;
        Ok(())
    }

    pub fn get_record(&self, module_id: &str) -> Option<&ManagedExtensionRecord> {
        self.modules.get(module_id)
    }

    /// Verifies fail-closed that `module_id` is explicitly activated (`collect != activate`)
    /// and holds least-privilege grant for `scope`.
    pub fn authorize_active_capability(
        &self,
        module_id: &str,
        scope: CapabilityScope,
    ) -> Result<&ManagedExtensionRecord, ExtHostError> {
        let rec = self
            .modules
            .get(module_id)
            .ok_or_else(|| ExtHostError::NotStaged(module_id.to_string()))?;
        if rec.state != ModuleLifecycleState::Active {
            return Err(ExtHostError::ExtensionNotActivated {
                module_id: module_id.to_string(),
                state: rec.state,
            });
        }
        if !rec.manifest.qecp_verified {
            return Err(ExtHostError::UnverifiedSignature(module_id.to_string()));
        }
        if !rec.granted_capabilities.contains(&scope)
            || !rec.manifest.requested_capabilities.contains(&scope)
        {
            return Err(ExtHostError::CapabilityDenied(scope));
        }
        Ok(rec)
    }

    /// Dispatches a capability-scoped native surface request through this registry fail-closed.
    pub fn dispatch_native_surface_request(
        &self,
        tabs: &mut TabManager,
        module_id: &str,
        request: &NativeSurfaceRequest,
    ) -> Result<NativeSurfaceResponse, ExtHostError> {
        native_surface_abi::dispatch_with_registry(self, tabs, module_id, request)
    }

    /// Parses a binary `.qap` (`QAP\0` v1) container, cryptographically verifies its hybrid
    /// QECP (`Ed25519 + ML-DSA-87`) signature fail-closed, extracts `manifest/extension.json`,
    /// and stages the module in quarantine (`collect != activate`).
    pub fn stage_signed_qap_bytes(
        &mut self,
        qap_bytes: &[u8],
        trusted_key: Option<&QecpPublicKey>,
    ) -> Result<ExtensionModuleManifest, ExtHostError> {
        let reader = QapContainerReader::parse(qap_bytes)
            .map_err(ExtHostError::InvalidQapContainer)?;
        if let Some(key) = trusted_key {
            reader
                .verify_qecp_with_trusted_key(key)
                .map_err(ExtHostError::UnverifiedSignature)?;
        } else {
            reader
                .verify_qecp_signature()
                .map_err(ExtHostError::UnverifiedSignature)?;
        }

        let manifest_bytes = reader
            .entry_slice("manifest/extension.json")
            .ok_or_else(|| {
                ExtHostError::InvalidQapContainer("missing manifest/extension.json".to_string())
            })?;
        let mut manifest: ExtensionModuleManifest = serde_json::from_slice(manifest_bytes)
            .map_err(|e| ExtHostError::InvalidQapContainer(format!("manifest parse error: {e}")))?;
        manifest.qecp_verified = true;
        self.stage_module(manifest.clone())?;
        Ok(manifest)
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

/// Builds and QECP-signs (`Ed25519 + ML-DSA-87`) a binary `.qap` extension package.
pub fn build_signed_extension_qap(
    manifest: &ExtensionModuleManifest,
    vibe_source: &str,
    keypair: &QecpKeypair,
    signer_did: &str,
) -> Result<Vec<u8>, String> {
    let mut writer = QapContainerWriter::new(0);
    let manifest_json = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    writer.add_entry(
        "manifest/extension.json",
        QapEntrySectionKind::YamlLdQ42Manifest,
        manifest_json,
    );
    writer.add_entry(
        &manifest.vibe_entrypoint,
        QapEntrySectionKind::VibeScriptModule,
        vibe_source.as_bytes().to_vec(),
    );
    writer.sign_and_seal(keypair, signer_did)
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

    #[test]
    fn verifies_real_qecp_ed25519_mldsa87_signed_qap_upgrade_tamper_rejection_and_rollback() {
        let author_keys = QecpKeypair::generate().expect("generate Ed25519 + ML-DSA-87 keypair");
        let trusted_pub = author_keys.public_key();
        let signer_did = "did:qi:natural-person-extension-author";

        let qap_v1 = build_signed_extension_qap(
            &sample_manifest("1.0.0", false),
            "let lens = \"epistemic-v1\";\n",
            &author_keys,
            signer_did,
        )
        .expect("seal v1 .qap");

        let qap_v2 = build_signed_extension_qap(
            &sample_manifest("2.0.0", false),
            "let lens = \"epistemic-v2\";\n",
            &author_keys,
            signer_did,
        )
        .expect("seal v2 .qap");

        // Tampering any parcel byte inside the .qap must fail closed on QECP verification
        let mut tampered = qap_v1.clone();
        let mid = tampered.len() / 2;
        tampered[mid] ^= 0xFF;

        let mut reg = ExtensionHostRegistry::new();
        assert!(reg.stage_signed_qap_bytes(&tampered, Some(trusted_pub)).is_err());

        // Stage v1 into quarantine (`collect != activate`): active list remains empty until approved
        let staged_v1 = reg
            .stage_signed_qap_bytes(&qap_v1, Some(trusted_pub))
            .expect("verify & stage v1 .qap");
        assert!(staged_v1.qecp_verified);
        assert!(reg.active_modules().is_empty(), "collect != activate");

        let caps = BTreeSet::from([CapabilityScope::ReadPersonalPreferences]);
        reg.activate_module(&staged_v1.module_id, caps.clone())
            .expect("activate v1");
        assert_eq!(reg.active_modules()[0].manifest.version, "1.0.0");

        // Live hot-upgrade to QECP-signed v2
        let staged_v2 = reg
            .stage_signed_qap_bytes(&qap_v2, Some(trusted_pub))
            .expect("verify & stage v2 .qap");
        reg.activate_module(&staged_v2.module_id, caps)
            .expect("activate v2");
        assert_eq!(reg.active_modules()[0].manifest.version, "2.0.0");

        // Deterministic rollback to v1.0.0
        let restored = reg.rollback_module(&staged_v2.module_id).expect("rollback");
        assert_eq!(restored, "1.0.0");
        assert_eq!(reg.active_modules()[0].manifest.version, "1.0.0");
    }

    #[test]
    fn rollback_rejects_unverified_previous_version_without_activating() {
        let mut reg = ExtensionHostRegistry::new();
        reg.stage_module(sample_manifest("0.1.0", false))
            .expect("stage unverified v0.1.0");
        reg.stage_module(sample_manifest("0.2.0", true))
            .expect("stage verified v0.2.0");

        let err = reg.rollback_module("org.webizen.personalisation.starter");
        assert!(matches!(err, Err(ExtHostError::UnverifiedSignature(_))));
        assert!(
            reg.active_modules().is_empty(),
            "unverified previous_version must never transition to Active"
        );
        let rec = reg
            .get_record("org.webizen.personalisation.starter")
            .expect("record preserved");
        assert_eq!(rec.manifest.version, "0.2.0");
        assert_eq!(rec.state, ModuleLifecycleState::Quarantined);
    }
}
