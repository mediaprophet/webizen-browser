// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Public viewport command, status, HOLO 10D v2 validation, and default scene builders.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use etalon_render::webizen_core::scene_contract::{
    RenderScene, SceneCamera, SceneEdge, SceneNode, ScenePoint,
};
use serde::{Deserialize, Serialize};

pub const MAGIC_10D: &[u8; 4] = b"10D\0";
pub const FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE: u16 = 0x0306;
pub const HOLO_MAX_RAYMARCH_STEPS: u32 = 32;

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
        return Err(format!(
            "legacy 10D v{version} requires upgrade to Holographic v2"
        ));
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
    Load10dBytes {
        uri: String,
        bytes: Vec<u8>,
    },
    Load10dAssetInstance {
        id: String,
        path: PathBuf,
        position: [f32; 3],
        scale: f32,
        tint: [f32; 3],
    },
    ClearAssetMeshes,
    SetScene(RenderScene),
    OrbitDelta {
        yaw_rad: f32,
        pitch_rad: f32,
    },
    DollyDelta(f32),
    MoveCamera {
        forward: f32,
        right: f32,
        up: f32,
    },
    TeleportRealm(String),
    EvalVibeRealm {
        realm_name: String,
        source: String,
    },
    DragSelectedGizmo {
        axis: GizmoAxis,
        delta: f32,
    },
    ApplyLookDevLive(Box<crate::lookdev_live::LookDevLiveInput>),
    SwitchPresentationLens(crate::lookdev_live::ViewportPresentationLens),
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
    pub instance_count: usize,
    pub strided_decimations: u64,
    pub ibl_cubemap_bound: bool,
    pub active_tonemap: String,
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
    #[serde(default)]
    pub lookdev_applied_revision: u64,
    #[serde(default)]
    pub active_lens_label: String,
    #[serde(default)]
    pub active_hardware_tier: String,
    #[serde(default)]
    pub seam_safe_multi_display: bool,
}

#[derive(Clone, Default)]
pub struct Webizen3dViewportHandle {
    pub(crate) inner: Arc<Mutex<Webizen3dSharedState>>,
}

#[derive(Default)]
pub(crate) struct Webizen3dSharedState {
    pub(crate) pending: Vec<Webizen3dCommand>,
    pub(crate) status: Webizen3dStatus,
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
        (
            "qualia://chora/sanctuary-core",
            0.0,
            0.0,
            0.0,
            "#38bdf8",
            20.0,
        ),
        ("qualia://life/memory", -1.45, 0.55, 0.45, "#818cf8", 13.0),
        ("qualia://life/relations", 1.45, 0.55, 0.45, "#34d399", 13.0),
        ("qualia://life/care", -1.15, -0.65, 0.85, "#f472b6", 12.0),
        ("qualia://life/practice", 1.15, -0.65, 0.85, "#fbbf24", 12.0),
        ("qualia://life/world", 0.0, 1.15, -0.75, "#2dd4bf", 14.0),
        (
            "qualia://life/instruments",
            0.0,
            -0.95,
            -0.85,
            "#c084fc",
            12.0,
        ),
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
            from: origin,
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
        (
            "https://webizen.au/#living-world",
            0.0,
            0.0,
            0.0,
            "#dfc077",
            22.0,
        ),
        (
            "https://webizen.au/#field-studio · Cotter Bend · Camp",
            -1.55,
            0.45,
            0.55,
            "#34d399",
            15.0,
        ),
        (
            "https://webizen.au/#community-grounds · Murrumbidgee Valley",
            1.55,
            0.35,
            0.65,
            "#38bdf8",
            15.0,
        ),
        (
            "https://webizen.au/#earth-solar-orbit · Orbital · Earth-Sun",
            0.0,
            1.35,
            -0.75,
            "#fbbf24",
            16.0,
        ),
        (
            "https://webizen.au/atlas/ · Ecosystem Atlas",
            -1.10,
            -0.75,
            -0.65,
            "#2dd4bf",
            12.0,
        ),
        (
            "https://webizen.au/journey/ · Journey",
            1.10,
            -0.75,
            -0.65,
            "#c084fc",
            12.0,
        ),
        (
            "https://webizen.au/lab/ · Laboratory",
            0.0,
            -1.10,
            0.75,
            "#f472b6",
            12.0,
        ),
    ];

    for (id, x, y, z, color, radius) in nodes {
        scene.add_node(SceneNode {
            id: id.to_string(),
            position: ScenePoint { x, y, z },
            color: color.to_string(),
            radius,
            alpha: 0.96,
            is_inferencing: id.ends_with("#living-world"),
            pulse_rate: if id.ends_with("#living-world") {
                0.85
            } else {
                0.4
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
            from: origin,
            to: ScenePoint { x, y, z },
            color: "#dfc077".to_string(),
            width: 1.6,
            alpha: 0.85,
        });
    }

    scene
}
