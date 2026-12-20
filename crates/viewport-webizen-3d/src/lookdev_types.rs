// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Wire-compatible live Look-Dev, `H0..H6MultiDisplay` tier emulator, and Multi-Lens
//! data types for `viewport-webizen-3d`.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Canonical calm, non-coercive default hospitality profile identifier.
pub const SERENE_HOSPITALITY_DEFAULT_ID: &str = "serene-hospitality-default";
/// Minimum supported Assistive Micro Lens physical scale (1 micrometer).
pub const MICRO_LENS_MIN_SCALE_M: f64 = 1.0e-6;
/// Maximum supported Assistive Micro Lens physical scale (100 meters).
pub const MICRO_LENS_MAX_SCALE_M: f64 = 1.0e2;
/// Full-frame 35mm vertical sensor aperture height (mm) used for FOV derivation.
const SENSOR_HEIGHT_MM: f32 = 24.0;

/// Fail-closed validation errors for live Look-Dev parameters and Multi-Lens switches.
#[derive(Clone, Debug, PartialEq)]
pub enum LookDevLiveError {
    NonFinite { field: &'static str },
    OutOfRange { field: &'static str, value: f64, min: f64, max: f64 },
    InvalidDisplayRig { host_count: u32, gpu_count: u32, display_count: u32 },
    EmptyIdentifier { field: &'static str },
    RevisionOverflow,
}

impl fmt::Display for LookDevLiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "non-finite value for '{field}'"),
            Self::OutOfRange { field, value, min, max } => {
                write!(f, "'{field}' value {value} out of allowed range [{min}, {max}]")
            }
            Self::InvalidDisplayRig { host_count, gpu_count, display_count } => write!(
                f,
                "display rig counts must all be >= 1 (hosts={host_count}, gpus={gpu_count}, displays={display_count})"
            ),
            Self::EmptyIdentifier { field } => write!(f, "identifier '{field}' must not be empty"),
            Self::RevisionOverflow => write!(f, "applied_revision overflow"),
        }
    }
}

impl std::error::Error for LookDevLiveError {}

/// Live tonemapping curve (wire-compatible with `browser_core::TonemapperCurve`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ViewportTonemapper {
    #[default]
    AgXPunchy,
    Aces,
    Neutral,
}

impl ViewportTonemapper {
    pub const fn as_code(self) -> u32 {
        match self {
            Self::AgXPunchy => 0,
            Self::Aces => 1,
            Self::Neutral => 2,
        }
    }

    pub const fn as_label(self) -> &'static str {
        match self {
            Self::AgXPunchy => "AgX Punchy",
            Self::Aces => "ACES",
            Self::Neutral => "Neutral",
        }
    }
}

/// Multi-species observer sensorium profile (wire-compatible with `browser_core::FaunaSensoriumProfile`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ViewportFaunaSensorium {
    #[default]
    HumanTrichromatic,
    PollinatorAvianUv300_400nm,
    ThermalLwir8_14um,
    StokesPolarization,
    GeomagneticInclination,
}

impl ViewportFaunaSensorium {
    pub const fn as_code(self) -> u32 {
        match self {
            Self::HumanTrichromatic => 0,
            Self::PollinatorAvianUv300_400nm => 1,
            Self::ThermalLwir8_14um => 2,
            Self::StokesPolarization => 3,
            Self::GeomagneticInclination => 4,
        }
    }
}

/// Topology-agnostic multi-display rig descriptor with zero hardcoded display/GPU/host caps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportDisplayRig {
    pub host_count: u32,
    pub gpu_count: u32,
    pub display_count: u32,
}

impl Default for ViewportDisplayRig {
    fn default() -> Self {
        Self { host_count: 1, gpu_count: 1, display_count: 1 }
    }
}

impl ViewportDisplayRig {
    pub fn new(host_count: u32, gpu_count: u32, display_count: u32) -> Result<Self, LookDevLiveError> {
        let rig = Self { host_count, gpu_count, display_count };
        rig.validate()?;
        Ok(rig)
    }

