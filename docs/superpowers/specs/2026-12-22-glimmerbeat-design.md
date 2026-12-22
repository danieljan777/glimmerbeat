# Glimmerbeat: projekt aplikacji

Status: zaakceptowany 2026-12-22.

Oznaczenia: **[U]** = decyzja użytkownika, **[C]** = decyzja Claude, do poprawienia.

## 1. Cel

Aplikacja wyświetla na ekranie efekty wizualne w rytm muzyki: losowe błyskotki i świetliki albo stałe programy do wyboru, z łatwymi do zapamiętania nazwami **[U]**. To spełnienie dawnego marzenia, więc miarą sukcesu jest przyjemność z patrzenia. Efekt ma wyraźnie „słyszeć” muzykę, a nie tylko ruszać się obok niej.

Program ma być zrozumiały na całym świecie, publicznie dostępny na GitHubie i łatwy do znalezienia dla osób szukających czegoś o muzyce lub efektach świetlnych **[U]**.

### W zakresie
- Docelowo Linux, Windows i Android; zaczynamy od Linuxa **[U]**.
- Efekty: Fireflies (Świetliki), Fireworks (Fajerwerki), Aurora (Zorza), Abyss (Otchłań) **[U]** oraz tryb Surprise (Niespodzianka) **[C]**.
- Źródła dźwięku: dźwięk systemowy (domyślnie) i mikrofon **[C]**.
- Interfejs po angielsku i po polsku, zgodnie z językiem systemu; dla innych języków angielski **[C]**.

### Poza zakresem pierwszej wersji [C]
- odtwarzanie muzyki i rozpoznawanie utworów,
- nagrywanie lub zapisywanie dźwięku,
- edytor efektów, wtyczki, tapeta pulpitu i wygaszacz,
- Tunel, Kalejdoskop i Kręgi na wodzie (możliwe później).

### Co byłoby porażką
- widoczne przycinanie albo wyraźne opóźnienie względem muzyki,
- efekt wyglądający tak samo przy balladzie i przy techno,
- pogorszenie jakości słuchanej muzyki przez aplikację,
- gwałtowne błyskanie całego ekranu.

## 2. Rozważone podejścia

| Podejście | Zalety | Wady |
|---|---|---|
| **A. Rust + `wgpu` (wybrane [U])** | płynność, ten sam obraz wszędzie, jeden język | wolniejszy start, więcej pracy przy efektach |
| B. Tauri | szybki start, łatwe menu | grafika w WebKitGTK na Linuxie bywa niepłynna |
| C. Godot | gotowe cząsteczki i poświata | własne wtyczki do dźwięku systemowego, nowe narzędzie |

## 3. Ustalenia ze środowiska (2026-12-22)

- Linux z GNOME na Waylandzie i PipeWire, aktualny stabilny Rust.
- Celem są zintegrowane karty graficzne z Vulkanem. Efekty muszą być oszczędne.
- `cpal` 0.18.2 zawiera przechwytywanie dźwięku wyjściowego na obu systemach: na Linuxie w backendzie `pipewire` (`stream.capture.sink`), na Windows przez loopback WASAPI. Sprawdzone w kodzie źródłowym biblioteki, jeszcze nie uruchomione.
- `egui-wgpu` 0.38 wymaga `wgpu` 30 i `winit` 0.30, dlatego nie używamy nowszego `wgpu` 31.
- Do budowania potrzebne są pakiety `libasound2-dev`, `libpipewire-0.3-dev` i `libclang-dev`.
- Domyślnym wyjściem i wejściem bywają słuchawki Bluetooth. Wynikają z tego dwie zasady:
  1. **Aplikacja nigdy sama nie otwiera mikrofonu.** Użycie mikrofonu w słuchawkach Bluetooth zwykle przełącza je w tryb rozmowy i psuje jakość muzyki. To zmiana względem wcześniejszego pomysłu z automatycznym przełączaniem.
  2. **Potrzebna jest regulacja opóźnienia obrazu**, bo dźwięk dociera do słuchawek Bluetooth później niż do aplikacji.

## 4. Architektura

```
źródło dźwięku ──> bufor kołowy ──> analiza ──> AudioFeatures ──> efekt ──> ekran
 (per system)                       (wspólna)                     (wspólny)
```

Workspace Cargo **[C]**, nazwy i komentarze w kodzie po angielsku:

| Moduł | Zadanie | Zależy od |
|---|---|---|
| `audio` | interfejs `AudioSource` i jego implementacje dla systemów | `cpal` |
| `analysis` | próbki → `AudioFeatures`; czysta logika, bez systemu i ekranu | `realfft` |
| `effects` | interfejs `Effect` i efekty | `wgpu`, `analysis` |
| `app` | okno, menu, skróty, ustawienia, pętla rysowania | wszystkie, `winit`, `egui` |

