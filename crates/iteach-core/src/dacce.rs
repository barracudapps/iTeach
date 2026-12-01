//! Synthèse par élève « Préparer le DAccE » : regroupe ce que l'enseignant a
//! déjà noté dans iTeach (PIA, observations, présences, résultats) en blocs de
//! texte à recopier dans l'application officielle, ou à imprimer.
//!
//! Sources (consultées lors de la conception) :
//! - décret de la Communauté française du 31 mars 2022 portant création du
//!   Dossier d'accompagnement de l'élève : quatre volets (« administratif »,
//!   « parcours scolaire », « suivi de l'élève », « procédures ») ; les deux
//!   premiers sont préchargés par l'administration ;
//! - fiche officielle DAccE (Pacte pour un enseignement d'excellence, 25/04/2023) :
//!   l'équipe éducative n'encode que les élèves aux difficultés persistantes,
//!   sous forme de « bilan de synthèse » (au maximum trois par an), avec des
//!   observations et des actions-types ; le DAccE ne reprend ni les points ni
//!   les sanctions disciplinaires ;
//! - le PIA reste un outil distinct du DAccE.
//!
//! Les intitulés exacts de l'application web officielle (sans API publique) n'ont
//! pas pu être vérifiés : les rubriques ci-dessous sont des titres NEUTRES qui
//! aident à recopier l'information, pas une reproduction des écrans officiels.
//!
//! Confidentialité : seules des mesures pédagogiques sont reprises. Tout texte
//! qui évoque un diagnostic ou un état de santé (`substitute::CONDITION_STEMS`)
//! est écarté, comme pour le dossier de remplacement. Les notes libres
//! d'observation ne sont reprises que si l'enseignant le demande, et les
//! points ni les sanctions ne sont repris tels quels.

use chrono::NaiveDate;

use crate::attendance;
use crate::behaviour::{self, Kind};
use crate::i18n::{fmt_percent, tr, tr_args, Lang};
use crate::model::Data;
use crate::pia;
use crate::stats;
use crate::substitute::names_condition;

/// Rubriques de la synthèse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    /// Difficultés constatées et atouts (PIA, sans diagnostic).
    Needs,
    /// Aménagements raisonnables mis en place.
    Accommodations,
    /// Objectifs et actions d'accompagnement (objectifs du PIA).
    Actions,
    /// Observations de comportement agrégées.
    Observations,
    /// Présences et retards.
    Attendance,
    /// Résultats et tendance.
    Results,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::Needs,
        Section::Accommodations,
        Section::Actions,
        Section::Observations,
        Section::Attendance,
        Section::Results,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Section::Needs => "needs",
            Section::Accommodations => "accommodations",
            Section::Actions => "actions",
            Section::Observations => "observations",
            Section::Attendance => "attendance",
            Section::Results => "results",
        }
    }
    /// Clé de traduction du titre.
    pub fn key(self) -> String {
        format!("dacce.sec.{}", self.id())
    }
}

/// Réglages de la synthèse.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub sections: Vec<Section>,
    /// Reprendre les notes libres des observations (hors mention d'un diagnostic).
    pub include_notes: bool,
}

impl Options {
    /// Année scolaire en cours, sans notes libres ni résultats chiffrés :
    /// le DAccE ne reprend pas les points (décret du 31 mars 2022), la
    /// rubrique « Résultats » reste disponible pour le conseil ou le CPMS.
    pub fn new(today: NaiveDate) -> Options {
        Options {
            from: attendance::school_year_start(today),
            to: today,
            sections: Section::ALL
                .into_iter()
                .filter(|s| *s != Section::Results)
                .collect(),
            include_notes: false,
        }
    }
}

/// Une rubrique rédigée.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub section: Section,
    pub title: String,
    pub lines: Vec<String>,
}

