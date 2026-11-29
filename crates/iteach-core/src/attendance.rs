//! Prise des présences : appel par cours ou par demi-jour, retards,
//! absences justifiées, compteurs de demi-jours et alertes (en FWB, à
//! partir de 9 demi-jours d'absence injustifiée, l'école doit signaler
//! l'élève à l'administration).

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};
use crate::model::{Data, Id};

/// Statut d'un élève lors de l'appel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    #[default]
    Present,
    Absent,
    Late,
    /// Absence justifiée (certificat médical, mot des parents…).
    Excused,
}

/// Matin ou après-midi (les absences se comptent par demi-jour).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum Half {
    #[default]
    Am,
    Pm,
}

/// Une ligne de l'appel. Seuls les élèves non « présents » sont stockés.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub student_id: Id,
    pub date: NaiveDate,
    pub half: Half,
    /// Cours concerné (créneau de l'horaire), si l'appel est fait par cours.
    #[serde(default)]
    pub slot_id: Option<Id>,
    pub mark: Mark,
    /// Minutes de retard (si `mark == Late`).
    #[serde(default)]
    pub minutes_late: u32,
    #[serde(default)]
    pub note: String,
}

/// Seuil d'avertissement précoce (demi-jours d'absence injustifiée).
pub const WARN_THRESHOLD: u32 = 5;
/// Seuil de signalement : en FWB, à partir de 9 demi-jours d'absence
/// injustifiée, l'école signale l'élève à l'administration (DGEO).
pub const REPORT_THRESHOLD: u32 = 9;

impl Mark {
    pub const ALL: [Mark; 4] = [Mark::Present, Mark::Absent, Mark::Late, Mark::Excused];

    /// Statut suivant lors d'un tap : présent → absent → retard → justifié.
    pub fn next(self) -> Mark {
        match self {
            Mark::Present => Mark::Absent,
            Mark::Absent => Mark::Late,
            Mark::Late => Mark::Excused,
            Mark::Excused => Mark::Present,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Mark::Present => "present",
            Mark::Absent => "absent",
            Mark::Late => "late",
            Mark::Excused => "excused",
        }
    }
    pub fn key(self) -> String {
        format!("attendance.mark.{}", self.id())
    }
}

impl Half {
    pub fn id(self) -> &'static str {
        match self {
            Half::Am => "am",
            Half::Pm => "pm",
        }
    }
    pub fn key(self) -> String {
        format!("attendance.half.{}", self.id())
    }
    /// Demi-journée correspondant à une heure (avant 12 h 30 : matin).
    pub fn of_time(t: NaiveTime) -> Half {
        if t < NaiveTime::from_hms_opt(12, 30, 0).expect("heure") {
            Half::Am
        } else {
            Half::Pm
        }
    }
}

/// Premier jour de l'année scolaire contenant `date` (1er septembre ;
/// août compte déjà pour la rentrée suivante).
pub fn school_year_start(date: NaiveDate) -> NaiveDate {
    let y = if date.month() >= 8 {
        date.year()
    } else {
        date.year() - 1
    };
    NaiveDate::from_ymd_opt(y, 9, 1).expect("date")
}

/// Compteurs d'un élève sur une période.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counters {
    /// Demi-jours d'absence injustifiée.
    pub unjustified: u32,
    /// Demi-jours d'absence justifiée.
    pub justified: u32,
    pub lates: u32,
    pub late_minutes: u32,
}

/// Niveau d'une alerte d'absences.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    /// Avertissement précoce (≥ 5).
    Warning,
    /// Seuil de signalement atteint (≥ 9).
    Report,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttendanceAlert {
    pub student_id: Id,
    pub class_id: Id,
    pub unjustified: u32,
    pub level: Level,
}

fn same_key(r: &Record, student: &str, date: NaiveDate, half: Half, slot: Option<&str>) -> bool {
    r.student_id == student && r.date == date && r.half == half && r.slot_id.as_deref() == slot
}

/// Statut enregistré (None = présent).
pub fn get_mark<'a>(
    data: &'a Data,
    student: &str,
    date: NaiveDate,
    half: Half,
    slot: Option<&str>,
) -> Option<&'a Record> {
    data.attendance
        .iter()
        .find(|r| same_key(r, student, date, half, slot))
}

/// Enregistre un statut ; « présent » supprime la ligne.
#[allow(clippy::too_many_arguments)]
pub fn set_mark(
    data: &mut Data,
    student: &str,
    date: NaiveDate,
    half: Half,
    slot: Option<&str>,
    mark: Mark,
    minutes_late: u32,
    note: &str,
) {
    data.attendance
        .retain(|r| !same_key(r, student, date, half, slot));
    if mark == Mark::Present {
        return;
    }
    data.attendance.push(Record {
        student_id: student.to_string(),
        date,
        half,
        slot_id: slot.map(str::to_string),
        mark,
        minutes_late: if mark == Mark::Late { minutes_late } else { 0 },
        note: note.trim().to_string(),
    });
}

