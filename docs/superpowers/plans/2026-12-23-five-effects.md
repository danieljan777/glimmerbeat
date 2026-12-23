# Five effects Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Świetliki, Fajerwerki, Kręgi na wodzie, Tunel i Kalejdoskop.

**Architecture:** Jeden renderer kwadratów (`sprites`) dla wszystkich pięciu. Każdy efekt to sam stan na procesorze (`Scene`), który co klatkę wypisuje listę `Sprite`; nie zna `wgpu`, więc jego reakcje testuje się bez karty graficznej. Aplikacja trzyma efekty na liście zamiast w osobnych polach.

**Tech Stack:** Rust 2024, `wgpu` 30, WGSL, `egui` 0.38. Bez nowych zależności.

**Spec:** `docs/superpowers/specs/2026-12-23-five-effects-design.md`

## Global Constraints

- Klawisze: `2` Fireflies / Świetliki, `3` Fireworks / Fajerwerki, `6` Ripples / Kręgi na wodzie, `7` Tunnel / Tunel, `8` Kaleidoscope / Kalejdoskop. Menu w kolejności klawiszy; wybór zapamiętywany; Abyss domyślny.
- Świecące kwadratowe piksele na prawie czarnym tle (#05040a).
- Czas klatki przy 2560×1440 i średniej jakości poniżej 16 ms; co najmniej 59 klatek/s na pełnym ekranie.
- Vulkan i OpenGL; to samo ziarno i te same dane dają ten sam obraz.
- Po każdej turze obrazy poglądowe i opinia użytkownika, zanim efekty trafią do programu.
- Repozytorium jest publiczne: w dokumentach żadnych danych o sprzęcie; push tylko na wyraźną prośbę; gałąź `history/full` nigdy.

## Review Focus

1. Uderzenie w każdej klatce: liczby iskier, kręgów i kwadratów zostają w limitach. (Task 2–4)
2. Wiele godzin: nic nie rośnie bez końca, fazy zawijają się bez skoku. (Task 2–4, 7, 8)
3. Cisza od startu: Świetliki, Tunel i Kalejdoskop nie są czarnym ekranem. (Task 2, 7, 8)
4. Muzyka bez uderzeń: Fajerwerki i Kręgi nie zostają puste. (Task 3, 4)
5. Okno bardzo szerokie, pionowe, 1×1 i 0×0: obraz wypełnia okno, wybuchy są w kadrze. (Task 1–4, 7, 8)

---

### Task 1: Rysowanie kwadratów

**Files:** Create: `crates/effects/src/sprites/{mod.rs,sprites.wgsl}`, `crates/effects/tests/sprites.rs`. Modify: `crates/effects/src/lib.rs` (`pub mod sprites;`, warianty `Ripples`, `Tunnel`, `Kaleidoscope` w `EffectId`).

**Interfaces:**
- Produces:
  - `sprites::Sprite { pos: [f32; 2], size: f32, soft: f32, color: [f32; 4] }` (`Pod`). Jednostki jak w niebie: wysokość okna, `x` od środka, `y` w górę od dołu. `soft` 0 = ostry kwadrat na całych pikselach, 1 = miękka okrągła poświata. `color` to światło liniowe pomnożone przez krycie; `a` to krycie (0 dodaje światło, 1 zasłania).
  - `trait Scene { fn update(&mut self, f: &AudioFeatures, dt: f32); fn draw(&self, aspect: f32, out: &mut Vec<Sprite>); fn set_quality(&mut self, quality: Quality); }`
  - `SpriteEffect<S: Scene>::new(device: &wgpu::Device, id: EffectId, scene: S) -> Self`, `scene(&self) -> &S`, `impl Effect`
  - `Effect` dostaje metodę `fn set_quality(&mut self, _device: &wgpu::Device, _quality: Quality) {}`; Stardust i NightSky przenoszą swoje `set_quality` do niej, `SpriteEffect` przekazuje ją scenie.

Reguły: kwadrat o boku mniejszym niż 1 px rysuje się jako 1 px o jasności i kryciu pomnożonych przez `(bok/1px)²`. Mieszanie: `One`, `OneMinusSrcAlpha`. Bufor rośnie, gdy lista się nie mieści; `dt` przycina do 0..0,1 sama scena.

- [ ] **Step 1: Testy** (scena testowa zwraca stałą listę; 200×100)
  - `square_lands_on_whole_pixels`: bok 0,1 na środku → dokładnie 100 świecących pikseli, wszystkie o jasności koloru
  - `soft_dot_fades_to_the_edge`: środek jaśniejszy niż punkt w 3/4 promienia, rogi czarne
  - `opaque_covers_light`: czarny z `a = 1` na białym daje czerń
  - `tiny_square_is_dimmed_not_grown`: bok 0,002 → 1 px o jasności 0,04 koloru ± 0,005
  - `odd_windows_and_long_lists`: 1×1, 0×0, a potem 100 000 kwadratów rysuje się bez błędu
  - `works_on_opengl`
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test sprites` → nie kompiluje się (brak `sprites`).
- [ ] **Step 3:** Zaimplementuj.
- [ ] **Step 4:** `cargo test --workspace` → wszystko przechodzi.
- [ ] **Step 5: Commit** `feat(effects): draw squares of light`

---

### Task 2: Świetliki

**Files:** Create: `crates/effects/src/fireflies.rs`, `crates/effects/tests/fireflies.rs`. Modify: `crates/effects/src/lib.rs`.

**Interfaces:** Produces: `fireflies::Fireflies::new(seed: u64, quality: Quality)`, `impl Scene`, `count(quality) -> usize` (150 / 300 / 600).

Reguły: trzy odległości (bok 0,004 / 0,007 / 0,012, jasność i prędkość rosną z bliskością), każdy świetlik = ostry kwadrat i poświata 5× większa. Dryf po płynnych krzywych, przez krawędź wraca z drugiej strony. `bass` odsuwa od środka o `1 + 0.35 * bass` (płynnie, stała 0,15 s). Mrugnięcie: przy `high > 0.4` losowy świetlik rozbłyska 3× i gaśnie w 0,4 s; do `count/3` na sekundę. Cisza: prędkość i jasność spadają do 30% w ok. 1,5 s. Kolor ciepły: odcień `35 + 40 * tone`, ±20 na sztukę.

- [ ] **Step 1: Testy** (na `draw`, `dt` 1/60)
  - `count_follows_quality`: 2 kwadraty na świetlika
  - `bass_pushes_the_swarm_out`: średnia odległość od środka większa o ≥ 20% przy `bass = 1` niż przy 0
  - `treble_makes_some_blink`: przy `high = 1` co najmniej 5 jaśniejszych 2× od mediany, przy `high = 0` żadnego
  - `silence_from_the_start_still_glows_and_slows`: świecą; droga w sekundę ≤ 0,4 drogi przy dźwięku
  - `fills_any_window`: przy `aspect` 0,5 i 3,0 wszystkie w kadrze (±0,05) i są w obu skrajnych ćwiartkach
  - `hours_stay_bounded`: 3 h z `dt` 0,1 i uderzeniami → tyle samo kwadratów, wszystko skończone i w kadrze
  - `same_seed_same_swarm`
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test fireflies` → nie kompiluje się.
- [ ] **Step 3:** Zaimplementuj.
- [ ] **Step 4:** Ten sam test → 7 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): fireflies`

---

### Task 3: Fajerwerki

**Files:** Create: `crates/effects/src/fireworks.rs`, `crates/effects/tests/fireworks.rs`. Modify: `lib.rs`.

**Interfaces:** Produces: `fireworks::Fireworks::new(seed, quality)`, `impl Scene`, `bursts(&self) -> usize`, `MAX_BURSTS = 8`.

Reguły: `beat >= 0.5` i ≥ 0,25 s od ostatniego → wybuch **w tej samej klatce**, z krótką smugą rakiety pod spodem (0,15 s). Iskry: `(150 / 250 / 400) * (0.5 + siła)`, promień rośnie z siłą, hamowanie i opadanie, gasną w 1,8 s, ostatnie 0,6 s migoczą. Odcień `180 + 160 * tone` ± 40. Środek wybuchu: `x` w ±0,4·`aspect`, `y` 0,5–0,85. `surge > 0` → salwa 5. Dźwięk bez mocnego uderzenia przez 4 s → mały wybuch (siła 0,2). Cisza: żadnych nowych. Horyzont: czarna sylwetka wzgórz (kwadraty z `a = 1`) do 0,12 wysokości i słaba łuna nad nią.

- [ ] **Step 1: Testy**
  - `strong_beat_bursts_at_once`: `beat = 1` → `bursts() == 1` w tej klatce; `beat = 0.3` → 0
  - `stronger_beat_bigger_burst`: więcej iskier i większy rozrzut po 0,5 s dla 1,0 niż dla 0,5
  - `never_more_than_eight`: `beat = 1`, `surge = 1` w każdej klatce przez 60 s
  - `burns_out_in_silence`: po 3 s ciszy `bursts() == 0` i nic nie świeci poza łuną i wzgórzami
  - `music_without_beats_still_has_bursts`: 20 s dźwięku bez uderzeń → co najmniej 4 wybuchy
  - `bursts_stay_in_the_window`: `aspect` 0,5 i 3,0 → środki wybuchów w kadrze
  - `surge_is_a_salvo`: 5 wybuchów naraz
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test fireworks` → nie kompiluje się.
- [ ] **Step 3:** Zaimplementuj.
- [ ] **Step 4:** Ten sam test → 7 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): fireworks`

---

### Task 4: Kręgi na wodzie

**Files:** Create: `crates/effects/src/ripples.rs`, `crates/effects/tests/ripples.rs`. Modify: `lib.rs`.

**Interfaces:** Produces: `ripples::Ripples::new(seed, quality)`, `impl Scene`, `rings(&self) -> usize`, `max_rings(quality) -> usize` (40 / 70 / 110).

Reguły: tafla od dołu do horyzontu na 0,7 wysokości, rzut perspektywiczny (głębokość 1–4, dalsze mniejsze i ciemniejsze). Krąg to punkty po obwodzie (ostre kwadraty), z bliższą połową jaśniejszą. `beat >= 0.3` → duży krąg (rozmiar i jasność z `bass`, żyje 3,5 s). Krople: 4/s przy dźwięku, do 25/s z `high` (małe, żyją 1,2 s, na początku pionowa kreska spadającej kropli). Cisza: jedna co 3 s. Ponad limit znika najstarszy. Nad horyzontem słaba łuna w kolorze `tone`, odbita pasmem na wodzie.

- [ ] **Step 1: Testy**
  - `a_beat_makes_a_big_ring`: po uderzeniu rozpiętość kwadratów po 1 s ≥ 2× większa niż od samych kropel
  - `treble_brings_more_drops`: `rings()` po 3 s większe przy `high = 1` niż przy 0
  - `silence_keeps_one_slow_drop`: 30 s ciszy od startu → `rings()` między 1 a 2
  - `rings_are_capped`: uderzenie w każdej klatce → nigdy ponad `max_rings`
  - `rings_stay_below_the_horizon` i `water_fills_any_window` (`aspect` 0,5 i 3,0, kwadraty w obu skrajnych ćwiartkach po 10 s)
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test ripples` → nie kompiluje się.
- [ ] **Step 3:** Zaimplementuj.
- [ ] **Step 4:** Ten sam test → 6 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): ripples on water`

---

### Task 5: Obrazy pierwszej tury

**Files:** Modify: `crates/effects/examples/snapshot.rs`.

- [ ] **Step 1:** `snapshot --tour 1` rysuje przez `PostChain` arkusz 3×2 (Świetliki, Fajerwerki, Kręgi; górny rząd spokojniej, dolny głośno) do `target/tour1.png`; `--tour 1 --time` wypisuje czasy klatek przy 2560×1440 (Medium i High) obok Abyss.
- [ ] **Step 2:** Obejrzyj arkusz i popraw, co razi. Czasy przy Medium < 16 ms; każdy widok przy głośnej muzyce ma średnią (r+g+b)/3 < 0,15 (test `loud_tour_does_not_flood` w `sprites.rs`).
- [ ] **Step 3: Commit** `chore: pictures of the first batch`
- [ ] **Step 4: Stop.** Wyślij arkusz i poczekaj na opinię.

---

### Task 6: Pierwsza tura w programie

**Files:** Modify: `crates/app/src/{main.rs,ui.rs,settings.rs,i18n.rs}`, `crates/app/tests/{ui.rs,settings.rs}`, `README.md`, `README.pl.md`. Create: `docs/media/tour1.webp`.

**Interfaces:** `Running.effects: Vec<Box<dyn Effect>>` (Stardust tylko gdy się wczytał), aktywny = ten o `settings.effect`, a jak go brak, Abyss. `Ui.stardust_available` zastępuje `Ui.available: Vec<EffectId>` (w kolejności klawiszy). Wartości w pliku: `"fireflies"`, `"fireworks"`, `"ripples"`.

- [ ] **Step 1: Testy:** klawisze `2`, `3`, `6`; każdy z trzech zapisuje się i wczytuje.
- [ ] **Step 2:** `cargo test -p glimmerbeat` → nowe asercje nie przechodzą.
- [ ] **Step 3:** Zaimplementuj; zmiana jakości trafia do wszystkich efektów; aktualizowany tylko widoczny.
- [ ] **Step 4:** `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings` → czysto.
- [ ] **Step 5:** README (oba) i animacja `docs/media/tour1.webp` (po 4 s na efekt, najwyżej 5 MB).
- [ ] **Step 6: Commit** `feat(app): fireflies, fireworks and ripples`

---

### Task 7: Tunel

**Files:** Create: `crates/effects/src/tunnel.rs`, `crates/effects/tests/tunnel.rs`. Modify: `lib.rs`.

**Interfaces:** Produces: `tunnel::Tunnel::new(seed, quality)`, `impl Scene`, `speed(&self) -> f32`, `depths(&self) -> impl Iterator<Item = f32>`.

Reguły: 14 pierścieni co 1,0 jednostki głębokości, punkty po obwodzie (96 / 128 / 192), rzut `1/z`. Lecą do widza: `speed` = `tempo/60` jedn./s, bez tempa 0,6, w ciszy 0,25; zmiany płynne (stała 1 s). Nowy pierścień na końcu zapamiętuje odcień. `bass` pogrubia kwadraty (do 2,5×) i rozszerza pierścienie o 15%. Uderzenie rozjaśnia wszystkie, gaśnie w 0,25 s. Środek błądzi: przesunięcie zależne od głębokości i fazy o okresie 40 s.

- [ ] **Step 1: Testy:** `rings_come_towards_you` (głębokości maleją), `tempo_sets_the_speed` (120 → 2,0 ± 0,05; bez tempa 0,6; cisza 0,25), `bass_widens` (kwadraty ≥ 1,8× większe), `a_beat_brightens`, `silent_start_still_flies`, `hours_stay_bounded` (stale tyle samo kwadratów, skończone), `fills_wide_and_tall_windows`.
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test tunnel` → nie kompiluje się.
- [ ] **Step 3:** Zaimplementuj.
- [ ] **Step 4:** Ten sam test → 7 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): tunnel`

---

### Task 8: Kalejdoskop

**Files:** Create: `crates/effects/src/kaleidoscope.rs`, `crates/effects/tests/kaleidoscope.rs`. Modify: `lib.rs`.

**Interfaces:** Produces: `kaleidoscope::Kaleidoscope::new(seed, quality)`, `impl Scene`, `sectors(&self) -> u32`.

Reguły: punkty w jednym klinie (200 / 350 / 500) krążą po sumach sinusów całkowitych wielokrotności fazy (okres 90 s), a obraz to ich odbicia i obroty w `sectors` ∈ {6, 8, 10, 12} klinach (2 kopie na klin). `mid` przyspiesza przekształcanie (do 3×), `bass` rozchyla promień o 25%, `high` przesuwa odcienie, kolor bazowy z `tone`. Liczba klinów zmienia się na uderzeniu po ≥ 20 s, z przenikaniem 1 s. Cisza: faza 0,15×, jasność 50%.

- [ ] **Step 1: Testy:** `pattern_is_symmetric` (obrót o `TAU/sectors` i odbicie dają ten sam zbiór punktów ± 1e-3), `bass_opens_it`, `mid_changes_it_faster`, `treble_shifts_colour`, `sectors_change_on_a_beat_after_twenty_seconds`, `silence_almost_still_and_dim_but_visible`, `hours_stay_bounded`.
- [ ] **Step 2:** `cargo test -p glimmerbeat-effects --test kaleidoscope` → nie kompiluje się.
- [ ] **Step 3:** Zaimplementuj.
- [ ] **Step 4:** Ten sam test → 7 przechodzi.
- [ ] **Step 5: Commit** `feat(effects): kaleidoscope`

---

### Task 9: Obrazy drugiej tury

- [ ] **Step 1:** `snapshot --tour 2` (arkusz 2×2, `target/tour2.png`) i `--time`; te same progi co w Task 5, z oboma efektami w teście zalewania.
- [ ] **Step 2: Commit**, potem **stop:** wyślij arkusz i poczekaj na opinię.

---

### Task 10: Druga tura w programie

- [ ] **Step 1: Testy:** klawisze `7`, `8`; `"tunnel"`, `"kaleidoscope"` w ustawieniach.
- [ ] **Step 2:** Jak Task 6: kod, README, `docs/media/tour2.webp`.
- [ ] **Step 3:** `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo build --release -p glimmerbeat` → czysto.
- [ ] **Step 4: Commit** `feat(app): tunnel and kaleidoscope`
- [ ] **Step 5:** Próba użytkownika na pełnym ekranie (`--stats`).
