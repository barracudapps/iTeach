//! Journal de classe / cahier de matières : ce qui a été vu à chaque
//! cours, devoirs donnés avec leur échéance, documents utilisés. Exportable
//! pour l'inspection ou un remplaçant.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::model::Id;

/// Une entrée du journal (un cours donné).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Id,
    pub class_id: Id,
    #[serde(default)]
    pub subject: Option<String>,
    pub date: NaiveDate,
    /// Créneau de l'horaire correspondant, s'il existe.
    #[serde(default)]
    pub slot_id: Option<Id>,
    /// Matière vue (texte libre, une ligne par point).
    #[serde(default)]
    pub content: String,
    /// Devoir ou leçon à préparer.
    #[serde(default)]
    pub homework: String,
    /// Échéance du devoir.
    #[serde(default)]
    pub due: Option<NaiveDate>,
    /// Documents utilisés pendant le cours.
    #[serde(default)]
    pub document_ids: Vec<Id>,
    /// Ce qui reste à voir au prochain cours (continuité).
    #[serde(default)]
    pub next_steps: String,
}
