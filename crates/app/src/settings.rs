//! What survives a restart. The choice of microphone deliberately does not.

use crate::i18n::Language;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::{EffectId, Quality};
use serde::{Deserialize, Serialize};
use std::{io, path::Path, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub sensitivity: f32,
    pub delay_ms: u32,
    pub quality: Quality,
    /// `None` follows the system.
    pub language: Option<Language>,
    pub effect: EffectId,
}

impl Default for Settings {
    fn default() -> Self {
        Self { sensitivity: 1.0, delay_ms: 0, quality: Quality::Medium, language: None, effect: EffectId::Abyss }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct File {
    sensitivity: f32,
    delay_ms: u32,
    quality: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<Language>,
    effect: String,
}

impl Default for File {
    fn default() -> Self {
        Settings::default().to_file()
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "glimmerbeat").map(|d| d.config_dir().join("settings.toml"))
    }

    fn to_file(&self) -> File {
        let quality = match self.quality {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
        };
        File {
            sensitivity: self.sensitivity,
            delay_ms: self.delay_ms,
            quality: quality.into(),
            language: self.language,
            effect: match self.effect {
                EffectId::Stardust => "stardust",
                EffectId::NightSky => "night-sky",
                EffectId::Fireflies => "fireflies",
                EffectId::Fireworks => "fireworks",
                EffectId::Ripples => "ripples",
                EffectId::Tunnel => "tunnel",
                EffectId::Kaleidoscope => "kaleidoscope",
                EffectId::Maze => "maze",
                EffectId::Abyss => "abyss",
            }
            .into(),
        }
    }

    /// A missing or damaged file means the defaults.
    pub fn load(path: &Path) -> Self {
        let file: File = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        let sensitivity = if file.sensitivity.is_finite() { file.sensitivity } else { 1.0 };
        Self {
            sensitivity: sensitivity.clamp(0.25, 4.0),
            delay_ms: file.delay_ms.min(500),
            quality: match file.quality.as_str() {
                "low" => Quality::Low,
                "high" => Quality::High,
                _ => Quality::Medium,
            },
            language: file.language,
            effect: match file.effect.as_str() {
                "stardust" => EffectId::Stardust,
                "night-sky" => EffectId::NightSky,
                "fireflies" => EffectId::Fireflies,
                "fireworks" => EffectId::Fireworks,
                "ripples" => EffectId::Ripples,
                "tunnel" => EffectId::Tunnel,
                "kaleidoscope" => EffectId::Kaleidoscope,
                "maze" => EffectId::Maze,
                _ => EffectId::Abyss,
            },
        }
    }

    /// Writes a temporary file and renames it, so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string(&self.to_file()).map_err(io::Error::other)?;
        let temporary = path.with_extension("toml.tmp");
        std::fs::write(&temporary, text)?;
        std::fs::rename(temporary, path)
    }

    pub fn apply(&self, features: AudioFeatures) -> AudioFeatures {
        let scale = |v: f32| (v * self.sensitivity).min(1.0);
        AudioFeatures {
            bass: scale(features.bass),
            mid: scale(features.mid),
            high: scale(features.high),
            loudness: scale(features.loudness),
            ..features
        }
    }
}
