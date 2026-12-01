//! Grilles d'évaluation critériées : critères pondérés, niveaux de
//! maîtrise avec descripteurs, calcul de la note et grille imprimable.

use serde::{Deserialize, Serialize};

use crate::i18n::{fmt_number, tr, tr_args, Lang};
use crate::model::{Data, GradeValue, Id};

/// Un niveau de maîtrise d'un critère (ex. « Acquis — 3 pts »).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub label: String,
    #[serde(default)]
    pub descriptor: String,
    pub points: f64,
}

/// Un critère de la grille.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Criterion {
    pub name: String,
    /// Pondération relative (1.0 par défaut).
    #[serde(default = "one")]
    pub weight: f64,
    pub levels: Vec<Level>,
}

fn one() -> f64 {
    1.0
}

/// Une grille, réutilisable pour plusieurs évaluations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rubric {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub subject: Option<String>,
    pub criteria: Vec<Criterion>,
    /// Évaluations corrigées avec cette grille.
    #[serde(default)]
    pub evaluation_ids: Vec<Id>,
}

/// Niveaux choisis pour un élève à une évaluation (un par critère).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub rubric_id: Id,
    pub evaluation_id: Id,
    pub student_id: Id,
    /// Index du niveau retenu pour chaque critère (None = non évalué).
    pub choices: Vec<Option<usize>>,
}

/// Pas d'arrondi des notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Au demi-point (0,5), comme l'encodage habituel.
    Half,
    /// Au dixième (0,1).
    Tenth,
}

impl Step {
    pub fn value(self) -> f64 {
        match self {
            Step::Half => 0.5,
            Step::Tenth => 0.1,
        }
    }
}

/// Arrondi « commercial » (0,25 → 0,5 avec un pas de 0,5), comme `fmt_number`.
pub fn round_to(v: f64, step: Step) -> f64 {
    let s = step.value();
    let r = ((v / s) + 1e-9).round() * s;
    (r * 1000.0).round() / 1000.0
}

impl Level {
    fn new(label: String, points: f64) -> Level {
        Level {
            label,
            descriptor: String::new(),
            points,
        }
    }
}

impl Criterion {
    /// Points maximaux du critère (pondération × meilleur niveau).
    pub fn max_points(&self) -> f64 {
        let best = self.levels.iter().map(|l| l.points).fold(0.0_f64, f64::max);
        self.weight * best
    }
}

impl Rubric {
    /// Une grille vide (un critère à quatre niveaux 0–3).
    pub fn blank(lang: Lang) -> Rubric {
        Rubric {
            id: crate::model::new_id(),
            title: String::new(),
            subject: None,
            criteria: vec![blank_criterion(lang, "")],
            evaluation_ids: vec![],
        }
    }

    /// Somme des points maximaux (pondération × meilleur niveau).
    pub fn max_points(&self) -> f64 {
        self.criteria.iter().map(Criterion::max_points).sum()
    }

    /// Nombre de critères évaluables (au moins un niveau).
    fn rated_count(&self) -> usize {
        self.criteria
            .iter()
            .filter(|c| !c.levels.is_empty())
            .count()
    }

    /// (critères évalués, critères à évaluer).
    pub fn progress(&self, choices: &[Option<usize>]) -> (usize, usize) {
        let done = self
            .criteria
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                choices
                    .get(*i)
                    .copied()
                    .flatten()
                    .is_some_and(|l| l < c.levels.len())
            })
            .count();
        (done, self.rated_count())
    }

    /// Points bruts (/ `max_points`). Choix **partiel** → `None` : une note
    /// n'a de sens que lorsque tous les critères sont évalués (voir
    /// `progress` pour afficher l'avancement).
    pub fn score_of(&self, choices: &[Option<usize>]) -> Option<f64> {
        let (done, total) = self.progress(choices);
        if total == 0 || done < total {
            return None;
        }
        Some(
            self.criteria
                .iter()
                .enumerate()
                .filter_map(|(i, c)| {
                    let l = choices.get(i).copied().flatten()?;
                    c.levels.get(l).map(|l| c.weight * l.points)
                })
                .sum(),
        )
    }

    /// Note ramenée au total de l'évaluation, arrondie selon `step`.
    pub fn to_grade(&self, choices: &[Option<usize>], eval_max: f64, step: Step) -> Option<f64> {
        let max = self.max_points();
        if max <= 0.0 {
            return None;
        }
        let raw = self.score_of(choices)?;
        Some(round_to((raw / max * eval_max).clamp(0.0, eval_max), step))
    }

    /// Commentaire automatique : « Points forts : … / À travailler : … ».
    /// Un critère est un point fort s'il atteint au moins la moitié des
    /// niveaux (hors le plus bas) ; le descripteur du niveau est repris s'il existe.
    pub fn feedback(&self, choices: &[Option<usize>], lang: Lang) -> String {
        let (mut strong, mut weak) = (vec![], vec![]);
        for (i, c) in self.criteria.iter().enumerate() {
            let Some(l) = choices.get(i).copied().flatten() else {
                continue;
            };
            let Some(level) = c.levels.get(l) else {
                continue;
            };
            let text = if level.descriptor.trim().is_empty() {
                format!("{} ({})", c.name, level.label)
            } else {
                format!("{} : {}", c.name, level.descriptor.trim())
            };
            let top = c.levels.len().saturating_sub(1).max(1);
            if l * 2 >= top {
                strong.push(text);
            } else {
                weak.push(text);
            }
        }
        let mut parts = vec![];
        if !strong.is_empty() {
            parts.push(format!(
                "{} {}",
                tr(lang, "rubric.strengths"),
                strong.join(" ; ")
            ));
        }
        if !weak.is_empty() {
            parts.push(format!(
                "{} {}",
                tr(lang, "rubric.to_improve"),
                weak.join(" ; ")
            ));
        }
        parts.join(" / ")
    }
}

