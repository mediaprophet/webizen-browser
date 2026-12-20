// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed tests for `SanctuaryQuarantineManager`, dual-stack isolation,
//! least-privilege capability grants, `PC-PAYDOWN-1.0` ODRL validation, and
//! `M0-M3` maturity gates.

use std::collections::BTreeSet;

use browser_core::{
    CommonsMaturityTier, EpistemicBadge, FaunaSensoriumProfile, HardwareTierEmulator,
    LookDevLiveDelta, MICRO_LENS_CELLULAR_SCALE_M, PcPaydownAttribution, PresentationLens,
    SourceWhisperAnnotation, TabManager,
};

use crate::{
    BROWSER_EXT_ABI_VERSION, CapabilityScope, ExtHostError, ExtensionDomain,
    ExtensionModuleManifest, ModuleLifecycleState, NativeSurfaceRequest, NativeSurfaceResponse,
    QecpKeypair, SanctuaryQuarantineManager, UiSlot, build_signed_extension_qap,
};

fn studio_caps() -> BTreeSet<CapabilityScope> {
    BTreeSet::from([
        CapabilityScope::ReadEpistemicDiagnostics,
        CapabilityScope::PublishSourceWhisper,
        CapabilityScope::ProposeLookDevDelta,
        CapabilityScope::RequestPresentationLensSwitch,
    ])
}

fn collect_studio_qap(
    mgr: &mut SanctuaryQuarantineManager,
    keys: &QecpKeypair,
    version: &str,
    caps: BTreeSet<CapabilityScope>,
) -> ExtensionModuleManifest {
    let manifest = ExtensionModuleManifest {
        module_id: "org.webizen.lookdev.studio".to_string(),
        version: version.to_string(),
        abi_version: BROWSER_EXT_ABI_VERSION,
        domain: ExtensionDomain::LookDevStudio,
        display_name: "Spatial Lens Look-Dev Studio".to_string(),
        description: "Zero-rebuild Look-Dev, Source Whisper, and M0-M3 diagnostics".to_string(),
        requested_capabilities: caps,
        ui_slots: vec![UiSlot::LookDevDrawer, UiSlot::SourceWhisperOverlay],
        vibe_entrypoint: "vibe/lookdev_studio.vibe".to_string(),
        qecp_verified: false,
    };
    let qap =
        build_signed_extension_qap(&manifest, "let s = 1;\n", keys, "did:qi:zAuthor").unwrap();
    mgr.collect_signed_qap_bytes(&qap, Some(keys.public_key()))
        .unwrap()
}

fn valid_whisper(target: &str) -> SourceWhisperAnnotation {
    SourceWhisperAnnotation {
        oa_target: target.to_string(),
        q42_did: "did:q42:zQmCotterGranite01".to_string(),
        prov_attributed_to: "did:qi:zNaturalPersonGeologist".to_string(),
        summary: "Calibrated riparian granite .m64/.emf record".to_string(),
        attribution: PcPaydownAttribution {
            free_for_natural_persons: true,
            discharged_to_permissive_commons: true,
            perpetual_fees_prohibited: true,
        },
    }
}

