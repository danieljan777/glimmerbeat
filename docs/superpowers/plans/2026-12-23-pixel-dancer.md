# Stardust (pixel dancer) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Drugi efekt, `Stardust`: trójwymiarowa tancerka z pikseli tańcząca w tempie muzyki.

**Architecture:** `analysis` szacuje tempo. `effects::stardust` odtwarza przetworzone nagrania ruchu, obsypuje szkielet pikselami i rysuje je instancjami do tej samej sceny HDR co Abyss, więc poświata i limiter działają bez zmian. `app` pozwala wybrać efekt.

**Tech Stack:** Rust 2024, `wgpu` 30, `realfft`, `egui` 0.38; dane BVH z bazy CMU.

**Spec:** `docs/superpowers/specs/2026-12-23-pixel-dancer-design.md`

## Global Constraints

- Nazwa efektu `Stardust`, po polsku „Gwiezdny pył”; klawisz `5`; Abyss pozostaje domyślny.
- Tempo 70–180 BPM; prędkość odtwarzania ruchu 0,75–1,35 prędkości nagrania.
- Rozsypanie: składa się w około 2 s, nie częściej niż co 15 s.
- Co najmniej 59 klatek/s na pełnym ekranie na zintegrowanej karcie; około 20 000 pikseli przy średniej jakości.
- Do repozytorium trafiają tylko przetworzone fragmenty, z podziękowaniem dla CMU w README. Pobranie plików wymaga zgody użytkownika.
- Repozytorium jest publiczne: w dokumentach żadnych danych o sprzęcie; push tylko na wyraźną prośbę; gałąź `history/full` nigdy.

## Review Focus

1. Muzyka bez wyraźnego rytmu (mowa, ambient): ruch w naturalnej prędkości, bez szarpania tempem.
2. Tempo rozpoznane jako połowa lub podwójne: prędkość zostaje w 0,75–1,35.
3. Pauza i wznowienie: postać nie przeskakuje.
4. Brak lub uszkodzony plik ruchu: Stardust znika z menu, Abyss działa, brak paniki.
5. Wiele godzin działania: fazy i czas nie tracą precyzji.

---

### Task 1: Tempo

**Files:** Create: `crates/analysis/src/tempo.rs`, `crates/analysis/tests/tempo.rs`. Modify: `crates/analysis/src/lib.rs`, `onset.rs`, `crates/audio/examples/levels.rs`.

**Interfaces:**
- Produces: nowe pola `AudioFeatures`: `tempo: f32` (BPM, `0.0` = nieznane), `beat_phase: f32` (0..1, 0 = uderzenie).

Metoda: przebieg siły ataków basu (ten sam flux co dla `beat`) próbkowany co 10 ms niezależnie od `dt`, autokorelacja z ostatnich 8 s, wynik składany o oktawę do 70–180. Tempo zgłaszane tylko przy wyraźnym szczycie.

- [ ] **Step 1: Testy** (sygnał: 60 Hz, impulsy 80 ms, `update` co 1/60 s)
  - `metronome_90_120_150`: po 12 s `|tempo - bpm| / bpm <= 0.03` dla każdego z 90, 120, 150
  - `tempo_independent_of_frame_rate`: 120 BPM przy 30 i 144 fps → ten sam warunek
  - `silence_has_no_tempo`: `tempo == 0.0`
  - `noise_has_no_tempo`: szum o stałej głośności 12 s → `tempo == 0.0`
  - `phase_wraps_on_beats`: przy 120 BPM w chwili impulsu `beat_phase < 0.15 || beat_phase > 0.85`
- [ ] **Step 2:** `cargo test -p glimmerbeat-analysis --test tempo` → nie kompiluje się (brak pól).
- [ ] **Step 3:** Zaimplementuj; miernik `levels` dopisuje `BPM`.
- [ ] **Step 4:** `cargo test -p glimmerbeat-analysis` → wszystko przechodzi.
- [ ] **Step 5:** Próba na żywo: `cargo run --release -p glimmerbeat-audio --example levels` przy utworze o znanym tempie; użytkownik potwierdza liczbę. Jeśli tempo jest błędne dla zwykłej muzyki, stop i wróć do użytkownika.
- [ ] **Step 6: Commit** `feat(analysis): estimate tempo and beat phase`

