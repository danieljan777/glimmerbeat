mod common;

use common::*;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::sky::{NightSky, SkyState};
use glimmerbeat_effects::{Effect, EffectId, Quality, SCENE_FORMAT};

const DT: f32 = 1.0 / 60.0;

fn frame(gpu: &Gpu, sky: &mut NightSky, size: [u32; 2]) -> Vec<[f32; 4]> {
    let target = texture(gpu, [size[0].max(1), size[1].max(1)], SCENE_FORMAT);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    sky.render(&gpu.queue, &mut encoder, &target.create_view(&Default::default()), size);
    gpu.queue.submit([encoder.finish()]);
    read_scene(gpu, &target)
}

fn run(sky: &mut NightSky, features: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        sky.update(&features, DT);
    }
}

fn light(p: &[f32; 4]) -> f32 {
    p[0] + p[1] + p[2]
}

fn lit(pixels: &[[f32; 4]]) -> usize {
    pixels.iter().filter(|p| light(p) > 0.05).count()
}

fn total(pixels: &[[f32; 4]]) -> f32 {
    pixels.iter().map(light).sum()
}

fn one_second(gpu: &Gpu, seed: u64, size: [u32; 2]) -> Vec<[f32; 4]> {
    let mut sky = NightSky::new(&gpu.device, seed, Quality::Medium);
    run(&mut sky, sound(0.5), 1.0);
    frame(gpu, &mut sky, size)
}

#[test]
fn stars_over_dark_hills() {
    let gpu = gpu();
    assert_eq!(NightSky::new(&gpu.device, 42, Quality::Medium).id(), EffectId::NightSky);
    let pixels = one_second(&gpu, 42, [640, 360]);
    let upper = lit(&pixels[..640 * 180]);
    assert!(upper > 300 && upper < 640 * 180 / 4, "{upper} lit pixels");
    let ground = &pixels[640 * 342..];
    assert!(total(ground) / (ground.len() as f32) < 0.01);
    assert!(pixels.iter().flatten().all(|v| v.is_finite()));
}

#[test]
fn same_seed_same_picture() {
    let gpu = gpu();
    assert_eq!(one_second(&gpu, 42, [320, 180]), one_second(&gpu, 42, [320, 180]));
    assert!(one_second(&gpu, 42, [320, 180]) != one_second(&gpu, 43, [320, 180]));
}

#[test]
fn any_window_shape() {
    let gpu = gpu();
    for size in [[1, 1], [0, 0]] {
        one_second(&gpu, 42, size);
    }
    for [w, h] in [[300u32, 900u32], [2400, 400]] {
        let pixels = one_second(&gpu, 42, [w, h]);
        let (w, h) = (w as usize, h as usize);
        assert!(pixels[w * (h - 1)..].iter().all(|p| light(p) < 0.01), "{w}x{h}: bright ground");
        for quarter in 0..4 {
            let stars = (0..h / 2)
                .flat_map(|y| (quarter * w / 4..(quarter + 1) * w / 4).map(move |x| y * w + x))
                .filter(|&i| light(&pixels[i]) > 0.05)
                .count();
            assert!(stars > 0, "{w}x{h}: quarter {quarter} is empty");
        }
    }
}

#[test]
fn stars_are_as_wide_as_tall() {
    let gpu = gpu();
    let mut sky = NightSky::new(&gpu.device, 42, Quality::Medium);
    run(&mut sky, sound(0.0), 1.0);
    let pixels = frame(&gpu, &mut sky, [640, 360]);
    let (w, h) = (640usize, 180usize);
    let bright = |i: usize| light(&pixels[i]) > 0.3;
    let mut seen = vec![false; w * h];
    let (mut groups, mut square) = (0, 0);
    for start in 0..w * h {
        if seen[start] || !bright(start) {
            continue;
        }
        seen[start] = true;
        let mut todo = vec![start];
        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        while let Some(i) = todo.pop() {
            let (x, y) = (i % w, i / w);
            (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
            let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
            for n in near.into_iter().flatten() {
                if !seen[n] && bright(n) {
                    seen[n] = true;
                    todo.push(n);
                }
            }
        }
        groups += 1;
        square += usize::from((right - left).abs_diff(bottom - top) <= 1);
    }
    assert!(groups >= 20, "{groups}");
    assert!(square * 10 >= groups * 9, "{square} of {groups}");
}

/// A square fills its box; a round star leaves the corners out.
#[test]
fn stars_are_round_on_a_4k_screen() {
    let gpu = gpu();
    let mut sky = NightSky::new(&gpu.device, 42, Quality::Medium);
    run(&mut sky, sound(0.8), 1.0);
    let pixels = frame(&gpu, &mut sky, [3840, 2160]);
    let w = 3840usize;
    let bright = |i: usize| light(&pixels[i]) > 0.3;
    let mut seen = vec![false; w * 1000];
    let mut fills = Vec::new();
    for start in 0..w * 1000 {
        if seen[start] || !bright(start) {
            continue;
        }
        seen[start] = true;
        let mut todo = vec![start];
        let (mut left, mut right, mut top, mut bottom, mut size) = (w, 0, 1000, 0, 0);
        while let Some(i) = todo.pop() {
            let (x, y) = (i % w, i / w);
            (left, right, top, bottom, size) = (left.min(x), right.max(x), top.min(y), bottom.max(y), size + 1);
            let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < 1000).then(|| i + w)];
            for n in near.into_iter().flatten() {
                if !seen[n] && bright(n) {
                    seen[n] = true;
                    todo.push(n);
                }
            }
        }
        if size >= 25 {
            fills.push(size as f32 / ((right - left + 1) * (bottom - top + 1)) as f32);
        }
    }
    assert!(fills.len() >= 10, "{}", fills.len());
    let mean = fills.iter().sum::<f32>() / fills.len() as f32;
    assert!(mean < 0.87, "{mean}");
}

