// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Fail-closed dual-stack isolation boundary and `OUT-05` Harding `< 3 Hz`
//! photoconvulsive flash-safety monitor for copied-frame 2D traditional-web viewports.

use std::collections::VecDeque;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Canonical `serene-hospitality-default` profile identifier.
pub const SERENE_HOSPITALITY_DEFAULT_ID: &str = "serene-hospitality-default";

/// Rolling evaluation window for Harding photoconvulsive flash detection (1.0 s).
pub const HARDING_WINDOW_MS: u64 = 1_000;

/// Normative Harding flash ceiling (`< 3.0 Hz`, Bridge `OUT-05`).
pub const HARDING_MAX_FLASH_HZ: f64 = 3.0;

/// Maximum opposing luminance transitions permitted within `HARDING_WINDOW_MS`
/// (`<= 2` full cycles = `<= 4` transitions keeps flash frequency strictly `< 3.0 Hz`).
pub const HARDING_MAX_TRANSITIONS_PER_SEC: usize = 4;

/// Minimum relative luminance swing (`>= 0.10` Rec. 709) counted as a flash transition.
pub const HARDING_MIN_LUMINANCE_DELTA: f32 = 0.10;

const NATIVE_SCHEMES: &[&str] = &["qualia:", "webizen:", "sanctuary:", "solid:"];
const NATIVE_ARTIFACT_EXTENSIONS: &[&str] = &[".10d", ".hmc", ".q42", ".qap", ".vibe"];
const SAFE_DATA_MEDIA_TYPES: &[&str] = &[
    "text/plain",
    "text/html",
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
];

/// Privileged Qualia/Webizen capabilities strictly forbidden on 2D traditional-web surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrivilegedEcosystemCapability {
    QualiaDbQ42VaultHandle,
    VibeScriptHostBridge,
    LookDevStudioSession,
    AssistiveMicroLensStreaming,
    PersonalisationGraphRail,
    SocialWebIdentityRail,
    SourceWhisperPublish,
}

impl PrivilegedEcosystemCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::QualiaDbQ42VaultHandle => "qualiadb-q42-vault-handle",
            Self::VibeScriptHostBridge => "vibescript-host-bridge",
            Self::LookDevStudioSession => "lookdev-studio-session",
            Self::AssistiveMicroLensStreaming => "assistive-micro-lens-streaming",
            Self::PersonalisationGraphRail => "personalisation-graph-rail",
            Self::SocialWebIdentityRail => "social-web-identity-rail",
            Self::SourceWhisperPublish => "source-whisper-publish",
        }
    }
}

/// Fail-closed dual-stack isolation violations for `viewport-chora-2d`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewportIsolationError {
    NativeTargetMustNotDowngrade { target: String, reason: String },
    UnsupportedOrEmptyScheme { target: String },
    UnsafeDataMediaType { target: String },
    PrivilegedCapabilityForbidden { capability: PrivilegedEcosystemCapability },
}

impl fmt::Display for ViewportIsolationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NativeTargetMustNotDowngrade { target, reason } => write!(
                f,
                "native Qualia/Webizen target '{target}' must not downgrade to viewport-chora-2d ({reason})"
            ),
            Self::UnsupportedOrEmptyScheme { target } => write!(
                f,
                "target '{target}' is not an admitted traditional-web scheme (http/https/about:blank/safe data:)"
            ),
            Self::UnsafeDataMediaType { target } => write!(
                f,
                "data: URI '{target}' uses a disallowed or malformed media type for viewport-chora-2d"
            ),
            Self::PrivilegedCapabilityForbidden { capability } => write!(
                f,
                "privileged ecosystem capability '{}' is strictly forbidden inside isolated viewport-chora-2d",
                capability.as_str()
            ),
        }
    }
}

impl std::error::Error for ViewportIsolationError {}

/// Classification of a target URL admitted into the isolated 2D compatibility surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdmittedLegacyTarget {
    Http,
    Https,
    AboutBlank,
    SafeDataUri,
}

/// Fail-closed boundary enforcing dual-stack isolation on `viewport-chora-2d`.
pub struct LegacyViewportIsolationBoundary;

