//! Grilles d'évaluation critériées : critères pondérés, niveaux de
//! maîtrise avec descripteurs, calcul de la note et grille imprimable.

use serde::{Deserialize, Serialize};

use crate::model::Id;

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
