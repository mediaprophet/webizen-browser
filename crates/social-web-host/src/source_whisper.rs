// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! `Source Whisper` (`oa:Annotation -> did:q42`), `PC-PAYDOWN-1.0` ODRL attribution,
//! and `NaturalAgent` Who-Plane vs Handle-Plane social-web rail diagnostics.

use std::fmt;

use browser_core::{
    CommonsMaturityTier, EpistemicSurfaceError, PcPaydownAttribution, SourceWhisperAnnotation,
};
use serde::{Deserialize, Serialize};

use crate::{RelationshipScope, SocialIdentityProfile, SocialWebHost};

/// Canonical finite-recoupment ODRL licence identifier.
pub const PC_PAYDOWN_ODRL_ID: &str = "PC-PAYDOWN-1.0";

/// Fail-closed validation errors for Social-Web `Source Whisper` and `NaturalAgent` rails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocialRailError {
    Epistemic(String),
    WhoPlaneLeakDetected(String),
    ProhibitedVocabularyDetected {
        term: String,
        guidance: &'static str,
    },
    InvalidAnnotationUri(String),
    InvalidNaturalAgentDid(String),
    LegacyWebSourceWhisperForbidden,
    InvalidOdrlLicenceId(String),
    PodSyncFailed(String),
}

impl From<EpistemicSurfaceError> for SocialRailError {
    fn from(err: EpistemicSurfaceError) -> Self {
        Self::Epistemic(err.to_string())
    }
}

impl fmt::Display for SocialRailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Epistemic(msg) => write!(f, "epistemic validation failed: {msg}"),
            Self::WhoPlaneLeakDetected(msg) => write!(f, "Who-Plane isolation violation: {msg}"),
            Self::ProhibitedVocabularyDetected { term, guidance } => {
                write!(f, "prohibited vocabulary '{term}' rejected: {guidance}")
            }
            Self::InvalidAnnotationUri(uri) => write!(
                f,
                "invalid oa:Annotation URI '{uri}' (expected urn:oa:annotation:, https://, or oa:)"
            ),
            Self::InvalidNaturalAgentDid(did) => write!(
                f,
                "invalid NaturalAgent Who-Plane DID '{did}' (expected whitespace-free did:qi:...)"
            ),
            Self::LegacyWebSourceWhisperForbidden => write!(
                f,
                "Source Whisper publication is forbidden on isolated http(s) legacy tabs"
            ),
            Self::InvalidOdrlLicenceId(id) => {
                write!(f, "invalid ODRL licence id '{id}' (expected {PC_PAYDOWN_ODRL_ID})")
            }
            Self::PodSyncFailed(msg) => write!(f, "Solid pod sync failed: {msg}"),
        }
    }
}

impl std::error::Error for SocialRailError {}

struct VocabRule {
    parts: &'static [&'static str],
    guidance: &'static str,
}

const PROHIBITED_VOCAB_RULES: &[VocabRule] = &[
    VocabRule {
        parts: &["self-", "sover", "eign"],
        guidance: "Use human-rights, fiduciary, guardianship, and human-agency vocabulary.",
    },
    VocabRule {
        parts: &["sover", "eign"],
        guidance: "Use human-rights, fiduciary, guardianship, and human-agency vocabulary.",
    },
    VocabRule {
        parts: &["3d ", "asset"],
        guidance: "Use 'Characterized Form' (living biosphere) or 'Engineered Twin' (artifacts).",
    },
    VocabRule {
        parts: &["3d ", "scene"],
        guidance: "Use 'Characterized Place' or 'Spatial Lens'.",
    },
    VocabRule {
        parts: &["3d ", "model"],
        guidance: "Use 'Characterized Form' (living biosphere) or 'Engineered Twin' (artifacts).",
    },
    VocabRule {
        parts: &["3d ", "view"],
        guidance: "Use 'Spatial Lens' or 'Characterized Place'.",
    },
    VocabRule {
        parts: &["living ", "world"],
        guidance: "Use 'Characterized Place' (STEP) or 'Chronicle' (HMC).",
    },
    VocabRule {
        parts: &["living ", "form"],
        guidance: "Use 'Characterized Form' (STEM-E).",
    },
    VocabRule {
        parts: &["true", "form"],
        guidance: "Use 'Characterized Form' (STEM-E).",
    },
    VocabRule {
        parts: &["owl:", "sameas"],
        guidance: "Never apply owl:sameAs to natural persons or Qualia entities.",
    },
    VocabRule {
        parts: &["owl:", "thing"],
        guidance: "Never classify natural persons or Qualia entities as owl:Thing.",
    },
];

/// Scans social-web text for prohibited vocabulary or retired spatial labels.
pub fn scan_social_vocabulary_violations(text: &str) -> Vec<(String, &'static str)> {
    let lower = text.to_ascii_lowercase();
    let mut hits = Vec::new();
    for rule in PROHIBITED_VOCAB_RULES {
        let needle: String = rule.parts.concat();
        if lower.contains(&needle) {
            hits.push((needle, rule.guidance));
        }
    }
    hits
}

