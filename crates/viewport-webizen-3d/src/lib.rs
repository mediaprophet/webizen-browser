// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Native QualiaDB / Webizen 3D & Holographic 10D v2 (`HOLO` `0x0306`) GPU viewport
//! implementing Aether's [`aether_native::EtalonSurfaceDelegate`] unified onto
//! QualiaDB's canonical [`qualia_core_db::render::gpu::PortalGpu`] (`etalon-render`).
//!
//! Renders the full canonical PBR/IBL pipeline into `ctx.target_view`:
//! - Procedural sky (`sky.wgsl`) + 6-dispatch `IblCubemapGenerator` + 128x128 GGX BRDF LUT
//! - Split-sum PBR shading (`mesh.wgsl`) with full `MAT3`/`MAT4`/`MAT5` + `UV01` + `.hmc` textures
//! - 2-cascade sun shadows, SSAO, canonical water (`water.wgsl`), HDR `Rgba16Float` bloom with AgX Punchy + IGN dithering
//! - Lossless GPU instancing (zero `step_by` decimation, zero `<= 28` placement truncation)
//! - Interactive camera orbit, wheel dolly, WASD grounding, Realm Teleport, XYZ gizmo, and bijective picking

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub mod icon_delegate;
pub mod lookdev_live;
pub mod lookdev_types;
#[cfg(test)]
mod lookdev_live_tests;
pub mod mesh_10d;
pub mod portal_bridge;
pub mod scene_batch;
pub mod surface_blitter;
pub mod types;
pub mod world_streamer;

pub use icon_delegate::Animated3dIconDelegate;
pub use lookdev_live::{
    LensSwitchReceipt, LookDevApplyReceipt, LookDevLiveError, LookDevLiveInput, LookDevLiveState,
    LookDevLiveUniforms, MICRO_LENS_MAX_SCALE_M, MICRO_LENS_MIN_SCALE_M,
    SERENE_HOSPITALITY_DEFAULT_ID, TierEmulatorBudget, ViewportCameraLens, ViewportDisplayRig,
    ViewportFaunaSensorium, ViewportHardwareTier, ViewportMaterialOverride,
    ViewportPresentationLens, ViewportTonemapper, normalized_sun_direction,
};
use mesh_10d::{
    DecodedMesh10d, build_living_world_terrain_mesh, build_living_world_water_mesh,
    decode_10d_mesh_from_bytes, decode_10d_mesh_from_path, terrain_height_at,
};
use portal_bridge::{
    IDENTITY_MAT4, PortalBridge, PortalSceneBatch, SurfaceBlitter, placement_world_mat4, trs_mat4,
};
pub use types::{
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE, GizmoAxis, HOLO_MAX_RAYMARCH_STEPS, MAGIC_10D,
    Validated10dMetadata, Webizen3dCommand, Webizen3dStatus, Webizen3dViewportHandle,
    build_default_chora_universe_scene, build_minimal_holo_10d_v2,
    build_webizen_au_living_world_scene, semantic_id_for_label, validate_10d_holographic_v2,
};
use world_streamer::{NativeWorldPlacement, StreamedWorldAsset, spawn_webizen_world_stream};

use aether_native::{EtalonFrameContext, EtalonSurfaceDelegate, EtalonSurfaceError, RenderOutcome};
use aether_native_dom::IntrinsicSizes;
use anyrender::{PaintScene, Scene};
use blitz_traits::events::{BlitzWheelDelta, UiEvent};
use etalon_render::webizen_core::scene_contract::{RenderScene, ScenePoint};
use kurbo::{Affine, Circle, Line, Point, Rect, Stroke};
use peniko::{Color, Fill};
pub use qualia_core_db::render::gpu::{AovOutputMode, RenderFallbackCounters, RenderPassTrace};
use qualia_core_db::render::instance_culling::GpuInstanceRecord;
use webizen_runtime::FixedStepClock;

struct LoadedAssetMesh {
    id: String,
    mesh: DecodedMesh10d,
    position: [f32; 3],
    scale: f32,
}

pub struct Webizen3dViewportDelegate {
    handle: Webizen3dViewportHandle,
    world_uri: String,
    active_realm: String,
    scene: RenderScene,
    holo_meta: Option<Validated10dMetadata>,
    clock: FixedStepClock,
    sim_tick: u64,
    time_s: f32,
    camera_target: [f32; 3],
    camera_yaw: f32,
    camera_pitch: f32,
    camera_distance: f32,
    auto_rotate: bool,
    dragging: bool,
    active_gizmo_axis: Option<GizmoAxis>,
    last_pointer: Option<(f32, f32)>,
    last_viewport_size: (f32, f32),
    selected_semantic_id: Option<u64>,
    selected_node_label: Option<String>,
    vibe_eval_summary: Option<String>,
    last_error: Option<String>,
    terrain_mesh: DecodedMesh10d,
    include_default_terrain: bool,
    include_scene_overlays: bool,
    custom_water: Option<(Vec<[f32; 3]>, Vec<u32>)>,
    loaded_meshes: Vec<LoadedAssetMesh>,
    streamed_world_assets: Vec<StreamedWorldAsset>,
    instanced_assets: Vec<(String, DecodedMesh10d, Vec<NativeWorldPlacement>)>,
    world_stream_rx: Option<Receiver<StreamedWorldAsset>>,
    stream_total: usize,
    mesh_dirty: bool,
    rendered_triangles: usize,
    instance_count: usize,
    portal_bridge: Option<PortalBridge>,
    blitter: Option<SurfaceBlitter>,
    lookdev_live: LookDevLiveState,
    lookdev_dirty: bool,
}

