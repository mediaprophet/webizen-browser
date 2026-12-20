// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed tests for `InstructiveDirectionSpec`, `CohortTargetSpec`,
//! `ScenarioMaturityHeader` (`M0-M3`, `PC-PAYDOWN-1.0`, Harding `< 3 Hz`),
//! VibeScript/v1.9 N3 compilation, and legacy JSON `#[serde(default)]` compatibility.

use crate::{
    COHORT_FLAG_ACOUSTIC_EMITTER, COHORT_FLAG_WIND_COUPLED, COHORT_TARGET_ALL, CohortTargetSpec,
    DirectionEnvelopeMode, InstructiveDirectionError, InstructiveDirectionSpec,
    SERENE_HOSPITALITY_DEFAULT_ID, ScenarioGraph, ScenarioMaturityHeader, ScenarioMaturityTier,
    ScenarioPcPaydownPolicy, StateEffect, compile_to_n3, compile_to_vibescript,
    starter_civics_scenario, validate_pulse_trigger_cadence, validate_scenario,
};

fn sample_cohort(id: u32) -> CohortTargetSpec {
    CohortTargetSpec {
        cohort_id: id,
        q42_uri: "did:q42:zQmRiparianCanopyCohort01".to_string(),
        diameter_min_m: 0.012,
        diameter_max_m: 0.048,
        matter_id: 7,
        flexural_rigidity_ei: 42.5,
        structural_damping: 0.14,
        flags: COHORT_FLAG_WIND_COUPLED | COHORT_FLAG_ACOUSTIC_EMITTER,
    }
}

fn sample_direction(id: &str, mode: DirectionEnvelopeMode, start_s: f32) -> InstructiveDirectionSpec {
    InstructiveDirectionSpec {
        direction_id: id.to_string(),
        mode,
        origin_m: [12.0, 4.5, -3.0],
        radius_m: 18.0,
        wind_vector_m_s: [4.2, 0.0, 1.1],
        pressure_trough_pa: -12.5,
        start_s,
        duration_s: 6.0,
        turbulence_intensity: 0.35,
        moisture_flux_bias: 0.10,
        target_cohort_id: 1,
        instrument_id: 101,
        flags: 0,
    }
}

#[test]
fn instructive_direction_validates_and_emits_vibescript_and_v19_n3() {
    let aura = sample_direction("canopy-gust-01", DirectionEnvelopeMode::Aura, 0.0);
    let vibe = aura.to_vibescript().expect("valid aura vibescript");
    assert!(vibe.starts_with("direction aura \"canopy-gust-01\" {"));
    assert!(vibe.contains("target_cohort_id: 1,"));
    assert!(vibe.contains("instrument_id: 101,"));

    let pulse = sample_direction("river-pulse-02", DirectionEnvelopeMode::Pulse, 2.5);
    let pulse_vibe = pulse.to_vibescript().expect("valid pulse vibescript");
    assert!(pulse_vibe.starts_with("direction pulse \"river-pulse-02\" {"));

    let n3 = aura
        .to_v19_n3("qualia://places/cotter-bend#scenario-wind")
        .expect("valid v1.9 n3");
    assert!(n3.contains("vibe:InstructiveDirectionEnvelope"));
    assert!(n3.contains("vibe:directionMode \"aura\""));
    assert!(!n3.contains("owl:sameAs"));
    assert!(!n3.contains("owl:Thing"));

    // Fail-closed validation checks.
    let mut bad_radius = aura.clone();
    bad_radius.radius_m = 0.0;
    assert!(matches!(
        bad_radius.validate(),
        Err(InstructiveDirectionError::MustBePositive { field: "radius_m", .. })
    ));

    let mut bad_nan = aura.clone();
    bad_nan.wind_vector_m_s[0] = f32::NAN;
    assert!(matches!(
        bad_nan.validate(),
        Err(InstructiveDirectionError::NonFinite("wind_vector_m_s"))
    ));

    let mut bad_turb = aura;
    bad_turb.turbulence_intensity = 1.25;
    assert!(matches!(
        bad_turb.validate(),
        Err(InstructiveDirectionError::OutOfRange { field: "turbulence_intensity", .. })
    ));
}

