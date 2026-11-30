//! Temps de travail : chronomètre et saisie manuelle du travail « invisible »
//! (préparation, corrections, administratif, réunions…), avec bilan
//! hebdomadaire — soirées, week-ends, congés — pour objectiver la charge et
//! protéger la vie privée (droit à la déconnexion). Les données restent sur
//! l'appareil.

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::holidays;
use crate::i18n::{tr, Lang};
use crate::model::{new_id, Data, Id};

/// Heure à partir de laquelle le travail compte comme « soirée ».
pub const EVENING_HOUR: u32 = 20;
/// Avant cette heure, le travail compte aussi comme « soirée » (nuit).
pub const MORNING_HOUR: u32 = 6;

/// Nature du travail effectué hors des heures de cours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    #[default]
    Preparation,
    Correction,
    /// Bulletins, PIA, DAccE…
    Admin,
    /// Concertation, conseils de classe.
    Meeting,
    Parents,
    Training,
    Other,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Preparation,
        Category::Correction,
        Category::Admin,
        Category::Meeting,
        Category::Parents,
        Category::Training,
        Category::Other,
    ];

    /// Identifiant stable (même valeur que dans le fichier de données).
    pub fn id(self) -> &'static str {
        match self {
            Category::Preparation => "preparation",
            Category::Correction => "correction",
            Category::Admin => "admin",
            Category::Meeting => "meeting",
            Category::Parents => "parents",
            Category::Training => "training",
            Category::Other => "other",
        }
    }

    pub fn from_id(id: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Clé de traduction du libellé.
    pub fn key(self) -> String {
        format!("worktime.cat_{}", self.id())
    }

    /// Position dans `ALL` (indexation des totaux).
    pub fn index(self) -> usize {
        Category::ALL
            .iter()
            .position(|c| *c == self)
            .unwrap_or_default()
    }
}

/// Une période de travail ; `end` à `None` = chronomètre en cours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: Id,
    pub start: NaiveDateTime,
    #[serde(default)]
    pub end: Option<NaiveDateTime>,
    #[serde(default)]
    pub category: Category,
    #[serde(default)]
    pub class_id: Option<Id>,
    #[serde(default)]
    pub note: String,
}

impl Session {
    pub fn is_running(&self) -> bool {
        self.end.is_none()
    }

    /// Fin effective : `now` si la session est en cours (jamais avant le début).
    pub fn end_at(&self, now: NaiveDateTime) -> NaiveDateTime {
        self.end.unwrap_or(now).max(self.start)
    }

    /// Durée en minutes entières.
    pub fn minutes(&self, now: NaiveDateTime) -> u32 {
        (self.end_at(now) - self.start).num_minutes().max(0) as u32
    }
}

/// Journal du temps de travail (champ `Data.worktime`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkLog {
    #[serde(default)]
    pub sessions: Vec<Session>,
    /// Plafond hebdomadaire personnel (heures), au-delà : message bienveillant.
    #[serde(default)]
    pub weekly_limit_hours: Option<f64>,
}

/// Session en cours, s'il y en a une.
pub fn running(data: &Data) -> Option<&Session> {
    data.worktime.sessions.iter().find(|s| s.is_running())
}

/// Démarre le chronomètre ; une session déjà en cours est d'abord arrêtée.
pub fn start(data: &mut Data, now: NaiveDateTime, category: Category, class_id: Option<Id>) -> Id {
    stop(data, now);
    let id = new_id();
    data.worktime.sessions.push(Session {
        id: id.clone(),
        start: now,
        end: None,
        category,
        class_id,
        note: String::new(),
    });
    id
}

/// Arrête la session en cours ; renvoie `false` s'il n'y en avait pas.
pub fn stop(data: &mut Data, now: NaiveDateTime) -> bool {
    let mut stopped = false;
    for s in data.worktime.sessions.iter_mut().filter(|s| s.is_running()) {
        s.end = Some(now.max(s.start));
        stopped = true;
    }
    stopped
}

