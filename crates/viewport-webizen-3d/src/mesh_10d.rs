// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Zero-dependency canonical `.10d` v1/v2 (`10d\0`) QuantizedMesh decoder,
//! Living World 3D terrain mesh builder, and 3D XYZ transform gizmo builder
//! for Etalon GPU triangle rendering.

use std::fs;
use std::path::Path;

use bytemuck::{Pod, Zeroable};

pub const CANONICAL_MAGIC_10D: &[u8; 4] = b"10d\0";
pub const HEADER_BYTE_SIZE: usize = 64;
pub const SECTION_DESCRIPTOR_SIZE: usize = 24;
pub const SECTION_TYPE_QUANTIZED_MESH: u8 = 1;
pub const SECTION_TYPE_FIELD_SIDECAR: u8 = 8;
pub const MESH_MINI_HEADER_SIZE: usize = 40;
pub const FLAG_U16_INDICES: u16 = 0x0001;

/// GPU vertex for the Etalon 3D mesh pipeline.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}

/// Decoded triangle mesh ready to upload to Etalon vertex/index buffers.
#[derive(Clone, Debug)]
pub struct DecodedMesh10d {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub version: u16,
    pub section_count: usize,
    pub has_holo: bool,
}

fn read_u16_le(bytes: &[u8], off: usize) -> Option<u16> {
    let s = bytes.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let s = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_f32_le(bytes: &[u8], off: usize) -> Option<f32> {
    let s = bytes.get(off..off + 4)?;
    Some(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Decodes a canonical `.10d` v1/v2 container's `QuantizedMesh` section (`section_type = 1`)
/// and normalizes its geometry so its base rests at `y = 0` with max extent `~1.0`.
pub fn decode_10d_mesh_from_bytes(
    bytes: &[u8],
    tint: [f32; 3],
    max_triangles: usize,
) -> Result<DecodedMesh10d, String> {
    // Support scanning for embedded `10d\0` inside `.hmc` containers if needed
    let slice = if bytes.len() >= 4 && &bytes[0..4] == CANONICAL_MAGIC_10D {
        bytes
    } else if let Some(pos) = bytes.windows(4).position(|w| w == CANONICAL_MAGIC_10D) {
        &bytes[pos..]
    } else {
        return Err("missing canonical 10d\\0 magic header".to_string());
    };

    if slice.len() < HEADER_BYTE_SIZE {
        return Err(format!("10d file too short ({} bytes)", slice.len()));
    }

    let version = read_u16_le(slice, 4).ok_or("truncated version")?;
    let table_offset = read_u32_le(slice, 56).ok_or("truncated table offset")? as usize;
    let section_count = read_u32_le(slice, 60).ok_or("truncated section count")? as usize;

    if table_offset < HEADER_BYTE_SIZE || section_count == 0 || section_count > 128 {
        return Err(format!(
            "invalid 10d section table (offset={table_offset}, count={section_count})"
        ));
    }

    let table_end = table_offset
        .checked_add(section_count * SECTION_DESCRIPTOR_SIZE)
        .ok_or("section table overflow")?;
    if table_end > slice.len() {
        return Err("10d section table out of bounds".to_string());
    }

    let mut mesh_payload: Option<&[u8]> = None;
    let mut has_holo = false;

    for i in 0..section_count {
        let row = table_offset + i * SECTION_DESCRIPTOR_SIZE;
        let stype = slice[row];
        let byte_offset = read_u32_le(slice, row + 4).ok_or("bad section offset")? as usize;
        let byte_length = read_u32_le(slice, row + 8).ok_or("bad section length")? as usize;
        if stype == SECTION_TYPE_FIELD_SIDECAR {
            has_holo = true;
        }
        if stype == SECTION_TYPE_QUANTIZED_MESH {
            let end = byte_offset
                .checked_add(byte_length)
                .ok_or("mesh section overflow")?;
            if end <= slice.len() {
                mesh_payload = Some(&slice[byte_offset..end]);
            }
        }
    }

    let payload = mesh_payload.ok_or("10d container has no QuantizedMesh section")?;
    if payload.len() < MESH_MINI_HEADER_SIZE {
        return Err("QuantizedMesh payload shorter than 40-byte mini-header".to_string());
    }

    let flags = read_u16_le(payload, 0).ok_or("bad mesh flags")?;
    let vertex_count = read_u32_le(payload, 4).ok_or("bad vertex count")? as usize;
    let triangle_count = read_u32_le(payload, 8).ok_or("bad triangle count")? as usize;
    let min = [
        read_f32_le(payload, 12).ok_or("bad min.x")?,
        read_f32_le(payload, 16).ok_or("bad min.y")?,
        read_f32_le(payload, 20).ok_or("bad min.z")?,
    ];
    let max = [
        read_f32_le(payload, 24).ok_or("bad max.x")?,
        read_f32_le(payload, 28).ok_or("bad max.y")?,
        read_f32_le(payload, 32).ok_or("bad max.z")?,
    ];

    if vertex_count == 0 || triangle_count == 0 || vertex_count > 500_000 {
        return Err(format!(
            "unsupported 10d mesh counts (verts={vertex_count}, tris={triangle_count})"
        ));
    }

    let u16_indices = (flags & FLAG_U16_INDICES) != 0;
    let verts_start = MESH_MINI_HEADER_SIZE;
    let verts_bytes = vertex_count * 6;
    let idx_start = verts_start + verts_bytes;
    let idx_stride = if u16_indices { 6 } else { 12 };
    let needed = idx_start + triangle_count * idx_stride;
    if payload.len() < needed {
        return Err(format!(
            "truncated QuantizedMesh payload (got {}, need {})",
            payload.len(),
            needed
        ));
    }

    let extent = [
        (max[0] - min[0]).max(1e-5),
        (max[1] - min[1]).max(1e-5),
        (max[2] - min[2]).max(1e-5),
    ];
    let max_dim = extent[0].max(extent[1]).max(extent[2]).max(1e-4);
    let center_x = (min[0] + max[0]) * 0.5;
    let center_z = (min[2] + max[2]) * 0.5;

    let mut positions = Vec::with_capacity(vertex_count);
    for v in 0..vertex_count {
        let off = verts_start + v * 6;
        let qx = read_u16_le(payload, off).unwrap_or(0) as f32 / 65535.0;
        let qy = read_u16_le(payload, off + 2).unwrap_or(0) as f32 / 65535.0;
        let qz = read_u16_le(payload, off + 4).unwrap_or(0) as f32 / 65535.0;
        let wx = min[0] + qx * extent[0];
        let wy = min[1] + qy * extent[1];
        let wz = min[2] + qz * extent[2];
        // Normalize so base rests at y = 0 and max dimension is 1.0
        positions.push([
            (wx - center_x) / max_dim,
            (wy - min[1]) / max_dim,
            (wz - center_z) / max_dim,
        ]);
    }

    let tri_step = (triangle_count / max_triangles.max(1)).max(1);
    let mut indices = Vec::with_capacity((triangle_count / tri_step + 1) * 3);
    let mut normals = vec![[0.0f32; 3]; vertex_count];

    for t in (0..triangle_count).step_by(tri_step) {
        let off = idx_start + t * idx_stride;
        let (i0, i1, i2) = if u16_indices {
            (
                read_u16_le(payload, off).unwrap_or(0) as u32,
                read_u16_le(payload, off + 2).unwrap_or(0) as u32,
                read_u16_le(payload, off + 4).unwrap_or(0) as u32,
            )
        } else {
            (
                read_u32_le(payload, off).unwrap_or(0),
                read_u32_le(payload, off + 4).unwrap_or(0),
                read_u32_le(payload, off + 8).unwrap_or(0),
            )
        };
        if (i0 as usize) < vertex_count
            && (i1 as usize) < vertex_count
            && (i2 as usize) < vertex_count
        {
            let p0 = positions[i0 as usize];
            let p1 = positions[i1 as usize];
            let p2 = positions[i2 as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let fnrm = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            for &idx in &[i0 as usize, i1 as usize, i2 as usize] {
                normals[idx][0] += fnrm[0];
                normals[idx][1] += fnrm[1];
                normals[idx][2] += fnrm[2];
            }
            indices.push(i0);
            indices.push(i1);
            indices.push(i2);
        }
    }

    let mut vertices = Vec::with_capacity(vertex_count);
    for (p, n) in positions.iter().zip(normals.iter()) {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let nn = if len > 1e-6 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0, 1.0, 0.0]
        };
        // Subtle vertical gradient (richer warm trunk at base, brighter canopy/crown on top)
        let h_t = p[1].clamp(0.0, 1.0);
        let col = [
            (tint[0] * (0.68 + 0.42 * h_t)).min(1.0),
            (tint[1] * (0.65 + 0.45 * h_t)).min(1.0),
            (tint[2] * (0.65 + 0.40 * h_t)).min(1.0),
            1.0,
        ];
        vertices.push(MeshVertex {
            position: *p,
            normal: nn,
            color: col,
        });
    }

    Ok(DecodedMesh10d {
        vertices,
        indices,
        bounds_min: min,
        bounds_max: max,
        version,
        section_count,
        has_holo,
    })
}

/// Decodes a canonical `.10d` v1/v2 `QuantizedMesh` in **true world/model coordinates**
/// (without unit-normalizing) so GIS terrain (`cotter-terrain`, `cotter-river`, `cotter-road`)
/// and placed `.10d` assets (`placements[]` with translation/rotation/scale) align 1:1.
pub fn decode_10d_mesh_world_space(
    bytes: &[u8],
    tint: [f32; 3],
    max_triangles: usize,
) -> Result<DecodedMesh10d, String> {
    let slice = if bytes.len() >= 4 && &bytes[0..4] == CANONICAL_MAGIC_10D {
        bytes
    } else if let Some(pos) = bytes.windows(4).position(|w| w == CANONICAL_MAGIC_10D) {
        &bytes[pos..]
    } else {
        return Err("missing canonical 10d\\0 magic header".to_string());
    };

    if slice.len() < HEADER_BYTE_SIZE {
        return Err(format!("10d file too short ({} bytes)", slice.len()));
    }
    let version = read_u16_le(slice, 4).ok_or("truncated version")?;
    let table_offset = read_u32_le(slice, 56).ok_or("truncated table offset")? as usize;
    let section_count = read_u32_le(slice, 60).ok_or("truncated section count")? as usize;
    if table_offset < HEADER_BYTE_SIZE || section_count == 0 || section_count > 128 {
        return Err("invalid 10d section table".to_string());
    }
    let table_end = table_offset
        .checked_add(section_count * SECTION_DESCRIPTOR_SIZE)
        .ok_or("section table overflow")?;
    if table_end > slice.len() {
        return Err("10d section table out of bounds".to_string());
    }

    let mut mesh_payload: Option<&[u8]> = None;
    let mut has_holo = false;
    for i in 0..section_count {
        let row = table_offset + i * SECTION_DESCRIPTOR_SIZE;
        let stype = slice[row];
        let byte_offset = read_u32_le(slice, row + 4).ok_or("bad section offset")? as usize;
        let byte_length = read_u32_le(slice, row + 8).ok_or("bad section length")? as usize;
        if stype == SECTION_TYPE_FIELD_SIDECAR {
            has_holo = true;
        }
        if stype == SECTION_TYPE_QUANTIZED_MESH {
            if let Some(end) = byte_offset.checked_add(byte_length)
                && end <= slice.len()
            {
                mesh_payload = Some(&slice[byte_offset..end]);
            }
        }
    }

    let payload = mesh_payload.ok_or("10d container has no QuantizedMesh section")?;
    if payload.len() < MESH_MINI_HEADER_SIZE {
        return Err("QuantizedMesh payload too short".to_string());
    }

    let flags = read_u16_le(payload, 0).ok_or("bad mesh flags")?;
    let vertex_count = read_u32_le(payload, 4).ok_or("bad vertex count")? as usize;
    let triangle_count = read_u32_le(payload, 8).ok_or("bad triangle count")? as usize;
    let min = [
        read_f32_le(payload, 12).ok_or("bad min.x")?,
        read_f32_le(payload, 16).ok_or("bad min.y")?,
        read_f32_le(payload, 20).ok_or("bad min.z")?,
    ];
    let max = [
        read_f32_le(payload, 24).ok_or("bad max.x")?,
        read_f32_le(payload, 28).ok_or("bad max.y")?,
        read_f32_le(payload, 32).ok_or("bad max.z")?,
    ];
    if vertex_count == 0 || triangle_count == 0 || vertex_count > 1_000_000 {
        return Err("unsupported 10d mesh counts".to_string());
    }

    let u16_indices = (flags & FLAG_U16_INDICES) != 0;
    let verts_start = MESH_MINI_HEADER_SIZE;
    let idx_start = verts_start + vertex_count * 6;
    let idx_stride = if u16_indices { 6 } else { 12 };
    if payload.len() < idx_start + triangle_count * idx_stride {
        return Err("truncated QuantizedMesh payload".to_string());
    }

    let extent = [
        (max[0] - min[0]).max(1e-5),
        (max[1] - min[1]).max(1e-5),
        (max[2] - min[2]).max(1e-5),
    ];

    let mut positions = Vec::with_capacity(vertex_count);
    for v in 0..vertex_count {
        let off = verts_start + v * 6;
        let qx = read_u16_le(payload, off).unwrap_or(0) as f32 / 65535.0;
        let qy = read_u16_le(payload, off + 2).unwrap_or(0) as f32 / 65535.0;
        let qz = read_u16_le(payload, off + 4).unwrap_or(0) as f32 / 65535.0;
        positions.push([
            min[0] + qx * extent[0],
            min[1] + qy * extent[1],
            min[2] + qz * extent[2],
        ]);
    }

    let tri_step = (triangle_count / max_triangles.max(1)).max(1);
    let mut indices = Vec::with_capacity((triangle_count / tri_step + 1) * 3);
    let mut normals = vec![[0.0f32; 3]; vertex_count];

    for t in (0..triangle_count).step_by(tri_step) {
        let off = idx_start + t * idx_stride;
        let (i0, i1, i2) = if u16_indices {
            (
                read_u16_le(payload, off).unwrap_or(0) as u32,
                read_u16_le(payload, off + 2).unwrap_or(0) as u32,
                read_u16_le(payload, off + 4).unwrap_or(0) as u32,
            )
        } else {
            (
                read_u32_le(payload, off).unwrap_or(0),
                read_u32_le(payload, off + 4).unwrap_or(0),
                read_u32_le(payload, off + 8).unwrap_or(0),
            )
        };
        if (i0 as usize) < vertex_count
            && (i1 as usize) < vertex_count
            && (i2 as usize) < vertex_count
        {
            let p0 = positions[i0 as usize];
            let p1 = positions[i1 as usize];
            let p2 = positions[i2 as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let fnrm = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            for &idx in &[i0 as usize, i1 as usize, i2 as usize] {
                normals[idx][0] += fnrm[0];
                normals[idx][1] += fnrm[1];
                normals[idx][2] += fnrm[2];
            }
            indices.push(i0);
            indices.push(i1);
            indices.push(i2);
        }
    }

    let mut vertices = Vec::with_capacity(vertex_count);
    for (p, n) in positions.iter().zip(normals.iter()) {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let nn = if len > 1e-6 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0, 1.0, 0.0]
        };
        let h_t = ((p[1] - min[1]) / extent[1]).clamp(0.0, 1.0);
        let col = [
            (tint[0] * (0.72 + 0.34 * h_t)).min(1.0),
            (tint[1] * (0.70 + 0.36 * h_t)).min(1.0),
            (tint[2] * (0.70 + 0.34 * h_t)).min(1.0),
            1.0,
        ];
        vertices.push(MeshVertex {
            position: *p,
            normal: nn,
            color: col,
        });
    }

    Ok(DecodedMesh10d {
        vertices,
        indices,
        bounds_min: min,
        bounds_max: max,
        version,
        section_count,
        has_holo,
    })
}

/// Appends a world-space mesh transformed by a placement (translation, quaternion rotation, scale)
/// relative to a world focus origin and view scale factor.
pub fn append_world_placed_mesh(
    out_verts: &mut Vec<MeshVertex>,
    out_indices: &mut Vec<u32>,
    mesh: &DecodedMesh10d,
    translation: [f32; 3],
    quat_xyzw: [f32; 4],
    scale: [f32; 3],
    world_origin: [f32; 3],
    world_scale: f32,
) {
    let base = out_verts.len() as u32;
    let [qx, qy, qz, qw] = quat_xyzw;
    for v in &mesh.vertices {
        let sp = [
            v.position[0] * scale[0],
            v.position[1] * scale[1],
            v.position[2] * scale[2],
        ];
        let rp = rotate_by_quat(sp, [qx, qy, qz, qw]);
        let rn = rotate_by_quat(v.normal, [qx, qy, qz, qw]);
        out_verts.push(MeshVertex {
            position: [
                (rp[0] + translation[0] - world_origin[0]) * world_scale,
                (rp[1] + translation[1] - world_origin[1]) * world_scale,
                (rp[2] + translation[2] - world_origin[2]) * world_scale,
            ],
            normal: rn,
            color: v.color,
        });
    }
    for &idx in &mesh.indices {
        out_indices.push(base + idx);
    }
}

fn rotate_by_quat(v: [f32; 3], q: [f32; 4]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let tx = 2.0 * (qy * v[2] - qz * v[1]);
    let ty = 2.0 * (qz * v[0] - qx * v[2]);
    let tz = 2.0 * (qx * v[1] - qy * v[0]);
    [
        v[0] + qw * tx + (qy * tz - qz * ty),
        v[1] + qw * ty + (qz * tx - qx * tz),
        v[2] + qw * tz + (qx * ty - qy * tx),
    ]
}

pub fn decode_10d_mesh_from_path(
    path: &Path,
    tint: [f32; 3],
    max_triangles: usize,
) -> Result<DecodedMesh10d, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    decode_10d_mesh_from_bytes(&bytes, tint, max_triangles)
}

