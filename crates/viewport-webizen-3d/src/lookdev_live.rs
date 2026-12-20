// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Zero-rebuild live Look-Dev uniform bridge, `H0..H6MultiDisplay` tier emulator,
//! and instant Multi-Lens (`SpatialLens` + `AssistiveMicroLens`, `PageLens`, `MapLens`)
//! state controller for `viewport-webizen-3d` (`WP-SOTA-18` Phase 2j).

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

pub use crate::lookdev_types::{
    LookDevLiveError, LookDevLiveInput, MICRO_LENS_MAX_SCALE_M, MICRO_LENS_MIN_SCALE_M,
    SERENE_HOSPITALITY_DEFAULT_ID, TierEmulatorBudget, ViewportCameraLens, ViewportDisplayRig,
    ViewportFaunaSensorium, ViewportHardwareTier, ViewportMaterialOverride,
    ViewportPresentationLens, ViewportTonemapper,
};
use crate::lookdev_types::validate_f32_range;

/// 16-byte std140-aligned GPU uniform block updated in-memory with zero rebuilds.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct LookDevLiveUniforms {
    pub sun_dir_and_turbidity: [f32; 4],
    pub exposure_lut_scatter_fov: [f32; 4],
    pub camera_optics_and_micro_log10: [f32; 4],
    pub mode_flags: [u32; 4],
    pub rig_summary_and_rev: [u32; 4],
}

/// Deterministic receipt emitted by [`LookDevLiveState::apply_lookdev_live`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LookDevApplyReceipt {
    pub applied_revision: u64,
    pub requires_rebuild: bool,
    pub seam_safe_multi_display: bool,
    pub sun_direction: [f32; 3],
    pub vertical_fov_deg: f32,
}

/// Deterministic receipt emitted by [`LookDevLiveState::switch_presentation_lens`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LensSwitchReceipt {
    pub applied_revision: u64,
    pub requires_rebuild: bool,
    pub master_identity_uri: String,
    pub master_mutated: bool,
    pub active_lens_label: &'static str,
}

/// Stateful zero-rebuild Look-Dev and Multi-Lens controller held by `Webizen3dViewportDelegate`.
#[derive(Clone, Debug)]
pub struct LookDevLiveState {
    applied_revision: u64,
    hospitality_profile: String,
    active_lens: ViewportPresentationLens,
    master_identity_uri: String,
    master_mutation_count: u64,
    last_input: LookDevLiveInput,
    uniforms: LookDevLiveUniforms,
    tier_budget: TierEmulatorBudget,
}

impl LookDevLiveState {
    pub fn new(master_identity_uri: impl Into<String>) -> Self {
        let input = LookDevLiveInput::default();
        let active_lens = ViewportPresentationLens::default();
        let tier_budget = input.hardware_tier.budget();
        let fov = input.camera_lens.validate().unwrap_or(37.85);
        let sun_dir = normalized_sun_direction(input.sun_azimuth_deg, input.sun_elevation_deg);
        let uniforms = build_uniforms(&input, active_lens, sun_dir, fov, tier_budget, 0);
        Self {
            applied_revision: 0,
            hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
            active_lens,
            master_identity_uri: master_identity_uri.into(),
            master_mutation_count: 0,
            last_input: input,
            uniforms,
            tier_budget,
        }
    }

    pub fn applied_revision(&self) -> u64 { self.applied_revision }
    pub fn hospitality_profile(&self) -> &str { &self.hospitality_profile }
    pub fn active_lens(&self) -> ViewportPresentationLens { self.active_lens }
    pub fn master_identity_uri(&self) -> &str { &self.master_identity_uri }
    pub fn master_mutation_count(&self) -> u64 { self.master_mutation_count }
    pub fn uniforms(&self) -> LookDevLiveUniforms { self.uniforms }
    pub fn tier_budget(&self) -> TierEmulatorBudget { self.tier_budget }
    pub fn last_input(&self) -> &LookDevLiveInput { &self.last_input }

    pub fn set_master_identity_uri(&mut self, uri: impl Into<String>) {
        self.master_identity_uri = uri.into();
    }

    /// Validates and translates a live Look-Dev snapshot into GPU uniforms atomically
    /// with monotonic `applied_revision` and zero shader/Rust/WASM rebuilds.
    pub fn apply_lookdev_live(
        &mut self,
        input: &LookDevLiveInput,
    ) -> Result<LookDevApplyReceipt, LookDevLiveError> {
        if !input.sun_azimuth_deg.is_finite() {
            return Err(LookDevLiveError::NonFinite { field: "sun_azimuth_deg" });
        }
        validate_f32_range("sun_elevation_deg", input.sun_elevation_deg, -90.0, 90.0)?;
        validate_f32_range("sky_turbidity", input.sky_turbidity, 1.0, 20.0)?;
        validate_f32_range("exposure_ev", input.exposure_ev, -16.0, 16.0)?;
        validate_f32_range("lut_3d_strength", input.lut_3d_strength, 0.0, 1.0)?;
        validate_f32_range("scatter_density_multiplier", input.scatter_density_multiplier, 0.0, 16.0)?;
        if let Some(ref lut_id) = input.lut_3d_id
            && lut_id.trim().is_empty()
        {
            return Err(LookDevLiveError::EmptyIdentifier { field: "lut_3d_id" });
        }
        for (key, val) in &input.material_dag_overrides {
            if key.trim().is_empty() {
                return Err(LookDevLiveError::EmptyIdentifier { field: "material_dag_overrides.key" });
            }
            val.validate()?;
        }
        let vertical_fov_deg = input.camera_lens.validate()?;
        input.hardware_tier.validate()?;

        let next_rev = self.applied_revision.checked_add(1).ok_or(LookDevLiveError::RevisionOverflow)?;
        let mut normalized_input = input.clone();
        normalized_input.sun_azimuth_deg = input.sun_azimuth_deg.rem_euclid(360.0);
        let sun_direction = normalized_sun_direction(
            normalized_input.sun_azimuth_deg,
            normalized_input.sun_elevation_deg,
        );
        let budget = normalized_input.hardware_tier.budget();
        self.uniforms = build_uniforms(
            &normalized_input,
            self.active_lens,
            sun_direction,
            vertical_fov_deg,
            budget,
            next_rev,
        );
        self.tier_budget = budget;
        self.last_input = normalized_input;
        self.applied_revision = next_rev;

        Ok(LookDevApplyReceipt {
            applied_revision: next_rev,
            requires_rebuild: false,
            seam_safe_multi_display: budget.seam_safe_multi_display,
            sun_direction,
            vertical_fov_deg,
        })
    }