/// Toute la classe présente (efface les lignes de cet appel).
pub fn mark_class_present(
    data: &mut Data,
    class_id: &str,
    date: NaiveDate,
    half: Half,
    slot: Option<&str>,
) {
    let ids: BTreeSet<Id> = data
        .students_of(class_id)
        .iter()
        .map(|s| s.id.clone())
        .collect();
    data.attendance.retain(|r| {
        !(ids.contains(&r.student_id)
            && r.date == date
            && r.half == half
            && r.slot_id.as_deref() == slot)
    });
}

/// Recopie l'appel précédent de la classe (même créneau s'il y en a un,
/// sinon la demi-journée précédente). Renvoie le nombre de lignes copiées.
pub fn copy_previous(
    data: &mut Data,
    class_id: &str,
    date: NaiveDate,
    half: Half,
    slot: Option<&str>,
) -> usize {
    let ids: BTreeSet<Id> = data
        .students_of(class_id)
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let cur = (date, half);
    let prev = data
        .attendance
        .iter()
        .filter(|r| ids.contains(&r.student_id) && r.slot_id.as_deref() == slot)
        .map(|r| (r.date, r.half))
        .filter(|k| *k < cur)
        .max();
    let Some((pd, ph)) = prev else { return 0 };
    let copies: Vec<Record> = data
        .attendance
        .iter()
        .filter(|r| {
            ids.contains(&r.student_id)
                && r.date == pd
                && r.half == ph
                && r.slot_id.as_deref() == slot
        })
        .cloned()
        .collect();
    mark_class_present(data, class_id, date, half, slot);
    let n = copies.len();
    for mut r in copies {
        r.date = date;
        r.half = half;
        data.attendance.push(r);
    }
    n
}

/// Compteurs d'un élève entre `from` et `to` (inclus). Un demi-jour compte
/// une seule fois, même si plusieurs cours ont été manqués ; une absence
/// injustifiée l'emporte sur une absence justifiée du même demi-jour.
pub fn counters(data: &Data, student: &str, from: NaiveDate, to: NaiveDate) -> Counters {
    let mut halves: BTreeMap<(NaiveDate, Half), bool> = BTreeMap::new(); // true = injustifié
    let mut c = Counters::default();
    for r in data
        .attendance
        .iter()
        .filter(|r| r.student_id == student && r.date >= from && r.date <= to)
    {
        match r.mark {
            Mark::Absent => {
                halves.insert((r.date, r.half), true);
            }
            Mark::Excused => {
                halves.entry((r.date, r.half)).or_insert(false);
            }
            Mark::Late => {
                c.lates += 1;
                c.late_minutes += r.minutes_late;
            }
            Mark::Present => {}
        }
    }
    for unjust in halves.values() {
        if *unjust {
            c.unjustified += 1;
        } else {
            c.justified += 1;
        }
    }
    c
}

/// Compteurs sur l'année scolaire en cours.
pub fn year_counters(data: &Data, student: &str, today: NaiveDate) -> Counters {
    counters(data, student, school_year_start(today), today)
}

