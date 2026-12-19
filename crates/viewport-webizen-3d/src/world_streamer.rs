// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Live `webizen.native-world/v1` world manifest & `.10d`/`.hmc` asset streamer with
//! local Qualia content-addressed cache (`.qualia-cache/<sha256>.10d`) and
//! sibling-repo fast path.
//!
//! Preserves 100% of triangles (zero strided decimation), full `MAT4`/`UV01` materials
//! and embedded/companion textures, and 100% of manifest placements (no `<= 28` cap —
//! rendered via GPU instancing in `PortalGpu`).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde::Deserialize;

use crate::mesh_10d::{DecodedMesh10d, decode_10d_mesh_world_space, discover_companion_textures};

#[derive(Clone, Debug, Deserialize)]
pub struct NativeWorldManifest {
    pub schema: String,
    pub assets: Vec<NativeWorldAssetEntry>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct NativeWorldAssetEntry {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub colour: Option<[f32; 4]>,
    #[serde(default)]
    pub placements: Vec<NativeWorldPlacement>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct NativeWorldPlacement {
    #[serde(default)]
    pub id: String,
    pub translation: [f32; 3],
    #[serde(default = "default_quat")]
    pub rotation: [f32; 4],
    #[serde(default = "default_scale")]
    pub scale: [f32; 3],
}

fn default_quat() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn default_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

/// One streamed `.10d`/`.hmc` asset ready for GPU instanced upload to `PortalGpu`.
#[derive(Clone, Debug)]
pub struct StreamedWorldAsset {
    pub id: String,
    pub mesh: DecodedMesh10d,
    pub placements: Vec<NativeWorldPlacement>,
    pub streamed_index: usize,
    pub total_manifest_assets: usize,
    pub source_label: String,
}

/// Losslessly decodes one manifest asset entry, sorting its placements nearest-first
/// to `focus` WITHOUT truncating or capping placement count.
pub fn decode_manifest_asset_entry(
    entry: NativeWorldAssetEntry,
    bytes: &[u8],
    companion_dir: Option<&Path>,
    focus: [f32; 3],
    streamed_index: usize,
    total_manifest_assets: usize,
    source_label: String,
) -> Result<StreamedWorldAsset, String> {
    let tint = natural_tint_for_asset(&entry.id, entry.colour);
    let mut mesh = decode_10d_mesh_world_space(bytes, tint)?;
    if let Some(dir) = companion_dir {
        discover_companion_textures(dir, &mesh.materials, &mut mesh.texture_blobs);
    }

    let mut placements = entry.placements;
    placements.sort_by(|a, b| {
        let da = dist_sq(a.translation, focus);
        let db = dist_sq(b.translation, focus);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(StreamedWorldAsset {
        id: entry.id,
        mesh,
        placements,
        streamed_index,
        total_manifest_assets,
        source_label,
    })
}

/// Spawns a non-blocking background streamer for a `webizen.native-world/v1` site
/// (such as `https://webizen.au`).
pub fn spawn_webizen_world_stream(base_url: String) -> Receiver<StreamedWorldAsset> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let origin = normalize_origin(&base_url);
        let manifest = match fetch_manifest(&origin) {
            Ok(m) => m,
            Err(_) => return,
        };

        let cache_dir = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".qualia-cache");
        let _ = fs::create_dir_all(&cache_dir);

        let total = manifest.assets.len();
        let mut streamed_index = 0usize;

        // Focus around Cotter Community Grounds ([318, 76.7, 38]) so nearby assets order first
        let focus = [318.0f32, 76.7, 38.0];

        for entry in manifest.assets {
            let Some((bytes, source_label, companion_dir)) =
                load_or_stream_asset(&origin, &entry, &cache_dir)
            else {
                continue;
            };

            let next_index = streamed_index + 1;
            if let Ok(asset) = decode_manifest_asset_entry(
                entry,
                &bytes,
                companion_dir.as_deref(),
                focus,
                next_index,
                total,
                source_label,
            ) {
                streamed_index = next_index;
                if tx.send(asset).is_err() {
                    break;
                }
            }
        }
    });
    rx
}

fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn normalize_origin(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if let Ok(u) = url::Url::parse(trimmed)
        && let Some(host) = u.host_str()
    {
        return format!("{}://{}", u.scheme(), host);
    }
    "https://webizen.au".to_string()
}

fn workspace_sibling_root() -> PathBuf {
    std::env::current_dir()
        .ok()
        .and_then(|d| d.parent().map(|p| p.to_path_buf()))
        .filter(|p| {
            p.join("webizen-website").exists()
                || p.join("eco-intent").exists()
                || p.join("intenteco").exists()
        })
        .unwrap_or_else(|| PathBuf::from(".."))
}

