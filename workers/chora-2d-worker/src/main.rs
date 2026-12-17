// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Isolated sandboxed Clean-Room Chora 2D traditional-web worker process.
//!
//! Fetches real `http(s)://` pages via `net-http3` (with redirects & stylesheets),
//! parses HTML (`dom-core`), runs `js-v8-host`, resolves CSS (`css-cascade`), lays out
//! (`layout-floats-tables` + `text-parley`), and rasterizes full `RGBA8` frames via
//! `render-vello-etalon`, writing the raw RGBA frame to the requested `frame_out_path`
//! so `viewport-chora-2d` can upload it directly to Aether's shared Etalon GPU texture.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use browser_abi::layout::{DisplayItem, LayoutRect, LayoutSize};
use browser_abi::script::{ScriptEvalRequest, ScriptHost, ScriptRealmConfig};
use browser_abi::style::RgbaColor;
use css_cascade::media_supports::MediaEnvironment;
use dom_core::{DocumentStyleHost, DocumentTree, NodeKind, parse_html_document};
use js_v8_host::realm::JsV8Host;
use layout_fc::types::TextLayoutStyle;
use layout_floats_tables::{ExtendedStyleMap, layout_document_extended};
use net_http3::client::{DEFAULT_WPT_DOCUMENT_ACCEPT, decode_response_text, send_http_request};
use net_http3::controller::{HttpState, NetworkProfileId};
use net_http3::tls::TlsConfiguration;
use peniko::{Blob, FontData};
use render_vello_etalon::{
    CompositorRenderer, GlyphRunShaper, RenderBackendPolicy, ShapedFontRun,
};
use serde::{Deserialize, Serialize};
use text_parley::ParleyShapeEngine;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct WorkerRenderRequest {
    url: String,
    html: Option<String>,
    width: u32,
    height: u32,
    enable_js: bool,
    scroll_y: f32,
    zoom: f32,
    frame_out_path: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LinkHitBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    href: String,
    label: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct WorkerRenderResponse {
    url: String,
    title: String,
    layout_boxes: usize,
    display_items: usize,
    scripts_evaluated: usize,
    stylesheets_loaded: usize,
    frame_width: u32,
    frame_height: u32,
    frame_written: bool,
    worker_connected: bool,
    links: Vec<LinkHitBox>,
    last_error: Option<String>,
}

struct ParleyShaper {
    engine: ParleyShapeEngine,
}

impl ParleyShaper {
    fn new() -> Self {
        Self {
            engine: ParleyShapeEngine::new(),
        }
    }
}

impl GlyphRunShaper for ParleyShaper {
    fn shape_run(&mut self, text: &str, font_size_px: f32) -> Vec<ShapedFontRun> {
        let style = TextLayoutStyle {
            font_size_px,
            line_height_px: (font_size_px * 1.25).max(font_size_px),
            ..Default::default()
        };
        let shaped = self.engine.shape_text(text, &style, None);
        let mut out = Vec::new();
        for line in shaped.lines {
            for run in line.runs {
                let blob: Blob<u8> = Blob::from(run.font_bytes.to_vec());
                let font = FontData::new(blob, run.font_index);
                let glyphs = run
                    .glyphs
                    .into_iter()
                    .map(|g| anyrender::Glyph {
                        id: g.glyph_id,
                        x: g.x,
                        y: g.y,
                    })
                    .collect();
                out.push(ShapedFontRun {
                    font,
                    font_size: run.font_size_px,
                    normalized_coords: run.normalized_coords,
                    glyphs,
                });
            }
        }
        out
    }
}

async fn fetch_http_with_redirects(initial_url: &str) -> Result<(String, String), String> {
    let tls = TlsConfiguration::default();
    let state = HttpState::try_new(NetworkProfileId::Public, &tls)
        .map_err(|e| format!("TLS init failed: {e}"))?;
    let snapshot = state.snapshot();
    let mut current = initial_url.to_string();
    let headers = vec![
        ("accept".to_string(), DEFAULT_WPT_DOCUMENT_ACCEPT.to_string()),
        (
            "user-agent".to_string(),
            "WebizenDualStackBrowser/0.2 (Clean-Room Chora; Etalon)".to_string(),
        ),
    ];

    for _hop in 0..5 {
        let resp = send_http_request(&snapshot, &current, "GET", &headers, None)
            .await
            .map_err(|e| format!("HTTP fetch failed: {e}"))?;
        if matches!(resp.status, 301 | 302 | 303 | 307 | 308)
            && let Some((_, loc)) = resp
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("location"))
        {
            let base = url::Url::parse(&current).map_err(|e| format!("bad base URL: {e}"))?;
            current = base
                .join(loc)
                .map_err(|e| format!("bad redirect '{loc}': {e}"))?
                .to_string();
            continue;
        }
        let ct = resp
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.as_str());
        let (text, _) = decode_response_text(ct, &resp.body);
        return Ok((current, text));
    }
    Err(format!("too many redirects fetching '{initial_url}'"))
}

