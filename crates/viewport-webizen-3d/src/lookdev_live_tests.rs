// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Unit tests for `lookdev_live`: `live_lookdev_zero_rebuild`, fail-closed bounds,
//! `H6MultiDisplay` seam-safe uncapped rigs, and `spp_hospitality_and_lens_switch`.

use std::collections::BTreeMap;

use crate::lookdev_live::{
    LookDevLiveError, LookDevLiveInput, LookDevLiveState, SERENE_HOSPITALITY_DEFAULT_ID,
    ViewportCameraLens, ViewportDisplayRig, ViewportFaunaSensorium, ViewportHardwareTier,
    ViewportMaterialOverride, ViewportPresentationLens, ViewportTonemapper,
};

#[test]
fn live_lookdev_zero_rebuild_updates_uniforms_monotonically() {
    let mut state = LookDevLiveState::new("qualia://places/cotter-bend");
    assert_eq!(state.applied_revision(), 0);
    assert_eq!(state.hospitality_profile(), SERENE_HOSPITALITY_DEFAULT_ID);

    let mut dag = BTreeMap::new();
    dag.insert("bark.roughness_scale".to_string(), ViewportMaterialOverride::Float(0.68));
    dag.insert("foliage.subsurface".to_string(), ViewportMaterialOverride::Vec3([0.14, 0.42, 0.11]));

    let input = LookDevLiveInput {
        sun_azimuth_deg: 405.0,
        sun_elevation_deg: 30.0,
        sky_turbidity: 3.4,
        exposure_ev: 0.75,
        tonemapper: ViewportTonemapper::Aces,
        lut_3d_id: Some("agx-riparian-33".to_string()),
        lut_3d_strength: 0.85,
        scatter_density_multiplier: 1.5,
        material_dag_overrides: dag,
        camera_lens: ViewportCameraLens {
            focal_length_mm: 50.0,
            aperture_f_stop: 2.8,
            focus_distance_m: 6.0,
        },
        fauna_sensorium: ViewportFaunaSensorium::PollinatorAvianUv300_400nm,
        assistive_cross_spectrum_overlay: true,
        hardware_tier: ViewportHardwareTier::H6MultiDisplay(
            ViewportDisplayRig::new(8, 16, 128).unwrap(),
        ),
    };

    let r1 = state.apply_lookdev_live(&input).expect("valid look-dev input");
    assert_eq!(r1.applied_revision, 1);
    assert!(!r1.requires_rebuild);
    assert!(r1.seam_safe_multi_display);

    // Normalized sun direction unit-length check.
    let len = (r1.sun_direction[0].powi(2) + r1.sun_direction[1].powi(2) + r1.sun_direction[2].powi(2)).sqrt();
    assert!((len - 1.0).abs() < 1.0e-5, "sun direction must be unit length, got {len}");
    assert!((r1.sun_direction[1] - 0.5).abs() < 1.0e-5, "sin(30 deg) == 0.5");

    // 50mm full-frame vertical FOV ~= 26.99 deg.
    assert!((r1.vertical_fov_deg - 26.991).abs() < 0.05);

    let u = state.uniforms();
    assert_eq!(u.mode_flags[0], ViewportTonemapper::Aces.as_code());
    assert_eq!(u.mode_flags[1], ViewportFaunaSensorium::PollinatorAvianUv300_400nm.as_code());
    assert_ne!(u.mode_flags[2] & 0b01, 0, "cross-spectrum overlay bit set");
    assert_ne!(u.mode_flags[2] & 0b10, 0, "H6MultiDisplay seam-safe bit set");
    assert_eq!(u.rig_summary_and_rev, [8, 16, 128, 1]);
    assert!(state.tier_budget().seam_safe_multi_display);
    assert!(!state.tier_budget().ssao_enabled, "H6 seam-safe disables edge-bleeding SSAO");

    // Second live update increments revision monotonically without rebuilds.
    let mut input2 = input;
    input2.hardware_tier = ViewportHardwareTier::H0Phone;
    input2.lut_3d_id = None;
    let r2 = state.apply_lookdev_live(&input2).expect("H0 tier update");
    assert_eq!(r2.applied_revision, 2);
    assert!(!r2.requires_rebuild);
    assert!(!r2.seam_safe_multi_display);
    assert_eq!(state.uniforms().exposure_lut_scatter_fov[1], 0.0);
    assert!(!state.tier_budget().shadows_enabled);
}

#[test]
fn invalid_lookdev_parameters_fail_closed_without_mutating_revision() {
    let mut state = LookDevLiveState::new("qualia://places/cotter-bend");
    let before = state.uniforms();

    let bad_nan = LookDevLiveInput {
        exposure_ev: f32::NAN,
        ..LookDevLiveInput::default()
    };
    assert!(matches!(
        state.apply_lookdev_live(&bad_nan),
        Err(LookDevLiveError::NonFinite { field: "exposure_ev" })
    ));

    let bad_ev = LookDevLiveInput {
        exposure_ev: 24.0,
        ..LookDevLiveInput::default()
    };
    assert!(matches!(
        state.apply_lookdev_live(&bad_ev),
        Err(LookDevLiveError::OutOfRange { field: "exposure_ev", .. })
    ));

    let mut bad_focal = LookDevLiveInput::default();
    bad_focal.camera_lens.focal_length_mm = 2.0;
    assert!(matches!(
        state.apply_lookdev_live(&bad_focal),
        Err(LookDevLiveError::OutOfRange { field: "camera_lens.focal_length_mm", .. })
    ));

    let bad_rig = LookDevLiveInput {
        hardware_tier: ViewportHardwareTier::H6MultiDisplay(ViewportDisplayRig {
            host_count: 1,
            gpu_count: 0,
            display_count: 4,
        }),
        ..LookDevLiveInput::default()
    };
    assert!(matches!(
        state.apply_lookdev_live(&bad_rig),
        Err(LookDevLiveError::InvalidDisplayRig { .. })
    ));

    // Zero hardcoded upper display cap on H6MultiDisplay.
    assert!(ViewportDisplayRig::new(64, 128, 1024).is_ok());

    assert_eq!(state.applied_revision(), 0);
    assert_eq!(state.uniforms(), before);
}

