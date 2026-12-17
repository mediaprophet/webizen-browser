// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Native QualiaDB / Webizen 3D & Holographic 10D v2 (`HOLO` `0x0306`) GPU viewport
//! implementing Aether's [`aether_native::EtalonSurfaceDelegate`] on the shared Etalon GPU device.
//!
//! Renders a real-time 60fps Etalon WGSL holographic 3D environment directly onto
//! `ctx.target_view` (`TextureFormat::Rgba8Unorm`):
//! - Deep spatial atmosphere + anti-aliased perspective ground grid
//! - Central raymarched holographic sanctuary/place orb with Fresnel rim glow
//! - Live 3D projected Place manifold / Six Life Domains asset nodes with glow halos & beams
//! - Interactive camera orbit, wheel dolly, and bijective 3D semantic picking (`pick_semantic_id`)

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub mod mesh_10d;
pub mod world_streamer;
use mesh_10d::{
    DecodedMesh10d, MeshVertex, append_transformed_mesh, append_world_placed_mesh,
    append_xyz_gizmo, build_living_world_terrain_mesh, decode_10d_mesh_from_bytes,
    decode_10d_mesh_from_path, terrain_height_at,
};
use world_streamer::{StreamedWorldAsset, spawn_webizen_world_stream};

use aether_native::{
    EtalonFrameContext, EtalonSurfaceDelegate, EtalonSurfaceError, RenderOutcome,
};
use aether_native_dom::IntrinsicSizes;
use anyrender::{PaintScene, Scene};
use blitz_traits::events::{BlitzWheelDelta, UiEvent};
use bytemuck::{Pod, Zeroable};
use etalon_render::webizen_core::scene_contract::{
    RenderScene, SceneCamera, SceneEdge, SceneNode, ScenePoint,
};
use kurbo::{Affine, Circle, Line, Point, Rect, Stroke};
use peniko::{Color, Fill};
use serde::{Deserialize, Serialize};
use webizen_runtime::FixedStepClock;

pub const MAGIC_10D: &[u8; 4] = b"10D\0";
pub const FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE: u16 = 0x0306;
pub const HOLO_MAX_RAYMARCH_STEPS: u32 = 32;
const MAX_GPU_NODES: usize = 32;

