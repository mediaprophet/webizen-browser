// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Canonical lossless `.10d` & `.hmc` decoder backed by `qualia-core-db`
//! (`decode_load_10d_with_emf` + `BundleReader`), preserving full `MAT3`/`MAT4`/`MAT5`
//! material tables, `UV01` coordinates, authored tangent frames, and `.hmc`/companion
//! `textures/sha256/*` blobs with ZERO strided triangle skipping (`step_by`).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use qualia_core_db::bundle::BundleReader;
use qualia_core_db::container_10d::{MaterialRecord, SubmeshRange};
use qualia_core_db::render::portal_load_10d::{Load10dGpuBuffers, decode_load_10d_with_emf};
use qualia_core_db::render::portal_load_textures::detect_texture_mime;
use sha2::{Digest, Sha256};

pub const CANONICAL_MAGIC_10D: &[u8; 4] = b"10d\0";

/// Lossless decoded `.10d` / `.hmc` mesh carrying canonical `MAT4`/`UV01` data and textures.
#[derive(Clone, Debug)]
pub struct DecodedMesh10d {
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub tangents: Option<Vec<[f32; 4]>>,
    pub colors: Vec<[f32; 4]>,
    pub uv0: Option<Vec<[f32; 2]>>,
    pub indices: Vec<u32>,
    pub materials: Vec<MaterialRecord>,
    pub ranges: Vec<SubmeshRange>,
    /// Raw texture blobs (PNG/KTX2/etc.) extracted from `.hmc` bundles or companion paths.
    pub texture_blobs: Vec<Vec<u8>>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub version: u16,
    pub section_count: usize,
    pub has_holo: bool,
    pub has_materials: bool,
    pub has_uvs: bool,
    pub field_representation: &'static str,
    /// Always `0` — destructive strided triangle skipping has been eliminated.
    pub strided_decimations: u64,
}

impl DecodedMesh10d {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }
}

/// Decodes a canonical `.10d` or `.hmc` byte buffer losslessly and normalizes the mesh so its
/// base rests at `y = 0` with unit maximum extent (for standalone Place Studio placement).
///
/// Preserves 100% of triangles, `MAT3`/`MAT4`/`MAT5` materials, `SubmeshRange`s, `UV01`,
/// authored normals/tangents, and all embedded `.hmc` texture blobs.
pub fn decode_10d_mesh_from_bytes(bytes: &[u8], tint: [f32; 3]) -> Result<DecodedMesh10d, String> {
    let mut mesh = decode_container_bytes(bytes, tint)?;
    normalize_to_unit_base_y0(&mut mesh);
    Ok(mesh)
}

/// Decodes a canonical `.10d` or `.hmc` byte buffer losslessly in its authored world-space
/// coordinate frame (without destructive rescaling or strided triangle skipping).
///
/// Preserves 100% of triangles, `MAT3`/`MAT4`/`MAT5` materials, `SubmeshRange`s, `UV01`,
/// authored normals/tangents, and all embedded `.hmc` texture blobs.
pub fn decode_10d_mesh_world_space(bytes: &[u8], tint: [f32; 3]) -> Result<DecodedMesh10d, String> {
    decode_container_bytes(bytes, tint)
}

/// Reads and losslessly decodes a `.10d` or `.hmc` file from disk, also auto-discovering
/// companion texture files (`textures/sha256/*` or `textures/*`) referenced by `MAT4` digests.
pub fn decode_10d_mesh_from_path(path: &Path, tint: [f32; 3]) -> Result<DecodedMesh10d, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let mut mesh = decode_10d_mesh_from_bytes(&bytes, tint)?;
    if let Some(dir) = path.parent() {
        discover_companion_textures(dir, &mesh.materials, &mut mesh.texture_blobs);
    }
    Ok(mesh)
}

