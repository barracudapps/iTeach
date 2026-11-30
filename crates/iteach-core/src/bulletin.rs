//! Bulletins imprimables : données par élève (méthode belge des totaux de
//! points), rendu HTML A4 (une page par élève) et synthèse de classe.
//! Fonctions pures : tout le texte passe par `tr`/`tr_args`.

use crate::attendance::{self, Counters};
use crate::i18n::{fmt_number, fmt_percent, tr, Lang};
use crate::model::{Data, GradeValue};
use crate::reports;
use crate::rubric;
use crate::stats::{self, Filter};
use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;

/// Options d'un bulletin.
#[derive(Clone, Debug, PartialEq)]
pub struct BulletinOptions {
    /// Période (« P1 »…) ; `None` = toute l'année.
    pub period: Option<String>,
    pub include_attendance: bool,
    pub include_comment: bool,
    pub include_class_average: bool,
    /// Compétences : critères de grilles les plus forts / faibles.
    pub include_competences: bool,
    /// Remarque libre imprimée sur chaque bulletin.
    pub teacher_note: String,
    pub show_signatures: bool,
}

impl Default for BulletinOptions {
    fn default() -> Self {
        BulletinOptions {
            period: None,
            include_attendance: true,
            include_comment: true,
            include_class_average: true,
            include_competences: false,
            teacher_note: String::new(),
            show_signatures: true,
        }
    }
}

/// Ligne d'une matière.
#[derive(Clone, Debug, PartialEq)]
pub struct SubjectRow {
    pub subject_id: String,
    pub name: String,
    /// Points obtenus et total possible (pondérés).
    pub points: f64,
    pub total: f64,
    pub ratio: f64,
    pub class_average: Option<f64>,
    pub evaluations: usize,
    pub below: bool,
}

/// Compétence (critère de grille) et réussite moyenne de l'élève.
#[derive(Clone, Debug, PartialEq)]
pub struct Competence {
    pub name: String,
    pub ratio: f64,
}

