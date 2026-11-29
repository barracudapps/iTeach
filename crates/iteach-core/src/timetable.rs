//! Mode Direction : génération d'horaires sous contraintes, multi-établissements.
//!
//! Données : établissements (grille des périodes, jours, mercredi après-midi,
//! locaux spéciaux), membres du personnel (matières, établissements,
//! disponibilités, demi-jours souhaités libres, domicile, mode de transport),
//! classes et besoins (« grille-horaire » : classe × cours × périodes/semaine).
//!
//! Algorithme : construction gloutonne (leçons les plus contraintes d'abord)
//! puis recuit simulé avec évaluation incrémentale par « seaux » (enseignant ×
//! jour, classe × jour, établissement × jour). Contraintes dures : pas de
//! double occupation, disponibilités, capacité des locaux, charge maximale et
//! **temps de trajet entre établissements** (circulation habituelle à l'heure
//! du déplacement). Contraintes souples : heures de fourche, changements
//! d'établissement, temps de trajet (y compris domicile), demi-jours libres
//! souhaités, pas plus de 2 périodes d'un même cours par jour, trous des élèves.
//!
//! C'est une heuristique : elle ne garantit pas l'optimum, mais signale
//! précisément chaque contrainte qu'elle n'a pas pu respecter.

use crate::model::{new_id, GeoPoint, Id, Place, TravelMode};
use crate::planning::{estimate_minutes_at, haversine_km};
use crate::rng::Rng;
use chrono::{NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Period {
    pub start: NaiveTime,
    pub end: NaiveTime,
}

fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).expect("heure valide")
}

/// Grille habituelle d'une école secondaire belge (périodes de 50 minutes).
pub fn belgian_default_periods() -> Vec<Period> {
    [
        ((8, 25), (9, 15)),
        ((9, 15), (10, 5)),
        ((10, 20), (11, 10)),
        ((11, 10), (12, 0)),
        ((12, 50), (13, 40)),
        ((13, 40), (14, 30)),
        ((14, 40), (15, 30)),
        ((15, 30), (16, 20)),
    ]
    .into_iter()
    .map(|((a, b), (c, d))| Period {
        start: t(a, b),
        end: t(c, d),
    })
    .collect()
}

/// Local spécial en nombre limité (salle de sport, labo, salle informatique…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomType {
    pub name: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DSchool {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub place: Place,
    pub periods: Vec<Period>,
    /// Jours ouvrés (1 = lundi … 6 = samedi).
    #[serde(default = "school_days")]
    pub days: Vec<u8>,
    /// Pas cours le mercredi après-midi (usage belge).
    #[serde(default = "yes")]
    pub wednesday_afternoon_off: bool,
    #[serde(default)]
    pub rooms: Vec<RoomType>,
}

fn school_days() -> Vec<u8> {
    vec![1, 2, 3, 4, 5]
}
fn yes() -> bool {
    true
}

