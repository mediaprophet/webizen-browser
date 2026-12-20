// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Unified Dual-Stack Tab Manager supporting traditional Web (`Web2D`),
//! native Qualia/Webizen Spatial Lens worlds (`World3D`), and Hybrid Spatial-Web tabs.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::epistemic_surface::{
    AssistiveDiagnostic, EpistemicBadge, EpistemicSurfaceError, SourceWhisperAnnotation,
    SourceWhisperState, evaluate_assistive_diagnostics,
};
use crate::lens_hospitality::{
    HospitalityProfile, LABEL_CHARACTERIZED_PLACE, LABEL_SPATIAL_LENS, LensError,
    NativeSurfaceCapability, PresentationLens, default_lens_for_route, guard_native_capability,
    guard_presentation_lens, is_legacy_web_isolated, is_native_non_downgrade_target,
};
use crate::lookdev_session::{
    HardwareTierEmulator, LookDevDeltaReceipt, LookDevError, LookDevLiveDelta, LookDevSessionState,
};
use crate::router::{DualStackRoute, DualStackRouter, NativeWorldDeclaration, RoutingError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TabId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TabKind {
    Web2D,
    World3D,
    HybridSpatialWeb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ViewportSurfaceKind {
    Chora2dEtalon,
    Webizen3dEtalon,
    HybridSpatialComposite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SecurityBadge {
    TraditionalTls,
    TraditionalInsecure,
    QualiaHumanCentric,
    SolidPodAuthenticated,
}

/// Explicit per-tab user engine override (`Spatial Lens` <-> `Web / WASM`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EngineOverride {
    Native3D,
    WebWasm,
}

/// Fail-closed errors for per-tab lens, Look-Dev, and epistemic surface updates.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum TabSurfaceError {
    #[error("tab {0:?} not found")]
    TabNotFound(TabId),
    #[error(transparent)]
    Lens(#[from] LensError),
    #[error(transparent)]
    LookDev(#[from] LookDevError),
    #[error(transparent)]
    Epistemic(#[from] EpistemicSurfaceError),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationEntry {
    pub uri: String,
    pub title: String,
    pub route: DualStackRoute,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabSnapshot {
    pub id: TabId,
    pub title: String,
    pub uri: String,
    pub kind: TabKind,
    pub surface_kind: ViewportSurfaceKind,
    pub security_badge: SecurityBadge,
    pub native_world: Option<NativeWorldDeclaration>,
    pub engine_override: Option<EngineOverride>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    pub active: bool,
    #[serde(default)]
    pub presentation_lens: PresentationLens,
    #[serde(default)]
    pub hospitality_profile: HospitalityProfile,
    #[serde(default)]
    pub lookdev_session: Option<LookDevSessionState>,
    #[serde(default)]
    pub epistemic_badge: Option<EpistemicBadge>,
    #[serde(default)]
    pub source_whisper: SourceWhisperState,
}

#[derive(Clone, Debug)]
struct TabState {
    id: TabId,
    history: Vec<NavigationEntry>,
    cursor: usize,
    loading: bool,
    engine_override: Option<EngineOverride>,
    presentation_lens: PresentationLens,
    hospitality_profile: HospitalityProfile,
    lookdev_session: Option<LookDevSessionState>,
    epistemic_badge: Option<EpistemicBadge>,
    source_whisper: SourceWhisperState,
}

impl TabState {
    fn new(
        id: TabId,
        entry: NavigationEntry,
        hospitality_profile: HospitalityProfile,
        default_tier: HardwareTierEmulator,
    ) -> Self {
        let mut tab = Self {
            id,
            history: vec![entry],
            cursor: 0,
            loading: true,
            engine_override: None,
            presentation_lens: PresentationLens::PageLens,
            hospitality_profile,
            lookdev_session: None,
            epistemic_badge: None,
            source_whisper: SourceWhisperState::default(),
        };
        tab.reset_surface_for_current_route(default_tier);
        tab
    }

    fn current(&self) -> &NavigationEntry {
        &self.history[self.cursor]
    }

    fn effective_kind_and_surface(&self) -> (TabKind, ViewportSurfaceKind) {
        let entry = self.current();
        match self.engine_override {
            Some(EngineOverride::Native3D) => {
                (TabKind::World3D, ViewportSurfaceKind::Webizen3dEtalon)
            }
            Some(EngineOverride::WebWasm) => (TabKind::Web2D, ViewportSurfaceKind::Chora2dEtalon),
            None => (entry.route.tab_kind, entry.route.surface_kind),
        }
    }

    fn reset_surface_for_current_route(&mut self, default_tier: HardwareTierEmulator) {
        let (kind, surface) = self.effective_kind_and_surface();
        let entry = self.current();
        if is_legacy_web_isolated(&entry.route, kind, surface) {
            self.presentation_lens = PresentationLens::PageLens;
            self.lookdev_session = None;
            self.epistemic_badge = None;
            self.source_whisper = SourceWhisperState::default();
        } else {
            self.presentation_lens = default_lens_for_route(&entry.route, kind, surface);
            self.lookdev_session =
                Some(LookDevSessionState::with_hardware_tier(default_tier).unwrap_or_default());
            self.epistemic_badge = Some(EpistemicBadge::default());
            self.source_whisper = SourceWhisperState::default();
        }
    }

    fn snapshot(&self, active: bool) -> TabSnapshot {
        let entry = self.current();
        let (kind, surface_kind) = self.effective_kind_and_surface();
        let isolated = is_legacy_web_isolated(&entry.route, kind, surface_kind);
        let (presentation_lens, lookdev_session, epistemic_badge, source_whisper) = if isolated {
            (
                PresentationLens::PageLens,
                None,
                None,
                SourceWhisperState::default(),
            )
        } else {
            (
                self.presentation_lens,
                self.lookdev_session.clone(),
                self.epistemic_badge,
                self.source_whisper.clone(),
            )
        };
        TabSnapshot {
            id: self.id,
            title: entry.title.clone(),
            uri: entry.uri.clone(),
            kind,
            surface_kind,
            security_badge: entry.route.security_badge,
            native_world: entry.route.native_world.clone(),
            engine_override: self.engine_override,
            can_go_back: self.cursor > 0,
            can_go_forward: self.cursor + 1 < self.history.len(),
            loading: self.loading,
            active,
            presentation_lens,
            hospitality_profile: self.hospitality_profile,
            lookdev_session,
            epistemic_badge,
            source_whisper,
        }
    }
}

/// Manages open dual-stack tabs and active selection.
#[derive(Clone, Debug)]
pub struct TabManager {
    next_id: u64,
    tabs: Vec<TabState>,
    active_tab: Option<TabId>,
    router: DualStackRouter,
    hospitality_profile: HospitalityProfile,
    default_hardware_tier: HardwareTierEmulator,
}

impl Default for TabManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active_tab: None,
            router: DualStackRouter::new(),
            hospitality_profile: HospitalityProfile::SereneHospitalityDefault,
            default_hardware_tier: HardwareTierEmulator::H3Desktop,
        }
    }

    pub fn hospitality_profile(&self) -> HospitalityProfile {
        self.hospitality_profile
    }

    pub fn set_hospitality_profile(&mut self, profile: HospitalityProfile) {
        self.hospitality_profile = profile;
        for tab in &mut self.tabs {
            tab.hospitality_profile = profile;
        }
    }

    pub fn default_hardware_tier(&self) -> HardwareTierEmulator {
        self.default_hardware_tier
    }

    pub fn set_default_hardware_tier(
        &mut self,
        tier: HardwareTierEmulator,
    ) -> Result<(), LookDevError> {
        tier.validate()?;
        self.default_hardware_tier = tier;
        Ok(())
    }

    pub fn active_tab_id(&self) -> Option<TabId> {
        self.active_tab
    }

    pub fn open_tab(&mut self, target: &str) -> Result<TabId, RoutingError> {
        let route = self.router.resolve(target, None)?;
        let id = TabId(self.next_id);
        self.next_id += 1;

        let title = default_title_for_route(&route);
        let entry = NavigationEntry {
            uri: route.normalized_uri.clone(),
            title,
            route,
        };
        self.tabs.push(TabState::new(
            id,
            entry,
            self.hospitality_profile,
            self.default_hardware_tier,
        ));
        self.active_tab = Some(id);
        Ok(id)
    }

    pub fn navigate_active(&mut self, target: &str) -> Result<TabSnapshot, RoutingError> {
        let active_id = match self.active_tab {
            Some(id) => id,
            None => self.open_tab(target)?,
        };
        self.navigate_tab(active_id, target)
    }

    pub fn navigate_tab(&mut self, id: TabId, target: &str) -> Result<TabSnapshot, RoutingError> {
        let route = self.router.resolve(target, None)?;
        let title = default_title_for_route(&route);
        let default_tier = self.default_hardware_tier;
        let tab = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(RoutingError::EmptyTarget)?;

        tab.history.truncate(tab.cursor + 1);
        tab.history.push(NavigationEntry {
            uri: route.normalized_uri.clone(),
            title,
            route,
        });
        tab.cursor = tab.history.len() - 1;
        tab.loading = true;
        tab.engine_override = None;
        tab.reset_surface_for_current_route(default_tier);
        Ok(tab.snapshot(self.active_tab == Some(id)))
    }

    /// Promotes a tab whose fetched HTML declared `<canvas id="native-world" ...>` to `World3D`
    /// unless the user explicitly pinned `EngineOverride::WebWasm`.
    pub fn promote_native_world(
        &mut self,
        id: TabId,
        decl: NativeWorldDeclaration,
    ) -> Option<TabSnapshot> {
        let active = self.active_tab == Some(id);
        let default_tier = self.default_hardware_tier;
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        let entry = &mut tab.history[tab.cursor];
        entry.route.native_world = Some(decl);
        entry.route.tab_kind = TabKind::World3D;
        entry.route.surface_kind = ViewportSurfaceKind::Webizen3dEtalon;
        entry.route.security_badge = SecurityBadge::QualiaHumanCentric;
        tab.reset_surface_for_current_route(default_tier);
        Some(tab.snapshot(active))
    }

    /// Toggles a declarative native-world tab between `Spatial Lens` and `Web / WASM` modes.
    ///
    /// Fail-closed dual-stack isolation:
    /// - Native Qualia/Webizen/Solid routes NEVER downgrade to legacy compatibility.
    /// - Plain `http://`/`https://` legacy tabs without a `native_world` contract NEVER escalate.
    pub fn toggle_engine_mode(&mut self, id: TabId) -> Option<TabSnapshot> {
        let active = self.active_tab == Some(id);
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        let entry = tab.current();
        if is_native_non_downgrade_target(&entry.route.normalized_uri) {
            return None;
        }
        let (cur_kind, _) = tab.effective_kind_and_surface();
        if cur_kind == TabKind::Web2D && entry.route.native_world.is_none() {
            return None;
        }
        tab.engine_override = match cur_kind {
            TabKind::World3D | TabKind::HybridSpatialWeb => Some(EngineOverride::WebWasm),
            TabKind::Web2D => Some(EngineOverride::Native3D),
        };
        Some(tab.snapshot(active))
    }

    fn native_tab(
        &self,
        id: TabId,
        cap: NativeSurfaceCapability,
    ) -> Result<&TabState, TabSurfaceError> {
        let tab = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .ok_or(TabSurfaceError::TabNotFound(id))?;
        let (kind, surface) = tab.effective_kind_and_surface();
        guard_native_capability(&tab.current().route, kind, surface, cap)?;
        Ok(tab)
    }

    fn native_tab_mut(
        &mut self,
        id: TabId,
        cap: NativeSurfaceCapability,
    ) -> Result<(&mut TabState, bool), TabSurfaceError> {
        let active = self.active_tab == Some(id);
        let tab = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(TabSurfaceError::TabNotFound(id))?;
        let (kind, surface) = tab.effective_kind_and_surface();
        guard_native_capability(&tab.current().route, kind, surface, cap)?;
        Ok((tab, active))
    }

    /// Switches the active presentation lens (`SpatialLens`, `PageLens`, `MapLens`) fail-closed.
    pub fn set_tab_presentation_lens(
        &mut self,
        id: TabId,
        lens: PresentationLens,
    ) -> Result<TabSnapshot, TabSurfaceError> {
        let active = self.active_tab == Some(id);
        let tab = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(TabSurfaceError::TabNotFound(id))?;
        let (kind, surface) = tab.effective_kind_and_surface();
        tab.presentation_lens = guard_presentation_lens(&tab.current().route, kind, surface, lens)?;
        Ok(tab.snapshot(active))
    }

    /// Smoothly uplifts the tab's Assistive Micro Lens scale (`10^2 m -> 10^-3 m -> 10^-6 m`).
    pub fn uplift_tab_micro_lens(
        &mut self,
        id: TabId,
        target_scale_m: f64,
        blend_t: f64,
    ) -> Result<TabSnapshot, TabSurfaceError> {
        let (tab, active) =
            self.native_tab_mut(id, NativeSurfaceCapability::AssistiveMicroLensMeronymy)?;
        tab.presentation_lens = tab.presentation_lens.uplift_micro_lens(target_scale_m, blend_t)?;
        Ok(tab.snapshot(active))
    }

    /// Applies a zero-rebuild live Look-Dev delta to a native tab fail-closed.
    pub fn apply_tab_lookdev_delta(
        &mut self,
        id: TabId,
        delta: &LookDevLiveDelta,
    ) -> Result<(TabSnapshot, LookDevDeltaReceipt), TabSurfaceError> {
        let default_tier = self.default_hardware_tier;
        let (tab, active) =
            self.native_tab_mut(id, NativeSurfaceCapability::LookDevStudioSession)?;
        let session = tab.lookdev_session.get_or_insert_with(|| {
            LookDevSessionState::with_hardware_tier(default_tier).unwrap_or_default()
        });
        let receipt = session.apply_live_delta(delta)?;
        Ok((tab.snapshot(active), receipt))
    }

    /// Updates a native tab's `EpistemicBadge` and returns its fail-closed diagnostics.
    pub fn set_tab_epistemic_badge(
        &mut self,
        id: TabId,
        badge: EpistemicBadge,
    ) -> Result<Vec<AssistiveDiagnostic>, TabSurfaceError> {
        let (tab, _) = self.native_tab_mut(id, NativeSurfaceCapability::SourceWhisperQ42)?;
        let diagnostics = evaluate_assistive_diagnostics(&badge);
        tab.epistemic_badge = Some(badge);
        Ok(diagnostics)
    }

    /// Evaluates fail-closed assistive diagnostics for a native tab.
    pub fn tab_assistive_diagnostics(
        &self,
        id: TabId,
    ) -> Result<Vec<AssistiveDiagnostic>, TabSurfaceError> {
        let tab = self.native_tab(id, NativeSurfaceCapability::SourceWhisperQ42)?;
        Ok(evaluate_assistive_diagnostics(&tab.epistemic_badge.unwrap_or_default()))
    }

    /// Toggles opt-in `.q42` `Source Whisper` on a native tab (blocked on legacy tabs).
    pub fn toggle_tab_source_whisper(&mut self, id: TabId) -> Result<TabSnapshot, TabSurfaceError> {
        let (tab, active) = self.native_tab_mut(id, NativeSurfaceCapability::SourceWhisperQ42)?;
        tab.source_whisper.toggle();
        Ok(tab.snapshot(active))
    }

    /// Appends a validated `oa:Annotation -> .q42` whisper entry to a native tab.
    pub fn push_tab_source_whisper_annotation(
        &mut self,
        id: TabId,
        annotation: SourceWhisperAnnotation,
    ) -> Result<TabSnapshot, TabSurfaceError> {
        let (tab, active) = self.native_tab_mut(id, NativeSurfaceCapability::SourceWhisperQ42)?;
        tab.source_whisper.push_annotation(annotation)?;
        Ok(tab.snapshot(active))
    }

    pub fn go_back(&mut self, id: TabId) -> Option<TabSnapshot> {
        let active = self.active_tab == Some(id);
        let default_tier = self.default_hardware_tier;
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        if tab.cursor > 0 {
            tab.cursor -= 1;
            tab.loading = true;
            tab.engine_override = None;
            tab.reset_surface_for_current_route(default_tier);
            return Some(tab.snapshot(active));
        }
        None
    }

    pub fn go_forward(&mut self, id: TabId) -> Option<TabSnapshot> {
        let active = self.active_tab == Some(id);
        let default_tier = self.default_hardware_tier;
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        if tab.cursor + 1 < tab.history.len() {
            tab.cursor += 1;
            tab.loading = true;
            tab.engine_override = None;
            tab.reset_surface_for_current_route(default_tier);
            return Some(tab.snapshot(active));
        }
        None
    }

    pub fn set_active(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_tab = Some(id);
            true
        } else {
            false
        }
    }

    pub fn close_tab(&mut self, id: TabId) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.remove(pos);
            if self.active_tab == Some(id) {
                self.active_tab = self
                    .tabs
                    .get(pos.saturating_sub(1))
                    .or_else(|| self.tabs.first())
                    .map(|t| t.id);
            }
            true
        } else {
            false
        }
    }

    pub fn mark_loaded(&mut self, id: TabId, title: Option<String>) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.loading = false;
            if let Some(t) = title
                && !t.trim().is_empty()
            {
                tab.history[tab.cursor].title = t;
            }
        }
    }

    pub fn active_snapshot(&self) -> Option<TabSnapshot> {
        let active_id = self.active_tab?;
        self.tabs
            .iter()
            .find(|t| t.id == active_id)
            .map(|t| t.snapshot(true))
    }

    pub fn snapshots(&self) -> Vec<TabSnapshot> {
        self.tabs
            .iter()
            .map(|t| t.snapshot(self.active_tab == Some(t.id)))
            .collect()
    }
}

