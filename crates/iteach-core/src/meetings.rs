//! Réunions de parents : planification d'une soirée (ou d'une journée) de
//! rencontres individuelles. Génération des créneaux (pauses, battement),
//! attribution des élèves (manuelle ou automatique), suivi des rencontres
//! effectuées, planning A4 imprimable et export `.ics` pour l'agenda personnel.
//!
//! Confidentialité : tout reste sur l'appareil. Le planning imprimé porte la
//! mention « confidentiel » ; l'export `.ics` ne contient **jamais** de nom
//! d'élève (« Réunion de parents – créneau N »). Aucun diagnostic n'est repris :
//! la priorité d'attribution ne sert qu'à ordonner, elle n'est jamais affichée.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike, Utc};
use serde::{Deserialize, Serialize};

use crate::behaviour;
use crate::calendar::{dt_local, escape, push_timezone, Writer, TZID};
use crate::i18n::{tr, tr_args, weekday_name, Lang};
use crate::model::{new_id, Data, Id, Student};
use crate::pia;
use crate::risk;

/// Durée maximale d'un créneau (minutes).
pub const MAX_MINUTES: u32 = 240;
/// Nombre maximal de créneaux générés pour une réunion.
pub const MAX_SLOTS: usize = 200;

/// Pause (début + durée en minutes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Break {
    pub start: NaiveTime,
    pub minutes: u32,
}

/// Créneau de rencontre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub id: Id,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// Élève (donc famille) attribué.
    #[serde(default)]
    pub student_id: Option<Id>,
    /// Rencontre effectuée.
    #[serde(default)]
    pub done: bool,
    /// Note brève, privée (jamais imprimée ni exportée).
    #[serde(default)]
    pub note: String,
}

/// Une soirée ou journée de réunions de parents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meeting {
    pub id: Id,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// Durée d'un créneau (minutes).
    pub slot_minutes: u32,
    /// Battement entre deux créneaux (minutes, 0 = aucun).
    #[serde(default)]
    pub buffer_minutes: u32,
    #[serde(default)]
    pub breaks: Vec<Break>,
    /// Local ou lieu (ex. « Local 12 »).
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub class_ids: Vec<Id>,
    #[serde(default)]
    pub slots: Vec<Slot>,
}

/// Toutes les réunions de l'enseignant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeetingBook {
    #[serde(default)]
    pub meetings: Vec<Meeting>,
}

fn minutes_of(t: NaiveTime) -> u32 {
    t.hour() * 60 + t.minute()
}

fn time_of(m: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(m / 60, m % 60, 0)
}

/// Heures de début/fin des créneaux : jamais de chevauchement, aucun créneau
/// ne déborde de `end` ni ne traverse une pause. Une pause qui commence en
/// plein créneau repousse le créneau après la pause.
pub fn generate_times(
    start: NaiveTime,
    end: NaiveTime,
    slot_minutes: u32,
    buffer_minutes: u32,
    breaks: &[Break],
) -> Vec<(NaiveTime, NaiveTime)> {
    let mut out = Vec::new();
    if slot_minutes == 0 || slot_minutes > MAX_MINUTES {
        return out;
    }
    let limit = minutes_of(end);
    let mut spans: Vec<(u32, u32)> = breaks
        .iter()
        .filter(|b| b.minutes > 0)
        .map(|b| (minutes_of(b.start), minutes_of(b.start) + b.minutes))
        .collect();
    spans.sort_unstable();
    let mut cur = minutes_of(start);
    while out.len() < MAX_SLOTS {
        let slot_end = cur + slot_minutes;
        if slot_end > limit {
            break;
        }
        // Pause qui recouvre [cur, slot_end[ : on saute à la fin de la pause.
        if let Some(&(_, b_end)) = spans.iter().find(|&&(s, e)| s < slot_end && e > cur) {
            cur = b_end;
            continue;
        }
        let (Some(s), Some(e)) = (time_of(cur), time_of(slot_end)) else {
            break;
        };
        out.push((s, e));
        cur = slot_end + buffer_minutes;
    }
    out
}

