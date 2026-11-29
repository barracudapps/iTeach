//! Profils d'apprentissage : besoins spécifiques déclarés pour un élève
//! (dyslexie, daltonisme, malvoyance, TDA/H…) et adaptations de la
//! **présentation** qui en découlent.
//!
//! Principe : le contenu du cours et la façon d'enseigner ne changent pas ;
//! chaque élève reçoit les mêmes exercices (même graine), mis en forme
//! selon ses besoins. Les adaptations proposées s'inspirent des
//! recommandations usuelles (aménagements raisonnables, conception
//! universelle de l'apprentissage) ; l'enseignant garde la main.

use crate::i18n::{tr, Lang};
use crate::model::{Data, Document, Id};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LearningNeed {
    Dyslexia,
    Dyscalculia,
    /// Dyspraxie / dysgraphie (motricité fine, écriture).
    Dyspraxia,
    /// Daltonisme (confusion rouge / vert…).
    ColorBlindness,
    LowVision,
    /// TDA/H (attention, impulsivité).
    Adhd,
    /// Trouble du spectre de l'autisme.
    Autism,
    HearingImpairment,
    /// Élève allophone (FLE, NT2, DaF : langue de scolarisation en cours d'apprentissage).
    Allophone,
    /// Haut potentiel : besoin de défi.
    HighPotential,
}

impl LearningNeed {
    pub const ALL: [LearningNeed; 10] = [
        LearningNeed::Dyslexia,
        LearningNeed::Dyscalculia,
        LearningNeed::Dyspraxia,
        LearningNeed::ColorBlindness,
        LearningNeed::LowVision,
        LearningNeed::Adhd,
        LearningNeed::Autism,
        LearningNeed::HearingImpairment,
        LearningNeed::Allophone,
        LearningNeed::HighPotential,
    ];
    pub fn id(self) -> &'static str {
        match self {
            LearningNeed::Dyslexia => "dyslexia",
            LearningNeed::Dyscalculia => "dyscalculia",
            LearningNeed::Dyspraxia => "dyspraxia",
            LearningNeed::ColorBlindness => "color_blindness",
            LearningNeed::LowVision => "low_vision",
            LearningNeed::Adhd => "adhd",
            LearningNeed::Autism => "autism",
            LearningNeed::HearingImpairment => "hearing",
            LearningNeed::Allophone => "allophone",
            LearningNeed::HighPotential => "high_potential",
        }
    }
    pub fn from_id(id: &str) -> Option<LearningNeed> {
        LearningNeed::ALL.into_iter().find(|n| n.id() == id)
    }
    pub fn key(self) -> String {
        format!("need.{}", self.id())
    }
    /// Conseil d'accompagnement en classe (texte localisé).
    pub fn tip_key(self) -> String {
        format!("need_tip.{}", self.id())
    }
    /// Ce besoin justifie-t-il un temps majoré par défaut ?
    pub fn extended_time(self) -> bool {
        matches!(
            self,
            LearningNeed::Dyslexia
                | LearningNeed::Dyscalculia
                | LearningNeed::Dyspraxia
                | LearningNeed::LowVision
                | LearningNeed::Adhd
                | LearningNeed::Allophone
        )
    }
}

/// Mise en forme d'un support pour un ensemble de besoins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Adaptation {
    /// Taille de police (pourcentage, 100 = standard).
    pub font_pct: u32,
    pub dyslexia_friendly: bool,
    pub single_column: bool,
    /// Nombre maximal d'items par bloc (découpage), 0 = pas de limite.
    pub chunk: usize,
    /// Un exercice par page.
    pub one_section_per_page: bool,
    pub color_safe: bool,
    pub high_contrast: bool,
    pub large_answer_space: bool,
    /// Lignes alternées (guide de lecture).
    pub reading_guide: bool,
    /// Aide-mémoire (table de multiplication, droite numérique…).
    pub math_aids: bool,
    /// Consignes simplifiées avec pictogrammes.
    pub pictograms: bool,
    /// Section « défi » supplémentaire.
    pub challenge: bool,
    /// Structure explicite (étapes numérotées, encadré « ce qu'on attend »).
    pub explicit_structure: bool,
    pub extended_time: bool,
}

