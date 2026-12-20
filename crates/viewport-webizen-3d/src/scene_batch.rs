// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Lossless multi-material + GPU-instanced scene batch builder for `PortalGpu`.

use std::collections::{HashMap, HashSet};

use etalon_render::webizen_core::scene_contract::SceneNode;
use qualia_core_db::container_10d::{MaterialRecord, SubmeshRange};
use qualia_core_db::render::instance_culling::GpuInstanceRecord;
use sha2::{Digest, Sha256};

use crate::mesh_10d::DecodedMesh10d;
use crate::world_streamer::NativeWorldPlacement;

pub const IDENTITY_MAT4: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Builds a column-major TRS matrix from translation, xyzw quaternion, and scale.
pub fn trs_mat4(translation: [f32; 3], quat_xyzw: [f32; 4], scale: [f32; 3]) -> [[f32; 4]; 4] {
    let [qx, qy, qz, qw] = quat_xyzw;
    let qlen = (qx * qx + qy * qy + qz * qz + qw * qw).sqrt();
    let (x, y, z, w) = if qlen > 1e-6 && qlen.is_finite() {
        (qx / qlen, qy / qlen, qz / qlen, qw / qlen)
    } else {
        (0.0, 0.0, 0.0, 1.0)
    };
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, yz) = (x * y, x * z, y * z);
    let (wx, wy, wz) = (w * x, w * y, w * z);
    let [sx, sy, sz] = scale;

    [
        [
            (1.0 - 2.0 * (yy + zz)) * sx,
            (2.0 * (xy + wz)) * sx,
            (2.0 * (xz - wy)) * sx,
            0.0,
        ],
        [
            (2.0 * (xy - wz)) * sy,
            (1.0 - 2.0 * (xx + zz)) * sy,
            (2.0 * (yz + wx)) * sy,
            0.0,
        ],
        [
            (2.0 * (xz + wy)) * sz,
            (2.0 * (yz - wx)) * sz,
            (1.0 - 2.0 * (xx + yy)) * sz,
            0.0,
        ],
        [translation[0], translation[1], translation[2], 1.0],
    ]
}

/// Builds a column-major world-space placement matrix centered around `world_origin`.
pub fn placement_world_mat4(
    pl: &NativeWorldPlacement,
    world_origin: [f32; 3],
    world_scale: f32,
) -> [[f32; 4]; 4] {
    let t = [
        (pl.translation[0] - world_origin[0]) * world_scale,
        (pl.translation[1] - world_origin[1]) * world_scale,
        (pl.translation[2] - world_origin[2]) * world_scale,
    ];
    let s = [
        pl.scale[0] * world_scale,
        pl.scale[1] * world_scale,
        pl.scale[2] * world_scale,
    ];
    trs_mat4(t, pl.rotation, s)
}

/// Unified lossless multi-material + GPU-instanced scene batch ready for `PortalGpu`.
#[derive(Default)]
pub struct PortalSceneBatch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub has_authored_tangents: bool,
    pub colors: Vec<[f32; 4]>,
    pub uv0: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub materials: Vec<MaterialRecord>,
    pub ranges: Vec<SubmeshRange>,
    pub texture_blobs: Vec<Vec<u8>>,
    seen_texture_digests: HashSet<[u8; 32]>,
    pub group_descriptors: Vec<u32>,
    pub instances: Vec<GpuInstanceRecord>,
    pub water_positions: Vec<[f32; 3]>,
    pub water_indices: Vec<u32>,
    next_material_id: u64,
}

impl PortalSceneBatch {
    pub fn new() -> Self {
        Self {
            next_material_id: 1,
            ..Self::default()
        }
    }

    /// Appends a prototype `DecodedMesh10d` ONCE with `instance_records` GPU instances.
    pub fn push_instanced_prototype(
        &mut self,
        mesh: &DecodedMesh10d,
        instance_records: &[GpuInstanceRecord],
    ) {
        if mesh.positions.is_empty() || mesh.indices.len() < 3 || instance_records.is_empty() {
            return;
        }
        let first_index = self.indices.len() as u32;
        let first_instance = self.instances.len() as u32;
        self.append_mesh_geometry(mesh);
        let index_count = (self.indices.len() as u32) - first_index;
        if index_count == 0 {
            return;
        }
        self.instances.extend_from_slice(instance_records);
        self.group_descriptors.extend_from_slice(&[
            first_index,
            index_count,
            first_instance,
            instance_records.len() as u32,
        ]);
    }

    /// Appends a single-instance static world-space mesh.
    pub fn push_static_mesh(
        &mut self,
        mesh: &DecodedMesh10d,
        transform: [[f32; 4]; 4],
        semantic_id: u64,
    ) {
        let rec = GpuInstanceRecord::new(transform, semantic_id);
        self.push_instanced_prototype(mesh, &[rec]);
    }

