//! Garantit que les 4 langues sont complètes et que chaque clé utilisée
//! dans le code existe. Échoue en CI si une traduction manque.

use iteach_core::generator::{Difficulty, ExerciseKind, SheetKind};
use iteach_core::i18n::{keys, Lang};
use iteach_core::live::LiveKind;
use iteach_core::model::{
    ContactChannel, DocKind, EvalKind, EventKind, QuestionKind, TravelMode, WidgetKind,
};
use iteach_core::timetable::{ActivityKind, ConflictKind, Qualification};
use iteach_core::tools::GroupMode;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn all_languages_have_the_same_keys() {
    let reference: BTreeSet<&str> = keys(Lang::Fr).into_iter().collect();
    for lang in [Lang::Nl, Lang::De, Lang::En] {
        let other: BTreeSet<&str> = keys(lang).into_iter().collect();
        let missing: Vec<_> = reference.difference(&other).collect();
        let extra: Vec<_> = other.difference(&reference).collect();
        assert!(
            missing.is_empty(),
            "{:?} : clés manquantes {missing:?}",
            lang
        );
        assert!(extra.is_empty(), "{:?} : clés en trop {extra:?}", lang);
    }
}

#[test]
fn placeholders_match_between_languages() {
    let re = |s: &str| -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = s;
        while let Some(i) = rest.find('{') {
            if let Some(j) = rest[i..].find('}') {
                out.insert(rest[i + 1..i + j].to_string());
                rest = &rest[i + j..];
            } else {
                break;
            }
        }
        out
    };
    for key in keys(Lang::Fr) {
        let fr = re(&iteach_core::i18n::tr(Lang::Fr, key));
        for lang in [Lang::Nl, Lang::De, Lang::En] {
            let other = re(&iteach_core::i18n::tr(lang, key));
            assert_eq!(fr, other, "paramètres différents pour {key} ({:?})", lang);
        }
    }
}

#[test]
fn enum_keys_exist() {
    let fr: BTreeSet<&str> = keys(Lang::Fr).into_iter().collect();
    let mut wanted: Vec<String> = vec![];
    wanted.extend(EvalKind::ALL.iter().map(|k| k.key()));
    wanted.extend(DocKind::ALL.iter().map(|k| k.key()));
    wanted.extend(EventKind::ALL.iter().map(|k| k.key()));
    wanted.extend(QuestionKind::ALL.iter().map(|k| k.key()));
    wanted.extend(WidgetKind::ALL.iter().map(|k| k.key()));
    wanted.extend(TravelMode::ALL.iter().map(|k| k.key().to_string()));
    wanted.extend(SheetKind::ALL.iter().map(|k| k.key()));
    wanted.extend(Difficulty::ALL.iter().map(|k| k.key()));
    wanted.extend(ExerciseKind::ALL.iter().map(|k| k.key()));
    wanted.extend(ExerciseKind::ALL.iter().map(|k| k.instruction_key()));
    wanted.extend((1..=7).map(|d| format!("weekday.{d}")));
    wanted.extend(ContactChannel::ALL.iter().map(|k| k.key()));
    wanted.extend(LiveKind::ALL.iter().map(|k| k.key()));
    wanted.extend(ActivityKind::ALL.iter().map(|k| k.key()));
    wanted.extend(Qualification::ALL.iter().map(|k| k.key()));
    wanted.extend(GroupMode::ALL.iter().map(|k| k.key()));
    wanted.extend(
        [
            ConflictKind::NoTeacher,
            ConflictKind::ClassClash,
            ConflictKind::TeacherClash,
            ConflictKind::Travel,
            ConflictKind::Unavailable,
            ConflictKind::Room,
            ConflictKind::Overload,
            ConflictKind::NoSlot,
        ]
        .iter()
        .map(|k| k.key()),
    );
    wanted.push("live.anonymous_name".into());
    wanted.extend(
        iteach_core::learning::LearningNeed::ALL
            .iter()
            .flat_map(|n| [n.key(), n.tip_key()]),
    );
    wanted.extend(iteach_core::model::Theme::ALL.iter().map(|t| t.key()));
    for id in [
        "welcome",
        "dashboard",
        "classes",
        "grades",
        "live",
        "agenda",
        "documents",
        "generator",
        "planning",
        "settings",
        "done",
    ] {
        wanted.push(format!("tour.{id}_title"));
        wanted.push(format!("tour.{id}_body"));
    }
    for nav in [
        "dashboard",
        "classes",
        "grades",
        "documents",
        "generator",
        "planning",
        "settings",
    ] {
        wanted.push(format!("nav.{nav}"));
    }
    for k in wanted {
        assert!(fr.contains(k.as_str()), "clé manquante : {k}");
    }
}

/// Parcourt les sources de l'application et vérifie chaque clé littérale.
#[test]
fn keys_used_in_app_sources_exist() {
    let fr: BTreeSet<&str> = keys(Lang::Fr).into_iter().collect();
    let prefixes: BTreeSet<&str> = fr.iter().map(|k| k.split('.').next().unwrap()).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../iteach-app/src");
    if !root.exists() {
        // Crate utilisé seul (sans l'interface) : rien à vérifier.
        return;
    }
    let mut files = vec![root];
    let mut checked = 0;
    while let Some(p) = files.pop() {
        if p.is_dir() {
            files.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            continue;
        }
        if p.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        for lit in src.split('"').skip(1).step_by(2) {
            let is_key = lit.contains('.')
                && !lit.contains(' ')
                && lit
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
                && prefixes.contains(lit.split('.').next().unwrap())
                && !lit.ends_with('.');
            if is_key {
                checked += 1;
                assert!(fr.contains(lit), "{} : clé inconnue « {lit} »", p.display());
            }
        }
    }
    assert!(
        checked > 100,
        "le scan des sources a trouvé trop peu de clés ({checked})"
    );
}
