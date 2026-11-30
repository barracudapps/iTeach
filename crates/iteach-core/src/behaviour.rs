//! Observations de comportement : traces factuelles (positives, points
//! d'attention, incidents) pour les réunions de parents, conseils de classe
//! et contacts PMS/CPMS. Fonctions pures : le texte passe par `tr`.
//!
//! Principe : on note des **faits** (« a poussé un camarade au rang »), pas
//! des jugements (« est agressif »). Aucun score n'est attribué à l'élève.

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::model::{new_id, Data, Id};

/// Nature d'une observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Positive,
    Concern,
    Incident,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Positive, Kind::Concern, Kind::Incident];

    pub fn id(self) -> &'static str {
        match self {
            Kind::Positive => "positive",
            Kind::Concern => "concern",
            Kind::Incident => "incident",
        }
    }
    pub fn key(self) -> String {
        format!("behaviour.kind.{}", self.id())
    }
    /// Étiquettes proposées pour cette nature (identifiants stables).
    pub fn tags(self) -> &'static [&'static str] {
        match self {
            Kind::Positive => &["participation", "effort", "helpful", "progress", "other"],
            Kind::Concern => &[
                "homework_missing",
                "material_missing",
                "late",
                "phone",
                "other",
            ],
            Kind::Incident => &[
                "disruptive",
                "conflict",
                "bullying_suspected",
                "phone",
                "other",
            ],
        }
    }
}

/// Clé de traduction d'une étiquette.
pub fn tag_key(tag: &str) -> String {
    format!("behaviour.tag.{tag}")
}

/// Étiquette signalant un soupçon de harcèlement.
pub const BULLYING: &str = "bullying_suspected";
/// Fenêtre (jours) du comptage des points d'attention.
pub const WINDOW_DAYS: i64 = 30;
/// Nombre de points d'attention / incidents dans la fenêtre qui déclenche « à suivre ».
pub const ATTENTION_THRESHOLD: u32 = 3;
/// Fenêtre (jours) dans laquelle un soupçon de harcèlement reste « à suivre ».
pub const BULLYING_DAYS: i64 = 60;

/// Une observation datée sur un élève.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub id: Id,
    pub student_id: Id,
    pub class_id: Id,
    pub date: NaiveDate,
    pub kind: Kind,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Faits observés (pas de jugement).
    #[serde(default)]
    pub note: String,
    /// Suite donnée ou prévue.
    #[serde(default)]
    pub follow_up: String,
    #[serde(default)]
    pub parents_informed: bool,
}

/// Compteurs par nature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub positive: u32,
    pub concern: u32,
    pub incident: u32,
}

impl Counts {
    pub fn total(&self) -> u32 {
        self.positive + self.concern + self.incident
    }
    /// Points d'attention + incidents.
    pub fn negative(&self) -> u32 {
        self.concern + self.incident
    }
    fn add(&mut self, kind: Kind) {
        match kind {
            Kind::Positive => self.positive += 1,
            Kind::Concern => self.concern += 1,
            Kind::Incident => self.incident += 1,
        }
    }
}

/// Ajoute une observation (étiquette facultative) ; renvoie son identifiant,
/// ou `None` si l'élève n'existe pas.
pub fn add(
    data: &mut Data,
    student_id: &str,
    kind: Kind,
    tag: Option<&str>,
    date: NaiveDate,
) -> Option<Id> {
    let class_id = data.student(student_id)?.class_id.clone();
    let id = new_id();
    data.observations.push(Observation {
        id: id.clone(),
        student_id: student_id.to_string(),
        class_id,
        date,
        kind,
        tags: tag.map(|t| vec![t.to_string()]).unwrap_or_default(),
        note: String::new(),
        follow_up: String::new(),
        parents_informed: false,
    });
    Some(id)
}

/// Observations d'un élève, de la plus récente à la plus ancienne.
pub fn of_student<'a>(data: &'a Data, student_id: &str) -> Vec<&'a Observation> {
    let mut v: Vec<&Observation> = data
        .observations
        .iter()
        .filter(|o| o.student_id == student_id)
        .collect();
    v.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
    v
}

/// Observations d'une classe (ou de toutes), filtrées par nature, de la plus
/// récente à la plus ancienne.
pub fn recent<'a>(
    data: &'a Data,
    class_id: Option<&str>,
    kind: Option<Kind>,
    limit: usize,
) -> Vec<&'a Observation> {
    let mut v: Vec<&Observation> = data
        .observations
        .iter()
        .filter(|o| class_id.is_none_or(|c| o.class_id == c))
        .filter(|o| kind.is_none_or(|k| o.kind == k))
        .collect();
    v.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
    v.truncate(limit);
    v
}

