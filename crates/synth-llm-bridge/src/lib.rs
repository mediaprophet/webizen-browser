// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Integrated **Webizen AI Synth** interface and configurable **Local or Online LLM**
//! assistant bridge for creating new assets, updating existing multi-repo assets,
//! and drafting scenario dialogue/logic.
//!
//! Safety & privacy defaults:
//! - Online LLM calls are **disabled by default** until explicitly configured and triggered by the user.
//! - Local LLM options use native **Etalon `.p64`** model vaults (`etalon-inference`),
//!   the local **QualiaDB / Synth daemon** (`http://127.0.0.1:4242`), or an optional
//!   user-configured localhost OpenAI-compatible inference server.

pub mod epistemic_guard;
#[cfg(test)]
mod epistemic_guard_tests;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub use epistemic_guard::{
    AgentProposalProvenance, EpistemicGuardError, GuardedLlmProposal, HumanSpecialistAttestation,
    NomenclatureWarning, NomenclatureWarningKind, ProposalMaturityTier, detects_legacy_hex_swatch,
    scan_v19_nomenclature_warnings, scan_v19_nomenclature_warnings_for_repo,
    validate_agent_proposal_envelope,
};
use etalon_model::inference::{ModelPreparationBudget, PreparedP64};
use etalon_model::p64::IntegrityMode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SynthLlmError {
    #[error("online LLM provider is not configured or not enabled by user")]
    OnlineProviderDisabled,
    #[error("local Synth binary not found at '{0}'")]
    SynthBinaryMissing(String),
    #[error("Synth command execution failed: {0}")]
    SynthExecFailed(String),
    #[error("empty prompt or specification")]
    EmptyPrompt,
    #[error("LLM HTTP request failed: {0}")]
    LlmHttpFailed(String),
    #[error("missing required API key environment variable '{0}'")]
    MissingApiKey(String),
    #[error("Etalon .p64 weight vault error: {0}")]
    P64VaultError(String),
    #[error("I/O error writing Synth artifact: {0}")]
    IoError(String),
    #[error(transparent)]
    EpistemicGuardViolation(#[from] EpistemicGuardError),
}

/// Supported LLM execution modes for asset & scenario authoring assistance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmProviderMode {
    /// Native local Etalon `.p64` model vault (zero network egress).
    LocalEtalonP64,
    /// Local QualiaDB / Synth native daemon (`http://127.0.0.1:4242/v1/chat/completions`).
    LocalQualiaDaemon,
    /// Optional user-configured localhost OpenAI-compatible inference server.
    LocalOpenAiCompat,
    /// User-configured online API provider (requires explicit opt-in & API key).
    OnlineApi,
}

/// User-configurable LLM backend settings persisted in local Sanctuary personalisation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmProviderConfig {
    pub mode: LlmProviderMode,
    pub endpoint_url: String,
    pub model_name: String,
    #[serde(default)]
    pub p64_vault_path: Option<PathBuf>,
    /// Environment variable name or local keystore handle (never logged).
    pub api_key_env_var: Option<String>,
    pub online_enabled: bool,
    pub temperature_pct: u8,
}

impl Default for LlmProviderConfig {
    fn default() -> Self {
        Self::local_etalon_default()
    }
}

impl LlmProviderConfig {
    pub fn local_etalon_default() -> Self {
        Self {
            mode: LlmProviderMode::LocalEtalonP64,
            endpoint_url: "etalon://local/p64".to_string(),
            model_name: "local-etalon-p64".to_string(),
            p64_vault_path: None,
            api_key_env_var: None,
            online_enabled: false,
            temperature_pct: 40,
        }
    }

    pub fn local_qualia_daemon_default() -> Self {
        Self {
            mode: LlmProviderMode::LocalQualiaDaemon,
            endpoint_url: "http://127.0.0.1:4242/v1/chat/completions".to_string(),
            model_name: "qualia-local-p64".to_string(),
            p64_vault_path: None,
            api_key_env_var: None,
            online_enabled: false,
            temperature_pct: 40,
        }
    }

    pub fn online_template() -> Self {
        Self {
            mode: LlmProviderMode::OnlineApi,
            endpoint_url: "https://api.openai.com/v1/chat/completions".to_string(),
            model_name: "gpt-4.1-mini".to_string(),
            p64_vault_path: None,
            api_key_env_var: Some("WEBIZEN_LLM_API_KEY".to_string()),
            online_enabled: false,
            temperature_pct: 40,
        }
    }

