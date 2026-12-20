// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed tests for `LegacyViewportIsolationBoundary` and `HardingFlashSafetyMonitor`.

use crate::isolation_and_safety::{
    AdmittedLegacyTarget, HardingFlashSafetyMonitor, HardingFrameDecision,
    LegacyViewportIsolationBoundary, PrivilegedEcosystemCapability, ViewportIsolationError,
};

fn solid_rgba(luma: u8, pixels: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(pixels * 4);
    for _ in 0..pixels {
        buf.extend_from_slice(&[luma, luma, luma, 255]);
    }
    buf
}

#[test]
fn admits_traditional_web_and_rejects_native_targets_fail_closed() {
    assert_eq!(
        LegacyViewportIsolationBoundary::admit_target_url("https://example.org/page"),
        Ok(AdmittedLegacyTarget::Https)
    );
    assert_eq!(
        LegacyViewportIsolationBoundary::admit_target_url("http://info.cern.ch/"),
        Ok(AdmittedLegacyTarget::Http)
    );
    assert_eq!(
        LegacyViewportIsolationBoundary::admit_target_url("about:blank"),
        Ok(AdmittedLegacyTarget::AboutBlank)
    );
    assert_eq!(
        LegacyViewportIsolationBoundary::admit_target_url("data:text/html;charset=utf-8,<h1>Hi</h1>"),
        Ok(AdmittedLegacyTarget::SafeDataUri)
    );

    for native in [
        "qualia://places/cotter-bend",
        "webizen://home",
        "sanctuary://qap/staging/collected",
        "solid://alice.pod/profile#me",
        "https://cdn.example.org/forms/eucalypt.10d",
        "https://cdn.example.org/chronicles/river.hmc?lod=2",
        "https://cdn.example.org/vault/ontology.q42#top",
        "https://cdn.example.org/apps/poet.qap",
        "https://cdn.example.org/scripts/boot.vibe",
    ] {
        assert!(
            matches!(
                LegacyViewportIsolationBoundary::admit_target_url(native),
                Err(ViewportIsolationError::NativeTargetMustNotDowngrade { .. })
            ),
            "expected NativeTargetMustNotDowngrade for {native}"
        );
    }

    assert!(matches!(
        LegacyViewportIsolationBoundary::admit_target_url("data:image/svg+xml,<svg/>"),
        Err(ViewportIsolationError::UnsafeDataMediaType { .. })
    ));
    assert!(matches!(
        LegacyViewportIsolationBoundary::admit_target_url("javascript:alert(1)"),
        Err(ViewportIsolationError::UnsupportedOrEmptyScheme { .. })
    ));
}

#[test]
fn denies_all_privileged_ecosystem_capabilities() {
    assert!(LegacyViewportIsolationBoundary::assert_no_privileged_bindings(&[]).is_ok());
    for cap in [
        PrivilegedEcosystemCapability::QualiaDbQ42VaultHandle,
        PrivilegedEcosystemCapability::VibeScriptHostBridge,
        PrivilegedEcosystemCapability::LookDevStudioSession,
        PrivilegedEcosystemCapability::AssistiveMicroLensStreaming,
        PrivilegedEcosystemCapability::PersonalisationGraphRail,
        PrivilegedEcosystemCapability::SocialWebIdentityRail,
        PrivilegedEcosystemCapability::SourceWhisperPublish,
    ] {
        assert_eq!(
            LegacyViewportIsolationBoundary::enforce_capability_denied(cap),
            Err(ViewportIsolationError::PrivilegedCapabilityForbidden { capability: cap })
        );
        assert_eq!(
            LegacyViewportIsolationBoundary::assert_no_privileged_bindings(&[cap]),
            Err(ViewportIsolationError::PrivilegedCapabilityForbidden { capability: cap })
        );
    }
}

#[test]
fn harding_monitor_passes_steady_frames_and_attenuates_over_3hz_strobe() {
    let mut monitor = HardingFlashSafetyMonitor::new();
    let steady = solid_rgba(128, 16);
    for i in 0..20 {
        assert_eq!(
            monitor.evaluate_rgba8_frame(&steady, i * 50),
            HardingFrameDecision::PassThrough
        );
    }
    assert_eq!(monitor.telemetry().attenuated_frames_total, 0);

    // Rapid 5 Hz alternating black/white strobe (100 ms per half-cycle) must attenuate once > 4 transitions/s.
    let black = solid_rgba(0, 16);
    let white = solid_rgba(255, 16);
    let mut attenuated_seen = false;
    for step in 0..8 {
        let frame = if step % 2 == 0 { &black } else { &white };
        let decision = monitor.evaluate_rgba8_frame(frame, 2_000 + step * 100);
        if let HardingFrameDecision::AttenuateLuminanceDelta { clamp_factor } = decision {
            assert!(clamp_factor > 0.0 && clamp_factor <= 0.5);
            let mut damped = frame.clone();
            HardingFlashSafetyMonitor::attenuate_rgba8_in_place(Some(&black), &mut damped, clamp_factor);
            assert!(HardingFlashSafetyMonitor::compute_rgba8_mean_luminance(&damped) < 0.15);
            attenuated_seen = true;
        }
    }
    assert!(attenuated_seen, "5 Hz strobe must trigger Harding luminance attenuation");
    assert!(monitor.telemetry().attenuated_frames_total >= 1);
    assert!(monitor.telemetry().estimated_flash_hz >= 2.5);

    // After > 1 s of calm frames, rolling window clears and PassThrough resumes.
    assert_eq!(
        monitor.evaluate_rgba8_frame(&steady, 4_500),
        HardingFrameDecision::PassThrough
    );
}
