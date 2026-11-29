//! Statistiques sur les résultats : moyennes (méthode belge des totaux de
//! points pondérés), dispersion, taux de réussite, tendances, répartition.
//! Tous les résultats sont des ratios (0,0 – 1,0).

use crate::model::{Data, EvalKind, Evaluation, GradeValue};
use chrono::NaiveDate;

/// Filtre commun aux calculs.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub subject: Option<String>,
    pub period: Option<String>,
    /// Inclure les évaluations formatives (exclues par défaut).
    pub include_formative: bool,
}

impl Filter {
    pub fn subject(s: impl Into<String>) -> Filter {
        Filter {
            subject: Some(s.into()),
            ..Default::default()
        }
    }
    pub fn accepts(&self, e: &Evaluation) -> bool {
        (self.include_formative || e.kind != EvalKind::Formative)
            && self.subject.as_ref().is_none_or(|s| &e.subject == s)
            && self.period.as_ref().is_none_or(|p| &e.period == p)
    }
}

/// Résumé statistique d'une série de ratios.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub count: usize,
    pub mean: f64,
    pub median: f64,
    pub min: f64,
    pub max: f64,
    pub std_dev: f64,
    /// Part des valeurs ≥ seuil de réussite.
    pub success_rate: f64,
}

pub fn summarize(values: &[f64], threshold: f64) -> Option<Summary> {
    if values.is_empty() {
        return None;
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = if sorted.len() % 2 == 1 {
        sorted[sorted.len() / 2]
    } else {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    };
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    Some(Summary {
        count: values.len(),
        mean,
        median,
        min: sorted[0],
        max: sorted[sorted.len() - 1],
        std_dev: var.sqrt(),
        success_rate: values.iter().filter(|v| **v + 1e-9 >= threshold).count() as f64 / n,
    })
}

/// Ratio obtenu par un élève à une évaluation (None si absent / non encodé).
pub fn grade_ratio(data: &Data, evaluation: &Evaluation, student_id: &str) -> Option<f64> {
    match data.grade(&evaluation.id, student_id)?.value {
        GradeValue::Score(s) if evaluation.max > 0.0 => Some((s / evaluation.max).clamp(0.0, 1.0)),
        _ => None,
    }
}

/// Résumé d'une évaluation (sur les élèves présents).
pub fn evaluation_summary(data: &Data, evaluation_id: &str) -> Option<Summary> {
    let e = data.evaluation(evaluation_id)?;
    let values: Vec<f64> = data
        .students_of(&e.class_id)
        .iter()
        .filter_map(|s| grade_ratio(data, e, &s.id))
        .collect();
    summarize(&values, data.profile.pass_threshold)
}

/// Moyenne d'un élève : Σ(poids × points) / Σ(poids × total).
pub fn student_average(data: &Data, student_id: &str, filter: &Filter) -> Option<f64> {
    let student = data.student(student_id)?;
    let (mut got, mut total) = (0.0, 0.0);
    for e in data
        .evaluations_of(&student.class_id)
        .into_iter()
        .filter(|e| filter.accepts(e))
    {
        if let Some(GradeValue::Score(s)) = data.grade(&e.id, student_id).map(|g| g.value) {
            if e.max > 0.0 {
                got += e.weight * s.clamp(0.0, e.max);
                total += e.weight * e.max;
            }
        }
    }
    (total > 0.0).then(|| got / total)
}

/// Moyennes de tous les élèves d'une classe (élèves sans note exclus).
pub fn student_averages(data: &Data, class_id: &str, filter: &Filter) -> Vec<(String, f64)> {
    data.students_of(class_id)
        .iter()
        .filter_map(|s| student_average(data, &s.id, filter).map(|a| (s.id.clone(), a)))
        .collect()
}

/// Résumé d'une classe, calculé sur les moyennes des élèves.
pub fn class_summary(data: &Data, class_id: &str, filter: &Filter) -> Option<Summary> {
    let values: Vec<f64> = student_averages(data, class_id, filter)
        .into_iter()
        .map(|(_, a)| a)
        .collect();
    summarize(&values, data.profile.pass_threshold)
}

pub fn class_average(data: &Data, class_id: &str, filter: &Filter) -> Option<f64> {
    class_summary(data, class_id, filter).map(|s| s.mean)
}

/// Point d'une série chronologique.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesPoint {
    pub date: NaiveDate,
    pub label: String,
    pub value: f64,
}

