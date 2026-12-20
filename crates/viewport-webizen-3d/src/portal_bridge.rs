// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Canonical `PortalGpu` (`etalon-render`) runtime owner for `viewport-webizen-3d`.
//!
//! All 3D rendering executes through QualiaDB's canonical `PortalGpu`:
//! - Procedural sky (`sky.wgsl`) + 6-dispatch `IblCubemapGenerator` + 128x128 GGX BRDF LUT
//! - Split-sum PBR shading (`mesh.wgsl`) with full `MAT3`/`MAT4`/`MAT5` + `UV01` + resident textures
//! - 2-cascade sun shadows, SSAO, canonical water (`water.wgsl`), HDR `Rgba16Float` bloom with AgX Punchy + IGN dithering
//! - Lossless GPU instancing (`set_mesh_instance_groups_packed`) with ZERO `step_by` decimation and ZERO `<= 28` cap
//! - Strict no-fallback verification (`ETALON_STRICT_NO_FALLBACK=1`), `RenderPassTrace`, and AOV capture

use qualia_core_db::render::gpu::{
    AovOutputMode, PortalGpu, RenderFallbackCounters, RenderPassTrace, strict_no_fallback_enabled,
};
use qualia_core_db::render::portal_load_textures::{
    PortalTextureIngest, ingest_portal_texture, upload_portal_texture_rgba8,
};
use qualia_core_db::render::telemetry::SystemTelemetry;

pub use crate::scene_batch::{IDENTITY_MAT4, PortalSceneBatch, placement_world_mat4, trs_mat4};
pub use crate::surface_blitter::SurfaceBlitter;

/// Manages the canonical `PortalGpu` instance and executes scene uploads, rendering, and AOV readback.
pub struct PortalBridge {
    portal: PortalGpu,
    frame_rgba: Vec<u8>,
}

impl PortalBridge {
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        let w = width.max(2);
        let h = height.max(2);
        let mut portal = PortalGpu::new_offscreen(w, h, 0)?;
        portal.set_sky_preset(0);
        portal.set_lighting(0.52, 0.76, 0.39, 1.35, 0.35);
        portal.set_shadows_enabled(true);
        portal.set_screen_space_ao_enabled(true);
        portal.set_water_surface([0.07, 0.22, 0.32], 0.90, 0.016, 2.2);
        portal.set_water_quality(2);
        let rgba_len = portal.required_rgba8_bytes();
        Ok(Self {
            portal,
            frame_rgba: vec![0u8; rgba_len],
        })
    }

    pub fn ensure_size(&mut self, width: u32, height: u32) -> Result<(), String> {
        let w = width.max(2);
        let h = height.max(2);
        if self.portal.surface_size() != (w, h) {
            self.portal.resize(w, h)?;
            self.frame_rgba
                .resize(self.portal.required_rgba8_bytes(), 0);
        }
        Ok(())
    }

    pub fn set_camera_target(&mut self, yaw: f32, pitch: f32, distance: f32, target: [f32; 3]) {
        self.portal
            .set_camera_target(yaw, pitch, distance, target[0], target[1], target[2]);
    }

    /// Applies validated live Look-Dev lighting and hardware-tier budgets in-memory (zero rebuild).
    pub fn apply_lookdev_live(&mut self, live: &crate::lookdev_live::LookDevLiveState) {
        let (sun_dir, sun_intensity, ambient_intensity) = live.lighting_for_portal();
        let budget = live.tier_budget();
        self.portal.set_lighting(
            sun_dir[0],
            sun_dir[1],
            sun_dir[2],
            sun_intensity,
            ambient_intensity,
        );
        self.portal.set_shadows_enabled(budget.shadows_enabled);
        self.portal.set_screen_space_ao_enabled(budget.ssao_enabled);
        self.portal.set_water_quality(budget.water_quality);
    }

    /// Uploads the unified multi-material, GPU-instanced scene + resident textures + water to `PortalGpu`.
    /// Under `ETALON_STRICT_NO_FALLBACK=1`, any missing or un-decodable texture hard-fails.
    pub fn upload_batch(&mut self, batch: &PortalSceneBatch) -> Result<usize, String> {
        let strict = strict_no_fallback_enabled();
        for (idx, bytes) in batch.texture_blobs.iter().enumerate() {
            match ingest_portal_texture(None, bytes) {
                Ok(PortalTextureIngest::Rgba8(decoded)) => {
                    if let Err(err) =
                        upload_portal_texture_rgba8(&mut self.portal, &batch.materials, &decoded)
                    {
                        self.portal.record_swallowed_gpu_error();
                        if strict {
                            return Err(format!(
                                "ETALON_STRICT_NO_FALLBACK: texture[{idx}] GPU upload failed: {err}"
                            ));
                        }
                    }
                }
                Ok(PortalTextureIngest::SkippedTranscode) => {
                    self.portal.record_swallowed_gpu_error();
                    if strict {
                        return Err(format!(
                            "ETALON_STRICT_NO_FALLBACK: texture[{idx}] transcode skipped"
                        ));
                    }
                }
                Err(err) => {
                    self.portal.record_swallowed_gpu_error();
                    if strict {
                        return Err(format!(
                            "ETALON_STRICT_NO_FALLBACK: texture[{idx}] ingest failed: {err}"
                        ));
                    }
                }
            }
        }

        let tangents_opt = batch
            .has_authored_tangents
            .then_some(batch.tangents.as_slice());
        self.portal
            .upload_mesh_colored_with_frames_and_materials_and_uv0(
                &batch.positions,
                &batch.colors,
                Some(&batch.normals),
                tangents_opt,
                Some(&batch.uv0),
                &batch.indices,
                &batch.materials,
                &batch.ranges,
            )?;

        if !batch.group_descriptors.is_empty() && !batch.instances.is_empty() {
            self.portal.set_mesh_instance_groups_packed(
                &batch.group_descriptors,
                bytemuck::cast_slice(&batch.instances),
            )?;
        }

        if !batch.water_positions.is_empty() && batch.water_indices.len() >= 3 {
            self.portal
                .upload_water_geometry(&batch.water_positions, &batch.water_indices)?;
        } else {
            self.portal.clear_water_geometry();
        }

        Ok(batch.total_instanced_triangles())
    }

    pub fn render_beauty_rgba8(&mut self, time_s: f32) -> Result<&[u8], String> {
        let telemetry = SystemTelemetry::default();
        self.portal.render(time_s, &telemetry)?;
        let need = self.portal.required_rgba8_bytes();
        if self.frame_rgba.len() != need {
            self.frame_rgba.resize(need, 0);
        }
        self.portal.read_rgba8_into(&mut self.frame_rgba)?;
        Ok(&self.frame_rgba)
    }

    pub fn render_aov_rgba8(
        &mut self,
        mode: AovOutputMode,
        time_s: f32,
    ) -> Result<Vec<u8>, String> {
        let telemetry = SystemTelemetry::default();
        self.portal.render_aov_rgba8(mode, time_s, &telemetry)
    }

    pub fn last_pass_trace(&self) -> &RenderPassTrace {
        self.portal.last_pass_trace()
    }

    pub fn fallback_counters(&self) -> &RenderFallbackCounters {
        self.portal.fallback_counters()
    }
}
