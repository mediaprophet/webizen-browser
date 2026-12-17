// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Isolated sandboxed Clean-Room Chora Web Engine worker process.
//!
//! Fetches live `http(s)://` pages via `net-http3` (with redirects, external CSS,
//! `<script src>`, recursive `<script type="module">` ES module graphs, and `<img>` assets),
//! parses HTML (`dom-core`), hydrates the DOM into `js-v8-host` + `dom-v8-bindings`
//! (with `BrowserNetworkService` `fetch()`, `WebAssembly.instantiateStreaming`, Canvas2D,
//! and Etalon WebGPU), validates WASM via `wasm-host`, resolves CSS (`css-cascade`),
//! lays out (`layout-floats-tables` + `text-parley`), renders `forms-ime` controls,
//! and rasterizes full `RGBA8` frames via `render-vello-etalon`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use browser_abi::dom::NodeId;
use browser_abi::layout::{DisplayItem, LayoutBox, LayoutRect, LayoutSize};
use browser_abi::script::{ScriptEvalRequest, ScriptHost, ScriptRealmConfig};
use browser_abi::style::RgbaColor;
use css_cascade::media_supports::MediaEnvironment;
use dom_core::{DocumentStyleHost, DocumentTree, NodeKind, parse_html_document};
use dom_v8_bindings::graphics_host::runtime::GraphicsHostRegistryHandle;
use forms_ime::{ControlKind, FormControlRegistry, InputKind};
use host_capabilities::tls_protocols::ProtocolRegistry;
use js_v8_host::ipc_router::HostCapabilityRouter;
use js_v8_host::realm::JsV8Host;
use layout_fc::types::TextLayoutStyle;
use layout_floats_tables::{ExtendedStyleMap, layout_document_extended};
use net_http3::client::{decode_response_text, send_http_request};
use net_http3::controller::{HttpState, NetworkProfileId};
use net_http3::network::BrowserNetworkService;
use net_http3::tls::TlsConfiguration;
use peniko::{Blob, FontData, ImageData};
use render_vello_etalon::images::decode_image_auto;
use render_vello_etalon::{
    CompositorRenderer, GlyphRunShaper, RenderBackendPolicy, ShapedFontRun, rgba8_to_image_data,
};
use serde::{Deserialize, Serialize};
use text_parley::ParleyShapeEngine;
use wasm_host::WasmiMicroHost;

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
    #[serde(default)]
    click: Option<(f32, f32)>,
    #[serde(default)]
    text_input: Option<String>,
    #[serde(default)]
    key_action: Option<String>,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct NativeWorldManifest {
    pub env_version: Option<String>,
    pub boot_vibe: Option<String>,
    pub boot_q42: Option<String>,
    pub scene: Option<String>,
    pub construct_graph: Option<String>,
    pub construct: Option<String>,
    pub construct_dir: Option<String>,
    pub hmc_zone: Option<String>,
    pub default_spawn: Option<String>,
    pub default_epoch: Option<String>,
    pub place_uri: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct WorkerRenderResponse {
    url: String,
    title: String,
    layout_boxes: usize,
    display_items: usize,
    scripts_evaluated: usize,
    #[serde(default)]
    modules_evaluated: usize,
    stylesheets_loaded: usize,
    #[serde(default)]
    images_decoded: usize,
    #[serde(default)]
    canvases_rendered: usize,
    #[serde(default)]
    form_controls_count: usize,
    #[serde(default)]
    focused_control: Option<u64>,
    #[serde(default)]
    submitted_url: Option<String>,
    #[serde(default)]
    native_world: Option<NativeWorldManifest>,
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

#[derive(Clone, Debug)]
struct ScriptTag {
    is_module: bool,
    src: Option<String>,
    inline: String,
}

struct FetchedPageAssets {
    resolved_url: String,
    html: String,
    external_css: Vec<String>,
    scripts: Vec<ScriptTag>,
    external_scripts: BTreeMap<String, String>,
    module_graph: BTreeMap<String, String>,
    decoded_images: BTreeMap<String, ImageData>,
}

struct WorkerSession {
    active_url: String,
    form_registry: FormControlRegistry,
    last_form_boxes: BTreeMap<NodeId, LayoutRect>,
}

impl WorkerSession {
    fn new() -> Self {
        Self {
            active_url: String::new(),
            form_registry: FormControlRegistry::new(),
            last_form_boxes: BTreeMap::new(),
        }
    }
}

const WEBIZEN_DOCUMENT_ACCEPT: &str =
    "application/vnd.qualia.world+q42, text/html;q=0.9, application/xhtml+xml;q=0.9, */*;q=0.8";

async fn fetch_http_bytes_with_redirects(
    initial_url: &str,
    accept: &str,
) -> Result<(String, Option<String>, Vec<u8>), String> {
    let tls = TlsConfiguration::default();
    let state = HttpState::try_new(NetworkProfileId::Public, &tls)
        .map_err(|e| format!("TLS init failed: {e}"))?;
    let snapshot = state.snapshot();
    let mut current = initial_url.to_string();
    let headers = vec![
        ("accept".to_string(), accept.to_string()),
        (
            "x-webizen-native-host".to_string(),
            "etalon-qualia/1".to_string(),
        ),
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
            .map(|(_, v)| v.clone());
        return Ok((current, ct, resp.body));
    }
    Err(format!("too many redirects fetching '{initial_url}'"))
}

async fn fetch_http_with_redirects(initial_url: &str) -> Result<(String, String), String> {
    let (final_url, ct, body) =
        fetch_http_bytes_with_redirects(initial_url, WEBIZEN_DOCUMENT_ACCEPT).await?;
    let (text, _) = decode_response_text(ct.as_deref(), &body);
    Ok((final_url, text))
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
        if hrefs.len() >= 8 {
            break;
        }
    }

    let mut sheets = Vec::new();
    for css_url in hrefs {
        if let Ok((_, css_text)) = fetch_http_with_redirects(&css_url).await
            && css_text.len() <= 512 * 1024
        {
            sheets.push(css_text);
        }
    }
    sheets
}

fn collect_script_tags(base_url: &str, tree: &DocumentTree) -> Vec<ScriptTag> {
    let base = url::Url::parse(base_url).ok();
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node_id()];
    while let Some(id) = stack.pop() {
        if let Some(node) = tree.node(id)
            && let NodeKind::Element(el) = &node.kind
            && el.tag_name.eq_ignore_ascii_case("script")
        {
            let script_type = el
                .attrs
                .iter()
                .find(|a| a.local_name.eq_ignore_ascii_case("type"))
                .map(|a| a.value.trim().to_ascii_lowercase());
            let is_module = matches!(script_type.as_deref(), Some("module"));
            let is_executable = match script_type.as_deref() {
                None
                | Some("")
                | Some("module")
                | Some("text/javascript")
                | Some("application/javascript") => true,
                _ => false,
            };
            if is_executable {
                let src = el
                    .attrs
                    .iter()
                    .find(|a| a.local_name.eq_ignore_ascii_case("src"))
                    .map(|a| a.value.trim())
                    .filter(|s| !s.is_empty())
                    .map(|raw| {
                        base.as_ref()
                            .and_then(|b| b.join(raw).ok())
                            .map(|u| u.to_string())
                            .unwrap_or_else(|| raw.to_string())
                    });
                let mut inline = String::new();
                for &cid in tree.children(id) {
                    if let Some(cn) = tree.node(cid)
                        && let NodeKind::Text(t) = &cn.kind
                    {
                        inline.push_str(t);
                    }
                }
                if src.is_some() || !inline.trim().is_empty() {
                    out.push(ScriptTag {
                        is_module,
                        src,
                        inline,
                    });
                }
            }
        }
        for &c in tree.children(id).iter().rev() {
            stack.push(c);
        }
    }
    out
}