impl Block {
    /// Texte à copier : titre puis une ligne par élément.
    pub fn text(&self) -> String {
        let mut s = self.title.clone();
        for l in &self.lines {
            s.push('\n');
            s.push_str(l);
        }
        s
    }
}

/// Synthèse complète d'un élève.
#[derive(Clone, Debug, PartialEq)]
pub struct Synthesis {
    pub student_name: String,
    pub class_label: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub blocks: Vec<Block>,
}

impl Synthesis {
    /// Toutes les rubriques, séparées par une ligne vide.
    pub fn text(&self) -> String {
        self.blocks
            .iter()
            .map(Block::text)
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

fn fmt_date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Lignes d'un texte libre, sans puce, sans ligne qui évoque un diagnostic.
fn clean_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim().trim_start_matches(['-', '•', '*']).trim())
        .filter(|l| !l.is_empty() && !names_condition(l))
        .map(str::to_string)
        .collect()
}

fn bullet(s: &str) -> String {
    format!("- {s}")
}

fn none(lang: Lang) -> Vec<String> {
    vec![tr(lang, "dacce.none")]
}

fn or_none(lines: Vec<String>, lang: Lang) -> Vec<String> {
    if lines.is_empty() {
        none(lang)
    } else {
        lines
    }
}

fn needs_lines(data: &Data, student_id: &str, lang: Lang) -> Vec<String> {
    let mut out = vec![];
    if let Some(p) = pia::pia_of(data, student_id) {
        let diff = clean_lines(&p.difficulties);
        if !diff.is_empty() {
            out.push(format!("{} :", tr(lang, "dacce.difficulties")));
            out.extend(diff.iter().map(|l| bullet(l)));
        }
        let str_ = clean_lines(&p.strengths);
        if !str_.is_empty() {
            out.push(format!("{} :", tr(lang, "dacce.strengths")));
            out.extend(str_.iter().map(|l| bullet(l)));
        }
    }
    or_none(out, lang)
}

fn accommodation_lines(data: &Data, student_id: &str, lang: Lang) -> Vec<String> {
    let lines = pia::pia_of(data, student_id)
        .map(|p| {
            p.accommodations
                .iter()
                .flat_map(|a| clean_lines(a))
                .map(|l| bullet(&l))
                .collect()
        })
        .unwrap_or_default();
    or_none(lines, lang)
}

fn action_lines(data: &Data, student_id: &str, lang: Lang) -> Vec<String> {
    let mut out = vec![];
    if let Some(p) = pia::pia_of(data, student_id) {
        for g in &p.goals {
            if names_condition(&g.text) || g.text.trim().is_empty() {
                continue;
            }
            let mut l = format!("- {} ({}", g.text.trim(), tr(lang, &g.status.key()));
            if let Some(d) = g.due {
                l.push_str(&format!(", {} {}", tr(lang, "dacce.due"), fmt_date(d)));
            }
            l.push(')');
            out.push(l);
            for n in clean_lines(&g.notes) {
                out.push(format!("  {n}"));
            }
        }
        if let Some(r) = p.review {
            out.push(tr_args(lang, "dacce.review", &[("date", fmt_date(r))]));
        }
    }
    or_none(out, lang)
}

