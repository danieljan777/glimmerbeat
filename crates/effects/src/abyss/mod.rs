//! The Abyss: heptagonal rings falling forever into the screen.

mod state;
pub use state::{AbyssState, Ring};

use crate::{Effect, EffectId, SCENE_FORMAT};
use glimmerbeat_analysis::AudioFeatures;

/// Lifetime / spawn interval, with room to spare.
const MAX_RINGS: usize = 128;
const RING_VERTICES: u32 = 2 * 85;
const SPARK_VERTICES: u32 = 6 * 6;

/// #05040a in linear light.
const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.0015, g: 0.0012, b: 0.0030, a: 1.0 };

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    size: [f32; 2],
    rotation: f32,
    direction: f32,
    pinch: f32,
    _pad: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    /// age, bass, mid, high
    a: [f32; 4],
    /// hue, quiet, phase, seed
    b: [f32; 4],
}

pub struct Abyss {
    state: AbyssState,
    rings: wgpu::RenderPipeline,
    sparks: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    instances: wgpu::Buffer,
    bindings: wgpu::BindGroup,
}

impl Abyss {
    pub fn new(device: &wgpu::Device, seed: u64) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("abyss.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("abyss uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("abyss rings"),
            size: (MAX_RINGS * size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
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
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let pipeline = |vertex: &str, fragment: &str, topology| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SCENE_FORMAT,
                        blend: Some(wgpu::BlendState { color: additive, alpha: additive }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            state: AbyssState::new(seed),
            rings: pipeline("ring_vertex", "ring_fragment", wgpu::PrimitiveTopology::TriangleStrip),
            sparks: pipeline("spark_vertex", "spark_fragment", wgpu::PrimitiveTopology::TriangleList),
            uniforms,
            instances,
            bindings,
        }
    }
}

impl Effect for Abyss {
    fn id(&self) -> EffectId {
        EffectId::Abyss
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
        let uniforms = Uniforms {
            size: [size[0].max(1) as f32, size[1].max(1) as f32],
            rotation: self.state.rotation(),
            direction: self.state.direction(),
            pinch: self.state.pinch(),
            _pad: [0.0; 3],
        };
        let data: Vec<Instance> = (self.state.rings().iter().take(MAX_RINGS))
            .map(|r| Instance {
                a: [r.age, r.bass, r.mid, r.high],
                b: [r.hue, if r.quiet { 1.0 } else { 0.0 }, r.phase, r.seed],
            })
            .collect();
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&data));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("abyss"),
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
        pass.set_pipeline(&self.rings);
        pass.draw(0..RING_VERTICES, 0..data.len() as u32);
        pass.set_pipeline(&self.sparks);
        pass.draw(0..SPARK_VERTICES, 0..data.len() as u32);
    }
}
