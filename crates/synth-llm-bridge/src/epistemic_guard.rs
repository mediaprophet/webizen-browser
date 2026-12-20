// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Probabilistic-agent disclosure (`qtool:disclosedAgentInvolvement`),
//! `M0-M3` anti-self-attestation guard (`qprod:HumanAttestationAndMaturityShape`),
//! and v1.9 nomenclature / legacy-HEX scanner for `synth-llm-bridge`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Normative `M0-M3` commons maturity tier (`qprod:CommonsMaturityTier`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProposalMaturityTier {
    /// Agent-seeded provisional sketch (default cap for autonomous LLM proposals).
    #[default]
    M0,
    /// Structurally and cohort parameterized (upper cap for unattested agent proposals).
    M1,
    /// Physics and phenomenon coupled — requires human specialist attestation & spectral `.emf`/`.m64`.
    M2,
    /// Specialist and community attested benchmark — requires human specialist attestation.
    M3,
}

impl ProposalMaturityTier {
    pub const fn is_agent_admissible(self) -> bool {
        matches!(self, Self::M0 | Self::M1)
    }

    pub const fn requires_human_specialist_attestation(self) -> bool {
        matches!(self, Self::M2 | Self::M3)
    }
}

/// External natural-person specialist QECP attestation required before `M2`/`M3` promotion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanSpecialistAttestation {
    pub specialist_did: String,
    pub qecp_signature_hex: String,
    pub attestation_scope: String,
}

impl HumanSpecialistAttestation {
    pub fn validate(&self) -> Result<(), EpistemicGuardError> {
        let did_suffix = self.specialist_did.strip_prefix("did:qi:").unwrap_or("");
        if did_suffix.is_empty() || did_suffix.chars().any(char::is_whitespace) {
            return Err(EpistemicGuardError::InvalidHumanAttestation(
                "specialist_did must be a non-empty 'did:qi:' natural-person identifier without whitespace"
                    .to_string(),
            ));
        }
        let sig = self.qecp_signature_hex.trim();
        if sig.len() < 64
            || !sig.len().is_multiple_of(2)
            || !sig.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(EpistemicGuardError::InvalidHumanAttestation(
                "qecp_signature_hex must contain at least 64 even-length valid hex characters"
                    .to_string(),
            ));
        }
        if self.attestation_scope.trim().is_empty() {
            return Err(EpistemicGuardError::InvalidHumanAttestation(
                "attestation_scope must not be empty".to_string(),
            ));
        }
        Ok(())
    }
}

/// Fail-closed provenance envelope attached to every LLM-generated proposal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentProposalProvenance {
    #[serde(default = "default_true")]
    pub disclosed_agent_involvement: bool,
    #[serde(default = "default_true")]
    pub attested_solely_by_probabilistic_agent: bool,
    #[serde(default)]
    pub proposed_maturity_tier: ProposalMaturityTier,
    #[serde(default)]
    pub uses_legacy_hex_color_fallback: bool,
    #[serde(default)]
    pub human_specialist_attestation: Option<HumanSpecialistAttestation>,
}

const fn default_true() -> bool {
    true
}

impl Default for AgentProposalProvenance {
    fn default() -> Self {
        Self {
            disclosed_agent_involvement: true,
            attested_solely_by_probabilistic_agent: true,
            proposed_maturity_tier: ProposalMaturityTier::M0,
            uses_legacy_hex_color_fallback: false,
            human_specialist_attestation: None,
        }
    }
}

impl AgentProposalProvenance {
    /// Creates an honest probabilistic-agent proposal capped at `M0` or `M1`.
    pub fn for_agent_proposal(
        tier: ProposalMaturityTier,
        uses_legacy_hex_color_fallback: bool,
    ) -> Result<Self, EpistemicGuardError> {
        let provenance = Self {
            disclosed_agent_involvement: true,
            attested_solely_by_probabilistic_agent: true,
            proposed_maturity_tier: tier,
            uses_legacy_hex_color_fallback,
            human_specialist_attestation: None,
        };
        validate_agent_proposal_envelope(&provenance)?;
        Ok(provenance)
    }

    /// Attaches an external human specialist attestation while preserving mandatory
    /// `disclosed_agent_involvement = true`.
    pub fn with_human_specialist_attestation(
        mut self,
        attestation: HumanSpecialistAttestation,
        promoted_tier: ProposalMaturityTier,
    ) -> Result<Self, EpistemicGuardError> {
        attestation.validate()?;
        self.human_specialist_attestation = Some(attestation);
        self.attested_solely_by_probabilistic_agent = false;
        self.proposed_maturity_tier = promoted_tier;
        validate_agent_proposal_envelope(&self)?;
        Ok(self)
    }
}