/// Critère vierge à quatre niveaux (0–3).
pub fn blank_criterion(lang: Lang, name: &str) -> Criterion {
    Criterion {
        name: name.into(),
        weight: 1.0,
        levels: (0..4)
            .map(|i| Level::new(tr(lang, &format!("rubric.level.{i}")), i as f64))
            .collect(),
    }
}

/// Identifiants des modèles intégrés.
pub const TEMPLATE_IDS: [&str; 4] = ["essay", "oral", "science", "project"];

/// Modèle intégré, localisé (quatre niveaux : non acquis → maîtrisé).
pub fn template(id: &str, lang: Lang) -> Option<Rubric> {
    let (crit, weights): (&[&str], &[f64]) = match id {
        "essay" => (
            &["relevance", "coherence", "spelling", "vocabulary", "layout"],
            &[2.0, 2.0, 1.0, 1.0, 1.0],
        ),
        "oral" => (
            &["content", "voice", "structure", "support"],
            &[2.0, 1.0, 1.0, 1.0],
        ),
        "science" => (
            &["question", "method", "observation", "conclusion"],
            &[1.0, 2.0, 1.0, 2.0],
        ),
        "project" => (
            &["organisation", "contribution", "result", "cooperation"],
            &[1.0, 1.0, 2.0, 1.0],
        ),
        _ => return None,
    };
    let criteria = crit
        .iter()
        .zip(weights)
        .map(|(c, w)| {
            let mut cr = blank_criterion(lang, &tr(lang, &format!("rubric.tpl.{id}.{c}")));
            cr.weight = *w;
            cr
        })
        .collect();
    Some(Rubric {
        id: crate::model::new_id(),
        title: tr(lang, &format!("rubric.tpl.{id}.title")),
        subject: None,
        criteria,
        evaluation_ids: vec![],
    })
}

/// Tous les modèles intégrés.
pub fn templates(lang: Lang) -> Vec<Rubric> {
    TEMPLATE_IDS
        .iter()
        .filter_map(|id| template(id, lang))
        .collect()
}

/// Enregistre les niveaux d'un élève et rattache la grille à l'évaluation,
/// sans toucher à la note.
pub fn record(
    data: &mut Data,
    rubric_id: &str,
    eval_id: &str,
    student_id: &str,
    choices: Vec<Option<usize>>,
) {
    if let Some(r) = data.rubrics.iter_mut().find(|r| r.id == rubric_id) {
        if !r.evaluation_ids.iter().any(|e| e == eval_id) {
            r.evaluation_ids.push(eval_id.into());
        }
    }
    let score = Score {
        rubric_id: rubric_id.into(),
        evaluation_id: eval_id.into(),
        student_id: student_id.into(),
        choices,
    };
    match data
        .rubric_scores
        .iter_mut()
        .find(|s| s.evaluation_id == eval_id && s.student_id == student_id)
    {
        Some(s) => *s = score,
        None => data.rubric_scores.push(score),
    }
}

/// Enregistre les niveaux (voir `record`) puis, si tous les critères sont
/// évalués, écrit la note (sans écraser une mention Abs./Disp. ni le
/// commentaire). Renvoie la note calculée.
pub fn apply(
    data: &mut Data,
    rubric_id: &str,
    eval_id: &str,
    student_id: &str,
    choices: Vec<Option<usize>>,
    step: Step,
) -> Option<f64> {
    let rubric = data.rubrics.iter().find(|r| r.id == rubric_id)?.clone();
    let grade = data
        .evaluation(eval_id)
        .and_then(|e| rubric.to_grade(&choices, e.max, step));
    record(data, rubric_id, eval_id, student_id, choices);
    if let Some(v) = grade {
        let special = matches!(
            data.grade(eval_id, student_id).map(|g| g.value),
            Some(GradeValue::Absent | GradeValue::Excused)
        );
        if !special {
            data.set_grade(eval_id, student_id, Some(GradeValue::Score(v)));
        }
    }
    grade
}

