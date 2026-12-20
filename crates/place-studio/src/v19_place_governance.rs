// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! v1.9 Characterized Place (`STEP`), `CharacterizedForm` (`STEM-E`) vs.
//! `EngineeredTwin` governance, `Matter64Record` + 8-band `SpectralOpticalBands`
//! material binding, `M0-M3` + `PC-PAYDOWN-1.0` + `serene-hospitality-default`
//! publish admission gate, Assistive Micro Lens scale bounds, and structural cohorts.

use etalon_render::spectral::{
    Matter64Record, SpectralOpticalBands, WaveMatterPreset, WavebandProfile,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical calm hospitality default profile identifier.
pub const SERENE_HOSPITALITY_DEFAULT_ID: &str = "serene-hospitality-default";
/// Default Assistive Micro Lens macro upper bound (`10^2 m`).
pub const MICRO_LENS_DEFAULT_MAX_M: f64 = 100.0;
/// Default Assistive Micro Lens cellular lower bound (`10^-6 m`).
pub const MICRO_LENS_DEFAULT_MIN_M: f64 = 1e-6;
/// Reserved broadcast cohort mask (`0xFFFF_FFFF` cannot be assigned to a single cohort).
pub const RESERVED_BROADCAST_COHORT_ID: u32 = 0xFFFF_FFFF;

/// Fail-closed v1.9 governance, physical conservation, and publish-gate errors.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum PlaceGovernanceError {
    #[error(
        "v1.9 nomenclature violation: EngineeredTwin is prohibited on living biosphere source (repo='{source_repo}', category='{category}'); use CharacterizedFormStemE"
    )]
    EngineeredTwinOnLivingBiosphere {
        source_repo: String,
        category: String,
    },
    #[error("unknown WaveMatterPreset '{0}'")]
    UnknownMaterialPreset(String),
    #[error("Matter64Record validation failed: {0}")]
    Matter64Validation(String),
    #[error("SpectralOpticalBands conservation (rho + tau + alpha == 1) failed: {0}")]
    SpectralOpticalValidation(String),
    #[error(
        "invalid micro-lens scale range [{scale_min_m}, {scale_max_m}]: require finite 0 < min <= max"
    )]
    InvalidMicroLensScaleRange { scale_min_m: f64, scale_max_m: f64 },
    #[error("invalid structural cohort summary: {0}")]
    InvalidStructuralCohort(String),
    #[error("epistemic confidence_score must be finite within [0.0, 1.0], got {0}")]
    InvalidConfidenceScore(f32),
    #[error("{0:?} publish blocked: probabilistic agent self-attestation is prohibited")]
    MaturityBlockedByProbabilisticSelfAttestation(PlaceMaturityTier),
    #[error("{0:?} publish blocked: legacy HEX/sRGB color fallback cannot certify M2/M3")]
    MaturityBlockedByLegacyHexFallback(PlaceMaturityTier),
    #[error("{0:?} publish blocked: missing .m64/.emf constitutive wave-matter coupling")]
    MaturityBlockedMissingM64EmfCoupling(PlaceMaturityTier),
    #[error(
        "PC-PAYDOWN-1.0 violation: free_for_natural_persons and perpetual_fees_prohibited must be true"
    )]
    InvalidPcPaydownPolicy,
    #[error("hospitality_profile must not be empty")]
    EmptyHospitalityProfile,
}

/// Canonical v1.9 ontological entity classification (`V1.9-V1.3-RECONCILIATION-BRIDGE.md` §4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaceEntityClass {
    #[default]
    CharacterizedFormStemE,
    CharacterizedPlaceStep,
    CausalTemporalWeaveCth,
    EngineeredTwin,
}

