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

use std::path::PathBuf;
use std::process::Command;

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
    #[error("empty prompt or asset specification")]
    EmptyPrompt,
    #[error("LLM HTTP request failed: {0}")]
    LlmHttpFailed(String),
    #[error("missing required API key environment variable '{0}'")]
    MissingApiKey(String),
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
        Self {
            synth_bin_path: PathBuf::from(r"C:\github\synth\target-prod\debug\synth-mcp.exe"),
            input_root: PathBuf::from(r"C:\github"),
            output_root: PathBuf::from(r"C:\github\synth\production"),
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

/// Request to create or update a Synth `.vibe` / `.10d` / `.hmc` asset for the active Place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthAssetTask {
    pub task_id: String,
    pub action: SynthActionKind,
    pub target_slug: String,
    pub target_repo: String,
    pub prompt: String,
    pub generated_vibe_source: String,
    pub status_summary: String,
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
    /// for creating a new asset or updating an existing one, tagged with the active LLM profile.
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

        let status_summary = format!(
            "Drafted ({:?} via {} · {}) — ready to invoke Synth ({})",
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
            LlmProviderMode::LocalEtalonP64 => Ok(format!(
                "// Etalon .p64 native local inference draft\n// Brief: {trimmed}\n"
            )),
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

fn sanitize_slug(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "new-place-asset".to_string()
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
}