/// Validated `Source Whisper` provenance record (`oa:Annotation` -> `did:q42` + `PC-PAYDOWN-1.0`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceWhisperRecord {
    pub annotation_uri: String,
    pub annotation: SourceWhisperAnnotation,
    #[serde(default)]
    pub maturity_tier: CommonsMaturityTier,
    #[serde(default = "default_relationship_scope")]
    pub scope: RelationshipScope,
    #[serde(default = "default_odrl_licence_id")]
    pub odrl_licence_id: String,
}

const fn default_relationship_scope() -> RelationshipScope {
    RelationshipScope::PublicCommons
}

fn default_odrl_licence_id() -> String {
    PC_PAYDOWN_ODRL_ID.to_string()
}

impl SourceWhisperRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        annotation_uri: impl Into<String>,
        oa_target: impl Into<String>,
        q42_did: impl Into<String>,
        prov_attributed_to: impl Into<String>,
        summary: impl Into<String>,
        attribution: PcPaydownAttribution,
        maturity_tier: CommonsMaturityTier,
        scope: RelationshipScope,
    ) -> Self {
        Self {
            annotation_uri: annotation_uri.into(),
            annotation: SourceWhisperAnnotation {
                oa_target: oa_target.into(),
                q42_did: q42_did.into(),
                prov_attributed_to: prov_attributed_to.into(),
                summary: summary.into(),
                attribution,
            },
            maturity_tier,
            scope,
            odrl_licence_id: PC_PAYDOWN_ODRL_ID.to_string(),
        }
    }

    /// Fail-closed validation of `oa:Annotation`, `did:q42`, `PC-PAYDOWN-1.0` ODRL,
    /// Who-Plane non-leakage, and human-rights vocabulary compliance.
    pub fn validate(&self, identity: &SocialIdentityProfile) -> Result<(), SocialRailError> {
        let ann_uri = self.annotation_uri.trim();
        let valid_uri_prefix = ann_uri.starts_with("urn:oa:annotation:")
            || ann_uri.starts_with("https://")
            || ann_uri.starts_with("oa:");
        if !valid_uri_prefix || ann_uri.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(SocialRailError::InvalidAnnotationUri(
                self.annotation_uri.clone(),
            ));
        }
        if self.odrl_licence_id.trim() != PC_PAYDOWN_ODRL_ID {
            return Err(SocialRailError::InvalidOdrlLicenceId(
                self.odrl_licence_id.clone(),
            ));
        }

        self.annotation.validate()?;

        let did_lower = identity.natural_agent_did.to_ascii_lowercase();
        for field in [
            ann_uri,
            self.annotation.oa_target.as_str(),
            self.annotation.q42_did.as_str(),
            self.annotation.prov_attributed_to.as_str(),
            self.annotation.summary.as_str(),
        ] {
            let field_lower = field.to_ascii_lowercase();
            if (!did_lower.is_empty() && field_lower.contains(&did_lower))
                || field_lower.contains("did:qi:")
            {
                return Err(SocialRailError::WhoPlaneLeakDetected(
                    "Who-Plane did:qi identifier must not appear in Source Whisper records"
                        .to_string(),
                ));
            }
            if let Some((term, guidance)) = scan_social_vocabulary_violations(field).into_iter().next() {
                return Err(SocialRailError::ProhibitedVocabularyDetected { term, guidance });
            }
        }

        Ok(())
    }

    /// Emits canonical v1.9 Turtle (`oa:Annotation` -> `did:q42` + `PC-PAYDOWN-1.0` ODRL)
    /// guaranteed free of Who-Plane `did:qi:` leaks and prohibited OWL/vocabulary assertions.
    pub fn to_v19_turtle(&self, host: &SocialWebHost) -> Result<String, SocialRailError> {
        self.validate(&host.identity)?;
        let scope_iri = match self.scope {
            RelationshipScope::PrivateSanctuary => "qualia:PrivateSanctuary",
            RelationshipScope::FamilyAndTrusted => "qualia:FamilyAndTrusted",
            RelationshipScope::CooperativeGroup => "qualia:CooperativeGroup",
            RelationshipScope::PublicCommons => "qualia:PublicCommons",
        };
        let ttl = format!(
            "@prefix oa: <http://www.w3.org/ns/oa#> .\n\
             @prefix prov: <http://www.w3.org/ns/prov#> .\n\
             @prefix odrl: <http://www.w3.org/ns/odrl/2/> .\n\
             @prefix qdb: <https://ns.civics.au/qualiadb/core#> .\n\
             @prefix webizen: <https://ns.civics.au/webizen/fiduciary#> .\n\
             @prefix qualia: <https://webizen.au/vocab/social#> .\n\n\
             <{}> a oa:Annotation, qdb:SourceWhisper ;\n\
                 oa:hasTarget <{}> ;\n\
                 qdb:q42Anchor <{}> ;\n\
                 prov:wasAttributedTo \"{}\" ;\n\
                 oa:bodyValue \"{}\" ;\n\
                 qdb:maturityTier \"{}\" ;\n\
                 odrl:hasPolicy \"{}\" ;\n\
                 webizen:freeForNaturalPersons {} ;\n\
                 webizen:dischargedToPermissiveCommons {} ;\n\
                 webizen:perpetualFeesProhibited {} ;\n\
                 qualia:relationshipScope {scope_iri} .\n",
            escape_iri(&self.annotation_uri),
            escape_iri(&self.annotation.oa_target),
            escape_iri(&self.annotation.q42_did),
            escape_ttl_literal(&self.annotation.prov_attributed_to),
            escape_ttl_literal(&self.annotation.summary),
            self.maturity_tier.code(),
            escape_ttl_literal(&self.odrl_licence_id),
            self.annotation.attribution.free_for_natural_persons,
            self.annotation.attribution.discharged_to_permissive_commons,
            self.annotation.attribution.perpetual_fees_prohibited,
        );
        host.assert_no_who_plane_leak(&ttl)
            .map_err(SocialRailError::WhoPlaneLeakDetected)?;
        Ok(ttl)
    }
}