impl PlaceEntityClass {
    pub const fn qdb_class_iri(self) -> &'static str {
        match self {
            Self::CharacterizedFormStemE => "qdb:CharacterizedForm",
            Self::CharacterizedPlaceStep => "qdb:CharacterizedPlace",
            Self::CausalTemporalWeaveCth => "qdb:CausalTemporalWeave",
            Self::EngineeredTwin => "qdb:EngineeredTwin",
        }
    }

    /// Infers canonical v1.9 entity class from repository and category metadata.
    pub fn for_repo_and_category(repo_name: &str, category: &str) -> Self {
        if is_living_biosphere_source(repo_name, category) {
            Self::CharacterizedFormStemE
        } else if repo_name.eq_ignore_ascii_case("poiesis")
            || category.to_ascii_lowercase().contains("manufactured")
        {
            Self::EngineeredTwin
        } else {
            Self::CharacterizedFormStemE
        }
    }

    /// Fail-closed guard: `EngineeredTwin` must NEVER be applied to living biosphere taxa.
    pub fn validate_against_source(
        self,
        source_repo: &str,
        category: &str,
    ) -> Result<(), PlaceGovernanceError> {
        if self == Self::EngineeredTwin && is_living_biosphere_source(source_repo, category) {
            return Err(PlaceGovernanceError::EngineeredTwinOnLivingBiosphere {
                source_repo: source_repo.to_string(),
                category: category.to_string(),
            });
        }
        Ok(())
    }
}

/// Returns `true` when repository or category metadata identifies living biosphere taxa or anatomy.
pub fn is_living_biosphere_source(source_repo: &str, category: &str) -> bool {
    let repo = source_repo.trim().to_ascii_lowercase();
    let cat = category.trim().to_ascii_lowercase();
    matches!(repo.as_str(), "eco-intent" | "anatomy" | "ecopunk" | "intenteco")
        || cat.contains("biosphere")
        || cat.contains("taxa")
        || cat.contains("taxon")
        || cat.contains("flora")
        || cat.contains("fauna")
        || cat.contains("species")
        || cat.contains("organism")
        || cat.contains("anatomy")
}

/// Calibrated `WaveMatterPreset` selectors bound to `etalon_render::spectral`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaceMaterialPresetKind {
    CarbonBlackEnamelPanel,
    TitaniumWhiteEnamelPanel,
    GraniteRock,
    EucalyptBark,
    FoliageLeaf,
    LiquidWaterInterior,
}

impl PlaceMaterialPresetKind {
    pub fn to_wave_matter_preset(self) -> WaveMatterPreset {
        match self {
            Self::CarbonBlackEnamelPanel => WaveMatterPreset::carbon_black_enamel_panel(),
            Self::TitaniumWhiteEnamelPanel => WaveMatterPreset::titanium_white_enamel_panel(),
            Self::GraniteRock => WaveMatterPreset::granite_rock(),
            Self::EucalyptBark => WaveMatterPreset::eucalypt_bark(),
            Self::FoliageLeaf => WaveMatterPreset::foliage_leaf(),
            Self::LiquidWaterInterior => WaveMatterPreset::liquid_water_interior(),
        }
    }

    pub fn from_name(name: &str) -> Result<Self, PlaceGovernanceError> {
        match name.trim().to_ascii_lowercase().as_str() {
            "carbon_black_enamel_panel" | "carbon_black" => Ok(Self::CarbonBlackEnamelPanel),
            "titanium_white_enamel_panel" | "titanium_white" => Ok(Self::TitaniumWhiteEnamelPanel),
            "granite_rock" | "granite" => Ok(Self::GraniteRock),
            "eucalypt_bark" | "bark" => Ok(Self::EucalyptBark),
            "foliage_leaf" | "leaf" => Ok(Self::FoliageLeaf),
            "liquid_water_interior" | "water" => Ok(Self::LiquidWaterInterior),
            _ => Err(PlaceGovernanceError::UnknownMaterialPreset(name.to_string())),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Matter64Record")]
struct Matter64RecordSerde {
    mass_density: f32,
    youngs_modulus: f32,
    shear_modulus: f32,
    poisson_ratio: f32,
    moisture_turgor_ratio: f32,
    thermal_capacity: f32,
    thermal_conductivity: f32,
    yield_strength: f32,
    biochemical_marker_id: u32,
    dielectric_permittivity: f32,
    acoustic_velocity_shear: f32,
    acoustic_velocity_bulk: f32,
    damping_loss_factor: f32,
    porosity: f32,
    temperature_k: f32,
    thermal_emissivity_lwir: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "SpectralOpticalBands")]
struct SpectralOpticalBandsSerde {
    rho_band: [f32; 8],
    tau_band: [f32; 8],
    alpha_band: [f32; 8],
}

/// Physical `.m64` constitutive + 8-band `.emf` spectral optical specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaceMaterialPhysicalSpec {
    pub preset_name: String,
    #[serde(with = "Matter64RecordSerde")]
    pub matter: Matter64Record,
    #[serde(with = "SpectralOpticalBandsSerde")]
    pub optical: SpectralOpticalBands,
}

impl PlaceMaterialPhysicalSpec {
    pub fn from_preset(kind: PlaceMaterialPresetKind) -> Self {
        let preset = kind.to_wave_matter_preset();
        Self {
            preset_name: preset.name.to_string(),
            matter: preset.matter,
            optical: preset.optical,
        }
    }

