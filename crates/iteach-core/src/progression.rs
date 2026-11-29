//! Planification annuelle (progression) : séquences d'apprentissage
//! réparties sur les cours réellement disponibles de l'année scolaire
//! (horaire, congés officiels de la Communauté, jours sans cours), avec
//! comparaison au journal de classe (en avance / en retard).

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::holidays;
use crate::i18n::{tr, tr_args, Lang};
use crate::model::{new_id, Data, Id, ScheduleSlot};

/// Une séquence (chapitre, unité d'apprentissage) d'une classe et d'une matière.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: Id,
    pub class_id: Id,
    #[serde(default)]
    pub subject: Option<String>,
    pub title: String,
    /// Nombre de périodes (cours) prévues.
    pub lessons: u32,
    /// Objectifs / attendus du référentiel (texte libre).
    #[serde(default)]
    pub objectives: String,
    /// Ordre dans la progression.
    #[serde(default)]
    pub order: u32,
    /// Date de début imposée (sinon : à la suite de la précédente).
    #[serde(default)]
    pub not_before: Option<NaiveDate>,
    /// Séquence terminée.
    #[serde(default)]
    pub done: bool,
}

impl Sequence {
    pub fn new(class_id: &str, subject: Option<&str>, title: &str, lessons: u32) -> Sequence {
        Sequence {
            id: new_id(),
            class_id: class_id.to_string(),
            subject: subject.map(str::to_string),
            title: title.trim().to_string(),
            lessons,
            objectives: String::new(),
            order: 0,
            not_before: None,
            done: false,
        }
    }
}

/// Séquences d'une classe/matière, dans l'ordre de la progression.
pub fn sequences_for<'a>(
    data: &'a Data,
    class_id: &str,
    subject: Option<&str>,
) -> Vec<&'a Sequence> {
    let mut v: Vec<&Sequence> = data
        .progression
        .iter()
        .filter(|s| s.class_id == class_id && s.subject.as_deref() == subject)
        .collect();
    v.sort_by_key(|s| s.order);
    v
}

/// Réécrit `order` en 0..n pour la classe/matière (dans l'ordre actuel).
pub fn renumber(data: &mut Data, class_id: &str, subject: Option<&str>) {
    let ids: Vec<Id> = sequences_for(data, class_id, subject)
        .iter()
        .map(|s| s.id.clone())
        .collect();
    for (i, id) in ids.iter().enumerate() {
        if let Some(s) = data.progression.iter_mut().find(|s| s.id == *id) {
            s.order = i as u32;
        }
    }
}

/// Ajoute une séquence à la fin de la progression.
pub fn add(data: &mut Data, mut seq: Sequence) {
    let next = sequences_for(data, &seq.class_id, seq.subject.as_deref())
        .iter()
        .map(|s| s.order + 1)
        .max()
        .unwrap_or(0);
    seq.order = next;
    data.progression.push(seq);
}

/// Déplace une séquence d'un cran (vers le haut ou le bas). Faux si impossible.
pub fn move_sequence(data: &mut Data, id: &str, up: bool) -> bool {
    let Some((class_id, subject)) = data
        .progression
        .iter()
        .find(|s| s.id == id)
        .map(|s| (s.class_id.clone(), s.subject.clone()))
    else {
        return false;
    };
    renumber(data, &class_id, subject.as_deref());
    let Some(pos) = data
        .progression
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.order)
    else {
        return false;
    };
    let target = if up {
        match pos.checked_sub(1) {
            Some(t) => t,
            None => return false,
        }
    } else {
        pos + 1
    };
    let Some(other) = data
        .progression
        .iter()
        .find(|s| s.class_id == class_id && s.subject == subject && s.order == target)
        .map(|s| s.id.clone())
    else {
        return false;
    };
    for s in data.progression.iter_mut() {
        if s.id == id {
            s.order = target;
        } else if s.id == other {
            s.order = pos;
        }
    }
    true
}

/// Copie la progression vers une autre classe (classes parallèles) ;
/// les séquences ne sont pas marquées terminées. Renvoie le nombre copié.
pub fn duplicate_to_class(
    data: &mut Data,
    from_class: &str,
    subject: Option<&str>,
    to_class: &str,
) -> usize {
    if from_class == to_class {
        return 0;
    }
    let copies: Vec<Sequence> = sequences_for(data, from_class, subject)
        .into_iter()
        .map(|s| Sequence {
            id: new_id(),
            class_id: to_class.to_string(),
            done: false,
            ..s.clone()
        })
        .collect();
    let n = copies.len();
    for c in copies {
        add(data, c);
    }
    n
}

