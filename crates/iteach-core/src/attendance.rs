//! Prise des présences : appel par cours ou par demi-jour, retards,
//! absences justifiées, compteurs de demi-jours et alertes (en FWB, à
//! partir de 9 demi-jours d'absence injustifiée, l'école doit signaler
//! l'élève à l'administration).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::model::Id;

/// Statut d'un élève lors de l'appel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    #[default]
    Present,
    Absent,
    Late,
    /// Absence justifiée (certificat médical, mot des parents…).
    Excused,
}

/// Matin ou après-midi (les absences se comptent par demi-jour).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Half {
    #[default]
    Am,
    Pm,
}

/// Une ligne de l'appel. Seuls les élèves non « présents » sont stockés.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub student_id: Id,
    pub date: NaiveDate,
    pub half: Half,
    /// Cours concerné (créneau de l'horaire), si l'appel est fait par cours.
    #[serde(default)]
    pub slot_id: Option<Id>,
    pub mark: Mark,
    /// Minutes de retard (si `mark == Late`).
    #[serde(default)]
    pub minutes_late: u32,
    #[serde(default)]
    pub note: String,
}
