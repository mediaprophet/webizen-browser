// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Zero-rebuild live Look-Dev studio session state and Anvil hardware-tier
//! emulator (`H0Phone`..`H6MultiDisplay`) for native Webizen viewports.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Fail-closed validation errors for Look-Dev live parameter deltas and display rigs.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum LookDevError {
    #[error("non-finite floating-point value for field '{field}'")]
    NonFinite { field: &'static str },
    #[error("field '{field}' value {value} out of allowed range [{min}, {max}]")]
    OutOfRange { field: &'static str, value: f32, min: f32, max: f32 },
    #[error("field '{field}' must be strictly positive, got {value}")]
    MustBePositive { field: &'static str, value: f32 },
    #[error("field '{field}' must be non-negative, got {value}")]
    MustBeNonNegative { field: &'static str, value: f32 },
    #[error("identifier for '{field}' must not be empty or whitespace")]
    EmptyIdentifier { field: &'static str },
    #[error("display rig counts must all be >= 1 (hosts={host_count}, gpus={gpu_count}, displays={display_count})")]
    InvalidDisplayRig { host_count: u32, gpu_count: u32, display_count: u32 },
    #[error("look-dev revision counter overflow")]
    RevisionOverflow,
}

/// Output tonemapping curve selectable live without shader rebuilds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TonemapperCurve {
    #[default]
    AgXPunchy,
    Aces,
    Neutral,
}

/// Physical optical camera lens parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraLensParams {
    pub focal_length_mm: f32,
    pub aperture_f_stop: f32,
    pub focus_distance_m: f32,
}

impl Default for CameraLensParams {
    fn default() -> Self {
        Self { focal_length_mm: 35.0, aperture_f_stop: 4.0, focus_distance_m: 10.0 }
    }
}

impl CameraLensParams {
    pub fn validate(&self) -> Result<(), LookDevError> {
        validate_positive("camera_lens.focal_length_mm", self.focal_length_mm)?;
        validate_positive("camera_lens.aperture_f_stop", self.aperture_f_stop)?;
        validate_positive("camera_lens.focus_distance_m", self.focus_distance_m)
    }
}

/// Typed override value for live procedural Material DAG parameter updates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum MaterialDagParamValue {
    Float(f32),
    Vec3([f32; 3]),
    Bool(bool),
    Int(i64),
}

impl MaterialDagParamValue {
    pub fn validate(&self) -> Result<(), LookDevError> {
        match *self {
            Self::Float(v) if !v.is_finite() => Err(LookDevError::NonFinite {
                field: "material_dag_override.float",
            }),
            Self::Vec3(arr) if !arr.iter().all(|c| c.is_finite()) => Err(LookDevError::NonFinite {
                field: "material_dag_override.vec3",
            }),
            _ => Ok(()),
        }
    }
}

/// Multi-species and cross-spectrum observer sensorium profile (`WP-SOTA-16` / `WP-SOTA-18`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FaunaSensoriumProfile {
    #[default]
    HumanTrichromatic,
    PollinatorAvianUv300_400nm,
    ThermalLwir8_14um,
    StokesPolarization,
    GeomagneticInclination,
}

impl FaunaSensoriumProfile {
    pub const fn requires_cross_spectrum_transposition(self) -> bool {
        !matches!(self, Self::HumanTrichromatic)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::HumanTrichromatic => "Human Trichromatic (380-780 nm)",
            Self::PollinatorAvianUv300_400nm => "Pollinator / Avian UV (300-400 nm)",
            Self::ThermalLwir8_14um => "Thermal LWIR (8-14 um)",
            Self::StokesPolarization => "Stokes Polarization (S0-S3)",
            Self::GeomagneticInclination => "Geomagnetic Inclination",
        }
    }
}

/// Topology-agnostic multi-display rig summary (zero hardcoded upper display caps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayRigSummary {
    pub host_count: u32,
    pub gpu_count: u32,
    pub display_count: u32,
}

impl Default for DisplayRigSummary {
    fn default() -> Self {
        Self { host_count: 1, gpu_count: 1, display_count: 1 }
    }
}

impl DisplayRigSummary {
    pub fn new(host_count: u32, gpu_count: u32, display_count: u32) -> Result<Self, LookDevError> {
        let rig = Self { host_count, gpu_count, display_count };
        rig.validate()?;
        Ok(rig)
    }