/// Importe un texte brut : une séquence par ligne, « Titre ; 6 » ou « Titre (6) ».
/// Sans nombre, la séquence compte 1 période. Renvoie le nombre de séquences ajoutées.
pub fn import_text(data: &mut Data, class_id: &str, subject: Option<&str>, text: &str) -> usize {
    let mut n = 0;
    for line in text.lines() {
        let line = line.trim().trim_start_matches(['-', '*', '•']).trim();
        if line.is_empty() {
            continue;
        }
        let (title, lessons) = parse_line(line);
        if title.is_empty() {
            continue;
        }
        add(data, Sequence::new(class_id, subject, &title, lessons));
        n += 1;
    }
    n
}

fn parse_line(line: &str) -> (String, u32) {
    if let Some((t, n)) = line.rsplit_once(';') {
        if let Ok(n) = n.trim().parse::<u32>() {
            return (t.trim().to_string(), n.max(1));
        }
    }
    if let Some(body) = line.strip_suffix(')') {
        if let Some((t, n)) = body.rsplit_once('(') {
            if let Ok(n) = n.trim().parse::<u32>() {
                return (t.trim().to_string(), n.max(1));
            }
        }
    }
    (line.to_string(), 1)
}

/// Bornes de l'année scolaire contenant `date` (données officielles, sinon 1er sept. → 30 juin).
pub fn year_bounds(data: &Data, date: NaiveDate) -> (NaiveDate, NaiveDate) {
    let c = data.profile.community;
    holidays::school_years()
        .iter()
        .filter(|y| y.community == c && y.last_day >= date)
        .min_by_key(|y| y.last_day)
        .filter(|y| date >= y.first_day - chrono::Days::new(60))
        .map(|y| (y.first_day, y.last_day))
        .unwrap_or_else(|| {
            let y = if date.month() >= 8 {
                date.year()
            } else {
                date.year() - 1
            };
            (
                NaiveDate::from_ymd_opt(y, 9, 1).unwrap_or(date),
                NaiveDate::from_ymd_opt(y + 1, 6, 30).unwrap_or(date),
            )
        })
}

/// Tous les cours réels de la classe (et de la matière si l'horaire en compte)
/// entre deux dates incluses, hors congés, fermetures et jours sans cours.
pub fn available_lessons<'a>(
    data: &'a Data,
    class_id: &str,
    subject: Option<&str>,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<(NaiveDate, &'a ScheduleSlot)> {
    let class_slots: Vec<&ScheduleSlot> = data
        .slots
        .iter()
        .filter(|s| s.class_id.as_deref() == Some(class_id))
        .collect();
    let by_subject: Vec<&ScheduleSlot> = class_slots
        .iter()
        .copied()
        .filter(|s| subject.is_some() && s.subject.as_deref() == subject)
        .collect();
    let slots = if by_subject.is_empty() {
        class_slots
    } else {
        by_subject
    };
    let mut out = Vec::new();
    for date in from.iter_days().take_while(|d| *d <= to) {
        let wd = date.weekday().number_from_monday() as u8;
        for s in slots.iter().filter(|s| s.weekday == wd) {
            let school = s
                .school_id
                .clone()
                .or_else(|| data.class(class_id).and_then(|c| c.school_id.clone()));
            if holidays::is_school_day_for(data, date, school.as_deref()) {
                out.push((date, *s));
            }
        }
    }
    out.sort_by_key(|(d, s)| (*d, s.start));
    out
}

/// Placement d'une séquence sur le calendrier.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub sequence_id: Id,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    /// Une date par période placée (répétée si deux périodes le même jour).
    pub lessons: Vec<NaiveDate>,
    /// Périodes qui ne tiennent pas avant la fin de l'année.
    pub missing: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub items: Vec<Planned>,
    /// Total des périodes de trop.
    pub overflow: u32,
    /// Périodes disponibles non utilisées (après la dernière séquence ou sautées).
    pub spare: usize,
    pub year_end: NaiveDate,
}

