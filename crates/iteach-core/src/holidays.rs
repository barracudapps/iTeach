//! Congés scolaires officiels des Communautés (FWB, Vlaanderen, Ostbelgien).
//!
//! Les données (`data/holidays.toml`) sont embarquées et analysées une seule
//! fois. Une année scolaire absente des données est traitée comme « inconnue » :
//! seuls les week-ends y sont non scolaires.

use std::sync::OnceLock;

use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, Lang};

/// Communauté organisatrice du calendrier scolaire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Community {
    #[default]
    Fwb,
    Vl,
    Dg,
}

impl Community {
    pub const ALL: [Community; 3] = [Community::Fwb, Community::Vl, Community::Dg];

    pub fn id(self) -> &'static str {
        match self {
            Community::Fwb => "fwb",
            Community::Vl => "vl",
            Community::Dg => "dg",
        }
    }

    pub fn from_id(id: &str) -> Option<Community> {
        Community::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Clé de traduction du nom de la communauté.
    pub fn key(self) -> String {
        format!("holiday.community_{}", self.id())
    }
}

/// Communauté par défaut selon la langue de l'interface.
pub fn for_lang(lang: Lang) -> Community {
    match lang {
        Lang::Nl => Community::Vl,
        Lang::De => Community::Dg,
        _ => Community::Fwb,
    }
}

/// Nature d'une période.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodKind {
    Autumn,
    Winter,
    Carnival,
    Spring,
    Summer,
    PublicHoliday,
    CommunityDay,
    Other,
}

impl PeriodKind {
    pub const ALL: [PeriodKind; 8] = [
        PeriodKind::Autumn,
        PeriodKind::Winter,
        PeriodKind::Carnival,
        PeriodKind::Spring,
        PeriodKind::Summer,
        PeriodKind::PublicHoliday,
        PeriodKind::CommunityDay,
        PeriodKind::Other,
    ];

    pub fn id(self) -> &'static str {
        match self {
            PeriodKind::Autumn => "autumn",
            PeriodKind::Winter => "winter",
            PeriodKind::Carnival => "carnival",
            PeriodKind::Spring => "spring",
            PeriodKind::Summer => "summer",
            PeriodKind::PublicHoliday => "public_holiday",
            PeriodKind::CommunityDay => "community_day",
            PeriodKind::Other => "other",
        }
    }

    /// Clé de traduction du libellé générique.
    pub fn key(self) -> String {
        format!("holiday.kind_{}", self.id())
    }
}

/// Une période de congé (bornes incluses).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Period {
    pub community: Community,
    pub school_year: String,
    pub kind: PeriodKind,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub name_fr: Option<String>,
    pub name_nl: Option<String>,
    pub name_de: Option<String>,
    pub name_en: Option<String>,
}

impl Period {
    /// Nom explicite dans la langue demandée (repli : français), s'il existe.
    pub fn explicit_name(&self, lang: Lang) -> Option<&str> {
        let n = match lang {
            Lang::Fr => &self.name_fr,
            Lang::Nl => &self.name_nl,
            Lang::De => &self.name_de,
            Lang::En => &self.name_en,
        };
        n.as_deref().or(self.name_fr.as_deref())
    }

    /// Libellé : nom explicite, sinon libellé générique du type.
    pub fn label(&self, lang: Lang) -> String {
        match self.explicit_name(lang) {
            Some(n) => n.to_string(),
            None => tr(lang, &self.kind.key()),
        }
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        self.start <= date && date <= self.end
    }
}

/// Premier et dernier jour de cours d'une année scolaire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchoolYear {
    pub community: Community,
    pub school_year: String,
    pub first_day: NaiveDate,
    pub last_day: NaiveDate,
}

#[derive(Deserialize)]
struct RawPeriod {
    community: String,
    school_year: String,
    kind: PeriodKind,
    start: toml::value::Datetime,
    end: toml::value::Datetime,
    name_fr: Option<String>,
    name_nl: Option<String>,
    name_de: Option<String>,
    name_en: Option<String>,
}