/// Fail-closed epistemic guard errors for LLM proposal envelopes.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum EpistemicGuardError {
    #[error("qtool:disclosedAgentInvolvement violation: LLM output cannot strip agent disclosure")]
    MissingAgentDisclosure,
    #[error("forged attestation: attested_solely_by_probabilistic_agent=false requires external HumanSpecialistAttestation")]
    ForgedHumanAttestation,
    #[error("invalid HumanSpecialistAttestation: {0}")]
    InvalidHumanAttestation(String),
    #[error("qprod:HumanAttestationAndMaturityShape violation: probabilistic agent cannot self-claim {0:?}")]
    ProbabilisticAgentSelfAttestationBlocked(ProposalMaturityTier),
    #[error("spectral maturity violation: legacy HEX/sRGB fallback cannot certify {0:?}")]
    LegacyHexColorFallbackBlocksMaturity(ProposalMaturityTier),
}

/// Fail-closed validator enforcing `qtool:disclosedAgentInvolvement` and
/// `qprod:HumanAttestationAndMaturityShape` on every LLM proposal envelope.
pub fn validate_agent_proposal_envelope(
    provenance: &AgentProposalProvenance,
) -> Result<(), EpistemicGuardError> {
    if !provenance.disclosed_agent_involvement {
        return Err(EpistemicGuardError::MissingAgentDisclosure);
    }

    if let Some(ref att) = provenance.human_specialist_attestation {
        att.validate()?;
    }

    if !provenance.attested_solely_by_probabilistic_agent
        && provenance.human_specialist_attestation.is_none()
    {
        return Err(EpistemicGuardError::ForgedHumanAttestation);
    }

    if provenance
        .proposed_maturity_tier
        .requires_human_specialist_attestation()
    {
        if provenance.attested_solely_by_probabilistic_agent
            || provenance.human_specialist_attestation.is_none()
        {
            return Err(
                EpistemicGuardError::ProbabilisticAgentSelfAttestationBlocked(
                    provenance.proposed_maturity_tier,
                ),
            );
        }
        if provenance.uses_legacy_hex_color_fallback {
            return Err(EpistemicGuardError::LegacyHexColorFallbackBlocksMaturity(
                provenance.proposed_maturity_tier,
            ));
        }
    }

    Ok(())
}

/// Guarded LLM proposal output bundling generated text, validated provenance, and warnings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardedLlmProposal {
    pub content: String,
    #[serde(default)]
    pub provenance: AgentProposalProvenance,
    #[serde(default)]
    pub nomenclature_warnings: Vec<NomenclatureWarning>,
}

/// Classification of v1.9 nomenclature or ontology guardrail findings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NomenclatureWarningKind {
    ProhibitedHumanRightsVocabulary,
    LegacySpatialCopy,
    RetiredOntologyLabel,
    ProhibitedOwlEquivalence,
    DigitalTwinOnLivingOrganism,
}

/// Structured nomenclature warning emitted when scanning prompts or LLM outputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NomenclatureWarning {
    pub kind: NomenclatureWarningKind,
    pub matched_term: String,
    pub replacement_guidance: String,
}

struct NomenclatureRule {
    kind: NomenclatureWarningKind,
    parts: &'static [&'static str],
    guidance: &'static str,
}

const UNCONDITIONAL_RULES: &[NomenclatureRule] = &[
    NomenclatureRule {
        kind: NomenclatureWarningKind::ProhibitedHumanRightsVocabulary,
        parts: &["self-", "sover", "eign"],
        guidance: "Use human-rights, human-dignity, fiduciary, guardianship, and human-agency vocabulary.",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::ProhibitedHumanRightsVocabulary,
        parts: &["sover", "eign"],
        guidance: "Use human-rights, human-dignity, fiduciary, guardianship, and human-agency vocabulary.",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::LegacySpatialCopy,
        parts: &["3d ", "asset"],
        guidance: "Use 'Characterized Form' (living biosphere) or 'Engineered Twin' (manufactured artifacts).",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::LegacySpatialCopy,
        parts: &["3d ", "scene"],
        guidance: "Use 'Characterized Place' (Place-Synthesis) or 'Spatial Lens'.",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::LegacySpatialCopy,
        parts: &["3d ", "model"],
        guidance: "Use 'Characterized Form' (living biosphere) or 'Engineered Twin' (manufactured artifacts).",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::LegacySpatialCopy,
        parts: &["3d ", "view"],
        guidance: "Use 'Spatial Lens' or 'Characterized Place'.",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::RetiredOntologyLabel,
        parts: &["living ", "world"],
        guidance: "Use 'Characterized Place' (STEP) or 'Chronicle' (HMC).",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::RetiredOntologyLabel,
        parts: &["living ", "form"],
        guidance: "Use 'Characterized Form' (STEM-E).",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::RetiredOntologyLabel,
        parts: &["true", "form"],
        guidance: "Use 'Characterized Form' (STEM-E).",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::ProhibitedOwlEquivalence,
        parts: &["owl:", "sameas"],
        guidance: "Use rdfs:subClassOf, skos:closeMatch, or directional qrel:* predicates.",
    },
    NomenclatureRule {
        kind: NomenclatureWarningKind::ProhibitedOwlEquivalence,
        parts: &["owl:", "thing"],
        guidance: "Never classify living persons or Qualia entities as owl:Thing.",
    },
];