    pub fn from_preset_name(name: &str) -> Result<Self, PlaceGovernanceError> {
        let kind = PlaceMaterialPresetKind::from_name(name)?;
        Ok(Self::from_preset(kind))
    }

    /// Fail-closed validation via `Matter64Record::validate()` and 8-band `SpectralOpticalBands::validate()`.
    pub fn validate(&self) -> Result<(), PlaceGovernanceError> {
        self.matter
            .validate()
            .map_err(|e| PlaceGovernanceError::Matter64Validation(format!("{e:?}")))?;
        self.optical
            .validate()
            .map_err(|e| PlaceGovernanceError::SpectralOpticalValidation(format!("{e:?}")))?;
        Ok(())
    }

    /// AM1.5 clear-sky solar-band absorptance across bands `0..6`.
    pub fn solar_band_absorptance_am15(&self) -> f32 {
        self.optical
            .solar_band_absorptance(&WavebandProfile::AM15_SOLAR_1000_W_M2)
    }
}

/// Physical `[scale_min_m, scale_max_m]` range for Assistive Micro Lens uplift
/// (`10^2 m -> 10^-3 m -> 10^-6 m`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MicroLensScaleRange {
    pub scale_min_m: f64,
    pub scale_max_m: f64,
}

impl Default for MicroLensScaleRange {
    fn default() -> Self {
        Self {
            scale_min_m: MICRO_LENS_DEFAULT_MIN_M,
            scale_max_m: MICRO_LENS_DEFAULT_MAX_M,
        }
    }
}

impl MicroLensScaleRange {
    pub fn new(scale_min_m: f64, scale_max_m: f64) -> Result<Self, PlaceGovernanceError> {
        let range = Self { scale_min_m, scale_max_m };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<(), PlaceGovernanceError> {
        if !self.scale_min_m.is_finite()
            || !self.scale_max_m.is_finite()
            || self.scale_min_m <= 0.0
            || self.scale_max_m <= 0.0
            || self.scale_min_m > self.scale_max_m
        {
            return Err(PlaceGovernanceError::InvalidMicroLensScaleRange {
                scale_min_m: self.scale_min_m,
                scale_max_m: self.scale_max_m,
            });
        }
        Ok(())
    }

    pub fn covers_landscape_to_cellular_uplift(&self) -> bool {
        self.validate().is_ok()
            && self.scale_min_m <= MICRO_LENS_DEFAULT_MIN_M
            && self.scale_max_m >= MICRO_LENS_DEFAULT_MAX_M
    }
}

/// Addressable structural cohort summary matching Bridge §6.3 (`CohortDescriptor`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructuralCohortSummary {
    pub cohort_id: u32,
    pub diameter_min_m: f32,
    pub diameter_max_m: f32,
    pub matter_id: u32,
    pub flexural_rigidity_ei: f32,
}

