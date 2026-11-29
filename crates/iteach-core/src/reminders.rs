//! Rappels et alertes : tâches, départ imminent (trajets), événements
//! proches (sorties, conseils de classe, réunions de parents, visites
//! médicales), points à encoder, suites à donner aux contacts parents.
//!
//! Le calcul est pur (date/heure passée en paramètre) : l'application
//! l'appelle régulièrement et affiche / notifie les alertes nouvelles.

use crate::model::{Data, EventKind, Id, TravelMode};
use crate::planning::{self, PlanItem};
use chrono::{Duration, NaiveDateTime};
use serde::{Deserialize, Serialize};

/// Tâche de l'enseignant (préparer, corriger, téléphoner…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub due: Option<NaiveDateTime>,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub class_id: Option<Id>,
    pub created: NaiveDateTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Departure,
    TaskOverdue,
    TaskDue,
    EventSoon,
    OutingTomorrow,
    GradesMissing,
    FollowUp,
    AttendanceWarning,
    AttendanceReport,
    PiaReview,
    OutingConsents,
}

impl AlertKind {
    pub fn id(self) -> &'static str {
        match self {
            AlertKind::Departure => "departure",
            AlertKind::TaskOverdue => "task_overdue",
            AlertKind::TaskDue => "task_due",
            AlertKind::EventSoon => "event_soon",
            AlertKind::OutingTomorrow => "outing_tomorrow",
            AlertKind::GradesMissing => "grades_missing",
            AlertKind::FollowUp => "follow_up",
            AlertKind::AttendanceWarning => "attendance_warning",
            AlertKind::AttendanceReport => "attendance_report",
            AlertKind::PiaReview => "pia_review",
            AlertKind::OutingConsents => "outing_consents",
        }
    }
    pub fn title_key(self) -> String {
        format!("alert.{}_title", self.id())
    }
    pub fn body_key(self) -> String {
        format!("alert.{}_body", self.id())
    }
    pub fn icon(self) -> &'static str {
        match self {
            AlertKind::Departure => "car",
            AlertKind::TaskOverdue | AlertKind::TaskDue => "check",
            AlertKind::EventSoon | AlertKind::OutingTomorrow => "calendar",
            AlertKind::GradesMissing => "edit",
            AlertKind::FollowUp => "message",
            AlertKind::AttendanceWarning | AlertKind::AttendanceReport => "check",
            AlertKind::PiaReview => "calendar",
            AlertKind::OutingConsents => "check",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    /// Identifiant stable (pour ne notifier / masquer qu'une fois).
    pub id: String,
    pub kind: AlertKind,
    pub at: NaiveDateTime,
    pub params: Vec<(String, String)>,
    /// Mérite une notification système maintenant.
    pub urgent: bool,
    /// Élément lié (évaluation, élève, événement, tâche) pour la navigation.
    pub target: Option<String>,
}

impl Alert {
    pub fn title(&self, lang: crate::i18n::Lang) -> String {
        let p: Vec<(&str, String)> = self
            .params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        crate::i18n::tr_args(lang, &self.kind.title_key(), &p)
    }
    pub fn body(&self, lang: crate::i18n::Lang) -> String {
        let p: Vec<(&str, String)> = self
            .params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        crate::i18n::tr_args(lang, &self.kind.body_key(), &p)
    }
}