/// Supprime un critère et décale les choix enregistrés.
pub fn remove_criterion(data: &mut Data, rubric_id: &str, index: usize) {
    if let Some(r) = data.rubrics.iter_mut().find(|r| r.id == rubric_id) {
        if index < r.criteria.len() {
            r.criteria.remove(index);
        }
    }
    for s in data
        .rubric_scores
        .iter_mut()
        .filter(|s| s.rubric_id == rubric_id)
    {
        if index < s.choices.len() {
            s.choices.remove(index);
        }
    }
}

/// Supprime un niveau : les élèves qui l'avaient reçu repassent à « non évalué ».
pub fn remove_level(data: &mut Data, rubric_id: &str, criterion: usize, level: usize) {
    if let Some(c) = data
        .rubrics
        .iter_mut()
        .find(|r| r.id == rubric_id)
        .and_then(|r| r.criteria.get_mut(criterion))
    {
        if level < c.levels.len() {
            c.levels.remove(level);
        }
    }
    for s in data
        .rubric_scores
        .iter_mut()
        .filter(|s| s.rubric_id == rubric_id)
    {
        if let Some(Some(l)) = s.choices.get_mut(criterion) {
            if *l == level {
                s.choices[criterion] = None;
            } else if *l > level {
                *l -= 1;
            }
        }
    }
}

/// Supprime une grille et les niveaux encodés avec elle (les notes restent).
pub fn remove_rubric(data: &mut Data, rubric_id: &str) {
    data.rubrics.retain(|r| r.id != rubric_id);
    data.rubric_scores.retain(|s| s.rubric_id != rubric_id);
}

/// Écrit le commentaire d'un élève (la note doit exister).
pub fn set_comment(data: &mut Data, eval_id: &str, student_id: &str, text: &str) -> bool {
    match data
        .grades
        .iter_mut()
        .find(|g| g.evaluation_id == eval_id && g.student_id == student_id)
    {
        Some(g) => {
            g.comment = text.into();
            true
        }
        None => false,
    }
}

/// Choix enregistrés (ou vides) pour un élève.
pub fn choices_for(
    data: &Data,
    rubric: &Rubric,
    eval_id: &str,
    student_id: &str,
) -> Vec<Option<usize>> {
    let mut c = data
        .rubric_scores
        .iter()
        .find(|s| {
            s.rubric_id == rubric.id && s.evaluation_id == eval_id && s.student_id == student_id
        })
        .map(|s| s.choices.clone())
        .unwrap_or_default();
    c.resize(rubric.criteria.len(), None);
    c
}

/// Répartition des niveaux pour un critère.
#[derive(Clone, Debug, PartialEq)]
pub struct CriterionStat {
    pub name: String,
    /// Effectif par niveau.
    pub counts: Vec<usize>,
    /// Élèves sans niveau pour ce critère.
    pub unrated: usize,
    /// Réussite moyenne (0–1) : points obtenus / points possibles.
    pub mean_ratio: Option<f64>,
}

/// Statistiques par critère pour une évaluation : quelle compétence pose problème ?
/// `student_ids` limite le calcul aux élèves de la classe.
pub fn criterion_stats(
    data: &Data,
    rubric: &Rubric,
    eval_id: &str,
    student_ids: &[Id],
) -> Vec<CriterionStat> {
    rubric
        .criteria
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut counts = vec![0; c.levels.len()];
            let (mut unrated, mut sum, mut n) = (0, 0.0, 0);
            let best = c.levels.iter().map(|l| l.points).fold(0.0_f64, f64::max);
            for sid in student_ids {
                let ch = choices_for(data, rubric, eval_id, sid);
                match ch[i].filter(|l| *l < c.levels.len()) {
                    Some(l) => {
                        counts[l] += 1;
                        if best > 0.0 {
                            sum += c.levels[l].points / best;
                            n += 1;
                        }
                    }
                    None => unrated += 1,
                }
            }
            CriterionStat {
                name: c.name.clone(),
                counts,
                unrated,
                mean_ratio: (n > 0).then(|| sum / n as f64),
            }
        })
        .collect()
}

/// Critère le plus faible (réussite moyenne minimale), s'il y en a un.
pub fn weakest(stats: &[CriterionStat]) -> Option<&CriterionStat> {
    stats
        .iter()
        .filter(|s| s.mean_ratio.is_some())
        .min_by(|a, b| a.mean_ratio.partial_cmp(&b.mean_ratio).unwrap())
}