/// Clouds worked out in blocks and copied would repeat from pixel to pixel.
#[test]
fn clouds_are_smooth_not_blocky() {
    let gpu = gpu();
    let mut sky = settled(&gpu, 1, sound(0.8), Quality::Medium);
    let pixels = frame(&gpu, &mut sky, [1920, 1080]);
    let (mut same, mut all) = (0, 0);
    for y in 300..400 {
        for x in 600..1300 {
            let (a, b) = (pixels[y * 1920 + x], pixels[y * 1920 + x + 1]);
            if light(&a) > 0.03 {
                all += 1;
                same += usize::from(a == b);
            }
        }
    }
    assert!(all > 1000 && same * 4 < all, "{same} of {all}");
}

#[test]
fn beat_wave_brightens_the_sky() {
    let gpu = gpu();
    let after = |beat: f32| {
        let mut sky = NightSky::new(&gpu.device, 42, Quality::Medium);
        run(&mut sky, sound(0.5), 1.0);
        sky.update(&AudioFeatures { beat, ..sound(0.5) }, DT);
        run(&mut sky, sound(0.5), 0.3);
        total(&frame(&gpu, &mut sky, [320, 180]))
    };
    assert!(after(1.0) > after(0.0) * 1.05, "{} {}", after(1.0), after(0.0));
}

#[test]
fn works_on_opengl() {
    let gpu = gpu_on(wgpu::Backends::GL);
    assert!(lit(&one_second(&gpu, 42, [320, 180])) > 100);
}

#[test]
fn phase_wraps_without_a_jump() {
    let gpu = gpu();
    // Silence keeps the view on the stars; a twin state tells when the phase comes round.
    let quiet = AudioFeatures { silent: true, ..Default::default() };
    let mut twin = SkyState::new(42);
    let mut wrap = 0;
    while {
        let before = twin.phase();
        twin.update(&quiet, DT);
        wrap += 1;
        twin.phase() >= before
    } {}
    let mut sky = NightSky::new(&gpu.device, 42, Quality::Medium);
    for _ in 0..wrap - 4 {
        sky.update(&quiet, DT);
    }
    let frames: Vec<_> = (0..8)
        .map(|_| {
            let pixels = frame(&gpu, &mut sky, [320, 180]);
            sky.update(&quiet, DT);
            pixels
        })
        .collect();
    let steps: Vec<f32> = frames
        .windows(2)
        .map(|w| w[0].iter().zip(&w[1]).map(|(a, b)| (light(a) - light(b)).abs()).sum())
        .collect();
    let at_wrap = steps[3];
    let elsewhere = steps.iter().enumerate().filter(|(i, _)| *i != 3).fold(0.0f32, |m, (_, &s)| m.max(s));
    assert!(at_wrap <= elsewhere * 2.0 + 0.5, "{steps:?}");
}

const SIZE: [u32; 2] = [320, 180];

/// A sky showing view number `view`, reached the way the app reaches it: by surges.
fn settled(gpu: &Gpu, view: usize, features: AudioFeatures, quality: Quality) -> NightSky {
    let mut sky = NightSky::new(&gpu.device, 42, quality);
    for _ in 0..view {
        run(&mut sky, features, 15.1);
        sky.update(&AudioFeatures { surge: 1.0, ..features }, DT);
    }
    run(&mut sky, features, 5.0);
    sky
}

fn shot(gpu: &Gpu, view: usize, features: AudioFeatures) -> Vec<[f32; 4]> {
    frame(gpu, &mut settled(gpu, view, features, Quality::Medium), SIZE)
}

fn rows(pixels: &[[f32; 4]], from: f32, to: f32) -> &[[f32; 4]] {
    let at = |part: f32| (part * SIZE[1] as f32) as usize * SIZE[0] as usize;
    &pixels[at(from)..at(to)]
}

