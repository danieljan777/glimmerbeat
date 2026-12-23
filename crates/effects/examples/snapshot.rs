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
use glimmerbeat_effects::{Effect, EffectId, Quality, abyss::Abyss, post::PostChain, sky::NightSky, stardust::Stardust};
use glimmerbeat_effects::{fireflies::Fireflies, fireworks::Fireworks, ripples::Ripples, sprites::SpriteEffect};
use glimmerbeat_effects::{kaleidoscope::Kaleidoscope, tunnel::Tunnel};
use glimmerbeat_effects::maze::{MazeRun, MazeState};
use std::io::Write;

fn main() {
    let gpu = gpu();
    if std::env::args().any(|a| a == "--maze") {
        return maze(&gpu);
    }
    if std::env::args().any(|a| a == "--stardust") {
        return dancer(&gpu);
    }
    if std::env::args().any(|a| a == "--tour") {
        return tour(&gpu);
    }
    if std::env::args().any(|a| a == "--sky") {
        return sky(&gpu);
    }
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

/// `--stardust`: a sheet of six moments of the effect, target/stardust.png.
/// With `--frames` as well: nine seconds of raw 960x540 RGBA at 20 fps for the README:
/// cargo run --release -p glimmerbeat-effects --example snapshot -- --stardust --frames |
///   ffmpeg -f rawvideo -pix_fmt rgba -s 960x540 -r 20 -i - -loop 0 -quality 70 docs/media/stardust.webp
fn dancer(gpu: &Gpu) {
    const COLUMNS: usize = 3;
    let animate = std::env::args().any(|a| a == "--frames");
    let size = if animate { [960u32, 540] } else { [640, 720] };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut dancer = Stardust::new(&gpu.device, 42, Quality::Medium).expect("bundled motions");
    let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
    let out = texture(gpu, size, format);
    let view = out.create_view(&Default::default());
    let row = size[0] as usize * 4;
    let mut sheet = vec![0u8; row * COLUMNS * size[1] as usize * 2];
    let mut shot = 0;
    // Dancing, bursting, gathering, sparks, falling, dust.
    let shots = [200, 320, 385, 560, 700, 800];
    let total = if animate { 90 + 9 * 60 } else { 800 };
    for frame in 1..=total {
        let features = AudioFeatures {
            tone: 0.55,
            high: if !animate && (460..640).contains(&frame) || animate && frame > 480 { 0.95 } else { 0.4 },
            surge: if frame == if animate { 270 } else { 300 } { 0.8 } else { 0.0 },
            silent: !animate && frame > 650,
            tempo: if animate { 112.0 } else { 0.0 },
            beat_phase: (frame as f32 / 60.0 * 112.0 / 60.0).fract(),
            ..sound(0.5)
        };
        dancer.update(&features, 1.0 / 60.0);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        dancer.render(&gpu.queue, &mut encoder, post.scene_view(), size);
        post.render(&gpu.queue, &mut encoder, &view, 1.0 / 60.0);
        gpu.queue.submit([encoder.finish()]);
        if animate {
            if frame > 90 && frame % 3 == 0 {
                std::io::stdout().write_all(&read_bytes(gpu, &out, 4)).expect("write frame");
            }
        } else if shots.contains(&frame) {
            for (y, line) in read_bytes(gpu, &out, 4).chunks(row).enumerate() {
                let at = (shot / COLUMNS * size[1] as usize + y) * row * COLUMNS + shot % COLUMNS * row;
                sheet[at..at + row].copy_from_slice(line);
            }
            shot += 1;
        }
    }
    if animate {
        return;
    }
    let file = std::fs::File::create("target/stardust.png").expect("create target/stardust.png");
    let mut png = png::Encoder::new(file, size[0] * COLUMNS as u32, size[1] * 2);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(&sheet)).expect("write png");
    println!("target/stardust.png");
}

/// A made-up beat at 112 BPM for the sky's pictures.
fn sky_music(frame: u32, bass: f32) -> AudioFeatures {
    let beat = frame as f32 / 60.0 * 112.0 / 60.0;
    let kick = (-beat.fract() * 5.0).exp();
    AudioFeatures {
        bass: bass * (0.4 + 0.6 * kick),
        high: 0.5,
        tone: 0.55,
        beat: if frame.is_multiple_of(32) { 0.8 } else { 0.0 },
        ..sound(bass)
    }
}

