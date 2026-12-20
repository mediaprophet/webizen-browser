// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Host-side bridge for sandboxed traditional-web 2D tabs (`http://`, `https://`).
//!
//! Spawns the isolated clean-room Chora worker (`chora-2d-worker.exe`) automatically from
//! the sibling executable directory (or `WEBIZEN_CHORA_WORKER_BIN`), receives live rasterized
//! `RGBA8` frames from `render-vello-etalon` + `text-parley`, enforces dual-stack isolation
//! and `OUT-05` Harding `< 3 Hz` flash safety, and blits frames 1:1 onto Aether's shared
//! Etalon GPU surface via a dedicated WGSL textured-quad pipeline.

pub mod isolation_and_safety;
#[cfg(test)]
mod isolation_and_safety_tests;

pub use isolation_and_safety::{
    AdmittedLegacyTarget, HARDING_MAX_FLASH_HZ, HARDING_MAX_TRANSITIONS_PER_SEC,
    HARDING_MIN_LUMINANCE_DELTA, HARDING_WINDOW_MS, HardingFlashSafetyMonitor,
    HardingFrameDecision, HardingSafetyTelemetry, LegacyViewportIsolationBoundary,
    PrivilegedEcosystemCapability, SERENE_HOSPITALITY_DEFAULT_ID, ViewportIsolationError,
};

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use aether_native::{
    EtalonFrameContext, EtalonSurfaceDelegate, EtalonSurfaceError, RenderOutcome,
};
use aether_native_dom::IntrinsicSizes;
use anyrender::{PaintScene, Scene};
use blitz_traits::events::{BlitzWheelDelta, UiEvent};
use kurbo::{Affine, Rect};
use peniko::{Blob, Color, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use serde::{Deserialize, Serialize};

const CHORA_2D_BLIT_WGSL: &str = r#"
@group(0) @binding(0) var page_tex: texture_2d<f32>;
@group(0) @binding(1) var page_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(page_tex, page_samp, in.uv);
}
"#;

/// Commands sent from Aether chrome into a 2D Chora viewport.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Chora2dCommand {
    LoadHtml {
        url: String,
        html: String,
        enable_js: bool,
    },
    NavigateUrl {
        url: String,
        enable_js: bool,
    },
    ScrollBy {
        dx: f32,
        dy: f32,
    },
    SetZoom(f32),
}

/// Request sent over stdin JSON-lines to `chora-2d-worker`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkerRenderRequest {
    pub url: String,
    pub html: Option<String>,
    pub width: u32,
    pub height: u32,
    pub enable_js: bool,
    pub scroll_y: f32,
    pub zoom: f32,
    pub frame_out_path: Option<String>,
    #[serde(default)]
    pub click: Option<(f32, f32)>,
    #[serde(default)]
    pub text_input: Option<String>,
    #[serde(default)]
    pub key_action: Option<String>,
}

/// Interactive hyperlink bounding box returned by `chora-2d-worker`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LinkHitBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub href: String,
    pub label: String,
}

/// Declarative `<canvas id="native-world" data-...>` world metadata reported by `chora-2d-worker`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeWorldManifest {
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

/// Metadata response returned by `chora-2d-worker`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chora2dDocumentStatus {
    pub url: String,
    pub title: String,
    pub layout_boxes: usize,
    pub display_items: usize,
    pub scripts_evaluated: usize,
    #[serde(default)]
    pub modules_evaluated: usize,
    #[serde(default)]
    pub stylesheets_loaded: usize,
    #[serde(default)]
    pub images_decoded: usize,
    #[serde(default)]
    pub canvases_rendered: usize,
    #[serde(default)]
    pub form_controls_count: usize,
    #[serde(default)]
    pub focused_control: Option<u64>,
    #[serde(default)]
    pub submitted_url: Option<String>,
    #[serde(default)]
    pub native_world: Option<NativeWorldManifest>,
    pub frame_width: u32,
    pub frame_height: u32,
    pub frame_written: bool,
    pub worker_connected: bool,
    #[serde(default)]
    pub links: Vec<LinkHitBox>,
    #[serde(default)]
    pub hovered_link: Option<String>,
    pub last_error: Option<String>,
    #[serde(default)]
    pub harding_safety: HardingSafetyTelemetry,
}

