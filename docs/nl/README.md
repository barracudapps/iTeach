# iTeach (Nederlands)

**De dagelijkse assistent voor Belgische leerkrachten**: punten invoeren, persoonlijk advies, documenten, oefenbladen, live quizzen, planning over meerdere scholen en uurroosters voor directies. Uw gegevens blijven op uw toestel.

[![CI](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml/badge.svg)](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml)
[![Laatste versie](https://img.shields.io/github/v/release/barracudapps/iTeach)](https://github.com/barracudapps/iTeach/releases/latest)
[![MIT-licentie](https://img.shields.io/github/license/barracudapps/iTeach)](../../LICENSE)

![Rondleiding door iTeach](../screenshots/tour.gif)

**Presentatievideo (36 s, Franstalig)** : klik op de afbeelding om ze af te spelen. Verticaal formaat voor sociale media: [iteach-promo-9x16.mp4](../video/iteach-promo-9x16.mp4).

[![Presentatievideo van iTeach](../video/poster-16x9.jpg)](../video/iteach-promo-16x9.mp4)

[Français](../../README.md) · [Deutsch](../de/README.md) · [English](../en/README.md)

## Waarom iTeach?

- **Minder tijd aan verbeteren en administratie**: snel punten invoeren, automatische gemiddelden en trends, voorgestelde rapportopmerkingen, contactlogboek met ouders, samenvatting voor de klassenraad.
- **Differentiatie en redelijke aanpassingen**: advies op basis van regels (remediëring, IAC/GOK-aanpak, CLB, differentiatie), aangepaste oefenbladen, extra tijd bij quizzen.
- **Leerprofielen**: behoeften aangeven (dyslexie, ADHD, kleurenblindheid...) en dezelfde inhoud in een aangepaste presentatie krijgen, per profiel of per leerling.
- **Niets vergeten**: agenda met officiële vakanties en `.ics`-export, meldingen, herinneringen en taken.
- **Lesgeven op meerdere scholen**: dagplanning met reistijden tussen scholen, weekrooster, afdrukbaar dossier voor de vervanger.
- **Onzichtbaar werk**: werktijd bijhouden met avonden, weekends en vakanties, afgezet tegen een persoonlijke weekgrens.
- **Sporen voor oudercontacten en klassenraden**: feitelijke, gedateerde observaties met één klik en een afdrukbare fiche voor de klassenraad.
- **Werkbladen op basis van een foto**: een oud papieren werkblad of een toets fotograferen en er een bewerkbaar werkblad van maken (de tekst wordt op het toestel gelezen).
- **Oudercontacten**: automatisch gegenereerde tijdsloten (pauzes, lokaal), gezinnen toegewezen met voorrang voor op te volgen leerlingen, afdrukbaar schema en agenda-export zonder leerlingnamen.
- **DAccE (Franse Gemeenschap)**: per leerling een samenvatting om over te nemen in de officiële toepassing van de Fédération Wallonie-Bruxelles (het begeleidingsdossier van de leerling), zonder enige diagnose.
- **Belgische context**: kleuteronderwijs tot universiteit, buitengewoon onderwijs, deeltijds beroepsonderwijs, Syntra, volwassenenonderwijs, academies, hogescholen. Beschikbaar in het Frans, Nederlands, Duits en Engels met Belgische woordenschat.

![De vier talen](../screenshots/languages.gif)

## Installatie

Download de laatste versie via [Releases](https://github.com/barracudapps/iTeach/releases/latest).

| Platform | Bestand |
|---|---|
| Windows | `…-setup.exe` |
| macOS | `.dmg` |
| Linux | `.AppImage` of `.deb` |
| Android | `.apk` / `.aab` |
| iOS | Geen kant-en-klaar bestand: ondertekening door Apple is vereist. De CI maakt enkel een **niet-ondertekende** build; onderteken die met uw eigen ontwikkelaarsaccount (Xcode/TestFlight). |

De bestanden zijn nog niet digitaal ondertekend: Windows en macOS kunnen bij de eerste start een waarschuwing tonen.

Android: de release bevat een **ondertekende AAB** (Play Store) en een **`.apk`** (rechtstreekse installatie), zodra de uploadsleutel is ingesteld (zie [CONTRIBUTING.md](../../CONTRIBUTING.md), in het Frans). Het Windows-installatieprogramma gebruikt de WebView2-bootstrapper (i.p.v. ongeveer 130 MB offline), de release-bestanden zijn ongeveer 20 % lichter en Android-builds zijn release-builds.

## Aan de slag

Een wizard in vier stappen vraagt uw naam, uw onderwijsniveaus, uw vakken en uw eerste klas. U kunt ook fictieve **demogegevens** laden om de app te verkennen en ze later verwijderen via Instellingen. Daarna volgt een **rondleiding**; die kunt u overslaan en opnieuw starten via de knop "?" of in Instellingen.

De hoofdnavigatie bevat onder meer: *Dashboard*, *Klassen*, *Punten invoeren*, *In de klas*, *Aanwezigheden*, *Observaties*, *Klasagenda*, *Werktijd*, *Oudercontacten*, *Jaarplanning*, *Vervanger*, *Agenda*, *Documenten*, *Oefenbladen*, *Planning*, *Directie* en *Instellingen*. Op gsm staan de secundaire onderdelen onder **"Meer"**.

## Functies

### Configureerbaar dashboard

![Dashboard](../screenshots/dashboard.png)

Blokken tonen, verbergen en herschikken: klasgemiddelden, spreiding, evolutie van klas en leerling, leerlingen om op te volgen, advies, *Mijn dag*, komende gebeurtenissen en laatste evaluaties.

### Klassen en leerlingen

![Klassen](../screenshots/classes.png)
![Klas](../screenshots/class.png)

Klassen aanmaken, een leerlingenlijst uit Excel, ProEco of Smartschool plakken, exporteren naar CSV.

### Rapporten

- Afdrukbare rapporten per periode of voor het hele jaar: punten per vak, klasgemiddelde, afwezigheden, aanpasbare commentaar en handtekeningvakken.

### Back-ups en synchronisatie

- Dagelijkse automatische back-up (versleuteld zoals je gegevens) en, op de computer, synchronisatie via een iCloud-, OneDrive-, Google Drive- of Dropbox-map: altijd versleuteld, en niets wordt automatisch overschreven.

### Uitstappen

- Volledig dossier vanuit de agenda: toestemmingen van de ouders, kostprijs per leerling en betalingen, begeleiders, checklist; afdrukbare strookjes (in de taal van het gezin), daglijst met medische info en betalingsoverzicht.

### Leerlingen om op te volgen

- Vroegtijdige signalen (resultaten, daling, afwezigheden, noden zonder plan, geen oudercontact, herhaalde observaties en vermoeden van pesten, met de suggestie het protocol van de school toe te passen) met uitleg en concrete acties; een hulpmiddel, geen oordeel.

### Klasplan

Op de klaspagina kun je met het **klasplan** de leerlingen indelen zoals in je lokaal.

- Kies het aantal **rijen en kolommen** en markeer **gangen** (lege kolommen of plaatsen).
- **Slepen en neerzetten** van een leerling naar een plaats, of **tik op twee plaatsen om ze te wisselen** (handig op tablet en gsm).
- **Automatisch plaatsen**: alfabetisch, willekeurig, **gemengde niveaus** of **noden eerst** (slechtziendheid, gehoorbeperking en ADHD vooraan).
- **Paren om te scheiden** instellen: de automatische plaatsing zet ze uit elkaar.
- Het plan kan **afgedrukt** worden, bv. voor een vervanger.

### Snel punten invoeren

![Punten invoeren](../screenshots/encode.png)

Met de Belgische methode van het totaal aantal punten, en de vermeldingen **Afw.** (afwezig) en **Vrijst.** (vrijgesteld), die niet meetellen in het gemiddelde.

### Evaluatieroosters

- Herbruikbare rubrieken met gewogen criteria en vier niveaus (niet verworven, in ontwikkeling, verworven, beheerst) met descriptoren; kant-en-klare modellen.
- Eén tik per criterium: de score wordt berekend en ingevoerd, met voorgestelde feedback; verdeling per criterium en afdrukbare roosters.
- **Opmerkingenbank**: suggesties per criterium en niveau met één klik ingevoegd, eigen opmerkingen die worden bewaard en hergebruikt (de meest gebruikte eerst) en automatisch samengestelde feedback (sterktes, werkpunten) op basis van de niveaus van de leerling.

### Aanwezigheden

- Aanwezigheden opnemen per les of per halve dag: aanwezig, afwezig, te laat of gewettigd; "Iedereen aanwezig" en "Vorige kopiëren".
- Telling per halve dag met waarschuwingen bij 5 ongewettigde halve dagen en bij de meldingsdrempel (9 in de Franse Gemeenschap; de regels verschillen in Vlaanderen en de Duitstalige Gemeenschap); CSV-export, afdrukbaar overzicht en samenvatting op de leerlingenfiche.

### Klasagenda

- Per les: leerstof, taak en deadline, vervolg en gebruikte documenten; "waar waren we gebleven?".
- Komende taken op het dashboard, waarschuwing bij overvolle dagen, export voor de inspectie en takenlijst als tekst.

### Jaarplanning

- Lessenreeksen per klas en vak, automatisch verdeeld over de lestijden die echt beschikbaar zijn (lesrooster, officiële vakanties, lesvrije dagen); tijdlijn en "voor/achter" op basis van de klasagenda.

### Handelingsplan (PIA)

- Sterktes, moeilijkheden, doelen met deadline en status, redelijke aanpassingen (voorgesteld op basis van de noden), partners (CLB…), herinnering voor de bespreking en afdrukbaar document.

### DAccE voorbereiden

- Op de leerlingenfiche vindt u het kaartje **"DAccE voorbereiden"**. Het DAccE (*Dossier d'accompagnement de l'élève*) is het begeleidingsdossier van de leerling van de Fédération Wallonie-Bruxelles (Franse Gemeenschap). iTeach maakt een samenvatting per rubriek om te **kopiëren** in de officiële toepassing of af te drukken.
- Rubrieken naar keuze: moeilijkheden en sterktes, redelijke aanpassingen, doelen en begeleidingsacties, observaties (tellingen), aanwezigheden. De **cijfers** staan standaard uit: het DAccE neemt geen punten over.
- Enkel pedagogische maatregelen: **geen diagnose**, geen partners uit het IAP/PIA en geen vermoeden van pesten; uw vrije notities enkel als u erom vraagt.

### Berichten aan ouders

- Kant-en-klare en eigen sjablonen, automatisch ingevuld, in de taal van het gezin (NL, FR, DE, EN); openen in je mailprogramma of kopiëren. iTeach verstuurt zelf niets.

### Observaties

- Snelle invoer per leerling: één tik op een label (participatie, inzet, hulpvaardigheid, vooruitgang, huiswerk niet afgegeven, materiaal vergeten, te laat, gsm, conflict, vermoeden van pesten...) en een soort (positief, aandachtspunt, incident) en de observatie is van vandaag; met "Uitwerken" voeg je de feiten, de opvolging en "ouders ingelicht" toe.
- Schrijf waarneembare feiten, geen oordelen: ouders kunnen deze notities inkijken.
- Regel "Op te volgen": minstens 3 aandachtspunten of incidenten in 30 dagen, of een vermoeden van pesten in de laatste 60 dagen. Een denkpiste, geen oordeel.
- Op de leerlingenfiche vat een kaartje de laatste 30 dagen en het totaal samen.

### Fiche voor de klassenraad

- Afdrukbare fiche (A4 liggend) voor de hele klas: algemeen gemiddelde, vakken niet geslaagd, afwezigheden (halve dagen), observaties, PIA en opvolging.
- Lege kolommen "Advies" en "Beslissing" om tijdens de klassenraad in te vullen. Vertrouwelijk: niet verspreiden aan leerlingen of ouders.

### Oudercontacten

- Pagina **Oudercontacten**: datum, uren, duur van de tijdsloten, marge, pauzes en lokaal; de tijdsloten worden **automatisch gegenereerd**.
- Handmatige of **automatische** toewijzing (eerst de op te volgen leerlingen, met observaties of PIA, daarna alfabetisch); tijdslot "gedaan" en privénotitie.
- **Afdrukbaar schema** (vertrouwelijk, kolom voor handgeschreven opmerkingen) en **`.ics`-export** van uw tijdsloten voor uw agenda: de export bevat **geen enkele leerlingnaam**.

### Leerlingenfiche, advies en opvolging

![Leerling](../screenshots/student.png)

Voortgangsgrafiek, redelijke aanpassingen, advies op basis van regels (geen AI), voorgestelde rapportopmerkingen, contactlogboek met ouders en overdrachtsfiche. Dit zijn hulpmiddelen en vervangen uw professionele oordeel niet.

### Documenten en samenwerking

![Documenten](../screenshots/documents.png)

Documenten centraliseren en delen; samenwerkingspakketten (`.iteach`) worden versleuteld zodra ze leerlinggegevens bevatten.

### Punten uitwisselen (directie en collega's)

Op verzoek en telkens met toestemming van de leerkracht: een aanvraaglink (zonder leerlingengegevens) wordt per sms of e-mail verstuurd; de leerkracht kiest klas en periode en deelt een beperkt overzicht (namen, evaluaties, punten) via het schoolnetwerk met een versleutelde lokale server voor eenmalig gebruik (sleutel enkel in de aanbiedingslink, stopt na één download of 10 minuten) of in een `.iteach`-bestand dat altijd een wachtwoord vereist. De ontvanger krijgt een directieweergave (enkel lezen, met gemiddelden) of voegt het samen met een eigen klas (leerlingen herkend op naam, geen dubbels bij nieuwe import, conflicten getoond). Stuur deze links enkel naar bevoegde personen.

### Generator voor oefenbladen, toetsen en huiswerk

![Generator](../screenshots/generator.png)

13 soorten oefeningen, 3 niveaus, correctiesleutel, aangepaste versie voor redelijke aanpassingen en een vragenbank.

- **Maken op basis van een foto**: fotografeer een oud werkblad of een papieren toets; iTeach leest de tekst **op het toestel** (zonder internet; de foto wordt niet verzonden of bewaard), stelt de vragen voor (meerkeuze, juist/fout, invulzinnen, open vragen) om na te lezen en voegt ze toe aan de vragenbank of maakt er meteen een werkblad van, in dezelfde volgorde, met aangepaste versie, versies A/B en correctiesleutel. Herkende talen: Frans, Nederlands, Duits, Engels.

### Leerprofielen en differentiatie

![Leerlingenfiche, licht thema](../screenshots/student-light.png)

Geef op de fiche van elke leerling zijn behoeften aan: **dyslexie, dyscalculie, dyspraxie, kleurenblindheid, slechtziendheid, ADHD, ASS, gehoorbeperking, anderstalige nieuwkomer, hoogbegaafdheid**. Inhoud en oefeningen blijven **dezelfde voor iedereen**; enkel de **presentatie** past zich aan: groot lettertype, dyslexievriendelijk lettertype, leesliniaal, opsplitsing in stappen, één oefening per pagina, kleurenblindveilige kleuren, hoog contrast, grotere antwoordzones, rekenhulpmiddelen, pictogrammen, expliciete stappen, uitdagingsonderdeel en extra tijd.

- **Generator**: met één klik één **versie per profiel** of een **benoemde kopie per leerling**.
- **Live quizzen** passen zich aan op de gsm van elke leerling.
- **Documenten** kunnen als "**aangepast voor**" een behoefte worden gemarkeerd en worden dan voorgesteld op de leerlingenfiche.
- **Klastips** per behoefte.

Profielen zijn didactische hulpmiddelen en vervangen geen diagnose of advies van het CLB.

#### Sjablonen per profiel en automatische aanpassing van documenten

- **Instellingen › Sjablonen per profiel**: voor elke leerbehoefte een **aanpasbaar** presentatiesjabloon, met **live voorbeeld**.
- Je eigen **Word (.docx)**-, tekst-, **Markdown**- en **HTML**-documenten worden bij het importeren **automatisch aangepast** voor elk profiel in de gekoppelde klas (of via de knop **"Aanpassen voor profielen"**). De **inhoud blijft dezelfde**; enkel de lay-out verandert: dyslexievriendelijk lettertype en regelafstand, nooit uitgevulde tekst, leesliniaal, groter lettertype, kleurenblindveilige kleuren, hoog contrast, tekst in stukken, één onderdeel per pagina, **opdrachtpictogrammen** bij werkwoorden zoals *lees*, *omcirkel*, *bereken* (in 4 talen), stappen met selectievakjes en grotere antwoordzones.
- De versies worden bewaard in **Documenten** en voorgesteld op de fiche van de betrokken leerlingen.
- Beperking: **pdf's worden niet automatisch aangepast**.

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

### Dossier voor de vervanger

- Bereikbaar via een kaart op de pagina Planning. Noteer eenmalig je algemene informatie, en per klas de routines en noodactiviteiten.
- Bij afwezigheid: kies de periode en de klassen en druk het dossier af of bewaar het: lesrooster dag per dag, "Waar zijn we?" (lopende reeks, laatste lessen, huiswerk), leerlingenlijst en klasplan.
- Praktische aanpassingen (PIA) staan **standaard uit**: zet ze enkel aan als de vervanger ze nodig heeft. Alleen de praktische maatregelen worden afgedrukt, nooit een diagnose, moeilijkheden, partners of notities; een vrije regel die een aandoening noemt, wordt weggelaten.
- Vertrouwelijke voettekst: "Vertrouwelijk document — na gebruik vernietigen".

### Agenda en kalender

![Agenda](../screenshots/agenda.png)
![Agenda, licht thema](../screenshots/agenda-light.png)

- **Maand-** en **weekweergave** van uw gebeurtenissen (uitstappen, klassenraden, oudercontacten, medische onderzoeken...).
- **Officiële schoolvakanties** van de FWB, Vlaanderen en Ostbelgien voor **2026-2027 en 2027-2028**. Opgelet: de kalender van de Duitstalige Gemeenschap verschilt van de hervorming in de FWB.
- **`.ics`-export** naar Google Agenda, Outlook of Apple Agenda, met **herinneringen**; vakantiedagen worden overgeslagen.
- **`.ics`-import** om een bestaande agenda over te nemen.

### Werktijd

- Een chrono (voorbereiding, verbeteren, administratie, vergaderingen, ouders, vorming, andere) of een periode handmatig toevoegen, met optioneel klas en notitie.
- Maakt het werk buiten de lesuren zichtbaar: avonden (na 20 u), weekends en vakanties, naast de gegeven lessen geschat op basis van je lesrooster.
- Optionele persoonlijke weekgrens die je zelf bepaalt, met verdeling per dag en de laatste 8 weken.
- Overzicht op het dashboard en CSV-export. De gegevens blijven op je toestel, tenzij je het bestand zelf exporteert.

### Meldingen, herinneringen en taken

Een **belletje** bundelt de meldingen: **vertrektijd** (volgens het gewone verkeer), komende gebeurtenissen, een **checklist de dag voor een uitstap**, nog in te voeren punten, opvolging van oudercontacten en **taken** die vervallen of te laat zijn. Op de computer stuurt iTeach **systeemmeldingen**; op mobiel verschijnen de meldingen **in de app** (en **`.ics`-alarmen** kunnen op de gsm worden gebruikt).

### Directiemodus

![Directie](../screenshots/direction.png)

Genereert uurroosters voor meerdere scholen met beperkingen: beschikbaarheid, maximale lesopdracht, speciale lokalen, dubbele lesuren, co-teaching, reistijd tussen scholen, vrije woensdagnamiddag en zo weinig mogelijk tussenuren. Een conflictrapport toont wat niet kon worden ingepland. Elke leerkracht krijgt zijn rooster als **sms-link** die iTeach opent en het rooster invult (op Android moet u de link soms plakken). De **bezettingscontrole voor activiteiten** controleert de verhouding leerlingen/begeleiders, vereiste kwalificaties (EHBO, redder), reeds bezet personeel en doet suggesties. De verhoudingen zijn indicatief: elk schoolbestuur bepaalt ze zelf.

### Algemeen zoeken en snelle acties

Druk op **Ctrl+K** (**Cmd+K** op Mac) of op **/**, of klik op de **zoekbalk** bovenaan: vind met een paar letters een leerling, klas, evaluatie, document, pagina of **snelle actie**. Het **dashboard** biedt ook **snelle acties** voor de meest gebruikte handelingen.

### Ongedaan maken

Na het verwijderen van een klas, leerling, evaluatie, gebeurtenis, lesuur, school of taak verschijnt onderaan een melding met de knop **"Ongedaan maken"**: het item wordt hersteld.

### Mobiele versie

<img src="../screenshots/mobile-dashboard.png" width="260"> <img src="../screenshots/mobile-student.png" width="260">

Op gsm geeft een **onderbalk** toegang tot de 4 hoofdonderdelen; de rest zit in het blad **"Meer"**. De aanraakzones zijn groter en de zoekbalk blijft bovenaan zichtbaar.

### Toegankelijkheid

Volledige bediening met het **toetsenbord** (focus altijd zichtbaar, link "Naar de inhoud" om het menu over te slaan), pictogramknoppen met naam voor **schermlezers**, animaties uitgeschakeld als het systeem erom vraagt en een instelbare **tekstgrootte** (80 tot 150 %).

### Instellingen

![Instellingen](../screenshots/settings.png)

### Licht, donker of automatisch thema

![Dashboard, licht thema](../screenshots/dashboard-light.png)

Kies in **Instellingen › Voorkeuren** het **lichte**, **donkere** of **automatische** thema (volgt het systeem). Vergelijk met het donkere [dashboard](#configureerbaar-dashboard) hierboven.

### Rondleiding

Een ingebouwde **rondleiding** stelt de app voor bij de eerste start. U kunt ze op elk moment overslaan en opnieuw starten via de knop **"?"** of in Instellingen.

## Veiligheid en privacy

Gegevens worden enkel lokaal bewaard: geen account, geen server, geen telemetrie. Optionele versleuteling (Argon2id + XChaCha20-Poly1305), vergrendelscherm en versleutelde back-ups. Live quizzen blijven op het lokale netwerk en zijn beschermd met een toegangssleutel. Roosterlinks bevatten nooit leerlinggegevens. Observaties, werktijd en vervangingsdossiers worden lokaal bewaard en net als de rest van je gegevens versleuteld; werktijd wordt nooit verzonden. Werkbladen op basis van een foto worden **op het toestel** gelezen (ingebouwde Tesseract-engine): de foto wordt niet verzonden of bewaard. De agenda-export (`.ics`) van de oudercontacten bevat geen leerlingnamen en de DAccE-samenvatting bevat geen diagnose. Zie [SECURITY.md](../../SECURITY.md) (in het Frans).

## Updates

Een getagde versie start de tests; enkel als die slagen, wordt de release gepubliceerd. De desktop-app detecteert en installeert de update. Op Android installeert u de nieuwe `.apk` via de pagina Releases (ze wordt over de vorige heen geïnstalleerd, zonder gegevensverlies) of gebruikt u de Play Store.

## Ontwikkeling

```bash
cargo test -p iteach-core --all-features
cargo run -p iteach
```

OCR ("Maken op basis van een foto"): de bestanden in `assets/ocr` worden enkel geserveerd door een build met Dioxus CLI (`dx build` / `dx serve`), niet door `cargo run`.

Omgevingsvariabelen: `ITEACH_DEMO`, `ITEACH_PAGE`, `ITEACH_TODAY`, `ITEACH_DATA_DIR`, `ITEACH_THEME` (`light`, `dark` of `auto`), `ITEACH_WINDOW_SIZE` (bv. `400x860`, venstergrootte voor mobiele schermafbeeldingen) en `ITEACH_OCR_TEST=<afbeelding.jpg>` (leest die afbeelding rechtstreeks in "Maken op basis van een foto", om de OCR te testen). Bijdragen: zie [CONTRIBUTING.md](../../CONTRIBUTING.md) (in het Frans).

## Licentie

[MIT](../../LICENSE)

Ingebouwde onderdelen van derden: [tesseract.js](https://github.com/naptha/tesseract.js) en de [Tesseract](https://github.com/tesseract-ocr/tessdata_best)-taalmodellen (Apache-2.0), in `crates/iteach-app/assets/ocr` (zie de [README](../../crates/iteach-app/assets/ocr/README.md) van die map).