const LIVING_ORGANISM_CUES: &[&str] = &[
    "taxon",
    "taxa",
    "species",
    "organism",
    "biosphere",
    "flora",
    "fauna",
    "tree",
    "plant",
    "animal",
    "bird",
    "insect",
    "pollinator",
    "eucalypt",
    "acacia",
    "anatomy",
    "living",
    "leaf",
    "foliage",
    "eco-intent",
];

/// Scans prompt or generated proposal text for v1.9 prohibited/legacy terms.
pub fn scan_v19_nomenclature_warnings(text: &str) -> Vec<NomenclatureWarning> {
    scan_v19_nomenclature_warnings_for_repo(text, None)
}

/// Scans text for v1.9 prohibited/legacy terms using optional repository context
/// (`eco-intent`, `anatomy`, `ecopunk`, `intenteco`) to flag living-organism misuse.
pub fn scan_v19_nomenclature_warnings_for_repo(
    text: &str,
    target_repo: Option<&str>,
) -> Vec<NomenclatureWarning> {
    let lower = text.to_ascii_lowercase();
    let mut warnings = Vec::new();
    let mut matched_self_prefixed = false;

    for rule in UNCONDITIONAL_RULES {
        let needle: String = rule.parts.concat();
        if rule.parts.len() == 2
            && rule.parts[0] == "sover"
            && matched_self_prefixed
            && !contains_unprefixed_occurrence(&lower, &needle, "self-")
        {
            continue;
        }
        if lower.contains(&needle) {
            if rule.parts[0] == "self-" {
                matched_self_prefixed = true;
            }
            warnings.push(NomenclatureWarning {
                kind: rule.kind,
                matched_term: needle,
                replacement_guidance: rule.guidance.to_string(),
            });
        }
    }

    let dt_needle = ["digital ", "twin"].concat();
    let repo_is_biosphere = target_repo.is_some_and(|r| {
        matches!(
            r.trim().to_ascii_lowercase().as_str(),
            "eco-intent" | "anatomy" | "ecopunk" | "intenteco"
        )
    });
    if lower.contains(&dt_needle)
        && (repo_is_biosphere || LIVING_ORGANISM_CUES.iter().any(|cue| lower.contains(cue)))
    {
        warnings.push(NomenclatureWarning {
            kind: NomenclatureWarningKind::DigitalTwinOnLivingOrganism,
            matched_term: dt_needle,
            replacement_guidance:
                "Use 'Characterized Form' (STEM-E) for living organisms; reserve 'Engineered Twin' strictly for manufactured artifacts."
                    .to_string(),
        });
    }

    warnings
}

fn contains_unprefixed_occurrence(haystack: &str, needle: &str, prefix: &str) -> bool {
    let mut offset = 0usize;
    while let Some(rel) = haystack[offset..].find(needle) {
        let idx = offset + rel;
        let has_prefix = idx >= prefix.len() && &haystack[idx - prefix.len()..idx] == prefix;
        if !has_prefix {
            return true;
        }
        offset = idx + needle.len();
    }
    false
}

/// Detects legacy `#RRGGBB` and `#RRGGBBAA` HEX color literals in generated material text.
pub fn detects_legacy_hex_swatch(text: &str) -> bool {
    let bytes = text.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'#' {
            let hex_len = bytes[i + 1..]
                .iter()
                .take_while(|b| b.is_ascii_hexdigit())
                .count();
            if hex_len == 6 || hex_len == 8 {
                return true;
            }
        }
    }
    false
}
