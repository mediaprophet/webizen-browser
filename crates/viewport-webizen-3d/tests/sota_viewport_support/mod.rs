// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Support fixtures and synthetic `.10d`/`.hmc` scene builders for `sota_viewport_verification`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use qualia_core_db::bundle::BundleWriter;
use qualia_core_db::container_10d::{MaterialRecord, SubmeshRange};
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::portal_load_textures::compile_10d_pbr;
use sha2::{Digest, Sha256};

use viewport_webizen_3d::mesh_10d::DecodedMesh10d;

pub static STRICT_ENV_LOCK: Mutex<()> = Mutex::new(());

pub struct StrictEnvGuard {
    prev: Option<String>,
}

impl StrictEnvGuard {
    pub fn set(val: &str) -> Self {
        let prev = std::env::var("ETALON_STRICT_NO_FALLBACK").ok();
        // SAFETY: Serialized by STRICT_ENV_LOCK across tests in this integration binary.
        unsafe {
            std::env::set_var("ETALON_STRICT_NO_FALLBACK", val);
        }
        Self { prev }
    }
}

impl Drop for StrictEnvGuard {
    fn drop(&mut self) {
        // SAFETY: Serialized by STRICT_ENV_LOCK across tests in this integration binary.
        unsafe {
            match &self.prev {
                Some(v) => std::env::set_var("ETALON_STRICT_NO_FALLBACK", v),
                None => std::env::remove_var("ETALON_STRICT_NO_FALLBACK"),
            }
        }
    }
}

pub struct OutputDirGuard {
    path: PathBuf,
    _temp: Option<tempfile::TempDir>,
}

impl OutputDirGuard {
    pub fn resolve() -> Self {
        if let Ok(dir) = std::env::var("ETALON_PROBE_OUTPUT_DIR") {
            let trimmed = dir.trim();
            if !trimmed.is_empty() {
                let path = PathBuf::from(trimmed);
                fs::create_dir_all(&path).expect("create ETALON_PROBE_OUTPUT_DIR");
                return Self { path, _temp: None };
            }
        }
        let temp = tempfile::tempdir().expect("create RAII tempdir for probe artifacts");
        let path = temp.path().to_path_buf();
        Self {
            path,
            _temp: Some(temp),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(rgba).expect("png data");
    }
    buf
}

pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    let bytes = encode_rgba_png(width, height, rgba);
    fs::write(path, bytes).expect("write png file");
}

pub fn make_terracotta_checker_png(size: u32) -> (Vec<u8>, [u8; 32], String) {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let tile = (size / 8).max(1);
    for y in 0..size {
        for x in 0..size {
            let is_alt = ((x / tile) + (y / tile)) % 2 == 0;
            let [r, g, b] = if is_alt {
                [198, 92, 54]
            } else {
                [232, 214, 184]
            };
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = 255;
        }
    }
    let png_bytes = encode_rgba_png(size, size, &rgba);
    let digest: [u8; 32] = Sha256::digest(&png_bytes).into();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    (png_bytes, digest, hex)
}

/// Builds a subdivided textured box mesh (`6 * segs * segs * 2` triangles) sealed into
/// canonical `.10d` with `MAT4` + `UV01`.
pub fn build_textured_subdivided_10d(
    segs: u32,
    half_extents: [f32; 3],
    tex_digest: [u8; 32],
    metallic: f32,
    roughness: f32,
) -> (Vec<u8>, usize) {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    let [hx, hy, hz] = half_extents;
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([-hx, -hy, hz], [2.0 * hx, 0.0, 0.0], [0.0, 2.0 * hy, 0.0]),
        ([hx, -hy, -hz], [-2.0 * hx, 0.0, 0.0], [0.0, 2.0 * hy, 0.0]),
        ([-hx, hy, hz], [2.0 * hx, 0.0, 0.0], [0.0, 0.0, -2.0 * hz]),
        ([-hx, -hy, -hz], [2.0 * hx, 0.0, 0.0], [0.0, 0.0, 2.0 * hz]),
        ([hx, -hy, hz], [0.0, 0.0, -2.0 * hz], [0.0, 2.0 * hy, 0.0]),
        ([-hx, -hy, -hz], [0.0, 0.0, 2.0 * hz], [0.0, 2.0 * hy, 0.0]),
    ];

    for (origin, u_axis, v_axis) in faces {
        let base = positions.len() as u32;
        for iv in 0..=segs {
            let vf = iv as f32 / segs as f32;
            for iu in 0..=segs {
                let uf = iu as f32 / segs as f32;
                positions.push([
                    origin[0] + u_axis[0] * uf + v_axis[0] * vf,
                    origin[1] + u_axis[1] * uf + v_axis[1] * vf,
                    origin[2] + u_axis[2] * uf + v_axis[2] * vf,
                ]);
                uvs.push([uf, vf]);
            }
        }
        let stride = segs + 1;
        for iv in 0..segs {
            for iu in 0..segs {
                let a = base + iv * stride + iu;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, d, a, d, c]);
            }
        }
    }

    let expected_triangles = indices.len() / 3;
    let triangles: Vec<[u32; 3]> = indices
        .chunks_exact(3)
        .map(|tri| [tri[0], tri[1], tri[2]])
        .collect();
    let mesh = Mesh {
        positions,
        triangles,
        min: [-hx, -hy, -hz],
        max: [hx, hy, hz],
    };
    let mut mat = MaterialRecord::legacy_default();
    mat.id = 1;
    mat.base_color = [1.0, 1.0, 1.0, 1.0];
    mat.base_color_texture = tex_digest;
    mat.metallic = metallic;
    mat.roughness = roughness;
    mat.multiply_vertex_color = false;

    let ranges = vec![SubmeshRange {
        first_index: 0,
        index_count: indices.len() as u32,
        material_id: 1,
        semantic_id: 42,
    }];
    let bytes_10d = compile_10d_pbr(&mesh, &[mat], &ranges, Some(&uvs), None)
        .expect("compile canonical .10d with MAT4 + UV01");
    (bytes_10d, expected_triangles)
}

