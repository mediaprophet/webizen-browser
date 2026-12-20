// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! WP-SOTA-04 headless Vulkan (`llvmpipe`) verification & optical probe suite for
//! `viewport-webizen-3d` unified onto canonical `PortalGpu` (`etalon-render`).

mod sota_viewport_support;

use std::fs;

use serde::Serialize;
use sota_viewport_support::{
    OutputDirGuard, STRICT_ENV_LOCK, StrictEnvGuard, build_chrome_sphere_mesh, build_monolith_mesh,
    build_textured_subdivided_10d, image_rgb_std_dev, make_terracotta_checker_png, pack_hmc_bundle,
    write_png,
};

use viewport_webizen_3d::mesh_10d::{decode_10d_mesh_world_space, terrain_height_at};
use viewport_webizen_3d::world_streamer::{
    NativeWorldAssetEntry, NativeWorldPlacement, decode_manifest_asset_entry,
};
use viewport_webizen_3d::{AovOutputMode, Webizen3dViewportDelegate, Webizen3dViewportHandle};

#[derive(Serialize)]
struct ViewportProbeMetrics {
    packet: &'static str,
    resolution: [u32; 2],
    ibl_cubemap_bound: bool,
    ibl_convolve_dispatches: u64,
    active_tonemap: String,
    hdr_active: bool,
    strict_no_fallback: bool,
    rendered_triangles: usize,
    instance_count: usize,
    strided_decimations: u64,
    neutral_texture_fallbacks: u64,
    dropped_materials: u64,
    swallowed_gpu_errors: u64,
    mesh_opaque_draws: u64,
    water_draws: u64,
    sun_shadow_draws: u64,
    ao_prepass_draws: u64,
    ao_generate_draws: u64,
    bloom_draws: u64,
    beauty_luma_stddev: f64,
    albedo_luma_stddev: f64,
    normal_luma_stddev: f64,
    status: &'static str,
}

