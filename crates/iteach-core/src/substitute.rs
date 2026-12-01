//! Dossier pour le remplaçant : un clic produit un document A4 imprimable
//! (horaire jour par jour, où en est chaque classe, routines, activités de
//! secours, liste d'élèves, plan de classe et aménagements pratiques).
//! Fonctions pures : tout le texte passe par `tr`/`tr_args`.
//!
//! Confidentialité : le dossier ne reprend que le prénom et le nom des élèves
//! et, sur option, les **aménagements pratiques** du PIA. Jamais de diagnostic,
//! de besoins déclarés, de difficultés, de partenaires, de notes ni de données
//! familiales.

use std::collections::HashMap;

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::holidays;
use crate::i18n::{tr, tr_args, weekday_name, Lang};
use crate::journal;
use crate::model::{Class, Data, Id, ScheduleSlot};
use crate::pia;
use crate::progression;

/// Notes propres à une classe, saisies par l'enseignant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClassNotes {
    /// Routines de la classe (entrée en classe, rangs, signaux, règles…).
    #[serde(default)]
    pub routines: String,
    /// Activités de secours si rien n'est prêt (lecture, jeux, fiches…).
    #[serde(default)]
    pub emergency_activities: String,
}

impl ClassNotes {
    pub fn is_empty(&self) -> bool {
        self.routines.trim().is_empty() && self.emergency_activities.trim().is_empty()
    }
}

/// Notes persistantes du dossier de remplacement (enregistrées dans `Data`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SubstituteInfo {
    /// Notes générales : routines, règles, emplacement du matériel,
    /// collègues et contacts utiles.
    #[serde(default)]
    pub general: String,
    /// Notes par classe (clé : identifiant de classe).
    #[serde(default)]
    pub classes: HashMap<Id, ClassNotes>,
}

impl SubstituteInfo {
    pub fn class_notes(&self, class_id: &str) -> Option<&ClassNotes> {
        self.classes.get(class_id)
    }

    /// Modifie (en la créant au besoin) la fiche d'une classe ; une fiche
    /// redevenue vide est supprimée.
    pub fn edit_class(&mut self, class_id: &str, f: impl FnOnce(&mut ClassNotes)) {
        let notes = self.classes.entry(class_id.to_string()).or_default();
        f(notes);
        if notes.is_empty() {
            self.classes.remove(class_id);
        }
    }
}

/// Options du dossier généré.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub class_ids: Vec<Id>,
    pub include_student_list: bool,
    /// Aménagements pratiques des PIA (jamais de diagnostic) : désactivé par défaut.
    pub include_adaptations: bool,
    pub include_seating: bool,
    /// « Où en est-on » : séquence en cours, derniers cours, devoirs.
    pub include_progress: bool,
}

impl Options {
    pub fn new(from: NaiveDate, to: NaiveDate, class_ids: Vec<Id>) -> Options {
        Options {
            from,
            to,
            class_ids,
            include_student_list: true,
            include_adaptations: false,
            include_seating: true,
            include_progress: true,
        }
    }
}

/// Période par défaut : du prochain jour de cours (strictement après
/// `today`) jusqu'à 4 jours de cours plus tard (une semaine de cours).
pub fn default_period(data: &Data, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let is_day = |d: &NaiveDate| holidays::is_school_day_for(data, *d, None);
    let next = |after: NaiveDate| {
        (1..=120)
            .filter_map(|n| after.checked_add_days(Days::new(n)))
            .find(is_day)
    };
    let from = next(today).unwrap_or(today);
    let mut to = from;
    for _ in 0..4 {
        match next(to) {
            Some(d) => to = d,
            None => break,
        }
    }
    (from, to)
}

/// Jours de cours de la période (week-ends, congés officiels et jours
/// sans cours de l'établissement exclus).
pub fn school_days(data: &Data, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
    from.iter_days()
        .take_while(|d| *d <= to)
        .filter(|d| holidays::is_school_day_for(data, *d, None))
        .collect()
}

// ---------------------------------------------------------------- HTML

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn esc_multiline(s: &str) -> String {
    esc(s.trim()).replace("\r\n", "\n").replace('\n', "<br>")
}

fn fmt_date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

