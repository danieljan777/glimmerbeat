//! Shared finishing: bloom, soft highlight roll-off and the flash limiter.
//! The limiter is deliberately not optional.

use crate::{Quality, SCENE_FORMAT};

// Rgba32Float would be finer, but OpenGL cannot render into it everywhere.
const STATE_FORMAT: wgpu::TextureFormat = SCENE_FORMAT;
const LUMA_SIZES: [u32; 5] = [256, 64, 16, 4, 1];

struct Pipelines {
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    luma: wgpu::RenderPipeline,
    reduce: wgpu::RenderPipeline,
    limit: wgpu::RenderPipeline,
    present: wgpu::RenderPipeline,
}

enum Bind<'a> {
    Sampler,
    View(&'a wgpu::TextureView),
    Step,
}

/// Textures that depend on the window size and the quality.
struct Targets {
    scene: wgpu::TextureView,
    bloom: Vec<wgpu::TextureView>,
    mapped: wgpu::TextureView,
}

pub struct PostChain {
    device: wgpu::Device,
    pipelines: Pipelines,
    sampler: wgpu::Sampler,
    step: wgpu::Buffer,
    luma: Vec<wgpu::TextureView>,
    /// Ping-pong pair holding (output brightness, gain).
    state: [wgpu::TextureView; 2],
    current: usize,
    size: [u32; 2],
    quality: Quality,
    targets: Targets,
}

fn view(device: &wgpu::Device, size: [u32; 2], format: wgpu::TextureFormat) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn targets(device: &wgpu::Device, size: [u32; 2], quality: Quality) -> Targets {
    let levels = match quality {
        Quality::Low => 3,
        Quality::Medium => 4,
        Quality::High => 5,
    };
    Targets {
        scene: view(device, size, SCENE_FORMAT),
        bloom: (1..=levels).map(|i| view(device, [size[0] >> i, size[1] >> i], SCENE_FORMAT)).collect(),
        mapped: view(device, size, SCENE_FORMAT),
    }
}

impl PostChain {
    pub fn new(device: &wgpu::Device, output: wgpu::TextureFormat, size: [u32; 2], quality: Quality) -> Self {
        let bloom = device.create_shader_module(wgpu::include_wgsl!("bloom.wgsl"));
        let limit = device.create_shader_module(wgpu::include_wgsl!("limit.wgsl"));
        let build = |module: &wgpu::ShaderModule, entry: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            device: device.clone(),
            pipelines: Pipelines {
                down: build(&bloom, "down", SCENE_FORMAT, None),
                up: build(&bloom, "up", SCENE_FORMAT, Some(wgpu::BlendState::ALPHA_BLENDING)),
                composite: build(&bloom, "composite", SCENE_FORMAT, None),
                luma: build(&limit, "luma", SCENE_FORMAT, None),
                reduce: build(&limit, "reduce", SCENE_FORMAT, None),
                limit: build(&limit, "limit", STATE_FORMAT, None),
                present: build(&limit, "present", output, None),
            },
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            step: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("limiter step"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            luma: LUMA_SIZES.iter().map(|&s| view(device, [s, s], SCENE_FORMAT)).collect(),
            state: [view(device, [1, 1], STATE_FORMAT), view(device, [1, 1], STATE_FORMAT)],
            current: 0,
            size,
            quality,
            targets: targets(device, size, quality),
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        self.size = size;
        self.targets = targets(device, size, self.quality);
    }

    pub fn set_quality(&mut self, device: &wgpu::Device, quality: Quality) {
        self.quality = quality;
        self.targets = targets(device, self.size, quality);
    }

    /// Effects draw here.
    pub fn scene_view(&self) -> &wgpu::TextureView {
        &self.targets.scene
    }

    pub fn render(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        dt: f32,
    ) {
        queue.write_buffer(&self.step, 0, bytemuck::cast_slice(&[0.2 * dt.clamp(0.0, 0.1), 0.0, 0.0, 0.0]));
        let t = &self.targets;
        let p = &self.pipelines;
        let next = 1 - self.current;

        let mut from = &t.scene;
        for level in &t.bloom {
            self.pass(encoder, &p.down, level, &[(0, Bind::Sampler), (1, Bind::View(from))], true);
            from = level;
        }
        for pair in t.bloom.windows(2).rev() {
            self.pass(encoder, &p.up, &pair[0], &[(0, Bind::Sampler), (1, Bind::View(&pair[1]))], false);
        }
        self.pass(
            encoder,
            &p.composite,
            &t.mapped,
            &[(0, Bind::Sampler), (1, Bind::View(&t.scene)), (2, Bind::View(&t.bloom[0]))],
            true,
        );
        self.pass(encoder, &p.luma, &self.luma[0], &[(0, Bind::Sampler), (1, Bind::View(&t.mapped))], true);
        for pair in self.luma.windows(2) {
            self.pass(encoder, &p.reduce, &pair[1], &[(0, Bind::Sampler), (1, Bind::View(&pair[0]))], true);
        }
        let average = &self.luma[LUMA_SIZES.len() - 1];
        self.pass(
            encoder,
            &p.limit,
            &self.state[next],
            &[(3, Bind::View(average)), (4, Bind::View(&self.state[self.current])), (5, Bind::Step)],
            true,
        );
        self.pass(
            encoder,
            &p.present,
            output,
            &[(1, Bind::View(&t.mapped)), (4, Bind::View(&self.state[next]))],
            true,
        );
        self.current = next;
    }

    /// One fullscreen triangle. `clear` is false when blending over the target.
    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        target: &wgpu::TextureView,
        binds: &[(u32, Bind)],
        clear: bool,
    ) {
        let entries: Vec<_> = binds
            .iter()
            .map(|(binding, bind)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: match bind {
                    Bind::Sampler => wgpu::BindingResource::Sampler(&self.sampler),
                    Bind::View(view) => wgpu::BindingResource::TextureView(view),
                    Bind::Step => self.step.as_entire_binding(),
                },
            })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
