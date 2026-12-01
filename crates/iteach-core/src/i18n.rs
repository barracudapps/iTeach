//! Internationalisation : les 4 langues de l'application (FR, NL, DE, EN).
//!
//! Les traductions vivent dans `locales/<code>.toml` (tables imbriquées
//! aplaties en clés pointées : `[nav] dashboard = "…"` → `nav.dashboard`).
//! Une clé absente dans une langue retombe sur le français, puis sur la clé.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Langue de l'interface. Le français est la langue de référence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Fr,
    Nl,
    De,
    En,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::Fr, Lang::Nl, Lang::De, Lang::En];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::Nl => "nl",
            Lang::De => "de",
            Lang::En => "en",
        }
    }

    /// Nom de la langue dans la langue elle-même (pour le sélecteur).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::Nl => "Nederlands",
            Lang::De => "Deutsch",
            Lang::En => "English",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.trim().to_ascii_lowercase();
        Lang::ALL.into_iter().find(|l| c.starts_with(l.code()))
    }

    /// Langue du système (variables `LC_ALL`, `LANG`), français par défaut.
    pub fn detect() -> Lang {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find_map(|v| Lang::from_code(&v))
            .unwrap_or_default()
    }

    /// Séparateur décimal belge : virgule pour FR/NL/DE, point pour EN.
    pub fn decimal_separator(self) -> char {
        if self == Lang::En {
            '.'
        } else {
            ','
        }
    }
}

type Catalog = HashMap<String, String>;

fn flatten(prefix: &str, table: &toml::Table, out: &mut Catalog) {
    for (k, v) in table {
        let key = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            toml::Value::Table(t) => flatten(&key, t, out),
            toml::Value::String(s) => {
                out.insert(key, s.clone());
            }
            other => {
                out.insert(key, other.to_string());
            }
        }
    }
}

/// Analyse un fichier de traduction TOML en table clé → texte.
pub fn parse_locale(src: &str) -> Result<HashMap<String, String>, String> {
    let table: toml::Table = toml::from_str(src).map_err(|e| e.to_string())?;
    let mut out = Catalog::new();
    flatten("", &table, &mut out);
    Ok(out)
}

/// Fichiers de traduction : un fichier de base + un fichier par module
/// (`locales/<module>/<langue>.toml`), fusionnés au chargement.
macro_rules! locale_files {
    ($l:literal) => {
        [
            include_str!(concat!("../locales/", $l, ".toml")),
            include_str!(concat!("../locales/live/", $l, ".toml")),
            include_str!(concat!("../locales/direction/", $l, ".toml")),
            include_str!(concat!("../locales/reports/", $l, ".toml")),
            include_str!(concat!("../locales/collab/", $l, ".toml")),
            include_str!(concat!("../locales/security/", $l, ".toml")),
            include_str!(concat!("../locales/agenda/", $l, ".toml")),
            include_str!(concat!("../locales/learning/", $l, ".toml")),
            include_str!(concat!("../locales/seating/", $l, ".toml")),
            include_str!(concat!("../locales/ux/", $l, ".toml")),
            include_str!(concat!("../locales/adapt/", $l, ".toml")),
            include_str!(concat!("../locales/attendance/", $l, ".toml")),
            include_str!(concat!("../locales/journal/", $l, ".toml")),
            include_str!(concat!("../locales/rubric/", $l, ".toml")),
            include_str!(concat!("../locales/progression/", $l, ".toml")),
            include_str!(concat!("../locales/pia/", $l, ".toml")),
            include_str!(concat!("../locales/messages/", $l, ".toml")),
            include_str!(concat!("../locales/sync/", $l, ".toml")),
            include_str!(concat!("../locales/bulletin/", $l, ".toml")),
            include_str!(concat!("../locales/outing/", $l, ".toml")),
            include_str!(concat!("../locales/risk/", $l, ".toml")),
            include_str!(concat!("../locales/exchange/", $l, ".toml")),
            include_str!(concat!("../locales/behaviour/", $l, ".toml")),
            include_str!(concat!("../locales/worktime/", $l, ".toml")),
            include_str!(concat!("../locales/substitute/", $l, ".toml")),
            include_str!(concat!("../locales/dacce/", $l, ".toml")),
            include_str!(concat!("../locales/meetings/", $l, ".toml")),
            include_str!(concat!("../locales/scan/", $l, ".toml")),
        ]
    };
}

fn sources(lang: Lang) -> [&'static str; 28] {
    match lang {
        Lang::Fr => locale_files!("fr"),
        Lang::Nl => locale_files!("nl"),
        Lang::De => locale_files!("de"),
        Lang::En => locale_files!("en"),
    }
}