#[derive(Clone, Default)]
pub struct Chora2dViewportHandle {
    inner: Arc<Mutex<Chora2dSharedState>>,
}

#[derive(Default)]
struct Chora2dSharedState {
    pending: Vec<Chora2dCommand>,
    status: Chora2dDocumentStatus,
}

impl Chora2dViewportHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn send(&self, cmd: Chora2dCommand) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.pending.push(cmd);
        }
    }

    pub fn status(&self) -> Chora2dDocumentStatus {
        self.inner
            .lock()
            .map(|g| g.status.clone())
            .unwrap_or_default()
    }
}

struct WorkerProcess {
    child: Child,
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

struct BlitGpuState {
    pipeline: etalon::RenderPipeline,
    bgl: etalon::BindGroupLayout,
    sampler: etalon::Sampler,
    page_texture: Option<etalon::Texture>,
    bind_group: Option<etalon::BindGroup>,
    tex_extent: (u32, u32),
}

/// Locates `chora-2d-worker.exe` from env or right next to the running `webizen-browser.exe`.
fn discover_worker_binary() -> Option<PathBuf> {
    if let Some(env_path) = std::env::var_os("WEBIZEN_CHORA_WORKER_BIN") {
        let p = PathBuf::from(env_path);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("chora-2d-worker.exe");
        if sibling.exists() {
            return Some(sibling);
        }
        let unix_sibling = dir.join("chora-2d-worker");
        if unix_sibling.exists() {
            return Some(unix_sibling);
        }
    }
    let dist_fallback = PathBuf::from(r"C:\github\webizen-browser\dist\windows\chora-2d-worker.exe");
    if dist_fallback.exists() {
        return Some(dist_fallback);
    }
    None
}

/// Aether [`EtalonSurfaceDelegate`] hosting a sandboxed Chora 2D traditional-web tab.
pub struct Chora2dViewportDelegate {
    handle: Chora2dViewportHandle,
    current_url: String,
    current_html: Option<String>,
    enable_js: bool,
    scroll_y: f32,
    zoom: f32,
    last_extent: (u32, u32),
    dirty: bool,
    worker_bin_path: Option<PathBuf>,
    worker: Option<WorkerProcess>,
    frame_file_path: PathBuf,
    frame_rgba: Option<(u32, u32, Vec<u8>)>,
    links: Vec<LinkHitBox>,
    hovered_link: Option<String>,
    pending_click: Option<(f32, f32)>,
    pending_text_input: Option<String>,
    pending_key_action: Option<String>,
    gpu_needs_upload: bool,
    gpu_state: Option<BlitGpuState>,
    harding_monitor: HardingFlashSafetyMonitor,
    start_instant: Instant,
    last_isolation_error: Option<String>,
}

impl Chora2dViewportDelegate {
    pub fn new(handle: Chora2dViewportHandle, initial_url: String, initial_html: String) -> Self {
        let pid = std::process::id();
        let frame_file_path =
            std::env::temp_dir().join(format!("webizen-chora-2d-frame-{pid}.rgba"));
        Self {
            handle,
            current_url: initial_url,
            current_html: Some(initial_html),
            enable_js: true,
            scroll_y: 0.0,
            zoom: 1.0,
            last_extent: (0, 0),
            dirty: true,
            worker_bin_path: discover_worker_binary(),
            worker: None,
            frame_file_path,
            frame_rgba: None,
            links: Vec::new(),
            hovered_link: None,
            pending_click: None,
            pending_text_input: None,
            pending_key_action: None,
            gpu_needs_upload: false,
            gpu_state: None,
            harding_monitor: HardingFlashSafetyMonitor::new(),
            start_instant: Instant::now(),
            last_isolation_error: None,
        }
    }

    fn record_isolation_rejection(&mut self, err: ViewportIsolationError) {
        let msg = err.to_string();
        self.last_isolation_error = Some(msg.clone());
        if let Ok(mut guard) = self.handle.inner.lock() {
            guard.status.last_error = Some(msg);
            guard.status.harding_safety = self.harding_monitor.telemetry();
        }
    }

