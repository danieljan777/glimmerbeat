use glimmerbeat::i18n::Language;
use glimmerbeat::settings::Settings;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::{EffectId, Quality};
use std::path::PathBuf;

fn file(name: &str, content: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("glimmerbeat-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("nested").join("settings.toml");
    if let Some(content) = content {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
    }
    path
}

#[test]
fn round_trip() {
    let path = file("round", None);
    let settings = Settings {
        sensitivity: 2.5,
        delay_ms: 180,
        quality: Quality::High,
        language: Some(Language::Polish),
        effect: EffectId::Stardust,
    };
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path), settings);
}

#[test]
fn missing_file_gives_defaults() {
    let loaded = Settings::load(&file("missing", None));
    assert_eq!(loaded, Settings::default());
    assert_eq!((loaded.sensitivity, loaded.delay_ms, loaded.quality, loaded.language), (1.0, 0, Quality::Medium, None));
}

#[test]
fn corrupt_file_gives_defaults() {
    assert_eq!(Settings::load(&file("corrupt", Some("{{{"))), Settings::default());
}

#[test]
fn out_of_range_is_clamped() {
    let loaded = Settings::load(&file("range", Some("delay_ms = 99999\nsensitivity = -1.0\n")));
    assert_eq!((loaded.delay_ms, loaded.sensitivity), (500, 0.25));
    let loaded = Settings::load(&file("nan", Some("sensitivity = nan\n")));
    assert_eq!(loaded.sensitivity, 1.0);
}

#[test]
fn microphone_is_not_persisted() {
    let path = file("mic", None);
    Settings::default().save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap().to_lowercase();
    assert!(!text.contains("source") && !text.contains("microphone"), "{text}");
}

#[test]
fn locale_detection() {
    assert_eq!(Language::from_locale(Some("pl-PL")), Language::Polish);
    assert_eq!(Language::from_locale(Some("pl_PL.UTF-8")), Language::Polish);
    assert_eq!(Language::from_locale(Some("de-DE")), Language::English);
    assert_eq!(Language::from_locale(None), Language::English);
}

#[test]
fn sensitivity_scales_and_stays_within_one() {
    let settings = Settings { sensitivity: 2.0, ..Default::default() };
    let out = settings.apply(AudioFeatures { bass: 0.3, mid: 0.8, high: 0.1, loudness: 0.5, tone: 0.4, ..Default::default() });
    assert_eq!((out.bass, out.mid, out.high, out.loudness, out.tone), (0.6, 1.0, 0.2, 1.0, 0.4));
}

#[test]
fn unknown_effect_falls_back_to_abyss() {
    assert_eq!(Settings::default().effect, EffectId::Abyss);
    assert_eq!(Settings::load(&file("effect", Some("effect = \"stardust\""))).effect, EffectId::Stardust);
    assert_eq!(Settings::load(&file("noeffect", Some("effect = \"lava\""))).effect, EffectId::Abyss);
}

#[test]
fn night_sky_is_remembered() {
    assert_eq!(Settings::load(&file("sky", Some("effect = \"night-sky\""))).effect, EffectId::NightSky);
    let path = file("sky-saved", None);
    Settings { effect: EffectId::NightSky, ..Settings::default() }.save(&path).unwrap();
    assert_eq!(Settings::load(&path).effect, EffectId::NightSky);
}

#[test]
fn the_new_effects_are_remembered() {
    let effects = [("fireflies", EffectId::Fireflies), ("fireworks", EffectId::Fireworks), ("ripples", EffectId::Ripples), ("tunnel", EffectId::Tunnel), ("kaleidoscope", EffectId::Kaleidoscope), ("maze", EffectId::Maze)];
    for (name, effect) in effects {
        let written = format!("effect = \"{name}\"");
        assert_eq!(Settings::load(&file(name, Some(&written))).effect, effect);
        let path = file(&format!("{name}-saved"), None);
        Settings { effect, ..Settings::default() }.save(&path).unwrap();
        assert_eq!(Settings::load(&path).effect, effect);
    }
}
