// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Unit tests for `browser-chrome-aether`'s Multi-Lens, Look-Dev, Maturity, and Source Whisper bridges.

use aether::hospitality_lens::{
    AssistiveMicroLensScale, CommonsMaturityLevel, FaunaSensoriumTag, HardwareTierPreviewTag,
    PresentationLensKind, SereneHospitalityTokens,
};
use browser_core::{
    CommonsMaturityTier, DisplayRigSummary, EpistemicBadge, FaunaSensoriumProfile,
    LookDevLiveDelta, LookDevSessionState, PcPaydownAttribution, PresentationLens,
    SourceWhisperAnnotation, SourceWhisperState, TabManager, TonemapperCurve,
};

use crate::hospitality_lookdev::{
    build_source_whisper_token, from_aether_fauna_sensorium, from_aether_hardware_tier,
    from_aether_lens, to_aether_fauna_sensorium, to_aether_hardware_tier, to_aether_lens,
    to_aether_live_lookdev_revision, to_aether_maturity_spec,
};

#[test]
fn presentation_lens_and_micro_scale_round_trip_cleanly() {
    let (kind, scale) = to_aether_lens(PresentationLens::SpatialLens {
        micro_lens_active: true,
        micro_lens_scale_m: 1.0e-3,
    });
    assert_eq!(kind, PresentationLensKind::SpatialLens);
    assert_eq!(scale.unwrap().meronymy_relation(), "hostsMicroOrganism");

    let back = from_aether_lens(kind, 1.0e-6);
    assert_eq!(
        back,
        PresentationLens::SpatialLens {
            micro_lens_active: true,
            micro_lens_scale_m: 1.0e-6,
        }
    );
    assert_eq!(to_aether_lens(PresentationLens::PageLens), (PresentationLensKind::PageLens, None));
    assert_eq!(to_aether_lens(PresentationLens::MapLens), (PresentationLensKind::MapLens, None));
    assert_eq!(from_aether_lens(PresentationLensKind::PageLens, 1.0), PresentationLens::PageLens);
    assert_eq!(from_aether_lens(PresentationLensKind::MapLens, 1.0), PresentationLens::MapLens);
    assert!(SereneHospitalityTokens::serene_default().validate().is_ok());
}

#[test]
fn lookdev_revision_and_h6_multi_display_preserve_topology_with_zero_rebuild() {
    let mut mgr = TabManager::new();
    let id = mgr.open_tab("qualia://places/cotter-bend").unwrap();
    mgr.set_active(id);

    let rig = DisplayRigSummary::new(4, 8, 24).unwrap();
    let tier = from_aether_hardware_tier(HardwareTierPreviewTag::H6MultiDisplay, rig);
    assert_eq!(to_aether_hardware_tier(tier), HardwareTierPreviewTag::H6MultiDisplay);

    let delta = LookDevLiveDelta {
        sun_azimuth_deg: Some(135.0),
        exposure_ev: Some(0.5),
        tonemapper: Some(TonemapperCurve::Aces),
        hardware_tier: Some(tier),
        fauna_sensorium: Some(from_aether_fauna_sensorium(
            FaunaSensoriumTag::PollinatorAvianUv300_400nm,
        )),
        assistive_cross_spectrum_overlay: Some(true),
        ..Default::default()
    };
    let (snap, receipt) = mgr.apply_tab_lookdev_delta(id, &delta).unwrap();
    assert!(!receipt.requires_rebuild);
    assert!(receipt.revision >= 1);

    let session = snap.lookdev_session.unwrap();
    assert_eq!(session.hardware_tier.display_rig_summary().display_count, 24);
    assert_eq!(
        to_aether_fauna_sensorium(session.fauna_sensorium),
        FaunaSensoriumTag::PollinatorAvianUv300_400nm
    );

    let rev = to_aether_live_lookdev_revision(snap.presentation_lens, &session);
    assert!(!rev.requires_rebuild);
    assert_eq!(rev.revision, session.revision);
    assert_eq!(rev.hardware_tier, HardwareTierPreviewTag::H6MultiDisplay);
    assert!(rev.assistive_cross_spectrum_overlay);
    assert_eq!(rev.micro_scale, AssistiveMicroLensScale::default());
}

