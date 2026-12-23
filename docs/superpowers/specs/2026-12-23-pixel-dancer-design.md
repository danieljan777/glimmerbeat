# Stardust — tancerka z pikseli (projekt)

Status: zaakceptowany 2026-12-23.

Oznaczenia: **[U]** decyzja użytkownika, **[C]** propozycja Claude do poprawienia.

## 1. Po co

Obok efektów abstrakcyjnych mają powstać przyciągające wzrok sceny „filmowe” **[U]**. Pierwsza to trójwymiarowa tancerka zbudowana z widocznych małych pikseli, tańcząca w rytm tego, co gra komputer **[U]**. Miarą sukcesu jest to, że chce się na nią patrzeć i widać, że tańczy do tej muzyki.

Nazwa: **Stardust** („Gwiezdny pył”) **[C]**.

## 2. Zakres

Etap 1 to sceny rysowane na żywo, zaczynając od tancerki. Etap 2 to odtwarzacz klipów (kilka pętli w programie oraz folder użytkownika) **[U]**; dostanie osobny projekt.

Poza zakresem tego etapu: odtwarzanie filmów, kilka tancerek naraz, wczytywanie własnych nagrań ruchu, realistyczna postać.

## 3. Rozważane podejścia do ruchu

| Podejście | Zalety | Wady |
|---|---|---|
| **A. Nagrania ruchu ludzi (wybrane [U])** | naturalny taniec, ciężar ciała | potrzebne tempo muzyki i dobór nagrań |
| B. Figury zaprogramowane | proste, bez cudzych danych | ruch robota, szybko się nudzi |
| C. Gotowe animowane modele 3D | ładne od razu | licencje zwykle nie pozwalają dołożyć plików do publicznego repozytorium |

## 4. Co widać

- Sylwetka z kwadratowych, świecących pikseli na niewidzialnym szkielecie; zwiewna spódnica i koński ogon z pikseli, które ciągną się za ruchem **[C]**.
- Kamera powoli krąży wokół postaci; pod nią słabo widoczna podłoga z punktów **[C]**.
- Kolor podąża za brzmieniem (`tone`), jak w Otchłani.
- Bas: piksele jaśnieją i lekko puchną. Wysokie: iskry odrywające się od dłoni i włosów.
- Uderzenia: kroki trafiają w puls muzyki.
- Skok głośności: postać rozsypuje się w chmurę i składa w ciągu około 2 s, nie częściej niż co 15 s **[C]**.
- Cisza: ruch zwalnia do zatrzymania, piksele opadają jak pył, potem unoszą się, gdy muzyka wraca.

## 5. Skąd ruch

Baza Carnegie Mellon University (mocap.cs.cmu.edu), w konwersji BVH z cgspeed.com. Według opisu konwersji dane są wolne do użytku w projektach badawczych i komercyjnych.

- Wybieramy kilka fragmentów tanecznych; do repozytorium trafia tylko mały plik z przetworzonymi pozycjami stawów, z podziękowaniem wymaganym przez CMU w README.
- Przed dodaniem danych sprawdzamy licencję u źródła.
- Pobranie plików wymaga osobnej zgody użytkownika (nazwa, źródło, rozmiar).
- Każdy fragment ma ręcznie zapisane momenty kroków, żeby dało się je zgrać z muzyką.

## 6. Jak to działa

| Część | Zmiana |
|---|---|
| `analysis` | nowe: tempo (70–180 BPM), faza uderzenia i pewność oszacowania |
| `effects` | nowy efekt `Stardust`: wczytanie ruchu, szkielet, piksele, rysowanie |
| `app` | pozycja w menu efektów, klawisz `5` (klawisze `1`–`4` są już przypisane) |

- Tempo odtwarzania ruchu dopasowuje się do muzyki w granicach 0,75–1,35 prędkości nagrania; przy niepewnym tempie ruch ma prędkość naturalną i tylko akcentuje uderzenia.
- Zmiana fragmentu tańca następuje na uderzeniu, z płynnym przejściem.
- Poświata i ochrona przed błyskami działają jak dla Otchłani.
- Otchłań pozostaje efektem domyślnym; wybrany efekt jest zapamiętywany.

## 7. Wymagania i testy

- Nadal co najmniej 59 klatek/s na pełnym ekranie na zintegrowanej karcie; sam efekt ma być lekki (orientacyjnie 20 tys. pikseli przy średniej jakości, mniej przy niskiej).
- Tempo: metronom 90, 120 i 150 BPM rozpoznany z dokładnością 3%; cisza nie daje tempa.
- Szkielet: testy na małym sztucznym pliku ruchu.
- Rysowanie poza ekranem: obraz niepusty i powtarzalny przy tym samym ziarnie.
- Wygląd i taniec ocenia użytkownik.

## 8. Etapy

1. Tempo muzyki widoczne w diagnostyce w terminalu. Największa niewiadoma, więc pierwsza.
2. Tancerka z jednego nagrania na ekranie, jeszcze bez zgrania z muzyką.
3. Zgranie z rytmem i kilka fragmentów tańca.
4. Rozsypywanie, iskry, cisza i dopracowanie wyglądu.