    fn hit_test_link(&self, x: f32, y: f32) -> Option<&LinkHitBox> {
        self.links.iter().find(|l| {
            x >= l.x - 4.0 && x <= l.x + l.w + 4.0 && y >= l.y - 4.0 && y <= l.y + l.h + 4.0
        })
    }

    fn drain_commands(&mut self) {
        let cmds = if let Ok(mut guard) = self.handle.inner.lock() {
            std::mem::take(&mut guard.pending)
        } else {
            Vec::new()
        };

        for cmd in cmds {
            match cmd {
                Chora2dCommand::LoadHtml {
                    url,
                    html,
                    enable_js,
                } => match LegacyViewportIsolationBoundary::admit_target_url(&url) {
                    Ok(_) => {
                        self.current_url = url;
                        self.current_html = Some(html);
                        self.enable_js = enable_js;
                        self.scroll_y = 0.0;
                        self.last_isolation_error = None;
                        self.dirty = true;
                    }
                    Err(err) => self.record_isolation_rejection(err),
                },
                Chora2dCommand::NavigateUrl { url, enable_js } => {
                    match LegacyViewportIsolationBoundary::admit_target_url(&url) {
                        Ok(_) => {
                            self.current_url = url;
                            self.current_html = None;
                            self.enable_js = enable_js;
                            self.scroll_y = 0.0;
                            self.last_isolation_error = None;
                            self.dirty = true;
                        }
                        Err(err) => self.record_isolation_rejection(err),
                    }
                }
                Chora2dCommand::ScrollBy { dy, .. } => {
                    self.scroll_y = (self.scroll_y + dy).max(0.0);
                    self.dirty = true;
                }
                Chora2dCommand::SetZoom(z) => {
                    self.zoom = z.clamp(0.25, 4.0);
                    self.dirty = true;
                }
            }
        }
    }

    fn sync_with_worker(&mut self, width: u32, height: u32) {
        let extent = (width.clamp(64, 2560), height.clamp(64, 1600));
        if !self.dirty && self.last_extent == extent {
            return;
        }
        self.last_extent = extent;
        self.dirty = false;

        if let Err(err) = LegacyViewportIsolationBoundary::admit_target_url(&self.current_url) {
            let status = Chora2dDocumentStatus {
                url: self.current_url.clone(),
                title: "Blocked by Dual-Stack Isolation".to_string(),
                worker_connected: false,
                last_error: Some(err.to_string()),
                harding_safety: self.harding_monitor.telemetry(),
                ..Default::default()
            };
            self.last_isolation_error = status.last_error.clone();
            if let Ok(mut guard) = self.handle.inner.lock() {
                guard.status = status;
            }
            return;
        }

        let req = WorkerRenderRequest {
            url: self.current_url.clone(),
            html: self.current_html.clone(),
            width: extent.0,
            height: extent.1,
            enable_js: self.enable_js,
            scroll_y: self.scroll_y,
            zoom: self.zoom,
            frame_out_path: Some(self.frame_file_path.display().to_string()),
            click: self.pending_click.take(),
            text_input: self.pending_text_input.take(),
            key_action: self.pending_key_action.take(),
        };

        if self.worker.is_none()
            && let Some(bin) = &self.worker_bin_path
            && bin.exists()
            && let Ok(child) = Command::new(bin)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
        {
            self.worker = Some(WorkerProcess { child });
        }

        let mut status = Chora2dDocumentStatus {
            url: self.current_url.clone(),
            title: self.current_url.clone(),
            worker_connected: self.worker.is_some(),
            last_error: self.last_isolation_error.clone(),
            harding_safety: self.harding_monitor.telemetry(),
            ..Default::default()
        };

        if let Some(worker) = &mut self.worker
            && let (Some(stdin), Some(stdout)) =
                (worker.child.stdin.as_mut(), worker.child.stdout.as_mut())
            && let Ok(line) = serde_json::to_string(&req)
            && writeln!(stdin, "{line}").is_ok()
            && stdin.flush().is_ok()
        {
            let mut reader = BufReader::new(stdout);
            let mut resp_line = String::new();
            if reader.read_line(&mut resp_line).is_ok()
                && let Ok(parsed) = serde_json::from_str::<Chora2dDocumentStatus>(&resp_line)
            {
                if parsed.frame_written
                    && parsed.frame_width > 0
                    && parsed.frame_height > 0
                    && let Ok(mut bytes) = fs::read(&self.frame_file_path)
                {
                    let expected = (parsed.frame_width as usize) * (parsed.frame_height as usize) * 4;
                    if bytes.len() == expected {
                        let ts_ms = self.start_instant.elapsed().as_millis() as u64;
                        let decision = self.harding_monitor.evaluate_rgba8_frame(&bytes, ts_ms);
                        if let HardingFrameDecision::AttenuateLuminanceDelta { clamp_factor } = decision {
                            let prev = self.frame_rgba.as_ref().map(|(_, _, buf)| buf.as_slice());
                            HardingFlashSafetyMonitor::attenuate_rgba8_in_place(
                                prev,
                                &mut bytes,
                                clamp_factor,
                            );
                        }
                        self.frame_rgba = Some((parsed.frame_width, parsed.frame_height, bytes));
                        self.gpu_needs_upload = true;
                    }
                }
                if let Some(next_url) = &parsed.submitted_url {
                    match LegacyViewportIsolationBoundary::admit_target_url(next_url) {
                        Ok(_) => {
                            self.current_url = next_url.clone();
                            self.current_html = None;
                            self.scroll_y = 0.0;
                            self.last_isolation_error = None;
                            self.dirty = true;
                        }
                        Err(err) => {
                            self.last_isolation_error = Some(err.to_string());
                        }
                    }
                }
                self.links = parsed.links.clone();
                status = parsed;
                status.worker_connected = true;
                status.hovered_link = self.hovered_link.clone();
                if status.last_error.is_none() {
                    status.last_error = self.last_isolation_error.clone();
                }
                status.harding_safety = self.harding_monitor.telemetry();
            }
        }

        if let Ok(mut guard) = self.handle.inner.lock() {
            guard.status = status;
        }
    }