impl Meeting {
    /// Nouvelle réunion (créneaux générés) : 17 h – 20 h, 10 min.
    pub fn new(date: NaiveDate) -> Meeting {
        let mut m = Meeting {
            id: new_id(),
            date,
            start: NaiveTime::from_hms_opt(17, 0, 0).unwrap_or_default(),
            end: NaiveTime::from_hms_opt(20, 0, 0).unwrap_or_default(),
            slot_minutes: 10,
            buffer_minutes: 0,
            breaks: Vec::new(),
            location: String::new(),
            class_ids: Vec::new(),
            slots: Vec::new(),
        };
        m.regenerate();
        m
    }

    /// Régénère les créneaux selon les paramètres ; les attributions, notes et
    /// états « fait » sont conservés pour les créneaux qui gardent la même heure
    /// de début. Retourne le nombre d'attributions perdues.
    pub fn regenerate(&mut self) -> usize {
        let times = generate_times(
            self.start,
            self.end,
            self.slot_minutes,
            self.buffer_minutes,
            &self.breaks,
        );
        let old = std::mem::take(&mut self.slots);
        self.slots = times
            .into_iter()
            .map(|(s, e)| match old.iter().find(|o| o.start == s) {
                Some(o) => Slot {
                    end: e,
                    ..o.clone()
                },
                None => Slot {
                    id: new_id(),
                    start: s,
                    end: e,
                    student_id: None,
                    done: false,
                    note: String::new(),
                },
            })
            .collect();
        let kept: HashSet<&str> = self
            .slots
            .iter()
            .filter_map(|s| s.student_id.as_deref())
            .collect();
        old.iter()
            .filter_map(|o| o.student_id.as_deref())
            .filter(|id| !kept.contains(id))
            .count()
    }

    /// Élèves des classes concernées (ordre alphabétique).
    pub fn students<'a>(&self, data: &'a Data) -> Vec<&'a Student> {
        let mut v: Vec<&Student> = self
            .class_ids
            .iter()
            .flat_map(|c| data.students_of(c))
            .collect();
        v.sort_by_key(|s| {
            (
                s.last_name.to_lowercase(),
                s.first_name.to_lowercase(),
                s.id.clone(),
            )
        });
        v.dedup_by_key(|s| s.id.clone());
        v
    }

    /// Élèves des classes concernées sans créneau.
    pub fn unassigned<'a>(&self, data: &'a Data) -> Vec<&'a Student> {
        let used: HashSet<&str> = self
            .slots
            .iter()
            .filter_map(|s| s.student_id.as_deref())
            .collect();
        self.students(data)
            .into_iter()
            .filter(|s| !used.contains(s.id.as_str()))
            .collect()
    }

    /// Attribue (ou libère avec `None`) un créneau. Un élève n'occupe qu'un
    /// seul créneau : l'ancien est libéré. Retourne `false` si le créneau est
    /// inconnu.
    pub fn assign(&mut self, slot_id: &str, student_id: Option<&str>) -> bool {
        if !self.slots.iter().any(|s| s.id == slot_id) {
            return false;
        }
        if let Some(st) = student_id {
            for s in self
                .slots
                .iter_mut()
                .filter(|s| s.student_id.as_deref() == Some(st))
            {
                s.student_id = None;
                s.done = false;
            }
        }
        if let Some(s) = self.slots.iter_mut().find(|s| s.id == slot_id) {
            s.student_id = student_id.map(str::to_string);
            s.done = false;
        }
        true
    }

    /// Marque un créneau comme effectué (ou non) ; un créneau vide ne peut pas l'être.
    pub fn set_done(&mut self, slot_id: &str, done: bool) {
        if let Some(s) = self.slots.iter_mut().find(|s| s.id == slot_id) {
            s.done = done && s.student_id.is_some();
        }
    }

    /// Note privée d'un créneau (tronquée à 300 caractères).
    pub fn set_note(&mut self, slot_id: &str, note: &str) {
        if let Some(s) = self.slots.iter_mut().find(|s| s.id == slot_id) {
            s.note = note.trim().chars().take(300).collect();
        }
    }

    /// Libère tous les créneaux.
    pub fn clear_assignments(&mut self) {
        for s in &mut self.slots {
            s.student_id = None;
            s.done = false;
        }
    }

    /// Nombre de créneaux attribués, effectués, et total.
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.slots.iter().filter(|s| s.student_id.is_some()).count(),
            self.slots.iter().filter(|s| s.done).count(),
            self.slots.len(),
        )
    }
}