const WEBIZEN_3D_WGSL: &str = r#"
struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    node_count: u32,
    camera_yaw: f32,
    camera_pitch: f32,
    camera_distance: f32,
    selected_idx: i32,
    // Each node: xy = screen uv (0..1), z = radius_px, w = depth
    nodes_pos: array<vec4<f32>, 32>,
    // Each node color: rgb + pulse
    nodes_col: array<vec4<f32>, 32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    let p2 = fract(p * vec2<f32>(123.34, 456.21));
    let d = dot(p2, p2 + 45.32);
    return fract(p2.x * p2.y + d);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let res = max(u.resolution, vec2<f32>(1.0, 1.0));
    let aspect = res.x / res.y;
    let ndc = vec2<f32>((in.uv.x - 0.5) * 2.0 * aspect, (0.5 - in.uv.y) * 2.0);

    // 1. Atmospheric obsidian-cosmic gradient background
    let sky_top = vec3<f32>(0.025, 0.045, 0.105);
    let sky_hor = vec3<f32>(0.055, 0.105, 0.215);
    let sky_bot = vec3<f32>(0.018, 0.028, 0.065);
    let horizon_y = -sin(u.camera_pitch) * 0.45;
    let t_sky = clamp((ndc.y - horizon_y) * 0.9 + 0.5, 0.0, 1.0);
    var col = mix(sky_bot, mix(sky_hor, sky_top, smoothstep(0.45, 1.0, t_sky)), smoothstep(0.0, 0.55, t_sky));

    // Subtle radial nebula glow behind center
    let center_dist = length(ndc - vec2<f32>(0.0, horizon_y * 0.4));
    col += vec3<f32>(0.04, 0.15, 0.28) * exp(-center_dist * 1.9);

    // 2. Crisp pinpoint starfield above horizon
    if (ndc.y > horizon_y) {
        let star_uv = (in.uv * vec2<f32>(aspect, 1.0) + vec2<f32>(u.camera_yaw * 0.04, 0.0)) * 55.0;
        let star_cell = floor(star_uv);
        let cell_f = fract(star_uv) - 0.5;
        let h = hash21(star_cell);
        if (h > 0.965) {
            let d_star = length(cell_f);
            let point = smoothstep(0.16, 0.02, d_star);
            let twinkle = 0.55 + 0.45 * sin(u.time * 2.2 + h * 100.0);
            col += vec3<f32>(0.72, 0.88, 1.0) * point * twinkle * 0.85;
        }
    }

    // 3. Perspective 3D holographic ground plane grid (y = -1.15)
    let cy = cos(u.camera_yaw);
    let sy = sin(u.camera_yaw);
    let cp = cos(u.camera_pitch);
    let sp = sin(u.camera_pitch);

    let ro = vec3<f32>(sy * u.camera_distance * cp, sin(u.camera_pitch) * u.camera_distance + 0.35, cy * u.camera_distance * cp);
    let forward = normalize(-ro);
    let right = normalize(cross(forward, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, forward);
    let rd = normalize(forward * 1.45 + right * ndc.x + up * ndc.y);

    if (rd.y < -0.005) {
        let t_plane = (-1.25 - ro.y) / rd.y;
        if (t_plane > 0.0 && t_plane < 45.0) {
            let hit = ro + rd * t_plane;
            let gx = abs(fract(hit.x * 0.75 - 0.5) - 0.5) / max(fwidth(hit.x * 0.75), 0.01);
            let gz = abs(fract(hit.z * 0.75 - 0.5) - 0.5) / max(fwidth(hit.z * 0.75), 0.01);
            let line = 1.0 - min(min(gx, gz), 1.0);
            let fade = exp(-t_plane * 0.085);
            let ring_r = length(hit.xz);
            let ring = smoothstep(0.06, 0.0, abs(fract(ring_r * 0.25) - 0.5)) * 0.35;
            col += vec3<f32>(0.12, 0.58, 0.88) * (line * 0.38 + ring) * fade;
        }
    }

    // 4. Central Holographic 10D v2 Sanctuary Sphere (analytical ray-sphere + Fresnel)
    let sphere_r = 0.46;
    let b = dot(ro, rd);
    let c = dot(ro, ro) - sphere_r * sphere_r;
    let disc = b * b - c;
    if (disc > 0.0) {
        let t_hit = -b - sqrt(disc);
        if (t_hit > 0.0) {
            let p_hit = ro + rd * t_hit;
            let n = normalize(p_hit);
            let fresnel = pow(1.0 - max(dot(-rd, n), 0.0), 2.4);
            let lat_band = smoothstep(0.86, 0.98, abs(sin(n.y * 14.0 + u.time * 1.2)));
            let lon_band = smoothstep(0.90, 0.99, abs(sin(atan2(n.z, n.x) * 8.0 - u.time * 0.7)));
            let holo_core = vec3<f32>(0.08, 0.32, 0.56) * 0.65;
            let holo_rim = vec3<f32>(0.22, 0.78, 0.98) * (fresnel * 1.35 + (lat_band + lon_band) * 0.28);
            col = mix(col, holo_core + holo_rim, 0.88);
        }
    }

    // 5. Projected 3D Place / Asset Nodes & Connecting Beams to Core
    let px = in.uv * res;
    let core_px = u.nodes_pos[0].xy * res;
    let count = min(u.node_count, 32u);

    for (var i: u32 = 1u; i < count; i = i + 1u) {
        let np = u.nodes_pos[i];
        let n_px = np.xy * res;
        // Thin glowing beam from core to node
        let pa = px - core_px;
        let ba = n_px - core_px;
        let h_seg = clamp(dot(pa, ba) / max(dot(ba, ba), 1.0), 0.0, 1.0);
        let d_seg = length(pa - ba * h_seg);
        let beam = smoothstep(1.8, 0.3, d_seg) * 0.28;
        col += vec3<f32>(0.22, 0.74, 0.97) * beam;
    }

    for (var i: u32 = 0u; i < count; i = i + 1u) {
        let np = u.nodes_pos[i];
        let nc = u.nodes_col[i];
        let n_px = np.xy * res;
        let r = max(np.z, 4.0);
        let d = length(px - n_px);
        let pulse = 1.0 + 0.14 * sin(u.time * 2.5 + f32(i) * 0.9) * nc.w;
        let halo = exp(-d / (r * 1.45 * pulse)) * 0.55;
        let orb = smoothstep(r * 0.78, r * 0.35, d);
        let spec = smoothstep(r * 0.42, 0.0, length(px - (n_px - vec2<f32>(r * 0.22, r * 0.22)))) * 0.65;
        col += nc.rgb * halo;
        col = mix(col, nc.rgb * 1.15 + vec3<f32>(spec), orb * 0.92);
        // Golden selection reticle ring around picked 3D entity
        if (i32(i) == u.selected_idx) {
            let ring_d = abs(d - (r * 1.35 + sin(u.time * 4.0) * 1.5));
            let reticle = smoothstep(2.4, 0.5, ring_d);
            col = mix(col, vec3<f32>(0.98, 0.80, 0.08), reticle * 0.95);
        }
    }

    // Subtle vignette for studio polish
    let vig = 1.0 - smoothstep(0.65, 1.45, length((in.uv - 0.5) * 2.0)) * 0.28;
    return vec4<f32>(col * vig, 1.0);
}
"#;

const MESH_3D_WGSL: &str = r#"
struct MeshUniforms {
    view_proj: mat4x4<f32>,
    // xyz = camera eye world pos, w = elapsed time (seconds)
    camera_pos: vec4<f32>,
    // xyz = sun direction, w = sun elevation
    light_dir: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> mu: MeshUniforms;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    // [metallic, roughness, emissive, surface_kind]
    @location(4) pbr: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) pbr: vec4<f32>,
};

@vertex
fn vs_mesh(in: VsIn) -> VsOut {
    var out: VsOut;
    var pos = in.position;
    let t = mu.camera_pos.w;
    // Gentle animated river ripple displacement on water surface (surface_kind == 1.0)
    if (in.pbr.w > 0.5 && in.pbr.w < 1.5) {
        pos.y += sin(pos.x * 4.5 + t * 2.2) * 0.012 + cos(pos.z * 5.2 - t * 1.8) * 0.010;
    }
    out.clip_pos = mu.view_proj * vec4<f32>(pos, 1.0);
    out.world_pos = pos;
    out.normal = normalize(in.normal);
    out.color = in.color;
    out.uv = in.uv;
    out.pbr = in.pbr;
    return out;
}