    /// Switches presentation lens (`SpatialLens` + `AssistiveMicroLens`, `PageLens`, `MapLens`)
    /// instantaneously without mutating the Master `.hmc`/`.10d` identity or triggering rebuilds.
    pub fn switch_presentation_lens(
        &mut self,
        next_lens: ViewportPresentationLens,
    ) -> Result<LensSwitchReceipt, LookDevLiveError> {
        next_lens.validate()?;
        let next_rev = self.applied_revision.checked_add(1).ok_or(LookDevLiveError::RevisionOverflow)?;
        let fov = self.last_input.camera_lens.validate().unwrap_or(37.85);
        let sun_dir = normalized_sun_direction(
            self.last_input.sun_azimuth_deg,
            self.last_input.sun_elevation_deg,
        );
        self.active_lens = next_lens;
        self.uniforms = build_uniforms(&self.last_input, next_lens, sun_dir, fov, self.tier_budget, next_rev);
        self.applied_revision = next_rev;

        Ok(LensSwitchReceipt {
            applied_revision: next_rev,
            requires_rebuild: false,
            master_identity_uri: self.master_identity_uri.clone(),
            master_mutated: self.master_mutation_count > 0,
            active_lens_label: next_lens.label(),
        })
    }

    /// Returns `(sun_dir, sun_intensity, ambient_intensity)` for `PortalGpu::set_lighting`.
    pub fn lighting_for_portal(&self) -> ([f32; 3], f32, f32) {
        let u = self.uniforms.sun_dir_and_turbidity;
        let ev_gain = 2.0_f32.powf(self.last_input.exposure_ev.clamp(-4.0, 4.0) * 0.25);
        let elev_factor = u[1].clamp(0.05, 1.0);
        let sun_intensity = (1.35 * elev_factor * ev_gain).clamp(0.10, 6.0);
        let turbidity_ambient = 0.28 + (self.last_input.sky_turbidity - 1.0) * 0.015;
        let ambient_intensity = (turbidity_ambient * ev_gain).clamp(0.08, 1.5);
        ([u[0], u[1], u[2]], sun_intensity, ambient_intensity)
    }
}

/// Converts solar azimuth and elevation degrees into a unit-length 3D direction vector.
pub fn normalized_sun_direction(azimuth_deg: f32, elevation_deg: f32) -> [f32; 3] {
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.to_radians();
    let cos_el = el.cos();
    let raw = [cos_el * az.sin(), el.sin(), cos_el * az.cos()];
    let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt().max(1.0e-6);
    [raw[0] / len, raw[1] / len, raw[2] / len]
}

fn build_uniforms(
    input: &LookDevLiveInput,
    lens: ViewportPresentationLens,
    sun_dir: [f32; 3],
    fov_deg: f32,
    budget: TierEmulatorBudget,
    rev: u64,
) -> LookDevLiveUniforms {
    let eff_lut = if input.lut_3d_id.is_some() { input.lut_3d_strength } else { 0.0 };
    let micro_active = matches!(lens, ViewportPresentationLens::SpatialLens { micro_lens_active: true, .. });
    let flags = u32::from(input.assistive_cross_spectrum_overlay)
        | (u32::from(budget.seam_safe_multi_display) << 1)
        | (u32::from(micro_active) << 2);
    LookDevLiveUniforms {
        sun_dir_and_turbidity: [sun_dir[0], sun_dir[1], sun_dir[2], input.sky_turbidity],
        exposure_lut_scatter_fov: [input.exposure_ev, eff_lut, input.scatter_density_multiplier, fov_deg],
        camera_optics_and_micro_log10: [
            input.camera_lens.focal_length_mm,
            input.camera_lens.aperture_f_stop,
            input.camera_lens.focus_distance_m,
            lens.micro_scale_m().log10() as f32,
        ],
        mode_flags: [
            input.tonemapper.as_code(),
            input.fauna_sensorium.as_code(),
            flags,
            lens.as_code(),
        ],
        rig_summary_and_rev: [
            budget.display_rig.host_count,
            budget.display_rig.gpu_count,
            budget.display_rig.display_count,
            (rev & 0xFFFF_FFFF) as u32,
        ],
    }
}