async fn fetch_external_stylesheets(base_url: &str, tree: &DocumentTree) -> Vec<String> {
    let Ok(base) = url::Url::parse(base_url) else {
        return Vec::new();
    };
    let mut hrefs = Vec::new();
    let mut stack = vec![tree.root_node_id()];
    while let Some(id) = stack.pop() {
        if let Some(node) = tree.node(id)
            && let NodeKind::Element(el) = &node.kind
            && el.tag_name.eq_ignore_ascii_case("link")
        {
            let is_css = el.attrs.iter().any(|a| {
                a.local_name.eq_ignore_ascii_case("rel")
                    && a.value.to_ascii_lowercase().contains("stylesheet")
            });
            if is_css
                && let Some(href) = el
                    .attrs
                    .iter()
                    .find(|a| a.local_name.eq_ignore_ascii_case("href"))
                    .map(|a| a.value.trim())
                && !href.is_empty()
                && let Ok(resolved) = base.join(href)
            {
                let s = resolved.to_string();
                if (s.starts_with("http://") || s.starts_with("https://")) && !hrefs.contains(&s) {
                    hrefs.push(s);
                }
            }
        }
        for &c in tree.children(id).iter().rev() {
            stack.push(c);
        }
        if hrefs.len() >= 6 {
            break;
        }
    }

    let mut sheets = Vec::new();
    for css_url in hrefs {
        if let Ok((_, css_text)) = fetch_http_with_redirects(&css_url).await {
            if css_text.len() <= 512 * 1024 {
                sheets.push(css_text);
            }
        }
    }
    sheets
}

