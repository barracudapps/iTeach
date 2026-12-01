//! Agenda : export et import iCalendar (RFC 5545) pour Google, Outlook, Apple Calendar.
//!
//! Aucune donnée d'élève (noms, notes) n'est exportée : seulement les noms de
//! classes, matières, lieux et titres d'évaluations.

use crate::i18n::{tr, Lang};
use crate::model::{new_id, Data, Event, EventKind, Place};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc, Weekday};

pub(crate) const TZID: &str = "Europe/Brussels";
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;
const MAX_EVENTS: usize = 5000;

/// Options d'export.
#[derive(Clone, Debug)]
pub struct IcsOptions {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub include_slots: bool,
    pub include_events: bool,
    pub include_evaluations: bool,
    /// Rappel (minutes avant le début) ; `None` = pas d'alarme.
    pub alarm_minutes: Option<u32>,
    /// Dates exclues des plages récurrentes (jours fériés, vacances…).
    pub skip_dates: Vec<NaiveDate>,
}

// ───────────────────────── Écriture ─────────────────────────

/// Échappe une valeur TEXT (`\`, `;`, `,`, retours à la ligne).
pub(crate) fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            ';' => o.push_str("\\;"),
            ',' => o.push_str("\\,"),
            '\r' => {}
            '\n' => o.push_str("\\n"),
            c => o.push(c),
        }
    }
    o
}

/// Plie une ligne à 75 octets maximum (continuations préfixées d'un espace),
/// sans couper un caractère UTF-8. Ajoute le CRLF final.
fn fold(line: &str, out: &mut String) {
    let mut len = 0usize;
    let mut limit = 75usize;
    for c in line.chars() {
        let n = c.len_utf8();
        if len + n > limit {
            out.push_str("\r\n ");
            len = 1;
            limit = 75;
        }
        out.push(c);
        len += n;
    }
    out.push_str("\r\n");
}

pub(crate) fn dt_local(d: NaiveDate, t: NaiveTime) -> String {
    d.and_time(t).format("%Y%m%dT%H%M%S").to_string()
}

pub(crate) struct Writer {
    pub(crate) out: String,
}

impl Writer {
    pub(crate) fn line(&mut self, l: &str) {
        fold(l, &mut self.out);
    }
    fn text(&mut self, name: &str, v: &str) {
        self.line(&format!("{name}:{}", escape(v)));
    }
}

pub(crate) fn push_timezone(w: &mut Writer) {
    for l in [
        "BEGIN:VTIMEZONE",
        "TZID:Europe/Brussels",
        "X-LIC-LOCATION:Europe/Brussels",
        "BEGIN:DAYLIGHT",
        "TZOFFSETFROM:+0100",
        "TZOFFSETTO:+0200",
        "TZNAME:CEST",
        "DTSTART:19700329T020000",
        "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU",
        "END:DAYLIGHT",
        "BEGIN:STANDARD",
        "TZOFFSETFROM:+0200",
        "TZOFFSETTO:+0100",
        "TZNAME:CET",
        "DTSTART:19701025T030000",
        "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU",
        "END:STANDARD",
        "END:VTIMEZONE",
    ] {
        w.line(l);
    }
}

fn push_alarm(w: &mut Writer, minutes: Option<u32>, summary: &str) {
    if let Some(m) = minutes {
        w.line("BEGIN:VALARM");
        w.line("ACTION:DISPLAY");
        w.text("DESCRIPTION", summary);
        w.line(&format!("TRIGGER:-PT{m}M"));
        w.line("END:VALARM");
    }
}

fn place_text(p: &Place) -> String {
    match (p.label.trim(), p.address.trim()) {
        ("", a) => a.to_string(),
        (l, "") => l.to_string(),
        (l, a) => format!("{l}, {a}"),
    }
}