impl Adaptation {
    /// Version standard (aucune adaptation).
    pub fn standard() -> Adaptation {
        Adaptation {
            font_pct: 100,
            ..Default::default()
        }
    }

    pub fn is_standard(&self) -> bool {
        *self == Adaptation::standard()
    }

    /// Fusionne les adaptations de plusieurs besoins.
    pub fn for_needs(needs: &[LearningNeed]) -> Adaptation {
        let mut a = Adaptation::standard();
        for n in needs {
            match n {
                LearningNeed::Dyslexia => {
                    a.font_pct = a.font_pct.max(120);
                    a.dyslexia_friendly = true;
                    a.single_column = true;
                    a.reading_guide = true;
                }
                LearningNeed::Dyscalculia => {
                    a.math_aids = true;
                    a.large_answer_space = true;
                    a.chunk = if a.chunk == 0 { 6 } else { a.chunk.min(6) };
                }
                LearningNeed::Dyspraxia => {
                    a.large_answer_space = true;
                    a.single_column = true;
                    a.font_pct = a.font_pct.max(115);
                }
                LearningNeed::ColorBlindness => a.color_safe = true,
                LearningNeed::LowVision => {
                    a.font_pct = a.font_pct.max(150);
                    a.high_contrast = true;
                    a.single_column = true;
                    a.large_answer_space = true;
                }
                LearningNeed::Adhd => {
                    a.chunk = if a.chunk == 0 { 5 } else { a.chunk.min(5) };
                    a.one_section_per_page = true;
                    a.explicit_structure = true;
                }
                LearningNeed::Autism => {
                    a.explicit_structure = true;
                    a.pictograms = true;
                }
                LearningNeed::HearingImpairment => a.pictograms = true,
                LearningNeed::Allophone => {
                    a.pictograms = true;
                    a.explicit_structure = true;
                    a.font_pct = a.font_pct.max(110);
                }
                LearningNeed::HighPotential => a.challenge = true,
            }
            a.extended_time |= n.extended_time();
        }
        a
    }

    /// Classes CSS appliquées côté élève (quiz en direct).
    pub fn css_classes(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if self.dyslexia_friendly {
            v.push("a-dys");
        }
        if self.font_pct >= 140 {
            v.push("a-xl");
        } else if self.font_pct > 100 {
            v.push("a-lg");
        }
        if self.high_contrast {
            v.push("a-contrast");
        }
        if self.color_safe {
            v.push("a-cb");
        }
        if self.explicit_structure {
            v.push("a-calm");
        }
        v
    }

    /// Libellés courts des adaptations (pour l'en-tête d'une fiche).
    pub fn labels(&self, lang: Lang) -> Vec<String> {
        let mut v = vec![];
        let mut push = |cond: bool, key: &str| {
            if cond {
                v.push(tr(lang, key));
            }
        };
        push(self.font_pct > 100, "adapt.large_print");
        push(self.dyslexia_friendly, "adapt.dyslexia_font");
        push(self.reading_guide, "adapt.reading_guide");
        push(self.chunk > 0, "adapt.chunked");
        push(self.one_section_per_page, "adapt.one_per_page");
        push(self.color_safe, "adapt.color_safe");
        push(self.high_contrast, "adapt.high_contrast");
        push(self.large_answer_space, "adapt.answer_space");
        push(self.math_aids, "adapt.math_aids");
        push(self.pictograms, "adapt.pictograms");
        push(self.explicit_structure, "adapt.structure");
        push(self.challenge, "adapt.challenge");
        push(self.extended_time, "adapt.extended_time");
        v
    }
}

