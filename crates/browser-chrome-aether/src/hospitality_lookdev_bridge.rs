// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Pure mapping bridges between `browser-core` state and `aether::hospitality_lens` tokens.

use aether::hospitality_lens::{
    AssistiveMicroLensScale, CommonsMaturityBadgeSpec, CommonsMaturityLevel, FaunaSensoriumTag,
    HardwareTierPreviewTag, LiveLookDevRevision, PcPaydownPolicyBadge, PresentationLensKind,
    SourceWhisperToken, validate_maturity_admission,
};
use browser_core::{
    CommonsMaturityTier, DisplayRigSummary, EpistemicBadge, FaunaSensoriumProfile,
    HardwareTierEmulator, LookDevSessionState, PresentationLens, SourceWhisperState,
};

/// Maps `browser_core::PresentationLens` into Aether's `PresentationLensBar` props.
pub fn to_aether_lens(lens: PresentationLens) -> (PresentationLensKind, Option<AssistiveMicroLensScale>) {
    match lens {
        PresentationLens::SpatialLens { micro_lens_scale_m, .. } => {
            let clamped = micro_lens_scale_m.clamp(
                AssistiveMicroLensScale::MIN_SCALE_M,
                AssistiveMicroLensScale::MAX_SCALE_M,
            );
            (
                PresentationLensKind::SpatialLens,
                AssistiveMicroLensScale::try_new(clamped).ok(),
            )
        }
        PresentationLens::PageLens => (PresentationLensKind::PageLens, None),
        PresentationLens::MapLens => (PresentationLensKind::MapLens, None),
    }
}

/// Converts an Aether `PresentationLensKind` back into `browser_core::PresentationLens`.
pub fn from_aether_lens(kind: PresentationLensKind, current_scale_m: f64) -> PresentationLens {
    match kind {
        PresentationLensKind::SpatialLens => PresentationLens::SpatialLens {
            micro_lens_active: current_scale_m < 1.0,
            micro_lens_scale_m: if current_scale_m.is_finite() && current_scale_m > 0.0 {
                current_scale_m
            } else {
                1.0
            },
        },
        PresentationLensKind::PageLens => PresentationLens::PageLens,
        PresentationLensKind::MapLens => PresentationLens::MapLens,
    }
}

/// Maps `browser_core::CommonsMaturityTier` to Aether's `CommonsMaturityLevel`.
pub const fn to_aether_maturity_level(tier: CommonsMaturityTier) -> CommonsMaturityLevel {
    match tier {
        CommonsMaturityTier::M0 => CommonsMaturityLevel::M0,
        CommonsMaturityTier::M1 => CommonsMaturityLevel::M1,
        CommonsMaturityTier::M2 => CommonsMaturityLevel::M2,
        CommonsMaturityTier::M3 => CommonsMaturityLevel::M3,
    }
}

/// Maps `browser_core::EpistemicBadge` to Aether's `CommonsMaturityBadgeSpec`,
/// clamping any unverified `M2`/`M3` claim down to `M1` fail-closed.
pub fn to_aether_maturity_spec(badge: &EpistemicBadge) -> CommonsMaturityBadgeSpec {
    let requested = to_aether_maturity_level(badge.tier);
    let admitted = match validate_maturity_admission(
        requested,
        badge.attested_solely_by_probabilistic_agent,
        badge.uses_legacy_hex_color_fallback,
    ) {
        Ok(level) if level >= CommonsMaturityLevel::M2 && !badge.has_m64_emf_coupling => {
            CommonsMaturityLevel::M1
        }
        Ok(level) => level,
        Err(_) => CommonsMaturityLevel::M1,
    };
    CommonsMaturityBadgeSpec::from_level(admitted, badge.confidence_score)
}

/// Maps `browser_core::HardwareTierEmulator` to Aether's `HardwareTierPreviewTag`.
pub const fn to_aether_hardware_tier(tier: HardwareTierEmulator) -> HardwareTierPreviewTag {
    match tier {
        HardwareTierEmulator::H0Phone => HardwareTierPreviewTag::H0Phone,
        HardwareTierEmulator::H1Mobile => HardwareTierPreviewTag::H1Mobile,
        HardwareTierEmulator::H3Desktop => HardwareTierPreviewTag::H3Desktop,
        HardwareTierEmulator::H5Cinema => HardwareTierPreviewTag::H5Cinema,
        HardwareTierEmulator::H6MultiDisplay(_) => HardwareTierPreviewTag::H6MultiDisplay,
    }
}

