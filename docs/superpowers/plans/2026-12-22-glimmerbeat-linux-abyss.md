# Glimmerbeat, etapy 1–2 (Linux + Abyss): plan wykonania

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Działający na Linuxie program, który przechwytuje dźwięk systemowy i rysuje w jego rytm efekt Abyss (Otchłań), z paskiem sterowania i ustawieniami.

**Architecture:** Wątek dźwięku (`cpal`/PipeWire) kopiuje próbki do bufora kołowego. Wątek rysowania w każdej klatce liczy z nich `AudioFeatures`, aktualizuje stan efektu na CPU i rysuje go przez `wgpu` do tekstury HDR. Wspólna obróbka dodaje poświatę i ogranicza błyski, a na wierzchu rysuje się pasek `egui`.

**Tech Stack:** Rust 2024, `cpal` 0.18.2 (feature `pipewire`), `rtrb` 0.4, `realfft` 3.5, `wgpu` 30.0, `winit` 0.30, `egui`/`egui-wgpu`/`egui-winit` 0.38, `serde` + `toml`, `directories`, `sys-locale`, `zbus`.

**Spec:** `docs/superpowers/specs/2026-12-22-glimmerbeat-design.md`

## Global Constraints

- `wgpu` 30 i `winit` 0.30, bo wymaga ich `egui` 0.38. Nie podnosić osobno.
- Kod, komentarze i commity po angielsku; teksty interfejsu po angielsku i polsku.
- Kod zależny od systemu tylko w `crates/audio` i warstwie startowej `crates/app`.
- Aplikacja nigdy sama nie otwiera mikrofonu.
- Callback dźwięku: bez alokacji, blokad i obliczeń.
- Dźwięk tylko w pamięci: bez zapisu na dysk i wysyłania.
- 60 kl./s w 1920×1080 na zintegrowanej karcie graficznej przy średniej jakości; próbka → obraz poniżej 60 ms przy opóźnieniu 0.
- Ograniczenia błysków nie da się wyłączyć.
- Commity z adresem `noreply` GitHuba, ustawionym tylko w tym repozytorium. Żadnego push ani tworzenia repozytorium na GitHubie w tym planie.
- Jedno zadanie naraz. Po każdym: komenda testowa, oczekiwany wynik i wycofanie przez `git revert <commit>`.

## Review Focus

1. Ostatnio używano mikrofonu, a program startuje ponownie → startuje z dźwiękiem systemowym (test w zadaniu 8).
2. Komputer wraca z uśpienia lub okno było zasłonięte → efekt płynie dalej, bez setek pierścieni naraz (test w zadaniu 4).
3. Okno zmniejszone do zera lub kilku pikseli → brak awarii (test w zadaniu 6).
4. Dźwięk 44,1 kHz, 16 kHz, mono lub 5.1 → pasma nadal we właściwych częstotliwościach (testy w zadaniach 1 i 2).
5. Uszkodzone próbki (NaN, nieskończoność) → cechy pozostają skończone, w zakresie 0..1 (test w zadaniu 2).

## Pliki

```
Cargo.toml                         workspace i wspólne wersje
crates/audio/src/lib.rs            AudioSource, SourceKind, downmix
crates/audio/src/system.rs         implementacja na cpal
crates/audio/examples/levels.rs    diagnostyka w terminalu
crates/analysis/src/lib.rs         AudioFeatures, Analyzer
crates/analysis/src/onset.rs       uderzenia i skoki głośności
crates/analysis/src/delay.rs       kolejka opóźniająca obraz
crates/effects/src/lib.rs          Effect, EffectId, Quality
crates/effects/src/abyss/state.rs  ruch spirali, czysty CPU
crates/effects/src/abyss/mod.rs    rysowanie; obok abyss.wgsl
crates/effects/src/post/mod.rs     bloom, tonemapping, ogranicznik błysków; obok *.wgsl
crates/effects/tests/              testy rysowania poza ekranem
crates/app/src/main.rs             start, argumenty, pętla winit
crates/app/src/gpu.rs              urządzenie, powierzchnia, Vulkan → OpenGL
crates/app/src/audio_control.rs    wybór źródła i ponawianie
crates/app/src/settings.rs         ustawienia
crates/app/src/i18n.rs             teksty EN/PL
crates/app/src/ui.rs               pasek i komunikaty
crates/app/src/inhibit.rs          wstrzymanie wygaszania
```

