// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Deterministic v1.9 Turtle/N3 (`https://ns.civics.au/*`) `.q42` personalisation
//! preference graph serializer.
//!
//! Enforces v1.9 invariants: `webizen:InformaticsFiduciary` stewardship,
//! `serene-hospitality-default`, zero `owl:sameAs` / `owl:Thing`, and strict
//! fail-closed IRI & numeric validation.

use std::fmt::{self, Write};

use browser_core::{
    FaunaSensoriumProfile, PresentationLens, TabKind, validate_micro_lens_scale,
};

use crate::{HomeSurfacePreference, PersonalisationHost};

/// Canonical v1.9 namespaces (`V1.9-V1.3-RECONCILIATION-BRIDGE.md` §1.1).
pub const NS_WEBIZEN_FIDUCIARY: &str = "https://ns.civics.au/webizen/fiduciary#";
pub const NS_QUALIADB_CORE: &str = "https://ns.civics.au/qualiadb/core#";
pub const NS_QUALIADB_RELATIONS: &str = "https://ns.civics.au/qualiadb/relations#";
pub const NS_ANVIL_HARDWARE: &str = "https://ns.civics.au/anvil/hardware#";
pub const NS_XSD: &str = "http://www.w3.org/2001/XMLSchema#";

/// Fail-closed validation errors for `.q42` v1.9 Turtle/N3 preference serialization.
#[derive(Clone, Debug, PartialEq)]
pub enum N3ExportError {
    InvalidIri(String),
    InvalidMicroLensScale(f64),
    InvalidReaderFontScale(f32),
    InvalidHardwareTier(String),
}

impl fmt::Display for N3ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIri(iri) => write!(f, "invalid IRI for v1.9 Turtle/N3 export: '{iri}'"),
            Self::InvalidMicroLensScale(s) => {
                write!(f, "non-finite or non-positive micro-lens scale: {s}")
            }
            Self::InvalidReaderFontScale(s) => {
                write!(f, "non-finite or non-positive reader font scale: {s}")
            }
            Self::InvalidHardwareTier(msg) => write!(f, "invalid hardware tier: {msg}"),
        }
    }
}

impl std::error::Error for N3ExportError {}

fn validate_iri(iri: &str) -> Result<&str, N3ExportError> {
    let trimmed = iri.trim();
    let bad = trimmed.is_empty()
        || !trimmed.contains(':')
        || trimmed.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\')
        });
    if bad {
        return Err(N3ExportError::InvalidIri(iri.to_string()));
    }
    Ok(trimmed)
}

fn escape_turtle_literal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn fauna_iri(profile: FaunaSensoriumProfile) -> &'static str {
    match profile {
        FaunaSensoriumProfile::HumanTrichromatic => "qdb:HumanTrichromatic",
        FaunaSensoriumProfile::PollinatorAvianUv300_400nm => "qdb:PollinatorAvianUv300_400nm",
        FaunaSensoriumProfile::ThermalLwir8_14um => "qdb:ThermalLwir8_14um",
        FaunaSensoriumProfile::StokesPolarization => "qdb:StokesPolarization",
        FaunaSensoriumProfile::GeomagneticInclination => "qdb:GeomagneticInclination",
    }
}

fn home_surface_code(pref: HomeSurfacePreference) -> &'static str {
    match pref {
        HomeSurfacePreference::Webizen3dSanctuary => "spatial-sanctuary",
        HomeSurfacePreference::Traditional2dDashboard => "page-dashboard",
        HomeSurfacePreference::DualSplit => "dual-split",
    }
}

fn tab_kind_iri(kind: TabKind) -> &'static str {
    match kind {
        TabKind::World3D => "qdb:SpatialLens",
        TabKind::HybridSpatialWeb => "qdb:CharacterizedPlace",
        TabKind::Web2D => "qdb:PageLens",
    }
}