/// Compteurs de tous les élèves d'une classe (ordre alphabétique).
pub fn class_stats(
    data: &Data,
    class_id: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<(Id, Counters)> {
    data.students_of(class_id)
        .iter()
        .map(|s| (s.id.clone(), counters(data, &s.id, from, to)))
        .collect()
}

/// Élèves ayant atteint un seuil, sur l'année scolaire (les plus touchés d'abord).
pub fn alerts(data: &Data, today: NaiveDate) -> Vec<AttendanceAlert> {
    let from = school_year_start(today);
    let mut out: Vec<AttendanceAlert> = data
        .students
        .iter()
        .filter_map(|s| {
            let n = counters(data, &s.id, from, today).unjustified;
            let level = if n >= REPORT_THRESHOLD {
                Level::Report
            } else if n >= WARN_THRESHOLD {
                Level::Warning
            } else {
                return None;
            };
            Some(AttendanceAlert {
                student_id: s.id.clone(),
                class_id: s.class_id.clone(),
                unjustified: n,
                level,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.unjustified
            .cmp(&a.unjustified)
            .then(a.student_id.cmp(&b.student_id))
    });
    out
}

fn cell(s: &str) -> String {
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Export CSV (`;`, BOM) d'une classe : une ligne par élève, compteurs de la
/// période, puis le détail des lignes (date, demi-journée, statut, motif).
pub fn class_csv(
    data: &Data,
    class_id: &str,
    from: NaiveDate,
    to: NaiveDate,
    lang: Lang,
) -> String {
    let mut out = String::from("\u{feff}");
    let head = [
        tr(lang, "student.last_name"),
        tr(lang, "student.first_name"),
        tr(lang, "attendance.unjustified"),
        tr(lang, "attendance.justified"),
        tr(lang, "attendance.lates"),
        tr(lang, "attendance.late_minutes"),
    ];
    out.push_str(&head.iter().map(|h| cell(h)).collect::<Vec<_>>().join(";"));
    out.push_str("\r\n");
    for s in data.students_of(class_id) {
        let c = counters(data, &s.id, from, to);
        let row = [
            cell(&s.last_name),
            cell(&s.first_name),
            c.unjustified.to_string(),
            c.justified.to_string(),
            c.lates.to_string(),
            c.late_minutes.to_string(),
        ];
        out.push_str(&row.join(";"));
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    let head = [
        tr(lang, "student.last_name"),
        tr(lang, "student.first_name"),
        tr(lang, "attendance.date"),
        tr(lang, "attendance.half_label"),
        tr(lang, "attendance.status"),
        tr(lang, "attendance.late_minutes"),
        tr(lang, "attendance.note"),
    ];
    out.push_str(&head.iter().map(|h| cell(h)).collect::<Vec<_>>().join(";"));
    out.push_str("\r\n");
    for s in data.students_of(class_id) {
        let mut rows: Vec<&Record> = data
            .attendance
            .iter()
            .filter(|r| r.student_id == s.id && r.date >= from && r.date <= to)
            .collect();
        rows.sort_by_key(|r| (r.date, r.half));
        for r in rows {
            let row = [
                cell(&s.last_name),
                cell(&s.first_name),
                r.date.format("%d/%m/%Y").to_string(),
                tr(lang, &r.half.key()),
                tr(lang, &r.mark.key()),
                if r.minutes_late > 0 {
                    r.minutes_late.to_string()
                } else {
                    String::new()
                },
                cell(&r.note),
            ];
            out.push_str(&row.join(";"));
            out.push_str("\r\n");
        }
    }
    out
}

/// Récapitulatif imprimable d'une classe sur une période.
pub fn class_html(
    data: &Data,
    class_id: &str,
    from: NaiveDate,
    to: NaiveDate,
    lang: Lang,
) -> String {
    let title = tr(lang, "attendance.title");
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font-family:system-ui,sans-serif;margin:24px;color:#111}}table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #bbb;padding:5px 8px;text-align:left}}th{{background:#eee}}td.n{{text-align:right}}tr.warn td{{background:#fff3d6}}tr.rep td{{background:#fbdcdc}}.meta{{color:#555;margin-bottom:12px}}</style></head><body>",
        lang.code(),
        esc(&title)
    );
    h.push_str(&format!(
        "<h1>{} — {}</h1><div class=\"meta\">{} – {}</div><table><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        esc(&title),
        esc(&data.class_label(class_id)),
        from.format("%d/%m/%Y"),
        to.format("%d/%m/%Y"),
        esc(&tr(lang, "attendance.student")),
        esc(&tr(lang, "attendance.unjustified")),
        esc(&tr(lang, "attendance.justified")),
        esc(&tr(lang, "attendance.lates")),
        esc(&tr(lang, "attendance.late_minutes")),
    ));
    for s in data.students_of(class_id) {
        let c = counters(data, &s.id, from, to);
        let cls = if c.unjustified >= REPORT_THRESHOLD {
            "rep"
        } else if c.unjustified >= WARN_THRESHOLD {
            "warn"
        } else {
            ""
        };
        h.push_str(&format!(
            "<tr class=\"{cls}\"><td>{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td></tr>",
            esc(&s.full_name()),
            c.unjustified,
            c.justified,
            c.lates,
            c.late_minutes
        ));
    }
    h.push_str("</tbody></table></body></html>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn setup() -> (Data, Id, Id) {
        let data = demo_data(Lang::Fr);
        let cid = data.classes[0].id.clone();
        let sid = data.students_of(&cid)[0].id.clone();
        (data, cid, sid)
    }

    #[test]
    fn set_get_and_present_removes() {
        let (mut data, _, sid) = setup();
        data.attendance.clear();
        set_mark(
            &mut data,
            &sid,
            d(11, 3),
            Half::Am,
            None,
            Mark::Late,
            7,
            " x ",
        );
        let r = get_mark(&data, &sid, d(11, 3), Half::Am, None).unwrap();
        assert_eq!(
            (r.mark, r.minutes_late, r.note.as_str()),
            (Mark::Late, 7, "x")
        );
        set_mark(
            &mut data,
            &sid,
            d(11, 3),
            Half::Am,
            None,
            Mark::Absent,
            9,
            "",
        );
        assert_eq!(data.attendance.len(), 1);
        assert_eq!(data.attendance[0].minutes_late, 0);
        set_mark(
            &mut data,
            &sid,
            d(11, 3),
            Half::Am,
            None,
            Mark::Present,
            0,
            "",
        );
        assert!(data.attendance.is_empty());
    }

    #[test]
    fn cycle() {
        let mut m = Mark::Present;
        let seq: Vec<Mark> = (0..4)
            .map(|_| {
                m = m.next();
                m
            })
            .collect();
        assert_eq!(
            seq,
            [Mark::Absent, Mark::Late, Mark::Excused, Mark::Present]
        );
    }

    #[test]
    fn halfday_counted_once() {
        let (mut data, _, sid) = setup();
        data.attendance.clear();
        for slot in ["a", "b", "c"] {
            set_mark(
                &mut data,
                &sid,
                d(11, 3),
                Half::Am,
                Some(slot),
                Mark::Absent,
                0,
                "",
            );
        }
        set_mark(
            &mut data,
            &sid,
            d(11, 3),
            Half::Pm,
            None,
            Mark::Excused,
            0,
            "",
        );
        set_mark(
            &mut data,
            &sid,
            d(11, 4),
            Half::Am,
            None,
            Mark::Late,
            10,
            "",
        );
        set_mark(
            &mut data,
            &sid,
            d(11, 5),
            Half::Am,
            Some("a"),
            Mark::Late,
            5,
            "",
        );
        // Absent l'emporte sur justifié dans le même demi-jour.
        set_mark(
            &mut data,
            &sid,
            d(11, 6),
            Half::Am,
            Some("a"),
            Mark::Excused,
            0,
            "",
        );
        set_mark(
            &mut data,
            &sid,
            d(11, 6),
            Half::Am,
            Some("b"),
            Mark::Absent,
            0,
            "",
        );
        let c = counters(&data, &sid, d(11, 1), d(11, 30));
        assert_eq!(
            c,
            Counters {
                unjustified: 2,
                justified: 1,
                lates: 2,
                late_minutes: 15
            }
        );
        // Période restreinte.
        let c = counters(&data, &sid, d(11, 4), d(11, 5));
        assert_eq!((c.unjustified, c.lates), (0, 2));
    }

    #[test]
    fn class_present_and_copy() {
        let (mut data, cid, sid) = setup();
        data.attendance.clear();
        set_mark(
            &mut data,
            &sid,
            d(11, 3),
            Half::Am,
            Some("s"),
            Mark::Absent,
            0,
            "grippe",
        );
        assert_eq!(
            copy_previous(&mut data, &cid, d(11, 10), Half::Am, Some("s")),
            1
        );
        assert_eq!(
            get_mark(&data, &sid, d(11, 10), Half::Am, Some("s"))
                .unwrap()
                .note,
            "grippe"
        );
        assert_eq!(
            copy_previous(&mut data, &cid, d(11, 1), Half::Am, Some("s")),
            0
        );
        mark_class_present(&mut data, &cid, d(11, 10), Half::Am, Some("s"));
        assert_eq!(data.attendance.len(), 1);
    }

    #[test]
    fn thresholds_and_alerts() {
        let (mut data, _, sid) = setup();
        data.attendance.clear();
        for day in 1..=9 {
            set_mark(
                &mut data,
                &sid,
                d(10, day),
                Half::Am,
                None,
                Mark::Absent,
                0,
                "",
            );
            let a = alerts(&data, d(11, 29));
            let n = day;
            let lvl = a.iter().find(|x| x.student_id == sid).map(|x| x.level);
            match n {
                0..=4 => assert_eq!(lvl, None),
                5..=8 => assert_eq!(lvl, Some(Level::Warning)),
                _ => assert_eq!(lvl, Some(Level::Report)),
            }
        }
        // L'année scolaire précédente n'est pas comptée.
        assert!(alerts(&data, d(8, 15)).is_empty());
    }

    #[test]
    fn year_start() {
        assert_eq!(school_year_start(d(11, 29)), d(9, 1));
        assert_eq!(
            school_year_start(d(3, 1)),
            NaiveDate::from_ymd_opt(2025, 9, 1).unwrap()
        );
    }

    #[test]
    fn exports() {
        let (mut data, cid, sid) = setup();
        data.attendance.clear();
        set_mark(
            &mut data,
            &sid,
            d(11, 3),
            Half::Am,
            None,
            Mark::Absent,
            0,
            "a;b",
        );
        for lang in Lang::ALL {
            let csv = class_csv(&data, &cid, d(9, 1), d(11, 30), lang);
            assert!(csv.starts_with('\u{feff}'));
            assert!(csv.contains("\"a;b\""));
            assert!(!csv.contains("attendance."));
            let html = class_html(&data, &cid, d(9, 1), d(11, 30), lang);
            assert!(html.contains("<table>") && !html.contains("attendance."));
        }
    }
}