/// Évolution d'un élève, évaluation par évaluation.
pub fn student_series(data: &Data, student_id: &str, filter: &Filter) -> Vec<SeriesPoint> {
    let Some(student) = data.student(student_id) else {
        return vec![];
    };
    data.evaluations_of(&student.class_id)
        .into_iter()
        .filter(|e| filter.accepts(e))
        .filter_map(|e| {
            grade_ratio(data, e, student_id).map(|v| SeriesPoint {
                date: e.date,
                label: e.title.clone(),
                value: v,
            })
        })
        .collect()
}

/// Évolution de la moyenne de la classe, évaluation par évaluation.
pub fn class_series(data: &Data, class_id: &str, filter: &Filter) -> Vec<SeriesPoint> {
    data.evaluations_of(class_id)
        .into_iter()
        .filter(|e| filter.accepts(e))
        .filter_map(|e| {
            evaluation_summary(data, &e.id).map(|s| SeriesPoint {
                date: e.date,
                label: e.title.clone(),
                value: s.mean,
            })
        })
        .collect()
}

/// Pente de la droite de régression (variation du ratio par évaluation).
/// Nécessite au moins 3 points.
pub fn trend(values: &[f64]) -> Option<f64> {
    if values.len() < 3 {
        return None;
    }
    let n = values.len() as f64;
    let mx = (n - 1.0) / 2.0;
    let my = values.iter().sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (i, v) in values.iter().enumerate() {
        let dx = i as f64 - mx;
        num += dx * (v - my);
        den += dx * dx;
    }
    (den > 0.0).then(|| num / den)
}

/// Répartition des valeurs en `bins` classes égales sur [0 ; 1].
pub fn distribution(values: &[f64], bins: usize) -> Vec<usize> {
    let bins = bins.max(1);
    let mut out = vec![0; bins];
    for v in values {
        let i = ((v.clamp(0.0, 1.0) * bins as f64) as usize).min(bins - 1);
        out[i] += 1;
    }
    out
}

/// Nombre d'absences (justifiées ou non) d'un élève, et nombre d'évaluations.
pub fn absences(data: &Data, student_id: &str) -> (usize, usize) {
    let Some(student) = data.student(student_id) else {
        return (0, 0);
    };
    let evals = data.evaluations_of(&student.class_id);
    let abs = evals
        .iter()
        .filter(|e| {
            matches!(
                data.grade(&e.id, student_id).map(|g| g.value),
                Some(GradeValue::Absent | GradeValue::Excused)
            )
        })
        .count();
    (abs, evals.len())
}

/// Élève en difficulté : moyenne, tendance.
#[derive(Clone, Debug, PartialEq)]
pub struct AtRisk {
    pub student_id: String,
    pub average: f64,
    pub trend: Option<f64>,
}

/// Élèves sous le seuil de réussite ou en net recul, du plus fragile au moins fragile.
pub fn at_risk(data: &Data, class_id: &str, filter: &Filter) -> Vec<AtRisk> {
    let threshold = data.profile.pass_threshold;
    let mut v: Vec<AtRisk> = student_averages(data, class_id, filter)
        .into_iter()
        .filter_map(|(id, avg)| {
            let values: Vec<f64> = student_series(data, &id, filter)
                .iter()
                .map(|p| p.value)
                .collect();
            let t = trend(&values);
            (avg < threshold || t.is_some_and(|t| t <= -0.04)).then_some(AtRisk {
                student_id: id,
                average: avg,
                trend: t,
            })
        })
        .collect();
    v.sort_by(|a, b| a.average.total_cmp(&b.average));
    v
}