fn fetch_manifest(origin: &str) -> Result<NativeWorldManifest, String> {
    let sibling_root = workspace_sibling_root();
    let local_candidates = [
        sibling_root.join("webizen-website/site/data/ewm/gis/cotter-scene.json"),
        sibling_root.join("webizen-website/_site/data/ewm/gis/cotter-scene.json"),
    ];
    if origin.contains("webizen.au") {
        for local_manifest in &local_candidates {
            if local_manifest.exists()
                && let Ok(text) = fs::read_to_string(local_manifest)
                && let Ok(parsed) = serde_json::from_str::<NativeWorldManifest>(&text)
            {
                return Ok(parsed);
            }
        }
    }

    let url = format!("{origin}/data/ewm/gis/cotter-scene.json");
    let mut resp = ureq::get(&url)
        .header(
            "User-Agent",
            "WebizenDualStackBrowser/0.2 (QualiaDB; Etalon)",
        )
        .call()
        .map_err(|e| format!("manifest fetch error: {e}"))?;
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("manifest read error: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("manifest parse error: {e}"))
}

fn load_or_stream_asset(
    origin: &str,
    entry: &NativeWorldAssetEntry,
    cache_dir: &Path,
) -> Option<(Vec<u8>, String, Option<PathBuf>)> {
    let ext = if entry.url.to_ascii_lowercase().ends_with(".hmc") {
        "hmc"
    } else {
        "10d"
    };

    // 1. Local Qualia content-addressed cache
    if !entry.sha256.is_empty() {
        let cached = cache_dir.join(format!("{}.{ext}", entry.sha256));
        if cached.exists()
            && let Ok(bytes) = fs::read(&cached)
        {
            return Some((bytes, "qualia-cache".to_string(), None));
        }
    }

    // 2. Local sibling repo fast path (also returns parent dir for companion textures)
    if let Some(local_path) = resolve_local_sibling_path(&entry.url)
        && local_path.exists()
        && let Ok(bytes) = fs::read(&local_path)
    {
        let dir = local_path.parent().map(|p| p.to_path_buf());
        return Some((bytes, "local-repo".to_string(), dir));
    }

    // 3. Live HTTPS stream from webizen.au (and persist to local Qualia cache)
    let full_url = if entry.url.starts_with("http://") || entry.url.starts_with("https://") {
        entry.url.clone()
    } else {
        format!("{origin}{}", entry.url)
    };
    if let Ok(mut resp) = ureq::get(&full_url)
        .header(
            "User-Agent",
            "WebizenDualStackBrowser/0.2 (QualiaDB; Etalon)",
        )
        .call()
    {
        let mut buf = Vec::new();
        if resp
            .body_mut()
            .as_reader()
            .take(64 * 1024 * 1024)
            .read_to_end(&mut buf)
            .is_ok()
            && buf.len() >= 64
        {
            if !entry.sha256.is_empty() {
                let cached = cache_dir.join(format!("{}.{ext}", entry.sha256));
                let _ = fs::write(&cached, &buf);
            }
            return Some((buf, "https-stream".to_string(), None));
        }
    }

    None
}

fn resolve_local_sibling_path(rel_url: &str) -> Option<PathBuf> {
    let root = workspace_sibling_root();
    if let Some(rest) = rel_url.strip_prefix("/intenteco/") {
        let a = root.join("eco-intent").join(rest);
        if a.exists() {
            return Some(a);
        }
        return Some(root.join("intenteco").join(rest));
    }
    if let Some(rest) = rel_url.strip_prefix("/poiesis/") {
        return Some(root.join("poiesis").join(rest));
    }
    None
}

fn natural_tint_for_asset(id: &str, manifest_col: Option<[f32; 4]>) -> [f32; 3] {
    let low = id.to_ascii_lowercase();
    if low.contains("terrain") {
        return [0.34, 0.48, 0.30];
    }
    if low.contains("river") {
        return [0.10, 0.44, 0.68];
    }
    if low.contains("road") {
        return [0.58, 0.52, 0.42];
    }
    if low.contains("acacia") {
        return [0.88, 0.76, 0.22];
    }
    if low.contains("eucalyptus") || low.contains("themeda") || low.contains("lomandra") {
        return [0.28, 0.58, 0.32];
    }
    if low.contains("solar")
        || low.contains("workshop")
        || low.contains("mast")
        || low.contains("campervan")
        || low.contains("rover")
    {
        return [0.76, 0.80, 0.86];
    }
    if let Some(c) = manifest_col
        && (c[0] < 0.99 || c[1] < 0.99 || c[2] < 0.99)
    {
        return [c[0], c[1], c[2]];
    }
    [0.72, 0.64, 0.50]
}