    pub fn validate(&self) -> Result<(), LookDevLiveError> {
        if self.host_count < 1 || self.gpu_count < 1 || self.display_count < 1 {
            return Err(LookDevLiveError::InvalidDisplayRig {
                host_count: self.host_count,
                gpu_count: self.gpu_count,
                display_count: self.display_count,
            });
        }
        Ok(())
    }
}

/// Hardware tier preview emulator (`H0Phone`..`H6MultiDisplay`, wire-compatible with `browser_core`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ViewportHardwareTier {
    H0Phone,
    H1Mobile,
    #[default]
    H3Desktop,
    H5Cinema,
    H6MultiDisplay(ViewportDisplayRig),
}

impl ViewportHardwareTier {
    pub fn validate(&self) -> Result<(), LookDevLiveError> {
        if let Self::H6MultiDisplay(rig) = self {
            rig.validate()?;
        }
        Ok(())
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

    pub const fn budget(&self) -> TierEmulatorBudget {
        match *self {
            Self::H0Phone => TierEmulatorBudget {
                shadows_enabled: false,
                ssao_enabled: false,
                water_quality: 0,
                seam_safe_multi_display: false,
                display_rig: ViewportDisplayRig { host_count: 1, gpu_count: 1, display_count: 1 },
            },
            Self::H1Mobile => TierEmulatorBudget {
                shadows_enabled: true,
                ssao_enabled: false,
                water_quality: 1,
                seam_safe_multi_display: false,
                display_rig: ViewportDisplayRig { host_count: 1, gpu_count: 1, display_count: 1 },
            },
            Self::H3Desktop => TierEmulatorBudget {
                shadows_enabled: true,
                ssao_enabled: true,
                water_quality: 2,
                seam_safe_multi_display: false,
                display_rig: ViewportDisplayRig { host_count: 1, gpu_count: 1, display_count: 1 },
            },
            Self::H5Cinema => TierEmulatorBudget {
                shadows_enabled: true,
                ssao_enabled: true,
                water_quality: 3,
                seam_safe_multi_display: false,
                display_rig: ViewportDisplayRig { host_count: 1, gpu_count: 1, display_count: 1 },
            },
            Self::H6MultiDisplay(rig) => TierEmulatorBudget {
                shadows_enabled: true,
                ssao_enabled: false,
                water_quality: 3,
                seam_safe_multi_display: true,
                display_rig: rig,
            },
        }
    }
}

/// Live render feature budget derived from [`ViewportHardwareTier`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierEmulatorBudget {
    pub shadows_enabled: bool,
    pub ssao_enabled: bool,
    pub water_quality: u32,
    pub seam_safe_multi_display: bool,
    pub display_rig: ViewportDisplayRig,
}

/// Typed live Material DAG parameter override (wire-compatible with `browser_core::MaterialDagParamValue`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewportMaterialOverride {
    Float(f32),
    Vec3([f32; 3]),
    Bool(bool),
    Int(i64),
}

impl ViewportMaterialOverride {
    pub fn validate(&self) -> Result<(), LookDevLiveError> {
        match *self {
            Self::Float(v) if !v.is_finite() => Err(LookDevLiveError::NonFinite {
                field: "material_dag_overrides.float",
            }),
            Self::Vec3(arr) if !arr.iter().all(|c| c.is_finite()) => Err(LookDevLiveError::NonFinite {
                field: "material_dag_overrides.vec3",
            }),
            _ => Ok(()),
        }
    }
}

/// Physical camera lens controls converted live to vertical FOV without rebuilds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportCameraLens {
    pub focal_length_mm: f32,
    pub aperture_f_stop: f32,
    pub focus_distance_m: f32,
}

impl Default for ViewportCameraLens {
    fn default() -> Self {
        Self { focal_length_mm: 35.0, aperture_f_stop: 4.0, focus_distance_m: 10.0 }
    }
}

impl ViewportCameraLens {
    pub fn validate(&self) -> Result<f32, LookDevLiveError> {
        validate_f32_range("camera_lens.focal_length_mm", self.focal_length_mm, 8.0, 600.0)?;
        validate_f32_range("camera_lens.aperture_f_stop", self.aperture_f_stop, 0.7, 64.0)?;
        validate_f32_range("camera_lens.focus_distance_m", self.focus_distance_m, 0.01, 100_000.0)?;
        let fov_deg = (2.0 * (SENSOR_HEIGHT_MM / (2.0 * self.focal_length_mm)).atan()).to_degrees();
        validate_f32_range("camera_lens.vertical_fov_deg", fov_deg, 1.0, 160.0)?;
        Ok(fov_deg)
    }
}

