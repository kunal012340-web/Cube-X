//! The launcher's video backdrop: the newest decoded frame, drawn cover-fitted behind the menus.

use std::sync::{Arc, Mutex};

/// One decoded RGBA frame and the colour it is multiplied by.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub tint: [f32; 3],
}

static BACKDROP: Mutex<Option<(u64, Frame)>> = Mutex::new(None);

/// Shows `frame` behind the menus from the next draw, or nothing with `None`.
pub fn set(frame: Option<Frame>) {
    let mut slot = BACKDROP.lock().unwrap_or_else(|e| e.into_inner());
    let serial = slot.as_ref().map_or(0, |(s, _)| s + 1);
    *slot = frame.map(|f| (serial, f));
}

const SHADER: &str = "
struct U { scale: vec4<f32>, tint: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var v: V;
    v.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    v.uv = (vec2<f32>(p.x, 1.0 - p.y) - 0.5) * u.scale.xy + 0.5;
    return v;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(picture, smp, v.uv).rgb * u.tint.rgb, 1.0);
}
";

struct Gpu {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    texture: wgpu::Texture,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    serial: u64,
}

#[derive(Default)]
pub(super) struct Layer {
    gpu: Option<Gpu>,
    active: bool,
}

impl Layer {
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        screen: (u32, u32),
    ) {
        let latest = BACKDROP.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some((serial, frame)) = latest else {
            self.gpu = None;
            self.active = false;
            return;
        };
        let size = (frame.width, frame.height);
        if size.0 == 0 || size.1 == 0 || frame.rgba.len() != (size.0 * size.1 * 4) as usize {
            self.active = false;
            return;
        }
        if !self
            .gpu
            .as_ref()
            .is_some_and(|g| g.size == size && g.format == format)
        {
            self.gpu = Some(Gpu::new(device, format, size));
        }
        let Some(gpu) = self.gpu.as_mut() else { return };
        if gpu.serial != serial {
            gpu.serial = serial;
            queue.write_texture(
                gpu.texture.as_image_copy(),
                &frame.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.0 * 4),
                    rows_per_image: Some(size.1),
                },
                wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
            );
        }
        // Cover fit: crop whichever side overflows.
        let screen_aspect = screen.0 as f32 / screen.1.max(1) as f32;
        let picture_aspect = size.0 as f32 / size.1 as f32;
        let scale = if screen_aspect > picture_aspect {
            [1.0, picture_aspect / screen_aspect]
        } else {
            [screen_aspect / picture_aspect, 1.0]
        };
        let [r, g, b] = frame.tint;
        queue.write_buffer(
            &gpu.uniform,
            0,
            bytemuck::cast_slice(&[scale[0], scale[1], 0.0, 0.0, r, g, b, 1.0f32]),
        );
        self.active = true;
    }

    /// Draws the frame; false when there is none, so the caller draws its own backdrop.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(gpu) = self.gpu.as_ref().filter(|_| self.active) else {
            return false;
        };
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.group, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32)) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Video backdrop"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Video backdrop uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Video backdrop shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Video backdrop"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Video backdrop resources"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            pipeline,
            group,
            uniform,
            texture,
            size,
            format,
            serial: u64::MAX,
        }
    }
}