@fragment
fn fs_mesh(in: VsOut) -> @location(0) vec4<f32> {
    let t = mu.camera_pos.w;
    let l = normalize(mu.light_dir.xyz);
    let v = normalize(mu.camera_pos.xyz - in.world_pos);
    let surface_kind = in.pbr.w;

    // 1. Atmospheric Sky Dome (surface_kind == 2.0)
    if (surface_kind > 1.5) {
        let dir = normalize(in.world_pos - mu.camera_pos.xyz);
        let elev = clamp(dir.y, 0.0, 1.0);
        let horizon = vec3<f32>(0.68, 0.80, 0.92);
        let zenith = vec3<f32>(0.14, 0.34, 0.68);
        let sun_dot = max(dot(dir, l), 0.0);
        let sun_disc = pow(sun_dot, 96.0) * vec3<f32>(1.4, 1.25, 0.95)
            + pow(sun_dot, 8.0) * vec3<f32>(0.25, 0.18, 0.10);
        let sky = mix(horizon, zenith, pow(elev, 0.55)) + sun_disc;
        return vec4<f32>(sky, 1.0);
    }

    // 2. Animated Reflective River Water (surface_kind == 1.0)
    var n = normalize(in.normal);
    var albedo = in.color.rgb;
    var metallic = clamp(in.pbr.x, 0.0, 1.0);
    var roughness = clamp(in.pbr.y, 0.04, 1.0);
    let emissive = in.pbr.z;

    if (surface_kind > 0.5 && surface_kind < 1.5) {
        let wx = sin(in.world_pos.x * 7.0 + t * 2.6) * 0.08 + cos(in.world_pos.z * 9.5 - t * 2.1) * 0.06;
        let wz = cos(in.world_pos.x * 6.0 - t * 1.9) * 0.07 + sin(in.world_pos.z * 8.0 + t * 2.4) * 0.06;
        n = normalize(vec3<f32>(n.x + wx, max(n.y, 0.7), n.z + wz));
        let ndv_w = max(dot(n, v), 0.0);
        let fresnel_w = 0.04 + 0.96 * pow(1.0 - ndv_w, 4.0);
        let deep_water = vec3<f32>(0.05, 0.24, 0.36);
        let sky_refl = vec3<f32>(0.55, 0.76, 0.94);
        albedo = mix(deep_water, sky_refl, fresnel_w * 0.72);
        roughness = 0.08;
        metallic = 0.05;
    }

    // 3. Physically Based Cook-Torrance GGX Metallic-Roughness + Hemisphere IBL
    let h = normalize(l + v);
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 0.001);
    let ndh = max(dot(n, h), 0.0);
    let hdv = max(dot(h, v), 0.0);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - hdv, 5.0);
    let a = roughness * roughness;
    let a2 = a * a;
    let denom_d = ndh * ndh * (a2 - 1.0) + 1.0;
    let d_ggx = a2 / max(3.14159265 * denom_d * denom_d, 0.0001);
    let k = (roughness + 1.0) * (roughness + 1.0) * 0.125;
    let g_v = ndv / (ndv * (1.0 - k) + k);
    let g_l = ndl / (ndl * (1.0 - k) + k);
    let spec = (d_ggx * g_v * g_l * fresnel) / max(4.0 * ndv * ndl, 0.001);

    let kd = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic);
    let sun_radiance = vec3<f32>(1.15, 1.08, 0.96);
    let direct = (kd * albedo / 3.14159265 + spec) * sun_radiance * ndl * 2.2;

    // Hemisphere sky/ground IBL ambient
    let sky_ibl = vec3<f32>(0.38, 0.52, 0.72);
    let ground_ibl = vec3<f32>(0.22, 0.20, 0.16);
    let ibl = mix(ground_ibl, sky_ibl, n.y * 0.5 + 0.5) * albedo * (1.0 - metallic * 0.5);

    // Distance atmospheric aerial perspective
    let dist = length(mu.camera_pos.xyz - in.world_pos);
    let fog_t = clamp((dist - 12.0) / 36.0, 0.0, 0.55);
    let fog_col = vec3<f32>(0.52, 0.68, 0.84);
    let lit = mix(ibl + direct + albedo * emissive, fog_col, fog_t);
    return vec4<f32>(lit, in.color.a);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeshUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    light_dir: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuUniforms {
    resolution: [f32; 2],
    time: f32,
    node_count: u32,
    camera_yaw: f32,
    camera_pitch: f32,
    camera_distance: f32,
    selected_idx: i32,
    nodes_pos: [[f32; 4]; MAX_GPU_NODES],
    nodes_col: [[f32; 4]; MAX_GPU_NODES],
}

struct GpuPipelineState {
    pipeline: etalon::RenderPipeline,
    uniform_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
    mesh_pipeline: etalon::RenderPipeline,
    mesh_uniform_buf: etalon::Buffer,
    mesh_bind_group: etalon::BindGroup,
    depth_tex: Option<etalon::Texture>,
    depth_view: Option<etalon::TextureView>,
    depth_extent: (u32, u32),
    vertex_buf: Option<etalon::Buffer>,
    index_buf: Option<etalon::Buffer>,
    index_count: u32,
}

struct IconGpuState {
    pipeline: etalon::RenderPipeline,
    uniform_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
}

struct LoadedAssetMesh {
    id: String,
    mesh: DecodedMesh10d,
    position: [f32; 3],
    scale: f32,
}

/// Validated metadata for a Holographic 10D v2 (`.10d`) container.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Validated10dMetadata {
    pub version: u32,
    pub section_count: usize,
    pub max_raymarch_steps: u32,
}

