//! Planning : horaire de la journée avec temps de trajet entre écoles,
//! point de départ (« je suis à tel endroit à telle heure ») et calcul
//! de l'heure de départ pour une sortie scolaire.
//!
//! L'estimation hors ligne utilise la distance à vol d'oiseau, un facteur
//! de détour et une vitesse moyenne par mode de déplacement. Avec la
//! fonctionnalité `online`, un itinéraire routier réel peut la remplacer.

use crate::model::{Data, GeoPoint, TravelMode};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};

/// Distance à vol d'oiseau (km), formule de haversine.
pub fn haversine_km(a: GeoPoint, b: GeoPoint) -> f64 {
    let r = 6371.0;
    let (la1, la2) = (a.lat.to_radians(), b.lat.to_radians());
    let dla = (b.lat - a.lat).to_radians();
    let dlo = (b.lon - a.lon).to_radians();
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().asin()
}

impl TravelMode {
    /// (vitesse moyenne km/h, facteur de détour, minutes fixes : parking, attente…)
    pub fn profile(self) -> (f64, f64, f64) {
        match self {
            TravelMode::Car => (42.0, 1.30, 5.0),
            TravelMode::PublicTransport => (22.0, 1.35, 10.0),
            TravelMode::Bike => (15.0, 1.25, 2.0),
            TravelMode::Walk => (4.8, 1.20, 0.0),
        }
    }
}

/// Temps de trajet estimé (minutes, arrondi à la minute supérieure).
pub fn estimate_minutes(a: GeoPoint, b: GeoPoint, mode: TravelMode) -> u32 {
    let d = haversine_km(a, b);
    if d < 0.15 {
        return 0;
    }
    let (speed, detour, fixed) = mode.profile();
    (d * detour / speed * 60.0 + fixed).ceil() as u32
}

/// Facteur de circulation habituelle selon l'heure et le jour (profil belge :
/// pointes du matin 7h–9h et du soir 15h30–18h30 en semaine, mercredi midi).
/// Les transports en commun et le vélo sont peu sensibles aux embouteillages.
pub fn traffic_factor(mode: TravelMode, weekday: u8, time: NaiveTime) -> f64 {
    use chrono::Timelike;
    let h = time.hour() as f64 + time.minute() as f64 / 60.0;
    let weekend = weekday >= 6;
    let peak = if weekend {
        0.0
    } else if (7.0..9.0).contains(&h) {
        // Pic vers 8h.
        1.0 - (h - 8.0).abs()
    } else if (15.5..18.5).contains(&h) {
        1.0 - ((h - 17.0).abs() / 1.5)
    } else if weekday == 3 && (11.75..13.0).contains(&h) {
        0.5
    } else {
        0.0
    };
    let sensitivity = match mode {
        TravelMode::Car => 0.55,
        TravelMode::PublicTransport => 0.2,
        TravelMode::Bike | TravelMode::Walk => 0.0,
    };
    1.0 + peak.max(0.0) * sensitivity
}

/// Temps de trajet en tenant compte de la circulation habituelle à l'heure de départ.
pub fn estimate_minutes_at(
    a: GeoPoint,
    b: GeoPoint,
    mode: TravelMode,
    weekday: u8,
    depart: NaiveTime,
) -> u32 {
    let base = estimate_minutes(a, b, mode);
    (base as f64 * traffic_factor(mode, weekday, depart)).ceil() as u32
}

/// Fonction de calcul du temps de trajet (permet d'injecter un calcul en ligne).
pub type TravelFn<'a> = &'a dyn Fn(GeoPoint, GeoPoint, TravelMode) -> Option<u32>;

pub fn offline_travel(a: GeoPoint, b: GeoPoint, mode: TravelMode) -> Option<u32> {
    Some(estimate_minutes(a, b, mode))
}

