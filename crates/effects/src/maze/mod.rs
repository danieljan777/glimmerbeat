//! Maze run: through endless milky corridors, seen by the runner.

mod state;
pub use state::{GRID, MazeState};

use crate::{Effect, EffectId, Quality, SCENE_FORMAT, stardust::Rng};
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

/// Distance, face and grid line of a ray. Half floats keep the distance to
/// well under a pixel, and OpenGL can draw into them.
const HITS: wgpu::TextureFormat = SCENE_FORMAT;

/// Side of the noise the walls are painted with; it tiles.
const NOISE: u32 = 256;

/// Tallest picture the rays are cast for; a taller window gets it enlarged.
fn cap(quality: Quality) -> u32 {
    match quality {
        Quality::Low => 720,
        Quality::Medium => 1080,
        Quality::High => 1440,
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    /// width, height, tangents of half the view across and up
    view: [f32; 4],
    /// x, y, heading, height of the eye
    eye: [f32; 4],
    /// hue, flow of the walls, glow of the beat, how awake
    look: [f32; 4],
    /// bass, high, flight of the sparks, unused
    sound: [f32; 4],
    /// One bit for each open cell.
    grid: [[u32; 4]; GRID * GRID / 128],
}

pub struct MazeRun {
    state: MazeState,
    device: wgpu::Device,
    /// Finds the wall of each column once, for every pixel of it to read.
    cast: wgpu::RenderPipeline,
    walls: wgpu::RenderPipeline,
    hits_layout: wgpu::BindGroupLayout,
    /// What the rays met, as wide as the picture and two rays deep.
    hits: Option<(u32, wgpu::TextureView, wgpu::BindGroup)>,
    enlarge: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    picture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    noise: wgpu::Texture,
    /// The noise not yet on the card; sent with the first frame.
    unsent: Option<Vec<u8>>,
    /// The smaller picture, when the window is above the cap.
    small: Option<([u32; 2], wgpu::TextureView, wgpu::BindGroup)>,
    quality: Quality,
    hue: f32,
    flow: f32,
    glow: f32,
    awake: f32,
    flight: f32,
    bass: f32,
    high: f32,
}

/// Tiling noise: one random byte a texel.
fn noise(seed: u64) -> Vec<u8> {
    let mut rng = Rng::new(seed ^ 0x3A2E);
    (0..NOISE * NOISE).map(|_| (rng.next() * 256.0) as u8).collect()
}

fn square(side: u32) -> wgpu::Extent3d {
    wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 }
}

/// How fast the ribbons drift, in steps of the noise a second.
pub fn wall_flow(mid: f32) -> f32 {
    (0.003 + 0.009 * mid.clamp(0.0, 1.0)) * NOISE as f32
}