fn observation_lines(data: &Data, student_id: &str, o: &Options, lang: Lang) -> Vec<String> {
    let c = behaviour::counts(data, student_id, o.from, o.to);
    if c.total() == 0 {
        return none(lang);
    }
    let mut out = vec![tr_args(
        lang,
        "dacce.obs_counts",
        &[
            ("positive", c.positive.to_string()),
            ("concern", c.negative().to_string()),
        ],
    )];
    let tags = behaviour::tag_counts(data, student_id, o.from, o.to);
    let label = |kind: Kind| -> Vec<String> {
        kind.tags()
            .iter()
            .filter(|t| **t != "other" && **t != behaviour::BULLYING)
            .filter_map(|t| {
                let n = *tags.get(*t)?;
                let l = tr(lang, &behaviour::tag_key(t));
                (!names_condition(&l)).then(|| format!("{l} ({n})"))
            })
            .collect()
    };
    // Une étiquette (ex. « téléphone ») peut apparaître dans deux natures :
    // on la liste une seule fois.
    let mut seen: Vec<String> = vec![];
    for (kind, key) in [
        (Kind::Positive, "dacce.obs_positive"),
        (Kind::Concern, "dacce.obs_attention"),
        (Kind::Incident, "dacce.obs_attention"),
    ] {
        let items: Vec<String> = label(kind)
            .into_iter()
            .filter(|l| !seen.contains(l))
            .collect();
        if !items.is_empty() {
            seen.extend(items.iter().cloned());
            out.push(format!("{} : {}", tr(lang, key), items.join(", ")));
        }
    }
    if o.include_notes {
        let mut obs: Vec<_> = behaviour::of_student(data, student_id)
            .into_iter()
            .filter(|ob| ob.date >= o.from && ob.date <= o.to)
            .collect();
        obs.sort_by_key(|ob| ob.date);
        for ob in obs {
            // Soupçon de harcèlement : jamais recopié dans une synthèse.
            if ob.tags.iter().any(|t| t == behaviour::BULLYING) {
                continue;
            }
            for text in [&ob.note, &ob.follow_up] {
                let t = text.trim();
                if !t.is_empty() && !names_condition(t) {
                    out.push(format!(
                        "- {} ({}) : {t}",
                        fmt_date(ob.date),
                        tr(lang, &ob.kind.key())
                    ));
                }
            }
        }
    }
    out
}

fn attendance_lines(data: &Data, student_id: &str, o: &Options, lang: Lang) -> Vec<String> {
    let c = attendance::counters(data, student_id, o.from, o.to);
    vec![tr_args(
        lang,
        "dacce.attendance_line",
        &[
            ("unjustified", c.unjustified.to_string()),
            ("justified", c.justified.to_string()),
            ("lates", c.lates.to_string()),
        ],
    )]
}

fn result_lines(data: &Data, student_id: &str, o: &Options, lang: Lang) -> Vec<String> {
    let Some(st) = data.student(student_id) else {
        return none(lang);
    };
    let mut evals: Vec<_> = data
        .evaluations_of(&st.class_id)
        .into_iter()
        .filter(|e| e.date >= o.from && e.date <= o.to)
        .filter_map(|e| stats::grade_ratio(data, e, student_id).map(|r| (e, r)))
        .collect();
    if evals.is_empty() {
        return none(lang);
    }
    evals.sort_by_key(|(e, _)| e.date);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let all: Vec<f64> = evals.iter().map(|(_, r)| *r).collect();
    let th = data.profile.pass_threshold;
    let mut out = vec![tr_args(
        lang,
        "dacce.res_overall",
        &[
            ("avg", fmt_percent(lang, mean(&all))),
            ("n", all.len().to_string()),
        ],
    )];
    // Matières : moyenne des évaluations de la période ; repère « à consolider ».
    let mut subjects: Vec<&str> = vec![];
    for (e, _) in &evals {
        if !subjects.contains(&e.subject.as_str()) {
            subjects.push(&e.subject);
        }
    }
    for s in subjects {
        let v: Vec<f64> = evals
            .iter()
            .filter(|(e, _)| e.subject == s)
            .map(|(_, r)| *r)
            .collect();
        let avg = mean(&v);
        let mut l = format!(
            "- {} : {}",
            data.subject_name(s, lang),
            fmt_percent(lang, avg)
        );
        if avg < th {
            l.push_str(&format!(" ({})", tr(lang, "dacce.res_to_consolidate")));
        }
        out.push(l);
    }
    if all.len() >= 4 {
        let (a, b) = all.split_at(all.len() / 2);
        let d = mean(b) - mean(a);
        let key = if d >= 0.05 {
            "dacce.res_up"
        } else if d <= -0.05 {
            "dacce.res_down"
        } else {
            "dacce.res_stable"
        };
        out.push(tr(lang, key));
    }
    out
}