fn process_and_render(
    req: &WorkerRenderRequest,
    resolved_url: &str,
    html: &str,
    external_css: &[String],
    shaper: &mut ParleyShaper,
    compositor: &mut CompositorRenderer,
) -> WorkerRenderResponse {
    let html_with_css = if external_css.is_empty() {
        html.to_string()
    } else {
        let mut injected = String::new();
        for sheet in external_css {
            injected.push_str("<style>");
            injected.push_str(sheet);
            injected.push_str("</style>");
        }
        if let Some(pos) = html.to_ascii_lowercase().find("</head>") {
            let mut out = String::with_capacity(html.len() + injected.len());
            out.push_str(&html[..pos]);
            out.push_str(&injected);
            out.push_str(&html[pos..]);
            out
        } else {
            format!("{injected}{html}")
        }
    };
    let mut tree = parse_html_document(&html_with_css);
    let title = extract_title(&tree).unwrap_or_else(|| resolved_url.to_string());
    let mut scripts_evaluated = 0usize;
    let mut last_error = None;

    if req.enable_js {
        let scripts = collect_inline_scripts(&tree);
        if !scripts.is_empty() {
            let mut host = JsV8Host::new();
            let cfg = ScriptRealmConfig {
                origin: resolved_url.to_string(),
                private_browsing: false,
                navigation_epoch: [0u8; 16],
                max_heap_bytes: 64 * 1024 * 1024,
                max_ticks: 1_000_000,
            };
            if let Ok(realm_id) = host.create_realm(cfg) {
                for (i, src) in scripts.into_iter().enumerate() {
                    let eval_req = ScriptEvalRequest {
                        realm: realm_id,
                        source_name: format!("{resolved_url}#inline-{i}"),
                        source_utf8: src,
                    };
                    match host.eval_source(eval_req) {
                        Ok(outcome) if outcome.exception.is_none() => scripts_evaluated += 1,
                        Ok(outcome) => {
                            last_error = Some(format!(
                                "JS exception: {}",
                                outcome.exception.unwrap_or_default()
                            ));
                        }
                        Err(e) => last_error = Some(format!("JS error: {e}")),
                    }
                }
                let _ = host.teardown_realm(realm_id);
            }
        }
    }

    let w = req.width.clamp(64, 2560);
    let h = req.height.clamp(64, 1600);
    let zoom = req.zoom.clamp(0.25, 4.0);
    let vw = (w as f32) / zoom;
    let vh = (h as f32) / zoom;

    let media = MediaEnvironment {
        viewport_width_px: vw,
        viewport_height_px: vh,
        ..MediaEnvironment::default()
    };

    let mut styles = DocumentStyleHost::with_media(media);
    styles.resolve_styles(&mut tree, &[]);

    let ext = ExtendedStyleMap::extract(&tree, &styles);
    let mut measurer = ParleyShapeEngine::new();
    let ext_out = layout_document_extended(
        &tree,
        &styles,
        &ext,
        LayoutSize {
            width: vw,
            height: vh,
        },
        &mut measurer,
    );

    let mut display_list = ext_out.display_list;
    // Apply vertical scroll offset cleanly to display items
    if req.scroll_y.abs() > 0.5 {
        offset_display_list(&mut display_list, -req.scroll_y);
    }
    let links = extract_link_hit_boxes(&tree, &ext_out.root_box, &display_list, resolved_url, req.scroll_y, zoom);
    // Standard opaque white web canvas backdrop (pages with explicit body background paint over it)
    display_list.items.insert(
        0,
        DisplayItem::SolidRect {
            rect: LayoutRect::new(0.0, 0.0, vw, vh),
            color: RgbaColor {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
        },
    );

    let mut frame_width = 0u32;
    let mut frame_height = 0u32;
    let mut frame_written = false;

    if let Some(out_path) = &req.frame_out_path {
        match compositor.render_display_list(&display_list, Some(shaper), None) {
            Ok(frame) => {
                frame_width = frame.width;
                frame_height = frame.height;
                let p = PathBuf::from(out_path);
                let tmp = p.with_extension("rgba.tmp");
                if fs::write(&tmp, &frame.rgba).is_ok() && fs::rename(&tmp, &p).is_ok() {
                    frame_written = true;
                } else if fs::write(&p, &frame.rgba).is_ok() {
                    frame_written = true;
                }
            }
            Err(e) => {
                last_error = Some(format!("render error: {e}"));
            }
        }
    }

    WorkerRenderResponse {
        url: resolved_url.to_string(),
        title,
        layout_boxes: ext_out.root_box.children.len() + 1,
        display_items: display_list.items.len(),
        scripts_evaluated,
        stylesheets_loaded: external_css.len(),
        frame_width,
        frame_height,
        frame_written,
        worker_connected: true,
        links,
        last_error,
    }
}

fn extract_anchor_info(tree: &DocumentTree, id: browser_abi::dom::NodeId) -> Option<(String, String)> {
    let node = tree.node(id)?;
    if let NodeKind::Element(el) = &node.kind
        && el.tag_name.eq_ignore_ascii_case("a")
        && let Some(href) = el
            .attrs
            .iter()
            .find(|a| a.local_name.eq_ignore_ascii_case("href"))
            .map(|a| a.value.trim())
        && !href.is_empty()
        && !href.starts_with('#')
        && !href.to_ascii_lowercase().starts_with("javascript:")
    {
        let mut label = String::new();
        for &cid in tree.children(id) {
            if let Some(cn) = tree.node(cid)
                && let NodeKind::Text(t) = &cn.kind
            {
                label.push_str(t.trim());
            }
        }
        return Some((href.to_string(), label));
    }
    None
}

fn find_anchor_href(tree: &DocumentTree, start_id: browser_abi::dom::NodeId) -> Option<(String, String)> {
    let mut cur = Some(start_id);
    while let Some(id) = cur {
        if let Some(info) = extract_anchor_info(tree, id) {
            return Some(info);
        }
        cur = tree.parent(id);
    }
    None
}

fn collect_inline_anchors_in_leaf(tree: &DocumentTree, node_id: browser_abi::dom::NodeId) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack: Vec<browser_abi::dom::NodeId> = tree.children(node_id).iter().copied().rev().collect();
    while let Some(cid) = stack.pop() {
        if let Some(info) = extract_anchor_info(tree, cid) {
            found.push(info);
            continue;
        }
        for &grand in tree.children(cid).iter().rev() {
            stack.push(grand);
        }
    }
    found
}