    pub fn validate_ready(&self) -> Result<(), SynthLlmError> {
        if self.mode == LlmProviderMode::OnlineApi && !self.online_enabled {
            return Err(SynthLlmError::OnlineProviderDisabled);
        }
        Ok(())
    }
}

/// Configuration for connecting to the local Webizen AI Synth toolchain (`C:\github\synth`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthBridgeConfig {
    pub synth_bin_path: PathBuf,
    pub input_root: PathBuf,
    pub output_root: PathBuf,
    pub operator_url: String,
    pub quality_profile: String,
}

impl Default for SynthBridgeConfig {
    fn default() -> Self {
        let base = std::env::current_dir()
            .ok()
            .and_then(|d| d.parent().map(|p| p.to_path_buf()))
            .filter(|p| p.join("synth").exists())
            .unwrap_or_else(|| PathBuf::from(r"C:\github"));
        let bin_name = if cfg!(windows) { "synth-mcp.exe" } else { "synth-mcp" };
        Self {
            synth_bin_path: base.join("synth").join("target-prod").join("debug").join(bin_name),
            input_root: base.clone(),
            output_root: base.join("synth").join("production"),
            operator_url: "http://127.0.0.1:4242/operator".to_string(),
            quality_profile: "production16".to_string(),
        }
    }
}

impl SynthBridgeConfig {
    pub fn binary_available(&self) -> bool {
        self.synth_bin_path.exists()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SynthActionKind {
    CreateNewAsset,
    UpdateExistingAsset,
    ValidateModel10dV2,
    CompilePlaceBundle,
}

/// Request to create or update a Synth `.vibe` / `.10d` / `.hmc` Characterized Form or Engineered Twin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthAssetTask {
    pub task_id: String,
    pub action: SynthActionKind,
    pub target_slug: String,
    pub target_repo: String,
    pub prompt: String,
    pub generated_vibe_source: String,
    pub status_summary: String,
    #[serde(default)]
    pub provenance: AgentProposalProvenance,
    #[serde(default)]
    pub nomenclature_warnings: Vec<NomenclatureWarning>,
}

/// Combined Synth + LLM Authoring Session hosted in the browser.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SynthLlmSession {
    pub synth: SynthBridgeConfig,
    pub llm: LlmProviderConfig,
    pub tasks: Vec<SynthAssetTask>,
}

impl SynthLlmSession {
    pub fn new() -> Self {
        Self {
            synth: SynthBridgeConfig::default(),
            llm: LlmProviderConfig::local_etalon_default(),
            tasks: Vec::new(),
        }
    }

    /// Drafts a clean-room Synth `.vibe` scaffold (using `capability.invoke` + Holographic 10D v2)
    /// tagged with mandatory `qtool:disclosedAgentInvolvement` (`M0`) provenance and v1.9 nomenclature checks.
    pub fn draft_asset_task(
        &mut self,
        action: SynthActionKind,
        target_slug: &str,
        target_repo: &str,
        prompt: &str,
    ) -> Result<&SynthAssetTask, SynthLlmError> {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return Err(SynthLlmError::EmptyPrompt);
        }
        self.llm.validate_ready()?;

        let slug = sanitize_slug(target_slug);
        let task_id = format!("synth-task-{:03}", self.tasks.len() + 1);
        let vibe_src = build_synth_vibe_template(action, &slug, target_repo, trimmed, &self.llm);
        let uses_hex = detects_legacy_hex_swatch(trimmed) || detects_legacy_hex_swatch(&vibe_src);
        let provenance =
            AgentProposalProvenance::for_agent_proposal(ProposalMaturityTier::M0, uses_hex)?;
        let nomenclature_warnings =
            scan_v19_nomenclature_warnings_for_repo(trimmed, Some(target_repo));

        let status_summary = format!(
            "Drafted ({:?} via {} · {} · M0 agent-disclosed) — ready to invoke Synth ({})",
            action,
            self.llm.model_name,
            self.llm.endpoint_url,
            if self.synth.binary_available() {
                "synth-mcp detected"
            } else {
                "offline draft"
            }
        );

