//! Plan individuel d'apprentissage (PIA) et aménagements raisonnables :
//! constats, objectifs avec échéances et suivi, aménagements, partenaires
//! (CPMS / CLB / Kaleido, logopède…), dates de réunion et document
//! imprimable pour le conseil de classe et les parents.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};
use crate::learning::LearningNeed;
use crate::model::{new_id, Data, Id};

/// Avancement d'un objectif.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GoalStatus {
    #[default]
    Planned,
    InProgress,
    Reached,
    Dropped,
}

/// Un objectif du PIA.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub text: String,
    #[serde(default)]
    pub due: Option<NaiveDate>,
    #[serde(default)]
    pub status: GoalStatus,
    /// Observations de suivi.
    #[serde(default)]
    pub notes: String,
}

/// Le PIA d'un élève (un par élève et par année scolaire).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pia {
    pub id: Id,
    pub student_id: Id,
    pub created: NaiveDate,
    /// Prochaine réunion d'évaluation du PIA.
    #[serde(default)]
    pub review: Option<NaiveDate>,
    #[serde(default)]
    pub strengths: String,
    #[serde(default)]
    pub difficulties: String,
    #[serde(default)]
    pub goals: Vec<Goal>,
    /// Aménagements raisonnables retenus.
    #[serde(default)]
    pub accommodations: Vec<String>,
    /// Partenaires (CPMS/CLB, logopède, parents…).
    #[serde(default)]
    pub partners: String,
    #[serde(default)]
    pub notes: String,
}

impl GoalStatus {
    pub const ALL: [GoalStatus; 4] = [
        GoalStatus::Planned,
        GoalStatus::InProgress,
        GoalStatus::Reached,
        GoalStatus::Dropped,
    ];
    pub fn id(self) -> &'static str {
        match self {
            GoalStatus::Planned => "planned",
            GoalStatus::InProgress => "in_progress",
            GoalStatus::Reached => "reached",
            GoalStatus::Dropped => "dropped",
        }
    }
    pub fn key(self) -> String {
        format!("pia.status.{}", self.id())
    }
    /// Statut suivant (rotation : prévu, en cours, atteint, abandonné).
    pub fn next(self) -> GoalStatus {
        match self {
            GoalStatus::Planned => GoalStatus::InProgress,
            GoalStatus::InProgress => GoalStatus::Reached,
            GoalStatus::Reached => GoalStatus::Dropped,
            GoalStatus::Dropped => GoalStatus::Planned,
        }
    }
}

/// Clés des aménagements suggérés pour chaque besoin (`pia.sugg.<clé>`).
fn suggestion_keys(need: LearningNeed) -> &'static [&'static str] {
    match need {
        LearningNeed::Dyslexia => &["dys_font", "extra_time", "read_aloud", "no_spelling"],
        LearningNeed::Dyscalculia => &["calculator", "tables", "steps"],
        LearningNeed::Dyspraxia => &["laptop", "handouts", "extra_time", "answer_space"],
        LearningNeed::ColorBlindness => &["no_color_only", "color_safe"],
        LearningNeed::LowVision => &["enlarge", "front_seat", "digital"],
        LearningNeed::Adhd => &["front_seat", "split_instructions", "breaks", "quiet_seat"],
        LearningNeed::Autism => &["announce_plan", "explicit", "quiet_corner"],
        LearningNeed::HearingImpairment => &["face_pupil", "write_instructions", "subtitles"],
        LearningNeed::Allophone => &["pictograms", "glossary", "extra_time", "peer_tutor"],
        LearningNeed::HighPotential => &["enrichment", "autonomy", "compact"],
    }
}

/// Aménagements raisonnables concrets suggérés pour un besoin (localisés).
pub fn suggested_accommodations(need: LearningNeed, lang: Lang) -> Vec<String> {
    suggestion_keys(need)
        .iter()
        .map(|k| tr(lang, &format!("pia.sugg.{k}")))
        .collect()
}

/// Suggestions pour un ensemble de besoins, sans doublon.
pub fn suggestions_for(needs: &[LearningNeed], lang: Lang) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for n in needs {
        for s in suggested_accommodations(*n, lang) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

/// PIA le plus récent d'un élève.
pub fn pia_of<'a>(data: &'a Data, student_id: &str) -> Option<&'a Pia> {
    data.pias
        .iter()
        .filter(|p| p.student_id == student_id)
        .max_by_key(|p| p.created)
}

