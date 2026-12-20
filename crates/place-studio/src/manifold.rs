// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Local Place Manifold authoring with Two-Tier `.10d` Constituency (`AREF` / `INST` / `IOVR`),
//! live `RenderScene` projection into `viewport-webizen-3d`, and local project persistence.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use etalon_render::webizen_core::scene_contract::{
    RenderScene, SceneCamera, SceneEdge, SceneNode, ScenePoint,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog::DiscoveredAsset;
use crate::v19_place_governance::{
    MicroLensScaleRange, PlaceEntityClass, PlaceGovernanceError, PlaceMaterialPhysicalSpec,
    PlaceMaturityPublishGate, StructuralCohortSummary,
};

#[derive(Debug, Error)]
pub enum PlaceIoError {
    #[error("I/O error saving/loading place '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoCoordinate {
    pub latitude: f64,
    pub longitude: f64,
    pub elevation_m: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaceInfo {
    pub slug: String,
    pub name: String,
    pub region: String,
    pub description: String,
    pub coordinate: GeoCoordinate,
    pub radius_m: f64,
    pub place_uri: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform3d {
    pub position: [f64; 3],
    pub rotation_euler_deg: [f64; 3],
    pub scale: [f64; 3],
}

impl Default for Transform3d {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }
    }
}

/// Per-instance override (`IOVR`) attached to a placed Characterized Form or Engineered Twin
/// without mutating leaf `.10d` containers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceOverride {
    pub display_label: Option<String>,
    pub accent_color_hex: Option<String>,
    pub tags: Vec<String>,
    pub properties: BTreeMap<String, String>,
}

/// Two-tier constituency instance (`AREF` + `INST` + `IOVR`) placed inside a Characterized Place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacedAssetInstance {
    pub instance_id: String,
    pub asset_slug: String,
    pub asset_uri: String,
    pub source_repo: String,
    pub local_artifact_path: Option<PathBuf>,
    pub transform: Transform3d,
    pub overrides: InstanceOverride,
    #[serde(default)]
    pub entity_class: PlaceEntityClass,
    #[serde(default)]
    pub material_spec: Option<PlaceMaterialPhysicalSpec>,
    #[serde(default)]
    pub micro_lens_scale_range: MicroLensScaleRange,
    #[serde(default)]
    pub cohorts: Vec<StructuralCohortSummary>,
}

const fn default_place_entity_class() -> PlaceEntityClass {
    PlaceEntityClass::CharacterizedPlaceStep
}

/// Authorable local Characterized Place (`STEP`) manifold ready for local save and publishing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaceManifoldProject {
    pub schema: String,
    pub place: PlaceInfo,
    pub instances: Vec<PlacedAssetInstance>,
    pub scenario_vibe_path: Option<String>,
    pub scenario_n3_path: Option<String>,
    pub local_save_dir: Option<PathBuf>,
    #[serde(default = "default_place_entity_class")]
    pub entity_class: PlaceEntityClass,
    #[serde(default)]
    pub publish_gate: PlaceMaturityPublishGate,
    #[serde(default)]
    pub micro_lens_scale_range: MicroLensScaleRange,
}

impl PlaceManifoldProject {
    pub fn new(place: PlaceInfo) -> Self {
        Self {
            schema: "yaml-ld-q42/v2-place-manifold".to_string(),
            place,
            instances: Vec::new(),
            scenario_vibe_path: None,
            scenario_n3_path: None,
            local_save_dir: None,
            entity_class: PlaceEntityClass::CharacterizedPlaceStep,
            publish_gate: PlaceMaturityPublishGate::default(),
            micro_lens_scale_range: MicroLensScaleRange::default(),
        }
    }

    /// Places a discovered Characterized Form or Engineered Twin on a radial spiral so items never stack.
    pub fn add_discovered_asset(&mut self, asset: &DiscoveredAsset) -> &PlacedAssetInstance {
        let idx = self.instances.len();
        let angle = (idx as f64) * 1.15;
        let radius = 0.8 + ((idx as f64) * 0.28).min(3.5);
        let x = angle.cos() * radius;
        let z = angle.sin() * radius;
        let y = ((idx % 3) as f64 - 1.0) * 0.25;

        let instance_id = format!("inst-{}-{:03}", asset.slug, idx + 1);
        let accent = match asset.repo_name.as_str() {
            "eco-intent" => "#34d399",
            "poiesis" => "#fbbf24",
            "anatomy" => "#f472b6",
            "ecopunk" => "#2dd4bf",
            _ => "#818cf8",
        };
        let entity_class = PlaceEntityClass::for_repo_and_category(&asset.repo_name, &asset.category);

        self.instances.push(PlacedAssetInstance {
            instance_id,
            asset_slug: asset.slug.clone(),
            asset_uri: asset.asset_uri.clone(),
            source_repo: asset.repo_name.clone(),
            local_artifact_path: asset.primary_artifact.clone(),
            transform: Transform3d {
                position: [x, y, z],
                ..Transform3d::default()
            },
            overrides: InstanceOverride {
                display_label: Some(asset.display_name.clone()),
                accent_color_hex: Some(accent.to_string()),
                tags: vec![asset.repo_name.clone(), asset.category.clone()],
                properties: BTreeMap::new(),
            },
            entity_class,
            material_spec: None,
            micro_lens_scale_range: MicroLensScaleRange::default(),
            cohorts: Vec::new(),
        });
        self.instances.last().expect("just pushed")
    }