impl Webizen3dViewportDelegate {
    pub fn new(handle: Webizen3dViewportHandle, initial_uri: String) -> Self {
        let holo_bytes = build_minimal_holo_10d_v2();
        let holo_meta = validate_10d_holographic_v2(&holo_bytes).ok();
        let scene = if initial_uri.to_ascii_lowercase().contains("webizen.au") {
            build_webizen_au_living_world_scene()
        } else {
            build_default_chora_universe_scene()
        };
        let terrain_mesh = build_living_world_terrain_mesh(36, 6.2);
        let world_stream_rx = if initial_uri.to_ascii_lowercase().contains("webizen.au") {
            Some(spawn_webizen_world_stream(initial_uri.clone()))
        } else {
            None
        };
        let lookdev_live = LookDevLiveState::new(initial_uri.clone());
        let delegate = Self {
            handle,
            world_uri: initial_uri,
            active_realm: "field-studio".to_string(),
            scene,
            holo_meta,
            clock: FixedStepClock::new(Duration::from_millis(16)),
            sim_tick: 0,
            time_s: 0.0,
            camera_target: [0.0, -0.35, 0.0],
            camera_yaw: 0.45,
            camera_pitch: 0.34,
            camera_distance: 5.2,
            auto_rotate: true,
            dragging: false,
            active_gizmo_axis: None,
            last_pointer: None,
            last_viewport_size: (1366.0, 696.0),
            selected_semantic_id: None,
            selected_node_label: None,
            vibe_eval_summary: None,
            last_error: None,
            terrain_mesh,
            include_default_terrain: true,
            include_scene_overlays: true,
            custom_water: None,
            loaded_meshes: Vec::new(),
            streamed_world_assets: Vec::new(),
            instanced_assets: Vec::new(),
            world_stream_rx,
            stream_total: 0,
            mesh_dirty: true,
            rendered_triangles: 0,
            instance_count: 0,
            portal_bridge: None,
            blitter: None,
            lookdev_live,
            lookdev_dirty: true,
        };
        delegate.sync_status();
        delegate
    }

    /// Returns the live zero-rebuild Look-Dev and Multi-Lens controller state.
    pub fn lookdev_live(&self) -> &LookDevLiveState {
        &self.lookdev_live
    }

    /// Applies a live Look-Dev snapshot directly with zero mesh/shader rebuilds.
    pub fn apply_lookdev_live(
        &mut self,
        input: &LookDevLiveInput,
    ) -> Result<LookDevApplyReceipt, LookDevLiveError> {
        let receipt = self.lookdev_live.apply_lookdev_live(input)?;
        self.lookdev_dirty = true;
        if let Some(bridge) = self.portal_bridge.as_mut() {
            bridge.apply_lookdev_live(&self.lookdev_live);
            self.lookdev_dirty = false;
        }
        self.sync_status();
        Ok(receipt)
    }

    /// Switches presentation lens (`SpatialLens` + `AssistiveMicroLens`, `PageLens`, `MapLens`)
    /// without mutating the Master `.hmc`/`.10d` identity or triggering rebuilds.
    pub fn switch_presentation_lens(
        &mut self,
        lens: ViewportPresentationLens,
    ) -> Result<LensSwitchReceipt, LookDevLiveError> {
        let receipt = self.lookdev_live.switch_presentation_lens(lens)?;
        self.sync_status();
        Ok(receipt)
    }

    /// Configures whether the default procedural terrain and node/gizmo overlays are included.
    pub fn set_default_world_layers(&mut self, include_terrain: bool, include_overlays: bool) {
        self.include_default_terrain = include_terrain;
        self.include_scene_overlays = include_overlays;
        self.mesh_dirty = true;
    }

    /// Overrides the camera pose directly (disabling auto-rotate for deterministic framing).
    pub fn set_camera_pose(&mut self, target: [f32; 3], yaw: f32, pitch: f32, distance: f32) {
        self.auto_rotate = false;
        self.camera_target = target;
        self.camera_yaw = yaw;
        self.camera_pitch = pitch.clamp(-1.4, 1.4);
        self.camera_distance = distance.clamp(0.25, 250.0);
        self.sync_status();
    }

    /// Enables or disables automatic camera orbit.
    pub fn set_auto_rotate(&mut self, enabled: bool) {
        self.auto_rotate = enabled;
    }

    /// Adds a lossless `.10d`/`.hmc` mesh prototype with arbitrary GPU-instanced placements
    /// (zero `step_by` decimation, zero `<= 28` placement cap).
    pub fn add_instanced_mesh(
        &mut self,
        id: String,
        mesh: DecodedMesh10d,
        placements: Vec<NativeWorldPlacement>,
    ) {
        self.instanced_assets.push((id, mesh, placements));
        self.mesh_dirty = true;
    }

