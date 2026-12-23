use glimmerbeat::ui::{Action, BarVisibility, SlowHint, key_action};
use glimmerbeat_effects::{EffectId, Quality};
use winit::keyboard::{Key, NamedKey};

#[test]
fn bar_hides_after_three_seconds() {
    let mut bar = BarVisibility::default();
    assert!(!bar.is_visible(0.0, false), "hidden until the pointer moves");
    bar.on_pointer_moved(0.0);
    assert!(bar.is_visible(2.9, false));
    assert!(!bar.is_visible(3.1, false));
}

#[test]
fn bar_stays_while_busy() {
    let mut bar = BarVisibility::default();
    bar.on_pointer_moved(0.0);
    assert!(bar.is_visible(10.0, true));
}

#[test]
fn keys_map_to_actions() {
    let key = |s: &str| key_action(&Key::Character(s.into()));
    assert_eq!(key("1"), Some(Action::SelectEffect(EffectId::Abyss)));
    assert_eq!(key("f"), Some(Action::ToggleFullscreen));
    assert_eq!(key("F"), Some(Action::ToggleFullscreen));
    assert_eq!(key_action(&Key::Named(NamedKey::Escape)), Some(Action::LeaveFullscreen));
    assert_eq!(key("4"), Some(Action::SelectEffect(EffectId::NightSky)));
    assert_eq!(key("5"), Some(Action::SelectEffect(EffectId::Stardust)));
    assert_eq!(key("2"), Some(Action::SelectEffect(EffectId::Fireflies)));
    assert_eq!(key("3"), Some(Action::SelectEffect(EffectId::Fireworks)));
    assert_eq!(key("6"), Some(Action::SelectEffect(EffectId::Ripples)));
    assert_eq!(key("7"), Some(Action::SelectEffect(EffectId::Tunnel)));
    assert_eq!(key("8"), Some(Action::SelectEffect(EffectId::Kaleidoscope)));
    assert_eq!(key("9"), Some(Action::SelectEffect(EffectId::Maze)));
    assert_eq!(key("0"), None);
}

fn fired(hint: &mut SlowHint, frame: f32, seconds: f32, quality: Quality) -> usize {
    (0..(seconds / frame) as usize).filter(|_| hint.update(frame, quality)).count()
}

#[test]
fn slow_hint_fires_once() {
    let mut hint = SlowHint::default();
    assert_eq!(fired(&mut hint, 0.030, 4.0, Quality::Medium), 0);
    assert_eq!(fired(&mut hint, 0.030, 8.0, Quality::Medium), 1);
    assert_eq!(fired(&mut SlowHint::default(), 0.030, 20.0, Quality::Low), 0);
}

#[test]
fn single_hiccup_no_hint() {
    let mut hint = SlowHint::default();
    assert_eq!(fired(&mut hint, 0.016, 2.0, Quality::Medium), 0);
    assert!(!hint.update(0.5, Quality::Medium));
    assert_eq!(fired(&mut hint, 0.016, 10.0, Quality::Medium), 0);
}

#[test]
fn polish_letters_exist_in_the_font() {
    let ctx = egui::Context::default();
    ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
    let font = egui::FontId::proportional(14.0);
    for symbol in "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ".chars() {
        assert!(ctx.fonts_mut(|f| f.has_glyph(&font, symbol)), "{symbol}");
    }
}

#[test]
fn hidden_window_gap_is_not_slowness() {
    let mut hint = SlowHint::default();
    assert_eq!(fired(&mut hint, 0.016, 10.0, Quality::Medium), 0);
    assert!(!hint.update(60.0, Quality::Medium));
    assert_eq!(fired(&mut hint, 0.030, 8.0, Quality::Medium), 1, "real slowness is still reported");
}