---

### Task 1: Przechwytywanie dźwięku i diagnostyka w terminalu

**Files:** Create: `Cargo.toml`, `.gitignore`, `crates/audio/*`

**Interfaces:**
- Produces:
  - `enum SourceKind { System, Microphone }`
  - `struct AudioFormat { sample_rate: u32, channels: u16 }`
  - `enum SourceEvent { Rerouted, Lost(String) }`
  - `trait AudioSource { fn format(&self) -> AudioFormat; fn read(&mut self, out: &mut Vec<f32>); fn poll_event(&mut self) -> Option<SourceEvent>; }`, gdzie `read` dopisuje wszystkie zaległe próbki już jako mono
  - `fn open(kind: SourceKind) -> Result<Box<dyn AudioSource>, AudioError>`
  - `fn downmix(interleaved: &[f32], channels: u16, out: &mut Vec<f32>)`: średnia kanałów

- [ ] **Step 1: Pakiety systemowe.** Wykonuje użytkownik, bo potrzebne jest hasło:

```bash
sudo apt install libasound2-dev libpipewire-0.3-dev libclang-dev
```

Sprawdzenie: `pkg-config --modversion libpipewire-0.3` wypisuje numer wersji. Wycofanie: `sudo apt remove` tych pakietów, które apt pokazał jako nowe.

- [ ] **Step 2:** `git init`, a potem lokalnie w repozytorium `git config user.name danieljan777` i `git config user.email 202496120+danieljan777@users.noreply.github.com`. Workspace z crate'em `glimmerbeat-audio`, `.gitignore` z `/target`.
- [ ] **Step 3: Testy, które mają nie przejść**

```rust
#[test] fn downmix_averages_stereo()    { /* [1.0, 0.0, 0.5, 0.5], 2 -> [0.5, 0.5] */ }
#[test] fn downmix_keeps_mono()         { /* [0.1, 0.2], 1 -> [0.1, 0.2] */ }
#[test] fn downmix_handles_5_1()        { /* sześć próbek 0.6, 6 -> [0.6] */ }
#[test] fn downmix_ignores_partial_frame() { /* [1.0, 1.0, 1.0], 2 -> [1.0] */ }
```

- [ ] **Step 4:** `cargo test -p glimmerbeat-audio` → błąd kompilacji, brak `downmix`.
- [ ] **Step 5:** Zaimplementuj `downmix` i `open`. `System` to host `HostId::PipeWire`, `default_output_device()` i na nim `build_input_stream`: `cpal` ustawia wtedy `stream.capture.sink` i podąża za domyślnym wyjściem. `Microphone` to `default_input_device()`. Format próbek F32, bufor `rtrb` na 1 s; callback tylko przepisuje próbki, a gdy brak miejsca, porzuca nadmiar. `ErrorKind::DeviceChanged` → `Rerouted`; inne błędy kończące strumień → `Lost`.
- [ ] **Step 6:** Przykład `levels`: co 100 ms jedna linia z nazwą źródła, formatem i słupkiem RMS w dB. Domyślnie `System`; mikrofon tylko z argumentem `--mic`.
- [ ] **Step 7:** `cargo test -p glimmerbeat-audio` → 4 testy przechodzą.
- [ ] **Step 8: Próba na żywo.** `cargo run -p glimmerbeat-audio --example levels` przy grającej muzyce:
  - słupek rusza się z muzyką, a po pauzie opada,
  - `wpctl status` nie pokazuje aplikacji przy mikrofonie, a brzmienie słuchawek się nie zmienia,
  - po przełączeniu wyjścia na HDMI i z powrotem słupek nadal działa.

  Jeśli któryś punkt zawiedzie, **zatrzymaj plan** i wróć do użytkownika: na tym założeniu stoi cały projekt.