/// Point de départ : « je suis ici à telle heure ».
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub label: String,
    pub point: Option<GeoPoint>,
    pub time: NaiveTime,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlanItem {
    Start {
        label: String,
        time: NaiveTime,
    },
    Lesson {
        slot_id: String,
        start: NaiveTime,
        end: NaiveTime,
        title: String,
        place: String,
        room: String,
    },
    Event {
        event_id: String,
        start: NaiveTime,
        end: NaiveTime,
        title: String,
        place: String,
    },
    Travel {
        from: String,
        to: String,
        /// Heure de départ conseillée (au plus tard).
        leave_at: NaiveTime,
        arrive_at: NaiveTime,
        /// Durée estimée ; `None` si un lieu n'a pas de coordonnées.
        minutes: Option<u32>,
        /// Retard prévisible (minutes) si le créneau précédent finit trop tard.
        late_by: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DayPlan {
    pub items: Vec<PlanItem>,
    /// Nombre de trajets en conflit (retard prévisible).
    pub conflicts: usize,
    /// Nombre de trajets impossibles à estimer (adresse sans coordonnées).
    pub unknown: usize,
    /// Temps de trajet total (minutes).
    pub travel_minutes: u32,
}

struct Stop {
    start: NaiveTime,
    end: NaiveTime,
    key: Option<String>,
    label: String,
    point: Option<GeoPoint>,
    item: PlanItem,
}

/// Construit le plan d'une journée : cours de l'horaire, événements du jour
/// et trajets entre lieux différents.
pub fn day_plan(
    data: &Data,
    date: NaiveDate,
    anchor: Option<&Anchor>,
    mode: TravelMode,
    travel: TravelFn,
) -> DayPlan {
    let weekday = date.weekday().number_from_monday() as u8;
    let mut stops: Vec<Stop> = vec![];

    for s in data.slots.iter().filter(|s| s.weekday == weekday) {
        let place = data.slot_place(s);
        // Pas de cours pendant les congés (officiels ou propres à l'implantation).
        if !crate::holidays::is_school_day_for(data, date, place.map(|(sc, _)| sc.id.as_str())) {
            continue;
        }
        let class_name = s
            .class_id
            .as_deref()
            .and_then(|c| data.class(c))
            .map(|c| c.name.clone());
        let subject = s
            .subject
            .as_deref()
            .map(|x| data.subject_name(x, data.profile.lang));
        let title = [
            class_name,
            subject,
            Some(s.label.clone()).filter(|l| !l.is_empty()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        let place_label = place.map(|(sc, _)| sc.name.clone()).unwrap_or_default();
        stops.push(Stop {
            start: s.start,
            end: s.end,
            key: place.map(|(sc, _)| format!("school:{}", sc.id)),
            label: place_label.clone(),
            point: place.and_then(|(_, p)| p.point),
            item: PlanItem::Lesson {
                slot_id: s.id.clone(),
                start: s.start,
                end: s.end,
                title,
                place: place_label,
                room: s.room.clone(),
            },
        });
    }

    for e in data
        .events
        .iter()
        .filter(|e| e.start.date() <= date && e.end.date() >= date)
    {
        let start = if e.start.date() == date {
            e.start.time()
        } else {
            NaiveTime::MIN
        };
        let end = if e.end.date() == date {
            e.end.time()
        } else {
            NaiveTime::from_hms_opt(23, 59, 0).unwrap()
        };
        let label = if e.place.label.is_empty() {
            e.place.address.clone()
        } else {
            e.place.label.clone()
        };
        stops.push(Stop {
            start,
            end,
            key: Some(format!("event:{}", e.id)),
            label: label.clone(),
            point: e.place.point,
            item: PlanItem::Event {
                event_id: e.id.clone(),
                start,
                end,
                title: e.title.clone(),
                place: label,
            },
        });
    }

    stops.sort_by_key(|s| (s.start, s.end));
    if let Some(a) = anchor {
        stops.retain(|s| s.end > a.time);
    }

    let mut plan = DayPlan::default();
    // Position courante : (clé de lieu, libellé, coordonnées, heure de disponibilité).
    let mut cur: Option<(Option<String>, String, Option<GeoPoint>, NaiveTime)> = None;
    if let Some(a) = anchor {
        plan.items.push(PlanItem::Start {
            label: a.label.clone(),
            time: a.time,
        });
        cur = Some((None, a.label.clone(), a.point, a.time));
    }

    for stop in stops {
        if let Some((key, label, point, free_at)) = &cur {
            let same_place = key.is_some() && key == &stop.key;
            let close =
                matches!((point, stop.point), (Some(a), Some(b)) if haversine_km(*a, b) < 0.15);
            if !same_place && !close && !stop.label.is_empty() {
                let minutes = match (point, stop.point) {
                    (Some(a), Some(b)) => travel(*a, b, mode).map(|m| {
                        // Circulation habituelle à l'heure de départ estimée.
                        let depart = stop.start - Duration::minutes(m as i64);
                        (m as f64 * traffic_factor(mode, weekday, depart)).ceil() as u32
                    }),
                    _ => None,
                };
                let (leave_at, late_by) = match minutes {
                    Some(m) => {
                        plan.travel_minutes += m;
                        let leave = stop.start - Duration::minutes(m as i64);
                        let late = (*free_at + Duration::minutes(m as i64) - stop.start)
                            .num_minutes()
                            .max(0) as u32;
                        (
                            leave,
                            if *free_at > stop.start {
                                late.max(1)
                            } else {
                                late
                            },
                        )
                    }
                    None => (stop.start, 0),
                };
                if minutes.is_none() {
                    plan.unknown += 1;
                }
                if late_by > 0 {
                    plan.conflicts += 1;
                }
                plan.items.push(PlanItem::Travel {
                    from: label.clone(),
                    to: stop.label.clone(),
                    leave_at,
                    arrive_at: stop.start,
                    minutes,
                    late_by,
                });
            }
        }
        let end = stop.end;
        if !stop.label.is_empty() || cur.is_none() {
            cur = Some((stop.key.clone(), stop.label.clone(), stop.point, end));
        } else if let Some(c) = cur.as_mut() {
            c.3 = c.3.max(end);
        }
        plan.items.push(stop.item);
    }
    plan
}

/// Heure de départ pour arriver à `arrival` (sortie scolaire, rendez-vous…).
/// Une marge de sécurité (minutes) est ajoutée.
pub fn departure_time(
    from: GeoPoint,
    to: GeoPoint,
    arrival: NaiveDateTime,
    mode: TravelMode,
    margin: u32,
    travel: TravelFn,
) -> Option<(NaiveDateTime, u32)> {
    let base = travel(from, to, mode)?;
    let weekday = arrival.date().weekday().number_from_monday() as u8;
    let m = (base as f64
        * traffic_factor(
            mode,
            weekday,
            (arrival - Duration::minutes(base as i64)).time(),
        ))
    .ceil() as u32;
    Some((arrival - Duration::minutes((m + margin) as i64), m))
}

/// Analyse « 50.4669, 4.8675 » en coordonnées.
pub fn parse_point(text: &str) -> Option<GeoPoint> {
    let cleaned = text.replace(';', ",");
    let mut parts = cleaned.split(',').map(str::trim).filter(|p| !p.is_empty());
    let (a, b) = (parts.next()?, parts.next()?);
    if parts.next().is_some() {
        // « 50,4669, 4,8675 » (virgules décimales) n'est pas supporté : ambigu.
        return None;
    }
    let (lat, lon) = (a.parse::<f64>().ok()?, b.parse::<f64>().ok()?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
        .then_some(GeoPoint { lat, lon })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    const NAMUR: GeoPoint = GeoPoint {
        lat: 50.4669,
        lon: 4.8675,
    };
    const LIEGE: GeoPoint = GeoPoint {
        lat: 50.6326,
        lon: 5.5797,
    };

    #[test]
    fn distances() {
        let d = haversine_km(NAMUR, LIEGE);
        assert!((d - 53.5).abs() < 2.0, "Namur–Liège ≈ 53 km, obtenu {d}");
        let car = estimate_minutes(NAMUR, LIEGE, TravelMode::Car);
        let walk = estimate_minutes(NAMUR, LIEGE, TravelMode::Walk);
        assert!((90..=120).contains(&car), "{car}");
        assert!(walk > car * 5);
        assert_eq!(estimate_minutes(NAMUR, NAMUR, TravelMode::Car), 0);
    }

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn two_schools() -> Data {
        let mut d = Data {
            schools: vec![
                School {
                    id: "a".into(),
                    name: "École A".into(),
                    place: Place {
                        label: "A".into(),
                        address: String::new(),
                        point: Some(NAMUR),
                    },
                },
                School {
                    id: "b".into(),
                    name: "École B".into(),
                    place: Place {
                        label: "B".into(),
                        address: String::new(),
                        point: Some(LIEGE),
                    },
                },
            ],
            ..Data::default()
        };
        let slot = |id: &str, s, e, school: &str| ScheduleSlot {
            id: id.into(),
            weekday: 1,
            start: s,
            end: e,
            class_id: None,
            school_id: Some(school.into()),
            subject: None,
            room: String::new(),
            label: id.into(),
            source: None,
        };
        d.slots = vec![
            slot("1", t(8, 25), t(10, 5), "a"),
            slot("2", t(10, 20), t(12, 0), "a"),
            slot("3", t(14, 0), t(15, 40), "b"),
        ];
        d
    }

    #[test]
    fn travel_between_schools() {
        let d = two_schools();
        let monday = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let plan = day_plan(&d, monday, None, TravelMode::Car, &offline_travel);
        let travels: Vec<_> = plan
            .items
            .iter()
            .filter(|i| matches!(i, PlanItem::Travel { .. }))
            .collect();
        assert_eq!(
            travels.len(),
            1,
            "pas de trajet entre deux cours dans la même école"
        );
        assert_eq!(plan.conflicts, 0);

        // Un cours à 12h30 à Liège après 12h00 à Namur : conflit.
        let mut d2 = d.clone();
        d2.slots[2].start = t(12, 30);
        let plan = day_plan(&d2, monday, None, TravelMode::Car, &offline_travel);
        assert_eq!(plan.conflicts, 1);
    }

    #[test]
    fn anchor_start() {
        let d = two_schools();
        let monday = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let anchor = Anchor {
            label: "Maison".into(),
            point: Some(LIEGE),
            time: t(11, 0),
        };
        let plan = day_plan(&d, monday, Some(&anchor), TravelMode::Car, &offline_travel);
        // Les cours finis avant 11h sont ignorés ; on part de Liège vers Namur (cours de 10h20 en cours…).
        assert!(matches!(plan.items[0], PlanItem::Start { .. }));
        assert!(plan
            .items
            .iter()
            .any(|i| matches!(i, PlanItem::Travel { late_by, .. } if *late_by > 0)));
    }

    #[test]
    fn outing_departure() {
        let arrival = NaiveDate::from_ymd_opt(2026, 12, 4)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        let (dep, m) =
            departure_time(NAMUR, LIEGE, arrival, TravelMode::Car, 15, &offline_travel).unwrap();
        assert_eq!((arrival - dep).num_minutes(), (m + 15) as i64);
    }

    #[test]
    fn rush_hour() {
        let monday = 1;
        let rush = estimate_minutes_at(NAMUR, LIEGE, TravelMode::Car, monday, t(8, 0));
        let calm = estimate_minutes_at(NAMUR, LIEGE, TravelMode::Car, monday, t(10, 30));
        let sunday = estimate_minutes_at(NAMUR, LIEGE, TravelMode::Car, 7, t(8, 0));
        assert!(rush > calm && calm == sunday, "{rush} {calm} {sunday}");
        assert_eq!(
            estimate_minutes_at(NAMUR, LIEGE, TravelMode::Walk, monday, t(8, 0)),
            estimate_minutes(NAMUR, LIEGE, TravelMode::Walk)
        );
    }

    #[test]
    fn points() {
        assert_eq!(parse_point("50.4669, 4.8675"), Some(NAMUR));
        assert_eq!(parse_point("50.4669;4.8675"), Some(NAMUR));
        assert_eq!(parse_point("abc"), None);
        assert_eq!(parse_point("95, 4"), None);
    }
}
