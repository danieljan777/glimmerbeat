//! Writes one Abyss frame, fully finished, to target/abyss.png.
//! With `--frames` it instead streams eight seconds of raw 960x540 RGBA at
//! 20 fps to stdout, for the animation in the README:
//!
//! cargo run --release -p glimmerbeat-effects --example snapshot -- --frames |
//!   ffmpeg -f rawvideo -pix_fmt rgba -s 960x540 -r 20 -i - -loop 0 -quality 70 docs/media/abyss.webp

#[path = "../tests/common/mod.rs"]
mod common;

use common::*;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::{Effect, Quality, abyss::Abyss, post::PostChain};
use std::io::Write;

fn main() {
    let gpu = gpu();
    let animate = std::env::args().any(|a| a == "--frames");
    let size = if animate { [960, 540] } else { [1920, 1080] };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut abyss = Abyss::new(&gpu.device, 42);
    let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
    let out = texture(&gpu, size, format);
    let view = out.create_view(&Default::default());
    // A made-up beat at 112 BPM, so rings differ in weight like real music.
    let total = if animate { 900 + 8 * 60 } else { 900 };
    for frame in 0..total {
        let beat = frame as f32 / 60.0 * 112.0 / 60.0;
        let kick = (-beat.fract() * 5.0).exp();
        let features = AudioFeatures {
            bass: kick,
            mid: 0.6 + 0.3 * (beat * 1.7).sin(),
            high: (-((beat * 2.0 + 1.0) % 2.0) * 4.0).exp(),
            // The colour drifts across the animation.
            tone: if animate { 0.55 + 0.35 * (frame.max(900) - 900) as f32 / 480.0 } else { 0.55 },
            ..sound(kick)
        };
        abyss.update(&features, 1.0 / 60.0);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        abyss.render(&gpu.queue, &mut encoder, post.scene_view(), size);
        post.render(&gpu.queue, &mut encoder, &view, 1.0 / 60.0);
        gpu.queue.submit([encoder.finish()]);
        if animate && frame >= 900 && frame % 3 == 0 {
            std::io::stdout().write_all(&read_bytes(&gpu, &out, 4)).expect("write frame");
        }
    }
    if animate {
        return;
    }
    let file = std::fs::File::create("target/abyss.png").expect("create target/abyss.png");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .and_then(|mut w| w.write_image_data(&read_bytes(&gpu, &out, 4)))
        .expect("write png");
    println!("target/abyss.png");
}
