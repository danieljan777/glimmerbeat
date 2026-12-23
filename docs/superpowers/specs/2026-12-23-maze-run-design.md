# Bieg przez labirynt (projekt)

Status: do akceptacji.

Oznaczenia: **[U]** decyzja użytkownika, **[C]** propozycja Claude do poprawienia.

## Po co

Wrażenie biegu przez kolorowy, mleczny jak zorza labirynt, w rytm muzyki **[U]**. Miarą sukcesu jest to, że wciąga i że czuć pęd, a zakręty „trafiają w muzykę”.

## Zakres

Nowy efekt **Labirynt / Maze**, klawisz `9` **[C]**. Widok z oczu biegnącego, bez widocznej postaci **[U]**.

Poza zakresem: sterowanie przez człowieka, przeszkody, punkty, widoczna postać, inne scenerie.

## Podejścia do widoku

| Widok | Zalety | Wady |
|---|---|---|
| **A. Z oczu biegnącego (wybrane [U])** | najmocniej wciąga, najwięcej pędu | nie widać biegacza |
| B. Zza pleców postaci | bohater do śledzenia | osobna animacja biegu |
| C. Z góry | hipnotyczny, widać labirynt | brak wrażenia biegu |

## Co widać [C]

- Korytarze z wysokimi ścianami ze światła: miękkie, mleczne wstęgi jak w zorzy, płynnie przelewające się kolorami. To celowo nie są kwadratowe piksele.
- Podłoga ciemna, z rozmytym odbiciem ścian; nad korytarzem ciemne niebo z gwiazdami.
- Dal tonie w kolorowej mgle. W bocznych przejściach prześwituje światło sąsiednich korytarzy.
- Lekkie kołysanie kroku.
- Labirynt nie ma końca i nie wraca widocznie do tego samego układu.

## Muzyka [C]

| Sygnał | Reakcja |
|---|---|
| tempo | prędkość biegu i rytm kroków; bez tempa spokojny trucht |
| uderzenie | zakręt zaczyna się na uderzeniu; ściany krótko jaśnieją |
| bas | ściany świecą mocniej i jakby oddychają |
| średnie | wstęgi na ścianach falują szybciej |
| wysokie | iskry w powietrzu |
| brzmienie | zestaw kolorów, zmieniany powoli |
| skok głośności | przyspieszenie na kilka sekund, najwyżej raz na 8 s |
| cisza | wolny spacer, przygaszone ściany |

Zakręt nie wypada przy każdym uderzeniu, tylko co kilka, na skrzyżowaniach. Jest płynny i trwa mniej więcej jedno uderzenie, żeby nie kręciło się w głowie.

## Wspólne

- W menu po polsku i angielsku; wybór zapamiętywany.
- Ta sama poświata i ochrona przed błyskami co w pozostałych efektach.
- Sposób rysowania i podział kodu: decyzja wykonawcy.

## Testy i wymagania

- Biegnący nigdy nie przechodzi przez ścianę i nie trafia w ślepy zaułek.
- Zakręty zaczynają się na uderzeniu (w granicach 0,1 s), gdy muzyka ma stały rytm.
- Bez rytmu i w ciszy bieg trwa dalej.
- Godziny działania nie zwiększają zużycia pamięci i nie psują obrazu.
- Vulkan i OpenGL; okna wąskie, bardzo szerokie i 0×0 bez błędu.
- Czas klatki przy 2560×1440 i średniej jakości poniżej 16 ms; co najmniej 59 klatek/s na pełnym ekranie.
- Obrazy poglądowe do akceptacji przed wstawieniem do programu.
