// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! `M0-M3` commons maturity badges, fail-closed assistive diagnostics, empirical
//! `.m64` range helpers, and toggleable `Source Whisper` (`oa:Annotation -> .q42`)
//! provenance with `PC-PAYDOWN-1.0` ODRL attribution.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Fail-closed validation errors for epistemic annotations and attribution records.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum EpistemicSurfaceError {
    #[error("oa:Annotation target URI must not be empty")]
    EmptyAnnotationTarget,
    #[error("q42 DID must start with 'did:q42:' and contain a non-empty identifier, got '{0}'")]
    InvalidQ42Did(String),
    #[error("prov:wasAttributedTo identifier must not be empty")]
    EmptyAttribution,
    #[error("PC-PAYDOWN-1.0 violation: natural-person free access and perpetual-fee prohibition are mandatory")]
    InvalidPcPaydownPolicy,
}

/// Normative `M0-M3` commons maturity tier (`qprod:CommonsMaturityTier`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CommonsMaturityTier {
    #[default]
    M0,
    M1,
    M2,
    M3,
}

impl CommonsMaturityTier {
    pub const fn code(self) -> &'static str {
        match self {
            Self::M0 => "M0",
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::M0 => "Agent-Seeded Provisional Sketch",
            Self::M1 => "Structurally & Cohort Parameterized",
            Self::M2 => "Physics & Phenomenon Coupled",
            Self::M3 => "Specialist & Community Attested Benchmark",
        }
    }

    pub const fn requires_human_attestation_and_spectral_grounding(self) -> bool {
        matches!(self, Self::M2 | Self::M3)
    }
}

/// Unobtrusive epistemic confidence & commons maturity badge for a native tab.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EpistemicBadge {
    #[serde(default)]
    pub tier: CommonsMaturityTier,
    #[serde(default)]
    pub confidence_score: f32,
    #[serde(default = "default_true")]
    pub attested_solely_by_probabilistic_agent: bool,
    #[serde(default)]
    pub uses_legacy_hex_color_fallback: bool,
    #[serde(default)]
    pub has_m64_emf_coupling: bool,
}

const fn default_true() -> bool { true }

impl Default for EpistemicBadge {
    fn default() -> Self {
        Self {
            tier: CommonsMaturityTier::M0,
            confidence_score: 0.0,
            attested_solely_by_probabilistic_agent: true,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: false,
        }
    }
}

/// Severity level for an assistive diagnostic finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Blocking,
    Warning,
    Hint,
}

/// Machine-readable diagnostic codes for fail-closed epistemic evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistiveDiagnosticCode {
    InvalidConfidenceScore,
    MaturityBlockedByProbabilisticSelfAttestation,
    MaturityBlockedByLegacyHexFallback,
    BlindMeshMissingM64EmfCoupling,
    EmpiricalM64RangeHelper,
}

/// Actionable assistive diagnostic emitted for a Characterized Form / Place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistiveDiagnostic {
    pub code: AssistiveDiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub summary: String,
    pub guidance: String,
}

/// Empirical physical range hint for calibrated `.m64` / `.emf` authoring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct M64EmpiricalRangeHint {
    pub symbol: &'static str,
    pub quantity: &'static str,
    pub units: &'static str,
    pub reference_range: &'static str,
}

const fn m64_hint(
    symbol: &'static str,
    quantity: &'static str,
    units: &'static str,
    reference_range: &'static str,
) -> M64EmpiricalRangeHint {
    M64EmpiricalRangeHint { symbol, quantity, units, reference_range }
}