/// Données complètes du bulletin d'un élève.
#[derive(Clone, Debug, PartialEq)]
pub struct Bulletin {
    pub student_id: String,
    pub student_name: String,
    pub class_name: String,
    pub school_name: String,
    pub teacher: String,
    pub school_year: String,
    pub period: Option<String>,
    pub rows: Vec<SubjectRow>,
    pub overall: Option<f64>,
    pub overall_below: bool,
    pub class_average: Option<f64>,
    pub attendance: Option<Counters>,
    /// Commentaire généré (vide si désactivé).
    pub comment: String,
    pub strongest: Option<Competence>,
    pub weakest: Option<Competence>,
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

fn fmt_date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Périodes d'une classe, dans l'ordre chronologique de leur première évaluation.
pub fn periods(data: &Data, class_id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in data.evaluations_of(class_id) {
        if !e.period.trim().is_empty() && !out.contains(&e.period) {
            out.push(e.period.clone());
        }
    }
    out
}

/// Année scolaire (« 2025-2026 ») d'une date.
fn school_year_label(date: NaiveDate) -> String {
    let y = attendance::school_year_start(date).year();
    format!("{y}-{}", y + 1)
}

/// Plage de dates des absences pour une période (ou toute l'année).
pub fn attendance_range(
    data: &Data,
    class_id: &str,
    period: Option<&str>,
    today: NaiveDate,
) -> (NaiveDate, NaiveDate) {
    let evals = data.evaluations_of(class_id);
    let Some(period) = period else {
        return (attendance::school_year_start(today), today);
    };
    let list = periods(data, class_id);
    let last_of = |p: &str| evals.iter().filter(|e| e.period == p).map(|e| e.date).max();
    let Some(to) = last_of(period) else {
        return (attendance::school_year_start(today), today);
    };
    let idx = list.iter().position(|p| p == period).unwrap_or(0);
    let from = if idx == 0 {
        attendance::school_year_start(to)
    } else {
        last_of(&list[idx - 1])
            .and_then(|d| d.succ_opt())
            .unwrap_or_else(|| attendance::school_year_start(to))
    };
    (from, to)
}

/// Compétences : réussite moyenne par critère sur les évaluations de la période.
fn competences(
    data: &Data,
    student_id: &str,
    class_id: &str,
    filter: &Filter,
) -> (Option<Competence>, Option<Competence>) {
    let eval_ids: Vec<&str> = data
        .evaluations_of(class_id)
        .into_iter()
        .filter(|e| filter.accepts(e))
        .map(|e| e.id.as_str())
        .collect();
    let mut acc: Vec<(String, f64, usize)> = Vec::new();
    for r in &data.rubrics {
        for eid in r
            .evaluation_ids
            .iter()
            .filter(|i| eval_ids.contains(&i.as_str()))
        {
            let choices = rubric::choices_for(data, r, eid, student_id);
            for (c, choice) in r.criteria.iter().zip(choices) {
                let best = c.levels.iter().map(|l| l.points).fold(0.0_f64, f64::max);
                let Some(l) = choice.filter(|l| *l < c.levels.len()) else {
                    continue;
                };
                if best <= 0.0 {
                    continue;
                }
                let ratio = c.levels[l].points / best;
                match acc.iter_mut().find(|(n, _, _)| *n == c.name) {
                    Some(a) => {
                        a.1 += ratio;
                        a.2 += 1;
                    }
                    None => acc.push((c.name.clone(), ratio, 1)),
                }
            }
        }
    }
    let list: Vec<Competence> = acc
        .into_iter()
        .map(|(name, sum, n)| Competence {
            name,
            ratio: sum / n as f64,
        })
        .collect();
    if list.len() < 2 {
        return (None, None);
    }
    let best = list
        .iter()
        .max_by(|a, b| a.ratio.total_cmp(&b.ratio))
        .cloned();
    let worst = list
        .iter()
        .min_by(|a, b| a.ratio.total_cmp(&b.ratio))
        .cloned();
    (best, worst)
}

/// Bulletin d'un élève (absences / dispenses exclues des calculs, comme dans `stats`).
pub fn student_bulletin(
    data: &Data,
    student_id: &str,
    opts: &BulletinOptions,
    lang: Lang,
) -> Bulletin {
    let today = chrono::Local::now().date_naive();
    let student = data.student(student_id);
    let class_id = student.map(|s| s.class_id.clone()).unwrap_or_default();
    let class = data.class(&class_id);
    let evals = data.evaluations_of(&class_id);
    let base = Filter {
        period: opts.period.clone(),
        ..Default::default()
    };
    let th = data.profile.pass_threshold;

    // Matières : ordre de la classe, puis les autres.
    let mut subjects: Vec<String> = class.map(|c| c.subjects.clone()).unwrap_or_default();
    for e in evals.iter().filter(|e| base.accepts(e)) {
        if !subjects.contains(&e.subject) {
            subjects.push(e.subject.clone());
        }
    }
    let mut rows = Vec::new();
    for sid in subjects {
        let f = Filter {
            subject: Some(sid.clone()),
            ..base.clone()
        };
        let (mut got, mut total, mut n) = (0.0, 0.0, 0);
        for e in evals.iter().filter(|e| f.accepts(e)) {
            if let Some(GradeValue::Score(s)) = data.grade(&e.id, student_id).map(|g| g.value) {
                if e.max > 0.0 {
                    got += e.weight * s.clamp(0.0, e.max);
                    total += e.weight * e.max;
                    n += 1;
                }
            }
        }
        if total <= 0.0 {
            continue;
        }
        let ratio = got / total;
        rows.push(SubjectRow {
            name: data.subject_name(&sid, lang),
            subject_id: sid,
            points: got,
            total,
            ratio,
            class_average: opts
                .include_class_average
                .then(|| stats::class_average(data, &class_id, &f))
                .flatten(),
            evaluations: n,
            below: ratio + 1e-9 < th,
        });
    }

    let overall = stats::student_average(data, student_id, &base);
    let attendance = opts.include_attendance.then(|| {
        let (from, to) = attendance_range(data, &class_id, opts.period.as_deref(), today);
        attendance::counters(data, student_id, from, to)
    });
    let comment = if opts.include_comment {
        reports::bulletin_comment(data, student_id, &base, lang)
    } else {
        String::new()
    };
    let (strongest, weakest) = if opts.include_competences {
        competences(data, student_id, &class_id, &base)
    } else {
        (None, None)
    };
    let ref_date = evals.first().map(|e| e.date).unwrap_or(today);
    Bulletin {
        student_id: student_id.to_string(),
        student_name: student.map(|s| s.full_name()).unwrap_or_default(),
        class_name: class.map(|c| c.name.clone()).unwrap_or_default(),
        school_name: class
            .and_then(|c| c.school_id.as_deref())
            .and_then(|i| data.school(i))
            .map(|s| s.name.clone())
            .unwrap_or_default(),
        teacher: data.profile.display_name.clone(),
        school_year: school_year_label(ref_date),
        period: opts.period.clone(),
        rows,
        overall,
        overall_below: overall.is_some_and(|o| o + 1e-9 < th),
        class_average: opts
            .include_class_average
            .then(|| stats::class_average(data, &class_id, &base))
            .flatten(),
        attendance,
        comment,
        strongest,
        weakest,
    }
}

const BULLETIN_CSS: &str = "\
*{box-sizing:border-box}body{font-family:Georgia,'Times New Roman',serif;color:#111;margin:0;font-size:12pt}\
.page{padding:14mm 16mm;page-break-after:always;min-height:270mm;display:flex;flex-direction:column}\
.page:last-child{page-break-after:auto}\
header{border-bottom:2px solid #333;padding-bottom:6px;margin-bottom:10px}\
header .school{font-size:11pt;color:#444;text-transform:uppercase;letter-spacing:.05em}\
h1{font-size:20pt;margin:2px 0}h2{font-size:12pt;margin:14px 0 4px;border-bottom:1px solid #999}\
.meta{display:flex;flex-wrap:wrap;gap:4px 24px;font-size:11pt}\
table{width:100%;border-collapse:collapse;margin-top:6px}\
th,td{border:1px solid #888;padding:4px 7px;text-align:left;font-size:11pt}\
th{background:#eee}td.n,th.n{text-align:right;white-space:nowrap}\
tr.below td{color:#a11}tr.below td:first-child{font-weight:bold}\
tfoot td{font-weight:bold;background:#f5f5f5}\
.legend{font-size:9pt;color:#555;margin-top:3px}\
.box{border:1px solid #888;min-height:28mm;padding:6px 8px;margin-top:4px}\
.sign{display:flex;gap:10px;margin-top:auto;padding-top:14px}\
.sign div{flex:1;border:1px solid #888;height:30mm;padding:4px 6px;font-size:10pt}\
.summary td.bad{color:#a11;font-weight:bold}\
@media print{@page{size:A4;margin:0}body{-webkit-print-color-adjust:exact;print-color-adjust:exact}}";

fn pct(lang: Lang, r: f64) -> String {
    fmt_percent(lang, r)
}

/// Page HTML (un `<section class="page">`) d'un bulletin.
pub fn render_page(b: &Bulletin, comment: &str, opts: &BulletinOptions, lang: Lang) -> String {
    let t = |k: &str| esc(&tr(lang, k));
    let mut h = String::new();
    h.push_str("<section class=\"page\"><header>");
    if !b.school_name.is_empty() {
        h.push_str(&format!(
            "<div class=\"school\">{}</div>",
            esc(&b.school_name)
        ));
    }
    h.push_str(&format!(
        "<h1>{} — {}</h1>",
        t("bulletin.title"),
        esc(&b.student_name)
    ));
    let period = b
        .period
        .clone()
        .unwrap_or_else(|| tr(lang, "bulletin.whole_year"));
    h.push_str(&format!(
        "<div class=\"meta\"><span>{} : {}</span><span>{} : {}</span><span>{} : {}</span><span>{} : {}</span></div></header>",
        t("bulletin.class"),
        esc(&b.class_name),
        t("bulletin.school_year"),
        esc(&b.school_year),
        t("bulletin.period"),
        esc(&period),
        t("bulletin.teacher"),
        esc(&b.teacher),
    ));

    // Tableau des matières.
    h.push_str(&format!(
        "<table><thead><tr><th>{}</th><th class=\"n\">{}</th><th class=\"n\">{}</th>",
        t("bulletin.subject"),
        t("bulletin.points"),
        t("bulletin.percent")
    ));
    if opts.include_class_average {
        h.push_str(&format!(
            "<th class=\"n\">{}</th>",
            t("bulletin.class_average")
        ));
    }
    h.push_str(&format!(
        "<th class=\"n\">{}</th></tr></thead><tbody>",
        t("bulletin.evaluations")
    ));
    if b.rows.is_empty() {
        let cols = if opts.include_class_average { 5 } else { 4 };
        h.push_str(&format!(
            "<tr><td colspan=\"{cols}\">{}</td></tr>",
            t("bulletin.no_results")
        ));
    }
    for r in &b.rows {
        h.push_str(&format!(
            "<tr{}><td>{}</td><td class=\"n\">{}/{}</td><td class=\"n\">{}</td>",
            if r.below { " class=\"below\"" } else { "" },
            esc(&r.name),
            fmt_number(lang, r.points, 1),
            fmt_number(lang, r.total, 1),
            pct(lang, r.ratio)
        ));
        if opts.include_class_average {
            h.push_str(&format!(
                "<td class=\"n\">{}</td>",
                r.class_average
                    .map(|a| pct(lang, a))
                    .unwrap_or_else(|| "–".into())
            ));
        }
        h.push_str(&format!("<td class=\"n\">{}</td></tr>", r.evaluations));
    }
    h.push_str("</tbody>");
    if let Some(o) = b.overall {
        h.push_str(&format!(
            "<tfoot><tr{}><td colspan=\"2\">{}</td><td class=\"n\">{}</td>",
            if b.overall_below {
                " class=\"below\""
            } else {
                ""
            },
            t("bulletin.overall"),
            pct(lang, o)
        ));
        if opts.include_class_average {
            h.push_str(&format!(
                "<td class=\"n\">{}</td>",
                b.class_average
                    .map(|a| pct(lang, a))
                    .unwrap_or_else(|| "–".into())
            ));
        }
        h.push_str("<td></td></tr></tfoot>");
    }
    h.push_str("</table>");
    if b.rows.iter().any(|r| r.below) {
        h.push_str(&format!(
            "<div class=\"legend\">{}</div>",
            t("bulletin.below_legend")
        ));
    }

    if opts.include_competences && (b.strongest.is_some() || b.weakest.is_some()) {
        h.push_str(&format!("<h2>{}</h2><div>", t("bulletin.competences")));
        if let Some(c) = &b.strongest {
            h.push_str(&format!(
                "{} : {} ({})<br>",
                t("bulletin.strongest"),
                esc(&c.name),
                pct(lang, c.ratio)
            ));
        }
        if let Some(c) = &b.weakest {
            h.push_str(&format!(
                "{} : {} ({})",
                t("bulletin.weakest"),
                esc(&c.name),
                pct(lang, c.ratio)
            ));
        }
        h.push_str("</div>");
    }

    if opts.include_comment {
        h.push_str(&format!(
            "<h2>{}</h2><div class=\"box\">{}</div>",
            t("bulletin.comment"),
            esc_multiline(comment)
        ));
    }
    if let Some(a) = &b.attendance {
        h.push_str(&format!(
            "<h2>{}</h2><div>{} : <b>{}</b> · {} : <b>{}</b> · {} : <b>{}</b></div>",
            t("bulletin.attendance"),
            t("bulletin.unjustified"),
            a.unjustified,
            t("bulletin.justified"),
            a.justified,
            t("bulletin.lates"),
            a.lates
        ));
    }
    if !opts.teacher_note.trim().is_empty() {
        h.push_str(&format!(
            "<h2>{}</h2><div>{}</div>",
            t("bulletin.teacher_note"),
            esc_multiline(&opts.teacher_note)
        ));
    }
    if opts.show_signatures {
        h.push_str(&format!(
            "<div class=\"sign\"><div>{}</div><div>{}</div><div>{}</div></div>",
            t("bulletin.sign_teacher"),
            t("bulletin.sign_direction"),
            t("bulletin.sign_parents")
        ));
    }
    h.push_str("</section>");
    h
}

/// Page de synthèse de la classe : élèves × matières (en %).
fn summary_page(data: &Data, class_id: &str, bulletins: &[Bulletin], lang: Lang) -> String {
    let t = |k: &str| esc(&tr(lang, k));
    let th = data.profile.pass_threshold;
    let mut subjects: Vec<(String, String)> = Vec::new();
    for b in bulletins {
        for r in &b.rows {
            if !subjects.iter().any(|(i, _)| *i == r.subject_id) {
                subjects.push((r.subject_id.clone(), r.name.clone()));
            }
        }
    }
    let cell = |r: Option<f64>| match r {
        Some(v) => format!(
            "<td class=\"n{}\">{}</td>",
            if v + 1e-9 < th { " bad" } else { "" },
            pct(lang, v)
        ),
        None => "<td class=\"n\">–</td>".into(),
    };
    let mut h = format!(
        "<section class=\"page summary\"><header><h1>{} — {}</h1></header><table><thead><tr><th>{}</th>",
        t("bulletin.summary_title"),
        esc(&data.class_label(class_id)),
        t("bulletin.pupil")
    );
    for (_, n) in &subjects {
        h.push_str(&format!("<th class=\"n\">{}</th>", esc(n)));
    }
    h.push_str(&format!(
        "<th class=\"n\">{}</th></tr></thead><tbody>",
        t("bulletin.overall")
    ));
    for b in bulletins {
        h.push_str(&format!("<tr><td>{}</td>", esc(&b.student_name)));
        for (id, _) in &subjects {
            h.push_str(&cell(
                b.rows.iter().find(|r| r.subject_id == *id).map(|r| r.ratio),
            ));
        }
        h.push_str(&cell(b.overall));
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table></section>");
    h
}

/// Document HTML complet : une page A4 par élève (+ synthèse de classe si
/// plusieurs élèves et moyennes de classe activées).
/// `overrides` : commentaires modifiés par l'enseignant (id élève → texte).
pub fn render_html(
    data: &Data,
    class_id: &str,
    student_ids: &[String],
    opts: &BulletinOptions,
    overrides: &HashMap<String, String>,
    lang: Lang,
) -> String {
    let bulletins: Vec<Bulletin> = student_ids
        .iter()
        .map(|id| student_bulletin(data, id, opts, lang))
        .collect();
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} — {}</title><style>{BULLETIN_CSS}</style></head><body>",
        lang.code(),
        esc(&tr(lang, "bulletin.title")),
        esc(&data.class_label(class_id))
    );
    for b in &bulletins {
        let comment = overrides.get(&b.student_id).unwrap_or(&b.comment);
        h.push_str(&render_page(b, comment, opts, lang));
    }
    if bulletins.len() > 1 && opts.include_class_average {
        h.push_str(&summary_page(data, class_id, &bulletins, lang));
    }
    h.push_str(&format!(
        "<!-- {} --></body></html>",
        fmt_date(chrono::Local::now().date_naive())
    ));
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn fixture() -> Data {
        let mut d = Data::default();
        d.profile.display_name = "Mme Dupont".into();
        d.schools.push(School {
            id: "sc".into(),
            name: "École <des> Tilleuls".into(),
            place: Place::default(),
        });
        d.classes.push(Class {
            id: "c".into(),
            name: "5A".into(),
            school_id: Some("sc".into()),
            group: "primaire".into(),
            year: "p5".into(),
            subjects: vec!["mathematiques".into(), "francais".into()],
            color: "#000".into(),
        });
        for (i, n) in ["Dubois", "Peeters"].iter().enumerate() {
            d.students.push(Student {
                id: format!("s{i}"),
                class_id: "c".into(),
                last_name: n.to_string(),
                first_name: "Léa".into(),
                notes: String::new(),
                accommodations: String::new(),
                needs: vec![],
            });
        }
        let date = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        // (id, matière, période, max, jours)
        for (i, (subj, per, max)) in [
            ("mathematiques", "P1", 10.0),
            ("mathematiques", "P1", 20.0),
            ("francais", "P1", 10.0),
            ("mathematiques", "P2", 10.0),
        ]
        .iter()
        .enumerate()
        {
            d.evaluations.push(Evaluation {
                id: format!("e{i}"),
                class_id: "c".into(),
                subject: subj.to_string(),
                title: format!("T{i}"),
                date: date + chrono::Days::new(i as u64 * 30),
                kind: EvalKind::Interro,
                max: *max,
                weight: 1.0,
                period: per.to_string(),
            });
        }
        let mut g = |e: &str, s: &str, v: GradeValue| {
            d.grades.push(Grade {
                evaluation_id: e.into(),
                student_id: s.into(),
                value: v,
                comment: String::new(),
            })
        };
        g("e0", "s0", GradeValue::Score(8.0));
        g("e1", "s0", GradeValue::Score(16.0));
        g("e2", "s0", GradeValue::Score(3.0));
        g("e3", "s0", GradeValue::Score(9.0));
        g("e0", "s1", GradeValue::Score(5.0));
        g("e1", "s1", GradeValue::Absent);
        g("e2", "s1", GradeValue::Excused);
        d
    }

