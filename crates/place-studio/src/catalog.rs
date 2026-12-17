// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Multi-repository local asset discovery across `eco-intent`, `poiesis`, `anatomy`,
//! `ecopunk`, `synth/production`, and any user-configured local asset directories.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetFormat {
    Holo10d,
    HmcBundle,
    Q42Vault,
    VibeScript,
    GltfBinary,
    GltfJson,
}

impl AssetFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "10d" => Some(Self::Holo10d),
            "hmc" => Some(Self::HmcBundle),
            "q42" => Some(Self::Q42Vault),
            "vibe" => Some(Self::VibeScript),
            "glb" => Some(Self::GltfBinary),
            "gltf" => Some(Self::GltfJson),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Holo10d => ".10d",
            Self::HmcBundle => ".hmc",
            Self::Q42Vault => ".q42",
            Self::VibeScript => ".vibe",
            Self::GltfBinary => ".glb",
            Self::GltfJson => ".gltf",
        }
    }
}

/// Configured local repository root scanned for reusable assets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetRepoRoot {
    pub repo_name: String,
    pub category: String,
    pub root_path: PathBuf,
}

/// Indexed asset discovered across one of the local repositories.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredAsset {
    pub slug: String,
    pub display_name: String,
    pub repo_name: String,
    pub category: String,
    pub directory: PathBuf,
    pub primary_artifact: Option<PathBuf>,
    pub formats: Vec<AssetFormat>,
    pub has_manifest_q42: bool,
    pub asset_uri: String,
}

/// Multi-repo catalog indexing local assets without mutating source repositories.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MultiRepoAssetCatalog {
    pub roots: Vec<AssetRepoRoot>,
    pub assets: Vec<DiscoveredAsset>,
}

impl MultiRepoAssetCatalog {
    /// Returns the default local ecosystem asset roots, resolving sibling directories relative
    /// to the current workspace parent (with `C:\github` fallback on Windows).
    pub fn default_ecosystem_roots() -> Vec<AssetRepoRoot> {
        let base = std::env::current_dir()
            .ok()
            .and_then(|d| d.parent().map(|p| p.to_path_buf()))
            .filter(|p| p.join("synth").exists() || p.join("ecopunk").exists())
            .unwrap_or_else(|| PathBuf::from(r"C:\github"));
        vec![
            AssetRepoRoot {
                repo_name: "eco-intent".to_string(),
                category: "Biosphere Taxa".to_string(),
                root_path: base.join("eco-intent"),
            },
            AssetRepoRoot {
                repo_name: "poiesis".to_string(),
                category: "Made-World Things & Places".to_string(),
                root_path: base.join("poiesis"),
            },
            AssetRepoRoot {
                repo_name: "anatomy".to_string(),
                category: "Anatomy".to_string(),
                root_path: base.join("anatomy"),
            },
            AssetRepoRoot {
                repo_name: "ecopunk".to_string(),
                category: "Ecopunk Production".to_string(),
                root_path: base.join("ecopunk"),
            },
            AssetRepoRoot {
                repo_name: "synth".to_string(),
                category: "Synth Production".to_string(),
                root_path: base.join("synth").join("production"),
            },
        ]
    }

    pub fn with_default_roots() -> Self {
        Self {
            roots: Self::default_ecosystem_roots(),
            assets: Vec::new(),
        }
    }

    pub fn add_root(&mut self, root: AssetRepoRoot) {
        if !self.roots.iter().any(|r| r.root_path == root.root_path) {
            self.roots.push(root);
        }
    }

    /// Scans top-level asset slug folders across all configured roots (bounded per root
    /// so UI discovery stays fast even across 20,000+ files).
    pub fn scan_all(&mut self, max_per_repo: usize) -> usize {
        self.assets.clear();
        let roots = self.roots.clone();
        for root in &roots {
            if !root.root_path.exists() {
                continue;
            }
            let Ok(entries) = fs::read_dir(&root.root_path) else {
                continue;
            };
            let mut found_in_repo = 0usize;
            for entry in entries.flatten() {
                if found_in_repo >= max_per_repo {
                    break;
                }
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.starts_with('.') || name == "target" || name == "node_modules" {
                    continue;
                }
                if let Some(asset) = inspect_asset_directory(&path, name, root) {
                    self.assets.push(asset);
                    found_in_repo += 1;
                }
            }
        }
        self.assets.sort_by(|a, b| a.slug.cmp(&b.slug));
        self.assets.len()
    }

    /// Case-insensitive search across slug, display name, repo name, and category.
    pub fn search(&self, query: &str, repo_filter: Option<&str>) -> Vec<&DiscoveredAsset> {
        let q = query.trim().to_ascii_lowercase();
        self.assets
            .iter()
            .filter(|a| {
                if let Some(rf) = repo_filter
                    && !rf.is_empty()
                    && !rf.eq_ignore_ascii_case("all")
                    && !a.repo_name.eq_ignore_ascii_case(rf)
                {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                a.slug.to_ascii_lowercase().contains(&q)
                    || a.display_name.to_ascii_lowercase().contains(&q)
                    || a.repo_name.to_ascii_lowercase().contains(&q)
                    || a.category.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }
}

fn inspect_asset_directory(
    dir: &Path,
    slug: &str,
    root: &AssetRepoRoot,
) -> Option<DiscoveredAsset> {
    let mut formats = Vec::new();
    let mut primary_artifact: Option<PathBuf> = None;
    let mut has_manifest_q42 = false;

    collect_shallow_artifacts(dir, 0, 2, &mut formats, &mut primary_artifact, &mut has_manifest_q42);

    if formats.is_empty() && !has_manifest_q42 {
        return None;
    }

    let display_name = slug
        .replace(['-', '_'], " ")
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    Some(DiscoveredAsset {
        slug: slug.to_string(),
        display_name,
        repo_name: root.repo_name.clone(),
        category: root.category.clone(),
        directory: dir.to_path_buf(),
        primary_artifact,
        formats,
        has_manifest_q42,
        asset_uri: format!("qualia://assets/{}/{}", root.repo_name, slug),
    })
}

fn collect_shallow_artifacts(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    formats: &mut Vec<AssetFormat>,
    primary_artifact: &mut Option<PathBuf>,
    has_manifest_q42: &mut bool,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(fname) = path.file_name().and_then(|n| n.to_str())
                && fname.eq_ignore_ascii_case("manifest.q42.yaml")
            {
                *has_manifest_q42 = true;
            }
            if let Some(ext) = path.extension().and_then(|e| e.to_str())
                && let Some(fmt) = AssetFormat::from_extension(ext)
            {
                if !formats.contains(&fmt) {
                    formats.push(fmt);
                }
                // Prioritize .10d > .hmc > .vibe > .glb as the primary reference artifact.
                let replace_primary = match (primary_artifact.as_ref(), fmt) {
                    (None, _) => true,
                    (Some(_), AssetFormat::Holo10d) => true,
                    (Some(p), AssetFormat::HmcBundle)
                        if p.extension().and_then(|e| e.to_str()) != Some("10d") =>
                    {
                        true
                    }
                    _ => false,
                };
                if replace_primary {
                    *primary_artifact = Some(path);
                }
            }
        } else if path.is_dir() && depth < max_depth {
            collect_shallow_artifacts(
                &path,
                depth + 1,
                max_depth,
                formats,
                primary_artifact,
                has_manifest_q42,
            );
        }
    }
}