pub fn build_minimal_holo_10d_v2() -> Vec<u8> {
    let mut buf = Vec::with_capacity(16);
    buf.extend_from_slice(MAGIC_10D);
    buf.extend_from_slice(&2u32.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf
}

pub fn validate_10d_holographic_v2(bytes: &[u8]) -> Result<Validated10dMetadata, String> {
    if bytes.len() < 16 {
        return Err("10D container shorter than 16-byte header".to_string());
    }
    if &bytes[0..4] != MAGIC_10D {
        return Err("missing 10D\\0 magic header".to_string());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version < 2 {
        return Err(format!("legacy 10D v{version} requires upgrade to Holographic v2"));
    }
    let section_count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let field_kind = u16::from_le_bytes([bytes[12], bytes[13]]);
    if field_kind != FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE {
        return Err(format!(
            "missing mandatory HOLO 0x0306 phase-space section (got 0x{field_kind:04x})"
        ));
    }
    Ok(Validated10dMetadata {
        version,
        section_count: section_count.max(1),
        max_raymarch_steps: HOLO_MAX_RAYMARCH_STEPS,
    })
}

/// Active 3D XYZ gizmo drag axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GizmoAxis {
    X,
    Y,
    Z,
}

#[derive(Clone, Debug)]
pub enum Webizen3dCommand {
    LoadWorldUri(String),
    Load10dBytes { uri: String, bytes: Vec<u8> },
    Load10dAssetInstance {
        id: String,
        path: PathBuf,
        position: [f32; 3],
        scale: f32,
        tint: [f32; 3],
    },
    ClearAssetMeshes,
    SetScene(RenderScene),
    OrbitDelta { yaw_rad: f32, pitch_rad: f32 },
    DollyDelta(f32),
    MoveCamera { forward: f32, right: f32, up: f32 },
    TeleportRealm(String),
    EvalVibeRealm { realm_name: String, source: String },
    DragSelectedGizmo { axis: GizmoAxis, delta: f32 },
    ResetCamera,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Webizen3dStatus {
    pub world_uri: String,
    pub active_realm: String,
    pub holo_validated: bool,
    pub holo_version: u32,
    pub holo_sections: usize,
    pub max_raymarch_steps: u32,
    pub node_count: usize,
    pub edge_count: usize,
    pub loaded_mesh_count: usize,
    pub rendered_triangles: usize,
    pub streamed_assets: usize,
    pub stream_total: usize,
    pub selected_semantic_id: Option<u64>,
    pub selected_node_label: Option<String>,
    pub selected_node_pos: Option<[f32; 3]>,
    pub camera_target: [f32; 3],
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub camera_distance: f32,
    pub sim_tick: u64,
    pub vibe_eval_summary: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Default)]
pub struct Webizen3dViewportHandle {
    inner: Arc<Mutex<Webizen3dSharedState>>,
}

#[derive(Default)]
struct Webizen3dSharedState {
    pending: Vec<Webizen3dCommand>,
    status: Webizen3dStatus,
}

impl Webizen3dViewportHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn send(&self, cmd: Webizen3dCommand) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.pending.push(cmd);
        }
    }

    pub fn status(&self) -> Webizen3dStatus {
        self.inner
            .lock()
            .map(|g| g.status.clone())
            .unwrap_or_default()
    }
}