    /// Sets explicit water surface geometry rendered through canonical `water.wgsl` + IBL cubemap.
    pub fn set_water_mesh(&mut self, positions: Vec<[f32; 3]>, indices: Vec<u32>) {
        self.custom_water = Some((positions, indices));
        self.mesh_dirty = true;
    }

    /// Renders a headless offscreen beauty frame (`Rgba8Unorm`) through canonical `PortalGpu`.
    pub fn render_offscreen_rgba8(&mut self, width: u32, height: u32) -> Result<Vec<u8>, String> {
        self.drain_commands();
        self.ensure_portal_synced(width, height)?;
        let time_s = self.time_s;
        let rgba = self
            .portal_bridge
            .as_mut()
            .ok_or_else(|| "PortalGpu bridge unavailable".to_string())?
            .render_beauty_rgba8(time_s)?
            .to_vec();
        self.sync_status();
        Ok(rgba)
    }

    /// Renders a headless AOV diagnostic frame (`Beauty`, `Albedo`, `Normal`, `Orm`, `Ao`, `Shadow`, `Indirect`).
    pub fn render_aov_rgba8(
        &mut self,
        mode: AovOutputMode,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        self.drain_commands();
        self.ensure_portal_synced(width, height)?;
        let time_s = self.time_s;
        let rgba = self
            .portal_bridge
            .as_mut()
            .ok_or_else(|| "PortalGpu bridge unavailable".to_string())?
            .render_aov_rgba8(mode, time_s)?;
        self.sync_status();
        Ok(rgba)
    }

    /// Returns the live-graph pass trace from the most recent canonical `PortalGpu` frame.
    pub fn last_pass_trace(&self) -> Option<&RenderPassTrace> {
        self.portal_bridge.as_ref().map(|b| b.last_pass_trace())
    }

    /// Returns the cumulative fallback & strict verification telemetry counters from `PortalGpu`.
    pub fn fallback_counters(&self) -> Option<&RenderFallbackCounters> {
        self.portal_bridge.as_ref().map(|b| b.fallback_counters())
    }

    fn ensure_portal_synced(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.portal_bridge.is_none() {
            self.portal_bridge = Some(PortalBridge::new(width, height)?);
            self.mesh_dirty = true;
            self.lookdev_dirty = true;
        }
        let batch_opt = if self.mesh_dirty {
            Some(self.build_scene_batch())
        } else {
            None
        };
        let bridge = self
            .portal_bridge
            .as_mut()
            .ok_or_else(|| "PortalGpu bridge unavailable".to_string())?;
        bridge.ensure_size(width, height)?;
        bridge.set_camera_target(
            self.camera_yaw,
            self.camera_pitch,
            self.camera_distance,
            self.camera_target,
        );
        if self.lookdev_dirty {
            bridge.apply_lookdev_live(&self.lookdev_live);
            self.lookdev_dirty = false;
        }
        if let Some(batch) = batch_opt {
            self.instance_count = batch.instances.len();
            let tris = bridge.upload_batch(&batch)?;
            self.rendered_triangles = tris;
            self.mesh_dirty = false;
        }
        Ok(())
    }