fn fmt_day(lang: Lang, d: NaiveDate) -> String {
    format!(
        "{} {}",
        weekday_name(lang, d.weekday().number_from_monday() as u8),
        fmt_date(d)
    )
}

fn subject_label(data: &Data, subject: &Option<String>, lang: Lang) -> String {
    subject
        .as_deref()
        .map(|s| data.subject_name(s, lang))
        .unwrap_or_default()
}

/// Lieu d'un créneau : local, puis implantation (nom et adresse) si plusieurs.
fn place_label(data: &Data, slot: &ScheduleSlot) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !slot.room.trim().is_empty() {
        parts.push(slot.room.trim().to_string());
    }
    if data.schools.len() > 1 {
        if let Some((school, place)) = data.slot_place(slot) {
            let mut s = school.name.clone();
            if !place.address.trim().is_empty() {
                s.push_str(&format!(" ({})", place.address.trim()));
            }
            parts.push(s);
        }
    }
    parts.join(" · ")
}

fn section_note(h: &mut String, title: &str, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    h.push_str(&format!(
        "<h3>{}</h3><p class=\"note\">{}</p>",
        esc(title),
        esc_multiline(text)
    ));
}

fn render_cover(h: &mut String, data: &Data, classes: &[&Class], opts: &Options, lang: Lang) {
    let mut schools: Vec<String> = Vec::new();
    for c in classes {
        if let Some(s) = c.school_id.as_deref().and_then(|id| data.school(id)) {
            if !schools.contains(&s.name) {
                schools.push(s.name.clone());
            }
        }
    }
    h.push_str("<div class=\"cover\"><dl>");
    let mut row = |k: &str, v: &str| {
        if !v.trim().is_empty() {
            h.push_str(&format!("<dt>{}</dt><dd>{}</dd>", esc(k), esc(v)));
        }
    };
    row(&tr(lang, "substitute.teacher"), &data.profile.display_name);
    row(&tr(lang, "substitute.schools"), &schools.join(", "));
    row(
        &tr(lang, "substitute.period"),
        &tr_args(
            lang,
            "substitute.period_range",
            &[("from", fmt_date(opts.from)), ("to", fmt_date(opts.to))],
        ),
    );
    row(
        &tr(lang, "substitute.classes"),
        &classes
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    );
    h.push_str("</dl></div>");
    section_note(
        h,
        &tr(lang, "substitute.general_notes"),
        &data.substitute.general,
    );
}

fn render_timetable(h: &mut String, data: &Data, opts: &Options, lang: Lang) {
    h.push_str(&format!(
        "<h2>{}</h2>",
        esc(&tr(lang, "substitute.timetable"))
    ));
    let days = school_days(data, opts.from, opts.to);
    if days.is_empty() {
        h.push_str(&format!(
            "<p class=\"muted\">{}</p>",
            esc(&tr(lang, "substitute.no_school_days"))
        ));
        return;
    }
    for day in days {
        let lessons: Vec<journal::Lesson> = journal::lessons_for_day(data, day)
            .into_iter()
            .filter(|l| {
                l.slot
                    .class_id
                    .as_ref()
                    .is_some_and(|c| opts.class_ids.contains(c))
            })
            .collect();
        h.push_str(&format!(
            "<h3 class=\"day\">{}</h3>",
            esc(&fmt_day(lang, day))
        ));
        if lessons.is_empty() {
            h.push_str(&format!(
                "<p class=\"muted\">{}</p>",
                esc(&tr(lang, "substitute.no_lessons"))
            ));
            continue;
        }
        h.push_str("<table class=\"tt\"><tbody>");
        for l in lessons {
            let class = l
                .slot
                .class_id
                .as_deref()
                .and_then(|c| data.class(c))
                .map(|c| c.name.as_str())
                .unwrap_or("");
            h.push_str(&format!(
                "<tr><td class=\"hour\">{} – {}</td><td><strong>{}</strong></td><td>{}</td><td>{}</td></tr>",
                l.slot.start.format("%H:%M"),
                l.slot.end.format("%H:%M"),
                esc(class),
                esc(&subject_label(data, &l.slot.subject, lang)),
                esc(&place_label(data, l.slot)),
            ));
        }
        h.push_str("</tbody></table>");
    }
}