fn catalogs() -> &'static HashMap<Lang, Catalog> {
    static CATALOGS: OnceLock<HashMap<Lang, Catalog>> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        Lang::ALL
            .into_iter()
            .map(|l| {
                let mut all = Catalog::new();
                for (i, src) in sources(l).iter().enumerate() {
                    let part = parse_locale(src)
                        .unwrap_or_else(|e| panic!("locale {} (fichier {i}) : {e}", l.code()));
                    for (k, v) in part {
                        if all.insert(k.clone(), v).is_some() {
                            panic!("clé de traduction en double : {k} ({})", l.code());
                        }
                    }
                }
                (l, all)
            })
            .collect()
    })
}

/// Toutes les clés d'une langue (utilisé par les tests de complétude).
pub fn keys(lang: Lang) -> Vec<&'static str> {
    let mut k: Vec<&str> = catalogs()[&lang].keys().map(String::as_str).collect();
    k.sort_unstable();
    k
}

/// Traduit une clé. Repli : français, puis la clé elle-même.
pub fn tr(lang: Lang, key: &str) -> String {
    let cats = catalogs();
    cats[&lang]
        .get(key)
        .or_else(|| cats[&Lang::Fr].get(key))
        .cloned()
        .unwrap_or_else(|| key.to_string())
}

/// Traduit une clé et remplace les paramètres `{nom}`.
pub fn tr_args(lang: Lang, key: &str, args: &[(&str, String)]) -> String {
    let mut s = tr(lang, key);
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

/// Formate un nombre à la belge (`12,5`), sans zéros inutiles.
pub fn fmt_number(lang: Lang, value: f64, decimals: usize) -> String {
    // Arrondi « commercial » (0,5 → 1), et non l'arrondi bancaire de `format!`.
    let factor = 10f64.powi(decimals as i32);
    let rounded = (value * factor).round() / factor;
    let mut s = format!("{rounded:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    s.replace('.', &lang.decimal_separator().to_string())
}

/// Formate un ratio (0–1) en pourcentage : `62 %` (espace insécable en FR/NL/DE).
pub fn fmt_percent(lang: Lang, ratio: f64) -> String {
    let n = fmt_number(lang, ratio * 100.0, 0);
    if lang == Lang::En {
        format!("{n}%")
    } else {
        format!("{n}\u{a0}%")
    }
}

/// Formate une note « sur » un maximum : `14,5/20`.
pub fn fmt_score(lang: Lang, value: f64, max: f64) -> String {
    format!(
        "{}/{}",
        fmt_number(lang, value, 2),
        fmt_number(lang, max, 2)
    )
}

/// Analyse un nombre saisi par l'utilisateur, avec virgule ou point.
pub fn parse_number(input: &str) -> Option<f64> {
    let s = input.trim().replace(',', ".").replace(['\u{a0}', ' '], "");
    if s.is_empty() {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Nom localisé d'un jour de la semaine (1 = lundi … 7 = dimanche).
pub fn weekday_name(lang: Lang, weekday: u8) -> String {
    tr(lang, &format!("weekday.{}", weekday.clamp(1, 7)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_and_args() {
        assert_eq!(tr(Lang::Fr, "does.not.exist"), "does.not.exist");
        assert_eq!(tr(Lang::Nl, "app.name"), "iTeach");
        let s = tr_args(Lang::Fr, "common.version", &[("version", "1.2.3".into())]);
        assert!(s.contains("1.2.3"));
    }

    #[test]
    fn belgian_number_format() {
        assert_eq!(fmt_number(Lang::Fr, 12.5, 2), "12,5");
        assert_eq!(fmt_number(Lang::En, 12.5, 2), "12.5");
        assert_eq!(fmt_number(Lang::Nl, 14.0, 2), "14");
        assert_eq!(fmt_score(Lang::De, 7.25, 10.0), "7,25/10");
        assert_eq!(fmt_percent(Lang::Fr, 0.625), "63\u{a0}%");
        assert_eq!(fmt_percent(Lang::En, 0.5), "50%");
    }

    #[test]
    fn parse_numbers() {
        assert_eq!(parse_number("12,5"), Some(12.5));
        assert_eq!(parse_number(" 8.25 "), Some(8.25));
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("abc"), None);
    }

    #[test]
    fn lang_codes() {
        assert_eq!(Lang::from_code("nl_BE.UTF-8"), Some(Lang::Nl));
        assert_eq!(Lang::from_code("de-BE"), Some(Lang::De));
        assert_eq!(Lang::from_code("xx"), None);
    }
}