- [ ] **Step 9: Commit** `feat(audio): capture system output via PipeWire`

---

### Task 2: Pasma, głośność, brzmienie i cisza

**Files:** Create: `crates/analysis/src/lib.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Default)] struct AudioFeatures { bass, mid, high, loudness, tone, beat, surge: f32, silent: bool }`
  - `Analyzer::new(sample_rate: u32) -> Analyzer`
  - `Analyzer::push(&mut self, mono: &[f32])`
  - `Analyzer::update(&mut self, dt: f32) -> AudioFeatures`; w tym zadaniu `beat` i `surge` są równe 0

Okno Hanna 2048 próbek z najnowszych danych. Pasma: 20–150, 150–4000, 4000–16000 Hz, przycięte do połowy częstotliwości próbkowania. Wspólne wzmocnienie z maksimum ostatnich ok. 10 s, zamrożone poniżej −60 dBFS. `silent` po 0,5 s poniżej progu. Próbki nieskończone lub NaN zamieniane na 0.

- [ ] **Step 1: Testy, które mają nie przejść.** Pomocnik `run(signal, rate, seconds)` podaje sygnał porcjami po 1/60 s i zwraca ostatnie cechy.

```rust
#[test] fn tone_60hz_is_bass()      { /* bass > 0.5, mid < 0.1, high < 0.1 */ }
#[test] fn tone_1khz_is_mid()       { /* mid największe, bass < 0.1, high < 0.1 */ }
#[test] fn tone_8khz_is_high()      { /* high największe, bass < 0.1, mid < 0.1 */ }
#[test] fn bands_hold_at_44100()    { /* te same trzy wyniki przy 44100 Hz */ }
#[test] fn rate_16000_does_not_panic() { /* ton 60 Hz nadal w basie */ }
#[test] fn quiet_and_loud_match()   { /* 60 Hz o amplitudzie 0.05 i 0.8 po 10 s: różnica bass < 0.1 */ }
#[test] fn silence_is_silent()      { /* zera przez 1 s: silent == true, wszystko 0 */ }
#[test] fn noise_floor_not_amplified() { /* szum 0.0003 przez 15 s: silent == true, loudness < 0.05 */ }
#[test] fn tone_rises_with_pitch()  { /* tone(200 Hz) < tone(5 kHz) */ }
#[test] fn bad_samples_stay_finite(){ /* NaN i INFINITY w wejściu: każde pole skończone i w 0..=1 */ }
#[test] fn decay_is_time_based()    { /* 0.5 s ciszy po tonie: bass przy 30 i 120 kl./s różni się < 0.05 */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat-analysis` → błąd kompilacji.
- [ ] **Step 3:** Zaimplementuj `Analyzer` (`realfft`, bufory przydzielone raz w `new`).
- [ ] **Step 4:** Ten sam test → 11 przechodzi.
- [ ] **Step 5: Commit** `feat(analysis): frequency bands with automatic gain`

---

### Task 3: Uderzenia, skoki głośności i opóźnienie obrazu

**Files:** Create: `crates/analysis/src/onset.rs`, `crates/analysis/src/delay.rs`; Modify: `crates/analysis/src/lib.rs`

**Interfaces:**
- Consumes: `Analyzer`, `AudioFeatures` z zadania 2
- Produces:
  - `Analyzer::update` wypełnia `beat` i `surge`
  - `FeatureDelay::new()`, `push(&mut self, now: f64, f: AudioFeatures)`, `sample(&mut self, now: f64, delay: f64) -> AudioFeatures`

`beat`: spectral flux w paśmie basu ponad medianę z ostatniej 1 s, minimalny odstęp 120 ms. `surge`: średnia głośność z 0,5 s wyraźnie większa niż z poprzednich 4 s, najwyżej raz na 4 s. `sample` zwraca najnowsze cechy starsze niż `delay`, a z pominiętych klatek przenosi największe `beat` i `surge`, żeby żadne uderzenie nie zginęło.