/// Ajoute une session saisie à la main ; `None` si la fin ne suit pas le début.
pub fn add_manual(
    data: &mut Data,
    start: NaiveDateTime,
    end: NaiveDateTime,
    category: Category,
    class_id: Option<Id>,
    note: String,
) -> Option<Id> {
    if end <= start {
        return None;
    }
    let id = new_id();
    data.worktime.sessions.push(Session {
        id: id.clone(),
        start,
        end: Some(end),
        category,
        class_id,
        note,
    });
    Some(id)
}

/// Remplace la session de même id (modification) ; refuse une fin avant le début.
pub fn update(data: &mut Data, session: Session) -> bool {
    if session.end.is_some_and(|e| e <= session.start) {
        return false;
    }
    match data
        .worktime
        .sessions
        .iter_mut()
        .find(|s| s.id == session.id)
    {
        Some(s) => {
            *s = session;
            true
        }
        None => false,
    }
}

pub fn delete(data: &mut Data, id: &str) {
    data.worktime.sessions.retain(|s| s.id != id);
}

/// Lundi de la semaine contenant `date`.
pub fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Days::new(date.weekday().num_days_from_monday() as u64)
}

fn midnight(date: NaiveDate) -> NaiveDateTime {
    date.and_time(NaiveTime::MIN)
}

/// Découpe `[start, end)` par jour calendaire : une session qui passe minuit
/// compte pour chaque jour concerné (jour, soirée, week-end).
pub fn split_by_day(
    start: NaiveDateTime,
    end: NaiveDateTime,
) -> Vec<(NaiveDate, NaiveDateTime, NaiveDateTime)> {
    let mut out = Vec::new();
    let mut cur = start;
    while cur < end {
        let date = cur.date();
        let next = midnight(date + Days::new(1));
        let stop = end.min(next);
        out.push((date, cur, stop));
        cur = stop;
    }
    out
}

/// Minutes de `[a, b)` (même jour) en soirée ou de nuit : après 20 h ou avant 6 h.
fn evening_minutes(date: NaiveDate, a: NaiveDateTime, b: NaiveDateTime) -> u32 {
    let at = |h| date.and_hms_opt(h, 0, 0).unwrap_or_else(|| midnight(date));
    let overlap = |from: NaiveDateTime, to: NaiveDateTime| {
        let (x, y) = (a.max(from), b.min(to));
        if y > x {
            (y - x).num_minutes() as u32
        } else {
            0
        }
    };
    overlap(midnight(date), at(MORNING_HOUR))
        + overlap(at(EVENING_HOUR), midnight(date + Days::new(1)))
}

/// Jour de congé (vacances officielles ou fermeture locale), week-ends exclus.
pub fn is_holiday(data: &Data, date: NaiveDate) -> bool {
    date.weekday().number_from_monday() <= 5 && holidays::closure_on(data, date).is_some()
}

/// Minutes de cours estimées d'un jour, d'après l'horaire (jours de congé exclus).
pub fn teaching_minutes_on(data: &Data, date: NaiveDate) -> u32 {
    let wd = date.weekday().number_from_monday() as u8;
    data.slots
        .iter()
        .filter(|s| s.weekday == wd && s.class_id.is_some())
        .filter(|s| {
            let school = s.school_id.clone().or_else(|| {
                s.class_id
                    .as_deref()
                    .and_then(|c| data.class(c))
                    .and_then(|c| c.school_id.clone())
            });
            holidays::is_school_day_for(data, date, school.as_deref())
        })
        .map(|s| (s.end - s.start).num_minutes().max(0) as u32)
        .sum()
}

/// Totaux d'une journée (minutes de travail hors cours par catégorie).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DayTotals {
    pub date: Option<NaiveDate>,
    pub by_category: [u32; 7],
    pub teaching: u32,
}

impl DayTotals {
    pub fn total(&self) -> u32 {
        self.by_category.iter().sum()
    }
}