/// Répartit les séquences, dans l'ordre, sur les cours disponibles à partir de `year_start`.
pub fn plan(data: &Data, class_id: &str, subject: Option<&str>, year_start: NaiveDate) -> Plan {
    let (_, year_end) = year_bounds(data, year_start);
    let lessons = available_lessons(data, class_id, subject, year_start, year_end);
    let mut cursor = 0usize;
    let mut items = Vec::new();
    let mut overflow = 0;
    let mut used = 0usize;
    for seq in sequences_for(data, class_id, subject) {
        if let Some(nb) = seq.not_before {
            while cursor < lessons.len() && lessons[cursor].0 < nb {
                cursor += 1;
            }
        }
        let take = (seq.lessons as usize).min(lessons.len().saturating_sub(cursor));
        let dates: Vec<NaiveDate> = lessons[cursor..cursor + take].iter().map(|l| l.0).collect();
        cursor += take;
        used += take;
        let missing = seq.lessons - take as u32;
        overflow += missing;
        items.push(Planned {
            sequence_id: seq.id.clone(),
            start: dates.first().copied(),
            end: dates.last().copied(),
            lessons: dates,
            missing,
        });
    }
    Plan {
        items,
        overflow,
        spare: lessons.len() - used,
        year_end,
    }
}

/// Avancement réel comparé au planning.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// Séquence qui devrait être en cours aujourd'hui selon le planning.
    pub expected: Option<Id>,
    /// Première séquence non terminée.
    pub current: Option<Id>,
    /// Périodes réellement données (journal ou séquences terminées).
    pub actual: usize,
    /// Périodes prévues d'ici aujourd'hui.
    pub expected_lessons: usize,
    /// Positif = en avance, négatif = en retard (en périodes).
    pub delta: i64,
}

