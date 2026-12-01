//! Élèves à suivre : détection précoce, explicable, du décrochage.
//!
//! Aide à la décision fondée **uniquement** sur les données encodées
//! (résultats, présences, contacts, besoins). Aucune boîte noire : chaque
//! indicateur a un poids fixe (constantes ci-dessous) et une explication
//! chiffrée traduite ; le score est la somme des poids, plafonnée à 100.
//!
//! Les arguments des explications sont des entiers (pourcentages, jours,
//! compteurs) afin d'être indépendants de la langue ; la traduction se fait
//! avec [`crate::i18n::tr_args`] sur la clé fournie.

use crate::attendance;
use crate::behaviour::{self, Reason};
use crate::model::{Data, GradeValue, Id};
use crate::pia;
use crate::stats::{self, Filter};
use chrono::{Duration, NaiveDate};

/// Score minimal du niveau « à suivre ».
pub const WATCH_SCORE: u32 = 15;
/// Score minimal du niveau « préoccupant ».
pub const CONCERN_SCORE: u32 = 35;
/// Score minimal du niveau « prioritaire ».
pub const URGENT_SCORE: u32 = 60;

/// Nombre d'évaluations récentes examinées pour la tendance.
pub const TREND_WINDOW: usize = 6;
/// Nombre minimal d'évaluations pour calculer une tendance.
pub const TREND_MIN: usize = 4;
/// Recul (en part du total) entre première et seconde moitié : −10 points de %.
pub const TREND_DROP: f64 = 0.10;
/// Chute brutale : dernière note ≥ 20 points de % sous la moyenne des précédentes.
pub const SUDDEN_DROP: f64 = 0.20;
/// Fenêtre (jours) de comptage des échecs récents.
pub const RECENT_DAYS: i64 = 30;
/// Retards cumulés (année) à partir desquels on signale.
pub const LATES_THRESHOLD: u32 = 5;
/// Notes « absent » à partir desquelles on signale.
pub const ABSENT_GRADES_THRESHOLD: usize = 2;
/// Jours sans contact avec les parents avant de suggérer d'en prendre un.
pub const CONTACT_DAYS: i64 = 60;
/// Nombre minimal de notes pour une moyenne exploitable.
pub const MIN_GRADES: usize = 2;

/// Poids des indicateurs.
pub mod weight {
    pub const AVERAGE_LOW: u32 = 25;
    /// Moyenne à plus de 15 points de % sous le seuil.
    pub const AVERAGE_VERY_LOW: u32 = 35;
    pub const TREND: u32 = 15;
    pub const SUDDEN_DROP: u32 = 15;
    /// Par évaluation échouée récemment (maximum 3 comptées).
    pub const FAILED_EACH: u32 = 8;
    pub const UNJUSTIFIED: u32 = 15;
    /// Seuil de signalement atteint.
    pub const UNJUSTIFIED_REPORT: u32 = 25;
    pub const LATES: u32 = 5;
    pub const ABSENT_GRADES: u32 = 10;
    pub const NO_CONTACT: u32 = 8;
    pub const NEEDS_NO_PIA: u32 = 6;
    /// Points d'attention / incidents répétés (observations, 30 jours).
    pub const OBSERVATIONS: u32 = 12;
    /// Soupçon de harcèlement noté dans les observations (60 jours).
    pub const BULLYING: u32 = 20;
}

/// Niveau de suivi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    None,
    Watch,
    Concern,
    Urgent,
}

impl Level {
    pub fn from_score(score: u32) -> Level {
        if score >= URGENT_SCORE {
            Level::Urgent
        } else if score >= CONCERN_SCORE {
            Level::Concern
        } else if score >= WATCH_SCORE {
            Level::Watch
        } else {
            Level::None
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Level::None => "none",
            Level::Watch => "watch",
            Level::Concern => "concern",
            Level::Urgent => "urgent",
        }
    }
    pub fn key(self) -> String {
        format!("risk.level_{}", self.id())
    }
}