// ───────────────────────── Banque de commentaires ─────────────────────────

/// Commentaire réutilisable de l'enseignant. Il est rattaché à un critère
/// (par son nom) et/ou à un palier de maîtrise (0 = bas … 3 = maîtrisé) ;
/// `None` = valable partout. Aucune donnée d'élève n'y est stockée.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BankComment {
    pub id: Id,
    pub text: String,
    #[serde(default)]
    pub criterion: Option<String>,
    #[serde(default)]
    pub tier: Option<u8>,
    /// Nombre d'insertions (tri : les plus utilisés d'abord).
    #[serde(default)]
    pub uses: u32,
}

/// Suggestion de commentaire (issue de la banque ou intégrée).
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub text: String,
    /// Identifiant dans la banque (`None` = commentaire intégré).
    pub bank_id: Option<Id>,
    pub uses: u32,
}

/// Palier (0–3) d'un niveau selon sa position parmi `n` niveaux.
pub fn tier_of(index: usize, n: usize) -> u8 {
    if n <= 1 {
        3
    } else {
        ((index * 3) as f64 / (n - 1) as f64).round().min(3.0) as u8
    }
}

/// Commentaires intégrés (deux par palier), localisés.
pub fn starter_comments(tier: u8, criterion: &str, lang: Lang) -> Vec<String> {
    let t = tier.min(3);
    ["a", "b"]
        .iter()
        .map(|k| {
            tr_args(
                lang,
                &format!("rubric.bank.s{t}.{k}"),
                &[("criterion", criterion.to_string())],
            )
        })
        .collect()
}

/// Suggestions pour un critère et un palier : banque propre au critère,
/// banque générale du palier, puis commentaires intégrés. Dans chaque
/// groupe, les plus utilisés d'abord (ordre d'enregistrement à égalité).
pub fn suggestions(bank: &[BankComment], criterion: &str, tier: u8, lang: Lang) -> Vec<Suggestion> {
    let pick = |specific: bool| {
        let mut v: Vec<&BankComment> = bank
            .iter()
            .filter(|b| {
                if specific {
                    b.criterion.as_deref() == Some(criterion) && b.tier.is_none_or(|t| t == tier)
                } else {
                    b.criterion.is_none() && b.tier.is_none_or(|t| t == tier)
                }
            })
            .collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.uses)); // tri stable
        v
    };
    let mut out: Vec<Suggestion> = pick(true)
        .into_iter()
        .chain(pick(false))
        .map(|b| Suggestion {
            text: b.text.clone(),
            bank_id: Some(b.id.clone()),
            uses: b.uses,
        })
        .collect();
    for text in starter_comments(tier, criterion, lang) {
        if !out.iter().any(|s| s.text == text) {
            out.push(Suggestion {
                text,
                bank_id: None,
                uses: 0,
            });
        }
    }
    out
}

/// Ajoute `add` à la suite du commentaire existant.
pub fn append_comment(current: &str, add: &str) -> String {
    let (cur, add) = (current.trim_end(), add.trim());
    if add.is_empty() {
        cur.to_string()
    } else if cur.is_empty() {
        add.to_string()
    } else {
        format!("{cur} {add}")
    }
}

/// Enregistre un commentaire dans la banque (sans doublon : un texte
/// identique pour la même portée est conservé une seule fois).
/// Renvoie son identifiant, ou `None` si le texte est vide.
pub fn bank_add(
    data: &mut Data,
    text: &str,
    criterion: Option<&str>,
    tier: Option<u8>,
) -> Option<Id> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let tier = tier.map(|t| t.min(3));
    if let Some(b) = data
        .comment_bank
        .iter()
        .find(|b| b.text == text && b.criterion.as_deref() == criterion && b.tier == tier)
    {
        return Some(b.id.clone());
    }
    let id = crate::model::new_id();
    data.comment_bank.push(BankComment {
        id: id.clone(),
        text: text.into(),
        criterion: criterion.map(Into::into),
        tier,
        uses: 0,
    });
    Some(id)
}

/// Modifie le texte d'une entrée (un texte vide la supprime).
pub fn bank_edit(data: &mut Data, id: &str, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        bank_delete(data, id);
    } else if let Some(b) = data.comment_bank.iter_mut().find(|b| b.id == id) {
        b.text = text.into();
    }
}

pub fn bank_delete(data: &mut Data, id: &str) {
    data.comment_bank.retain(|b| b.id != id);
}

