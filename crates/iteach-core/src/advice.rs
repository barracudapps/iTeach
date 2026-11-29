//! Moteur de conseils pédagogiques « personnalisés ».
//!
//! Des règles transparentes (pas de boîte noire) analysent les résultats
//! d'une classe ou d'un élève et proposent des pistes concrètes, avec le
//! vocabulaire de l'enseignement belge (remédiation, PIA, CPMS, aménagements
//! raisonnables, différenciation…). Les textes sont dans les fichiers de
//! traduction : `advice.<clé>.title` et `advice.<clé>.body`.

use crate::i18n::{fmt_percent, tr, tr_args, Lang};
use crate::model::Data;
use crate::stats::{self, Filter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Critical,
    Warning,
    Info,
    Positive,
}

impl Severity {
    pub fn css(self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::Warning => "warning",
            Severity::Info => "info",
            Severity::Positive => "positive",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Class(String),
    Student(String),
}

/// Un conseil : une clé de traduction et ses paramètres.
#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub target: Target,
    pub severity: Severity,
    pub key: &'static str,
    pub params: Vec<(&'static str, String)>,
}

impl Advice {
    pub fn title(&self, lang: Lang) -> String {
        tr_args(lang, &format!("advice.{}.title", self.key), &self.params)
    }
    pub fn body(&self, lang: Lang) -> String {
        tr_args(lang, &format!("advice.{}.body", self.key), &self.params)
    }
}

const MIN_EVALS: usize = 2;

/// Conseils pour une classe.
pub fn for_class(data: &Data, class_id: &str, filter: &Filter, lang: Lang) -> Vec<Advice> {
    let mut out = vec![];
    let Some(class) = data.class(class_id) else {
        return out;
    };
    let threshold = data.profile.pass_threshold;
    let target = || Target::Class(class_id.to_string());
    let name = class.name.clone();
    let evals: Vec<_> = data
        .evaluations_of(class_id)
        .into_iter()
        .filter(|e| filter.accepts(e))
        .collect();

    if evals.len() < MIN_EVALS {
        out.push(Advice {
            target: target(),
            severity: Severity::Info,
            key: "not_enough_data",
            params: vec![("class", name)],
        });
        return out;
    }

    let Some(summary) = stats::class_summary(data, class_id, filter) else {
        return out;
    };
    let pct = |r: f64| fmt_percent(lang, r);

    if summary.mean < threshold {
        out.push(Advice {
            target: target(),
            severity: Severity::Critical,
            key: "class_low_average",
            params: vec![("class", name.clone()), ("average", pct(summary.mean))],
        });
    } else if summary.mean >= 0.85 && summary.std_dev < 0.08 {
        out.push(Advice {
            target: target(),
            severity: Severity::Positive,
            key: "class_ceiling",
            params: vec![("class", name.clone()), ("average", pct(summary.mean))],
        });
    }

    if summary.std_dev >= 0.17 && summary.count >= 4 {
        out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "class_heterogeneous",
            params: vec![("class", name.clone()), ("spread", pct(summary.std_dev))],
        });
    }

    if summary.success_rate < 0.6 && summary.mean >= threshold {
        out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "class_many_failures",
            params: vec![
                ("class", name.clone()),
                ("rate", pct(1.0 - summary.success_rate)),
            ],
        });
    }

    let series: Vec<f64> = stats::class_series(data, class_id, filter)
        .iter()
        .map(|p| p.value)
        .collect();
    match stats::trend(&series) {
        Some(t) if t <= -0.03 => out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "class_declining",
            params: vec![("class", name.clone()), ("drop", pct(-t))],
        }),
        Some(t) if t >= 0.03 => out.push(Advice {
            target: target(),
            severity: Severity::Positive,
            key: "class_improving",
            params: vec![("class", name.clone()), ("gain", pct(t))],
        }),
        _ => {}
    }

    // Évaluation ratée par la majorité : la notion est sans doute à revoir.
    for e in &evals {
        if let Some(s) = stats::evaluation_summary(data, &e.id) {
            if s.count >= 3 && s.success_rate < 0.5 {
                out.push(Advice {
                    target: target(),
                    severity: Severity::Warning,
                    key: "evaluation_failed",
                    params: vec![
                        ("evaluation", e.title.clone()),
                        ("rate", pct(s.success_rate)),
                    ],
                });
            }
        }
    }

    // Absentéisme.
    let students = data.students_of(class_id);
    let (abs, total): (usize, usize) = students
        .iter()
        .map(|s| stats::absences(data, &s.id))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    if total > 0 && abs as f64 / total as f64 >= 0.12 {
        out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "class_absences",
            params: vec![
                ("class", name.clone()),
                ("rate", pct(abs as f64 / total as f64)),
            ],
        });
    }

    // Sous-groupe en difficulté → groupes de besoin.
    let risk = stats::at_risk(data, class_id, filter);
    if risk.len() >= 3 {
        let names: Vec<String> = risk
            .iter()
            .take(5)
            .filter_map(|r| data.student(&r.student_id))
            .map(|s| s.first_name.clone())
            .collect();
        out.push(Advice {
            target: target(),
            severity: Severity::Info,
            key: "class_need_groups",
            params: vec![
                ("count", risk.len().to_string()),
                ("names", names.join(", ")),
            ],
        });
    }

    if out.is_empty() {
        out.push(Advice {
            target: target(),
            severity: Severity::Positive,
            key: "class_ok",
            params: vec![("class", name), ("average", pct(summary.mean))],
        });
    }
    out.sort_by_key(|a| a.severity);
    out
}