fn default_title_for_route(route: &DualStackRoute) -> String {
    match route.tab_kind {
        TabKind::World3D => format!("{LABEL_SPATIAL_LENS} · {}", route.normalized_uri),
        TabKind::HybridSpatialWeb => {
            format!("{LABEL_CHARACTERIZED_PLACE} · {}", route.normalized_uri)
        }
        TabKind::Web2D => route.normalized_uri.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epistemic_surface::{CommonsMaturityTier, PcPaydownAttribution};
    use crate::lens_hospitality::MICRO_LENS_CELLULAR_SCALE_M;
    use crate::lookdev_session::FaunaSensoriumProfile;

    #[test]
    fn manages_dual_stack_tabs_and_history() {
        let mut mgr = TabManager::new();
        let t1 = mgr.open_tab("qualia://chora/universe").expect("spatial tab");
        let t2 = mgr.open_tab("https://example.org").expect("2d tab");

        assert_eq!(mgr.snapshots().len(), 2);
        let snap2 = mgr.active_snapshot().unwrap();
        assert_eq!(snap2.id, t2);
        assert_eq!(snap2.kind, TabKind::Web2D);
        assert_eq!(snap2.presentation_lens, PresentationLens::PageLens);
        assert!(snap2.lookdev_session.is_none());

        assert!(mgr.set_active(t1));
        let snap1 = mgr.active_snapshot().unwrap();
        assert_eq!(snap1.kind, TabKind::World3D);
        assert_eq!(snap1.presentation_lens, PresentationLens::spatial());
        assert_eq!(
            snap1.hospitality_profile,
            HospitalityProfile::SereneHospitalityDefault
        );
        assert!(snap1.lookdev_session.is_some());

        let nav = mgr
            .navigate_active("https://w3.org")
            .expect("switch tab to 2d");
        assert_eq!(nav.kind, TabKind::Web2D);
        assert_eq!(nav.presentation_lens, PresentationLens::PageLens);
        assert!(nav.lookdev_session.is_none());
        assert!(nav.can_go_back);

        let back = mgr.go_back(t1).expect("back to spatial");
        assert_eq!(back.kind, TabKind::World3D);
        assert!(back.lookdev_session.is_some());
        assert!(back.can_go_forward);
    }

    #[test]
    fn promotes_declarative_native_world_and_toggles_between_native_3d_and_web_wasm() {
        let mut mgr = TabManager::new();
        let t = mgr.open_tab("http://127.0.0.1:8080/").unwrap();
        assert_eq!(mgr.active_snapshot().unwrap().kind, TabKind::Web2D);

        let promoted = mgr
            .promote_native_world(
                t,
                NativeWorldDeclaration {
                    boot_vibe: Some("/realms/public-construct.vibe".to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(promoted.kind, TabKind::World3D);
        assert!(promoted.native_world.is_some());

        let switched_wasm = mgr.toggle_engine_mode(t).unwrap();
        assert_eq!(switched_wasm.kind, TabKind::Web2D);
        assert_eq!(switched_wasm.engine_override, Some(EngineOverride::WebWasm));
        assert!(switched_wasm.lookdev_session.is_none());
        assert_eq!(switched_wasm.presentation_lens, PresentationLens::PageLens);

        let switched_native = mgr.toggle_engine_mode(t).unwrap();
        assert_eq!(switched_native.kind, TabKind::World3D);
        assert_eq!(
            switched_native.engine_override,
            Some(EngineOverride::Native3D)
        );
    }

    #[test]
    fn enforces_dual_stack_isolation_on_legacy_tabs_and_enables_native_controls() {
        let mut mgr = TabManager::new();
        let legacy = mgr.open_tab("https://example.org").unwrap();
        let native = mgr.open_tab("qualia://places/cotter-bend").unwrap();

        // Plain legacy tab cannot escalate or touch LookDev, Source Whisper, or Micro Lens.
        assert!(mgr.toggle_engine_mode(legacy).is_none());
        assert!(mgr.set_tab_presentation_lens(legacy, PresentationLens::MapLens).is_err());
        assert!(mgr.uplift_tab_micro_lens(legacy, 1e-3, 1.0).is_err());
        assert!(mgr.apply_tab_lookdev_delta(legacy, &LookDevLiveDelta::default()).is_err());
        assert!(mgr.toggle_tab_source_whisper(legacy).is_err());

        // Native Qualia route cannot downgrade to WebWasm.
        assert!(mgr.toggle_engine_mode(native).is_none());

        // Native tab supports one-click lens switching, micro-lens uplift, live Look-Dev, and Source Whisper.
        let map = mgr
            .set_tab_presentation_lens(native, PresentationLens::MapLens)
            .unwrap();
        assert_eq!(map.presentation_lens, PresentationLens::MapLens);
        let micro = mgr
            .uplift_tab_micro_lens(native, MICRO_LENS_CELLULAR_SCALE_M, 1.0)
            .unwrap();
        assert_eq!(micro.presentation_lens.label(), "Assistive Micro Lens");

        let (updated, receipt) = mgr
            .apply_tab_lookdev_delta(
                native,
                &LookDevLiveDelta {
                    fauna_sensorium: Some(FaunaSensoriumProfile::ThermalLwir8_14um),
                    assistive_cross_spectrum_overlay: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(receipt.revision, 1);
        assert!(!receipt.requires_rebuild);
        assert_eq!(
            updated.lookdev_session.unwrap().fauna_sensorium,
            FaunaSensoriumProfile::ThermalLwir8_14um
        );

        let diags = mgr
            .set_tab_epistemic_badge(
                native,
                EpistemicBadge {
                    tier: CommonsMaturityTier::M3,
                    confidence_score: 0.96,
                    attested_solely_by_probabilistic_agent: false,
                    uses_legacy_hex_color_fallback: false,
                    has_m64_emf_coupling: true,
                },
            )
            .unwrap();
        assert!(diags.is_empty());

        mgr.push_tab_source_whisper_annotation(
            native,
            SourceWhisperAnnotation {
                oa_target: "qualia://places/cotter-bend#riffle".to_string(),
                q42_did: "did:q42:zQmRiffle01".to_string(),
                prov_attributed_to: "did:qi:zHydrologist".to_string(),
                summary: "Riparian hydrograph reference".to_string(),
                attribution: PcPaydownAttribution::default(),
            },
        )
        .unwrap();
        let whisper_on = mgr.toggle_tab_source_whisper(native).unwrap();
        assert!(whisper_on.source_whisper.enabled);
        assert_eq!(whisper_on.source_whisper.visible_annotations().len(), 1);
    }
}