/// Compte une utilisation. Une suggestion intégrée n'est pas comptée.
pub fn bank_use(data: &mut Data, id: &str) {
    if let Some(b) = data.comment_bank.iter_mut().find(|b| b.id == id) {
        b.uses = b.uses.saturating_add(1);
    }
}

/// Insère une suggestion dans le commentaire d'un élève (la note doit
/// exister) et compte l'utilisation. Renvoie `false` sans note.
pub fn insert_suggestion(data: &mut Data, eval_id: &str, student_id: &str, s: &Suggestion) -> bool {
    let current = data
        .grade(eval_id, student_id)
        .map(|g| g.comment.clone())
        .unwrap_or_default();
    let ok = set_comment(
        data,
        eval_id,
        student_id,
        &append_comment(&current, &s.text),
    );
    if ok {
        if let Some(id) = &s.bank_id {
            bank_use(data, id);
        }
    }
    ok
}

/// Composition d'un retour à partir des niveaux choisis : les critères de
/// palier haut (2–3) donnent les points forts, ceux de palier bas (0–1) les
/// pistes ; chaque critère reprend la suggestion la plus utilisée.
pub fn compose(
    bank: &[BankComment],
    rubric: &Rubric,
    choices: &[Option<usize>],
    lang: Lang,
) -> String {
    let (mut strong, mut steps) = (vec![], vec![]);
    for (i, c) in rubric.criteria.iter().enumerate() {
        let Some(l) = choices
            .get(i)
            .copied()
            .flatten()
            .filter(|l| *l < c.levels.len())
        else {
            continue;
        };
        let tier = tier_of(l, c.levels.len());
        let Some(s) = suggestions(bank, &c.name, tier, lang).into_iter().next() else {
            continue;
        };
        if tier >= 2 {
            strong.push(s.text);
        } else {
            steps.push(s.text);
        }
    }
    let mut parts = vec![];
    if !strong.is_empty() {
        parts.push(strong.join(" "));
    }
    if !steps.is_empty() {
        parts.push(steps.join(" "));
    }
    parts.join("\n")
}