    pub fn validate(&self) -> Result<(), LookDevError> {
        if self.host_count < 1 || self.gpu_count < 1 || self.display_count < 1 {
            return Err(LookDevError::InvalidDisplayRig {
                host_count: self.host_count,
                gpu_count: self.gpu_count,
                display_count: self.display_count,
            });
        }
        Ok(())
    }
}

/// One-click Anvil hardware-tier preview emulator (`H0Phone`..`H6MultiDisplay`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HardwareTierEmulator {
    H0Phone,
    H1Mobile,
    #[default]
    H3Desktop,
    H5Cinema,
    H6MultiDisplay(DisplayRigSummary),
}

impl HardwareTierEmulator {
    pub fn h6_multi_display(
        host_count: u32,
        gpu_count: u32,
        display_count: u32,
    ) -> Result<Self, LookDevError> {
        Ok(Self::H6MultiDisplay(DisplayRigSummary::new(host_count, gpu_count, display_count)?))
    }

    pub fn validate(&self) -> Result<(), LookDevError> {
        if let Self::H6MultiDisplay(rig) = self {
            rig.validate()?;
        }
        Ok(())
    }

    pub const fn display_rig_summary(&self) -> DisplayRigSummary {
        match *self {
            Self::H6MultiDisplay(rig) => rig,
            _ => DisplayRigSummary { host_count: 1, gpu_count: 1, display_count: 1 },
        }
    }

    pub const fn tier_code(&self) -> &'static str {
        match self {
            Self::H0Phone => "H0",
            Self::H1Mobile => "H1",
            Self::H3Desktop => "H3",
            Self::H5Cinema => "H5",
            Self::H6MultiDisplay(_) => "H6",
        }
    }

    pub const fn label(&self) -> &'static str {
        match self {
            Self::H0Phone => "H0 Phone",
            Self::H1Mobile => "H1 Mobile",
            Self::H3Desktop => "H3 Desktop",
            Self::H5Cinema => "H5 Cinema",
            Self::H6MultiDisplay(_) => "H6 Multi-Display",
        }
    }
}

/// Deterministic receipt returned by `LookDevSessionState::apply_live_delta`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookDevDeltaReceipt {
    pub revision: u64,
    pub requires_rebuild: bool,
    pub fields_updated: u32,
}

/// Sparse live parameter delta applied to `LookDevSessionState` with zero rebuilds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookDevLiveDelta {
    pub sun_azimuth_deg: Option<f32>,
    pub sun_elevation_deg: Option<f32>,
    pub sky_turbidity: Option<f32>,
    pub exposure_ev: Option<f32>,
    pub tonemapper: Option<TonemapperCurve>,
    pub lut_3d_id: Option<Option<String>>,
    pub scatter_density_multiplier: Option<f32>,
    pub material_dag_overrides: BTreeMap<String, Option<MaterialDagParamValue>>,
    pub camera_lens: Option<CameraLensParams>,
    pub fauna_sensorium: Option<FaunaSensoriumProfile>,
    pub assistive_cross_spectrum_overlay: Option<bool>,
    pub hardware_tier: Option<HardwareTierEmulator>,
}

impl LookDevLiveDelta {
    pub fn is_empty(&self) -> bool {
        self.sun_azimuth_deg.is_none()
            && self.sun_elevation_deg.is_none()
            && self.sky_turbidity.is_none()
            && self.exposure_ev.is_none()
            && self.tonemapper.is_none()
            && self.lut_3d_id.is_none()
            && self.scatter_density_multiplier.is_none()
            && self.material_dag_overrides.is_empty()
            && self.camera_lens.is_none()
            && self.fauna_sensorium.is_none()
            && self.assistive_cross_spectrum_overlay.is_none()
            && self.hardware_tier.is_none()
    }
}

/// Live Look-Dev studio state attached strictly to native Webizen/Qualia tabs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookDevSessionState {
    pub revision: u64,
    pub sun_azimuth_deg: f32,
    pub sun_elevation_deg: f32,
    pub sky_turbidity: f32,
    pub exposure_ev: f32,
    pub tonemapper: TonemapperCurve,
    pub lut_3d_id: Option<String>,
    pub scatter_density_multiplier: f32,
    pub material_dag_overrides: BTreeMap<String, MaterialDagParamValue>,
    pub camera_lens: CameraLensParams,
    pub fauna_sensorium: FaunaSensoriumProfile,
    pub assistive_cross_spectrum_overlay: bool,
    pub hardware_tier: HardwareTierEmulator,
}

