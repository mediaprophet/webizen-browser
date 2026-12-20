// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Validation and downstream processing/publishing job queue for local Place manifolds.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::manifold::PlaceManifoldProject;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PublishTarget {
    LocalSynthSeal10dV2,
    WebizenHostQcdn,
    SolidPodPlaceContainer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PublishStage {
    DraftLocal,
    ValidatedForProcessing,
    QueuedForSynthSeal,
    ReadyToPublishOnline,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishValidationReport {
    pub passed: bool,
    pub checks: Vec<String>,
    pub blockers: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlacePublishJob {
    pub job_id: String,
    pub place_uri: String,
    pub local_dir: Option<PathBuf>,
    pub target: PublishTarget,
    pub stage: PublishStage,
    pub validation: PublishValidationReport,
}

/// Validates that a local Place manifold is structurally ready for Synth `.10d` v2 sealing
/// and downstream online publication as a Place.
pub fn validate_for_publish(project: &PlaceManifoldProject) -> PublishValidationReport {
    let mut checks = Vec::new();
    let mut blockers = Vec::new();

    if project.place.slug.trim().is_empty() || project.place.name.trim().is_empty() {
        blockers.push("Place requires a non-empty slug and name".to_string());
    } else {
        checks.push(format!("Place identity valid: {}", project.place.place_uri));
    }

    if !(-90.0..=90.0).contains(&project.place.coordinate.latitude)
        || !(-180.0..=180.0).contains(&project.place.coordinate.longitude)
    {
        blockers.push("Geographic coordinates out of WGS84 range".to_string());
    } else {
        checks.push(format!(
            "WGS84 anchor valid ({:.4}, {:.4})",
            project.place.coordinate.latitude, project.place.coordinate.longitude
        ));
    }

    if project.instances.is_empty() {
        blockers.push("Add at least one asset instance to the place manifold before publishing".to_string());
    } else {
        checks.push(format!(
            "Two-tier AREF/INST constituency declared for {} asset instance(s)",
            project.instances.len()
        ));
    }

    if project.local_save_dir.is_none() {
        blockers.push("Save the Characterized Place locally first so Synth/publisher can seal the manifest".to_string());
    } else {
        checks.push("Local manifold manifest persisted to disk".to_string());
    }

    match project.publish_gate.validate() {
        Ok(()) => checks.push(format!(
            "v1.9 publish gate passed ({:?}, hospitality={}, PC-PAYDOWN-1.0)",
            project.publish_gate.maturity_tier, project.publish_gate.hospitality_profile
        )),
        Err(err) => blockers.push(err.to_string()),
    }

    if let Err(err) = project.micro_lens_scale_range.validate() {
        blockers.push(err.to_string());
    }

    for inst in &project.instances {
        let category = inst.overrides.tags.get(1).map(String::as_str).unwrap_or("");
        if let Err(err) = inst
            .entity_class
            .validate_against_source(&inst.source_repo, category)
        {
            blockers.push(format!("{}: {err}", inst.instance_id));
        }
        if let Err(err) = inst.micro_lens_scale_range.validate() {
            blockers.push(format!("{}: {err}", inst.instance_id));
        }
        if let Some(ref mat) = inst.material_spec
            && let Err(err) = mat.validate()
        {
            blockers.push(format!("{}: {err}", inst.instance_id));
        }
        for cohort in &inst.cohorts {
            if let Err(err) = cohort.validate() {
                blockers.push(format!("{}: {err}", inst.instance_id));
            }
        }
    }

    PublishValidationReport {
        passed: blockers.is_empty(),
        checks,
        blockers,
    }
}

impl PlacePublishJob {
    pub fn queue(project: &PlaceManifoldProject, target: PublishTarget) -> Self {
        let validation = validate_for_publish(project);
        let stage = if validation.passed {
            PublishStage::QueuedForSynthSeal
        } else {
            PublishStage::DraftLocal
        };
        Self {
            job_id: format!("pub-{}", project.place.slug),
            place_uri: project.place.place_uri.clone(),
            local_dir: project.local_save_dir.clone(),
            target,
            stage,
            validation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{AssetFormat, DiscoveredAsset};
    use crate::manifold::starter_places;

    #[test]
    fn saves_place_manifold_locally_and_validates_publish_job() {
        let place = starter_places().into_iter().next().expect("starter place");
        let mut proj = PlaceManifoldProject::new(place);

        // Before adding assets or saving, publish validation reports blockers.
        let initial = validate_for_publish(&proj);
        assert!(!initial.passed);

        let sample = DiscoveredAsset {
            slug: "acacia-pycnantha".to_string(),
            display_name: "Acacia Pycnantha".to_string(),
            repo_name: "eco-intent".to_string(),
            category: "Biosphere Taxa".to_string(),
            directory: PathBuf::from(r"C:\github\eco-intent\acacia-pycnantha"),
            primary_artifact: Some(PathBuf::from(r"C:\github\eco-intent\acacia-pycnantha\model.10d")),
            formats: vec![AssetFormat::Holo10d],
            has_manifest_q42: true,
            asset_uri: "qualia://assets/eco-intent/acacia-pycnantha".to_string(),
        };
        proj.add_discovered_asset(&sample);
        let scene = proj.to_render_scene();
        assert_eq!(scene.nodes.len(), 2);

        let tmp = std::env::temp_dir().join("webizen-browser-place-studio-test");
        let saved = proj
            .save_locally(&tmp, Some("// test vibe"), Some("@prefix ex: <qualia://test/> ."))
            .expect("save locally");
        assert!(saved.join("manifest.q42.yaml").exists());
        assert!(saved.join("place_manifold.json").exists());

        let job = PlacePublishJob::queue(&proj, PublishTarget::WebizenHostQcdn);
        assert!(job.validation.passed);
        assert_eq!(job.stage, PublishStage::QueuedForSynthSeal);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