/// Converts Aether's `HardwareTierPreviewTag` back into `browser_core::HardwareTierEmulator`,
/// preserving the user's topology-agnostic multi-display rig summary on `H6MultiDisplay`.
pub const fn from_aether_hardware_tier(
    tag: HardwareTierPreviewTag,
    current_rig: DisplayRigSummary,
) -> HardwareTierEmulator {
    match tag {
        HardwareTierPreviewTag::H0Phone => HardwareTierEmulator::H0Phone,
        HardwareTierPreviewTag::H1Mobile => HardwareTierEmulator::H1Mobile,
        HardwareTierPreviewTag::H3Desktop => HardwareTierEmulator::H3Desktop,
        HardwareTierPreviewTag::H5Cinema => HardwareTierEmulator::H5Cinema,
        HardwareTierPreviewTag::H6MultiDisplay => HardwareTierEmulator::H6MultiDisplay(current_rig),
    }
}

/// Maps `browser_core::FaunaSensoriumProfile` to Aether's `FaunaSensoriumTag`.
pub const fn to_aether_fauna_sensorium(profile: FaunaSensoriumProfile) -> FaunaSensoriumTag {
    match profile {
        FaunaSensoriumProfile::HumanTrichromatic => FaunaSensoriumTag::HumanTrichromatic,
        FaunaSensoriumProfile::PollinatorAvianUv300_400nm => {
            FaunaSensoriumTag::PollinatorAvianUv300_400nm
        }
        FaunaSensoriumProfile::ThermalLwir8_14um => FaunaSensoriumTag::ThermalLwir8_14um,
        FaunaSensoriumProfile::StokesPolarization => FaunaSensoriumTag::StokesPolarization,
        FaunaSensoriumProfile::GeomagneticInclination => FaunaSensoriumTag::GeomagneticInclination,
    }
}

/// Converts Aether's `FaunaSensoriumTag` back into `browser_core::FaunaSensoriumProfile`.
pub const fn from_aether_fauna_sensorium(tag: FaunaSensoriumTag) -> FaunaSensoriumProfile {
    match tag {
        FaunaSensoriumTag::HumanTrichromatic => FaunaSensoriumProfile::HumanTrichromatic,
        FaunaSensoriumTag::PollinatorAvianUv300_400nm => {
            FaunaSensoriumProfile::PollinatorAvianUv300_400nm
        }
        FaunaSensoriumTag::ThermalLwir8_14um => FaunaSensoriumProfile::ThermalLwir8_14um,
        FaunaSensoriumTag::StokesPolarization => FaunaSensoriumProfile::StokesPolarization,
        FaunaSensoriumTag::GeomagneticInclination => FaunaSensoriumProfile::GeomagneticInclination,
    }
}

/// Builds Aether's `LiveLookDevRevision` snapshot from `browser_core` tab state.
pub fn to_aether_live_lookdev_revision(
    lens: PresentationLens,
    lookdev: &LookDevSessionState,
) -> LiveLookDevRevision {
    let (active_lens, micro) = to_aether_lens(lens);
    LiveLookDevRevision {
        revision: lookdev.revision,
        requires_rebuild: false,
        hardware_tier: to_aether_hardware_tier(lookdev.hardware_tier),
        fauna_sensorium: to_aether_fauna_sensorium(lookdev.fauna_sensorium),
        assistive_cross_spectrum_overlay: lookdev.assistive_cross_spectrum_overlay,
        active_lens,
        micro_scale: micro.unwrap_or_default(),
    }
}

/// Builds a validated `SourceWhisperToken` (`oa:Annotation -> did:q42` + `PC-PAYDOWN-1.0`)
/// via `SourceWhisperToken::new(...)`, falling back to a safe default token on validation error.
pub fn build_source_whisper_token(
    tab_uri: &str,
    whisper: &SourceWhisperState,
) -> SourceWhisperToken {
    let anchor = sanitize_anchor(tab_uri);
    if let Some(latest) = whisper.annotations.last() {
        let ann_uri = if latest.oa_target.starts_with("https://")
            || latest.oa_target.starts_with("urn:oa:annotation:")
            || latest.oa_target.starts_with("oa:")
        {
            latest.oa_target.clone()
        } else {
            format!("urn:oa:annotation:{anchor}")
        };
        let paydown = PcPaydownPolicyBadge {
            free_for_natural_persons: latest.attribution.free_for_natural_persons,
            discharged_to_permissive_commons: latest.attribution.discharged_to_permissive_commons,
            perpetual_fees_prohibited: latest.attribution.perpetual_fees_prohibited,
        };
        if let Ok(mut tok) = SourceWhisperToken::new(
            ann_uri,
            latest.q42_did.clone(),
            latest.prov_attributed_to.clone(),
            paydown,
        ) {
            tok.open = whisper.enabled;
            return tok;
        }
    }

    let mut fallback = SourceWhisperToken::new(
        format!("urn:oa:annotation:{anchor}"),
        format!("did:q42:{anchor}"),
        "Webizen Commons Stewardship",
        PcPaydownPolicyBadge::default(),
    )
    .expect("sanitized default SourceWhisperToken must always validate");
    fallback.open = whisper.enabled;
    fallback
}

fn sanitize_anchor(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "local-place".to_string()
    } else {
        trimmed.to_string()
    }
}