/// Élève à rencontrer en priorité (suivi, risque, PIA) ? Sert uniquement à
/// l'ordre : jamais affiché, jamais exporté.
fn is_priority(data: &Data, student_id: &str, today: NaiveDate) -> bool {
    behaviour::needs_attention(data, student_id, today)
        || risk::assess(data, student_id, today).level > risk::Level::None
        || pia::pia_of(data, student_id).is_some()
}

/// Ordre d'attribution automatique : élèves prioritaires d'abord, puis ordre
/// alphabétique (nom, prénom).
pub fn auto_order(data: &Data, student_ids: &[Id], today: NaiveDate) -> Vec<Id> {
    let mut v: Vec<(bool, String, String, Id)> = student_ids
        .iter()
        .filter_map(|id| data.student(id))
        .map(|s| {
            (
                !is_priority(data, &s.id, today),
                s.last_name.to_lowercase(),
                s.first_name.to_lowercase(),
                s.id.clone(),
            )
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, _, _, id)| id).collect()
}

/// Attribue automatiquement les élèves sans créneau aux créneaux libres, dans
/// l'ordre chronologique. Retourne le nombre d'attributions faites.
pub fn auto_assign(data: &Data, meeting: &mut Meeting, today: NaiveDate) -> usize {
    let ids: Vec<Id> = meeting
        .unassigned(data)
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let mut order = auto_order(data, &ids, today).into_iter();
    let mut n = 0;
    for slot in meeting.slots.iter_mut().filter(|s| s.student_id.is_none()) {
        match order.next() {
            Some(id) => {
                slot.student_id = Some(id);
                n += 1;
            }
            None => break,
        }
    }
    n
}

/// Réunion par identifiant.
pub fn find<'a>(data: &'a Data, id: &str) -> Option<&'a Meeting> {
    data.meetings.meetings.iter().find(|m| m.id == id)
}

/// Réunion modifiable par identifiant.
pub fn find_mut<'a>(data: &'a mut Data, id: &str) -> Option<&'a mut Meeting> {
    data.meetings.meetings.iter_mut().find(|m| m.id == id)
}

// ───────────────────────── Export .ics ─────────────────────────

/// Libellé neutre d'un créneau (sans nom d'élève).
pub fn slot_label(lang: Lang, n: usize) -> String {
    tr_args(lang, "meetings.slot_summary", &[("n", n.to_string())])
}

/// Export iCalendar des créneaux de la réunion pour l'agenda de l'enseignant.
/// `only_assigned` : ne garde que les créneaux attribués. Aucun nom d'élève ni
/// aucune note : le résumé est « Réunion de parents – créneau N ». `stamp` est
/// l'horodatage UTC `AAAAMMJJTHHMMSSZ` (injectable pour les tests).
pub fn export_ics(meeting: &Meeting, lang: Lang, only_assigned: bool, stamp: &str) -> String {
    let mut w = Writer { out: String::new() };
    for l in [
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//iTeach//FR".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        format!("X-WR-CALNAME:{}", escape(&tr(lang, "meetings.title"))),
        format!("X-WR-TIMEZONE:{TZID}"),
    ] {
        w.line(&l);
    }
    push_timezone(&mut w);
    for (i, s) in meeting.slots.iter().enumerate() {
        if only_assigned && s.student_id.is_none() {
            continue;
        }
        w.line("BEGIN:VEVENT");
        w.line(&format!("UID:{}@iteach", s.id));
        w.line(&format!("DTSTAMP:{stamp}"));
        w.line(&format!(
            "DTSTART;TZID={TZID}:{}",
            dt_local(meeting.date, s.start)
        ));
        w.line(&format!(
            "DTEND;TZID={TZID}:{}",
            dt_local(meeting.date, s.end)
        ));
        w.line(&format!("SUMMARY:{}", escape(&slot_label(lang, i + 1))));
        if !meeting.location.trim().is_empty() {
            w.line(&format!("LOCATION:{}", escape(meeting.location.trim())));
        }
        w.line("END:VEVENT");
    }
    w.line("END:VCALENDAR");
    w.out
}

