# iTeach (Nederlands)

**De dagelijkse assistent voor Belgische leerkrachten**: punten invoeren, persoonlijk advies, documenten, oefenbladen, live quizzen, planning over meerdere scholen en uurroosters voor directies. Uw gegevens blijven op uw toestel.

[![CI](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml/badge.svg)](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml)
[![Laatste versie](https://img.shields.io/github/v/release/barracudapps/iTeach)](https://github.com/barracudapps/iTeach/releases/latest)
[![MIT-licentie](https://img.shields.io/github/license/barracudapps/iTeach)](../../LICENSE)

![Rondleiding door iTeach](../screenshots/tour.gif)

[Français](../../README.md) · [Deutsch](../de/README.md) · [English](../en/README.md)

## Waarom iTeach?

- **Minder tijd aan verbeteren en administratie**: snel punten invoeren, automatische gemiddelden en trends, voorgestelde rapportopmerkingen, contactlogboek met ouders, samenvatting voor de klassenraad.
- **Differentiatie en redelijke aanpassingen**: advies op basis van regels (remediëring, IAC/GOK-aanpak, CLB, differentiatie), aangepaste oefenbladen, extra tijd bij quizzen.
- **Lesgeven op meerdere scholen**: dagplanning met reistijden tussen scholen, weekrooster, vervangingsdossier.
- **Belgische context**: kleuteronderwijs tot universiteit, buitengewoon onderwijs, deeltijds beroepsonderwijs, Syntra, volwassenenonderwijs, academies, hogescholen. Beschikbaar in het Frans, Nederlands, Duits en Engels met Belgische woordenschat.

![De vier talen](../screenshots/languages.gif)

## Installatie

Download de laatste versie via [Releases](https://github.com/barracudapps/iTeach/releases/latest).

| Platform | Bestand |
|---|---|
| Windows | `…-setup.exe` |
| macOS | `.dmg` |
| Linux | `.AppImage` of `.deb` |
| Android | `.apk` |
| iOS | Geen kant-en-klaar bestand: ondertekening door Apple is vereist. De CI maakt enkel een **niet-ondertekende** build; onderteken die met uw eigen ontwikkelaarsaccount (Xcode/TestFlight). |

De bestanden zijn nog niet digitaal ondertekend: Windows en macOS kunnen bij de eerste start een waarschuwing tonen.

## Aan de slag

Een wizard in vier stappen vraagt uw naam, uw onderwijsniveaus, uw vakken en uw eerste klas. U kunt ook fictieve **demogegevens** laden om de app te verkennen en ze later verwijderen via Instellingen.

## Functies

### Configureerbaar dashboard

![Dashboard](../screenshots/dashboard.png)

Blokken tonen, verbergen en herschikken: klasgemiddelden, spreiding, evolutie van klas en leerling, leerlingen om op te volgen, advies, *Mijn dag*, komende gebeurtenissen en laatste evaluaties.

### Klassen en leerlingen

![Klassen](../screenshots/classes.png)
![Klas](../screenshots/class.png)

Klassen aanmaken, een leerlingenlijst uit Excel, ProEco of Smartschool plakken, exporteren naar CSV.

### Snel punten invoeren

![Punten invoeren](../screenshots/encode.png)

Met de Belgische methode van het totaal aantal punten, en de vermeldingen **Afw.** (afwezig) en **Vrijst.** (vrijgesteld), die niet meetellen in het gemiddelde.

### Leerlingenfiche, advies en opvolging

![Leerling](../screenshots/student.png)

Voortgangsgrafiek, redelijke aanpassingen, advies op basis van regels (geen AI), voorgestelde rapportopmerkingen, contactlogboek met ouders en overdrachtsfiche. Dit zijn hulpmiddelen en vervangen uw professionele oordeel niet.

### Documenten en samenwerking

![Documenten](../screenshots/documents.png)

Documenten centraliseren en delen; samenwerkingspakketten (`.iteach`) worden versleuteld zodra ze leerlinggegevens bevatten.

### Generator voor oefenbladen, toetsen en huiswerk

![Generator](../screenshots/generator.png)

13 soorten oefeningen, 3 niveaus, correctiesleutel, aangepaste versie voor redelijke aanpassingen en een vragenbank.

### Live quizzen ("In de klas")

![Live](../screenshots/live.png)

Meerkeuze, juist/fout, korte vraag, numeriek, peiling en woordenwolk; in het tempo van de leerkracht of van de leerling; anonieme vragen en exit tickets; document downloaden; extra tijd voor leerlingen met aanpassingen; resultaten omzetten in punten. Ook: eerlijke willekeurige beurtkeuze, groepen (willekeurig, heterogeen, homogeen) en timer.

**Zo werkt het**

1. Verbind met dezelfde wifi als de leerlingen, of zet uw eigen hotspot aan (iTeach toont een wifi-QR-code).
2. Start een sessie: iTeach toont een QR-code en een toegangssleutel.
3. De leerlingen scannen de QR-code met hun camera en geven de sleutel in. Niets te installeren.
4. Leid de quiz en bekijk de resultaten live.

Beperking: het lokale verkeer gebruikt gewone **HTTP**; gebruik een vertrouwd netwerk, zoals uw eigen hotspot.

### Planning

![Planning](../screenshots/planning.png)

Dagplanning met reistijden tussen scholen (gewoon verkeer of Belgische spitsuren), "ik ben hier op dit uur" als vertrekpunt, reiscalculator (thuis, scholen, medische onderzoeken, uitstappen), vertrekuur voor uitstappen, weekrooster, plaatsen met geocodering en rooster delen via link, sms of QR-code. Reistijden zijn **schattingen**.

### Directiemodus

![Directie](../screenshots/direction.png)

Genereert uurroosters voor meerdere scholen met beperkingen: beschikbaarheid, maximale lesopdracht, speciale lokalen, dubbele lesuren, co-teaching, reistijd tussen scholen, vrije woensdagnamiddag en zo weinig mogelijk tussenuren. Een conflictrapport toont wat niet kon worden ingepland. Elke leerkracht krijgt zijn rooster als **sms-link** die iTeach opent en het rooster invult (op Android moet u de link soms plakken). De **bezettingscontrole voor activiteiten** controleert de verhouding leerlingen/begeleiders, vereiste kwalificaties (EHBO, redder), reeds bezet personeel en doet suggesties. De verhoudingen zijn indicatief: elk schoolbestuur bepaalt ze zelf.

### Instellingen

![Instellingen](../screenshots/settings.png)

## Veiligheid en privacy

Gegevens worden enkel lokaal bewaard: geen account, geen server, geen telemetrie. Optionele versleuteling (Argon2id + XChaCha20-Poly1305), vergrendelscherm en versleutelde back-ups. Live quizzen blijven op het lokale netwerk en zijn beschermd met een toegangssleutel. Roosterlinks bevatten nooit leerlinggegevens. Zie [SECURITY.md](../../SECURITY.md) (in het Frans).

## Updates

Een getagde versie start de tests; enkel als die slagen, wordt de release gepubliceerd. De desktop-app detecteert en installeert de update. Op Android installeert u de nieuwe `.apk`.

## Ontwikkeling

```bash
cargo test -p iteach-core --all-features
cargo run -p iteach
```

Omgevingsvariabelen: `ITEACH_DEMO`, `ITEACH_PAGE`, `ITEACH_TODAY`, `ITEACH_DATA_DIR`. Bijdragen: zie [CONTRIBUTING.md](../../CONTRIBUTING.md) (in het Frans).

## Licentie

[MIT](../../LICENSE)
