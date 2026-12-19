// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Compact animated 3D Etalon GPU emblem widget for browser chrome badges.

use aether_native::{EtalonFrameContext, EtalonSurfaceDelegate, EtalonSurfaceError, RenderOutcome};
use aether_native_dom::IntrinsicSizes;
use bytemuck::{Pod, Zeroable};

const ANIMATED_ICON_3D_WGSL: &str = r#"
struct IconUniforms {
    time: f32,
    tint_r: f32,
    tint_g: f32,
    tint_b: f32,
};

@group(0) @binding(0)
var<uniform> u: IconUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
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
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * 2.2;
    let r = length(p);
    let tint = vec3<f32>(u.tint_r, u.tint_g, u.tint_b);

    let badge = smoothstep(1.02, 0.94, r);
    var col = mix(vec3<f32>(0.04, 0.08, 0.16), vec3<f32>(0.09, 0.16, 0.30), 1.0 - r * 0.6);

    let sphere_r = 0.72;
    if (r < sphere_r) {
        let z = sqrt(max(sphere_r * sphere_r - r * r, 0.0));
        let n = normalize(vec3<f32>(p.x, -p.y, z));
        let a = u.time * 1.4;
        let rn = vec3<f32>(n.x * cos(a) - n.z * sin(a), n.y, n.x * sin(a) + n.z * cos(a));
        let fresnel = pow(1.0 - max(n.z, 0.0), 2.0);
        let lat = smoothstep(0.84, 0.98, abs(sin(rn.y * 9.0)));
        let lon = smoothstep(0.84, 0.98, abs(sin(atan2(rn.z, rn.x) * 4.0)));
        let spec = pow(max(dot(n, normalize(vec3<f32>(-0.4, 0.5, 0.8))), 0.0), 14.0);
        col = tint * (0.28 + fresnel * 0.95 + (lat + lon) * 0.35) + vec3<f32>(0.85, 0.95, 1.0) * spec * 0.85;
    } else {
        let ring = smoothstep(0.10, 0.0, abs(r - 0.84));
        col += tint * ring * 0.75;
    }

    return vec4<f32>(col * badge, badge);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct IconUniforms {
    time: f32,
    tint_r: f32,
    tint_g: f32,
    tint_b: f32,
}

struct IconGpuState {
    pipeline: etalon::RenderPipeline,
    uniform_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
}

/// Reusable 60fps animated 3D Etalon GPU icon widget for browser chrome emblems & studio badges.
pub struct Animated3dIconDelegate {
    time_s: f32,
    tint: [f32; 3],
    gpu_state: Option<IconGpuState>,
}

impl Animated3dIconDelegate {
    pub fn new(tint_rgb: [f32; 3]) -> Self {
        Self {
            time_s: 0.0,
            tint: tint_rgb,
            gpu_state: None,
        }
    }
}

impl EtalonSurfaceDelegate for Animated3dIconDelegate {
    fn prepare(
        &mut self,
        device: &etalon::Device,
        _queue: &etalon::Queue,
    ) -> Result<(), EtalonSurfaceError> {
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("webizen-3d-icon-shader"),
            source: etalon::ShaderSource::Wgsl(ANIMATED_ICON_3D_WGSL.into()),
        });
        let uniform_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("webizen-3d-icon-uniforms"),
            size: std::mem::size_of::<IconUniforms>() as u64,
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("webizen-3d-icon-bgl"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("webizen-3d-icon-bg"),
            layout: &bgl,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("webizen-3d-icon-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("webizen-3d-icon-pipeline"),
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
        self.gpu_state = Some(IconGpuState {
            pipeline,
            uniform_buf,
            bind_group,
        });
        Ok(())
    }

    fn render_frame(
        &mut self,
        ctx: &EtalonFrameContext<'_>,
    ) -> Result<RenderOutcome, EtalonSurfaceError> {
        self.time_s += 0.016;
        let u = IconUniforms {
            time: self.time_s,
            tint_r: self.tint[0],
            tint_g: self.tint[1],
            tint_b: self.tint[2],
        };
        if let Some(gpu) = &self.gpu_state {
            ctx.queue
                .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&u));
        }
        let mut encoder = ctx
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("webizen-3d-icon-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("webizen-3d-icon-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: ctx.target_view,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color::TRANSPARENT),
                        store: etalon::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            if let Some(gpu) = &self.gpu_state {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, &gpu.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        ctx.queue.submit(Some(encoder.finish()));
        Ok(RenderOutcome::ContinuousRedraw)
    }

    fn intrinsic_sizes(&self) -> IntrinsicSizes {
        IntrinsicSizes::default()
    }
}
