mod common;
use common::*;
use glimmerbeat_effects::{Quality, SCENE_FORMAT, post::PostChain};

const DT: f32 = 1.0 / 60.0;

fn fill(gpu: &Gpu, post: &PostChain, value: f64) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: post.scene_view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r: value, g: value, b: value, a: 1.0 }),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    gpu.queue.submit([encoder.finish()]);
}

fn draw(gpu: &Gpu, post: &mut PostChain, output: &wgpu::Texture) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    post.render(&gpu.queue, &mut encoder, &output.create_view(&Default::default()), DT);
    gpu.queue.submit([encoder.finish()]);
}

fn chain(gpu: &Gpu, size: [u32; 2]) -> (PostChain, wgpu::Texture) {
    let post = PostChain::new(&gpu.device, SCENE_FORMAT, size, Quality::Medium);
    (post, texture(gpu, [size[0].max(1), size[1].max(1)], SCENE_FORMAT))
}

fn mean(frame: &[[f32; 4]]) -> f32 {
    frame.iter().map(|p| (p[0] + p[1] + p[2]) / 3.0).sum::<f32>() / frame.len() as f32
}

#[test]
fn strobe_is_limited() {
    check_strobe(&gpu());
}

/// The fallback for machines without Vulkan.
#[test]
fn works_on_opengl() {
    let gpu = gpu_on(wgpu::Backends::GL);
    let _abyss = glimmerbeat_effects::abyss::Abyss::new(&gpu.device, 1);
    check_strobe(&gpu);
    check_steady(&gpu);
}

fn check_strobe(gpu: &Gpu) {
    let (mut post, out) = chain(gpu, [320, 180]);
    let mut previous = 0.0;
    for frame in 0..180 {
        fill(gpu, &post, if (frame / 3) % 2 == 0 { 1.0 } else { 0.0 });
        draw(gpu, &mut post, &out);
        let now = mean(&read_scene(gpu, &out));
        assert!(now - previous <= 0.21 * DT + 1e-4, "frame {frame}: {previous} -> {now}");
        previous = now;
    }
}

#[test]
fn steady_scene_unchanged() {
    check_steady(&gpu());
}

fn check_steady(gpu: &Gpu) {
    let (mut post, out) = chain(gpu, [320, 180]);
    fill(gpu, &post, 0.2);
    for _ in 0..180 {
        draw(gpu, &mut post, &out);
    }
    let got = mean(&read_scene(gpu, &out));
    assert!((got - 0.2).abs() < 0.002, "{got}");
}

#[test]
fn bloom_spreads_light() {
    let gpu = gpu();
    let (mut post, out) = chain(&gpu, [320, 180]);
    let bright: Vec<u16> = (0..16).flat_map(|_| [19712u16, 19712, 19712, 15360]).collect();
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: post.scene_view().texture(),
            mip_level: 0,
            origin: wgpu::Origin3d { x: 160, y: 90, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&bright),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32), rows_per_image: None },
        wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
    );
    for _ in 0..30 {
        draw(&gpu, &mut post, &out);
    }
    let frame = read_scene(&gpu, &out);
    assert!(frame[92 * 320 + 172][0] > 0.001, "{:?}", frame[92 * 320 + 172]);
}

#[test]
fn tiny_sizes_do_not_panic() {
    let gpu = gpu();
    let (mut post, _) = chain(&gpu, [64, 64]);
    for size in [[0, 0], [1, 1], [3, 2], [5000, 4]] {
        post.resize(&gpu.device, size);
        let out = texture(&gpu, [size[0].max(1), size[1].max(1)], SCENE_FORMAT);
        fill(&gpu, &post, 0.5);
        draw(&gpu, &mut post, &out);
        assert!(read_scene(&gpu, &out).iter().flatten().all(|v| v.is_finite()));
    }
}

#[test]
fn quality_switch_works() {
    let gpu = gpu();
    let (mut post, out) = chain(&gpu, [320, 180]);
    for quality in [Quality::Low, Quality::High, Quality::Medium] {
        post.set_quality(&gpu.device, quality);
        fill(&gpu, &post, 0.5);
        draw(&gpu, &mut post, &out);
    }
}