/// Exporte l'agenda de l'enseignant au format iCalendar.
pub fn export_ics(data: &Data, opts: &IcsOptions, lang: Lang) -> String {
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let mut w = Writer { out: String::new() };
    w.line("BEGIN:VCALENDAR");
    w.line("VERSION:2.0");
    w.line("PRODID:-//iTeach//FR");
    w.line("CALSCALE:GREGORIAN");
    w.line("METHOD:PUBLISH");
    w.text("X-WR-CALNAME", &tr(lang, "calendar.name"));
    w.line("X-WR-TIMEZONE:Europe/Brussels");
    push_timezone(&mut w);

    if opts.include_slots {
        for slot in &data.slots {
            let off = (i64::from(slot.weekday.clamp(1, 7))
                - i64::from(opts.from.weekday().number_from_monday()))
            .rem_euclid(7);
            let first = opts.from + Duration::days(off);
            if first > opts.to {
                continue;
            }
            let class = slot
                .class_id
                .as_deref()
                .and_then(|c| data.class(c))
                .map(|c| c.name.clone());
            let subject = slot
                .subject
                .as_deref()
                .map(|s| data.subject_name(s, lang))
                .filter(|s| !s.is_empty());
            let mut parts: Vec<String> = Vec::new();
            parts.extend(class);
            parts.extend(subject);
            if parts.is_empty() && !slot.label.is_empty() {
                parts.push(slot.label.clone());
            }
            let summary = parts.join(" · ");
            let mut loc = String::new();
            if let Some((school, place)) = data.slot_place(slot) {
                loc = school.name.clone();
                if !place.address.trim().is_empty() {
                    loc = format!("{loc}, {}", place.address.trim());
                }
            }
            if !slot.room.trim().is_empty() {
                loc = if loc.is_empty() {
                    slot.room.clone()
                } else {
                    format!("{} ({})", loc, slot.room.trim())
                };
            }
            w.line("BEGIN:VEVENT");
            w.line(&format!("UID:{}@iteach", slot.id));
            w.line(&format!("DTSTAMP:{stamp}"));
            w.line(&format!(
                "DTSTART;TZID={TZID}:{}",
                dt_local(first, slot.start)
            ));
            w.line(&format!("DTEND;TZID={TZID}:{}", dt_local(first, slot.end)));
            w.line(&format!(
                "RRULE:FREQ=WEEKLY;UNTIL={}T235959Z",
                opts.to.format("%Y%m%d")
            ));
            let ex: Vec<String> = opts
                .skip_dates
                .iter()
                .filter(|d| {
                    d.weekday().number_from_monday() as u8 == slot.weekday
                        && **d >= first
                        && **d <= opts.to
                })
                .map(|d| dt_local(*d, slot.start))
                .collect();
            if !ex.is_empty() {
                w.line(&format!("EXDATE;TZID={TZID}:{}", ex.join(",")));
            }
            w.text("SUMMARY", &summary);
            if !loc.is_empty() {
                w.text("LOCATION", &loc);
            }
            push_alarm(&mut w, opts.alarm_minutes, &summary);
            w.line("END:VEVENT");
        }
    }

    if opts.include_events {
        for ev in &data.events {
            let d = ev.start.date();
            if d < opts.from || d > opts.to {
                continue;
            }
            let kind = tr(lang, &format!("event_kind.{}", kind_key(ev.kind)));
            let desc = if ev.notes.trim().is_empty() {
                kind
            } else {
                format!("{}\n{kind}", ev.notes.trim())
            };
            w.line("BEGIN:VEVENT");
            w.line(&format!("UID:{}@iteach", ev.id));
            w.line(&format!("DTSTAMP:{stamp}"));
            w.line(&format!(
                "DTSTART;TZID={TZID}:{}",
                ev.start.format("%Y%m%dT%H%M%S")
            ));
            w.line(&format!(
                "DTEND;TZID={TZID}:{}",
                ev.end.format("%Y%m%dT%H%M%S")
            ));
            w.text("SUMMARY", &ev.title);
            w.text("DESCRIPTION", &desc);
            let loc = place_text(&ev.place);
            if !loc.is_empty() {
                w.text("LOCATION", &loc);
            }
            if let Some(p) = &ev.place.point {
                w.line(&format!("GEO:{:.6};{:.6}", p.lat, p.lon));
            }
            push_alarm(&mut w, opts.alarm_minutes, &ev.title);
            w.line("END:VEVENT");
        }
    }

    if opts.include_evaluations {
        for ev in &data.evaluations {
            if ev.date < opts.from || ev.date > opts.to {
                continue;
            }
            let mut summary = format!("{} {}", tr(lang, "calendar.evaluation"), ev.title);
            if let Some(c) = data.class(&ev.class_id) {
                summary = format!("{summary} · {}", c.name);
            }
            w.line("BEGIN:VEVENT");
            w.line(&format!("UID:{}@iteach", ev.id));
            w.line(&format!("DTSTAMP:{stamp}"));
            w.line(&format!("DTSTART;VALUE=DATE:{}", ev.date.format("%Y%m%d")));
            w.line(&format!(
                "DTEND;VALUE=DATE:{}",
                (ev.date + Duration::days(1)).format("%Y%m%d")
            ));
            w.text("SUMMARY", &summary);
            w.line("TRANSP:TRANSPARENT");
            push_alarm(&mut w, opts.alarm_minutes, &summary);
            w.line("END:VEVENT");
        }
    }

    w.line("END:VCALENDAR");
    w.out
}

