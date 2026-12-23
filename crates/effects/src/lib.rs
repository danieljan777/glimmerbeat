//! Visual effects. They draw linear HDR light into a `SCENE_FORMAT` texture.

pub mod abyss;
pub mod post;
pub mod fireflies;
pub mod fireworks;
pub mod kaleidoscope;
pub mod maze;
pub mod ripples;
pub mod sky;
pub mod sprites;
pub mod tunnel;
pub mod stardust;

use glimmerbeat_analysis::AudioFeatures;

pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectId {
    Abyss,
    Fireflies,
    Fireworks,
    NightSky,
    Stardust,
    Ripples,
    Tunnel,
    Kaleidoscope,
    Maze,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

pub trait Effect {
    fn id(&self) -> EffectId;
    fn update(&mut self, features: &AudioFeatures, dt: f32);
    /// Effects with nothing to thin out ignore it.
    fn set_quality(&mut self, _device: &wgpu::Device, _quality: Quality) {}
    fn render(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
    );
}
