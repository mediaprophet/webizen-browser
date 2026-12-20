// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! v1.9 Instructive Direction ("Puppeteer") envelopes, addressable structural
//! cohort targets, and fail-closed `M0-M3` + `PC-PAYDOWN-1.0` + Harding `< 3 Hz`
//! scenario maturity headers matching Bridge §6.3-6.4 and `https://ns.civics.au/*`.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Broadcast cohort target mask (`0xFFFF_FFFF` = all cohorts, Bridge §6.4).
pub const COHORT_TARGET_ALL: u32 = 0xFFFF_FFFF;
/// Cohort flag bits matching Bridge §6.3 (`CohortDescriptor::flags`).
pub const COHORT_FLAG_WIND_COUPLED: u32 = 1 << 0;
pub const COHORT_FLAG_ACOUSTIC_EMITTER: u32 = 1 << 1;
pub const COHORT_FLAG_THERMAL_ACTIVE: u32 = 1 << 2;

/// Canonical calm hospitality default identifier.
pub const SERENE_HOSPITALITY_DEFAULT_ID: &str = "serene-hospitality-default";
/// Strict Harding seizure-safety upper bound on scenario strobe/pulse frequency (Hz).
pub const HARDING_MAX_FLASH_RATE_HZ: f32 = 3.0;

/// Canonical v1.9 namespaces (`https://ns.civics.au/*`).
pub const NS_QDB: &str = "https://ns.civics.au/qualiadb/core#";
pub const NS_QHMC: &str = "https://ns.civics.au/qualiadb/hmc-index#";
pub const NS_QREL: &str = "https://ns.civics.au/qualiadb/relations#";
pub const NS_VIBE: &str = "https://ns.civics.au/vibescript/runtime#";
pub const NS_WEBIZEN: &str = "https://ns.civics.au/webizen/fiduciary#";
pub const NS_XSD: &str = "http://www.w3.org/2001/XMLSchema#";

/// Fail-closed validation errors for instructive directions, cohorts, and maturity headers.
#[derive(Clone, Debug, PartialEq)]
pub enum InstructiveDirectionError {
    EmptyIdentifier(&'static str),
    InvalidIri(String),
    NonFinite(&'static str),
    MustBePositive { field: &'static str, value: f32 },
    MustBeNonNegative { field: &'static str, value: f32 },
    OutOfRange { field: &'static str, value: f32, min: f32, max: f32 },
    InvertedDiameterRange { min_m: f32, max_m: f32 },
    ReservedCohortId(u32),
    MaturityBlockedByProbabilisticSelfAttestation(ScenarioMaturityTier),
    MaturityBlockedByLegacyHexFallback(ScenarioMaturityTier),
    MaturityBlockedMissingM64EmfCoupling(ScenarioMaturityTier),
    InvalidPcPaydownPolicy,
    HardingStrobeSafetyViolation { rate_hz: f32 },
}

impl fmt::Display for InstructiveDirectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(name) => write!(f, "'{name}' must not be empty"),
            Self::InvalidIri(iri) => write!(f, "invalid IRI '{iri}'"),
            Self::NonFinite(name) => write!(f, "non-finite value in '{name}'"),
            Self::MustBePositive { field, value } => write!(f, "'{field}' must be > 0, got {value}"),
            Self::MustBeNonNegative { field, value } => write!(f, "'{field}' must be >= 0, got {value}"),
            Self::OutOfRange { field, value, min, max } => write!(f, "'{field}'={value} out of [{min}, {max}]"),
            Self::InvertedDiameterRange { min_m, max_m } => write!(f, "diameter_max_m ({max_m}) < diameter_min_m ({min_m})"),
            Self::ReservedCohortId(id) => write!(f, "cohort_id {id:#x} is reserved as COHORT_TARGET_ALL"),
            Self::MaturityBlockedByProbabilisticSelfAttestation(t) => write!(f, "{t:?} blocked: AI-only self-attestation prohibited"),
            Self::MaturityBlockedByLegacyHexFallback(t) => write!(f, "{t:?} blocked: legacy HEX/sRGB fallback prohibited"),
            Self::MaturityBlockedMissingM64EmfCoupling(t) => write!(f, "{t:?} blocked: missing .m64/.emf coupling"),
            Self::InvalidPcPaydownPolicy => write!(f, "PC-PAYDOWN-1.0 violation: natural-person free access and perpetual-fee prohibition required"),
            Self::HardingStrobeSafetyViolation { rate_hz } => write!(f, "Harding safety violation: pulse rate {rate_hz:.3} Hz must be < {HARDING_MAX_FLASH_RATE_HZ:.1} Hz"),
        }
    }
}

impl std::error::Error for InstructiveDirectionError {}

/// Instructive direction envelope mode (`aura` = continuous field, `pulse` = transient impulse).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DirectionEnvelopeMode {
    #[default]
    Aura,
    Pulse,
}

impl DirectionEnvelopeMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Aura => "aura",
            Self::Pulse => "pulse",
        }
    }

    pub const fn wire_code(self) -> u32 {
        match self {
            Self::Aura => 0,
            Self::Pulse => 1,
        }
    }
}