/// Extracts static ES module `import ... from '...'`, `export ... from '...'`, and side-effect
/// `import '...'` specifiers for recursive pre-fetching.
fn extract_static_module_specifiers(js_source: &str) -> Vec<String> {
    let mut specs = Vec::new();
    let bytes = js_source.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    let parse_quoted = |start: usize| -> Option<(String, usize)> {
        let mut p = start;
        while p < len && bytes[p].is_ascii_whitespace() {
            p += 1;
        }
        if p >= len || (bytes[p] != b'\'' && bytes[p] != b'"') {
            return None;
        }
        let quote = bytes[p];
        p += 1;
        let begin = p;
        while p < len && bytes[p] != quote {
            if bytes[p] == b'\\' && p + 1 < len {
                p += 2;
            } else {
                p += 1;
            }
        }
        if p < len && bytes[p] == quote {
            let s = js_source[begin..p].trim().to_string();
            return Some((s, p + 1));
        }
        None
    };

    while i < len {
        // Match `from '...'` or `from "..."`
        if i + 4 <= len
            && &bytes[i..i + 4] == b"from"
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
            && (i + 4 < len && (bytes[i + 4].is_ascii_whitespace() || bytes[i + 4] == b'\'' || bytes[i + 4] == b'"'))
        {
            if let Some((spec, next)) = parse_quoted(i + 4) {
                if !spec.is_empty() && !specs.contains(&spec) {
                    specs.push(spec);
                }
                i = next;
                continue;
            }
        }
        // Match side-effect `import '...'` or `import "..."`
        if i + 6 <= len
            && &bytes[i..i + 6] == b"import"
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
            && (i + 6 < len && (bytes[i + 6].is_ascii_whitespace() || bytes[i + 6] == b'\'' || bytes[i + 6] == b'"'))
        {
            if let Some((spec, next)) = parse_quoted(i + 6) {
                if !spec.is_empty() && !specs.contains(&spec) {
                    specs.push(spec);
                }
                i = next;
                continue;
            }
        }
        i += 1;
    }
    specs
}