/// Comptabilise l'usage des suggestions de `compose` (celles de la banque).
pub fn compose_ids(
    bank: &[BankComment],
    rubric: &Rubric,
    choices: &[Option<usize>],
    lang: Lang,
) -> Vec<Id> {
    rubric
        .criteria
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let l = choices
                .get(i)
                .copied()
                .flatten()
                .filter(|l| *l < c.levels.len())?;
            suggestions(bank, &c.name, tier_of(l, c.levels.len()), lang)
                .into_iter()
                .next()?
                .bank_id
        })
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CSS: &str = r#"
@page { size: A4 portrait; margin: 14mm; }
body { font-family: Calibri, Arial, sans-serif; color: #111; background: #fff; font-size: 13px; }
h1 { font-size: 20px; margin: 0 0 4px; } .meta { color: #444; margin: 0 0 12px; }
table { border-collapse: collapse; width: 100%; }
th, td { border: 1px solid #333; padding: 6px 8px; vertical-align: top; text-align: left; }
th { background: #eef1f8; } td.crit { font-weight: 700; width: 20%; }
td.chosen { background: #cfe8d4; font-weight: 700; }
.pts { color: #555; font-weight: 400; font-size: 11px; display: block; }
.total { margin-top: 10px; font-size: 16px; font-weight: 700; }
.comment { margin-top: 8px; border: 1px solid #999; min-height: 40px; padding: 6px; }
.page { page-break-after: always; } .page:last-child { page-break-after: auto; }
"#;

fn table(rubric: &Rubric, choices: Option<&[Option<usize>]>, lang: Lang) -> String {
    let n = rubric
        .criteria
        .iter()
        .map(|c| c.levels.len())
        .max()
        .unwrap_or(0);
    let mut h = format!("<table><tr><th>{}</th>", esc(&tr(lang, "rubric.criterion")));
    // En-tête : libellés des niveaux du premier critère le plus fourni.
    for j in 0..n {
        let label = rubric
            .criteria
            .iter()
            .find_map(|c| c.levels.get(j))
            .map(|l| l.label.as_str())
            .unwrap_or("");
        h.push_str(&format!("<th>{}</th>", esc(label)));
    }
    h.push_str("</tr>");
    for (i, c) in rubric.criteria.iter().enumerate() {
        let w = if (c.weight - 1.0).abs() > 1e-9 {
            format!(" (×{})", fmt_number(lang, c.weight, 2))
        } else {
            String::new()
        };
        h.push_str(&format!(
            "<tr><td class=\"crit\">{}{}</td>",
            esc(&c.name),
            w
        ));
        let chosen = choices.and_then(|ch| ch.get(i).copied().flatten());
        for j in 0..n {
            match c.levels.get(j) {
                Some(l) => {
                    let cls = if chosen == Some(j) {
                        " class=\"chosen\""
                    } else {
                        ""
                    };
                    let mark = if chosen == Some(j) { "✓ " } else { "" };
                    h.push_str(&format!(
                        "<td{cls}>{mark}{}<span class=\"pts\">{} {}</span></td>",
                        esc(&l.descriptor),
                        fmt_number(lang, c.weight * l.points, 2),
                        esc(&tr(lang, "rubric.pts"))
                    ));
                }
                None => h.push_str("<td></td>"),
            }
        }
        h.push_str("</tr>");
    }
    h.push_str("</table>");
    h
}

fn doc(lang: Lang, title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>{CSS}</style></head><body>{body}</body></html>",
        lang.code(),
        esc(title)
    )
}

/// Grille vierge à distribuer avant la tâche.
pub fn render_blank(rubric: &Rubric, lang: Lang) -> String {
    let body = format!(
        "<div class=\"page\"><h1>{}</h1><p class=\"meta\">{} : ______________________ &nbsp; {} : ____ / {}</p>{}</div>",
        esc(&rubric.title),
        esc(&tr(lang, "rubric.student")),
        esc(&tr(lang, "rubric.score")),
        fmt_number(lang, rubric.max_points(), 2),
        table(rubric, None, lang)
    );
    doc(lang, &rubric.title, &body)
}

/// Une page par élève : niveaux retenus, note et commentaire.
pub fn render_filled(
    data: &Data,
    rubric: &Rubric,
    eval_id: &str,
    student_ids: &[Id],
    lang: Lang,
) -> String {
    let eval = data.evaluation(eval_id);
    let mut body = String::new();
    for sid in student_ids {
        let Some(st) = data.student(sid) else {
            continue;
        };
        let ch = choices_for(data, rubric, eval_id, sid);
        let raw = rubric.score_of(&ch);
        let grade = data.grade(eval_id, sid);
        let total = match (grade.map(|g| g.value), eval) {
            (Some(GradeValue::Score(v)), Some(e)) => {
                format!(
                    "{} / {}",
                    fmt_number(lang, v, 2),
                    fmt_number(lang, e.max, 2)
                )
            }
            _ => match raw {
                Some(r) => tr_args(
                    lang,
                    "rubric.raw_score",
                    &[
                        ("score", fmt_number(lang, r, 2)),
                        ("max", fmt_number(lang, rubric.max_points(), 2)),
                    ],
                ),
                None => "—".into(),
            },
        };
        let comment = grade.map(|g| g.comment.clone()).unwrap_or_default();
        body.push_str(&format!(
            "<div class=\"page\"><h1>{}</h1><p class=\"meta\">{}{}</p>{}<p class=\"total\">{} : {}</p><div class=\"comment\">{}</div></div>",
            esc(&rubric.title),
            esc(&format!("{} {}", st.first_name, st.last_name)),
            eval.map(|e| format!(" — {}", esc(&e.title))).unwrap_or_default(),
            table(rubric, Some(&ch), lang),
            esc(&tr(lang, "rubric.score")),
            esc(&total),
            esc(&comment).replace('\n', "<br>"),
        ));
    }
    doc(lang, &rubric.title, &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Evaluation, Student};

    fn rub() -> Rubric {
        let mut r = template("essay", Lang::Fr).unwrap();
        r.id = "r".into();
        r
    }

    fn data() -> Data {
        let mut d = Data::default();
        d.rubrics.push(rub());
        d
    }

    #[test]
    fn max_and_score() {
        let r = rub();
        assert_eq!(r.max_points(), 2.0 * 3.0 * 2.0 + 3.0 * 3.0);
        assert_eq!(r.score_of(&[Some(3); 5]), Some(21.0));
        assert_eq!(r.score_of(&[Some(0); 5]), Some(0.0));
        assert_eq!(
            r.score_of(&[Some(3), Some(3), None, Some(3), Some(3)]),
            None
        );
        assert_eq!(r.progress(&[Some(3), None, Some(9)]), (1, 5));
    }

    #[test]
    fn grade_is_scaled_and_rounded_half_up() {
        let r = rub();
        // 14/21 sur 20 = 13,33 → 13,5
        let ch = [Some(3), Some(2), Some(2), Some(1), Some(1)];
        assert_eq!(r.score_of(&ch), Some(6.0 + 4.0 + 2.0 + 1.0 + 1.0));
        assert_eq!(r.to_grade(&ch, 20.0, Step::Half), Some(13.5));
        assert_eq!(r.to_grade(&[Some(3); 5], 10.0, Step::Tenth), Some(10.0));
        assert_eq!(round_to(0.25, Step::Half), 0.5);
        assert_eq!(round_to(12.25, Step::Half), 12.5);
        assert_eq!(round_to(12.75, Step::Half), 13.0);
        assert_eq!(round_to(7.05, Step::Tenth), 7.1);
    }

    #[test]
    fn templates_are_localized_and_valid() {
        for lang in Lang::ALL {
            let all = templates(lang);
            assert_eq!(all.len(), 4);
            for t in all {
                assert!(!t.title.starts_with("rubric."), "{}", t.title);
                for c in &t.criteria {
                    assert!(!c.name.starts_with("rubric."), "{}", c.name);
                    assert_eq!(c.levels.len(), 4);
                    assert!(!c.levels[0].label.starts_with("rubric."));
                }
            }
        }
        assert_eq!(
            template("essay", Lang::Nl).unwrap().criteria[0].levels[0].label,
            "niet verworven"
        );
        assert!(template("zzz", Lang::Fr).is_none());
    }

    #[test]
    fn apply_upserts_and_keeps_comment() {
        let mut d = data();
        d.evaluations.push(
            serde_json::from_str::<Evaluation>(
                r#"{"id":"e","class_id":"c","subject":"fr","title":"t","date":"2026-01-05","max":20}"#,
            )
            .unwrap(),
        );
        d.set_grade("e", "s", Some(GradeValue::Score(5.0)));
        set_comment(&mut d, "e", "s", "Bravo");
        let partial = vec![Some(3), None, None, None, None];
        assert_eq!(apply(&mut d, "r", "e", "s", partial, Step::Half), None);
        assert_eq!(d.grade("e", "s").unwrap().value, GradeValue::Score(5.0));
        let g = apply(&mut d, "r", "e", "s", vec![Some(3); 5], Step::Half);
        assert_eq!(g, Some(20.0));
        assert_eq!(d.rubric_scores.len(), 1);
        assert_eq!(d.grade("e", "s").unwrap().value, GradeValue::Score(20.0));
        assert_eq!(d.grade("e", "s").unwrap().comment, "Bravo");
        assert_eq!(d.rubrics[0].evaluation_ids, vec!["e".to_string()]);
        // absent : la mention est conservée
        d.set_grade("e", "s", Some(GradeValue::Absent));
        apply(&mut d, "r", "e", "s", vec![Some(1); 5], Step::Half);
        assert_eq!(d.grade("e", "s").unwrap().value, GradeValue::Absent);
    }

    #[test]
    fn removing_level_fixes_choices() {
        let mut d = data();
        record(
            &mut d,
            "r",
            "e",
            "s",
            vec![Some(0), Some(1), Some(2), Some(3), Some(3)],
        );
        remove_level(&mut d, "r", 2, 1);
        assert_eq!(d.rubric_scores[0].choices[2], Some(1));
        remove_level(&mut d, "r", 2, 1);
        assert_eq!(d.rubric_scores[0].choices[2], None);
        remove_criterion(&mut d, "r", 0);
        assert_eq!(d.rubric_scores[0].choices.len(), 4);
        remove_rubric(&mut d, "r");
        assert!(d.rubrics.is_empty() && d.rubric_scores.is_empty());
    }

    #[test]
    fn feedback_and_stats() {
        let r = rub();
        let fb = r.feedback(&[Some(3), Some(3), Some(0), Some(1), None], Lang::Fr);
        assert!(fb.starts_with("Points forts"), "{fb}");
        assert!(fb.contains("À travailler"), "{fb}");
        assert!(fb.contains(" / "));
        let mut d = data();
        for (sid, lvl) in [("a", 3), ("b", 1)] {
            let mut ch = vec![Some(3); 5];
            ch[2] = Some(lvl);
            d.rubric_scores.push(Score {
                rubric_id: "r".into(),
                evaluation_id: "e".into(),
                student_id: sid.into(),
                choices: ch,
            });
        }
        let ids = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let st = criterion_stats(&d, &d.rubrics[0].clone(), "e", &ids);
        assert_eq!(st[2].counts, vec![0, 1, 0, 1]);
        assert_eq!(st[2].unrated, 1);
        assert!((st[2].mean_ratio.unwrap() - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(weakest(&st).unwrap().name, st[2].name);
    }

    #[test]
    fn bank_suggestions_order_and_usage() {
        let mut d = data();
        assert_eq!(tier_of(0, 4), 0);
        assert_eq!(tier_of(3, 4), 3);
        assert_eq!(tier_of(1, 2), 3);
        let a = bank_add(&mut d, "A général", None, Some(3)).unwrap();
        let b = bank_add(&mut d, "B critère", Some("Pertinence"), Some(3)).unwrap();
        let c = bank_add(&mut d, "C critère", Some("Pertinence"), Some(3)).unwrap();
        bank_add(&mut d, "D autre palier", Some("Pertinence"), Some(0)).unwrap();
        assert!(bank_add(&mut d, "  ", None, None).is_none());
        // doublon : même id
        assert_eq!(
            bank_add(&mut d, "B critère", Some("Pertinence"), Some(3)),
            Some(b.clone())
        );
        assert_eq!(d.comment_bank.len(), 4);
        bank_use(&mut d, &c);
        bank_use(&mut d, &c);
        bank_use(&mut d, &a);
        let s = suggestions(&d.comment_bank, "Pertinence", 3, Lang::Fr);
        let texts: Vec<&str> = s.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(&texts[..3], ["C critère", "B critère", "A général"]);
        assert_eq!(s[0].uses, 2);
        assert_eq!(s.len(), 5); // 3 de la banque + 2 intégrés
        assert!(s[3].bank_id.is_none() && s[3].text.contains("Pertinence"));
        // autre critère : seulement le général + intégrés
        assert_eq!(suggestions(&d.comment_bank, "X", 3, Lang::Nl).len(), 3);
        // insertion : ajoute au commentaire et compte
        d.set_grade("e", "s", Some(GradeValue::Score(5.0)));
        set_comment(&mut d, "e", "s", "Bien.");
        assert!(insert_suggestion(&mut d, "e", "s", &s[0]));
        assert_eq!(d.grade("e", "s").unwrap().comment, "Bien. C critère");
        assert_eq!(d.comment_bank.iter().find(|x| x.id == c).unwrap().uses, 3);
        assert!(!insert_suggestion(&mut d, "e", "zz", &s[0]));
        bank_edit(&mut d, &b, "B modifié");
        assert_eq!(
            d.comment_bank.iter().find(|x| x.id == b).unwrap().text,
            "B modifié"
        );
        bank_edit(&mut d, &b, " ");
        bank_delete(&mut d, &a);
        assert_eq!(d.comment_bank.len(), 2);
    }

    #[test]
    fn compose_splits_strengths_and_steps() {
        let r = rub();
        let ch = [Some(3), Some(0), None, Some(2), Some(9)];
        let mut bank = vec![];
        let txt = compose(&bank, &r, &ch, Lang::Fr);
        let lines: Vec<&str> = txt.lines().collect();
        assert_eq!(lines.len(), 2, "{txt}");
        assert!(lines[0].contains(&r.criteria[0].name) && lines[0].contains(&r.criteria[3].name));
        assert!(lines[1].contains(&r.criteria[1].name));
        assert!(!txt.contains("{criterion}") && !txt.contains("rubric."));
        assert_eq!(compose(&bank, &r, &[None; 5], Lang::Fr), "");
        bank.push(BankComment {
            id: "x".into(),
            text: "Sur mesure".into(),
            criterion: Some(r.criteria[1].name.clone()),
            tier: Some(0),
            uses: 1,
        });
        assert!(compose(&bank, &r, &ch, Lang::Fr).ends_with("Sur mesure"));
        assert_eq!(compose_ids(&bank, &r, &ch, Lang::Fr), vec!["x".to_string()]);
        for lang in Lang::ALL {
            for t in 0..4 {
                for s in starter_comments(t, "Crit", lang) {
                    assert!(s.contains("Crit") && !s.starts_with("rubric."), "{s}");
                }
            }
        }
    }

    #[test]
    fn old_files_load_without_bank() {
        let d: Data = serde_json::from_str(r#"{"version":1}"#).unwrap_or_default();
        assert!(d.comment_bank.is_empty());
        let b: BankComment = serde_json::from_str(r#"{"id":"1","text":"t"}"#).unwrap();
        assert_eq!((b.criterion, b.tier, b.uses), (None, None, 0));
        let mut d = Data::default();
        bank_add(&mut d, "t", None, None);
        let back: Data = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.comment_bank, d.comment_bank);
    }

    #[test]
    fn html_is_escaped_with_page_breaks() {
        let mut d = data();
        d.rubrics[0].title = "<b>T</b>".into();
        for id in ["a", "b"] {
            let mut s: Student = serde_json::from_str(&format!(
                r#"{{"id":"{id}","class_id":"c","first_name":"<i>X</i>","last_name":"Y"}}"#
            ))
            .unwrap();
            s.id = id.into();
            d.students.push(s);
        }
        let r = d.rubrics[0].clone();
        let blank = render_blank(&r, Lang::Fr);
        assert!(!blank.contains("<b>T"));
        assert!(blank.contains("&lt;b&gt;T"));
        let f = render_filled(&d, &r, "e", &["a".into(), "b".into()], Lang::Fr);
        assert_eq!(f.matches("class=\"page\"").count(), 2);
        assert!(!f.contains("<i>X"));
    }
}