fn kind_key(k: EventKind) -> &'static str {
    match k {
        EventKind::Outing => "outing",
        EventKind::ClassCouncil => "class_council",
        EventKind::ParentMeeting => "parent_meeting",
        EventKind::Meeting => "meeting",
        EventKind::Training => "training",
        EventKind::MedicalVisit => "medical_visit",
        EventKind::Other => "other",
    }
}

// ───────────────────────── Lecture ─────────────────────────

/// Événement lu dans un fichier .ics (heure locale belge).
///
/// Pour un événement « toute la journée », `start` est minuit du premier jour et
/// `end` minuit du jour suivant le dernier jour (fin exclusive, comme `DTEND`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedEvent {
    pub uid: String,
    pub title: String,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub all_day: bool,
    pub location: String,
    pub description: String,
}

fn last_sunday(year: i32, month: u32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(year, month, 31).unwrap_or_default();
    while d.weekday() != Weekday::Sun {
        d -= Duration::days(1);
    }
    d
}

/// Convertit un instant UTC en heure légale belge (CET/CEST : du dernier dimanche
/// de mars 01:00 UTC au dernier dimanche d'octobre 01:00 UTC).
fn utc_to_brussels(utc: NaiveDateTime) -> NaiveDateTime {
    let y = utc.year();
    let t = NaiveTime::from_hms_opt(1, 0, 0).unwrap_or_default();
    let start = last_sunday(y, 3).and_time(t);
    let end = last_sunday(y, 10).and_time(t);
    if utc >= start && utc < end {
        utc + Duration::hours(2)
    } else {
        utc + Duration::hours(1)
    }
}

fn unescape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') | Some('N') => o.push('\n'),
                Some(x) => o.push(x),
                None => o.push('\\'),
            }
        } else {
            o.push(c);
        }
    }
    o
}

fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = raw.strip_prefix([' ', '\t']) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(raw.to_string());
    }
    lines
}

/// Découpe `NOM;PARAM=…:valeur` (les `:` entre guillemets sont ignorés).
type Params = Vec<(String, String)>;

fn split_prop(line: &str) -> Option<(String, Params, String)> {
    let mut in_q = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_q = !in_q,
            ':' if !in_q => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.trim().to_ascii_uppercase();
    let params = parts
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((
                k.trim().to_ascii_uppercase(),
                v.trim_matches('"').to_string(),
            ))
        })
        .collect();
    Some((name, params, value.to_string()))
}

