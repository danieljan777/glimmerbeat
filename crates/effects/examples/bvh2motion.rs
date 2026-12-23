//! Cuts a clip out of a BVH file: `bvh2motion IN.bvh OUT.motion [--from S] [--to S] [--steps a,b,c]`.
//! The figure is scaled to 1.7 m and centred over the origin, feet on the floor.

use glimmerbeat_effects::stardust::bvh;

const HEIGHT: f32 = 1.7;
/// Frames kept per second; the source is captured far faster than needed.
const RATE: f32 = 30.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, options @ ..] = args.as_slice() else {
        return Err("usage: bvh2motion IN.bvh OUT.motion [--from S] [--to S] [--steps a,b,c]".into());
    };
    let (mut from, mut to, mut steps) = (0.0f32, f32::MAX, Vec::new());
    for pair in options.chunks(2) {
        match pair {
            [name, value] if name == "--from" => from = value.parse()?,
            [name, value] if name == "--to" => to = value.parse()?,
            [name, value] if name == "--steps" => {
                steps = value.split(',').map(str::parse).collect::<Result<_, _>>()?;
            }
            _ => return Err(format!("unknown option {pair:?}").into()),
        }
    }

    let mut motion = bvh::parse(&std::fs::read_to_string(input)?)?;
    let skip = ((1.0 / RATE) / motion.frame_time).round().max(1.0) as usize;
    let first = (from / motion.frame_time) as usize;
    let last = ((to / motion.frame_time) as usize).min(motion.frames.len());
    if first >= last {
        return Err("the cut is empty".into());
    }
    motion.frames = motion.frames.drain(first..last).step_by(skip).collect();
    motion.frame_time *= skip as f32;
    motion.steps = steps.iter().map(|s: &f32| s - from).filter(|s| (0.0..motion.duration()).contains(s)).collect();

    let heights = |f: &Vec<[f32; 3]>| {
        f.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])))
    };
    // The tallest pose is the closest to standing up straight.
    let tallest = motion.frames.iter().map(|f| heights(f).1 - heights(f).0).fold(0.0, f32::max);
    let floor = motion.frames.iter().map(|f| heights(f).0).fold(f32::MAX, f32::min);
    let scale = HEIGHT / tallest;
    let n = motion.frames.len() as f32;
    let centre = |axis: usize| motion.frames.iter().map(|f| f[0][axis]).sum::<f32>() / n;
    let (x, z) = (centre(0), centre(2));
    for p in motion.frames.iter_mut().flatten() {
        *p = [(p[0] - x) * scale, (p[1] - floor) * scale, (p[2] - z) * scale];
    }

    let bytes = motion.encode();
    std::fs::write(output, &bytes)?;
    println!("{} joints, {:.1} s, {} steps, {} kB", motion.parents.len(), motion.duration(), motion.steps.len(), bytes.len() / 1024);
    Ok(())
}