/// `--sky`: a sheet of the night sky through the post chain, target/sky.png.
/// Top row: the three views. Below: a change of view, the aurora on a strong
/// bass, and a silent sky.
/// With `--frames` as well: twelve seconds of raw 960x540 RGBA at 20 fps:
/// cargo run --release -p glimmerbeat-effects --example snapshot -- --sky --frames |
///   ffmpeg -f rawvideo -pix_fmt rgba -s 960x540 -r 20 -i - -vf scale=720:406:flags=area -loop 0 -quality 45 docs/media/night-sky.webp
/// With `--time`: average frame times at 2560x1440, with `--4k` at 3840x2160.
fn sky(gpu: &Gpu) {
    if std::env::args().any(|a| a == "--time") {
        return sky_times(gpu);
    }
    if std::env::args().any(|a| a == "--frames") {
        return sky_animation(gpu);
    }
    let size = [960u32, 540];
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let row = size[0] as usize * 4;
    let mut sheet = vec![0u8; row * 3 * size[1] as usize * 2];
    // (view, frames into the next change, bass, silent)
    let shots = [(0, 0, 0.5, false), (1, 0, 0.6, false), (2, 0, 0.5, false), (0, 120, 0.5, false), (2, 0, 1.0, false), (2, 0, 0.0, true)];
    for (shot, (view, into, bass, silent)) in shots.into_iter().enumerate() {
        let mut night = NightSky::new(&gpu.device, 42, Quality::Medium);
        let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
        let out = texture(gpu, size, format);
        let target = out.create_view(&Default::default());
        let mut frame = 0;
        let mut draw = |night: &mut NightSky, features: AudioFeatures| {
            night.update(&features, 1.0 / 60.0);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            night.render(&gpu.queue, &mut encoder, post.scene_view(), size);
            post.render(&gpu.queue, &mut encoder, &target, 1.0 / 60.0);
            gpu.queue.submit([encoder.finish()]);
        };
        for _ in 0..view {
            for _ in 0..906 {
                frame += 1;
                draw(&mut night, sky_music(frame, bass));
            }
            draw(&mut night, AudioFeatures { surge: 1.0, ..sky_music(frame, bass) });
        }
        // Long enough to have faded in, or for the sky to fall quiet.
        for _ in 0..if into > 0 { 906 } else { 600 } {
            frame += 1;
            draw(&mut night, sky_music(frame, bass));
        }
        if into > 0 {
            draw(&mut night, AudioFeatures { surge: 1.0, ..sky_music(frame, bass) });
            for _ in 0..into {
                frame += 1;
                draw(&mut night, sky_music(frame, bass));
            }
        }
        if silent {
            for _ in 0..900 {
                draw(&mut night, AudioFeatures { silent: true, ..Default::default() });
            }
        }
        for (y, line) in read_bytes(gpu, &out, 4).chunks(row).enumerate() {
            let at = (shot / 3 * size[1] as usize + y) * row * 3 + shot % 3 * row;
            sheet[at..at + row].copy_from_slice(line);
        }
    }
    write_png("target/sky.png", [size[0] * 3, size[1] * 2], &sheet);
}

/// Twelve seconds for the README: stars, then the Milky Way, then the aurora.
fn sky_animation(gpu: &Gpu) {
    let size = [960u32, 540];
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut night = NightSky::new(&gpu.device, 42, Quality::Medium);
    let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
    let out = texture(gpu, size, format);
    let view = out.create_view(&Default::default());
    // Enough sound before the first picture that a surge may change the view.
    const LEAD: u32 = 1140;
    // Two six-second pieces: a view may change only every fifteen seconds, so
    // the wait between them is not recorded.
    for frame in 1..=LEAD + 1260 {
        let surge = if frame == LEAD + 120 || frame == LEAD + 120 + 910 { 0.8 } else { 0.0 };
        night.update(&AudioFeatures { surge, ..sky_music(frame, 0.7) }, 1.0 / 60.0);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        night.render(&gpu.queue, &mut encoder, post.scene_view(), size);
        post.render(&gpu.queue, &mut encoder, &view, 1.0 / 60.0);
        gpu.queue.submit([encoder.finish()]);
        let recorded = (LEAD..LEAD + 360).contains(&frame) || frame >= LEAD + 900;
        if recorded && frame % 3 == 0 {
            std::io::stdout().write_all(&read_bytes(gpu, &out, 4)).expect("write frame");
        }
    }
}

