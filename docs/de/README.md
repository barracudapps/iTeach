# iTeach (Deutsch)

**Der tägliche Assistent für Lehrpersonen in Belgien**: Noteneingabe, persönliche Empfehlungen, Dokumente, Arbeitsblätter, Live-Quiz, Planung über mehrere Schulen und Stundenplanerstellung für die Schulleitung. Ihre Daten bleiben auf Ihrem Gerät.

[![CI](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml/badge.svg)](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml)
[![Neueste Version](https://img.shields.io/github/v/release/barracudapps/iTeach)](https://github.com/barracudapps/iTeach/releases/latest)
[![MIT-Lizenz](https://img.shields.io/github/license/barracudapps/iTeach)](../../LICENSE)

![Rundgang durch iTeach](../screenshots/tour.gif)

**Vorstellungsvideo (36 s, auf Französisch)** : Klicken Sie auf das Bild, um es abzuspielen. Hochformat für soziale Netzwerke: [iteach-promo-9x16.mp4](../video/iteach-promo-9x16.mp4).

[![Vorstellungsvideo von iTeach](../video/poster-16x9.jpg)](../video/iteach-promo-16x9.mp4)

[Français](../../README.md) · [Nederlands](../nl/README.md) · [English](../en/README.md)

## Warum iTeach?

- **Weniger Zeit für Korrekturen und Verwaltung**: schnelle Noteneingabe, automatische Durchschnitte und Tendenzen, vorgeschlagene Zeugnisbemerkungen, Elternkontaktprotokoll, Zusammenfassung für die Klassenkonferenz.
- **Differenzierung und angemessene Vorkehrungen**: regelbasierte Empfehlungen (Förderunterricht, individueller Förderplan, PMS, Differenzierung), angepasste Arbeitsblätter, Zeitzuschlag bei Quiz.
- **Lernprofile**: Bedürfnisse hinterlegen (Legasthenie, ADHS, Farbenblindheit ...) und denselben Inhalt in angepasster Darstellung erhalten, pro Profil oder pro Schüler.
- **Nichts vergessen**: Agenda mit offiziellen Ferien und `.ics`-Export, Benachrichtigungen, Erinnerungen und Aufgaben.
- **Unterricht an mehreren Schulen**: Tagesplan mit Fahrzeiten zwischen den Schulen, Wochenstundenplan, druckbares Dossier für die Vertretung.
- **Unsichtbare Arbeit**: Arbeitszeiterfassung mit Abenden, Wochenenden und Ferien im Vergleich zu einer persönlichen Wochengrenze.
- **Belege für Elterngespräche und Klassenräte**: sachliche, datierte Beobachtungen mit einem Klick und ein druckbares Blatt für den Klassenrat.
- **Arbeitsblätter aus einem Foto**: ein altes Arbeitsblatt oder einen Test auf Papier fotografieren und daraus ein bearbeitbares Arbeitsblatt machen (der Text wird auf dem Gerät gelesen).
- **Elternsprechtag**: automatisch erzeugte Zeitfenster (Pausen, Raum), Familien mit Vorrang für Schüler im Blick zugeteilt, druckbarer Plan und Kalenderexport ohne Schülernamen.
- **DAccE (Französische Gemeinschaft)**: pro Schüler eine Zusammenfassung zum Übertragen in die offizielle Anwendung der Fédération Wallonie-Bruxelles (Begleitakte des Schülers), ganz ohne Diagnose.
- **Belgischer Kontext**: Kindergarten bis Universität, Förderschulen, Teilzeitunterricht, Weiterbildung, Akademien, Hochschulen. In Französisch, Niederländisch, Deutsch und Englisch mit belgischem Wortschatz.

![Die vier Sprachen](../screenshots/languages.gif)

## Installation

Laden Sie die neueste Version unter [Releases](https://github.com/barracudapps/iTeach/releases/latest) herunter.

| Plattform | Datei |
|---|---|
| Windows | `…-setup.exe` |
| macOS | `.dmg` |
| Linux | `.AppImage` oder `.deb` |
| Android | `.apk` / `.aab` |
| iOS | Keine installierbare Datei: Eine Apple-Signatur ist erforderlich. Die CI erzeugt nur eine **unsignierte** Version; signieren Sie sie mit Ihrem eigenen Entwicklerkonto (Xcode/TestFlight). |

Die Dateien sind noch nicht digital signiert; Windows und macOS können beim ersten Start eine Warnung anzeigen.

Android: Die Release enthält ein **signiertes AAB** (Play Store) und eine **`.apk`** (Direktinstallation), sobald der Upload-Schlüssel eingerichtet ist (siehe [CONTRIBUTING.md](../../CONTRIBUTING.md), auf Französisch). Das Windows-Installationsprogramm nutzt den WebView2-Bootstrapper (statt ca. 130 MB offline), die Release-Dateien sind etwa 20 % leichter und Android-Builds sind Release-Builds.

## Erste Schritte

Ein Assistent in vier Schritten fragt nach Ihrem Namen, Ihren Unterrichtsstufen, Ihren Fächern und Ihrer ersten Klasse. Sie können auch fiktive **Demodaten** laden und später in den Einstellungen löschen. Anschließend folgt eine **geführte Tour**; sie kann übersprungen und über die Schaltfläche „?" oder in den Einstellungen erneut gestartet werden.

Die Hauptnavigation umfasst unter anderem: *Dashboard*, *Klassen*, *Noteneingabe*, *Im Unterricht*, *Anwesenheit*, *Beobachtungen*, *Klassenbuch*, *Arbeitszeit*, *Elternsprechtag*, *Jahresplanung*, *Vertretung*, *Agenda*, *Dokumente*, *Arbeitsblätter*, *Planung*, *Schulleitung* und *Einstellungen*. Auf dem Handy sind die weniger häufigen Einträge unter **„Mehr"** zusammengefasst.

## Funktionen

### Konfigurierbares Dashboard

![Dashboard](../screenshots/dashboard.png)

Blöcke ein-/ausblenden und anordnen: Klassendurchschnitte, Verteilung, Entwicklung von Klasse und Schüler, Schüler im Blick, Empfehlungen, *Mein Tag*, nächste Termine, letzte Bewertungen.

### Klassen und Schüler

![Klassen](../screenshots/classes.png)
![Klasse](../screenshots/class.png)

Klassen anlegen, Schülerliste aus Excel, ProEco oder Smartschool einfügen, als CSV exportieren.

### Zeugnisse

- Druckbare Zeugnisse pro Periode oder für das ganze Jahr: Punkte pro Fach, Klassendurchschnitt, Abwesenheiten, anpassbarer Kommentar und Unterschriftsfelder.

### Sicherungen und Synchronisierung

- Tägliche automatische Sicherung (verschlüsselt wie Ihre Daten) und am Computer Synchronisierung über einen iCloud-, OneDrive-, Google-Drive- oder Dropbox-Ordner: immer verschlüsselt, nichts wird automatisch überschrieben.

### Ausflüge

- Vollständige Akte aus dem Kalender: Einverständniserklärungen, Kosten pro Schüler und Zahlungen, Begleitpersonen, Checkliste; druckbare Rückantworten (in der Sprache der Familie), Tagesliste mit medizinischen Hinweisen und Zahlungsübersicht.

### Schüler im Blick behalten

- Frühwarnsignale (Ergebnisse, Rückgang, Abwesenheiten, Bedürfnisse ohne Förderplan, kein Elternkontakt, wiederholte Beobachtungen und Mobbingverdacht, mit dem Vorschlag, das Protokoll der Schule anzuwenden) mit Begründung und konkreten Maßnahmen; eine Entscheidungshilfe, kein Urteil.

### Sitzplan

Auf der Klassenseite können Sie mit dem **Sitzplan** die Schüler anordnen wie in Ihrem Raum.

- Wählen Sie die Anzahl **Reihen und Spalten** und markieren Sie **Gänge** (leere Spalten oder Plätze).
- **Ziehen und Ablegen** eines Schülers auf einen Platz oder **zwei Plätze antippen, um sie zu tauschen** (praktisch auf Tablet und Handy).
- **Automatische Platzierung**: alphabetisch, zufällig, **gemischte Niveaus** oder **Bedürfnisse zuerst** (Sehbehinderung, Hörbeeinträchtigung, ADHS vorne).
- **Paare, die getrennt werden sollen**, lassen sich festlegen; die automatische Platzierung setzt sie auseinander.
- Der Plan kann **gedruckt** werden, z. B. für eine Vertretung.

### Schnelle Noteneingabe

![Noteneingabe](../screenshots/encode.png)

Mit der belgischen Methode der Gesamtpunktzahl; die Vermerke **Abw.** (abwesend) und **Befr.** (befreit) zählen nicht zum Durchschnitt.

### Bewertungsraster

- Wiederverwendbare Raster mit gewichteten Kriterien und vier Stufen (nicht erworben, im Erwerb, erworben, beherrscht) samt Deskriptoren; fertige Vorlagen.
- Ein Klick pro Kriterium: die Note wird berechnet und eingetragen, mit Rückmeldungsvorschlag; Verteilung pro Kriterium und druckbare Raster.
- **Kommentarbank**: Vorschläge pro Kriterium und Stufe mit einem Klick einfügen, eigene Kommentare werden gespeichert und wiederverwendet (die am häufigsten genutzten zuerst) und eine automatisch zusammengestellte Rückmeldung (Stärken, Hinweise) anhand der Stufen des Schülers.

### Anwesenheit

- Anwesenheit pro Stunde oder Halbtag: anwesend, abwesend, verspätet oder entschuldigt; „Alle anwesend" und „Vorherige kopieren".
- Zählung nach Halbtagen mit Warnungen bei 5 unentschuldigten Halbtagen und an der Meldeschwelle (9 in der Französischen Gemeinschaft; in Flandern und in der Deutschsprachigen Gemeinschaft gelten andere Regeln); CSV-Export, druckbare Übersicht und Zusammenfassung auf der Schülerseite.

### Klassenbuch

- Pro Stunde: behandelter Stoff, Hausaufgabe mit Termin, nächste Schritte und verwendete Dokumente; „Wo waren wir stehen geblieben?".
- Anstehende Hausaufgaben im Dashboard, Warnung bei überladenen Tagen, Export für die Inspektion und Hausaufgaben als Text.

### Jahresplanung

- Sequenzen pro Klasse und Fach, automatisch auf die tatsächlich verfügbaren Stunden verteilt (Stundenplan, offizielle Ferien, unterrichtsfreie Tage); Zeitleiste und Vorsprung/Rückstand laut Klassenbuch.

### Förderplan (PIA)

- Stärken, Schwierigkeiten, Ziele mit Termin und Status, angemessene Vorkehrungen (anhand der Bedürfnisse vorgeschlagen), Partner (Kaleido…), Erinnerung vor der Besprechung und druckbares Dokument.

### DAccE vorbereiten

- Auf der Schülerseite gibt es die Karte **„DAccE vorbereiten"**. Das DAccE (*Dossier d'accompagnement de l'élève*) ist die Begleitakte des Schülers der Fédération Wallonie-Bruxelles (Französische Gemeinschaft). iTeach erstellt eine Zusammenfassung pro Rubrik zum **Kopieren** in die offizielle Anwendung oder zum Ausdrucken.
- Rubriken nach Wahl: Schwierigkeiten und Stärken, angemessene Vorkehrungen, Ziele und Begleitmaßnahmen, Beobachtungen (Zählungen), Anwesenheit. Die **Zahlenergebnisse** sind standardmäßig abgewählt: Das DAccE übernimmt keine Noten.
- Nur pädagogische Maßnahmen: **keine Diagnose**, keine Partner des Förderplans und kein Mobbingverdacht; Ihre freien Notizen nur auf Wunsch.

### Nachrichten an Eltern

- Fertige und eigene Vorlagen, automatisch ausgefüllt, in der Sprache der Familie (DE, FR, NL, EN); im Mailprogramm öffnen oder kopieren. iTeach versendet selbst nichts.

### Beobachtungen

- Schnelleingabe pro Schüler: ein Tipp auf ein Label (Mitarbeit, Einsatz, Hilfsbereitschaft, Fortschritt, Hausaufgabe nicht abgegeben, Material vergessen, Verspätung, Handy, Konflikt, Mobbingverdacht ...) und eine Art (positiv, Aufmerksamkeitspunkt, Vorfall) hält die Beobachtung mit dem heutigen Datum fest; mit "Ausführen" ergänzen Sie die Tatsachen, die Maßnahme und "Eltern informiert".
- Schreiben Sie beobachtbare Tatsachen, keine Urteile: Eltern können diese Notizen einsehen.
- Regel "Zu begleiten": mindestens 3 Aufmerksamkeitspunkte oder Vorfälle in 30 Tagen oder ein Mobbingverdacht in den letzten 60 Tagen. Eine Denkhilfe, kein Urteil.
- Auf der Schülerseite fasst eine Karte die letzten 30 Tage und die Gesamtzahl zusammen.

### Blatt für den Klassenrat

- Druckbares Blatt (A4 quer) für die ganze Klasse: Gesamtdurchschnitt, nicht bestandene Fächer, Fehlzeiten (Halbtage), Beobachtungen, PIA und Begleitung.
- Leere Spalten "Stellungnahme" und "Beschluss", die im Klassenrat ausgefüllt werden. Vertraulich: nicht an Schüler oder Eltern weitergeben.

### Elternsprechtag

- Seite **Elternsprechtag**: Datum, Uhrzeiten, Dauer der Zeitfenster, Puffer, Pausen und Raum; die Zeitfenster werden **automatisch erzeugt**.
- Manuelle oder **automatische** Zuteilung (zuerst die Schüler im Blick, mit Beobachtungen oder Förderplan, dann alphabetisch); Zeitfenster „erledigt" und private Notiz.
- **Druckbarer Plan** (vertraulich, Spalte für handschriftliche Bemerkungen) und **`.ics`-Export** Ihrer Zeitfenster für Ihren Kalender: Der Export enthält **keinen Schülernamen**.

### Schülerseite, Empfehlungen und Begleitung

![Schüler](../screenshots/student.png)

Fortschrittsdiagramm, angemessene Vorkehrungen, regelbasierte Empfehlungen (keine KI), vorgeschlagene Zeugnisbemerkungen, Elternkontaktprotokoll und Übergabeblatt. Es sind Entscheidungshilfen und ersetzen nicht Ihr fachliches Urteil.

### Dokumente und Zusammenarbeit

![Dokumente](../screenshots/documents.png)

Dokumente zentral verwalten und teilen; Kooperationspakete (`.iteach`) werden verschlüsselt, sobald sie Schülerdaten enthalten.

### Notenaustausch (Schulleitung und Kollegen)

Auf Anfrage und jeweils mit Zustimmung der Lehrkraft: Ein Anfragelink (ohne Schülerdaten) wird per SMS/E-Mail gesendet; die Lehrkraft wählt Klasse und Zeitraum und teilt eine reduzierte Übersicht (Namen, Bewertungen, Noten) entweder über das Schulnetz mit einem verschlüsselten lokalen Einmal-Server (Schlüssel nur im Angebotslink, endet nach einem Download oder 10 Minuten) oder als `.iteach`-Datei, die immer ein Passwort erfordert. Der Empfänger erhält eine schreibgeschützte Schulleitungsansicht mit Durchschnitten oder übernimmt sie in eine eigene Klasse (Schüler am Namen erkannt, keine Duplikate bei erneutem Import, Konflikte werden angezeigt). Senden Sie diese Links nur an berechtigte Personen.

### Generator für Arbeitsblätter, Tests und Hausaufgaben

![Generator](../screenshots/generator.png)

13 Aufgabentypen, 3 Niveaus, Lösungsblatt, angepasste Fassung für angemessene Vorkehrungen und eine Fragenbank.

- **Aus einem Foto erstellen**: Fotografieren Sie ein altes Arbeitsblatt oder einen Test auf Papier; iTeach liest den Text **auf dem Gerät** (ohne Internet; das Foto wird weder gesendet noch gespeichert), schlägt die Fragen (Multiple Choice, Richtig/Falsch, Lückentext, offene Fragen) zur Durchsicht vor und fügt sie der Fragenbank hinzu oder macht daraus direkt ein Arbeitsblatt, in derselben Reihenfolge, mit angepasster Fassung, Versionen A/B und Lösungsblatt. Erkannte Sprachen: Französisch, Niederländisch, Deutsch, Englisch.

### Lernprofile und Differenzierung

![Schülerseite, helles Design](../screenshots/student-light.png)

Hinterlegen Sie auf der Seite jedes Schülers dessen Bedürfnisse: **Legasthenie, Dyskalkulie, Dyspraxie, Farbenblindheit, Sehbehinderung, ADHS, Autismus-Spektrum, Hörbehinderung, Schüler mit anderer Muttersprache (allophon), Hochbegabung**. Inhalte und Aufgaben bleiben **für alle gleich**; nur die **Darstellung** wird angepasst: große Schrift, legasthenie-freundliche Schrift, Lesehilfe, Aufteilung in Schritte, eine Aufgabe pro Seite, farbenblind-taugliche Farben, hoher Kontrast, größere Antwortfelder, Rechenhilfen, Piktogramme, ausdrückliche Arbeitsschritte, Herausforderungsteil und Zeitzuschlag.

- **Arbeitsblatt-Generator**: mit einem Klick eine **Version pro Profil** oder eine **benannte Kopie pro Schüler**.
- **Live-Quiz**: passt sich auf dem Smartphone jedes Schülers an.
- **Dokumente** können als „**angepasst für**" ein Bedürfnis markiert werden und werden dann auf der Schülerseite vorgeschlagen.
- **Unterrichtstipps** pro Bedürfnis.

Profile sind pädagogische Hilfen und ersetzen weder eine Diagnose noch die Beratung durch das PMS.

#### Vorlagen pro Profil und automatische Anpassung von Dokumenten

- **Einstellungen › Vorlagen pro Profil**: für jedes Lernbedürfnis eine **bearbeitbare** Darstellungsvorlage mit **Live-Vorschau**.
- Ihre eigenen **Word (.docx)**-, Text-, **Markdown**- und **HTML**-Dokumente werden beim Import **automatisch angepasst**, und zwar für jedes Profil der verknüpften Klasse (oder über die Schaltfläche **„Für Profile anpassen"**). Der **Inhalt bleibt gleich**; nur das Layout ändert sich: legasthenie-freundliche Schrift und Abstände, nie Blocksatz, Lesehilfe, größere Schrift, farbenblindsichere Farben, hoher Kontrast, Textabschnitte, ein Abschnitt pro Seite, **Aufgaben-Piktogramme** bei Verben wie *lies*, *umkreise*, *berechne* (in 4 Sprachen), Schritte mit Kontrollkästchen und größere Antwortfelder.
- Die Versionen werden unter **Dokumente** gespeichert und auf der Seite der betroffenen Schüler vorgeschlagen.
- Einschränkung: **PDFs werden nicht automatisch angepasst**.

### Live-Quiz ("Im Unterricht")

![Live](../screenshots/live.png)

Multiple Choice, Richtig/Falsch, Kurzantwort, Zahl, Umfrage und Wortwolke; im Tempo der Lehrperson oder der Schüler; anonyme Fragen und Exit-Tickets; Dokument herunterladen; Zeitzuschlag bei angemessenen Vorkehrungen; Ergebnisse als Noten übernehmen. Außerdem: faire Zufallsauswahl, Gruppen (zufällig, heterogen, homogen) und Timer.

**So funktioniert es**

1. Im selben WLAN wie die Schüler anmelden oder den eigenen Hotspot einschalten (iTeach zeigt einen WLAN-QR-Code).
2. Sitzung starten: iTeach zeigt einen QR-Code und einen Zugangsschlüssel.
3. Die Schüler scannen den QR-Code mit der Kamera und geben den Schlüssel ein. Keine Installation nötig.
4. Quiz leiten und Ergebnisse live ansehen.

Einschränkung: Der lokale Datenverkehr nutzt unverschlüsseltes **HTTP**; verwenden Sie ein vertrauenswürdiges Netz, etwa Ihren eigenen Hotspot.

### Planung

![Planung](../screenshots/planning.png)

Tagesplan mit Fahrzeiten zwischen Schulen (übliche Verkehrslage oder belgische Hauptverkehrszeiten), Start "Ich bin zu dieser Zeit an diesem Ort", Fahrtrechner (Zuhause, Schulen, schulärztliche Untersuchungen, Ausflüge), Abfahrtszeit für Ausflüge, Wochenstundenplan, Orte mit Geokodierung sowie Teilen des Stundenplans per Link, SMS oder QR-Code. Fahrzeiten sind **Schätzungen**.

### Dossier für die Vertretung

- Erreichbar über eine Karte auf der Seite Planung. Allgemeine Informationen einmalig notieren, pro Klasse außerdem Routinen und Notfallaktivitäten.
- Bei Abwesenheit: Zeitraum und Klassen wählen und das Dossier drucken oder speichern: Stundenplan Tag für Tag, "Wo stehen wir?" (laufende Einheit, letzte Stunden, Hausaufgaben), Schülerliste und Sitzplan.
- Praktische Anpassungen (PIA) sind **standardmäßig ausgeschaltet**: nur einschalten, wenn die Vertretung sie braucht. Gedruckt werden nur die praktischen Maßnahmen, nie Diagnose, Schwierigkeiten, Partner oder Notizen; eine freie Zeile, die eine Erkrankung nennt, wird weggelassen.
- Vertrauliche Fußzeile: "Vertrauliches Dokument — nach Gebrauch vernichten".

### Agenda und Kalender

![Agenda](../screenshots/agenda.png)
![Agenda, helles Design](../screenshots/agenda-light.png)

- **Monats-** und **Wochenansicht** Ihrer Termine (Ausflüge, Klassenkonferenzen, Elternabende, ärztliche Untersuchungen ...).
- **Offizielle Schulferien** der FWB, Flanderns und Ostbelgiens für **2026-2027 und 2027-2028**. Hinweis: Der Kalender der Deutschsprachigen Gemeinschaft weicht von der Reform der FWB ab.
- **`.ics`-Export** für Google Kalender, Outlook oder Apple Kalender, mit **Erinnerungen**; Ferientage werden übersprungen.
- **`.ics`-Import** zur Übernahme eines bestehenden Kalenders.

### Arbeitszeit

- Eine Stoppuhr (Vorbereitung, Korrekturen, Verwaltung, Besprechungen, Eltern, Fortbildung, Sonstiges) oder das manuelle Hinzufügen eines Zeitraums, mit optionaler Klasse und Notiz.
- Macht die Arbeit außerhalb der Unterrichtszeit sichtbar: Abende (nach 20 Uhr), Wochenenden und Ferien, neben dem gehaltenen Unterricht, geschätzt nach Ihrem Stundenplan.
- Optionale persönliche Wochengrenze, die Sie selbst festlegen, mit Aufteilung pro Tag und den letzten 8 Wochen.
- Übersicht im Dashboard und CSV-Export. Die Daten bleiben auf Ihrem Gerät, es sei denn, Sie exportieren die Datei selbst.

### Benachrichtigungen, Erinnerungen und Aufgaben

Ein **Glockensymbol** bündelt die Hinweise: **Abfahrtszeit** (nach dem üblichen Verkehr), anstehende Termine, eine **Checkliste am Vortag eines Ausflugs**, noch einzutragende Noten, Nachfassen bei Elternkontakten sowie fällige oder überfällige **Aufgaben**. Am Computer sendet iTeach **Systembenachrichtigungen**; auf dem Handy erscheinen die Hinweise **in der App** (zusätzlich lassen sich **`.ics`-Alarme** nutzen).

### Modus Schulleitung

![Schulleitung](../screenshots/direction.png)

Erstellt Stundenpläne für mehrere Schulen mit Bedingungen: Verfügbarkeit, maximale Unterrichtsbelastung, Fachräume, Doppelstunden, Teamteaching, Fahrzeit zwischen Schulen, freier Mittwochnachmittag und möglichst wenige Freistunden. Ein Konfliktbericht zeigt, was nicht eingeplant werden konnte. Jede Lehrperson erhält ihren Plan als **SMS-Link**, der iTeach öffnet und den Stundenplan einträgt (unter Android muss der Link manchmal eingefügt werden). Die **Aufsichtsprüfung für Aktivitäten** kontrolliert das Verhältnis Schüler/Erwachsene, erforderliche Qualifikationen (Erste Hilfe, Rettungsschwimmer), bereits eingesetztes Personal und macht Vorschläge. Die Verhältnisse sind Richtwerte: Jeder Schulträger legt sie selbst fest.

### Globale Suche und Schnellaktionen

Drücken Sie **Strg+K** (**Cmd+K** am Mac) oder **/**, oder klicken Sie oben auf die **Suchleiste**: Mit wenigen Buchstaben finden Sie Schüler, Klassen, Bewertungen, Dokumente, Seiten und **Schnellaktionen**. Auch das **Dashboard** bietet **Schnellaktionen** für häufige Handgriffe.

### Rückgängig machen

Nach dem Löschen einer Klasse, eines Schülers, einer Bewertung, eines Termins, einer Unterrichtsstunde, einer Schule oder einer Aufgabe erscheint unten eine Meldung mit der Schaltfläche **„Rückgängig"**: Das Element wird wiederhergestellt.

### Mobile Version

<img src="../screenshots/mobile-dashboard.png" width="260"> <img src="../screenshots/mobile-student.png" width="260">

Auf dem Handy bietet eine **untere Leiste** die 4 Hauptbereiche; alles Weitere liegt im Blatt **„Mehr"**. Die Touch-Flächen sind größer und die Suchleiste bleibt oben sichtbar.

### Barrierefreiheit

Vollständige Bedienung per **Tastatur** (Fokus immer sichtbar, Link „Zum Inhalt springen", um das Menü zu überspringen), benannte Symbolschaltflächen für **Screenreader**, Animationen abgeschaltet, wenn das System es verlangt, und einstellbare **Schriftgröße** (80 bis 150 %).

### Einstellungen

![Einstellungen](../screenshots/settings.png)

### Helles, dunkles oder automatisches Design

![Dashboard, helles Design](../screenshots/dashboard-light.png)

Wählen Sie unter **Einstellungen › Präferenzen** das **helle**, **dunkle** oder **automatische** Design (folgt dem System). Vergleichen Sie mit dem dunklen [Dashboard](#konfigurierbares-dashboard) oben.

### Geführte Tour

Eine integrierte **geführte Tour** stellt die App beim ersten Start vor. Sie können sie jederzeit überspringen und über die Schaltfläche **„?"** oder in den Einstellungen erneut starten.

## Sicherheit und Datenschutz

Daten werden nur lokal gespeichert: kein Konto, kein Server, keine Telemetrie. Optionale Verschlüsselung (Argon2id + XChaCha20-Poly1305), Sperrbildschirm und verschlüsselte Sicherungen. Live-Quiz bleiben im lokalen Netz und sind durch einen Zugangsschlüssel geschützt. Stundenplan-Links enthalten nie Schülerdaten. Beobachtungen, Arbeitszeit und Vertretungsdossiers werden lokal gespeichert und wie Ihre übrigen Daten verschlüsselt; die Arbeitszeit wird nie gesendet. Arbeitsblätter aus einem Foto werden **auf dem Gerät** gelesen (eingebettete Tesseract-Engine): Das Foto wird weder gesendet noch gespeichert. Der Kalenderexport (`.ics`) des Elternsprechtags enthält keine Schülernamen, und die DAccE-Zusammenfassung enthält keine Diagnose. Siehe [SECURITY.md](../../SECURITY.md) (auf Französisch).

## Aktualisierungen

Eine getaggte Version startet die Tests; nur bei Erfolg wird die Version veröffentlicht. Die Desktop-App erkennt und installiert die Aktualisierung. Unter Android installieren Sie die neue `.apk` von der Releases-Seite (sie wird über die vorherige installiert, ohne Datenverlust) oder nutzen den Play Store.

## Entwicklung

```bash
cargo test -p iteach-core --all-features
cargo run -p iteach
```

OCR („Aus einem Foto erstellen"): Die Dateien in `assets/ocr` werden nur von einem Build mit der Dioxus CLI (`dx build` / `dx serve`) ausgeliefert, nicht von `cargo run`.

Umgebungsvariablen: `ITEACH_DEMO`, `ITEACH_PAGE`, `ITEACH_TODAY`, `ITEACH_DATA_DIR`, `ITEACH_THEME` (`light`, `dark` oder `auto`), `ITEACH_WINDOW_SIZE` (z. B. `400x860`, Fenstergröße für Handy-Screenshots) und `ITEACH_OCR_TEST=<bild.jpg>` (liest dieses Bild direkt in „Aus einem Foto erstellen" ein, zum Testen der OCR). Mitwirken: siehe [CONTRIBUTING.md](../../CONTRIBUTING.md) (auf Französisch).

## Lizenz

[MIT](../../LICENSE)

Eingebettete Komponenten von Drittanbietern: [tesseract.js](https://github.com/naptha/tesseract.js) und die [Tesseract](https://github.com/tesseract-ocr/tessdata_best)-Sprachmodelle (Apache-2.0), in `crates/iteach-app/assets/ocr` (siehe die [README](../../crates/iteach-app/assets/ocr/README.md) dieses Ordners).