/// Bilan d'une semaine (du lundi au dimanche).
#[derive(Clone, Debug, PartialEq)]
pub struct WeekSummary {
    pub monday: NaiveDate,
    /// Sept jours, lundi en premier.
    pub days: Vec<DayTotals>,
    /// Minutes de travail hors cours par catégorie (index : `Category::index`).
    pub by_category: [u32; 7],
    /// Total hors cours.
    pub total: u32,
    /// Cours donnés, estimés d'après l'horaire.
    pub teaching: u32,
    /// Minutes en soirée (après 20 h) ou de nuit (avant 6 h).
    pub evening: u32,
    /// Minutes le samedi et le dimanche.
    pub weekend: u32,
    /// Minutes un jour de congé scolaire.
    pub holiday: u32,
}

impl WeekSummary {
    /// Total hors cours + cours (charge réelle de la semaine).
    pub fn grand_total(&self) -> u32 {
        self.total + self.teaching
    }

    /// Charge réelle dépasse-t-elle le plafond personnel (en heures) ?
    pub fn over_limit(&self, limit_hours: f64) -> bool {
        f64::from(self.grand_total()) > limit_hours * 60.0
    }
}

/// Bilan de la semaine commençant le lundi `monday` ; une session en cours
/// compte jusqu'à `now`.
pub fn week_summary(data: &Data, monday: NaiveDate, now: NaiveDateTime) -> WeekSummary {
    let monday = monday_of(monday);
    let week_start = midnight(monday);
    let week_end = midnight(monday + Days::new(7));
    let mut w = WeekSummary {
        monday,
        days: (0..7u64)
            .map(|i| {
                let date = monday + Days::new(i);
                DayTotals {
                    date: Some(date),
                    by_category: [0; 7],
                    teaching: teaching_minutes_on(data, date),
                }
            })
            .collect(),
        by_category: [0; 7],
        total: 0,
        teaching: 0,
        evening: 0,
        weekend: 0,
        holiday: 0,
    };
    for s in &data.worktime.sessions {
        let (a, b) = (s.start.max(week_start), s.end_at(now).min(week_end));
        if b <= a {
            continue;
        }
        for (date, from, to) in split_by_day(a, b) {
            let mins = (to - from).num_minutes() as u32;
            let day = (date - monday).num_days() as usize;
            let cat = s.category.index();
            w.days[day].by_category[cat] += mins;
            w.by_category[cat] += mins;
            w.total += mins;
            w.evening += evening_minutes(date, from, to);
            if date.weekday().number_from_monday() >= 6 {
                w.weekend += mins;
            }
            if is_holiday(data, date) {
                w.holiday += mins;
            }
        }
    }
    w.teaching = w.days.iter().map(|d| d.teaching).sum();
    w
}

/// Bilans des `n_weeks` dernières semaines (la semaine de `today` comprise),
/// de la plus ancienne à la plus récente.
pub fn history(
    data: &Data,
    today: NaiveDate,
    n_weeks: usize,
    now: NaiveDateTime,
) -> Vec<WeekSummary> {
    let this = monday_of(today);
    (0..n_weeks as u64)
        .rev()
        .map(|i| week_summary(data, this - Days::new(7 * i), now))
        .collect()
}