Kod specyficzny dla systemu znajduje się tylko w `audio` i w cienkiej warstwie startowej aplikacji.

### Przepływ
- Wątek dźwięku tylko kopiuje próbki do bufora kołowego bez blokad: żadnych alokacji ani obliczeń.
- Wątek rysowania w każdej klatce analizuje najnowsze okno próbek i przekazuje cechy efektowi. Opóźnienie obrazu realizuje kolejka cech ze znacznikami czasu.
- Dźwięk istnieje wyłącznie w pamięci i nigdy nie opuszcza urządzenia.

### Analiza
Sygnał mono, okno Hanna 2048 próbek, FFT w każdej klatce.

`AudioFeatures` (wartości ciągłe 0..1):
- `bass` 20–150 Hz, `mid` 150–4000 Hz, `high` 4–16 kHz,
- `loudness`,
- `tone`: środek ciężkości widma, od ciemnego do jasnego brzmienia,
- `beat`: siła w klatce, w której wykryto uderzenie, poza tym 0,
- `surge`: siła dużej zmiany głośności, na przykład wejścia refrenu, poza tym 0,
- `silent`: prawda/fałsz.

Zasady:
- Automatyczne wzmocnienie na podstawie ostatnich ok. 10 s, żeby cicha i głośna muzyka działały podobnie. Poniżej progu ciszy wzmocnienie nie rośnie, aby nie rysować szumu.
- Uderzenia: wzrost energii basu (spectral flux) ponad próg adaptacyjny, z minimalnym odstępem 120 ms.
- Szybki atak, wolne opadanie, liczone z czasu, a nie z liczby klatek.
- Nie szacujemy BPM; efekty reagują na uderzenia.

### Interfejs efektu
Efekt ma nazwę, przygotowuje zasoby GPU, aktualizuje stan na podstawie cech i czasu, a potem rysuje do podanej tekstury. Dostaje ziarno losowości, więc wynik da się powtórzyć w testach. Rysowanie do tekstury umożliwia płynne przenikanie dwóch efektów.

Wspólna poświata (bloom) powstaje w niższej rozdzielczości i ma trzy poziomy jakości.

## 5. Efekty

**Abyss / Otchłań** (pierwszy, wygląd zaakceptowany na podglądzie **[U]**). Spirala siedmiokątnych pierścieni bez końca zapada się w głąb.
- Pierścień powstaje przy krawędzi co ok. 0,11 s i zapamiętuje cechy dźwięku z chwili narodzin; żyje ok. 9 s.
- Bas: grubość i jasność. Środek: falowanie krawędzi. Wysokie: iskry. Brzmienie (`tone`): kolor, zmieniający się powoli.
- Uderzenie lekko zaciska spiralę. Skok głośności zaciska ją mocniej i odwraca kierunek obrotu, najwyżej raz na 8 s.
- Cisza rodzi ledwo widoczne pierścienie, więc przez spiralę płynie pustka.

**Fireflies / Świetliki.** Ciepłe punkty dryfują w ciemności. Bas rozpycha rój, wysokie tony wywołują mruganie pojedynczych świetlików, w ciszy rój się uspokaja.

**Fireworks / Fajerwerki.** Każde uderzenie to wybuch iskier; jego siła wyznacza rozmiar, brzmienie kolor. Iskry opadają i gasną. Liczba iskier jest ograniczona z góry.

**Aurora / Zorza.** Wstęgi światła w górnej części ekranu. Środek nimi faluje, bas je łagodnie rozjaśnia, kolor zmienia się powoli.

**Surprise / Niespodzianka.** Co 45–90 s losuje inny efekt niż bieżący, paletę i parametry i przenika do niego przez ok. 3 s. Czeka na najbliższe uderzenie, ale nie dłużej niż 5 s.

**Ochrona przed błyskami.** Końcowy etap obrazu ogranicza tempo zmian średniej jasności całego ekranu, wspólnie dla wszystkich efektów. Nie da się go wyłączyć. To ograniczenie ryzyka, a nie gwarancja medyczna; README o tym ostrzega.

## 6. Obsługa

Okno pokazuje sam efekt. Ruch myszy wysuwa pasek, który znika po 3 s:

```
┌──────────────────────────────────────────────────────────┐
│                                                          │
│                        (efekt)                           │
│                                                          │
│  Otchłań ▾   Dźwięk: systemowy ▾   Czułość ──●──   ⚙   ⛶ │
└──────────────────────────────────────────────────────────┘
```

