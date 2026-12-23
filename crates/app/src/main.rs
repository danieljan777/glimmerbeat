use glimmerbeat::{
    audio_control::AudioControl,
    gpu::Gpu,
    i18n::Language,
    inhibit::Inhibitor,
    overlay::Overlay,
    pacing::control_flow,
    settings::Settings,
    ui::{Action, BarVisibility, SlowHint, Ui, key_action},
};
use glimmerbeat_analysis::FeatureDelay;
use glimmerbeat_effects::{Effect, EffectId, Quality, abyss::Abyss, post::PostChain, sky::NightSky, stardust::Stardust};
use glimmerbeat_effects::{fireflies::Fireflies, fireworks::Fireworks, ripples::Ripples, sprites::SpriteEffect};
use glimmerbeat_effects::{kaleidoscope::Kaleidoscope, maze::MazeRun, tunnel::Tunnel};
use std::{path::PathBuf, process::ExitCode, sync::Arc, time::Duration, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Fullscreen, Window, WindowId},
};

/// `--stats`: one line per second.
#[derive(Default)]
struct Stats {
    frames: Vec<f32>,
    elapsed: f32,
    worst_age: f64,
}

impl Stats {
    fn add(&mut self, frame: f32, age: f64) {
        self.frames.push(frame);
        self.elapsed += frame;
        self.worst_age = self.worst_age.max(age);
        if self.elapsed >= 1.0 {
            self.frames.sort_unstable_by(f32::total_cmp);
            let p95 = self.frames[(self.frames.len() - 1) * 95 / 100];
            println!(
                "{:.0} fps, p95 frame {:.1} ms, oldest sample {:.0} ms",
                self.frames.len() as f32 / self.elapsed,
                p95 * 1000.0,
                self.worst_age * 1000.0
            );
            *self = Self::default();
        }
    }
}

struct Running {
    window: Arc<Window>,
    gpu: Gpu,
    /// In the order of their keys; the Abyss first. The dancer is missing
    /// if it could not be loaded.
    effects: Vec<Box<dyn Effect>>,
    post: PostChain,
    audio: AudioControl,
    delay: FeatureDelay,
    started: Instant,
    last: Instant,
    overlay: Overlay,
    ui: Ui,
    bar: BarVisibility,
    hint: SlowHint,
    inhibitor: Inhibitor,
    settings: Settings,
    settings_path: Option<PathBuf>,
    /// Changed settings waiting for the sliders to stop moving.
    unsaved: Option<Instant>,
    cursor_visible: bool,
}

