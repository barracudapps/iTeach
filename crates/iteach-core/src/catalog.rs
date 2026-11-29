//! Catalogue de l'enseignement belge : groupes d'enseignement (de la
//! maternelle à l'université, en passant par le CEFA, l'IFAPME, la promotion
//! sociale…), leurs années et les matières usuelles, en 4 langues.
//!
//! Les données sont dans `data/catalog.toml` : les enrichir ne demande
//! aucune modification de code.

use crate::i18n::Lang;
use serde::Deserialize;
use std::sync::OnceLock;

/// Libellé en 4 langues.
#[derive(Clone, Debug, Deserialize)]
pub struct Localized {
    pub fr: String,
    pub nl: String,
    pub de: String,
    pub en: String,
}

impl Localized {
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::Fr => &self.fr,
            Lang::Nl => &self.nl,
            Lang::De => &self.de,
            Lang::En => &self.en,
        }
    }
}

/// Année (ou bloc, ou niveau) d'un groupe d'enseignement.
#[derive(Clone, Debug, Deserialize)]
pub struct Year {
    pub id: String,
    #[serde(flatten)]
    pub name: Localized,
}

/// Groupe d'enseignement : maternelle, primaire, secondaire, haute école…
#[derive(Clone, Debug, Deserialize)]
pub struct Group {
    pub id: String,
    #[serde(flatten)]
    pub name: Localized,
    #[serde(default)]
    pub years: Vec<Year>,
}

/// Matière (cours) enseignée dans un ou plusieurs groupes.
#[derive(Clone, Debug, Deserialize)]
pub struct Subject {
    pub id: String,
    #[serde(flatten)]
    pub name: Localized,
    pub groups: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Catalog {
    #[serde(rename = "group")]
    pub groups: Vec<Group>,
    #[serde(rename = "subject")]
    pub subjects: Vec<Subject>,
}

impl Catalog {
    pub fn parse(src: &str) -> Result<Catalog, String> {
        toml::from_str(src).map_err(|e| e.to_string())
    }

    pub fn group(&self, id: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn subject(&self, id: &str) -> Option<&Subject> {
        self.subjects.iter().find(|s| s.id == id)
    }

    /// Matières disponibles pour les groupes choisis, triées par nom.
    pub fn subjects_for(&self, groups: &[String], lang: Lang) -> Vec<&Subject> {
        let mut v: Vec<&Subject> = self
            .subjects
            .iter()
            .filter(|s| s.groups.iter().any(|g| groups.contains(g)))
            .collect();
        v.sort_by_key(|s| s.name.get(lang).to_lowercase());
        v
    }

    pub fn group_name(&self, id: &str, lang: Lang) -> String {
        self.group(id)
            .map(|g| g.name.get(lang).to_string())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn year_name(&self, group: &str, year: &str, lang: Lang) -> String {
        self.group(group)
            .and_then(|g| g.years.iter().find(|y| y.id == year))
            .map(|y| y.name.get(lang).to_string())
            .unwrap_or_else(|| year.to_string())
    }
}

/// Catalogue intégré à l'application.
pub fn catalog() -> &'static Catalog {
    static CAT: OnceLock<Catalog> = OnceLock::new();
    CAT.get_or_init(|| {
        Catalog::parse(include_str!("../data/catalog.toml")).expect("catalog.toml valide")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_is_consistent() {
        let c = catalog();
        assert!(
            c.groups.len() >= 10,
            "tous les groupes belges sont présents"
        );
        let group_ids: HashSet<&str> = c.groups.iter().map(|g| g.id.as_str()).collect();
        let mut seen = HashSet::new();
        for s in &c.subjects {
            assert!(seen.insert(&s.id), "matière en double : {}", s.id);
            assert!(!s.groups.is_empty(), "{} sans groupe", s.id);
            for g in &s.groups {
                assert!(
                    group_ids.contains(g.as_str()),
                    "{} → groupe inconnu {g}",
                    s.id
                );
            }
            for l in Lang::ALL {
                assert!(
                    !s.name.get(l).trim().is_empty(),
                    "{} sans nom {:?}",
                    s.id,
                    l
                );
            }
        }
        for g in &c.groups {
            assert!(!g.years.is_empty(), "{} sans années", g.id);
            assert!(
                !c.subjects_for(std::slice::from_ref(&g.id), Lang::Fr)
                    .is_empty(),
                "{} sans matière",
                g.id
            );
        }
    }

    #[test]
    fn belgian_vocabulary() {
        let c = catalog();
        assert_eq!(c.group_name("primaire", Lang::Nl), "Lager onderwijs");
        assert!(c.group("cefa").is_some());
        assert!(c.group("ifapme").is_some());
        assert!(c.group("promotion_sociale").is_some());
        assert_eq!(c.year_name("primaire", "p5", Lang::Fr), "5e primaire");
        assert_eq!(
            c.subject("eveil_histgeo").unwrap().name.get(Lang::Nl),
            "Wereldoriëntatie – mens en maatschappij"
        );
    }
}