/// Reference `.m64` / `.emf` empirical ranges surfaced by assistive diagnostics.
pub const EMPIRICAL_M64_RANGE_HINTS: &[M64EmpiricalRangeHint] = &[
    m64_hint("rho", "Mass density", "kg/m^3", "1.2 (air) .. 1000 (water) .. 2700 (granite) .. 7850 (steel)"),
    m64_hint("E", "Young's modulus", "Pa", "1e6 (soft tissue) .. 1e10 (timber) .. 7e10 (granite)"),
    m64_hint("c_p", "Specific heat capacity", "J/(kg*K)", "790 (granite) .. 1700 (timber) .. 4184 (water)"),
    m64_hint("k", "Thermal conductivity", "W/(m*K)", "0.12 (dry timber) .. 0.60 (water) .. 2.9 (granite)"),
    m64_hint("alpha_solar", "Solar-band absorptance (0.3-2.5 um)", "dimensionless [0, 1]", "0.18 (TiO2-white) .. 0.95 (carbon-black)"),
    m64_hint("eps_lwir", "Kirchhoff LWIR emissivity (>3-15 um)", "dimensionless [0, 1]", "0.05 (polished metal) .. 0.93-0.95 (organic/mineral matte)"),
    m64_hint("rho + tau + alpha == 1", "Spectral radiative energy conservation", "dimensionless sum", "reflectance rho(lambda) + transmittance tau(lambda) + absorptance alpha(lambda) == 1.0"),
];

/// Verifies spectral radiative conservation `rho + tau + alpha == 1` within `tolerance`.
pub fn validate_spectral_energy_conservation(rho: f32, tau: f32, alpha: f32, tolerance: f32) -> bool {
    if !rho.is_finite() || !tau.is_finite() || !alpha.is_finite() || !tolerance.is_finite() || tolerance < 0.0 {
        return false;
    }
    let in_unit = |v: f32| (0.0..=1.0).contains(&v);
    in_unit(rho) && in_unit(tau) && in_unit(alpha) && ((rho + tau + alpha) - 1.0).abs() <= tolerance
}

/// Fail-closed assistive diagnostic evaluator for `M0-M3` commons maturity badges.
pub fn evaluate_assistive_diagnostics(badge: &EpistemicBadge) -> Vec<AssistiveDiagnostic> {
    let mut diagnostics = Vec::new();

    if !badge.confidence_score.is_finite() || !(0.0..=1.0).contains(&badge.confidence_score) {
        diagnostics.push(AssistiveDiagnostic {
            code: AssistiveDiagnosticCode::InvalidConfidenceScore,
            severity: DiagnosticSeverity::Blocking,
            summary: "Epistemic confidence score is outside [0.0, 1.0] or non-finite".to_string(),
            guidance: "Provide a finite calibrated confidence score in [0.0, 1.0].".to_string(),
        });
    }

    if badge.tier.requires_human_attestation_and_spectral_grounding()
        && badge.attested_solely_by_probabilistic_agent
    {
        diagnostics.push(AssistiveDiagnostic {
            code: AssistiveDiagnosticCode::MaturityBlockedByProbabilisticSelfAttestation,
            severity: DiagnosticSeverity::Blocking,
            summary: format!(
                "{} blocked: probabilistic agent self-attestation is prohibited for M2/M3",
                badge.tier.code()
            ),
            guidance: "Attach human specialist or community attestation (qprod:HumanAttestationAndMaturityShape).".to_string(),
        });
    }

    if badge.tier.requires_human_attestation_and_spectral_grounding()
        && badge.uses_legacy_hex_color_fallback
    {
        diagnostics.push(AssistiveDiagnostic {
            code: AssistiveDiagnosticCode::MaturityBlockedByLegacyHexFallback,
            severity: DiagnosticSeverity::Blocking,
            summary: format!(
                "{} blocked: legacy HEX/sRGB color fallback cannot certify spectral M2/M3",
                badge.tier.code()
            ),
            guidance: "Replace legacy HEX/sRGB swatches with calibrated .emf spectral reflectance and .m64 coupling.".to_string(),
        });
    }

    if !badge.has_m64_emf_coupling {
        let severity = if badge.tier.requires_human_attestation_and_spectral_grounding() {
            DiagnosticSeverity::Blocking
        } else {
            DiagnosticSeverity::Warning
        };
        diagnostics.push(AssistiveDiagnostic {
            code: AssistiveDiagnosticCode::BlindMeshMissingM64EmfCoupling,
            severity,
            summary: "Blind-mesh warning: missing .m64/.emf constitutive wave-matter coupling".to_string(),
            guidance: "Bind Matter64Record and EmfWaveState profiles for physical conservation.".to_string(),
        });
    }

    if !badge.has_m64_emf_coupling || badge.uses_legacy_hex_color_fallback {
        for hint in EMPIRICAL_M64_RANGE_HINTS {
            diagnostics.push(AssistiveDiagnostic {
                code: AssistiveDiagnosticCode::EmpiricalM64RangeHelper,
                severity: DiagnosticSeverity::Hint,
                summary: format!("{} ({}, {})", hint.symbol, hint.quantity, hint.units),
                guidance: format!("Empirical .m64/.emf reference: {}", hint.reference_range),
            });
        }
    }

    diagnostics
}