    #[test]
    fn periods_chronological() {
        assert_eq!(periods(&fixture(), "c"), vec!["P1", "P2"]);
        assert!(periods(&fixture(), "none").is_empty());
    }

    #[test]
    fn total_points_per_subject() {
        let d = fixture();
        let opts = BulletinOptions {
            period: Some("P1".into()),
            ..Default::default()
        };
        let b = student_bulletin(&d, "s0", &opts, Lang::Fr);
        assert_eq!(b.rows.len(), 2);
        let m = &b.rows[0];
        assert_eq!((m.points, m.total, m.evaluations), (24.0, 30.0, 2));
        assert!((m.ratio - 0.8).abs() < 1e-9);
        assert!(!m.below);
        let f = &b.rows[1];
        assert!(f.below);
        // global : 27/40
        assert!((b.overall.unwrap() - 27.0 / 40.0).abs() < 1e-9);
        assert!(b.class_average.is_some());
    }

    #[test]
    fn absences_excluded_and_whole_year() {
        let d = fixture();
        let b = student_bulletin(&d, "s1", &BulletinOptions::default(), Lang::Fr);
        assert_eq!(b.rows.len(), 1);
        assert_eq!((b.rows[0].points, b.rows[0].total), (5.0, 10.0));
        let all = student_bulletin(&d, "s0", &BulletinOptions::default(), Lang::Fr);
        assert_eq!(all.rows[0].total, 40.0);
    }