---

### Task 2: Wczytywanie ruchu

**Files:** Create: `crates/effects/src/stardust/{mod.rs,bvh.rs,motion.rs}`, `crates/effects/tests/motion.rs`, `crates/effects/examples/bvh2motion.rs`. Modify: `crates/effects/src/lib.rs`.

**Interfaces:**
- Produces: `bvh::parse(text: &str) -> Result<Motion, MotionError>`; `struct Motion { frame_time: f32, parents: Vec<Option<usize>>, names: Vec<String>, frames: Vec<Vec<[f32;3]>>, steps: Vec<f32> }` (pozycje w przestrzeni świata, metry; `steps` to czasy kroków w sekundach); `Motion::encode(&self) -> Vec<u8>`, `Motion::decode(&[u8]) -> Result<Motion, MotionError>`; `Motion::sample(&self, t: f32, out: &mut Vec<[f32;3]>)` (interpolacja, pętla).

- [ ] **Step 1: Testy** (BVH z 3 stawami i 2 klatkami wpisany w teście)
  - `forward_kinematics`: obrót korzenia o 90° przenosi dziecko z (0,1,0) na (-1,0,0)
  - `encode_round_trip`
  - `sample_interpolates_and_loops`
  - `garbage_is_an_error`: `""`, `"HIERARCHY"`, ucięte bajty i NaN w klatce → `Err`, bez paniki
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test motion` → nie kompiluje się.
- [ ] **Step 3:** Zaimplementuj; `bvh2motion IN.bvh OUT.motion [--from S --to S --steps a,b,c]` przycina fragment i zapisuje kroki.
- [ ] **Step 4:** Ten sam test → 4 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): read motion capture`

---

### Task 3: Prawdziwe nagrania

**Files:** Create: `crates/effects/assets/*.motion`, `crates/effects/assets/SOURCES.md`.

- [ ] **Step 1:** Sprawdź licencję u źródła (mocap.cs.cmu.edu) i zapisz jej brzmienie z datą w `SOURCES.md`. Jeśli nie da się potwierdzić redystrybucji, stop.
- [ ] **Step 2:** Zapytaj użytkownika o zgodę na pobranie (nazwy plików, źródło, rozmiar). Pobierz do katalogu tymczasowego, poza repozytorium.
- [ ] **Step 3:** Wybierz 3–5 fragmentów tanecznych po 8–20 s; przetwórz `bvh2motion`. Razem poniżej 2 MB.
- [ ] **Step 4:** Test `bundled_motions_decode` w `tests/motion.rs`: każdy plik się wczytuje, ma ≥ 2 kroki, stawy w promieniu 3 m.
- [ ] **Step 5: Commit** `feat(effects): bundle dance motions`

---

### Task 4: Piksele na szkielecie i ekran

**Files:** Create: `crates/effects/src/stardust/{body.rs,state.rs,stardust.wgsl}`, `crates/effects/tests/stardust.rs`. Modify: `stardust/mod.rs`, `effects/src/lib.rs`, `examples/snapshot.rs`, `app/src/{main.rs,ui.rs,settings.rs,i18n.rs}`, testy `app`.

**Interfaces:**
- Consumes: `Motion`.
- Produces: `EffectId::Stardust`; `Stardust::new(device, seed: u64, quality: Quality) -> Result<Stardust, MotionError>` (implementuje `Effect`); `Stardust::set_quality(&mut self, device, Quality)`; `body::Body::new(motion, count: usize, seed)`, `Body::place(&self, joints, out: &mut Vec<Particle>)`; `Settings::effect: EffectId` (domyślnie `Abyss`).

Piksele: kapsuły wokół kości plus spódnica i koński ogon z opóźnionym ruchem; kwadratowe punkty; kamera obiega postać w około 40 s; podłoga z rzadkich punktów.