/// Conseils pour un élève.
pub fn for_student(data: &Data, student_id: &str, filter: &Filter, lang: Lang) -> Vec<Advice> {
    let mut out = vec![];
    let Some(student) = data.student(student_id) else {
        return out;
    };
    let threshold = data.profile.pass_threshold;
    let target = || Target::Student(student_id.to_string());
    let name = student.first_name.clone();
    let pct = |r: f64| fmt_percent(lang, r);

    if !student.accommodations.trim().is_empty() {
        out.push(Advice {
            target: target(),
            severity: Severity::Info,
            key: "student_accommodations",
            params: vec![
                ("name", name.clone()),
                ("accommodations", student.accommodations.trim().to_string()),
            ],
        });
    }

    let series: Vec<f64> = stats::student_series(data, student_id, filter)
        .iter()
        .map(|p| p.value)
        .collect();
    let (abs, _) = stats::absences(data, student_id);
    if abs >= 2 {
        out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "student_absences",
            params: vec![("name", name.clone()), ("count", abs.to_string())],
        });
    }
    if series.len() < MIN_EVALS {
        out.push(Advice {
            target: target(),
            severity: Severity::Info,
            key: "student_not_enough_data",
            params: vec![("name", name)],
        });
        return out;
    }

    let Some(avg) = stats::student_average(data, student_id, filter) else {
        return out;
    };
    let class_avg = stats::class_average(data, &student.class_id, filter).unwrap_or(avg);
    let t = stats::trend(&series);

    if avg < threshold {
        out.push(Advice {
            target: target(),
            severity: Severity::Critical,
            key: "student_failing",
            params: vec![("name", name.clone()), ("average", pct(avg))],
        });
    } else if avg < class_avg - 0.15 {
        out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "student_below_class",
            params: vec![
                ("name", name.clone()),
                ("average", pct(avg)),
                ("class_average", pct(class_avg)),
            ],
        });
    } else if avg >= 0.85 {
        out.push(Advice {
            target: target(),
            severity: Severity::Positive,
            key: "student_excellent",
            params: vec![("name", name.clone()), ("average", pct(avg))],
        });
    }

    match t {
        Some(t) if t <= -0.04 => out.push(Advice {
            target: target(),
            severity: Severity::Warning,
            key: "student_declining",
            params: vec![("name", name.clone()), ("drop", pct(-t))],
        }),
        Some(t) if t >= 0.04 => out.push(Advice {
            target: target(),
            severity: Severity::Positive,
            key: "student_improving",
            params: vec![("name", name.clone()), ("gain", pct(t))],
        }),
        _ => {}
    }

    if let Some(s) = stats::summarize(&series, threshold) {
        if s.std_dev >= 0.2 {
            out.push(Advice {
                target: target(),
                severity: Severity::Info,
                key: "student_irregular",
                params: vec![("name", name.clone())],
            });
        }
    }

    // Écart entre matières (si plusieurs matières évaluées).
    if filter.subject.is_none() {
        let class = data.class(&student.class_id);
        let mut by_subject: Vec<(String, f64)> = class
            .map(|c| c.subjects.clone())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|sub| {
                let f = Filter {
                    subject: Some(sub.clone()),
                    ..filter.clone()
                };
                stats::student_average(data, student_id, &f).map(|a| (sub, a))
            })
            .collect();
        if by_subject.len() >= 2 {
            by_subject.sort_by(|a, b| a.1.total_cmp(&b.1));
            let (weak, wv) = &by_subject[0];
            let (strong, sv) = &by_subject[by_subject.len() - 1];
            if sv - wv >= 0.25 {
                out.push(Advice {
                    target: target(),
                    severity: Severity::Info,
                    key: "student_subject_gap",
                    params: vec![
                        ("name", name.clone()),
                        ("weak", data.subject_name(weak, lang)),
                        ("strong", data.subject_name(strong, lang)),
                    ],
                });
            }
        }
    }

    if out.iter().all(|a| a.severity == Severity::Info) {
        out.push(Advice {
            target: target(),
            severity: Severity::Positive,
            key: "student_ok",
            params: vec![("name", name), ("average", pct(avg))],
        });
    }
    out.sort_by_key(|a| a.severity);
    out
}