/// Construit la synthèse d'un élève (`None` si l'élève n'existe pas).
pub fn build(data: &Data, student_id: &str, opts: &Options, lang: Lang) -> Option<Synthesis> {
    let st = data.student(student_id)?;
    let blocks = Section::ALL
        .into_iter()
        .filter(|s| opts.sections.contains(s))
        .map(|section| {
            let lines = match section {
                Section::Needs => needs_lines(data, student_id, lang),
                Section::Accommodations => accommodation_lines(data, student_id, lang),
                Section::Actions => action_lines(data, student_id, lang),
                Section::Observations => observation_lines(data, student_id, opts, lang),
                Section::Attendance => attendance_lines(data, student_id, opts, lang),
                Section::Results => result_lines(data, student_id, opts, lang),
            };
            Block {
                section,
                title: tr(lang, &section.key()),
                lines,
            }
        })
        .collect();
    Some(Synthesis {
        student_name: st.full_name(),
        class_label: data.class_label(&st.class_id),
        from: opts.from,
        to: opts.to,
        blocks,
    })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CSS: &str = "@page{size:A4;margin:15mm 15mm 20mm}\
body{font-family:system-ui,'Segoe UI',Arial,sans-serif;color:#111;line-height:1.4;font-size:10.5pt;padding-bottom:14mm}\
h1{font-size:18pt;margin:0 0 2mm}h2{font-size:12.5pt;margin:6mm 0 1mm;border-bottom:1px solid #333}\
.meta{color:#444;margin-bottom:3mm}p{margin:0 0 1mm}section{break-inside:avoid}\
.help{color:#555;font-size:9pt}\
.conf{position:fixed;bottom:0;left:0;right:0;text-align:center;font-size:9pt;font-weight:700;color:#7a1010;border-top:1px solid #7a1010;padding-top:1.5mm;background:#fff}";

/// Document HTML A4 imprimable, entièrement échappé, avec la mention de confidentialité.
pub fn render_html(s: &Synthesis, lang: Lang) -> String {
    let title = tr(lang, "dacce.doc_title");
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>{CSS}</style></head><body>",
        lang.code(),
        esc(&title)
    );
    h.push_str(&format!(
        "<h1>{} — {}</h1><div class=\"meta\">{} · {} – {}</div><p class=\"help\">{}</p>",
        esc(&title),
        esc(&s.student_name),
        esc(&s.class_label),
        fmt_date(s.from),
        fmt_date(s.to),
        esc(&tr(lang, "dacce.print_help"))
    ));
    for b in &s.blocks {
        h.push_str(&format!("<section><h2>{}</h2>", esc(&b.title)));
        for l in &b.lines {
            h.push_str(&format!("<p>{}</p>", esc(l)));
        }
        h.push_str("</section>");
    }
    h.push_str(&format!(
        "<div class=\"conf\">{}</div></body></html>",
        esc(&tr(lang, "dacce.confidential"))
    ));
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::learning::LearningNeed;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn setup() -> (Data, String, NaiveDate) {
        let mut data = demo_data(Lang::Fr);
        let cid = data.classes[0].id.clone();
        let sid = data.students_of(&cid)[0].id.clone();
        let today = d(2026, 11, 26);
        data.students
            .iter_mut()
            .find(|s| s.id == sid)
            .unwrap()
            .needs = vec![LearningNeed::Dyslexia, LearningNeed::Adhd];
        pia::create_for(&mut data, &sid, today, Lang::Fr).unwrap();
        (data, sid, today)
    }

    #[test]
    fn diagnosis_never_appears() {
        let (mut data, sid, today) = setup();
        {
            let p = data.pias.iter_mut().find(|p| p.student_id == sid).unwrap();
            p.strengths = "Curieux\nTDAH bien géré".into();
            p.difficulties = "- Dyslexie\n- Lecture lente des consignes".into();
            p.accommodations = vec![
                "Dyslexie : police agrandie".into(),
                "Temps supplémentaire".into(),
            ];
            pia::add_goal(p, "Suivi logopède hebdomadaire", None);
            pia::add_goal(p, "Lire dix minutes par jour", None);
        }
        let syn = build(&data, &sid, &Options::new(today), Lang::Fr).unwrap();
        let all = format!("{}{}", syn.text(), render_html(&syn, Lang::Fr)).to_lowercase();
        for bad in ["dyslex", "tdah", "adhd", "logop", "diagnos"] {
            assert!(!all.contains(bad), "« {bad} » ne doit pas apparaître");
        }
        assert!(all.contains("lecture lente des consignes"));
        assert!(all.contains("temps supplémentaire"));
        assert!(all.contains("lire dix minutes"));
        assert!(all.contains("curieux"));
    }

    #[test]
    fn notes_only_when_ticked_and_without_condition() {
        let (mut data, sid, today) = setup();
        let oid = behaviour::add(&mut data, &sid, Kind::Concern, Some("late"), today).unwrap();
        let o = data.observations.iter_mut().find(|o| o.id == oid).unwrap();
        o.note = "Arrive souvent en retard le lundi".into();
        o.follow_up = "Crise d'asthme signalée".into();
        let mut opts = Options::new(today);
        let off = build(&data, &sid, &opts, Lang::Fr).unwrap().text();
        assert!(!off.contains("retard le lundi"));
        opts.include_notes = true;
        let on = build(&data, &sid, &opts, Lang::Fr).unwrap().text();
        assert!(on.contains("retard le lundi"));
        assert!(!on.to_lowercase().contains("asthm"));
    }

    #[test]
    fn bullying_suspicion_never_copied() {
        let (mut data, sid, today) = setup();
        let oid = behaviour::add(
            &mut data,
            &sid,
            Kind::Incident,
            Some(behaviour::BULLYING),
            today,
        )
        .unwrap();
        data.observations
            .iter_mut()
            .find(|o| o.id == oid)
            .unwrap()
            .note = "Moqueries dans la cour".into();
        let mut opts = Options::new(today);
        opts.include_notes = true;
        let t = build(&data, &sid, &opts, Lang::Fr).unwrap().text();
        assert!(!t.contains("Moqueries"));
        assert!(!t.contains(&tr(Lang::Fr, &behaviour::tag_key(behaviour::BULLYING))));
    }

    #[test]
    fn sections_selection_and_html() {
        let (mut data, sid, today) = setup();
        data.students
            .iter_mut()
            .find(|s| s.id == sid)
            .unwrap()
            .last_name = "<Dup&>".into();
        let mut opts = Options::new(today);
        opts.sections = vec![Section::Attendance, Section::Results];
        let syn = build(&data, &sid, &opts, Lang::Fr).unwrap();
        assert_eq!(syn.blocks.len(), 2);
        let h = render_html(&syn, Lang::Fr);
        assert!(h.contains(&esc(&tr(Lang::Fr, "dacce.confidential"))));
        assert!(h.contains("&lt;DUP&amp;&gt;") || h.contains("&lt;Dup&amp;&gt;"));
        assert!(!h.contains("<Dup"));
        assert!(build(&data, "nope", &opts, Lang::Fr).is_none());
    }

    #[test]
    fn all_languages_render() {
        let (data, sid, today) = setup();
        for lang in Lang::ALL {
            let mut opts = Options::new(today);
            assert!(!opts.sections.contains(&Section::Results));
            opts.sections = Section::ALL.to_vec();
            let syn = build(&data, &sid, &opts, lang).unwrap();
            assert_eq!(syn.blocks.len(), Section::ALL.len());
            assert!(!syn.text().contains("dacce."));
        }
    }
}
