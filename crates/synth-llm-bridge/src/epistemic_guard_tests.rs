// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed tests for `epistemic_guard`: agent disclosure, `M0-M3` anti-self-attestation,
//! v1.9 nomenclature scanning, and `#[serde(default)]` backward compatibility on `SynthAssetTask`.

use crate::{
    AgentProposalProvenance, EpistemicGuardError, HumanSpecialistAttestation,
    NomenclatureWarningKind, ProposalMaturityTier, SynthActionKind, SynthAssetTask,
    SynthLlmError, SynthLlmSession, detects_legacy_hex_swatch, scan_v19_nomenclature_warnings,
    scan_v19_nomenclature_warnings_for_repo, validate_agent_proposal_envelope,
};

fn valid_human_attestation() -> HumanSpecialistAttestation {
    HumanSpecialistAttestation {
        specialist_did: "did:qi:zNaturalPersonBotanist01".to_string(),
        qecp_signature_hex: "ab".repeat(64),
        attestation_scope: "qualia://places/cotter-bend#eucalypt-m3".to_string(),
    }
}

#[test]
fn fail_closed_envelope_blocks_stripped_disclosure_forged_human_and_ai_m2_m3() {
    // Default honest agent M0 and M1 pass.
    assert!(validate_agent_proposal_envelope(&AgentProposalProvenance::default()).is_ok());
    assert!(AgentProposalProvenance::for_agent_proposal(ProposalMaturityTier::M1, false).is_ok());

    // Stripping disclosed_agent_involvement fails closed.
    let stripped = AgentProposalProvenance {
        disclosed_agent_involvement: false,
        ..Default::default()
    };
    assert_eq!(
        validate_agent_proposal_envelope(&stripped),
        Err(EpistemicGuardError::MissingAgentDisclosure)
    );

    // Forging attested_solely_by_probabilistic_agent = false without signature fails closed.
    let forged = AgentProposalProvenance {
        attested_solely_by_probabilistic_agent: false,
        human_specialist_attestation: None,
        ..Default::default()
    };
    assert_eq!(
        validate_agent_proposal_envelope(&forged),
        Err(EpistemicGuardError::ForgedHumanAttestation)
    );

    // Probabilistic agent self-claiming M2 or M3 fails closed.
    for tier in [ProposalMaturityTier::M2, ProposalMaturityTier::M3] {
        assert_eq!(
            AgentProposalProvenance::for_agent_proposal(tier, false),
            Err(EpistemicGuardError::ProbabilisticAgentSelfAttestationBlocked(tier))
        );
    }

    // Human-attested M3 still fails closed if relying on legacy HEX/sRGB fallback.
    let hex_m3 = AgentProposalProvenance {
        disclosed_agent_involvement: true,
        attested_solely_by_probabilistic_agent: false,
        proposed_maturity_tier: ProposalMaturityTier::M3,
        uses_legacy_hex_color_fallback: true,
        human_specialist_attestation: Some(valid_human_attestation()),
    };
    assert_eq!(
        validate_agent_proposal_envelope(&hex_m3),
        Err(EpistemicGuardError::LegacyHexColorFallbackBlocksMaturity(
            ProposalMaturityTier::M3
        ))
    );

    // Valid external human specialist attestation allows M3 promotion while preserving disclosure.
    let verified_m3 = AgentProposalProvenance::default()
        .with_human_specialist_attestation(valid_human_attestation(), ProposalMaturityTier::M3)
        .expect("human-attested spectral M3 must pass");
    assert!(verified_m3.disclosed_agent_involvement);
    assert!(!verified_m3.attested_solely_by_probabilistic_agent);
}

#[test]
fn nomenclature_scanner_detects_all_prohibited_and_legacy_v19_terms() {
    let sample = format!(
        "Build a {}{} and {} for a {} {} {} using {} and {} with {} for a eucalyptus tree",
        "self-",
        ["sover", "eign"].concat(),
        ["3D ", "Asset"].concat(),
        ["3D ", "Scene"].concat(),
        ["Living ", "World"].concat(),
        ["Living ", "Form"].concat(),
        ["True", "form"].concat(),
        ["owl:", "sameAs"].concat(),
        ["digital ", "twin"].concat(),
    );
    let warnings = scan_v19_nomenclature_warnings(&sample);
    assert!(warnings.iter().any(|w| w.kind == NomenclatureWarningKind::ProhibitedHumanRightsVocabulary));
    assert!(warnings.iter().any(|w| w.kind == NomenclatureWarningKind::LegacySpatialCopy));
    assert!(warnings.iter().any(|w| w.kind == NomenclatureWarningKind::RetiredOntologyLabel));
    assert!(warnings.iter().any(|w| w.kind == NomenclatureWarningKind::ProhibitedOwlEquivalence));
    assert!(warnings.iter().any(|w| w.kind == NomenclatureWarningKind::DigitalTwinOnLivingOrganism));

    // Also flags owl:Thing and repo-context biosphere misuse.
    let owl_thing_sample = ["Entity a ", "owl:", "Thing ."].concat();
    assert!(
        scan_v19_nomenclature_warnings(&owl_thing_sample)
            .iter()
            .any(|w| w.kind == NomenclatureWarningKind::ProhibitedOwlEquivalence)
    );
    let dt_text = ["Create a ", "digital ", "twin"].concat();
    assert!(scan_v19_nomenclature_warnings_for_repo(&dt_text, Some("poiesis")).is_empty());
    assert!(
        scan_v19_nomenclature_warnings_for_repo(&dt_text, Some("eco-intent"))
            .iter()
            .any(|w| w.kind == NomenclatureWarningKind::DigitalTwinOnLivingOrganism)
    );

    assert!(detects_legacy_hex_swatch("color: #38bdf8;"));
    assert!(!detects_legacy_hex_swatch("calibrated .emf spectral reflectance"));
}

