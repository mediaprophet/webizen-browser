// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed tests for `v19_place_governance`: `PlaceEntityClass`,
//! `Matter64Record` + `SpectralOpticalBands` energy conservation, `PlaceMaturityPublishGate`,
//! `MicroLensScaleRange`, `StructuralCohortSummary`, and legacy JSON `#[serde(default)]`.

use std::path::PathBuf;

use crate::{
    AssetFormat, DiscoveredAsset, MicroLensScaleRange, PlaceEntityClass, PlaceGovernanceError,
    PlaceManifoldProject, PlaceMaterialPhysicalSpec, PlaceMaterialPresetKind,
    PlaceMaturityPublishGate, PlaceMaturityTier, PlacePcPaydownAttribution, PlacePublishJob,
    PublishStage, PublishTarget, RESERVED_BROADCAST_COHORT_ID, SERENE_HOSPITALITY_DEFAULT_ID,
    StructuralCohortSummary, starter_places, validate_for_publish,
};

fn sample_biosphere_asset() -> DiscoveredAsset {
    DiscoveredAsset {
        slug: "eucalyptus-viminalis".to_string(),
        display_name: "Eucalyptus Viminalis".to_string(),
        repo_name: "eco-intent".to_string(),
        category: "Biosphere Taxa".to_string(),
        directory: PathBuf::from("/tmp/eco-intent/eucalyptus-viminalis"),
        primary_artifact: Some(PathBuf::from("/tmp/eco-intent/eucalyptus-viminalis/form.10d")),
        formats: vec![AssetFormat::Holo10d],
        has_manifest_q42: true,
        asset_uri: "qualia://assets/eco-intent/eucalyptus-viminalis".to_string(),
    }
}

#[test]
fn engineered_twin_is_rejected_on_living_biosphere_taxa_and_allowed_on_poiesis() {
    assert_eq!(
        PlaceEntityClass::for_repo_and_category("eco-intent", "Biosphere Taxa"),
        PlaceEntityClass::CharacterizedFormStemE
    );
    assert_eq!(
        PlaceEntityClass::for_repo_and_category("poiesis", "Made-World Things & Places"),
        PlaceEntityClass::EngineeredTwin
    );
    assert!(
        PlaceEntityClass::CharacterizedFormStemE
            .validate_against_source("eco-intent", "Biosphere Taxa")
            .is_ok()
    );
    assert!(
        PlaceEntityClass::EngineeredTwin
            .validate_against_source("poiesis", "Made-World Things & Places")
            .is_ok()
    );
    assert!(matches!(
        PlaceEntityClass::EngineeredTwin.validate_against_source("eco-intent", "Biosphere Taxa"),
        Err(PlaceGovernanceError::EngineeredTwinOnLivingBiosphere { .. })
    ));
    assert!(matches!(
        PlaceEntityClass::EngineeredTwin.validate_against_source("anatomy", "Anatomy"),
        Err(PlaceGovernanceError::EngineeredTwinOnLivingBiosphere { .. })
    ));
}

#[test]
fn all_six_wave_matter_presets_validate_and_energy_violations_fail_closed() {
    for kind in [
        PlaceMaterialPresetKind::CarbonBlackEnamelPanel,
        PlaceMaterialPresetKind::TitaniumWhiteEnamelPanel,
        PlaceMaterialPresetKind::GraniteRock,
        PlaceMaterialPresetKind::EucalyptBark,
        PlaceMaterialPresetKind::FoliageLeaf,
        PlaceMaterialPresetKind::LiquidWaterInterior,
    ] {
        let spec = PlaceMaterialPhysicalSpec::from_preset(kind);
        spec.validate().expect("canonical preset must validate");
        let json = serde_json::to_string(&spec).unwrap();
        let decoded: PlaceMaterialPhysicalSpec = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, spec);
    }

    let black = PlaceMaterialPhysicalSpec::from_preset(PlaceMaterialPresetKind::CarbonBlackEnamelPanel);
    let white = PlaceMaterialPhysicalSpec::from_preset(PlaceMaterialPresetKind::TitaniumWhiteEnamelPanel);
    assert!(black.solar_band_absorptance_am15() > 0.85);
    assert!(white.solar_band_absorptance_am15() < 0.25);

    // Violate rho + tau + alpha == 1 -> fail closed.
    let mut bad_optical = black.clone();
    bad_optical.optical.rho_band[0] = 0.9;
    assert!(matches!(
        bad_optical.validate(),
        Err(PlaceGovernanceError::SpectralOpticalValidation(_))
    ));

    // Violate Matter64Record bounds -> fail closed.
    let mut bad_matter = black;
    bad_matter.matter.mass_density = -5.0;
    assert!(matches!(
        bad_matter.validate(),
        Err(PlaceGovernanceError::Matter64Validation(_))
    ));
}