    /// Appends a crisp 3D XYZ transform gizmo (Red X, Green Y, Blue Z rods) at `center`.
    pub fn push_xyz_gizmo(&mut self, center: [f32; 3], axis_len: f32) {
        let r = (axis_len * 0.045).max(0.015);
        let axes = [
            (
                [center[0], center[1] - r, center[2] - r],
                [center[0] + axis_len, center[1] + r, center[2] + r],
                [0.96, 0.24, 0.26, 1.0],
                [0.45, 0.06, 0.06],
            ),
            (
                [center[0] - r, center[1], center[2] - r],
                [center[0] + r, center[1] + axis_len, center[2] + r],
                [0.18, 0.86, 0.44, 1.0],
                [0.05, 0.40, 0.14],
            ),
            (
                [center[0] - r, center[1] - r, center[2]],
                [center[0] + r, center[1] + r, center[2] + axis_len],
                [0.22, 0.62, 0.98, 1.0],
                [0.06, 0.20, 0.45],
            ),
        ];
        let first_index = self.indices.len() as u32;
        let first_instance = self.instances.len() as u32;
        for (min, max, base_color, emissive) in axes {
            self.append_box_submesh(min, max, base_color, emissive, 0.25, 0.30, 0);
        }
        let index_count = (self.indices.len() as u32) - first_index;
        self.instances
            .push(GpuInstanceRecord::new(IDENTITY_MAT4, 0));
        self.group_descriptors
            .extend_from_slice(&[first_index, index_count, first_instance, 1]);
    }

    /// Appends glossy PBR beacon markers for the active semantic `SceneNode`s.
    pub fn push_scene_node_beacons(
        &mut self,
        nodes: &[SceneNode],
        selected_semantic_id: Option<u64>,
        semantic_id_fn: fn(&str) -> u64,
    ) {
        if nodes.is_empty() {
            return;
        }
        let first_index = self.indices.len() as u32;
        let first_instance = self.instances.len() as u32;
        for node in nodes {
            let sid = semantic_id_fn(&node.id);
            let is_sel = selected_semantic_id == Some(sid);
            let (r, g, b) = parse_hex_rgb_f32(&node.color);
            let half = ((node.radius as f32) * 0.008).clamp(0.06, 0.18);
            let c = [
                node.position.x as f32,
                node.position.y as f32,
                node.position.z as f32,
            ];
            let base = if is_sel {
                [1.0, 0.85, 0.24, 1.0]
            } else {
                [r, g, b, 1.0]
            };
            let emissive = if is_sel {
                [0.95, 0.72, 0.14]
            } else {
                [r * 0.35, g * 0.35, b * 0.35]
            };
            self.append_box_submesh(
                [c[0] - half, c[1] - half, c[2] - half],
                [c[0] + half, c[1] + half, c[2] + half],
                base,
                emissive,
                0.75,
                0.18,
                sid,
            );
        }
        let index_count = (self.indices.len() as u32) - first_index;
        if index_count > 0 {
            self.instances
                .push(GpuInstanceRecord::new(IDENTITY_MAT4, 0));
            self.group_descriptors.extend_from_slice(&[
                first_index,
                index_count,
                first_instance,
                1,
            ]);
        }
    }

    pub fn set_water_geometry(&mut self, positions: Vec<[f32; 3]>, indices: Vec<u32>) {
        self.water_positions = positions;
        self.water_indices = indices;
    }

    pub fn total_instanced_triangles(&self) -> usize {
        self.group_descriptors
            .as_chunks::<4>()
            .0
            .iter()
            .map(|g| (g[1] as usize / 3) * (g[3] as usize))
            .sum()
    }