/// « Où en est-on » : séquences en cours, derniers cours et devoirs à rendre.
fn render_progress(h: &mut String, data: &Data, class: &Class, opts: &Options, lang: Lang) {
    h.push_str(&format!(
        "<h3>{}</h3>",
        esc(&tr(lang, "substitute.where_we_are"))
    ));
    let mut any = false;

    // Matières ayant une progression, dans l'ordre de la planification.
    let mut subjects: Vec<Option<String>> = Vec::new();
    let mut seqs: Vec<&progression::Sequence> = data
        .progression
        .iter()
        .filter(|s| s.class_id == class.id)
        .collect();
    seqs.sort_by_key(|s| s.order);
    for s in seqs {
        if !subjects.contains(&s.subject) {
            subjects.push(s.subject.clone());
        }
    }
    for subject in subjects {
        let list = progression::sequences_for(data, &class.id, subject.as_deref());
        let Some(pos) = list.iter().position(|s| !s.done) else {
            continue;
        };
        any = true;
        let cur = list[pos];
        let name = subject_label(data, &subject, lang);
        h.push_str("<p class=\"seq\">");
        if !name.is_empty() {
            h.push_str(&format!("<strong>{}</strong> — ", esc(&name)));
        }
        h.push_str(&format!(
            "{} <em>{}</em>",
            esc(&tr(lang, "substitute.current_sequence")),
            esc(&cur.title)
        ));
        if !cur.objectives.trim().is_empty() {
            h.push_str(&format!(
                "<br><span class=\"muted\">{}</span>",
                esc_multiline(&cur.objectives)
            ));
        }
        if let Some(next) = list.get(pos + 1) {
            h.push_str(&format!(
                "<br><span class=\"muted\">{} {}</span>",
                esc(&tr(lang, "substitute.next_sequence")),
                esc(&next.title)
            ));
        }
        h.push_str("</p>");
    }

    // Derniers cours donnés avant la période.
    let mut last: Vec<&journal::Entry> = data
        .journal
        .iter()
        .filter(|e| e.class_id == class.id && e.date < opts.from && !e.is_blank())
        .collect();
    last.sort_by_key(|e| std::cmp::Reverse(e.date));
    last.truncate(3);
    if !last.is_empty() {
        any = true;
        h.push_str(&format!(
            "<h4>{}</h4><ul class=\"last\">",
            esc(&tr(lang, "substitute.last_lessons"))
        ));
        for e in last {
            let subj = subject_label(data, &e.subject, lang);
            h.push_str(&format!(
                "<li><strong>{}</strong>{}",
                esc(&fmt_day(lang, e.date)),
                if subj.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", esc(&subj))
                }
            ));
            if !e.content.trim().is_empty() {
                h.push_str(&format!("<br>{}", esc_multiline(&e.content)));
            }
            if !e.next_steps.trim().is_empty() {
                h.push_str(&format!(
                    "<br><em>{}</em> {}",
                    esc(&tr(lang, "substitute.next_steps")),
                    esc_multiline(&e.next_steps)
                ));
            }
            h.push_str("</li>");
        }
        h.push_str("</ul>");
    }

    // Devoirs à rendre pendant la période.
    let mut due: Vec<&journal::Entry> = data
        .journal
        .iter()
        .filter(|e| {
            e.class_id == class.id
                && e.has_homework()
                && e.due.is_some_and(|d| d >= opts.from && d <= opts.to)
        })
        .collect();
    due.sort_by_key(|e| e.due);
    if !due.is_empty() {
        any = true;
        h.push_str(&format!(
            "<h4>{}</h4><ul class=\"last\">",
            esc(&tr(lang, "substitute.homework_due"))
        ));
        for e in due {
            let subj = subject_label(data, &e.subject, lang);
            h.push_str(&format!(
                "<li><strong>{}</strong>{} — {}</li>",
                esc(&e.due.map(|d| fmt_day(lang, d)).unwrap_or_default()),
                if subj.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", esc(&subj))
                },
                esc_multiline(&e.homework)
            ));
        }
        h.push_str("</ul>");
    }
    if !any {
        h.push_str(&format!(
            "<p class=\"muted\">{}</p>",
            esc(&tr(lang, "substitute.no_progress"))
        ));
    }
}

