//! Journal de classe / cahier de matières : ce qui a été vu à chaque
//! cours, devoirs donnés avec leur échéance, documents utilisés. Exportable
//! pour l'inspection ou un remplaçant.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::holidays;
use crate::i18n::{tr, tr_args, weekday_name, Lang};
use crate::model::{new_id, Data, Id, ScheduleSlot};

/// Une entrée du journal (un cours donné).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Id,
    pub class_id: Id,
    #[serde(default)]
    pub subject: Option<String>,
    pub date: NaiveDate,
    /// Créneau de l'horaire correspondant, s'il existe.
    #[serde(default)]
    pub slot_id: Option<Id>,
    /// Matière vue (texte libre, une ligne par point).
    #[serde(default)]
    pub content: String,
    /// Devoir ou leçon à préparer.
    #[serde(default)]
    pub homework: String,
    /// Échéance du devoir.
    #[serde(default)]
    pub due: Option<NaiveDate>,
    /// Documents utilisés pendant le cours.
    #[serde(default)]
    pub document_ids: Vec<Id>,
    /// Ce qui reste à voir au prochain cours (continuité).
    #[serde(default)]
    pub next_steps: String,
}

impl Entry {
    /// Entrée vide pour un cours donné à `date`, préremplie depuis le créneau.
    pub fn from_slot(slot: &ScheduleSlot, date: NaiveDate) -> Option<Entry> {
        Some(Entry {
            id: new_id(),
            class_id: slot.class_id.clone()?,
            subject: slot.subject.clone(),
            date,
            slot_id: Some(slot.id.clone()),
            content: String::new(),
            homework: String::new(),
            due: None,
            document_ids: vec![],
            next_steps: String::new(),
        })
    }

    pub fn is_blank(&self) -> bool {
        self.content.trim().is_empty()
            && self.homework.trim().is_empty()
            && self.next_steps.trim().is_empty()
            && self.document_ids.is_empty()
    }

    pub fn has_homework(&self) -> bool {
        !self.homework.trim().is_empty()
    }
}

/// Seuil de surcharge : devoirs + évaluations le même jour pour une classe.
pub const OVERLOAD: usize = 3;

/// Un créneau de la journée avec son entrée de journal éventuelle.
#[derive(Clone, Debug)]
pub struct Lesson<'a> {
    pub slot: &'a ScheduleSlot,
    pub entry: Option<&'a Entry>,
}

fn entry_matches(e: &Entry, slot: &ScheduleSlot, date: NaiveDate) -> bool {
    e.date == date
        && match &e.slot_id {
            Some(id) => *id == slot.id,
            None => Some(&e.class_id) == slot.class_id.as_ref() && e.subject == slot.subject,
        }
}

/// Cours du jour (créneaux avec classe), triés par heure ; vide un jour de congé.
pub fn lessons_for_day(data: &Data, date: NaiveDate) -> Vec<Lesson<'_>> {
    let wd = date.weekday().number_from_monday() as u8;
    let mut out: Vec<Lesson> = data
        .slots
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
        .map(|slot| Lesson {
            slot,
            entry: data.journal.iter().find(|e| entry_matches(e, slot, date)),
        })
        .collect();
    out.sort_by_key(|l| l.slot.start);
    out
}

/// Remplace l'entrée de même id, ou l'ajoute.
pub fn upsert(data: &mut Data, entry: Entry) {
    match data.journal.iter_mut().find(|e| e.id == entry.id) {
        Some(e) => *e = entry,
        None => data.journal.push(entry),
    }
}

/// Dernière entrée de la classe/matière strictement avant `before`.
pub fn last_entry<'a>(
    data: &'a Data,
    class_id: &str,
    subject: Option<&str>,
    before: NaiveDate,
) -> Option<&'a Entry> {
    data.journal
        .iter()
        .filter(|e| e.class_id == class_id && e.subject.as_deref() == subject && e.date < before)
        .max_by_key(|e| e.date)
}

