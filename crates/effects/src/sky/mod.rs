//! Night sky: stars, the Milky Way and the aurora over dark hills.

mod state;
pub use state::{Meteor, SkyState, View, WAVES};

use crate::stardust::Rng;
use crate::{Effect, EffectId, Quality, SCENE_FORMAT};
use wgpu::util::DeviceExt;
use glimmerbeat_analysis::AudioFeatures;

/// Everything the shader needs; only `vec4`s, so both sides lay it out alike.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    /// width, height, phase, rotation
    frame: [f32; 4],
    /// hue, shift, calm, seed (0..1)
    colour: [f32; 4],
    /// bass, high
    sound: [f32; 4],
    /// Stars, MilkyWay, Aurora, noise octaves
    views: [f32; 4],
    /// Meteor start and way
    meteor: [f32; 4],
    /// Meteor age (-1 without one), block size
    extra: [f32; 4],
    /// Age and strength of each beat wave
    waves: [[f32; 4]; WAVES],
}

fn octaves(quality: Quality) -> f32 {
    match quality {
        Quality::Low => 2.0,
        Quality::Medium => 3.0,
        Quality::High => 4.0,
    }
}

/// Far enough to fill a window six times wider than tall.
const REACH: f32 = 3.5;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Star {
    at: [f32; 2],
    /// size, colour, twinkles per loop, layer
    look: [f32; 4],
}

/// layer, cell, half width, half height, chance of a star at this height
type Layer = (f32, f32, f32, f32, fn(f32) -> f32);

/// Stars scattered evenly: at most one in each cell of a grid.
fn scatter(seed: u64) -> Vec<Star> {
    let mut rng = Rng::new(seed ^ 0x57A2);
    let mut stars = Vec::new();
    let layers: [Layer; 3] = [
        (0.0, 0.022, REACH, REACH, |_| 0.4),
        (1.0, 0.06, REACH, REACH, |_| 0.45),
        // Thick along the middle of the Milky Way.
        (2.0, 0.0085, 2.0, 0.3, |across| 0.9 * (-across * across / 0.03).exp()),
    ];
    for (layer, cell, width, height, chance) in layers {
        for row in 0..(2.0 * height / cell) as u32 {
            for column in 0..(2.0 * width / cell) as u32 {
                let y = -height + (row as f32 + 0.25 + 0.5 * rng.next()) * cell;
                let x = -width + (column as f32 + 0.25 + 0.5 * rng.next()) * cell;
                let keep = rng.next() < chance(y);
                let look = [rng.next(), rng.next(), (200.0 + 400.0 * rng.next()).floor(), layer];
                // The turning layers are a disc: the corners never reach the window.
                if keep && (layer == 2.0 || x * x + y * y <= REACH * REACH) {
                    stars.push(Star { at: [x, y], look });
                }
            }
        }
    }
    stars
}

/// The soft clouds are worked out about this finely and then smoothly
/// enlarged; stars and hills are drawn at the window's own resolution.
const CLOUD_HEIGHT: u32 = 360;

/// Screen pixels to one cloud texel, along each side.
fn block(height: u32) -> u32 {
    height.div_ceil(CLOUD_HEIGHT).max(2)
}

pub struct NightSky {
    state: SkyState,
    device: wgpu::Device,
    clouds: wgpu::RenderPipeline,
    backdrop: wgpu::RenderPipeline,
    stars: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    cloud_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The cloud texture, made for the window size it was last drawn at.
    canvas: Option<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>,
    field: wgpu::Buffer,
    count: u32,
    seed: f32,
    octaves: f32,
    bass: f32,
    high: f32,
}

impl NightSky {
    pub fn new(device: &wgpu::Device, seed: u64, quality: Quality) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sky.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let cloud_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }, wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let plain = pipeline_layout(&[Some(&layout)]);
        let with_clouds = pipeline_layout(&[Some(&layout), Some(&cloud_layout)]);
        let pipeline = |layout: &wgpu::PipelineLayout,
                        vertex: &str,
                        fragment: &str,
                        buffers: &[Option<wgpu::VertexBufferLayout>],
                        blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SCENE_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4];
        let per_star = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Star>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        })];
        let clouds = pipeline(&plain, "vertex", "cloud", &[], None);
        let backdrop = pipeline(&with_clouds, "vertex", "backdrop", &[], None);
        let additive = Some(wgpu::BlendState { color: additive, alpha: additive });
        let stars = pipeline(&plain, "star", "star_light", &per_star, additive);
        let list = scatter(seed);
        let field = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sky stars"),
            contents: bytemuck::cast_slice(&list),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Self {
            state: SkyState::new(seed),
            device: device.clone(),
            clouds,
            backdrop,
            stars,
            uniforms,
            bindings,
            cloud_layout,
            sampler,
            canvas: None,
            field,
            count: list.len() as u32,
            seed: (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 44) as f32 / (1u32 << 20) as f32,
            octaves: octaves(quality),
            bass: 0.0,
            high: 0.0,
        }
    }

    fn canvas(&self, size: [u32; 2]) -> ([u32; 2], wgpu::TextureView, wgpu::BindGroup) {
        let side = block(size[1]);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sky clouds"),
            size: wgpu::Extent3d {
                width: size[0].div_ceil(side),
                height: size[1].div_ceil(side),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.cloud_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        (size, view, group)
    }
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, target: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("night sky"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

impl Effect for NightSky {
    fn id(&self) -> EffectId {
        EffectId::NightSky
    }

    fn set_quality(&mut self, _: &wgpu::Device, quality: Quality) {
        self.octaves = octaves(quality);
    }

    fn update(&mut self, features: &AudioFeatures, dt: f32) {
        self.state.update(features, dt);
        (self.bass, self.high) = (features.bass, features.high);
    }

    fn render(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        let size = [size[0].max(1), size[1].max(1)];
        if self.canvas.as_ref().is_none_or(|c| c.0 != size) {
            self.canvas = Some(self.canvas(size));
        }
        let s = &self.state;
        let [stars, band, aurora] = s.weights();
        let meteor = s.meteor();
        let uniforms = Uniforms {
            frame: [size[0] as f32, size[1] as f32, s.phase(), s.rotation()],
            colour: [s.hue(), s.shift(), s.calm(), self.seed],
            sound: [self.bass, self.high, 0.0, 0.0],
            views: [stars, band, aurora, self.octaves],
            meteor: meteor.map_or([0.0; 4], |m| [m.from[0], m.from[1], m.along[0], m.along[1]]),
            extra: [meteor.map_or(-1.0, |m| m.age), block(size[1]) as f32, 0.0, 0.0],
            waves: s.waves().map(|(age, strength)| [age, strength, 0.0, 0.0]),
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));

        let Some((_, canvas, clouds)) = &self.canvas else { return };
        {
            let mut pass = pass(encoder, canvas);
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_pipeline(&self.clouds);
            pass.draw(0..3, 0..1);
        }
        let mut pass = pass(encoder, target);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_bind_group(1, clouds, &[]);
        pass.set_pipeline(&self.backdrop);
        pass.draw(0..3, 0..1);
        pass.set_vertex_buffer(0, self.field.slice(..));
        pass.set_pipeline(&self.stars);
        pass.draw(0..6, 0..self.count);
    }
}
