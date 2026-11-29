//! Planification annuelle (progression) : séquences d'apprentissage
//! réparties sur les cours réellement disponibles de l'année scolaire
//! (horaire, congés officiels de la Communauté, jours sans cours), avec
//! comparaison au journal de classe (en avance / en retard).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::model::Id;

/// Une séquence (chapitre, unité d'apprentissage) d'une classe et d'une matière.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: Id,
    pub class_id: Id,
    #[serde(default)]
    pub subject: Option<String>,
    pub title: String,
    /// Nombre de périodes (cours) prévues.
    pub lessons: u32,
    /// Objectifs / attendus du référentiel (texte libre).
    #[serde(default)]
    pub objectives: String,
    /// Ordre dans la progression.
    #[serde(default)]
    pub order: u32,
    /// Date de début imposée (sinon : à la suite de la précédente).
    #[serde(default)]
    pub not_before: Option<NaiveDate>,
    /// Séquence terminée.
    #[serde(default)]
    pub done: bool,
}