/// Horodatage UTC courant au format iCalendar.
pub fn now_stamp() -> String {
    Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

// ───────────────────────── Planning imprimable ─────────────────────────

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// Planning A4 autonome (HTML, entièrement échappé). Les notes privées n'y
/// figurent pas : une colonne vide permet de noter à la main.
pub fn render_html(data: &Data, meeting: &Meeting, lang: Lang) -> String {
    let title = tr(lang, "meetings.doc_title");
    let d = meeting.date;
    let date = format!(
        "{} {}",
        weekday_name(lang, d.weekday().number_from_monday() as u8),
        d.format("%d/%m/%Y")
    );
    let classes: Vec<String> = meeting
        .class_ids
        .iter()
        .filter_map(|c| data.class(c).map(|c| c.name.clone()))
        .collect();
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{CSS}</style></head><body>",
        lang.code(),
        t = esc(&title)
    );
    h.push_str(&format!(
        "<div class=\"conf\">{}</div><h1>{}</h1><p class=\"meta\"><strong>{}</strong> · {}–{}",
        esc(&tr(lang, "meetings.confidential")),
        esc(&title),
        esc(&date),
        hm(meeting.start),
        hm(meeting.end)
    ));
    if !meeting.location.trim().is_empty() {
        h.push_str(&format!(" · {}", esc(meeting.location.trim())));
    }
    if !classes.is_empty() {
        h.push_str(&format!(" · {}", esc(&classes.join(", "))));
    }
    h.push_str("</p><table><thead><tr>");
    for k in ["col_n", "col_time", "col_student", "col_done", "col_notes"] {
        h.push_str(&format!(
            "<th>{}</th>",
            esc(&tr(lang, &format!("meetings.{k}")))
        ));
    }
    h.push_str("</tr></thead><tbody>");
    // Créneaux et pauses classés par heure.
    let mut rows: Vec<(u32, String)> = Vec::new();
    for (i, s) in meeting.slots.iter().enumerate() {
        let who = s
            .student_id
            .as_deref()
            .and_then(|id| data.student(id))
            .map(|st| esc(&st.full_name()))
            .unwrap_or_default();
        let mark = if s.done { "&#9745;" } else { "&#9744;" };
        rows.push((
            minutes_of(s.start),
            format!(
                "<tr><td class=\"n\">{}</td><td class=\"t\">{}–{}</td><td>{who}</td><td class=\"c\">{mark}</td><td></td></tr>",
                i + 1,
                hm(s.start),
                hm(s.end)
            ),
        ));
    }
    for b in meeting.breaks.iter().filter(|b| b.minutes > 0) {
        let end = time_of(minutes_of(b.start) + b.minutes).unwrap_or(b.start);
        rows.push((
            minutes_of(b.start),
            format!(
                "<tr class=\"brk\"><td></td><td class=\"t\">{}–{}</td><td colspan=\"3\">{}</td></tr>",
                hm(b.start),
                hm(end),
                esc(&tr(lang, "meetings.break"))
            ),
        ));
    }
    rows.sort_by_key(|(m, _)| *m);
    for (_, r) in rows {
        h.push_str(&r);
    }
    h.push_str("</tbody></table></body></html>");
    h
}