/// Evaluates the Murrumbidgee / Cotter Bend Living World terrain height at `(x, z)`.
pub fn terrain_height_at(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let river = (-((z - (x * 0.35).sin() * 1.4).powi(2)) * 0.55).exp() * -0.28;
    let hills = (x * 0.42).sin() * (z * 0.38).cos() * 0.34
        + (x * 0.9 + z * 0.7).cos() * 0.11;
    let bowl = (r * 0.08).min(0.45);
    -1.15 + river + hills * (r / 2.2).clamp(0.25, 1.0) + bowl * 0.45
}

/// Builds a real 3D Living World terrain mesh with elevation-based biome coloring
/// (river water, riparian emerald flats, eucalyptus hills).
pub fn build_living_world_terrain_mesh(grid_n: usize, half_extent: f32) -> DecodedMesh10d {
    let n = grid_n.max(8);
    let mut vertices = Vec::with_capacity((n + 1) * (n + 1));
    let mut indices = Vec::with_capacity(n * n * 6);

    for iz in 0..=n {
        for ix in 0..=n {
            let fx = (ix as f32 / n as f32) * 2.0 - 1.0;
            let fz = (iz as f32 / n as f32) * 2.0 - 1.0;
            let x = fx * half_extent;
            let z = fz * half_extent;
            let y = terrain_height_at(x, z);

            let eps = 0.08;
            let hx = terrain_height_at(x + eps, z) - terrain_height_at(x - eps, z);
            let hz = terrain_height_at(x, z + eps) - terrain_height_at(x, z - eps);
            let nx = -hx / (2.0 * eps);
            let nz = -hz / (2.0 * eps);
            let ny = 1.0;
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);

            // Elevation biome palette: river blue -> riparian sage -> eucalyptus hills
            let elev = ((y + 1.45) / 0.85).clamp(0.0, 1.0);
            let col = if elev < 0.24 {
                [0.08, 0.34, 0.54, 0.92]
            } else if elev < 0.62 {
                let t = (elev - 0.24) / 0.38;
                [
                    0.11 + t * 0.14,
                    0.34 + t * 0.16,
                    0.22 + t * 0.06,
                    0.95,
                ]
            } else {
                let t = (elev - 0.62) / 0.38;
                [
                    0.25 + t * 0.18,
                    0.46 + t * 0.10,
                    0.28 + t * 0.10,
                    0.95,
                ]
            };

            vertices.push(MeshVertex {
                position: [x, y, z],
                normal: [nx / len, ny / len, nz / len],
                color: col,
            });
        }
    }

    let row = (n + 1) as u32;
    for iz in 0..n as u32 {
        for ix in 0..n as u32 {
            let a = iz * row + ix;
            let b = a + 1;
            let c = a + row;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    DecodedMesh10d {
        vertices,
        indices,
        bounds_min: [-half_extent, -1.5, -half_extent],
        bounds_max: [half_extent, 0.0, half_extent],
        version: 2,
        section_count: 1,
        has_holo: true,
    }
}

/// Appends a translated + scaled `DecodedMesh10d` into a combined GPU vertex/index batch.
pub fn append_transformed_mesh(
    out_verts: &mut Vec<MeshVertex>,
    out_indices: &mut Vec<u32>,
    mesh: &DecodedMesh10d,
    offset: [f32; 3],
    scale: f32,
) {
    let base = out_verts.len() as u32;
    for v in &mesh.vertices {
        out_verts.push(MeshVertex {
            position: [
                v.position[0] * scale + offset[0],
                v.position[1] * scale + offset[1],
                v.position[2] * scale + offset[2],
            ],
            normal: v.normal,
            color: v.color,
        });
    }
    for &idx in &mesh.indices {
        out_indices.push(base + idx);
    }
}

/// Appends a crisp 3D XYZ transform gizmo (Red X, Green Y, Blue Z rods) at `center`.
pub fn append_xyz_gizmo(
    out_verts: &mut Vec<MeshVertex>,
    out_indices: &mut Vec<u32>,
    center: [f32; 3],
    axis_len: f32,
) {
    let r = (axis_len * 0.045).max(0.015);
    // Red X axis
    append_box(
        out_verts,
        out_indices,
        [center[0], center[1] - r, center[2] - r],
        [center[0] + axis_len, center[1] + r, center[2] + r],
        [0.96, 0.26, 0.28, 1.0],
    );
    // Green Y axis
    append_box(
        out_verts,
        out_indices,
        [center[0] - r, center[1], center[2] - r],
        [center[0] + r, center[1] + axis_len, center[2] + r],
        [0.18, 0.85, 0.45, 1.0],
    );
    // Blue Z axis
    append_box(
        out_verts,
        out_indices,
        [center[0] - r, center[1] - r, center[2]],
        [center[0] + r, center[1] + r, center[2] + axis_len],
        [0.22, 0.62, 0.98, 1.0],
    );
}

fn append_box(
    out_verts: &mut Vec<MeshVertex>,
    out_indices: &mut Vec<u32>,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 4],
) {
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        (
            [
                [min[0], min[1], max[2]],
                [max[0], min[1], max[2]],
                [max[0], max[1], max[2]],
                [min[0], max[1], max[2]],
            ],
            [0.0, 0.0, 1.0],
        ),
        (
            [
                [max[0], min[1], min[2]],
                [min[0], min[1], min[2]],
                [min[0], max[1], min[2]],
                [max[0], max[1], min[2]],
            ],
            [0.0, 0.0, -1.0],
        ),
        (
            [
                [min[0], max[1], max[2]],
                [max[0], max[1], max[2]],
                [max[0], max[1], min[2]],
                [min[0], max[1], min[2]],
            ],
            [0.0, 1.0, 0.0],
        ),
        (
            [
                [min[0], min[1], min[2]],
                [max[0], min[1], min[2]],
                [max[0], min[1], max[2]],
                [min[0], min[1], max[2]],
            ],
            [0.0, -1.0, 0.0],
        ),
        (
            [
                [max[0], min[1], max[2]],
                [max[0], min[1], min[2]],
                [max[0], max[1], min[2]],
                [max[0], max[1], max[2]],
            ],
            [1.0, 0.0, 0.0],
        ),
        (
            [
                [min[0], min[1], min[2]],
                [min[0], min[1], max[2]],
                [min[0], max[1], max[2]],
                [min[0], max[1], min[2]],
            ],
            [-1.0, 0.0, 0.0],
        ),
    ];

    for (quad, n) in faces {
        let base = out_verts.len() as u32;
        for p in quad {
            out_verts.push(MeshVertex {
                position: p,
                normal: n,
                color,
            });
        }
        out_indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_real_local_10d_asset_when_present() {
        let sample = Path::new(r"C:\github\eco-intent\acacia-dealbata\dist\lods\lod2.10d");
        if sample.exists() {
            let mesh = decode_10d_mesh_from_path(sample, [0.22, 0.72, 0.36], 12_000)
                .expect("real local acacia-dealbata lod2.10d should decode");
            assert!(mesh.vertices.len() > 100);
            assert!(mesh.indices.len() >= 300);
        }
    }

    #[test]
    fn terrain_mesh_generates_valid_triangles() {
        let terrain = build_living_world_terrain_mesh(16, 6.0);
        assert_eq!(terrain.vertices.len(), 17 * 17);
        assert_eq!(terrain.indices.len(), 16 * 16 * 6);
    }
}