impl LegacyViewportIsolationBoundary {
    /// Admits only traditional-web targets (`http://`, `https://`, `about:blank`, safe `data:`)
    /// and rejects native Qualia/Webizen schemes or artifact extensions fail-closed.
    pub fn admit_target_url(raw_url: &str) -> Result<AdmittedLegacyTarget, ViewportIsolationError> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return Err(ViewportIsolationError::UnsupportedOrEmptyScheme {
                target: raw_url.to_string(),
            });
        }
        let lower = trimmed.to_ascii_lowercase();

        for scheme in NATIVE_SCHEMES {
            if lower.starts_with(scheme) {
                return Err(ViewportIsolationError::NativeTargetMustNotDowngrade {
                    target: trimmed.to_string(),
                    reason: format!("scheme '{scheme}' routes exclusively to native Qualia/Webizen viewports"),
                });
            }
        }

        if let Some(ext) = native_extension_in_target(&lower) {
            return Err(ViewportIsolationError::NativeTargetMustNotDowngrade {
                target: trimmed.to_string(),
                reason: format!("native artifact suffix '{ext}' routes exclusively to native viewports"),
            });
        }

        if lower == "about:blank" {
            return Ok(AdmittedLegacyTarget::AboutBlank);
        }
        if let Some(rest) = lower.strip_prefix("http://") {
            return validate_http_authority(rest, trimmed).map(|()| AdmittedLegacyTarget::Http);
        }
        if let Some(rest) = lower.strip_prefix("https://") {
            return validate_http_authority(rest, trimmed).map(|()| AdmittedLegacyTarget::Https);
        }
        if let Some(rest) = lower.strip_prefix("data:") {
            return validate_safe_data_uri(rest, trimmed).map(|()| AdmittedLegacyTarget::SafeDataUri);
        }

        Err(ViewportIsolationError::UnsupportedOrEmptyScheme {
            target: trimmed.to_string(),
        })
    }

    /// Unconditionally denies binding any privileged Qualia/Webizen capability onto `viewport-chora-2d`.
    pub fn enforce_capability_denied(
        capability: PrivilegedEcosystemCapability,
    ) -> Result<(), ViewportIsolationError> {
        Err(ViewportIsolationError::PrivilegedCapabilityForbidden { capability })
    }

    /// Fails closed if any privileged ecosystem capability is requested for a 2D compatibility surface.
    pub fn assert_no_privileged_bindings(
        requested: &[PrivilegedEcosystemCapability],
    ) -> Result<(), ViewportIsolationError> {
        if let Some(&first) = requested.first() {
            return Self::enforce_capability_denied(first);
        }
        Ok(())
    }
}

fn validate_http_authority(rest: &str, original: &str) -> Result<(), ViewportIsolationError> {
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.chars().any(char::is_whitespace) {
        return Err(ViewportIsolationError::UnsupportedOrEmptyScheme {
            target: original.to_string(),
        });
    }
    Ok(())
}

fn validate_safe_data_uri(rest: &str, original: &str) -> Result<(), ViewportIsolationError> {
    let Some((header, _body)) = rest.split_once(',') else {
        return Err(ViewportIsolationError::UnsafeDataMediaType {
            target: original.to_string(),
        });
    };
    let media_type = header.split(';').next().unwrap_or("").trim();
    if SAFE_DATA_MEDIA_TYPES.contains(&media_type) {
        Ok(())
    } else {
        Err(ViewportIsolationError::UnsafeDataMediaType {
            target: original.to_string(),
        })
    }
}

fn native_extension_in_target(lower: &str) -> Option<&'static str> {
    if lower.starts_with("data:") {
        return None;
    }
    let without_frag = lower.split('#').next().unwrap_or(lower);
    let without_query = without_frag.split('?').next().unwrap_or(without_frag);
    let path_part = if let Some(rest) = without_query
        .strip_prefix("http://")
        .or_else(|| without_query.strip_prefix("https://"))
    {
        rest.find('/').map(|idx| &rest[idx..]).unwrap_or("")
    } else {
        without_query
    };
    let trimmed_path = path_part.trim_end_matches('/');
    NATIVE_ARTIFACT_EXTENSIONS
        .iter()
        .copied()
        .find(|ext| trimmed_path.ends_with(ext))
}

/// Deterministic frame safety decision returned by [`HardingFlashSafetyMonitor`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum HardingFrameDecision {
    #[default]
    PassThrough,
    AttenuateLuminanceDelta { clamp_factor: f32 },
}

/// Serializable Harding `< 3 Hz` telemetry reported alongside `Chora2dDocumentStatus`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HardingSafetyTelemetry {
    pub hospitality_profile: String,
    pub frames_evaluated: u64,
    pub last_mean_luminance: f32,
    pub last_luminance_delta: f32,
    pub transitions_in_window: usize,
    pub estimated_flash_hz: f32,
    pub attenuated_frames_total: u64,
    pub last_decision: HardingFrameDecision,
}

impl Default for HardingSafetyTelemetry {
    fn default() -> Self {
        Self {
            hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
            frames_evaluated: 0,
            last_mean_luminance: 0.0,
            last_luminance_delta: 0.0,
            transitions_in_window: 0,
            estimated_flash_hz: 0.0,
            attenuated_frames_total: 0,
            last_decision: HardingFrameDecision::PassThrough,
        }
    }
}

/// Rolling 1-second Harding `< 3.0 Hz` photoconvulsive flash monitor for copied RGBA8 frames.
#[derive(Clone, Debug, Default)]
pub struct HardingFlashSafetyMonitor {
    last_raw_luminance: Option<f32>,
    last_direction: Option<i8>,
    last_timestamp_ms: Option<u64>,
    transitions_ms: VecDeque<u64>,
    frames_evaluated: u64,
    attenuated_frames_total: u64,
    last_delta: f32,
    last_decision: HardingFrameDecision,
}