- [ ] **Step 1: Testy**
  - `particle_count_follows_quality`: Low < Medium (20 000) < High
  - `same_seed_same_cloud`
  - `particles_stay_near_skeleton`: każdy ≤ 0,6 m od najbliższego stawu
  - `renders_something`: obraz poza ekranem niepusty; rozmiar 1×1 i 0×0 bez paniki
  - `quality_change_keeps_running`
  - `app`: klawisz `"5"` → `SelectEffect(Stardust)`; `effect_is_persisted`; nieznana nazwa efektu w pliku → `Abyss`
- [ ] **Step 2:** Testy nie przechodzą.
- [ ] **Step 3:** Zaimplementuj; w `app` wybór efektu w menu; gdy `Stardust::new` zwraca błąd, pozycji nie ma w menu.
- [ ] **Step 4:** `cargo test --workspace` → przechodzi.
- [ ] **Step 5:** Obraz poglądowy przez `snapshot`; pokaż użytkownikowi i poczekaj na uwagi do sylwetki.
- [ ] **Step 6: Commit** `feat: show the pixel dancer`

---

### Task 5: Taniec do muzyki

**Files:** Modify: `stardust/state.rs`; Test: `tests/stardust.rs`.

**Interfaces:**
- Produces: `DanceState::new(motions: usize, seed)`, `update(&AudioFeatures, dt)`, `clip() -> usize`, `time() -> f32`, `speed() -> f32`, `blend() -> Option<(usize, f32, f32)>`.

- [ ] **Step 1: Testy**
  - `unknown_tempo_plays_naturally`: `speed == 1.0`
  - `speed_stays_in_range` dla temp 0, 40, 70, 120, 180, 400
  - `steps_land_on_beats`: po 8 s przy 120 BPM kroki odległe od uderzeń o ≤ 80 ms
  - `tempo_jitter_is_smoothed`: tempo skaczące 100/140 co klatkę → zmiana `speed` ≤ 0,5 na sekundę
  - `clip_changes_on_beat_with_blend`
  - `resume_does_not_jump`: `dt = 60.0` → czas rośnie o ≤ 0,1·speed
  - `hours_keep_precision`: po 10^6 klatek `time()` nadal rośnie o `dt·speed` z błędem < 1%
- [ ] **Step 2–4:** Czerwone → implementacja → zielone (`cargo test -p glimmerbeat-effects`).
- [ ] **Step 5:** Próba na żywo z użytkownikiem.
- [ ] **Step 6: Commit** `feat(effects): dance in time`

---

### Task 6: Rozsypywanie, iskry, cisza

**Files:** Modify: `stardust/{state.rs,body.rs,stardust.wgsl}`; Test: `tests/stardust.rs`.

- [ ] **Step 1: Testy**
  - `surge_scatters_and_reassembles`: po `surge` rozrzut rośnie, po 2,5 s wraca do 0
  - `scatter_cooldown`: drugi `surge` po 5 s bez skutku, po 16 s działa
  - `silence_settles_to_dust`: po 3 s ciszy `speed == 0` i średnia wysokość pikseli spada
  - `bass_swells_highs_spark`: więcej `bass` → większy rozmiar piksela; `high > 0.6` → iskry
- [ ] **Step 2–4:** Czerwone → implementacja → zielone.
- [ ] **Step 5:** Próba na żywo; uwagi do wyglądu to osobne, pojedyncze zmiany.
- [ ] **Step 6: Commit** `feat(effects): scatter, sparks and dust`

---

### Task 7: Odbiór

- [ ] **Step 1:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` → czysto.
- [ ] **Step 2:** Pełny ekran 60 s ze `--stats` → ≥ 59 kl./s, 95. percentyl ≤ 18 ms; także OpenGL (`VK_DRIVER_FILES=/dev/null`).
- [ ] **Step 3:** README (oba języki): efekt, klawisz `5`, podziękowanie dla CMU; animacja Stardust.
- [ ] **Step 4: Commit** `docs: introduce Stardust`

## Poza tym planem

Odtwarzacz klipów, kilka tancerek, własne nagrania ruchu, publikacja nowej wersji (po osobnej zgodzie).