- [ ] **Step 1: Testy, które mają nie przejść**

```rust
#[test] fn metronome_120_bpm()       { /* 10 s stuknięć 60 Hz co 0.5 s: po 2 s rozgrzewki każde wykryte w ±50 ms, bez dodatkowych */ }
#[test] fn steady_tone_has_no_beats(){ /* ton 60 Hz: po 1 s brak uderzeń */ }
#[test] fn silence_has_no_beats()    { /* 5 s zer: beat zawsze 0 */ }
#[test] fn beats_respect_min_gap()   { /* stuknięcia co 60 ms: odstępy wykryć >= 120 ms */ }
#[test] fn chorus_triggers_one_surge() { /* 6 s szumu 0.1, potem 6 s 0.6: dokładnie jeden surge, do 1 s po zmianie */ }
#[test] fn delay_zero_returns_latest() { /* sample(now, 0.0) == ostatnio podane */ }
#[test] fn delay_shifts_in_time()    { /* beat w t=1.0, delay 0.2: pojawia się przy pierwszym sample z now >= 1.2 */ }
#[test] fn delay_keeps_skipped_beats() { /* beat w środkowej z trzech pominiętych klatek jest zwrócony dokładnie raz */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat-analysis` → nowe testy nie przechodzą.
- [ ] **Step 3:** Zaimplementuj `onset.rs` i `delay.rs`.
- [ ] **Step 4:** Ten sam test → 19 przechodzi.
- [ ] **Step 5:** Rozszerz `levels` o słupki bas/środek/wysokie i znak `●` przy uderzeniu. Uruchom przy muzyce z wyraźną perkusją: znak zgadza się ze słyszanym rytmem.
- [ ] **Step 6: Commit** `feat(analysis): detect beats and loudness surges`

---

### Task 4: Ruch spirali Abyss

**Files:** Create: `crates/effects/src/lib.rs`, `crates/effects/src/abyss/state.rs`

**Interfaces:**
- Consumes: `AudioFeatures`
- Produces:
  - `struct Ring { age: f32, bass: f32, mid: f32, high: f32, hue: f32, quiet: bool, phase: f32, seed: f32 }`
  - `AbyssState::new(seed: u64)`, `update(&mut self, f: &AudioFeatures, dt: f32)`, `rings(&self) -> &[Ring]`, `rotation(&self) -> f32`, `direction(&self) -> f32` (±1), `pinch(&self) -> f32` (0..1)

Wartości z zaakceptowanego podglądu: nowy pierścień co 0,11 s, życie 9 s, obrót 0,22 rad/s, `pinch` gaśnie jak `exp(-3t)`, uderzenie podnosi go co najmniej do 0,35, `surge` do 1. Kierunek zmienia się przy `surge`, najwyżej raz na 8 s, łagodnie przez ok. 1 s. `hue` podąża za `tone` ze stałą czasową ok. 4 s. `dt` przycięte do 0,1 s.

- [ ] **Step 1: Testy, które mają nie przejść**