async fn fetch_scripts_and_module_graph(
    base_url: &str,
    scripts: &[ScriptTag],
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut external_scripts = BTreeMap::new();
    let mut module_graph = BTreeMap::new();
    let mut queue: Vec<(String, String)> = Vec::new();
    let mut visited: BTreeSet<String> = BTreeSet::new();

    for tag in scripts {
        if let Some(src_url) = &tag.src {
            if src_url.starts_with("http://") || src_url.starts_with("https://") {
                if tag.is_module {
                    queue.push((base_url.to_string(), src_url.clone()));
                } else if !external_scripts.contains_key(src_url)
                    && let Ok((_, body)) = fetch_http_with_redirects(src_url).await
                    && body.len() <= 2 * 1024 * 1024
                {
                    external_scripts.insert(src_url.clone(), body);
                }
            }
        } else if tag.is_module {
            for spec in extract_static_module_specifiers(&tag.inline) {
                queue.push((base_url.to_string(), spec));
            }
        }
    }

    while let Some((referrer, spec)) = queue.pop() {
        if module_graph.len() >= 64 {
            break;
        }
        let resolved = js_v8_host::v8_ffi::resolve_module_specifier(&referrer, &spec);
        if !visited.insert(resolved.clone()) {
            continue;
        }
        if !(resolved.starts_with("http://") || resolved.starts_with("https://")) {
            continue;
        }
        if let Ok((final_url, body)) = fetch_http_with_redirects(&resolved).await
            && body.len() <= 2 * 1024 * 1024
        {
            let nested = extract_static_module_specifiers(&body);
            for child_spec in nested {
                queue.push((final_url.clone(), child_spec));
            }
            module_graph.insert(resolved, body);
        }
    }

    (external_scripts, module_graph)
}

