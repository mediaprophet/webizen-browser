// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Native Aether RSX Multi-Lens, `serene-hospitality-default`, zero-rebuild Live Look-Dev,
//! `M0-M3` Commons Maturity, toggleable `Source Whisper`, and Assistive Diagnostics chrome.

use aether::hospitality_components::{
    CommonsMaturityPill, HardwareTierBadgeBar, PresentationLensBar, SourceWhisperPanel,
};
use aether::hospitality_lens::SereneHospitalityTokens;
use aether::prelude::*;
use browser_core::{
    CameraLensParams, DiagnosticSeverity, EMPIRICAL_M64_RANGE_HINTS, EpistemicBadge,
    HardwareTierEmulator, LookDevLiveDelta, LookDevSessionState, MaterialDagParamValue,
    PresentationLens, SourceWhisperState, TabId, TabKind, TabManager, TonemapperCurve,
    evaluate_assistive_diagnostics,
};

pub use crate::hospitality_lookdev_bridge::{
    build_source_whisper_token, from_aether_fauna_sensorium, from_aether_hardware_tier,
    from_aether_lens, to_aether_fauna_sensorium, to_aether_hardware_tier, to_aether_lens,
    to_aether_live_lookdev_revision, to_aether_maturity_level, to_aether_maturity_spec,
};

/// Calm `serene-hospitality-default` Multi-Lens, `M0-M3` Maturity, and toggleable
/// `Source Whisper` bar rendered exclusively for native Spatial Lens / Hybrid tabs.
#[component]
pub fn NativeHospitalityBar(
    tab_id: TabId,
    tab_uri: String,
    tab_kind: TabKind,
    active_lens: PresentationLens,
    badge: EpistemicBadge,
    whisper: SourceWhisperState,
    tabs: Signal<TabManager>,
) -> Element {
    if tab_kind == TabKind::Web2D {
        return rsx! {};
    }

    let (lens_kind, micro_scale) = to_aether_lens(active_lens);
    let current_scale_m = micro_scale.map_or(1.0, |s| s.scale_m);
    let maturity_spec = to_aether_maturity_spec(&badge);
    let whisper_token = build_source_whisper_token(&tab_uri, &whisper);
    let hospitality = SereneHospitalityTokens::serene_default();

    rsx! {
        div {
            style: "display: flex; flex-direction: column; width: 100%; padding: 4px 10px; gap: 4px; background-color: rgba(11, 18, 32, 0.94); border-bottom: 1px solid #22324f; flex-shrink: 0;",
            div {
                style: "display: flex; flex-direction: row; align-items: center; flex-wrap: wrap; gap: 8px; width: 100%;",
                PresentationLensBar {
                    active_lens: lens_kind,
                    micro_scale: micro_scale,
                    hospitality: hospitality,
                    on_select_lens: move |next_kind| {
                        let next = from_aether_lens(next_kind, current_scale_m);
                        let _ = tabs.write().set_tab_presentation_lens(tab_id, next);
                    },
                    on_step_micro_scale: move |next_scale: aether::hospitality_lens::AssistiveMicroLensScale| {
                        let _ = tabs.write().uplift_tab_micro_lens(tab_id, next_scale.scale_m, 1.0);
                    },
                }
                CommonsMaturityPill {
                    spec: maturity_spec,
                    on_toggle_source_whisper: move |()| {
                        let _ = tabs.write().toggle_tab_source_whisper(tab_id);
                    },
                }
                SourceWhisperPanel {
                    token: whisper_token,
                    on_toggle: move |next_open| {
                        let mut mgr = tabs.write();
                        if let Some(snap) = mgr.active_snapshot()
                            && snap.source_whisper.enabled != next_open
                        {
                            let _ = mgr.toggle_tab_source_whisper(tab_id);
                        }
                    },
                }
            }
        }
    }
}

