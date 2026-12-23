//! Terminal level meter. `--mic` listens to the microphone instead.

use glimmerbeat_analysis::Analyzer;
use glimmerbeat_audio::{SourceKind, open};
use std::{thread::sleep, time::Duration, time::Instant};

fn bar(value: f32) -> String {
    let n = (value.clamp(0.0, 1.0) * 12.0).round() as usize;
    format!("{}{}", "█".repeat(n), "·".repeat(12 - n))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mic = std::env::args().any(|a| a == "--mic");
    let kind = if mic { SourceKind::Microphone } else { SourceKind::System };
    let mut source = open(kind)?;
    let format = source.format();
    println!("{kind:?}: {} Hz, {} channels. Ctrl+C ends.", format.sample_rate, format.channels);
    let mut analyzer = Analyzer::new(format.sample_rate);
    let (mut mono, mut power, mut count, mut beat) = (Vec::new(), 0.0f32, 0usize, false);
    let mut last = Instant::now();
    loop {
        for _ in 0..6 {
            sleep(Duration::from_millis(16));
            mono.clear();
            source.read(&mut mono);
            power += mono.iter().map(|s| s * s).sum::<f32>();
            count += mono.len();
            analyzer.push(&mono);
            let now = Instant::now();
            let features = analyzer.update(now.duration_since(last).as_secs_f32());
            last = now;
            beat |= features.beat > 0.0;
            if let Some(event) = source.poll_event() {
                println!("{event:?}");
            }
        }
        let f = analyzer.update(0.0);
        let db = 10.0 * (power / count.max(1) as f32).max(1e-10).log10();
        let level = bar((db + 60.0) / 60.0);
        let mark = if beat { "●" } else { " " };
        println!("{level} {db:6.1} dB  bass {}  mid {}  high {}  {mark}  {:3.0} BPM", bar(f.bass), bar(f.mid), bar(f.high), f.tempo);
        (power, count, beat) = (0.0, 0, false);
    }
}
