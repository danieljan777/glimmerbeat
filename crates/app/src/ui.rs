//! The bar that slides up with the mouse, shortcuts and messages.

use crate::audio_control::AudioStatus;
use crate::i18n::{Language, Text, tr};
use crate::settings::Settings;
use glimmerbeat_audio::SourceKind;
use glimmerbeat_effects::{EffectId, Quality};
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    SelectSource(SourceKind),
    ToggleFullscreen,
    LeaveFullscreen,
    SelectEffect(EffectId),
    SettingsChanged,
}

const HIDE_AFTER: f64 = 3.0;

#[derive(Default)]
pub struct BarVisibility {
    moved: Option<f64>,
}

impl BarVisibility {
    pub fn on_pointer_moved(&mut self, now: f64) {
        self.moved = Some(now);
    }

    /// `busy`: the pointer is over the bar or a menu is open.
    pub fn is_visible(&self, now: f64, busy: bool) -> bool {
        busy || self.moved.is_some_and(|at| now - at < HIDE_AFTER)
    }
}

pub fn key_action(key: &Key) -> Option<Action> {
    match key {
        Key::Named(NamedKey::Escape) => Some(Action::LeaveFullscreen),
        Key::Character(c) => match c.as_str() {
            "1" => Some(Action::SelectEffect(EffectId::Abyss)),
            "2" => Some(Action::SelectEffect(EffectId::Fireflies)),
            "3" => Some(Action::SelectEffect(EffectId::Fireworks)),
            "4" => Some(Action::SelectEffect(EffectId::NightSky)),
            "5" => Some(Action::SelectEffect(EffectId::Stardust)),
            "6" => Some(Action::SelectEffect(EffectId::Ripples)),
            "7" => Some(Action::SelectEffect(EffectId::Tunnel)),
            "8" => Some(Action::SelectEffect(EffectId::Kaleidoscope)),
            "9" => Some(Action::SelectEffect(EffectId::Maze)),
            "f" | "F" => Some(Action::ToggleFullscreen),
            _ => None,
        },
        _ => None,
    }
}

fn effect_name(effect: EffectId) -> Text {
    match effect {
        EffectId::Stardust => Text::Stardust,
        EffectId::NightSky => Text::NightSky,
        EffectId::Fireflies => Text::Fireflies,
        EffectId::Fireworks => Text::Fireworks,
        EffectId::Ripples => Text::Ripples,
        EffectId::Tunnel => Text::Tunnel,
        EffectId::Kaleidoscope => Text::Kaleidoscope,
        EffectId::Maze => Text::Maze,
        EffectId::Abyss => Text::Abyss,
    }
}

/// Notices a picture that stays slow, one second at a time.
#[derive(Default)]
pub struct SlowHint {
    elapsed: f32,
    frames: u32,
    slow_seconds: f32,
    fired: bool,
}

impl SlowHint {
    pub fn update(&mut self, frame_time: f32, quality: Quality) -> bool {
        // A gap this long means the window was hidden or asleep, not slow.
        if frame_time > 1.0 {
            (self.elapsed, self.frames, self.slow_seconds) = (0.0, 0, 0.0);
            return false;
        }
        self.elapsed += frame_time;
        self.frames += 1;
        if self.elapsed < 1.0 {
            return false;
        }
        let slow = self.elapsed / self.frames as f32 > 0.025;
        self.slow_seconds = if slow { self.slow_seconds + self.elapsed } else { 0.0 };
        (self.elapsed, self.frames) = (0.0, 0);
        let fire = !self.fired && self.slow_seconds >= 5.0 && quality != Quality::Low;
        self.fired |= fire;
        fire
    }
}

pub struct Ui {
    system_language: Language,
    pub bar_visible: bool,
    pub slow_hint: bool,
    /// Set while drawing: something is under the pointer or open.
    pub busy: bool,
    /// The effects that loaded, in the order of their keys.
    pub available: Vec<EffectId>,
    settings_open: bool,
}