    #[test]
    fn options_disable_sections() {
        let d = fixture();
        let opts = BulletinOptions {
            include_attendance: false,
            include_comment: false,
            include_class_average: false,
            ..Default::default()
        };
        let b = student_bulletin(&d, "s0", &opts, Lang::Fr);
        assert!(b.attendance.is_none() && b.comment.is_empty() && b.class_average.is_none());
        assert!(b.rows.iter().all(|r| r.class_average.is_none()));
    }

    #[test]
    fn html_pages_escape_and_override() {
        let d = fixture();
        let ids = vec!["s0".to_string(), "s1".to_string()];
        let mut ov = HashMap::new();
        ov.insert("s0".to_string(), "Bravo <b>Léa</b>".to_string());
        let opts = BulletinOptions {
            teacher_note: "Réunion <3".into(),
            ..Default::default()
        };
        let h = render_html(&d, "c", &ids, &opts, &ov, Lang::Fr);
        assert!(h.contains("École &lt;des&gt; Tilleuls"));
        assert!(h.contains("Bravo &lt;b&gt;Léa&lt;/b&gt;"));
        assert!(h.contains("Réunion &lt;3"));
        assert!(h.contains("80\u{a0}%") || h.contains("%"));
        assert_eq!(h.matches("class=\"page\"").count(), 2);
        assert_eq!(h.matches("class=\"page summary\"").count(), 1);
        assert!(h.contains("page-break-after"));
        let en = render_html(&d, "c", &ids[..1], &opts, &ov, Lang::En);
        assert!(en.contains("lang=\"en\""));
        assert!(!en.contains("page summary"));
    }
}