#[test]
fn micro_lens_scale_range_and_structural_cohort_validate_fail_closed() {
    let default_range = MicroLensScaleRange::default();
    assert!(default_range.covers_landscape_to_cellular_uplift());
    assert!(MicroLensScaleRange::new(0.0, 100.0).is_err());
    assert!(MicroLensScaleRange::new(10.0, 1.0).is_err());
    assert!(MicroLensScaleRange::new(f64::NAN, 100.0).is_err());

    let cohort = StructuralCohortSummary {
        cohort_id: 1,
        diameter_min_m: 0.015,
        diameter_max_m: 0.045,
        matter_id: 3,
        flexural_rigidity_ei: 120.0,
    };
    assert!(cohort.validate().is_ok());

    let bad_reserved = StructuralCohortSummary {
        cohort_id: RESERVED_BROADCAST_COHORT_ID,
        ..cohort
    };
    assert!(bad_reserved.validate().is_err());

    let bad_ei = StructuralCohortSummary {
        flexural_rigidity_ei: 0.0,
        ..cohort
    };
    assert!(bad_ei.validate().is_err());
}

#[test]
fn publish_gate_blocks_unattested_or_hex_m2_m3_and_biosphere_engineered_twin() {
    let place = starter_places().into_iter().next().unwrap();
    let mut proj = PlaceManifoldProject::new(place);
    proj.add_discovered_asset(&sample_biosphere_asset());
    proj.local_save_dir = Some(PathBuf::from("/tmp/mock-place-saved"));

    // Clean M0 serene-hospitality-default passes publish gate.
    assert_eq!(proj.publish_gate.hospitality_profile, SERENE_HOSPITALITY_DEFAULT_ID);
    assert!(validate_for_publish(&proj).passed);

    // M2 attested solely by probabilistic AI -> blocked from publish queue.
    proj.publish_gate = PlaceMaturityPublishGate {
        maturity_tier: PlaceMaturityTier::M2,
        confidence_score: 0.9,
        attested_solely_by_probabilistic_agent: true,
        uses_legacy_hex_color_fallback: false,
        has_m64_emf_coupling: true,
        hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
        license_attribution: PlacePcPaydownAttribution::default(),
    };
    let job_ai = PlacePublishJob::queue(&proj, PublishTarget::WebizenHostQcdn);
    assert!(!job_ai.validation.passed);
    assert_eq!(job_ai.stage, PublishStage::DraftLocal);

    // M3 with legacy HEX fallback -> blocked.
    proj.publish_gate.maturity_tier = PlaceMaturityTier::M3;
    proj.publish_gate.attested_solely_by_probabilistic_agent = false;
    proj.publish_gate.uses_legacy_hex_color_fallback = true;
    assert!(!validate_for_publish(&proj).passed);

    // M3 without .m64/.emf coupling -> blocked.
    proj.publish_gate.uses_legacy_hex_color_fallback = false;
    proj.publish_gate.has_m64_emf_coupling = false;
    assert!(!validate_for_publish(&proj).passed);

    // PC-PAYDOWN violation -> blocked.
    proj.publish_gate.has_m64_emf_coupling = true;
    proj.publish_gate.license_attribution.perpetual_fees_prohibited = false;
    assert!(!validate_for_publish(&proj).passed);

    // Clean M3 + valid PC-PAYDOWN + valid bark preset + valid cohort -> passes!
    proj.publish_gate.license_attribution.perpetual_fees_prohibited = true;
    let inst_id = proj.instances[0].instance_id.clone();
    proj.set_instance_material_spec(
        &inst_id,
        PlaceMaterialPhysicalSpec::from_preset(PlaceMaterialPresetKind::EucalyptBark),
    )
    .unwrap();
    proj.add_instance_cohort(
        &inst_id,
        StructuralCohortSummary {
            cohort_id: 2,
            diameter_min_m: 0.02,
            diameter_max_m: 0.08,
            matter_id: 1,
            flexural_rigidity_ei: 310.0,
        },
    )
    .unwrap();
    let job_ok = PlacePublishJob::queue(&proj, PublishTarget::WebizenHostQcdn);
    assert!(job_ok.validation.passed);
    assert_eq!(job_ok.stage, PublishStage::QueuedForSynthSeal);

    // Mis-tagging living biosphere taxon as EngineeredTwin -> blocked!
    proj.instances[0].entity_class = PlaceEntityClass::EngineeredTwin;
    assert!(!validate_for_publish(&proj).passed);
}

