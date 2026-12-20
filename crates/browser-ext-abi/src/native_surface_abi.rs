// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed extension ABI contracts wiring `browser-core`'s multi-lens
//! presentation, zero-rebuild Look-Dev session, `M0-M3` epistemic diagnostics,
//! and `Source Whisper` (`oa:Annotation -> did:q42`) behind `SanctuaryQuarantineManager`
//! (`collect != activate`) and strict dual-stack isolation.

use std::collections::BTreeSet;

use browser_core::{
    AssistiveDiagnostic, EpistemicBadge, LookDevDeltaReceipt, LookDevLiveDelta,
    LookDevSessionState, PresentationLens, SecurityBadge, SourceWhisperAnnotation,
    SourceWhisperState, TabId, TabKind, TabManager, TabSnapshot, TabSurfaceError,
    ViewportSurfaceKind, evaluate_assistive_diagnostics, is_maturity_gate_satisfied,
};
use qap_format_core::QecpPublicKey;
use serde::{Deserialize, Serialize};

use crate::{
    CapabilityScope, ExtHostError, ExtensionHostRegistry, ExtensionModuleManifest,
    ManagedExtensionRecord,
};

/// Capability-scoped host request submitted by an active `.qap` / VibeScript module
/// targeting a native Qualia/Webizen tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NativeSurfaceRequest {
    ReadEpistemicDiagnostics { tab_id: TabId },
    PublishSourceWhisper {
        tab_id: TabId,
        annotation: SourceWhisperAnnotation,
        #[serde(default)]
        epistemic_badge: Option<EpistemicBadge>,
    },
    ProposeLookDevDelta { tab_id: TabId, delta: LookDevLiveDelta },
    RequestPresentationLensSwitch { tab_id: TabId, lens: PresentationLens },
    RequestAssistiveMicroLensUplift { tab_id: TabId, target_scale_m: f64, blend_t: f64 },
}

impl NativeSurfaceRequest {
    pub const fn tab_id(&self) -> TabId {
        match *self {
            Self::ReadEpistemicDiagnostics { tab_id }
            | Self::PublishSourceWhisper { tab_id, .. }
            | Self::ProposeLookDevDelta { tab_id, .. }
            | Self::RequestPresentationLensSwitch { tab_id, .. }
            | Self::RequestAssistiveMicroLensUplift { tab_id, .. } => tab_id,
        }
    }

    pub const fn required_capability(&self) -> CapabilityScope {
        match self {
            Self::ReadEpistemicDiagnostics { .. } => CapabilityScope::ReadEpistemicDiagnostics,
            Self::PublishSourceWhisper { .. } => CapabilityScope::PublishSourceWhisper,
            Self::ProposeLookDevDelta { .. } => CapabilityScope::ProposeLookDevDelta,
            Self::RequestPresentationLensSwitch { .. }
            | Self::RequestAssistiveMicroLensUplift { .. } => {
                CapabilityScope::RequestPresentationLensSwitch
            }
        }
    }
}

/// Deterministic response emitted by the browser host for an authorized native request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NativeSurfaceResponse {
    EpistemicDiagnostics {
        tab_id: TabId,
        badge: EpistemicBadge,
        maturity_gate_satisfied: bool,
        diagnostics: Vec<AssistiveDiagnostic>,
        source_whisper: SourceWhisperState,
    },
    SourceWhisperPublished {
        tab_id: TabId,
        annotation_count: usize,
        source_whisper_enabled: bool,
        diagnostics: Vec<AssistiveDiagnostic>,
    },
    LookDevDeltaApplied {
        tab_id: TabId,
        receipt: LookDevDeltaReceipt,
        session: LookDevSessionState,
    },
    PresentationLensSwitched {
        tab_id: TabId,
        lens: PresentationLens,
        lens_label: String,
    },
}

/// Sanctuary quarantine boundary enforcing `collect != activate`, QECP signature
/// verification, least-privilege capability grants, and strict dual-stack isolation.
#[derive(Clone, Debug, Default)]
pub struct SanctuaryQuarantineManager {
    registry: ExtensionHostRegistry,
}

impl From<ExtensionHostRegistry> for SanctuaryQuarantineManager {
    fn from(registry: ExtensionHostRegistry) -> Self {
        Self { registry }
    }
}