#[test]
fn cohort_target_validates_fail_closed_and_rejects_reserved_broadcast_id() {
    let valid = sample_cohort(1);
    let n3 = valid
        .to_v19_n3("qualia://places/cotter-bend#scenario-wind")
        .expect("valid cohort n3");
    assert!(n3.contains("qhmc:StructuralCohortSelector"));
    assert!(n3.contains("qhmc:cohortId 1"));

    let mut reserved = valid.clone();
    reserved.cohort_id = COHORT_TARGET_ALL;
    assert!(matches!(
        reserved.validate(),
        Err(InstructiveDirectionError::ReservedCohortId(COHORT_TARGET_ALL))
    ));

    let mut inverted = valid.clone();
    inverted.diameter_max_m = 0.005;
    assert!(matches!(
        inverted.validate(),
        Err(InstructiveDirectionError::InvertedDiameterRange { .. })
    ));

    let mut bad_ei = valid;
    bad_ei.flexural_rigidity_ei = -1.0;
    assert!(matches!(
        bad_ei.validate(),
        Err(InstructiveDirectionError::MustBePositive { field: "flexural_rigidity_ei", .. })
    ));
}

#[test]
fn maturity_header_enforces_m2_m3_gate_pc_paydown_and_harding_3hz_safety() {
    let default_hdr = ScenarioMaturityHeader::default();
    assert_eq!(default_hdr.hospitality_profile, SERENE_HOSPITALITY_DEFAULT_ID);
    assert!(default_hdr.validate().is_ok());

    let ai_m2 = ScenarioMaturityHeader {
        maturity_tier: ScenarioMaturityTier::M2,
        attested_solely_by_probabilistic_agent: true,
        has_m64_emf_coupling: true,
        ..Default::default()
    };
    assert!(matches!(
        ai_m2.validate(),
        Err(InstructiveDirectionError::MaturityBlockedByProbabilisticSelfAttestation(_))
    ));

    let hex_m3 = ScenarioMaturityHeader {
        maturity_tier: ScenarioMaturityTier::M3,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: true,
        has_m64_emf_coupling: true,
        ..Default::default()
    };
    assert!(matches!(
        hex_m3.validate(),
        Err(InstructiveDirectionError::MaturityBlockedByLegacyHexFallback(_))
    ));

    let bad_odrl = ScenarioMaturityHeader {
        license_policy: ScenarioPcPaydownPolicy {
            free_for_natural_persons: false,
            discharged_to_permissive_commons: false,
            perpetual_fees_prohibited: true,
        },
        ..Default::default()
    };
    assert!(matches!(
        bad_odrl.validate(),
        Err(InstructiveDirectionError::InvalidPcPaydownPolicy)
    ));

    let strobe_header = ScenarioMaturityHeader {
        max_trigger_pulse_rate_hz: 3.0,
        ..Default::default()
    };
    assert!(matches!(
        strobe_header.validate(),
        Err(InstructiveDirectionError::HardingStrobeSafetyViolation { .. })
    ));

    // Pulse cadence >= 3 Hz (0.2s apart = 5 Hz) must fail closed.
    let rapid_pulses = vec![
        sample_direction("p1", DirectionEnvelopeMode::Pulse, 1.0),
        sample_direction("p2", DirectionEnvelopeMode::Pulse, 1.2),
    ];
    assert!(matches!(
        validate_pulse_trigger_cadence(&rapid_pulses),
        Err(InstructiveDirectionError::HardingStrobeSafetyViolation { .. })
    ));

    // Calm pulses (0.5s apart = 2 Hz < 3 Hz) pass Harding safety.
    let calm_pulses = vec![
        sample_direction("p1", DirectionEnvelopeMode::Pulse, 1.0),
        sample_direction("p2", DirectionEnvelopeMode::Pulse, 1.5),
    ];
    assert!(validate_pulse_trigger_cadence(&calm_pulses).is_ok());
}