/// Returns `true` only when zero `DiagnosticSeverity::Blocking` findings are emitted.
pub fn is_maturity_gate_satisfied(badge: &EpistemicBadge) -> bool {
    !evaluate_assistive_diagnostics(badge)
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Blocking)
}

/// `PC-PAYDOWN-1.0` ODRL attribution summary attached to `Source Whisper` entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PcPaydownAttribution {
    #[serde(default = "default_true")]
    pub free_for_natural_persons: bool,
    #[serde(default)]
    pub discharged_to_permissive_commons: bool,
    #[serde(default = "default_true")]
    pub perpetual_fees_prohibited: bool,
}

impl Default for PcPaydownAttribution {
    fn default() -> Self {
        Self {
            free_for_natural_persons: true,
            discharged_to_permissive_commons: false,
            perpetual_fees_prohibited: true,
        }
    }
}

impl PcPaydownAttribution {
    pub fn validate(&self) -> Result<(), EpistemicSurfaceError> {
        if !self.free_for_natural_persons || !self.perpetual_fees_prohibited {
            return Err(EpistemicSurfaceError::InvalidPcPaydownPolicy);
        }
        Ok(())
    }
}

/// Single `Source Whisper` provenance annotation (`oa:Annotation -> .q42`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceWhisperAnnotation {
    pub oa_target: String,
    pub q42_did: String,
    pub prov_attributed_to: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub attribution: PcPaydownAttribution,
}

impl SourceWhisperAnnotation {
    pub fn validate(&self) -> Result<(), EpistemicSurfaceError> {
        if self.oa_target.trim().is_empty() {
            return Err(EpistemicSurfaceError::EmptyAnnotationTarget);
        }
        let suffix = self.q42_did.strip_prefix("did:q42:").unwrap_or("");
        if suffix.trim().is_empty() {
            return Err(EpistemicSurfaceError::InvalidQ42Did(self.q42_did.clone()));
        }
        if self.prov_attributed_to.trim().is_empty() {
            return Err(EpistemicSurfaceError::EmptyAttribution);
        }
        self.attribution.validate()
    }
}

/// Opt-in toggleable `Source Whisper` state (disabled by default under serene hospitality).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceWhisperState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub annotations: Vec<SourceWhisperAnnotation>,
}

