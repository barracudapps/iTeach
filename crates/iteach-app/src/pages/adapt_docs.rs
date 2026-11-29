//! Adaptation automatique des documents de l'enseignant pour les profils
//! d'apprentissage (Word, texte, Markdown, HTML) : mêmes contenus, mise en
//! page adaptée, versions enregistrées et suggérées aux élèves concernés.

use crate::platform;
use crate::state::AppState;
use dioxus::prelude::*;
use iteach_core::adapt;
use iteach_core::learning::{Adaptation, LearningNeed};
use iteach_core::model::{new_id, Document};

/// Le format peut-il être adapté automatiquement ?
pub fn supported(file_name: &str) -> bool {
    let l = file_name.to_lowercase();
    [".docx", ".txt", ".md", ".markdown", ".html", ".htm"]
        .iter()
        .any(|e| l.ends_with(e))
}

/// Crée les versions adaptées d'un document. Profils : ceux des élèves de la
/// classe (regroupés) ou, sans classe, chaque besoin présent dans les classes.
/// Renvoie le nombre de versions créées.
pub fn adapt_document(
    app: &AppState,
    source: &Document,
    file_name: &str,
    bytes: &[u8],
) -> Result<usize, String> {
    let lang = app.lang();
    let doc = adapt::parse_any(file_name, bytes)?;
    let profiles: Vec<(String, Adaptation, Vec<LearningNeed>)> = {
        let data = app.data.read();
        let mut groups: Vec<Vec<LearningNeed>> = match source.class_ids.first() {
            Some(class_id) => data
                .students_of(class_id)
                .iter()
                .map(|s| s.needs.clone())
                .filter(|n| !n.is_empty())
                .collect(),
            None => {
                let mut all: Vec<LearningNeed> =
                    data.students.iter().flat_map(|s| s.needs.clone()).collect();
                all.sort();
                all.dedup();
                all.into_iter().map(|n| vec![n]).collect()
            }
        };
        for g in groups.iter_mut() {
            g.sort();
        }
        groups.sort();
        groups.dedup();
        groups
            .into_iter()
            .map(|needs| {
                let label = needs
                    .iter()
                    .map(|n| app.t(&n.key()))
                    .collect::<Vec<_>>()
                    .join(" + ");
                (
                    label,
                    Adaptation::for_needs_with(&needs, &data.adapt_templates),
                    needs,
                )
            })
            .collect()
    };
    if profiles.is_empty() {
        return Ok(0);
    }
    let mut created = 0;
    for (label, adaptation, needs) in profiles {
        let html = adapt::render_adapted(&doc, &adaptation, lang, &label);
        let title = format!("{} — {}", source.title, label);
        let stored = app
            .store
            .read()
            .import_file(&format!("{title}.html"), html.as_bytes())
            .map_err(|e| e.to_string())?;
        let d = Document {
            id: new_id(),
            title,
            kind: source.kind,
            path: Some(stored.display().to_string()),
            subject: source.subject.clone(),
            class_ids: source.class_ids.clone(),
            tags: {
                let mut t = source.tags.clone();
                t.push(app.t("adapt_doc.tag"));
                t
            },
            created: platform::now(),
            shares: vec![],
            adapted_for: needs,
        };
        app.mutate(|data| data.documents.push(d));
        created += 1;
    }
    Ok(created)
}