/// « Où en étions-nous ? » : les points à voir notés au dernier cours.
pub fn next_steps<'a>(
    data: &'a Data,
    class_id: &str,
    subject: Option<&str>,
    before: NaiveDate,
) -> Option<&'a str> {
    last_entry(data, class_id, subject, before)
        .map(|e| e.next_steps.trim())
        .filter(|s| !s.is_empty())
}

/// Date du prochain cours de la classe (de la matière si elle a des créneaux),
/// strictement après `after`, dans les 60 jours.
pub fn next_lesson_date(
    data: &Data,
    class_id: &str,
    subject: Option<&str>,
    after: NaiveDate,
) -> Option<NaiveDate> {
    let of_class = |s: &&ScheduleSlot| s.class_id.as_deref() == Some(class_id);
    let by_subject = subject.is_some_and(|sub| {
        data.slots
            .iter()
            .filter(of_class)
            .any(|s| s.subject.as_deref() == Some(sub))
    });
    let slots: Vec<&ScheduleSlot> = data
        .slots
        .iter()
        .filter(of_class)
        .filter(|s| !by_subject || s.subject.as_deref() == subject)
        .collect();
    (1..=60)
        .filter_map(|n| after.checked_add_days(Days::new(n)))
        .find(|d| {
            let wd = d.weekday().number_from_monday() as u8;
            slots.iter().any(|s| {
                s.weekday == wd && holidays::is_school_day_for(data, *d, s.school_id.as_deref())
            })
        })
}

/// Charge d'un jour pour une classe.
#[derive(Clone, Debug, PartialEq)]
pub struct DayLoad {
    pub date: NaiveDate,
    pub homework: usize,
    pub evaluations: usize,
}

impl DayLoad {
    pub fn total(&self) -> usize {
        self.homework + self.evaluations
    }
    pub fn overloaded(&self) -> bool {
        self.total() >= OVERLOAD
    }
}

/// Devoirs d'une classe, triés par échéance.
#[derive(Clone, Debug)]
pub struct ClassHomework<'a> {
    pub class_id: Id,
    pub items: Vec<&'a Entry>,
    pub loads: Vec<DayLoad>,
}

impl ClassHomework<'_> {
    pub fn overloaded_days(&self) -> Vec<&DayLoad> {
        self.loads.iter().filter(|l| l.overloaded()).collect()
    }
}

/// Devoirs à rendre entre `from` et `from + days` (inclus), par classe.
pub fn homework_due(data: &Data, from: NaiveDate, days: u64) -> Vec<ClassHomework<'_>> {
    let to = from + Days::new(days);
    let mut by_class: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for e in &data.journal {
        if let Some(due) = e.due {
            if e.has_homework() && due >= from && due <= to {
                by_class.entry(&e.class_id).or_default().push(e);
            }
        }
    }
    let mut out: Vec<ClassHomework> = by_class
        .into_iter()
        .map(|(class_id, mut items)| {
            items.sort_by_key(|e| (e.due, e.date));
            let mut dates: Vec<NaiveDate> = items.iter().filter_map(|e| e.due).collect();
            dates.dedup();
            let loads = dates
                .into_iter()
                .map(|date| DayLoad {
                    date,
                    homework: items.iter().filter(|e| e.due == Some(date)).count(),
                    evaluations: data
                        .evaluations
                        .iter()
                        .filter(|v| v.class_id == class_id && v.date == date)
                        .count(),
                })
                .collect();
            ClassHomework {
                class_id: class_id.to_string(),
                items,
                loads,
            }
        })
        .collect();
    out.sort_by_key(|c| {
        c.items
            .first()
            .map(|e| (e.due, e.date))
            .unwrap_or((None, NaiveDate::MIN))
    });
    out
}