impl DSchool {
    pub fn new(name: &str) -> DSchool {
        DSchool {
            id: new_id(),
            name: name.into(),
            place: Place {
                label: name.into(),
                ..Place::default()
            },
            periods: belgian_default_periods(),
            days: school_days(),
            wednesday_afternoon_off: true,
            rooms: vec![],
        }
    }
    fn open(&self, day: u8, p: usize) -> bool {
        self.days.contains(&day)
            && !(self.wednesday_afternoon_off && day == 3 && self.periods[p].start >= t(12, 0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HalfDay {
    Morning,
    Afternoon,
}

/// Indisponibilité d'un membre du personnel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unavailability {
    pub weekday: u8,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Staff {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub home: Option<Place>,
    #[serde(default)]
    pub travel_mode: TravelMode,
    /// Établissements où la personne peut prester (vide = tous).
    #[serde(default)]
    pub school_ids: Vec<Id>,
    /// Cours qu'elle peut donner (ids du catalogue).
    #[serde(default)]
    pub subjects: Vec<String>,
    /// Charge maximale (périodes / semaine).
    #[serde(default = "default_max")]
    pub max_periods: u32,
    #[serde(default)]
    pub unavailable: Vec<Unavailability>,
    /// Demi-jours souhaités libres (contrainte souple).
    #[serde(default)]
    pub preferred_off: Vec<(u8, HalfDay)>,
    /// Qualifications utiles à l'encadrement (premiers secours…).
    #[serde(default)]
    pub qualifications: Vec<Qualification>,
}

/// Qualification d'un membre du personnel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Qualification {
    /// Brevet / formation de premiers secours.
    FirstAid,
    /// Brevet de sauvetage (piscine).
    Lifeguard,
    /// Permis pour conduire le minibus scolaire.
    MinibusDriver,
    /// Formation à l'accompagnement d'élèves à besoins spécifiques.
    SpecialNeeds,
}

impl Qualification {
    pub const ALL: [Qualification; 4] = [
        Qualification::FirstAid,
        Qualification::Lifeguard,
        Qualification::MinibusDriver,
        Qualification::SpecialNeeds,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Qualification::FirstAid => "first_aid",
            Qualification::Lifeguard => "lifeguard",
            Qualification::MinibusDriver => "minibus_driver",
            Qualification::SpecialNeeds => "special_needs",
        }
    }
    pub fn from_id(id: &str) -> Option<Qualification> {
        Qualification::ALL.into_iter().find(|q| q.id() == id)
    }
    pub fn key(self) -> String {
        format!("qualification.{}", self.id())
    }
}

fn default_max() -> u32 {
    22
}

impl Staff {
    pub fn new(name: &str) -> Staff {
        Staff {
            id: new_id(),
            name: name.into(),
            phone: String::new(),
            email: String::new(),
            home: None,
            travel_mode: TravelMode::Car,
            school_ids: vec![],
            subjects: vec![],
            max_periods: default_max(),
            unavailable: vec![],
            preferred_off: vec![],
            qualifications: vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DClass {
    pub id: Id,
    pub name: String,
    pub school_id: Id,
}

/// Besoin de la grille-horaire : la classe doit avoir `periods` périodes de `subject`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Requirement {
    pub id: Id,
    pub class_id: Id,
    pub subject: String,
    pub periods: u32,
    /// Enseignant imposé ; sinon choisi par l'algorithme parmi les personnes qualifiées.
    #[serde(default)]
    pub teacher_id: Option<Id>,
    /// Local spécial nécessaire (nom d'un `RoomType` de l'établissement).
    #[serde(default)]
    pub room: Option<String>,
    /// Périodes groupées par blocs de 2 (sport, labo…).
    #[serde(default)]
    pub double: bool,
    /// Co-enseignants présents en même temps (co-intervention, remédiation, co-titulariat).
    #[serde(default)]
    pub co_teacher_ids: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub requirement_id: Id,
    pub class_id: Id,
    pub school_id: Id,
    pub subject: String,
    pub teacher_id: Option<Id>,
    #[serde(default)]
    pub co_teacher_ids: Vec<Id>,
    pub weekday: u8,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    NoTeacher,
    ClassClash,
    TeacherClash,
    Travel,
    Unavailable,
    Room,
    Overload,
    NoSlot,
}

impl ConflictKind {
    pub fn key(self) -> String {
        format!(
            "conflict.{}",
            match self {
                ConflictKind::NoTeacher => "no_teacher",
                ConflictKind::ClassClash => "class_clash",
                ConflictKind::TeacherClash => "teacher_clash",
                ConflictKind::Travel => "travel",
                ConflictKind::Unavailable => "unavailable",
                ConflictKind::Room => "room",
                ConflictKind::Overload => "overload",
                ConflictKind::NoSlot => "no_slot",
            }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conflict {
    pub kind: ConflictKind,
    pub requirement_id: Option<Id>,
    pub staff_id: Option<Id>,
    pub weekday: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Quality {
    pub hard_violations: u32,
    /// Heures de fourche (minutes cumulées d'attente des enseignants).
    pub gap_minutes: u32,
    pub school_switches: u32,
    pub travel_minutes: u32,
    pub preference_misses: u32,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timetable {
    pub entries: Vec<Entry>,
    pub conflicts: Vec<Conflict>,
    pub quality: Quality,
    pub seed: u64,
}

/// Données du mode Direction (enregistrées avec le reste).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DirectionData {
    #[serde(default)]
    pub schools: Vec<DSchool>,
    #[serde(default)]
    pub staff: Vec<Staff>,
    #[serde(default)]
    pub classes: Vec<DClass>,
    #[serde(default)]
    pub requirements: Vec<Requirement>,
    #[serde(default)]
    pub timetable: Option<Timetable>,
    /// Activités encadrées (sorties, piscine, visites médicales…).
    #[serde(default)]
    pub activities: Vec<Activity>,
}

impl DirectionData {
    pub fn school(&self, id: &str) -> Option<&DSchool> {
        self.schools.iter().find(|s| s.id == id)
    }
    pub fn staff(&self, id: &str) -> Option<&Staff> {
        self.staff.iter().find(|s| s.id == id)
    }
    pub fn class(&self, id: &str) -> Option<&DClass> {
        self.classes.iter().find(|c| c.id == id)
    }
    /// Charge demandée par enseignant imposé (périodes).
    pub fn assigned_load(&self, staff_id: &str) -> u32 {
        self.requirements
            .iter()
            .filter(|r| r.teacher_id.as_deref() == Some(staff_id))
            .map(|r| r.periods)
            .sum()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SolveOptions {
    pub seed: u64,
    pub iterations: u64,
    pub max_millis: u64,
}

impl Default for SolveOptions {
    fn default() -> Self {
        SolveOptions {
            seed: 1,
            iterations: 400_000,
            max_millis: 6_000,
        }
    }
}

// ─────────────────────────── Moteur ───────────────────────────

const HARD: f64 = 10_000.0;
const W_GAP_PER_MIN: f64 = 0.6;
const W_SWITCH: f64 = 25.0;
const W_TRAVEL_PER_MIN: f64 = 0.8;
const W_HOME_PER_MIN: f64 = 0.15;
const W_PREF: f64 = 40.0;
const W_SUBJECT_DAY: f64 = 60.0;
const W_CLASS_GAP: f64 = 30.0;
const W_LATE: f64 = 1.0;

struct Lesson {
    req: usize,
    len: usize,
    class: usize,
    school: usize,
    /// Créneaux valides (jour, période de début).
    slots: Vec<(u8, usize)>,
}

struct Engine<'a> {
    d: &'a DirectionData,
    lessons: Vec<Lesson>,
    req_school: Vec<usize>,
    req_room: Vec<Option<(usize, u32)>>,
    /// Candidats enseignants par besoin (indices du personnel).
    req_candidates: Vec<Vec<usize>>,
    req_teacher: Vec<Option<usize>>,
    /// Co-enseignants imposés par besoin.
    req_co: Vec<Vec<usize>>,
    place: Vec<(u8, usize)>,
    school_points: Vec<Option<GeoPoint>>,
    days: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Iv {
    start: u32,
    end: u32,
    school: usize,
}

fn mins(t: NaiveTime) -> u32 {
    t.hour() * 60 + t.minute()
}
fn from_mins(m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(m / 60 % 24, m % 60, 0).unwrap_or(NaiveTime::MIN)
}

impl<'a> Engine<'a> {
    fn new(d: &'a DirectionData) -> Engine<'a> {
        let school_idx = |id: &str| d.schools.iter().position(|s| s.id == id);
        let mut lessons = vec![];
        let mut req_school = vec![];
        let mut req_room = vec![];
        let mut req_candidates = vec![];
        for (ri, r) in d.requirements.iter().enumerate() {
            let ci = d.classes.iter().position(|c| c.id == r.class_id);
            let si = ci.and_then(|ci| school_idx(&d.classes[ci].school_id));
            let (Some(ci), Some(si)) = (ci, si) else {
                req_school.push(usize::MAX);
                req_room.push(None);
                req_candidates.push(vec![]);
                continue;
            };
            let school = &d.schools[si];
            req_school.push(si);
            req_room.push(r.room.as_ref().and_then(|name| {
                school
                    .rooms
                    .iter()
                    .position(|x| &x.name == name)
                    .map(|i| (i, school.rooms[i].count))
            }));
            let cands: Vec<usize> = match &r.teacher_id {
                Some(id) => d
                    .staff
                    .iter()
                    .position(|s| &s.id == id)
                    .into_iter()
                    .collect(),
                None => d
                    .staff
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        s.subjects.contains(&r.subject)
                            && (s.school_ids.is_empty() || s.school_ids.contains(&school.id))
                    })
                    .map(|(i, _)| i)
                    .collect(),
            };
            req_candidates.push(cands);
            let mut remaining = r.periods as usize;
            while remaining > 0 {
                let len = if r.double && remaining >= 2 { 2 } else { 1 };
                remaining -= len;
                let slots: Vec<(u8, usize)> = school
                    .days
                    .iter()
                    .flat_map(|&day| (0..school.periods.len()).map(move |p| (day, p)))
                    .filter(|&(day, p)| {
                        p + len <= school.periods.len()
                            && (0..len).all(|k| school.open(day, p + k))
                            // Bloc : périodes contiguës (pause ≤ 15 min).
                            && (1..len).all(|k| mins(school.periods[p + k].start) <= mins(school.periods[p + k - 1].end) + 15)
                    })
                    .collect();
                lessons.push(Lesson {
                    req: ri,
                    len,
                    class: ci,
                    school: si,
                    slots,
                });
            }
        }
        let mut days: Vec<u8> = d.schools.iter().flat_map(|s| s.days.clone()).collect();
        days.sort_unstable();
        days.dedup();
        Engine {
            d,
            place: vec![(0, 0); lessons.len()],
            lessons,
            req_school,
            req_room,
            req_teacher: vec![None; d.requirements.len()],
            req_co: d
                .requirements
                .iter()
                .map(|r| {
                    r.co_teacher_ids
                        .iter()
                        .filter_map(|id| d.staff.iter().position(|s| &s.id == id))
                        .collect()
                })
                .collect(),
            req_candidates,
            school_points: d.schools.iter().map(|s| s.place.point).collect(),
            days,
        }
    }

    fn interval(&self, l: usize) -> Iv {
        let les = &self.lessons[l];
        let (_, p) = self.place[l];
        let periods = &self.d.schools[les.school].periods;
        Iv {
            start: mins(periods[p].start),
            end: mins(periods[p + les.len - 1].end),
            school: les.school,
        }
    }

    fn travel(&self, a: usize, b: usize, mode: TravelMode, day: u8, at: u32) -> u32 {
        if a == b {
            return 0;
        }
        match (self.school_points[a], self.school_points[b]) {
            (Some(pa), Some(pb)) => estimate_minutes_at(pa, pb, mode, day, from_mins(at)),
            // Coordonnées inconnues : marge prudente de 30 minutes.
            _ => 30,
        }
    }

    fn teacher_day_cost(&self, t: usize, day: u8, q: Option<&mut Quality>) -> f64 {
        let staff = &self.d.staff[t];
        let mut ivs: Vec<Iv> = (0..self.lessons.len())
            .filter(|&l| self.place[l].0 == day && self.teaches(l, t))
            .map(|l| self.interval(l))
            .collect();
        if ivs.is_empty() {
            return 0.0;
        }
        ivs.sort_by_key(|i| i.start);
        let (mut cost, mut hard, mut gaps, mut switches, mut travel, mut pref) =
            (0.0, 0u32, 0u32, 0u32, 0u32, 0u32);
        for w in ivs.windows(2) {
            let (a, b) = (w[0], w[1]);
            let tr = self.travel(a.school, b.school, staff.travel_mode, day, a.end);
            if b.start < a.end + tr {
                hard += 1;
            } else {
                gaps += (b.start - a.end - tr).saturating_sub(15);
            }
            if a.school != b.school {
                switches += 1;
                travel += tr;
            }
        }
        for iv in &ivs {
            if staff
                .unavailable
                .iter()
                .any(|u| u.weekday == day && mins(u.start) < iv.end && iv.start < mins(u.end))
            {
                hard += 1;
            }
            let half = if iv.start < 12 * 60 {
                HalfDay::Morning
            } else {
                HalfDay::Afternoon
            };
            if staff.preferred_off.contains(&(day, half)) {
                pref += 1;
            }
            cost += W_LATE * (iv.end.saturating_sub(15 * 60) as f64 / 60.0);
        }
        // Trajets domicile ↔ établissements.
        let mut home = 0;
        if let Some(h) = staff.home.as_ref().and_then(|h| h.point) {
            let first = ivs[0];
            let last = ivs[ivs.len() - 1];
            if let Some(p) = self.school_points[first.school] {
                home += estimate_minutes_at(
                    h,
                    p,
                    staff.travel_mode,
                    day,
                    from_mins(first.start.saturating_sub(30)),
                );
            }
            if let Some(p) = self.school_points[last.school] {
                home += estimate_minutes_at(p, h, staff.travel_mode, day, from_mins(last.end));
            }
        }
        cost += hard as f64 * HARD
            + gaps as f64 * W_GAP_PER_MIN
            + switches as f64 * W_SWITCH
            + travel as f64 * W_TRAVEL_PER_MIN
            + home as f64 * W_HOME_PER_MIN
            + pref as f64 * W_PREF;
        if let Some(q) = q {
            q.hard_violations += hard;
            q.gap_minutes += gaps;
            q.school_switches += switches;
            q.travel_minutes += travel;
            q.preference_misses += pref;
        }
        cost
    }

    fn teacher_load_cost(&self, t: usize) -> f64 {
        let load: u32 = (0..self.d.requirements.len())
            .filter(|&r| self.req_teacher[r] == Some(t) || self.req_co[r].contains(&t))
            .map(|r| self.d.requirements[r].periods)
            .sum();
        load.saturating_sub(self.d.staff[t].max_periods) as f64 * HARD
    }

    fn class_day_cost(&self, c: usize, day: u8, q: Option<&mut Quality>) -> f64 {
        let ls: Vec<usize> = (0..self.lessons.len())
            .filter(|&l| self.lessons[l].class == c && self.place[l].0 == day)
            .collect();
        if ls.is_empty() {
            return 0.0;
        }
        let school = &self.d.schools[self.lessons[ls[0]].school];
        let mut occ = vec![0u32; school.periods.len()];
        let mut per_subject: std::collections::HashMap<&str, u32> = Default::default();
        for &l in &ls {
            let (_, p) = self.place[l];
            for k in 0..self.lessons[l].len {
                if let Some(o) = occ.get_mut(p + k) {
                    *o += 1;
                }
            }
            *per_subject
                .entry(self.d.requirements[self.lessons[l].req].subject.as_str())
                .or_default() += self.lessons[l].len as u32;
        }
        let hard: u32 = occ.iter().map(|o| o.saturating_sub(1)).sum();
        let first = occ.iter().position(|o| *o > 0).unwrap_or(0);
        let last = occ.iter().rposition(|o| *o > 0).unwrap_or(0);
        let holes = (first..=last)
            .filter(|&p| occ[p] == 0 && !(school.wednesday_afternoon_off && day == 3))
            .count();
        let over: u32 = per_subject.values().map(|v| v.saturating_sub(2)).sum();
        if let Some(q) = q {
            q.hard_violations += hard;
        }
        hard as f64 * HARD + holes as f64 * W_CLASS_GAP + over as f64 * W_SUBJECT_DAY
    }

    fn room_cost(&self, school: usize, day: u8, q: Option<&mut Quality>) -> f64 {
        let s = &self.d.schools[school];
        if s.rooms.is_empty() {
            return 0.0;
        }
        let mut hard = 0;
        for (ri, room) in s.rooms.iter().enumerate() {
            for p in 0..s.periods.len() {
                let n = (0..self.lessons.len())
                    .filter(|&l| {
                        let les = &self.lessons[l];
                        les.school == school
                            && self.place[l].0 == day
                            && self.req_room[les.req].map(|r| r.0) == Some(ri)
                            && (self.place[l].1..self.place[l].1 + les.len).contains(&p)
                    })
                    .count() as u32;
                hard += n.saturating_sub(room.count);
            }
        }
        if let Some(q) = q {
            q.hard_violations += hard;
        }
        hard as f64 * HARD
    }

    fn total(&self, mut q: Option<&mut Quality>) -> f64 {
        let mut c = 0.0;
        for &day in &self.days {
            for t in 0..self.d.staff.len() {
                c += self.teacher_day_cost(t, day, q.as_deref_mut());
            }
            for cl in 0..self.d.classes.len() {
                c += self.class_day_cost(cl, day, q.as_deref_mut());
            }
            for s in 0..self.d.schools.len() {
                c += self.room_cost(s, day, q.as_deref_mut());
            }
        }
        for t in 0..self.d.staff.len() {
            let over = self.teacher_load_cost(t);
            if let Some(q) = q.as_deref_mut() {
                q.hard_violations += (over / HARD) as u32;
            }
            c += over;
        }
        if let Some(q) = q {
            q.cost = c;
        }
        c
    }

    /// Coût des seaux touchés par un changement (enseignants, classes, établissements, jours).
    fn local(
        &self,
        teachers: &[usize],
        classes: &[usize],
        schools: &[usize],
        days: &[u8],
        loads: bool,
    ) -> f64 {
        let mut c = 0.0;
        for &day in days {
            for &t in teachers {
                c += self.teacher_day_cost(t, day, None);
            }
            for &cl in classes {
                c += self.class_day_cost(cl, day, None);
            }
            for &s in schools {
                c += self.room_cost(s, day, None);
            }
        }
        if loads {
            for &t in teachers {
                c += self.teacher_load_cost(t);
            }
        }
        c
    }

    fn teaches(&self, l: usize, t: usize) -> bool {
        let r = self.lessons[l].req;
        self.req_teacher[r] == Some(t) || self.req_co[r].contains(&t)
    }

    fn lesson_scope(&self, l: usize) -> (Vec<usize>, usize, usize) {
        let les = &self.lessons[l];
        let mut ts: Vec<usize> = self.req_teacher[les.req].into_iter().collect();
        ts.extend(
            self.req_co[les.req]
                .iter()
                .copied()
                .filter(|t| Some(*t) != self.req_teacher[les.req]),
        );
        (ts, les.class, les.school)
    }

    /// Variation de coût si la leçon `l` passe au créneau `to`.
    fn delta_move(&mut self, l: usize, to: (u8, usize)) -> f64 {
        let from = self.place[l];
        let (ts, c, s) = self.lesson_scope(l);
        let days: Vec<u8> = if from.0 == to.0 {
            vec![from.0]
        } else {
            vec![from.0, to.0]
        };
        let before = self.local(&ts, &[c], &[s], &days, false);
        self.place[l] = to;
        let after = self.local(&ts, &[c], &[s], &days, false);
        self.place[l] = from;
        after - before
    }

    fn all_days_of(&self) -> Vec<u8> {
        self.days.clone()
    }

    fn delta_teacher(&mut self, r: usize, to: Option<usize>) -> f64 {
        let from = self.req_teacher[r];
        let ts: Vec<usize> = from.into_iter().chain(to).collect();
        let days = self.all_days_of();
        let before = self.local(&ts, &[], &[], &days, true);
        self.req_teacher[r] = to;
        let after = self.local(&ts, &[], &[], &days, true);
        self.req_teacher[r] = from;
        after - before
    }
}

/// Génère un horaire. `progress` reçoit l'avancement (0,0 – 1,0).
pub fn solve(d: &DirectionData, opts: SolveOptions, progress: &dyn Fn(f32)) -> Timetable {
    let started = std::time::Instant::now();
    let mut rng = Rng::new(opts.seed);
    let mut e = Engine::new(d);
    let mut conflicts = vec![];

    // Enseignants : imposé, sinon la personne qualifiée la moins chargée.
    let mut load = vec![0u32; d.staff.len()];
    let mut order: Vec<usize> = (0..d.requirements.len()).collect();
    order.sort_by_key(|&r| {
        (
            e.req_candidates[r].len(),
            std::cmp::Reverse(d.requirements[r].periods),
        )
    });
    for r in order {
        let cands = &e.req_candidates[r];
        let pick = cands.iter().copied().min_by_key(|&t| {
            let over = (load[t] + d.requirements[r].periods).saturating_sub(d.staff[t].max_periods);
            (over, load[t])
        });
        if let Some(t) = pick {
            load[t] += d.requirements[r].periods;
        } else {
            conflicts.push(Conflict {
                kind: ConflictKind::NoTeacher,
                requirement_id: Some(d.requirements[r].id.clone()),
                staff_id: None,
                weekday: None,
            });
        }
        e.req_teacher[r] = pick;
    }

    // Construction gloutonne : leçons les plus contraintes d'abord.
    let mut order: Vec<usize> = (0..e.lessons.len()).collect();
    order.sort_by_key(|&l| {
        (
            e.lessons[l].slots.len(),
            e.req_candidates[e.lessons[l].req].len(),
        )
    });
    let mut placed = vec![false; e.lessons.len()];
    // Les leçons non encore placées sont « parquées » au jour 0 (aucun coût).
    for &l in &order {
        if e.lessons[l].slots.is_empty() {
            conflicts.push(Conflict {
                kind: ConflictKind::NoSlot,
                requirement_id: Some(d.requirements[e.lessons[l].req].id.clone()),
                staff_id: None,
                weekday: None,
            });
            continue;
        }
        let slots = e.lessons[l].slots.clone();
        let mut best = (f64::INFINITY, slots[0]);
        for s in slots {
            let delta = e.delta_move(l, s) + rng.float() * 0.01;
            if delta < best.0 {
                best = (delta, s);
            }
        }
        e.place[l] = best.1;
        placed[l] = true;
    }
    progress(0.1);

    // Recuit simulé.
    let movable: Vec<usize> = (0..e.lessons.len())
        .filter(|&l| placed[l] && e.lessons[l].slots.len() > 1)
        .collect();
    let multi_teacher: Vec<usize> = (0..d.requirements.len())
        .filter(|&r| e.req_candidates[r].len() > 1 && d.requirements[r].teacher_id.is_none())
        .collect();
    let mut cost = e.total(None);
    let mut best_cost = cost;
    let mut best_place = e.place.clone();
    let mut best_teacher = e.req_teacher.clone();
    let (t0, t1) = (80.0f64, 0.05f64);
    if !movable.is_empty() {
        for it in 0..opts.iterations {
            if it % 512 == 0 {
                let elapsed = started.elapsed().as_millis() as u64;
                if elapsed > opts.max_millis {
                    break;
                }
                progress(
                    0.1 + 0.9
                        * (it as f32 / opts.iterations as f32)
                            .max(elapsed as f32 / opts.max_millis as f32)
                            .min(1.0),
                );
            }
            let frac = it as f64 / opts.iterations as f64;
            let temp = t0 * (t1 / t0).powf(frac);
            if !multi_teacher.is_empty() && rng.chance(0.08) {
                let r = *rng.pick(&multi_teacher).expect("non vide");
                let to = *rng.pick(&e.req_candidates[r]).expect("non vide");
                if Some(to) == e.req_teacher[r] {
                    continue;
                }
                let delta = e.delta_teacher(r, Some(to));
                if delta <= 0.0 || rng.float() < (-delta / temp).exp() {
                    e.req_teacher[r] = Some(to);
                    cost += delta;
                }
            } else {
                let l = *rng.pick(&movable).expect("non vide");
                let to = *rng.pick(&e.lessons[l].slots).expect("non vide");
                if to == e.place[l] {
                    continue;
                }
                let delta = e.delta_move(l, to);
                if delta <= 0.0 || rng.float() < (-delta / temp).exp() {
                    e.place[l] = to;
                    cost += delta;
                }
            }
            if cost < best_cost - 1e-9 {
                best_cost = cost;
                best_place.clone_from(&e.place);
                best_teacher.clone_from(&e.req_teacher);
            }
        }
    }
    e.place = best_place;
    e.req_teacher = best_teacher;
    let mut quality = Quality::default();
    e.total(Some(&mut quality));
    progress(1.0);

    // Diagnostic des contraintes dures restantes.
    for &day in &e.days.clone() {
        for t in 0..d.staff.len() {
            let mut q = Quality::default();
            e.teacher_day_cost(t, day, Some(&mut q));
            if q.hard_violations > 0 {
                let staff = &d.staff[t];
                let any_unavail = (0..e.lessons.len()).any(|l| {
                    e.place[l].0 == day && e.teaches(l, t) && {
                        let iv = e.interval(l);
                        staff.unavailable.iter().any(|u| {
                            u.weekday == day && mins(u.start) < iv.end && iv.start < mins(u.end)
                        })
                    }
                });
                let kind = if any_unavail {
                    ConflictKind::Unavailable
                } else {
                    ConflictKind::TeacherClash
                };
                conflicts.push(Conflict {
                    kind,
                    requirement_id: None,
                    staff_id: Some(staff.id.clone()),
                    weekday: Some(day),
                });
            }
        }
        for c in 0..d.classes.len() {
            let mut q = Quality::default();
            e.class_day_cost(c, day, Some(&mut q));
            if q.hard_violations > 0 {
                let req = d
                    .requirements
                    .iter()
                    .find(|r| r.class_id == d.classes[c].id)
                    .map(|r| r.id.clone());
                conflicts.push(Conflict {
                    kind: ConflictKind::ClassClash,
                    requirement_id: req,
                    staff_id: None,
                    weekday: Some(day),
                });
            }
        }
        for s in 0..d.schools.len() {
            let mut q = Quality::default();
            e.room_cost(s, day, Some(&mut q));
            if q.hard_violations > 0 {
                conflicts.push(Conflict {
                    kind: ConflictKind::Room,
                    requirement_id: None,
                    staff_id: None,
                    weekday: Some(day),
                });
            }
        }
    }
    for t in 0..d.staff.len() {
        if e.teacher_load_cost(t) > 0.0 {
            conflicts.push(Conflict {
                kind: ConflictKind::Overload,
                requirement_id: None,
                staff_id: Some(d.staff[t].id.clone()),
                weekday: None,
            });
        }
    }

    let entries = (0..e.lessons.len())
        .filter(|&l| placed[l])
        .map(|l| {
            let les = &e.lessons[l];
            let iv = e.interval(l);
            let r = &d.requirements[les.req];
            Entry {
                requirement_id: r.id.clone(),
                class_id: r.class_id.clone(),
                school_id: d.schools[les.school].id.clone(),
                subject: r.subject.clone(),
                teacher_id: e.req_teacher[les.req].map(|t| d.staff[t].id.clone()),
                co_teacher_ids: r.co_teacher_ids.clone(),
                weekday: e.place[l].0,
                start: from_mins(iv.start),
                end: from_mins(iv.end),
                room: r.room.clone(),
            }
        })
        .collect();
    let _ = (
        e.req_school.len(),
        haversine_km as fn(GeoPoint, GeoPoint) -> f64,
    );
    Timetable {
        entries,
        conflicts,
        quality,
        seed: opts.seed,
    }
}

impl Timetable {
    /// Horaire d'un membre du personnel, trié.
    pub fn for_staff(&self, staff_id: &str) -> Vec<&Entry> {
        let mut v: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| {
                e.teacher_id.as_deref() == Some(staff_id)
                    || e.co_teacher_ids.iter().any(|c| c == staff_id)
            })
            .collect();
        v.sort_by_key(|e| (e.weekday, e.start));
        v
    }
    pub fn for_class(&self, class_id: &str) -> Vec<&Entry> {
        let mut v: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| e.class_id == class_id)
            .collect();
        v.sort_by_key(|e| (e.weekday, e.start));
        v
    }
}

/// Jeu de démonstration : deux implantations (Namur, Gembloux) sous une même direction.
pub fn demo_direction() -> DirectionData {
    let mut a = DSchool::new("Implantation Namur");
    a.place.point = Some(GeoPoint {
        lat: 50.4669,
        lon: 4.8675,
    });
    a.rooms = vec![RoomType {
        name: "Salle de sport".into(),
        count: 1,
    }];
    let mut b = DSchool::new("Implantation Gembloux");
    b.place.point = Some(GeoPoint {
        lat: 50.5615,
        lon: 4.6986,
    });
    b.rooms = vec![RoomType {
        name: "Salle de sport".into(),
        count: 1,
    }];
    let classes: Vec<DClass> = ["1A", "1B", "2A"]
        .iter()
        .map(|n| DClass {
            id: new_id(),
            name: n.to_string(),
            school_id: a.id.clone(),
        })
        .chain(["1C", "2B"].iter().map(|n| DClass {
            id: new_id(),
            name: n.to_string(),
            school_id: b.id.clone(),
        }))
        .collect();
    let mk = |name: &str, subjects: &[&str], schools: Vec<Id>, max: u32| Staff {
        subjects: subjects.iter().map(|s| s.to_string()).collect(),
        school_ids: schools,
        max_periods: max,
        ..Staff::new(name)
    };
    let both = vec![a.id.clone(), b.id.clone()];
    let mut sport = mk(
        "M. Leroy (éducation physique)",
        &["education_physique"],
        both.clone(),
        22,
    );
    sport.home = Some(Place {
        label: "Domicile".into(),
        address: String::new(),
        point: Some(GeoPoint {
            lat: 50.50,
            lon: 4.80,
        }),
    });
    sport.preferred_off = vec![(1, HalfDay::Morning)];
    let mut nl = mk(
        "Mme Peeters (néerlandais)",
        &["neerlandais", "anglais"],
        both.clone(),
        22,
    );
    nl.unavailable = vec![Unavailability {
        weekday: 5,
        start: t(12, 0),
        end: t(17, 0),
    }];
    let staff = vec![
        sport,
        nl,
        mk(
            "Mme Dubois (français)",
            &["francais", "fhg"],
            vec![a.id.clone()],
            22,
        ),
        mk(
            "M. Martin (mathématiques)",
            &["mathematiques"],
            both.clone(),
            24,
        ),
        mk(
            "Mme Lambert (sciences)",
            &["sciences", "mathematiques"],
            vec![b.id.clone()],
            22,
        ),
        mk(
            "M. Simon (français)",
            &["francais", "fhg"],
            vec![b.id.clone()],
            22,
        ),
    ];
    let grid: [(&str, u32, bool, bool); 6] = [
        ("francais", 5, false, false),
        ("mathematiques", 4, false, false),
        ("neerlandais", 4, false, false),
        ("education_physique", 2, true, true),
        ("sciences", 2, false, false),
        ("fhg", 2, false, false),
    ];
    let requirements = classes
        .iter()
        .flat_map(|c| {
            grid.iter().map(move |(s, n, room, double)| Requirement {
                id: new_id(),
                class_id: c.id.clone(),
                subject: s.to_string(),
                periods: *n,
                teacher_id: None,
                room: room.then(|| "Salle de sport".to_string()),
                double: *double,
                co_teacher_ids: vec![],
            })
        })
        .collect();
    let mut staff = staff;
    staff[0].qualifications = vec![Qualification::FirstAid, Qualification::Lifeguard];
    staff[3].qualifications = vec![Qualification::MinibusDriver];
    staff[4].qualifications = vec![Qualification::FirstAid];
    let activities = vec![Activity {
        id: new_id(),
        title: "Piscine – 1A et 1B".into(),
        kind: ActivityKind::Swimming,
        school_id: a.id.clone(),
        date: chrono::NaiveDate::from_ymd_opt(2026, 12, 3).expect("date"),
        start: t(9, 15),
        end: t(11, 10),
        place: Place {
            label: "Piscine de Jambes".into(),
            address: "Namur".into(),
            point: Some(GeoPoint {
                lat: 50.4560,
                lon: 4.8790,
            }),
        },
        class_ids: vec![classes[0].id.clone(), classes[1].id.clone()],
        students: 44,
        staff_ids: vec![staff[0].id.clone(), staff[2].id.clone()],
        rule: SupervisionRule::default_for(ActivityKind::Swimming, "secondaire"),
        travel_mode: TravelMode::PublicTransport,
    }];
    DirectionData {
        schools: vec![a, b],
        staff,
        classes,
        requirements,
        timetable: None,
        activities,
    }
}

// ─────────────────────── Encadrement des activités ───────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Outing,
    Swimming,
    MedicalVisit,
    SportEvent,
    /// Cours ou projet co-animé.
    CoTeaching,
    Other,
}

impl ActivityKind {
    pub const ALL: [ActivityKind; 6] = [
        ActivityKind::Outing,
        ActivityKind::Swimming,
        ActivityKind::MedicalVisit,
        ActivityKind::SportEvent,
        ActivityKind::CoTeaching,
        ActivityKind::Other,
    ];
    pub fn id(self) -> &'static str {
        match self {
            ActivityKind::Outing => "outing",
            ActivityKind::Swimming => "swimming",
            ActivityKind::MedicalVisit => "medical_visit",
            ActivityKind::SportEvent => "sport_event",
            ActivityKind::CoTeaching => "co_teaching",
            ActivityKind::Other => "other",
        }
    }
    pub fn from_id(id: &str) -> ActivityKind {
        ActivityKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or(ActivityKind::Outing)
    }
    pub fn key(self) -> String {
        format!("activity_kind.{}", self.id())
    }
}

/// Règle d'encadrement : un adulte pour N élèves, minimum d'adultes, qualifications requises.
/// Les valeurs proposées sont indicatives : chaque pouvoir organisateur fixe ses règles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupervisionRule {
    pub students_per_adult: u32,
    pub min_adults: u32,
    #[serde(default)]
    pub required: Vec<Qualification>,
}

impl SupervisionRule {
    /// Proposition par défaut selon le niveau (id de groupe du catalogue) et l'activité.
    pub fn default_for(kind: ActivityKind, group: &str) -> SupervisionRule {
        let ratio = match group {
            "maternelle" => 8,
            "primaire" | "specialise" => 12,
            "secondaire" | "cefa" => 15,
            _ => 20,
        };
        let (ratio, required) = match kind {
            ActivityKind::Swimming => (
                ratio.min(12),
                vec![Qualification::Lifeguard, Qualification::FirstAid],
            ),
            ActivityKind::Outing | ActivityKind::SportEvent => {
                (ratio, vec![Qualification::FirstAid])
            }
            ActivityKind::MedicalVisit => (ratio + 5, vec![]),
            ActivityKind::CoTeaching | ActivityKind::Other => (ratio + 10, vec![]),
        };
        SupervisionRule {
            students_per_adult: ratio,
            min_adults: 2,
            required,
        }
    }

    pub fn required_adults(&self, students: u32) -> u32 {
        students
            .div_ceil(self.students_per_adult.max(1))
            .max(self.min_adults)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Activity {
    pub id: Id,
    pub title: String,
    pub kind: ActivityKind,
    /// Établissement de départ.
    pub school_id: Id,
    pub date: chrono::NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    #[serde(default)]
    pub place: Place,
    #[serde(default)]
    pub class_ids: Vec<Id>,
    pub students: u32,
    #[serde(default)]
    pub staff_ids: Vec<Id>,
    pub rule: SupervisionRule,
    #[serde(default)]
    pub travel_mode: TravelMode,
}

/// Raison pour laquelle un membre du personnel n'est pas disponible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Busy {
    /// Cours avec une classe qui ne participe pas (classe, heure de début).
    Lesson(String, NaiveTime),
    Unavailable,
    OtherActivity(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SupervisionCheck {
    pub required_adults: u32,
    pub assigned: u32,
    pub missing_adults: u32,
    pub missing_qualifications: Vec<Qualification>,
    /// Personnes prévues mais occupées ailleurs.
    pub busy: Vec<(Id, Busy)>,
    /// Départ conseillé de l'établissement et durée du trajet aller (minutes).
    pub departure: Option<(NaiveTime, u32)>,
    pub ok: bool,
}

impl Activity {
    /// Fenêtre réellement occupée (trajet aller et retour compris).
    pub fn window(&self, d: &DirectionData) -> (NaiveTime, NaiveTime, Option<u32>) {
        let weekday = chrono::Datelike::weekday(&self.date).number_from_monday() as u8;
        let from = d.school(&self.school_id).and_then(|s| s.place.point);
        let travel = match (from, self.place.point) {
            (Some(a), Some(b)) => Some(estimate_minutes_at(
                a,
                b,
                self.travel_mode,
                weekday,
                self.start,
            )),
            _ => None,
        };
        let m = travel.unwrap_or(0) as i64;
        (
            self.start - chrono::Duration::minutes(m),
            self.end + chrono::Duration::minutes(m),
            travel,
        )
    }
}

fn staff_busy(d: &DirectionData, a: &Activity, staff: &Staff) -> Option<Busy> {
    let weekday = chrono::Datelike::weekday(&a.date).number_from_monday() as u8;
    let (from, to, _) = a.window(d);
    if staff
        .unavailable
        .iter()
        .any(|u| u.weekday == weekday && u.start < to && from < u.end)
    {
        return Some(Busy::Unavailable);
    }
    if let Some(tt) = &d.timetable {
        for e in tt.for_staff(&staff.id) {
            // Les cours des classes participantes sont libérés par l'activité.
            if e.weekday == weekday
                && e.start < to
                && from < e.end
                && !a.class_ids.contains(&e.class_id)
            {
                let class = d
                    .class(&e.class_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                return Some(Busy::Lesson(class, e.start));
            }
        }
    }
    for other in d
        .activities
        .iter()
        .filter(|o| o.id != a.id && o.date == a.date && o.staff_ids.contains(&staff.id))
    {
        let (of, ot, _) = other.window(d);
        if of < to && from < ot {
            return Some(Busy::OtherActivity(other.title.clone()));
        }
    }
    None
}

/// Vérifie l'encadrement d'une activité : nombre d'adultes, qualifications, disponibilités.
pub fn check_supervision(d: &DirectionData, a: &Activity) -> SupervisionCheck {
    let required_adults = a.rule.required_adults(a.students);
    let staff: Vec<&Staff> = a.staff_ids.iter().filter_map(|id| d.staff(id)).collect();
    let busy: Vec<(Id, Busy)> = staff
        .iter()
        .filter_map(|s| staff_busy(d, a, s).map(|b| (s.id.clone(), b)))
        .collect();
    let available: Vec<&&Staff> = staff
        .iter()
        .filter(|s| !busy.iter().any(|(id, _)| id == &s.id))
        .collect();
    let assigned = available.len() as u32;
    let missing_qualifications: Vec<Qualification> = a
        .rule
        .required
        .iter()
        .copied()
        .filter(|q| !available.iter().any(|s| s.qualifications.contains(q)))
        .collect();
    let missing_adults = required_adults.saturating_sub(assigned);
    let (_, _, travel) = a.window(d);
    let departure = travel.map(|m| (a.start - chrono::Duration::minutes(m as i64 + 10), m));
    SupervisionCheck {
        required_adults,
        assigned,
        missing_adults,
        ok: missing_adults == 0 && missing_qualifications.is_empty() && busy.is_empty(),
        missing_qualifications,
        busy,
        departure,
    }
}

/// Propose des accompagnateurs libres, du plus pertinent au moins pertinent :
/// qualification manquante, enseignant des classes participantes (cours libérés),
/// même établissement, charge plus faible.
pub fn suggest_supervisors(d: &DirectionData, a: &Activity) -> Vec<(Id, Vec<Qualification>)> {
    let check = check_supervision(d, a);
    let teaches_classes = |s: &Staff| {
        d.timetable.as_ref().is_some_and(|tt| {
            tt.for_staff(&s.id)
                .iter()
                .any(|e| a.class_ids.contains(&e.class_id))
        })
    };
    let mut v: Vec<(i64, &Staff)> = d
        .staff
        .iter()
        .filter(|s| !a.staff_ids.contains(&s.id) && staff_busy(d, a, s).is_none())
        .filter(|s| s.school_ids.is_empty() || s.school_ids.contains(&a.school_id))
        .map(|s| {
            let qual = check
                .missing_qualifications
                .iter()
                .filter(|q| s.qualifications.contains(q))
                .count() as i64;
            let load = d
                .timetable
                .as_ref()
                .map(|tt| tt.for_staff(&s.id).len())
                .unwrap_or(0) as i64;
            (
                qual * 100 + if teaches_classes(s) { 50 } else { 0 } - load,
                s,
            )
        })
        .collect();
    v.sort_by_key(|(score, s)| (std::cmp::Reverse(*score), s.name.clone()));
    v.into_iter()
        .map(|(_, s)| (s.id.clone(), s.qualifications.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_no_hard_violation() {
        let d = demo_direction();
        let tt = solve(
            &d,
            SolveOptions {
                seed: 3,
                iterations: 120_000,
                max_millis: 20_000,
            },
            &|_| {},
        );
        let expected: u32 = d.requirements.iter().map(|r| r.periods).sum();
        let placed: u32 = tt
            .entries
            .iter()
            .map(|e| ((mins(e.end) - mins(e.start)) / 45).max(1))
            .sum();
        assert_eq!(placed, expected, "toutes les périodes sont placées");
        assert_eq!(
            tt.quality.hard_violations, 0,
            "conflits : {:?}",
            tt.conflicts
        );

        // Vérification indépendante : aucun enseignant à deux endroits sans temps de trajet.
        for s in &d.staff {
            let mine = tt.for_staff(&s.id);
            for w in mine.windows(2) {
                if w[0].weekday == w[1].weekday {
                    assert!(w[1].start >= w[0].end, "{} chevauche", s.name);
                    if w[0].school_id != w[1].school_id {
                        let gap = mins(w[1].start) - mins(w[0].end);
                        assert!(gap >= 20, "{} : {gap} min pour changer d'école", s.name);
                    }
                }
            }
            // Indisponibilité respectée (Mme Peeters, vendredi après-midi).
            for u in &s.unavailable {
                assert!(mine
                    .iter()
                    .all(|e| e.weekday != u.weekday || e.end <= u.start || e.start >= u.end));
            }
        }
        // Mercredi après-midi libre.
        assert!(tt
            .entries
            .iter()
            .all(|e| e.weekday != 3 || e.start < t(12, 0)));
        // Une seule salle de sport par implantation.
        for e in tt.entries.iter().filter(|e| e.room.is_some()) {
            let same = tt
                .entries
                .iter()
                .filter(|x| {
                    x.room.is_some()
                        && x.school_id == e.school_id
                        && x.weekday == e.weekday
                        && x.start < e.end
                        && e.start < x.end
                })
                .count();
            assert_eq!(same, 1);
        }
    }

    #[test]
    fn supervision() {
        let mut d = demo_direction();
        let a = d.activities[0].clone();
        // 44 élèves, piscine, 1 adulte / 12 → 4 adultes, sauveteur + premiers secours requis.
        let c = check_supervision(&d, &a);
        assert_eq!(c.required_adults, 4);
        assert_eq!(c.missing_adults, 2);
        assert!(
            c.missing_qualifications.is_empty(),
            "M. Leroy a les deux brevets"
        );
        assert!(!c.ok);
        assert!(c.departure.is_some());
        // Avec un horaire généré : les suggestions sont réellement libres, et chaque
        // accompagnateur ajouté réduit le manque d'adultes.
        d.timetable = Some(solve(
            &d,
            SolveOptions {
                seed: 2,
                iterations: 20_000,
                max_millis: 10_000,
            },
            &|_| {},
        ));
        let before = check_supervision(&d, &a);
        let sugg = suggest_supervisors(&d, &a);
        assert!(sugg.iter().all(|(id, _)| !a.staff_ids.contains(id)));
        assert!(sugg
            .iter()
            .all(|(id, _)| staff_busy(&d, &a, d.staff(id).unwrap()).is_none()));
        let mut more = a.clone();
        let added = sugg.len().min(before.missing_adults as usize);
        more.staff_ids
            .extend(sugg.iter().take(added).map(|(id, _)| id.clone()));
        let after = check_supervision(&d, &more);
        assert_eq!(after.missing_adults, before.missing_adults - added as u32);
        // Personne de prévu : toutes les qualifications manquent.
        let mut nobody = a.clone();
        nobody.staff_ids.clear();
        assert!(check_supervision(&d, &nobody)
            .missing_qualifications
            .contains(&Qualification::Lifeguard));
    }

    #[test]
    fn co_teaching_blocks_both_teachers() {
        let mut d = demo_direction();
        let co = d.staff[2].id.clone();
        d.requirements[0].teacher_id = Some(d.staff[3].id.clone());
        d.requirements[0].co_teacher_ids = vec![co.clone()];
        let tt = solve(
            &d,
            SolveOptions {
                seed: 5,
                iterations: 60_000,
                max_millis: 15_000,
            },
            &|_| {},
        );
        let mine = tt.for_staff(&co);
        assert!(mine
            .iter()
            .any(|e| e.requirement_id == d.requirements[0].id));
        for w in mine.windows(2) {
            if w[0].weekday == w[1].weekday {
                assert!(w[1].start >= w[0].end, "co-enseignant en double");
            }
        }
    }

    #[test]
    fn impossible_requirement_is_reported() {
        let mut d = demo_direction();
        d.requirements.push(Requirement {
            id: "x".into(),
            class_id: d.classes[0].id.clone(),
            subject: "latin".into(),
            periods: 2,
            teacher_id: None,
            room: None,
            double: false,
            co_teacher_ids: vec![],
        });
        let tt = solve(
            &d,
            SolveOptions {
                seed: 1,
                iterations: 5_000,
                max_millis: 5_000,
            },
            &|_| {},
        );
        assert!(
            tt.conflicts
                .iter()
                .any(|c| c.kind == ConflictKind::NoTeacher
                    && c.requirement_id.as_deref() == Some("x"))
        );
    }
}