#[test]
fn quarantine_blocks_unactivated_disabled_and_ungranted_modules_fail_closed() {
    let keys = QecpKeypair::generate().unwrap();
    let mut mgr = SanctuaryQuarantineManager::new();
    let staged = collect_studio_qap(&mut mgr, &keys, "1.0.0", studio_caps());
    let mut tabs = TabManager::new();
    let native = tabs.open_tab("qualia://places/cotter-bend").unwrap();

    for req in [
        NativeSurfaceRequest::ReadEpistemicDiagnostics { tab_id: native },
        NativeSurfaceRequest::PublishSourceWhisper {
            tab_id: native,
            annotation: valid_whisper("qualia://places/cotter-bend#rock"),
            epistemic_badge: None,
        },
        NativeSurfaceRequest::ProposeLookDevDelta {
            tab_id: native,
            delta: LookDevLiveDelta::default(),
        },
        NativeSurfaceRequest::RequestPresentationLensSwitch {
            tab_id: native,
            lens: PresentationLens::MapLens,
        },
    ] {
        assert!(matches!(
            mgr.dispatch_native_surface_request(&mut tabs, &staged.module_id, &req),
            Err(ExtHostError::ExtensionNotActivated {
                state: ModuleLifecycleState::Quarantined,
                ..
            })
        ));
    }

    // Least privilege: activating a read-only manifest with a superset still denies Look-Dev.
    let ro_caps = BTreeSet::from([CapabilityScope::ReadEpistemicDiagnostics]);
    let ro = collect_studio_qap(&mut mgr, &keys, "1.1.0", ro_caps);
    mgr.activate_module(&ro.module_id, studio_caps()).unwrap();
    assert!(matches!(
        mgr.dispatch_native_surface_request(
            &mut tabs,
            &ro.module_id,
            &NativeSurfaceRequest::ProposeLookDevDelta {
                tab_id: native,
                delta: LookDevLiveDelta::default(),
            }
        ),
        Err(ExtHostError::CapabilityDenied(
            CapabilityScope::ProposeLookDevDelta
        ))
    ));

    // Disabling revokes invocation immediately.
    mgr.disable_module(&ro.module_id).unwrap();
    assert!(matches!(
        mgr.dispatch_native_surface_request(
            &mut tabs,
            &ro.module_id,
            &NativeSurfaceRequest::ReadEpistemicDiagnostics { tab_id: native }
        ),
        Err(ExtHostError::ExtensionNotActivated {
            state: ModuleLifecycleState::Disabled,
            ..
        })
    ));
}

#[test]
fn legacy_http_tabs_are_denied_all_native_extension_capabilities() {
    let keys = QecpKeypair::generate().unwrap();
    let mut mgr = SanctuaryQuarantineManager::new();
    let staged = collect_studio_qap(&mut mgr, &keys, "1.0.0", studio_caps());
    mgr.activate_module(&staged.module_id, studio_caps()).unwrap();

    let mut tabs = TabManager::new();
    let https_tab = tabs.open_tab("https://example.org").unwrap();
    let http_tab = tabs.open_tab("http://example.invalid").unwrap();

    for tab_id in [https_tab, http_tab] {
        for req in [
            NativeSurfaceRequest::ReadEpistemicDiagnostics { tab_id },
            NativeSurfaceRequest::PublishSourceWhisper {
                tab_id,
                annotation: valid_whisper("https://example.org#p1"),
                epistemic_badge: None,
            },
            NativeSurfaceRequest::ProposeLookDevDelta {
                tab_id,
                delta: LookDevLiveDelta {
                    exposure_ev: Some(0.5),
                    ..Default::default()
                },
            },
            NativeSurfaceRequest::RequestPresentationLensSwitch {
                tab_id,
                lens: PresentationLens::PageLens,
            },
            NativeSurfaceRequest::RequestAssistiveMicroLensUplift {
                tab_id,
                target_scale_m: MICRO_LENS_CELLULAR_SCALE_M,
                blend_t: 1.0,
            },
        ] {
            assert!(matches!(
                mgr.dispatch_native_surface_request(&mut tabs, &staged.module_id, &req),
                Err(ExtHostError::LegacyWebIsolationViolation { .. })
            ));
        }
    }
}