fn in_range<'a>(
    data: &'a Data,
    student_id: &'a str,
    from: NaiveDate,
    to: NaiveDate,
) -> impl Iterator<Item = &'a Observation> {
    data.observations
        .iter()
        .filter(move |o| o.student_id == student_id && o.date >= from && o.date <= to)
}

/// Compteurs par nature d'un élève entre `from` et `to` (inclus).
pub fn counts(data: &Data, student_id: &str, from: NaiveDate, to: NaiveDate) -> Counts {
    let mut c = Counts::default();
    for o in in_range(data, student_id, from, to) {
        c.add(o.kind);
    }
    c
}

/// Compteurs par étiquette d'un élève entre `from` et `to` (inclus).
pub fn tag_counts(
    data: &Data,
    student_id: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> BTreeMap<String, u32> {
    let mut m = BTreeMap::new();
    for o in in_range(data, student_id, from, to) {
        for t in &o.tags {
            *m.entry(t.clone()).or_insert(0) += 1;
        }
    }
    m
}

/// Compteurs d'un élève sur une période de bulletin (ou toute l'année).
pub fn period_counts(
    data: &Data,
    student_id: &str,
    class_id: &str,
    period: Option<&str>,
    today: NaiveDate,
) -> Counts {
    let (from, to) = crate::bulletin::attendance_range(data, class_id, period, today);
    counts(data, student_id, from, to)
}

/// Synthèse d'une classe sur une plage de dates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassSummary {
    pub counts: Counts,
    /// Élèves ayant au moins une observation dans la plage.
    pub students_observed: usize,
    /// Élèves « à suivre » (voir [`needs_attention`]).
    pub students_attention: usize,
    /// Étiquette la plus fréquente (hors « other »).
    pub top_tag: Option<(String, u32)>,
}

pub fn class_summary(
    data: &Data,
    class_id: &str,
    from: NaiveDate,
    to: NaiveDate,
    today: NaiveDate,
) -> ClassSummary {
    let mut s = ClassSummary::default();
    let mut tags: BTreeMap<String, u32> = BTreeMap::new();
    for st in data.students_of(class_id) {
        let c = counts(data, &st.id, from, to);
        if c.total() > 0 {
            s.students_observed += 1;
        }
        s.counts.positive += c.positive;
        s.counts.concern += c.concern;
        s.counts.incident += c.incident;
        for (t, n) in tag_counts(data, &st.id, from, to) {
            if t != "other" {
                *tags.entry(t).or_insert(0) += n;
            }
        }
        if needs_attention(data, &st.id, today) {
            s.students_attention += 1;
        }
    }
    s.top_tag = tags
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
    s
}

/// Raison pour laquelle un élève est « à suivre ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Soupçon de harcèlement récent.
    Bullying,
    /// Au moins [`ATTENTION_THRESHOLD`] points d'attention / incidents récents.
    Repeated(u32),
}

/// Raisons pour lesquelles un élève est « à suivre » (vide = rien à signaler).
pub fn attention_reasons(data: &Data, student_id: &str, today: NaiveDate) -> Vec<Reason> {
    let mut out = Vec::new();
    let b_from = today - Duration::days(BULLYING_DAYS);
    if in_range(data, student_id, b_from, today).any(|o| o.tags.iter().any(|t| t == BULLYING)) {
        out.push(Reason::Bullying);
    }
    let from = today - Duration::days(WINDOW_DAYS - 1);
    let n = counts(data, student_id, from, today).negative();
    if n >= ATTENTION_THRESHOLD {
        out.push(Reason::Repeated(n));
    }
    out
}

/// L'élève mérite-t-il un suivi (≥ 3 points d'attention/incidents en 30 jours
/// ou un soupçon de harcèlement récent) ?
pub fn needs_attention(data: &Data, student_id: &str, today: NaiveDate) -> bool {
    !attention_reasons(data, student_id, today).is_empty()
}