#[test]
fn maturity_badge_and_opt_in_source_whisper_token_validate_cleanly() {
    let badge = EpistemicBadge {
        tier: CommonsMaturityTier::M3,
        confidence_score: 0.94,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
        has_m64_emf_coupling: true,
    };
    let spec = to_aether_maturity_spec(&badge);
    assert_eq!(spec.level, CommonsMaturityLevel::M3);
    assert_eq!(spec.confidence_pct, 94);

    let mut whisper = SourceWhisperState::default();
    let default_tok = build_source_whisper_token("qualia://places/cotter-bend", &whisper);
    assert!(!default_tok.open, "serene-hospitality-default starts Source Whisper closed");
    assert!(default_tok.validate().is_ok());

    whisper
        .push_annotation(SourceWhisperAnnotation {
            oa_target: "urn:oa:annotation:cotter-eucalypt-01".to_string(),
            q42_did: "did:q42:zQmCotterEucalyptM3".to_string(),
            prov_attributed_to: "https://pod.civics.au/botanist/profile/card#me".to_string(),
            summary: "Calibrated spectral bark".to_string(),
            attribution: PcPaydownAttribution {
                free_for_natural_persons: true,
                discharged_to_permissive_commons: true,
                perpetual_fees_prohibited: true,
            },
        })
        .unwrap();
    whisper.set_enabled(true);
    let open_tok = build_source_whisper_token("qualia://places/cotter-bend", &whisper);
    assert!(open_tok.open);
    assert!(open_tok.paydown.discharged_to_permissive_commons);
    assert!(open_tok.validate().is_ok());

    // Verify default LookDevSessionState maps cleanly without panics.
    let _ = to_aether_live_lookdev_revision(
        PresentationLens::PageLens,
        &LookDevSessionState::default(),
    );
    assert_eq!(
        from_aether_fauna_sensorium(to_aether_fauna_sensorium(
            FaunaSensoriumProfile::ThermalLwir8_14um
        )),
        FaunaSensoriumProfile::ThermalLwir8_14um
    );
}

#[test]
fn blocked_m2_m3_claims_clamp_fail_closed_to_m1_and_invalid_whisper_falls_back() {
    // M3 attested solely by probabilistic agent must clamp to M1.
    let ai_m3 = EpistemicBadge {
        tier: CommonsMaturityTier::M3,
        confidence_score: 0.91,
        attested_solely_by_probabilistic_agent: true,
        uses_legacy_hex_color_fallback: false,
        has_m64_emf_coupling: true,
    };
    assert_eq!(to_aether_maturity_spec(&ai_m3).level, CommonsMaturityLevel::M1);

    // M2 relying on legacy HEX/sRGB fallback must clamp to M1.
    let hex_m2 = EpistemicBadge {
        tier: CommonsMaturityTier::M2,
        confidence_score: 0.88,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: true,
        has_m64_emf_coupling: true,
    };
    assert_eq!(to_aether_maturity_spec(&hex_m2).level, CommonsMaturityLevel::M1);

    // M3 missing .m64/.emf constitutive coupling must clamp to M1.
    let blind_m3 = EpistemicBadge {
        tier: CommonsMaturityTier::M3,
        confidence_score: 0.95,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
        has_m64_emf_coupling: false,
    };
    assert_eq!(to_aether_maturity_spec(&blind_m3).level, CommonsMaturityLevel::M1);

    // Malformed SourceWhisperAnnotation (non-did:q42 or invalid PC-PAYDOWN-1.0) falls back to validated default.
    let malformed_whisper = SourceWhisperState {
        enabled: true,
        annotations: vec![SourceWhisperAnnotation {
            oa_target: "urn:oa:annotation:bad".to_string(),
            q42_did: "not-a-q42-did".to_string(),
            prov_attributed_to: "".to_string(),
            summary: "malformed".to_string(),
            attribution: PcPaydownAttribution {
                free_for_natural_persons: false,
                discharged_to_permissive_commons: false,
                perpetual_fees_prohibited: false,
            },
        }],
    };
    let safe_tok = build_source_whisper_token("qualia://places/cotter-bend", &malformed_whisper);
    assert!(safe_tok.validate().is_ok());
    assert!(safe_tok.open);
    assert!(safe_tok.q42_did_anchor.starts_with("did:q42:"));
}