/// Modèle d'adaptation personnalisé pour un besoin (remplace celui par défaut).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdaptTemplate {
    pub need: LearningNeed,
    pub adaptation: Adaptation,
}

impl Adaptation {
    /// Fusionne deux adaptations (la plus protectrice l'emporte).
    pub fn merge(&mut self, o: &Adaptation) {
        self.font_pct = self.font_pct.max(o.font_pct);
        self.dyslexia_friendly |= o.dyslexia_friendly;
        self.single_column |= o.single_column;
        self.chunk = match (self.chunk, o.chunk) {
            (0, c) | (c, 0) => c,
            (a, b) => a.min(b),
        };
        self.one_section_per_page |= o.one_section_per_page;
        self.color_safe |= o.color_safe;
        self.high_contrast |= o.high_contrast;
        self.large_answer_space |= o.large_answer_space;
        self.reading_guide |= o.reading_guide;
        self.math_aids |= o.math_aids;
        self.pictograms |= o.pictograms;
        self.challenge |= o.challenge;
        self.explicit_structure |= o.explicit_structure;
        self.extended_time |= o.extended_time;
    }

    /// Modèle d'un besoin : personnalisé s'il existe, sinon celui par défaut.
    pub fn template_for(need: LearningNeed, templates: &[AdaptTemplate]) -> Adaptation {
        templates
            .iter()
            .find(|t| t.need == need)
            .map(|t| t.adaptation.clone())
            .unwrap_or_else(|| Adaptation::for_needs(&[need]))
    }

    /// Adaptation pour un ensemble de besoins, en tenant compte des modèles personnalisés.
    pub fn for_needs_with(needs: &[LearningNeed], templates: &[AdaptTemplate]) -> Adaptation {
        let mut a = Adaptation::standard();
        for n in needs {
            a.merge(&Adaptation::template_for(*n, templates));
        }
        a
    }
}

/// Adaptation d'un élève (besoins déclarés + modèles de l'enseignant).
pub fn adaptation_of(data: &Data, student_id: &str) -> Adaptation {
    Adaptation::for_needs_with(&needs_of(data, student_id), &data.adapt_templates)
}

/// Besoins d'un élève.
pub fn needs_of(data: &Data, student_id: &str) -> Vec<LearningNeed> {
    data.student(student_id)
        .map(|s| s.needs.clone())
        .unwrap_or_default()
}

/// Regroupe les élèves d'une classe par adaptation identique
/// (la version standard d'abord) : une fiche par profil suffit.
pub fn profiles_for_class(data: &Data, class_id: &str) -> Vec<(Adaptation, Vec<Id>)> {
    let mut groups: Vec<(Adaptation, Vec<Id>)> = vec![];
    for s in data.students_of(class_id) {
        let a = Adaptation::for_needs_with(&s.needs, &data.adapt_templates);
        match groups.iter_mut().find(|(g, _)| *g == a) {
            Some((_, ids)) => ids.push(s.id.clone()),
            None => groups.push((a, vec![s.id.clone()])),
        }
    }
    groups.sort_by_key(|(a, _)| !a.is_standard());
    groups
}

