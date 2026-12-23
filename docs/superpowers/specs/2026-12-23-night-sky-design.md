# Nocne niebo — scena z gwiazdami, Drogą Mleczną i zorzą (projekt)

Status: do akceptacji.

Oznaczenia: **[U]** decyzja użytkownika, **[C]** propozycja Claude do poprawienia.

## Po co

Pierwsza ze scen „filmowych” **[U]**: ciemna noc i gwieździste niebo, które zmienia się w rytm muzyki, zorza polarna, Droga Mleczna mieniąca się różnymi kolorami **[U]**. Ma przyciągać wzrok i wyraźnie „słyszeć” muzykę. Od niej zależy, czy taki styl scen się podoba.

## Podejścia

| Podejście | Zalety | Wady |
|---|---|---|
| A. Sceny rysowane na żywo | reagują na muzykę, nie zapętlają się, lekkie | nie wyglądają jak nagranie, każdą trzeba zbudować |
| B. Nagrane filmiki | mogą wyglądać realistycznie | reagują tylko tempem i kolorem, powtarzają się, dużo ważą, licencje |
| **C. Najpierw A, potem odtwarzacz filmów użytkownika (wybrane [U])** | szybki efekt, a filmiki dojdą później | dwa etapy |

Kolejne sceny, każda z osobnym projektem: tęcza po deszczu, rosnące drzewo, ulica z tańczącą osobą w słuchawkach, biegacz ze zmieniającą się scenerią **[U]**.

## Co widać [C]

- U dołu czarna sylwetka wzgórz i świerków, która daje skalę.
- Gwiazdy jako świecące kwadratowe piksele, w stylu tancerki.
- Trzy widoki, które przenikają jeden w drugi przez około 4 s:

| Widok | Obraz | Bas | Uderzenie | Wysokie |
|---|---|---|---|---|
| Gwiazdy | gęste niebo powoli się obraca | większe gwiazdy lekko puchną | fala blasku przebiega po niebie | migotanie |
| Droga Mleczna | ukośny pas pyłu i gwiazd w wielu kolorach | pas jaśnieje | kolory przesuwają się wzdłuż pasa | iskrzenie w pasie |
| Zorza | falujące wstęgi nad wzgórzami | wstęgi się wydłużają | przez wstęgi idzie fala | drobne prążki |

- Kolory zależą od brzmienia i różnią się w różnych miejscach nieba.
- Mocne uderzenie: czasem spadająca gwiazda, nie częściej niż co 2 s.
- Widok zmienia się na uderzeniu co 30–60 s, a także przy skoku głośności, nie częściej niż co 15 s.
- Cisza: spokojne, chłodne niebo, powolny ruch, kolory stoją.

## Jak to działa [C]

- Nowy efekt `NightSky` w `crates/effects/src/sky/`, liczony na karcie graficznej.
- W menu „Night sky” / „Nocne niebo”, klawisz `4` (miejsce przewidziane dla zorzy).
- Ta sama poświata i ochrona przed błyskami co w pozostałych efektach; wybór efektu jest zapamiętywany.

## Poza zakresem

Pozostałe sceny, odtwarzacz filmów, deszcz i tęcza, wybór widoku z menu.

## Testy i wymagania

- Każdy widok rysuje się poza ekranem (Vulkan i OpenGL), a obraz jest powtarzalny przy tym samym ziarnie.
- Zmiana widoku nie następuje częściej niż wynika z zasad powyżej; cisza jej nie wywołuje.
- Rozmiar okna 1×1 i wąskie okno nie powodują błędu.
- Co najmniej 59 klatek/s na pełnym ekranie na zintegrowanej karcie.
- Wygląd ocenia użytkownik na obrazach poglądowych, zanim ruszy dopracowywanie.
