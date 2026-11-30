//! Fiche de conseil de classe : tableau A4 paysage par classe et période,
//! réutilisant les calculs existants (bulletin, présences, observations,
//! PIA, élèves à suivre). Colonnes « Avis » et « Décision » à remplir à la main.

use chrono::NaiveDate;

use crate::attendance::{self, Counters};
use crate::behaviour::{self, Counts};
use crate::bulletin::{self, BulletinOptions};
use crate::i18n::{fmt_percent, tr, tr_args, Lang};
use crate::model::{Data, Id};
use crate::pia;
use crate::risk::{self, Level};

/// Ligne d'un élève.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub student_id: Id,
    pub name: String,
    pub overall: Option<f64>,
    pub overall_below: bool,
    /// Matières sous le seuil de réussite.
    pub failing: Vec<String>,
    pub attendance: Counters,
    pub observations: Counts,
    pub has_pia: bool,
    pub risk: Level,
}

/// Synthèse de la classe.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub pupils: usize,
    pub class_average: Option<f64>,
    pub with_failures: usize,
    pub with_pia: usize,
    pub to_follow: usize,
    pub unjustified: u32,
    pub observations: Counts,
}

/// Fiche complète (données prêtes à afficher).
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub class_label: String,
    pub period: Option<String>,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub rows: Vec<Row>,
    pub summary: Summary,
}