/// Minutes → « 3 h 05 » (indépendant de la langue : « 3:05 »).
pub fn fmt_duration(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// Cellule CSV : guillemets si besoin, et neutralisation des formules
/// (`=`, `+`, `-`, `@`) pour les tableurs.
fn cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Export CSV (séparateur `;`, BOM UTF-8 pour Excel) des sessions de `from` à
/// `to` incluses, de la plus ancienne à la plus récente.
pub fn to_csv(
    data: &Data,
    from: NaiveDate,
    to: NaiveDate,
    lang: Lang,
    now: NaiveDateTime,
) -> String {
    let mut out = String::from('\u{feff}');
    let headers: Vec<String> = [
        "csv_date",
        "csv_start",
        "csv_end",
        "csv_minutes",
        "csv_category",
        "csv_class",
        "csv_note",
    ]
    .iter()
    .map(|k| cell(&tr(lang, &format!("worktime.{k}"))))
    .collect();
    out.push_str(&headers.join(";"));
    out.push_str("\r\n");
    let mut sessions: Vec<&Session> = data
        .worktime
        .sessions
        .iter()
        .filter(|s| s.start.date() >= from && s.start.date() <= to)
        .collect();
    sessions.sort_by_key(|s| s.start);
    for s in sessions {
        let end = s.end_at(now);
        let class = s
            .class_id
            .as_deref()
            .and_then(|c| data.class(c))
            .map(|c| c.name.as_str())
            .unwrap_or("");
        let row = [
            s.start.format("%Y-%m-%d").to_string(),
            s.start.format("%H:%M").to_string(),
            end.format("%H:%M").to_string(),
            s.minutes(now).to_string(),
            tr(lang, &s.category.key()),
            class.to_string(),
            s.note.replace(['\r', '\n'], " "),
        ];
        out.push_str(&row.iter().map(|c| cell(c)).collect::<Vec<_>>().join(";"));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, mi, 0)
            .unwrap()
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn category_ids_roundtrip() {
        for c in Category::ALL {
            assert_eq!(Category::from_id(c.id()), Some(c));
            assert_eq!(
                c.index(),
                Category::ALL.iter().position(|x| *x == c).unwrap()
            );
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.id()));
        }
    }

    #[test]
    fn start_stops_the_running_session() {
        let mut d = Data::default();
        start(&mut d, dt(2026, 11, 23, 18, 0), Category::Preparation, None);
        assert!(running(&d).is_some());
        start(&mut d, dt(2026, 11, 23, 19, 0), Category::Correction, None);
        assert_eq!(d.worktime.sessions.len(), 2);
        assert_eq!(d.worktime.sessions[0].end, Some(dt(2026, 11, 23, 19, 0)));
        assert_eq!(running(&d).unwrap().category, Category::Correction);
        assert!(stop(&mut d, dt(2026, 11, 23, 19, 30)));
        assert!(running(&d).is_none());
        assert!(!stop(&mut d, dt(2026, 11, 23, 20, 0)));
        assert_eq!(d.worktime.sessions[1].minutes(dt(2026, 11, 24, 0, 0)), 30);
    }

    #[test]
    fn manual_rejects_empty_range() {
        let mut d = Data::default();
        let t = dt(2026, 11, 23, 18, 0);
        assert!(add_manual(&mut d, t, t, Category::Admin, None, String::new()).is_none());
        let id = add_manual(
            &mut d,
            t,
            dt(2026, 11, 23, 19, 0),
            Category::Admin,
            None,
            String::new(),
        )
        .unwrap();
        let mut s = d.worktime.sessions[0].clone();
        s.end = Some(dt(2026, 11, 23, 17, 0));
        assert!(!update(&mut d, s));
        delete(&mut d, &id);
        assert!(d.worktime.sessions.is_empty());
    }

    #[test]
    fn split_across_midnight() {
        let parts = split_by_day(dt(2026, 11, 27, 23, 0), dt(2026, 11, 28, 1, 30));
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0, date(2026, 11, 27));
        assert_eq!((parts[0].2 - parts[0].1).num_minutes(), 60);
        assert_eq!((parts[1].2 - parts[1].1).num_minutes(), 90);
        assert!(split_by_day(dt(2026, 11, 27, 9, 0), dt(2026, 11, 27, 9, 0)).is_empty());
    }

    #[test]
    fn evening_weekend_and_midnight_accounting() {
        let mut d = Data::default();
        // Vendredi 27/11 23:00 → samedi 28/11 01:30 : 150 min de soirée/nuit,
        // dont 90 min un samedi.
        add_manual(
            &mut d,
            dt(2026, 11, 27, 23, 0),
            dt(2026, 11, 28, 1, 30),
            Category::Correction,
            None,
            String::new(),
        );
        // Lundi 23/11 19:30 → 21:00 : 60 min de soirée sur 90.
        add_manual(
            &mut d,
            dt(2026, 11, 23, 19, 30),
            dt(2026, 11, 23, 21, 0),
            Category::Preparation,
            None,
            String::new(),
        );
        let w = week_summary(&d, date(2026, 11, 25), dt(2026, 11, 30, 12, 0));
        assert_eq!(w.monday, date(2026, 11, 23));
        assert_eq!(w.total, 240);
        assert_eq!(w.evening, 150 + 60);
        assert_eq!(w.weekend, 90);
        assert_eq!(w.by_category[Category::Correction.index()], 150);
        assert_eq!(w.days[4].total(), 60);
        assert_eq!(w.days[5].total(), 90);
        // La semaine suivante ne contient rien.
        let next = week_summary(&d, date(2026, 11, 30), dt(2026, 11, 30, 12, 0));
        assert_eq!(next.total, 0);
    }

    #[test]
    fn holiday_minutes_and_running_session() {
        // Congé de Noël 2026 : lundi 28/12.
        let mut dec = Data::default();
        dec.profile.community = holidays::Community::Fwb;
        assert!(is_holiday(&dec, date(2026, 12, 28)));
        assert!(!is_holiday(&dec, date(2026, 11, 26)));
        assert!(!is_holiday(&dec, date(2026, 12, 27))); // dimanche : week-end
        start(
            &mut dec,
            dt(2026, 12, 28, 10, 0),
            Category::Preparation,
            None,
        );
        let w = week_summary(&dec, date(2026, 12, 28), dt(2026, 12, 28, 11, 15));
        assert_eq!(w.total, 75);
        assert_eq!(w.holiday, 75);
        assert_eq!(w.weekend, 0);
    }

    #[test]
    fn teaching_from_timetable_skips_holidays() {
        let mut d = crate::demo::demo_data(Lang::Fr);
        d.profile.community = holidays::Community::Fwb;
        let week = week_summary(&d, date(2026, 11, 23), dt(2026, 11, 26, 12, 0));
        assert!(week.teaching > 0);
        assert_eq!(week.grand_total(), week.teaching + week.total);
        // Vacances de Noël : aucun cours.
        let xmas = week_summary(&d, date(2026, 12, 28), dt(2026, 12, 28, 12, 0));
        assert_eq!(xmas.teaching, 0);
    }

    #[test]
    fn limit_and_history() {
        let mut d = Data::default();
        add_manual(
            &mut d,
            dt(2026, 11, 24, 8, 0),
            dt(2026, 11, 24, 18, 0),
            Category::Admin,
            None,
            String::new(),
        );
        let w = week_summary(&d, date(2026, 11, 24), dt(2026, 11, 26, 0, 0));
        assert!(w.over_limit(9.0));
        assert!(!w.over_limit(10.0));
        let h = history(&d, date(2026, 11, 26), 8, dt(2026, 11, 26, 0, 0));
        assert_eq!(h.len(), 8);
        assert_eq!(h[7].monday, date(2026, 11, 23));
        assert_eq!(h[7].total, 600);
        assert_eq!(h[0].total, 0);
    }

    #[test]
    fn csv_export_is_escaped() {
        let mut d = Data::default();
        add_manual(
            &mut d,
            dt(2026, 11, 23, 19, 0),
            dt(2026, 11, 23, 20, 30),
            Category::Meeting,
            None,
            "=cmd;\"x\"".into(),
        );
        let csv = to_csv(
            &d,
            date(2026, 11, 1),
            date(2026, 11, 30),
            Lang::Fr,
            dt(2026, 12, 1, 0, 0),
        );
        assert!(csv.starts_with('\u{feff}'));
        let lines: Vec<&str> = csv.trim_end().split("\r\n").collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains(';'));
        assert!(lines[1].starts_with("2026-11-23;19:00;20:30;90;"));
        assert!(lines[1].ends_with("\"'=cmd;\"\"x\"\"\""));
    }

    #[test]
    fn old_files_load_without_worktime() {
        let json = serde_json::to_string(&Data::default()).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove("worktime");
        let d: Data = serde_json::from_value(v).unwrap();
        assert!(d.worktime.sessions.is_empty());
        assert_eq!(d.worktime.weekly_limit_hours, None);
    }
}
