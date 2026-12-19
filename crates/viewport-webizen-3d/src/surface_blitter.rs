// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Lightweight fullscreen-triangle RGBA8 blitter presenting `PortalGpu`'s rendered
//! canonical frame onto Aether's `EtalonFrameContext::target_view`.

const BLIT_RGBA8_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_blit(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

@fragment
fn fs_blit(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_sampler, in.uv);
}
"#;

/// Blits `PortalGpu`'s rendered `Rgba8Unorm` frame onto Aether's `ctx.target_view`.
pub struct SurfaceBlitter {
    pipeline: etalon::RenderPipeline,
    bgl: etalon::BindGroupLayout,
    sampler: etalon::Sampler,
    tex: Option<etalon::Texture>,
    bind_group: Option<etalon::BindGroup>,
    extent: (u32, u32),
}

impl SurfaceBlitter {
    pub fn new(device: &etalon::Device) -> Self {
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("webizen-3d-portal-blit-shader"),
            source: etalon::ShaderSource::Wgsl(BLIT_RGBA8_WGSL.into()),
        });
        let bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("webizen-3d-portal-blit-bgl"),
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
        let sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("webizen-3d-portal-blit-sampler"),
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("webizen-3d-portal-blit-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("webizen-3d-portal-blit-pipeline"),
            layout: Some(&layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_blit"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_blit"),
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
        Self {
            pipeline,
            bgl,
            sampler,
            tex: None,
            bind_group: None,
            extent: (0, 0),
        }
    }

    pub fn present_rgba8(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        target_view: &etalon::TextureView,
        width: u32,
        height: u32,
        rgba8: &[u8],
    ) {
        let w = width.max(1);
        let h = height.max(1);
        if self.extent != (w, h) || self.tex.is_none() {
            let tex = device.create_texture(&etalon::TextureDescriptor {
                label: Some("webizen-3d-portal-blit-tex"),
                size: etalon::Extent3d {
                    width: w,
                    height: h,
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
                label: Some("webizen-3d-portal-blit-bg"),
                layout: &self.bgl,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: etalon::BindingResource::TextureView(&view),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: etalon::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.tex = Some(tex);
            self.bind_group = Some(bg);
            self.extent = (w, h);
        }

        if let (Some(tex), Some(bg)) = (&self.tex, &self.bind_group) {
            queue.write_texture(
                etalon::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: etalon::Origin3d::ZERO,
                    aspect: etalon::TextureAspect::All,
                },
                rgba8,
                etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                etalon::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            let mut encoder = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("webizen-3d-portal-blit-encoder"),
            });
            {
                let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                    label: Some("webizen-3d-portal-blit-pass"),
                    color_attachments: &[Some(etalon::RenderPassColorAttachment {
                        view: target_view,
                        resolve_target: None,
                        ops: etalon::Operations {
                            load: etalon::LoadOp::Clear(etalon::Color::BLACK),
                            store: etalon::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
            queue.submit(Some(encoder.finish()));
        }
    }
}