#[test]
fn session_draft_guarded_proposal_and_legacy_task_json_enforce_disclosure() {
    let mut session = SynthLlmSession::new();
    let task = session
        .draft_asset_task(
            SynthActionKind::CreateNewAsset,
            "Riparian Eucalyptus",
            "eco-intent",
            "Draft Characterized Form for Eucalyptus viminalis with calibrated .m64 bark",
        )
        .unwrap()
        .clone();
    assert!(task.provenance.disclosed_agent_involvement);
    assert!(task.provenance.attested_solely_by_probabilistic_agent);
    assert_eq!(task.provenance.proposed_maturity_tier, ProposalMaturityTier::M0);
    assert!(task.nomenclature_warnings.is_empty());
    assert!(task.generated_vibe_source.contains("qtool:disclosedAgentInvolvement"));

    // Tampering task provenance to self-claim M2 blocks produce_asset_10d fail-closed.
    let mut forged_task = task.clone();
    forged_task.provenance.proposed_maturity_tier = ProposalMaturityTier::M2;
    let tmp = std::env::temp_dir().join("webizen-wp-sota-18-forged-guard");
    let err = session.produce_asset_10d(&forged_task, &tmp).unwrap_err();
    assert!(matches!(
        err,
        SynthLlmError::EpistemicGuardViolation(
            EpistemicGuardError::ProbabilisticAgentSelfAttestationBlocked(ProposalMaturityTier::M2)
        )
    ));
    assert!(!tmp.exists(), "forged task must never write artifacts");

    // Guarded local proposal wraps output with honest provenance & warning scan.
    let proposal = session
        .generate_guarded_proposal("v1.9 assistant", "Draft Characterized Place", Some("poiesis"))
        .unwrap();
    assert!(proposal.provenance.disclosed_agent_involvement);
    assert!(proposal.provenance.attested_solely_by_probabilistic_agent);

    // Backward-compatible deserialization of legacy SynthAssetTask JSON missing provenance.
    let mut val = serde_json::to_value(&task).unwrap();
    let obj = val.as_object_mut().unwrap();
    obj.remove("provenance");
    obj.remove("nomenclature_warnings");
    let reloaded: SynthAssetTask = serde_json::from_value(val).unwrap();
    assert!(reloaded.provenance.disclosed_agent_involvement);
    assert!(reloaded.provenance.attested_solely_by_probabilistic_agent);
    assert_eq!(reloaded.provenance.proposed_maturity_tier, ProposalMaturityTier::M0);
}

#[test]
fn epistemic_guard_hardening_catches_model_view_rrggbbaa_did_whitespace_and_odd_sig() {
    // Legacy spatial copy variants trigger LegacySpatialCopy warnings.
    let legacy_model = ["Export a ", "3D ", "Model"].concat();
    let model_warnings = scan_v19_nomenclature_warnings(&legacy_model);
    assert!(
        model_warnings
            .iter()
            .any(|w| w.kind == NomenclatureWarningKind::LegacySpatialCopy)
    );
    let legacy_view = ["Open the ", "3D ", "View"].concat();
    let view_warnings = scan_v19_nomenclature_warnings(&legacy_view);
    assert!(
        view_warnings
            .iter()
            .any(|w| w.kind == NomenclatureWarningKind::LegacySpatialCopy)
    );

    // 6-digit #RRGGBB and 8-digit #RRGGBBAA swatches are detected; 7- or 9-digit hex is not.
    assert!(detects_legacy_hex_swatch("tint: #38bdf8;"));
    assert!(detects_legacy_hex_swatch("tint: #38bdf8cc;"));
    assert!(detects_legacy_hex_swatch("#AABBCCDD"));
    assert!(!detects_legacy_hex_swatch("hash #1234567"));
    assert!(!detects_legacy_hex_swatch("hash #123456789"));

    // specialist_did rejects internal or leading whitespace in suffix.
    let mut ws_did = valid_human_attestation();
    ws_did.specialist_did = "did:qi:zNatural Person01".to_string();
    assert!(matches!(
        ws_did.validate(),
        Err(EpistemicGuardError::InvalidHumanAttestation(_))
    ));
    let mut tab_did = valid_human_attestation();
    tab_did.specialist_did = "did:qi:zNatural\tPerson01".to_string();
    assert!(matches!(
        tab_did.validate(),
        Err(EpistemicGuardError::InvalidHumanAttestation(_))
    ));

    // qecp_signature_hex rejects odd-length hex strings (e.g., 65 chars).
    let mut odd_sig = valid_human_attestation();
    odd_sig.qecp_signature_hex = "a".repeat(65);
    assert!(matches!(
        odd_sig.validate(),
        Err(EpistemicGuardError::InvalidHumanAttestation(_))
    ));
}