```rust
#[test] fn ring_count_is_stable()     { /* 20 s przy 60 kl./s: 80..=83 pierścienie */ }
#[test] fn ring_remembers_birth()     { /* bass 1.0 przez 1 s, potem 0.0: pierścienie sprzed zmiany zachowują bass 1.0 */ }
#[test] fn silence_makes_quiet_rings(){ /* silent == true: nowe pierścienie mają quiet == true */ }
#[test] fn beat_pinches_and_relaxes() { /* po beat pinch >= 0.35, po 2 s < 0.05 */ }
#[test] fn surge_reverses_direction() { /* znak direction zmieniony po 1.5 s */ }
#[test] fn reversal_has_cooldown()    { /* surge w t=0 i t=5: jedna zmiana; kolejny w t=9: druga */ }
#[test] fn long_pause_no_burst()      { /* update z dt = 3600.0: przybywa najwyżej 1 pierścień */ }
#[test] fn same_seed_same_result()    { /* dwa stany, to samo ziarno i wejście: identyczne pierścienie */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat-effects` → błąd kompilacji.
- [ ] **Step 3:** Zaimplementuj `AbyssState`.
- [ ] **Step 4:** Ten sam test → 8 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): abyss spiral motion`

---

### Task 5: Rysowanie Abyss na karcie graficznej

**Files:** Create: `crates/effects/src/abyss/mod.rs`, `abyss.wgsl`, `crates/effects/tests/render.rs`; Modify: `crates/effects/src/lib.rs`

**Interfaces:**
- Consumes: `AbyssState`
- Produces:
  - `const SCENE_FORMAT: wgpu::TextureFormat = Rgba16Float`
  - `enum EffectId { Abyss, Fireflies, Fireworks, Aurora }`, `enum Quality { Low, Medium, High }`
  - `trait Effect { fn id(&self) -> EffectId; fn update(&mut self, f: &AudioFeatures, dt: f32); fn render(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: [u32; 2]); }`
  - `Abyss::new(device: &wgpu::Device, seed: u64) -> Abyss`

Każdy pierścień to jedna instancja: triangle strip o 84 odcinkach, liczony w vertex shaderze. Geometria jak w podglądzie:

```
z = exp(-0.48 * age)                          kąt = rotation + 0.62 * age * direction
R = 1.05 * połowa przekątnej ekranu           promień = R * z * (1 - 0.09 * pinch * (1 - z))
siedmiokąt: poly = cos(π/7) / cos((t mod 2π/7) - π/7)
fala: 1 + 0.11 * mid * sin(14t + 3 * phase)   grubość = max(0.5, (1 + 7 * bass²) * z) px
jasność: (quiet ? 0.12 : 0.28 + 0.6 * bass) * min(1, 4 * age) * min(1, promień / 60)
```

Iskry: 6 na pierścień, gdy `high` > 0,25, jako osobne instancje. Mieszanie addytywne, krawędzie wygładzane w shaderze, tło `#05040a`. Grubości skalowane wysokością ekranu względem 1080.

- [ ] **Step 1: Testy, które mają nie przejść.** Pomocnik rysuje do tekstury 640×360 i odczytuje piksele. Gdy nie ma żadnego adaptera, test kończy się błędem, a nie cichym pominięciem.

```rust
#[test] fn abyss_draws_something()    { /* po 5 s z bass 0.8: ponad 1% pikseli jaśniejszych od tła */ }
#[test] fn loud_is_brighter_than_silent() { /* średnia jasność przy bass 1.0 >= 2x przy silent */ }
#[test] fn no_invalid_pixels()        { /* brak NaN i nieskończoności */ }
#[test] fn render_is_repeatable()     { /* to samo ziarno i wejście: identyczne piksele */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test render` → błąd kompilacji.
- [ ] **Step 3:** Zaimplementuj cechę `Effect`, `Abyss` i shader.
- [ ] **Step 4:** Ten sam test → 4 przechodzą.
- [ ] **Step 5:** Przykład `snapshot` zapisuje PNG 1920×1080 do `target/abyss.png`. Porównaj z podglądem i pokaż użytkownikowi.
- [ ] **Step 6: Commit** `feat(effects): render abyss with wgpu`

---

### Task 6: Poświata i ochrona przed błyskami

**Files:** Create: `crates/effects/src/post/mod.rs`, `bloom.wgsl`, `limit.wgsl`, `crates/effects/tests/post.rs`

**Interfaces:**
- Consumes: `SCENE_FORMAT`, `Quality`
- Produces:
  - `PostChain::new(device: &wgpu::Device, output: wgpu::TextureFormat, size: [u32; 2], quality: Quality)`
  - `resize(&mut self, device, size: [u32; 2])`, `set_quality(&mut self, device, quality: Quality)`
  - `scene_view(&self) -> &wgpu::TextureView`
  - `render(&mut self, queue, encoder, output: &wgpu::TextureView, dt: f32)`