/// Crée (et enregistre) un PIA prérempli d'après les besoins déclarés.
/// Renvoie son identifiant, ou `None` si l'élève n'existe pas.
pub fn create_for(data: &mut Data, student_id: &str, today: NaiveDate, lang: Lang) -> Option<Id> {
    let st = data.student(student_id)?;
    let difficulties = st
        .needs
        .iter()
        .map(|n| format!("- {}", tr(lang, &n.key())))
        .collect::<Vec<_>>()
        .join("\n");
    let mut accommodations = suggestions_for(&st.needs, lang);
    for line in st.accommodations.lines() {
        let l = line.trim();
        if !l.is_empty() && !accommodations.iter().any(|a| a == l) {
            accommodations.push(l.to_string());
        }
    }
    let id = new_id();
    data.pias.push(Pia {
        id: id.clone(),
        student_id: student_id.to_string(),
        created: today,
        review: None,
        strengths: String::new(),
        difficulties,
        goals: vec![],
        accommodations,
        partners: String::new(),
        notes: String::new(),
    });
    Some(id)
}

/// Ajoute un objectif (texte non vide) ; renvoie `true` si ajouté.
pub fn add_goal(pia: &mut Pia, text: &str, due: Option<NaiveDate>) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    pia.goals.push(Goal {
        text: text.to_string(),
        due,
        status: GoalStatus::Planned,
        notes: String::new(),
    });
    true
}

/// Change le statut d'un objectif.
pub fn set_goal_status(pia: &mut Pia, index: usize, status: GoalStatus) {
    if let Some(g) = pia.goals.get_mut(index) {
        g.status = status;
    }
}

/// Ajoute un aménagement (sans doublon) ; renvoie `true` si ajouté.
pub fn add_accommodation(pia: &mut Pia, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || pia.accommodations.iter().any(|a| a == text) {
        return false;
    }
    pia.accommodations.push(text.to_string());
    true
}

/// (objectifs atteints, objectifs retenus) ; les objectifs abandonnés ne comptent pas.
pub fn progress(pia: &Pia) -> (usize, usize) {
    let total = pia
        .goals
        .iter()
        .filter(|g| g.status != GoalStatus::Dropped)
        .count();
    let reached = pia
        .goals
        .iter()
        .filter(|g| g.status == GoalStatus::Reached)
        .count();
    (reached, total)
}

/// Objectifs échus et non atteints.
pub fn overdue_goals(pia: &Pia, today: NaiveDate) -> Vec<&Goal> {
    pia.goals
        .iter()
        .filter(|g| {
            matches!(g.status, GoalStatus::Planned | GoalStatus::InProgress)
                && g.due.is_some_and(|d| d < today)
        })
        .collect()
}