#[test]
fn milky_way_is_colourful() {
    let gpu = gpu();
    let (stars, band) = (shot(&gpu, 0, sound(0.5)), shot(&gpu, 1, sound(0.5)));
    let upper = |p| rows(p, 0.0, 0.66);
    assert!(total(upper(&band)) >= total(upper(&stars)) * 1.5);
    let lit: Vec<_> = upper(&band).iter().filter(|p| light(p) > 0.05).collect();
    let red = lit.iter().filter(|p| p[0] > p[1] && p[0] > p[2]).count();
    let blue = lit.iter().filter(|p| p[2] > p[0] && p[2] > p[1]).count();
    assert!(red * 20 >= lit.len() && blue * 20 >= lit.len(), "{red} red, {blue} blue of {}", lit.len());
}

#[test]
fn aurora_hangs_above_the_hills() {
    let gpu = gpu();
    let (stars, aurora) = (shot(&gpu, 0, sound(0.5)), shot(&gpu, 2, sound(0.5)));
    assert!(total(rows(&aurora, 0.25, 0.75)) >= total(rows(&stars, 0.25, 0.75)) * 2.0);
}

#[test]
fn bass_brightens_the_milky_way() {
    let gpu = gpu();
    assert!(total(&shot(&gpu, 1, sound(1.0))) >= total(&shot(&gpu, 1, sound(0.0))) * 1.15);
}

#[test]
fn bass_lengthens_the_aurora() {
    let gpu = gpu();
    assert!(total(&shot(&gpu, 2, sound(1.0))) >= total(&shot(&gpu, 2, sound(0.0))) * 1.15);
}

#[test]
fn loud_music_does_not_flood_the_sky() {
    let gpu = gpu();
    let loud = AudioFeatures { bass: 1.0, mid: 1.0, high: 1.0, loudness: 1.0, tone: 1.0, ..Default::default() };
    for view in 0..3 {
        let mut sky = settled(&gpu, view, loud, Quality::Medium);
        for step in 0..180 {
            sky.update(&AudioFeatures { beat: if step % 12 == 0 { 1.0 } else { 0.0 }, ..loud }, DT);
            if step % 30 == 5 {
                let pixels = frame(&gpu, &mut sky, SIZE);
                let mean = total(&pixels) / 3.0 / pixels.len() as f32;
                assert!(mean < 0.15, "view {view}: {mean}");
            }
        }
    }
}

#[test]
fn silent_sky_is_cool() {
    let gpu = gpu();
    for view in 0..3 {
        let mut sky = settled(&gpu, view, sound(0.5), Quality::Medium);
        let playing = total(&frame(&gpu, &mut sky, SIZE));
        run(&mut sky, AudioFeatures { silent: true, ..Default::default() }, 15.0);
        let pixels = frame(&gpu, &mut sky, SIZE);
        let sum = |channel: usize| pixels.iter().map(|p| p[channel]).sum::<f32>();
        assert!(sum(2) > sum(0), "view {view}");
        assert!(total(&pixels) < playing && total(&pixels) > 0.0, "view {view}");
    }
}

#[test]
fn every_quality_draws_every_view() {
    let gpu = gpu();
    for view in 0..3 {
        let mut sky = settled(&gpu, view, sound(0.5), Quality::Medium);
        for quality in [Quality::Low, Quality::High, Quality::Medium] {
            sky.set_quality(&gpu.device, quality);
            sky.update(&sound(0.5), DT);
            assert!(lit(&frame(&gpu, &mut sky, SIZE)) >= 300, "view {view} at {quality:?}");
        }
    }
}

#[test]
fn the_wave_crosses_the_whole_aurora_between_beats() {
    let gpu = gpu();
    // The right quarter of the sky, 120 BPM: a beat every half second.
    let right = |beat: f32| {
        let mut sky = settled(&gpu, 2, sound(0.5), Quality::Medium);
        (0..120)
            .filter_map(|step| {
                sky.update(&AudioFeatures { beat: if step % 30 == 0 { beat } else { 0.0 }, ..sound(0.5) }, DT);
                (step % 3 == 0).then(|| {
                    let pixels = frame(&gpu, &mut sky, SIZE);
                    total_right(&pixels)
                })
            })
            .collect::<Vec<_>>()
    };
    let gain = right(0.6).iter().zip(right(0.0)).map(|(a, b)| a / b).fold(0.0f32, f32::max);
    assert!(gain > 1.15, "{gain}");
}

fn total_right(pixels: &[[f32; 4]]) -> f32 {
    pixels.iter().enumerate().filter(|(i, _)| i % SIZE[0] as usize >= SIZE[0] as usize * 3 / 4).map(|(_, p)| light(p)).sum()
}