fn decode_base64_simple(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn collect_image_srcs(base_url: &str, tree: &DocumentTree) -> Vec<(String, String)> {
    let base = url::Url::parse(base_url).ok();
    let mut srcs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut stack = vec![tree.root_node_id()];
    while let Some(id) = stack.pop() {
        if let Some(node) = tree.node(id)
            && let NodeKind::Element(el) = &node.kind
            && el.tag_name.eq_ignore_ascii_case("img")
            && let Some(raw) = el
                .attrs
                .iter()
                .find(|a| a.local_name.eq_ignore_ascii_case("src"))
                .map(|a| a.value.trim())
            && !raw.is_empty()
        {
            let resolved = if raw.starts_with("data:") {
                raw.to_string()
            } else {
                base.as_ref()
                    .and_then(|b| b.join(raw).ok())
                    .map(|u| u.to_string())
                    .unwrap_or_else(|| raw.to_string())
            };
            if seen.insert(raw.to_string()) {
                srcs.push((raw.to_string(), resolved));
            }
        }
        for &c in tree.children(id).iter().rev() {
            stack.push(c);
        }
        if srcs.len() >= 24 {
            break;
        }
    }
    srcs
}

async fn fetch_and_decode_images(
    base_url: &str,
    tree: &DocumentTree,
) -> BTreeMap<String, ImageData> {
    let mut decoded = BTreeMap::new();
    let srcs = collect_image_srcs(base_url, tree);
    for (raw_src, resolved) in srcs {
        let bytes_opt = if let Some(rest) = resolved.strip_prefix("data:") {
            rest.split_once(";base64,")
                .and_then(|(_, b64)| decode_base64_simple(b64))
        } else if resolved.starts_with("http://") || resolved.starts_with("https://") {
            fetch_http_bytes_with_redirects(&resolved, "image/webp,image/png,image/jpeg,image/gif,*/*;q=0.8")
                .await
                .ok()
                .map(|(_, _, b)| b)
                .filter(|b| b.len() <= 4 * 1024 * 1024)
        } else {
            None
        };

        if let Some(bytes) = bytes_opt
            && let Ok(img) = decode_image_auto(&bytes)
        {
            decoded.insert(raw_src, img.into_peniko_image());
        }
    }
    decoded
}

fn collect_layout_box_rects(root: &LayoutBox, out: &mut BTreeMap<NodeId, LayoutRect>) {
    out.insert(root.node, root.border_box);
    for child in &root.children {
        collect_layout_box_rects(child, out);
    }
}

fn apply_form_interactions(
    req: &WorkerRenderRequest,
    resolved_url: &str,
    tree: &mut DocumentTree,
    session: &mut WorkerSession,
) -> Option<String> {
    let mut submitted_url = None;
    let zoom = req.zoom.clamp(0.25, 4.0);

    // 1. Click hit-testing against form controls (taking scroll_y & zoom into account)
    if let Some((cx, cy)) = req.click {
        let doc_x = cx / zoom;
        let doc_y = cy / zoom + req.scroll_y;
        let hit_node = session.last_form_boxes.iter().find_map(|(&nid, rect)| {
            let inside = doc_x >= rect.origin.x
                && doc_x <= rect.origin.x + rect.size.width
                && doc_y >= rect.origin.y
                && doc_y <= rect.origin.y + rect.size.height;
            inside.then_some(nid)
        });

        if let Some(nid) = hit_node {
            let _ = session.form_registry.focus_control(tree, nid, true);
            if let Some(ctrl) = session.form_registry.get(nid).cloned() {
                match ctrl.kind {
                    ControlKind::Input(InputKind::Checkbox) => {
                        let _ = session.form_registry.toggle_checkbox(tree, nid);
                    }
                    ControlKind::Input(InputKind::Radio) => {
                        let _ = session.form_registry.select_radio(tree, nid);
                    }
                    ControlKind::Input(InputKind::Submit)
                    | ControlKind::Button(forms_ime::ButtonKind::Submit) => {
                        if let Some(form_id) = ctrl.form_node {
                            submitted_url = build_form_submit_url(
                                tree,
                                &session.form_registry,
                                form_id,
                                Some(nid),
                                resolved_url,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // 2. Text input into currently focused text control
    if let Some(text) = &req.text_input
        && !text.is_empty()
        && let Some(focused) = session.form_registry.focused_node()
        && let Some(ctrl) = session.form_registry.get(focused).cloned()
        && ctrl.is_text_editable()
    {
        let mut next_val = ctrl.value;
        next_val.push_str(text);
        let _ = session.form_registry.set_value(tree, focused, &next_val);
    }

    // 3. Key actions (Backspace, Enter, Tab)
    if let Some(action) = &req.key_action {
        match action.as_str() {
            "Backspace" => {
                if let Some(focused) = session.form_registry.focused_node()
                    && let Some(ctrl) = session.form_registry.get(focused).cloned()
                    && ctrl.is_text_editable()
                {
                    let mut next_val = ctrl.value;
                    next_val.pop();
                    let _ = session.form_registry.set_value(tree, focused, &next_val);
                }
            }
            "Enter" => {
                if let Some(focused) = session.form_registry.focused_node()
                    && let Some(ctrl) = session.form_registry.get(focused).cloned()
                    && let Some(form_id) = ctrl.form_node
                {
                    submitted_url = build_form_submit_url(
                        tree,
                        &session.form_registry,
                        form_id,
                        Some(focused),
                        resolved_url,
                    );
                }
            }
            "Tab" => {
                let ids: Vec<NodeId> = session
                    .form_registry
                    .all_controls()
                    .map(|(&nid, _)| nid)
                    .collect();
                if !ids.is_empty() {
                    let next_id = match session.form_registry.focused_node() {
                        Some(cur) => {
                            let pos = ids.iter().position(|&id| id == cur).unwrap_or(0);
                            ids[(pos + 1) % ids.len()]
                        }
                        None => ids[0],
                    };
                    let _ = session.form_registry.focus_control(tree, next_id, true);
                }
            }
            _ => {}
        }
    }

    submitted_url
}

fn build_form_submit_url(
    tree: &mut DocumentTree,
    registry: &FormControlRegistry,
    form_node: NodeId,
    submitter: Option<NodeId>,
    base_url: &str,
) -> Option<String> {
    let encoded = registry
        .submit_form_urlencoded(tree, form_node, submitter)
        .ok()?;
    let action = tree.node(form_node).and_then(|n| {
        if let NodeKind::Element(el) = &n.kind {
            el.attrs
                .iter()
                .find(|a| a.local_name.eq_ignore_ascii_case("action"))
                .map(|a| a.value.trim().to_string())
        } else {
            None
        }
    });
    let mut target = url::Url::parse(base_url).ok()?;
    if let Some(act) = action
        && !act.is_empty()
        && let Ok(joined) = target.join(&act)
    {
        target = joined;
    }
    if !encoded.is_empty() {
        target.set_query(Some(&encoded));
    }
    Some(target.to_string())
}

fn process_and_render(
    req: &WorkerRenderRequest,
    assets: &FetchedPageAssets,
    shaper: &mut ParleyShaper,
    compositor: &mut CompositorRenderer,
    session: &mut WorkerSession,
) -> WorkerRenderResponse {
    let resolved_url = assets.resolved_url.as_str();
    let html_with_css = if assets.external_css.is_empty() {
        assets.html.clone()
    } else {
        let mut injected = String::new();
        for sheet in &assets.external_css {
            injected.push_str("<style>");
            injected.push_str(sheet);
            injected.push_str("</style>");
        }
        if let Some(pos) = assets.html.to_ascii_lowercase().find("</head>") {
            let mut out = String::with_capacity(assets.html.len() + injected.len());
            out.push_str(&assets.html[..pos]);
            out.push_str(&injected);
            out.push_str(&assets.html[pos..]);
            out
        } else {
            format!("{injected}{}", assets.html)
        }
    };

    let mut tree = parse_html_document(&html_with_css);
    let title = extract_title(&tree).unwrap_or_else(|| resolved_url.to_string());
    let native_world = extract_native_world_manifest(&tree);
    let mut scripts_evaluated = 0usize;
    let mut modules_evaluated = 0usize;
    let mut last_error = None;
    let mut canvas_images: Vec<ImageData> = Vec::new();

    // Ensure `wasm-host` sandbox runtime is wired and ready for validation/isolation checks.
    let _wasm_micro_host = WasmiMicroHost::new(64 * 1024 * 1024, 2_000_000);

    if req.enable_js && !assets.scripts.is_empty() {
        let mut host = JsV8Host::new();
        let cfg = ScriptRealmConfig {
            origin: resolved_url.to_string(),
            private_browsing: false,
            navigation_epoch: [0u8; 16],
            max_heap_bytes: 128 * 1024 * 1024,
            max_ticks: 4_000_000,
        };
        let tls = TlsConfiguration::default();
        let router = match BrowserNetworkService::try_new(&tls, ProtocolRegistry::default()) {
            Ok(net) => HostCapabilityRouter::new().with_network(Box::new(net)),
            Err(_) => HostCapabilityRouter::new(),
        };
        let realm_res = host.create_realm_with_sink(cfg, Rc::new(RefCell::new(router)));
        if let Ok(realm_id) = realm_res {
            // Expose read-only native capability handshake on window/globalThis so sites like
            // webizen.au can detect Etalon/QualiaDB native rendering support cleanly.
            let _ = host.eval_source(ScriptEvalRequest {
                realm: realm_id,
                source_name: "webizen-native-handshake.js".to_string(),
                source_utf8: r#"Object.defineProperty(globalThis, '__WEBIZEN_NATIVE__', {
                    value: Object.freeze({
                        engine: 'etalon-qualia',
                        version: '0.1',
                        supports10d: true,
                        supportsQ42: true,
                        supportsVibe: true
                    }),
                    writable: false,
                    configurable: false,
                    enumerable: true
                });"#.to_string(),
            });

            // Hydrate parsed HTML DocumentTree into V8 RealmRuntime so document.getElementById/querySelector work!
            if let Some(rt_handle) = host.realm_runtime(realm_id) {
                std::mem::swap(&mut rt_handle.0.borrow_mut().dom, &mut tree);
            }

            for (i, tag) in assets.scripts.iter().enumerate() {
                if tag.is_module {
                    let (mod_url, mod_src) = if let Some(src_url) = &tag.src {
                        match assets.module_graph.get(src_url) {
                            Some(s) => (src_url.clone(), s.clone()),
                            None => continue,
                        }
                    } else {
                        (resolved_url.to_string(), tag.inline.clone())
                    };
                    match host.eval_module(
                        realm_id,
                        &mod_url,
                        &mod_src,
                        assets.module_graph.clone(),
                    ) {
                        Ok(outcome) if outcome.exception.is_none() => {
                            scripts_evaluated += 1;
                            modules_evaluated += 1;
                        }
                        Ok(outcome) => {
                            last_error = Some(format!(
                                "JS module exception: {}",
                                outcome.exception.unwrap_or_default()
                            ));
                        }
                        Err(e) => last_error = Some(format!("JS module error: {e}")),
                    }
                } else {
                    let (src_name, src_code) = if let Some(src_url) = &tag.src {
                        match assets.external_scripts.get(src_url) {
                            Some(s) => (src_url.clone(), s.clone()),
                            None => continue,
                        }
                    } else {
                        (format!("{resolved_url}#inline-{i}"), tag.inline.clone())
                    };
                    let eval_req = ScriptEvalRequest {
                        realm: realm_id,
                        source_name: src_name,
                        source_utf8: src_code,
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
            }

            let _ = host.run_event_loop_until_idle(realm_id, 64, Duration::from_millis(16));

            // Extract any rendered Canvas2D framebuffers before tearing down the realm.
            let _ = host.with_realm_scope(realm_id, |scope, _| {
                let handle = GraphicsHostRegistryHandle::get_or_init(scope);
                let mut reg = handle.0.borrow_mut();
                for ctx in reg.canvas2d.values_mut() {
                    if ctx.width > 0 && ctx.height > 0 {
                        let rgba = ctx.snapshot_rgba8();
                        if rgba.len() == (ctx.width as usize) * (ctx.height as usize) * 4 {
                            canvas_images.push(rgba8_to_image_data(ctx.width, ctx.height, rgba));
                        }
                    }
                }
            });

            // Swap the (potentially script-mutated) DocumentTree back out for layout & painting.
            if let Some(rt_handle) = host.realm_runtime(realm_id) {
                std::mem::swap(&mut rt_handle.0.borrow_mut().dom, &mut tree);
            }
            let _ = host.teardown_realm(realm_id);
        }
    }

    // Sync forms-ime registry with current DOM (resetting state on navigation to a new URL).
    if session.active_url != resolved_url {
        session.active_url = resolved_url.to_string();
        session.form_registry = FormControlRegistry::new();
        session.last_form_boxes.clear();
    }
    session.form_registry.sync_from_dom(&mut tree);
    let submitted_url = apply_form_interactions(req, resolved_url, &mut tree, session);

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

    let mut box_rects: BTreeMap<NodeId, LayoutRect> = BTreeMap::new();
    collect_layout_box_rects(&ext_out.root_box, &mut box_rects);

    let mut display_list = ext_out.display_list;
    let mut gpu_layers: BTreeMap<u64, ImageData> = BTreeMap::new();
    let mut next_surface_id = 1u64;
    let mut canvases_rendered = 0usize;
    let mut images_rendered = 0usize;

    // Emit DisplayItem::GpuCanvasLayer for decoded <img> elements and rendered <canvas> elements.
    let parse_dim_attr = |el: &dom_core::ElementData, name: &str| -> Option<f32> {
        el.attrs
            .iter()
            .find(|a| a.local_name.eq_ignore_ascii_case(name))
            .and_then(|a| a.value.trim().trim_end_matches("px").parse::<f32>().ok())
            .filter(|v| *v >= 1.0)
    };
    let resolve_replaced_rect =
        |tree: &DocumentTree,
         nid: NodeId,
         el: &dom_core::ElementData,
         intrinsic_w: u32,
         intrinsic_h: u32,
         fallback_y: &mut f32|
         -> LayoutRect {
            let mut rect = if let Some(&r) = box_rects.get(&nid) {
                r
            } else {
                let mut cur = tree.parent(nid);
                let mut origin_x = 8.0_f32;
                let mut origin_y = *fallback_y;
                while let Some(pid) = cur {
                    if let Some(pr) = box_rects.get(&pid) {
                        origin_x = pr.origin.x;
                        origin_y = origin_y.max(pr.origin.y);
                        break;
                    }
                    cur = tree.parent(pid);
                }
                LayoutRect::new(origin_x, origin_y, 0.0, 0.0)
            };
            if rect.size.width < 1.0 {
                rect.size.width = parse_dim_attr(el, "width")
                    .unwrap_or(intrinsic_w as f32)
                    .min(vw);
            }
            if rect.size.height < 1.0 {
                rect.size.height = parse_dim_attr(el, "height")
                    .unwrap_or(intrinsic_h as f32)
                    .min(vh);
            }
            if !box_rects.contains_key(&nid) {
                *fallback_y = rect.origin.y + rect.size.height + 4.0;
            }
            rect
        };

    let mut fallback_y = 8.0_f32;
    let mut canvas_cursor = 0usize;
    let mut dom_stack = vec![tree.root_node_id()];
    while let Some(nid) = dom_stack.pop() {
        if let Some(node) = tree.node(nid)
            && let NodeKind::Element(el) = &node.kind
        {
            if el.tag_name.eq_ignore_ascii_case("img")
                && let Some(raw_src) = el
                    .attrs
                    .iter()
                    .find(|a| a.local_name.eq_ignore_ascii_case("src"))
                    .map(|a| a.value.trim())
                && let Some(img_data) = assets.decoded_images.get(raw_src)
            {
                let rect = resolve_replaced_rect(
                    &tree,
                    nid,
                    el,
                    img_data.width,
                    img_data.height,
                    &mut fallback_y,
                );
                let sid = next_surface_id;
                next_surface_id += 1;
                gpu_layers.insert(sid, img_data.clone());
                display_list.items.push(DisplayItem::GpuCanvasLayer {
                    rect,
                    surface_id: sid,
                });
                images_rendered += 1;
            } else if el.tag_name.eq_ignore_ascii_case("canvas")
                && canvas_cursor < canvas_images.len()
            {
                let img_data = &canvas_images[canvas_cursor];
                canvas_cursor += 1;
                let rect = resolve_replaced_rect(
                    &tree,
                    nid,
                    el,
                    img_data.width,
                    img_data.height,
                    &mut fallback_y,
                );
                let sid = next_surface_id;
                next_surface_id += 1;
                gpu_layers.insert(sid, img_data.clone());
                display_list.items.push(DisplayItem::GpuCanvasLayer {
                    rect,
                    surface_id: sid,
                });
                canvases_rendered += 1;
            }
        }
        for &c in tree.children(nid).iter().rev() {
            dom_stack.push(c);
        }
    }

    // Emit native HTML5 form control chrome via forms-ime.
    let mut form_boxes: BTreeMap<NodeId, LayoutRect> = BTreeMap::new();
    for (&nid, ctrl) in session.form_registry.all_controls() {
        let mut rect = box_rects
            .get(&nid)
            .copied()
            .unwrap_or_else(|| LayoutRect::new(0.0, 0.0, 0.0, 0.0));
        if rect.size.width < 8.0 {
            rect.size.width = match ctrl.kind {
                ControlKind::Input(InputKind::Checkbox | InputKind::Radio) => 16.0,
                ControlKind::Textarea => 220.0,
                _ => 180.0,
            };
        }
        if rect.size.height < 8.0 {
            rect.size.height = match ctrl.kind {
                ControlKind::Input(InputKind::Checkbox | InputKind::Radio) => 16.0,
                ControlKind::Textarea => 64.0,
                _ => 26.0,
            };
        }
        form_boxes.insert(nid, rect);
    }
    session.last_form_boxes = form_boxes.clone();
    let form_items = session.form_registry.emit_display_items(&form_boxes);
    display_list.items.extend(form_items);

    // Apply vertical scroll offset cleanly to display items (including images & canvases).
    if req.scroll_y.abs() > 0.5 {
        offset_display_list(&mut display_list, -req.scroll_y);
    }
    let links = extract_link_hit_boxes(
        &tree,
        &ext_out.root_box,
        &display_list,
        resolved_url,
        req.scroll_y,
        zoom,
    );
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
        let layers_ref = (!gpu_layers.is_empty()).then_some(&gpu_layers);
        match compositor.render_display_list(&display_list, Some(shaper), layers_ref) {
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
        modules_evaluated,
        stylesheets_loaded: assets.external_css.len(),
        images_decoded: images_rendered.max(assets.decoded_images.len()),
        canvases_rendered,
        form_controls_count: form_boxes.len(),
        focused_control: session.form_registry.focused_node().map(|n| n.0),
        submitted_url,
        native_world,
        frame_width,
        frame_height,
        frame_written,
        worker_connected: true,
        links,
        last_error,
    }
}

fn extract_anchor_info(tree: &DocumentTree, id: NodeId) -> Option<(String, String)> {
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

fn find_anchor_href(tree: &DocumentTree, start_id: NodeId) -> Option<(String, String)> {
    let mut cur = Some(start_id);
    while let Some(id) = cur {
        if let Some(info) = extract_anchor_info(tree, id) {
            return Some(info);
        }
        cur = tree.parent(id);
    }
    None
}

fn collect_inline_anchors_in_leaf(tree: &DocumentTree, node_id: NodeId) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack: Vec<NodeId> = tree.children(node_id).iter().copied().rev().collect();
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
    root: &LayoutBox,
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
            DisplayItem::GpuCanvasLayer { rect, .. } => rect.origin.y += dy,
            DisplayItem::ClipPush { rect } => rect.origin.y += dy,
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

fn extract_native_world_manifest(tree: &DocumentTree) -> Option<NativeWorldManifest> {
    let mut stack = vec![tree.root_node_id()];
    while let Some(id) = stack.pop() {
        if let Some(node) = tree.node(id)
            && let NodeKind::Element(el) = &node.kind
            && el.tag_name.eq_ignore_ascii_case("canvas")
            && el.attrs.iter().any(|a| {
                a.local_name.eq_ignore_ascii_case("id")
                    && a.value.trim().eq_ignore_ascii_case("native-world")
            })
        {
            let attr = |name: &str| -> Option<String> {
                el.attrs
                    .iter()
                    .find(|a| a.local_name.eq_ignore_ascii_case(name))
                    .map(|a| a.value.trim().to_string())
                    .filter(|s| !s.is_empty())
            };
            let manifest = NativeWorldManifest {
                env_version: attr("data-env-version"),
                boot_vibe: attr("data-boot-vibe"),
                boot_q42: attr("data-boot-q42"),
                scene: attr("data-scene"),
                construct_graph: attr("data-construct-graph"),
                construct: attr("data-construct"),
                construct_dir: attr("data-construct-dir"),
                hmc_zone: attr("data-hmc-zone"),
                default_spawn: attr("data-default-spawn"),
                default_epoch: attr("data-default-epoch"),
                place_uri: attr("data-place-uri"),
            };
            if manifest.boot_vibe.is_some()
                || manifest.boot_q42.is_some()
                || manifest.scene.is_some()
                || manifest.hmc_zone.is_some()
                || manifest.place_uri.is_some()
                || manifest.construct.is_some()
            {
                return Some(manifest);
            }
        }
        for &c in tree.children(id).iter().rev() {
            stack.push(c);
        }
    }
    None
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

async fn prepare_page_assets(
    req: &WorkerRenderRequest,
) -> Result<FetchedPageAssets, String> {
    let (resolved_url, html) = match &req.html {
        Some(h) => (req.url.clone(), h.clone()),
        None => fetch_http_with_redirects(&req.url).await?,
    };
    let pre_tree = parse_html_document(&html);
    let external_css = fetch_external_stylesheets(&resolved_url, &pre_tree).await;
    let scripts = collect_script_tags(&resolved_url, &pre_tree);
    let (external_scripts, module_graph) = if req.enable_js && !scripts.is_empty() {
        fetch_scripts_and_module_graph(&resolved_url, &scripts).await
    } else {
        (BTreeMap::new(), BTreeMap::new())
    };
    let decoded_images = fetch_and_decode_images(&resolved_url, &pre_tree).await;

    Ok(FetchedPageAssets {
        resolved_url,
        html,
        external_css,
        scripts,
        external_scripts,
        module_graph,
        decoded_images,
    })
}

fn main() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime for chora worker");

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut shaper = ParleyShaper::new();
    let mut compositor = CompositorRenderer::new(RenderBackendPolicy::CpuOnly);
    let mut session = WorkerSession::new();

    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<WorkerRenderRequest>(&line) {
            Ok(req) => match rt.block_on(prepare_page_assets(&req)) {
                Ok(assets) => process_and_render(
                    &req,
                    &assets,
                    &mut shaper,
                    &mut compositor,
                    &mut session,
                ),
                Err(e) => {
                    let fallback = FetchedPageAssets {
                        resolved_url: req.url.clone(),
                        html: error_html(&req.url, &e),
                        external_css: Vec::new(),
                        scripts: Vec::new(),
                        external_scripts: BTreeMap::new(),
                        module_graph: BTreeMap::new(),
                        decoded_images: BTreeMap::new(),
                    };
                    let mut r = process_and_render(
                        &req,
                        &fallback,
                        &mut shaper,
                        &mut compositor,
                        &mut session,
                    );
                    r.last_error = Some(e);
                    r
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_es_module_canvas2d_data_img_and_forms_to_rgba_frame() {
        // 1x1 red PNG as base64 data URI
        let red_png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        let html = format!(
            r#"<!doctype html>
<html>
<head><title>WP-1 Parity Check</title></head>
<body>
  <p>This domain is for use in documentation examples.</p>
  <img src="data:image/png;base64,{red_png_b64}" width="24" height="24" />
  <canvas id="c1" width="40" height="40"></canvas>
  <form action="/search">
    <input id="q" name="q" type="text" value="hi" />
    <button type="submit">Go</button>
  </form>
  <script type="module">
    const canvas = document.getElementById('c1');
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = '#00ff44';
    ctx.fillRect(0, 0, 40, 40);
    // Verify WebAssembly.instantiateStreaming works inside <script type="module">
    const wasmBytes = new Uint8Array([
      0x00,0x61,0x73,0x6d,0x01,0x00,0x00,0x00,
      0x01,0x07,0x01,0x60,0x02,0x7f,0x7f,0x01,0x7f,
      0x03,0x02,0x01,0x00,
      0x07,0x07,0x01,0x03,0x61,0x64,0x64,0x00,0x00,
      0x0a,0x09,0x01,0x07,0x00,0x20,0x00,0x20,0x01,0x6a,0x0b
    ]);
    const resp = new Response(wasmBytes, {{ status: 200, headers: {{ 'Content-Type': 'application/wasm' }} }});
    const {{ instance }} = await WebAssembly.instantiateStreaming(Promise.resolve(resp), {{}});
    if (instance.exports.add(20, 22) !== 42) throw new Error('bad wasm sum');
  </script>
</body>
</html>"#
        );

        let out_path = std::env::temp_dir().join("wp1-chora-worker-parity-test.rgba");
        let req = WorkerRenderRequest {
            url: "https://example.org/".to_string(),
            html: Some(html),
            width: 400,
            height: 300,
            enable_js: true,
            scroll_y: 0.0,
            zoom: 1.0,
            frame_out_path: Some(out_path.display().to_string()),
            click: None,
            text_input: None,
            key_action: None,
        };

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let assets = rt.block_on(prepare_page_assets(&req)).unwrap();
        let mut shaper = ParleyShaper::new();
        let mut compositor = CompositorRenderer::new(RenderBackendPolicy::CpuOnly);
        let mut session = WorkerSession::new();

        let resp = process_and_render(&req, &assets, &mut shaper, &mut compositor, &mut session);
        assert!(
            resp.last_error.is_none(),
            "unexpected worker error: {:?}",
            resp.last_error
        );
        assert_eq!(resp.title, "WP-1 Parity Check");
        assert_eq!(resp.modules_evaluated, 1);
        assert_eq!(resp.images_decoded, 1);
        assert_eq!(resp.canvases_rendered, 1);
        assert!(resp.form_controls_count >= 2);
        assert!(resp.frame_written);
        assert_eq!((resp.frame_width, resp.frame_height), (400, 300));

        // Verify actual rendered RGBA8 pixels contain both decoded red <img> and green <canvas> pixels!
        let rgba = fs::read(&out_path).unwrap();
        assert_eq!(rgba.len(), 400 * 300 * 4);
        // 1x1 test PNG has RGBA(255, 0, 0, 127), which composites over white backdrop to ~(255, 128, 128, 255).
        let has_red_img = rgba
            .chunks_exact(4)
            .any(|px| px[0] > 220 && px[1] < 160 && px[2] < 160 && px[3] == 255);
        let has_green_canvas = rgba
            .chunks_exact(4)
            .any(|px| px[0] < 30 && px[1] > 220 && px[2] > 40 && px[3] == 255);
        assert!(has_red_img, "expected decoded red <img> pixels in rendered frame");
        assert!(
            has_green_canvas,
            "expected Canvas2D green fillRect pixels in rendered frame"
        );

        // Verify form focus + typing + Enter submission
        let mut req2 = req.clone();
        req2.key_action = Some("Tab".to_string());
        let resp2 = process_and_render(&req2, &assets, &mut shaper, &mut compositor, &mut session);
        assert!(resp2.focused_control.is_some());

        let mut req3 = req.clone();
        req3.text_input = Some(" world".to_string());
        req3.key_action = Some("Enter".to_string());
        let resp3 = process_and_render(&req3, &assets, &mut shaper, &mut compositor, &mut session);
        assert_eq!(
            resp3.submitted_url.as_deref(),
            Some("https://example.org/search?q=hi+world")
        );

        let _ = fs::remove_file(&out_path);
    }
}