/// PIA dont la réunion d'évaluation a lieu dans `days` jours au plus (ou est passée).
pub fn due_reviews(data: &Data, today: NaiveDate, days: i64) -> Vec<&Pia> {
    let limit = today + chrono::Duration::days(days);
    let mut v: Vec<&Pia> = data
        .pias
        .iter()
        .filter(|p| p.review.is_some_and(|r| r <= limit))
        .collect();
    v.sort_by_key(|p| p.review);
    v
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn para(s: &str) -> String {
    esc(s).replace('\n', "<br>")
}

fn date_str(d: Option<NaiveDate>) -> String {
    d.map(|d| d.format("%d/%m/%Y").to_string())
        .unwrap_or_else(|| "…".into())
}

/// Document imprimable (HTML autonome) du PIA.
pub fn html(data: &Data, pia: &Pia, lang: Lang) -> String {
    let t = |k: &str| tr(lang, &format!("pia.doc.{k}"));
    let st = data.student(&pia.student_id);
    let name = st.map(|s| s.full_name()).unwrap_or_default();
    let class = st.and_then(|s| data.class(&s.class_id));
    let school = class
        .and_then(|c| c.school_id.as_deref())
        .and_then(|id| data.school(id))
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let needs = st
        .map(|s| {
            s.needs
                .iter()
                .map(|n| tr(lang, &n.key()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let mut h = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{} – {}</title><style>body{{font-family:system-ui,sans-serif;margin:24px;color:#111}}h1{{margin:0 0 4px}}h2{{font-size:15px;margin:18px 0 6px;border-bottom:1px solid #999}}table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #888;padding:5px 8px;text-align:left;vertical-align:top}}th{{background:#eee}}.meta td{{border:none;padding:2px 12px 2px 0}}.sign{{display:flex;gap:12px;margin-top:24px}}.sign div{{flex:1;border:1px solid #888;height:90px;padding:6px;font-size:12px}}@media print{{body{{margin:12mm}}}}</style></head><body>",
        lang.code(),
        esc(&t("title")),
        esc(&name)
    );
    h.push_str(&format!("<h1>{}</h1>", esc(&t("title"))));
    h.push_str(&format!(
        "<table class=\"meta\"><tr><td><b>{}</b></td><td>{}</td><td><b>{}</b></td><td>{}</td></tr><tr><td><b>{}</b></td><td>{}</td><td><b>{}</b></td><td>{}</td></tr><tr><td><b>{}</b></td><td>{}</td><td><b>{}</b></td><td>{}</td></tr></table>",
        esc(&t("pupil")), esc(&name),
        esc(&t("class")), esc(&class.map(|c| c.name.clone()).unwrap_or_default()),
        esc(&t("school")), esc(&school),
        esc(&t("year")), esc(&class.map(|c| c.year.clone()).unwrap_or_default()),
        esc(&t("created")), date_str(Some(pia.created)),
        esc(&t("review")), date_str(pia.review),
    ));
    let sec = |h: &mut String, title: &str, body: String| {
        h.push_str(&format!("<h2>{}</h2><p>{}</p>", esc(title), body));
    };
    sec(&mut h, &t("needs"), esc(&needs));
    sec(&mut h, &t("strengths"), para(&pia.strengths));
    sec(&mut h, &t("difficulties"), para(&pia.difficulties));
    h.push_str(&format!(
        "<h2>{}</h2><table><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        esc(&t("goals")), esc(&t("objective")), esc(&t("due")), esc(&t("status")), esc(&t("observations"))
    ));
    for g in &pia.goals {
        h.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&g.text),
            date_str(g.due),
            esc(&tr(lang, &g.status.key())),
            para(&g.notes)
        ));
    }
    h.push_str("</tbody></table>");
    h.push_str(&format!("<h2>{}</h2><ul>", esc(&t("accommodations"))));
    for a in &pia.accommodations {
        h.push_str(&format!("<li>{}</li>", esc(a)));
    }
    h.push_str("</ul>");
    sec(&mut h, &t("partners"), para(&pia.partners));
    if !pia.notes.trim().is_empty() {
        sec(&mut h, &t("notes"), para(&pia.notes));
    }
    h.push_str("<div class=\"sign\">");
    for k in [
        "sign_teacher",
        "sign_parents",
        "sign_cpms",
        "sign_direction",
    ] {
        h.push_str(&format!("<div>{}</div>", esc(&t(k))));
    }
    h.push_str("</div></body></html>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    #[test]
    fn suggestions_localized() {
        for lang in Lang::ALL {
            for n in LearningNeed::ALL {
                let s = suggested_accommodations(n, lang);
                assert!(s.len() >= 2, "{n:?}");
                assert!(s.iter().all(|x| !x.starts_with("pia.")), "{n:?} {lang:?}");
            }
        }
    }

    #[test]
    fn create_and_progress() {
        let mut data = demo_data(Lang::Fr);
        data.pias.clear(); // la démo contient déjà un PIA
        let sid = data.students[0].id.clone();
        data.students[0].needs = vec![LearningNeed::Dyslexia, LearningNeed::Adhd];
        assert!(pia_of(&data, &sid).is_none());
        let id = create_for(&mut data, &sid, d(11, 1), Lang::Fr).unwrap();
        let p = pia_of(&data, &sid).unwrap();
        assert_eq!(p.id, id);
        assert!(p.accommodations.len() >= 5);
        assert!(p.difficulties.contains("- "));
        let p = data.pias.iter_mut().find(|p| p.id == id).unwrap();
        assert!(!add_goal(p, "  ", None));
        assert!(add_goal(p, "Lire 10 min", Some(d(11, 10))));
        assert!(add_goal(p, "Écrire", None));
        assert_eq!(progress(p), (0, 2));
        assert_eq!(overdue_goals(p, d(11, 29)).len(), 1);
        set_goal_status(p, 0, GoalStatus::Reached);
        assert_eq!(progress(p), (1, 2));
        assert!(overdue_goals(p, d(11, 29)).is_empty());
        assert!(!add_accommodation(p, &p.accommodations[0].clone()));
        assert_eq!(GoalStatus::Dropped.next(), GoalStatus::Planned);
    }

    #[test]
    fn reviews_and_html() {
        let mut data = demo_data(Lang::Fr);
        data.pias.clear(); // la démo contient déjà un PIA
        let sid = data.students[0].id.clone();
        data.students[0].last_name = "<b>X</b>".into();
        let id = create_for(&mut data, &sid, d(10, 1), Lang::Fr).unwrap();
        data.pias[0].review = Some(d(12, 3));
        assert_eq!(due_reviews(&data, d(11, 29), 7).len(), 1);
        assert!(due_reviews(&data, d(11, 1), 7).is_empty());
        assert_eq!(due_reviews(&data, d(12, 20), 7).len(), 1);
        for lang in Lang::ALL {
            let h = html(&data, &data.pias[0], lang);
            assert!(h.contains("&lt;B&gt;X"));
            assert!(!h.contains("<B>X"));
            assert!(!h.contains("pia.doc."));
        }
        let _ = id;
    }
}
