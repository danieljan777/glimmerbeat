//! All visible text, in English and Polish.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    English,
    Polish,
}

impl Language {
    pub fn from_locale(locale: Option<&str>) -> Self {
        let primary = locale.and_then(|l| l.split(['-', '_', '.']).next());
        match primary {
            Some(code) if code.eq_ignore_ascii_case("pl") => Self::Polish,
            _ => Self::English,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Text {
    Abyss,
    Stardust,
    NightSky,
    Fireflies,
    Fireworks,
    Ripples,
    Tunnel,
    Kaleidoscope,
    Maze,
    Sound,
    System,
    Microphone,
    Sensitivity,
    Delay,
    Quality,
    Low,
    Medium,
    High,
    Language,
    Automatic,
    Settings,
    Fullscreen,
    CaptureFailed,
    MicrophoneFailed,
    UseMicrophone,
    UseSystem,
    SlowHint,
    Close,
}

pub fn tr(lang: self::Language, text: Text) -> &'static str {
    use self::Language::{English, Polish};
    let (english, polish) = match text {
        Text::Abyss => ("Abyss", "Otchłań"),
        Text::Stardust => ("Stardust", "Gwiezdny pył"),
        Text::NightSky => ("Night sky", "Nocne niebo"),
        Text::Fireflies => ("Fireflies", "Świetliki"),
        Text::Fireworks => ("Fireworks", "Fajerwerki"),
        Text::Ripples => ("Ripples", "Kręgi na wodzie"),
        Text::Tunnel => ("Tunnel", "Tunel"),
        Text::Kaleidoscope => ("Kaleidoscope", "Kalejdoskop"),
        Text::Maze => ("Maze", "Labirynt"),
        Text::Sound => ("Sound", "Dźwięk"),
        Text::System => ("system", "systemowy"),
        Text::Microphone => ("microphone", "mikrofon"),
        Text::Sensitivity => ("Sensitivity", "Czułość"),
        Text::Delay => ("Picture delay", "Opóźnienie obrazu"),
        Text::Quality => ("Quality", "Jakość"),
        Text::Low => ("low", "niska"),
        Text::Medium => ("medium", "średnia"),
        Text::High => ("high", "wysoka"),
        Text::Language => ("Language", "Język"),
        Text::Automatic => ("automatic", "automatyczny"),
        Text::Settings => ("Settings", "Ustawienia"),
        Text::Fullscreen => ("Full screen (F)", "Pełny ekran (F)"),
        Text::CaptureFailed => (
            "Cannot capture the computer's sound.",
            "Nie można przechwycić dźwięku komputera.",
        ),
        Text::MicrophoneFailed => ("Cannot open the microphone.", "Nie można otworzyć mikrofonu."),
        Text::UseMicrophone => ("Use microphone", "Użyj mikrofonu"),
        Text::UseSystem => ("Use system sound", "Użyj dźwięku systemowego"),
        Text::SlowHint => (
            "The picture is slow. A lower quality may help (Settings).",
            "Obraz się zacina. Pomóc może niższa jakość (Ustawienia).",
        ),
        Text::Close => ("Close", "Zamknij"),
    };
    match lang {
        English => english,
        Polish => polish,
    }
}