#[test]
fn lossless_10d_hmc_decode_preserves_mat4_uv01_textures_and_unlimited_placements() {
    let (png_bytes, digest, hex) = make_terracotta_checker_png(64);
    let (bytes_10d, expected_tris) =
        build_textured_subdivided_10d(12, [0.5, 0.5, 0.5], digest, 0.1, 0.45);
    assert_eq!(expected_tris, 1_728);

    let hmc_bytes = pack_hmc_bundle(bytes_10d, &hex, png_bytes);
    let placements: Vec<NativeWorldPlacement> = (0..64)
        .map(|i| NativeWorldPlacement {
            id: format!("inst-{i}"),
            translation: [i as f32 * 2.0, 0.0, (i % 8) as f32 * 2.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        })
        .collect();
    let entry = NativeWorldAssetEntry {
        id: "textured-pavilion".to_string(),
        url: "/poiesis/pavilion/dist/pavilion.hmc".to_string(),
        sha256: String::new(),
        colour: None,
        placements,
    };

    let streamed = decode_manifest_asset_entry(
        entry,
        &hmc_bytes,
        None,
        [0.0, 0.0, 0.0],
        1,
        1,
        "unit-test".to_string(),
    )
    .expect("decode .hmc manifest entry");

    assert_eq!(
        streamed.mesh.triangle_count(),
        expected_tris,
        "100% of triangles must be preserved with ZERO strided decimation"
    );
    assert_eq!(streamed.mesh.strided_decimations, 0);
    assert!(
        streamed.mesh.has_materials,
        "MAT4 materials must be preserved"
    );
    assert!(streamed.mesh.has_uvs, "UV01 coordinates must be preserved");
    assert_eq!(
        streamed.mesh.materials[0].base_color_texture, digest,
        "MAT4 base_color_texture SHA-256 digest must match"
    );
    assert_eq!(
        streamed.mesh.texture_blobs.len(),
        1,
        "embedded .hmc texture blob must be extracted"
    );
    assert_eq!(
        streamed.placements.len(),
        64,
        "all 64 placements must be retained (no <= 28 truncation cap)"
    );
}

#[test]
fn strict_no_fallback_enforces_resident_textures() {
    let _lock = STRICT_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _strict = StrictEnvGuard::set("1");

    let (png_bytes, digest, hex) = make_terracotta_checker_png(32);
    let (bytes_10d, _) = build_textured_subdivided_10d(2, [0.4, 0.4, 0.4], digest, 0.05, 0.55);

    // Case A: Missing texture blob MUST hard-fail under ETALON_STRICT_NO_FALLBACK=1.
    let missing_mesh = decode_10d_mesh_world_space(&bytes_10d, [1.0, 1.0, 1.0])
        .expect("decode .10d with unresolved texture digest");
    assert!(missing_mesh.texture_blobs.is_empty());

    let handle_fail = Webizen3dViewportHandle::new();
    let mut vp_fail =
        Webizen3dViewportDelegate::new(handle_fail, "qualia://chora/strict-test".to_string());
    vp_fail.set_default_world_layers(false, false);
    vp_fail.add_instanced_mesh("missing-tex".to_string(), missing_mesh, Vec::new());
    let err = vp_fail
        .render_offscreen_rgba8(128, 128)
        .expect_err("ETALON_STRICT_NO_FALLBACK=1 must fail when MAT4 texture is missing");
    assert!(
        err.contains("ETALON_STRICT_NO_FALLBACK") && err.contains(&hex),
        "strict error must identify ETALON_STRICT_NO_FALLBACK and missing digest {hex}, got: {err}"
    );

    // Case B: Bundled .hmc with matching textures/sha256/<hex>.png MUST succeed cleanly!
    let hmc_bytes = pack_hmc_bundle(bytes_10d, &hex, png_bytes);
    let resident_mesh = decode_10d_mesh_world_space(&hmc_bytes, [1.0, 1.0, 1.0])
        .expect("decode .hmc with resident texture");
    assert_eq!(resident_mesh.texture_blobs.len(), 1);

    let handle_ok = Webizen3dViewportHandle::new();
    let mut vp_ok =
        Webizen3dViewportDelegate::new(handle_ok, "qualia://chora/strict-test-ok".to_string());
    vp_ok.set_default_world_layers(false, false);
    vp_ok.add_instanced_mesh("resident-tex".to_string(), resident_mesh, Vec::new());
    let rgba = vp_ok
        .render_offscreen_rgba8(128, 128)
        .expect("resident .hmc texture must pass ETALON_STRICT_NO_FALLBACK=1");
    assert_eq!(rgba.len(), 128 * 128 * 4);
    assert!(
        vp_ok
            .fallback_counters()
            .expect("fallback counters")
            .is_clean(),
        "fallback counters must be clean when all textures are resident"
    );
}

#[test]
fn headless_portal_gpu_unified_render_and_aov_bundle() {
    let _lock = STRICT_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _strict = StrictEnvGuard::set("1");
    let out_guard = OutputDirGuard::resolve();

    let (png_bytes, digest, hex) = make_terracotta_checker_png(128);
    let (pavilion_10d, pavilion_tris) =
        build_textured_subdivided_10d(5, [0.55, 0.55, 0.55], digest, 0.06, 0.48);
    let pavilion_hmc = pack_hmc_bundle(pavilion_10d, &hex, png_bytes);
    let pavilion_mesh =
        decode_10d_mesh_world_space(&pavilion_hmc, [1.0, 1.0, 1.0]).expect("decode pavilion .hmc");
    assert_eq!(pavilion_mesh.triangle_count(), pavilion_tris);

    let chrome_sphere = build_chrome_sphere_mesh(0.58, 24, 36);
    let monolith = build_monolith_mesh(0.14, 0.72, [0.24, 0.52, 0.28, 1.0]);

    let mut monolith_placements = Vec::with_capacity(48);
    for i in 0..48 {
        let ring = if i < 24 { 2.6_f32 } else { 4.2_f32 };
        let angle =
            ((i % 24) as f32 / 24.0) * std::f32::consts::TAU + if i >= 24 { 0.13 } else { 0.0 };
        let x = angle.cos() * ring;
        let z = angle.sin() * ring;
        let y = terrain_height_at(x, z);
        let s = 0.8 + ((i * 37) % 10) as f32 * 0.06;
        monolith_placements.push(NativeWorldPlacement {
            id: format!("eucalyptus-monolith-{i}"),
            translation: [x, y, z],
            rotation: [0.0, (angle * 0.5).sin(), 0.0, (angle * 0.5).cos()],
            scale: [s, s * 1.15, s],
        });
    }

    let handle = Webizen3dViewportHandle::new();
    let mut vp =
        Webizen3dViewportDelegate::new(handle.clone(), "qualia://chora/wp-sota-04".to_string());
    vp.set_default_world_layers(true, false);
    vp.set_camera_pose([0.0, -0.55, 0.0], 0.58, 0.34, 4.6);

    let pav_y = terrain_height_at(-1.05, 0.35) + 0.55;
    vp.add_instanced_mesh(
        "textured-hmc-pavilion".to_string(),
        pavilion_mesh,
        vec![NativeWorldPlacement {
            id: "pavilion-hero".to_string(),
            translation: [-1.05, pav_y, 0.35],
            rotation: [0.0, 0.22, 0.0, 0.9755],
            scale: [1.0, 1.0, 1.0],
        }],
    );
    vp.add_instanced_mesh(
        "chrome-ibl-sphere".to_string(),
        chrome_sphere,
        vec![NativeWorldPlacement {
            id: "chrome-hero".to_string(),
            translation: [0.85, -0.35, -0.25],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
        }],
    );
    vp.add_instanced_mesh(
        "hillside-monoliths".to_string(),
        monolith,
        monolith_placements,
    );

    let (w, h) = (512u32, 320u32);
    let beauty = vp
        .render_offscreen_rgba8(w, h)
        .expect("render canonical beauty frame via PortalGpu");
    let trace = vp
        .last_pass_trace()
        .expect("beauty pass trace recorded")
        .clone();
    let counters = vp
        .fallback_counters()
        .expect("fallback counters recorded")
        .clone();
    let status = handle.status();

    let albedo = vp
        .render_aov_rgba8(AovOutputMode::Albedo, w, h)
        .expect("render Albedo AOV");
    let normal = vp
        .render_aov_rgba8(AovOutputMode::Normal, w, h)
        .expect("render Normal AOV");

    let out_dir = out_guard.path();
    write_png(&out_dir.join("beauty.png"), w, h, &beauty);
    write_png(&out_dir.join("albedo.png"), w, h, &albedo);
    write_png(&out_dir.join("normal.png"), w, h, &normal);

    let trace_json = serde_json::to_string_pretty(&trace).expect("serialize render_pass_trace");
    fs::write(out_dir.join("render_pass_trace.json"), trace_json)
        .expect("write render_pass_trace.json");

    let find_draws = |name: &str| -> u64 {
        trace
            .passes
            .iter()
            .find(|p| p.pass_name == name)
            .map(|p| p.draws)
            .unwrap_or(0)
    };
    let find_dispatches = |name: &str| -> u64 {
        trace
            .passes
            .iter()
            .find(|p| p.pass_name == name)
            .map(|p| p.dispatches)
            .unwrap_or(0)
    };

    let beauty_std = image_rgb_std_dev(&beauty);
    let albedo_std = image_rgb_std_dev(&albedo);
    let normal_std = image_rgb_std_dev(&normal);

    let metrics = ViewportProbeMetrics {
        packet: "WP-SOTA-04",
        resolution: [w, h],
        ibl_cubemap_bound: trace.ibl_cubemap_bound,
        ibl_convolve_dispatches: find_dispatches("ibl_cubemap_convolve"),
        active_tonemap: trace.active_tonemap.clone(),
        hdr_active: trace.hdr_active,
        strict_no_fallback: trace.strict_no_fallback,
        rendered_triangles: status.rendered_triangles,
        instance_count: status.instance_count,
        strided_decimations: counters.strided_decimations,
        neutral_texture_fallbacks: counters.neutral_texture_fallbacks,
        dropped_materials: counters.dropped_materials,
        swallowed_gpu_errors: counters.swallowed_gpu_errors,
        mesh_opaque_draws: find_draws("mesh_opaque"),
        water_draws: find_draws("water"),
        sun_shadow_draws: find_draws("sun_shadow_csm4").max(find_draws("sun_shadow")),
        ao_prepass_draws: find_draws("ao_prepass"),
        ao_generate_draws: find_draws("ao_generate"),
        bloom_draws: find_draws("bloom"),
        beauty_luma_stddev: beauty_std,
        albedo_luma_stddev: albedo_std,
        normal_luma_stddev: normal_std,
        status: "pass_wp_sota_04",
    };
    let metrics_json = serde_json::to_string_pretty(&metrics).expect("serialize probe_metrics");
    fs::write(out_dir.join("probe_metrics.json"), &metrics_json).expect("write probe_metrics.json");

    assert!(trace.ibl_cubemap_bound, "IBL cubemap must be bound");
    assert!(
        metrics.ibl_convolve_dispatches > 0,
        "ibl_cubemap_convolve must dispatch on GPU"
    );
    assert_eq!(trace.active_tonemap, "agx", "HDR AgX Punchy must be active");
    assert!(trace.hdr_active, "HDR Rgba16Float path must be active");
    assert!(
        trace.strict_no_fallback,
        "ETALON_STRICT_NO_FALLBACK must be active"
    );
    assert!(counters.is_clean(), "zero fallbacks required: {counters:?}");
    assert_eq!(counters.strided_decimations, 0);
    assert!(
        status.instance_count >= 50,
        "expected >= 50 GPU instances, got {}",
        status.instance_count
    );
    assert!(metrics.mesh_opaque_draws > 0, "mesh_opaque must execute");
    assert!(metrics.water_draws > 0, "canonical water.wgsl must execute");
    assert!(metrics.sun_shadow_draws > 0, "sun_shadow pass must execute");
    assert!(metrics.ao_prepass_draws > 0, "ao_prepass must execute");
    assert!(metrics.ao_generate_draws > 0, "ao_generate must execute");
    assert!(metrics.bloom_draws > 0, "HDR bloom + AgX pass must execute");
    assert!(beauty_std > 12.0, "beauty frame looks flat: {beauty_std}");
    assert!(albedo_std > 8.0, "albedo AOV looks flat: {albedo_std}");
    assert!(normal_std > 8.0, "normal AOV looks flat: {normal_std}");
}
