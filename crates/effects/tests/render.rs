mod common;
use common::*;
use glimmerbeat_analysis::AudioFeatures;

const SIZE: [u32; 2] = [640, 360];

fn luma(p: &[f32; 4]) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

fn mean(frame: &[[f32; 4]]) -> f32 {
    frame.iter().map(luma).sum::<f32>() / frame.len() as f32
}

#[test]
fn abyss_draws_something() {
    let frame = abyss_frame(&gpu(), SIZE, sound(0.8), 5.0);
    let lit = frame.iter().filter(|p| luma(p) > 0.02).count();
    assert!(lit * 100 > frame.len(), "{lit} lit pixels");
}

#[test]
fn loud_is_brighter_than_silent() {
    let gpu = gpu();
    let loud = mean(&abyss_frame(&gpu, SIZE, sound(1.0), 5.0));
    let silent = mean(&abyss_frame(&gpu, SIZE, AudioFeatures { silent: true, ..Default::default() }, 5.0));
    assert!(loud >= 2.0 * silent, "loud {loud}, silent {silent}");
}

#[test]
fn no_invalid_pixels() {
    let frame = abyss_frame(&gpu(), SIZE, sound(1.0), 5.0);
    assert!(frame.iter().flatten().all(|v| v.is_finite()));
}

#[test]
fn render_is_repeatable() {
    let gpu = gpu();
    assert!(abyss_frame(&gpu, SIZE, sound(0.7), 3.0) == abyss_frame(&gpu, SIZE, sound(0.7), 3.0));
}
