# Pięć nowych efektów (projekt)

Status: do akceptacji.

Oznaczenia: **[U]** decyzja użytkownika, **[C]** propozycja Claude do poprawienia.

## Po co

Więcej do wyboru i na różne nastroje: spokojne, imprezowe, hipnotyczne **[U]**. Miarą sukcesu jest przyjemność z patrzenia, a każdy efekt ma wyraźnie „słyszeć” muzykę.

## Zakres

Świetliki, Fajerwerki, Kręgi na wodzie, Tunel, Kalejdoskop **[U]**. Zorza z listy użytkownika jest już widokiem sceny „Nocne niebo”, więc nie powstaje drugi raz **[C]**.

Poza zakresem: tęcza, drzewo, ulica, biegacz, odtwarzacz filmów, tryb Niespodzianka.

## Podejścia

| Podejście | Zalety | Wady |
|---|---|---|
| **A. Wspólny projekt, dwie tury (wybrane [U])** | mniej zatwierdzania, wspólny kod w grupie | uwagi do wyglądu dopiero po turze |
| B. Każdy efekt osobno | pełna kontrola | dużo zatwierdzeń |
| C. Równolegli agenci | szybciej | drożej, niespójny styl |

**Tura 1:** Świetliki, Fajerwerki, Kręgi. **Tura 2:** Tunel, Kalejdoskop. Po każdej turze użytkownik ogląda obrazy poglądowe, zanim efekty trafią do programu **[C]**.

## Efekty

Styl jak w tancerce i niebie: gładkie świecące kropki i ciągłe linie na prawie czarnym tle, rysowane w pełnej rozdzielczości okna (FullHD, 2K, 4K). Pierwsza wersja z kwadratowymi pikselami została odrzucona 2026-12-23. Kolor zależy od brzmienia i jest różny w różnych miejscach **[C]**.

| Efekt | Klawisz | Co widać [U] | Muzyka [U], szczegóły [C] | Cisza [C] |
|---|---|---|---|---|
| Świetliki / Fireflies | `2` | ciepłe punkciki w ciemności, z poświatą i w trzech odległościach | bas rozpycha rój od środka, wysokie tony zapalają pojedyncze mrugnięcia | rój zwalnia i zbiera się, świeci słabo |
| Fajerwerki / Fireworks | `3` | rakieta, wybuch, opadające i gasnące iskry nad czarną linią horyzontu | mocne uderzenie to wybuch, jego siła to rozmiar, brzmienie to kolor; skok głośności to salwa | brak nowych wybuchów, ostatnie iskry gasną, zostaje ciemne niebo |
| Kręgi na wodzie / Ripples | `6` | tafla wody widziana pod kątem, deszcz, rozchodzące się okręgi z odbitym światłem | bas to duży krąg, wysokie tony to drobne krople | rzadka, cicha kropla co kilka sekund |
| Tunel / Tunnel | `7` | pierścienie lecące w stronę widza, środek lekko błądzi | tempo to prędkość lotu (bez tempa: spokojna), bas to szerszy pierścień, uderzenie to jaśniejszy | powolny lot przez ciemne pierścienie |
| Kalejdoskop / Kaleidoscope | `8` | symetryczne wzory ze świetlnych nitek, powoli się przekształcające | środek zmienia kształt, bas rozchyla wzór, wysokie tony zmieniają kolory, co pewien czas na uderzeniu zmienia się liczba odbić | wzór prawie stoi i przygasa |

Fajerwerki nie mają więcej niż 8 wybuchów naraz **[C]**. Liczba świetlików, iskier i kropli jest ograniczona z góry i zależy od jakości.

## Wspólne

- W menu po polsku i angielsku, w kolejności klawiszy; wybór zapamiętywany.
- Ta sama poświata i ochrona przed błyskami co w pozostałych efektach.
- Ukryty efekt stoi; po powrocie nie przeskakuje.
- Sposób rysowania i podział kodu: decyzja wykonawcy.

## Testy i wymagania

- Każdy efekt rysuje się poza ekranem na Vulkan i OpenGL; to samo ziarno daje ten sam obraz.
- Reakcje z tabeli sprawdzone testem (np. bas rozpycha rój, bez uderzeń nie ma wybuchów).
- Okna 1×1, 0×0, wąskie i bardzo szerokie nie powodują błędu.
- Głośna muzyka nie zalewa ekranu bielą.
- Czas klatki przy 2560×1440 i średniej jakości poniżej 16 ms; co najmniej 59 klatek/s na pełnym ekranie.
- README z opisem i animacją dla każdej tury.