#[derive(Deserialize)]
struct RawYear {
    community: String,
    school_year: String,
    first_day: toml::value::Datetime,
    last_day: toml::value::Datetime,
}

#[derive(Deserialize)]
struct RawData {
    #[serde(default)]
    period: Vec<RawPeriod>,
    #[serde(default)]
    year: Vec<RawYear>,
}

struct Data {
    periods: Vec<Period>,
    years: Vec<SchoolYear>,
}

fn date(d: &toml::value::Datetime) -> NaiveDate {
    d.to_string()
        .parse()
        .unwrap_or_else(|e| panic!("date invalide « {d} » dans holidays.toml : {e}"))
}

fn community(id: &str) -> Community {
    Community::from_id(id)
        .unwrap_or_else(|| panic!("communauté inconnue « {id} » dans holidays.toml"))
}

fn parse(src: &str) -> Result<Data, toml::de::Error> {
    let raw: RawData = toml::from_str(src)?;
    let mut periods: Vec<Period> = raw
        .period
        .into_iter()
        .map(|p| Period {
            community: community(&p.community),
            school_year: p.school_year,
            kind: p.kind,
            start: date(&p.start),
            end: date(&p.end),
            name_fr: p.name_fr,
            name_nl: p.name_nl,
            name_de: p.name_de,
            name_en: p.name_en,
        })
        .collect();
    periods.sort_by_key(|p| (p.start, p.end));
    let mut years: Vec<SchoolYear> = raw
        .year
        .into_iter()
        .map(|y| SchoolYear {
            community: community(&y.community),
            school_year: y.school_year,
            first_day: date(&y.first_day),
            last_day: date(&y.last_day),
        })
        .collect();
    years.sort_by_key(|y| y.first_day);
    Ok(Data { periods, years })
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        parse(include_str!("../data/holidays.toml"))
            .unwrap_or_else(|e| panic!("data/holidays.toml invalide : {e}"))
    })
}

/// Toutes les périodes connues, triées par date de début.
pub fn periods() -> &'static [Period] {
    &data().periods
}

/// Périodes d'une Communauté.
pub fn periods_for(c: Community) -> Vec<&'static Period> {
    periods().iter().filter(|p| p.community == c).collect()
}

/// Années scolaires dont les bornes (premier/dernier jour) sont connues.
pub fn school_years() -> &'static [SchoolYear] {
    &data().years
}

/// Identifiants (« 2026-2027 ») des années publiées pour une Communauté.
pub fn known_years(c: Community) -> Vec<String> {
    let mut v: Vec<String> = school_years()
        .iter()
        .filter(|y| y.community == c)
        .map(|y| y.school_year.clone())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Congé couvrant `date`, le cas échéant.
pub fn holiday_on(c: Community, date: NaiveDate) -> Option<&'static Period> {
    periods_for(c).into_iter().find(|p| p.contains(date))
}

/// Jour de cours ? Faux le week-end, pendant un congé, ou hors du premier/dernier
/// jour d'une année connue ; vrai sinon (y compris sans données pour cette date).
pub fn is_school_day(c: Community, date: NaiveDate) -> bool {
    if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
        return false;
    }
    if holiday_on(c, date).is_some() {
        return false;
    }
    !outside_term(c, date)
}

/// Vrai si `date` précède le premier jour ou suit le dernier jour d'une année
/// connue (dans un rayon de 60 jours : au-delà, on n'a pas de données).
fn outside_term(c: Community, date: NaiveDate) -> bool {
    let margin = chrono::Days::new(60);
    school_years().iter().filter(|y| y.community == c).any(|y| {
        (date < y.first_day && date >= y.first_day - margin)
            || (date > y.last_day && date <= y.last_day + margin)
    })
}

/// Prochain congé commençant à partir de `from` (ou en cours à cette date).
pub fn next_holiday(c: Community, from: NaiveDate) -> Option<&'static Period> {
    periods_for(c).into_iter().find(|p| p.end >= from)
}

/// Nombre de jours de cours entre `a` et `b` (bornes incluses, ordre indifférent).
pub fn school_days_between(c: Community, a: NaiveDate, b: NaiveDate) -> usize {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    a.iter_days()
        .take_while(|d| *d <= b)
        .filter(|d| is_school_day(c, *d))
        .count()
}