/// Scenario-authored Instructive Direction ("Puppeteer") envelope matching Bridge §6.4.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstructiveDirectionSpec {
    pub direction_id: String,
    pub mode: DirectionEnvelopeMode,
    pub origin_m: [f32; 3],
    pub radius_m: f32,
    pub wind_vector_m_s: [f32; 3],
    pub pressure_trough_pa: f32,
    pub start_s: f32,
    pub duration_s: f32,
    pub turbulence_intensity: f32,
    pub moisture_flux_bias: f32,
    pub target_cohort_id: u32,
    pub instrument_id: u32,
    pub flags: u32,
}

impl Default for InstructiveDirectionSpec {
    fn default() -> Self {
        Self {
            direction_id: "direction-default".to_string(),
            mode: DirectionEnvelopeMode::Aura,
            origin_m: [0.0, 0.0, 0.0],
            radius_m: 10.0,
            wind_vector_m_s: [2.0, 0.0, 0.0],
            pressure_trough_pa: 0.0,
            start_s: 0.0,
            duration_s: 4.0,
            turbulence_intensity: 0.2,
            moisture_flux_bias: 0.0,
            target_cohort_id: COHORT_TARGET_ALL,
            instrument_id: 0,
            flags: 0,
        }
    }
}

impl InstructiveDirectionSpec {
    pub fn validate(&self) -> Result<(), InstructiveDirectionError> {
        if self.direction_id.trim().is_empty() {
            return Err(InstructiveDirectionError::EmptyIdentifier("direction_id"));
        }
        check_vec3("origin_m", self.origin_m)?;
        check_positive("radius_m", self.radius_m)?;
        check_vec3("wind_vector_m_s", self.wind_vector_m_s)?;
        if !self.pressure_trough_pa.is_finite() {
            return Err(InstructiveDirectionError::NonFinite("pressure_trough_pa"));
        }
        check_non_negative("start_s", self.start_s)?;
        check_positive("duration_s", self.duration_s)?;
        check_range("turbulence_intensity", self.turbulence_intensity, 0.0, 1.0)?;
        check_range("moisture_flux_bias", self.moisture_flux_bias, -1.0, 1.0)
    }

    /// Emits canonical VibeScript `direction aura|pulse ...` syntax fail-closed.
    pub fn to_vibescript(&self) -> Result<String, InstructiveDirectionError> {
        self.validate()?;
        Ok(format!(
            "direction {} \"{}\" {{\n\
             \x20   origin_m: [{:.3}, {:.3}, {:.3}],\n\
             \x20   radius_m: {:.3},\n\
             \x20   wind_vector_m_s: [{:.3}, {:.3}, {:.3}],\n\
             \x20   pressure_trough_pa: {:.3},\n\
             \x20   start_s: {:.3},\n\
             \x20   duration_s: {:.3},\n\
             \x20   turbulence_intensity: {:.3},\n\
             \x20   moisture_flux_bias: {:.3},\n\
             \x20   target_cohort_id: {},\n\
             \x20   instrument_id: {},\n\
             \x20   flags: {}\n\
             }};\n",
            self.mode.as_str(), escape_lit(&self.direction_id),
            self.origin_m[0], self.origin_m[1], self.origin_m[2], self.radius_m,
            self.wind_vector_m_s[0], self.wind_vector_m_s[1], self.wind_vector_m_s[2],
            self.pressure_trough_pa, self.start_s, self.duration_s,
            self.turbulence_intensity, self.moisture_flux_bias,
            self.target_cohort_id, self.instrument_id, self.flags,
        ))
    }