/// Zero-rebuild Live Look-Dev Studio, Hardware Tier Emulator (`H0..H6MultiDisplay`),
/// and Fail-Closed `M0-M3` Assistive Diagnostics drawer content.
#[component]
pub fn LookDevStudioDrawer(
    tab_id: TabId,
    tab_kind: TabKind,
    active_lens: PresentationLens,
    lookdev: Option<LookDevSessionState>,
    badge: Option<EpistemicBadge>,
    tabs: Signal<TabManager>,
    card_style: String,
    soft_btn_style: String,
    text_color: String,
    muted_color: String,
    input_bg: String,
    border_color: String,
) -> Element {
    if tab_kind == TabKind::Web2D {
        return rsx! {
            div {
                style: "{card_style}",
                span { style: "color: #f59e0b; font-size: 11px;", "DUAL-STACK ISOLATION ACTIVE" }
                p {
                    style: "margin: 0px; color: {text_color}; font-size: 12px;",
                    "Isolated traditional-web (http/https) tabs execute strictly in Chora 2D."
                }
                p {
                    style: "margin: 0px; color: {muted_color}; font-size: 11px;",
                    "Live Look-Dev Studio, .q42 Source Whisper, and Assistive Micro Lens streaming are never exposed to legacy web tabs."
                }
            }
        };
    }

    let session = lookdev.unwrap_or_default();
    let badge_val = badge.unwrap_or_default();
    let revision_view = to_aether_live_lookdev_revision(active_lens, &session);
    let rig = session.hardware_tier.display_rig_summary();
    let diagnostics = evaluate_assistive_diagnostics(&badge_val);
    let lut_label = session.lut_3d_id.as_deref().unwrap_or("None");
    let dag_roughness = match session.material_dag_overrides.get("roughness_scale") {
        Some(MaterialDagParamValue::Float(v)) => *v,
        _ => 1.0,
    };

    rsx! {
        div {
            style: "{card_style}",
            span { style: "color: #0284c7; font-size: 11px;", "1. HARDWARE TIER & FAUNA SENSORIUM (ZERO REBUILD)" }
            p {
                style: "margin: 0px; color: {muted_color}; font-size: 11px;",
                "Rev #{session.revision} · Profile: serene-hospitality-default · Tier: {session.hardware_tier.label()} ({rig.host_count}H/{rig.gpu_count}G/{rig.display_count}D)"
            }
            HardwareTierBadgeBar {
                revision: revision_view,
                on_select_tier: move |tag| {
                    let next_tier = from_aether_hardware_tier(tag, rig);
                    let delta = LookDevLiveDelta {
                        hardware_tier: Some(next_tier),
                        ..Default::default()
                    };
                    let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                },
                on_select_sensorium: move |tag| {
                    let delta = LookDevLiveDelta {
                        fauna_sensorium: Some(from_aether_fauna_sensorium(tag)),
                        ..Default::default()
                    };
                    let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                },
                on_toggle_cross_spectrum: move |enabled| {
                    let delta = LookDevLiveDelta {
                        assistive_cross_spectrum_overlay: Some(enabled),
                        ..Default::default()
                    };
                    let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                },
            }
            div {
                style: "display: flex; flex-direction: row; gap: 6px; width: 310px;",
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        if let Ok(tier) = HardwareTierEmulator::h6_multi_display(
                            rig.host_count,
                            rig.gpu_count,
                            rig.display_count.saturating_add(1),
                        ) {
                            let delta = LookDevLiveDelta {
                                hardware_tier: Some(tier),
                                ..Default::default()
                            };
                            let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                        }
                    },
                    "+ Display ({rig.display_count})"
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        if let Ok(tier) = HardwareTierEmulator::h6_multi_display(
                            rig.host_count.saturating_add(1),
                            rig.gpu_count.saturating_add(1),
                            rig.display_count.max(2),
                        ) {
                            let delta = LookDevLiveDelta {
                                hardware_tier: Some(tier),
                                ..Default::default()
                            };
                            let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                        }
                    },
                    "+ Host/GPU ({rig.host_count}H/{rig.gpu_count}G)"
                }
            }
        }

        div {
            style: "{card_style}",
            span { style: "color: #0284c7; font-size: 11px;", "2. SUN, SKY, EXPOSURE, TONEMAPPER & LUT" }
            p {
                style: "margin: 0px; color: {text_color}; font-size: 11px;",
                "Sun Az {session.sun_azimuth_deg:.0}° · El {session.sun_elevation_deg:.0}° · Turbidity {session.sky_turbidity:.1} · EV {session.exposure_ev:+.1}"
            }
            div {
                style: "display: flex; flex-direction: row; flex-wrap: wrap; gap: 6px; width: 310px;",
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next = (session.sun_azimuth_deg + 15.0).rem_euclid(360.0);
                        let delta = LookDevLiveDelta { sun_azimuth_deg: Some(next), ..Default::default() };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "Sun Az +15°"
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next = (session.sun_elevation_deg + 5.0).clamp(-15.0, 90.0);
                        let delta = LookDevLiveDelta { sun_elevation_deg: Some(next), ..Default::default() };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "Sun El +5°"
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next = (session.sky_turbidity + 0.5).clamp(1.0, 10.0);
                        let delta = LookDevLiveDelta { sky_turbidity: Some(next), ..Default::default() };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "Turbidity +0.5"
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next = (session.exposure_ev + 0.5).clamp(-8.0, 8.0);
                        let delta = LookDevLiveDelta { exposure_ev: Some(next), ..Default::default() };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "EV +0.5"
                }
            }
            div {
                style: "display: flex; flex-direction: row; gap: 6px; width: 310px;",
                for (lbl, curve) in [
                    ("AgX", TonemapperCurve::AgXPunchy),
                    ("ACES", TonemapperCurve::Aces),
                    ("Neutral", TonemapperCurve::Neutral),
                ] {
                    button {
                        key: "{lbl}",
                        style: "{soft_btn_style}",
                        onclick: move |_| {
                            let delta = LookDevLiveDelta { tonemapper: Some(curve), ..Default::default() };
                            let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                        },
                        if session.tonemapper == curve { "● {lbl}" } else { "{lbl}" }
                    }
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next_lut = match session.lut_3d_id.as_deref() {
                            None => Some("agx-commons-neutral-33".to_string()),
                            Some("agx-commons-neutral-33") => Some("eucalypt-daylight-33".to_string()),
                            _ => None,
                        };
                        let delta = LookDevLiveDelta { lut_3d_id: Some(next_lut), ..Default::default() };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "LUT: {lut_label}"
                }
            }
        }

        div {
            style: "{card_style}",
            span { style: "color: #0284c7; font-size: 11px;", "3. SCATTER, MATERIAL DAG & CAMERA LENS" }
            p {
                style: "margin: 0px; color: {text_color}; font-size: 11px;",
                "Scatter {session.scatter_density_multiplier:.2}x · DAG Roughness {dag_roughness:.2} · {session.camera_lens.focal_length_mm:.0}mm f/{session.camera_lens.aperture_f_stop:.1} @ {session.camera_lens.focus_distance_m:.0}m"
            }
            div {
                style: "display: flex; flex-direction: row; flex-wrap: wrap; gap: 6px; width: 310px;",
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next = if session.scatter_density_multiplier >= 2.0 { 0.5 } else { session.scatter_density_multiplier + 0.5 };
                        let delta = LookDevLiveDelta { scatter_density_multiplier: Some(next), ..Default::default() };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "Scatter +0.5x"
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next = if dag_roughness >= 1.5 { 0.5 } else { dag_roughness + 0.25 };
                        let mut delta = LookDevLiveDelta::default();
                        delta.material_dag_overrides.insert("roughness_scale".to_string(), Some(MaterialDagParamValue::Float(next)));
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "DAG Roughness"
                }
                button {
                    style: "{soft_btn_style}",
                    onclick: move |_| {
                        let next_fl = match session.camera_lens.focal_length_mm as u32 {
                            0..=28 => 35.0,
                            29..=45 => 50.0,
                            46..=70 => 85.0,
                            _ => 24.0,
                        };
                        let delta = LookDevLiveDelta {
                            camera_lens: Some(CameraLensParams {
                                focal_length_mm: next_fl,
                                ..session.camera_lens
                            }),
                            ..Default::default()
                        };
                        let _ = tabs.write().apply_tab_lookdev_delta(tab_id, &delta);
                    },
                    "Lens {session.camera_lens.focal_length_mm:.0}mm"
                }
            }
        }

        div {
            style: "{card_style}",
            span { style: "color: #059669; font-size: 11px;", "4. M0-M3 ASSISTIVE DIAGNOSTICS & .m64 RANGES" }
            p {
                style: "margin: 0px; color: {muted_color}; font-size: 11px;",
                "Maturity: {badge_val.tier.code()} ({badge_val.tier.title()}) · PC-PAYDOWN-1.0 Free for Natural Persons"
            }
            for diag in diagnostics.iter().take(4) {
                div {
                    key: "{diag.summary}",
                    style: "width: 310px; padding: 6px 8px; border-radius: 7px; background-color: {input_bg}; border: 1px solid {border_color};",
                    p {
                        style: match diag.severity {
                            DiagnosticSeverity::Blocking => "margin: 0px; color: #f87171; font-size: 11px;",
                            DiagnosticSeverity::Warning => "margin: 0px; color: #fbbf24; font-size: 11px;",
                            DiagnosticSeverity::Hint => "margin: 0px; color: #38bdf8; font-size: 11px;",
                        },
                        "[{diag.severity:?}] {diag.summary}"
                    }
                    p { style: "margin: 0px; color: {muted_color}; font-size: 10px;", "{diag.guidance}" }
                }
            }
            for hint in EMPIRICAL_M64_RANGE_HINTS.iter().take(4) {
                p {
                    key: "{hint.symbol}",
                    style: "margin: 0px; color: {muted_color}; font-size: 10px;",
                    "{hint.symbol} ({hint.units}): {hint.reference_range}"
                }
            }
        }
    }
}
