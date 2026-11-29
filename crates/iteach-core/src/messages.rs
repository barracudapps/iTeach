//! Communication avec les familles : modèles de messages (convocation,
//! absence, devoir non remis, félicitations, sortie scolaire…) avec champs
//! à compléter ({eleve}, {classe}, {date}…), dans la langue de la famille,
//! envoi par e-mail (mailto) ou copie, et trace dans le journal des contacts.

use serde::{Deserialize, Serialize};

use crate::model::Id;

/// Un modèle de message personnalisé par l'enseignant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub subject: String,
    pub body: String,
}
