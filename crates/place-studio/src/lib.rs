// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Place Discovery, Multi-Repo Local Asset Catalog, Two-Tier `.10d` Constituency
//! (`AREF` / `INST` / `IOVR`) Manifold Authoring, Local Project Saving, and
//! Publish-Pipeline Queueing for Webizen Dual-Stack Browser.

pub mod catalog;
pub mod manifold;
pub mod publish;

pub use catalog::{AssetFormat, AssetRepoRoot, DiscoveredAsset, MultiRepoAssetCatalog};
pub use manifold::{
    GeoCoordinate, InstanceOverride, PlaceInfo, PlaceManifoldProject, PlacedAssetInstance,
    Transform3d, starter_places,
};
pub use publish::{
    PlacePublishJob, PublishStage, PublishTarget, PublishValidationReport, validate_for_publish,
};