/// Documents adaptés aux besoins d'un élève (même matière ou même classe).
pub fn suggest_documents<'a>(data: &'a Data, student_id: &str) -> Vec<&'a Document> {
    let Some(student) = data.student(student_id) else {
        return vec![];
    };
    if student.needs.is_empty() {
        return vec![];
    }
    let subjects = data
        .class(&student.class_id)
        .map(|c| c.subjects.clone())
        .unwrap_or_default();
    let mut docs: Vec<&Document> = data
        .documents
        .iter()
        .filter(|d| d.adapted_for.iter().any(|n| student.needs.contains(n)))
        .filter(|d| {
            d.class_ids.contains(&student.class_id)
                || d.subject.as_ref().is_some_and(|s| subjects.contains(s))
                || (d.class_ids.is_empty() && d.subject.is_none())
        })
        .collect();
    docs.sort_by_key(|d| std::cmp::Reverse(d.created));
    docs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;

    #[test]
    fn merge_needs() {
        let a = Adaptation::for_needs(&[LearningNeed::Dyslexia, LearningNeed::LowVision]);
        assert_eq!(a.font_pct, 150);
        assert!(a.dyslexia_friendly && a.high_contrast && a.extended_time);
        assert!(Adaptation::for_needs(&[]).is_standard());
        assert!(!Adaptation::for_needs(&[LearningNeed::HighPotential]).extended_time);
        let adhd = Adaptation::for_needs(&[LearningNeed::Adhd, LearningNeed::Dyscalculia]);
        assert_eq!(adhd.chunk, 5);
    }

    #[test]
    fn grouping_and_suggestions() {
        let mut d = demo_data(Lang::Fr);
        let class = d.classes[0].id.clone();
        let ids: Vec<Id> = d.students_of(&class).iter().map(|s| s.id.clone()).collect();
        for s in d.students.iter_mut() {
            s.needs.clear();
        }
        for (i, id) in ids.iter().enumerate().take(3) {
            let s = d.students.iter_mut().find(|s| &s.id == id).unwrap();
            s.needs = if i < 2 {
                vec![LearningNeed::Dyslexia]
            } else {
                vec![LearningNeed::ColorBlindness]
            };
        }
        let groups = profiles_for_class(&d, &class);
        assert!(groups[0].0.is_standard());
        assert_eq!(groups.iter().map(|g| g.1.len()).sum::<usize>(), ids.len());
        assert!(groups
            .iter()
            .any(|(a, v)| a.dyslexia_friendly && v.len() == 2));

        d.documents.push(Document {
            id: "doc".into(),
            title: "Fiche lecture (dys)".into(),
            kind: crate::model::DocKind::Exercises,
            path: None,
            subject: Some("francais".into()),
            class_ids: vec![],
            tags: vec![],
            created: chrono::NaiveDate::from_ymd_opt(2026, 11, 1)
                .unwrap()
                .and_hms_opt(8, 0, 0)
                .unwrap(),
            shares: vec![],
            adapted_for: vec![LearningNeed::Dyslexia],
        });
        assert_eq!(suggest_documents(&d, &ids[0]).len(), 1);
        assert!(suggest_documents(&d, &ids[2]).is_empty());
    }

    #[test]
    fn custom_templates() {
        let mut d = demo_data(Lang::Fr);
        let custom = Adaptation {
            font_pct: 180,
            pictograms: true,
            ..Adaptation::standard()
        };
        d.adapt_templates.push(AdaptTemplate {
            need: LearningNeed::Dyslexia,
            adaptation: custom,
        });
        let dys = d
            .students
            .iter()
            .find(|s| s.needs.contains(&LearningNeed::Dyslexia))
            .unwrap()
            .id
            .clone();
        let a = adaptation_of(&d, &dys);
        assert_eq!(a.font_pct, 180);
        assert!(
            a.pictograms && !a.dyslexia_friendly,
            "le modèle personnalisé remplace le défaut"
        );
        let merged = Adaptation::for_needs_with(
            &[LearningNeed::Dyslexia, LearningNeed::ColorBlindness],
            &d.adapt_templates,
        );
        assert!(merged.color_safe && merged.font_pct == 180);
    }

    #[test]
    fn labels_are_translated() {
        let all = Adaptation::for_needs(&LearningNeed::ALL);
        for lang in Lang::ALL {
            for l in all.labels(lang) {
                assert!(!l.starts_with("adapt."), "{l}");
            }
            for n in LearningNeed::ALL {
                assert!(!tr(lang, &n.key()).starts_with("need."));
                assert!(!tr(lang, &n.tip_key()).starts_with("need_tip."));
            }
        }
    }
}