/// Multi-Lens presentation state for native Qualia/Webizen viewports.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewportPresentationLens {
    SpatialLens {
        micro_lens_active: bool,
        micro_lens_scale_m: f64,
    },
    PageLens,
    MapLens,
}

impl Default for ViewportPresentationLens {
    fn default() -> Self {
        Self::SpatialLens { micro_lens_active: false, micro_lens_scale_m: 1.0 }
    }
}

impl ViewportPresentationLens {
    pub fn validate(&self) -> Result<(), LookDevLiveError> {
        if let Self::SpatialLens { micro_lens_scale_m, .. } = *self {
            if !micro_lens_scale_m.is_finite() {
                return Err(LookDevLiveError::NonFinite { field: "micro_lens_scale_m" });
            }
            if !(MICRO_LENS_MIN_SCALE_M..=MICRO_LENS_MAX_SCALE_M).contains(&micro_lens_scale_m) {
                return Err(LookDevLiveError::OutOfRange {
                    field: "micro_lens_scale_m",
                    value: micro_lens_scale_m,
                    min: MICRO_LENS_MIN_SCALE_M,
                    max: MICRO_LENS_MAX_SCALE_M,
                });
            }
        }
        Ok(())
    }

    pub const fn as_code(self) -> u32 {
        match self {
            Self::SpatialLens { .. } => 0,
            Self::PageLens => 1,
            Self::MapLens => 2,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SpatialLens { micro_lens_active: true, .. } => "Spatial Lens (Assistive Micro Lens)",
            Self::SpatialLens { micro_lens_active: false, .. } => "Spatial Lens",
            Self::PageLens => "Page Lens",
            Self::MapLens => "Map Lens",
        }
    }

    pub const fn micro_scale_m(self) -> f64 {
        match self {
            Self::SpatialLens { micro_lens_scale_m, .. } => micro_lens_scale_m,
            Self::PageLens | Self::MapLens => 1.0,
        }
    }
}

/// Live Look-Dev input snapshot (wire-compatible with `browser_core::LookDevSessionState`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookDevLiveInput {
    pub sun_azimuth_deg: f32,
    pub sun_elevation_deg: f32,
    pub sky_turbidity: f32,
    pub exposure_ev: f32,
    pub tonemapper: ViewportTonemapper,
    pub lut_3d_id: Option<String>,
    pub lut_3d_strength: f32,
    pub scatter_density_multiplier: f32,
    pub material_dag_overrides: BTreeMap<String, ViewportMaterialOverride>,
    pub camera_lens: ViewportCameraLens,
    pub fauna_sensorium: ViewportFaunaSensorium,
    pub assistive_cross_spectrum_overlay: bool,
    pub hardware_tier: ViewportHardwareTier,
}

impl Default for LookDevLiveInput {
    fn default() -> Self {
        Self {
            sun_azimuth_deg: 135.0,
            sun_elevation_deg: 38.0,
            sky_turbidity: 2.5,
            exposure_ev: 0.0,
            tonemapper: ViewportTonemapper::AgXPunchy,
            lut_3d_id: None,
            lut_3d_strength: 1.0,
            scatter_density_multiplier: 1.0,
            material_dag_overrides: BTreeMap::new(),
            camera_lens: ViewportCameraLens::default(),
            fauna_sensorium: ViewportFaunaSensorium::HumanTrichromatic,
            assistive_cross_spectrum_overlay: false,
            hardware_tier: ViewportHardwareTier::H3Desktop,
        }
    }
}

pub(crate) fn validate_f32_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), LookDevLiveError> {
    if !value.is_finite() {
        return Err(LookDevLiveError::NonFinite { field });
    }
    if !(min..=max).contains(&value) {
        return Err(LookDevLiveError::OutOfRange {
            field,
            value: f64::from(value),
            min: f64::from(min),
            max: f64::from(max),
        });
    }
    Ok(())
}