const CSS: &str = r#"
@page { size: A4; margin: 15mm 15mm 20mm; }
* { box-sizing: border-box; }
body { font-family: system-ui, "Segoe UI", Arial, sans-serif; color: #111; line-height: 1.4; font-size: 11pt; margin: 0; padding-bottom: 14mm; }
h1 { font-size: 20pt; margin: 0 0 2mm; }
.meta { margin: 0 0 5mm; color: #333; }
table { border-collapse: collapse; width: 100%; }
th, td { border: 1px solid #999; padding: 2mm 2.5mm; text-align: left; vertical-align: middle; }
th { background: #eee; font-size: 10pt; }
tr { break-inside: avoid; }
td { height: 9mm; }
td.n { width: 10mm; text-align: center; }
td.t { width: 28mm; white-space: nowrap; }
td.c { width: 16mm; text-align: center; font-size: 13pt; }
th:last-child, td:last-child { width: 45mm; }
tr.brk td { background: #f3f3f3; color: #555; font-style: italic; height: 7mm; }
.conf { position: fixed; bottom: 0; left: 0; right: 0; text-align: center; font-size: 9pt; font-weight: 700; color: #7a1010; border-top: 1px solid #7a1010; padding-top: 1.5mm; background: #fff; }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 26).unwrap()
    }

    fn meeting_with(data: &Data) -> Meeting {
        let mut m = Meeting::new(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap());
        m.class_ids = vec![data.classes[0].id.clone()];
        m
    }

    #[test]
    fn slots_basic_and_end_boundary() {
        let v = generate_times(t(17, 0), t(18, 0), 10, 0, &[]);
        assert_eq!(v.len(), 6);
        assert_eq!(v[0], (t(17, 0), t(17, 10)));
        assert_eq!(v[5], (t(17, 50), t(18, 0)));
        // 25 min : le dernier créneau ne déborde pas
        let v = generate_times(t(17, 0), t(18, 0), 25, 0, &[]);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].1, t(17, 50));
    }

    #[test]
    fn slots_with_buffer() {
        let v = generate_times(t(17, 0), t(18, 0), 10, 5, &[]);
        assert_eq!(v[1].0, t(17, 15));
        assert_eq!(v.len(), 4);
        assert_eq!(v[3], (t(17, 45), t(17, 55)));
    }

    #[test]
    fn slots_with_break_no_overlap() {
        let b = [Break {
            start: t(17, 30),
            minutes: 15,
        }];
        let v = generate_times(t(17, 0), t(18, 30), 10, 0, &b);
        assert!(v.iter().all(|(s, e)| *e <= t(17, 30) || *s >= t(17, 45)));
        assert!(v.iter().any(|(s, _)| *s == t(17, 45)));
        assert_eq!(v.len(), 3 + 4);
        for w in v.windows(2) {
            assert!(w[0].1 <= w[1].0);
        }
        // Pause en plein créneau : le créneau est repoussé après la pause.
        let b = [Break {
            start: t(17, 25),
            minutes: 10,
        }];
        let v = generate_times(t(17, 0), t(18, 0), 10, 0, &b);
        assert_eq!(v[1], (t(17, 10), t(17, 20)));
        assert_eq!(v[2], (t(17, 35), t(17, 45)));
        assert!(v.iter().all(|(s, e)| *e <= t(17, 25) || *s >= t(17, 35)));
    }

    #[test]
    fn slots_invalid_params() {
        assert!(generate_times(t(17, 0), t(18, 0), 0, 0, &[]).is_empty());
        assert!(generate_times(t(18, 0), t(17, 0), 10, 0, &[]).is_empty());
        assert!(generate_times(t(23, 0), t(23, 59), 120, 0, &[]).is_empty());
    }

    #[test]
    fn regenerate_keeps_assignments() {
        let mut m = Meeting::new(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap());
        let id = m.slots[0].id.clone();
        m.assign(&id, Some("s1"));
        m.set_note(&id, "  à revoir ");
        m.end = t(19, 0);
        assert_eq!(m.regenerate(), 0);
        assert_eq!(m.slots[0].student_id.as_deref(), Some("s1"));
        assert_eq!(m.slots[0].note, "à revoir");
        // Début décalé : l'attribution disparaît et est signalée.
        m.start = t(17, 5);
        assert_eq!(m.regenerate(), 1);
    }

    #[test]
    fn assign_is_exclusive() {
        let mut m = Meeting::new(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap());
        let (a, b) = (m.slots[0].id.clone(), m.slots[1].id.clone());
        assert!(m.assign(&a, Some("s1")));
        m.set_done(&a, true);
        assert!(m.slots[0].done);
        assert!(m.assign(&b, Some("s1")));
        assert!(m.slots[0].student_id.is_none());
        assert!(!m.slots[0].done);
        assert_eq!(m.counts().0, 1);
        assert!(!m.assign("inconnu", Some("s2")));
        m.set_done(&a, true); // créneau vide : ne peut pas être « fait »
        assert!(!m.slots[0].done);
    }

    #[test]
    fn auto_assign_order_priority_then_alphabetical() {
        let data = demo_data(Lang::Fr);
        let mut m = meeting_with(&data);
        let n = auto_assign(&data, &mut m, today());
        let total = data.students_of(&data.classes[0].id).len();
        assert_eq!(n, total.min(m.slots.len()));
        let assigned: Vec<&str> = m
            .slots
            .iter()
            .filter_map(|s| s.student_id.as_deref())
            .collect();
        let uniq: HashSet<&&str> = assigned.iter().collect();
        assert_eq!(uniq.len(), assigned.len());
        // Prioritaires d'abord, chaque groupe en ordre alphabétique.
        let flags: Vec<bool> = assigned
            .iter()
            .map(|id| is_priority(&data, id, today()))
            .collect();
        assert!(flags.windows(2).all(|w| w[0] || !w[1]));
        for grp in [true, false] {
            let names: Vec<String> = assigned
                .iter()
                .zip(&flags)
                .filter(|(_, f)| **f == grp)
                .filter_map(|(id, _)| data.student(id))
                .map(|s| {
                    format!(
                        "{} {}",
                        s.last_name.to_lowercase(),
                        s.first_name.to_lowercase()
                    )
                })
                .collect();
            let mut sorted = names.clone();
            sorted.sort();
            assert_eq!(names, sorted);
        }
        // Deuxième appel : rien à faire.
        assert_eq!(auto_assign(&data, &mut m, today()), 0);
    }

    #[test]
    fn auto_order_puts_priority_first() {
        let mut data = demo_data(Lang::Fr);
        let m = meeting_with(&data);
        let ids: Vec<Id> = m.students(&data).iter().map(|s| s.id.clone()).collect();
        let last = ids.last().unwrap().clone();
        if pia::pia_of(&data, &last).is_none() {
            pia::create_for(&mut data, &last, today(), Lang::Fr);
        }
        assert!(is_priority(&data, &last, today()));
        let order = auto_order(&data, &ids, today());
        assert_eq!(order.len(), ids.len());
        let pos = order.iter().position(|i| *i == last).unwrap();
        let prio = order
            .iter()
            .filter(|i| is_priority(&data, i, today()))
            .count();
        assert!(pos < prio);
    }

    #[test]
    fn ics_format_and_privacy() {
        let data = demo_data(Lang::Fr);
        let mut m = meeting_with(&data);
        m.location = "Local 12; étage 1, aile A".into();
        let st = data.students_of(&data.classes[0].id)[0];
        let id = m.slots[0].id.clone();
        m.assign(&id, Some(&st.id));
        m.set_note(&id, "note secrète");
        let ics = export_ics(&m, Lang::Fr, true, "20261201T100000Z");
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
        assert!(!ics.replace("\r\n", "").contains('\n'));
        assert_eq!(ics.matches("BEGIN:VEVENT").count(), 1);
        assert!(ics.contains("SUMMARY:Réunion de parents – créneau 1\r\n"));
        assert!(ics.contains("LOCATION:Local 12\\; étage 1\\, aile A\r\n"));
        assert!(ics.contains("DTSTART;TZID=Europe/Brussels:20261210T170000\r\n"));
        assert!(ics.contains("DTEND;TZID=Europe/Brussels:20261210T171000\r\n"));
        assert!(!ics.contains(&st.last_name));
        assert!(!ics.contains(&st.first_name));
        assert!(!ics.contains("secrète"));
        for l in ics.split("\r\n") {
            assert!(l.len() <= 75, "ligne trop longue : {l}");
        }
        let all = export_ics(&m, Lang::Fr, false, "20261201T100000Z");
        assert_eq!(all.matches("BEGIN:VEVENT").count(), m.slots.len());
    }

    #[test]
    fn html_has_confidential_and_escapes() {
        let mut data = demo_data(Lang::Fr);
        let mut m = meeting_with(&data);
        let sid = data.students_of(&data.classes[0].id)[0].id.clone();
        if let Some(s) = data.students.iter_mut().find(|s| s.id == sid) {
            s.last_name = "<b>X&Y".into();
        }
        m.location = "<script>".into();
        m.breaks.push(Break {
            start: t(18, 0),
            minutes: 10,
        });
        m.regenerate();
        let id = m.slots[0].id.clone();
        m.assign(&id, Some(&sid));
        m.set_note(&id, "note privée");
        for lang in [Lang::Fr, Lang::Nl, Lang::De, Lang::En] {
            let h = render_html(&data, &m, lang);
            assert!(h.contains(&tr(lang, "meetings.confidential")));
            assert!(h.contains("size: A4"));
            assert!(!h.contains("<script>"));
        }
        let h = render_html(&data, &m, Lang::Fr);
        assert!(h.contains("&lt;B&gt;X&amp;Y"));
        assert!(!h.contains("note privée"));
        assert!(h.contains("class=\"brk\""));
    }
}