#[test]
fn legacy_place_manifold_json_deserializes_with_v19_serde_defaults() {
    let place = starter_places().into_iter().next().unwrap();
    let mut proj = PlaceManifoldProject::new(place);
    proj.add_discovered_asset(&sample_biosphere_asset());

    let mut val = serde_json::to_value(&proj).unwrap();
    let obj = val.as_object_mut().unwrap();
    obj.remove("entity_class");
    obj.remove("publish_gate");
    obj.remove("micro_lens_scale_range");
    let inst_obj = obj["instances"][0].as_object_mut().unwrap();
    inst_obj.remove("entity_class");
    inst_obj.remove("material_spec");
    inst_obj.remove("micro_lens_scale_range");
    inst_obj.remove("cohorts");

    let reloaded: PlaceManifoldProject = serde_json::from_value(val).unwrap();
    assert_eq!(reloaded.entity_class, PlaceEntityClass::CharacterizedPlaceStep);
    assert_eq!(reloaded.publish_gate.hospitality_profile, SERENE_HOSPITALITY_DEFAULT_ID);
    assert!(reloaded.micro_lens_scale_range.covers_landscape_to_cellular_uplift());
    assert_eq!(reloaded.instances[0].entity_class, PlaceEntityClass::CharacterizedFormStemE);
}

#[test]
fn publish_catches_biosphere_tags_at_any_index_and_yaml_escapes_special_chars() {
    let mut place = starter_places().into_iter().next().unwrap();
    place.name = "Cotter \"Bend\"\\Pavilion\nNorth\rWing".to_string();
    place.region = "ACT\\Australia\n\"Commons\"".to_string();
    let mut proj = PlaceManifoldProject::new(place);
    proj.local_save_dir = Some(PathBuf::from("/tmp/mock-place-saved"));

    let poiesis_asset = DiscoveredAsset {
        slug: "pavilion-bench".to_string(),
        display_name: "Pavilion Bench".to_string(),
        repo_name: "poiesis".to_string(),
        category: "Made-World Things & Places".to_string(),
        directory: PathBuf::from("/tmp/poiesis/pavilion-bench"),
        primary_artifact: Some(PathBuf::from("/tmp/poiesis/pavilion-bench/bench.10d")),
        formats: vec![AssetFormat::Holo10d],
        has_manifest_q42: true,
        asset_uri: "qualia://assets/poiesis/pavilion-bench".to_string(),
    };
    proj.add_discovered_asset(&poiesis_asset);
    assert_eq!(proj.instances[0].entity_class, PlaceEntityClass::EngineeredTwin);
    assert!(validate_for_publish(&proj).passed);

    // Living-biosphere tag at index 0 (not index 1) on an EngineeredTwin fails closed.
    proj.instances[0].overrides.tags = vec!["biosphere".to_string(), "made-world".to_string()];
    assert!(!validate_for_publish(&proj).passed);

    // Living-biosphere tag at index 2 (not index 1) on an EngineeredTwin also fails closed.
    proj.instances[0].overrides.tags = vec![
        "poiesis".to_string(),
        "made-world".to_string(),
        "flora".to_string(),
    ];
    assert!(!validate_for_publish(&proj).passed);

    // YAML manifest escapes backslash, quote, newline, and carriage return cleanly.
    proj.instances[0].overrides.tags = vec!["poiesis".to_string(), "made-world".to_string()];
    proj.instances[0].asset_uri = "qualia://assets/poiesis/bench\"1\\v2\nline".to_string();
    let yaml = proj.render_q42_yaml_manifest();
    assert!(yaml.contains(r#"name: "Cotter \"Bend\"\\Pavilion\nNorth\rWing""#));
    assert!(yaml.contains(r#"region: "ACT\\Australia\n\"Commons\"""#));
    assert!(yaml.contains(r#"aref: "qualia://assets/poiesis/bench\"1\\v2\nline""#));
}
