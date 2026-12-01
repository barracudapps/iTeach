//! Planning : journée avec trajets entre écoles, horaire hebdomadaire,
//! implantations (adresses, coordonnées) et événements / sorties scolaires.

use crate::components::{Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::i18n::weekday_name;
use iteach_core::model::{
    new_id, Event, EventKind, GeoPoint, Place, ScheduleSlot, School, TravelMode,
};
use iteach_core::online;
use iteach_core::planning::{self, Anchor, DayPlan, PlanItem};
use std::cell::RefCell;
use std::collections::HashMap;

fn hm(t: chrono::NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn cache_key(a: GeoPoint, b: GeoPoint, mode: TravelMode) -> String {
    format!(
        "{:.5},{:.5}>{:.5},{:.5}@{}",
        a.lat,
        a.lon,
        b.lat,
        b.lon,
        mode.id()
    )
}

/// Frise chronologique d'une journée.
#[component]
pub fn Timeline(plan: DayPlan, #[props(default)] compact: bool) -> Element {
    let app = use_app();
    rsx! {
        ol { class: if compact { "timeline compact" } else { "timeline" },
            for (i, item) in plan.items.iter().enumerate() {
                {
                    match item {
                        PlanItem::Start { label, time } => rsx! {
                            li { key: "{i}", class: "tl start",
                                span { class: "tl-time", {hm(*time)} }
                                div { class: "tl-body", Icon { name: "pin" } strong { "{label}" } }
                            }
                        },
                        PlanItem::Lesson { start, end, title, place, room, .. } => rsx! {
                            li { key: "{i}", class: "tl lesson",
                                span { class: "tl-time", {hm(*start)} br {} small { {hm(*end)} } }
                                div { class: "tl-body",
                                    strong { "{title}" }
                                    small { class: "muted", {[place.clone(), room.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")} }
                                }
                            }
                        },
                        PlanItem::Event { start, end, title, place, .. } => rsx! {
                            li { key: "{i}", class: "tl event",
                                span { class: "tl-time", {hm(*start)} br {} small { {hm(*end)} } }
                                div { class: "tl-body", strong { "{title}" } small { class: "muted", "{place}" } }
                            }
                        },
                        PlanItem::Travel { from, to, leave_at, minutes, late_by, .. } => rsx! {
                            li { key: "{i}", class: if *late_by > 0 { "tl travel late" } else { "tl travel" },
                                span { class: "tl-time", if minutes.is_some() { {hm(*leave_at)} } }
                                div { class: "tl-body",
                                    Icon { name: "car" }
                                    span {
                                        match minutes {
                                            Some(m) => app.ta("planning.travel", &[("from", from.clone()), ("to", to.clone()), ("minutes", m.to_string()), ("time", hm(*leave_at))]),
                                            None => app.ta("planning.travel_unknown", &[("from", from.clone()), ("to", to.clone())]),
                                        }
                                    }
                                    if *late_by > 0 {
                                        strong { class: "bad", {app.ta("planning.late", &[("minutes", late_by.to_string())])} }
                                    }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

#[component]
pub fn Planning() -> Element {
    let app = use_app();
    let mut tab = use_signal(|| "day");
    rsx! {
        PageHead { title: app.t("nav.planning"), subtitle: app.t("planning.subtitle") }
        div { class: "tabs",
            for (key, label) in [("day", "planning.tab_day"), ("week", "planning.tab_week"), ("events", "planning.tab_events"), ("schools", "planning.tab_schools")] {
                button { key: "{key}", class: if tab() == key { "tab on" } else { "tab" }, onclick: move |_| tab.set(key), {app.t(label)} }
            }
        }
        match tab() {
            "week" => rsx! { Week {} },
            "events" => rsx! { Events {} },
            "schools" => rsx! { Schools {} },
            _ => rsx! { Day {} },
        }
    }
}

/// Saisie d'un lieu : adresse + recherche en ligne, coordonnées, position actuelle.
#[component]
pub(crate) fn PlaceInput(place: Place, onchange: EventHandler<Place>) -> Element {
    let app = use_app();
    let mut busy = use_signal(|| false);
    let mut results = use_signal(Vec::<online::GeoResult>::new);
    let coords = place
        .point
        .map(|p| format!("{:.5}, {:.5}", p.lat, p.lon))
        .unwrap_or_default();
    let (p1, p2, p3, p4) = (place.clone(), place.clone(), place.clone(), place.clone());
    rsx! {
        div { class: "place-input",
            div { class: "row",
                input {
                    class: "grow",
                    value: "{place.address}",
                    placeholder: app.t("school.address_placeholder"),
                    oninput: move |e| { let mut p = p1.clone(); p.address = e.value(); onchange.call(p) },
                }
                button {
                    class: "btn small",
                    disabled: busy() || place.address.trim().is_empty(),
                    title: app.t("planning.geocode_help"),
                    onclick: move |_| {
                        let q = p2.address.clone();
                        let base = p2.clone();
                        async move {
                            busy.set(true);
                            match platform::blocking(move || online::geocode(&q)).await {
                                Ok(Ok(r)) if r.len() == 1 => {
                                    let mut p = base.clone();
                                    p.point = Some(r[0].point);
                                    onchange.call(p);
                                    results.set(vec![]);
                                }
                                Ok(Ok(r)) if !r.is_empty() => results.set(r),
                                Ok(Ok(_)) => app.error(app.t("planning.geocode_none")),
                                Ok(Err(e)) | Err(e) => app.error(format!("{} ({e})", app.t("planning.offline"))),
                            }
                            busy.set(false);
                        }
                    },
                    Icon { name: "pin" }
                    {app.t("planning.geocode")}
                }
                button {
                    class: "btn small ghost",
                    title: app.t("planning.my_position"),
                    onclick: move |_| {
                        let base = p3.clone();
                        async move {
                            match platform::current_position().await {
                                Ok(pt) => { let mut p = base.clone(); p.point = Some(pt); onchange.call(p) }
                                Err(e) => app.error(format!("{} ({e})", app.t("planning.position_error"))),
                            }
                        }
                    },
                    Icon { name: "pin" }
                    {app.t("planning.here")}
                }
            }
            for r in results() {
                {
                    let base = place.clone();
                    let rr = r.clone();
                    rsx! {
                        button { class: "result", onclick: move |_| { let mut p = base.clone(); p.point = Some(rr.point); if p.address.is_empty() { p.address = rr.label.clone(); } onchange.call(p); results.set(vec![]); }, "{r.label}" }
                    }
                }
            }
            div { class: "row",
                small { class: "muted", {app.t("planning.coordinates")} }
                input {
                    class: "coords",
                    value: "{coords}",
                    placeholder: "50.4669, 4.8675",
                    onchange: move |e| {
                        let mut p = p4.clone();
                        p.point = planning::parse_point(&e.value());
                        if p.point.is_none() && !e.value().trim().is_empty() { app.error(app.t("planning.invalid_coords")); }
                        onchange.call(p)
                    },
                }
                if place.point.is_some() { span { class: "good", Icon { name: "check" } } } else { span { class: "warn small", {app.t("planning.no_coords")} } }
            }
        }
    }
}

#[component]
fn Day() -> Element {
    let app = use_app();
    let mut date = use_signal(|| crate::platform::today().format("%Y-%m-%d").to_string());
    let mut mode = use_signal(|| app.data.peek().profile.travel_mode);
    let mut use_anchor = use_signal(|| false);
    let mut anchor_place = use_signal(|| app.data.peek().profile.home.clone().unwrap_or_default());
    let mut anchor_time = use_signal(|| "07:45".to_string());
    let mut cache = use_signal(HashMap::<String, u32>::new);
    let mut refining = use_signal(|| false);

    let data = app.data.read();
    let day = chrono::NaiveDate::parse_from_str(&date(), "%Y-%m-%d")
        .unwrap_or_else(|_| crate::platform::today());
    let anchor = (use_anchor())
        .then(|| {
            let t = chrono::NaiveTime::parse_from_str(&anchor_time(), "%H:%M").ok()?;
            let p = anchor_place();
            Some(Anchor {
                label: if p.label.is_empty() {
                    app.t("planning.start_point")
                } else {
                    p.label.clone()
                },
                point: p.point,
                time: t,
            })
        })
        .flatten();
    let c = cache();
    let travel = move |a: GeoPoint, b: GeoPoint, m: TravelMode| {
        c.get(&cache_key(a, b, m))
            .copied()
            .or_else(|| planning::offline_travel(a, b, m))
    };
    let plan = planning::day_plan(&data, day, anchor.as_ref(), mode(), &travel);
    let has_home = data.profile.home.is_some();
    let anchor_for_refine = anchor.clone();

    let refine = move |_| {
        // Recense les trajets du jour, puis interroge le service d'itinéraires.
        let pairs = RefCell::new(vec![]);
        let record = |a: GeoPoint, b: GeoPoint, m: TravelMode| {
            pairs.borrow_mut().push((a, b, m));
            planning::offline_travel(a, b, m)
        };
        let _ = planning::day_plan(
            &app.data.read(),
            day,
            anchor_for_refine.as_ref(),
            mode(),
            &record,
        );
        let pairs = pairs.into_inner();
        async move {
            refining.set(true);
            let res = platform::blocking(move || {
                pairs
                    .into_iter()
                    .filter_map(|(a, b, m)| {
                        online::route_minutes(a, b, m)
                            .ok()
                            .map(|v| (cache_key(a, b, m), v))
                    })
                    .collect::<Vec<_>>()
            })
            .await;
            match res {
                Ok(list) if !list.is_empty() => {
                    cache.write().extend(list);
                    app.notify(app.t("planning.refined"));
                }
                _ => app.error(app.t("planning.offline")),
            }
            refining.set(false);
        }
    };

    rsx! {
        div { class: "two-cols",
            Card { title: app.t("planning.tab_day"),
                div { class: "form-grid",
                    label { class: "field",
                        span { {app.t("planning.date")} }
                        input { r#type: "date", value: "{date}", oninput: move |e| date.set(e.value()) }
                    }
                    label { class: "field",
                        span { {app.t("planning.mode")} }
                        Select {
                            value: mode().id().to_string(),
                            options: TravelMode::ALL.iter().map(|m| (m.id().to_string(), app.t(m.key()))).collect::<Vec<_>>(),
                            onchange: move |v: String| mode.set(TravelMode::from_id(&v)),
                        }
                    }
                }
                label { class: "inline",
                    input { r#type: "checkbox", checked: use_anchor(), onchange: move |_| use_anchor.toggle() }
                    {app.t("planning.i_am_at")}
                }
                if use_anchor() {
                    div { class: "subform",
                        div { class: "form-grid",
                            label { class: "field",
                                span { {app.t("planning.place_name")} }
                                input { value: "{anchor_place().label}", placeholder: app.t("planning.place_name_placeholder"), oninput: move |e| anchor_place.write().label = e.value() }
                            }
                            label { class: "field",
                                span { {app.t("planning.at_time")} }
                                input { r#type: "time", value: "{anchor_time}", oninput: move |e| anchor_time.set(e.value()) }
                            }
                        }
                        PlaceInput { place: anchor_place(), onchange: move |p| anchor_place.set(p) }
                        if has_home {
                            button { class: "btn ghost small", onclick: move |_| { if let Some(h) = app.data.read().profile.home.clone() { anchor_place.set(h) } }, {app.t("planning.use_home")} }
                        }
                    }
                }
                button { class: "btn", disabled: refining(), onclick: refine, Icon { name: "refresh" } {app.t("planning.refine")} }
                p { class: "muted small", {app.t("planning.estimate_help")} }
            }
            Card { title: format!("{} {}", weekday_name(app.lang(), chrono::Datelike::weekday(&day).number_from_monday() as u8), day.format("%d/%m/%Y")),
                if plan.items.is_empty() {
                    Empty { text: app.t("planning.nothing"), illustration: "calendar" }
                } else {
                    div { class: "stats-inline",
                        span { Icon { name: "clock" } {app.ta("planning.total_travel", &[("minutes", plan.travel_minutes.to_string())])} }
                        if plan.conflicts > 0 { span { class: "bad", Icon { name: "alert" } {app.ta("planning.conflicts", &[("count", plan.conflicts.to_string())])} } }
                        if plan.unknown > 0 { span { class: "warn", {app.ta("planning.unknown", &[("count", plan.unknown.to_string())])} } }
                    }
                    Timeline { plan: plan.clone() }
                }
            }
        }
        crate::pages::planning_extra::TripCalculator {}
    }
}

#[component]
fn Week() -> Element {
    let app = use_app();
    let lang = app.lang();
    let data = app.data.read();
    let mut weekday = use_signal(|| 1u8);
    let mut start = use_signal(|| "08:25".to_string());
    let mut end = use_signal(|| "09:15".to_string());
    let mut class_id = use_signal(String::new);
    let mut school_id = use_signal(String::new);
    let mut subject = use_signal(String::new);
    let mut room = use_signal(String::new);
    let mut label = use_signal(String::new);
    let max_day = if data.slots.iter().any(|s| s.weekday == 6) {
        6
    } else {
        5
    };
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let schools: Vec<(String, String)> = data
        .schools
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let subjects: Vec<(String, String)> = data
        .profile
        .subjects
        .iter()
        .map(|s| (s.clone(), data.subject_name(s, lang)))
        .collect();

    rsx! {
        div { class: "week",
            for wd in 1..=max_day {
                div { key: "{wd}", class: "week-day",
                    h3 { {weekday_name(lang, wd)} }
                    {
                        let mut slots: Vec<&ScheduleSlot> = data.slots.iter().filter(|s| s.weekday == wd).collect();
                        slots.sort_by_key(|s| s.start);
                        rsx! {
                            for s in slots {
                                {
                                    let sid = s.id.clone();
                                    let class = s.class_id.as_deref().and_then(|c| data.class(c));
                                    let color = class.map(|c| c.color.clone()).unwrap_or("#64748b".into());
                                    let place = data.slot_place(s).map(|(sc, _)| sc.name.clone()).unwrap_or_default();
                                    let title = [class.map(|c| c.name.clone()), s.subject.as_deref().map(|x| data.subject_name(x, lang)), Some(s.label.clone()).filter(|l| !l.is_empty())]
                                        .into_iter().flatten().collect::<Vec<_>>().join(" · ");
                                    rsx! {
                                        div { key: "{s.id}", class: "slot", style: "--accent: {color}",
                                            div { class: "row-main",
                                                strong { {format!("{} – {}", hm(s.start), hm(s.end))} }
                                                button { class: "btn ghost small danger", onclick: move |_| app.mutate_undoable(app.t("toast.deleted"), |d| d.slots.retain(|x| x.id != sid)), "✕" }
                                            }
                                            span { "{title}" }
                                            small { class: "muted", {[place, s.room.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Card { title: app.t("planning.add_slot"),
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("planning.weekday")} }
                    Select { value: weekday().to_string(), options: (1..=6u8).map(|d| (d.to_string(), weekday_name(lang, d))).collect::<Vec<_>>(), onchange: move |v: String| weekday.set(v.parse().unwrap_or(1)) }
                }
                label { class: "field", span { {app.t("planning.start")} } input { r#type: "time", value: "{start}", oninput: move |e| start.set(e.value()) } }
                label { class: "field", span { {app.t("planning.end")} } input { r#type: "time", value: "{end}", oninput: move |e| end.set(e.value()) } }
                label { class: "field", span { {app.t("class.label")} } Select { value: class_id(), options: classes.clone(), placeholder: app.t("common.none"), onchange: move |v| class_id.set(v) } }
                label { class: "field", span { {app.t("evaluation.subject")} } Select { value: subject(), options: subjects.clone(), placeholder: app.t("common.none"), onchange: move |v| subject.set(v) } }
                label { class: "field", span { {app.t("class.school")} } Select { value: school_id(), options: schools.clone(), placeholder: app.t("planning.school_of_class"), onchange: move |v| school_id.set(v) } }
                label { class: "field", span { {app.t("planning.room")} } input { value: "{room}", oninput: move |e| room.set(e.value()) } }
                label { class: "field", span { {app.t("planning.label")} } input { value: "{label}", placeholder: app.t("planning.label_placeholder"), oninput: move |e| label.set(e.value()) } }
            }
            button {
                class: "btn primary",
                onclick: move |_| {
                    let (Ok(s), Ok(e)) = (chrono::NaiveTime::parse_from_str(&start(), "%H:%M"), chrono::NaiveTime::parse_from_str(&end(), "%H:%M")) else {
                        app.error(app.t("planning.invalid_time"));
                        return;
                    };
                    if e <= s { app.error(app.t("planning.invalid_time")); return; }
                    let slot = ScheduleSlot {
                        id: new_id(),
                        weekday: weekday(),
                        start: s,
                        end: e,
                        class_id: Some(class_id()).filter(|v| !v.is_empty()),
                        school_id: Some(school_id()).filter(|v| !v.is_empty()),
                        subject: Some(subject()).filter(|v| !v.is_empty()),
                        room: room(),
                        label: label(),
                        source: None,
                    };
                    app.mutate(|d| d.slots.push(slot));
                    // Enchaîne : la plage suivante commence à la fin de celle-ci.
                    start.set(end());
                },
                Icon { name: "plus" }
                {app.t("common.add")}
            }
        }
        div { class: "two-cols",
            crate::pages::planning_extra::ShareSchedule {}
            crate::pages::planning_extra::SubstituteCard {}
        }
    }
}

#[component]
fn Schools() -> Element {
    let app = use_app();
    let data = app.data.read();
    let schools = data.schools.clone();
    let mut new_name = use_signal(String::new);
    rsx! {
        p { class: "muted", {app.t("planning.schools_help")} }
        div { class: "cards",
            for s in schools {
                {
                    let (id1, id2, id3) = (s.id.clone(), s.id.clone(), s.id.clone());
                    rsx! {
                        div { key: "{s.id}", class: "card",
                            div { class: "row-main",
                                input { class: "title-input", value: "{s.name}", onchange: move |e| app.mutate(|d| if let Some(x) = d.schools.iter_mut().find(|x| x.id == id1) { x.name = e.value(); x.place.label = e.value(); }) }
                                button { class: "btn ghost small danger", title: app.t("common.delete"),
                                    onclick: move |_| app.mutate_undoable(app.t("toast.deleted"), |d| {
                                        d.schools.retain(|x| x.id != id2);
                                        for c in &mut d.classes { if c.school_id.as_deref() == Some(&id2) { c.school_id = None } }
                                        for sl in &mut d.slots { if sl.school_id.as_deref() == Some(&id2) { sl.school_id = None } }
                                    }),
                                    Icon { name: "trash" }
                                }
                            }
                            PlaceInput { place: s.place.clone(), onchange: move |p: Place| app.mutate(|d| if let Some(x) = d.schools.iter_mut().find(|x| x.id == id3) { let label = x.name.clone(); x.place = Place { label, ..p }; }) }
                        }
                    }
                }
            }
        }
        Card { title: app.t("planning.add_school"),
            div { class: "row",
                input { class: "grow", value: "{new_name}", placeholder: app.t("school.name"), oninput: move |e| new_name.set(e.value()) }
                button {
                    class: "btn primary",
                    disabled: new_name().trim().is_empty(),
                    onclick: move |_| {
                        let name = new_name().trim().to_string();
                        app.mutate(|d| d.schools.push(School { id: new_id(), name: name.clone(), place: Place { label: name, ..Place::default() } }));
                        new_name.set(String::new());
                    },
                    Icon { name: "plus" }
                    {app.t("common.add")}
                }
            }
        }
        Card { title: app.t("settings.home"),
            p { class: "muted small", {app.t("settings.home_help")} }
            PlaceInput {
                place: data.profile.home.clone().unwrap_or_else(|| Place { label: app.t("settings.home"), ..Place::default() }),
                onchange: move |p: Place| app.mutate(|d| d.profile.home = Some(p)),
            }
        }
    }
}

#[component]
fn Events() -> Element {
    let app = use_app();
    let lang = app.lang();
    let data = app.data.read();
    let mut events = data.events.clone();
    events.sort_by_key(|e| e.start);
    let mut title = use_signal(String::new);
    let mut kind = use_signal(|| EventKind::Outing.id().to_string());
    let mut date = use_signal(|| crate::platform::today().format("%Y-%m-%d").to_string());
    let mut start = use_signal(|| "09:00".to_string());
    let mut end = use_signal(|| "12:00".to_string());
    let mut place = use_signal(Place::default);
    let mut class_id = use_signal(String::new);
    let mut origin = use_signal(String::new);
    let mut mode = use_signal(|| TravelMode::PublicTransport);
    let mut margin = use_signal(|| 15u32);
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();

    // Points de départ possibles : implantations et domicile.
    let mut origins: Vec<(String, String, Option<GeoPoint>)> = data
        .schools
        .iter()
        .map(|s| (format!("school:{}", s.id), s.name.clone(), s.place.point))
        .collect();
    if let Some(h) = &data.profile.home {
        origins.push(("home".into(), app.t("settings.home"), h.point));
    }
    let origin_point = origins
        .iter()
        .find(|o| o.0 == origin())
        .or(origins.first())
        .and_then(|o| o.2);
    let origin_options: Vec<(String, String)> =
        origins.iter().map(|o| (o.0.clone(), o.1.clone())).collect();
    let now = crate::platform::now();

    rsx! {
        div { class: "two-cols",
            div {
                Card { title: app.t("planning.departure_settings"),
                    div { class: "form-grid",
                        label { class: "field", span { {app.t("planning.from")} } Select { value: origin(), options: origin_options.clone(), onchange: move |v| origin.set(v) } }
                        label { class: "field", span { {app.t("planning.mode")} }
                            Select { value: mode().id().to_string(), options: TravelMode::ALL.iter().map(|m| (m.id().to_string(), app.t(m.key()))).collect::<Vec<_>>(), onchange: move |v: String| mode.set(TravelMode::from_id(&v)) }
                        }
                        label { class: "field", span { {app.t("planning.margin")} } input { r#type: "number", min: "0", max: "120", value: "{margin}", oninput: move |e| margin.set(e.value().parse().unwrap_or(15)) } }
                    }
                }
                if events.is_empty() { Empty { text: app.t("planning.no_events") } }
                for e in events.iter() {
                    {
                        let eid = e.id.clone();
                        let past = e.end < now;
                        let dep = match (origin_point, e.place.point) {
                            (Some(a), Some(b)) => planning::departure_time(a, b, e.start, mode(), margin(), &planning::offline_travel),
                            _ => None,
                        };
                        let class_names: Vec<String> = e.class_ids.iter().filter_map(|c| data.class(c)).map(|c| c.name.clone()).collect();
                        rsx! {
                            div { key: "{e.id}", class: if past { "card event-card past" } else { "card event-card" },
                                div { class: "row-main",
                                    strong { "{e.title}" }
                                    span { span { class: "badge", {app.t(&e.kind.key())} } button { title: app.t("common.delete"), "aria-label": app.t("common.delete"), class: "btn ghost small danger", onclick: move |_| app.mutate_undoable(app.t("toast.deleted"), |d| d.events.retain(|x| x.id != eid)), Icon { name: "trash" } } }
                                }
                                small { class: "muted", {format!("{} {} → {} · {}", weekday_name(lang, chrono::Datelike::weekday(&e.start.date()).number_from_monday() as u8), e.start.format("%d/%m/%Y %H:%M"), e.end.format("%H:%M"), if e.place.label.is_empty() { e.place.address.clone() } else { e.place.label.clone() })} }
                                if !class_names.is_empty() { small { class: "muted", {class_names.join(", ")} } }
                                if let Some((when, minutes)) = dep {
                                    p { class: "departure", Icon { name: "clock" } {app.ta("planning.leave_at", &[("time", when.format("%H:%M").to_string()), ("minutes", minutes.to_string()), ("margin", margin().to_string())])} }
                                } else if !past {
                                    p { class: "muted small", {app.t("planning.departure_unknown")} }
                                }
                            }
                        }
                    }
                }
            }
            Card { title: app.t("planning.add_event"),
                div { class: "form-grid",
                    label { class: "field wide", span { {app.t("planning.event_title")} } input { value: "{title}", placeholder: app.t("planning.event_title_placeholder"), oninput: move |e| title.set(e.value()) } }
                    label { class: "field", span { {app.t("planning.event_kind")} }
                        Select { value: kind(), options: EventKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(), onchange: move |v| kind.set(v) }
                    }
                    label { class: "field", span { {app.t("class.label")} } Select { value: class_id(), options: classes.clone(), placeholder: app.t("common.none"), onchange: move |v| class_id.set(v) } }
                    label { class: "field", span { {app.t("planning.date")} } input { r#type: "date", value: "{date}", oninput: move |e| date.set(e.value()) } }
                    label { class: "field", span { {app.t("planning.start")} } input { r#type: "time", value: "{start}", oninput: move |e| start.set(e.value()) } }
                    label { class: "field", span { {app.t("planning.end")} } input { r#type: "time", value: "{end}", oninput: move |e| end.set(e.value()) } }
                    label { class: "field wide", span { {app.t("planning.place_name")} } input { value: "{place().label}", placeholder: app.t("planning.event_place_placeholder"), oninput: move |e| place.write().label = e.value() } }
                }
                PlaceInput { place: place(), onchange: move |p| place.set(p) }
                button {
                    class: "btn primary",
                    disabled: title().trim().is_empty(),
                    onclick: move |_| {
                        let d = chrono::NaiveDate::parse_from_str(&date(), "%Y-%m-%d");
                        let s = chrono::NaiveTime::parse_from_str(&start(), "%H:%M");
                        let e = chrono::NaiveTime::parse_from_str(&end(), "%H:%M");
                        let (Ok(d), Ok(s), Ok(e)) = (d, s, e) else { app.error(app.t("planning.invalid_time")); return; };
                        let ev = Event {
                            id: new_id(),
                            title: title().trim().to_string(),
                            kind: EventKind::from_id(&kind()),
                            start: d.and_time(s),
                            end: d.and_time(e.max(s)),
                            place: place(),
                            class_ids: if class_id().is_empty() { vec![] } else { vec![class_id()] },
                            notes: String::new(),
                        };
                        app.mutate(|data| data.events.push(ev));
                        title.set(String::new());
                        place.set(Place::default());
                        app.notify(app.t("toast.saved"));
                    },
                    Icon { name: "plus" }
                    {app.t("common.add")}
                }
            }
        }
    }
}