Kolejność: scena → bloom → tonemapping → średnia jasność → ogranicznik → ekran. Bloom od połowy rozdzielczości: 3, 4 lub 5 poziomów dla Low/Medium/High.

Ogranicznik działa w całości na GPU. Średnia luminancja liniowa powstaje przez zmniejszanie obrazu do 1×1, a poprzednia średnia wyjściowa jest pamiętana w teksturze 1×1:

```
dozwolona = poprzednia_wyjściowa + 0.2 * dt
wzmocnienie = min(1, dozwolona / max(średnia, 1e-4))
```

Dlaczego 0,2 na sekundę: WCAG uznaje za błysk zmianę o co najmniej 10% jasności i dopuszcza najwyżej 3 błyski na sekundę. Przy tym limicie wzrost o 10% trwa 0,5 s, więc mogą być najwyżej 2 na sekundę. Ściemnianie nie wymaga ograniczania.

- [ ] **Step 1: Testy, które mają nie przejść**

```rust
#[test] fn strobe_is_limited()       { /* scena biała/czarna na zmianę 10 razy/s przez 3 s: średnia wyjściowa nigdy nie rośnie szybciej niż 0.21/s */ }
#[test] fn steady_scene_unchanged()  { /* stała scena 0.2: po 3 s obraz z ogranicznikiem == bez niego, ±1% */ }
#[test] fn bloom_spreads_light()     { /* jeden jasny punkt: piksele 8 px obok jaśniejsze od tła */ }
#[test] fn tiny_sizes_do_not_panic() { /* [0,0], [1,1], [3,2], [5000,4]: resize i render bez błędu; zero traktowane jak 1 */ }
#[test] fn quality_switch_works()    { /* Low, High, Medium po kolei: render bez błędów walidacji */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test post` → błąd kompilacji.
- [ ] **Step 3:** Zaimplementuj `PostChain`. Bez publicznej możliwości wyłączenia ogranicznika.
- [ ] **Step 4:** Ten sam test → 5 przechodzi. `snapshot` używa teraz `PostChain`.
- [ ] **Step 5: Commit** `feat(effects): bloom and flash limiter`

---

### Task 7: Okno z żywą Otchłanią

**Files:** Create: `crates/app/src/main.rs`, `gpu.rs`, `audio_control.rs`

**Interfaces:**
- Consumes: `open`, `Analyzer`, `FeatureDelay`, `Abyss`, `PostChain`
- Produces:
  - `Gpu::new(window: Arc<winit::window::Window>) -> Result<Gpu, GpuError>`: najpierw Vulkan, potem OpenGL
  - `AudioControl::new(opener: Opener)`, gdzie `type Opener = Box<dyn FnMut(SourceKind) -> Result<Box<dyn AudioSource>, AudioError>>`
  - `AudioControl::select(&mut self, kind: SourceKind)`, `tick(&mut self, now: f64, dt: f32) -> AudioFeatures`, `status(&self) -> AudioStatus`
  - `enum AudioStatus { Running(SourceKind), Retrying(SourceKind), Failed { kind: SourceKind, message: String } }`

`AudioControl` tworzy nowy `Analyzer`, gdy zmieni się format. Po `Lost` stan `Retrying` i próba co 2 s; `Failed`, gdy pierwsze otwarcie się nie uda, również ponawiane co 2 s. Przy braku dźwięku zwraca cechy ciszy.

- [ ] **Step 1: Testy, które mają nie przejść** (z podstawionym `Opener`)