    /// Emits canonical v1.9 N3 (`https://ns.civics.au/*`) triples for this direction envelope.
    pub fn to_v19_n3(&self, scenario_uri: &str) -> Result<String, InstructiveDirectionError> {
        self.validate()?;
        let base = validate_iri(scenario_uri)?;
        let iri = child_iri(base, &format!("direction-{}", sanitize_frag(&self.direction_id)));
        Ok(format!(
            "<{iri}> a vibe:InstructiveDirectionEnvelope ;\n\
             \x20   qrel:partOfScenario <{base}> ;\n\
             \x20   vibe:directionMode \"{}\" ;\n\
             \x20   vibe:directionModeCode {} ;\n\
             \x20   vibe:originMeters \"[{:.3},{:.3},{:.3}]\" ;\n\
             \x20   vibe:radiusMeters \"{:.3}\"^^xsd:float ;\n\
             \x20   vibe:windVectorMetersPerSecond \"[{:.3},{:.3},{:.3}]\" ;\n\
             \x20   vibe:pressureTroughPa \"{:.3}\"^^xsd:float ;\n\
             \x20   vibe:startSeconds \"{:.3}\"^^xsd:float ;\n\
             \x20   vibe:durationSeconds \"{:.3}\"^^xsd:float ;\n\
             \x20   vibe:turbulenceIntensity \"{:.3}\"^^xsd:float ;\n\
             \x20   vibe:moistureFluxBias \"{:.3}\"^^xsd:float ;\n\
             \x20   vibe:targetCohortId {} ;\n\
             \x20   vibe:instrumentId {} ;\n\
             \x20   vibe:flags {} .\n",
            self.mode.as_str(), self.mode.wire_code(),
            self.origin_m[0], self.origin_m[1], self.origin_m[2], self.radius_m,
            self.wind_vector_m_s[0], self.wind_vector_m_s[1], self.wind_vector_m_s[2],
            self.pressure_trough_pa, self.start_s, self.duration_s,
            self.turbulence_intensity, self.moisture_flux_bias,
            self.target_cohort_id, self.instrument_id, self.flags,
        ))
    }
}

/// Addressable structural cohort target matching Bridge §6.3 (`CohortDescriptor`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CohortTargetSpec {
    pub cohort_id: u32,
    pub q42_uri: String,
    pub diameter_min_m: f32,
    pub diameter_max_m: f32,
    pub matter_id: u32,
    pub flexural_rigidity_ei: f32,
    pub structural_damping: f32,
    pub flags: u32,
}

impl CohortTargetSpec {
    pub fn validate(&self) -> Result<(), InstructiveDirectionError> {
        if self.cohort_id == COHORT_TARGET_ALL {
            return Err(InstructiveDirectionError::ReservedCohortId(self.cohort_id));
        }
        validate_iri(&self.q42_uri)?;
        check_positive("diameter_min_m", self.diameter_min_m)?;
        check_positive("diameter_max_m", self.diameter_max_m)?;
        if self.diameter_max_m < self.diameter_min_m {
            return Err(InstructiveDirectionError::InvertedDiameterRange {
                min_m: self.diameter_min_m,
                max_m: self.diameter_max_m,
            });
        }
        check_positive("flexural_rigidity_ei", self.flexural_rigidity_ei)?;
        check_range("structural_damping", self.structural_damping, 0.0, 1.0)
    }