fn extract_link_hit_boxes(
    tree: &DocumentTree,
    root: &browser_abi::layout::LayoutBox,
    display_list: &browser_abi::layout::DisplayList,
    base_url: &str,
    scroll_y: f32,
    zoom: f32,
) -> Vec<LinkHitBox> {
    let base = url::Url::parse(base_url).ok();
    let resolve = |raw: String| -> String {
        base.as_ref()
            .and_then(|u| u.join(&raw).ok())
            .map(|u| u.to_string())
            .unwrap_or(raw)
    };
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(b) = stack.pop() {
        if b.border_box.size.width > 1.0 && b.border_box.size.height > 1.0 {
            if let Some((raw_href, label)) = find_anchor_href(tree, b.node) {
                out.push(LinkHitBox {
                    x: b.border_box.origin.x * zoom,
                    y: (b.border_box.origin.y - scroll_y) * zoom,
                    w: b.border_box.size.width * zoom,
                    h: b.border_box.size.height * zoom,
                    href: resolve(raw_href),
                    label,
                });
            } else if b.children.is_empty() {
                let inline_links = collect_inline_anchors_in_leaf(tree, b.node);
                let count = inline_links.len().max(1) as f32;
                let slice_w = b.border_box.size.width / count;
                for (idx, (raw_href, label)) in inline_links.into_iter().enumerate() {
                    out.push(LinkHitBox {
                        x: (b.border_box.origin.x + slice_w * (idx as f32)) * zoom,
                        y: (b.border_box.origin.y - scroll_y) * zoom,
                        w: slice_w * zoom,
                        h: b.border_box.size.height * zoom,
                        href: resolve(raw_href),
                        label,
                    });
                }
            }
        }
        for child in &b.children {
            stack.push(child);
        }
        if out.len() >= 128 {
            break;
        }
    }

    // Fallback: match DOM <a> link text directly to rendered GlyphRun positions for pixel-accurate hit boxes
    if out.is_empty() {
        let mut all_anchors = Vec::new();
        let mut dom_stack = vec![tree.root_node_id()];
        while let Some(id) = dom_stack.pop() {
            if let Some((href, label)) = extract_anchor_info(tree, id)
                && !label.is_empty()
            {
                all_anchors.push((resolve(href), label));
            }
            for &c in tree.children(id).iter().rev() {
                dom_stack.push(c);
            }
            if all_anchors.len() >= 128 {
                break;
            }
        }
        for (href, label) in all_anchors {
            let needle = label.to_ascii_lowercase();
            let first_word = needle
                .split_whitespace()
                .find(|w| w.len() >= 3)
                .unwrap_or(needle.as_str());
            for item in &display_list.items {
                if let DisplayItem::GlyphRun {
                    origin,
                    text,
                    font_size_px,
                    ..
                } = item
                {
                    let run_low = text.trim().to_ascii_lowercase();
                    if !run_low.is_empty()
                        && (run_low.contains(&needle) || run_low.contains(first_word))
                    {
                        let est_w = (label.len().max(text.len()) as f32) * font_size_px * 0.58;
                        let est_h = (font_size_px * 1.45).max(20.0);
                        out.push(LinkHitBox {
                            x: origin.x * zoom,
                            y: (origin.y - font_size_px) * zoom,
                            w: est_w.max(80.0) * zoom,
                            h: est_h * zoom,
                            href: href.clone(),
                            label: label.clone(),
                        });
                        break;
                    }
                }
            }
        }
    }

    out
}