    fn build_scene_batch(&self) -> PortalSceneBatch {
        let mut batch = PortalSceneBatch::new();

        if self.streamed_world_assets.is_empty() {
            if self.include_default_terrain {
                batch.push_static_mesh(&self.terrain_mesh, IDENTITY_MAT4, 0);
                if self.custom_water.is_none() {
                    let (wpos, widx) = build_living_world_water_mesh(24, 6.2);
                    batch.set_water_geometry(wpos, widx);
                }
            }
        } else {
            // Real GIS world space centered on Cotter Community Grounds ([318.0, 76.7, 38.0])
            let world_origin = [318.0f32, 76.7, 38.0];
            let world_scale = 1.0 / 32.0;
            for asset in &self.streamed_world_assets {
                let id_low = asset.id.to_ascii_lowercase();
                if asset.placements.is_empty() {
                    let base_mat = placement_world_mat4(
                        &NativeWorldPlacement {
                            id: asset.id.clone(),
                            translation: [0.0, 0.0, 0.0],
                            rotation: [0.0, 0.0, 0.0, 1.0],
                            scale: [1.0, 1.0, 1.0],
                        },
                        world_origin,
                        world_scale,
                    );
                    if (id_low.contains("river") || id_low.contains("water"))
                        && self.custom_water.is_none()
                    {
                        let water_pos: Vec<[f32; 3]> = asset
                            .mesh
                            .positions
                            .iter()
                            .map(|p| {
                                [
                                    (p[0] - world_origin[0]) * world_scale,
                                    (p[1] - world_origin[1]) * world_scale,
                                    (p[2] - world_origin[2]) * world_scale,
                                ]
                            })
                            .collect();
                        batch.set_water_geometry(water_pos, asset.mesh.indices.clone());
                    } else {
                        batch.push_static_mesh(
                            &asset.mesh,
                            base_mat,
                            semantic_id_for_label(&asset.id),
                        );
                    }
                } else {
                    // GPU-instanced placement: 100% of placements uploaded with ZERO <=28 cap!
                    let records: Vec<GpuInstanceRecord> = asset
                        .placements
                        .iter()
                        .enumerate()
                        .map(|(idx, pl)| {
                            let sid = if pl.id.is_empty() {
                                semantic_id_for_label(&format!("{}#{idx}", asset.id))
                            } else {
                                semantic_id_for_label(&pl.id)
                            };
                            GpuInstanceRecord::new(
                                placement_world_mat4(pl, world_origin, world_scale),
                                sid,
                            )
                        })
                        .collect();
                    batch.push_instanced_prototype(&asset.mesh, &records);
                }
            }
        }

        for (id, mesh, placements) in &self.instanced_assets {
            let records: Vec<GpuInstanceRecord> = if placements.is_empty() {
                vec![GpuInstanceRecord::new(
                    IDENTITY_MAT4,
                    semantic_id_for_label(id),
                )]
            } else {
                placements
                    .iter()
                    .enumerate()
                    .map(|(idx, pl)| {
                        let sid = if pl.id.is_empty() {
                            semantic_id_for_label(&format!("{id}#{idx}"))
                        } else {
                            semantic_id_for_label(&pl.id)
                        };
                        GpuInstanceRecord::new(trs_mat4(pl.translation, pl.rotation, pl.scale), sid)
                    })
                    .collect()
            };
            batch.push_instanced_prototype(mesh, &records);
        }

        for item in &self.loaded_meshes {
            let mat = trs_mat4(item.position, [0.0, 0.0, 0.0, 1.0], [item.scale; 3]);
            batch.push_static_mesh(&item.mesh, mat, semantic_id_for_label(&item.id));
        }

        if let Some((wpos, widx)) = &self.custom_water {
            batch.set_water_geometry(wpos.clone(), widx.clone());
        }

        if self.include_scene_overlays {
            batch.push_scene_node_beacons(
                &self.scene.nodes,
                self.selected_semantic_id,
                semantic_id_for_label,
            );
            let gizmo_center = self
                .selected_node_label
                .as_deref()
                .and_then(|lbl| self.scene.nodes.iter().find(|n| n.id == lbl))
                .map(|n| {
                    [
                        n.position.x as f32,
                        n.position.y as f32,
                        n.position.z as f32,
                    ]
                })
                .unwrap_or([0.0, 0.05, 0.0]);
            batch.push_xyz_gizmo(gizmo_center, 0.55);
        }

        batch
    }

    fn drain_commands(&mut self) {
        let cmds = if let Ok(mut guard) = self.handle.inner.lock() {
            std::mem::take(&mut guard.pending)
        } else {
            Vec::new()
        };

        for cmd in cmds {
            match cmd {
                Webizen3dCommand::LoadWorldUri(uri) => {
                    let lower = uri.to_ascii_lowercase();
                    if lower.contains("webizen.au") {
                        self.scene = build_webizen_au_living_world_scene();
                        if self.streamed_world_assets.is_empty() && self.world_stream_rx.is_none() {
                            self.world_stream_rx = Some(spawn_webizen_world_stream(uri.clone()));
                        }
                    } else if lower.contains("qualia://chora/universe") {
                        self.scene = build_default_chora_universe_scene();
                    } else if lower.ends_with(".10d") || lower.ends_with(".hmc") {
                        let p = PathBuf::from(&uri);
                        if p.exists()
                            && let Ok(mesh) = decode_10d_mesh_from_path(&p, [0.36, 0.82, 0.56])
                        {
                            let y = terrain_height_at(0.0, 0.0);
                            self.loaded_meshes.push(LoadedAssetMesh {
                                id: uri.clone(),
                                mesh,
                                position: [0.0, y, 0.0],
                                scale: 1.6,
                            });
                            self.mesh_dirty = true;
                        }
                    }
                    self.lookdev_live.set_master_identity_uri(uri.clone());
                    self.world_uri = uri;
                    self.last_error = None;
                }
                Webizen3dCommand::Load10dBytes { uri, bytes } => {
                    self.lookdev_live.set_master_identity_uri(uri.clone());
                    self.world_uri = uri.clone();
                    if let Ok(mesh) = decode_10d_mesh_from_bytes(&bytes, [0.36, 0.82, 0.56]) {
                        let y = terrain_height_at(0.0, 0.0);
                        self.loaded_meshes.push(LoadedAssetMesh {
                            id: uri,
                            mesh,
                            position: [0.0, y, 0.0],
                            scale: 1.5,
                        });
                        self.mesh_dirty = true;
                        self.last_error = None;
                    } else {
                        match validate_10d_holographic_v2(&bytes) {
                            Ok(meta) => {
                                self.holo_meta = Some(meta);
                                self.last_error = None;
                            }
                            Err(e) => {
                                self.last_error =
                                    Some(format!("HOLO 0x0306 validation failed: {e}"));
                            }
                        }
                    }
                }
                Webizen3dCommand::Load10dAssetInstance {
                    id,
                    path,
                    position,
                    scale,
                    tint,
                } => {
                    if let Ok(mesh) = decode_10d_mesh_from_path(&path, tint) {
                        let ground_y = terrain_height_at(position[0], position[2]);
                        let placed_pos =
                            [position[0], ground_y + position[1].max(0.0), position[2]];
                        if let Some(existing) = self.loaded_meshes.iter_mut().find(|m| m.id == id) {
                            existing.position = placed_pos;
                            existing.scale = scale.clamp(0.2, 6.0);
                        } else {
                            self.loaded_meshes.push(LoadedAssetMesh {
                                id,
                                mesh,
                                position: placed_pos,
                                scale: scale.clamp(0.2, 6.0),
                            });
                        }
                        self.mesh_dirty = true;
                        self.last_error = None;
                    }
                }
                Webizen3dCommand::ClearAssetMeshes => {
                    self.loaded_meshes.clear();
                    self.instanced_assets.clear();
                    self.mesh_dirty = true;
                }
                Webizen3dCommand::SetScene(scene) => {
                    self.scene = scene;
                    self.mesh_dirty = true;
                    self.last_error = None;
                }
                Webizen3dCommand::OrbitDelta { yaw_rad, pitch_rad } => {
                    self.camera_yaw += yaw_rad;
                    self.camera_pitch = (self.camera_pitch + pitch_rad).clamp(-1.1, 1.1);
                }
                Webizen3dCommand::DollyDelta(delta) => {
                    self.camera_distance = (self.camera_distance + delta).clamp(1.6, 18.0);
                }
                Webizen3dCommand::MoveCamera { forward, right, up } => {
                    self.move_camera_grounded(forward, right, up);
                }
                Webizen3dCommand::TeleportRealm(realm) => {
                    self.teleport_to_realm(&realm);
                }
                Webizen3dCommand::EvalVibeRealm { realm_name, source } => {
                    match evaluate_vibe_realm_script(&source) {
                        Ok(summary) => {
                            self.active_realm = realm_name;
                            self.vibe_eval_summary = Some(summary);
                            self.last_error = None;
                        }
                        Err(e) => {
                            self.last_error = Some(format!("VibeScript realm error: {e}"));
                        }
                    }
                }
                Webizen3dCommand::DragSelectedGizmo { axis, delta } => {
                    self.apply_gizmo_drag(axis, delta);
                }
                Webizen3dCommand::ApplyLookDevLive(input) => {
                    match self.lookdev_live.apply_lookdev_live(&input) {
                        Ok(_) => {
                            self.lookdev_dirty = true;
                            self.last_error = None;
                        }
                        Err(e) => {
                            self.last_error = Some(format!("Look-Dev validation error: {e}"));
                        }
                    }
                }
                Webizen3dCommand::SwitchPresentationLens(lens) => {
                    match self.lookdev_live.switch_presentation_lens(lens) {
                        Ok(_) => {
                            self.last_error = None;
                        }
                        Err(e) => {
                            self.last_error = Some(format!("Presentation lens error: {e}"));
                        }
                    }
                }
                Webizen3dCommand::ResetCamera => {
                    self.camera_target = [0.0, -0.35, 0.0];
                    self.camera_yaw = 0.35;
                    self.camera_pitch = 0.24;
                    self.camera_distance = 4.1;
                }
            }
        }
    }