// ─────────────── Congés propres à l'établissement ───────────────

/// Type de jour sans cours décidé localement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayOffKind {
    /// Journée pédagogique / conférence pédagogique.
    #[default]
    Pedagogical,
    /// Congé communal ou local (carnaval de Binche, de Malmedy, fête locale…).
    Local,
    /// Fermeture de l'établissement (travaux, élections…).
    Closure,
    Other,
}

impl DayOffKind {
    pub const ALL: [DayOffKind; 4] = [
        DayOffKind::Pedagogical,
        DayOffKind::Local,
        DayOffKind::Closure,
        DayOffKind::Other,
    ];
    pub fn id(self) -> &'static str {
        match self {
            DayOffKind::Pedagogical => "pedagogical",
            DayOffKind::Local => "local",
            DayOffKind::Closure => "closure",
            DayOffKind::Other => "other",
        }
    }
    pub fn from_id(id: &str) -> DayOffKind {
        DayOffKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("holiday.dayoff_{}", self.id())
    }
}

/// Jour(s) sans cours saisis par l'enseignant, pour tout l'horaire ou une implantation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayOff {
    pub id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub kind: DayOffKind,
    /// Implantation concernée (None = toutes).
    #[serde(default)]
    pub school_id: Option<String>,
}

/// Jour sans cours : congé officiel de la Communauté ou congé local.
#[derive(Clone, Debug, PartialEq)]
pub enum Closure<'a> {
    Official(&'static Period),
    Local(&'a DayOff),
}

impl Closure<'_> {
    pub fn label(&self, lang: Lang) -> String {
        match self {
            Closure::Official(p) => p.label(lang),
            Closure::Local(d) => {
                if d.label.trim().is_empty() {
                    crate::i18n::tr(lang, &d.kind.key())
                } else {
                    d.label.clone()
                }
            }
        }
    }
    pub fn start(&self) -> NaiveDate {
        match self {
            Closure::Official(p) => p.start,
            Closure::Local(d) => d.start,
        }
    }
    pub fn end(&self) -> NaiveDate {
        match self {
            Closure::Official(p) => p.end,
            Closure::Local(d) => d.end,
        }
    }
    pub fn is_local(&self) -> bool {
        matches!(self, Closure::Local(_))
    }
}

/// Congé (officiel ou local valable pour toutes les implantations) à cette date.
pub fn closure_on(data: &crate::model::Data, date: NaiveDate) -> Option<Closure<'_>> {
    holiday_on(data.profile.community, date)
        .map(Closure::Official)
        .or_else(|| {
            data.days_off
                .iter()
                .find(|d| d.school_id.is_none() && d.start <= date && date <= d.end)
                .map(Closure::Local)
        })
}

/// L'implantation `school_id` a-t-elle cours ce jour-là ? (congés officiels et locaux)
pub fn is_school_day_for(
    data: &crate::model::Data,
    date: NaiveDate,
    school_id: Option<&str>,
) -> bool {
    is_school_day(data.profile.community, date)
        && !data.days_off.iter().any(|d| {
            d.start <= date
                && date <= d.end
                && (d.school_id.is_none() || d.school_id.as_deref() == school_id)
        })
}

/// Jours de cours entre deux dates (incluses), congés locaux compris.
pub fn school_days_between_for(data: &crate::model::Data, a: NaiveDate, b: NaiveDate) -> usize {
    a.iter_days()
        .take_while(|d| *d <= b)
        .filter(|d| is_school_day_for(data, *d, None))
        .count()
}