/// Retourne (date-heure locale, journée entière).
fn parse_dt(value: &str, params: &[(String, String)]) -> Option<(NaiveDateTime, bool)> {
    let v = value.trim();
    let date_only = params
        .iter()
        .any(|(k, val)| k == "VALUE" && val.eq_ignore_ascii_case("DATE"))
        || v.len() == 8;
    if date_only {
        let d = NaiveDate::parse_from_str(v.get(..8)?, "%Y%m%d").ok()?;
        return Some((d.and_time(NaiveTime::MIN), true));
    }
    let (body, utc) = match v.strip_suffix(['Z', 'z']) {
        Some(b) => (b, true),
        None => (v, false),
    };
    let dt = NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M%S")
        .or_else(|_| NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M"))
        .ok()?;
    Some((if utc { utc_to_brussels(dt) } else { dt }, false))
}

/// Durée iCalendar (`PT1H30M`, `P2D`, `P1W`…).
fn parse_duration(v: &str) -> Option<Duration> {
    let v = v.trim();
    let (neg, v) = match v.as_bytes().first()? {
        b'-' => (true, &v[1..]),
        b'+' => (false, &v[1..]),
        _ => (false, v),
    };
    let v = v.strip_prefix('P')?;
    let mut total = 0i64;
    let mut num = String::new();
    let mut in_time = false;
    for c in v.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            u => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match (u, in_time) {
                    ('W', false) => n * 7 * 86_400,
                    ('D', false) => n * 86_400,
                    ('H', true) => n * 3600,
                    ('M', true) => n * 60,
                    ('S', true) => n,
                    _ => return None,
                };
            }
        }
    }
    if !num.is_empty() {
        return None;
    }
    Some(Duration::seconds(if neg { -total } else { total }))
}

#[derive(Default)]
struct Raw {
    uid: String,
    title: String,
    start: Option<(NaiveDateTime, bool)>,
    end: Option<(NaiveDateTime, bool)>,
    duration: Option<Duration>,
    location: String,
    description: String,
}

impl Raw {
    fn finish(self) -> Option<ImportedEvent> {
        let (start, all_day) = self.start?;
        let end = match (self.end, self.duration) {
            (Some((e, _)), _) if e >= start => e,
            (_, Some(d)) => start + d,
            _ if all_day => start + Duration::days(1),
            _ => start,
        };
        let uid = if self.uid.is_empty() {
            new_id()
        } else {
            self.uid
        };
        Some(ImportedEvent {
            uid,
            title: self.title,
            start,
            end,
            all_day,
            location: self.location,
            description: self.description,
        })
    }
}

/// Lit un fichier iCalendar.
///
/// Limites : 2 Mo et 5000 événements maximum (erreur au-delà). Les règles de
/// récurrence (`RRULE`, `RDATE`, `EXDATE`) ne sont PAS développées : seule la
/// première occurrence est importée, le titre reste inchangé. Les heures UTC (`Z`)
/// sont converties en heure belge ; `TZID` et heures flottantes sont prises
/// telles quelles comme heure locale. Les alarmes sont ignorées.
pub fn parse_ics(text: &str) -> Result<Vec<ImportedEvent>, String> {
    if text.len() > MAX_INPUT_BYTES {
        return Err("fichier trop volumineux (2 Mo maximum)".into());
    }
    let lines = unfold(text.trim_start_matches('\u{feff}'));
    if !lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err("fichier iCalendar invalide (BEGIN:VCALENDAR absent)".into());
    }
    let mut out = Vec::new();
    let mut cur: Option<Raw> = None;
    let mut alarm_depth = 0u32;
    for line in &lines {
        let up = line.trim().to_ascii_uppercase();
        if up == "BEGIN:VEVENT" {
            cur = Some(Raw::default());
            alarm_depth = 0;
            continue;
        }
        if up == "END:VEVENT" {
            if let Some(ev) = cur.take().and_then(Raw::finish) {
                if out.len() >= MAX_EVENTS {
                    return Err("trop d'événements (5000 maximum)".into());
                }
                out.push(ev);
            }
            continue;
        }
        let Some(raw) = cur.as_mut() else { continue };
        if up == "BEGIN:VALARM" {
            alarm_depth += 1;
            continue;
        }
        if up == "END:VALARM" {
            alarm_depth = alarm_depth.saturating_sub(1);
            continue;
        }
        if alarm_depth > 0 {
            continue;
        }
        let Some((name, params, value)) = split_prop(line) else {
            continue;
        };
        match name.as_str() {
            "UID" => raw.uid = value.trim().to_string(),
            "SUMMARY" => raw.title = unescape(&value),
            "LOCATION" => raw.location = unescape(&value),
            "DESCRIPTION" => raw.description = unescape(&value),
            "DTSTART" => raw.start = parse_dt(&value, &params),
            "DTEND" => raw.end = parse_dt(&value, &params),
            "DURATION" => raw.duration = parse_duration(&value),
            _ => {}
        }
    }
    Ok(out)
}