/// Average frame time of one effect at 2560x1440 (`--4k`: 3840x2160), with the post chain.
fn time(gpu: &Gpu, effect: &mut dyn Effect, quality: Quality, features: impl Fn(u32) -> AudioFeatures) -> f32 {
    let size = if std::env::args().any(|a| a == "--4k") { [3840u32, 2160] } else { [2560u32, 1440] };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut post = PostChain::new(&gpu.device, format, size, quality);
    let out = texture(gpu, size, format);
    let view = out.create_view(&Default::default());
    let mut draw = |frame: u32| {
        effect.update(&features(frame), 1.0 / 60.0);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        effect.render(&gpu.queue, &mut encoder, post.scene_view(), size);
        post.render(&gpu.queue, &mut encoder, &view, 1.0 / 60.0);
        gpu.queue.submit([encoder.finish()]);
    };
    let wait = || gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("GPU poll failed");
    (0..20).for_each(&mut draw);
    wait();
    let start = std::time::Instant::now();
    for frame in 20..80 {
        draw(frame);
        wait();
    }
    start.elapsed().as_secs_f32() * 1000.0 / 60.0
}

fn sky_times(gpu: &Gpu) {
    let music = |frame| sky_music(frame, 0.6);
    for quality in [Quality::Medium, Quality::High] {
        println!("{quality:?}");
        let mut abyss = Abyss::new(&gpu.device, 42);
        (0..600).for_each(|f| abyss.update(&music(f), 1.0 / 60.0));
        println!("  abyss        {:.1} ms", time(gpu, &mut abyss, quality, music));
        let mut dancer = Stardust::new(&gpu.device, 42, quality).expect("bundled motions");
        (0..600).for_each(|f| dancer.update(&music(f), 1.0 / 60.0));
        println!("  stardust     {:.1} ms", time(gpu, &mut dancer, quality, music));
        // (name, changes of view made, seconds waited after the last)
        for (name, changes, wait) in [("stars", 0, 5.0), ("milky way", 1, 5.0), ("aurora", 2, 5.0), ("way>aurora", 2, 0.7)] {
            let mut night = NightSky::new(&gpu.device, 42, quality);
            for change in 0..changes {
                (0..906).for_each(|f| night.update(&music(f), 1.0 / 60.0));
                night.update(&AudioFeatures { surge: 1.0, ..music(change) }, 1.0 / 60.0);
            }
            (0..(wait * 60.0) as u32).for_each(|f| night.update(&music(f), 1.0 / 60.0));
            println!("  {name:12} {:.1} ms", time(gpu, &mut night, quality, music));
        }
    }
}

type Make = fn(&wgpu::Device, Quality) -> Box<dyn Effect>;

/// The effects of the first batch, in the order of their keys.
const TOUR: [(&str, Make); 3] = [
    ("fireflies", |d, q| Box::new(SpriteEffect::new(d, EffectId::Fireflies, Fireflies::new(42, q)))),
    ("fireworks", |d, q| Box::new(SpriteEffect::new(d, EffectId::Fireworks, Fireworks::new(42, q)))),
    ("ripples", |d, q| Box::new(SpriteEffect::new(d, EffectId::Ripples, Ripples::new(42, q)))),
];

/// And of the second.
const TOUR_TWO: [(&str, Make); 2] = [
    ("tunnel", |d, q| Box::new(SpriteEffect::new(d, EffectId::Tunnel, Tunnel::new(42, q)))),
    ("kaleidoscope", |d, q| Box::new(SpriteEffect::new(d, EffectId::Kaleidoscope, Kaleidoscope::new(42, q)))),
];

fn second_batch() -> bool {
    std::env::args().any(|a| a == "2")
}