impl MazeRun {
    pub fn new(device: &wgpu::Device, seed: u64, quality: Quality) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("maze.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("maze uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform)),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let noise_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("maze noise"),
            size: square(NOISE),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let tiling = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&noise_texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&tiling) },
            ],
        });
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let hits_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(
                2,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            )],
        });
        let pipeline = |fragment: &str, groups: &[Option<&wgpu::BindGroupLayout>], format: wgpu::TextureFormat| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let cast = pipeline("find", &[Some(&layout)], HITS);
        let walls = pipeline("walls", &[Some(&layout), Some(&hits_layout)], SCENE_FORMAT);
        let enlarge = pipeline("enlarge", &[None, Some(&picture_layout)], SCENE_FORMAT);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            state: MazeState::new(seed),
            device: device.clone(),
            cast,
            walls,
            hits_layout,
            hits: None,
            enlarge,
            uniforms,
            bindings,
            picture_layout,
            sampler,
            noise: noise_texture,
            unsent: Some(noise(seed)),
            small: None,
            quality,
            hue: 0.7,
            flow: 0.0,
            glow: 0.0,
            awake: 0.4,
            flight: 0.0,
            bass: 0.0,
            high: 0.0,
        }
    }

    fn hits(&self, width: u32) -> (u32, wgpu::TextureView, wgpu::BindGroup) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("maze hits"),
            size: wgpu::Extent3d { width, height: 2, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HITS,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.hits_layout,
            entries: &[wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) }],
        });
        (width, view, group)
    }

    fn picture(&self, size: [u32; 2]) -> ([u32; 2], wgpu::TextureView, wgpu::BindGroup) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("maze picture"),
            size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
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
            layout: &self.picture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        (size, view, group)
    }

    fn uniforms(&self, size: [u32; 2]) -> Uniforms {
        let aspect = size[0] as f32 / size[1] as f32;
        // 75 degrees up and down, but never more than 100 across.
        let across = (37.5f32.to_radians().tan() * aspect).min(50f32.to_radians().tan());
        let [x, y] = self.state.position();
        let bob = 0.02 * (self.state.distance().fract() as f32 * TAU).sin();
        let mut grid = [[0u32; 4]; GRID * GRID / 128];
        for i in 0..GRID * GRID {
            if self.state.open((i % GRID) as i32, (i / GRID) as i32) {
                grid[i / 128][i / 32 % 4] |= 1 << (i % 32);
            }
        }
        Uniforms {
            view: [size[0] as f32, size[1] as f32, across, across / aspect],
            eye: [x, y, self.state.heading(), 0.5 + bob],
            look: [self.hue, self.flow, self.glow, self.awake],
            sound: [self.bass, self.high, self.flight, 0.0],
            grid,
        }
    }
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, target: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("maze"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

impl Effect for MazeRun {
    fn id(&self) -> EffectId {
        EffectId::Maze
    }

    fn set_quality(&mut self, _: &wgpu::Device, quality: Quality) {
        self.quality = quality;
        self.small = None;
    }

    fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.state.update(f, dt);
        let ease = |tau: f32| 1.0 - (-dt / tau).exp();
        // The set of colours follows the timbre, slowly.
        self.hue += (0.45 + 0.5 * f.tone.clamp(0.0, 1.0) - self.hue) * ease(3.0);
        self.awake += (if f.silent { 0.4 } else { 1.0 } - self.awake) * ease(0.6);
        self.glow = (self.glow - dt / 0.25).max(f.beat.clamp(0.0, 1.0));
        (self.bass, self.high) = (f.bass.clamp(0.0, 1.0), crate::sprites::treble(f.high));
        // Both wrap on whole tiles of what they move.
        self.flow = (self.flow + dt * wall_flow(f.mid) / NOISE as f32).fract();
        self.flight = (self.flight + dt * self.state.speed() * 0.12).fract();
    }

    fn render(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        if let Some(bytes) = self.unsent.take() {
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(NOISE), rows_per_image: None };
            queue.write_texture(self.noise.as_image_copy(), &bytes, layout, square(NOISE));
        }
        let size = [size[0].max(1), size[1].max(1)];
        let cap = cap(self.quality);
        let cast = if size[1] > cap {
            [((u64::from(size[0]) * u64::from(cap) / u64::from(size[1])) as u32).max(1), cap]
        } else {
            size
        };
        if cast == size {
            self.small = None;
        } else if self.small.as_ref().is_none_or(|s| s.0 != cast) {
            self.small = Some(self.picture(cast));
        }
        if self.hits.as_ref().is_none_or(|h| h.0 != cast[0]) {
            self.hits = Some(self.hits(cast[0]));
        }
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&self.uniforms(cast)));
        let Some((_, found, hits)) = &self.hits else { return };
        {
            let mut pass = pass(encoder, found);
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_pipeline(&self.cast);
            pass.draw(0..3, 0..1);
        }
        {
            let view = self.small.as_ref().map_or(target, |s| &s.1);
            let mut pass = pass(encoder, view);
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_bind_group(1, hits, &[]);
            pass.set_pipeline(&self.walls);
            pass.draw(0..3, 0..1);
        }
        if let Some((_, _, picture)) = &self.small {
            let mut pass = pass(encoder, target);
            pass.set_bind_group(1, picture, &[]);
            pass.set_pipeline(&self.enlarge);
            pass.draw(0..3, 0..1);
        }
    }
}
