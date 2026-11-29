//! Rapports pour l'enseignant : commentaire de bulletin suggéré, document de
//! conseil de classe et dossier de remplacement. Fonctions pures : tout le
//! texte passe par `tr`/`tr_args`, aucune valeur aléatoire à l'exécution.

use crate::advice;
use crate::i18n::{fmt_number, fmt_percent, tr, tr_args, weekday_name, Lang};
use crate::model::{Data, ScheduleSlot, Student};
use crate::stats::{self, Filter};

// ───────────────────────── utilitaires ─────────────────────────

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Échappe puis conserve les retours à la ligne.
fn esc_multiline(s: &str) -> String {
    esc(s.trim()).replace("\r\n", "\n").replace('\n', "<br>")
}

/// Hachage FNV-1a : sert à choisir une formulation de façon déterministe.
fn hash(s: &str, salt: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes().chain(salt.bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Choisit l'une des formulations `prefix_1..prefix_n`.
fn variant(student_id: &str, prefix: &str, n: u64) -> String {
    format!("{prefix}_{}", hash(student_id, prefix) % n + 1)
}

fn fmt_date(d: chrono::NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

// ───────────────────────── commentaire de bulletin ─────────────────────────

/// Niveau global d'un élève.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Excellent,
    Good,
    Satisfactory,
    Fragile,
    Insufficient,
}

impl Level {
    fn of(avg: f64, threshold: f64) -> Level {
        if avg >= 0.85 {
            Level::Excellent
        } else if avg >= 0.7 {
            Level::Good
        } else if avg >= threshold + 0.1 {
            Level::Satisfactory
        } else if avg >= threshold {
            Level::Fragile
        } else {
            Level::Insufficient
        }
    }
    fn id(self) -> &'static str {
        match self {
            Level::Excellent => "excellent",
            Level::Good => "good",
            Level::Satisfactory => "satisfactory",
            Level::Fragile => "fragile",
            Level::Insufficient => "insufficient",
        }
    }
}

fn std_dev(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// Matière la plus forte et la plus faible (écart ≥ 0,25), si la classe en a ≥ 2.
fn strong_weak(data: &Data, student: &Student, filter: &Filter) -> Option<(String, String)> {
    if filter.subject.is_some() {
        return None;
    }
    let class = data.class(&student.class_id)?;
    if class.subjects.len() < 2 {
        return None;
    }
    let mut avgs: Vec<(&String, f64)> = class
        .subjects
        .iter()
        .filter_map(|s| {
            let f = Filter {
                subject: Some(s.clone()),
                ..filter.clone()
            };
            stats::student_average(data, &student.id, &f).map(|a| (s, a))
        })
        .collect();
    if avgs.len() < 2 {
        return None;
    }
    avgs.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (best, worst) = (avgs[0], avgs[avgs.len() - 1]);
    (best.1 - worst.1 >= 0.25).then_some((best.0.clone(), worst.0.clone()))
}

/// Commentaire de bulletin suggéré (2 à 4 phrases ; l'enseignant le relit et le modifie).
pub fn bulletin_comment(data: &Data, student_id: &str, filter: &Filter, lang: Lang) -> String {
    let Some(student) = data.student(student_id) else {
        return String::new();
    };
    let name = student.first_name.clone();
    let series: Vec<f64> = stats::student_series(data, student_id, filter)
        .iter()
        .map(|p| p.value)
        .collect();
    let avg = stats::student_average(data, student_id, filter);
    let (Some(avg), true) = (avg, series.len() >= 2) else {
        return tr_args(lang, "comment.not_enough", &[("name", name)]);
    };
    let level = Level::of(avg, data.profile.pass_threshold);
    let id = student_id;
    let args_name = [("name", name)];

    let mut parts: Vec<String> = Vec::new();
    parts.push(tr_args(
        lang,
        &variant(id, &format!("comment.level_{}", level.id()), 3),
        &args_name,
    ));

    // Fragments facultatifs, par ordre de priorité ; 2 au plus.
    let mut extras: Vec<String> = Vec::new();
    let (abs, _) = stats::absences(data, student_id);
    if abs >= 2 {
        extras.push(tr_args(
            lang,
            &variant(id, "comment.absences", 2),
            &[("name", args_name[0].1.clone()), ("n", abs.to_string())],
        ));
    }
    if let Some((strong, weak)) = strong_weak(data, student, filter) {
        extras.push(tr_args(
            lang,
            &variant(id, "comment.subjects", 2),
            &[
                ("name", args_name[0].1.clone()),
                ("strong", data.subject_name(&strong, lang)),
                ("weak", data.subject_name(&weak, lang)),
            ],
        ));
    }
    match stats::trend(&series) {
        Some(t) if t >= 0.03 => extras.push(tr_args(
            lang,
            &variant(id, "comment.trend_up", 2),
            &args_name,
        )),
        Some(t) if t <= -0.03 => extras.push(tr_args(
            lang,
            &variant(id, "comment.trend_down", 2),
            &args_name,
        )),
        _ => {}
    }
    if std_dev(&series) >= 0.2 {
        extras.push(tr_args(
            lang,
            &variant(id, "comment.irregular", 2),
            &args_name,
        ));
    }
    extras.truncate(2);
    parts.extend(extras);

    parts.push(tr_args(
        lang,
        &variant(id, &format!("comment.closing_{}", level.id()), 2),
        &args_name,
    ));
    parts.join(" ")
}

// ───────────────────────── conseil de classe ─────────────────────────

const COUNCIL_CSS: &str = r#"
@page { size: A4 landscape; margin: 12mm; }
* { box-sizing: border-box; }
body { font-family: "Atkinson Hyperlegible", "Segoe UI", Arial, sans-serif; color: #111; margin: 0; padding: 20px; line-height: 1.4; font-size: 13px; }
header { border-bottom: 2px solid #111; padding-bottom: 8px; margin-bottom: 14px; }
header h1 { font-size: 21px; margin: 0 0 4px; }
.meta { color: #333; }
h2 { font-size: 15px; margin: 16px 0 6px; }
.summary { display: flex; flex-wrap: wrap; gap: 8px 28px; margin-bottom: 8px; }
.summary div b { font-size: 17px; }
table { border-collapse: collapse; width: 100%; }
th, td { border: 1px solid #888; padding: 4px 6px; text-align: left; vertical-align: top; }
th { background: #eee; }
td.num { text-align: center; white-space: nowrap; }
tr { break-inside: avoid; }
tr.low td { background: #fee2e2; }
ul.advice { margin: 0; padding-left: 20px; }
ul.advice li { margin-bottom: 6px; }
.decisions { border: 1px solid #555; min-height: 110px; padding: 6px; }
footer { margin-top: 14px; font-size: 11px; color: #777; text-align: right; }
"#;

fn trend_arrow(data: &Data, student_id: &str, filter: &Filter) -> &'static str {
    let series: Vec<f64> = stats::student_series(data, student_id, filter)
        .iter()
        .map(|p| p.value)
        .collect();
    match stats::trend(&series) {
        Some(t) if t >= 0.03 => "↗",
        Some(t) if t <= -0.03 => "↘",
        Some(_) => "→",
        None => "–",
    }
}

/// Document imprimable (A4 paysage) pour le conseil de classe.
pub fn class_council_html(data: &Data, class_id: &str, lang: Lang) -> String {
    let filter = Filter::default();
    let threshold = data.profile.pass_threshold;
    let class = data.class(class_id);
    let subjects: Vec<String> = class.map(|c| c.subjects.clone()).unwrap_or_default();
    let students = data.students_of(class_id);
    let dash = "–";

    let mut h = String::new();
    h.push_str(&format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title><style>{COUNCIL_CSS}</style></head><body>",
        lang.code(),
        esc(&tr(lang, "report.council_title"))
    ));
    h.push_str(&format!(
        "<header><h1>{} — {}</h1><div class=\"meta\">{} : {} · {} : {}</div></header>",
        esc(&tr(lang, "report.council_title")),
        esc(&data.class_label(class_id)),
        esc(&tr(lang, "report.date")),
        fmt_date(today()),
        esc(&tr(lang, "report.teacher")),
        esc(&data.profile.display_name)
    ));

    // Synthèse de la classe.
    h.push_str(&format!(
        "<h2>{}</h2><div class=\"summary\">",
        esc(&tr(lang, "report.summary"))
    ));
    let stat = |label: &str, value: String| {
        format!(
            "<div>{}<br><b>{}</b></div>",
            esc(&tr(lang, label)),
            esc(&value)
        )
    };
    match stats::class_summary(data, class_id, &filter) {
        Some(s) => {
            h.push_str(&stat("report.average", fmt_percent(lang, s.mean)));
            h.push_str(&stat("report.median", fmt_percent(lang, s.median)));
            h.push_str(&stat(
                "report.success_rate",
                fmt_percent(lang, s.success_rate),
            ));
        }
        None => h.push_str(&format!("<div>{}</div>", esc(&tr(lang, "report.no_data")))),
    }
    h.push_str(&stat("report.students_count", students.len().to_string()));
    h.push_str("</div>");

    // Tableau des élèves.
    h.push_str("<table><thead><tr>");
    for key in ["report.student", "report.overall"] {
        h.push_str(&format!("<th>{}</th>", esc(&tr(lang, key))));
    }
    for s in &subjects {
        h.push_str(&format!("<th>{}</th>", esc(&data.subject_name(s, lang))));
    }
    for key in [
        "report.trend",
        "report.absences",
        "report.accommodations",
        "report.contacts",
        "report.main_advice",
    ] {
        h.push_str(&format!("<th>{}</th>", esc(&tr(lang, key))));
    }
    h.push_str("</tr></thead><tbody>");
    for st in &students {
        let avg = stats::student_average(data, &st.id, &filter);
        let low = avg.is_some_and(|a| a < threshold);
        h.push_str(&format!("<tr{}>", if low { " class=\"low\"" } else { "" }));
        h.push_str(&format!("<td>{}</td>", esc(&st.full_name())));
        h.push_str(&format!(
            "<td class=\"num\"><b>{}</b></td>",
            avg.map_or(dash.to_string(), |a| fmt_percent(lang, a))
        ));
        for s in &subjects {
            let v = stats::student_average(data, &st.id, &Filter::subject(s.clone()));
            h.push_str(&format!(
                "<td class=\"num\">{}</td>",
                v.map_or(dash.to_string(), |a| fmt_percent(lang, a))
            ));
        }
        h.push_str(&format!(
            "<td class=\"num\">{}</td>",
            trend_arrow(data, &st.id, &filter)
        ));
        h.push_str(&format!(
            "<td class=\"num\">{}</td>",
            stats::absences(data, &st.id).0
        ));
        h.push_str(&format!("<td>{}</td>", esc_multiline(&st.accommodations)));
        h.push_str(&format!(
            "<td class=\"num\">{}</td>",
            data.contacts_of(&st.id).len()
        ));
        let top = advice::for_student(data, &st.id, &filter, lang)
            .first()
            .map(|a| a.title(lang))
            .unwrap_or_default();
        h.push_str(&format!("<td>{}</td></tr>", esc(&top)));
    }
    h.push_str("</tbody></table>");

    // Conseils pour la classe.
    let advices = advice::for_class(data, class_id, &filter, lang);
    if !advices.is_empty() {
        h.push_str(&format!(
            "<h2>{}</h2><ul class=\"advice\">",
            esc(&tr(lang, "report.class_advice"))
        ));
        for a in &advices {
            h.push_str(&format!(
                "<li><b>{}</b><br>{}</li>",
                esc(&a.title(lang)),
                esc(&a.body(lang))
            ));
        }
        h.push_str("</ul>");
    }

    h.push_str(&format!(
        "<h2>{}</h2><div class=\"decisions\"></div>",
        esc(&tr(lang, "report.decisions"))
    ));
    h.push_str(&format!(
        "<footer>{}</footer></body></html>",
        esc(&tr(lang, "report.footer"))
    ));
    h
}

// ───────────────────────── dossier de remplacement ─────────────────────────

const SUB_CSS: &str = r#"
@page { size: A4; margin: 14mm; }
* { box-sizing: border-box; }
body { font-family: "Atkinson Hyperlegible", "Segoe UI", Arial, sans-serif; color: #111; margin: 0; padding: 20px; line-height: 1.45; font-size: 14px; }
header { border-bottom: 2px solid #111; padding-bottom: 8px; margin-bottom: 14px; }
header h1 { font-size: 22px; margin: 0 0 4px; }
.meta { color: #333; }
h2 { font-size: 16px; margin: 18px 0 6px; border-bottom: 1px solid #aaa; }
h3 { font-size: 15px; margin: 14px 0 4px; }
.instructions { border: 1px solid #888; border-radius: 6px; padding: 8px 12px; background: #fafafa; }
table { border-collapse: collapse; width: 100%; }
th, td { border: 1px solid #999; padding: 4px 6px; text-align: left; }
th { background: #eee; }
.class { break-inside: avoid; margin-bottom: 8px; }
ul { margin: 4px 0; padding-left: 20px; columns: 2; }
ul.single { columns: 1; }
li { break-inside: avoid; }
.flag { color: #b45309; font-size: 12px; }
.muted { color: #666; font-size: 12px; }
footer { margin-top: 18px; font-size: 11px; color: #777; text-align: right; }
"#;

fn slot_cmp(a: &&ScheduleSlot, b: &&ScheduleSlot) -> std::cmp::Ordering {
    (a.weekday, a.start).cmp(&(b.weekday, b.start))
}

/// « Dossier de remplacement » imprimable pour un·e collègue qui remplace.
/// Aucune note individuelle n'y figure (confidentialité).
pub fn substitute_html(data: &Data, instructions: &str, lang: Lang) -> String {
    let mut h = String::new();
    h.push_str(&format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title><style>{SUB_CSS}</style></head><body>",
        lang.code(),
        esc(&tr(lang, "report.sub_title"))
    ));
    h.push_str(&format!(
        "<header><h1>{}</h1><div class=\"meta\">{} : {} · {} : {}</div></header>",
        esc(&tr(lang, "report.sub_title")),
        esc(&tr(lang, "report.teacher")),
        esc(&data.profile.display_name),
        esc(&tr(lang, "report.date")),
        fmt_date(today())
    ));

    // Consignes.
    h.push_str(&format!(
        "<h2>{}</h2>",
        esc(&tr(lang, "report.sub_instructions"))
    ));
    if instructions.trim().is_empty() {
        h.push_str(&format!(
            "<p class=\"muted\">{}</p>",
            esc(&tr(lang, "report.sub_no_instructions"))
        ));
    } else {
        h.push_str(&format!(
            "<div class=\"instructions\">{}</div>",
            esc_multiline(instructions)
        ));
    }

    // Horaire de la semaine.
    h.push_str(&format!(
        "<h2>{}</h2>",
        esc(&tr(lang, "report.sub_timetable"))
    ));
    let mut slots: Vec<&ScheduleSlot> = data.slots.iter().collect();
    slots.sort_by(slot_cmp);
    if slots.is_empty() {
        h.push_str(&format!(
            "<p class=\"muted\">{}</p>",
            esc(&tr(lang, "report.sub_no_slots"))
        ));
    } else {
        h.push_str("<table><thead><tr>");
        for key in [
            "report.weekday",
            "report.time",
            "report.class",
            "report.subject",
            "report.school",
            "report.room",
        ] {
            h.push_str(&format!("<th>{}</th>", esc(&tr(lang, key))));
        }
        h.push_str("</tr></thead><tbody>");
        for s in &slots {
            let class = s
                .class_id
                .as_deref()
                .and_then(|c| data.class(c))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| s.label.clone());
            let subject = s
                .subject
                .as_deref()
                .map(|x| data.subject_name(x, lang))
                .unwrap_or_default();
            let school = data
                .slot_place(s)
                .map(|(sc, _)| sc.name.clone())
                .unwrap_or_default();
            h.push_str(&format!(
                "<tr><td>{}</td><td>{}–{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(&weekday_name(lang, s.weekday)),
                s.start.format("%H:%M"),
                s.end.format("%H:%M"),
                esc(&class),
                esc(&subject),
                esc(&school),
                esc(&s.room)
            ));
        }
        h.push_str("</tbody></table>");
    }

    // Classes concernées, dans l'ordre de l'horaire.
    let mut class_ids: Vec<&str> = Vec::new();
    for s in &slots {
        if let Some(c) = s.class_id.as_deref() {
            if data.class(c).is_some() && !class_ids.contains(&c) {
                class_ids.push(c);
            }
        }
    }
    if !class_ids.is_empty() {
        h.push_str(&format!(
            "<h2>{}</h2>",
            esc(&tr(lang, "report.sub_classes"))
        ));
    }
    for cid in class_ids {
        let Some(class) = data.class(cid) else {
            continue;
        };
        h.push_str("<div class=\"class\">");
        h.push_str(&format!("<h3>{}</h3>", esc(&data.class_label(cid))));
        if let Some(school) = class.school_id.as_deref().and_then(|s| data.school(s)) {
            let addr = if school.place.address.trim().is_empty() {
                school.place.label.clone()
            } else {
                school.place.address.clone()
            };
            if !addr.trim().is_empty() {
                h.push_str(&format!(
                    "<div class=\"muted\">{} : {}</div>",
                    esc(&tr(lang, "report.sub_address")),
                    esc(&addr)
                ));
            }
        }
        // Élèves.
        h.push_str(&format!(
            "<b>{}</b><ul>",
            esc(&tr(lang, "report.sub_students"))
        ));
        for st in data.students_of(cid) {
            let flag = if st.accommodations.trim().is_empty() {
                String::new()
            } else {
                format!(
                    " <span class=\"flag\">⚑ {} : {}</span>",
                    esc(&tr(lang, "report.sub_accommodation")),
                    esc(st.accommodations.trim())
                )
            };
            h.push_str(&format!("<li>{}{}</li>", esc(&st.full_name()), flag));
        }
        h.push_str("</ul>");
        // Progression : les 3 dernières évaluations.
        h.push_str(&format!("<b>{}</b>", esc(&tr(lang, "report.sub_progress"))));
        let evals = data.evaluations_of(cid);
        if evals.is_empty() {
            h.push_str(&format!(
                "<div class=\"muted\">{}</div>",
                esc(&tr(lang, "report.sub_no_eval"))
            ));
        } else {
            h.push_str("<ul class=\"single\">");
            for e in evals.iter().rev().take(3).rev() {
                h.push_str(&format!(
                    "<li>{} — {} ({})</li>",
                    fmt_date(e.date),
                    esc(&e.title),
                    esc(&data.subject_name(&e.subject, lang))
                ));
            }
            h.push_str("</ul>");
        }
        // Documents.
        let docs: Vec<&str> = data
            .documents
            .iter()
            .filter(|d| d.class_ids.iter().any(|c| c == cid))
            .map(|d| d.title.as_str())
            .collect();
        if docs.is_empty() {
            h.push_str(&format!(
                "<div class=\"muted\">{}</div>",
                esc(&tr(lang, "report.sub_no_docs"))
            ));
        } else {
            h.push_str(&format!(
                "<b>{}</b><ul class=\"single\">",
                esc(&tr_args(
                    lang,
                    "report.sub_docs_count",
                    &[("n", fmt_number(lang, docs.len() as f64, 0))]
                ))
            ));
            for t in docs {
                h.push_str(&format!("<li>{}</li>", esc(t)));
            }
            h.push_str("</ul>");
        }
        h.push_str("</div>");
    }

    h.push_str(&format!(
        "<footer>{}</footer></body></html>",
        esc(&tr(lang, "report.sub_privacy"))
    ));
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    fn first_class(d: &Data) -> String {
        d.classes[0].id.clone()
    }

    #[test]
    fn comments_for_all_langs() {
        for lang in Lang::ALL {
            let d = demo_data(lang);
            let mut n = 0;
            for c in &d.classes {
                for s in d.students_of(&c.id) {
                    let txt = bulletin_comment(&d, &s.id, &Filter::default(), lang);
                    assert!(!txt.is_empty(), "{lang:?}");
                    if lang == Lang::Fr {
                        assert!(txt.contains(&s.first_name), "{txt}");
                        assert!(
                            !txt.contains('{')
                                && !txt.contains("comment.")
                                && !txt.contains("report."),
                            "{txt}"
                        );
                    }
                    assert_eq!(txt, bulletin_comment(&d, &s.id, &Filter::default(), lang));
                    n += 1;
                }
            }
            assert!(n > 0);
        }
    }

    #[test]
    fn few_results_gives_neutral_comment() {
        let d = demo_data(Lang::Fr);
        let mut d2 = d.clone();
        d2.grades.clear();
        let s = &d2.students[0];
        let txt = bulletin_comment(&d2, &s.id, &Filter::default(), Lang::Fr);
        assert!(txt.contains(&s.first_name));
        assert!(!txt.contains("comment."));
    }

    #[test]
    fn html_outputs() {
        for lang in Lang::ALL {
            let d = demo_data(lang);
            let cid = first_class(&d);
            let council = class_council_html(&d, &cid, lang);
            let sub = substitute_html(&d, "Ligne 1\nLigne 2 <b>", lang);
            assert!(council.contains("<html") && sub.contains("<html"));
            assert!(sub.contains("Ligne 1<br>Ligne 2 &lt;b&gt;"));
            for s in d.students_of(&cid) {
                assert!(
                    council.contains(&esc(&s.full_name())),
                    "council {}",
                    s.full_name()
                );
            }
            if lang == Lang::Fr {
                assert!(!council.contains("report.") && !sub.contains("report."));
            }
        }
    }

    #[test]
    fn substitute_lists_students_and_hides_grades() {
        let d = demo_data(Lang::Fr);
        let sub = substitute_html(&d, "", Lang::Fr);
        let cid = d.slots.iter().find_map(|s| s.class_id.clone()).unwrap();
        for s in d.students_of(&cid) {
            assert!(sub.contains(&esc(&s.full_name())));
        }
        assert!(!sub.contains(" %"));
    }

    #[test]
    fn user_text_is_escaped() {
        let mut d = demo_data(Lang::Fr);
        let cid = d.slots.iter().find_map(|s| s.class_id.clone()).unwrap();
        let sid = d.students_of(&cid)[0].id.clone();
        d.students
            .iter_mut()
            .find(|s| s.id == sid)
            .unwrap()
            .last_name = "<script>".into();
        let council = class_council_html(&d, &cid, Lang::Fr);
        let sub = substitute_html(&d, "<script>x</script>", Lang::Fr);
        for html in [&council, &sub] {
            assert!(!html.contains("<script>"));
            assert!(html.contains("&lt;SCRIPT&gt;") || html.contains("&lt;script&gt;"));
        }
    }
}