    fn upload_frame_if_needed(&mut self, device: &etalon::Device, queue: &etalon::Queue) {
        if !self.gpu_needs_upload {
            return;
        }
        let (Some((fw, fh, rgba)), Some(gpu)) = (&self.frame_rgba, &mut self.gpu_state) else {
            return;
        };

        if gpu.tex_extent != (*fw, *fh) || gpu.page_texture.is_none() {
            let tex = device.create_texture(&etalon::TextureDescriptor {
                label: Some("chora-2d-page-tex"),
                size: etalon::Extent3d {
                    width: *fw,
                    height: *fh,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: etalon::TextureDimension::D2,
                format: etalon::TextureFormat::Rgba8Unorm,
                usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = tex.create_view(&etalon::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("chora-2d-page-bg"),
                layout: &gpu.bgl,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: etalon::BindingResource::TextureView(&view),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: etalon::BindingResource::Sampler(&gpu.sampler),
                    },
                ],
            });
            gpu.page_texture = Some(tex);
            gpu.bind_group = Some(bg);
            gpu.tex_extent = (*fw, *fh);
        }

        if let Some(tex) = &gpu.page_texture {
            queue.write_texture(
                etalon::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                rgba,
                etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(fw * 4),
                    rows_per_image: Some(*fh),
                },
                etalon::Extent3d {
                    width: *fw,
                    height: *fh,
                    depth_or_array_layers: 1,
                },
            );
            self.gpu_needs_upload = false;
        }
    }
}