fn hm(t: chrono::NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// Calcule les alertes à l'instant `now`.
pub fn compute(data: &Data, now: NaiveDateTime, mode: TravelMode) -> Vec<Alert> {
    let mut out = vec![];
    let today = now.date();
    let lead = data.profile.reminder_minutes.max(1) as i64;

    // Départs : trajets du jour à venir dans l'heure.
    let plan = planning::day_plan(data, today, None, mode, &planning::offline_travel);
    for item in &plan.items {
        if let PlanItem::Travel {
            to,
            leave_at,
            minutes: Some(m),
            late_by,
            ..
        } = item
        {
            let leave = today.and_time(*leave_at);
            let until = (leave - now).num_minutes();
            if (-5..=60).contains(&until) {
                out.push(Alert {
                    id: format!("departure:{}:{}", today, hm(*leave_at)),
                    kind: AlertKind::Departure,
                    at: leave,
                    params: vec![
                        ("time".into(), hm(*leave_at)),
                        ("to".into(), to.clone()),
                        ("minutes".into(), m.to_string()),
                        ("late".into(), late_by.to_string()),
                    ],
                    urgent: until <= lead,
                    target: None,
                });
            }
        }
    }

    // Tâches.
    for t in data.tasks.iter().filter(|t| !t.done) {
        if let Some(due) = t.due {
            let kind = if due < now {
                Some(AlertKind::TaskOverdue)
            } else if due - now <= Duration::hours(24) {
                Some(AlertKind::TaskDue)
            } else {
                None
            };
            if let Some(kind) = kind {
                out.push(Alert {
                    id: format!("task:{}:{}", t.id, kind.id()),
                    kind,
                    at: due,
                    params: vec![
                        ("title".into(), t.title.clone()),
                        ("time".into(), due.format("%d/%m %H:%M").to_string()),
                    ],
                    urgent: kind == AlertKind::TaskDue && due - now <= Duration::minutes(lead),
                    target: Some(t.id.clone()),
                });
            }
        }
    }

    // Événements proches.
    for e in &data.events {
        let until = e.start - now;
        if until > Duration::zero() && until <= Duration::hours(36) {
            let outing =
                matches!(e.kind, EventKind::Outing) && e.start.date() == today + Duration::days(1);
            out.push(Alert {
                id: format!("event:{}:{}", e.id, if outing { "eve" } else { "soon" }),
                kind: if outing {
                    AlertKind::OutingTomorrow
                } else {
                    AlertKind::EventSoon
                },
                at: e.start,
                params: vec![
                    ("title".into(), e.title.clone()),
                    ("time".into(), e.start.format("%d/%m %H:%M").to_string()),
                    (
                        "place".into(),
                        if e.place.label.is_empty() {
                            e.place.address.clone()
                        } else {
                            e.place.label.clone()
                        },
                    ),
                ],
                urgent: until <= Duration::minutes(lead.max(30)),
                target: Some(e.id.clone()),
            });
        }
    }

    // Points à encoder (évaluation passée depuis 2 jours, encodage incomplet).
    for ev in &data.evaluations {
        if ev.date + Duration::days(2) <= today && ev.date + Duration::days(30) >= today {
            let total = data.students_of(&ev.class_id).len();
            let done = data
                .grades
                .iter()
                .filter(|g| g.evaluation_id == ev.id)
                .count();
            if total > 0 && done < total {
                out.push(Alert {
                    id: format!("grades:{}", ev.id),
                    kind: AlertKind::GradesMissing,
                    at: ev.date.and_hms_opt(8, 0, 0).expect("heure"),
                    params: vec![
                        ("title".into(), ev.title.clone()),
                        (
                            "class".into(),
                            data.class(&ev.class_id)
                                .map(|c| c.name.clone())
                                .unwrap_or_default(),
                        ),
                        ("missing".into(), (total - done).to_string()),
                    ],
                    urgent: false,
                    target: Some(ev.id.clone()),
                });
            }
        }
    }

    // Suites à donner aux contacts parents (14 derniers jours).
    for c in data
        .contacts
        .iter()
        .filter(|c| !c.follow_up.trim().is_empty() && now - c.at <= Duration::days(14))
    {
        let name = data
            .student(&c.student_id)
            .map(|s| format!("{} {}", s.first_name, s.last_name))
            .unwrap_or_default();
        out.push(Alert {
            id: format!("follow:{}", c.id),
            kind: AlertKind::FollowUp,
            at: c.at,
            params: vec![
                ("name".into(), name),
                ("follow_up".into(), c.follow_up.clone()),
            ],
            urgent: false,
            target: Some(c.student_id.clone()),
        });
    }

    // Absences injustifiées : avertissement (5) puis seuil de signalement (9).
    for a in crate::attendance::alerts(data, today) {
        let (kind, tag) = match a.level {
            crate::attendance::Level::Warning => (AlertKind::AttendanceWarning, "warn"),
            crate::attendance::Level::Report => (AlertKind::AttendanceReport, "report"),
        };
        let name = data
            .student(&a.student_id)
            .map(|s| s.full_name())
            .unwrap_or_default();
        out.push(Alert {
            id: format!("attendance:{}:{}", a.student_id, tag),
            kind,
            at: today.and_hms_opt(8, 0, 0).expect("heure"),
            params: vec![
                ("name".into(), name),
                ("count".into(), a.unjustified.to_string()),
                (
                    "threshold".into(),
                    crate::attendance::REPORT_THRESHOLD.to_string(),
                ),
            ],
            urgent: false,
            target: Some(a.student_id.clone()),
        });
    }

    // Réunions d'évaluation du PIA (dans les 7 jours, ou passées depuis moins d'un mois).
    for p in crate::pia::due_reviews(data, today, 7) {
        let Some(review) = p.review else { continue };
        if review + Duration::days(30) < today {
            continue;
        }
        let name = data
            .student(&p.student_id)
            .map(|s| s.full_name())
            .unwrap_or_default();
        out.push(Alert {
            id: format!("pia:{}:{}", p.id, review),
            kind: AlertKind::PiaReview,
            at: review.and_hms_opt(8, 0, 0).expect("heure"),
            params: vec![
                ("name".into(), name),
                ("date".into(), review.format("%d/%m/%Y").to_string()),
            ],
            urgent: false,
            target: Some(p.student_id.clone()),
        });
    }

    // Sorties scolaires : autorisations parentales manquantes (7 jours).
    for (e, missing) in crate::outing::upcoming_missing(data, today, 7) {
        out.push(Alert {
            id: format!("outing_consents:{}", e.id),
            kind: AlertKind::OutingConsents,
            at: e.start,
            params: vec![
                ("title".into(), e.title.clone()),
                ("time".into(), e.start.format("%d/%m %H:%M").to_string()),
                ("count".into(), missing.to_string()),
            ],
            urgent: false,
            target: Some(e.id.clone()),
        });
    }

    out.retain(|a| !data.dismissed_alerts.contains(&a.id));
    out.sort_by_key(|a| (a.kind, a.at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::i18n::Lang;
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap()
    }

    #[test]
    fn demo_alerts() {
        let mut d = demo_data(Lang::Fr);
        d.pias.clear(); // la démo contient déjà un PIA
                        // Jeudi 26/11 à 12h00 : départ vers Gembloux vers 12h25 (cours à 13h00).
        let alerts = compute(&d, at(2026, 11, 26, 12, 0), TravelMode::Car);
        let dep = alerts
            .iter()
            .find(|a| a.kind == AlertKind::Departure)
            .expect("départ");
        assert!(!dep.urgent);
        let urgent = compute(&d, at(2026, 11, 26, 12, 15), TravelMode::Car);
        assert!(urgent
            .iter()
            .any(|a| a.kind == AlertKind::Departure && a.urgent));
        // La veille de la sortie à la Citadelle (4/12).
        let eve = compute(&d, at(2026, 12, 3, 18, 0), TravelMode::Car);
        assert!(eve.iter().any(|a| a.kind == AlertKind::OutingTomorrow));
        // Tâche en retard, puis masquée.
        d.tasks.push(Task {
            id: "t".into(),
            title: "Corriger les interros".into(),
            due: Some(at(2026, 11, 25, 18, 0)),
            done: false,
            class_id: None,
            created: at(2026, 11, 20, 8, 0),
        });
        let a = compute(&d, at(2026, 11, 26, 9, 0), TravelMode::Car);
        let overdue = a.iter().find(|x| x.kind == AlertKind::TaskOverdue).unwrap();
        for lang in Lang::ALL {
            assert!(!overdue.title(lang).starts_with("alert."));
            assert!(!overdue.body(lang).contains('{'));
        }
        d.dismissed_alerts.push(overdue.id.clone());
        assert!(!compute(&d, at(2026, 11, 26, 9, 0), TravelMode::Car)
            .iter()
            .any(|x| x.kind == AlertKind::TaskOverdue));
    }

    #[test]
    fn attendance_alerts() {
        use crate::attendance::{set_mark, Half, Mark};
        let mut d = demo_data(Lang::Fr);
        d.pias.clear(); // la démo contient déjà un PIA
        d.attendance.clear();
        let sid = d.students[0].id.clone();
        for day in 1..=9 {
            let date = NaiveDate::from_ymd_opt(2026, 10, day).unwrap();
            set_mark(&mut d, &sid, date, Half::Am, None, Mark::Absent, 0, "");
        }
        let now = at(2026, 11, 26, 9, 0);
        let a = compute(&d, now, TravelMode::Car);
        let rep = a
            .iter()
            .find(|x| x.kind == AlertKind::AttendanceReport)
            .expect("signalement");
        for lang in Lang::ALL {
            assert!(!rep.title(lang).starts_with("alert."));
            assert!(!rep.body(lang).contains('{'));
        }
        d.dismissed_alerts.push(rep.id.clone());
        assert!(!compute(&d, now, TravelMode::Car)
            .iter()
            .any(|x| x.kind == AlertKind::AttendanceReport));
    }

    #[test]
    fn pia_review_alert() {
        let mut d = demo_data(Lang::Fr);
        d.pias.clear(); // la démo contient déjà un PIA
        let sid = d.students[0].id.clone();
        crate::pia::create_for(
            &mut d,
            &sid,
            NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
            Lang::Fr,
        );
        d.pias[0].review = NaiveDate::from_ymd_opt(2026, 12, 1);
        let now = at(2026, 11, 26, 9, 0);
        let a = compute(&d, now, TravelMode::Car);
        let al = a
            .iter()
            .find(|x| x.kind == AlertKind::PiaReview)
            .expect("alerte PIA");
        assert_eq!(al.target.as_deref(), Some(sid.as_str()));
        for lang in Lang::ALL {
            assert!(!al.title(lang).starts_with("alert."));
            assert!(!al.body(lang).contains('{'));
        }
        assert!(!compute(&d, at(2026, 11, 1, 9, 0), TravelMode::Car)
            .iter()
            .any(|x| x.kind == AlertKind::PiaReview));
        d.dismissed_alerts.push(al.id.clone());
        assert!(!compute(&d, now, TravelMode::Car)
            .iter()
            .any(|x| x.kind == AlertKind::PiaReview));
    }

    #[test]
    fn missing_grades() {
        let mut d = demo_data(Lang::Fr);
        d.pias.clear(); // la démo contient déjà un PIA
        let e = d.evaluations[0].clone();
        let first = d.students_of(&e.class_id)[0].id.clone();
        d.grades
            .retain(|g| g.evaluation_id != e.id || g.student_id != first);
        let a = compute(
            &d,
            e.date.and_hms_opt(10, 0, 0).unwrap() + Duration::days(3),
            TravelMode::Car,
        );
        assert!(a
            .iter()
            .any(|x| x.kind == AlertKind::GradesMissing
                && x.target.as_deref() == Some(e.id.as_str())));
    }
}