impl Ui {
    pub fn new(system_language: Language) -> Self {
        Self { system_language, bar_visible: false, slow_hint: false, busy: false, available: Vec::new(), settings_open: false }
    }

    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, status: &AudioStatus) -> Vec<Action> {
        let mut actions = Vec::new();
        let lang = settings.language.unwrap_or(self.system_language);
        let t = |text| tr(lang, text);
        let before = settings.clone();

        self.messages(ctx, lang, status, &mut actions);
        if self.bar_visible {
            let source = match status {
                AudioStatus::Running(kind) | AudioStatus::Retrying(kind) | AudioStatus::Failed { kind, .. } => *kind,
            };
            egui::Area::new(egui::Id::unique("bar"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -12.0])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("effect")
                                .selected_text(t(effect_name(settings.effect)))
                                .show_ui(ui, |ui| {
                                    for &effect in &self.available {
                                        let chosen = effect == settings.effect;
                                        if ui.selectable_label(chosen, t(effect_name(effect))).clicked() {
                                            actions.push(Action::SelectEffect(effect));
                                        }
                                    }
                                });
                            ui.label(t(Text::Sound));
                            let name = |kind| match kind {
                                SourceKind::System => t(Text::System),
                                SourceKind::Microphone => t(Text::Microphone),
                            };
                            egui::ComboBox::from_id_salt("source").selected_text(name(source)).show_ui(ui, |ui| {
                                for kind in [SourceKind::System, SourceKind::Microphone] {
                                    if ui.selectable_label(kind == source, name(kind)).clicked() && kind != source {
                                        actions.push(Action::SelectSource(kind));
                                    }
                                }
                            });
                            ui.label(t(Text::Sensitivity));
                            ui.add(egui::Slider::new(&mut settings.sensitivity, 0.25..=4.0).logarithmic(true).show_value(false));
                            if ui.selectable_label(self.settings_open, t(Text::Settings)).clicked() {
                                self.settings_open = !self.settings_open;
                            }
                            if ui.button(t(Text::Fullscreen)).clicked() {
                                actions.push(Action::ToggleFullscreen);
                            }
                        });
                    });
                });
            if self.settings_open {
                self.settings_panel(ctx, lang, settings);
            }
        } else {
            self.settings_open = false;
        }

        if *settings != before {
            actions.push(Action::SettingsChanged);
        }
        self.busy = self.settings_open || ctx.is_pointer_over_egui() || ctx.any_popup_open();
        actions
    }

    fn settings_panel(&mut self, ctx: &egui::Context, lang: Language, settings: &mut Settings) {
        let t = |text| tr(lang, text);
        egui::Area::new(egui::Id::unique("settings"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -60.0])
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(t(Text::Delay));
                    ui.add(egui::Slider::new(&mut settings.delay_ms, 0..=500).suffix(" ms"));
                    ui.label(t(Text::Quality));
                    ui.horizontal(|ui| {
                        for (quality, text) in
                            [(Quality::Low, Text::Low), (Quality::Medium, Text::Medium), (Quality::High, Text::High)]
                        {
                            ui.selectable_value(&mut settings.quality, quality, t(text));
                        }
                    });
                    ui.label(t(Text::Language));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut settings.language, None, t(Text::Automatic));
                        ui.selectable_value(&mut settings.language, Some(Language::English), "English");
                        ui.selectable_value(&mut settings.language, Some(Language::Polish), "Polski");
                    });
                });
            });
    }

    /// These stay on screen after the bar has gone.
    fn messages(&mut self, ctx: &egui::Context, lang: Language, status: &AudioStatus, actions: &mut Vec<Action>) {
        let t = |text| tr(lang, text);
        let failed = match status {
            AudioStatus::Failed { kind, message } => Some((*kind, message.as_str())),
            _ => None,
        };
        if failed.is_none() && !self.slow_hint {
            return;
        }
        egui::Area::new(egui::Id::unique("messages"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 12.0])
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    if let Some((kind, message)) = failed {
                        let (title, button, other) = match kind {
                            SourceKind::System => (Text::CaptureFailed, Text::UseMicrophone, SourceKind::Microphone),
                            SourceKind::Microphone => (Text::MicrophoneFailed, Text::UseSystem, SourceKind::System),
                        };
                        ui.label(t(title));
                        ui.weak(message);
                        if ui.button(t(button)).clicked() {
                            actions.push(Action::SelectSource(other));
                        }
                    }
                    if self.slow_hint {
                        ui.label(t(Text::SlowHint));
                        if ui.button(t(Text::Close)).clicked() {
                            self.slow_hint = false;
                        }
                    }
                });
            });
    }
}
