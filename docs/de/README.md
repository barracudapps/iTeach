# iTeach (Deutsch)

**Der tägliche Assistent für Lehrpersonen in Belgien**: Noteneingabe, persönliche Empfehlungen, Dokumente, Arbeitsblätter, Live-Quiz, Planung über mehrere Schulen und Stundenplanerstellung für die Schulleitung. Ihre Daten bleiben auf Ihrem Gerät.

[![CI](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml/badge.svg)](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml)
[![Neueste Version](https://img.shields.io/github/v/release/barracudapps/iTeach)](https://github.com/barracudapps/iTeach/releases/latest)
[![MIT-Lizenz](https://img.shields.io/github/license/barracudapps/iTeach)](../../LICENSE)

![Rundgang durch iTeach](../screenshots/tour.gif)

[Français](../../README.md) · [Nederlands](../nl/README.md) · [English](../en/README.md)

## Warum iTeach?

- **Weniger Zeit für Korrekturen und Verwaltung**: schnelle Noteneingabe, automatische Durchschnitte und Tendenzen, vorgeschlagene Zeugnisbemerkungen, Elternkontaktprotokoll, Zusammenfassung für die Klassenkonferenz.
- **Differenzierung und angemessene Vorkehrungen**: regelbasierte Empfehlungen (Förderunterricht, individueller Förderplan, PMS, Differenzierung), angepasste Arbeitsblätter, Zeitzuschlag bei Quiz.
- **Unterricht an mehreren Schulen**: Tagesplan mit Fahrzeiten zwischen den Schulen, Wochenstundenplan, Vertretungsmappe.
- **Belgischer Kontext**: Kindergarten bis Universität, Förderschulen, Teilzeitunterricht, Weiterbildung, Akademien, Hochschulen. In Französisch, Niederländisch, Deutsch und Englisch mit belgischem Wortschatz.

![Die vier Sprachen](../screenshots/languages.gif)

## Installation

Laden Sie die neueste Version unter [Releases](https://github.com/barracudapps/iTeach/releases/latest) herunter.

| Plattform | Datei |
|---|---|
| Windows | `…-setup.exe` |
| macOS | `.dmg` |
| Linux | `.AppImage` oder `.deb` |
| Android | `.apk` |
| iOS | Keine installierbare Datei: Eine Apple-Signatur ist erforderlich. Die CI erzeugt nur eine **unsignierte** Version; signieren Sie sie mit Ihrem eigenen Entwicklerkonto (Xcode/TestFlight). |

Die Dateien sind noch nicht digital signiert; Windows und macOS können beim ersten Start eine Warnung anzeigen.

## Erste Schritte

Ein Assistent in vier Schritten fragt nach Ihrem Namen, Ihren Unterrichtsstufen, Ihren Fächern und Ihrer ersten Klasse. Sie können auch fiktive **Demodaten** laden und später in den Einstellungen löschen.

## Funktionen

### Konfigurierbares Dashboard

![Dashboard](../screenshots/dashboard.png)

Blöcke ein-/ausblenden und anordnen: Klassendurchschnitte, Verteilung, Entwicklung von Klasse und Schüler, Schüler im Blick, Empfehlungen, *Mein Tag*, nächste Termine, letzte Bewertungen.

### Klassen und Schüler

![Klassen](../screenshots/classes.png)
![Klasse](../screenshots/class.png)

Klassen anlegen, Schülerliste aus Excel, ProEco oder Smartschool einfügen, als CSV exportieren.

### Schnelle Noteneingabe

![Noteneingabe](../screenshots/encode.png)

Mit der belgischen Methode der Gesamtpunktzahl; die Vermerke **Abw.** (abwesend) und **Befr.** (befreit) zählen nicht zum Durchschnitt.

### Schülerseite, Empfehlungen und Begleitung

![Schüler](../screenshots/student.png)

Fortschrittsdiagramm, angemessene Vorkehrungen, regelbasierte Empfehlungen (keine KI), vorgeschlagene Zeugnisbemerkungen, Elternkontaktprotokoll und Übergabeblatt. Es sind Entscheidungshilfen und ersetzen nicht Ihr fachliches Urteil.

### Dokumente und Zusammenarbeit

![Dokumente](../screenshots/documents.png)

Dokumente zentral verwalten und teilen; Kooperationspakete (`.iteach`) werden verschlüsselt, sobald sie Schülerdaten enthalten.

### Generator für Arbeitsblätter, Tests und Hausaufgaben

![Generator](../screenshots/generator.png)

13 Aufgabentypen, 3 Niveaus, Lösungsblatt, angepasste Fassung für angemessene Vorkehrungen und eine Fragenbank.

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

### Modus Schulleitung

![Schulleitung](../screenshots/direction.png)

Erstellt Stundenpläne für mehrere Schulen mit Bedingungen: Verfügbarkeit, maximale Unterrichtsbelastung, Fachräume, Doppelstunden, Teamteaching, Fahrzeit zwischen Schulen, freier Mittwochnachmittag und möglichst wenige Freistunden. Ein Konfliktbericht zeigt, was nicht eingeplant werden konnte. Jede Lehrperson erhält ihren Plan als **SMS-Link**, der iTeach öffnet und den Stundenplan einträgt (unter Android muss der Link manchmal eingefügt werden). Die **Aufsichtsprüfung für Aktivitäten** kontrolliert das Verhältnis Schüler/Erwachsene, erforderliche Qualifikationen (Erste Hilfe, Rettungsschwimmer), bereits eingesetztes Personal und macht Vorschläge. Die Verhältnisse sind Richtwerte: Jeder Schulträger legt sie selbst fest.

### Einstellungen

![Einstellungen](../screenshots/settings.png)

## Sicherheit und Datenschutz

Daten werden nur lokal gespeichert: kein Konto, kein Server, keine Telemetrie. Optionale Verschlüsselung (Argon2id + XChaCha20-Poly1305), Sperrbildschirm und verschlüsselte Sicherungen. Live-Quiz bleiben im lokalen Netz und sind durch einen Zugangsschlüssel geschützt. Stundenplan-Links enthalten nie Schülerdaten. Siehe [SECURITY.md](../../SECURITY.md) (auf Französisch).

## Aktualisierungen

Eine getaggte Version startet die Tests; nur bei Erfolg wird die Version veröffentlicht. Die Desktop-App erkennt und installiert die Aktualisierung. Unter Android installieren Sie die neue `.apk`.

## Entwicklung

```bash
cargo test -p iteach-core --all-features
cargo run -p iteach
```

Umgebungsvariablen: `ITEACH_DEMO`, `ITEACH_PAGE`, `ITEACH_TODAY`, `ITEACH_DATA_DIR`. Mitwirken: siehe [CONTRIBUTING.md](../../CONTRIBUTING.md) (auf Französisch).

## Lizenz

[MIT](../../LICENSE)