impl Default for LookDevSessionState {
    fn default() -> Self {
        Self {
            revision: 0,
            sun_azimuth_deg: 135.0,
            sun_elevation_deg: 38.0,
            sky_turbidity: 2.5,
            exposure_ev: 0.0,
            tonemapper: TonemapperCurve::AgXPunchy,
            lut_3d_id: None,
            scatter_density_multiplier: 1.0,
            material_dag_overrides: BTreeMap::new(),
            camera_lens: CameraLensParams::default(),
            fauna_sensorium: FaunaSensoriumProfile::HumanTrichromatic,
            assistive_cross_spectrum_overlay: false,
            hardware_tier: HardwareTierEmulator::H3Desktop,
        }
    }
}

impl LookDevSessionState {
    pub fn with_hardware_tier(tier: HardwareTierEmulator) -> Result<Self, LookDevError> {
        tier.validate()?;
        Ok(Self { hardware_tier: tier, ..Self::default() })
    }

    /// Applies a validated live parameter delta atomically with monotonic `revision`
    /// and zero Rust/WASM rebuilds (`requires_rebuild == false`).
    pub fn apply_live_delta(&mut self, delta: &LookDevLiveDelta) -> Result<LookDevDeltaReceipt, LookDevError> {
        if delta.is_empty() {
            return Ok(LookDevDeltaReceipt { revision: self.revision, requires_rebuild: false, fields_updated: 0 });
        }
        let mut next = self.clone();
        let mut fields_updated = 0u32;

        if let Some(v) = delta.sun_azimuth_deg {
            if !v.is_finite() {
                return Err(LookDevError::NonFinite { field: "sun_azimuth_deg" });
            }
            next.sun_azimuth_deg = v.rem_euclid(360.0);
            fields_updated += 1;
        }
        if let Some(v) = delta.sun_elevation_deg {
            validate_range("sun_elevation_deg", v, -90.0, 90.0)?;
            next.sun_elevation_deg = v;
            fields_updated += 1;
        }
        let mut set_range = |field, opt: Option<f32>, min, max, dst: &mut f32| -> Result<(), LookDevError> {
            if let Some(v) = opt {
                validate_range(field, v, min, max)?;
                *dst = v;
                fields_updated += 1;
            }
            Ok(())
        };
        set_range("sky_turbidity", delta.sky_turbidity, 1.0, 20.0, &mut next.sky_turbidity)?;
        set_range("exposure_ev", delta.exposure_ev, -16.0, 16.0, &mut next.exposure_ev)?;
        if let Some(t) = delta.tonemapper { next.tonemapper = t; fields_updated += 1; }
        if let Some(ref maybe_lut) = delta.lut_3d_id {
            next.lut_3d_id = match maybe_lut {
                Some(id) if id.trim().is_empty() => return Err(LookDevError::EmptyIdentifier { field: "lut_3d_id" }),
                Some(id) => Some(id.trim().to_string()),
                None => None,
            };
            fields_updated += 1;
        }
        if let Some(v) = delta.scatter_density_multiplier {
            validate_non_negative("scatter_density_multiplier", v)?;
            next.scatter_density_multiplier = v;
            fields_updated += 1;
        }
        for (key, maybe_val) in &delta.material_dag_overrides {
            if key.trim().is_empty() {
                return Err(LookDevError::EmptyIdentifier { field: "material_dag_overrides.key" });
            }
            match maybe_val {
                Some(val) => { val.validate()?; next.material_dag_overrides.insert(key.clone(), *val); }
                None => { next.material_dag_overrides.remove(key); }
            }
            fields_updated += 1;
        }
        if let Some(lens) = delta.camera_lens { lens.validate()?; next.camera_lens = lens; fields_updated += 1; }
        if let Some(profile) = delta.fauna_sensorium { next.fauna_sensorium = profile; fields_updated += 1; }
        if let Some(overlay) = delta.assistive_cross_spectrum_overlay {
            next.assistive_cross_spectrum_overlay = overlay;
            fields_updated += 1;
        }
        if let Some(tier) = delta.hardware_tier { tier.validate()?; next.hardware_tier = tier; fields_updated += 1; }

        next.revision = self.revision.checked_add(1).ok_or(LookDevError::RevisionOverflow)?;
        *self = next;
        Ok(LookDevDeltaReceipt { revision: self.revision, requires_rebuild: false, fields_updated })
    }
}