impl StructuralCohortSummary {
    pub fn validate(&self) -> Result<(), PlaceGovernanceError> {
        if self.cohort_id == RESERVED_BROADCAST_COHORT_ID {
            return Err(PlaceGovernanceError::InvalidStructuralCohort(
                "cohort_id 0xFFFF_FFFF is reserved for broadcast".to_string(),
            ));
        }
        if !self.diameter_min_m.is_finite()
            || !self.diameter_max_m.is_finite()
            || self.diameter_min_m <= 0.0
            || self.diameter_max_m < self.diameter_min_m
        {
            return Err(PlaceGovernanceError::InvalidStructuralCohort(format!(
                "invalid diameter range [{}, {}]",
                self.diameter_min_m, self.diameter_max_m
            )));
        }
        if !self.flexural_rigidity_ei.is_finite() || self.flexural_rigidity_ei <= 0.0 {
            return Err(PlaceGovernanceError::InvalidStructuralCohort(format!(
                "flexural_rigidity_ei must be finite and > 0, got {}",
                self.flexural_rigidity_ei
            )));
        }
        Ok(())
    }
}

/// Normative `M0-M3` commons maturity tier (`qprod:CommonsMaturityTier`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlaceMaturityTier {
    #[default]
    M0,
    M1,
    M2,
    M3,
}

/// `PC-PAYDOWN-1.0` ODRL attribution metadata required prior to online publishing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct PlacePcPaydownAttribution {
    pub free_for_natural_persons: bool,
    pub discharged_to_permissive_commons: bool,
    pub perpetual_fees_prohibited: bool,
}

impl Default for PlacePcPaydownAttribution {
    fn default() -> Self {
        Self {
            free_for_natural_persons: true,
            discharged_to_permissive_commons: false,
            perpetual_fees_prohibited: true,
        }
    }
}

/// Fail-closed `M0-M3` maturity, `PC-PAYDOWN-1.0` ODRL, and `serene-hospitality-default`
/// publish admission gate for Characterized Place manifolds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceMaturityPublishGate {
    pub maturity_tier: PlaceMaturityTier,
    pub confidence_score: f32,
    pub attested_solely_by_probabilistic_agent: bool,
    pub uses_legacy_hex_color_fallback: bool,
    pub has_m64_emf_coupling: bool,
    pub hospitality_profile: String,
    pub license_attribution: PlacePcPaydownAttribution,
}

impl Default for PlaceMaturityPublishGate {
    fn default() -> Self {
        Self {
            maturity_tier: PlaceMaturityTier::M0,
            confidence_score: 0.5,
            attested_solely_by_probabilistic_agent: true,
            uses_legacy_hex_color_fallback: false,
            has_m64_emf_coupling: false,
            hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
            license_attribution: PlacePcPaydownAttribution::default(),
        }
    }
}

impl PlaceMaturityPublishGate {
    pub fn validate(&self) -> Result<(), PlaceGovernanceError> {
        if !self.confidence_score.is_finite() || !(0.0..=1.0).contains(&self.confidence_score) {
            return Err(PlaceGovernanceError::InvalidConfidenceScore(self.confidence_score));
        }
        if self.hospitality_profile.trim().is_empty() {
            return Err(PlaceGovernanceError::EmptyHospitalityProfile);
        }
        if matches!(self.maturity_tier, PlaceMaturityTier::M2 | PlaceMaturityTier::M3) {
            if self.attested_solely_by_probabilistic_agent {
                return Err(PlaceGovernanceError::MaturityBlockedByProbabilisticSelfAttestation(
                    self.maturity_tier,
                ));
            }
            if self.uses_legacy_hex_color_fallback {
                return Err(PlaceGovernanceError::MaturityBlockedByLegacyHexFallback(
                    self.maturity_tier,
                ));
            }
            if !self.has_m64_emf_coupling {
                return Err(PlaceGovernanceError::MaturityBlockedMissingM64EmfCoupling(
                    self.maturity_tier,
                ));
            }
        }
        if !self.license_attribution.free_for_natural_persons
            || !self.license_attribution.perpetual_fees_prohibited
        {
            return Err(PlaceGovernanceError::InvalidPcPaydownPolicy);
        }
        Ok(())
    }
}