    /// Moves the camera target in camera-relative XZ + Y space with terrain height clamping.
    pub fn move_camera_grounded(&mut self, forward: f32, right: f32, up: f32) {
        self.auto_rotate = false;
        let sin_y = self.camera_yaw.sin();
        let cos_y = self.camera_yaw.cos();
        let fwd_x = -sin_y;
        let fwd_z = -cos_y;
        let right_x = cos_y;
        let right_z = -sin_y;
        self.camera_target[0] =
            (self.camera_target[0] + fwd_x * forward + right_x * right).clamp(-7.0, 7.0);
        self.camera_target[2] =
            (self.camera_target[2] + fwd_z * forward + right_z * right).clamp(-7.0, 7.0);
        let floor_y = terrain_height_at(self.camera_target[0], self.camera_target[2]) + 0.15;
        self.camera_target[1] = (self.camera_target[1] + up).clamp(floor_y, 8.0);
        self.sync_status();
    }

    /// Teleports the camera to a named Webizen realm (`field-studio`, `community-grounds`, `earth-solar-orbit`).
    pub fn teleport_to_realm(&mut self, realm: &str) {
        self.auto_rotate = false;
        let lower = realm.trim().to_ascii_lowercase();
        self.active_realm = lower.clone();
        match lower.as_str() {
            "field-studio" | "cotter-bend" => {
                self.camera_target = [-1.55, terrain_height_at(-1.55, 0.55) + 0.45, 0.55];
                self.camera_distance = 3.8;
                self.camera_pitch = 0.28;
            }
            "community-grounds" | "murrumbidgee-valley" => {
                self.camera_target = [1.55, terrain_height_at(1.55, 0.65) + 0.45, 0.65];
                self.camera_distance = 4.2;
                self.camera_pitch = 0.25;
            }
            "earth-solar-orbit" | "orbital" => {
                self.camera_target = [0.0, 1.35, -0.75];
                self.camera_distance = 7.5;
                self.camera_pitch = 0.48;
            }
            _ => {
                self.camera_target = [0.0, -0.35, 0.0];
                self.camera_distance = 4.8;
            }
        }
        self.sync_status();
    }

