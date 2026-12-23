# Glimmerbeat — wizualizator muzyki dla Linuxa

![Otchłań, pierwszy efekt Glimmerbeat: świetlne pierścienie wirujące w ciemność w rytm muzyki](docs/media/abyss.webp)

**Glimmerbeat zamienia to, co gra komputer, w hipnotyczne widowisko świetlne w rytm muzyki.** Spotify, przeglądarka, odtwarzacz: jeśli to słychać, program to narysuje. Bez wczytywania plików, bez konta, bez mikrofonu.

[English](README.md)

- Przechwytuje dźwięk systemowy przez PipeWire; mikrofon tylko na Twoje życzenie.
- Efekt **Otchłań** (klawisz `1`).
- Efekt **Świetliki** (klawisz `2`): ciepłe punkciki dryfujące w ciemności. Bas rozpycha rój, wysokie tony wywołują mrugnięcia, a w ciszy rój zwalnia.
- Efekt **Fajerwerki** (klawisz `3`): każde mocne uderzenie to wybuch iskier nad ciemnym horyzontem, tym większy, im mocniejsze; skok głośności to cała salwa, a przy spokojnej muzyce co chwilę pojawia się mały wybuch.
- Efekt **Kręgi na wodzie** (klawisz `6`): deszcz na ciemnej tafli. Bas daje szerokie kręgi, wysokie tony więcej kropel, a w ciszy spada jedna kropla co kilka sekund.
- Efekt **Tunel** (klawisz `7`): pierścienie światła lecące w Twoją stronę w tempie muzyki. Bas je poszerza, uderzenie rozświetla, a w ciszy zostaje powolny lot.
- Efekt **Kalejdoskop** (klawisz `8`): lustrzany wzór, który wciąż się przekształca. Średnie tony przyspieszają przemiany, bas rozchyla wzór, wysokie zmieniają kolory, a co pewien czas na uderzeniu zmienia się liczba odbić.
- Efekt **Labirynt** (klawisz `9`): bieg niekończącymi się korytarzami z mlecznego światła, widziany oczami biegnącego. Tempo nadaje prędkość, zakręty zaczynają się na uderzeniu, skok głośności to sprint, a w ciszy zostaje spacer.
- Efekt **Nocne niebo** (klawisz `4`): gwiazdy, Droga Mleczna i zorza nad ciemnymi wzgórzami, przenikające jedna w drugą. Bas powiększa gwiazdy i wydłuża zorzę, uderzenia wysyłają przez niebo falę światła, a czasem spadającą gwiazdę; w ciszy zostaje spokojna, błękitna noc.
- Efekt **Gwiezdny pył** (klawisz `5`): tancerka z tysięcy świecących punktów tańczy w tempie muzyki ruchami nagranymi od prawdziwych tancerzy, rozsypuje się przy skoku głośności i opada w pył w ciszy.
- Windows i Android są w planach.
- Ochrona przed błyskami, której nie da się wyłączyć.
- Czułość, opóźnienie obrazu (dla słuchawek Bluetooth), trzy poziomy jakości, pełny ekran.
- Interfejs po polsku i angielsku.

![Świetliki, fajerwerki i kręgi na wodzie](docs/media/tour1.webp)

![Tunel i kalejdoskop](docs/media/tour2.webp)

![Bieg przez świetlny labirynt](docs/media/maze.webp)

![Nocne niebo: gwiazdy, Droga Mleczna i zorza](docs/media/night-sky.webp)

![Gwiezdny pył: tancerka z punktów światła](docs/media/stardust.webp)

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