impl SanctuaryQuarantineManager {
    pub fn new() -> Self { Self::default() }
    pub fn registry(&self) -> &ExtensionHostRegistry { &self.registry }
    pub fn registry_mut(&mut self) -> &mut ExtensionHostRegistry { &mut self.registry }

    /// Collects a manifest into sanctuary quarantine (`collect != activate`).
    pub fn collect_manifest(&mut self, manifest: ExtensionModuleManifest) -> Result<(), ExtHostError> {
        self.registry.stage_module(manifest)
    }

    /// Verifies QECP signature and collects a binary `.qap` into sanctuary quarantine.
    pub fn collect_signed_qap_bytes(
        &mut self,
        qap_bytes: &[u8],
        trusted_key: Option<&QecpPublicKey>,
    ) -> Result<ExtensionModuleManifest, ExtHostError> {
        self.registry.stage_signed_qap_bytes(qap_bytes, trusted_key)
    }

    /// Explicitly activates a quarantined module after natural-person capability approval.
    pub fn activate_module(
        &mut self,
        module_id: &str,
        approved_capabilities: BTreeSet<CapabilityScope>,
    ) -> Result<(), ExtHostError> {
        self.registry.activate_module(module_id, approved_capabilities)
    }

    /// Disables an active module and revokes runtime invocation until re-activated.
    pub fn disable_module(&mut self, module_id: &str) -> Result<(), ExtHostError> {
        self.registry.disable_module(module_id)
    }

    /// Rolls back a module to its previously verified version.
    pub fn rollback_module(&mut self, module_id: &str) -> Result<String, ExtHostError> {
        self.registry.rollback_module(module_id)
    }

    /// Verifies quarantine activation, capability scope, and dual-stack tab isolation.
    pub fn authorize_capability_for_tab<'a>(
        &'a self,
        tabs: &TabManager,
        module_id: &str,
        tab_id: TabId,
        capability: CapabilityScope,
    ) -> Result<(&'a ManagedExtensionRecord, TabSnapshot), ExtHostError> {
        let rec = self.registry.authorize_active_capability(module_id, capability)?;
        let snap = find_tab_snapshot(tabs, tab_id)?;
        if capability.requires_native_tab() && is_snapshot_legacy_isolated(&snap) {
            return Err(ExtHostError::LegacyWebIsolationViolation {
                tab_id,
                surface: snap.surface_kind,
                capability,
            });
        }
        Ok((rec, snap))
    }

    /// Dispatches a capability-scoped native surface request fail-closed.
    pub fn dispatch_native_surface_request(
        &self,
        tabs: &mut TabManager,
        module_id: &str,
        request: &NativeSurfaceRequest,
    ) -> Result<NativeSurfaceResponse, ExtHostError> {
        dispatch_with_registry(&self.registry, tabs, module_id, request)
    }
}

fn find_tab_snapshot(tabs: &TabManager, tab_id: TabId) -> Result<TabSnapshot, ExtHostError> {
    tabs.snapshots()
        .into_iter()
        .find(|s| s.id == tab_id)
        .ok_or(ExtHostError::TabNotFound(tab_id))
}

fn is_snapshot_legacy_isolated(snap: &TabSnapshot) -> bool {
    if snap.kind == TabKind::Web2D || snap.surface_kind == ViewportSurfaceKind::Chora2dEtalon {
        return true;
    }
    if matches!(
        snap.security_badge,
        SecurityBadge::TraditionalTls
            | SecurityBadge::TraditionalInsecure
            | SecurityBadge::SolidPodAuthenticated
    ) {
        return true;
    }
    let lower = snap.uri.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && snap.native_world.is_none()
}