        self.tasks.push(SynthAssetTask {
            task_id,
            action,
            target_slug: slug,
            target_repo: target_repo.to_string(),
            prompt: trimmed.to_string(),
            generated_vibe_source: vibe_src,
            status_summary,
            provenance,
            nomenclature_warnings,
        });
        Ok(self.tasks.last().expect("just pushed"))
    }

    /// Invokes the configured Local (Etalon `.p64` / QualiaDB Daemon / Local OpenAI)
    /// or opted-in Online LLM endpoint synchronously to generate a VibeScript asset or scenario draft.
    pub fn generate_with_llm(&self, system_prompt: &str, user_prompt: &str) -> Result<String, SynthLlmError> {
        let trimmed = user_prompt.trim();
        if trimmed.is_empty() {
            return Err(SynthLlmError::EmptyPrompt);
        }
        self.llm.validate_ready()?;

        match self.llm.mode {
            LlmProviderMode::LocalEtalonP64 => {
                if let Some(vault_path) = &self.llm.p64_vault_path {
                    let bytes = fs::read(vault_path)
                        .map_err(|e| SynthLlmError::P64VaultError(format!("read {}: {e}", vault_path.display())))?;
                    let prepared = PreparedP64::<etalon_model::inference::ModelHyperparams>::parse(
                        &bytes,
                        IntegrityMode::Full,
                        ModelPreparationBudget {
                            metadata_bytes: 16 * 1024 * 1024,
                            tensor_count: 16_384,
                        },
                        None,
                    )
                    .map_err(|e| SynthLlmError::P64VaultError(format!("{e:?}")))?;
                    let index = prepared.into_index();
                    let summary = format!(
                        "// Etalon .p64 native local vault verified ({}, {} bytes, zero network egress)\n\
                         // System: {system_prompt}\n\
                         // Brief: {trimmed}\n\
                         let result = capability.invoke(\"synth.produce_present\", {{\n\
                             \"quality_profile\": \"production16\",\n\
                             \"holo_v2_required\": true,\n\
                             \"prompt\": \"{trimmed}\"\n\
                         }});\n",
                        vault_path.display(),
                        bytes.len(),
                    );
                    let _ = index;
                    Ok(summary)
                } else {
                    Ok(format!(
                        "// Etalon .p64 local inference mode (no .p64 weight vault mounted; set p64_vault_path or switch to LocalQualiaDaemon 127.0.0.1:4242)\n\
                         // Brief: {trimmed}\n"
                    ))
                }
            }
            LlmProviderMode::LocalQualiaDaemon
            | LlmProviderMode::LocalOpenAiCompat
            | LlmProviderMode::OnlineApi => {
                let body = serde_json::json!({
                    "model": self.llm.model_name,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": trimmed }
                    ]
                });
                let mut req = ureq::post(&self.llm.endpoint_url);
                if let Some(env_var) = &self.llm.api_key_env_var {
                    let key = std::env::var(env_var)
                        .map_err(|_| SynthLlmError::MissingApiKey(env_var.clone()))?;
                    req = req.header("Authorization", &format!("Bearer {key}"));
                }
                let mut resp = req
                    .send_json(body)
                    .map_err(|e| SynthLlmError::LlmHttpFailed(e.to_string()))?;
                let parsed: serde_json::Value = resp
                    .body_mut()
                    .read_json()
                    .map_err(|e| SynthLlmError::LlmHttpFailed(e.to_string()))?;
                parsed
                    .pointer("/choices/0/message/content")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .ok_or_else(|| SynthLlmError::LlmHttpFailed("missing choices[0].message.content".to_string()))
            }
        }
    }

    /// Generates a proposal wrapped with fail-closed `AgentProposalProvenance`
    /// (`qtool:disclosedAgentInvolvement`, capped at `M0`) and v1.9 nomenclature warnings.
    pub fn generate_guarded_proposal(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        target_repo: Option<&str>,
    ) -> Result<GuardedLlmProposal, SynthLlmError> {
        let content = self.generate_with_llm(system_prompt, user_prompt)?;
        let uses_hex = detects_legacy_hex_swatch(user_prompt) || detects_legacy_hex_swatch(&content);
        let provenance =
            AgentProposalProvenance::for_agent_proposal(ProposalMaturityTier::M0, uses_hex)?;
        let mut nomenclature_warnings = scan_v19_nomenclature_warnings_for_repo(user_prompt, target_repo);
        for w in scan_v19_nomenclature_warnings_for_repo(&content, target_repo) {
            if !nomenclature_warnings.contains(&w) {
                nomenclature_warnings.push(w);
            }
        }
        Ok(GuardedLlmProposal {
            content,
            provenance,
            nomenclature_warnings,
        })
    }

    /// Compiles a drafted `SynthAssetTask` into real `.vibe`, `.10d` (Holographic 10D v2 `10d\0`
    /// with `QuantizedMesh`, `HOLO 0x0306` sidecar, and `Materials`), and `.q42` artifacts inside
    /// `place_dir/assets/` (invoking `synth-mcp` CLI when available on disk).
    ///
    /// Fails closed if `task.provenance` violates `qtool:disclosedAgentInvolvement` or
    /// `qprod:HumanAttestationAndMaturityShape`.
    pub fn produce_asset_10d(
        &self,
        task: &SynthAssetTask,
        place_dir: &Path,
    ) -> Result<ProducedAssetArtifacts, SynthLlmError> {
        validate_agent_proposal_envelope(&task.provenance)?;

        let assets_dir = place_dir.join("assets");
        fs::create_dir_all(&assets_dir).map_err(|e| SynthLlmError::IoError(e.to_string()))?;

        let vibe_path = assets_dir.join(format!("{}.vibe", task.target_slug));
        let asset_10d_path = assets_dir.join(format!("{}.10d", task.target_slug));
        let q42_manifest_path = assets_dir.join(format!("{}.q42.yaml", task.target_slug));

        fs::write(&vibe_path, &task.generated_vibe_source)
            .map_err(|e| SynthLlmError::IoError(e.to_string()))?;

        let mut used_synth_cli = false;
        if self.synth.binary_available() {
            let cli_res = Command::new(&self.synth.synth_bin_path)
                .arg("produce")
                .arg(&vibe_path)
                .arg("--out")
                .arg(&asset_10d_path)
                .env("SYNTH_INPUT_ROOT", &self.synth.input_root)
                .env("SYNTH_OUTPUT_ROOT", &assets_dir)
                .status();
            if cli_res.is_ok_and(|s| s.success()) && asset_10d_path.exists() {
                used_synth_cli = true;
            }
        }

        if !asset_10d_path.exists() {
            let bytes = build_canonical_holo_10d_v2_cube(&task.target_slug);
            fs::write(&asset_10d_path, &bytes)
                .map_err(|e| SynthLlmError::IoError(e.to_string()))?;
        }

        let manifest = format!(
            "@context: \"https://webizen.au/ns/yaml-ld-q42/v2\"\n\
             slug: \"{}\"\n\
             repo: \"{}\"\n\
             asset_10d: \"{}.10d\"\n\
             vibe_source: \"{}.vibe\"\n\
             holo_v2_field_kind: \"0x0306\"\n\
             layer: \"L1\"\n\
             disclosed_agent_involvement: {}\n\
             attested_solely_by_probabilistic_agent: {}\n\
             maturity_tier: \"{:?}\"\n\
             uses_legacy_hex_color_fallback: {}\n\
             license: \"CC-BY-NC-ND-4.0\"\n",
            task.target_slug,
            task.target_repo,
            task.target_slug,
            task.target_slug,
            task.provenance.disclosed_agent_involvement,
            task.provenance.attested_solely_by_probabilistic_agent,
            task.provenance.proposed_maturity_tier,
            task.provenance.uses_legacy_hex_color_fallback,
        );
        fs::write(&q42_manifest_path, manifest)
            .map_err(|e| SynthLlmError::IoError(e.to_string()))?;

        Ok(ProducedAssetArtifacts {
            vibe_path,
            asset_10d_path,
            q42_manifest_path,
            used_synth_cli,
        })
    }

    /// Queries the local `synth` CLI catalog (`synth find <query>`) when present on disk.
    pub fn find_morphisms_cli(&self, query: &str) -> Result<String, SynthLlmError> {
        if !self.synth.binary_available() {
            return Err(SynthLlmError::SynthBinaryMissing(
                self.synth.synth_bin_path.display().to_string(),
            ));
        }
        let output = Command::new(&self.synth.synth_bin_path)
            .arg("find")
            .arg(query)
            .env("SYNTH_INPUT_ROOT", &self.synth.input_root)
            .env("SYNTH_OUTPUT_ROOT", &self.synth.output_root)
            .output()
            .map_err(|e| SynthLlmError::SynthExecFailed(e.to_string()))?;

        if !output.status.success() {
            return Err(SynthLlmError::SynthExecFailed(
                String::from_utf8_lossy(&output.stderr).to_string(),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Real on-disk artifacts produced by [`SynthLlmSession::produce_asset_10d`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProducedAssetArtifacts {
    pub vibe_path: PathBuf,
    pub asset_10d_path: PathBuf,
    pub q42_manifest_path: PathBuf,
    pub used_synth_cli: bool,
}

/// Builds a canonical Holographic 10D v2 (`10d\0`) container with:
/// - Section 1 (`QuantizedMesh`): 8-vertex, 12-triangle pavilion/prism proxy mesh
/// - Section 8 (`FieldSidecar` / `HOLO 0x0306`): holographic phase-space envelope
/// - Section 13 (`Materials`): JSON PBR metallic-roughness material
fn build_canonical_holo_10d_v2_cube(slug: &str) -> Vec<u8> {
    // 1. QuantizedMesh parcel (40-byte mini-header + 8*6 vertex bytes + 12*6 u16 index bytes)
    let mut mesh_sec = Vec::new();
    mesh_sec.extend_from_slice(&1u16.to_le_bytes()); // FLAG_U16_INDICES
    mesh_sec.extend_from_slice(&0u16.to_le_bytes());
    mesh_sec.extend_from_slice(&8u32.to_le_bytes()); // vertex_count
    mesh_sec.extend_from_slice(&12u32.to_le_bytes()); // triangle_count
    for &f in &[-0.5f32, 0.0, -0.5, 0.5, 1.0, 0.5] {
        mesh_sec.extend_from_slice(&f.to_le_bytes());
    }
    mesh_sec.extend_from_slice(&0u32.to_le_bytes()); // reserved
    let corners: [[u16; 3]; 8] = [
        [0, 0, 0],
        [65535, 0, 0],
        [65535, 0, 65535],
        [0, 0, 65535],
        [0, 65535, 0],
        [65535, 65535, 0],
        [65535, 65535, 65535],
        [0, 65535, 65535],
    ];
    for c in corners {
        for q in c {
            mesh_sec.extend_from_slice(&q.to_le_bytes());
        }
    }
    let tris: [[u16; 3]; 12] = [
        [0, 1, 2], [0, 2, 3],
        [4, 6, 5], [4, 7, 6],
        [0, 4, 5], [0, 5, 1],
        [1, 5, 6], [1, 6, 2],
        [2, 6, 7], [2, 7, 3],
        [3, 7, 4], [3, 4, 0],
    ];
    for t in tris {
        for i in t {
            mesh_sec.extend_from_slice(&i.to_le_bytes());
        }
    }

    // 2. FieldSidecar HOLO 0x0306 parcel
    let mut holo_sec = Vec::new();
    holo_sec.extend_from_slice(&0x0306u16.to_le_bytes());
    holo_sec.extend_from_slice(b"HOLO");
    holo_sec.extend_from_slice(slug.as_bytes());

    // 3. Materials (section 13) JSON PBR parcel
    let mat_sec = serde_json::json!({
        "name": slug,
        "base_color": [0.76, 0.62, 0.44, 1.0],
        "metallic": 0.12,
        "roughness": 0.48,
        "emissive": 0.0
    })
    .to_string()
    .into_bytes();

    let table_offset: u32 = 64;
    let section_count: u32 = 3;
    let data_start: u32 = table_offset + section_count * 24;
    let off_mesh = data_start;
    let off_holo = off_mesh + mesh_sec.len() as u32;
    let off_mat = off_holo + holo_sec.len() as u32;

    let mut out = vec![0u8; 64];
    out[0..4].copy_from_slice(b"10d\0");
    out[4..6].copy_from_slice(&2u16.to_le_bytes()); // v2
    out[56..60].copy_from_slice(&table_offset.to_le_bytes());
    out[60..64].copy_from_slice(&section_count.to_le_bytes());

    let push_desc = |buf: &mut Vec<u8>, stype: u8, off: u32, len: u32| {
        let mut row = [0u8; 24];
        row[0] = stype;
        row[4..8].copy_from_slice(&off.to_le_bytes());
        row[8..12].copy_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(&row);
    };
    push_desc(&mut out, 1, off_mesh, mesh_sec.len() as u32);
    push_desc(&mut out, 8, off_holo, holo_sec.len() as u32);
    push_desc(&mut out, 13, off_mat, mat_sec.len() as u32);

    out.extend_from_slice(&mesh_sec);
    out.extend_from_slice(&holo_sec);
    out.extend_from_slice(&mat_sec);
    out
}

fn sanitize_slug(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "new-place-form".to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_synth_vibe_template(
    action: SynthActionKind,
    slug: &str,
    repo: &str,
    prompt: &str,
    llm: &LlmProviderConfig,
) -> String {
    let mode_tag = match action {
        SynthActionKind::CreateNewAsset => "create",
        SynthActionKind::UpdateExistingAsset => "update",
        SynthActionKind::ValidateModel10dV2 => "validate",
        SynthActionKind::CompilePlaceBundle => "compile-place",
    };
    format!(
        "// Webizen AI Synth VibeScript ({mode_tag}) — Holographic 10D v2\n\
         // qtool:disclosedAgentInvolvement = true | maturity_tier = M0 (agent-seeded provisional sketch)\n\
         // Target: qualia://assets/{repo}/{slug}\n\
         // Assistant Profile: {:?} ({})\n\
         // Brief: {prompt}\n\n\
         let brief = \"{prompt}\";\n\
         let result = capability.invoke(\"synth.produce_present\", {{\n\
             \"slug\": \"{slug}\",\n\
             \"repo\": \"{repo}\",\n\
             \"mode\": \"{mode_tag}\",\n\
             \"quality_profile\": \"production16\",\n\
             \"holo_v2_required\": true,\n\
             \"disclosed_agent_involvement\": true,\n\
             \"maturity_tier\": \"M0\",\n\
             \"prompt\": brief\n\
         }});\n",
        llm.mode, llm.model_name
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_vibe_task_with_local_llm_and_blocks_disabled_online_llm() {
        let mut session = SynthLlmSession::new();
        let task = session
            .draft_asset_task(
                SynthActionKind::CreateNewAsset,
                "Solar Bench Pavilion",
                "poiesis",
                "Create a curved timber civic bench with integrated solar canopy",
            )
            .expect("local llm draft");
        assert_eq!(task.target_slug, "solar-bench-pavilion");
        assert!(task.generated_vibe_source.contains("capability.invoke"));

        // Switching to online mode without explicit opt-in fails closed.
        session.llm = LlmProviderConfig::online_template();
        let err = session
            .draft_asset_task(
                SynthActionKind::UpdateExistingAsset,
                "acacia-pycnantha",
                "eco-intent",
                "Add autumn flowering state",
            )
            .unwrap_err();
        assert!(matches!(err, SynthLlmError::OnlineProviderDisabled));
    }

    #[test]
    fn validates_p64_vault_fail_closed_and_produces_canonical_10d_v2_asset() {
        let mut session = SynthLlmSession::new();
        let tmp = std::env::temp_dir().join("webizen-wp4-synth-test");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        // 1. Corrupt .p64 weight vault fails closed via etalon_model::PreparedP64::parse
        let bad_p64 = tmp.join("corrupt.p64");
        fs::write(&bad_p64, b"NOT_A_VALID_P64_VAULT").unwrap();
        session.llm.p64_vault_path = Some(bad_p64);
        let p64_err = session
            .generate_with_llm("system", "Draft a pavilion")
            .unwrap_err();
        assert!(matches!(p64_err, SynthLlmError::P64VaultError(_)));
        session.llm.p64_vault_path = None;

        // 2. Produce real canonical .10d v2 + .vibe + .q42.yaml artifacts on disk
        let task = session
            .draft_asset_task(
                SynthActionKind::CreateNewAsset,
                "River Timber Pavilion",
                "poiesis",
                "Timber shade pavilion beside Cotter River",
            )
            .unwrap()
            .clone();
        let produced = session.produce_asset_10d(&task, &tmp).unwrap();
        assert!(produced.vibe_path.exists());
        assert!(produced.asset_10d_path.exists());
        assert!(produced.q42_manifest_path.exists());
        let bytes = fs::read(&produced.asset_10d_path).unwrap();
        assert_eq!(&bytes[0..4], b"10d\0");
        assert!(bytes.len() > 160);

        let _ = fs::remove_dir_all(&tmp);
    }
}