/// Deterministically serializes `PersonalisationHost` preferences into canonical v1.9
/// Turtle/N3 (`https://ns.civics.au/*`) anchored to `webizen:InformaticsFiduciary`.
pub fn export_preferences_to_v19_turtle(
    host: &PersonalisationHost,
    fiduciary_uri: &str,
) -> Result<String, N3ExportError> {
    let fiduciary = validate_iri(fiduciary_uri)?;
    let micro_scale = validate_micro_lens_scale(host.default_micro_lens_scale_m)
        .map_err(|_| N3ExportError::InvalidMicroLensScale(host.default_micro_lens_scale_m))?;
    host.preferred_lens
        .validate()
        .map_err(|_| N3ExportError::InvalidMicroLensScale(host.default_micro_lens_scale_m))?;
    if !host.reader_font_scale.is_finite() || host.reader_font_scale <= 0.0 {
        return Err(N3ExportError::InvalidReaderFontScale(host.reader_font_scale));
    }
    host.preferred_hardware_tier
        .validate()
        .map_err(|e| N3ExportError::InvalidHardwareTier(e.to_string()))?;

    let (lens_class, micro_active, active_lens_scale) = match host.preferred_lens {
        PresentationLens::SpatialLens {
            micro_lens_active,
            micro_lens_scale_m,
        } => ("qdb:SpatialLens", micro_lens_active, micro_lens_scale_m),
        PresentationLens::PageLens => ("qdb:PageLens", false, micro_scale),
        PresentationLens::MapLens => ("qdb:MapLens", false, micro_scale),
    };
    let rig = host.preferred_hardware_tier.display_rig_summary();
    let tier_code = host.preferred_hardware_tier.tier_code();

    let mut out = String::new();
    let _ = writeln!(out, "@prefix webizen: <{NS_WEBIZEN_FIDUCIARY}> .");
    let _ = writeln!(out, "@prefix qdb: <{NS_QUALIADB_CORE}> .");
    let _ = writeln!(out, "@prefix qrel: <{NS_QUALIADB_RELATIONS}> .");
    let _ = writeln!(out, "@prefix anvil: <{NS_ANVIL_HARDWARE}> .");
    let _ = writeln!(out, "@prefix xsd: <{NS_XSD}> .");
    let _ = writeln!(out);
    let _ = writeln!(out, "<{fiduciary}> a webizen:InformaticsFiduciary ;");
    let _ = writeln!(
        out,
        "    webizen:hospitalityProfile \"{}\" ;",
        escape_turtle_literal(host.hospitality_profile.identifier())
    );
    let _ = writeln!(
        out,
        "    webizen:homeSurfacePreference \"{}\" ;",
        home_surface_code(host.home_preference)
    );
    let _ = writeln!(out, "    webizen:preferredPresentationLens {lens_class} ;");
    let _ = writeln!(out, "    webizen:assistiveMicroLensActive {micro_active} ;");
    let _ = writeln!(
        out,
        "    webizen:activeMicroLensScaleMeters \"{active_lens_scale:.9e}\"^^xsd:double ;"
    );
    let _ = writeln!(
        out,
        "    webizen:defaultMicroLensScaleMeters \"{micro_scale:.9e}\"^^xsd:double ;"
    );
    let _ = writeln!(
        out,
        "    webizen:preferredFaunaSensorium {} ;",
        fauna_iri(host.preferred_fauna_sensorium)
    );
    let _ = writeln!(
        out,
        "    webizen:assistiveCrossSpectrumOverlay {} ;",
        host.assistive_cross_spectrum_overlay
    );
    let _ = writeln!(
        out,
        "    webizen:sourceWhisperOptIn {} ;",
        host.source_whisper_opt_in
    );
    let _ = writeln!(
        out,
        "    webizen:readerFontScale \"{:.3}\"^^xsd:decimal ;",
        host.reader_font_scale
    );
    let _ = writeln!(
        out,
        "    webizen:themeIdentifier \"{}\" ;",
        escape_turtle_literal(&host.active_theme.id)
    );
    let _ = writeln!(
        out,
        "    webizen:preferredHardwareTier [ a anvil:HardwareTierProfile ;"
    );
    let _ = writeln!(out, "        anvil:tierCode \"{tier_code}\" ;");
    let _ = writeln!(out, "        anvil:hostCount {} ;", rig.host_count);
    let _ = writeln!(out, "        anvil:gpuCount {} ;", rig.gpu_count);
    let _ = writeln!(out, "        anvil:displayCount {} ] .", rig.display_count);

    // Deterministic sorted bookmark triples (never owl:sameAs / owl:Thing).
    let mut sorted_bookmarks = host.bookmarks.clone();
    sorted_bookmarks.sort_by(|a, b| a.uri.cmp(&b.uri).then_with(|| a.title.cmp(&b.title)));
    for (idx, bm) in sorted_bookmarks.iter().enumerate() {
        let target = validate_iri(&bm.uri)?;
        let _ = writeln!(out);
        let _ = writeln!(out, "<{fiduciary}#bookmark-{idx}> a webizen:SavedBookmark ;");
        let _ = writeln!(out, "    qrel:stewardedBy <{fiduciary}> ;");
        let _ = writeln!(out, "    qrel:bookmarksResource <{target}> ;");
        let _ = writeln!(
            out,
            "    webizen:bookmarkTitle \"{}\" ;",
            escape_turtle_literal(&bm.title)
        );
        let _ = writeln!(out, "    webizen:bookmarkLensKind {} .", tab_kind_iri(bm.kind));
    }

    Ok(out)
}