impl HardingFlashSafetyMonitor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes Rec. 709 linearized mean relative luminance `[0.0, 1.0]` over RGBA8 bytes.
    pub fn compute_rgba8_mean_luminance(rgba: &[u8]) -> f32 {
        let mut sum = 0.0_f64;
        let mut pixels = 0_u64;
        for px in rgba.as_chunks::<4>().0 {
            let r = srgb_u8_to_linear(px[0]);
            let g = srgb_u8_to_linear(px[1]);
            let b = srgb_u8_to_linear(px[2]);
            sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
            pixels += 1;
        }
        if pixels == 0 {
            0.0
        } else {
            (sum / (pixels as f64)).clamp(0.0, 1.0) as f32
        }
    }

    /// Evaluates one frame's mean luminance at `timestamp_ms` under the `< 3.0 Hz` Harding guard.
    pub fn evaluate_luminance(&mut self, mean_luminance: f32, timestamp_ms: u64) -> HardingFrameDecision {
        let lum = if mean_luminance.is_finite() {
            mean_luminance.clamp(0.0, 1.0)
        } else {
            self.last_raw_luminance.unwrap_or(0.0)
        };
        let ts = self.last_timestamp_ms.map_or(timestamp_ms, |prev| timestamp_ms.max(prev));
        self.last_timestamp_ms = Some(ts);

        let cutoff = ts.saturating_sub(HARDING_WINDOW_MS);
        while let Some(&front) = self.transitions_ms.front() {
            if front < cutoff {
                self.transitions_ms.pop_front();
            } else {
                break;
            }
        }

        let delta = self.last_raw_luminance.map_or(0.0, |prev| lum - prev);
        self.last_raw_luminance = Some(lum);
        self.last_delta = delta;
        self.frames_evaluated = self.frames_evaluated.saturating_add(1);

        if delta.abs() >= HARDING_MIN_LUMINANCE_DELTA {
            let dir: i8 = if delta > 0.0 { 1 } else { -1 };
            if self.last_direction != Some(dir) {
                self.transitions_ms.push_back(ts);
                self.last_direction = Some(dir);
            }
        }

        let decision = if self.transitions_ms.len() > HARDING_MAX_TRANSITIONS_PER_SEC {
            let denom = delta.abs().max(HARDING_MIN_LUMINANCE_DELTA);
            let clamp_factor = (HARDING_MIN_LUMINANCE_DELTA * 0.5 / denom).clamp(0.05, 0.5);
            self.attenuated_frames_total = self.attenuated_frames_total.saturating_add(1);
            HardingFrameDecision::AttenuateLuminanceDelta { clamp_factor }
        } else {
            HardingFrameDecision::PassThrough
        };
        self.last_decision = decision;
        decision
    }

    /// Evaluates a copied RGBA8 frame buffer and returns its deterministic Harding decision.
    pub fn evaluate_rgba8_frame(&mut self, rgba: &[u8], timestamp_ms: u64) -> HardingFrameDecision {
        let mean_lum = Self::compute_rgba8_mean_luminance(rgba);
        self.evaluate_luminance(mean_lum, timestamp_ms)
    }

    /// Safely damps luminance deltas on `current_rgba` toward `previous_rgba` (or neutral mid-grey).
    pub fn attenuate_rgba8_in_place(
        previous_rgba: Option<&[u8]>,
        current_rgba: &mut [u8],
        clamp_factor: f32,
    ) {
        let alpha = if clamp_factor.is_finite() { clamp_factor.clamp(0.0, 1.0) } else { 0.05 };
        if let Some(prev) = previous_rgba.filter(|p| p.len() == current_rgba.len()) {
            for (cur, old) in current_rgba
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(prev.as_chunks::<4>().0)
            {
                for (ch, &old_ch) in cur.iter_mut().zip(old.iter()).take(3) {
                    let b = f32::from(old_ch) + (f32::from(*ch) - f32::from(old_ch)) * alpha;
                    *ch = b.round().clamp(0.0, 255.0) as u8;
                }
            }
        } else {
            for cur in current_rgba.as_chunks_mut::<4>().0 {
                for ch in cur.iter_mut().take(3) {
                    let b = 128.0 + (f32::from(*ch) - 128.0) * alpha;
                    *ch = b.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    pub fn telemetry(&self) -> HardingSafetyTelemetry {
        let transitions = self.transitions_ms.len();
        HardingSafetyTelemetry {
            hospitality_profile: SERENE_HOSPITALITY_DEFAULT_ID.to_string(),
            frames_evaluated: self.frames_evaluated,
            last_mean_luminance: self.last_raw_luminance.unwrap_or(0.0),
            last_luminance_delta: self.last_delta,
            transitions_in_window: transitions,
            estimated_flash_hz: (transitions as f32) * 0.5,
            attenuated_frames_total: self.attenuated_frames_total,
            last_decision: self.last_decision,
        }
    }
}

fn srgb_u8_to_linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