pub fn status(
    data: &Data,
    class_id: &str,
    subject: Option<&str>,
    year_start: NaiveDate,
    today: NaiveDate,
) -> Status {
    let p = plan(data, class_id, subject, year_start);
    let seqs = sequences_for(data, class_id, subject);
    let given = data
        .journal
        .iter()
        .filter(|e| {
            e.class_id == class_id
                && e.subject.as_deref() == subject
                && e.date >= year_start
                && e.date <= today
                && !e.is_blank()
        })
        .count();
    let done: usize = seqs
        .iter()
        .filter(|s| s.done)
        .map(|s| s.lessons as usize)
        .sum();
    let actual = given.max(done);
    let expected_lessons = p
        .items
        .iter()
        .flat_map(|i| i.lessons.iter())
        .filter(|d| **d <= today)
        .count();
    let mut left = expected_lessons;
    let mut expected = None;
    for s in &seqs {
        expected = Some(s.id.clone());
        if left <= s.lessons as usize {
            break;
        }
        left -= s.lessons as usize;
    }
    if expected_lessons == 0 {
        expected = seqs.first().map(|s| s.id.clone());
    }
    Status {
        expected,
        current: seqs.iter().find(|s| !s.done).map(|s| s.id.clone()),
        actual,
        expected_lessons,
        delta: actual as i64 - expected_lessons as i64,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CSS: &str = "body{font-family:system-ui,sans-serif;margin:24px;color:#1b1f2a}h1{font-size:20px;margin:0 0 4px}.sub{color:#555;margin:0 0 16px}table{border-collapse:collapse;width:100%}th,td{border:1px solid #bbb;padding:6px 8px;text-align:left;vertical-align:top;font-size:13px}th{background:#f0f2f6}.warn{color:#b3261e;font-weight:600}.done{color:#2e7d32}@media print{body{margin:8mm}}";

/// Vue d'ensemble de l'année, imprimable (HTML autonome, échappé).
pub fn render_html(
    data: &Data,
    class_id: &str,
    subject: Option<&str>,
    year_start: NaiveDate,
    lang: Lang,
) -> String {
    let class_name = data.class(class_id).map(|c| c.name.as_str()).unwrap_or("");
    let mut title = format!("{} — {}", tr(lang, "progression.export_title"), class_name);
    if let Some(s) = subject {
        title.push_str(&format!(" — {}", data.subject_name(s, lang)));
    }
    let p = plan(data, class_id, subject, year_start);
    let fmt = |d: Option<NaiveDate>| {
        d.map(|d| d.format("%d/%m/%Y").to_string())
            .unwrap_or_else(|| "—".into())
    };
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{CSS}</style></head><body><h1>{t}</h1><p class=\"sub\">{} → {}</p><table><tr><th>#</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>",
        lang.code(),
        year_start.format("%d/%m/%Y"),
        p.year_end.format("%d/%m/%Y"),
        esc(&tr(lang, "progression.col_title")),
        esc(&tr(lang, "progression.col_lessons")),
        esc(&tr(lang, "progression.col_dates")),
        esc(&tr(lang, "progression.col_objectives")),
        t = esc(&title)
    );
    let seqs = sequences_for(data, class_id, subject);
    for (i, (s, pl)) in seqs.iter().zip(&p.items).enumerate() {
        let mark = if s.done {
            " <span class=\"done\">✓</span>"
        } else {
            ""
        };
        let warn = if pl.missing > 0 {
            format!(
                "<br><span class=\"warn\">{}</span>",
                esc(&tr_args(
                    lang,
                    "progression.overflow_seq",
                    &[("n", pl.missing.to_string())]
                ))
            )
        } else {
            String::new()
        };
        h.push_str(&format!(
            "<tr><td>{}</td><td>{}{}</td><td>{}</td><td>{} → {}{}</td><td>{}</td></tr>",
            i + 1,
            esc(&s.title),
            mark,
            s.lessons,
            fmt(pl.start),
            fmt(pl.end),
            warn,
            esc(s.objectives.trim())
                .replace("\r\n", "\n")
                .replace('\n', "<br>"),
        ));
    }
    h.push_str("</table>");
    if p.overflow > 0 {
        h.push_str(&format!(
            "<p class=\"warn\">{}</p>",
            esc(&tr_args(
                lang,
                "progression.overflow",
                &[("n", p.overflow.to_string())]
            ))
        ));
    }
    h.push_str("</body></html>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    fn setup() -> (Data, String) {
        let mut d = demo_data(Lang::Fr);
        d.progression.clear();
        let c = d.classes[0].id.clone();
        (d, c)
    }

    #[test]
    fn lessons_skip_holidays() {
        let (d, c) = setup();
        let (a, b) = year_bounds(&d, NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        let l = available_lessons(&d, &c, Some("mathematiques"), a, b);
        assert!(!l.is_empty());
        assert!(l.windows(2).all(|w| w[0].0 <= w[1].0));
        let xmas = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        assert!(l.iter().all(|(dt, _)| *dt != xmas));
    }

    #[test]
    fn plan_overflow_and_order() {
        let (mut d, c) = setup();
        let start = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        add(&mut d, Sequence::new(&c, Some("mathematiques"), "A", 3));
        add(&mut d, Sequence::new(&c, Some("mathematiques"), "B", 2));
        let p = plan(&d, &c, Some("mathematiques"), start);
        assert_eq!(p.overflow, 0);
        assert_eq!(p.items[0].lessons.len(), 3);
        assert!(p.items[1].start >= p.items[0].end);
        add(
            &mut d,
            Sequence::new(&c, Some("mathematiques"), "Z", 10_000),
        );
        let p = plan(&d, &c, Some("mathematiques"), start);
        assert!(p.overflow > 0);
        assert_eq!(p.spare, 0);
    }

    #[test]
    fn not_before_is_honoured() {
        let (mut d, c) = setup();
        let start = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let mut s = Sequence::new(&c, Some("mathematiques"), "A", 2);
        s.not_before = NaiveDate::from_ymd_opt(2027, 2, 1);
        add(&mut d, s);
        let p = plan(&d, &c, Some("mathematiques"), start);
        assert!(p.items[0].start.unwrap() >= NaiveDate::from_ymd_opt(2027, 2, 1).unwrap());
        assert!(p.spare > 0);
    }

    #[test]
    fn reorder_import_duplicate() {
        let (mut d, c) = setup();
        let n = import_text(
            &mut d,
            &c,
            Some("mathematiques"),
            "Fractions ; 6\n- Solides (4)\n\nGéométrie",
        );
        assert_eq!(n, 3);
        let v = sequences_for(&d, &c, Some("mathematiques"));
        assert_eq!(
            v.iter()
                .map(|s| (s.title.as_str(), s.lessons))
                .collect::<Vec<_>>(),
            vec![("Fractions", 6), ("Solides", 4), ("Géométrie", 1)]
        );
        let id = v[2].id.clone();
        assert!(move_sequence(&mut d, &id, true));
        let v = sequences_for(&d, &c, Some("mathematiques"));
        assert_eq!(v[1].title, "Géométrie");
        let other = d.classes[1].id.clone();
        assert_eq!(
            duplicate_to_class(&mut d, &c, Some("mathematiques"), &other),
            3
        );
        assert_eq!(sequences_for(&d, &other, Some("mathematiques")).len(), 3);
    }

    #[test]
    fn status_behind_and_html_escaped() {
        let (mut d, c) = setup();
        let start = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap();
        add(
            &mut d,
            Sequence::new(&c, Some("mathematiques"), "<b>A</b>", 5),
        );
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let s = status(&d, &c, Some("mathematiques"), start, today);
        assert!(s.expected.is_some() && s.current.is_some());
        assert!(s.delta <= 0);
        let h = render_html(&d, &c, Some("mathematiques"), start, Lang::Fr);
        assert!(h.contains("&lt;b&gt;A") && !h.contains("<b>A"));
    }
}