/// Construit la fiche d'une classe (`period` : « P1 »…, `None` = année).
pub fn sheet(
    data: &Data,
    class_id: &str,
    period: Option<&str>,
    today: NaiveDate,
    lang: Lang,
) -> Sheet {
    let opts = BulletinOptions {
        period: period.map(str::to_string),
        include_attendance: false,
        include_comment: false,
        include_class_average: true,
        include_competences: false,
        teacher_note: String::new(),
        show_signatures: false,
    };
    let (from, to) = bulletin::attendance_range(data, class_id, period, today);
    let mut rows = Vec::new();
    let mut class_average = None;
    for s in data.students_of(class_id) {
        let b = bulletin::student_bulletin(data, &s.id, &opts, lang);
        class_average = class_average.or(b.class_average);
        rows.push(Row {
            student_id: s.id.clone(),
            name: s.full_name(),
            overall: b.overall,
            overall_below: b.overall_below,
            failing: b
                .rows
                .iter()
                .filter(|r| r.below)
                .map(|r| r.name.clone())
                .collect(),
            attendance: attendance::counters(data, &s.id, from, to),
            observations: behaviour::counts(data, &s.id, from, to),
            has_pia: pia::pia_of(data, &s.id).is_some(),
            risk: risk::assess(data, &s.id, today).level,
        });
    }
    let mut obs = Counts::default();
    for r in &rows {
        obs.positive += r.observations.positive;
        obs.concern += r.observations.concern;
        obs.incident += r.observations.incident;
    }
    let summary = Summary {
        pupils: rows.len(),
        class_average,
        with_failures: rows.iter().filter(|r| !r.failing.is_empty()).count(),
        with_pia: rows.iter().filter(|r| r.has_pia).count(),
        to_follow: rows.iter().filter(|r| r.risk > Level::None).count(),
        unjustified: rows.iter().map(|r| r.attendance.unjustified).sum(),
        observations: obs,
    };
    Sheet {
        class_label: data.class_label(class_id),
        period: period.map(str::to_string),
        from,
        to,
        rows,
        summary,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn fmt_date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

const CSS: &str = "\
*{box-sizing:border-box}body{font-family:Georgia,'Times New Roman',serif;color:#111;margin:0;font-size:10pt}\
.page{padding:10mm 12mm}\
h1{font-size:16pt;margin:0 0 2px}.meta{color:#444;font-size:10pt;margin-bottom:6px}\
.sum{display:flex;flex-wrap:wrap;gap:4px 18px;border:1px solid #888;padding:5px 8px;margin:6px 0 8px;font-size:10pt}\
table{width:100%;border-collapse:collapse}\
th,td{border:1px solid #888;padding:3px 5px;text-align:left;vertical-align:top;font-size:9pt}\
th{background:#eee}td.n,th.n{text-align:center;white-space:nowrap}\
td.bad{color:#a11;font-weight:bold}td.fill{min-width:42mm;height:13mm}\
tr{page-break-inside:avoid}thead{display:table-header-group}\
footer{margin-top:8px;font-size:8pt;color:#555;border-top:1px solid #999;padding-top:3px}\
@media print{@page{size:A4 landscape;margin:8mm}body{-webkit-print-color-adjust:exact;print-color-adjust:exact}}";

/// Document HTML imprimable (A4 paysage) de la fiche.
pub fn render_html(sheet: &Sheet, school_year: &str, teacher: &str, lang: Lang) -> String {
    let t = |k: &str| esc(&tr(lang, k));
    let period = sheet
        .period
        .clone()
        .unwrap_or_else(|| tr(lang, "bulletin.whole_year"));
    let s = &sheet.summary;
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} — {}</title><style>{CSS}</style></head><body><section class=\"page\">",
        lang.code(),
        t("council.title"),
        esc(&sheet.class_label)
    );
    h.push_str(&format!(
        "<h1>{} — {}</h1><div class=\"meta\">{} · {} · {} – {}{}</div>",
        t("council.title"),
        esc(&sheet.class_label),
        esc(school_year),
        esc(&period),
        fmt_date(sheet.from),
        fmt_date(sheet.to),
        if teacher.is_empty() {
            String::new()
        } else {
            format!(" · {}", esc(teacher))
        }
    ));
    let avg = s
        .class_average
        .map(|a| fmt_percent(lang, a))
        .unwrap_or_else(|| "–".into());
    h.push_str(&format!(
        "<div class=\"sum\"><span><b>{}</b> {}</span><span><b>{}</b> {}</span><span><b>{}</b> {}</span><span><b>{}</b> {}</span><span><b>{}</b> {}</span><span><b>{}</b> {}</span><span>{} <b>{}</b> / {} <b>{}</b> / {} <b>{}</b></span></div>",
        s.pupils,
        t("council.sum_pupils"),
        esc(&avg),
        t("council.sum_average"),
        s.with_failures,
        t("council.sum_failures"),
        s.with_pia,
        t("council.sum_pia"),
        s.to_follow,
        t("council.sum_follow"),
        s.unjustified,
        t("council.sum_unjustified"),
        t("council.observations"),
        s.observations.positive,
        t("behaviour.kind.concern"),
        s.observations.concern,
        t("behaviour.kind.incident"),
        s.observations.incident,
    ));
    h.push_str(&format!(
        "<table><thead><tr><th>{}</th><th class=\"n\">{}</th><th>{}</th><th class=\"n\">{}</th><th class=\"n\">{}</th><th class=\"n\">{}</th><th class=\"n\">{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        t("council.pupil"),
        t("council.overall"),
        t("council.failing"),
        t("council.absences"),
        t("council.observations_short"),
        t("council.pia"),
        t("council.risk"),
        t("council.opinion"),
        t("council.decision"),
    ));
    for r in &sheet.rows {
        let overall = r
            .overall
            .map(|o| fmt_percent(lang, o))
            .unwrap_or_else(|| "–".into());
        let failing = if r.failing.is_empty() {
            "–".to_string()
        } else {
            esc(&r.failing.join(", "))
        };
        let abs = tr_args(
            lang,
            "council.absences_cell",
            &[
                ("unjustified", r.attendance.unjustified.to_string()),
                ("justified", r.attendance.justified.to_string()),
            ],
        );
        h.push_str(&format!(
            "<tr><td>{}</td><td class=\"n{}\">{}</td><td>{}</td><td class=\"n{}\">{}</td><td class=\"n\">+{} / {} / {}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"fill\"></td><td class=\"fill\"></td></tr>",
            esc(&r.name),
            if r.overall_below { " bad" } else { "" },
            esc(&overall),
            failing,
            if r.attendance.unjustified >= attendance::WARN_THRESHOLD { " bad" } else { "" },
            esc(&abs),
            r.observations.positive,
            r.observations.concern,
            r.observations.incident,
            t(if r.has_pia { "council.yes" } else { "council.no" }),
            esc(&tr(lang, &r.risk.key())),
        ));
    }
    h.push_str(&format!(
        "</tbody></table><footer>{} · {}</footer></section></body></html>",
        t("council.confidential"),
        fmt_date(chrono::Local::now().date_naive())
    ));
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    #[test]
    fn sheet_and_html_escaped() {
        let mut data = demo_data(Lang::Fr);
        let cid = data.classes[0].id.clone();
        let sid = data.students_of(&cid)[0].id.clone();
        data.students
            .iter_mut()
            .find(|s| s.id == sid)
            .unwrap()
            .last_name = "<Dup&>".into();
        let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        behaviour::add(&mut data, &sid, behaviour::Kind::Incident, None, today).unwrap();
        let sh = sheet(&data, &cid, None, today, Lang::Fr);
        assert_eq!(sh.rows.len(), data.students_of(&cid).len());
        assert_eq!(sh.summary.pupils, sh.rows.len());
        assert!(sh.rows.iter().any(|r| r.observations.incident >= 1));
        let h = render_html(&sh, "2026-2027", "Mme <X>", Lang::Fr);
        assert!(h.contains("&lt;DUP&amp;&gt;"));
        assert!(h.contains("Mme &lt;X&gt;"));
        assert!(h.contains("landscape"));
        assert!(!h.contains("<Dup"));
        assert_eq!(h.matches("class=\"fill\"").count(), sh.rows.len() * 2);
    }
}
