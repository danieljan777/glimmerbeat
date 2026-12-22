use glimmerbeat_audio::downmix;

fn mixed(input: &[f32], channels: u16) -> Vec<f32> {
    let mut out = Vec::new();
    downmix(input, channels, &mut out);
    out
}

#[test]
fn downmix_averages_stereo() {
    assert_eq!(mixed(&[1.0, 0.0, 0.5, 0.5], 2), [0.5, 0.5]);
}

#[test]
fn downmix_keeps_mono() {
    assert_eq!(mixed(&[0.1, 0.2], 1), [0.1, 0.2]);
}

#[test]
fn downmix_handles_5_1() {
    let out = mixed(&[0.6; 6], 6);
    assert_eq!(out.len(), 1);
    assert!((out[0] - 0.6).abs() < 1e-6, "{out:?}");
}

#[test]
fn downmix_ignores_partial_frame() {
    assert_eq!(mixed(&[1.0, 1.0, 1.0], 2), [1.0]);
}