- Pod ⚙: opóźnienie obrazu 0–500 ms, jakość niska/średnia/wysoka, język.
- Klawisze: `1` Abyss, `2` Fireflies, `3` Fireworks, `4` Aurora, `0` Surprise, `F` pełny ekran, `Esc` wyjście z pełnego ekranu.
- Pierwsze uruchomienie: Abyss w oknie, dźwięk systemowy, średnia jakość.
- Ustawienia zapisują się w katalogu konfiguracyjnym systemu. Uszkodzony plik oznacza powrót do domyślnych.
- Na pełnym ekranie wygaszanie ekranu jest wstrzymane, jeśli system na to pozwala.

## 7. Sytuacje awaryjne

| Sytuacja | Zachowanie |
|---|---|
| nie da się przechwycić dźwięku systemowego | komunikat i przycisk „Użyj mikrofonu”; nigdy automatycznie |
| nic nie gra | efekt przechodzi w spokojny stan spoczynku, bez błędu |
| zmiana lub odłączenie słuchawek | podążanie za nowym domyślnym wyjściem, ponawianie co 2 s |
| brak Vulkana | próba OpenGL, potem czytelny komunikat |
| za wolna karta | podpowiedź obniżenia jakości, bez samoczynnej zmiany |

## 8. Wymagania i testy

- 60 klatek/s w 1920×1080 na zintegrowanej karcie graficznej przy średniej jakości.
- Od próbki do obrazu poniżej 60 ms przy opóźnieniu ustawionym na 0.
- `analysis`: testy automatyczne na sygnałach syntetycznych. Ton 60 Hz trafia do basu, 8 kHz do wysokich; metronom 120 BPM daje uderzenia w tolerancji ±50 ms; cisza nie daje żadnych.
- `effects`: rysowanie poza ekranem z ustalonym ziarnem: brak błędów, obraz niepusty, ograniczenie błysków działa.
- `audio`: ręcznie, przez diagnostyczny tryb pokazujący poziomy w terminalu, na słuchawkach Bluetooth i na wyjściu wbudowanym.
- Ocena wyglądu każdego efektu należy do użytkownika.

## 9. Publikacja na GitHubie

- Publiczne repozytorium `glimmerbeat` **[U]** na koncie użytkownika. Powstaje po etapie 2, gdy Abyss działa na Linuxie, i dopiero po osobnym potwierdzeniu **[C]**.
- Opis: „Music visualizer that turns any sound into fireflies, fireworks, auroras and a hypnotic abyss. Audio-reactive light show for Linux, with Windows and Android planned.” Opis nigdy nie obiecuje systemów, które jeszcze nie działają.
- Tematy: `music-visualizer`, `audio-visualizer`, `audio-reactive`, `visualizer`, `light-show`, `music`, `beat-detection`, `fft`, `generative-art`, `rust`, `wgpu`, `linux`, `pipewire`. `windows` i `android` dochodzą wraz z obsługą tych systemów.
- `README.md` po angielsku: animacja na samej górze, co to jest, pobieranie, efekty, skróty, pytania (m.in. Bluetooth i prywatność dźwięku), ostrzeżenie o światłoczułości, budowanie ze źródeł. `README.pl.md`: krótka wersja polska.
- Animacje i zrzuty bez cudzej muzyki i bez prywatnych treści z pulpitu.
- Licencja MIT **[C]**. Licencje zależności sprawdzamy przed wydaniem.
- Autorstwo commitów z adresem `noreply` GitHuba, ustawionym tylko w tym repozytorium. Dokumenty robocze przeglądamy przed publikacją i usuwamy z nich dane o prywatnym sprzęcie.
- GitHub Actions: testy przy każdej zmianie. Wydania: na Linuxa AppImage i `.deb`, później instalator Windows i APK.

## 10. Etapy

Każdy etap kończy się działającym programem i komendą testową.

1. Linux: diagnostyka przechwytywania dźwięku w terminalu. Najpierw sprawdzamy największą niewiadomą.
2. Linux: analiza, okno, Abyss, pasek i ustawienia. Potem publikacja repozytorium.
3. Fireflies, Fireworks, Aurora (po jednym), potem Surprise. Do tego czasu niegotowe efekty nie są widoczne w menu.
4. Windows: loopback WASAPI, instalator.
5. Android 10+: mały moduł Kotlin z `AudioPlaybackCapture` (zgoda w okienku systemowym) i mikrofon po wyborze użytkownika; obsługa dotykiem. Niektóre aplikacje blokują przechwytywanie.

Pierwszy plan wykonawczy obejmuje etapy 1–2. Publikacja, pakiety i kolejne etapy dostaną osobne plany.

## 11. Swoboda wykonawcy

Dokładne kolory, liczby cząsteczek, krzywe ruchu, budowa shaderów i podział plików, o ile zachowane są powyższe zachowania i budżet wydajności.