#[cfg(test)]
mod tests {
    #[test]
    fn local_days_off() {
        let mut d = crate::demo::demo_data(Lang::Fr);
        d.profile.community = Community::Fwb;
        let day = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(); // mardi
        assert!(is_school_day_for(&d, day, None));
        d.days_off.push(DayOff {
            id: "j".into(),
            start: day,
            end: day,
            label: String::new(),
            kind: DayOffKind::Pedagogical,
            school_id: None,
        });
        assert!(!is_school_day_for(&d, day, None));
        let c = closure_on(&d, day).unwrap();
        assert!(c.is_local() && !c.label(Lang::Fr).starts_with("holiday."));
        // Congé d'une seule implantation.
        d.days_off[0].school_id = Some("autre".into());
        assert!(is_school_day_for(&d, day, Some("ici")));
        assert!(!is_school_day_for(&d, day, Some("autre")));
        assert!(closure_on(&d, day).is_none());
        // Un congé officiel reste prioritaire.
        let xmas = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        assert!(matches!(closure_on(&d, xmas), Some(Closure::Official(_))));
    }

    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn data_parses_and_ranges_are_valid() {
        assert!(!periods().is_empty());
        for p in periods() {
            assert!(p.start <= p.end, "{p:?}");
        }
        for y in school_years() {
            assert!(y.first_day < y.last_day, "{y:?}");
        }
    }

    #[test]
    fn no_overlap_within_a_community() {
        for c in Community::ALL {
            let ps = periods_for(c);
            for w in ps.windows(2) {
                assert!(
                    w[0].end < w[1].start,
                    "chevauchement {c:?} : {:?} / {:?}",
                    w[0],
                    w[1]
                );
            }
        }
    }

    #[test]
    fn published_years_have_main_breaks() {
        for c in Community::ALL {
            assert!(!known_years(c).is_empty(), "{c:?}");
            for y in known_years(c) {
                for k in [
                    PeriodKind::Autumn,
                    PeriodKind::Winter,
                    PeriodKind::Spring,
                    PeriodKind::Summer,
                ] {
                    assert!(
                        periods()
                            .iter()
                            .any(|p| p.community == c && p.school_year == y && p.kind == k),
                        "{c:?} {y} sans {k:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn school_day_logic() {
        for c in Community::ALL {
            assert!(!is_school_day(c, d(2026, 12, 25)));
            assert!(!is_school_day(c, d(2026, 10, 3))); // samedi
            assert!(!is_school_day(c, d(2027, 7, 14)));
            assert!(is_school_day(c, d(2026, 10, 6))); // mardi
        }
        assert!(!is_school_day(Community::Fwb, d(2026, 8, 21))); // avant la rentrée
        assert!(is_school_day(Community::Fwb, d(2026, 8, 24)));
        assert!(!is_school_day(Community::Fwb, d(2026, 10, 20)));
        assert!(is_school_day(Community::Vl, d(2026, 10, 20)));
        assert!(!is_school_day(Community::Vl, d(2027, 7, 1))); // 1er juillet : été
                                                               // Sans données : jour ouvrable normal.
        assert!(is_school_day(Community::Fwb, d(2035, 3, 14)));
    }

    #[test]
    fn next_holiday_and_counts() {
        let p = next_holiday(Community::Fwb, d(2026, 9, 1)).unwrap();
        assert_eq!(p.kind, PeriodKind::Autumn);
        assert_eq!(p.start, d(2026, 10, 19));
        assert!(holiday_on(Community::Fwb, d(2026, 10, 25)).is_some());
        assert_eq!(
            school_days_between(Community::Fwb, d(2026, 10, 12), d(2026, 10, 18)),
            5
        );
        assert_eq!(
            school_days_between(Community::Fwb, d(2026, 10, 12), d(2026, 10, 23)),
            5
        );
    }

    #[test]
    fn helpers_and_labels() {
        assert_eq!(for_lang(Lang::Nl), Community::Vl);
        assert_eq!(for_lang(Lang::De), Community::Dg);
        assert_eq!(for_lang(Lang::En), Community::Fwb);
        for c in Community::ALL {
            assert_eq!(Community::from_id(c.id()), Some(c));
            assert!(
                !tr(Lang::Fr, &c.key()).starts_with("holiday."),
                "{}",
                c.key()
            );
        }
        for k in PeriodKind::ALL {
            assert!(
                !tr(Lang::Fr, &k.key()).starts_with("holiday."),
                "{}",
                k.key()
            );
        }
        for p in periods() {
            assert!(!p.label(Lang::Fr).is_empty());
        }
    }
}