    /// Binds a validated `.m64` + 8-band `.emf` `PlaceMaterialPhysicalSpec` to a placed instance.
    pub fn set_instance_material_spec(
        &mut self,
        instance_id: &str,
        spec: PlaceMaterialPhysicalSpec,
    ) -> Result<bool, PlaceGovernanceError> {
        spec.validate()?;
        if let Some(inst) = self.instances.iter_mut().find(|i| i.instance_id == instance_id) {
            inst.material_spec = Some(spec);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Attaches a validated `StructuralCohortSummary` to a placed instance.
    pub fn add_instance_cohort(
        &mut self,
        instance_id: &str,
        cohort: StructuralCohortSummary,
    ) -> Result<bool, PlaceGovernanceError> {
        cohort.validate()?;
        if let Some(inst) = self.instances.iter_mut().find(|i| i.instance_id == instance_id) {
            inst.cohorts.push(cohort);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn remove_instance(&mut self, instance_id: &str) -> bool {
        if let Some(pos) = self
            .instances
            .iter()
            .position(|i| i.instance_id == instance_id)
        {
            self.instances.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn nudge_instance(&mut self, instance_id: &str, dx: f64, dy: f64, dz: f64) -> bool {
        if let Some(inst) = self
            .instances
            .iter_mut()
            .find(|i| i.instance_id == instance_id)
        {
            inst.transform.position[0] += dx;
            inst.transform.position[1] += dy;
            inst.transform.position[2] += dz;
            true
        } else {
            false
        }
    }

    pub fn scale_instance(&mut self, instance_id: &str, factor: f64) -> bool {
        if let Some(inst) = self
            .instances
            .iter_mut()
            .find(|i| i.instance_id == instance_id)
        {
            for s in &mut inst.transform.scale {
                *s = (*s * factor).clamp(0.1, 20.0);
            }
            true
        } else {
            false
        }
    }

    /// Projects this local Place manifold directly into a live `RenderScene` for `viewport-webizen-3d`.
    pub fn to_render_scene(&self) -> RenderScene {
        let mut scene = RenderScene::new();
        scene.set_background("#0b1120");
        scene.camera = SceneCamera::default();

        let center = ScenePoint {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        scene.add_node(SceneNode {
            id: self.place.place_uri.clone(),
            position: center,
            color: "#38bdf8".to_string(),
            radius: 20.0,
            alpha: 0.98,
            is_inferencing: true,
            pulse_rate: 0.6,
            ..SceneNode::default()
        });

        for inst in &self.instances {
            let pos = ScenePoint {
                x: inst.transform.position[0],
                y: inst.transform.position[1],
                z: inst.transform.position[2],
            };
            let color = inst
                .overrides
                .accent_color_hex
                .clone()
                .unwrap_or_else(|| "#34d399".to_string());
            scene.add_node(SceneNode {
                id: inst.instance_id.clone(),
                position: pos,
                color,
                radius: 13.0,
                alpha: 0.94,
                is_inferencing: false,
                pulse_rate: 0.25,
                ..SceneNode::default()
            });
            scene.edges.push(SceneEdge {
                from: center,
                to: pos,
                color: "#334155".to_string(),
                width: 1.5,
                alpha: 0.8,
            });
        }

        scene
    }

    /// Saves the local Place manifold (`place_manifold.json`, `manifest.q42.yaml`, and optional
    /// compiled scenario `.vibe` / `.n3`) to disk so it can be processed & published online.
    pub fn save_locally(
        &mut self,
        target_dir: impl AsRef<Path>,
        scenario_vibe: Option<&str>,
        scenario_n3: Option<&str>,
    ) -> Result<PathBuf, PlaceIoError> {
        let dir = target_dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir).map_err(|source| PlaceIoError::Io {
            path: dir.display().to_string(),
            source,
        })?;

        if let Some(vibe_src) = scenario_vibe {
            let vibe_path = dir.join("scenario.vibe");
            fs::write(&vibe_path, vibe_src).map_err(|source| PlaceIoError::Io {
                path: vibe_path.display().to_string(),
                source,
            })?;
            self.scenario_vibe_path = Some("scenario.vibe".to_string());
        }

        if let Some(n3_src) = scenario_n3 {
            let n3_path = dir.join("scenario.n3");
            fs::write(&n3_path, n3_src).map_err(|source| PlaceIoError::Io {
                path: n3_path.display().to_string(),
                source,
            })?;
            self.scenario_n3_path = Some("scenario.n3".to_string());
        }

        self.local_save_dir = Some(dir.clone());

        // Write machine-readable manifold JSON
        let json_path = dir.join("place_manifold.json");
        let json_body = serde_json::to_string_pretty(self)?;
        fs::write(&json_path, json_body).map_err(|source| PlaceIoError::Io {
            path: json_path.display().to_string(),
            source,
        })?;

        // Write human-readable yaml-ld-q42 v2 place manifest (L0-L6 + two-tier AREF/INST)
        let manifest_path = dir.join("manifest.q42.yaml");
        let yaml = self.render_q42_yaml_manifest();
        fs::write(&manifest_path, yaml).map_err(|source| PlaceIoError::Io {
            path: manifest_path.display().to_string(),
            source,
        })?;

        Ok(dir)
    }

    pub fn render_q42_yaml_manifest(&self) -> String {
        let mut out = format!(
            "# Webizen Characterized Place Manifest (Two-Tier AREF/INST Constituency)\n\
             schema: yaml-ld-q42/v2\n\
             entity_class: \"{}\"\n\
             hospitality_profile: \"{}\"\n\
             maturity_tier: \"{:?}\"\n\
             pc_paydown_free_for_natural_persons: {}\n\
             pc_paydown_perpetual_fees_prohibited: {}\n\
             place_uri: \"{}\"\n\
             slug: \"{}\"\n\
             name: \"{}\"\n\
             region: \"{}\"\n\
             coordinate:\n\
             \x20 latitude: {}\n\
             \x20 longitude: {}\n\
             \x20 elevation_m: {}\n\
             radius_m: {}\n\
             layers: [L0, L1, L5]\n\
             constituency_mode: two-tier-aref-inst\n\
             instances:\n",
            self.entity_class.qdb_class_iri(),
            escape_yaml_quoted(&self.publish_gate.hospitality_profile),
            self.publish_gate.maturity_tier,
            self.publish_gate.license_attribution.free_for_natural_persons,
            self.publish_gate.license_attribution.perpetual_fees_prohibited,
            escape_yaml_quoted(&self.place.place_uri),
            escape_yaml_quoted(&self.place.slug),
            escape_yaml_quoted(&self.place.name),
            escape_yaml_quoted(&self.place.region),
            self.place.coordinate.latitude,
            self.place.coordinate.longitude,
            self.place.coordinate.elevation_m,
            self.place.radius_m,
        );
        for inst in &self.instances {
            out.push_str(&format!(
                "  - id: \"{}\"\n    entity_class: \"{}\"\n    aref: \"{}\"\n    repo: \"{}\"\n    position: [{:.3}, {:.3}, {:.3}]\n",
                escape_yaml_quoted(&inst.instance_id),
                inst.entity_class.qdb_class_iri(),
                escape_yaml_quoted(&inst.asset_uri),
                escape_yaml_quoted(&inst.source_repo),
                inst.transform.position[0],
                inst.transform.position[1],
                inst.transform.position[2],
            ));
        }
        out
    }
}

fn escape_yaml_quoted(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

/// Starter places users can select immediately or replace with any custom lat/lon place search.
pub fn starter_places() -> Vec<PlaceInfo> {
    vec![
        PlaceInfo {
            slug: "canberra-commons-precinct".to_string(),
            name: "Canberra Commons Precinct".to_string(),
            region: "ACT, Australia".to_string(),
            description: "Civic & biosphere commons plaza ready for native flora and community pavilions."
                .to_string(),
            coordinate: GeoCoordinate {
                latitude: -35.2809,
                longitude: 149.1300,
                elevation_m: 577.0,
            },
            radius_m: 450.0,
            place_uri: "qualia://place/canberra-commons-precinct".to_string(),
        },
        PlaceInfo {
            slug: "airlie-beach-lagoon-esplanade".to_string(),
            name: "Airlie Beach Lagoon Esplanade".to_string(),
            region: "Queensland, Australia".to_string(),
            description: "Coastal esplanade manifold connecting marine & civic environments."
                .to_string(),
            coordinate: GeoCoordinate {
                latitude: -20.2681,
                longitude: 148.7169,
                elevation_m: 6.0,
            },
            radius_m: 350.0,
            place_uri: "qualia://place/airlie-beach-lagoon-esplanade".to_string(),
        },
        PlaceInfo {
            slug: "anu-kambri-cultural-pavilion".to_string(),
            name: "ANU Kambri Cultural Pavilion".to_string(),
            region: "Acton, ACT, Australia".to_string(),
            description: "Campus gathering place for interactive civics scenarios and exhibitions."
                .to_string(),
            coordinate: GeoCoordinate {
                latitude: -35.2777,
                longitude: 149.1185,
                elevation_m: 565.0,
            },
            radius_m: 250.0,
            place_uri: "qualia://place/anu-kambri-cultural-pavilion".to_string(),
        },
    ]
}