fn render_seating(h: &mut String, data: &Data, class: &Class, lang: Lang) {
    let Some(plan) = data.seating.get(&class.id) else {
        return;
    };
    if plan.seats.iter().all(Option::is_none) {
        return;
    }
    let name_of = |id: &str| {
        data.student(id)
            .map(|s| format!("{} {}", s.first_name, s.last_name))
            .unwrap_or_default()
    };
    h.push_str(&format!(
        "<h3>{}</h3>",
        esc(&tr(lang, "substitute.seating"))
    ));
    let board = format!(
        "<div class=\"board\">{}</div>",
        esc(&tr(lang, "substitute.board"))
    );
    let mut grid = format!(
        "<div class=\"seats\" style=\"grid-template-columns: repeat({}, 1fr)\">",
        plan.cols
    );
    for r in plan.display_rows() {
        for c in 0..plan.cols as usize {
            let i = plan.idx(r, c);
            if plan.disabled.get(i).copied().unwrap_or(false) {
                grid.push_str("<div class=\"desk none\"></div>");
            } else {
                match plan.seats.get(i).cloned().flatten() {
                    Some(id) => {
                        grid.push_str(&format!("<div class=\"desk\">{}</div>", esc(&name_of(&id))))
                    }
                    None => grid.push_str("<div class=\"desk empty\"></div>"),
                }
            }
        }
    }
    grid.push_str("</div>");
    h.push_str("<div class=\"plan\">");
    if plan.teacher_front {
        h.push_str(&format!("{board}{grid}"));
    } else {
        h.push_str(&format!("{grid}{board}"));
    }
    h.push_str("</div>");
}