/// Reads and losslessly decodes a `.10d` or `.hmc` file from disk in authored world space,
/// auto-discovering any companion texture files referenced by `MAT4` digests.
pub fn decode_10d_mesh_world_space_from_path(
    path: &Path,
    tint: [f32; 3],
) -> Result<DecodedMesh10d, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let mut mesh = decode_10d_mesh_world_space(&bytes, tint)?;
    if let Some(dir) = path.parent() {
        discover_companion_textures(dir, &mesh.materials, &mut mesh.texture_blobs);
    }
    Ok(mesh)
}

fn decode_container_bytes(bytes: &[u8], tint: [f32; 3]) -> Result<DecodedMesh10d, String> {
    let mut texture_blobs = Vec::new();
    let payload_10d: &[u8] = if let Ok(bundle) = BundleReader::parse(bytes) {
        let mut chosen_10d: Option<&[u8]> = None;
        for entry in bundle.entries() {
            let Some(data) = bundle.get(&entry.key) else {
                continue;
            };
            let key_low = entry.key.to_ascii_lowercase();
            let is_10d = key_low.ends_with(".10d")
                || (data.len() >= 4 && &data[0..4] == CANONICAL_MAGIC_10D);
            if is_10d {
                let prefer = chosen_10d.is_none()
                    || key_low.contains("pbr")
                    || key_low == "model.10d"
                    || key_low == "asset.10d"
                    || key_low == "scene.10d";
                if prefer {
                    chosen_10d = Some(data);
                }
                continue;
            }
            if key_low.starts_with("textures/")
                || key_low.ends_with(".png")
                || key_low.ends_with(".ktx2")
                || key_low.ends_with(".jpg")
                || key_low.ends_with(".jpeg")
                || key_low.ends_with(".webp")
                || detect_texture_mime(data).is_some()
            {
                texture_blobs.push(data.to_vec());
            }
        }
        chosen_10d.ok_or_else(|| "HMC bundle contains no .10d geometry entry".to_string())?
    } else if bytes.len() >= 4 && &bytes[0..4] == CANONICAL_MAGIC_10D {
        bytes
    } else if let Some(pos) = bytes.windows(4).position(|w| w == CANONICAL_MAGIC_10D) {
        &bytes[pos..]
    } else {
        return Err("missing canonical 10d\\0 or HMC magic header".to_string());
    };

    let (version, section_count) = parse_10d_header_meta(payload_10d);
    let buffers = decode_load_10d_with_emf(payload_10d, false, None)?;
    Ok(from_load_10d_buffers(
        buffers,
        tint,
        version,
        section_count,
        texture_blobs,
    ))
}