/// Conseils prioritaires pour toutes les classes (tableau de bord).
pub fn overview(data: &Data, lang: Lang, limit: usize) -> Vec<Advice> {
    let mut all: Vec<Advice> = data
        .classes
        .iter()
        .flat_map(|c| for_class(data, &c.id, &Filter::default(), lang))
        .filter(|a| a.key != "not_enough_data")
        .collect();
    all.sort_by_key(|a| a.severity);
    all.truncate(limit);
    all
}

/// Titre court de la cible d'un conseil.
pub fn target_label(data: &Data, target: &Target, lang: Lang) -> String {
    match target {
        Target::Class(id) => data.class_label(id),
        Target::Student(id) => match data.student(id) {
            Some(s) => format!(
                "{} ({})",
                s.full_name(),
                data.class(&s.class_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("")
            ),
            None => tr(lang, "common.unknown"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    #[test]
    fn demo_produces_advice_in_every_language() {
        let d = demo_data(Lang::Fr);
        for lang in Lang::ALL {
            for c in &d.classes {
                let adv = for_class(&d, &c.id, &Filter::default(), lang);
                assert!(!adv.is_empty());
                for a in &adv {
                    let title = a.title(lang);
                    assert!(
                        !title.starts_with("advice."),
                        "traduction manquante : {} ({:?})",
                        a.key,
                        lang
                    );
                    assert!(
                        !a.body(lang).contains('{'),
                        "paramètre non remplacé : {} ({:?})",
                        a.key,
                        lang
                    );
                }
            }
            for s in &d.students {
                for a in for_student(&d, &s.id, &Filter::default(), lang) {
                    assert!(
                        !a.title(lang).starts_with("advice."),
                        "traduction manquante : {}",
                        a.key
                    );
                    assert!(
                        !a.body(lang).contains('{'),
                        "paramètre non remplacé : {} ({:?})",
                        a.key,
                        lang
                    );
                }
            }
        }
    }

    #[test]
    fn failing_student_gets_critical_advice() {
        let d = demo_data(Lang::Fr);
        let weakest = d
            .students
            .iter()
            .filter_map(|s| {
                stats::student_average(&d, &s.id, &Filter::default()).map(|a| (s.id.clone(), a))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(weakest.1 < 0.5, "la démo contient un élève en échec");
        let adv = for_student(&d, &weakest.0, &Filter::default(), Lang::Fr);
        assert_eq!(adv[0].severity, Severity::Critical);
    }
}