pub fn semantic_id_for_label(label: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in label.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn build_default_chora_universe_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    scene.set_background("#0b1120");
    scene.camera = SceneCamera::default();

    let nodes = [
        ("qualia://chora/sanctuary-core", 0.0, 0.0, 0.0, "#38bdf8", 20.0),
        ("qualia://life/memory", -1.45, 0.55, 0.45, "#818cf8", 13.0),
        ("qualia://life/relations", 1.45, 0.55, 0.45, "#34d399", 13.0),
        ("qualia://life/care", -1.15, -0.65, 0.85, "#f472b6", 12.0),
        ("qualia://life/practice", 1.15, -0.65, 0.85, "#fbbf24", 12.0),
        ("qualia://life/world", 0.0, 1.15, -0.75, "#2dd4bf", 14.0),
        ("qualia://life/instruments", 0.0, -0.95, -0.85, "#c084fc", 12.0),
    ];

    for (id, x, y, z, color, radius) in nodes {
        scene.add_node(SceneNode {
            id: id.to_string(),
            position: ScenePoint { x, y, z },
            color: color.to_string(),
            radius,
            alpha: 0.95,
            is_inferencing: id.ends_with("sanctuary-core"),
            pulse_rate: if id.ends_with("sanctuary-core") {
                0.9
            } else {
                0.35
            },
            ..SceneNode::default()
        });
    }

    let origin = ScenePoint {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    for &(_, x, y, z, _, _) in &nodes[1..] {
        scene.edges.push(SceneEdge {
            from: origin.clone(),
            to: ScenePoint { x, y, z },
            color: "#334155".to_string(),
            width: 1.5,
            alpha: 0.85,
        });
    }

    scene
}

/// Builds the native 3D scene for `https://webizen.au` ("Webizen — The living world")
/// exposing its real manifold regions (Cotter Bend · Camp, Murrumbidgee Valley, Orbital · Earth–Sun).
pub fn build_webizen_au_living_world_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    scene.set_background("#0b1120");
    scene.camera = SceneCamera::default();

    let nodes = [
        ("https://webizen.au/#living-world", 0.0, 0.0, 0.0, "#dfc077", 22.0),
        ("https://webizen.au/#field-studio · Cotter Bend · Camp", -1.55, 0.45, 0.55, "#34d399", 15.0),
        ("https://webizen.au/#community-grounds · Murrumbidgee Valley", 1.55, 0.35, 0.65, "#38bdf8", 15.0),
        ("https://webizen.au/#earth-solar-orbit · Orbital · Earth-Sun", 0.0, 1.35, -0.75, "#fbbf24", 16.0),
        ("https://webizen.au/atlas/ · Ecosystem Atlas", -1.10, -0.75, -0.65, "#2dd4bf", 12.0),
        ("https://webizen.au/journey/ · Journey", 1.10, -0.75, -0.65, "#c084fc", 12.0),
        ("https://webizen.au/lab/ · Laboratory", 0.0, -1.10, 0.75, "#f472b6", 12.0),
    ];

    for (id, x, y, z, color, radius) in nodes {
        scene.add_node(SceneNode {
            id: id.to_string(),
            position: ScenePoint { x, y, z },
            color: color.to_string(),
            radius,
            alpha: 0.96,
            is_inferencing: id.ends_with("#living-world"),
            pulse_rate: if id.ends_with("#living-world") { 0.85 } else { 0.4 },
            ..SceneNode::default()
        });
    }

    let origin = ScenePoint { x: 0.0, y: 0.0, z: 0.0 };
    for &(_, x, y, z, _, _) in &nodes[1..] {
        scene.edges.push(SceneEdge {
            from: origin.clone(),
            to: ScenePoint { x, y, z },
            color: "#dfc077".to_string(),
            width: 1.6,
            alpha: 0.85,
        });
    }

    scene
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
    loaded_meshes: Vec<LoadedAssetMesh>,
    streamed_world_assets: Vec<StreamedWorldAsset>,
    world_stream_rx: Option<Receiver<StreamedWorldAsset>>,
    stream_total: usize,
    mesh_dirty: bool,
    rendered_triangles: usize,
    gpu_state: Option<GpuPipelineState>,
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
            loaded_meshes: Vec::new(),
            streamed_world_assets: Vec::new(),
            world_stream_rx,
            stream_total: 0,
            mesh_dirty: true,
            rendered_triangles: 0,
            gpu_state: None,
        };
        delegate.sync_status();
        delegate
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
                            && let Ok(mesh) = decode_10d_mesh_from_path(&p, [0.36, 0.82, 0.56], 16_000)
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
                    self.world_uri = uri;
                    self.last_error = None;
                }
                Webizen3dCommand::Load10dBytes { uri, bytes } => {
                    self.world_uri = uri.clone();
                    if let Ok(mesh) = decode_10d_mesh_from_bytes(&bytes, [0.36, 0.82, 0.56], 16_000) {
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
                                self.last_error = Some(format!("HOLO 0x0306 validation failed: {e}"));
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
                    if let Ok(mesh) = decode_10d_mesh_from_path(&path, tint, 10_000) {
                        let ground_y = terrain_height_at(position[0], position[2]);
                        let placed_pos = [position[0], ground_y + position[1].max(0.0), position[2]];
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
                    self.mesh_dirty = true;
                }
                Webizen3dCommand::SetScene(scene) => {
                    self.scene = scene;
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

    fn build_uniforms(&self, width: u32, height: u32) -> GpuUniforms {
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        let mut nodes_pos = [[0.0f32; 4]; MAX_GPU_NODES];
        let mut nodes_col = [[0.0f32; 4]; MAX_GPU_NODES];

        let mut selected_idx: i32 = -1;
        let count = self.scene.nodes.len().min(MAX_GPU_NODES);
        for (i, node) in self.scene.nodes.iter().take(count).enumerate() {
            let (sx, sy, depth) = self.project_point(&node.position, w, h);
            let r = ((node.radius as f32) * (3.6 / depth)).clamp(5.0, 34.0);
            nodes_pos[i] = [sx / w, sy / h, r, depth];
            let (cr, cg, cb) = parse_hex_rgb_f32(&node.color);
            nodes_col[i] = [cr, cg, cb, node.pulse_rate as f32];
            if self.selected_semantic_id == Some(semantic_id_for_label(&node.id)) {
                selected_idx = i as i32;
            }
        }

        GpuUniforms {
            resolution: [w, h],
            time: self.time_s,
            node_count: count as u32,
            camera_yaw: self.camera_yaw,
            camera_pitch: self.camera_pitch,
            camera_distance: self.camera_distance,
            selected_idx,
            nodes_pos,
            nodes_col,
        }
    }

    fn build_mesh_uniforms(&self, width: u32, height: u32) -> MeshUniforms {
        let aspect = (width.max(1) as f32) / (height.max(1) as f32);
        let cy = self.camera_yaw.cos();
        let sy = self.camera_yaw.sin();
        let cp = self.camera_pitch.cos();
        let sp = self.camera_pitch.sin();
        let target = self.camera_target;
        let eye = [
            target[0] + sy * self.camera_distance * cp,
            (target[1] + sp * self.camera_distance + 0.7).max(terrain_height_at(target[0], target[2]) + 0.25),
            target[2] + cy * self.camera_distance * cp,
        ];
        let view = look_at_rh(eye, target, [0.0, 1.0, 0.0]);
        let proj = perspective_rh(52.0f32.to_radians(), aspect, 0.1, 120.0);
        let view_proj = mat4_mul(proj, view);
        MeshUniforms {
            view_proj,
            camera_pos: [eye[0], eye[1], eye[2], self.time_s],
            light_dir: [0.55, 0.82, 0.42, 0.65],
        }
    }

    fn sync_status(&self) {
        let (holo_validated, holo_version, holo_sections, max_raymarch_steps) =
            if let Some(meta) = &self.holo_meta {
                (true, meta.version, meta.section_count, meta.max_raymarch_steps)
            } else {
                (false, 0, 0, 0)
            };

        let selected_node_pos = self.selected_node_label.as_ref().and_then(|lbl| {
            self.scene
                .nodes
                .iter()
                .find(|n| &n.id == lbl)
                .map(|n| [n.position.x as f32, n.position.y as f32, n.position.z as f32])
        });

        let status = Webizen3dStatus {
            world_uri: self.world_uri.clone(),
            active_realm: self.active_realm.clone(),
            holo_validated,
            holo_version,
            holo_sections,
            max_raymarch_steps,
            node_count: self.scene.nodes.len(),
            edge_count: self.scene.edges.len(),
            loaded_mesh_count: self.loaded_meshes.len() + self.streamed_world_assets.len(),
            rendered_triangles: self.rendered_triangles,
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
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("webizen-3d-holo-shader"),
            source: etalon::ShaderSource::Wgsl(WEBIZEN_3D_WGSL.into()),
        });

        let uniform_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("webizen-3d-uniforms"),
            size: std::mem::size_of::<GpuUniforms>() as u64,
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("webizen-3d-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("webizen-3d-bg"),
            layout: &bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("webizen-3d-pipeline-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("webizen-3d-holo-pipeline"),
            layout: Some(&layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: etalon::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState::default(),
            depth_stencil: None,
            multisample: etalon::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let mesh_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("webizen-3d-mesh-shader"),
            source: etalon::ShaderSource::Wgsl(MESH_3D_WGSL.into()),
        });

        let mesh_uniform_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("webizen-3d-mesh-uniforms"),
            size: std::mem::size_of::<MeshUniforms>() as u64,
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mesh_bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("webizen-3d-mesh-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let mesh_bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("webizen-3d-mesh-bg"),
            layout: &mesh_bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: mesh_uniform_buf.as_entire_binding(),
            }],
        });

        let mesh_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("webizen-3d-mesh-layout"),
            bind_group_layouts: &[Some(&mesh_bgl)],
            immediate_size: 0,
        });

        let mesh_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("webizen-3d-mesh-pipeline"),
            layout: Some(&mesh_layout),
            vertex: etalon::VertexState {
                module: &mesh_shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[Some(etalon::VertexBufferLayout {
                    array_stride: std::mem::size_of::<MeshVertex>() as u64,
                    step_mode: etalon::VertexStepMode::Vertex,
                    attributes: &[
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x3,
                            offset: 0,
                            shader_location: 0,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x3,
                            offset: 12,
                            shader_location: 1,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x4,
                            offset: 24,
                            shader_location: 2,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x2,
                            offset: 40,
                            shader_location: 3,
                        },
                        etalon::VertexAttribute {
                            format: etalon::VertexFormat::Float32x4,
                            offset: 48,
                            shader_location: 4,
                        },
                    ],
                })],
            },
            fragment: Some(etalon::FragmentState {
                module: &mesh_shader,
                entry_point: Some("fs_mesh"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: etalon::TextureFormat::Rgba8Unorm,
                    blend: Some(etalon::BlendState::ALPHA_BLENDING),
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(etalon::DepthStencilState {
                format: etalon::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(etalon::CompareFunction::Less),
                stencil: etalon::StencilState::default(),
                bias: etalon::DepthBiasState::default(),
            }),
            multisample: etalon::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        self.gpu_state = Some(GpuPipelineState {
            pipeline,
            uniform_buf,
            bind_group,
            mesh_pipeline,
            mesh_uniform_buf,
            mesh_bind_group,
            depth_tex: None,
            depth_view: None,
            depth_extent: (0, 0),
            vertex_buf: None,
            index_buf: None,
            index_count: 0,
        });
        self.mesh_dirty = true;
        Ok(())
    }

    fn render_frame(
        &mut self,
        ctx: &EtalonFrameContext<'_>,
    ) -> Result<RenderOutcome, EtalonSurfaceError> {
        self.drain_commands();
        // Poll background webizen.native-world/v1 .10d streamer (up to 6 assets/frame, non-blocking)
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
        self.last_viewport_size = (ctx.width.max(1) as f32, ctx.height.max(1) as f32);

        let uniforms = self.build_uniforms(ctx.width, ctx.height);
        let mesh_uniforms = self.build_mesh_uniforms(ctx.width, ctx.height);

        // Rebuild combined 3D terrain + streamed webizen.au .10d world + Place Studio assets + XYZ gizmo
        if self.mesh_dirty {
            let mut all_verts = Vec::new();
            let mut all_indices = Vec::new();
            mesh_10d::append_sky_dome(&mut all_verts, &mut all_indices, 48.0);
            if self.streamed_world_assets.is_empty() {
                append_transformed_mesh(
                    &mut all_verts,
                    &mut all_indices,
                    &self.terrain_mesh,
                    [0.0, 0.0, 0.0],
                    1.0,
                );
            } else {
                // Real GIS world space centered on Cotter Community Grounds ([318.0, 76.7, 38.0])
                let world_origin = [318.0f32, 76.7, 38.0];
                let world_scale = 1.0 / 32.0;
                for asset in &self.streamed_world_assets {
                    if asset.placements.is_empty() {
                        append_world_placed_mesh(
                            &mut all_verts,
                            &mut all_indices,
                            &asset.mesh,
                            [0.0, 0.0, 0.0],
                            [0.0, 0.0, 0.0, 1.0],
                            [1.0, 1.0, 1.0],
                            world_origin,
                            world_scale,
                        );
                    } else {
                        for pl in &asset.placements {
                            append_world_placed_mesh(
                                &mut all_verts,
                                &mut all_indices,
                                &asset.mesh,
                                pl.translation,
                                pl.rotation,
                                pl.scale,
                                world_origin,
                                world_scale,
                            );
                        }
                    }
                }
            }
            for item in &self.loaded_meshes {
                append_transformed_mesh(
                    &mut all_verts,
                    &mut all_indices,
                    &item.mesh,
                    item.position,
                    item.scale,
                );
            }
            // Add 3D XYZ transform gizmo around selected node (or origin if none selected)
            let gizmo_center = self
                .selected_node_label
                .as_deref()
                .and_then(|lbl| self.scene.nodes.iter().find(|n| n.id == lbl))
                .map(|n| [n.position.x as f32, n.position.y as f32, n.position.z as f32])
                .unwrap_or([0.0, 0.05, 0.0]);
            append_xyz_gizmo(&mut all_verts, &mut all_indices, gizmo_center, 0.55);

            self.rendered_triangles = all_indices.len() / 3;
            if let Some(gpu) = &mut self.gpu_state {
                if !all_verts.is_empty() && !all_indices.is_empty() {
                    let v_bytes = bytemuck::cast_slice(&all_verts);
                    let i_bytes = bytemuck::cast_slice(&all_indices);
                    let vb = ctx.device.create_buffer(&etalon::BufferDescriptor {
                        label: Some("webizen-3d-mesh-vb"),
                        size: v_bytes.len() as u64,
                        usage: etalon::BufferUsages::VERTEX | etalon::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    let ib = ctx.device.create_buffer(&etalon::BufferDescriptor {
                        label: Some("webizen-3d-mesh-ib"),
                        size: i_bytes.len() as u64,
                        usage: etalon::BufferUsages::INDEX | etalon::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    ctx.queue.write_buffer(&vb, 0, v_bytes);
                    ctx.queue.write_buffer(&ib, 0, i_bytes);
                    gpu.vertex_buf = Some(vb);
                    gpu.index_buf = Some(ib);
                    gpu.index_count = all_indices.len() as u32;
                } else {
                    gpu.index_count = 0;
                }
            }
            self.mesh_dirty = false;
        }

        if let Some(gpu) = &mut self.gpu_state {
            ctx.queue
                .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
            ctx.queue
                .write_buffer(&gpu.mesh_uniform_buf, 0, bytemuck::bytes_of(&mesh_uniforms));
            let extent = (ctx.width.max(1), ctx.height.max(1));
            if gpu.depth_extent != extent || gpu.depth_view.is_none() {
                let dtex = ctx.device.create_texture(&etalon::TextureDescriptor {
                    label: Some("webizen-3d-depth"),
                    size: etalon::Extent3d {
                        width: extent.0,
                        height: extent.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: etalon::TextureDimension::D2,
                    format: etalon::TextureFormat::Depth32Float,
                    usage: etalon::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                let dview = dtex.create_view(&etalon::TextureViewDescriptor::default());
                gpu.depth_tex = Some(dtex);
                gpu.depth_view = Some(dview);
                gpu.depth_extent = extent;
            }
        }

        let mut encoder = ctx
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("webizen-3d-viewport-encoder"),
            });
        // Pass 1: Atmospheric sky, pinpoint starfield, Fresnel sanctuary orb, holographic nodes
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("webizen-3d-holo-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: ctx.target_view,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color {
                            r: 0.025,
                            g: 0.045,
                            b: 0.105,
                            a: 1.0,
                        }),
                        store: etalon::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if let Some(gpu) = &self.gpu_state {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, &gpu.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        // Pass 2: Depth-buffered 3D Living World terrain + real .10d meshes + 3D XYZ gizmo
        if let Some(gpu) = &self.gpu_state
            && let (Some(dview), Some(vb), Some(ib)) = (&gpu.depth_view, &gpu.vertex_buf, &gpu.index_buf)
            && gpu.index_count > 0
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("webizen-3d-mesh-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: ctx.target_view,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Load,
                        store: etalon::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: dview,
                    depth_ops: Some(etalon::Operations {
                        load: etalon::LoadOp::Clear(1.0),
                        store: etalon::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&gpu.mesh_pipeline);
            pass.set_bind_group(0, &gpu.mesh_bind_group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), etalon::IndexFormat::Uint32);
            pass.draw_indexed(0..gpu.index_count, 0, 0..1);
        }
        ctx.queue.submit(Some(encoder.finish()));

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
                &Stroke::new((edge.width as f64).max(1.0)),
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

    fn pick_semantic_id(
        &self,
        local_x: f32,
        local_y: f32,
        width: f32,
        height: f32,
    ) -> Option<u64> {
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

fn vec3_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn vec3_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vec3_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn vec3_norm(a: [f32; 3]) -> [f32; 3] {
    let l = vec3_dot(a, a).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn look_at_rh(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [[f32; 4]; 4] {
    let f = vec3_norm(vec3_sub(target, eye));
    let s = vec3_norm(vec3_cross(f, up));
    let u = vec3_cross(s, f);
    [
        [s[0], u[0], -f[0], 0.0],
        [s[1], u[1], -f[1], 0.0],
        [s[2], u[2], -f[2], 0.0],
        [-vec3_dot(s, eye), -vec3_dot(u, eye), vec3_dot(f, eye), 1.0],
    ]
}

fn perspective_rh(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    let nf = 1.0 / (near - far);
    [
        [f / aspect.max(0.1), 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far * nf, -1.0],
        [0.0, 0.0, far * near * nf, 0.0],
    ]
}

fn mat4_mul(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = a[0][r] * b[c][0]
                + a[1][r] * b[c][1]
                + a[2][r] * b[c][2]
                + a[3][r] * b[c][3];
        }
    }
    out
}

fn parse_hex_rgb_f32(hex: &str) -> (f32, f32, f32) {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
    }
    (0.22, 0.74, 0.97)
}

fn parse_hex_rgba8(hex: &str) -> Color {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return Color::from_rgba8(r, g, b, 245);
    }
    Color::from_rgba8(56, 189, 248, 245)
}

const ANIMATED_ICON_3D_WGSL: &str = r#"
struct IconUniforms {
    time: f32,
    tint_r: f32,
    tint_g: f32,
    tint_b: f32,
};

@group(0) @binding(0)
var<uniform> u: IconUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * 2.2;
    let r = length(p);
    let tint = vec3<f32>(u.tint_r, u.tint_g, u.tint_b);

    // Circular glass badge backing
    let badge = smoothstep(1.02, 0.94, r);
    var col = mix(vec3<f32>(0.04, 0.08, 0.16), vec3<f32>(0.09, 0.16, 0.30), 1.0 - r * 0.6);

    // Rotating 3D holographic globe/prism with Fresnel rim
    let sphere_r = 0.72;
    if (r < sphere_r) {
        let z = sqrt(max(sphere_r * sphere_r - r * r, 0.0));
        let n = normalize(vec3<f32>(p.x, -p.y, z));
        let a = u.time * 1.4;
        let rn = vec3<f32>(n.x * cos(a) - n.z * sin(a), n.y, n.x * sin(a) + n.z * cos(a));
        let fresnel = pow(1.0 - max(n.z, 0.0), 2.0);
        let lat = smoothstep(0.84, 0.98, abs(sin(rn.y * 9.0)));
        let lon = smoothstep(0.84, 0.98, abs(sin(atan2(rn.z, rn.x) * 4.0)));
        let spec = pow(max(dot(n, normalize(vec3<f32>(-0.4, 0.5, 0.8))), 0.0), 14.0);
        col = tint * (0.28 + fresnel * 0.95 + (lat + lon) * 0.35) + vec3<f32>(0.85, 0.95, 1.0) * spec * 0.85;
    } else {
        // Outer orbital glow ring
        let ring = smoothstep(0.10, 0.0, abs(r - 0.84));
        col += tint * ring * 0.75;
    }

    return vec4<f32>(col * badge, badge);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct IconUniforms {
    time: f32,
    tint_r: f32,
    tint_g: f32,
    tint_b: f32,
}

/// Reusable 60fps animated 3D Etalon GPU icon widget for browser chrome emblems & studio badges.
pub struct Animated3dIconDelegate {
    time_s: f32,
    tint: [f32; 3],
    gpu_state: Option<IconGpuState>,
}

impl Animated3dIconDelegate {
    pub fn new(tint_rgb: [f32; 3]) -> Self {
        Self {
            time_s: 0.0,
            tint: tint_rgb,
            gpu_state: None,
        }
    }
}

impl EtalonSurfaceDelegate for Animated3dIconDelegate {
    fn prepare(
        &mut self,
        device: &etalon::Device,
        _queue: &etalon::Queue,
    ) -> Result<(), EtalonSurfaceError> {
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("webizen-3d-icon-shader"),
            source: etalon::ShaderSource::Wgsl(ANIMATED_ICON_3D_WGSL.into()),
        });
        let uniform_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("webizen-3d-icon-uniforms"),
            size: std::mem::size_of::<IconUniforms>() as u64,
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("webizen-3d-icon-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("webizen-3d-icon-bg"),
            layout: &bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("webizen-3d-icon-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("webizen-3d-icon-pipeline"),
            layout: Some(&layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: etalon::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState::default(),
            depth_stencil: None,
            multisample: etalon::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        self.gpu_state = Some(IconGpuState {
            pipeline,
            uniform_buf,
            bind_group,
        });
        Ok(())
    }

    fn render_frame(
        &mut self,
        ctx: &EtalonFrameContext<'_>,
    ) -> Result<RenderOutcome, EtalonSurfaceError> {
        self.time_s += 0.016;
        let u = IconUniforms {
            time: self.time_s,
            tint_r: self.tint[0],
            tint_g: self.tint[1],
            tint_b: self.tint[2],
        };
        if let Some(gpu) = &self.gpu_state {
            ctx.queue
                .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&u));
        }
        let mut encoder = ctx
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("webizen-3d-icon-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("webizen-3d-icon-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: ctx.target_view,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color::TRANSPARENT),
                        store: etalon::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if let Some(gpu) = &self.gpu_state {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, &gpu.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        ctx.queue.submit(Some(encoder.finish()));
        Ok(RenderOutcome::ContinuousRedraw)
    }

    fn intrinsic_sizes(&self) -> IntrinsicSizes {
        IntrinsicSizes::default()
    }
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
        let pos = handle.status().selected_node_pos.expect("selected node pos");
        assert!((pos[0] - 0.75).abs() < 0.01);
        assert!((pos[1] - 0.40).abs() < 0.01);

        // 4. Real VibeScript realm evaluation via QualiaDB `vibe` crate
        let eval_res = evaluate_vibe_realm_script("=42 + 8").expect("vibe eval");
        assert!(eval_res.contains("50"), "unexpected vibe result: {eval_res}");
    }
}
