//! Headless rendering helpers shared by the tests and the snapshot example.
#![allow(dead_code)]

use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::{Effect, SCENE_FORMAT, abyss::Abyss};

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

pub fn gpu() -> Gpu {
    gpu_on(wgpu::Backends::all())
}

pub fn gpu_on(backends: wgpu::Backends) -> Gpu {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    // Tests make many devices at once, and the Vulkan loader can crash while
    // another thread names an object. `wgpu` names command buffers even with
    // labels discarded, so debugging is off altogether; validation stays on.
    descriptor.flags.remove(wgpu::InstanceFlags::DEBUG);
    descriptor.flags |= wgpu::InstanceFlags::DISCARD_HAL_LABELS;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("no GPU adapter: rendering tests cannot run");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).expect("no GPU device");
    Gpu { device, queue }
}

pub fn texture(gpu: &Gpu, size: [u32; 2], format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

pub fn read_bytes(gpu: &Gpu, texture: &wgpu::Texture, pixel_bytes: u32) -> Vec<u8> {
    let (w, h) = (texture.width(), texture.height());
    let row = (w * pixel_bytes).next_multiple_of(256);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |r| r.expect("map failed"));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("GPU poll failed");
    let data = buffer.get_mapped_range(..).expect("mapped");
    data.chunks(row as usize).flat_map(|r| r[..(w * pixel_bytes) as usize].to_vec()).collect()
}

fn half(bits: u16) -> f32 {
    let (sign, exp, frac) = (bits >> 15, (bits >> 10) & 31, (bits & 1023) as f32);
    let v = match exp {
        0 => frac * 2f32.powi(-24),
        31 => if frac == 0.0 { f32::INFINITY } else { f32::NAN },
        _ => (1.0 + frac / 1024.0) * 2f32.powi(exp as i32 - 15),
    };
    if sign == 1 { -v } else { v }
}

/// Linear RGBA values of an Rgba16Float texture.
pub fn read_scene(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<[f32; 4]> {
    read_bytes(gpu, texture, 8)
        .chunks(8)
        .map(|p| std::array::from_fn(|i| half(u16::from_le_bytes([p[2 * i], p[2 * i + 1]]))))
        .collect()
}

pub fn sound(bass: f32) -> AudioFeatures {
    AudioFeatures { bass, mid: 0.5, high: 0.6, loudness: bass, tone: 0.5, ..Default::default() }
}

/// Runs Abyss for `seconds` on constant input and returns the last frame.
pub fn abyss_frame(gpu: &Gpu, size: [u32; 2], features: AudioFeatures, seconds: f32) -> Vec<[f32; 4]> {
    let mut abyss = Abyss::new(&gpu.device, 42);
    for _ in 0..(seconds * 60.0) as usize {
        abyss.update(&features, 1.0 / 60.0);
    }
    let target = texture(gpu, size, SCENE_FORMAT);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    abyss.render(&gpu.queue, &mut encoder, &target.create_view(&Default::default()), size);
    gpu.queue.submit([encoder.finish()]);
    read_scene(gpu, &target)
}
