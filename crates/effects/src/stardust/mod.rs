//! Stardust: a dancer made of pixels, moved by motion capture.

mod body;
pub mod bvh;
mod dance;
mod motion;
mod placement;
mod show;
mod state;
pub use body::{Body, Particle, Trail};
pub use dance::{Clip, DanceState};
pub use motion::{Motion, MotionError};
pub use placement::Placement;
pub use show::Show;

use crate::{Effect, EffectId, Quality, SCENE_FORMAT};
pub(crate) use body::Rng;
use glimmerbeat_analysis::AudioFeatures;
use state::StardustState;
use std::f32::consts::TAU;

/// The bundled dance clips, see `assets/SOURCES.md`.
pub const MOTIONS: [&[u8]; 4] = [
    include_bytes!("../../assets/lambada.motion"),
    include_bytes!("../../assets/salsa_1.motion"),
    include_bytes!("../../assets/salsa_2.motion"),
    include_bytes!("../../assets/pirouette.motion"),
];

const FLOOR_POINTS: usize = 1500;

/// Pixels in the dancer.
pub fn particle_count(quality: Quality) -> usize {
    match quality {
        Quality::Low => 10_000,
        Quality::Medium => 20_000,
        Quality::High => 35_000,
    }
}

/// #05040a in linear light, as in the Abyss.
const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.0015, g: 0.0012, b: 0.0030, a: 1.0 };

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    size: [f32; 2],
    focus: [f32; 2],
    orbit: f32,
    hue: f32,
    /// How much light one pixel adds; fewer pixels each add more.
    light: f32,
    swell: f32,
}

pub struct Stardust {
    state: StardustState,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    instances: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    floor: Vec<Particle>,
    particles: Vec<Particle>,
}

/// A sparse disc of dim points under the dancer.
fn floor(seed: u64) -> Vec<Particle> {
    let mut rng = Rng::new(seed ^ 0xF100);
    (0..FLOOR_POINTS)
        .map(|_| {
            let (sin, cos) = (rng.next() * TAU).sin_cos();
            let out = 1.7 * rng.next().sqrt();
            // A negative shade marks the floor for the shader.
            Particle { position: [cos * out, 0.0, sin * out], shade: -(0.3 + 0.7 * rng.next()) * (1.0 - out / 2.0) }
        })
        .collect()
}

fn instance_buffer(device: &wgpu::Device, quality: Quality) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("stardust pixels"),
        size: ((particle_count(quality) + FLOOR_POINTS + Show::MAX_SPARKS) * size_of::<Particle>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Stardust {
    pub fn new(device: &wgpu::Device, seed: u64, quality: Quality) -> Result<Self, MotionError> {
        let state = StardustState::new(&MOTIONS, particle_count(quality), seed)?;
        let shader = device.create_shader_module(wgpu::include_wgsl!("stardust.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stardust uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stardust"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Particle>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: Some(wgpu::BlendState { color: additive, alpha: additive }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Ok(Self {
            state,
            pipeline,
            uniforms,
            instances: instance_buffer(device, quality),
            bindings,
            floor: floor(seed),
            particles: Vec::new(),
        })
    }

    pub fn set_quality(&mut self, device: &wgpu::Device, quality: Quality) {
        self.state.resize(particle_count(quality));
        self.instances = instance_buffer(device, quality);
    }
}

impl Effect for Stardust {
    fn id(&self) -> EffectId {
        EffectId::Stardust
    }

    fn update(&mut self, features: &AudioFeatures, dt: f32) {
        self.state.update(features, dt);
    }

    fn render(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        self.state.particles(&mut self.particles);
        let dancer = self.particles.len();
        self.state.show.apply(&mut self.particles);
        self.particles.extend_from_slice(&self.floor);
        let uniforms = Uniforms {
            size: [size[0].max(1) as f32, size[1].max(1) as f32],
            focus: self.state.focus,
            orbit: self.state.orbit,
            hue: self.state.hue,
            light: particle_count(Quality::Medium) as f32 / dancer.max(1) as f32,
            swell: self.state.show.swell(),
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.particles));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stardust"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(BACKGROUND), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..6, 0..self.particles.len() as u32);
    }
}