    pub fn to_v19_n3(&self, scenario_uri: &str) -> Result<String, InstructiveDirectionError> {
        self.validate()?;
        let base = validate_iri(scenario_uri)?;
        let q42 = validate_iri(&self.q42_uri)?;
        let iri = child_iri(base, &format!("cohort-{}", self.cohort_id));
        Ok(format!(
            "<{iri}> a qhmc:StructuralCohortSelector ;\n\
             \x20   qrel:partOfScenario <{base}> ;\n\
             \x20   qhmc:cohortId {} ;\n\
             \x20   qhmc:q42Target <{q42}> ;\n\
             \x20   qhmc:diameterMinMeters \"{:.4}\"^^xsd:float ;\n\
             \x20   qhmc:diameterMaxMeters \"{:.4}\"^^xsd:float ;\n\
             \x20   qhmc:matterId {} ;\n\
             \x20   qhmc:flexuralRigidityEI \"{:.4e}\"^^xsd:float ;\n\
             \x20   qhmc:structuralDamping \"{:.3}\"^^xsd:float ;\n\
             \x20   qhmc:flags {} .\n",
            self.cohort_id, self.diameter_min_m, self.diameter_max_m,
            self.matter_id, self.flexural_rigidity_ei, self.structural_damping, self.flags,
        ))
    }
}

/// Normative `M0-M3` commons maturity tier for an authored scenario / Weave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScenarioMaturityTier {
    #[default]
    M0,
    M1,
    M2,
    M3,
}

/// `PC-PAYDOWN-1.0` ODRL attribution header for scenario distribution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct ScenarioPcPaydownPolicy {
    pub free_for_natural_persons: bool,
    pub discharged_to_permissive_commons: bool,
    pub perpetual_fees_prohibited: bool,
}

impl Default for ScenarioPcPaydownPolicy {
    fn default() -> Self {
        Self {
            free_for_natural_persons: true,
            discharged_to_permissive_commons: false,
            perpetual_fees_prohibited: true,
        }
    }
}

/// Fail-closed scenario maturity, `PC-PAYDOWN-1.0` ODRL, and Harding `< 3 Hz` safety header.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScenarioMaturityHeader {
    pub maturity_tier: ScenarioMaturityTier,
    pub confidence_score: f32,
    pub attested_solely_by_probabilistic_agent: bool,
    pub uses_legacy_hex_color_fallback: bool,
    pub has_m64_emf_coupling: bool,
    pub hospitality_profile: String,
    pub max_trigger_pulse_rate_hz: f32,
    pub license_policy: ScenarioPcPaydownPolicy,
}

impl Default for ScenarioMaturityHeader {
    fn default() -> Self {
        Self {
            maturity_tier: ScenarioMaturityTier::M0,
            confidence_score: 0.5,
            attested_solely_by_probabilistic_agent: true,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: false,
            hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
            max_trigger_pulse_rate_hz: 1.0,
            license_policy: ScenarioPcPaydownPolicy::default(),
        }
    }
}

impl ScenarioMaturityHeader {
    pub fn validate(&self) -> Result<(), InstructiveDirectionError> {
        check_range("confidence_score", self.confidence_score, 0.0, 1.0)?;
        if self.hospitality_profile.trim().is_empty() {
            return Err(InstructiveDirectionError::EmptyIdentifier("hospitality_profile"));
        }
        if matches!(self.maturity_tier, ScenarioMaturityTier::M2 | ScenarioMaturityTier::M3) {
            if self.attested_solely_by_probabilistic_agent {
                return Err(InstructiveDirectionError::MaturityBlockedByProbabilisticSelfAttestation(
                    self.maturity_tier,
                ));
            }
            if self.uses_legacy_hex_color_fallback {
                return Err(InstructiveDirectionError::MaturityBlockedByLegacyHexFallback(
                    self.maturity_tier,
                ));
            }
            if !self.has_m64_emf_coupling {
                return Err(InstructiveDirectionError::MaturityBlockedMissingM64EmfCoupling(
                    self.maturity_tier,
                ));
            }
        }
        if !self.license_policy.free_for_natural_persons || !self.license_policy.perpetual_fees_prohibited {
            return Err(InstructiveDirectionError::InvalidPcPaydownPolicy);
        }
        if !self.max_trigger_pulse_rate_hz.is_finite()
            || self.max_trigger_pulse_rate_hz < 0.0
            || self.max_trigger_pulse_rate_hz >= HARDING_MAX_FLASH_RATE_HZ
        {
            return Err(InstructiveDirectionError::HardingStrobeSafetyViolation { rate_hz: self.max_trigger_pulse_rate_hz });
        }
        Ok(())
    }

