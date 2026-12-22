use glimmerbeat::audio_control::{AudioControl, AudioStatus};
use glimmerbeat_audio::{AudioError, AudioFormat, AudioSource, SourceEvent, SourceKind};
use std::{cell::RefCell, rc::Rc};

const DT: f32 = 1.0 / 60.0;

#[derive(Default)]
struct World {
    opened: Vec<SourceKind>,
    fail: bool,
    rate: u32,
    lose: bool,
    stall: bool,
}

struct Fake {
    world: Rc<RefCell<World>>,
    rate: u32,
    n: usize,
}

impl AudioSource for Fake {
    fn format(&self) -> AudioFormat {
        AudioFormat { sample_rate: self.rate, channels: 2 }
    }
    fn read(&mut self, out: &mut Vec<f32>) {
        if self.world.borrow().stall {
            return;
        }
        for _ in 0..self.rate / 60 {
            let t = self.n as f32 / self.rate as f32;
            out.push(0.5 * (std::f32::consts::TAU * 60.0 * t).sin());
            self.n += 1;
        }
    }
    fn poll_event(&mut self) -> Option<SourceEvent> {
        std::mem::take(&mut self.world.borrow_mut().lose).then(|| SourceEvent::Lost("gone".into()))
    }
}

fn setup(fail: bool) -> (AudioControl, Rc<RefCell<World>>) {
    let world = Rc::new(RefCell::new(World { fail, rate: 48_000, ..Default::default() }));
    let w = world.clone();
    let control = AudioControl::new(Box::new(move |kind| {
        let mut state = w.borrow_mut();
        state.opened.push(kind);
        if state.fail {
            return Err(AudioError("no".into()));
        }
        Ok(Box::new(Fake { world: w.clone(), rate: state.rate, n: 0 }) as Box<dyn AudioSource>)
    }));
    (control, world)
}

#[test]
fn starts_with_system() {
    let (_control, world) = setup(false);
    assert_eq!(world.borrow().opened, [SourceKind::System]);
}

#[test]
fn retries_every_two_seconds() {
    let (mut control, world) = setup(false);
    world.borrow_mut().lose = true;
    control.tick(0.0, DT);
    assert_eq!(control.status(), AudioStatus::Retrying(SourceKind::System));
    control.tick(1.9, DT);
    assert_eq!(world.borrow().opened.len(), 1);
    control.tick(2.0, DT);
    assert_eq!(world.borrow().opened.len(), 2);
    assert_eq!(control.status(), AudioStatus::Running(SourceKind::System));
}

#[test]
fn never_opens_microphone_alone() {
    let (mut control, world) = setup(true);
    for i in 0..3600 {
        control.tick(i as f64 / 60.0, DT);
    }
    let opened = &world.borrow().opened;
    assert!(opened.len() > 20 && opened.iter().all(|&k| k == SourceKind::System), "{opened:?}");
    assert!(matches!(control.status(), AudioStatus::Failed { kind: SourceKind::System, .. }));
}

#[test]
fn select_microphone_opens_it() {
    let (mut control, world) = setup(false);
    control.select(SourceKind::Microphone);
    assert_eq!(world.borrow().opened.last(), Some(&SourceKind::Microphone));
    assert_eq!(control.status(), AudioStatus::Running(SourceKind::Microphone));
}

#[test]
fn format_change_resets_analysis() {
    let (mut control, world) = setup(false);
    world.borrow_mut().rate = 44_100;
    control.select(SourceKind::System);
    let mut last = Default::default();
    for i in 0..120 {
        last = control.tick(i as f64 / 60.0, DT);
    }
    assert!(last.bass > 0.5 && last.mid < 0.1, "{last:?}");
}

#[test]
fn no_audio_means_silence() {
    let (mut control, _world) = setup(true);
    assert!(control.tick(0.0, DT).silent);
}

#[test]
fn stalled_source_fades_to_silence() {
    let (mut control, world) = setup(false);
    for i in 0..60 {
        control.tick(i as f64 / 60.0, DT);
    }
    world.borrow_mut().stall = true;
    let mut last = Default::default();
    for i in 60..180 {
        last = control.tick(i as f64 / 60.0, DT);
    }
    assert!(last.silent && last.bass == 0.0, "{last:?}");
}