```rust
#[test] fn starts_with_system()        { /* pierwsze wywołanie openera: System */ }
#[test] fn retries_every_two_seconds() { /* Lost w t=0: brak prób przed 2.0, jedna przy 2.0 */ }
#[test] fn never_opens_microphone_alone() { /* System stale zawodzi przez 60 s: opener ani razu nie dostał Microphone */ }
#[test] fn select_microphone_opens_it()   { /* po select(Microphone): status Running(Microphone) */ }
#[test] fn format_change_resets_analysis(){ /* 48000 → 44100: ton 60 Hz nadal w basie */ }
#[test] fn no_audio_means_silence()    { /* źródło nieotwarte: silent == true */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat` → błąd kompilacji.
- [ ] **Step 3:** Zaimplementuj `audio_control.rs`, `gpu.rs` i pętlę `winit`: okno 1280×720 „Glimmerbeat”, prezentacja `Fifo`, najwyżej jedna klatka w kolejce, przy rozmiarze 0 pomijanie klatki, odtwarzanie utraconej powierzchni. Błąd GPU wypisywany czytelnie, kod wyjścia 1.
- [ ] **Step 4:** Argument `--stats` co sekundę wypisuje kl./s, 95. percentyl czasu klatki i wiek najnowszej próbki w chwili oddania klatki.
- [ ] **Step 5:** Ten sam test → 6 przechodzi.
- [ ] **Step 6: Próba na żywo.** `cargo run --release -p glimmerbeat -- --stats` przy muzyce: spirala reaguje na bas, po pauzie przepływa pustka, zmiana rozmiaru okna niczego nie psuje. **Użytkownik ocenia wygląd.**
- [ ] **Step 7: Commit** `feat(app): live abyss window`

---

### Task 8: Ustawienia i języki

**Files:** Create: `crates/app/src/settings.rs`, `i18n.rs`; Modify: `crates/app/src/main.rs`

**Interfaces:**
- Produces:
  - `struct Settings { sensitivity: f32, delay_ms: u32, quality: Quality, language: Option<Language> }`; domyślnie `1.0`, `0`, `Medium`, `None` (język systemu)
  - `Settings::load(path: &Path) -> Settings`, `Settings::save(&self, path: &Path) -> io::Result<()>`
  - `enum Language { English, Polish }`, `Language::from_locale(locale: Option<&str>) -> Language`
  - `enum Text { … }` i `fn tr(lang: Language, text: Text) -> &'static str`, z wyczerpującym `match` dla obu języków

Zapis atomowy: plik tymczasowy, potem zmiana nazwy. Wartości przycinane: czułość 0,25–4, opóźnienie 0–500. Wybór mikrofonu celowo nie jest zapisywany. Czułość mnoży `bass`, `mid`, `high` i `loudness`, z przycięciem do 1.

- [ ] **Step 1: Testy, które mają nie przejść**

```rust
#[test] fn round_trip()               { /* zapis i odczyt dają to samo */ }
#[test] fn missing_file_gives_defaults() {}
#[test] fn corrupt_file_gives_defaults() { /* zawartość "{{{" */ }
#[test] fn out_of_range_is_clamped()  { /* delay_ms = 99999 → 500, sensitivity = -1.0 → 0.25 */ }
#[test] fn microphone_is_not_persisted() { /* po select(Microphone) i zapisie plik nie zawiera źródła, a nowy AudioControl startuje z System */ }
#[test] fn locale_detection()         { /* "pl-PL", "pl_PL.UTF-8" → Polish; "de-DE", None → English */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat` → nowe testy nie przechodzą.
- [ ] **Step 3:** Zaimplementuj oba moduły i podłącz je w `main.rs` (ścieżka z `directories`).
- [ ] **Step 4:** Ten sam test → 12 przechodzi.
- [ ] **Step 5: Commit** `feat(app): settings and translations`

---

### Task 9: Pasek, skróty i komunikaty

**Files:** Create: `crates/app/src/ui.rs`, `inhibit.rs`; Modify: `crates/app/src/main.rs`, `gpu.rs`, `i18n.rs`