    /// Translates the currently selected 3D node or placed `.10d` asset along the given XYZ gizmo axis.
    pub fn apply_gizmo_drag(&mut self, axis: GizmoAxis, delta: f32) {
        let Some(label) = self.selected_node_label.clone() else {
            return;
        };
        let d = delta.clamp(-2.5, 2.5);
        if let Some(node) = self.scene.nodes.iter_mut().find(|n| n.id == label) {
            match axis {
                GizmoAxis::X => node.position.x += f64::from(d),
                GizmoAxis::Y => node.position.y += f64::from(d),
                GizmoAxis::Z => node.position.z += f64::from(d),
            }
        }
        if let Some(mesh) = self.loaded_meshes.iter_mut().find(|m| m.id == label) {
            match axis {
                GizmoAxis::X => mesh.position[0] += d,
                GizmoAxis::Y => {
                    mesh.position[1] = (mesh.position[1] + d)
                        .max(terrain_height_at(mesh.position[0], mesh.position[2]))
                }
                GizmoAxis::Z => mesh.position[2] += d,
            }
        }
        self.mesh_dirty = true;
        self.sync_status();
    }

    fn project_point(&self, p: &ScenePoint, width: f32, height: f32) -> (f32, f32, f32) {
        let px = p.x as f32;
        let py = p.y as f32;
        let pz = p.z as f32;
        let cy = self.camera_yaw.cos();
        let sy = self.camera_yaw.sin();
        let cp = self.camera_pitch.cos();
        let sp = self.camera_pitch.sin();

        let rx = px * cy - pz * sy;
        let rz = px * sy + pz * cy;
        let ry = py * cp - rz * sp;
        let depth = (py * sp + rz * cp) + self.camera_distance;

        let z_safe = depth.max(0.25);
        let focal = width.min(height) * 0.68;
        let sx = width * 0.5 + (rx / z_safe) * focal;
        let sy_screen = height * 0.5 - (ry / z_safe) * focal;
        (sx, sy_screen, z_safe)
    }

    fn sync_status(&self) {
        let (holo_validated, holo_version, holo_sections, max_raymarch_steps) =
            if let Some(meta) = &self.holo_meta {
                (
                    true,
                    meta.version,
                    meta.section_count,
                    meta.max_raymarch_steps,
                )
            } else {
                (false, 0, 0, 0)
            };

        let selected_node_pos = self.selected_node_label.as_ref().and_then(|lbl| {
            self.scene.nodes.iter().find(|n| &n.id == lbl).map(|n| {
                [
                    n.position.x as f32,
                    n.position.y as f32,
                    n.position.z as f32,
                ]
            })
        });

        let (ibl_cubemap_bound, active_tonemap, strided_decimations) =
            if let Some(bridge) = &self.portal_bridge {
                let trace = bridge.last_pass_trace();
                (
                    trace.ibl_cubemap_bound,
                    trace.active_tonemap.clone(),
                    bridge.fallback_counters().strided_decimations,
                )
            } else {
                (
                    false,
                    self.lookdev_live.last_input().tonemapper.as_label().to_string(),
                    0,
                )
            };

        let status = Webizen3dStatus {
            world_uri: self.world_uri.clone(),
            active_realm: self.active_realm.clone(),
            holo_validated,
            holo_version,
            holo_sections,
            max_raymarch_steps,
            node_count: self.scene.nodes.len(),
            edge_count: self.scene.edges.len(),
            loaded_mesh_count: self.loaded_meshes.len()
                + self.streamed_world_assets.len()
                + self.instanced_assets.len(),
            rendered_triangles: self.rendered_triangles,
            instance_count: self.instance_count,
            strided_decimations,
            ibl_cubemap_bound,
            active_tonemap,
            streamed_assets: self.streamed_world_assets.len(),
            stream_total: self.stream_total,
            selected_semantic_id: self.selected_semantic_id,
            selected_node_label: self.selected_node_label.clone(),
            selected_node_pos,
            camera_target: self.camera_target,
            camera_yaw: self.camera_yaw,
            camera_pitch: self.camera_pitch,
            camera_distance: self.camera_distance,
            sim_tick: self.sim_tick,
            vibe_eval_summary: self.vibe_eval_summary.clone(),
            last_error: self.last_error.clone(),
            lookdev_applied_revision: self.lookdev_live.applied_revision(),
            active_lens_label: self.lookdev_live.active_lens().label().to_string(),
            active_hardware_tier: self.lookdev_live.last_input().hardware_tier.label().to_string(),
            seam_safe_multi_display: self.lookdev_live.tier_budget().seam_safe_multi_display,
        };

        if let Ok(mut guard) = self.handle.inner.lock() {
            guard.status = status;
        }
    }
}

impl EtalonSurfaceDelegate for Webizen3dViewportDelegate {
    fn prepare(
        &mut self,
        device: &etalon::Device,
        _queue: &etalon::Queue,
    ) -> Result<(), EtalonSurfaceError> {
        self.blitter = Some(SurfaceBlitter::new(device));
        self.mesh_dirty = true;
        Ok(())
    }