/// Ajoute les événements importés à l'agenda (type « Autre »). Ignore ceux qui
/// existent déjà (même titre et même début). Retourne le nombre d'ajouts.
pub fn import_events(data: &mut Data, events: &[ImportedEvent]) -> usize {
    let mut added = 0;
    for e in events {
        if data
            .events
            .iter()
            .any(|x| x.title == e.title && x.start == e.start)
        {
            continue;
        }
        data.events.push(Event {
            id: new_id(),
            title: e.title.clone(),
            kind: EventKind::Other,
            start: e.start,
            end: e.end,
            place: Place {
                label: e.location.clone(),
                ..Place::default()
            },
            class_ids: Vec::new(),
            notes: e.description.clone(),
        });
        added += 1;
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn opts() -> IcsOptions {
        IcsOptions {
            from: d(2000, 1, 1),
            to: d(2100, 1, 1),
            include_slots: true,
            include_events: true,
            include_evaluations: true,
            alarm_minutes: Some(15),
            skip_dates: vec![],
        }
    }

    #[test]
    fn escaping() {
        assert_eq!(escape("a,b;c\\d\ne"), "a\\,b\\;c\\\\d\\ne");
        assert_eq!(unescape("a\\,b\\;c\\\\d\\ne"), "a,b;c\\d\ne");
    }

    #[test]
    fn folding_utf8_safe() {
        let long = format!("SUMMARY:{}", "é".repeat(100));
        let mut o = String::new();
        fold(&long, &mut o);
        for l in o.split("\r\n").filter(|l| !l.is_empty()) {
            assert!(l.len() <= 75, "{} octets", l.len());
        }
        let back = unfold(&o).concat();
        assert_eq!(back, long);
    }

    #[test]
    fn export_demo() {
        let data = crate::demo::demo_data(Lang::Fr);
        let ics = export_ics(&data, &opts(), Lang::Fr);
        assert!(ics.contains("BEGIN:VCALENDAR"));
        assert!(ics.contains("RRULE:FREQ=WEEKLY"));
        assert!(ics.contains("BEGIN:VTIMEZONE"));
        assert!(ics.contains("VALARM"));
        assert!(!ics.contains("EXDATE"));
        for l in ics.split("\r\n") {
            assert!(l.len() <= 75);
        }
        let flat = unfold(&ics).join("\n");
        for s in &data.students {
            assert!(!flat.contains(&s.last_name), "{}", s.last_name);
        }
    }

    #[test]
    fn exdate_present() {
        let data = crate::demo::demo_data(Lang::Fr);
        let skip: Vec<NaiveDate> = (0..14).map(|i| d(2026, 3, 2) + Duration::days(i)).collect();
        let mut o = opts();
        o.from = d(2026, 2, 1);
        o.to = d(2026, 6, 30);
        o.skip_dates = skip;
        let ics = export_ics(&data, &o, Lang::Fr);
        assert!(ics.contains("EXDATE;TZID=Europe/Brussels:"));
    }

    #[test]
    fn round_trip() {
        let mut data = crate::demo::demo_data(Lang::Fr);
        data.events.clear();
        data.events.push(Event {
            id: "ev1".into(),
            title: "Sortie, musée; \"BEL\"".into(),
            kind: EventKind::Outing,
            start: d(2026, 5, 4).and_hms_opt(9, 30, 0).unwrap(),
            end: d(2026, 5, 4).and_hms_opt(15, 0, 0).unwrap(),
            place: Place {
                label: "Musée".into(),
                address: "Rue 1, Liège".into(),
                point: None,
            },
            class_ids: vec![],
            notes: "Ligne1\nLigne2".into(),
        });
        let ev = data.evaluations[0].clone();
        let mut o = opts();
        o.from = ev.date.min(d(2026, 5, 4)) - Duration::days(30);
        o.to = ev.date.max(d(2026, 5, 4)) + Duration::days(30);
        let ics = export_ics(&data, &o, Lang::Fr);
        let parsed = parse_ics(&ics).unwrap();
        let e = parsed.iter().find(|e| e.uid == "ev1@iteach").unwrap();
        assert_eq!(e.start, d(2026, 5, 4).and_hms_opt(9, 30, 0).unwrap());
        assert_eq!(e.end, d(2026, 5, 4).and_hms_opt(15, 0, 0).unwrap());
        assert_eq!(e.title, "Sortie, musée; \"BEL\"");
        assert!(e.description.starts_with("Ligne1\nLigne2\n"));
        assert_eq!(e.location, "Musée, Rue 1, Liège");
        let ee = parsed
            .iter()
            .find(|e| e.uid == format!("{}@iteach", ev.id))
            .unwrap();
        assert!(ee.all_day);
        assert_eq!(ee.start.date(), ev.date);
        assert!(ee.title.contains(&ev.title));
        let slots = parsed.iter().filter(|e| !e.all_day).count();
        assert!(slots > 1);
    }

    #[test]
    fn utc_conversion() {
        let mk = |v: &str| {
            format!(
                "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nDTSTART:{v}\r\nDTEND:{v}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
            )
        };
        let w = parse_ics(&mk("20260115T100000Z")).unwrap();
        assert_eq!(w[0].start, d(2026, 1, 15).and_hms_opt(11, 0, 0).unwrap());
        let s = parse_ics(&mk("20260715T100000Z")).unwrap();
        assert_eq!(s[0].start, d(2026, 7, 15).and_hms_opt(12, 0, 0).unwrap());
        // Bascule 2026 : 29 mars 00:59Z encore CET, 01:00Z CEST.
        let a = parse_ics(&mk("20260329T005900Z")).unwrap();
        assert_eq!(a[0].start, d(2026, 3, 29).and_hms_opt(1, 59, 0).unwrap());
        let b = parse_ics(&mk("20260329T010000Z")).unwrap();
        assert_eq!(b[0].start, d(2026, 3, 29).and_hms_opt(3, 0, 0).unwrap());
        let c = parse_ics(&mk("20261025T005900Z")).unwrap();
        assert_eq!(c[0].start, d(2026, 10, 25).and_hms_opt(2, 59, 0).unwrap());
        let e = parse_ics(&mk("20261025T010000Z")).unwrap();
        assert_eq!(e[0].start, d(2026, 10, 25).and_hms_opt(2, 0, 0).unwrap());
    }

    #[test]
    fn duration_and_dates() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\nDTSTART;TZID=Europe/Paris:20260310T080000\nDURATION:PT1H30M\nSUMMARY:A\nRRULE:FREQ=DAILY\nEND:VEVENT\nBEGIN:VEVENT\nUID:b\nDTSTART;VALUE=DATE:20260311\nDURATION:P2D\nSUMMARY:B\nEND:VEVENT\nBEGIN:VEVENT\nUID:c\nDTSTART;VALUE=DATE:20260320\nSUMMARY:C\nEND:VEVENT\nEND:VCALENDAR\n";
        let v = parse_ics(ics).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].end, d(2026, 3, 10).and_hms_opt(9, 30, 0).unwrap());
        assert!(v[1].all_day);
        assert_eq!(v[1].end.date(), d(2026, 3, 13));
        assert_eq!(v[2].end.date(), d(2026, 3, 21));
        assert!(parse_ics("garbage").is_err());
        assert!(parse_ics(&"x".repeat(MAX_INPUT_BYTES + 1)).is_err());
    }

    #[test]
    fn import_dedup() {
        let mut data = crate::demo::demo_data(Lang::Fr);
        let before = data.events.len();
        let ev = ImportedEvent {
            uid: "u".into(),
            title: "Réunion X".into(),
            start: d(2026, 9, 1).and_hms_opt(10, 0, 0).unwrap(),
            end: d(2026, 9, 1).and_hms_opt(11, 0, 0).unwrap(),
            all_day: false,
            location: "Salle".into(),
            description: "n".into(),
        };
        assert_eq!(import_events(&mut data, &[ev.clone(), ev.clone()]), 1);
        assert_eq!(import_events(&mut data, &[ev]), 0);
        assert_eq!(data.events.len(), before + 1);
        let last = data.events.last().unwrap();
        assert_eq!(last.kind, EventKind::Other);
        assert_eq!(last.place.label, "Salle");
    }
}
