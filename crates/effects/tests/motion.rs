use glimmerbeat_effects::stardust::{Motion, bvh};

/// Root, one child a metre above it, and an end site. Second frame turns the root 90° about Z.
const BVH: &str = "HIERARCHY
ROOT hip
{
  OFFSET 0 0 0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT chest
  {
    OFFSET 0 1 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0 1 0
    }
  }
}
MOTION
Frames: 2
Frame Time: 0.5
0 0 0 0 0 0 0 0 0
2 0 0 90 0 0 0 0 0
";

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

#[test]
fn forward_kinematics() {
    let m = bvh::parse(BVH).unwrap();
    assert_eq!(m.names, ["hip", "chest", "chest_end"]);
    assert_eq!(m.parents, [None, Some(0), Some(1)]);
    assert_eq!(m.frame_time, 0.5);
    assert!(close(m.frames[0][1], [0.0, 1.0, 0.0]));
    assert!(close(m.frames[1][0], [2.0, 0.0, 0.0]));
    assert!(close(m.frames[1][1], [1.0, 0.0, 0.0]), "{:?}", m.frames[1][1]);
    assert!(close(m.frames[1][2], [0.0, 0.0, 0.0]));
}

#[test]
fn encode_round_trip() {
    let mut m = bvh::parse(BVH).unwrap();
    m.steps = vec![0.0, 0.5];
    assert_eq!(Motion::decode(&m.encode()).unwrap(), m);
}

#[test]
fn sample_interpolates_and_loops() {
    let m = bvh::parse(BVH).unwrap();
    let mut out = Vec::new();
    m.sample(0.25, &mut out);
    assert!(close(out[0], [1.0, 0.0, 0.0]), "{:?}", out[0]);
    m.sample(1.25, &mut out); // two frames of 0.5 s make a 1 s loop
    assert!(close(out[0], [1.0, 0.0, 0.0]), "{:?}", out[0]);
    m.sample(-0.75, &mut out);
    assert!(close(out[0], [1.0, 0.0, 0.0]), "{:?}", out[0]);
}

#[test]
fn garbage_is_an_error() {
    assert!(bvh::parse("").is_err());
    assert!(bvh::parse("HIERARCHY").is_err());
    assert!(bvh::parse(&BVH.replace("2 0 0 90", "2 0 0 NaN")).is_err());
    assert!(bvh::parse(&BVH.replace("Frames: 2", "Frames: 3")).is_err());
    assert!(bvh::parse(&"HIERARCHY ROOT a { ".repeat(100_000)).is_err());
    let bytes = bvh::parse(BVH).unwrap().encode();
    for cut in 0..bytes.len() {
        assert!(Motion::decode(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut bad = bytes.clone();
    let n = bad.len();
    bad[n - 4..].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(Motion::decode(&bad).is_err());
}

#[test]
fn bundled_motions_decode() {
    let mut total = 0;
    for bytes in glimmerbeat_effects::stardust::MOTIONS {
        total += bytes.len();
        let m = Motion::decode(bytes).unwrap();
        assert!((8.0..=20.0).contains(&m.duration()), "{} s", m.duration());
        assert!(m.steps.len() >= 2);
        assert!(m.steps.windows(2).all(|w| w[0] < w[1]) && m.steps.iter().all(|&s| s < m.duration()));
        for name in ["Hips", "Head", "LeftHand", "RightFoot"] {
            assert!(m.names.iter().any(|n| n == name), "{name}");
        }
        for p in m.frames.iter().flatten() {
            assert!(p.iter().map(|v| v * v).sum::<f32>().sqrt() <= 3.0, "{p:?}");
        }
    }
    assert!(total < 2_000_000);
}

#[test]
fn a_clip_being_left_holds_its_last_pose() {
    let m = bvh::parse(BVH).unwrap();
    let mut out = Vec::new();
    for t in [0.5, 0.9, 1.0, 7.0] {
        m.sample_held(t, &mut out);
        assert!(close(out[0], [2.0, 0.0, 0.0]), "at {t}: {:?}", out[0]);
    }
}
