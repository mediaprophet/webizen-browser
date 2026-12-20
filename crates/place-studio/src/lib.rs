// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Characterized Place (`STEP`) Discovery, Multi-Repo Local Catalog, Two-Tier `.10d`
//! Constituency (`AREF` / `INST` / `IOVR`) Authoring, `Matter64Record` / `.emf` Governance,
//! Local Project Saving, and `M0-M3` Publish-Pipeline Queueing for Webizen Dual-Stack Browser.

pub mod catalog;
pub mod manifold;
pub mod publish;
pub mod v19_place_governance;
#[cfg(test)]
mod v19_place_governance_tests;

pub use catalog::{AssetFormat, AssetRepoRoot, DiscoveredAsset, MultiRepoAssetCatalog};
pub use manifold::{
    GeoCoordinate, InstanceOverride, PlaceInfo, PlaceManifoldProject, PlacedAssetInstance,
    Transform3d, starter_places,
};
pub use publish::{
    PlacePublishJob, PublishStage, PublishTarget, PublishValidationReport, validate_for_publish,
};
pub use v19_place_governance::{
    MICRO_LENS_DEFAULT_MAX_M, MICRO_LENS_DEFAULT_MIN_M, MicroLensScaleRange, PlaceEntityClass,
    PlaceGovernanceError, PlaceMaterialPhysicalSpec, PlaceMaterialPresetKind,
    PlaceMaturityPublishGate, PlaceMaturityTier, PlacePcPaydownAttribution,
    RESERVED_BROADCAST_COHORT_ID, SERENE_HOSPITALITY_DEFAULT_ID, StructuralCohortSummary,
    is_living_biosphere_source,
};