fn offset_display_list(dl: &mut browser_abi::layout::DisplayList, dy: f32) {
    for item in &mut dl.items {
        match item {
            DisplayItem::SolidRect { rect, .. } => rect.origin.y += dy,
            DisplayItem::Border { rect, .. } => rect.origin.y += dy,
            DisplayItem::GlyphRun { origin, .. } => origin.y += dy,
            _ => {}
        }
    }
}

fn extract_title(tree: &DocumentTree) -> Option<String> {
    let mut stack = vec![tree.root_node_id()];
    while let Some(id) = stack.pop() {
        if let Some(node) = tree.node(id)
            && let NodeKind::Element(el) = &node.kind
            && el.tag_name.eq_ignore_ascii_case("title")
        {
            let mut text = String::new();
            for &cid in tree.children(id) {
                if let Some(cn) = tree.node(cid)
                    && let NodeKind::Text(t) = &cn.kind
                {
                    text.push_str(t);
                }
            }
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        for &c in tree.children(id).iter().rev() {
            stack.push(c);
        }
    }
    None
}

fn collect_inline_scripts(tree: &DocumentTree) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node_id()];
    while let Some(id) = stack.pop() {
        if let Some(node) = tree.node(id)
            && let NodeKind::Element(el) = &node.kind
            && el.tag_name.eq_ignore_ascii_case("script")
            && !el.attrs.iter().any(|a| a.local_name.eq_ignore_ascii_case("src"))
            && !el.attrs.iter().any(|a| {
                a.local_name.eq_ignore_ascii_case("type")
                    && a.value.eq_ignore_ascii_case("module")
            })
        {
            let mut inline = String::new();
            for &cid in tree.children(id) {
                if let Some(cn) = tree.node(cid)
                    && let NodeKind::Text(t) = &cn.kind
                {
                    inline.push_str(t);
                }
            }
            if !inline.trim().is_empty() {
                out.push(inline);
            }
        }
        for &c in tree.children(id).iter().rev() {
            stack.push(c);
        }
    }
    out
}

fn error_html(url: &str, err: &str) -> String {
    format!(
        r##"<!DOCTYPE html>
<html>
<head><title>Navigation Notice</title>
<style>
  body {{ margin: 36px; background-color: #0f172a; color: #e2e8f0; font-size: 16px; }}
  .box {{ background-color: #1e293b; border: 1px solid #ef4444; padding: 20px; }}
  h1 {{ color: #f87171; font-size: 22px; }}
</style></head>
<body><div class="box"><h1>Unable to load {url}</h1><p>{err}</p></div></body></html>"##
    )
}

#[tokio::main]
async fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut shaper = ParleyShaper::new();
    let mut compositor = CompositorRenderer::new(RenderBackendPolicy::CpuOnly);

    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<WorkerRenderRequest>(&line) {
            Ok(req) => match &req.html {
                Some(html) => {
                    process_and_render(&req, &req.url, html, &[], &mut shaper, &mut compositor)
                }
                None => match fetch_http_with_redirects(&req.url).await {
                    Ok((final_url, html)) => {
                        let pre_tree = parse_html_document(&html);
                        let ext_css = fetch_external_stylesheets(&final_url, &pre_tree).await;
                        process_and_render(
                            &req,
                            &final_url,
                            &html,
                            &ext_css,
                            &mut shaper,
                            &mut compositor,
                        )
                    }
                    Err(e) => {
                        let fallback = error_html(&req.url, &e);
                        let mut r = process_and_render(
                            &req,
                            &req.url,
                            &fallback,
                            &[],
                            &mut shaper,
                            &mut compositor,
                        );
                        r.last_error = Some(e);
                        r
                    }
                },
            },
            Err(e) => WorkerRenderResponse {
                worker_connected: true,
                last_error: Some(format!("bad worker request: {e}")),
                ..Default::default()
            },
        };
        if let Ok(json) = serde_json::to_string(&resp) {
            let _ = writeln!(stdout, "{json}");
            let _ = stdout.flush();
        }
    }
}
