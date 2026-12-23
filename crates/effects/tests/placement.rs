use glimmerbeat_effects::stardust::{MOTIONS, Motion, Placement};

#[test]
fn changing_clips_does_not_flatten_the_dancer() {
    let motions: Vec<Motion> = MOTIONS.iter().map(|m| Motion::decode(m).unwrap()).collect();
    let find = |name: &str| motions[0].names.iter().position(|n| n == name).unwrap();
    let (left, right, hips) = (find("LeftArm"), find("RightArm"), find("Hips"));
    let width = |p: &[[f32; 3]]| {
        (0..3).map(|i| (p[left][i] - p[right][i]).powi(2)).sum::<f32>().sqrt()
    };
    let (mut old, mut new) = (Vec::new(), Vec::new());
    for (a, from) in motions.iter().enumerate() {
        for (b, to) in motions.iter().enumerate().filter(|(b, _)| *b != a) {
            for back in [0.2, 0.8, 1.2] {
                from.sample_held(from.duration() - back, &mut old);
                to.sample_held(0.0, &mut new);
                Placement::matching(&motions[0], &old, &new).apply(&mut new);
                let apart = (old[hips][0] - new[hips][0]).hypot(old[hips][2] - new[hips][2]);
                assert!(apart < 1e-3, "{a}->{b}: hips {apart} m apart");
                let mid: Vec<[f32; 3]> =
                    old.iter().zip(&new).map(|(o, n)| std::array::from_fn(|i| (o[i] + n[i]) / 2.0)).collect();
                let kept = width(&mid) / width(&old).min(width(&new));
                assert!(kept > 0.7, "{a}->{b}, {back} s before the end: {kept}");
            }
        }
    }
}