    pub fn to_v19_n3(&self, scenario_uri: &str) -> Result<String, InstructiveDirectionError> {
        self.validate()?;
        let base = validate_iri(scenario_uri)?;
        Ok(format!(
            "<{base}> a qdb:CausalTemporalWeave ;\n\
             \x20   qdb:maturityTier \"{:?}\" ;\n\
             \x20   qdb:confidenceScore \"{:.3}\"^^xsd:float ;\n\
             \x20   webizen:hospitalityProfile \"{}\" ;\n\
             \x20   webizen:maxTriggerPulseRateHz \"{:.3}\"^^xsd:float ;\n\
             \x20   webizen:freeForNaturalPersons {} ;\n\
             \x20   webizen:dischargedToPermissiveCommons {} ;\n\
             \x20   webizen:perpetualFeesProhibited {} .\n",
            self.maturity_tier,
            self.confidence_score,
            escape_lit(&self.hospitality_profile),
            self.max_trigger_pulse_rate_hz,
            self.license_policy.free_for_natural_persons,
            self.license_policy.discharged_to_permissive_commons,
            self.license_policy.perpetual_fees_prohibited,
        ))
    }
}

/// Fail-closed Harding `< 3 Hz` cadence guard across pulse direction schedules.
pub fn validate_pulse_trigger_cadence(
    directions: &[InstructiveDirectionSpec],
) -> Result<(), InstructiveDirectionError> {
    let mut pulse_starts: Vec<f32> = directions
        .iter()
        .filter(|d| d.mode == DirectionEnvelopeMode::Pulse)
        .map(|d| d.start_s)
        .collect();
    for s in &pulse_starts {
        if !s.is_finite() || *s < 0.0 {
            return Err(InstructiveDirectionError::MustBeNonNegative { field: "start_s", value: *s });
        }
    }
    pulse_starts.sort_by(f32::total_cmp);
    for pair in pulse_starts.windows(2) {
        let dt = pair[1] - pair[0];
        let rate_hz = if dt <= 0.0 { f32::INFINITY } else { 1.0 / dt };
        if rate_hz >= HARDING_MAX_FLASH_RATE_HZ {
            return Err(InstructiveDirectionError::HardingStrobeSafetyViolation { rate_hz });
        }
    }
    Ok(())
}

fn check_vec3(field: &'static str, v: [f32; 3]) -> Result<(), InstructiveDirectionError> {
    if v.iter().all(|c| c.is_finite()) { Ok(()) } else { Err(InstructiveDirectionError::NonFinite(field)) }
}

fn check_positive(field: &'static str, value: f32) -> Result<(), InstructiveDirectionError> {
    if !value.is_finite() { return Err(InstructiveDirectionError::NonFinite(field)); }
    if value <= 0.0 { return Err(InstructiveDirectionError::MustBePositive { field, value }); }
    Ok(())
}

fn check_non_negative(field: &'static str, value: f32) -> Result<(), InstructiveDirectionError> {
    if !value.is_finite() { return Err(InstructiveDirectionError::NonFinite(field)); }
    if value < 0.0 { return Err(InstructiveDirectionError::MustBeNonNegative { field, value }); }
    Ok(())
}

fn check_range(field: &'static str, value: f32, min: f32, max: f32) -> Result<(), InstructiveDirectionError> {
    if !value.is_finite() { return Err(InstructiveDirectionError::NonFinite(field)); }
    if !(min..=max).contains(&value) { return Err(InstructiveDirectionError::OutOfRange { field, value, min, max }); }
    Ok(())
}

fn validate_iri(iri: &str) -> Result<&str, InstructiveDirectionError> {
    let trimmed = iri.trim();
    if trimmed.is_empty() || !trimmed.contains(':') || trimmed.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\')
    }) {
        return Err(InstructiveDirectionError::InvalidIri(iri.to_string()));
    }
    Ok(trimmed)
}

fn child_iri(base: &str, suffix: &str) -> String {
    let b = base.trim_end_matches('#');
    format!("{b}{}{suffix}", if b.contains('#') { '-' } else { '#' })
}

fn escape_lit(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn sanitize_frag(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}
