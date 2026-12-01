# iTeach (English)

**The everyday assistant for Belgian teachers**: grade entry, personalised advice, documents, worksheets, live quizzes, planning across several schools and timetable generation for school management. Your data stays on your device.

[![CI](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml/badge.svg)](https://github.com/barracudapps/iTeach/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/barracudapps/iTeach)](https://github.com/barracudapps/iTeach/releases/latest)
[![MIT licence](https://img.shields.io/github/license/barracudapps/iTeach)](../../LICENSE)

![iTeach tour](../screenshots/tour.gif)

**Promo video (36 s, in French)**: click the image to play it. Vertical format for social media: [iteach-promo-9x16.mp4](../video/iteach-promo-9x16.mp4).

[![iTeach promo video](../video/poster-16x9.jpg)](../video/iteach-promo-16x9.mp4)

[Français](../../README.md) · [Nederlands](../nl/README.md) · [Deutsch](../de/README.md)

## Why iTeach?

- **Less time on marking and admin**: fast grade entry, automatic averages and trends, suggested report-card comments, parent contact log, class council summary.
- **Differentiation and reasonable accommodations**: rule-based advice (remediation, PIA, CPMS/CLB/Kaleido, differentiation), adapted worksheets, extended time in quizzes.
- **Learning profiles**: declare needs (dyslexia, ADHD, colour blindness...) and get the same content in an adapted presentation, per profile or per pupil.
- **Never miss a thing**: agenda with official holidays and `.ics` export, notifications, reminders and tasks.
- **Teaching in several schools**: day plan with travel times between schools, weekly timetable, printable substitute handover pack.
- **Invisible work**: working-time tracker that counts evenings, weekends and holidays against a personal weekly limit.
- **Records for parent meetings and class councils**: factual, dated observations in one click and a printable class council sheet.
- **Worksheets from a photo**: photograph an old paper worksheet or test and turn it into an editable worksheet (the text is read on the device).
- **Parent-teacher meetings**: generated time slots (breaks, room), families assigned with priority for pupils to follow, printable schedule and calendar export with no pupil names.
- **DAccE (French-speaking Community)**: a per-pupil summary ready to copy into the official application of the Fédération Wallonie-Bruxelles (the pupil support file), with no diagnosis at all.
- **Belgian context**: nursery to university, special needs education, CEFA, IFAPME/Syntra/ZAWM, adult/evening education, academies, university colleges and ESA. Available in French, Dutch, German and English with Belgian vocabulary.

![The four languages](../screenshots/languages.gif)

## Installation

Download the latest version from [Releases](https://github.com/barracudapps/iTeach/releases/latest).

| Platform | File |
|---|---|
| Windows | `…-setup.exe` |
| macOS | `.dmg` |
| Linux | `.AppImage` or `.deb` |
| Android | `.apk` / `.aab` |
| iOS | No ready-to-install file: Apple signing is required. CI only produces an **unsigned** build; sign it with your own developer account (Xcode/TestFlight). |

Binaries are not yet code-signed, so Windows and macOS may show a warning on first launch.

Android: the release includes a **signed AAB** (Play Store) and an **`.apk`** (direct install) once the upload key is configured (see [CONTRIBUTING.md](../../CONTRIBUTING.md), in French). The Windows installer uses the WebView2 bootstrapper (instead of the ~130 MB offline installer), release binaries are about 20% smaller and Android builds are release builds.

## Getting started

A four-step wizard asks for your name, your teaching levels (groups), your subjects and your first class. You can also load fictitious **demo data** to explore, and remove it later in Settings. A **guided tour** follows; it can be skipped and replayed via the "?" button or in Settings.

The main navigation includes: *Dashboard*, *Classes*, *Grade entry*, *In class*, *Attendance*, *Observations*, *Class log*, *Working time*, *Parent-teacher meetings*, *Year plan*, *Substitute*, *Agenda*, *Documents*, *Worksheets*, *Planning*, *Direction* and *Settings*. On a phone, the secondary entries are grouped under **"More"**.

## Features

### Configurable dashboard

![Dashboard](../screenshots/dashboard.png)

Show, hide and reorder blocks: class averages, distribution, class and pupil progress, pupils to follow, advice, *My day*, upcoming events, latest assessments.

### Classes and pupils

![Classes](../screenshots/classes.png)
![Class](../screenshots/class.png)

Create classes, import a pupil list pasted from Excel, ProEco or Smartschool, export to CSV (Belgian Excel format).

### Report cards

- Printable report cards per period or for the whole year: points per subject, class average, absences, editable comment and signature boxes.

### Backups and sync

- Daily automatic backup (encrypted like your data) and, on desktop, sync through an iCloud, OneDrive, Google Drive or Dropbox folder: always encrypted, and nothing is ever overwritten automatically.

### School trips

- Full trip file from the calendar: parental consent, cost per pupil and payments, supervisors, checklist; printable consent slips (in the family's language), day-of list with medical notes, and payment sheet.

### Pupils to keep an eye on

- Early-warning signals (results, decline, absences, needs without a plan, no parent contact, repeated observations and suspected bullying, with a suggestion to apply the school's protocol) with explanations and concrete actions; a decision aid, not a verdict.

### Seating plan

On the class page, the **seating plan** lets you lay pupils out as in your room.

- Choose the number of **rows and columns** and mark **aisles** (empty columns or seats).
- **Drag and drop** a pupil onto a seat, or **tap two seats to swap them** (handy on tablet and phone).
- **Automatic placement**: alphabetical, random, **mixed levels**, or **needs first** (low vision, hearing impairment and ADHD at the front).
- Define **pairs to separate**; automatic placement keeps them apart.
- The plan can be **printed**, for instance for a supply teacher.

### Fast grade entry

![Grade entry](../screenshots/encode.png)

Belgian "total points" method, with **Abs.** (absent) and **Disp.** (exempt) marks excluded from averages.

### Rubrics

- Reusable rubrics with weighted criteria and four mastery levels (not acquired, developing, acquired, mastered) with descriptors; ready-made templates.
- One tap per criterion: the mark is computed and entered, with suggested feedback; per-criterion class distribution and printable rubrics.
- **Comment bank**: suggestions per criterion and level inserted in one click, your own comments saved and reused (most used first), and feedback composed automatically (strengths, next steps) from the pupil's levels.

### Attendance

- Take the register per lesson or half-day: present, absent, late or excused; "All present" and "Copy previous".
- Counted by half-day with warnings at 5 unjustified half-days and at the reporting threshold (9 in the French-speaking Community); CSV export, printable summary and pupil-page summary.

### Class log

- For each lesson: content covered, homework and due date, next steps and documents used; "where did we leave off?".
- Upcoming homework on the dashboard, overload warning, printable log for inspection and homework as plain text.

### Year plan

- Units per class and subject, automatically spread over the lessons actually available (timetable, official holidays, days off); timeline and ahead/behind status from the class log.

### Individual learning plan (PIA)

- Strengths, difficulties, goals with due dates and status, reasonable accommodations (suggested from declared needs), partners (CPMS/CLB…), meeting reminder and printable document.

### Preparing the DAccE

- On the pupil page, the **"Prepare the DAccE"** card. The DAccE (*Dossier d'accompagnement de l'élève*) is the pupil support file of the Fédération Wallonie-Bruxelles (French-speaking Community). iTeach builds a summary per section to **copy** into the official application or print.
- Sections of your choice: difficulties and strengths, reasonable accommodations, goals and support actions, observations (counts), attendance. **Numerical results** are unticked by default: the DAccE does not take marks.
- Educational measures only: **no diagnosis**, no PIA partners and no suspected bullying; your free-text notes only if you ask for them.

### Messages to families

- Ready-made and custom templates, filled in automatically, in the family's language (EN, FR, NL, DE); open in your mail app or copy. iTeach never sends anything itself.

### Observations

- Quick entry per pupil: one tap on a tag (participation, effort, helpfulness, progress, homework missing, late, phone, conflict, suspected bullying...) and a nature (positive, point of concern, incident) records a dated observation; "Add details" adds the facts, the follow-up and "parents informed".
- Write observable facts, not judgements: parents may be able to see these notes.
- "To follow up" rule: at least 3 points of concern or incidents within 30 days, or a suspicion of bullying within the last 60 days. A prompt for reflection, not a judgement.
- A card on the pupil page summarises the last 30 days and the total.

### Class council sheet

- Printable A4 landscape sheet for the whole class: overall average, failing subjects, absences (half-days), observations, PIA and follow-up level.
- Empty "Opinion" and "Decision" columns to fill in during the council. Confidential: not to be shared with pupils or parents.

### Parent-teacher meetings

- **Parent-teacher meetings** page: date, times, slot length, buffer, breaks and room; the time slots are **generated automatically**.
- Manual or **automatic** assignment (pupils to follow first, with observations or a PIA, then alphabetical); slot marked "done" and private note.
- **Printable schedule** (confidential, column for handwritten remarks) and **`.ics` export** of your slots for your calendar: the export contains **no pupil names**.

### Pupil page, advice and follow-up

![Pupil](../screenshots/student.png)

Progress chart, accommodations, rule-based advice (not AI), suggested report-card comments, parent contact log and liaison sheet. These are decision aids and do not replace your professional judgement.

### Documents and collaboration

![Documents](../screenshots/documents.png)

Centralise and share documents; collaboration packages (`.iteach`) are encrypted whenever they contain pupil data.

### Grade exchange (management and colleagues)

On demand and with the teacher's consent each time: a request link (no pupil data) is sent by SMS/email; the teacher picks the class and period, then shares a minimised gradebook (names, evaluations, grades) either over the school network through a one-shot encrypted local server (key only in the offer link, stops after one download or 10 minutes) or in a `.iteach` file that always requires a password. The receiver gets a read-only management view with averages, or merges it into one of their classes (pupils matched by name, no duplicates on re-import, conflicts shown). Only send these links to authorised people.

### Worksheet, test and homework generator

![Generator](../screenshots/generator.png)

13 exercise types, 3 levels, answer key, adapted version for reasonable accommodations and a question bank.

- **Create from a photo**: photograph an old worksheet or a paper test; iTeach reads the text **on the device** (no internet; the photo is neither sent nor saved), suggests the questions (multiple choice, true/false, fill-in-the-blank, open) for you to review, then adds them to the question bank or turns them straight into a worksheet, in the same order, with adapted version, A/B versions and answer key. Recognised languages: French, Dutch, German, English.

### Learning profiles and differentiation

![Pupil page, light theme](../screenshots/student-light.png)

Declare each pupil's needs on their page: **dyslexia, dyscalculia, dyspraxia, colour blindness, low vision, ADHD, autism spectrum, hearing impairment, newcomer pupil (allophone), high potential**. Content and exercises stay **the same for everyone**; only the **presentation** adapts: large print, dyslexia-friendly font, reading guide, chunking, one exercise per page, colour-blind-safe colours, high contrast, larger answer zones, maths aids, pictograms, explicit steps, a challenge section and extended time.

- **Worksheet generator**: one click produces one **version per profile** or a **named copy per pupil**.
- **Live quizzes** adapt on each pupil's phone.
- **Documents** can be marked "**adapted for**" a need and are then suggested on the pupil page.
- **Classroom tips** for each need.

Profiles are teaching aids; they do not replace a diagnosis or the advice of the CPMS/CLB.

#### Templates per profile and automatic document adaptation

- **Settings › Templates per profile**: an **editable** presentation template for each learning need, with a **live preview**.
- Your own **Word (.docx)**, text, **Markdown** and **HTML** documents are **adapted automatically** for each profile present in the linked class when imported (or with the **"Adapt for profiles"** button). The **content stays identical**; only the layout changes: dyslexia-friendly font and spacing, never justified text, reading guide, larger print, colour-blind-safe colours, high contrast, chunking, one section per page, **instruction pictograms** for verbs such as *read*, *circle*, *calculate* (in 4 languages), steps with checkboxes and larger answer zones.
- Versions are saved in **Documents** and suggested on the pupils' pages.
- Limitation: **PDFs are not adapted automatically**.

### Live quizzes ("En classe")

![Live](../screenshots/live.png)

Multiple choice, true/false, short answer, numeric, poll and word cloud; teacher-paced or self-paced; anonymous questions and exit tickets; document download; extended time for accommodations; results can become grades. Also: fair random picker, groups (random, heterogeneous, homogeneous) and timer.

**How it works**

1. Join the same Wi-Fi as your pupils, or switch on your own hotspot (iTeach can show a Wi-Fi QR code).
2. Start a session: iTeach shows a QR code and an access key.
3. Pupils scan the QR code with their camera and enter the key. Nothing to install.
4. Run the quiz and review results live.

Limitation: the local traffic uses plain **HTTP**; use a trusted network such as your own hotspot.

### Planning

![Planning](../screenshots/planning.png)

Day plan with travel times between schools (usual traffic or Belgian rush hours), "I'm at this place at this time" start, trip calculator (home, schools, PSE medical visits, outings), departure time for outings, weekly timetable, places with geocoding, and timetable sharing by link, SMS or QR code. Travel times are **estimates**.

### Substitute handover pack

- Reached from a card on the Planning page. Write your general information once, then routines and emergency activities per class.
- When you are absent: pick the period and classes and print or save the pack: day-by-day timetable, "Where are we?" (current sequence, last lessons, homework due), pupil list and seating plan.
- Practical adaptations (PIA) are **off by default**: switch them on only if the substitute needs them. Only the practical measures are printed, never a diagnosis, difficulties, partners or notes; a free-text line that names a condition is dropped.
- Confidential footer: "Confidential document — destroy after use".

### Agenda and calendar

![Agenda](../screenshots/agenda.png)
![Agenda, light theme](../screenshots/agenda-light.png)

- **Month** and **week** views of your events (outings, class councils, parents' evenings, medical visits...).
- **Official school holidays** for the FWB, Vlaanderen and Ostbelgien for **2026-2027 and 2027-2028**. Note: the German-speaking Community's calendar differs from the FWB reform.
- **`.ics` export** to Google Calendar, Outlook or Apple Calendar, with **reminders**; holidays are skipped.
- **`.ics` import** to bring in an existing calendar.

### Working time

- A timer (preparation, marking, admin, meetings, parents, training, other) or manual entry of a period, with optional class and note.
- Makes work outside lesson hours visible: evenings (after 8 pm), weekends and holidays, next to lessons taught estimated from your timetable.
- Optional personal weekly limit that you set yourself, with a breakdown per day and the last 8 weeks.
- Summary on the dashboard and CSV export. The data stays on your device unless you export the file yourself.

### Notifications, reminders and tasks

A **bell icon** gathers alerts: **departure time** (based on usual traffic), upcoming events, an **eve-of-outing checklist**, grades still to encode, parent follow-ups, and **tasks** due or overdue. On desktop iTeach sends **system notifications**; on mobile alerts appear **in the app** (and **`.ics` alarms** can be used on phones).

### Direction mode

![Direction](../screenshots/direction.png)

Generates timetables across several schools with constraints: availability, maximum load, special rooms, double periods, co-teaching, travel time between schools, Wednesday afternoon off and gap minimisation. A conflict report shows what could not be placed. Each teacher receives their timetable as an **SMS link** that opens iTeach and fills in their schedule (on Android you may need to paste the link). The **activity staffing check** verifies the pupil/adult ratio, required qualifications (first aid, lifeguard), busy staff and suggests alternatives. Ratios are indicative: each school governing body sets its own.

### Global search and quick actions

Press **Ctrl+K** (**Cmd+K** on Mac) or **/**, or click the **search bar** at the top: find a pupil, class, assessment, document, page or **quick action** in a few letters. The **dashboard** also offers **quick actions** for the most common tasks.

### Undo

After deleting a class, pupil, assessment, event, slot, school or task, a message at the bottom of the screen offers an **"Undo"** button that restores the item.

### Mobile version

<img src="../screenshots/mobile-dashboard.png" width="260"> <img src="../screenshots/mobile-student.png" width="260">

On a phone, a **bottom bar** gives access to the 4 main sections; everything else is in the **"More"** sheet. Touch targets are larger and the search bar stays visible at the top.

### Accessibility

Full **keyboard** navigation (focus always visible, "Skip to content" link to bypass the menu), named icon buttons for **screen readers**, animations turned off when the system asks for it, and adjustable **text size** (80 to 150%).

### Settings

![Settings](../screenshots/settings.png)

### Light, dark or automatic theme

![Dashboard, light theme](../screenshots/dashboard-light.png)

In **Settings › Preferences**, choose the **light**, **dark** or **automatic** (follows the system) theme. Compare with the dark [dashboard](#configurable-dashboard) above.

### Guided tour

A built-in **guided tour** introduces the app on first launch. You can skip it at any time and replay it with the **"?"** button or in Settings.

## Security and privacy

Data is stored locally only: no account, no server, no telemetry. Optional encryption at rest (Argon2id + XChaCha20-Poly1305), lock screen and encrypted backups. Live quizzes are limited to the local network and protected by an access key. Schedule links never contain pupil data. Observations, working time and substitute packs are stored locally and encrypted like the rest of your data; working time is never sent anywhere. Worksheets created from a photo are read **on the device** (embedded Tesseract engine): the photo is neither sent nor saved. The calendar export (`.ics`) of parent-teacher meetings contains no pupil names, and the DAccE summary contains no diagnosis. See [SECURITY.md](../../SECURITY.md) (in French) for details and known limitations.

## Updates

A tagged version triggers the tests; only if they pass is the release published. The desktop app then detects and installs the update. On Android, install the new `.apk` from the Releases page (it installs over the previous one, with no data loss) or use the Play Store.

## Development

```bash
cargo test -p iteach-core --all-features
cargo run -p iteach
```

OCR ("Create from a photo"): the files in `assets/ocr` are only served by a Dioxus CLI build (`dx build` / `dx serve`), not by `cargo run`.

Environment variables: `ITEACH_DEMO`, `ITEACH_PAGE`, `ITEACH_TODAY`, `ITEACH_DATA_DIR`, `ITEACH_THEME` (`light`, `dark` or `auto`), `ITEACH_WINDOW_SIZE` (e.g. `400x860`, window size for mobile screenshots) and `ITEACH_OCR_TEST=<image.jpg>` (reads that image directly in "Create from a photo", for OCR tests). Contributions: see [CONTRIBUTING.md](../../CONTRIBUTING.md) (in French).

## Licence

[MIT](../../LICENSE)

Embedded third-party components: [tesseract.js](https://github.com/naptha/tesseract.js) and the [Tesseract](https://github.com/tesseract-ocr/tessdata_best) language models (Apache-2.0), in `crates/iteach-app/assets/ocr` (see the [README](../../crates/iteach-app/assets/ocr/README.md) in that folder).