fn validate_range(field: &'static str, value: f32, min: f32, max: f32) -> Result<(), LookDevError> {
    if !value.is_finite() { return Err(LookDevError::NonFinite { field }); }
    if !(min..=max).contains(&value) { return Err(LookDevError::OutOfRange { field, value, min, max }); }
    Ok(())
}

fn validate_positive(field: &'static str, value: f32) -> Result<(), LookDevError> {
    if !value.is_finite() { return Err(LookDevError::NonFinite { field }); }
    if value <= 0.0 { return Err(LookDevError::MustBePositive { field, value }); }
    Ok(())
}

fn validate_non_negative(field: &'static str, value: f32) -> Result<(), LookDevError> {
    if !value.is_finite() { return Err(LookDevError::NonFinite { field }); }
    if value < 0.0 { return Err(LookDevError::MustBeNonNegative { field, value }); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_delta_updates_deterministically_with_monotonic_revision_and_zero_rebuilds() {
        let mut session = LookDevSessionState::default();
        let mut overrides = BTreeMap::new();
        overrides.insert("bark.roughness_scale".to_string(), Some(MaterialDagParamValue::Float(0.72)));
        overrides.insert("moss.tint".to_string(), Some(MaterialDagParamValue::Vec3([0.18, 0.34, 0.14])));
        let delta = LookDevLiveDelta {
            sun_azimuth_deg: Some(405.0),
            sun_elevation_deg: Some(24.5),
            sky_turbidity: Some(3.2),
            exposure_ev: Some(-0.5),
            tonemapper: Some(TonemapperCurve::Aces),
            lut_3d_id: Some(Some("lut:agx-riparian-v1".to_string())),
            scatter_density_multiplier: Some(1.35),
            material_dag_overrides: overrides,
            camera_lens: Some(CameraLensParams { focal_length_mm: 50.0, aperture_f_stop: 2.8, focus_distance_m: 4.5 }),
            fauna_sensorium: Some(FaunaSensoriumProfile::PollinatorAvianUv300_400nm),
            assistive_cross_spectrum_overlay: Some(true),
            hardware_tier: Some(HardwareTierEmulator::h6_multi_display(4, 8, 64).unwrap()),
        };

        let r1 = session.apply_live_delta(&delta).unwrap();
        assert_eq!(r1.revision, 1);
        assert!(!r1.requires_rebuild);
        assert_eq!(session.sun_azimuth_deg, 45.0);
        assert_eq!(session.tonemapper, TonemapperCurve::Aces);
        assert_eq!(session.lut_3d_id.as_deref(), Some("lut:agx-riparian-v1"));
        assert_eq!(session.fauna_sensorium, FaunaSensoriumProfile::PollinatorAvianUv300_400nm);
        assert!(session.assistive_cross_spectrum_overlay);
        assert_eq!(session.hardware_tier.display_rig_summary(), DisplayRigSummary { host_count: 4, gpu_count: 8, display_count: 64 });

        let r2 = session.apply_live_delta(&LookDevLiveDelta { lut_3d_id: Some(None), hardware_tier: Some(HardwareTierEmulator::H0Phone), ..Default::default() }).unwrap();
        assert_eq!(r2.revision, 2);
        assert!(!r2.requires_rebuild);
        assert!(session.lut_3d_id.is_none());
        assert_eq!(session.hardware_tier, HardwareTierEmulator::H0Phone);
    }

    #[test]
    fn invalid_delta_fails_closed_without_mutating_state_or_revision() {
        let mut session = LookDevSessionState::default();
        let before = session.clone();
        let bad = LookDevLiveDelta {
            exposure_ev: Some(1.5),
            camera_lens: Some(CameraLensParams { focal_length_mm: -24.0, aperture_f_stop: 2.8, focus_distance_m: 3.0 }),
            ..Default::default()
        };
        assert!(session.apply_live_delta(&bad).is_err());
        assert_eq!(session, before);
        assert!(HardwareTierEmulator::h6_multi_display(0, 1, 1).is_err());
        assert!(HardwareTierEmulator::h6_multi_display(1, 0, 1).is_err());
        assert!(HardwareTierEmulator::h6_multi_display(1, 1, 0).is_err());
        assert!(HardwareTierEmulator::h6_multi_display(32, 64, 512).is_ok());
    }
}