fn batch() -> &'static [(&'static str, Make)] {
    if second_batch() { &TOUR_TWO } else { &TOUR }
}

/// A made-up beat at 112 BPM, calm (`loud` 0) or full (`loud` 1).
fn tour_music(frame: u32, loud: f32) -> AudioFeatures {
    let beat = frame as f32 / 60.0 * 112.0 / 60.0;
    let kick = (-beat.fract() * 5.0).exp();
    AudioFeatures {
        bass: (0.3 + 0.7 * loud) * (0.4 + 0.6 * kick),
        mid: 0.5,
        high: 0.2 + 0.7 * loud,
        tone: 0.3 + 0.4 * loud,
        tempo: 112.0,
        beat_phase: beat.fract(),
        // One beat every half second or so; every second one when calm.
        beat: if frame.is_multiple_of(if loud > 0.5 { 32 } else { 64 }) { 0.45 + 0.5 * loud } else { 0.0 },
        ..sound(0.3 + 0.6 * loud)
    }
}

/// Four seconds of each effect for the README: raw 800x450 RGBA at 20 fps.
/// cargo run --release -p glimmerbeat-effects --example snapshot -- --tour 1 --frames |
///   ffmpeg -f rawvideo -pix_fmt rgba -s 800x450 -r 20 -i - -loop 0 -quality 50 docs/media/tour1.webp
/// (`--tour 2` for the second batch, to docs/media/tour2.webp, with
/// `-vf scale=640:360:flags=area -quality 40` to stay under 5 MB.)
fn tour_animation(gpu: &Gpu) {
    let size = [800u32, 450];
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    for &(_, make) in batch() {
        let mut effect = make(&gpu.device, Quality::Medium);
        let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
        let out = texture(gpu, size, format);
        let view = out.create_view(&Default::default());
        for frame in 1..=600 {
            effect.update(&tour_music(frame, 1.0), 1.0 / 60.0);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            effect.render(&gpu.queue, &mut encoder, post.scene_view(), size);
            post.render(&gpu.queue, &mut encoder, &view, 1.0 / 60.0);
            gpu.queue.submit([encoder.finish()]);
            if frame > 360 && frame % 3 == 0 {
                std::io::stdout().write_all(&read_bytes(gpu, &out, 4)).expect("write frame");
            }
        }
    }
}

/// `--tour 1`: a sheet of the first batch, target/tour1.png. Each column is an
/// effect: calm music above, loud below.
/// With `--time`: average frame times at 2560x1440.
fn tour(gpu: &Gpu) {
    if std::env::args().any(|a| a == "--time") {
        for quality in [Quality::Medium, Quality::High] {
            println!("{quality:?}");
            let music = |frame| tour_music(frame, 1.0);
            let mut abyss = Abyss::new(&gpu.device, 42);
            (0..600).for_each(|f| abyss.update(&music(f), 1.0 / 60.0));
            println!("  abyss        {:.1} ms", time(gpu, &mut abyss, quality, music));
            for &(name, make) in batch() {
                let mut effect = make(&gpu.device, quality);
                (0..600).for_each(|f| effect.update(&music(f), 1.0 / 60.0));
                println!("  {name:12} {:.1} ms", time(gpu, effect.as_mut(), quality, music));
            }
        }
        return;
    }
    if std::env::args().any(|a| a == "--frames") {
        return tour_animation(gpu);
    }
    let size = [960u32, 540];
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let row = size[0] as usize * 4;
    let columns = batch().len();
    let mut sheet = vec![0u8; row * columns * size[1] as usize * 2];
    for (column, &(_, make)) in batch().iter().enumerate() {
        for (line_of, loud) in [0.0, 1.0].into_iter().enumerate() {
            let mut effect = make(&gpu.device, Quality::Medium);
            let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
            let out = texture(gpu, size, format);
            let target = out.create_view(&Default::default());
            // Twelve seconds, ending just after a beat.
            for frame in 1..=730 {
                effect.update(&tour_music(frame, loud), 1.0 / 60.0);
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                effect.render(&gpu.queue, &mut encoder, post.scene_view(), size);
                post.render(&gpu.queue, &mut encoder, &target, 1.0 / 60.0);
                gpu.queue.submit([encoder.finish()]);
            }
            for (y, line) in read_bytes(gpu, &out, 4).chunks(row).enumerate() {
                let at = (line_of * size[1] as usize + y) * row * columns + column * row;
                sheet[at..at + row].copy_from_slice(line);
            }
        }
    }
    let name = if second_batch() { "target/tour2.png" } else { "target/tour1.png" };
    write_png(name, [size[0] * columns as u32, size[1] * 2], &sheet);
}