impl EtalonSurfaceDelegate for Chora2dViewportDelegate {
    fn prepare(
        &mut self,
        device: &etalon::Device,
        _queue: &etalon::Queue,
    ) -> Result<(), EtalonSurfaceError> {
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("chora-2d-blit-shader"),
            source: etalon::ShaderSource::Wgsl(CHORA_2D_BLIT_WGSL.into()),
        });

        let bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("chora-2d-blit-bgl"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: true },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("chora-2d-blit-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("chora-2d-blit-pipeline"),
            layout: Some(&layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: etalon::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState::default(),
            depth_stencil: None,
            multisample: etalon::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("chora-2d-sampler"),
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            ..Default::default()
        });

        self.gpu_state = Some(BlitGpuState {
            pipeline,
            bgl,
            sampler,
            page_texture: None,
            bind_group: None,
            tex_extent: (0, 0),
        });
        Ok(())
    }

    fn render_frame(
        &mut self,
        ctx: &EtalonFrameContext<'_>,
    ) -> Result<RenderOutcome, EtalonSurfaceError> {
        self.drain_commands();
        self.sync_with_worker(ctx.width, ctx.height);
        self.upload_frame_if_needed(ctx.device, ctx.queue);

        let mut encoder = ctx
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("chora-2d-viewport-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("chora-2d-viewport-blit"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: ctx.target_view,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color {
                            r: 0.059,
                            g: 0.090,
                            b: 0.165,
                            a: 1.0,
                        }),
                        store: etalon::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if let Some(gpu) = &self.gpu_state
                && let Some(bg) = &gpu.bind_group
            {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        ctx.queue.submit(Some(encoder.finish()));

        Ok(RenderOutcome::Static)
    }

    fn paint_fallback(&mut self, width: u32, height: u32, _scale: f64) -> Scene {
        self.drain_commands();
        self.sync_with_worker(width, height);

        let mut scene = Scene::new();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(255, 255, 255, 255),
            None,
            &Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
        );
        if let Some((fw, fh, rgba)) = &self.frame_rgba {
            let img = ImageData {
                data: Blob::from(rgba.clone()),
                format: ImageFormat::Rgba8,
                alpha_type: ImageAlphaType::Alpha,
                width: *fw,
                height: *fh,
            };
            let brush = ImageBrush::new(img);
            scene.draw_image((&brush).into(), Affine::IDENTITY);
        }
        scene
    }

    fn handle_event(&mut self, event: &UiEvent, _scale: f64) {
        match event {
            UiEvent::Wheel(wheel) => {
                let dy = match wheel.delta {
                    BlitzWheelDelta::Lines(_, y) => (y * 36.0) as f32,
                    BlitzWheelDelta::Pixels(_, y) => y as f32,
                };
                self.scroll_y = (self.scroll_y - dy).max(0.0);
                self.dirty = true;
            }
            UiEvent::PointerMove(ptr) => {
                let next_hover = self
                    .hit_test_link(ptr.element.x, ptr.element.y)
                    .map(|l| l.href.clone());
                if next_hover != self.hovered_link {
                    self.hovered_link = next_hover.clone();
                    if let Ok(mut guard) = self.handle.inner.lock() {
                        guard.status.hovered_link = next_hover;
                    }
                }
            }
            UiEvent::PointerUp(ptr) => {
                if let Some(href) = self
                    .hit_test_link(ptr.element.x, ptr.element.y)
                    .map(|link| link.href.clone())
                {
                    match LegacyViewportIsolationBoundary::admit_target_url(&href) {
                        Ok(_) => {
                            self.current_url = href;
                            self.current_html = None;
                            self.scroll_y = 0.0;
                            self.hovered_link = None;
                            self.last_isolation_error = None;
                            self.dirty = true;
                        }
                        Err(err) => {
                            self.hovered_link = None;
                            self.record_isolation_rejection(err);
                        }
                    }
                } else {
                    self.pending_click = Some((ptr.element.x, ptr.element.y));
                    self.dirty = true;
                }
            }
            UiEvent::KeyDown(key_ev) => {
                if let Some(txt) = &key_ev.text
                    && !txt.is_empty()
                    && !txt.chars().all(|c| c.is_control())
                {
                    let entry = self.pending_text_input.get_or_insert_with(String::new);
                    entry.push_str(txt);
                    self.dirty = true;
                } else {
                    let key_name = format!("{:?}", key_ev.key);
                    if key_name.contains("Backspace") {
                        self.pending_key_action = Some("Backspace".to_string());
                        self.dirty = true;
                    } else if key_name.contains("Enter") {
                        self.pending_key_action = Some("Enter".to_string());
                        self.dirty = true;
                    } else if key_name.contains("Tab") {
                        self.pending_key_action = Some("Tab".to_string());
                        self.dirty = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn intrinsic_sizes(&self) -> IntrinsicSizes {
        IntrinsicSizes::default()
    }
}

/// Starter welcome HTML rendered through the real clean-room Chora 2D engine.
pub fn default_traditional_web_start_html() -> String {
    r##"<!DOCTYPE html>
<html>
<head>
  <title>Webizen Dual-Stack Browser — Traditional Web</title>
  <style>
    body { margin: 36px; background-color: #0f172a; color: #e2e8f0; font-size: 16px; }
    .hero { background-color: #162238; border: 1px solid #38bdf8; padding: 24px; margin-bottom: 20px; }
    h1 { color: #38bdf8; font-size: 26px; margin-top: 0px; margin-bottom: 10px; }
    h2 { color: #34d399; font-size: 18px; margin-top: 0px; }
    .card { background-color: #131c2e; border: 1px solid #334155; padding: 18px; margin-bottom: 14px; }
    p { color: #cbd5e1; }
  </style>
</head>
<body>
  <div class="hero">
    <h1>Clean-Room Chora 2D Web Engine</h1>
    <p>Rendered live via net-http3, dom-core, css-cascade, layout-floats-tables, text-parley, js-v8-host, and render-vello-etalon inside an isolated sibling worker process.</p>
  </div>
  <div class="card">
    <h2>Browse Any Traditional Website</h2>
    <p>Enter any https:// URL in the omnibox above, or click a live link below to fetch, style, script, and rasterize live web pages directly onto the Etalon GPU surface:</p>
    <p><a href="https://example.org" style="color: #38bdf8;">https://example.org</a> &nbsp; | &nbsp; <a href="https://www.w3.org" style="color: #38bdf8;">https://www.w3.org</a> &nbsp; | &nbsp; <a href="https://info.cern.ch" style="color: #38bdf8;">https://info.cern.ch</a></p>
  </div>
  <div class="card">
    <h2>Zero-Leakage Dual-Stack Isolation</h2>
    <p>Traditional web pages execute strictly inside the isolated Chora worker with zero access to your local .q42 personal vault, VibeScript host capabilities, or 3D Sanctuary worlds.</p>
  </div>
</body>
</html>"##
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queues_commands_and_tracks_zoom_scroll() {
        let handle = Chora2dViewportHandle::new();
        handle.send(Chora2dCommand::SetZoom(1.25));
        handle.send(Chora2dCommand::ScrollBy { dx: 0.0, dy: 120.0 });
        let mut delegate = Chora2dViewportDelegate::new(
            handle.clone(),
            "https://example.org".to_string(),
            default_traditional_web_start_html(),
        );
        let _scene = delegate.paint_fallback(800, 600, 1.0);
        assert_eq!(handle.status().url, "https://example.org");
        assert_eq!(
            handle.status().harding_safety.hospitality_profile,
            SERENE_HOSPITALITY_DEFAULT_ID
        );
    }

    #[test]
    fn delegate_rejects_native_qualia_navigation_without_downgrading() {
        let handle = Chora2dViewportHandle::new();
        let mut delegate = Chora2dViewportDelegate::new(
            handle.clone(),
            "https://example.org".to_string(),
            default_traditional_web_start_html(),
        );
        let _ = delegate.paint_fallback(800, 600, 1.0);

        handle.send(Chora2dCommand::NavigateUrl {
            url: "qualia://places/cotter-bend".to_string(),
            enable_js: false,
        });
        let _ = delegate.paint_fallback(800, 600, 1.0);
        let status = handle.status();
        assert_eq!(status.url, "https://example.org");
        assert!(
            status
                .last_error
                .as_deref()
                .is_some_and(|e| e.contains("must not downgrade"))
        );

        // Backward-compatible Chora2dDocumentStatus deserialization without harding_safety.
        let mut val = serde_json::to_value(&status).unwrap();
        val.as_object_mut().unwrap().remove("harding_safety");
        let decoded: Chora2dDocumentStatus = serde_json::from_value(val).unwrap();
        assert_eq!(
            decoded.harding_safety.hospitality_profile,
            SERENE_HOSPITALITY_DEFAULT_ID
        );
    }
}