impl Running {
    fn draw(&mut self, stats: Option<&mut Stats>) {
        let size = [self.gpu.config.width, self.gpu.config.height];
        let Some(frame) = self.gpu.frame() else {
            // Hidden or being repaired: do not spin the processor.
            std::thread::sleep(Duration::from_millis(16));
            return;
        };
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let seconds = now.duration_since(self.started).as_secs_f64();
        let features = self.audio.tick(seconds, dt);
        self.delay.push(seconds, features);
        let delayed = self.delay.sample(seconds, f64::from(self.settings.delay_ms) / 1000.0);
        let features = self.settings.apply(delayed);
        let chosen = self.effects.iter().position(|e| e.id() == self.settings.effect).unwrap_or(0);
        let effect = &mut self.effects[chosen];
        effect.update(&features, dt);
        self.ui.slow_hint |= self.hint.update(dt, self.settings.quality);

        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        effect.render(&self.gpu.queue, &mut encoder, self.post.scene_view(), size);
        self.post.render(&self.gpu.queue, &mut encoder, &view, dt);

        self.ui.bar_visible = self.bar.is_visible(seconds, self.ui.busy);
        if self.cursor_visible != self.ui.bar_visible {
            self.cursor_visible = self.ui.bar_visible;
            self.window.set_cursor_visible(self.cursor_visible);
        }
        let status = self.audio.status();
        let quality = self.settings.quality;
        let actions = self.overlay.draw(&self.gpu, &mut encoder, &view, |ctx| {
            self.ui.show(ctx, &mut self.settings, &status)
        });
        if quality != self.settings.quality {
            self.post.set_quality(&self.gpu.device, self.settings.quality);
            for effect in &mut self.effects {
                effect.set_quality(&self.gpu.device, self.settings.quality);
            }
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        if let Some(stats) = stats {
            let age = self.audio.sample_age(self.started.elapsed().as_secs_f64());
            stats.add(dt, age);
        }
        self.gpu.queue.present(frame);

        for action in actions {
            self.apply(action);
        }
        if self.unsaved.is_some_and(|since| since.elapsed() > Duration::from_millis(500)) {
            self.save();
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::SelectSource(kind) => self.audio.select(kind),
            Action::ToggleFullscreen => self.set_fullscreen(self.window.fullscreen().is_none()),
            Action::LeaveFullscreen => self.set_fullscreen(false),
            Action::SelectEffect(effect) => {
                if self.ui.available.contains(&effect) && effect != self.settings.effect {
                    self.settings.effect = effect;
                    self.unsaved = Some(Instant::now());
                }
            }
            Action::SettingsChanged => self.unsaved = Some(Instant::now()),
        }
    }

    fn set_fullscreen(&mut self, on: bool) {
        self.window.set_fullscreen(on.then(|| Fullscreen::Borderless(None)));
        self.inhibitor.set(on);
    }

    fn save(&mut self) {
        if self.unsaved.take().is_none() {
            return;
        }
        if let Some(path) = &self.settings_path
            && let Err(error) = self.settings.save(path)
        {
            eprintln!("Glimmerbeat: cannot save settings: {error}");
        }
    }
}

/// Every effect that loads, in the order of their keys.
fn effects(device: &wgpu::Device, seed: u64, quality: Quality) -> Vec<Box<dyn Effect>> {
    let mut effects: Vec<Box<dyn Effect>> = vec![
        Box::new(Abyss::new(device, seed)),
        Box::new(SpriteEffect::new(device, EffectId::Fireflies, Fireflies::new(seed, quality))),
        Box::new(SpriteEffect::new(device, EffectId::Fireworks, Fireworks::new(seed, quality))),
        Box::new(NightSky::new(device, seed, quality)),
    ];
    match Stardust::new(device, seed, quality) {
        Ok(dancer) => effects.push(Box::new(dancer)),
        Err(error) => eprintln!("Glimmerbeat: no dancer: {error}"),
    }
    effects.push(Box::new(SpriteEffect::new(device, EffectId::Ripples, Ripples::new(seed, quality))));
    effects.push(Box::new(SpriteEffect::new(device, EffectId::Tunnel, Tunnel::new(seed, quality))));
    effects.push(Box::new(SpriteEffect::new(device, EffectId::Kaleidoscope, Kaleidoscope::new(seed, quality))));
    effects.push(Box::new(MazeRun::new(device, seed, quality)));
    effects
}

#[derive(Default)]
struct App {
    running: Option<Running>,
    stats: Option<Stats>,
    failed: bool,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Glimmerbeat")
            .with_inner_size(LogicalSize::new(1280, 720));
        let started = event_loop
            .create_window(attributes)
            .map_err(|e| e.to_string())
            .and_then(|window| {
                let window = Arc::new(window);
                Gpu::new(window.clone()).map(|gpu| (window, gpu)).map_err(|e| e.to_string())
            });
        let (window, gpu) = match started {
            Ok(started) => started,
            Err(message) => {
                eprintln!("Glimmerbeat: {message}");
                self.failed = true;
                event_loop.exit();
                return;
            }
        };
        if self.stats.is_some() {
            println!("GPU: {}", gpu.adapter_name);
        }
        let size = [gpu.config.width, gpu.config.height];
        let settings_path = Settings::path();
        let settings = settings_path.as_deref().map(Settings::load).unwrap_or_default();
        let system_language = Language::from_locale(sys_locale::get_locale().as_deref());
        let seed = std::process::id().into();
        let effects = effects(&gpu.device, seed, settings.quality);
        let mut ui = Ui::new(system_language);
        ui.available = effects.iter().map(|e| e.id()).collect();
        self.running = Some(Running {
            effects,
            post: PostChain::new(&gpu.device, gpu.config.format, size, settings.quality),
            overlay: Overlay::new(&window, &gpu),
            ui,
            bar: BarVisibility::default(),
            hint: SlowHint::default(),
            inhibitor: Inhibitor::default(),
            settings,
            settings_path,
            unsaved: None,
            cursor_visible: true,
            audio: AudioControl::new(Box::new(glimmerbeat_audio::open)),
            delay: FeatureDelay::new(),
            started: Instant::now(),
            last: Instant::now(),
            window,
            gpu,
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(running) = &mut self.running else { return };
        let consumed = running.overlay.on_event(&running.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                running.save();
                event_loop.exit();
            }
            WindowEvent::CursorMoved { .. } => {
                running.bar.on_pointer_moved(running.started.elapsed().as_secs_f64());
            }
            WindowEvent::KeyboardInput { event, .. }
                if !consumed && !event.repeat && event.state == ElementState::Pressed =>
            {
                if let Some(action) = key_action(&event.logical_key) {
                    running.apply(action);
                }
            }
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    running.gpu.resize(size.width, size.height);
                    running.post.resize(&running.gpu.device, [size.width, size.height]);
                }
            }
            WindowEvent::RedrawRequested => running.draw(self.stats.as_mut()),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(running) = &self.running {
            event_loop.set_control_flow(control_flow(running.last.elapsed()));
            running.window.request_redraw();
        }
    }
}

fn main() -> ExitCode {
    let mut app = App {
        stats: std::env::args().any(|a| a == "--stats").then(Stats::default),
        ..Default::default()
    };
    let result = EventLoop::new().and_then(|event_loop| {
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.run_app(&mut app)
    });
    if let Err(error) = result {
        eprintln!("Glimmerbeat: {error}");
        return ExitCode::FAILURE;
    }
    if app.failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