/// `--maze`: a sheet of the maze run, target/maze.png. A corridor, the start
/// of a turn and its middle; calm music above, loud below.
/// With `--time`: average frame times at 2560x1440 (`--4k`: 3840x2160).
/// With `--frames`: ten seconds of raw 1920x1080 RGBA at 30 fps.
fn maze(gpu: &Gpu) {
    if std::env::args().any(|a| a == "--frames") {
        let size = [1920u32, 1080];
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut run = MazeRun::new(&gpu.device, 42, Quality::Medium);
        let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
        let out = texture(gpu, size, format);
        let target = out.create_view(&Default::default());
        for frame in 1..=1200 {
            run.update(&tour_music(frame, 1.0), 1.0 / 60.0);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            run.render(&gpu.queue, &mut encoder, post.scene_view(), size);
            post.render(&gpu.queue, &mut encoder, &target, 1.0 / 60.0);
            gpu.queue.submit([encoder.finish()]);
            if frame > 600 && frame % 2 == 0 {
                std::io::stdout().write_all(&read_bytes(gpu, &out, 4)).expect("write frame");
            }
        }
        return;
    }
    if std::env::args().any(|a| a == "--time") {
        for quality in [Quality::Medium, Quality::High] {
            println!("{quality:?}");
            let music = |frame| tour_music(frame, 1.0);
            let mut abyss = Abyss::new(&gpu.device, 42);
            (0..600).for_each(|f| abyss.update(&music(f), 1.0 / 60.0));
            println!("  abyss        {:.1} ms", time(gpu, &mut abyss, quality, music));
            let mut run = MazeRun::new(&gpu.device, 42, quality);
            (0..600).for_each(|f| run.update(&music(f), 1.0 / 60.0));
            println!("  maze         {:.1} ms", time(gpu, &mut run, quality, music));
        }
        return;
    }
    let size = [960u32, 540];
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let row = size[0] as usize * 4;
    let mut sheet = vec![0u8; row * 3 * size[1] as usize * 2];
    for (line_of, loud) in [0.0, 1.0].into_iter().enumerate() {
        let mut run = MazeRun::new(&gpu.device, 42, Quality::Medium);
        // The same route again, to know where the turns are.
        let mut path = MazeState::new(42);
        let mut post = PostChain::new(&gpu.device, format, size, Quality::Medium);
        let out = texture(gpu, size, format);
        let target = out.create_view(&Default::default());
        let (mut shot, mut since_turn) = (0, 0);
        for frame in 1..=3600 {
            let features = tour_music(frame, loud);
            run.update(&features, 1.0 / 60.0);
            path.update(&features, 1.0 / 60.0);
            since_turn = if path.turning() { since_turn + 1 } else { 0 };
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            run.render(&gpu.queue, &mut encoder, post.scene_view(), size);
            post.render(&gpu.queue, &mut encoder, &target, 1.0 / 60.0);
            gpu.queue.submit([encoder.finish()]);
            let wanted = match shot {
                0 => frame >= 620 && !path.turning(),
                1 => since_turn == 2,
                2 => since_turn == 16,
                _ => break,
            };
            if wanted {
                for (y, line) in read_bytes(gpu, &out, 4).chunks(row).enumerate() {
                    let at = (line_of * size[1] as usize + y) * row * 3 + shot * row;
                    sheet[at..at + row].copy_from_slice(line);
                }
                shot += 1;
            }
        }
    }
    write_png("target/maze.png", [size[0] * 3, size[1] * 2], &sheet);
}

fn write_png(path: &str, size: [u32; 2], pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("create the image");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(pixels)).expect("write png");
    println!("{path}");
}