    fn append_mesh_geometry(&mut self, mesh: &DecodedMesh10d) {
        let base_vertex = self.positions.len() as u32;
        let base_index = self.indices.len() as u32;
        let vcount = mesh.positions.len();

        self.positions.extend_from_slice(&mesh.positions);

        let computed_normals;
        let src_normals: &[[f32; 3]] = match &mesh.normals {
            Some(n) if n.len() == vcount => n,
            _ => {
                computed_normals = compute_smooth_normals(&mesh.positions, &mesh.indices);
                &computed_normals
            }
        };
        for &n in src_normals {
            self.normals.push(sanitize_unit_normal(n));
        }

        if let Some(t) = &mesh.tangents
            && t.len() == vcount
        {
            self.has_authored_tangents = true;
            for (&tan, &n) in t.iter().zip(src_normals.iter()) {
                self.tangents.push(sanitize_tangent(tan, n));
            }
        } else {
            for &n in src_normals {
                self.tangents.push(default_tangent_for_normal(n));
            }
        }

        if mesh.colors.len() == vcount {
            self.colors.extend_from_slice(&mesh.colors);
        } else {
            self.colors
                .resize(self.colors.len() + vcount, [1.0, 1.0, 1.0, 1.0]);
        }

        if let Some(uvs) = &mesh.uv0
            && uvs.len() == vcount
        {
            self.uv0.extend_from_slice(uvs);
        } else {
            self.uv0.resize(self.uv0.len() + vcount, [0.0, 0.0]);
        }

        for &idx in &mesh.indices {
            self.indices.push(base_vertex + idx);
        }

        // Remap MaterialRecord IDs strictly ascending so PortalGpu binary_search_by_key succeeds.
        let mut id_map: HashMap<u64, u64> = HashMap::with_capacity(mesh.materials.len());
        for mat in &mesh.materials {
            let new_id = self.next_material_id;
            self.next_material_id = self.next_material_id.saturating_add(1);
            let mut remapped = *mat;
            remapped.id = new_id;
            id_map.insert(mat.id, new_id);
            self.materials.push(remapped);
        }

        let fallback_mat_id = self.materials.last().map(|m| m.id).unwrap_or(1);
        for range in &mesh.ranges {
            if range.index_count == 0 {
                continue;
            }
            let mapped_mat = id_map
                .get(&range.material_id)
                .copied()
                .unwrap_or(fallback_mat_id);
            self.ranges.push(SubmeshRange {
                first_index: base_index + range.first_index,
                index_count: range.index_count,
                material_id: mapped_mat,
                semantic_id: range.semantic_id,
            });
        }

        for blob in &mesh.texture_blobs {
            let digest: [u8; 32] = Sha256::digest(blob).into();
            if self.seen_texture_digests.insert(digest) {
                self.texture_blobs.push(blob.clone());
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn append_box_submesh(
        &mut self,
        min: [f32; 3],
        max: [f32; 3],
        base_color: [f32; 4],
        emissive: [f32; 3],
        metallic: f32,
        roughness: f32,
        semantic_id: u64,
    ) {
        let first_index = self.indices.len() as u32;
        let mat_id = self.next_material_id;
        self.next_material_id = self.next_material_id.saturating_add(1);
        let mut mat = MaterialRecord::legacy_default();
        mat.id = mat_id;
        mat.base_color = base_color;
        mat.emissive = emissive;
        mat.metallic = metallic;
        mat.roughness = roughness;
        mat.multiply_vertex_color = false;
        self.materials.push(mat);

        let (x0, y0, z0) = (min[0], min[1], min[2]);
        let (x1, y1, z1) = (max[0], max[1], max[2]);
        let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
            (
                [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
                [0.0, 0.0, 1.0],
            ),
            (
                [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
                [0.0, 0.0, -1.0],
            ),
            (
                [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]],
                [0.0, 1.0, 0.0],
            ),
            (
                [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
                [0.0, -1.0, 0.0],
            ),
            (
                [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
                [1.0, 0.0, 0.0],
            ),
            (
                [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
                [-1.0, 0.0, 0.0],
            ),
        ];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for (quad, n) in faces {
            let base = self.positions.len() as u32;
            let tan = default_tangent_for_normal(n);
            for (p, uv) in quad.into_iter().zip(uvs) {
                self.positions.push(p);
                self.normals.push(n);
                self.tangents.push(tan);
                self.colors.push([1.0, 1.0, 1.0, 1.0]);
                self.uv0.push(uv);
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        let index_count = (self.indices.len() as u32) - first_index;
        self.ranges.push(SubmeshRange {
            first_index,
            index_count,
            material_id: mat_id,
            semantic_id,
        });
    }
}

fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut accum = vec![[0.0f32; 3]; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (Some(&a), Some(&b), Some(&c)) =
            (positions.get(i0), positions.get(i1), positions.get(i2))
        else {
            continue;
        };
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        for idx in [i0, i1, i2] {
            accum[idx][0] += n[0];
            accum[idx][1] += n[1];
            accum[idx][2] += n[2];
        }
    }
    accum.into_iter().map(sanitize_unit_normal).collect()
}

fn sanitize_unit_normal(n: [f32; 3]) -> [f32; 3] {
    let len2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
    if !len2.is_finite() || len2 <= 1e-10 {
        [0.0, 1.0, 0.0]
    } else {
        let inv = len2.sqrt().recip();
        [n[0] * inv, n[1] * inv, n[2] * inv]
    }
}

fn default_tangent_for_normal(n: [f32; 3]) -> [f32; 4] {
    let up = if n[1].abs() < 0.95 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tx = up[1] * n[2] - up[2] * n[1];
    let ty = up[2] * n[0] - up[0] * n[2];
    let tz = up[0] * n[1] - up[1] * n[0];
    let len = (tx * tx + ty * ty + tz * tz).sqrt();
    if len > 1e-5 && len.is_finite() {
        [tx / len, ty / len, tz / len, 1.0]
    } else {
        [1.0, 0.0, 0.0, 1.0]
    }
}

fn sanitize_tangent(t: [f32; 4], n: [f32; 3]) -> [f32; 4] {
    let len2 = t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
    if !len2.is_finite() || len2 <= 1e-8 || !t[3].is_finite() {
        return default_tangent_for_normal(n);
    }
    let inv = len2.sqrt().recip();
    let sign = if t[3] < 0.0 { -1.0 } else { 1.0 };
    [t[0] * inv, t[1] * inv, t[2] * inv, sign]
}

fn parse_hex_rgb_f32(hex: &str) -> (f32, f32, f32) {
    let s = hex.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(56) as f32 / 255.0;
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(189) as f32 / 255.0;
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(248) as f32 / 255.0;
        return (r, g, b);
    }
    (0.22, 0.74, 0.97)
}