/// Cours passés (de `from` à `to` inclus) sans entrée de journal.
pub fn missing_entries(
    data: &Data,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<(NaiveDate, &ScheduleSlot)> {
    from.iter_days()
        .take_while(|d| *d <= to)
        .flat_map(|d| {
            lessons_for_day(data, d)
                .into_iter()
                .filter(|l| l.entry.is_none_or(Entry::is_blank))
                .map(move |l| (d, l.slot))
        })
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn esc_multiline(s: &str) -> String {
    esc(s.trim()).replace("\r\n", "\n").replace('\n', "<br>")
}

fn fmt_date(lang: Lang, d: NaiveDate) -> String {
    format!(
        "{} {}",
        weekday_name(lang, d.weekday().number_from_monday() as u8),
        d.format("%d/%m/%Y")
    )
}

fn period_entries<'a>(
    data: &'a Data,
    class_id: &str,
    subject: Option<&str>,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<&'a Entry> {
    let mut v: Vec<&Entry> = data
        .journal
        .iter()
        .filter(|e| e.class_id == class_id && e.date >= from && e.date <= to)
        .filter(|e| subject.is_none() || e.subject.as_deref() == subject)
        .collect();
    v.sort_by_key(|e| e.date);
    v
}

/// Cahier de matières imprimable (HTML autonome) : classe, matière facultative,
/// période, ordre chronologique, devoirs et titres des documents.
pub fn render_html(
    data: &Data,
    class_id: &str,
    subject: Option<&str>,
    from: NaiveDate,
    to: NaiveDate,
    lang: Lang,
) -> String {
    let class_name = data.class(class_id).map(|c| c.name.as_str()).unwrap_or("");
    let subject_name = subject.map(|s| data.subject_name(s, lang));
    let mut title = format!("{} — {}", tr(lang, "journal.export_title"), class_name);
    if let Some(s) = &subject_name {
        title.push_str(&format!(" — {s}"));
    }
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{CSS}</style></head><body><h1>{t}</h1><p class=\"period\">{} → {}</p>",
        lang.code(),
        from.format("%d/%m/%Y"),
        to.format("%d/%m/%Y"),
        t = esc(&title)
    );
    let entries = period_entries(data, class_id, subject, from, to);
    if entries.is_empty() {
        h.push_str(&format!(
            "<p>{}</p>",
            esc(&tr(lang, "journal.export_empty"))
        ));
    }
    for e in entries {
        h.push_str(&format!("<section><h2>{}", esc(&fmt_date(lang, e.date))));
        if subject.is_none() {
            if let Some(s) = &e.subject {
                h.push_str(&format!(" · {}", esc(&data.subject_name(s, lang))));
            }
        }
        h.push_str("</h2>");
        if !e.content.trim().is_empty() {
            h.push_str(&format!(
                "<h3>{}</h3><p>{}</p>",
                esc(&tr(lang, "journal.content")),
                esc_multiline(&e.content)
            ));
        }
        if e.has_homework() {
            let due = e
                .due
                .map(|d| {
                    format!(
                        " <em>({})</em>",
                        esc(&tr_args(
                            lang,
                            "journal.due_for",
                            &[("date", d.format("%d/%m/%Y").to_string())]
                        ))
                    )
                })
                .unwrap_or_default();
            h.push_str(&format!(
                "<h3>{}{due}</h3><p>{}</p>",
                esc(&tr(lang, "journal.homework")),
                esc_multiline(&e.homework)
            ));
        }
        let docs: Vec<&str> = e
            .document_ids
            .iter()
            .filter_map(|id| data.documents.iter().find(|d| d.id == *id))
            .map(|d| d.title.as_str())
            .collect();
        if !docs.is_empty() {
            h.push_str(&format!(
                "<h3>{}</h3><ul>{}</ul>",
                esc(&tr(lang, "journal.documents")),
                docs.iter()
                    .map(|t| format!("<li>{}</li>", esc(t)))
                    .collect::<String>()
            ));
        }
        h.push_str("</section>");
    }
    h.push_str("</body></html>");
    h
}