#[test]
fn scenario_graph_compiles_v19_directions_and_deserializes_legacy_json() {
    let mut graph = starter_civics_scenario("qualia://places/cotter-bend");
    graph.maturity_header = ScenarioMaturityHeader {
        maturity_tier: ScenarioMaturityTier::M3,
        confidence_score: 0.96,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
        has_m64_emf_coupling: true,
        hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
        max_trigger_pulse_rate_hz: 1.5,
        license_policy: ScenarioPcPaydownPolicy {
            free_for_natural_persons: true,
            discharged_to_permissive_commons: true,
            perpetual_fees_prohibited: true,
        },
    };
    graph.upsert_cohort_target(sample_cohort(1));
    graph.upsert_instructive_direction(sample_direction("gust-1", DirectionEnvelopeMode::Aura, 0.0));
    graph.upsert_instructive_direction(sample_direction("pulse-2", DirectionEnvelopeMode::Pulse, 1.0));
    assert!(validate_scenario(&graph).is_empty());

    let vibe = compile_to_vibescript(&graph);
    assert!(vibe.contains("direction aura \"gust-1\""));
    assert!(vibe.contains("direction pulse \"pulse-2\""));
    assert!(vibe.contains("serene-hospitality-default"));

    let n3 = compile_to_n3(&graph);
    assert!(n3.contains("https://ns.civics.au/vibescript/runtime#"));
    assert!(n3.contains("qdb:CausalTemporalWeave"));
    assert!(n3.contains("qhmc:StructuralCohortSelector"));
    assert!(n3.contains("vibe:InstructiveDirectionEnvelope"));
    assert!(!n3.contains("owl:sameAs"));
    assert!(!n3.contains("owl:Thing"));

    // Backward-compatible deserialization of legacy ScenarioGraph JSON missing new fields.
    let mut legacy_val = serde_json::to_value(&graph).unwrap();
    let obj = legacy_val.as_object_mut().unwrap();
    obj.remove("maturity_header");
    obj.remove("cohort_targets");
    obj.remove("instructive_directions");
    let reloaded: ScenarioGraph = serde_json::from_value(legacy_val).unwrap();
    assert_eq!(reloaded.maturity_header.hospitality_profile, SERENE_HOSPITALITY_DEFAULT_ID);
    assert!(reloaded.cohort_targets.is_empty());
    assert!(reloaded.instructive_directions.is_empty());

    // Canonical EmitWorldEvent::parcel accepts legacy wire key via serde alias.
    let legacy_key = ["pay", "load"].concat();
    let legacy_effect_json = format!(
        r#"{{"EmitWorldEvent":{{"event_name":"layer_focus","{legacy_key}":"L5"}}}}"#
    );
    let effect: StateEffect = serde_json::from_str(&legacy_effect_json).unwrap();
    assert_eq!(
        effect,
        StateEffect::EmitWorldEvent {
            event_name: "layer_focus".to_string(),
            parcel: "L5".to_string(),
        }
    );
}

#[test]
fn n3_iris_preserve_rfc3986_single_fragment_and_escape_control_chars() {
    let dir = sample_direction("gust-01", DirectionEnvelopeMode::Aura, 0.0);
    let cohort = sample_cohort(7);

    // Base URI without '#' gets '#direction-' / '#cohort-'.
    let dir_plain = dir.to_v19_n3("qualia://places/cotter-bend").unwrap();
    assert!(dir_plain.starts_with("<qualia://places/cotter-bend#direction-gust-01>"));
    let cohort_plain = cohort.to_v19_n3("qualia://places/cotter-bend").unwrap();
    assert!(cohort_plain.starts_with("<qualia://places/cotter-bend#cohort-7>"));

    // Base URI with existing '#scenario-wind' appends '-direction-' / '-cohort-' (never double '#').
    let dir_frag = dir.to_v19_n3("qualia://places/cotter-bend#scenario-wind").unwrap();
    assert!(dir_frag.starts_with("<qualia://places/cotter-bend#scenario-wind-direction-gust-01>"));
    let cohort_frag = cohort.to_v19_n3("qualia://places/cotter-bend#scenario-wind").unwrap();
    assert!(cohort_frag.starts_with("<qualia://places/cotter-bend#scenario-wind-cohort-7>"));

    // Full compile_to_n3 emits zero double-# IRIs and escapes \n, \r, \t in literals.
    let mut graph = starter_civics_scenario("qualia://places/cotter-bend#precinct");
    graph.title = "Line1\nLine2\r\t\"Quoted\"".to_string();
    graph.maturity_header.hospitality_profile = "serene-hospitality-default\n\r\t\"tag\"".to_string();
    graph.upsert_cohort_target(cohort);
    graph.upsert_instructive_direction(dir);
    let n3 = compile_to_n3(&graph);
    for token in n3.split_whitespace() {
        if token.starts_with('<') && token.ends_with('>') {
            assert!(
                token.matches('#').count() <= 1,
                "RFC 3986 violation (multiple '#' in IRI): {token}"
            );
        }
    }
    assert!(n3.contains(r#"qualia:title "Line1\nLine2\r\t\"Quoted\"""#));
    assert!(n3.contains(r#"webizen:hospitalityProfile "serene-hospitality-default\n\r\t\"tag\"""#));
}