#[test]
fn spp_hospitality_and_lens_switch_preserves_master_identity_without_mutation() {
    let master_uri = "qualia://places/cotter-bend#master-hmc-v2";
    let mut state = LookDevLiveState::new(master_uri);
    assert_eq!(state.hospitality_profile(), SERENE_HOSPITALITY_DEFAULT_ID);

    // 1. Assistive Micro Lens uplift across 10^2 m -> 10^-3 m -> 10^-6 m.
    for scale_m in [100.0, 1.0e-3, 1.0e-6] {
        let receipt = state
            .switch_presentation_lens(ViewportPresentationLens::SpatialLens {
                micro_lens_active: scale_m < 1.0,
                micro_lens_scale_m: scale_m,
            })
            .expect("valid micro-lens scale");
        assert!(!receipt.requires_rebuild);
        assert!(!receipt.master_mutated);
        assert_eq!(receipt.master_identity_uri, master_uri);
    }

    // 2. Instant switch to Page Lens and Map Lens, then back to Spatial Lens.
    let page = state.switch_presentation_lens(ViewportPresentationLens::PageLens).unwrap();
    assert_eq!(page.active_lens_label, "Page Lens");
    assert!(!page.requires_rebuild);
    assert!(!page.master_mutated);
    assert_eq!(page.master_identity_uri, master_uri);
    assert_eq!(state.uniforms().mode_flags[3], ViewportPresentationLens::PageLens.as_code());

    let map = state.switch_presentation_lens(ViewportPresentationLens::MapLens).unwrap();
    assert_eq!(map.active_lens_label, "Map Lens");
    assert!(!map.master_mutated);
    assert_eq!(map.master_identity_uri, master_uri);
    assert_eq!(state.uniforms().mode_flags[3], ViewportPresentationLens::MapLens.as_code());

    let back = state
        .switch_presentation_lens(ViewportPresentationLens::SpatialLens {
            micro_lens_active: false,
            micro_lens_scale_m: 1.0,
        })
        .unwrap();
    assert_eq!(back.applied_revision, 6);
    assert_eq!(state.master_mutation_count(), 0);
    assert_eq!(state.master_identity_uri(), master_uri);

    // Non-positive or out-of-range micro-lens scales fail closed.
    assert!(
        state
            .switch_presentation_lens(ViewportPresentationLens::SpatialLens {
                micro_lens_active: true,
                micro_lens_scale_m: 0.0,
            })
            .is_err()
    );
    assert!(
        state
            .switch_presentation_lens(ViewportPresentationLens::SpatialLens {
                micro_lens_active: true,
                micro_lens_scale_m: f64::INFINITY,
            })
            .is_err()
    );
    assert_eq!(state.applied_revision(), 6);
}

#[test]
fn browser_core_lookdev_json_defaults_lut_strength_and_uniforms_are_80_bytes() {
    assert_eq!(std::mem::size_of::<crate::lookdev_live::LookDevLiveUniforms>(), 80);

    // Mirrors browser_core::LookDevSessionState JSON (which omits `lut_3d_strength`).
    let wire_json = r#"{
        "revision": 3,
        "sun_azimuth_deg": 120.0,
        "sun_elevation_deg": 42.0,
        "sky_turbidity": 2.8,
        "exposure_ev": 0.25,
        "tonemapper": "AgXPunchy",
        "lut_3d_id": "agx-commons-neutral-33",
        "scatter_density_multiplier": 1.25,
        "material_dag_overrides": {},
        "camera_lens": {
            "focal_length_mm": 35.0,
            "aperture_f_stop": 4.0,
            "focus_distance_m": 10.0
        },
        "fauna_sensorium": "HumanTrichromatic",
        "assistive_cross_spectrum_overlay": false,
        "hardware_tier": "H3Desktop"
    }"#;
    let decoded: LookDevLiveInput = serde_json::from_str(wire_json).expect("wire json decode");
    assert_eq!(decoded.lut_3d_strength, 1.0);

    let mut state = LookDevLiveState::new("qualia://places/cotter-bend");
    state.apply_lookdev_live(&decoded).expect("apply decoded lookdev");
    assert_eq!(state.uniforms().exposure_lut_scatter_fov[1], 1.0);

    // When lut_3d_id is None, effective LUT strength in uniforms remains 0.0.
    let mut no_lut = decoded;
    no_lut.lut_3d_id = None;
    state.apply_lookdev_live(&no_lut).expect("apply without lut");
    assert_eq!(state.uniforms().exposure_lut_scatter_fov[1], 0.0);
}
