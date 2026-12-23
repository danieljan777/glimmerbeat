# Glimmerbeat — wizualizator muzyki dla Linuxa

![Otchłań, pierwszy efekt Glimmerbeat: świetlne pierścienie wirujące w ciemność w rytm muzyki](docs/media/abyss.webp)

**Glimmerbeat zamienia to, co gra komputer, w hipnotyczne widowisko świetlne w rytm muzyki.** Spotify, przeglądarka, odtwarzacz: jeśli to słychać, program to narysuje. Bez wczytywania plików, bez konta, bez mikrofonu.

[English](README.md)

- Przechwytuje dźwięk systemowy przez PipeWire; mikrofon tylko na Twoje życzenie.
- Efekt **Otchłań** (klawisz `1`).
- Efekt **Nocne niebo** (klawisz `4`): gwiazdy, Droga Mleczna i zorza nad ciemnymi wzgórzami, przenikające jedna w drugą. Bas powiększa gwiazdy i wydłuża zorzę, uderzenia wysyłają przez niebo falę światła, a czasem spadającą gwiazdę; w ciszy zostaje spokojna, błękitna noc.
- Efekt **Gwiezdny pył** (klawisz `5`): tancerka z tysięcy świecących pikseli tańczy w tempie muzyki ruchami nagranymi od prawdziwych tancerzy, rozsypuje się przy skoku głośności i opada w pył w ciszy.
- Kolejne efekty (świetliki, fajerwerki) oraz Windows i Android są w planach.
- Ochrona przed błyskami, której nie da się wyłączyć.
- Czułość, opóźnienie obrazu (dla słuchawek Bluetooth), trzy poziomy jakości, pełny ekran.
- Interfejs po polsku i angielsku.

![Nocne niebo: gwiazdy, Droga Mleczna i zorza](docs/media/night-sky.webp)

![Gwiezdny pył: tancerka z pikseli](docs/media/stardust.webp)

## Uruchomienie

Potrzebny jest Linux z PipeWire i Rust 1.95 lub nowszy ([rustup](https://rustup.rs)). Na Debianie i Ubuntu:

```bash
sudo apt install build-essential pkg-config libasound2-dev libpipewire-0.3-dev libclang-dev
git clone https://github.com/danieljan777/glimmerbeat.git
cd glimmerbeat
cargo run --release -p glimmerbeat
```

Porusz myszą, żeby wysunąć pasek. `F` włącza pełny ekran, `Esc` z niego wychodzi.

## Uwaga o światłoczułości

Program wyświetla ruchome obrazy pulsujące w rytm muzyki. Ogranicza tempo rozjaśniania ekranu, ale to tylko zmniejszenie ryzyka, **nie gwarancja medyczna**. Przy padaczce światłoczułej lub złym samopoczuciu nie używaj programu.

## Podziękowania

Ruchy tancerki pochodzą z bazy [mocap.cs.cmu.edu](http://mocap.cs.cmu.edu), utworzonej dzięki finansowaniu NSF EIA-0196217; konwersja BVH: Bruce Hahne. Szczegóły: [SOURCES.md](crates/effects/assets/SOURCES.md).

## Licencja

[MIT](LICENSE)
