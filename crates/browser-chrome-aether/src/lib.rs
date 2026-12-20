// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Native Aether RSX Dual-Stack Browser Chrome + Place, Synth/LLM, Look-Dev, and Scenario Studios.
//!
//! Uses `aether-native`'s upgraded `paint_bridge.rs` (true `border-radius` rounded rects +
//! live `<input>` text & cursor caret rendering) with a crisp Daylight / Obsidian theme switcher,
//! unified single-pill omnibox, `serene-hospitality-default` Multi-Lens switching, zero-rebuild
//! Live Look-Dev controls, and isolated traditional-web / native Spatial Lens GPU viewports.

pub mod hospitality_lookdev;
pub mod hospitality_lookdev_bridge;
#[cfg(test)]
mod hospitality_lookdev_tests;

pub use hospitality_lookdev::{
    LookDevStudioDrawer, NativeHospitalityBar, build_source_whisper_token,
    from_aether_fauna_sensorium, from_aether_hardware_tier, from_aether_lens,
    to_aether_fauna_sensorium, to_aether_hardware_tier, to_aether_lens,
    to_aether_live_lookdev_revision, to_aether_maturity_level, to_aether_maturity_spec,
};

use std::path::PathBuf;

use aether::prelude::*;
use aether_native::winit::event::{
    ElementState as WinitElementState, MouseButton as WinitMouseButton,
    WindowEvent as WinitWindowEvent,
};
use aether_native::winit::keyboard::{Key as WinitKey, NamedKey as WinitNamedKey};
use aether_native::winit::window::ResizeDirection;
use aether_native::{CustomWidgetAttr, EtalonSurfaceWidget, use_window, use_window_event};
use browser_core::{
    EpistemicBadge, PresentationLens, SecurityBadge, SourceWhisperState, TabId, TabKind,
    TabManager,
};
use browser_ext_abi::{ExtensionHostRegistry, QecpKeypair, build_signed_extension_qap};
use personalisation_host::{PersonalisationHost, SemanticBookmark};
use place_studio::{
    MultiRepoAssetCatalog, PlaceManifoldProject, PlacePublishJob, PublishTarget, starter_places,
};
use scenario_studio::{
    DialogueChoice, DialogueNode, EnvironmentTrigger, LogicExpr, ScenarioActor, ScenarioSimulator,
    StateEffect, TriggerKind, compile_to_n3, compile_to_vibescript, load_scenario_from_place,
    save_scenario_to_place, starter_civics_scenario, validate_scenario,
};
use social_web_host::{RelationshipScope, SemanticAnnotation, SocialWebHost};
use synth_llm_bridge::{LlmProviderConfig, SynthActionKind, SynthLlmSession};
use viewport_chora_2d::{
    Chora2dCommand, Chora2dViewportDelegate, Chora2dViewportHandle,
    default_traditional_web_start_html,
};
use viewport_webizen_3d::{
    Animated3dIconDelegate, GizmoAxis, Webizen3dCommand, Webizen3dViewportDelegate,
    Webizen3dViewportHandle, build_webizen_au_living_world_scene,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveDrawer {
    None,
    LookDev,
    PlaceStudio,
    SynthLlm,
    ScenarioStudio,
    Personalisation,
    SocialWeb,
}

#[derive(Clone, Copy)]
struct ChromePalette {
    strip_bg: &'static str,
    bar_bg: &'static str,
    surface: &'static str,
    card_bg: &'static str,
    input_bg: &'static str,
    border: &'static str,
    text: &'static str,
    text_muted: &'static str,
    tab_active_bg: &'static str,
    tab_inactive_bg: &'static str,
    accent: &'static str,
    btn_bg: &'static str,
}

const DAYLIGHT_PALETTE: ChromePalette = ChromePalette {
    strip_bg: "#e6edf6",
    bar_bg: "#f8fafc",
    surface: "#f1f5f9",
    card_bg: "#ffffff",
    input_bg: "#eef2f6",
    border: "#cbd5e1",
    text: "#0f172a",
    text_muted: "#475569",
    tab_active_bg: "#ffffff",
    tab_inactive_bg: "#dbe4f0",
    accent: "#0284c7",
    btn_bg: "#ffffff",
};

const OBSIDIAN_PALETTE: ChromePalette = ChromePalette {
    strip_bg: "#070c16",
    bar_bg: "#0d1526",
    surface: "#0b1220",
    card_bg: "#131e33",
    input_bg: "#080e1a",
    border: "#22324f",
    text: "#f1f5f9",
    text_muted: "#94a3b8",
    tab_active_bg: "#172540",
    tab_inactive_bg: "#0e1729",
    accent: "#38bdf8",
    btn_bg: "#16233b",
};

#[component]
pub fn WebizenBrowserApp() -> Element {
    let window = use_window();
    let initial_scale = window.scale_factor().max(0.5);
    let initial_size = window.surface_size();
    let mut win_w = use_signal(|| ((initial_size.width as f64 / initial_scale).round() as usize).max(960));
    let mut win_h = use_signal(|| ((initial_size.height as f64 / initial_scale).round() as usize).max(620));
    let mut is_maximized = use_signal(|| window.is_maximized());
    let mut ctrl_down = use_signal(|| false);
    let mut alt_down = use_signal(|| false);
    let mut shift_down = use_signal(|| false);

    let mut dark_mode = use_signal(|| true);

    let mut tabs = use_signal(|| {
        let mut mgr = TabManager::new();
        let _ = mgr.open_tab("https://webizen.au");
        let _ = mgr.open_tab("qualia://chora/universe");
        let _ = mgr.open_tab("https://example.org");
        if let Some(first) = mgr.snapshots().first() {
            mgr.set_active(first.id);
        }
        mgr
    });

    let mut drawer = use_signal(|| ActiveDrawer::None);

    let mut omnibox_text = use_signal(|| {
        tabs.read()
            .active_snapshot()
            .map(|s| s.uri)
            .unwrap_or_else(|| "https://webizen.au/".to_string())
    });

    let mut personalisation = use_signal(PersonalisationHost::new);
    let mut social_web = use_signal(SocialWebHost::new);

    let places = use_signal(starter_places);
    let mut place_project = use_signal(|| {
        let first = starter_places().into_iter().next().expect("starter place");
        PlaceManifoldProject::new(first)
    });
    let mut asset_catalog = use_signal(MultiRepoAssetCatalog::with_default_roots);
    let mut asset_query = use_signal(String::new);
    let mut place_status_msg =
        use_signal(|| "Select a Place or scan your local repos to add assets.".to_string());
    let mut last_publish_job = use_signal(|| Option::<PlacePublishJob>::None);

    let mut synth_session = use_signal(SynthLlmSession::new);
    let mut synth_slug_input = use_signal(|| "community-solar-pavilion".to_string());
    let mut synth_prompt_input = use_signal(|| {
        "Create a low-impact timber community pavilion with native shade".to_string()
    });
    let mut synth_status_msg =
        use_signal(|| "Local LLM ready (online API disabled until opted in).".to_string());
    let mut synth_output_preview = use_signal(String::new);

    let mut scenario_graph =
        use_signal(|| starter_civics_scenario("qualia://place/canberra-commons-precinct"));
    let mut scenario_sim = use_signal(|| {
        let g = starter_civics_scenario("qualia://place/canberra-commons-precinct");
        ScenarioSimulator::start(&g)
    });
    let mut new_node_id = use_signal(|| "custom-beat-1".to_string());
    let mut new_node_line =
        use_signal(|| "What ecological or civic priority should we record here?".to_string());
    let mut new_actor_id = use_signal(|| "guide".to_string());
    let mut new_actor_name = use_signal(|| "Watershed Guide".to_string());
    let mut choice_condition_mode = use_signal(|| 0usize); // 0=Always, 1=CounterGte(trust>=2), 2=FlagEquals(inspected_flora)
    let mut scenario_play_overlay_open = use_signal(|| false);
    let mut last_picked_entity = use_signal(String::new);
    let mut scenario_io_status = use_signal(String::new);
    let mut compiled_preview = use_signal(String::new);

    let mut p64_vault_input = use_signal(String::new);
    let mut solid_webid_input = use_signal(|| "https://pod.civics.au/natural-person/profile/card#me".to_string());
    let mut social_note_input = use_signal(|| "Shared stewardship note from Webizen Browser".to_string());
    let mut social_status_msg = use_signal(|| "Who-Plane (did:qi) isolated from Handle-Plane (WebID).".to_string());
    let mut qap_lifecycle_msg = use_signal(|| "Starter .qap modules verified & active.".to_string());

    let mut ext_registry = use_signal(|| {
        let mut reg = ExtensionHostRegistry::new();
        let p_manifest = PersonalisationHost::starter_qap_manifest();
        let p_caps = p_manifest.requested_capabilities.clone();
        let _ = reg.stage_module(p_manifest);
        let _ = reg.activate_module("org.webizen.personalisation.starter", p_caps);

        let s_manifest = SocialWebHost::starter_qap_manifest();
        let s_caps = s_manifest.requested_capabilities.clone();
        let _ = reg.stage_module(s_manifest);
        let _ = reg.activate_module("org.webizen.socialweb.starter", s_caps);
        reg
    });

    let (chora_2d_handle, chora_2d_attr) = use_hook(|| {
        let handle = Chora2dViewportHandle::new();
        let delegate = Chora2dViewportDelegate::new(
            handle.clone(),
            "https://example.org".to_string(),
            default_traditional_web_start_html(),
        );
        let widget = EtalonSurfaceWidget::new(delegate);
        (handle, CustomWidgetAttr::new(widget))
    });

    let (webizen_3d_handle, webizen_3d_attr) = use_hook(|| {
        let handle = Webizen3dViewportHandle::new();
        let delegate =
            Webizen3dViewportDelegate::new(handle.clone(), "https://webizen.au/".to_string());
        handle.send(Webizen3dCommand::SetScene(
            build_webizen_au_living_world_scene(),
        ));
        let widget = EtalonSurfaceWidget::new(delegate);
        (handle, CustomWidgetAttr::new(widget))
    });

    let brand_3d_icon_attr = use_hook(|| {
        let widget = EtalonSurfaceWidget::new(Animated3dIconDelegate::new([0.22, 0.74, 0.97]));
        CustomWidgetAttr::new(widget)
    });

    // Responsive window resize + global browser keyboard shortcuts
    {
        let win_ev = window.clone();
        let chora_kb = chora_2d_handle.clone();
        let w3d_kb = webizen_3d_handle.clone();
        use_window_event(move |ev, _target| match ev {
            WinitWindowEvent::PointerButton {
                state: WinitElementState::Pressed,
                button,
                position,
                ..
            } => {
                if button.clone().mouse_button() != Some(WinitMouseButton::Left) {
                    return;
                }
                let sc = win_ev.scale_factor().max(0.5);
                let lx = position.x / sc;
                let ly = position.y / sc;
                let cur_w = win_w() as f64;
                let cur_h = win_h() as f64;
                let tab_count = tabs.read().snapshots().len().min(4) as f64;
                let drag_left_end = 108.0;
                let drag_mid_start = 12.0 + 32.0 + 6.0 + 64.0 + 6.0 + tab_count * 124.0 + 46.0 + 6.0 + 42.0 + 6.0;
                let drag_mid_end = (cur_w - 462.0).max(drag_mid_start);
                if ly <= 44.0
                    && (lx <= drag_left_end || (lx >= drag_mid_start && lx <= drag_mid_end))
                {
                    let _ = win_ev.drag_window();
                } else if lx >= cur_w - 28.0 && ly >= cur_h - 28.0 {
                    let _ = win_ev.drag_resize_window(ResizeDirection::SouthEast);
                }
            }
            WinitWindowEvent::SurfaceResized(phys) => {
                let sc = win_ev.scale_factor().max(0.5);
                let lw = ((phys.width as f64 / sc).round() as usize).max(960);
                let lh = ((phys.height as f64 / sc).round() as usize).max(620);
                if win_w() != lw {
                    win_w.set(lw);
                }
                if win_h() != lh {
                    win_h.set(lh);
                }
                is_maximized.set(win_ev.is_maximized());
            }
            WinitWindowEvent::ModifiersChanged(mods) => {
                let st = mods.state();
                ctrl_down.set(st.control_key());
                alt_down.set(st.alt_key());
                shift_down.set(st.shift_key());
            }
            WinitWindowEvent::KeyboardInput { event, .. }
                if event.state == WinitElementState::Pressed && !event.repeat =>
            {
                let ctrl = ctrl_down();
                let alt = alt_down();
                let shift = shift_down();
                match &event.logical_key {
                    WinitKey::Character(c) if ctrl && c.eq_ignore_ascii_case("t") => {
                        let target_uri = if shift {
                            "https://example.org"
                        } else {
                            "qualia://chora/universe"
                        };
                        let opened = tabs.write().open_tab(target_uri);
                        if let Ok(id) = opened {
                            tabs.write().set_active(id);
                            omnibox_text.set(target_uri.to_string());
                            if shift {
                                chora_kb.send(Chora2dCommand::NavigateUrl {
                                    url: target_uri.to_string(),
                                    enable_js: true,
                                });
                            } else {
                                w3d_kb.send(Webizen3dCommand::LoadWorldUri(target_uri.to_string()));
                            }
                        }
                    }
                    WinitKey::Character(c) if ctrl && c.eq_ignore_ascii_case("w") => {
                        let cur = tabs.read().active_snapshot();
                        if let Some(cur) = cur {
                            tabs.write().close_tab(cur.id);
                            if let Some(next) = tabs.read().active_snapshot() {
                                omnibox_text.set(next.uri.clone());
                                dispatch_tab_navigation(&next, &chora_kb, &w3d_kb);
                            }
                        }
                    }
                    WinitKey::Character(c) if ctrl && c.eq_ignore_ascii_case("r") => {
                        if let Some(cur) = tabs.read().active_snapshot() {
                            dispatch_tab_navigation(&cur, &chora_kb, &w3d_kb);
                        }
                    }
                    WinitKey::Named(WinitNamedKey::F5) => {
                        if let Some(cur) = tabs.read().active_snapshot() {
                            dispatch_tab_navigation(&cur, &chora_kb, &w3d_kb);
                        }
                    }
                    WinitKey::Character(c) if ctrl && c.eq_ignore_ascii_case("b") => {
                        drawer.set(if drawer() == ActiveDrawer::PlaceStudio {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::PlaceStudio
                        });
                    }
                    WinitKey::Named(WinitNamedKey::ArrowLeft) if alt => {
                        let cur = tabs.read().active_snapshot();
                        if let Some(cur) = cur
                            && let Some(prev) = tabs.write().go_back(cur.id)
                        {
                            omnibox_text.set(prev.uri.clone());
                            dispatch_tab_navigation(&prev, &chora_kb, &w3d_kb);
                        }
                    }
                    WinitKey::Named(WinitNamedKey::ArrowRight) if alt => {
                        let cur = tabs.read().active_snapshot();
                        if let Some(cur) = cur
                            && let Some(next) = tabs.write().go_forward(cur.id)
                        {
                            omnibox_text.set(next.uri.clone());
                            dispatch_tab_navigation(&next, &chora_kb, &w3d_kb);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        });
    }

    let win_for_drag_brand = window.clone();
    let win_for_drag_spacer = window.clone();
    let win_for_min = window.clone();
    let win_for_max = window.clone();
    let win_for_resize = window.clone();

    let pal = if dark_mode() {
        OBSIDIAN_PALETTE
    } else {
        DAYLIGHT_PALETTE
    };

    let snapshots = tabs.read().snapshots();
    let max_visible_tabs = ((win_w().max(960).saturating_sub(560)) / 84).clamp(4, 10);
    let overflow_tab_count = snapshots.len().saturating_sub(max_visible_tabs);
    let visible_tabs: Vec<_> = snapshots.iter().take(max_visible_tabs).cloned().collect();
    let active_tab = tabs.read().active_snapshot();
    let active_kind = active_tab
        .as_ref()
        .map(|t| t.kind)
        .unwrap_or(TabKind::World3D);
    let can_go_back = active_tab.as_ref().is_some_and(|t| t.can_go_back);
    let can_go_forward = active_tab.as_ref().is_some_and(|t| t.can_go_forward);

    let active_tab_id = active_tab.as_ref().map(|t| t.id).unwrap_or(TabId(1));
    let active_tab_uri = active_tab
        .as_ref()
        .map(|t| t.uri.clone())
        .unwrap_or_else(|| "https://webizen.au/".to_string());
    let active_lens = active_tab
        .as_ref()
        .map(|t| t.presentation_lens)
        .unwrap_or_default();
    let active_lookdev = active_tab.as_ref().and_then(|t| t.lookdev_session.clone());
    let active_badge = active_tab.as_ref().and_then(|t| t.epistemic_badge);
    let active_whisper = active_tab
        .as_ref()
        .map(|t| t.source_whisper.clone())
        .unwrap_or_else(SourceWhisperState::default);

    let (badge_label, badge_bg, badge_fg) = match active_tab.as_ref().map(|t| t.security_badge) {
        Some(SecurityBadge::QualiaHumanCentric) => ("Spatial Lens", "#e0f2fe", "#0369a1"),
        Some(SecurityBadge::TraditionalTls) => ("HTTPS", "#dcfce7", "#15803d"),
        Some(SecurityBadge::TraditionalInsecure) => ("HTTP", "#fef3c7", "#b45309"),
        Some(SecurityBadge::SolidPodAuthenticated) => ("Solid Pod", "#f3e8ff", "#7e22ce"),
        None => ("Idle", "#e2e8f0", "#475569"),
    };

    let active_ext_count = ext_registry.read().active_modules().len();
    let status_3d = webizen_3d_handle.status();
    let status_2d = chora_2d_handle.status();
    if let (Some(tab), Some(nw)) = (active_tab.as_ref(), status_2d.native_world.as_ref())
        && tab.kind == TabKind::Web2D
        && tab.engine_override.is_none()
        && status_2d.url.starts_with(tab.uri.trim_end_matches('/'))
    {
        let decl = browser_core::NativeWorldDeclaration {
            env_version: nw.env_version.clone(),
            boot_vibe: nw.boot_vibe.clone(),
            boot_q42: nw.boot_q42.clone(),
            scene: nw.scene.clone(),
            construct_graph: nw.construct_graph.clone(),
            construct: nw.construct.clone(),
            construct_dir: nw.construct_dir.clone(),
            hmc_zone: nw.hmc_zone.clone(),
            default_spawn: nw.default_spawn.clone(),
            default_epoch: nw.default_epoch.clone(),
            place_uri: nw.place_uri.clone(),
        };
        if let Some(promoted) = tabs.write().promote_native_world(tab.id, decl) {
            webizen_3d_handle.send(Webizen3dCommand::LoadWorldUri(promoted.uri));
        }
    }
    let p_card = personalisation.read().render_rail_card();
    let s_card = social_web.read().render_rail_card();

    let chora_for_nav = chora_2d_handle.clone();
    let chora_for_key = chora_2d_handle.clone();
    let chora_for_tab = chora_2d_handle.clone();
    let chora_for_new_web = chora_2d_handle.clone();
    let chora_for_back = chora_2d_handle.clone();
    let chora_for_fwd = chora_2d_handle.clone();
    let chora_for_reload = chora_2d_handle.clone();
    let chora_for_ex = chora_2d_handle.clone();
    let chora_for_w3 = chora_2d_handle.clone();
    let chora_for_up = chora_2d_handle.clone();
    let chora_for_dn = chora_2d_handle.clone();
    let webizen_for_nav = webizen_3d_handle.clone();
    let webizen_for_key = webizen_3d_handle.clone();
    let webizen_for_home = webizen_3d_handle.clone();
    let webizen_for_tab = webizen_3d_handle.clone();
    let webizen_for_new_3d = webizen_3d_handle.clone();
    let webizen_for_back = webizen_3d_handle.clone();
    let webizen_for_fwd = webizen_3d_handle.clone();
    let webizen_for_reload = webizen_3d_handle.clone();
    let webizen_for_orbit_l = webizen_3d_handle.clone();
    let webizen_for_orbit_r = webizen_3d_handle.clone();
    let webizen_for_zoom_in = webizen_3d_handle.clone();
    let webizen_for_zoom_out = webizen_3d_handle.clone();
    let webizen_for_reset = webizen_3d_handle.clone();
    let webizen_for_place = webizen_3d_handle.clone();
    let webizen_for_add = webizen_3d_handle.clone();
    let webizen_for_synth = webizen_3d_handle.clone();
    let webizen_for_inst = webizen_3d_handle.clone();

    let discovered_matches: Vec<_> = asset_catalog
        .read()
        .search(&asset_query.read(), None)
        .into_iter()
        .take(5)
        .cloned()
        .collect();
    let placed_instances = place_project.read().instances.clone();
    let sim_view = scenario_sim.read().current_view(&scenario_graph.read());
    let sim_state_summary: String = scenario_sim
        .read()
        .state
        .iter()
        .map(|(k, v)| format!("{k}={v:?}"))
        .collect::<Vec<_>>()
        .join(" · ");
    let scenario_issues = validate_scenario(&scenario_graph.read());

    let total_w = win_w().max(960);
    let total_h = win_h().max(620);
    let stage_h = total_h.saturating_sub(44 + 50 + 28).max(300);
    let obj_h = stage_h.saturating_sub(44).max(240);
    let drawer_w: usize = 360;
    let drawer_open = drawer() != ActiveDrawer::None;
    let vp_w_px: usize = if drawer_open {
        total_w.saturating_sub(drawer_w).max(400)
    } else {
        total_w
    };
    let stage_style = format!("display: flex; flex-direction: row; width: 100%; flex: 1; min-height: 0; height: {stage_h}px; background-color: #060b16;");
    let vp_w_style = format!("flex: 1; min-width: 360px; width: {vp_w_px}px; height: {stage_h}px; display: flex; flex-direction: column; background-color: #060b16;");
    let obj_box_style = format!("width: 100%; flex: 1; min-height: 200px; height: {obj_h}px; display: block; background-color: #060b16;");
    let hud_row_style = format!("width: 100%; height: 44px; display: flex; flex-direction: row; align-items: center; padding: 0px 14px; gap: 8px; background-color: {}; border-top: 1px solid {};", pal.bar_bg, pal.border);
    let hud_spacer_style = "flex: 1; min-width: 8px; height: 1px;".to_string();

    let tab_pill_w = if visible_tabs.is_empty() {
        118usize
    } else {
        let budget = total_w.saturating_sub(620);
        (budget / visible_tabs.len()).clamp(78, 132)
    };
    let tab_lbl_w = tab_pill_w.saturating_sub(28).max(46);
    let tab_spacer_style = "flex: 1; min-width: 8px; height: 34px;".to_string();

    let root_style = format!("display: flex; flex-direction: column; width: {total_w}px; height: {total_h}px; background-color: {}; color: {}; font-family: system-ui, sans-serif; font-size: 13px; margin: 0px; padding: 0px; overflow: hidden;", pal.bar_bg, pal.text);
    let strip_style = format!("display: flex; flex-direction: row; align-items: center; width: 100%; height: 44px; padding: 0px 8px; gap: 4px; background-color: {}; border-bottom: 1px solid {}; flex-shrink: 0;", pal.strip_bg, pal.border);
    let nav_style = format!("display: flex; flex-direction: row; align-items: center; width: 100%; height: 50px; padding: 0px 12px; gap: 8px; background-color: {}; border-bottom: 1px solid {}; flex-shrink: 0;", pal.bar_bg, pal.border);
    let footer_style = format!("display: flex; flex-direction: row; align-items: center; justify-content: space-between; width: 100%; height: 28px; padding: 0px 14px; background-color: {}; border-top: 1px solid {}; color: {}; font-size: 11px; flex-shrink: 0;", pal.strip_bg, pal.border, pal.text_muted);

    let badge_style = format!(
        "display: flex; align-items: center; justify-content: center; width: 92px; height: 28px; border-radius: 14px; background-color: {badge_bg}; color: {badge_fg}; font-size: 11px; flex-shrink: 0;"
    );

    let back_color = if can_go_back { pal.text } else { pal.text_muted };
    let fwd_color = if can_go_forward { pal.text } else { pal.text_muted };
    let back_style = format!("display: flex; align-items: center; justify-content: center; width: 32px; height: 34px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {back_color}; font-size: 14px; flex-shrink: 0;", pal.btn_bg, pal.border);
    let fwd_style = format!("display: flex; align-items: center; justify-content: center; width: 32px; height: 34px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {fwd_color}; font-size: 14px; flex-shrink: 0;", pal.btn_bg, pal.border);
    let reload_style = format!("display: flex; align-items: center; justify-content: center; width: 32px; height: 34px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {}; font-size: 14px; flex-shrink: 0;", pal.btn_bg, pal.border, pal.text);
    let home_style = format!("display: flex; align-items: center; justify-content: center; width: 58px; height: 34px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {}; font-size: 12px; flex-shrink: 0;", pal.btn_bg, pal.border, pal.text);

    let omnibox_wrap_style = format!("display: flex; flex-direction: row; align-items: center; flex: 1; min-width: 260px; height: 36px; border-radius: 18px; background-color: {}; border: 1px solid {}; padding: 0px 8px; gap: 8px;", pal.input_bg, pal.border);
    let omnibox_input_style = format!("flex: 1; min-width: 120px; height: 28px; border-radius: 12px; background-color: {}; border: 0px solid transparent; color: {}; font-size: 13px; padding: 4px 8px;", pal.input_bg, pal.text);

    let btn_browse_style = pill_btn_style(54, drawer() == ActiveDrawer::None, "#0284c7", pal);
    let btn_lookdev_style = pill_btn_style(68, drawer() == ActiveDrawer::LookDev, "#059669", pal);
    let btn_place_style = pill_btn_style(84, drawer() == ActiveDrawer::PlaceStudio, "#0369a1", pal);
    let btn_synth_style = pill_btn_style(78, drawer() == ActiveDrawer::SynthLlm, "#7c3aed", pal);
    let btn_scen_style = pill_btn_style(68, drawer() == ActiveDrawer::ScenarioStudio, "#0f766e", pal);
    let btn_pers_style = pill_btn_style(80, drawer() == ActiveDrawer::Personalisation, "#0284c7", pal);
    let btn_soc_style = pill_btn_style(72, drawer() == ActiveDrawer::SocialWeb, "#7c3aed", pal);

    let drawer_style = format!("width: {drawer_w}px; height: {stage_h}px; flex-shrink: 0; overflow-y: auto; overflow-x: hidden; display: flex; flex-direction: column; gap: 10px; padding: 12px; background-color: {}; border-left: 1px solid {};", pal.surface, pal.border);
    let card_style = format!("display: flex; flex-direction: column; width: 336px; gap: 6px; padding: 12px; border-radius: 12px; background-color: {}; border: 1px solid {}; flex-shrink: 0;", pal.card_bg, pal.border);
    let field_style = format!("width: 310px; height: 30px; border-radius: 8px; padding: 4px 10px; background-color: {}; border: 1px solid {}; color: {}; font-size: 12px;", pal.input_bg, pal.border, pal.text);
    let soft_btn_style = format!("width: 310px; height: 30px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {}; font-size: 12px;", pal.btn_bg, pal.border, pal.text);
    let hud_btn_style = format!("display: flex; align-items: center; justify-content: center; width: 82px; height: 28px; border-radius: 7px; background-color: {}; border: 1px solid {}; color: {}; font-size: 11px;", pal.btn_bg, pal.border, pal.text);

    // Omnibox URL history & bookmark autocomplete suggestions
    let omnibox_query = omnibox_text.read().trim().to_ascii_lowercase();
    let active_uri_lower = active_tab
        .as_ref()
        .map(|t| t.uri.to_ascii_lowercase())
        .unwrap_or_default();
    let mut autocomplete_candidates: Vec<String> = vec![
        "https://webizen.au".to_string(),
        "qualia://chora/universe".to_string(),
        "https://example.org".to_string(),
    ];
    for snap in &snapshots {
        if !autocomplete_candidates.iter().any(|u| u.eq_ignore_ascii_case(&snap.uri)) {
            autocomplete_candidates.push(snap.uri.clone());
        }
    }
    for bm in &personalisation.read().bookmarks {
        if !autocomplete_candidates.iter().any(|u| u.eq_ignore_ascii_case(&bm.uri)) {
            autocomplete_candidates.push(bm.uri.clone());
        }
    }
    let autocomplete_matches: Vec<String> = if !omnibox_query.is_empty() && omnibox_query != active_uri_lower {
        autocomplete_candidates
            .into_iter()
            .filter(|u| u.to_ascii_lowercase().contains(&omnibox_query))
            .take(5)
            .collect()
    } else {
        Vec::new()
    };

    if let Some(picked_now) = status_3d.selected_node_label.as_deref()
        && picked_now != last_picked_entity.read().as_str()
    {
        last_picked_entity.set(picked_now.to_string());
        let g = scenario_graph.read().clone();
        if scenario_sim.write().fire_pick_3d_entity(&g, picked_now).is_some() {
            scenario_play_overlay_open.set(true);
        }
    }

    let selected_entity_for_actor = status_3d.selected_node_label.clone();
    let picked_label = status_3d
        .selected_node_label
        .as_deref()
        .unwrap_or("Drag to orbit · Scroll to zoom · Click any spatial form");

    rsx! {
        div {
            style: "{root_style}",

            // =================================================================
            // ROW 1: CUSTOM FRAMELESS TITLEBAR + HOLOGRAPHIC EMBLEM + TABS (44px)
            // =================================================================
            div {
                style: "{strip_style}",

                // Live 60fps Animated Holographic Webizen Emblem
                div {
                    style: "width: 32px; height: 32px; border-radius: 16px; display: block;",
                    object {
                        "data": brand_3d_icon_attr.clone(),
                        style: "width: 32px; height: 32px; display: block;",
                    }
                }

                div {
                    style: "display: flex; align-items: center; justify-content: center; width: 64px; height: 30px; border-radius: 8px; background-color: #0284c7; color: #ffffff; font-size: 13px;",
                    onmousedown: move |_| {
                        let _ = win_for_drag_brand.drag_window();
                    },
                    "Webizen"
                }

                for tab in visible_tabs {
                    {
                        let bg = if tab.active { pal.tab_active_bg } else { pal.tab_inactive_bg };
                        let brd = if tab.active { pal.accent } else { pal.border };
                        let fg = if tab.active { pal.text } else { pal.text_muted };
                        let pill_style = format!("display: flex; flex-direction: row; align-items: center; width: {tab_pill_w}px; height: 32px; border-radius: 9px; padding: 0px 4px; gap: 2px; background-color: {bg}; border: 1px solid {brd}; flex-shrink: 0;");
                        let lbl_style = format!("width: {tab_lbl_w}px; height: 26px; background-color: transparent; border: 0px solid transparent; color: {fg}; font-size: 11px; padding: 0px 2px;");
                        let w3d_t = webizen_for_tab.clone();
                        let ch_t = chora_for_tab.clone();
                        let tab_click = tab.clone();
                        let tab_id_close = tab.id;
                        rsx! {
                            div {
                                key: "{tab.id.0}",
                                style: "{pill_style}",

                                button {
                                    style: "{lbl_style}",
                                    onclick: move |_| {
                                        tabs.write().set_active(tab_click.id);
                                        omnibox_text.set(tab_click.uri.clone());
                                        dispatch_tab_navigation(&tab_click, &ch_t, &w3d_t);
                                    },
                                    {match tab.kind {
                                        TabKind::World3D => format!("SPATIAL · {}", short_title(&tab.title)),
                                        TabKind::Web2D => format!("WEB · {}", short_title(&tab.title)),
                                        TabKind::HybridSpatialWeb => format!("HYB · {}", short_title(&tab.title)),
                                    }}
                                }

                                button {
                                    style: "width: 22px; height: 22px; border-radius: 6px; background-color: transparent; border: 0px solid transparent; color: #64748b; font-size: 12px; padding: 0px;",
                                    onclick: move |_| {
                                        tabs.write().close_tab(tab_id_close);
                                        if let Some(cur) = tabs.read().active_snapshot() {
                                            omnibox_text.set(cur.uri);
                                        }
                                    },
                                    "✕"
                                }
                            }
                        }
                    }
                }

                if overflow_tab_count > 0 {
                    div {
                        style: "display: flex; align-items: center; justify-content: center; padding: 0px 8px; height: 28px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text_muted}; font-size: 11px; flex-shrink: 0;",
                        "+{overflow_tab_count}"
                    }
                }

                button {
                    style: "display: flex; align-items: center; justify-content: center; width: 52px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #15803d; font-size: 11px; flex-shrink: 0;",
                    onclick: move |_| {
                        let opened = tabs.write().open_tab("https://example.org");
                        if let Ok(id) = opened {
                            tabs.write().set_active(id);
                            omnibox_text.set("https://example.org".to_string());
                            chora_for_new_web.send(Chora2dCommand::NavigateUrl {
                                url: "https://example.org".to_string(),
                                enable_js: true,
                            });
                        }
                    },
                    "＋ Web"
                }

                button {
                    style: "display: flex; align-items: center; justify-content: center; width: 62px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #0284c7; font-size: 11px; flex-shrink: 0;",
                    onclick: move |_| {
                        let opened = tabs.write().open_tab("qualia://chora/universe");
                        if let Ok(id) = opened {
                            tabs.write().set_active(id);
                            omnibox_text.set("qualia://chora/universe".to_string());
                            webizen_for_new_3d.send(Webizen3dCommand::LoadWorldUri(
                                "qualia://chora/universe".to_string(),
                            ));
                        }
                    },
                    "＋ Spatial"
                }

                // Draggable frameless titlebar grip
                div {
                    style: "{tab_spacer_style}",
                    onmousedown: move |_| {
                        let _ = win_for_drag_spacer.drag_window();
                    },
                }

                button {
                    style: "{btn_browse_style}",
                    onclick: move |_| drawer.set(ActiveDrawer::None),
                    "Browse"
                }
                button {
                    style: "{btn_lookdev_style}",
                    onclick: move |_| {
                        drawer.set(if drawer() == ActiveDrawer::LookDev {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::LookDev
                        });
                    },
                    "Look-Dev"
                }
                button {
                    style: "{btn_place_style}",
                    onclick: move |_| {
                        drawer.set(if drawer() == ActiveDrawer::PlaceStudio {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::PlaceStudio
                        });
                    },
                    "Place Studio"
                }
                button {
                    style: "{btn_synth_style}",
                    onclick: move |_| {
                        drawer.set(if drawer() == ActiveDrawer::SynthLlm {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::SynthLlm
                        });
                    },
                    "Synth & LLM"
                }
                button {
                    style: "{btn_scen_style}",
                    onclick: move |_| {
                        drawer.set(if drawer() == ActiveDrawer::ScenarioStudio {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::ScenarioStudio
                        });
                    },
                    "Scenario"
                }
                button {
                    style: "display: flex; align-items: center; justify-content: center; width: 42px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text_muted}; font-size: 11px; flex-shrink: 0;",
                    onclick: move |_| dark_mode.toggle(),
                    if dark_mode() { "☀" } else { "☾" }
                }
                button {
                    style: "display: flex; align-items: center; justify-content: center; width: 28px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 14px; flex-shrink: 0;",
                    onclick: move |_| {
                        win_for_min.set_minimized(true);
                    },
                    "−"
                }
                button {
                    style: "display: flex; align-items: center; justify-content: center; width: 28px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 13px; flex-shrink: 0;",
                    onclick: move |_| {
                        let next = !win_for_max.is_maximized();
                        win_for_max.set_maximized(next);
                        is_maximized.set(next);
                    },
                    if is_maximized() { "❐" } else { "□" }
                }
                button {
                    style: "display: flex; align-items: center; justify-content: center; width: 28px; height: 30px; border-radius: 8px; background-color: #fee2e2; border: 1px solid #fca5a5; color: #b91c1c; font-size: 13px; flex-shrink: 0;",
                    onclick: move |_| -> () { std::process::exit(0); },
                    "✕"
                }
            }

            // =================================================================
            // ROW 2: NAVIGATION BAR & SINGLE-PILL OMNIBOX (50px)
            // =================================================================
            div {
                style: "{nav_style}",

                button {
                    style: "{back_style}",
                    onclick: move |_| {
                        let cur = tabs.read().active_snapshot();
                        if let Some(cur) = cur
                            && let Some(prev) = tabs.write().go_back(cur.id)
                        {
                            omnibox_text.set(prev.uri.clone());
                            dispatch_tab_navigation(&prev, &chora_for_back, &webizen_for_back);
                        }
                    },
                    "←"
                }
                button {
                    style: "{fwd_style}",
                    onclick: move |_| {
                        let cur = tabs.read().active_snapshot();
                        if let Some(cur) = cur
                            && let Some(next) = tabs.write().go_forward(cur.id)
                        {
                            omnibox_text.set(next.uri.clone());
                            dispatch_tab_navigation(&next, &chora_for_fwd, &webizen_for_fwd);
                        }
                    },
                    "→"
                }
                button {
                    style: "{reload_style}",
                    onclick: move |_| {
                        if let Some(cur) = tabs.read().active_snapshot() {
                            dispatch_tab_navigation(&cur, &chora_for_reload, &webizen_for_reload);
                        }
                    },
                    "↻"
                }
                button {
                    style: "{home_style}",
                    onclick: move |_| {
                        if let Ok(snap) = tabs.write().navigate_active("https://webizen.au") {
                            omnibox_text.set(snap.uri.clone());
                            webizen_for_home.send(Webizen3dCommand::LoadWorldUri(snap.uri));
                        }
                    },
                    "⌂ Home"
                }

                // Single Unified Rounded Omnibox Pill with live painted <input> text & caret!
                div {
                    style: "{omnibox_wrap_style}",

                    div {
                        style: "{badge_style}",
                        "{badge_label}"
                    }

                    input {
                        style: "{omnibox_input_style}",
                        value: "{omnibox_text}",
                        oninput: move |evt| omnibox_text.set(evt.value()),
                        onkeydown: move |evt| {
                            if evt.code() == Code::Enter {
                                let target = omnibox_text.read().clone();
                                if let Ok(snap) = tabs.write().navigate_active(&target) {
                                    omnibox_text.set(snap.uri.clone());
                                    match snap.kind {
                                        TabKind::Web2D => {
                                            chora_for_key.send(Chora2dCommand::NavigateUrl {
                                                url: snap.uri,
                                                enable_js: true,
                                            });
                                        }
                                        TabKind::World3D | TabKind::HybridSpatialWeb => {
                                            webizen_for_key.send(Webizen3dCommand::LoadWorldUri(snap.uri));
                                        }
                                    }
                                }
                            }
                        },
                    }

                    {
                        let is_starred = active_tab.as_ref().is_some_and(|t| {
                            personalisation
                                .read()
                                .bookmarks
                                .iter()
                                .any(|b| b.uri.eq_ignore_ascii_case(&t.uri))
                        });
                        let star_color = if is_starred { "#f59e0b" } else { pal.text_muted };
                        let star_glyph = if is_starred { "★" } else { "☆" };
                        let sel_sem = status_3d.selected_semantic_id;
                        rsx! {
                            button {
                                style: "display: flex; align-items: center; justify-content: center; width: 28px; height: 28px; border-radius: 14px; background-color: transparent; border: 0px solid transparent; color: {star_color}; font-size: 14px; flex-shrink: 0;",
                                onclick: move |_| {
                                    if let Some(snap) = tabs.read().active_snapshot() {
                                        let exists = personalisation
                                            .read()
                                            .bookmarks
                                            .iter()
                                            .any(|b| b.uri.eq_ignore_ascii_case(&snap.uri));
                                        if exists {
                                            personalisation
                                                .write()
                                                .bookmarks
                                                .retain(|b| !b.uri.eq_ignore_ascii_case(&snap.uri));
                                        } else {
                                            personalisation.write().add_bookmark(SemanticBookmark {
                                                uri: snap.uri,
                                                title: snap.title,
                                                kind: snap.kind,
                                                tags: vec!["starred".to_string()],
                                                semantic_entity_id: sel_sem,
                                            });
                                        }
                                    }
                                },
                                "{star_glyph}"
                            }
                        }
                    }

                    {
                        let chora_for_toggle = chora_2d_handle.clone();
                        let webizen_for_toggle = webizen_3d_handle.clone();
                        rsx! {
                            button {
                                style: "display: flex; align-items: center; justify-content: center; padding: 0px 10px; height: 28px; border-radius: 14px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.accent}; font-size: 11px; flex-shrink: 0;",
                                onclick: move |_| {
                                    let cur = tabs.read().active_snapshot();
                                    if let Some(cur) = cur
                                        && let Some(toggled) = tabs.write().toggle_engine_mode(cur.id)
                                    {
                                        dispatch_tab_navigation(&toggled, &chora_for_toggle, &webizen_for_toggle);
                                    }
                                },
                                {match tabs.read().active_snapshot().map(|s| s.kind) {
                                    Some(TabKind::World3D | TabKind::HybridSpatialWeb) => "Spatial ⇄ Web",
                                    _ => "Web ⇄ Spatial",
                                }}
                            }
                        }
                    }

                    button {
                        style: "display: flex; align-items: center; justify-content: center; width: 54px; height: 28px; border-radius: 14px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                        onclick: move |_| {
                            let target = omnibox_text.read().clone();
                            if let Ok(snap) = tabs.write().navigate_active(&target) {
                                omnibox_text.set(snap.uri.clone());
                                match snap.kind {
                                    TabKind::Web2D => {
                                        chora_for_nav.send(Chora2dCommand::NavigateUrl {
                                            url: snap.uri,
                                            enable_js: true,
                                        });
                                    }
                                    TabKind::World3D | TabKind::HybridSpatialWeb => {
                                        webizen_for_nav.send(Webizen3dCommand::LoadWorldUri(snap.uri));
                                    }
                                }
                            }
                        },
                        "Go"
                    }
                }

                button {
                    style: "{btn_pers_style}",
                    onclick: move |_| {
                        drawer.set(if drawer() == ActiveDrawer::Personalisation {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::Personalisation
                        });
                    },
                    "Personal"
                }

                button {
                    style: "{btn_soc_style}",
                    onclick: move |_| {
                        drawer.set(if drawer() == ActiveDrawer::SocialWeb {
                            ActiveDrawer::None
                        } else {
                            ActiveDrawer::SocialWeb
                        });
                    },
                    "Social"
                }
            }

            if !autocomplete_matches.is_empty() {
                div {
                    style: "display: flex; flex-direction: row; align-items: center; width: 100%; height: 32px; padding: 0px 14px; gap: 6px; background-color: {pal.surface}; border-bottom: 1px solid {pal.border}; flex-shrink: 0;",
                    span { style: "color: {pal.text_muted}; font-size: 11px;", "Suggestions:" }
                    for suggestion in autocomplete_matches {
                        {
                            let sug_uri = suggestion.clone();
                            let ch_s = chora_2d_handle.clone();
                            let w3d_s = webizen_3d_handle.clone();
                            rsx! {
                                button {
                                    key: "{suggestion}",
                                    style: "height: 24px; padding: 0px 10px; border-radius: 12px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.accent}; font-size: 11px;",
                                    onclick: move |_| {
                                        if let Ok(snap) = tabs.write().navigate_active(&sug_uri) {
                                            omnibox_text.set(snap.uri.clone());
                                            dispatch_tab_navigation(&snap, &ch_s, &w3d_s);
                                        }
                                    },
                                    "{suggestion}"
                                }
                            }
                        }
                    }
                }
            }

            // =================================================================
            // ROW 3: MAIN STAGE — ISOLATED CHORA 2D OR SPATIAL LENS VIEWPORT + DRAWER
            // =================================================================
            div {
                style: "{stage_style}",

                div {
                    style: "{vp_w_style}",

                    if active_kind == TabKind::Web2D {
                        div {
                            style: "{obj_box_style}",
                            object {
                                "data": chora_2d_attr.clone(),
                                style: "{obj_box_style}",
                            }
                        }

                        div {
                            style: "{hud_row_style}",

                            button {
                                style: "width: 112px; height: 28px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #15803d; font-size: 11px;",
                                onclick: move |_| {
                                    omnibox_text.set("https://example.org".to_string());
                                    chora_for_ex.send(Chora2dCommand::NavigateUrl {
                                        url: "https://example.org".to_string(),
                                        enable_js: true,
                                    });
                                },
                                "Load example.org"
                            }
                            button {
                                style: "width: 96px; height: 28px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                onclick: move |_| {
                                    omnibox_text.set("https://www.w3.org".to_string());
                                    chora_for_w3.send(Chora2dCommand::NavigateUrl {
                                        url: "https://www.w3.org".to_string(),
                                        enable_js: true,
                                    });
                                },
                                "Load w3.org"
                            }
                            button {
                                style: "{hud_btn_style}",
                                onclick: move |_| chora_for_up.send(Chora2dCommand::ScrollBy { dx: 0.0, dy: -160.0 }),
                                "Scroll Up"
                            }
                            button {
                                style: "{hud_btn_style}",
                                onclick: move |_| chora_for_dn.send(Chora2dCommand::ScrollBy { dx: 0.0, dy: 160.0 }),
                                "Scroll Down"
                            }

                            div { style: "{hud_spacer_style}" }

                            span {
                                style: "color: {pal.text_muted}; font-size: 12px;",
                                if let Some(href) = status_2d.hovered_link.as_deref() {
                                    "Link -> {href}"
                                } else {
                                    "Chora 2D: {status_2d.frame_width}x{status_2d.frame_height} · {status_2d.stylesheets_loaded} CSS · {status_2d.links.len()} links"
                                }
                            }
                        }
                    } else {
                        NativeHospitalityBar {
                            tab_id: active_tab_id,
                            tab_uri: active_tab_uri.clone(),
                            tab_kind: active_kind,
                            active_lens: active_lens,
                            badge: active_badge.unwrap_or_else(EpistemicBadge::default),
                            whisper: active_whisper.clone(),
                            tabs: tabs,
                        }

                        if matches!(active_lens, PresentationLens::PageLens | PresentationLens::MapLens) {
                            div {
                                style: "width: 100%; padding: 6px 14px; background-color: rgba(15, 23, 42, 0.9); border-bottom: 1px solid #22324f; color: #cbd5e1; font-size: 11px;",
                                if active_lens == PresentationLens::PageLens {
                                    "Page Lens active — calm structured hypermedia & .q42 document view ({active_tab_uri})"
                                } else {
                                    "Map Lens active — spatial cartographic projection & Characterized Place coordinates ({active_tab_uri})"
                                }
                            }
                        }

                        div {
                            style: "{obj_box_style}",
                            object {
                                "data": webizen_3d_attr.clone(),
                                style: "{obj_box_style}",
                            }
                        }

                        if scenario_play_overlay_open() {
                            div {
                                style: "width: 100%; padding: 10px 16px; display: flex; flex-direction: column; gap: 6px; background-color: rgba(15, 23, 42, 0.92); border-top: 1px solid #0284c7; color: #f8fafc;",
                                div {
                                    style: "display: flex; flex-direction: row; align-items: center; justify-content: space-between; width: 100%;",
                                    span {
                                        style: "color: #38bdf8; font-size: 12px;",
                                        "▶ {sim_view.speaker}  ·  {sim_state_summary}"
                                    }
                                    button {
                                        style: "width: 24px; height: 22px; border-radius: 6px; background-color: transparent; border: 1px solid #334155; color: #cbd5e1; font-size: 11px;",
                                        onclick: move |_| scenario_play_overlay_open.set(false),
                                        "✕"
                                    }
                                }
                                p {
                                    style: "margin: 0px; color: #f1f5f9; font-size: 13px;",
                                    "{sim_view.line_text}"
                                }
                                div {
                                    style: "display: flex; flex-direction: row; flex-wrap: wrap; gap: 6px; width: 100%;",
                                    for ch in sim_view.choices.clone() {
                                        {
                                            let cid = ch.choice_id.clone();
                                            let unlocked = ch.unlocked;
                                            let c_bg = if unlocked { "#0284c7" } else { "#1e293b" };
                                            let c_fg = if unlocked { "#ffffff" } else { "#64748b" };
                                            rsx! {
                                                button {
                                                    key: "{ch.choice_id}",
                                                    style: "height: 28px; padding: 0px 12px; border-radius: 14px; background-color: {c_bg}; border: 1px solid #38bdf8; color: {c_fg}; font-size: 11px;",
                                                    disabled: !unlocked,
                                                    onclick: move |_| {
                                                        let g = scenario_graph.read().clone();
                                                        scenario_sim.write().choose(&g, &cid);
                                                    },
                                                    if unlocked { "{ch.label}" } else { "🔒 {ch.label}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div {
                            style: "{hud_row_style}",

                            {
                                let w3d_f = webizen_3d_handle.clone();
                                let w3d_g = webizen_3d_handle.clone();
                                let w3d_o = webizen_3d_handle.clone();
                                let w3d_gx = webizen_3d_handle.clone();
                                let w3d_gy = webizen_3d_handle.clone();
                                let w3d_gz = webizen_3d_handle.clone();
                                rsx! {
                                    button {
                                        style: "padding: 0px 9px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.accent}; font-size: 11px; flex-shrink: 0;",
                                        onclick: move |_| w3d_f.send(Webizen3dCommand::TeleportRealm("field-studio".to_string())),
                                        "Field"
                                    }
                                    button {
                                        style: "padding: 0px 9px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.accent}; font-size: 11px; flex-shrink: 0;",
                                        onclick: move |_| w3d_g.send(Webizen3dCommand::TeleportRealm("community-grounds".to_string())),
                                        "Grounds"
                                    }
                                    button {
                                        style: "padding: 0px 9px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.accent}; font-size: 11px; flex-shrink: 0;",
                                        onclick: move |_| w3d_o.send(Webizen3dCommand::TeleportRealm("earth-solar-orbit".to_string())),
                                        "Orbit"
                                    }
                                    button {
                                        style: "width: 30px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #ef4444; font-size: 11px; flex-shrink: 0;",
                                        onclick: move |_| w3d_gx.send(Webizen3dCommand::DragSelectedGizmo { axis: GizmoAxis::X, delta: 0.4 }),
                                        "X+"
                                    }
                                    button {
                                        style: "width: 30px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #22c55e; font-size: 11px; flex-shrink: 0;",
                                        onclick: move |_| w3d_gy.send(Webizen3dCommand::DragSelectedGizmo { axis: GizmoAxis::Y, delta: 0.4 }),
                                        "Y+"
                                    }
                                    button {
                                        style: "width: 30px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #3b82f6; font-size: 11px; flex-shrink: 0;",
                                        onclick: move |_| w3d_gz.send(Webizen3dCommand::DragSelectedGizmo { axis: GizmoAxis::Z, delta: 0.4 }),
                                        "Z+"
                                    }
                                }
                            }

                            button {
                                style: "width: 30px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 12px; flex-shrink: 0;",
                                onclick: move |_| webizen_for_orbit_l.send(Webizen3dCommand::OrbitDelta { yaw_rad: -0.25, pitch_rad: 0.0 }),
                                "⟲"
                            }
                            button {
                                style: "width: 30px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 12px; flex-shrink: 0;",
                                onclick: move |_| webizen_for_orbit_r.send(Webizen3dCommand::OrbitDelta { yaw_rad: 0.25, pitch_rad: 0.0 }),
                                "⟳"
                            }
                            button {
                                style: "width: 28px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 12px; flex-shrink: 0;",
                                onclick: move |_| webizen_for_zoom_in.send(Webizen3dCommand::DollyDelta(-0.6)),
                                "＋"
                            }
                            button {
                                style: "width: 28px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 12px; flex-shrink: 0;",
                                onclick: move |_| webizen_for_zoom_out.send(Webizen3dCommand::DollyDelta(0.6)),
                                "−"
                            }
                            button {
                                style: "padding: 0px 8px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text_muted}; font-size: 11px; flex-shrink: 0;",
                                onclick: move |_| webizen_for_reset.send(Webizen3dCommand::ResetCamera),
                                "Reset"
                            }

                            div { style: "{hud_spacer_style}" }

                            span {
                                style: "color: {pal.accent}; font-size: 11px;",
                                "WASD · {picked_label}"
                            }
                        }
                    }
                }

                // =============================================================
                // CONTEXTUAL RIGHT DRAWER (360px — SCROLLABLE STUDIO INSPECTOR)
                // =============================================================
                if drawer_open {
                    aside {
                        style: "{drawer_style}",

                        {
                            let (drawer_title, drawer_sub) = match drawer() {
                                ActiveDrawer::LookDev => (
                                    "Look-Dev & Epistemic Studio",
                                    "Zero-rebuild lighting, H0-H6 tier emulator & M0-M3 diagnostics",
                                ),
                                ActiveDrawer::PlaceStudio => ("Place Studio", "Compose .10d forms & publish Characterized Places"),
                                ActiveDrawer::SynthLlm => ("Synth & Local LLM", "Etalon .p64 inference & Holographic 10D v2 seal"),
                                ActiveDrawer::ScenarioStudio => ("Scenario Studio", "Actors, branching LogicExpr & spatial triggers"),
                                ActiveDrawer::Personalisation => ("Personalisation (.qap)", "Bookmarks, lenses & QECP extension lifecycle"),
                                ActiveDrawer::SocialWeb => ("Social-Web (.qap)", "Solid LDP + WAC pods, Source Whisper & QDNF peers"),
                                ActiveDrawer::None => ("", ""),
                            };
                            rsx! {
                                div {
                                    style: "display: flex; flex-direction: row; align-items: center; justify-content: space-between; width: 336px; padding: 6px 4px 8px 4px; border-bottom: 1px solid {pal.border}; flex-shrink: 0;",
                                    div {
                                        style: "display: flex; flex-direction: column; gap: 2px;",
                                        span { style: "color: {pal.text}; font-size: 14px;", "{drawer_title}" }
                                        span { style: "color: {pal.text_muted}; font-size: 11px;", "{drawer_sub}" }
                                    }
                                    button {
                                        style: "width: 26px; height: 26px; border-radius: 7px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text_muted}; font-size: 12px;",
                                        onclick: move |_| drawer.set(ActiveDrawer::None),
                                        "✕"
                                    }
                                }
                            }
                        }

                        if drawer() == ActiveDrawer::LookDev {
                            LookDevStudioDrawer {
                                tab_id: active_tab_id,
                                tab_kind: active_kind,
                                active_lens: active_lens,
                                lookdev: active_lookdev.clone(),
                                badge: active_badge,
                                tabs: tabs,
                                card_style: card_style.clone(),
                                soft_btn_style: soft_btn_style.clone(),
                                text_color: pal.text.to_string(),
                                muted_color: pal.text_muted.to_string(),
                                input_bg: pal.input_bg.to_string(),
                                border_color: pal.border.to_string(),
                            }
                        }

                        if drawer() == ActiveDrawer::PlaceStudio {
                            div {
                                style: "{card_style}",
                                span { style: "color: #0284c7; font-size: 11px;", "1. FIND A PLACE" }
                                for p in places.read().clone() {
                                    {
                                        let w3d = webizen_for_place.clone();
                                        let btn_s = soft_btn_style.clone();
                                        rsx! {
                                            button {
                                                style: "{btn_s}",
                                                onclick: move |_| {
                                                    let proj = PlaceManifoldProject::new(p.clone());
                                                    w3d.send(Webizen3dCommand::SetScene(proj.to_render_scene()));
                                                    omnibox_text.set(p.place_uri.clone());
                                                    place_status_msg.set(format!("Active: {} ({:.3}, {:.3})", p.name, p.coordinate.latitude, p.coordinate.longitude));
                                                    place_project.set(proj);
                                                },
                                                "{p.name}"
                                            }
                                        }
                                    }
                                }
                            }

                            div {
                                style: "{card_style}",
                                span { style: "color: #059669; font-size: 11px;", "2. MULTI-REPO ASSET DISCOVERY" }
                                button {
                                    style: "width: 310px; height: 32px; border-radius: 8px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                    onclick: move |_| {
                                        let count = asset_catalog.write().scan_all(80);
                                        place_status_msg.set(format!("Indexed {count} assets across local repos."));
                                    },
                                    "Scan Local Asset Repositories"
                                }
                                input {
                                    style: "{field_style}",
                                    value: "{asset_query}",
                                    oninput: move |evt| asset_query.set(evt.value()),
                                }
                                for asset in discovered_matches {
                                    {
                                        let w3d = webizen_for_add.clone();
                                        let btn_s = soft_btn_style.clone();
                                        rsx! {
                                            button {
                                                style: "{btn_s}",
                                                onclick: move |_| {
                                                    let (scene, placed_pos, placed_id) = {
                                                        let mut proj = place_project.write();
                                                        let inst = proj.add_discovered_asset(&asset);
                                                        let p = inst.transform.position;
                                                        let id = inst.instance_id.clone();
                                                        (
                                                            proj.to_render_scene(),
                                                            [p[0] as f32, p[1] as f32, p[2] as f32],
                                                            id,
                                                        )
                                                    };
                                                    w3d.send(Webizen3dCommand::SetScene(scene));
                                                    if let Some(artifact_path) = &asset.primary_artifact {
                                                        let p_str = artifact_path.to_string_lossy().to_ascii_lowercase();
                                                        if p_str.ends_with(".10d") || p_str.ends_with(".hmc") {
                                                            let tint = if asset.repo_name == "eco-intent" {
                                                                [0.28, 0.78, 0.42]
                                                            } else {
                                                                [0.72, 0.62, 0.48]
                                                            };
                                                            w3d.send(Webizen3dCommand::Load10dAssetInstance {
                                                                id: placed_id,
                                                                path: artifact_path.clone(),
                                                                position: placed_pos,
                                                                scale: 1.25,
                                                                tint,
                                                            });
                                                        }
                                                    }
                                                    place_status_msg.set(format!("Added [{}] {} into Characterized Place", asset.repo_name, asset.display_name));
                                                },
                                                "+ [{asset.repo_name}] {asset.display_name}"
                                            }
                                        }
                                    }
                                }
                            }

                            if !placed_instances.is_empty() {
                                div {
                                    style: "{card_style}",
                                    span { style: "color: #7c3aed; font-size: 11px;", "PLACED INSTANCES ({placed_instances.len()})" }
                                    for inst in placed_instances.into_iter().take(3) {
                                        {
                                            let w3d_n = webizen_for_inst.clone();
                                            let w3d_r = webizen_for_inst.clone();
                                            let id_n = inst.instance_id.clone();
                                            let id_r = inst.instance_id.clone();
                                            rsx! {
                                                div {
                                                    style: "display: flex; flex-direction: row; align-items: center; width: 310px; gap: 4px;",
                                                    span { style: "width: 182px; color: {pal.text}; font-size: 11px;", "{inst.asset_slug}" }
                                                    button {
                                                        style: "width: 60px; height: 24px; border-radius: 6px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #0284c7; font-size: 10px;",
                                                        onclick: move |_| {
                                                            let scene = {
                                                                let mut proj = place_project.write();
                                                                proj.nudge_instance(&id_n, 0.35, 0.1, 0.0);
                                                                proj.to_render_scene()
                                                            };
                                                            w3d_n.send(Webizen3dCommand::SetScene(scene));
                                                        },
                                                        "Move +X"
                                                    }
                                                    button {
                                                        style: "width: 60px; height: 24px; border-radius: 6px; background-color: #fee2e2; border: 1px solid #fca5a5; color: #b91c1c; font-size: 10px;",
                                                        onclick: move |_| {
                                                            let scene = {
                                                                let mut proj = place_project.write();
                                                                proj.remove_instance(&id_r);
                                                                proj.to_render_scene()
                                                            };
                                                            w3d_r.send(Webizen3dCommand::SetScene(scene));
                                                        },
                                                        "Remove"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            div {
                                style: "{card_style}",
                                span { style: "color: #d97706; font-size: 11px;", "3. SAVE LOCALLY & PUBLISH" }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "{place_status_msg}" }
                                button {
                                    style: "width: 310px; height: 32px; border-radius: 8px; background-color: #059669; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                    onclick: move |_| {
                                        let slug = place_project.read().place.slug.clone();
                                        let save_dir = std::env::current_dir()
                                            .unwrap_or_else(|_| PathBuf::from("."))
                                            .join("saved-places")
                                            .join(&slug);
                                        let vibe_src = compile_to_vibescript(&scenario_graph.read());
                                        let n3_src = compile_to_n3(&scenario_graph.read());
                                        match place_project.write().save_locally(&save_dir, Some(&vibe_src), Some(&n3_src)) {
                                            Ok(dir) => place_status_msg.set(format!("Saved -> {}", dir.display())),
                                            Err(e) => place_status_msg.set(format!("Save error: {e}")),
                                        }
                                    },
                                    "Save Place Locally (.q42 + .vibe + .n3)"
                                }
                                button {
                                    style: "width: 310px; height: 32px; border-radius: 8px; background-color: #7c3aed; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                    onclick: move |_| {
                                        let job = PlacePublishJob::queue(&place_project.read(), PublishTarget::WebizenHostQcdn);
                                        let summary = if job.validation.passed {
                                            format!("Queued {} for Synth seal & publish.", job.job_id)
                                        } else {
                                            format!("Blockers: {}", job.validation.blockers.join("; "))
                                        };
                                        place_status_msg.set(summary);
                                        last_publish_job.set(Some(job));
                                    },
                                    "Queue for Processing & Online Publish"
                                }
                            }
                        }

                        if drawer() == ActiveDrawer::SynthLlm {
                            div {
                                style: "{card_style}",
                                span { style: "color: #7c3aed; font-size: 11px;", "LOCAL OR ONLINE LLM ASSISTANT" }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 99px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                        onclick: move |_| {
                                            synth_session.write().llm = LlmProviderConfig::local_etalon_default();
                                            synth_status_msg.set("Local Etalon .p64 active".to_string());
                                        },
                                        "Etalon .p64"
                                    }
                                    button {
                                        style: "width: 99px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                        onclick: move |_| {
                                            synth_session.write().llm = LlmProviderConfig::local_qualia_daemon_default();
                                            synth_status_msg.set("QualiaDB local daemon active (127.0.0.1:4242)".to_string());
                                        },
                                        "Qualia LLM"
                                    }
                                    button {
                                        style: "width: 99px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #d97706; font-size: 11px;",
                                        onclick: move |_| {
                                            let mut cfg = LlmProviderConfig::online_template();
                                            cfg.online_enabled = true;
                                            synth_session.write().llm = cfg;
                                            synth_status_msg.set("Online LLM enabled (WEBIZEN_LLM_API_KEY)".to_string());
                                        },
                                        "Online API"
                                    }
                                }
                                input {
                                    style: "{field_style}",
                                    value: "{p64_vault_input}",
                                    oninput: move |evt| p64_vault_input.set(evt.value()),
                                }
                                button {
                                    style: "{soft_btn_style}",
                                    onclick: move |_| {
                                        let raw = p64_vault_input.read().trim().to_string();
                                        if raw.is_empty() {
                                            synth_session.write().llm.p64_vault_path = None;
                                            synth_status_msg.set("Cleared .p64 vault path.".to_string());
                                        } else {
                                            synth_session.write().llm.p64_vault_path = Some(PathBuf::from(&raw));
                                            synth_status_msg.set(format!("Mounted Etalon .p64 vault: {raw}"));
                                        }
                                    },
                                    "Mount Local Etalon .p64 Vault"
                                }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "Model: {synth_session.read().llm.model_name}" }
                            }

                            div {
                                style: "{card_style}",
                                span { style: "color: #0284c7; font-size: 11px;", "SYNTH ASSET GENERATOR / UPDATER" }
                                input {
                                    style: "{field_style}",
                                    value: "{synth_slug_input}",
                                    oninput: move |evt| synth_slug_input.set(evt.value()),
                                }
                                input {
                                    style: "{field_style}",
                                    value: "{synth_prompt_input}",
                                    oninput: move |evt| synth_prompt_input.set(evt.value()),
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 32px; border-radius: 8px; background-color: #7c3aed; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                        onclick: move |_| {
                                            let slug = synth_slug_input.read().clone();
                                            let prompt = synth_prompt_input.read().clone();
                                            match synth_session.write().draft_asset_task(SynthActionKind::CreateNewAsset, &slug, "poiesis", &prompt) {
                                                Ok(task) => {
                                                    synth_status_msg.set(task.status_summary.clone());
                                                    synth_output_preview.set(task.generated_vibe_source.clone());
                                                }
                                                Err(e) => synth_status_msg.set(format!("Error: {e}")),
                                            }
                                        },
                                        "Create Asset .vibe"
                                    }
                                    button {
                                        style: "width: 152px; height: 32px; border-radius: 8px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                        onclick: move |_| {
                                            let prompt = synth_prompt_input.read().clone();
                                            match synth_session.read().generate_with_llm(
                                                "You are a Webizen AI Synth assistant. Output concise VibeScript capability.invoke code.",
                                                &prompt,
                                            ) {
                                                Ok(reply) => {
                                                    synth_status_msg.set("Live LLM response received.".to_string());
                                                    synth_output_preview.set(reply);
                                                }
                                                Err(e) => synth_status_msg.set(format!("LLM: {e}")),
                                            }
                                        },
                                        "Call Live LLM"
                                    }
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                        onclick: move |_| {
                                            match synth_session.read().find_morphisms_cli("manifold") {
                                                Ok(out) => {
                                                    synth_status_msg.set("Synth CLI morphism lookup succeeded.".to_string());
                                                    synth_output_preview.set(out.chars().take(420).collect());
                                                }
                                                Err(e) => synth_status_msg.set(format!("Synth CLI: {e}")),
                                            }
                                        },
                                        "Query Synth CLI"
                                    }
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: #059669; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            let slug = synth_slug_input.read().clone();
                                            let prompt = synth_prompt_input.read().clone();
                                            let task = match synth_session.write().draft_asset_task(
                                                SynthActionKind::CreateNewAsset,
                                                &slug,
                                                "poiesis",
                                                &prompt,
                                            ) {
                                                Ok(t) => t.clone(),
                                                Err(e) => {
                                                    synth_status_msg.set(format!("Draft error: {e}"));
                                                    return;
                                                }
                                            };
                                            let place_slug = place_project.read().place.slug.clone();
                                            let place_dir = std::env::current_dir()
                                                .unwrap_or_else(|_| PathBuf::from("."))
                                                .join("saved-places")
                                                .join(&place_slug);
                                            match synth_session.read().produce_asset_10d(&task, &place_dir) {
                                                Ok(bundle) => {
                                                    let placed_id = format!("synth-{}", task.target_slug);
                                                    webizen_for_synth.send(Webizen3dCommand::Load10dAssetInstance {
                                                        id: placed_id,
                                                        path: bundle.asset_10d_path.clone(),
                                                        position: [0.0, 0.0, -2.5],
                                                        scale: 1.25,
                                                        tint: [0.68, 0.62, 0.52],
                                                    });
                                                    let mode = if bundle.used_synth_cli { "synth-mcp CLI" } else { "built-in Holographic 10D v2 seal" };
                                                    synth_status_msg.set(format!(
                                                        "Compiled ({mode}) & hot-loaded {}",
                                                        bundle.asset_10d_path.display()
                                                    ));
                                                    synth_output_preview.set(format!(
                                                        "vibe: {}\n10d:  {}\nq42:  {}",
                                                        bundle.vibe_path.display(),
                                                        bundle.asset_10d_path.display(),
                                                        bundle.q42_manifest_path.display(),
                                                    ));
                                                }
                                                Err(e) => synth_status_msg.set(format!("Produce .10d error: {e}")),
                                            }
                                        },
                                        "Produce & Hot-Load .10d"
                                    }
                                }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "{synth_status_msg}" }
                                if !synth_output_preview.read().is_empty() {
                                    div {
                                        style: "width: 310px; padding: 8px; border-radius: 8px; background-color: {pal.input_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                        "{synth_output_preview}"
                                    }
                                }
                            }
                        }

                        if drawer() == ActiveDrawer::ScenarioStudio {
                            div {
                                style: "{card_style}",
                                span { style: "color: #0f766e; font-size: 11px;", "SCENARIO, ACTORS & BRANCHING LOGIC" }
                                p { style: "margin: 0px; color: {pal.text}; font-size: 13px;", "{scenario_graph.read().title}" }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "Actors: {scenario_graph.read().actors.len()} · Nodes: {scenario_graph.read().nodes.len()} · Triggers: {scenario_graph.read().triggers.len()} · Issues: {scenario_issues.len()}" }

                                // Actor CRUD bound to 3D entity URI
                                input {
                                    style: "{field_style}",
                                    value: "{new_actor_id}",
                                    oninput: move |evt| new_actor_id.set(evt.value()),
                                }
                                input {
                                    style: "{field_style}",
                                    value: "{new_actor_name}",
                                    oninput: move |evt| new_actor_name.set(evt.value()),
                                }
                                button {
                                    style: "{soft_btn_style}",
                                    onclick: move |_| {
                                        let aid = new_actor_id.read().trim().to_string();
                                        let aname = new_actor_name.read().trim().to_string();
                                        if !aid.is_empty() && !aname.is_empty() {
                                            let bound = selected_entity_for_actor.clone();
                                            scenario_graph.write().upsert_actor(ScenarioActor {
                                                actor_id: aid,
                                                display_name: aname,
                                                role: "Place Actor".to_string(),
                                                bound_instance_id: bound,
                                            });
                                        }
                                    },
                                    "+ Upsert Actor (Bind Selected Spatial Form)"
                                }

                                // Dialogue Node + LogicExpr Conditional Choice Builder
                                input {
                                    style: "{field_style}",
                                    value: "{new_node_id}",
                                    oninput: move |evt| new_node_id.set(evt.value()),
                                }
                                input {
                                    style: "{field_style}",
                                    value: "{new_node_line}",
                                    oninput: move |evt| new_node_line.set(evt.value()),
                                }
                                button {
                                    style: "{soft_btn_style}",
                                    onclick: move |_| {
                                        let next = (choice_condition_mode() + 1) % 3;
                                        choice_condition_mode.set(next);
                                    },
                                    {match choice_condition_mode() {
                                        1 => "Guard: CounterGte(community_trust >= 2)",
                                        2 => "Guard: FlagEquals(inspected_flora == true)",
                                        _ => "Guard: Always (click to cycle)",
                                    }}
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 30px; border-radius: 8px; background-color: #0f766e; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            let nid = new_node_id.read().clone();
                                            let line = new_node_line.read().clone();
                                            let speaker = scenario_graph
                                                .read()
                                                .actors
                                                .last()
                                                .map(|a| a.actor_id.clone())
                                                .unwrap_or_else(|| "steward".to_string());
                                            scenario_graph.write().add_node(DialogueNode {
                                                node_id: nid,
                                                speaker_actor_id: speaker,
                                                line_text: line,
                                                tone: "collaborative".to_string(),
                                                entry_effects: vec![],
                                                choices: vec![],
                                            });
                                        },
                                        "+ Add Dialogue Node"
                                    }
                                    button {
                                        style: "width: 152px; height: 30px; border-radius: 8px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            let cur_node = sim_view
                                                .current_node_id
                                                .clone()
                                                .unwrap_or_else(|| "welcome".to_string());
                                            let target = new_node_id.read().clone();
                                            let cond = match choice_condition_mode() {
                                                1 => LogicExpr::CounterGte {
                                                    key: "community_trust".to_string(),
                                                    min: 2,
                                                },
                                                2 => LogicExpr::FlagEquals {
                                                    key: "inspected_flora".to_string(),
                                                    expected: true,
                                                },
                                                _ => LogicExpr::Always,
                                            };
                                            scenario_graph.write().add_choice_to_node(
                                                &cur_node,
                                                DialogueChoice {
                                                    choice_id: format!("branch-{target}"),
                                                    label: format!("Explore → {target}"),
                                                    condition: cond,
                                                    effects: vec![StateEffect::AddCounter {
                                                        key: "community_trust".to_string(),
                                                        delta: 1,
                                                    }],
                                                    next_node_id: Some(target),
                                                },
                                            );
                                        },
                                        "+ Link Branch Choice"
                                    }
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                        onclick: move |_| {
                                            let target_node = new_node_id.read().clone();
                                            let entity = status_3d
                                                .selected_node_label
                                                .clone()
                                                .unwrap_or_else(|| place_project.read().place.place_uri.clone());
                                            let trig_id = format!("trig-{}", scenario_graph.read().triggers.len() + 1);
                                            scenario_graph.write().upsert_trigger(EnvironmentTrigger {
                                                trigger_id: trig_id,
                                                kind: TriggerKind::OnPick3dEntity {
                                                    instance_id: entity,
                                                },
                                                condition: LogicExpr::Always,
                                                start_dialogue_node: Some(target_node),
                                                effects: vec![],
                                            });
                                        },
                                        "+ Bind Spatial Trigger"
                                    }
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| scenario_play_overlay_open.toggle(),
                                        if scenario_play_overlay_open() { "Hide Spatial Overlay" } else { "▶ Play in Spatial Lens" }
                                    }
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: #059669; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            let place_slug = place_project.read().place.slug.clone();
                                            let place_dir = std::env::current_dir()
                                                .unwrap_or_else(|_| PathBuf::from("."))
                                                .join("saved-places")
                                                .join(&place_slug);
                                            match save_scenario_to_place(&scenario_graph.read(), &place_dir) {
                                                Ok(b) => scenario_io_status.set(format!(
                                                    "Saved .json/.vibe/.n3 -> {}",
                                                    b.json_path.display()
                                                )),
                                                Err(e) => scenario_io_status.set(format!("Save error: {e}")),
                                            }
                                        },
                                        "Save to Place"
                                    }
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                        onclick: move |_| {
                                            let place_slug = place_project.read().place.slug.clone();
                                            let place_dir = std::env::current_dir()
                                                .unwrap_or_else(|_| PathBuf::from("."))
                                                .join("saved-places")
                                                .join(&place_slug);
                                            match load_scenario_from_place(&place_dir) {
                                                Ok(g) => {
                                                    scenario_sim.set(ScenarioSimulator::start(&g));
                                                    scenario_graph.set(g);
                                                    scenario_io_status.set("Reloaded scenario.json from Place.".to_string());
                                                }
                                                Err(e) => scenario_io_status.set(e),
                                            }
                                        },
                                        "Load from Place"
                                    }
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #0284c7; font-size: 11px;",
                                        onclick: move |_| compiled_preview.set(compile_to_vibescript(&scenario_graph.read())),
                                        "Preview .vibe"
                                    }
                                    button {
                                        style: "width: 152px; height: 28px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #7c3aed; font-size: 11px;",
                                        onclick: move |_| compiled_preview.set(compile_to_n3(&scenario_graph.read())),
                                        "Preview .n3"
                                    }
                                }
                                if !scenario_io_status.read().is_empty() {
                                    p { style: "margin: 0px; color: #059669; font-size: 11px;", "{scenario_io_status}" }
                                }
                            }

                            div {
                                style: "{card_style}",
                                span { style: "color: #0284c7; font-size: 11px;", "LIVE DIALOGUE & WORLD-STATE SIMULATOR" }
                                p { style: "margin: 0px; color: #059669; font-size: 11px;", "State: {sim_state_summary}" }
                                p { style: "margin: 0px; color: {pal.text}; font-size: 12px;", "{sim_view.speaker}: {sim_view.line_text}" }
                                for ch in sim_view.choices {
                                    {
                                        let c_style = if ch.unlocked {
                                            format!("width: 310px; height: 30px; border-radius: 8px; background-color: {}; border: 1px solid #0284c7; color: {}; font-size: 11px;", pal.btn_bg, pal.text)
                                        } else {
                                            format!("width: 310px; height: 30px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {}; font-size: 11px;", pal.input_bg, pal.border, pal.text_muted)
                                        };
                                        rsx! {
                                            button {
                                                style: "{c_style}",
                                                disabled: !ch.unlocked,
                                                onclick: move |_| {
                                                    let g = scenario_graph.read().clone();
                                                    scenario_sim.write().choose(&g, &ch.choice_id);
                                                },
                                                if ch.unlocked { "{ch.label}" } else { "[Locked] {ch.label}" }
                                            }
                                        }
                                    }
                                }
                                button {
                                    style: "{soft_btn_style}",
                                    onclick: move |_| {
                                        let g = scenario_graph.read().clone();
                                        scenario_sim.set(ScenarioSimulator::start(&g));
                                    },
                                    "Reset Dry-Run"
                                }
                            }

                            if !compiled_preview.read().is_empty() {
                                div {
                                    style: "width: 336px; padding: 8px; border-radius: 8px; background-color: {pal.input_bg}; border: 1px solid {pal.border}; color: {pal.text}; font-size: 11px;",
                                    "{compiled_preview}"
                                }
                            }
                        }

                        if drawer() == ActiveDrawer::Personalisation {
                            div {
                                style: "{card_style}",
                                span { style: "color: {pal.accent}; font-size: 11px;", "LENSES & BOOKMARKS (.Q42)" }
                                p { style: "margin: 0px; color: {pal.text}; font-size: 13px;", "{p_card.title}" }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 12px;", "{p_card.summary}" }
                                button {
                                    style: "width: 310px; height: 32px; border-radius: 8px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                    onclick: move |_| {
                                        let cur = personalisation.read().epistemic_3d_lens_enabled;
                                        personalisation.write().epistemic_3d_lens_enabled = !cur;
                                    },
                                    "Toggle Spatial Epistemic Lens"
                                }
                                button {
                                    style: "{soft_btn_style}",
                                    onclick: move |_| {
                                        if let Some(snap) = tabs.read().active_snapshot() {
                                            personalisation.write().add_bookmark(SemanticBookmark {
                                                uri: snap.uri,
                                                title: snap.title,
                                                kind: snap.kind,
                                                tags: vec!["starred".to_string()],
                                                semantic_entity_id: status_3d.selected_semantic_id,
                                            });
                                        }
                                    },
                                    "★ Bookmark Current Tab (.q42)"
                                }
                                for bm in personalisation.read().bookmarks.clone() {
                                    {
                                        let btn_s = soft_btn_style.clone();
                                        let ch_bm = chora_2d_handle.clone();
                                        let w3d_bm = webizen_3d_handle.clone();
                                        rsx! {
                                            button {
                                                style: "{btn_s}",
                                                onclick: move |_| {
                                                    if let Ok(snap) = tabs.write().navigate_active(&bm.uri) {
                                                        omnibox_text.set(snap.uri.clone());
                                                        dispatch_tab_navigation(&snap, &ch_bm, &w3d_bm);
                                                    }
                                                },
                                                "★ {bm.title}"
                                            }
                                        }
                                    }
                                }
                            }

                            div {
                                style: "{card_style}",
                                span { style: "color: #059669; font-size: 11px;", "QECP SIGNED .QAP LIFECYCLE (ED25519 + ML-DSA-87)" }
                                for rec in ext_registry.read().active_modules().into_iter().cloned().collect::<Vec<_>>() {
                                    p {
                                        key: "{rec.manifest.module_id}",
                                        style: "margin: 0px; color: {pal.text}; font-size: 11px;",
                                        "✓ {rec.manifest.display_name} v{rec.manifest.version}"
                                    }
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 30px; border-radius: 8px; background-color: #059669; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            match QecpKeypair::generate() {
                                                Ok(kp) => {
                                                    let pub_key = kp.public_key();
                                                    let mut m = PersonalisationHost::starter_qap_manifest();
                                                    m.version = "0.2.0".to_string();
                                                    m.qecp_verified = false;
                                                    let caps = m.requested_capabilities.clone();
                                                    match build_signed_extension_qap(
                                                        &m,
                                                        "let personalisation_v2 = true;\n",
                                                        &kp,
                                                        "did:qi:natural-person-local-author",
                                                    ) {
                                                        Ok(bytes) => {
                                                            let stage_res = ext_registry
                                                                .write()
                                                                .stage_signed_qap_bytes(&bytes, Some(pub_key));
                                                            match stage_res {
                                                                Ok(staged) => {
                                                                    match ext_registry.write().activate_module(&staged.module_id, caps) {
                                                                        Ok(_) => qap_lifecycle_msg.set("QECP verified & hot-upgraded to v0.2.0".to_string()),
                                                                        Err(e) => qap_lifecycle_msg.set(format!("Activate error: {e}")),
                                                                    }
                                                                }
                                                                Err(e) => qap_lifecycle_msg.set(format!("QECP verify error: {e}")),
                                                            }
                                                        }
                                                        Err(e) => qap_lifecycle_msg.set(format!("Seal error: {e}")),
                                                    }
                                                }
                                                Err(e) => qap_lifecycle_msg.set(format!("Keygen error: {e}")),
                                            }
                                        },
                                        "Hot-Upgrade v0.2.0"
                                    }
                                    button {
                                        style: "width: 152px; height: 30px; border-radius: 8px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: #d97706; font-size: 11px;",
                                        onclick: move |_| {
                                            match ext_registry.write().rollback_module("org.webizen.personalisation.starter") {
                                                Ok(v) => qap_lifecycle_msg.set(format!("Rolled back cleanly to v{v}")),
                                                Err(e) => qap_lifecycle_msg.set(format!("Rollback: {e}")),
                                            }
                                        },
                                        "Rollback Version"
                                    }
                                }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "{qap_lifecycle_msg}" }
                            }
                        }

                        if drawer() == ActiveDrawer::SocialWeb {
                            div {
                                style: "{card_style}",
                                span { style: "color: #7c3aed; font-size: 11px;", "IDENTITY BOUNDARY (WHO-PLANE vs HANDLE-PLANE)" }
                                p { style: "margin: 0px; color: {pal.text}; font-size: 12px;", "{s_card.title}" }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "{s_card.summary}" }
                                p { style: "margin: 0px; color: #059669; font-size: 11px;", "Who-Plane (local only): {social_web.read().identity.natural_agent_did}" }

                                input {
                                    style: "{field_style}",
                                    value: "{solid_webid_input}",
                                    oninput: move |evt| solid_webid_input.set(evt.value()),
                                }
                                div {
                                    style: "display: flex; flex-direction: row; width: 310px; gap: 6px;",
                                    button {
                                        style: "width: 152px; height: 30px; border-radius: 8px; background-color: #7c3aed; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            let webid = solid_webid_input.read().trim().to_string();
                                            if !webid.is_empty() {
                                                social_web.write().connect_solid_pod(webid.clone());
                                                social_status_msg.set(format!("Handle-Plane Solid Pod linked: {webid}"));
                                            }
                                        },
                                        "Connect Solid Pod"
                                    }
                                    button {
                                        style: "width: 152px; height: 30px; border-radius: 8px; background-color: #0284c7; border: 0px solid transparent; color: #ffffff; font-size: 11px;",
                                        onclick: move |_| {
                                            match social_web.write().sync_qdnf_peer_presence(b"webizen-3d-presence-ping") {
                                                Ok(n) => social_status_msg.set(format!("QDNF Peer ONLINE ({n} protected bytes exchanged)")),
                                                Err(e) => social_status_msg.set(format!("QDNF error: {e}")),
                                            }
                                        },
                                        "Ping QDNF Peer"
                                    }
                                }
                            }

                            div {
                                style: "{card_style}",
                                span { style: "color: {pal.accent}; font-size: 11px;", "SOLID LDP + WAC ANNOTATIONS" }
                                input {
                                    style: "{field_style}",
                                    value: "{social_note_input}",
                                    oninput: move |evt| social_note_input.set(evt.value()),
                                }
                                button {
                                    style: "width: 310px; height: 32px; border-radius: 8px; background-color: #059669; border: 0px solid transparent; color: #ffffff; font-size: 12px;",
                                    onclick: move |_| {
                                        if let Some(snap) = tabs.read().active_snapshot() {
                                            let ann = SemanticAnnotation {
                                                target_uri: snap.uri,
                                                target_kind: snap.kind,
                                                semantic_entity_id: status_3d.selected_semantic_id,
                                                note: social_note_input.read().clone(),
                                                scope: RelationshipScope::CooperativeGroup,
                                            };
                                            social_web.write().add_annotation(ann.clone());
                                            let pod_dir = std::env::current_dir()
                                                .unwrap_or_else(|_| PathBuf::from("."))
                                                .join("saved-places")
                                                .join("solid-pod");
                                            let slug = format!("note-{}", social_web.read().annotations.len());
                                            match social_web.read().sync_annotation_to_pod_dir(&pod_dir, &slug, &ann) {
                                                Ok(quins) => social_status_msg.set(format!("Synced Turtle + WAC .acl ({quins} NQuins, 0 did:qi leak)")),
                                                Err(e) => social_status_msg.set(format!("Solid sync error: {e}")),
                                            }
                                        }
                                    },
                                    "+ Sync Annotation to Solid Pod (LDP + WAC)"
                                }
                                p { style: "margin: 0px; color: {pal.text_muted}; font-size: 11px;", "{social_status_msg}" }
                                for ann in social_web.read().annotations.iter().rev().take(4).cloned().collect::<Vec<_>>() {
                                    div {
                                        style: "width: 310px; padding: 6px 8px; border-radius: 8px; background-color: {pal.input_bg}; border: 1px solid {pal.border};",
                                        p { style: "margin: 0px; color: {pal.text}; font-size: 11px;", "{ann.note}" }
                                        p { style: "margin: 0px; color: {pal.text_muted}; font-size: 10px;", "{ann.target_uri} · {ann.scope:?}" }
                                    }
                                }
                                if let Some(job) = last_publish_job.read().as_ref() {
                                    p {
                                        style: "margin: 0px; color: #059669; font-size: 11px;",
                                        "Queued Publish: {job.job_id} ({job.stage:?})"
                                    }
                                }
                                {
                                    let diag = social_web.read().diagnostics();
                                    let rail_state = if diag.is_healthy() { "HEALTHY" } else { "CHECK WARNINGS" };
                                    rsx! {
                                        p {
                                            style: "margin: 0px; color: {pal.text_muted}; font-size: 10px;",
                                            "NaturalAgent Rail: {rail_state} · Source Whispers: {diag.source_whisper_count} (PC-PAYDOWN-1.0: {diag.pc_paydown_compliant_count})"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // =================================================================
            // ROW 4: SLIM STATUS FOOTER (28px)
            // =================================================================
            footer {
                style: "{footer_style}",
                span { "Webizen Browser · {total_w}×{total_h} · Etalon GPU · Chora · QualiaDB · serene-hospitality-default" }
                div {
                    style: "display: flex; flex-direction: row; align-items: center; gap: 8px;",
                    span {
                        if status_3d.stream_total > 0 {
                            "Streamed {status_3d.streamed_assets}/{status_3d.stream_total} .10d ({status_3d.rendered_triangles} tris) · {active_ext_count} .qap"
                        } else {
                            "HOLO v{status_3d.holo_version} · {status_3d.loaded_mesh_count} .10d ({status_3d.rendered_triangles} tris) · {active_ext_count} .qap"
                        }
                    }
                    div {
                        style: "display: flex; align-items: center; justify-content: center; width: 22px; height: 20px; border-radius: 4px; background-color: {pal.btn_bg}; border: 1px solid {pal.border}; color: {pal.text_muted}; font-size: 11px;",
                        onmousedown: move |_| {
                            let _ = win_for_resize.drag_resize_window(ResizeDirection::SouthEast);
                        },
                        "◢"
                    }
                }
            }
        }
    }
}

fn dispatch_tab_navigation(
    snap: &browser_core::TabSnapshot,
    chora_2d: &Chora2dViewportHandle,
    webizen_3d: &Webizen3dViewportHandle,
) {
    match snap.kind {
        TabKind::Web2D => {
            chora_2d.send(Chora2dCommand::NavigateUrl {
                url: snap.uri.clone(),
                enable_js: true,
            });
        }
        TabKind::World3D | TabKind::HybridSpatialWeb => {
            webizen_3d.send(Webizen3dCommand::LoadWorldUri(snap.uri.clone()));
        }
    }
}

fn pill_btn_style(width: usize, active: bool, active_bg: &str, pal: ChromePalette) -> String {
    if active {
        format!(
            "display: flex; align-items: center; justify-content: center; width: {width}px; height: 30px; border-radius: 8px; background-color: {active_bg}; border: 0px solid transparent; color: #ffffff; font-size: 12px;"
        )
    } else {
        format!(
            "display: flex; align-items: center; justify-content: center; width: {width}px; height: 30px; border-radius: 8px; background-color: {}; border: 1px solid {}; color: {}; font-size: 12px;",
            pal.btn_bg, pal.border, pal.text
        )
    }
}

fn short_title(raw: &str) -> String {
    let trimmed = raw
        .trim_start_matches("SPATIAL · ")
        .trim_start_matches("3D · ")
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("qualia://")
        .trim_end_matches('/');
    if trimmed.len() > 14 {
        format!("{}...", &trimmed[..11])
    } else {
        trimmed.to_string()
    }
}