pub(crate) fn dispatch_with_registry(
    registry: &ExtensionHostRegistry,
    tabs: &mut TabManager,
    module_id: &str,
    request: &NativeSurfaceRequest,
) -> Result<NativeSurfaceResponse, ExtHostError> {
    let capability = request.required_capability();
    let tab_id = request.tab_id();
    registry.authorize_active_capability(module_id, capability)?;

    let snap = find_tab_snapshot(tabs, tab_id)?;
    if is_snapshot_legacy_isolated(&snap) {
        return Err(ExtHostError::LegacyWebIsolationViolation {
            tab_id,
            surface: snap.surface_kind,
            capability,
        });
    }
    let map_err = |e| map_tab_surface_error(tab_id, snap.surface_kind, capability, e);

    match request {
        NativeSurfaceRequest::ReadEpistemicDiagnostics { tab_id } => {
            let diagnostics = tabs.tab_assistive_diagnostics(*tab_id).map_err(map_err)?;
            let badge = snap.epistemic_badge.unwrap_or_default();
            Ok(NativeSurfaceResponse::EpistemicDiagnostics {
                tab_id: *tab_id,
                badge,
                maturity_gate_satisfied: is_maturity_gate_satisfied(&badge),
                diagnostics,
                source_whisper: snap.source_whisper,
            })
        }
        NativeSurfaceRequest::PublishSourceWhisper { tab_id, annotation, epistemic_badge } => {
            annotation
                .validate()
                .map_err(|e| ExtHostError::EpistemicValidationFailed(e.to_string()))?;
            let effective_badge = epistemic_badge.or(snap.epistemic_badge).unwrap_or_default();
            let diagnostics = evaluate_assistive_diagnostics(&effective_badge);
            if !is_maturity_gate_satisfied(&effective_badge) {
                return Err(ExtHostError::MaturityGateRejected {
                    tier: effective_badge.tier,
                    diagnostics,
                });
            }
            if let Some(badge) = epistemic_badge {
                tabs.set_tab_epistemic_badge(*tab_id, *badge).map_err(map_err)?;
            }
            let updated = tabs
                .push_tab_source_whisper_annotation(*tab_id, annotation.clone())
                .map_err(map_err)?;
            Ok(NativeSurfaceResponse::SourceWhisperPublished {
                tab_id: *tab_id,
                annotation_count: updated.source_whisper.annotations.len(),
                source_whisper_enabled: updated.source_whisper.enabled,
                diagnostics,
            })
        }
        NativeSurfaceRequest::ProposeLookDevDelta { tab_id, delta } => {
            let (updated, receipt) = tabs.apply_tab_lookdev_delta(*tab_id, delta).map_err(map_err)?;
            let session = updated.lookdev_session.ok_or(
                ExtHostError::LegacyWebIsolationViolation {
                    tab_id: *tab_id,
                    surface: updated.surface_kind,
                    capability,
                },
            )?;
            Ok(NativeSurfaceResponse::LookDevDeltaApplied { tab_id: *tab_id, receipt, session })
        }
        NativeSurfaceRequest::RequestPresentationLensSwitch { tab_id, lens } => {
            let updated = tabs.set_tab_presentation_lens(*tab_id, *lens).map_err(map_err)?;
            Ok(NativeSurfaceResponse::PresentationLensSwitched {
                tab_id: *tab_id,
                lens: updated.presentation_lens,
                lens_label: updated.presentation_lens.label().to_string(),
            })
        }
        NativeSurfaceRequest::RequestAssistiveMicroLensUplift { tab_id, target_scale_m, blend_t } => {
            let updated = tabs
                .uplift_tab_micro_lens(*tab_id, *target_scale_m, *blend_t)
                .map_err(map_err)?;
            Ok(NativeSurfaceResponse::PresentationLensSwitched {
                tab_id: *tab_id,
                lens: updated.presentation_lens,
                lens_label: updated.presentation_lens.label().to_string(),
            })
        }
    }
}

fn map_tab_surface_error(
    tab_id: TabId,
    surface: ViewportSurfaceKind,
    capability: CapabilityScope,
    err: TabSurfaceError,
) -> ExtHostError {
    match err {
        TabSurfaceError::TabNotFound(id) => ExtHostError::TabNotFound(id),
        TabSurfaceError::Lens(browser_core::LensError::LegacyWebIsolationViolation { .. }) => {
            ExtHostError::LegacyWebIsolationViolation { tab_id, surface, capability }
        }
        TabSurfaceError::Lens(e) => ExtHostError::InvalidLensRequest(e.to_string()),
        TabSurfaceError::LookDev(e) => ExtHostError::InvalidLookDevDelta(e.to_string()),
        TabSurfaceError::Epistemic(e) => ExtHostError::EpistemicValidationFailed(e.to_string()),
    }
}