/// Fail-closed diagnostic health summary for the `NaturalAgent` Social-Web rail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NaturalAgentRailDiagnostics {
    pub who_plane_did_valid: bool,
    pub who_plane_isolated_from_handle_plane: bool,
    pub solid_pod_connected: bool,
    pub qdnf_peer_ready: bool,
    pub source_whisper_enabled: bool,
    pub source_whisper_count: usize,
    pub pc_paydown_compliant_count: usize,
    pub warnings: Vec<String>,
    pub prohibited_terms_detected: Vec<String>,
}

impl NaturalAgentRailDiagnostics {
    pub fn is_healthy(&self) -> bool {
        self.who_plane_did_valid
            && self.who_plane_isolated_from_handle_plane
            && self.prohibited_terms_detected.is_empty()
            && self.warnings.is_empty()
    }
}

/// Evaluates Who-Plane (`NaturalAgent` / `did:qi`), Handle-Plane (`WebID`),
/// `Source Whisper`, and `PC-PAYDOWN-1.0` invariants fail-closed.
pub fn evaluate_natural_agent_rail_diagnostics(host: &SocialWebHost) -> NaturalAgentRailDiagnostics {
    let mut warnings = Vec::new();
    let mut prohibited_terms_detected = Vec::new();

    let did_suffix = host
        .identity
        .natural_agent_did
        .strip_prefix("did:qi:")
        .unwrap_or("");
    let who_plane_did_valid =
        !did_suffix.is_empty() && !did_suffix.chars().any(char::is_whitespace);
    if !who_plane_did_valid {
        warnings.push("NaturalAgent Who-Plane DID must be a whitespace-free did:qi: identifier".to_string());
    }

    let mut who_plane_isolated = true;
    if let Some(webid) = &host.identity.solid_webid
        && host.assert_no_who_plane_leak(webid).is_err()
    {
        who_plane_isolated = false;
        warnings.push("Handle-Plane Solid WebID leaks Who-Plane did:qi identifier".to_string());
    }
    if host.assert_no_who_plane_leak(&host.identity.display_handle).is_err() {
        who_plane_isolated = false;
        warnings.push("Public display_handle leaks Who-Plane did:qi identifier".to_string());
    }
    for (term, _) in scan_social_vocabulary_violations(&host.identity.display_handle) {
        prohibited_terms_detected.push(term);
    }

    for ann in &host.annotations {
        if host.assert_no_who_plane_leak(&ann.note).is_err()
            || host.assert_no_who_plane_leak(&ann.target_uri).is_err()
        {
            who_plane_isolated = false;
            warnings.push(format!("Annotation on '{}' leaks Who-Plane did:qi", ann.target_uri));
        }
        for (term, _) in scan_social_vocabulary_violations(&ann.note) {
            prohibited_terms_detected.push(term);
        }
    }

    let mut pc_paydown_compliant_count = 0usize;
    for rec in &host.source_whisper_records {
        match rec.validate(&host.identity) {
            Ok(()) => pc_paydown_compliant_count += 1,
            Err(SocialRailError::WhoPlaneLeakDetected(msg)) => {
                who_plane_isolated = false;
                warnings.push(msg);
            }
            Err(SocialRailError::ProhibitedVocabularyDetected { term, .. }) => {
                prohibited_terms_detected.push(term);
            }
            Err(err) => warnings.push(err.to_string()),
        }
    }

    NaturalAgentRailDiagnostics {
        who_plane_did_valid,
        who_plane_isolated_from_handle_plane: who_plane_isolated,
        solid_pod_connected: host.identity.solid_pod_connected,
        qdnf_peer_ready: host.identity.qdnf_peer_ready,
        source_whisper_enabled: host.source_whisper.enabled,
        source_whisper_count: host.source_whisper_records.len(),
        pc_paydown_compliant_count,
        warnings,
        prohibited_terms_detected,
    }
}

fn escape_iri(iri: &str) -> String {
    iri.trim()
        .replace(['<', '>', '"', '{', '}', '|', '^', '`', '\\'], "")
}

fn escape_ttl_literal(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}