const CSS: &str = r#"
@page { size: A4; margin: 15mm; }
body { font-family: system-ui, "Segoe UI", Arial, sans-serif; color: #111; line-height: 1.4; }
h1 { font-size: 18pt; margin: 0 0 2mm; }
.period { color: #555; margin: 0 0 6mm; }
section { border-top: 1px solid #bbb; padding: 3mm 0; break-inside: avoid; }
h2 { font-size: 12pt; margin: 0 0 2mm; }
h3 { font-size: 10pt; margin: 2mm 0 1mm; color: #333; }
p, ul { margin: 0; font-size: 10.5pt; }
"#;

/// Devoirs de la période en texte brut (plateforme scolaire, message aux
/// parents). Aucune donnée d'élève.
pub fn homework_text(
    data: &Data,
    class_id: &str,
    from: NaiveDate,
    to: NaiveDate,
    lang: Lang,
) -> String {
    let class_name = data.class(class_id).map(|c| c.name.as_str()).unwrap_or("");
    let mut out = format!("{} — {class_name}\n", tr(lang, "journal.homework_title"));
    for e in period_entries(data, class_id, None, from, to)
        .into_iter()
        .filter(|e| e.has_homework())
    {
        let subject = e
            .subject
            .as_deref()
            .map(|s| data.subject_name(s, lang))
            .unwrap_or_default();
        let due = e
            .due
            .map(|d| {
                format!(
                    " ({})",
                    tr_args(
                        lang,
                        "journal.due_for",
                        &[("date", d.format("%d/%m/%Y").to_string())]
                    )
                )
            })
            .unwrap_or_default();
        out.push_str(&format!("\n{subject}{due}\n{}\n", e.homework.trim()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EvalKind, Evaluation};
    use chrono::NaiveTime;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn slot(wd: u8, h: u32, class: &str, subject: &str) -> ScheduleSlot {
        ScheduleSlot {
            id: new_id(),
            weekday: wd,
            start: NaiveTime::from_hms_opt(h, 0, 0).unwrap(),
            end: NaiveTime::from_hms_opt(h + 1, 0, 0).unwrap(),
            class_id: Some(class.into()),
            school_id: None,
            subject: Some(subject.into()),
            room: String::new(),
            label: String::new(),
            source: None,
        }
    }

    fn entry(
        class: &str,
        subject: &str,
        date: NaiveDate,
        hw: &str,
        due: Option<NaiveDate>,
    ) -> Entry {
        Entry {
            id: new_id(),
            class_id: class.into(),
            subject: Some(subject.into()),
            date,
            slot_id: None,
            content: "Fractions <b>".into(),
            homework: hw.into(),
            due,
            document_ids: vec![],
            next_steps: "Exercices p. 12".into(),
        }
    }

    fn data() -> Data {
        let mut data = Data::default();
        // 2026-03-09 est un lundi.
        data.slots.push(slot(1, 9, "c1", "maths"));
        data.slots.push(slot(1, 8, "c1", "fr"));
        data.slots.push(slot(3, 9, "c1", "maths"));
        data
    }

    #[test]
    fn lessons_sorted_and_paired() {
        let mut data = data();
        let monday = d(2026, 3, 9);
        let l = lessons_for_day(&data, monday);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].slot.subject.as_deref(), Some("fr"));
        assert!(l.iter().all(|x| x.entry.is_none()));
        let mut e = Entry::from_slot(l[1].slot, monday).unwrap();
        e.content = "x".into();
        upsert(&mut data, e.clone());
        upsert(&mut data, e);
        assert_eq!(data.journal.len(), 1);
        let l = lessons_for_day(&data, monday);
        assert!(l[0].entry.is_none() && l[1].entry.is_some());
        assert!(lessons_for_day(&data, d(2026, 3, 10)).is_empty());
    }

    #[test]
    fn no_lessons_on_holiday() {
        let data = data();
        // Lundi 2026-12-28 : vacances d'hiver.
        assert!(lessons_for_day(&data, d(2026, 12, 28)).is_empty());
    }

    #[test]
    fn continuity() {
        let mut data = data();
        data.journal
            .push(entry("c1", "maths", d(2026, 3, 2), "", None));
        data.journal
            .push(entry("c1", "maths", d(2026, 3, 4), "", None));
        let last = last_entry(&data, "c1", Some("maths"), d(2026, 3, 9)).unwrap();
        assert_eq!(last.date, d(2026, 3, 4));
        assert_eq!(
            next_steps(&data, "c1", Some("maths"), d(2026, 3, 9)),
            Some("Exercices p. 12")
        );
        assert!(last_entry(&data, "c1", Some("fr"), d(2026, 3, 9)).is_none());
    }

    #[test]
    fn next_lesson() {
        let data = data();
        assert_eq!(
            next_lesson_date(&data, "c1", Some("maths"), d(2026, 3, 9)),
            Some(d(2026, 3, 11))
        );
        assert_eq!(
            next_lesson_date(&data, "c1", Some("fr"), d(2026, 3, 9)),
            Some(d(2026, 3, 16))
        );
        assert_eq!(next_lesson_date(&data, "zz", None, d(2026, 3, 9)), None);
    }

    #[test]
    fn homework_and_overload() {
        let mut data = data();
        let due = d(2026, 3, 12);
        data.journal
            .push(entry("c1", "maths", d(2026, 3, 9), "Ex 1", Some(due)));
        data.journal
            .push(entry("c1", "fr", d(2026, 3, 9), "Lire", Some(due)));
        data.journal
            .push(entry("c1", "fr", d(2026, 3, 9), "", Some(due)));
        data.journal.push(entry(
            "c1",
            "fr",
            d(2026, 3, 9),
            "Hors fenêtre",
            Some(d(2026, 4, 30)),
        ));
        data.evaluations.push(Evaluation {
            id: new_id(),
            class_id: "c1".into(),
            subject: "maths".into(),
            title: "Test".into(),
            date: due,
            kind: EvalKind::default(),
            max: 20.0,
            weight: 1.0,
            period: String::new(),
        });
        let h = homework_due(&data, d(2026, 3, 9), 7);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].items.len(), 2);
        assert_eq!(h[0].loads[0].total(), 3);
        assert_eq!(h[0].overloaded_days().len(), 1);
    }

    #[test]
    fn missing() {
        let mut data = data();
        let m = missing_entries(&data, d(2026, 3, 9), d(2026, 3, 11));
        assert_eq!(m.len(), 3);
        let mut e = Entry::from_slot(&data.slots[0].clone(), d(2026, 3, 9)).unwrap();
        e.content = "vu".into();
        data.journal.push(e);
        assert_eq!(
            missing_entries(&data, d(2026, 3, 9), d(2026, 3, 11)).len(),
            2
        );
    }

    #[test]
    fn exports_escape_and_are_chronological() {
        let mut data = data();
        data.journal.push(entry(
            "c1",
            "maths",
            d(2026, 3, 11),
            "B",
            Some(d(2026, 3, 16)),
        ));
        data.journal
            .push(entry("c1", "maths", d(2026, 3, 9), "A <i>", None));
        for lang in crate::i18n::Lang::ALL {
            let html = render_html(
                &data,
                "c1",
                Some("maths"),
                d(2026, 3, 1),
                d(2026, 3, 31),
                lang,
            );
            assert!(html.contains("Fractions &lt;b&gt;"));
            assert!(html.contains("A &lt;i&gt;"));
            assert!(!html.contains("<b>"));
            let text = homework_text(&data, "c1", d(2026, 3, 1), d(2026, 3, 31), lang);
            assert!(text.contains("A <i>") && text.contains("16/03/2026"));
        }
        let html = render_html(
            &data,
            "c1",
            None,
            d(2026, 3, 1),
            d(2026, 3, 31),
            crate::i18n::Lang::Fr,
        );
        assert!(html.find("09/03/2026").unwrap() < html.find("11/03/2026").unwrap());
    }
}