fn parse_10d_header_meta(bytes: &[u8]) -> (u16, usize) {
    if bytes.len() < 64 {
        return (2, 1);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let section_count = u32::from_le_bytes([bytes[60], bytes[61], bytes[62], bytes[63]]) as usize;
    (version, section_count)
}

fn from_load_10d_buffers(
    buffers: Load10dGpuBuffers,
    tint: [f32; 3],
    version: u16,
    section_count: usize,
    texture_blobs: Vec<Vec<u8>>,
) -> DecodedMesh10d {
    let has_materials = !buffers.materials.is_empty();
    let has_uvs = buffers.uv0.is_some();
    let has_holo = buffers.holo_segment_count > 0 || buffers.field_representation.contains("Holo");
    let (bounds_min, bounds_max) = compute_bounds(&buffers.positions);

    let (materials, ranges) = if !buffers.materials.is_empty() && !buffers.ranges.is_empty() {
        (buffers.materials, buffers.ranges)
    } else {
        let mut mat = MaterialRecord::legacy_default();
        mat.id = 1;
        if buffers.colors.is_empty() {
            mat.base_color = [tint[0], tint[1], tint[2], 1.0];
            mat.multiply_vertex_color = false;
        } else {
            mat.base_color = [1.0, 1.0, 1.0, 1.0];
            mat.multiply_vertex_color = true;
        }
        mat.metallic = 0.05;
        mat.roughness = 0.65;
        let index_count = u32::try_from(buffers.indices.len()).unwrap_or(u32::MAX);
        (
            vec![mat],
            vec![SubmeshRange {
                first_index: 0,
                index_count,
                material_id: 1,
                semantic_id: 0,
            }],
        )
    };

    DecodedMesh10d {
        positions: buffers.positions,
        normals: buffers.normals,
        tangents: buffers.tangents,
        colors: buffers.colors,
        uv0: buffers.uv0,
        indices: buffers.indices,
        materials,
        ranges,
        texture_blobs,
        bounds_min,
        bounds_max,
        version,
        section_count,
        has_holo,
        has_materials,
        has_uvs,
        field_representation: buffers.field_representation,
        strided_decimations: 0,
    }
}

fn normalize_to_unit_base_y0(mesh: &mut DecodedMesh10d) {
    if mesh.positions.is_empty() {
        return;
    }
    let (min, max) = compute_bounds(&mesh.positions);
    let cx = (min[0] + max[0]) * 0.5;
    let cz = (min[2] + max[2]) * 0.5;
    let min_y = min[1];
    let extent = (max[0] - min[0])
        .max(max[1] - min[1])
        .max(max[2] - min[2])
        .max(1e-4);
    let inv = 1.0 / extent;
    for p in &mut mesh.positions {
        p[0] = (p[0] - cx) * inv;
        p[1] = (p[1] - min_y) * inv;
        p[2] = (p[2] - cz) * inv;
    }
    let (nmin, nmax) = compute_bounds(&mesh.positions);
    mesh.bounds_min = nmin;
    mesh.bounds_max = nmax;
}

fn compute_bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    if positions.is_empty() {
        return ([0.0; 3], [0.0; 3]);
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in positions {
        for axis in 0..3 {
            if p[axis].is_finite() {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
    }
    if !min[0].is_finite() {
        ([0.0; 3], [0.0; 3])
    } else {
        (min, max)
    }
}

/// Collects all non-zero SHA-256 texture digests referenced by `materials`.
pub fn collect_required_texture_digests(materials: &[MaterialRecord]) -> HashSet<[u8; 32]> {
    let mut digests = HashSet::new();
    for m in materials {
        for slot in [
            m.base_color_texture,
            m.normal_texture,
            m.metallic_roughness_texture,
            m.occlusion_texture,
            m.emissive_texture,
            m.stylized_ramp_texture,
        ] {
            if slot != [0u8; 32] {
                digests.insert(slot);
            }
        }
    }
    digests
}

/// Scans `dir/textures`, `dir/textures/sha256`, and `dir/../textures` for companion image files
/// whose raw SHA-256 digest matches any texture slot referenced by `materials`.
pub fn discover_companion_textures(
    dir: &Path,
    materials: &[MaterialRecord],
    out_blobs: &mut Vec<Vec<u8>>,
) {
    let needed = collect_required_texture_digests(materials);
    if needed.is_empty() {
        return;
    }
    let mut present: HashSet<[u8; 32]> =
        out_blobs.iter().map(|b| Sha256::digest(b).into()).collect();

    let mut candidate_dirs = vec![dir.join("textures"), dir.join("textures").join("sha256")];
    if let Some(parent) = dir.parent() {
        candidate_dirs.push(parent.join("textures"));
        candidate_dirs.push(parent.join("textures").join("sha256"));
    }

    for cand in candidate_dirs {
        let Ok(entries) = fs::read_dir(&cand) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let digest: [u8; 32] = Sha256::digest(&bytes).into();
            if needed.contains(&digest) && present.insert(digest) {
                out_blobs.push(bytes);
            }
        }
    }
}

/// Evaluates the Murrumbidgee / Cotter Bend Living World terrain height at `(x, z)`.
pub fn terrain_height_at(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let river = (-((z - (x * 0.35).sin() * 1.4).powi(2)) * 0.55).exp() * -0.28;
    let hills = (x * 0.42).sin() * (z * 0.38).cos() * 0.34 + (x * 0.9 + z * 0.7).cos() * 0.11;
    let bowl = (r * 0.08).min(0.45);
    -1.15 + river + hills * (r / 2.2).clamp(0.25, 1.0) + bowl * 0.45
}

/// Builds the 3D Living World terrain mesh with authored normals, UVs, biome vertex colors,
/// and a canonical matte-terrestrial `MaterialRecord` for `PortalGpu`.
pub fn build_living_world_terrain_mesh(grid_n: usize, half_extent: f32) -> DecodedMesh10d {
    let n = grid_n.max(8);
    let vert_count = (n + 1) * (n + 1);
    let mut positions = Vec::with_capacity(vert_count);
    let mut normals = Vec::with_capacity(vert_count);
    let mut colors = Vec::with_capacity(vert_count);
    let mut uv0 = Vec::with_capacity(vert_count);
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

            // Elevation biome palette: river-bed stone -> riparian sage -> eucalyptus hills
            let elev = ((y + 1.45) / 0.85).clamp(0.0, 1.0);
            let col = if elev < 0.24 {
                [0.24, 0.28, 0.26, 1.0]
            } else if elev < 0.62 {
                let t = (elev - 0.24) / 0.38;
                [0.14 + t * 0.14, 0.34 + t * 0.14, 0.18 + t * 0.06, 1.0]
            } else {
                let t = (elev - 0.62) / 0.38;
                [0.28 + t * 0.16, 0.44 + t * 0.09, 0.22 + t * 0.08, 1.0]
            };

            positions.push([x, y, z]);
            normals.push([nx / len, ny / len, nz / len]);
            colors.push(col);
            uv0.push([ix as f32 / n as f32, iz as f32 / n as f32]);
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

    let mut mat = MaterialRecord::legacy_default();
    mat.id = 1;
    mat.base_color = [1.0, 1.0, 1.0, 1.0];
    mat.multiply_vertex_color = true;
    mat.metallic = 0.02;
    mat.roughness = 0.84;
    let index_count = indices.len() as u32;

    DecodedMesh10d {
        positions,
        normals: Some(normals),
        tangents: None,
        colors,
        uv0: Some(uv0),
        indices,
        materials: vec![mat],
        ranges: vec![SubmeshRange {
            first_index: 0,
            index_count,
            material_id: 1,
            semantic_id: 0,
        }],
        texture_blobs: Vec::new(),
        bounds_min: [-half_extent, -1.5, -half_extent],
        bounds_max: [half_extent, 0.0, half_extent],
        version: 2,
        section_count: 1,
        has_holo: true,
        has_materials: true,
        has_uvs: true,
        field_representation: "LivingWorldTerrain",
        strided_decimations: 0,
    }
}

/// Builds the Cotter/Murrumbidgee river water surface mesh (`positions`, `indices`)
/// routed to canonical `PortalGpu::upload_water_geometry` (`water.wgsl` + live IBL reflections).
pub fn build_living_world_water_mesh(grid_n: usize, half_extent: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let n = grid_n.max(8);
    let water_y = -1.24_f32;
    let mut positions = Vec::with_capacity((n + 1) * (n + 1));
    let mut indices = Vec::with_capacity(n * n * 6);
    for iz in 0..=n {
        for ix in 0..=n {
            let fx = (ix as f32 / n as f32) * 2.0 - 1.0;
            let fz = (iz as f32 / n as f32) * 2.0 - 1.0;
            positions.push([fx * half_extent, water_y, fz * half_extent]);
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
    (positions, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_and_water_meshes_generate_valid_lossless_triangles() {
        let terrain = build_living_world_terrain_mesh(16, 6.0);
        assert_eq!(terrain.positions.len(), 17 * 17);
        assert_eq!(terrain.indices.len(), 16 * 16 * 6);
        assert_eq!(terrain.strided_decimations, 0);
        assert!(terrain.has_materials);
        assert!(terrain.has_uvs);

        let (water_pos, water_idx) = build_living_world_water_mesh(12, 6.0);
        assert_eq!(water_pos.len(), 13 * 13);
        assert_eq!(water_idx.len(), 12 * 12 * 6);
    }
}
