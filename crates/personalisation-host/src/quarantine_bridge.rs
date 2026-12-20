// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed `SanctuaryQuarantineManager` bridge enforcing `collect != activate`,
//! least-privilege capability scopes, and strict dual-stack isolation so
//! personalisation `.q42` state never leaks into `http://`/`https://` legacy tabs.

use std::fmt;

use browser_core::{
    FaunaSensoriumProfile, HardwareTierEmulator, HospitalityProfile, PresentationLens, TabId,
    TabManager, validate_micro_lens_scale,
};
use browser_ext_abi::{CapabilityScope, ExtHostError, SanctuaryQuarantineManager};
use serde::{Deserialize, Serialize};

use crate::q42_preferences_n3::{N3ExportError, export_preferences_to_v19_turtle};
use crate::{HomeSurfacePreference, PersonalisationHost, ThemeProfile};

/// Minimum and maximum allowed reader font scaling factor.
pub const MIN_READER_FONT_SCALE: f32 = 0.5;
pub const MAX_READER_FONT_SCALE: f32 = 4.0;

/// Fail-closed error type for personalisation preference updates and quarantine checks.
#[derive(Clone, Debug, PartialEq)]
pub enum PersonalisationHostError {
    ExtHost(ExtHostError),
    InvalidMicroLensScale(f64),
    InvalidLens(String),
    InvalidHardwareTier(String),
    InvalidReaderFontScale(f32),
    N3Export(N3ExportError),
}

impl fmt::Display for PersonalisationHostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExtHost(e) => write!(f, "{e}"),
            Self::InvalidMicroLensScale(s) => {
                write!(f, "micro-lens scale must be finite and > 0, got {s}")
            }
            Self::InvalidLens(msg) => write!(f, "invalid presentation lens: {msg}"),
            Self::InvalidHardwareTier(msg) => write!(f, "invalid hardware tier: {msg}"),
            Self::InvalidReaderFontScale(s) => write!(
                f,
                "reader_font_scale must be finite within [{MIN_READER_FONT_SCALE}, {MAX_READER_FONT_SCALE}], got {s}"
            ),
            Self::N3Export(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PersonalisationHostError {}

impl From<ExtHostError> for PersonalisationHostError {
    fn from(err: ExtHostError) -> Self {
        Self::ExtHost(err)
    }
}

impl From<N3ExportError> for PersonalisationHostError {
    fn from(err: N3ExportError) -> Self {
        Self::N3Export(err)
    }
}

/// Sparse validated preference delta applied atomically to `PersonalisationHost`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonalisationPreferenceDelta {
    pub hospitality_profile: Option<HospitalityProfile>,
    pub preferred_lens: Option<PresentationLens>,
    pub default_micro_lens_scale_m: Option<f64>,
    pub preferred_fauna_sensorium: Option<FaunaSensoriumProfile>,
    pub assistive_cross_spectrum_overlay: Option<bool>,
    pub preferred_hardware_tier: Option<HardwareTierEmulator>,
    pub source_whisper_opt_in: Option<bool>,
    pub reader_font_scale: Option<f32>,
    pub home_preference: Option<HomeSurfacePreference>,
}

/// Read-only snapshot of personalisation preferences returned strictly to
/// authorized active `.qap` modules on native Qualia/Webizen tabs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersonalisationSnapshot {
    pub active_theme: ThemeProfile,
    pub home_preference: HomeSurfacePreference,
    pub hospitality_profile: HospitalityProfile,
    pub preferred_lens: PresentationLens,
    pub default_micro_lens_scale_m: f64,
    pub preferred_fauna_sensorium: FaunaSensoriumProfile,
    pub assistive_cross_spectrum_overlay: bool,
    pub preferred_hardware_tier: HardwareTierEmulator,
    pub source_whisper_opt_in: bool,
    pub reader_font_scale: f32,
    pub bookmark_count: usize,
}

impl PersonalisationSnapshot {
    pub fn from_host(host: &PersonalisationHost) -> Self {
        Self {
            active_theme: host.active_theme.clone(),
            home_preference: host.home_preference,
            hospitality_profile: host.hospitality_profile,
            preferred_lens: host.preferred_lens,
            default_micro_lens_scale_m: host.default_micro_lens_scale_m,
            preferred_fauna_sensorium: host.preferred_fauna_sensorium,
            assistive_cross_spectrum_overlay: host.assistive_cross_spectrum_overlay,
            preferred_hardware_tier: host.preferred_hardware_tier,
            source_whisper_opt_in: host.source_whisper_opt_in,
            reader_font_scale: host.reader_font_scale,
            bookmark_count: host.bookmarks.len(),
        }
    }
}