impl SourceWhisperState {
    pub fn toggle(&mut self) -> bool {
        self.enabled = !self.enabled;
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn push_annotation(&mut self, annotation: SourceWhisperAnnotation) -> Result<(), EpistemicSurfaceError> {
        annotation.validate()?;
        self.annotations.push(annotation);
        Ok(())
    }

    pub fn visible_annotations(&self) -> &[SourceWhisperAnnotation] {
        if self.enabled { &self.annotations } else { &[] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fail_closed_diagnostics_block_invalid_m2_and_m3_claims() {
        let ai_only_m2 = EpistemicBadge {
            tier: CommonsMaturityTier::M2,
            confidence_score: 0.85,
            attested_solely_by_probabilistic_agent: true,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: true,
        };
        let diags = evaluate_assistive_diagnostics(&ai_only_m2);
        assert!(!is_maturity_gate_satisfied(&ai_only_m2));
        assert!(diags.iter().any(|d| {
            d.code == AssistiveDiagnosticCode::MaturityBlockedByProbabilisticSelfAttestation
                && d.severity == DiagnosticSeverity::Blocking
        }));

        let hex_m3 = EpistemicBadge {
            tier: CommonsMaturityTier::M3,
            confidence_score: 0.92,
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: true,
            has_m64_emf_coupling: true,
        };
        let hex_diags = evaluate_assistive_diagnostics(&hex_m3);
        assert!(!is_maturity_gate_satisfied(&hex_m3));
        assert!(hex_diags.iter().any(|d| {
            d.code == AssistiveDiagnosticCode::MaturityBlockedByLegacyHexFallback
                && d.severity == DiagnosticSeverity::Blocking
        }));
    }

    #[test]
    fn blind_mesh_emits_warning_and_all_seven_empirical_m64_range_hints() {
        let sketch = EpistemicBadge {
            tier: CommonsMaturityTier::M1,
            confidence_score: 0.6,
            attested_solely_by_probabilistic_agent: true,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: false,
        };
        let diags = evaluate_assistive_diagnostics(&sketch);
        assert!(is_maturity_gate_satisfied(&sketch));
        assert!(diags.iter().any(|d| {
            d.code == AssistiveDiagnosticCode::BlindMeshMissingM64EmfCoupling
                && d.severity == DiagnosticSeverity::Warning
        }));
        let hints: Vec<_> = diags
            .iter()
            .filter(|d| d.code == AssistiveDiagnosticCode::EmpiricalM64RangeHelper)
            .collect();
        assert_eq!(hints.len(), 7);
        for symbol in ["rho", "E", "c_p", "k", "alpha_solar", "eps_lwir", "rho + tau + alpha == 1"] {
            assert!(hints.iter().any(|h| h.summary.starts_with(symbol)), "missing {symbol}");
        }
        assert!(validate_spectral_energy_conservation(0.18, 0.0, 0.82, 1e-5));
        assert!(!validate_spectral_energy_conservation(0.5, 0.4, 0.3, 1e-5));
    }

    #[test]
    fn clean_m3_badge_passes_and_source_whisper_toggles_fail_closed() {
        let verified_m3 = EpistemicBadge {
            tier: CommonsMaturityTier::M3,
            confidence_score: 0.97,
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: true,
        };
        assert!(evaluate_assistive_diagnostics(&verified_m3).is_empty());
        assert!(is_maturity_gate_satisfied(&verified_m3));

        let mut whisper = SourceWhisperState::default();
        assert!(!whisper.enabled);
        whisper
            .push_annotation(SourceWhisperAnnotation {
                oa_target: "qualia://places/cotter-bend#granite-boulder-01".to_string(),
                q42_did: "did:q42:zQmGraniteSample01".to_string(),
                prov_attributed_to: "did:qi:zSpecialistFieldGeologist".to_string(),
                summary: "Calibrated granite .m64/.emf record".to_string(),
                attribution: PcPaydownAttribution {
                    free_for_natural_persons: true,
                    discharged_to_permissive_commons: true,
                    perpetual_fees_prohibited: true,
                },
            })
            .unwrap();
        assert!(whisper.visible_annotations().is_empty());
        assert!(whisper.toggle());
        assert_eq!(whisper.visible_annotations().len(), 1);

        let bad_policy = SourceWhisperAnnotation {
            oa_target: "qualia://places/cotter-bend#bad".to_string(),
            q42_did: "did:q42:zBad".to_string(),
            prov_attributed_to: "did:qi:zTest".to_string(),
            summary: String::new(),
            attribution: PcPaydownAttribution {
                free_for_natural_persons: false,
                discharged_to_permissive_commons: false,
                perpetual_fees_prohibited: true,
            },
        };
        assert!(whisper.push_annotation(bad_policy).is_err());
    }
}