/// Périodes utilisées dans une classe (dans l'ordre d'apparition).
pub fn periods(data: &Data, class_id: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for e in data.evaluations_of(class_id) {
        if !e.period.is_empty() && !out.contains(&e.period) {
            out.push(e.period.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn fixture() -> Data {
        let mut d = Data::default();
        d.classes.push(Class {
            id: "c".into(),
            name: "5A".into(),
            school_id: None,
            group: "primaire".into(),
            year: "p5".into(),
            subjects: vec!["mathematiques".into()],
            color: "#000".into(),
        });
        for (i, name) in ["Dubois", "Peeters", "Janssens"].iter().enumerate() {
            d.students.push(Student {
                id: format!("s{i}"),
                class_id: "c".into(),
                last_name: name.to_string(),
                first_name: "X".into(),
                notes: String::new(),
                accommodations: String::new(),
                needs: vec![],
            });
        }
        let date = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        for (i, max) in [10.0, 20.0, 10.0].iter().enumerate() {
            d.evaluations.push(Evaluation {
                id: format!("e{i}"),
                class_id: "c".into(),
                subject: "mathematiques".into(),
                title: format!("Interro {i}"),
                date: date + chrono::Days::new(i as u64 * 7),
                kind: EvalKind::Interro,
                max: *max,
                weight: 1.0,
                period: "P1".into(),
            });
        }
        // s0 : 8/10, 16/20, 9/10 ; s1 : 4/10, 8/20, 3/10 ; s2 : absent puis 10/20, 5/10
        let scores = [
            ("s0", [Some(8.0), Some(16.0), Some(9.0)]),
            ("s1", [Some(4.0), Some(8.0), Some(3.0)]),
            ("s2", [None, Some(10.0), Some(5.0)]),
        ];
        for (sid, vals) in scores {
            for (i, v) in vals.iter().enumerate() {
                let value = v.map(GradeValue::Score).unwrap_or(GradeValue::Absent);
                d.set_grade(&format!("e{i}"), sid, Some(value));
            }
        }
        d
    }

    #[test]
    fn belgian_total_points_average() {
        let d = fixture();
        // (8+16+9)/(10+20+10) = 33/40
        let a = student_average(&d, "s0", &Filter::default()).unwrap();
        assert!((a - 0.825).abs() < 1e-9);
        // l'absence ne compte pas : (10+5)/(20+10)
        let a2 = student_average(&d, "s2", &Filter::default()).unwrap();
        assert!((a2 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn class_stats() {
        let d = fixture();
        let s = class_summary(&d, "c", &Filter::default()).unwrap();
        assert_eq!(s.count, 3);
        assert!((s.success_rate - 2.0 / 3.0).abs() < 1e-9);
        let risk = at_risk(&d, "c", &Filter::default());
        assert_eq!(risk[0].student_id, "s1");
        assert_eq!(absences(&d, "s2"), (1, 3));
    }

    #[test]
    fn trend_and_distribution() {
        assert!(trend(&[0.4, 0.5, 0.6]).unwrap() > 0.09);
        assert!(trend(&[0.8, 0.6, 0.4, 0.2]).unwrap() < -0.19);
        assert_eq!(trend(&[0.1, 0.2]), None);
        assert_eq!(
            distribution(&[0.0, 0.05, 0.55, 1.0], 10),
            vec![2, 0, 0, 0, 0, 1, 0, 0, 0, 1]
        );
        let s = summarize(&[0.2, 0.4, 0.6, 0.8], 0.5).unwrap();
        assert!((s.median - 0.5).abs() < 1e-9);
        assert_eq!(s.success_rate, 0.5);
    }
}