/// Validates and atomically commits a `PersonalisationPreferenceDelta`.
pub fn apply_validated_delta(
    host: &mut PersonalisationHost,
    delta: &PersonalisationPreferenceDelta,
) -> Result<(), PersonalisationHostError> {
    let mut next = host.clone();

    if let Some(profile) = delta.hospitality_profile {
        next.hospitality_profile = profile;
    }
    if let Some(lens) = delta.preferred_lens {
        lens.validate()
            .map_err(|e| PersonalisationHostError::InvalidLens(e.to_string()))?;
        next.preferred_lens = lens;
    }
    if let Some(scale_m) = delta.default_micro_lens_scale_m {
        let valid = validate_micro_lens_scale(scale_m)
            .map_err(|_| PersonalisationHostError::InvalidMicroLensScale(scale_m))?;
        next.default_micro_lens_scale_m = valid;
    }
    if let Some(fauna) = delta.preferred_fauna_sensorium {
        next.preferred_fauna_sensorium = fauna;
    }
    if let Some(overlay) = delta.assistive_cross_spectrum_overlay {
        next.assistive_cross_spectrum_overlay = overlay;
    }
    if let Some(tier) = delta.preferred_hardware_tier {
        tier.validate()
            .map_err(|e| PersonalisationHostError::InvalidHardwareTier(e.to_string()))?;
        next.preferred_hardware_tier = tier;
    }
    if let Some(opt_in) = delta.source_whisper_opt_in {
        next.source_whisper_opt_in = opt_in;
    }
    if let Some(scale) = delta.reader_font_scale {
        if !scale.is_finite() || !(MIN_READER_FONT_SCALE..=MAX_READER_FONT_SCALE).contains(&scale) {
            return Err(PersonalisationHostError::InvalidReaderFontScale(scale));
        }
        next.reader_font_scale = scale;
    }
    if let Some(home) = delta.home_preference {
        next.home_preference = home;
    }

    *host = next;
    Ok(())
}

/// Fail-closed check ensuring `module_id` is explicitly activated in
/// `SanctuaryQuarantineManager` (`collect != activate`), holds `capability`, and
/// that `target_tab_id` is NOT an isolated `http://`/`https://` legacy tab.
fn authorize_native_personalisation_access(
    quarantine: &SanctuaryQuarantineManager,
    tabs: &TabManager,
    module_id: &str,
    target_tab_id: TabId,
    capability: CapabilityScope,
) -> Result<(), PersonalisationHostError> {
    let (_rec, snap) =
        quarantine.authorize_capability_for_tab(tabs, module_id, target_tab_id, capability)?;
    let lower = snap.uri.to_ascii_lowercase();
    let is_legacy_isolated = snap.kind == browser_core::TabKind::Web2D
        || snap.surface_kind == browser_core::ViewportSurfaceKind::Chora2dEtalon
        || matches!(
            snap.security_badge,
            browser_core::SecurityBadge::TraditionalTls
                | browser_core::SecurityBadge::TraditionalInsecure
                | browser_core::SecurityBadge::SolidPodAuthenticated
        )
        || ((lower.starts_with("http://") || lower.starts_with("https://"))
            && snap.native_world.is_none());

    if is_legacy_isolated {
        return Err(PersonalisationHostError::ExtHost(
            ExtHostError::LegacyWebIsolationViolation {
                tab_id: target_tab_id,
                surface: snap.surface_kind,
                capability,
            },
        ));
    }
    Ok(())
}

/// Applies a `.qap`-submitted personalisation preference update fail-closed.
pub fn apply_qap_preference_update(
    host: &mut PersonalisationHost,
    quarantine: &SanctuaryQuarantineManager,
    tabs: &TabManager,
    module_id: &str,
    target_tab_id: TabId,
    delta: &PersonalisationPreferenceDelta,
) -> Result<(), PersonalisationHostError> {
    authorize_native_personalisation_access(
        quarantine,
        tabs,
        module_id,
        target_tab_id,
        CapabilityScope::WritePersonalPreferences,
    )?;
    apply_validated_delta(host, delta)
}

/// Reads a personalisation snapshot for an authorized native tab (never leaks into `http(s)`).
pub fn read_preferences_for_tab(
    host: &PersonalisationHost,
    quarantine: &SanctuaryQuarantineManager,
    tabs: &TabManager,
    module_id: &str,
    target_tab_id: TabId,
) -> Result<PersonalisationSnapshot, PersonalisationHostError> {
    authorize_native_personalisation_access(
        quarantine,
        tabs,
        module_id,
        target_tab_id,
        CapabilityScope::ReadPersonalPreferences,
    )?;
    Ok(PersonalisationSnapshot::from_host(host))
}

/// Exports v1.9 Turtle/N3 preferences exclusively for an authorized native tab.
pub fn export_v19_turtle_for_tab(
    host: &PersonalisationHost,
    quarantine: &SanctuaryQuarantineManager,
    tabs: &TabManager,
    module_id: &str,
    target_tab_id: TabId,
    fiduciary_uri: &str,
) -> Result<String, PersonalisationHostError> {
    authorize_native_personalisation_access(
        quarantine,
        tabs,
        module_id,
        target_tab_id,
        CapabilityScope::ReadPersonalPreferences,
    )?;
    Ok(export_preferences_to_v19_turtle(host, fiduciary_uri)?)
}