fn render_adaptations(h: &mut String, data: &Data, class: &Class, lang: Lang) {
    // Uniquement les aménagements pratiques retenus dans le PIA.
    let rows: Vec<(String, &Vec<String>)> = data
        .students_of(&class.id)
        .into_iter()
        .filter_map(|s| {
            let p = pia::pia_of(data, &s.id)?;
            (p.accommodations.iter().any(|a| !a.trim().is_empty())).then(|| {
                (
                    format!("{} {}", s.first_name, s.last_name),
                    &p.accommodations,
                )
            })
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    h.push_str(&format!(
        "<h3>{}</h3><p class=\"muted\">{}</p><ul class=\"adapt\">",
        esc(&tr(lang, "substitute.adaptations")),
        esc(&tr(lang, "substitute.adaptations_note"))
    ));
    for (name, list) in rows {
        let items: Vec<String> = list
            .iter()
            .filter(|a| !a.trim().is_empty() && !names_condition(a))
            .map(|a| esc(a.trim()))
            .collect();
        if items.is_empty() {
            continue;
        }
        h.push_str(&format!(
            "<li><strong>{}</strong> : {}</li>",
            esc(&name),
            items.join(" ; ")
        ));
    }
    h.push_str("</ul>");
}

/// Radicaux (4 langues) qui trahissent un diagnostic ou un état de santé : une
/// ligne d'aménagement saisie librement qui en contient un n'est jamais imprimée
/// (ex. « Dyslexie : police agrandie »). Le remplaçant n'a besoin que de la mesure.
const CONDITION_STEMS: &[&str] = &[
    "dyslex",
    "dyscalc",
    "dyskalk",
    "dyspra",
    "dysgra",
    "legasthen",
    "dysorth",
    "dysphas",
    "dalton",
    "kleurenblind",
    "farbenblind",
    "colour blind",
    "color blind",
    "colour-blind",
    "color-blind",
    "malvoy",
    "slechtzien",
    "sehbehind",
    "visual impair",
    "tdah",
    "tda/h",
    "adhd",
    "adhs",
    "hyperactiv",
    "autis",
    "asperger",
    "auditi",
    "malentend",
    "hörbehind",
    "hearing",
    "doof",
    "sourd",
    "allophone",
    "okan",
    "haut potentiel",
    "hoogbegaafd",
    "hochbegab",
    "gifted",
    "high ability",
    "hpi",
    "diagnos",
    "trouble",
    "stoornis",
    "störung",
    "disorder",
    "handicap",
    "epilep",
    "diabet",
    "asthm",
    "allerg",
    "médic",
    "medic",
    "traitement",
    "behandel",
    "therap",
    "thérap",
    "psych",
    "logop",
    "kiné",
];

pub(crate) fn names_condition(text: &str) -> bool {
    let t = text.to_lowercase();
    CONDITION_STEMS.iter().any(|s| t.contains(s))
}

fn render_class(h: &mut String, data: &Data, class: &Class, opts: &Options, lang: Lang) {
    let students = data.students_of(&class.id);
    h.push_str(&format!(
        "<section class=\"class\"><h2>{}</h2>",
        esc(&tr_args(
            lang,
            "substitute.class_title",
            &[("class", data.class_label(&class.id))]
        ))
    ));
    if opts.include_progress {
        render_progress(h, data, class, opts, lang);
    }
    if let Some(n) = data.substitute.class_notes(&class.id) {
        section_note(h, &tr(lang, "substitute.routines"), &n.routines);
        section_note(
            h,
            &tr(lang, "substitute.emergency"),
            &n.emergency_activities,
        );
    }
    if opts.include_student_list && !students.is_empty() {
        h.push_str(&format!(
            "<h3>{} ({})</h3><ul class=\"pupils\">",
            esc(&tr(lang, "substitute.students")),
            students.len()
        ));
        for s in &students {
            h.push_str(&format!(
                "<li>{} {}</li>",
                esc(&s.first_name),
                esc(&s.last_name)
            ));
        }
        h.push_str("</ul>");
    }
    if opts.include_seating {
        render_seating(h, data, class, lang);
    }
    if opts.include_adaptations {
        render_adaptations(h, data, class, lang);
    }
    h.push_str("</section>");
}

/// Dossier complet (HTML A4 autonome, entièrement échappé).
pub fn render_html(data: &Data, opts: &Options, lang: Lang) -> String {
    let classes: Vec<&Class> = data
        .classes
        .iter()
        .filter(|c| opts.class_ids.contains(&c.id))
        .collect();
    let title = tr(lang, "substitute.doc_title");
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{t}</title><style>{CSS}</style></head><body>",
        lang.code(),
        t = esc(&title)
    );
    h.push_str(&format!(
        "<div class=\"conf\">{}</div><h1>{}</h1>",
        esc(&tr(lang, "substitute.confidential")),
        esc(&title)
    ));
    render_cover(&mut h, data, &classes, opts, lang);
    render_timetable(&mut h, data, opts, lang);
    for c in &classes {
        render_class(&mut h, data, c, opts, lang);
    }
    h.push_str("</body></html>");
    h
}

const CSS: &str = r#"
@page { size: A4; margin: 15mm 15mm 20mm; }
* { box-sizing: border-box; }
body { font-family: system-ui, "Segoe UI", Arial, sans-serif; color: #111; line-height: 1.4; font-size: 10.5pt; margin: 0; padding-bottom: 14mm; }
h1 { font-size: 20pt; margin: 0 0 4mm; }
h2 { font-size: 14pt; margin: 7mm 0 2mm; border-bottom: 2px solid #333; padding-bottom: 1mm; }
h3 { font-size: 11.5pt; margin: 4mm 0 1mm; color: #222; }
h3.day { margin-top: 3mm; border-bottom: 1px solid #bbb; }
h4 { font-size: 10.5pt; margin: 2mm 0 1mm; color: #333; }
p { margin: 0 0 2mm; }
.muted { color: #555; }
.note { border-left: 3px solid #999; padding: 1mm 0 1mm 3mm; background: #f6f6f6; }
.cover dl { display: grid; grid-template-columns: max-content 1fr; gap: 1mm 5mm; margin: 0 0 4mm; }
.cover dt { font-weight: 700; }
.cover dd { margin: 0; }
table.tt { border-collapse: collapse; width: 100%; margin-bottom: 2mm; break-inside: avoid; }
.tt td { border: 1px solid #bbb; padding: 1.2mm 2mm; vertical-align: top; }
.tt td.hour { white-space: nowrap; width: 28mm; }
section.class { break-before: page; page-break-before: always; }
ul { margin: 0 0 2mm; padding-left: 5mm; }
ul.last li, ul.adapt li { margin-bottom: 1.5mm; break-inside: avoid; }
ul.pupils { columns: 3; column-gap: 8mm; list-style: none; padding: 0; }
ul.pupils li { padding: 0.4mm 0; break-inside: avoid; }
.plan { margin: 2mm 0; break-inside: avoid; }
.board { background: #333; color: #fff; text-align: center; padding: 1mm; border-radius: 1mm; margin: 0 auto 2mm; width: 60%; font-size: 9pt; }
.seats { display: grid; gap: 2mm; }
.desk { border: 1.2px solid #333; border-radius: 1.5mm; min-height: 11mm; display: flex; align-items: center; justify-content: center; text-align: center; padding: 1mm; font-size: 8.5pt; word-break: break-word; }
.desk.empty { border-style: dashed; border-color: #aaa; background: #f0f0f0; }
.desk.none { border: none; }
.conf { position: fixed; bottom: 0; left: 0; right: 0; text-align: center; font-size: 9pt; font-weight: 700; color: #7a1010; border-top: 1px solid #7a1010; padding-top: 1.5mm; background: #fff; }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::model::{new_id, Student};

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn demo_opts(data: &Data, from: NaiveDate, to: NaiveDate) -> Options {
        Options::new(
            from,
            to,
            data.classes.iter().map(|c| c.id.clone()).collect(),
        )
    }

    #[test]
    fn default_period_is_five_school_days() {
        let data = demo_data(Lang::Fr);
        // Jeudi 26/11/2026 : prochain jour de cours = vendredi, puis 4 jours de cours.
        let (from, to) = default_period(&data, d(2026, 11, 26));
        assert_eq!(from, d(2026, 11, 27));
        assert_eq!(to, d(2026, 12, 3));
        assert_eq!(school_days(&data, from, to).len(), 5);
    }

    #[test]
    fn holidays_and_days_off_are_skipped() {
        let mut data = demo_data(Lang::Fr);
        // Vacances d'automne 2026 (FWB) : 19 au 30 octobre.
        let days = school_days(&data, d(2026, 10, 26), d(2026, 11, 6));
        assert!(!days.is_empty() && days.len() < 10);
        assert!(days.iter().all(|x| *x >= d(2026, 11, 1)));
        let before = school_days(&data, d(2026, 11, 9), d(2026, 11, 13)).len();
        data.days_off.push(holidays::DayOff {
            id: new_id(),
            school_id: None,
            start: d(2026, 11, 10),
            end: d(2026, 11, 10),
            kind: holidays::DayOffKind::Pedagogical,
            label: String::new(),
        });
        let days = school_days(&data, d(2026, 11, 9), d(2026, 11, 13));
        assert_eq!(days.len(), before - 1);
        assert!(!days.contains(&d(2026, 11, 10)));
    }

    #[test]
    fn html_contains_sections_and_footer() {
        let mut data = demo_data(Lang::Fr);
        data.substitute.general = "Clés au secrétariat".into();
        let cid = data.classes[0].id.clone();
        data.substitute.edit_class(&cid, |n| {
            n.routines = "Rang dans la cour".into();
            n.emergency_activities = "Lecture silencieuse".into();
        });
        let opts = demo_opts(&data, d(2026, 11, 27), d(2026, 12, 3));
        let html = render_html(&data, &opts, Lang::Fr);
        assert!(html.contains("Document confidentiel — à détruire après usage"));
        assert!(html.contains("Clés au secrétariat"));
        assert!(html.contains("Rang dans la cour"));
        assert!(html.contains("Lecture silencieuse"));
        assert!(html.contains("@page"));
        assert!(html.contains(&data.students_of(&cid)[0].last_name));
        for lang in Lang::ALL {
            let h = render_html(&data, &opts, lang);
            assert!(h.contains(&tr(lang, "substitute.confidential")));
        }
    }

    #[test]
    fn html_is_escaped() {
        let mut data = demo_data(Lang::Fr);
        data.substitute.general = "<script>alert(1)</script> & \"x\"".into();
        data.profile.display_name = "<b>Prof</b>".into();
        let opts = demo_opts(&data, d(2026, 11, 27), d(2026, 12, 3));
        let html = render_html(&data, &opts, Lang::Fr);
        assert!(!html.contains("<script>alert"));
        assert!(!html.contains("<b>Prof"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn adaptations_only_when_asked_and_never_diagnosis() {
        let mut data = demo_data(Lang::Fr);
        let cid = data.classes[0].id.clone();
        let sid = data.students_of(&cid)[0].id.clone();
        data.pias.retain(|p| p.student_id != sid);
        data.pias.push(pia::Pia {
            id: new_id(),
            student_id: sid.clone(),
            created: d(2026, 9, 1),
            review: None,
            strengths: "FORCE-SECRETE".into(),
            difficulties: "DIAGNOSTIC-SECRET dyslexie sévère".into(),
            goals: vec![],
            accommodations: vec![
                "Place près du tableau".into(),
                "Temps supplémentaire".into(),
                "Dyslexie : police agrandie, temps majoré".into(),
                "TDAH — pause active".into(),
            ],
            partners: "PARTENAIRE-SECRET logopède".into(),
            notes: "NOTE-SECRETE".into(),
        });
        if let Some(s) = data.students.iter_mut().find(|s| s.id == sid) {
            s.notes = "NOTE-ELEVE-SECRETE".into();
            s.accommodations = "ACCOMMODATION-LIBRE-SECRETE".into();
        }
        let mut opts = demo_opts(&data, d(2026, 11, 27), d(2026, 12, 3));
        let off = render_html(&data, &opts, Lang::Fr);
        assert!(!off.contains("Place près du tableau"));
        opts.include_adaptations = true;
        let on = render_html(&data, &opts, Lang::Fr);
        assert!(on.contains("Place près du tableau"));
        assert!(on.contains("Temps supplémentaire"));
        for secret in [
            "SECRET",
            "SECRETE",
            "dyslexie",
            "Dyslexie",
            "TDAH",
            "logopède",
        ] {
            assert!(!on.contains(secret), "fuite : {secret}");
        }
    }

    #[test]
    fn student_list_toggle() {
        let mut data = demo_data(Lang::Fr);
        let cid = data.classes[0].id.clone();
        data.students.push(Student {
            id: new_id(),
            class_id: cid.clone(),
            last_name: "Zzyzx".into(),
            first_name: "Quentin".into(),
            notes: String::new(),
            accommodations: String::new(),
            needs: vec![],
        });
        let mut opts = demo_opts(&data, d(2026, 11, 27), d(2026, 12, 3));
        assert!(render_html(&data, &opts, Lang::Fr).contains("Quentin Zzyzx"));
        opts.include_student_list = false;
        assert!(!render_html(&data, &opts, Lang::Fr).contains("Quentin Zzyzx"));
    }

    #[test]
    fn progress_shows_current_sequence_and_last_lessons() {
        let data = demo_data(Lang::Fr);
        let mut opts = demo_opts(&data, d(2026, 11, 27), d(2026, 12, 3));
        let with = render_html(&data, &opts, Lang::Fr);
        assert!(with.contains(&tr(Lang::Fr, "substitute.where_we_are")));
        opts.include_progress = false;
        let without = render_html(&data, &opts, Lang::Fr);
        assert!(!without.contains(&tr(Lang::Fr, "substitute.where_we_are")));
    }

    #[test]
    fn edit_class_drops_empty_notes() {
        let mut info = SubstituteInfo::default();
        info.edit_class("c1", |n| n.routines = "x".into());
        assert!(info.class_notes("c1").is_some());
        info.edit_class("c1", |n| n.routines.clear());
        assert!(info.class_notes("c1").is_none());
    }

    #[test]
    fn serde_defaults() {
        let info: SubstituteInfo = serde_json::from_str("{}").unwrap();
        assert_eq!(info, SubstituteInfo::default());
    }

    #[test]
    fn catalogue_accommodations_are_never_filtered() {
        // Les aménagements proposés par l'app décrivent des mesures, pas des
        // diagnostics : aucun ne doit être écarté par le filtre.
        for lang in Lang::ALL {
            for need in crate::learning::LearningNeed::ALL {
                for a in pia::suggested_accommodations(need, lang) {
                    assert!(!names_condition(&a), "{lang:?} {need:?} : {a}");
                }
            }
        }
    }
}
