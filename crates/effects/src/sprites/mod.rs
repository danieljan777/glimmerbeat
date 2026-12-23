//! Dots and strokes of light: what a `Scene` lists, this draws.
//! Edges are smoothed in the shader, so the picture stays clean at any resolution.

use crate::{Effect, EffectId, Quality, SCENE_FORMAT};
use glimmerbeat_analysis::AudioFeatures;

/// One dot or stroke, in window heights: `x` from the middle, `y` up from the bottom.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Sprite {
    pub pos: [f32; 2],
    /// The other end of a stroke; equal to `pos` for a dot.
    pub to: [f32; 2],
    /// Diameter of a dot, width of a stroke.
    pub size: f32,
    /// 0 has a clean smooth edge, 1 is a soft glow.
    pub soft: f32,
    /// Linear light already multiplied by cover; `a` is the cover: 0 adds light, 1 hides.
    pub color: [f32; 4],
}

impl Sprite {
    pub fn dot(pos: [f32; 2], size: f32, soft: f32, color: [f32; 4]) -> Self {
        Self { pos, to: pos, size, soft, color }
    }

    /// A stroke with flat ends: two that share an end join without a seam.
    pub fn line(from: [f32; 2], to: [f32; 2], width: f32, color: [f32; 4]) -> Self {
        Self { pos: from, to, size: width, soft: 0.0, color }
    }
}

/// The part of an effect that knows nothing about the graphics card.
pub trait Scene {
    fn update(&mut self, f: &AudioFeatures, dt: f32);
    /// `aspect` is the window's width over its height.
    fn draw(&self, aspect: f32, out: &mut Vec<Sprite>);
    fn set_quality(&mut self, quality: Quality);
}

/// #05040a in linear light, as in the Abyss.
const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.0015, g: 0.0012, b: 0.0030, a: 1.0 };

pub struct SpriteEffect<S> {
    id: EffectId,
    scene: S,
    device: wgpu::Device,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    instances: wgpu::Buffer,
    /// How many sprites `instances` holds.
    room: usize,
    list: Vec<Sprite>,
}

fn instances(device: &wgpu::Device, room: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprites"),
        size: (room * size_of::<Sprite>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl<S: Scene> SpriteEffect<S> {
    pub fn new(device: &wgpu::Device, id: EffectId, scene: S) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sprites.wgsl"));
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite uniforms"),
            size: size_of::<[f32; 4]>() as u64,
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
        // Premultiplied: a sprite with no cover adds light, one with full cover hides.
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Float32, 4 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Sprite>() as u64,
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
                    blend: Some(wgpu::BlendState { color: over, alpha: over }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let room = 4096;
        Self {
            id,
            scene,
            device: device.clone(),
            pipeline,
            uniforms,
            bindings,
            instances: instances(device, room),
            room,
            list: Vec::new(),
        }
    }

    pub fn scene(&self) -> &S {
        &self.scene
    }
}

impl<S: Scene> Effect for SpriteEffect<S> {
    fn id(&self) -> EffectId {
        self.id
    }

    fn update(&mut self, features: &AudioFeatures, dt: f32) {
        self.scene.update(features, dt);
    }

    fn set_quality(&mut self, _: &wgpu::Device, quality: Quality) {
        self.scene.set_quality(quality);
    }

    fn render(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
    ) {
        let [width, height] = [size[0].max(1) as f32, size[1].max(1) as f32];
        self.list.clear();
        self.scene.draw(width / height, &mut self.list);
        if self.list.len() > self.room {
            self.room = self.list.len().next_power_of_two();
            self.instances = instances(&self.device, self.room);
        }
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&[width, height, 0.0, 0.0]));
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.list));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sprites"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(BACKGROUND), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if !self.list.is_empty() {
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.set_pipeline(&self.pipeline);
            pass.draw(0..6, 0..self.list.len() as u32);
        }
    }
}

/// The analyzer measures treble against the loudest band, which is nearly
/// always the bass or the middle: on real music it rarely passes 0.25.
pub(crate) fn treble(high: f32) -> f32 {
    ((high - 0.06) / 0.2).clamp(0.0, 1.0)
}

/// A colour as linear light. Hue in degrees; `light` scales the whole.
pub(crate) fn hsv(hue: f32, saturation: f32, light: f32) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|shift: f32| {
        let k = (shift + hue.rem_euclid(360.0) / 60.0) % 6.0;
        // Squared: a fair stand-in for the trip from screen values to linear light.
        let channel = 1.0 - saturation * k.min(4.0 - k).clamp(0.0, 1.0);
        channel * channel * light
    })
}