    fn render_frame(
        &mut self,
        ctx: &EtalonFrameContext<'_>,
    ) -> Result<RenderOutcome, EtalonSurfaceError> {
        self.drain_commands();
        // Poll background webizen.native-world/v1 .10d/.hmc streamer (non-blocking)
        if let Some(rx) = &self.world_stream_rx {
            let mut got_any = false;
            for _ in 0..6 {
                match rx.try_recv() {
                    Ok(asset) => {
                        self.stream_total = asset.total_manifest_assets;
                        self.streamed_world_assets.push(asset);
                        got_any = true;
                    }
                    Err(_) => break,
                }
            }
            if got_any {
                self.mesh_dirty = true;
            }
        }
        let steps = self.clock.push_elapsed(Duration::from_millis(16));
        self.sim_tick = self.sim_tick.saturating_add(steps as u64);
        self.time_s += 0.016;
        if self.auto_rotate && !self.dragging {
            self.camera_yaw += 0.0025;
        }

        let width = ctx.width.max(2);
        let height = ctx.height.max(2);
        self.last_viewport_size = (width as f32, height as f32);

        if let Err(err) = self.ensure_portal_synced(width, height) {
            self.last_error = Some(err);
            self.sync_status();
            return Ok(RenderOutcome::ContinuousRedraw);
        }

        let time_s = self.time_s;
        if let Some(bridge) = &mut self.portal_bridge {
            match bridge.render_beauty_rgba8(time_s) {
                Ok(rgba8) => {
                    if let Some(blitter) = &mut self.blitter {
                        blitter.present_rgba8(
                            ctx.device,
                            ctx.queue,
                            ctx.target_view,
                            width,
                            height,
                            rgba8,
                        );
                    }
                }
                Err(err) => {
                    self.last_error = Some(err);
                }
            }
        }

        self.sync_status();
        Ok(RenderOutcome::ContinuousRedraw)
    }

    fn paint_fallback(&mut self, width: u32, height: u32, _scale: f64) -> Scene {
        self.drain_commands();
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;

        let mut scene = Scene::new();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(10, 16, 32, 255),
            None,
            &Rect::new(0.0, 0.0, f64::from(w), f64::from(h)),
        );

        for edge in &self.scene.edges {
            let (x1, y1, _) = self.project_point(&edge.from, w, h);
            let (x2, y2, _) = self.project_point(&edge.to, w, h);
            scene.stroke(
                &Stroke::new(edge.width.max(1.0)),
                Affine::IDENTITY,
                Color::from_rgba8(56, 189, 248, 120),
                None,
                &Line::new(
                    Point::new(f64::from(x1), f64::from(y1)),
                    Point::new(f64::from(x2), f64::from(y2)),
                ),
            );
        }