pub fn pack_hmc_bundle(bytes_10d: Vec<u8>, tex_hex: &str, png_bytes: Vec<u8>) -> Vec<u8> {
    let mut writer = BundleWriter::new();
    writer
        .add_file("model.10d", "10d", bytes_10d, None)
        .expect("add .10d");
    writer
        .add_file(
            format!("textures/sha256/{tex_hex}.png"),
            "texture",
            png_bytes,
            None,
        )
        .expect("add texture");
    writer.build().expect("build .hmc bundle")
}

pub fn build_chrome_sphere_mesh(radius: f32, rings: usize, sectors: usize) -> DecodedMesh10d {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        let (sp, cp) = (phi.sin(), phi.cos());
        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let (nx, ny, nz) = (sp * theta.cos(), cp, sp * theta.sin());
            positions.push([nx * radius, ny * radius, nz * radius]);
            normals.push([nx, ny, nz]);
            uvs.push([u, v]);
        }
    }
    let stride = (sectors + 1) as u32;
    for r in 0..rings as u32 {
        for s in 0..sectors as u32 {
            let a = r * stride + s;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
    let mut mat = MaterialRecord::legacy_default();
    mat.id = 1;
    mat.base_color = [0.95, 0.96, 0.98, 1.0];
    mat.metallic = 1.0;
    mat.roughness = 0.05;
    mat.multiply_vertex_color = false;
    let index_count = indices.len() as u32;
    DecodedMesh10d {
        positions,
        normals: Some(normals),
        tangents: None,
        colors: Vec::new(),
        uv0: Some(uvs),
        indices,
        materials: vec![mat],
        ranges: vec![SubmeshRange {
            first_index: 0,
            index_count,
            material_id: 1,
            semantic_id: 777,
        }],
        texture_blobs: Vec::new(),
        bounds_min: [-radius; 3],
        bounds_max: [radius; 3],
        version: 2,
        section_count: 1,
        has_holo: true,
        has_materials: true,
        has_uvs: true,
        field_representation: "ProceduralChromeSphere",
        strided_decimations: 0,
    }
}

pub fn build_monolith_mesh(radius: f32, height: f32, color: [f32; 4]) -> DecodedMesh10d {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    let sides = 6usize;
    let top_r = radius * 0.55;
    for i in 0..sides {
        let a0 = (i as f32 / sides as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / sides as f32) * std::f32::consts::TAU;
        let p0 = [a0.cos() * radius, 0.0, a0.sin() * radius];
        let p1 = [a1.cos() * radius, 0.0, a1.sin() * radius];
        let p2 = [a1.cos() * top_r, height, a1.sin() * top_r];
        let p3 = [a0.cos() * top_r, height, a0.sin() * top_r];
        let mid = (a0 + a1) * 0.5;
        let n = [mid.cos(), 0.25, mid.sin()];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let nn = [n[0] / len, n[1] / len, n[2] / len];
        let base = positions.len() as u32;
        positions.extend_from_slice(&[p0, p1, p2, p3]);
        normals.extend_from_slice(&[nn, nn, nn, nn]);
        uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let center_idx = positions.len() as u32;
    positions.push([0.0, height, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    for i in 0..sides {
        let a = (i as f32 / sides as f32) * std::f32::consts::TAU;
        positions.push([a.cos() * top_r, height, a.sin() * top_r]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
    }
    for i in 0..sides as u32 {
        let cur = center_idx + 1 + i;
        let next = center_idx + 1 + ((i + 1) % sides as u32);
        indices.extend_from_slice(&[center_idx, next, cur]);
    }
    let mut mat = MaterialRecord::legacy_default();
    mat.id = 1;
    mat.base_color = color;
    mat.metallic = 0.08;
    mat.roughness = 0.62;
    mat.multiply_vertex_color = false;
    let index_count = indices.len() as u32;
    DecodedMesh10d {
        positions,
        normals: Some(normals),
        tangents: None,
        colors: Vec::new(),
        uv0: Some(uvs),
        indices,
        materials: vec![mat],
        ranges: vec![SubmeshRange {
            first_index: 0,
            index_count,
            material_id: 1,
            semantic_id: 900,
        }],
        texture_blobs: Vec::new(),
        bounds_min: [-radius, 0.0, -radius],
        bounds_max: [radius, height, radius],
        version: 2,
        section_count: 1,
        has_holo: true,
        has_materials: true,
        has_uvs: true,
        field_representation: "ProceduralMonolith",
        strided_decimations: 0,
    }
}

pub fn image_rgb_std_dev(rgba: &[u8]) -> f64 {
    let px = rgba.len() / 4;
    if px == 0 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    for chunk in rgba.chunks_exact(4) {
        let luma = 0.2126 * f64::from(chunk[0])
            + 0.7152 * f64::from(chunk[1])
            + 0.0722 * f64::from(chunk[2]);
        sum += luma;
        sum_sq += luma * luma;
    }
    let mean = sum / px as f64;
    (sum_sq / px as f64 - mean * mean).max(0.0).sqrt()
}