**Interfaces:**
- Consumes: `Settings`, `AudioStatus`, `tr`
- Produces:
  - `enum Action { SelectSource(SourceKind), ToggleFullscreen, LeaveFullscreen, SelectEffect(EffectId), SettingsChanged }`
  - `Ui::show(&mut self, ctx: &egui::Context, settings: &mut Settings, status: &AudioStatus) -> Vec<Action>`
  - `BarVisibility::on_pointer_moved(&mut self, now: f64)`, `is_visible(&self, now: f64, busy: bool) -> bool`; `busy` oznacza kursor nad paskiem lub otwarte menu
  - `fn key_action(key: &winit::keyboard::Key) -> Option<Action>`
  - `SlowHint::update(&mut self, frame_time: f32, quality: Quality) -> bool`
  - `Inhibitor::set(&mut self, active: bool)`: `org.freedesktop.ScreenSaver` przez D-Bus; błąd tylko w logu

Pasek zgodny z rozdziałem 6 projektu. W menu efektów na razie tylko Abyss, bez niegotowych pozycji. Komunikat o nieudanym przechwyceniu ma przycisk „Use microphone” / „Użyj mikrofonu” i zostaje na ekranie także po zniknięciu paska. Podpowiedź jakości pojawia się raz, gdy średni czas klatki przekracza 25 ms przez 5 s, a jakość nie jest niska. Kursor znika razem z paskiem.

- [ ] **Step 1: Testy, które mają nie przejść**

```rust
#[test] fn bar_hides_after_three_seconds() { /* ruch w t=0: widoczny przy 2.9, ukryty przy 3.1 */ }
#[test] fn bar_stays_while_busy()     { /* busy == true przy t=10: widoczny */ }
#[test] fn keys_map_to_actions()      { /* "1" → Abyss, "f" i "F" → ToggleFullscreen, Escape → LeaveFullscreen, "2" → None */ }
#[test] fn slow_hint_fires_once()     { /* 30 ms przez 6 s: true dokładnie raz; przy Low nigdy */ }
#[test] fn single_hiccup_no_hint()    { /* jedna klatka 500 ms wśród 16 ms: false */ }
```

- [ ] **Step 2:** `cargo test -p glimmerbeat` → nowe testy nie przechodzą.
- [ ] **Step 3:** Zaimplementuj moduły; `egui` rysuje po `PostChain`, bezpośrednio na powierzchnię.
- [ ] **Step 4:** Ten sam test → 17 przechodzi.
- [ ] **Step 5: Próba na żywo:** pasek pojawia się i znika, `F` i `Esc` działają, suwak opóźnienia widocznie przesuwa obraz, ustawienia przetrwają restart, język można przełączyć, wybór mikrofonu działa dopiero po kliknięciu.
- [ ] **Step 6: Commit** `feat(app): control bar, shortcuts and messages`

---

### Task 10: Odbiór na prawdziwym sprzęcie

**Files:** Modify: tylko to, co wykażą pomiary

- [ ] **Step 1:** `cargo test --workspace` i `cargo clippy --workspace --all-targets -- -D warnings` → bez błędów.
- [ ] **Step 2:** Pełny ekran 1920×1080, średnia jakość, 60 s ze `--stats` → co najmniej 59 kl./s, 95. percentyl czasu klatki najwyżej 18 ms.
- [ ] **Step 3:** Wiek próbki ze `--stats` powiększony o jedną klatkę na wyświetlenie → poniżej 60 ms.
- [ ] **Step 4:** Rozłącz i połącz słuchawki podczas odtwarzania → efekt wraca najpóźniej po ok. 2 s od pojawienia się wyjścia.
- [ ] **Step 5:** Uruchom z `VK_DRIVER_FILES=/dev/null` → program działa przez OpenGL albo wypisuje czytelny komunikat.
- [ ] **Step 6:** Użytkownik ogląda Abyss przy spokojnym i przy szybkim utworze i ustawia opóźnienie do swoich słuchawek. Jego uwagi do wyglądu to osobne, pojedyncze zmiany.
- [ ] **Step 7: Commit** poprawek, każda osobno.

## Poza tym planem

Publikacja na GitHubie, README, licencja, pakiety AppImage i `.deb`, pozostałe efekty, Windows i Android: osobne plany.