/// Type d'indicateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    LowAverage,
    Trend,
    SuddenDrop,
    FailedRecent,
    Absences,
    Lates,
    AbsentGrades,
    NoContact,
    NeedsNoPia,
    Observations,
    Bullying,
}

/// Indicateur détecté : poids, clé de traduction et paramètres.
#[derive(Clone, Debug, PartialEq)]
pub struct Signal {
    pub kind: SignalKind,
    pub weight: u32,
    pub key: String,
    pub args: Vec<(String, String)>,
}

impl Signal {
    fn new(kind: SignalKind, weight: u32, key: &str, args: &[(&str, i64)]) -> Signal {
        Signal {
            kind,
            weight,
            key: format!("risk.sig_{key}"),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }
}

/// Traduit une clé accompagnée de ses paramètres (signal ou suggestion).
pub fn text(lang: crate::i18n::Lang, key: &str, args: &[(String, String)]) -> String {
    let a: Vec<(&str, String)> = args.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    crate::i18n::tr_args(lang, key, &a)
}

impl Signal {
    /// Explication chiffrée dans la langue demandée.
    pub fn text(&self, lang: crate::i18n::Lang) -> String {
        text(lang, &self.key, &self.args)
    }
}

/// Suggestion d'action concrète : clé de traduction et paramètres.
pub type Suggestion = (String, Vec<(String, String)>);

/// Évaluation d'un élève.
#[derive(Clone, Debug, PartialEq)]
pub struct Assessment {
    pub score: u32,
    pub level: Level,
    /// Indicateurs, du plus lourd au plus léger.
    pub signals: Vec<Signal>,
    pub suggestions: Vec<Suggestion>,
}

impl Assessment {
    /// Indicateur principal (le plus lourd).
    pub fn main_signal(&self) -> Option<&Signal> {
        self.signals.first()
    }
}

fn pct(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Analyse un élève à la date `today` (évaluations futures ignorées).
pub fn assess(data: &Data, student_id: &str, today: NaiveDate) -> Assessment {
    let mut signals: Vec<Signal> = vec![];
    let Some(student) = data.student(student_id) else {
        return Assessment {
            score: 0,
            level: Level::None,
            signals,
            suggestions: vec![],
        };
    };
    let threshold = data.profile.pass_threshold;
    let filter = Filter::default();

    // Résultats chronologiques (évaluations sommatives passées, note chiffrée).
    let series: Vec<(NaiveDate, f64)> = data
        .evaluations_of(&student.class_id)
        .into_iter()
        .filter(|e| filter.accepts(e) && e.date <= today)
        .filter_map(|e| stats::grade_ratio(data, e, student_id).map(|r| (e.date, r)))
        .collect();
    let ratios: Vec<f64> = series.iter().map(|(_, r)| *r).collect();

    // (1) Moyenne sous le seuil de réussite.
    if ratios.len() >= MIN_GRADES {
        if let Some(avg) = stats::student_average(data, student_id, &filter) {
            if avg < threshold {
                let w = if avg < threshold - 0.15 {
                    weight::AVERAGE_VERY_LOW
                } else {
                    weight::AVERAGE_LOW
                };
                signals.push(Signal::new(
                    SignalKind::LowAverage,
                    w,
                    "low_average",
                    &[("avg", pct(avg)), ("threshold", pct(threshold))],
                ));
            }
        }
    }

    // (2) Tendance à la baisse sur les dernières évaluations.
    let recent: &[f64] = &ratios[ratios.len().saturating_sub(TREND_WINDOW)..];
    if recent.len() >= TREND_MIN {
        let half = recent.len() / 2;
        let first = mean(&recent[..half]);
        let second = mean(&recent[recent.len() - half..]);
        if first - second >= TREND_DROP - 1e-9 {
            signals.push(Signal::new(
                SignalKind::Trend,
                weight::TREND,
                "trend",
                &[
                    ("from", pct(first)),
                    ("to", pct(second)),
                    ("n", recent.len() as i64),
                ],
            ));
        }
    }

    // (3) Chute brutale de la dernière note.
    if ratios.len() >= 3 {
        let last = ratios[ratios.len() - 1];
        let before = mean(&ratios[..ratios.len() - 1]);
        if before - last >= SUDDEN_DROP - 1e-9 {
            signals.push(Signal::new(
                SignalKind::SuddenDrop,
                weight::SUDDEN_DROP,
                "sudden_drop",
                &[("last", pct(last)), ("avg", pct(before))],
            ));
        }
    }

    // (4) Échecs dans les 30 derniers jours.
    let since = today - Duration::days(RECENT_DAYS);
    let failed = series
        .iter()
        .filter(|(d, r)| *d > since && *r < threshold)
        .count();
    if failed > 0 {
        signals.push(Signal::new(
            SignalKind::FailedRecent,
            weight::FAILED_EACH * failed.min(3) as u32,
            "failed_recent",
            &[("n", failed as i64), ("days", RECENT_DAYS)],
        ));
    }

    // (5) Absences injustifiées et retards (année scolaire).
    let c = attendance::year_counters(data, student_id, today);
    if c.unjustified >= attendance::WARN_THRESHOLD {
        let w = if c.unjustified >= attendance::REPORT_THRESHOLD {
            weight::UNJUSTIFIED_REPORT
        } else {
            weight::UNJUSTIFIED
        };
        signals.push(Signal::new(
            SignalKind::Absences,
            w,
            "absences",
            &[("n", c.unjustified as i64)],
        ));
    }
    if c.lates >= LATES_THRESHOLD {
        signals.push(Signal::new(
            SignalKind::Lates,
            weight::LATES,
            "lates",
            &[("n", c.lates as i64)],
        ));
    }

    // (6) Notes marquées « absent » (non justifié).
    let absent_grades = data
        .evaluations_of(&student.class_id)
        .into_iter()
        .filter(|e| filter.accepts(e) && e.date <= today)
        .filter(|e| {
            matches!(
                data.grade(&e.id, student_id).map(|g| g.value),
                Some(GradeValue::Absent)
            )
        })
        .count();
    if absent_grades >= ABSENT_GRADES_THRESHOLD {
        signals.push(Signal::new(
            SignalKind::AbsentGrades,
            weight::ABSENT_GRADES,
            "absent_grades",
            &[("n", absent_grades as i64)],
        ));
    }

    // (6b) Observations de comportement : incidents répétés, soupçon de harcèlement.
    for reason in behaviour::attention_reasons(data, student_id, today) {
        signals.push(match reason {
            Reason::Bullying => Signal::new(
                SignalKind::Bullying,
                weight::BULLYING,
                "bullying",
                &[("days", behaviour::BULLYING_DAYS)],
            ),
            Reason::Repeated(n) => Signal::new(
                SignalKind::Observations,
                weight::OBSERVATIONS,
                "observations",
                &[("n", n as i64), ("days", behaviour::WINDOW_DAYS)],
            ),
        });
    }

    // (7) Devoirs : le journal de classe ne donne pas de données par élève → ignoré.

    // (8) Aucun contact avec les parents alors que d'autres signaux existent.
    let has_other = !signals.is_empty();
    let last_contact = data
        .contacts_of(student_id)
        .iter()
        .map(|c| c.at.date())
        .max();
    let days_since = last_contact.map(|d| (today - d).num_days());
    let no_contact = days_since.is_none_or(|d| d > CONTACT_DAYS);
    if has_other && no_contact {
        signals.push(match days_since {
            Some(d) => Signal::new(
                SignalKind::NoContact,
                weight::NO_CONTACT,
                "no_contact",
                &[("days", d)],
            ),
            None => Signal::new(
                SignalKind::NoContact,
                weight::NO_CONTACT,
                "no_contact_never",
                &[("days", CONTACT_DAYS)],
            ),
        });
    }

    // (9) Besoins déclarés sans PIA.
    let needs_pia = !student.needs.is_empty() && pia::pia_of(data, student_id).is_none();
    if needs_pia {
        signals.push(Signal::new(
            SignalKind::NeedsNoPia,
            weight::NEEDS_NO_PIA,
            "needs_no_pia",
            &[("n", student.needs.len() as i64)],
        ));
    }

    signals.sort_by_key(|s| std::cmp::Reverse(s.weight));
    let score = signals.iter().map(|s| s.weight).sum::<u32>().min(100);
    let level = Level::from_score(score);

    let has = |k: SignalKind| signals.iter().any(|s| s.kind == k);
    let academic = has(SignalKind::LowAverage)
        || has(SignalKind::FailedRecent)
        || has(SignalKind::Trend)
        || has(SignalKind::SuddenDrop);
    let mut suggestions: Vec<Suggestion> = vec![];
    let mut add = |k: &str| suggestions.push((format!("risk.sug_{k}"), vec![]));
    if level >= Level::Watch {
        if no_contact {
            add("contact_parents");
        }
        if academic {
            add("interview");
        }
        if has(SignalKind::LowAverage) || has(SignalKind::FailedRecent) {
            add("remediation");
        }
        if has(SignalKind::Bullying) {
            add("bullying");
        }
        if level >= Level::Concern || c.unjustified >= attendance::REPORT_THRESHOLD {
            add("guidance");
        }
    }
    if needs_pia {
        add("pia");
    }
    if level >= Level::Urgent {
        add("council");
    }

    Assessment {
        score,
        level,
        signals,
        suggestions,
    }
}

/// Tous les élèves d'une classe, du score le plus élevé au plus faible
/// (à score égal : ordre alphabétique).
pub fn class_overview(data: &Data, class_id: &str, today: NaiveDate) -> Vec<(Id, Assessment)> {
    let mut v: Vec<(Id, Assessment)> = data
        .students_of(class_id)
        .iter()
        .map(|s| (s.id.clone(), assess(data, &s.id, today)))
        .collect();
    v.sort_by_key(|(_, a)| std::cmp::Reverse(a.score)); // tri stable : alphabétique conservé
    v
}

/// Élèves à suivre de toutes les classes (niveau ≥ « à suivre »), au plus `limit`.
pub fn watchlist(data: &Data, today: NaiveDate, limit: usize) -> Vec<(Id, Assessment)> {
    let mut v: Vec<(Id, Assessment)> = data
        .classes
        .iter()
        .flat_map(|c| class_overview(data, &c.id, today))
        .filter(|(_, a)| a.level > Level::None)
        .collect();
    v.sort_by_key(|(_, a)| std::cmp::Reverse(a.score));
    v.truncate(limit);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attendance::{Half, Mark, Record};
    use crate::demo::demo_data;
    use crate::i18n::Lang;
    use crate::model::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
    }

    /// Démo vidée de ses notes, présences, contacts et PIA.
    fn blank() -> (Data, Id, Id) {
        let mut d = demo_data(Lang::Fr);
        d.evaluations.clear();
        d.grades.clear();
        d.attendance.clear();
        d.contacts.clear();
        d.pias.clear();
        d.observations.clear();
        for s in &mut d.students {
            s.needs.clear();
        }
        let s = d.students[0].clone();
        (d, s.id, s.class_id)
    }

    /// Ajoute une évaluation sur 20 `days_ago` jours avant aujourd'hui.
    fn add(d: &mut Data, class: &str, student: &str, days_ago: i64, score: f64) {
        let id = new_id();
        d.evaluations.push(Evaluation {
            id: id.clone(),
            class_id: class.into(),
            subject: "Maths".into(),
            title: format!("E{days_ago}"),
            date: today() - Duration::days(days_ago),
            kind: EvalKind::Interro,
            max: 20.0,
            weight: 1.0,
            period: String::new(),
        });
        d.set_grade(&id, student, Some(GradeValue::Score(score)));
    }

    fn kinds(a: &Assessment) -> Vec<SignalKind> {
        a.signals.iter().map(|s| s.kind).collect()
    }

    #[test]
    fn healthy_student_has_no_signal() {
        let (mut d, s, c) = blank();
        for (i, n) in [14.0, 15.0, 14.0, 16.0].iter().enumerate() {
            add(&mut d, &c, &s, 100 - i as i64 * 20, *n);
        }
        let a = assess(&d, &s, today());
        assert!(a.signals.is_empty());
        assert_eq!(a.level, Level::None);
        assert_eq!(a.score, 0);
    }

    #[test]
    fn low_average_is_flagged_with_numbers() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, 90, 8.0);
        add(&mut d, &c, &s, 80, 9.0);
        let a = assess(&d, &s, today());
        let sig = a
            .signals
            .iter()
            .find(|x| x.kind == SignalKind::LowAverage)
            .unwrap();
        assert_eq!(sig.weight, weight::AVERAGE_LOW);
        let txt = sig.text(Lang::Fr);
        assert!(txt.contains("43") && txt.contains("50"), "{txt}");
        assert!(a
            .suggestions
            .iter()
            .any(|(k, _)| k == "risk.sug_remediation"));
    }

    #[test]
    fn very_low_average_weighs_more() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, 90, 3.0);
        add(&mut d, &c, &s, 80, 4.0);
        let a = assess(&d, &s, today());
        assert_eq!(
            a.signals
                .iter()
                .find(|x| x.kind == SignalKind::LowAverage)
                .unwrap()
                .weight,
            weight::AVERAGE_VERY_LOW
        );
    }

    #[test]
    fn single_grade_is_not_enough_for_average() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, 90, 3.0);
        assert!(!kinds(&assess(&d, &s, today())).contains(&SignalKind::LowAverage));
    }

    #[test]
    fn downward_trend_detected() {
        let (mut d, s, c) = blank();
        // Moyenne globale au-dessus du seuil, mais recul de 80 % → 60 %.
        for (i, n) in [16.0, 16.0, 16.0, 12.0, 12.0, 12.0].iter().enumerate() {
            add(&mut d, &c, &s, 150 - i as i64 * 20, *n);
        }
        let a = assess(&d, &s, today());
        assert!(kinds(&a).contains(&SignalKind::Trend));
        assert!(!kinds(&a).contains(&SignalKind::LowAverage));
    }

    #[test]
    fn stable_results_have_no_trend() {
        let (mut d, s, c) = blank();
        for (i, n) in [15.0, 14.0, 15.0, 14.0, 15.0].iter().enumerate() {
            add(&mut d, &c, &s, 150 - i as i64 * 20, *n);
        }
        assert!(!kinds(&assess(&d, &s, today())).contains(&SignalKind::Trend));
    }

    #[test]
    fn sudden_drop_detected() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, 120, 16.0);
        add(&mut d, &c, &s, 100, 15.0);
        add(&mut d, &c, &s, 80, 16.0);
        add(&mut d, &c, &s, 60, 10.0);
        assert!(kinds(&assess(&d, &s, today())).contains(&SignalKind::SuddenDrop));
    }

    #[test]
    fn recent_failures_counted_in_window_only() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, 90, 5.0); // trop ancien
        add(&mut d, &c, &s, 20, 6.0);
        add(&mut d, &c, &s, 10, 7.0);
        let a = assess(&d, &s, today());
        let sig = a
            .signals
            .iter()
            .find(|x| x.kind == SignalKind::FailedRecent)
            .unwrap();
        assert_eq!(sig.weight, 2 * weight::FAILED_EACH);
        assert!(sig.args.contains(&("n".into(), "2".into())));
    }

    #[test]
    fn future_evaluations_ignored() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, -5, 2.0);
        add(&mut d, &c, &s, -3, 2.0);
        assert!(assess(&d, &s, today()).signals.is_empty());
    }

    fn absent(d: &mut Data, s: &str, n: i64, mark: Mark) {
        for i in 0..n {
            d.attendance.push(Record {
                student_id: s.into(),
                date: today() - Duration::days(i + 1),
                half: Half::Am,
                slot_id: None,
                mark,
                minutes_late: 5,
                note: String::new(),
            });
        }
    }

    #[test]
    fn unjustified_absences_and_lates() {
        let (mut d, s, _) = blank();
        absent(&mut d, &s, 5, Mark::Absent);
        let a = assess(&d, &s, today());
        let sig = a
            .signals
            .iter()
            .find(|x| x.kind == SignalKind::Absences)
            .unwrap();
        assert_eq!(sig.weight, weight::UNJUSTIFIED);
        let (mut d, s, _) = blank();
        absent(&mut d, &s, 9, Mark::Absent);
        let a = assess(&d, &s, today());
        assert_eq!(
            a.signals
                .iter()
                .find(|x| x.kind == SignalKind::Absences)
                .unwrap()
                .weight,
            weight::UNJUSTIFIED_REPORT
        );
        assert!(a.suggestions.iter().any(|(k, _)| k == "risk.sug_guidance"));
        let (mut d, s, _) = blank();
        absent(&mut d, &s, 5, Mark::Late);
        assert!(kinds(&assess(&d, &s, today())).contains(&SignalKind::Lates));
        let (mut d, s, _) = blank();
        absent(&mut d, &s, 20, Mark::Excused);
        assert!(assess(&d, &s, today()).signals.is_empty());
    }

    #[test]
    fn absent_grades_counted() {
        let (mut d, s, c) = blank();
        for i in 0..2 {
            add(&mut d, &c, &s, 40 + i, 10.0);
        }
        let ids: Vec<Id> = d.evaluations.iter().map(|e| e.id.clone()).collect();
        for id in ids {
            d.set_grade(&id, &s, Some(GradeValue::Absent));
        }
        assert!(kinds(&assess(&d, &s, today())).contains(&SignalKind::AbsentGrades));
    }

    #[test]
    fn missing_parent_contact_only_with_other_signals() {
        let (d, s, _) = blank();
        assert!(assess(&d, &s, today()).signals.is_empty());
        let (mut d, s, _) = blank();
        absent(&mut d, &s, 6, Mark::Absent);
        let a = assess(&d, &s, today());
        assert!(kinds(&a).contains(&SignalKind::NoContact));
        assert!(a
            .suggestions
            .iter()
            .any(|(k, _)| k == "risk.sug_contact_parents"));
        // Un contact récent supprime le signal.
        d.contacts.push(ParentContact {
            id: new_id(),
            student_id: s.clone(),
            at: (today() - Duration::days(10))
                .and_hms_opt(10, 0, 0)
                .unwrap(),
            channel: ContactChannel::default(),
            summary: "Appel".into(),
            follow_up: String::new(),
        });
        assert!(!kinds(&assess(&d, &s, today())).contains(&SignalKind::NoContact));
        // Un contact ancien le rétablit, avec le nombre de jours.
        d.contacts[0].at = (today() - Duration::days(90))
            .and_hms_opt(10, 0, 0)
            .unwrap();
        let a = assess(&d, &s, today());
        let sig = a
            .signals
            .iter()
            .find(|x| x.kind == SignalKind::NoContact)
            .unwrap();
        assert!(sig.args.contains(&("days".into(), "90".into())));
    }

    #[test]
    fn needs_without_pia_suggests_pia() {
        let (mut d, s, _) = blank();
        d.students[0].needs = vec![crate::learning::LearningNeed::Dyslexia];
        let a = assess(&d, &s, today());
        assert!(kinds(&a).contains(&SignalKind::NeedsNoPia));
        assert!(a.suggestions.iter().any(|(k, _)| k == "risk.sug_pia"));
        assert_eq!(a.level, Level::None);
        // Avec un PIA, plus de signal.
        pia::create_for(&mut d, &s, today(), Lang::Fr);
        assert!(!kinds(&assess(&d, &s, today())).contains(&SignalKind::NeedsNoPia));
    }

    #[test]
    fn cumulated_signals_reach_urgent_and_cap_at_100() {
        let (mut d, s, c) = blank();
        for (i, n) in [14.0, 14.0, 8.0, 4.0, 3.0, 2.0].iter().enumerate() {
            add(&mut d, &c, &s, 50 - i as i64 * 7, *n);
        }
        absent(&mut d, &s, 10, Mark::Absent);
        let a = assess(&d, &s, today());
        assert_eq!(a.level, Level::Urgent);
        assert!(a.score <= 100);
        assert!(a.suggestions.iter().any(|(k, _)| k == "risk.sug_council"));
        assert!(a.signals.windows(2).all(|w| w[0].weight >= w[1].weight));
    }

    #[test]
    fn repeated_incidents_and_bullying_are_signalled() {
        use crate::behaviour::{self, Kind, BULLYING};
        let (mut d, s, _) = blank();
        for i in 0..2 {
            behaviour::add(
                &mut d,
                &s,
                Kind::Incident,
                None,
                today() - Duration::days(i),
            );
        }
        assert!(assess(&d, &s, today()).signals.is_empty());
        behaviour::add(&mut d, &s, Kind::Concern, None, today() - Duration::days(5));
        let a = assess(&d, &s, today());
        assert_eq!(
            kinds(&a),
            vec![SignalKind::Observations, SignalKind::NoContact]
        );
        assert!(a.signals[0].args.contains(&("n".into(), "3".into())));
        // Des observations positives ne comptent pas.
        let (mut d, s, _) = blank();
        for i in 0..5 {
            behaviour::add(
                &mut d,
                &s,
                Kind::Positive,
                None,
                today() - Duration::days(i),
            );
        }
        assert!(assess(&d, &s, today()).signals.is_empty());
        // Soupçon de harcèlement : signal propre et suggestion du protocole.
        behaviour::add(
            &mut d,
            &s,
            Kind::Concern,
            Some(BULLYING),
            today() - Duration::days(10),
        );
        let a = assess(&d, &s, today());
        assert!(kinds(&a).contains(&SignalKind::Bullying));
        assert_eq!(a.level, Level::Watch);
        assert!(a.suggestions.iter().any(|(k, _)| k == "risk.sug_bullying"));
        for lang in Lang::ALL {
            for sig in &a.signals {
                assert!(!sig.text(lang).contains('{'));
            }
        }
    }

    #[test]
    fn unknown_student_is_neutral() {
        let (d, _, _) = blank();
        let a = assess(&d, "nope", today());
        assert_eq!((a.score, a.level), (0, Level::None));
    }

    #[test]
    fn overview_and_watchlist_sorted() {
        let (mut d, s, c) = blank();
        add(&mut d, &c, &s, 20, 3.0);
        add(&mut d, &c, &s, 10, 4.0);
        let o = class_overview(&d, &c, today());
        assert_eq!(o.len(), d.students_of(&c).len());
        assert_eq!(o[0].0, s);
        assert!(o.windows(2).all(|w| w[0].1.score >= w[1].1.score));
        let w = watchlist(&d, today(), 3);
        assert!(w.len() <= 3);
        assert_eq!(w[0].0, s);
        assert!(w.iter().all(|(_, a)| a.level > Level::None));
    }

    #[test]
    fn demo_texts_exist_in_every_language() {
        let d = demo_data(Lang::Fr);
        for lang in Lang::ALL {
            for (_, a) in watchlist(&d, today(), 50) {
                for s in &a.signals {
                    let t = s.text(lang);
                    assert!(!t.starts_with("risk."), "{}", s.key);
                    assert!(!t.contains('{'), "{t}");
                }
                for (k, args) in &a.suggestions {
                    assert!(!text(lang, k, args).starts_with("risk."), "{k}");
                }
            }
        }
    }
}
