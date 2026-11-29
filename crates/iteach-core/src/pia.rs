//! Plan individuel d'apprentissage (PIA) et aménagements raisonnables :
//! constats, objectifs avec échéances et suivi, aménagements, partenaires
//! (CPMS / CLB / Kaleido, logopède…), dates de réunion et document
//! imprimable pour le conseil de classe et les parents.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::model::Id;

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