        for node in &self.scene.nodes {
            let (sx, sy, depth) = self.project_point(&node.position, w, h);
            let r = ((node.radius as f32) * (3.5 / depth)).clamp(4.0, 32.0);
            let sid = semantic_id_for_label(&node.id);
            let color = if self.selected_semantic_id == Some(sid) {
                Color::from_rgba8(250, 204, 21, 255)
            } else {
                parse_hex_rgba8(&node.color)
            };
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                color,
                None,
                &Circle::new(Point::new(f64::from(sx), f64::from(sy)), f64::from(r)),
            );
        }

        self.sync_status();
        scene
    }

    fn handle_event(&mut self, event: &UiEvent, _scale: f64) {
        match event {
            UiEvent::Wheel(wheel) => {
                let dy = match wheel.delta {
                    BlitzWheelDelta::Lines(_, y) => (y * 32.0) as f32,
                    BlitzWheelDelta::Pixels(_, y) => y as f32,
                };
                let dolly = dy * 0.005;
                self.camera_distance = (self.camera_distance - dolly).clamp(1.6, 18.0);
                self.sync_status();
            }
            UiEvent::PointerDown(ptr) => {
                self.dragging = true;
                self.auto_rotate = false;
                let (x, y) = (ptr.page_x(), ptr.page_y());
                self.last_pointer = Some((x, y));
                let (w, h) = self.last_viewport_size;
                if let Some(sid) = self.pick_semantic_id(ptr.element.x, ptr.element.y, w, h) {
                    self.selected_semantic_id = Some(sid);
                    self.selected_node_label = self
                        .scene
                        .nodes
                        .iter()
                        .find(|n| semantic_id_for_label(&n.id) == sid)
                        .map(|n| n.id.clone());
                    self.mesh_dirty = true;
                    self.sync_status();
                }
            }
            UiEvent::PointerMove(ptr) if self.dragging => {
                let (x, y) = (ptr.page_x(), ptr.page_y());
                if let Some((lx, ly)) = self.last_pointer {
                    let dx = x - lx;
                    let dy = y - ly;
                    if let Some(axis) = self.active_gizmo_axis {
                        let delta = match axis {
                            GizmoAxis::X => dx * 0.015,
                            GizmoAxis::Y => -dy * 0.015,
                            GizmoAxis::Z => dy * 0.015,
                        };
                        self.apply_gizmo_drag(axis, delta);
                    } else {
                        self.camera_yaw += dx * 0.008;
                        self.camera_pitch = (self.camera_pitch + dy * 0.006).clamp(-1.1, 1.1);
                    }
                }
                self.last_pointer = Some((x, y));
                self.sync_status();
            }
            UiEvent::PointerUp(_) => {
                self.dragging = false;
                self.active_gizmo_axis = None;
                self.last_pointer = None;
            }
            UiEvent::KeyDown(key_ev) => {
                let txt = key_ev.text.as_deref().unwrap_or("").to_ascii_lowercase();
                let step = 0.28_f32;
                match txt.as_str() {
                    "w" => self.move_camera_grounded(step, 0.0, 0.0),
                    "s" => self.move_camera_grounded(-step, 0.0, 0.0),
                    "a" => self.move_camera_grounded(0.0, -step, 0.0),
                    "d" => self.move_camera_grounded(0.0, step, 0.0),
                    "e" => self.move_camera_grounded(0.0, 0.0, step),
                    "q" => self.move_camera_grounded(0.0, 0.0, -step),
                    "x" if self.selected_node_label.is_some() => {
                        self.active_gizmo_axis = Some(GizmoAxis::X);
                    }
                    "y" if self.selected_node_label.is_some() => {
                        self.active_gizmo_axis = Some(GizmoAxis::Y);
                    }
                    "z" if self.selected_node_label.is_some() => {
                        self.active_gizmo_axis = Some(GizmoAxis::Z);
                    }
                    "1" => self.teleport_to_realm("field-studio"),
                    "2" => self.teleport_to_realm("community-grounds"),
                    "3" => self.teleport_to_realm("earth-solar-orbit"),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn intrinsic_sizes(&self) -> IntrinsicSizes {
        IntrinsicSizes::default()
    }

    fn pick_semantic_id(&self, local_x: f32, local_y: f32, width: f32, height: f32) -> Option<u64> {
        let mut best: Option<(f32, u64)> = None;
        for node in &self.scene.nodes {
            let (sx, sy, depth) = self.project_point(&node.position, width, height);
            let hit_r = ((node.radius as f32) * (3.5 / depth)).clamp(8.0, 36.0);
            let dx = local_x - sx;
            let dy = local_y - sy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= hit_r && best.is_none_or(|(best_d, _)| dist < best_d) {
                best = Some((dist, semantic_id_for_label(&node.id)));
            }
        }
        best.map(|(_, id)| id)
    }
}

fn parse_hex_rgba8(hex: &str) -> Color {
    let s = hex.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(56);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(189);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(248);
        return Color::from_rgba8(r, g, b, 240);
    }
    Color::from_rgba8(56, 189, 248, 240)
}

/// Evaluates a `.vibe` world/realm cell/expression using QualiaDB's canonical `vibe` engine.
pub fn evaluate_vibe_realm_script(source: &str) -> Result<String, String> {
    let trimmed = source.trim();
    let cell_src = if trimmed.starts_with('=') {
        trimmed.to_string()
    } else {
        format!("={trimmed}")
    };
    let mut host = vibe::LocalHost::default();
    let mut env = vibe::Env::default();
    match vibe::eval_cell(&cell_src, &mut host, &mut env) {
        Ok(val) => Ok(format!("{val:?}")),
        Err(diag) => Err(format!("{diag:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_holo_10d_and_picks_center_sanctuary_node() {
        let handle = Webizen3dViewportHandle::new();
        let delegate =
            Webizen3dViewportDelegate::new(handle.clone(), "qualia://chora/universe".to_string());

        let status = handle.status();
        assert!(status.holo_validated);
        assert_eq!(status.holo_version, 2);
        assert_eq!(status.node_count, 7);
        assert_eq!(status.edge_count, 6);
        assert_eq!(status.strided_decimations, 0);

        let picked = delegate.pick_semantic_id(400.0, 300.0, 800.0, 600.0);
        assert_eq!(
            picked,
            Some(semantic_id_for_label("qualia://chora/sanctuary-core"))
        );
    }

    #[test]
    fn wasd_grounding_realm_teleport_gizmo_drag_and_vibe_realm_eval_work() {
        let handle = Webizen3dViewportHandle::new();
        let mut delegate =
            Webizen3dViewportDelegate::new(handle.clone(), "https://webizen.au/".to_string());

        // 1. WASD grounded movement clamps Y above terrain height
        delegate.move_camera_grounded(0.5, 0.25, -50.0);
        let floor = terrain_height_at(delegate.camera_target[0], delegate.camera_target[2]);
        assert!(
            delegate.camera_target[1] >= floor + 0.14,
            "camera must clamp above terrain floor"
        );

        // 2. Realm teleport moves camera to Murrumbidgee Valley / Earth-Sun Orbit
        delegate.teleport_to_realm("community-grounds");
        assert_eq!(handle.status().active_realm, "community-grounds");
        assert!((handle.status().camera_target[0] - 1.55).abs() < 0.01);

        // 3. Interactive XYZ gizmo drag mutates selected node world coordinates
        delegate.selected_node_label = Some("https://webizen.au/#living-world".to_string());
        delegate.apply_gizmo_drag(GizmoAxis::X, 0.75);
        delegate.apply_gizmo_drag(GizmoAxis::Y, 0.40);
        let pos = handle
            .status()
            .selected_node_pos
            .expect("selected node pos");
        assert!((pos[0] - 0.75).abs() < 0.01);
        assert!((pos[1] - 0.40).abs() < 0.01);

        // 4. Real VibeScript realm evaluation via QualiaDB `vibe` crate
        let eval_res = evaluate_vibe_realm_script("=42 + 8").expect("vibe eval");
        assert!(
            eval_res.contains("50"),
            "unexpected vibe result: {eval_res}"
        );
    }
}