/// Élèves à suivre d'une classe (ou de toutes), avec leurs raisons.
pub fn attention_list(
    data: &Data,
    class_id: Option<&str>,
    today: NaiveDate,
) -> Vec<(Id, Vec<Reason>)> {
    data.students
        .iter()
        .filter(|s| class_id.is_none_or(|c| s.class_id == c))
        .filter_map(|s| {
            let r = attention_reasons(data, &s.id, today);
            (!r.is_empty()).then(|| (s.id.clone(), r))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::i18n::{keys, tr, Lang};

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn setup() -> (Data, Id, Id) {
        let mut data = demo_data(Lang::Fr);
        data.observations.clear();
        let cid = data.classes[0].id.clone();
        let sid = data.students_of(&cid)[0].id.clone();
        (data, cid, sid)
    }

    #[test]
    fn add_and_sort() {
        let (mut data, cid, sid) = setup();
        add(&mut data, &sid, Kind::Positive, Some("effort"), d(11, 2)).unwrap();
        add(&mut data, &sid, Kind::Concern, None, d(11, 20)).unwrap();
        assert!(add(&mut data, "nobody", Kind::Concern, None, d(11, 20)).is_none());
        let v = of_student(&data, &sid);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].date, d(11, 20));
        assert_eq!(v[0].class_id, cid);
        assert_eq!(v[1].tags, vec!["effort".to_string()]);
        assert_eq!(recent(&data, Some(&cid), Some(Kind::Positive), 5).len(), 1);
        assert_eq!(recent(&data, None, None, 1).len(), 1);
    }

    #[test]
    fn counts_by_range_and_tag() {
        let (mut data, _, sid) = setup();
        add(&mut data, &sid, Kind::Positive, Some("effort"), d(10, 1)).unwrap();
        add(&mut data, &sid, Kind::Concern, Some("late"), d(11, 5)).unwrap();
        add(&mut data, &sid, Kind::Incident, Some("late"), d(11, 6)).unwrap();
        let c = counts(&data, &sid, d(11, 1), d(11, 30));
        assert_eq!((c.positive, c.concern, c.incident), (0, 1, 1));
        assert_eq!(counts(&data, &sid, d(9, 1), d(11, 30)).total(), 3);
        let t = tag_counts(&data, &sid, d(11, 1), d(11, 30));
        assert_eq!(t.get("late"), Some(&2));
        assert_eq!(t.get("effort"), None);
    }

    #[test]
    fn attention_rules() {
        let (mut data, cid, sid) = setup();
        let today = d(11, 26);
        add(&mut data, &sid, Kind::Concern, None, d(11, 2)).unwrap();
        add(&mut data, &sid, Kind::Concern, None, d(11, 10)).unwrap();
        assert!(!needs_attention(&data, &sid, today));
        add(&mut data, &sid, Kind::Incident, None, d(11, 20)).unwrap();
        assert_eq!(
            attention_reasons(&data, &sid, today),
            vec![Reason::Repeated(3)]
        );
        // Hors fenêtre : ne compte plus.
        assert!(!needs_attention(&data, &sid, d(12, 20)));
        // Un soupçon de harcèlement suffit.
        let other = data.students_of(&cid)[1].id.clone();
        add(&mut data, &other, Kind::Incident, Some(BULLYING), d(11, 1)).unwrap();
        assert_eq!(
            attention_reasons(&data, &other, today),
            vec![Reason::Bullying]
        );
        assert_eq!(attention_list(&data, Some(&cid), today).len(), 2);
        let s = class_summary(&data, &cid, d(11, 1), d(11, 30), today);
        assert_eq!(s.students_observed, 2);
        assert_eq!(s.students_attention, 2);
        assert_eq!(s.counts.incident, 2);
        assert_eq!(s.top_tag.map(|t| t.0), Some(BULLYING.to_string()));
    }

    #[test]
    fn removed_with_student_and_class() {
        let (mut data, cid, sid) = setup();
        add(&mut data, &sid, Kind::Positive, None, d(11, 2)).unwrap();
        let other = data.students_of(&cid)[1].id.clone();
        add(&mut data, &other, Kind::Positive, None, d(11, 2)).unwrap();
        data.remove_student(&sid);
        assert_eq!(data.observations.len(), 1);
        data.remove_class(&cid);
        assert!(data.observations.is_empty());
    }

    #[test]
    fn tags_are_translated() {
        for k in Kind::ALL {
            assert_ne!(tr(Lang::Fr, &k.key()), k.key());
            for t in k.tags() {
                for l in Lang::ALL {
                    assert_ne!(tr(l, &tag_key(t)), tag_key(t), "{t} {}", l.code());
                }
            }
        }
        assert!(keys(Lang::En).contains(&"behaviour.title"));
    }

    #[test]
    fn serde_defaults() {
        let o: Observation = serde_json::from_str(
            r#"{"id":"a","student_id":"s","class_id":"c","date":"2026-11-02","kind":"concern"}"#,
        )
        .unwrap();
        assert!(o.tags.is_empty() && !o.parents_informed);
    }
}