#[test]
fn enforces_odrl_pc_paydown_maturity_gate_and_end_to_end_native_dispatch() {
    let keys = QecpKeypair::generate().unwrap();
    let mut mgr = SanctuaryQuarantineManager::new();
    let staged = collect_studio_qap(&mut mgr, &keys, "1.0.0", studio_caps());
    mgr.activate_module(&staged.module_id, studio_caps()).unwrap();

    let mut tabs = TabManager::new();
    let native = tabs.open_tab("qualia://places/cotter-bend").unwrap();

    // Fail-closed: PC-PAYDOWN violation and AI-only M2 / HEX M3 rejected without mutation.
    let mut bad_odrl = valid_whisper("qualia://places/cotter-bend#bad");
    bad_odrl.attribution.perpetual_fees_prohibited = false;
    assert!(matches!(
        mgr.dispatch_native_surface_request(
            &mut tabs,
            &staged.module_id,
            &NativeSurfaceRequest::PublishSourceWhisper {
                tab_id: native,
                annotation: bad_odrl,
                epistemic_badge: None,
            }
        ),
        Err(ExtHostError::EpistemicValidationFailed(_))
    ));
    for bad_badge in [
        EpistemicBadge {
            tier: CommonsMaturityTier::M2,
            confidence_score: 0.9,
            attested_solely_by_probabilistic_agent: true,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: true,
        },
        EpistemicBadge {
            tier: CommonsMaturityTier::M3,
            confidence_score: 0.95,
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: true,
            has_m64_emf_coupling: true,
        },
    ] {
        assert!(matches!(
            mgr.dispatch_native_surface_request(
                &mut tabs,
                &staged.module_id,
                &NativeSurfaceRequest::PublishSourceWhisper {
                    tab_id: native,
                    annotation: valid_whisper("qualia://places/cotter-bend#blocked"),
                    epistemic_badge: Some(bad_badge),
                }
            ),
            Err(ExtHostError::MaturityGateRejected { .. })
        ));
    }
    assert!(
        tabs.active_snapshot()
            .unwrap()
            .source_whisper
            .annotations
            .is_empty()
    );

    // Verified M3 + PC-PAYDOWN-1.0 publishes cleanly (JSON round-trip + opt-in whisper).
    let m3 = EpistemicBadge {
        tier: CommonsMaturityTier::M3,
        confidence_score: 0.98,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
        has_m64_emf_coupling: true,
    };
    let pub_req = NativeSurfaceRequest::PublishSourceWhisper {
        tab_id: native,
        annotation: valid_whisper("qualia://places/cotter-bend#granite"),
        epistemic_badge: Some(m3),
    };
    let decoded: NativeSurfaceRequest =
        serde_json::from_str(&serde_json::to_string(&pub_req).unwrap()).unwrap();
    assert_eq!(decoded, pub_req);
    let resp = mgr
        .dispatch_native_surface_request(&mut tabs, &staged.module_id, &decoded)
        .unwrap();
    assert!(matches!(
        resp,
        NativeSurfaceResponse::SourceWhisperPublished {
            annotation_count: 1,
            source_whisper_enabled: false,
            ref diagnostics,
            ..
        } if diagnostics.is_empty()
    ));

    // Zero-rebuild Look-Dev delta & Assistive Micro Lens uplift succeed on native tab.
    let lookdev_resp = mgr
        .dispatch_native_surface_request(
            &mut tabs,
            &staged.module_id,
            &NativeSurfaceRequest::ProposeLookDevDelta {
                tab_id: native,
                delta: LookDevLiveDelta {
                    fauna_sensorium: Some(FaunaSensoriumProfile::PollinatorAvianUv300_400nm),
                    hardware_tier: Some(HardwareTierEmulator::h6_multi_display(2, 4, 16).unwrap()),
                    ..Default::default()
                },
            },
        )
        .unwrap();
    assert!(matches!(
        lookdev_resp,
        NativeSurfaceResponse::LookDevDeltaApplied { receipt, .. }
            if receipt.revision == 1 && !receipt.requires_rebuild
    ));

    let lens_resp = mgr
        .dispatch_native_surface_request(
            &mut tabs,
            &staged.module_id,
            &NativeSurfaceRequest::RequestAssistiveMicroLensUplift {
                tab_id: native,
                target_scale_m: MICRO_LENS_CELLULAR_SCALE_M,
                blend_t: 1.0,
            },
        )
        .unwrap();
    assert!(matches!(
        lens_resp,
        NativeSurfaceResponse::PresentationLensSwitched { ref lens_label, .. }
            if lens_label == "Assistive Micro Lens"
    ));
}
