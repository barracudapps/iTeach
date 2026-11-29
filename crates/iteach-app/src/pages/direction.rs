//! Mode Direction : ressources, contraintes, génération et partage des horaires.

use crate::components::{Card, Empty, Icon, PageHead, Select, Stat};
use crate::platform;
use crate::state::{use_app, AppState};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use dioxus::prelude::*;
use iteach_core::catalog::catalog;
use iteach_core::i18n::{fmt_number, weekday_name, Lang};
use iteach_core::model::{new_id, Data, Id, Place, TravelMode};
use iteach_core::online;
use iteach_core::planning::{self, estimate_minutes_at};
use iteach_core::share;
use iteach_core::timetable::{
    belgian_default_periods, check_supervision, solve, suggest_supervisors, Activity, ActivityKind,
    Busy, DClass, DSchool, DirectionData, Entry, HalfDay, Period, Qualification, Requirement,
    RoomType, SolveOptions, Staff, SupervisionRule, Unavailability,
};
use std::collections::HashMap;

// ───────────────────────────── Outils ─────────────────────────────

fn hhmm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

fn toggle<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if let Some(i) = v.iter().position(|y| *y == x) {
        v.remove(i);
    } else {
        v.push(x);
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn weekday_opts(lang: Lang, max: u8) -> Vec<(String, String)> {
    (1..=max)
        .map(|d| (d.to_string(), weekday_name(lang, d)))
        .collect()
}

fn travel_opts(app: AppState) -> Vec<(String, String)> {
    TravelMode::ALL
        .iter()
        .map(|m| (m.key().to_string(), app.t(m.key())))
        .collect()
}

fn travel_from_key(key: &str) -> Option<TravelMode> {
    TravelMode::ALL.into_iter().find(|m| m.key() == key)
}

fn school_opts(dir: &DirectionData) -> Vec<(String, String)> {
    dir.schools
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect()
}

fn staff_name(dir: &DirectionData, id: &str) -> String {
    dir.staff(id).map(|s| s.name.clone()).unwrap_or_default()
}

fn school_name(dir: &DirectionData, id: &str) -> String {
    dir.school(id).map(|s| s.name.clone()).unwrap_or_default()
}

/// Matières proposées : celles du personnel d'abord, puis tout le catalogue.
fn subject_options(data: &Data, lang: Lang, extra: &[String]) -> Vec<(String, String)> {
    let mut ids: Vec<String> = vec![];
    for id in data
        .direction
        .staff
        .iter()
        .flat_map(|s| s.subjects.iter())
        .chain(extra.iter())
    {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    let mut first: Vec<(String, String)> = ids
        .iter()
        .map(|id| (id.clone(), data.subject_name(id, lang)))
        .collect();
    first.sort_by_key(|a| a.1.to_lowercase());
    let mut rest: Vec<(String, String)> = catalog()
        .subjects
        .iter()
        .filter(|s| !ids.contains(&s.id))
        .map(|s| (s.id.clone(), s.name.get(lang).to_string()))
        .collect();
    rest.sort_by_key(|a| a.1.to_lowercase());
    rest.dedup_by(|a, b| a.0 == b.0);
    first.extend(rest);
    first
}

fn upd_school(app: AppState, id: Signal<String>, f: impl FnOnce(&mut DSchool)) {
    let id = id.peek().to_string();
    app.mutate(|d| {
        if let Some(s) = d.direction.schools.iter_mut().find(|s| s.id == id) {
            f(s)
        }
    });
}

fn upd_staff(app: AppState, id: &str, f: impl FnOnce(&mut Staff)) {
    app.mutate(|d| {
        if let Some(s) = d.direction.staff.iter_mut().find(|s| s.id == id) {
            f(s)
        }
    });
}

fn upd_class(app: AppState, id: &str, f: impl FnOnce(&mut DClass)) {
    app.mutate(|d| {
        if let Some(s) = d.direction.classes.iter_mut().find(|s| s.id == id) {
            f(s)
        }
    });
}

fn upd_req(app: AppState, id: Signal<String>, f: impl FnOnce(&mut Requirement)) {
    let id = id.peek().to_string();
    app.mutate(|d| {
        if let Some(s) = d.direction.requirements.iter_mut().find(|s| s.id == id) {
            f(s)
        }
    });
}

fn upd_act(app: AppState, id: Signal<String>, f: impl FnOnce(&mut Activity)) {
    let id = id.peek().to_string();
    app.mutate(|d| {
        if let Some(s) = d.direction.activities.iter_mut().find(|s| s.id == id) {
            f(s)
        }
    });
}

fn parse_u32(s: &str) -> Option<u32> {
    s.trim().parse::<u32>().ok()
}

// ───────────────────────────── Composants communs ─────────────────────────────

#[component]
fn Chip(label: String, on: bool, onclick: EventHandler<()>) -> Element {
    rsx! {
        button { class: if on { "chip on" } else { "chip" }, r#type: "button", onclick: move |_| onclick.call(()), "{label}" }
    }
}

/// Saisie d'un lieu : adresse, localisation en ligne, coordonnées « lat, lon ».
#[component]
fn PlaceEditor(place: Place, onchange: EventHandler<Place>) -> Element {
    let app = use_app();
    let mut busy = use_signal(|| false);
    let mut results = use_signal(Vec::<online::GeoResult>::new);
    let coords = place
        .point
        .map(|p| format!("{:.5}, {:.5}", p.lat, p.lon))
        .unwrap_or_default();
    let (p1, p2, p3) = (place.clone(), place.clone(), place.clone());
    rsx! {
        div { class: "place-input",
            div { class: "row",
                input {
                    class: "grow",
                    value: "{place.address}",
                    placeholder: app.t("school.address_placeholder"),
                    onchange: move |e| {
                        let mut p = p1.clone();
                        p.address = e.value();
                        onchange.call(p)
                    },
                }
                button {
                    class: "btn small",
                    r#type: "button",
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
            }
            for r in results() {
                {
                    let base = place.clone();
                    let rr = r.clone();
                    rsx! {
                        button {
                            class: "result",
                            r#type: "button",
                            onclick: move |_| {
                                let mut p = base.clone();
                                p.point = Some(rr.point);
                                if p.address.is_empty() {
                                    p.address = rr.label.clone();
                                }
                                onchange.call(p);
                                results.set(vec![]);
                            },
                            "{r.label}"
                        }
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
                        let mut p = p3.clone();
                        p.point = planning::parse_point(&e.value());
                        if p.point.is_none() && !e.value().trim().is_empty() {
                            app.error(app.t("planning.invalid_coords"));
                        }
                        onchange.call(p)
                    },
                }
                if place.point.is_some() {
                    span { class: "good", Icon { name: "check" } }
                } else {
                    span { class: "warn small", {app.t("planning.no_coords")} }
                }
            }
        }
    }
}

// ───────────────────────────── Page ─────────────────────────────

#[component]
pub fn Direction() -> Element {
    let app = use_app();
    let mut tab = use_signal(|| 0usize);
    let tabs = [
        app.t("direction.tab_schools"),
        app.t("direction.tab_staff"),
        app.t("direction.tab_classes"),
        app.t("direction.tab_timetable"),
        app.t("direction.tab_activities"),
    ];
    rsx! {
        PageHead { title: app.t("nav.direction"), subtitle: app.t("direction.subtitle") }
        div { class: "tabs",
            for (i, label) in tabs.iter().enumerate() {
                button { key: "{i}", class: if tab() == i { "tab on" } else { "tab" }, onclick: move |_| tab.set(i), "{label}" }
            }
        }
        div { class: "direction",
            match tab() {
                0 => rsx! { SchoolsTab {} },
                1 => rsx! { StaffTab {} },
                2 => rsx! { ClassesTab {} },
                3 => rsx! { TimetableTab {} },
                _ => rsx! { ActivitiesTab {} },
            }
        }
        crate::pages::exchange::ExchangeCard {}
    }
}

// ───────────────────────────── 1. Établissements ─────────────────────────────

#[component]
fn SchoolsTab() -> Element {
    let app = use_app();
    let mut name = use_signal(String::new);
    let ids: Vec<String> = app
        .data
        .read()
        .direction
        .schools
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let mut add = move |_| {
        let n = name().trim().to_string();
        if n.is_empty() {
            return;
        }
        app.mutate(|d| d.direction.schools.push(DSchool::new(&n)));
        name.set(String::new());
    };
    rsx! {
        Card { title: app.t("direction.school_add"),
            p { class: "muted", {app.t("direction.schools_intro")} }
            div { class: "row",
                input { value: "{name}", placeholder: app.t("school.name"), oninput: move |e| name.set(e.value()), onkeydown: move |e| if e.key() == Key::Enter { add(()) } }
                button { class: "btn primary", disabled: name().trim().is_empty(), onclick: move |_| add(()),
                    Icon { name: "plus" }
                    {app.t("common.add")}
                }
            }
        }
        if ids.is_empty() {
            Empty { text: app.t("direction.schools_empty") }
        }
        for id in ids {
            SchoolCard { key: "{id}", id: id.clone() }
        }
    }
}

#[component]
fn SchoolCard(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let sid = use_signal(|| id.clone());
    let mut confirm = use_signal(|| false);
    let data = app.data.read();
    let Some(s) = data.direction.school(&id).cloned() else {
        return rsx! {};
    };
    let n_classes = data
        .direction
        .classes
        .iter()
        .filter(|c| c.school_id == id)
        .count();
    drop(data);
    let place = s.place.clone();
    let name_label = s.name.clone();
    rsx! {
        Card { title: s.name.clone(),
            div { class: "form-grid",
                label { class: "field wide",
                    span { {app.t("school.name")} }
                    input {
                        value: "{s.name}",
                        onchange: move |e| {
                            let v = e.value();
                            if !v.trim().is_empty() {
                                upd_school(app, sid, |s| {
                                    s.name = v.trim().to_string();
                                    s.place.label = s.name.clone();
                                })
                            }
                        },
                    }
                }
            }
            div { class: "field",
                span { {app.t("school.address")} }
                PlaceEditor { place, onchange: move |p: Place| upd_school(app, sid, |s| s.place = Place { label: s.name.clone(), ..p }) }
            }
            div { class: "field",
                span { {app.t("direction.school_days")} }
                div { class: "chips",
                    for d in 1u8..=6 {
                        Chip { key: "{d}", label: weekday_name(lang, d), on: s.days.contains(&d), onclick: move |_| upd_school(app, sid, |s| { toggle(&mut s.days, d); s.days.sort_unstable(); }) }
                    }
                }
                label { class: "row check",
                    input { r#type: "checkbox", checked: s.wednesday_afternoon_off, onchange: move |e| upd_school(app, sid, |s| s.wednesday_afternoon_off = e.checked()) }
                    span { {app.t("direction.wednesday_off")} }
                }
            }
            div { class: "field",
                span { {app.t("direction.periods")} }
                div { class: "dir-periods",
                    for (i, p) in s.periods.iter().enumerate() {
                        div { class: "row", key: "{i}",
                            span { class: "badge", "{i + 1}" }
                            input { r#type: "time", value: hhmm(p.start), onchange: move |e| if let Some(t) = parse_hhmm(&e.value()) { upd_school(app, sid, |s| if let Some(p) = s.periods.get_mut(i) { p.start = t }) } }
                            span { "–" }
                            input { r#type: "time", value: hhmm(p.end), onchange: move |e| if let Some(t) = parse_hhmm(&e.value()) { upd_school(app, sid, |s| if let Some(p) = s.periods.get_mut(i) { p.end = t }) } }
                            button { class: "btn ghost small danger", title: app.t("common.delete"), onclick: move |_| upd_school(app, sid, |s| { if i < s.periods.len() { s.periods.remove(i); } }),
                                Icon { name: "trash" }
                            }
                        }
                    }
                }
                div { class: "row",
                    button {
                        class: "btn small",
                        onclick: move |_| {
                            upd_school(app, sid, |s| {
                                let start = s.periods.last().map(|p| p.end + Duration::minutes(10)).unwrap_or_else(|| NaiveTime::from_hms_opt(8, 25, 0).unwrap_or_default());
                                let end = start + Duration::minutes(50);
                                if end > start {
                                    s.periods.push(Period { start, end });
                                }
                            })
                        },
                        Icon { name: "plus" }
                        {app.t("direction.period_add")}
                    }
                    button { class: "btn small ghost", onclick: move |_| upd_school(app, sid, |s| s.periods = belgian_default_periods()),
                        Icon { name: "refresh" }
                        {app.t("direction.periods_reset")}
                    }
                }
            }
            div { class: "field",
                span { {app.t("direction.rooms")} }
                p { class: "muted small", {app.t("direction.rooms_hint")} }
                for (i, r) in s.rooms.iter().enumerate() {
                    div { class: "row", key: "{i}",
                        input { value: "{r.name}", placeholder: app.t("direction.room_name"), onchange: move |e| upd_school(app, sid, |s| if let Some(r) = s.rooms.get_mut(i) { r.name = e.value().trim().to_string() }) }
                        input {
                            class: "narrow",
                            r#type: "number",
                            min: "1",
                            value: "{r.count}",
                            onchange: move |e| if let Some(n) = parse_u32(&e.value()) { upd_school(app, sid, |s| if let Some(r) = s.rooms.get_mut(i) { r.count = n.max(1) }) },
                        }
                        button { class: "btn ghost small danger", onclick: move |_| upd_school(app, sid, |s| { if i < s.rooms.len() { s.rooms.remove(i); } }),
                            Icon { name: "trash" }
                        }
                    }
                }
                div { class: "row",
                    button { class: "btn small", onclick: move |_| upd_school(app, sid, |s| s.rooms.push(RoomType { name: String::new(), count: 1 })),
                        Icon { name: "plus" }
                        {app.t("direction.room_add")}
                    }
                }
            }
            div { class: "row end",
                span { class: "muted small", {app.ta("direction.school_classes", &[("n", n_classes.to_string())])} }
                if confirm() {
                    span { class: "bad small", {app.ta("direction.school_delete_warn", &[("name", name_label.clone())])} }
                    button { class: "btn ghost small", onclick: move |_| confirm.set(false), {app.t("common.cancel")} }
                    button {
                        class: "btn danger small",
                        onclick: move |_| {
                            let id = sid.peek().to_string();
                            app.mutate(|d| {
                                let dir = &mut d.direction;
                                let class_ids: Vec<Id> = dir.classes.iter().filter(|c| c.school_id == id).map(|c| c.id.clone()).collect();
                                dir.classes.retain(|c| c.school_id != id);
                                dir.requirements.retain(|r| !class_ids.contains(&r.class_id));
                                dir.schools.retain(|s| s.id != id);
                                for st in &mut dir.staff {
                                    st.school_ids.retain(|x| *x != id);
                                }
                                dir.activities.retain(|a| a.school_id != id);
                                dir.timetable = None;
                            });
                        },
                        {app.t("common.confirm")}
                    }
                } else {
                    button { class: "btn ghost small danger", onclick: move |_| confirm.set(true),
                        Icon { name: "trash" }
                        {app.t("direction.school_delete")}
                    }
                }
            }
        }
    }
}

// ───────────────────────────── 2. Personnel ─────────────────────────────

#[component]
fn StaffTab() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut name = use_signal(String::new);
    let mut selected = use_signal(String::new);
    let data = app.data.read();
    let dir = &data.direction;
    let rows: Vec<_> = dir
        .staff
        .iter()
        .map(|s| {
            let schools = if s.school_ids.is_empty() {
                app.t("direction.all_schools")
            } else {
                s.school_ids
                    .iter()
                    .map(|i| school_name(dir, i))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let subjects = s
                .subjects
                .iter()
                .map(|i| data.subject_name(i, lang))
                .collect::<Vec<_>>()
                .join(", ");
            let quals = s
                .qualifications
                .iter()
                .map(|q| app.t(&q.key()))
                .collect::<Vec<_>>();
            (
                s.id.clone(),
                s.name.clone(),
                schools,
                subjects,
                quals,
                dir.assigned_load(&s.id),
                s.max_periods,
            )
        })
        .collect();
    drop(data);
    let mut add = move |_| {
        let n = name().trim().to_string();
        if n.is_empty() {
            return;
        }
        let st = Staff::new(&n);
        selected.set(st.id.clone());
        app.mutate(|d| d.direction.staff.push(st));
        name.set(String::new());
    };
    rsx! {
        Card { title: app.t("direction.staff_add"),
            div { class: "row",
                input { value: "{name}", placeholder: app.t("direction.staff_name"), oninput: move |e| name.set(e.value()), onkeydown: move |e| if e.key() == Key::Enter { add(()) } }
                button { class: "btn primary", disabled: name().trim().is_empty(), onclick: move |_| add(()),
                    Icon { name: "plus" }
                    {app.t("common.add")}
                }
            }
        }
        if rows.is_empty() {
            Empty { text: app.t("direction.staff_empty") }
        } else {
            Card {
                div { class: "table-wrap",
                    table { class: "table",
                        thead {
                            tr {
                                th { {app.t("direction.staff_name")} }
                                th { {app.t("direction.staff_schools")} }
                                th { {app.t("direction.staff_subjects")} }
                                th { {app.t("direction.staff_qualifications")} }
                                th { class: "num", {app.t("direction.staff_load")} }
                            }
                        }
                        tbody {
                            for (id, n, schools, subjects, quals, load, max) in rows {
                                {
                                    let id2 = id.clone();
                                    rsx! {
                                        tr { key: "{id}", class: if *selected.read() == id { "clickable on" } else { "clickable" }, onclick: move |_| selected.set(id2.clone()),
                                            td { strong { "{n}" } }
                                            td { "{schools}" }
                                            td { class: "small", "{subjects}" }
                                            td {
                                                div { class: "chips",
                                                    for q in quals {
                                                        span { class: "chip small", "{q}" }
                                                    }
                                                }
                                            }
                                            td { class: if load > max { "num bad" } else { "num" }, "{load} / {max}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if !selected.read().is_empty() {
            StaffEditor { key: "{selected}", id: selected.read().clone(), onclose: move |_| selected.set(String::new()) }
        }
    }
}

#[component]
fn StaffEditor(id: String, onclose: EventHandler<()>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut query = use_signal(String::new);
    let mut confirm = use_signal(|| false);
    let data = app.data.read();
    let dir = &data.direction;
    let Some(s) = dir.staff(&id).cloned() else {
        return rsx! {};
    };
    let schools = dir.schools.clone();
    let load = dir.assigned_load(&id);
    let generated = dir.timetable.as_ref().map(|t| t.for_staff(&id).len());
    let q = query().trim().to_lowercase();
    let mut hits: Vec<(String, String)> = if q.is_empty() {
        vec![]
    } else {
        catalog()
            .subjects
            .iter()
            .filter(|x| !s.subjects.contains(&x.id) && x.name.get(lang).to_lowercase().contains(&q))
            .map(|x| (x.id.clone(), x.name.get(lang).to_string()))
            .collect()
    };
    hits.sort();
    hits.dedup_by(|a, b| a.0 == b.0);
    hits.truncate(24);
    let chosen: Vec<(String, String)> = s
        .subjects
        .iter()
        .map(|i| (i.clone(), data.subject_name(i, lang)))
        .collect();
    drop(data);
    let (i1, i2, i3, i4, i5, i6, i7, i8) = (
        id.clone(),
        id.clone(),
        id.clone(),
        id.clone(),
        id.clone(),
        id.clone(),
        id.clone(),
        id.clone(),
    );
    let home = s.home.clone().unwrap_or_default();
    rsx! {
        Card { title: s.name.clone(),
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("direction.staff_name")} }
                    input { value: "{s.name}", onchange: move |e| { let v = e.value(); if !v.trim().is_empty() { upd_staff(app, &i1, |s| s.name = v.trim().to_string()) } } }
                }
                label { class: "field",
                    span { {app.t("direction.staff_phone")} }
                    input { r#type: "tel", value: "{s.phone}", placeholder: "+32 470 00 00 00", onchange: move |e| upd_staff(app, &i2, |s| s.phone = e.value().trim().to_string()) }
                }
                label { class: "field",
                    span { {app.t("direction.staff_email")} }
                    input { r#type: "email", value: "{s.email}", onchange: move |e| upd_staff(app, &i3, |s| s.email = e.value().trim().to_string()) }
                }
                label { class: "field",
                    span { {app.t("direction.staff_max")} }
                    input { r#type: "number", min: "1", max: "40", value: "{s.max_periods}", onchange: move |e| if let Some(n) = parse_u32(&e.value()) { upd_staff(app, &i4, |s| s.max_periods = n.clamp(1, 60)) } }
                }
                div { class: "field",
                    span { {app.t("direction.staff_travel")} }
                    Select {
                        value: s.travel_mode.key().to_string(),
                        options: travel_opts(app),
                        onchange: move |v: String| if let Some(m) = travel_from_key(&v) { upd_staff(app, &i5, |s| s.travel_mode = m) },
                    }
                }
            }
            div { class: "field",
                span { {app.t("direction.staff_home")} }
                PlaceEditor {
                    place: home,
                    onchange: move |p: Place| upd_staff(app, &i6, |s| s.home = Some(Place { label: app.t("direction.home_label"), ..p })),
                }
            }
            div { class: "field",
                span { {app.t("direction.staff_schools")} }
                div { class: "chips",
                    for sc in schools {
                        {
                            let scid = sc.id.clone();
                            let i = id.clone();
                            rsx! {
                                Chip { key: "{sc.id}", label: sc.name.clone(), on: s.school_ids.contains(&sc.id), onclick: move |_| upd_staff(app, &i, |s| toggle(&mut s.school_ids, scid.clone())) }
                            }
                        }
                    }
                }
                small { class: "muted", {app.t("direction.staff_schools_hint")} }
            }
            div { class: "field",
                span { {app.t("direction.staff_subjects")} }
                div { class: "chips",
                    for (sid , label) in chosen {
                        {
                            let i = id.clone();
                            rsx! {
                                Chip { key: "{sid}", label, on: true, onclick: move |_| upd_staff(app, &i, |s| toggle(&mut s.subjects, sid.clone())) }
                            }
                        }
                    }
                }
                input { value: "{query}", placeholder: app.t("direction.subject_search"), oninput: move |e| query.set(e.value()) }
                div { class: "chips",
                    for (sid , label) in hits {
                        {
                            let i = id.clone();
                            rsx! {
                                Chip { key: "{sid}", label, on: false, onclick: move |_| upd_staff(app, &i, |s| toggle(&mut s.subjects, sid.clone())) }
                            }
                        }
                    }
                }
            }
            div { class: "field",
                span { {app.t("direction.staff_qualifications")} }
                div { class: "chips",
                    for qu in Qualification::ALL {
                        {
                            let i = id.clone();
                            rsx! {
                                Chip { key: "{qu.id()}", label: app.t(&qu.key()), on: s.qualifications.contains(&qu), onclick: move |_| upd_staff(app, &i, |s| toggle(&mut s.qualifications, qu)) }
                            }
                        }
                    }
                }
            }
            div { class: "field",
                span { {app.t("direction.staff_unavailable")} }
                for (n, u) in s.unavailable.iter().enumerate() {
                    {
                        let (a, b, c, d) = (id.clone(), id.clone(), id.clone(), id.clone());
                        rsx! {
                            div { class: "row", key: "{n}",
                                Select {
                                    value: u.weekday.to_string(),
                                    options: weekday_opts(lang, 6),
                                    onchange: move |v: String| if let Ok(w) = v.parse::<u8>() { upd_staff(app, &a, |s| if let Some(u) = s.unavailable.get_mut(n) { u.weekday = w }) },
                                }
                                input { r#type: "time", value: hhmm(u.start), onchange: move |e| if let Some(t) = parse_hhmm(&e.value()) { upd_staff(app, &b, |s| if let Some(u) = s.unavailable.get_mut(n) { u.start = t }) } }
                                span { "–" }
                                input { r#type: "time", value: hhmm(u.end), onchange: move |e| if let Some(t) = parse_hhmm(&e.value()) { upd_staff(app, &c, |s| if let Some(u) = s.unavailable.get_mut(n) { u.end = t }) } }
                                button { class: "btn ghost small danger", onclick: move |_| upd_staff(app, &d, |s| { if n < s.unavailable.len() { s.unavailable.remove(n); } }),
                                    Icon { name: "trash" }
                                }
                            }
                        }
                    }
                }
                div { class: "row",
                    button {
                        class: "btn small",
                        onclick: move |_| {
                            upd_staff(app, &i7, |s| {
                                s.unavailable.push(Unavailability {
                                    weekday: 1,
                                    start: NaiveTime::from_hms_opt(8, 0, 0).unwrap_or_default(),
                                    end: NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default(),
                                })
                            })
                        },
                        Icon { name: "plus" }
                        {app.t("direction.unavailable_add")}
                    }
                }
            }
            div { class: "field",
                span { {app.t("direction.staff_preferred_off")} }
                div { class: "chips",
                    for d in 1u8..=5 {
                        for half in [HalfDay::Morning, HalfDay::Afternoon] {
                            {
                                let i = id.clone();
                                let key = (d, half);
                                let label = format!("{} · {}", weekday_name(lang, d), app.t(if half == HalfDay::Morning { "halfday.morning" } else { "halfday.afternoon" }));
                                rsx! {
                                    Chip { key: "{d}{half:?}", label, on: s.preferred_off.contains(&key), onclick: move |_| upd_staff(app, &i, |s| toggle(&mut s.preferred_off, key)) }
                                }
                            }
                        }
                    }
                }
            }
            p { class: if load > s.max_periods { "bad" } else { "muted" },
                {app.ta("direction.staff_load_line", &[("load", load.to_string()), ("max", s.max_periods.to_string())])}
                if let Some(g) = generated {
                    " · "
                    {app.ta("direction.staff_generated", &[("n", g.to_string())])}
                }
            }
            div { class: "row end",
                button { class: "btn ghost", onclick: move |_| onclose.call(()), {app.t("direction.close")} }
                if confirm() {
                    button { class: "btn ghost small", onclick: move |_| confirm.set(false), {app.t("common.cancel")} }
                    button {
                        class: "btn danger small",
                        onclick: move |_| {
                            let id = i8.clone();
                            app.mutate(|d| {
                                let dir = &mut d.direction;
                                dir.staff.retain(|s| s.id != id);
                                for r in &mut dir.requirements {
                                    if r.teacher_id.as_deref() == Some(id.as_str()) {
                                        r.teacher_id = None;
                                    }
                                    r.co_teacher_ids.retain(|x| *x != id);
                                }
                                for a in &mut dir.activities {
                                    a.staff_ids.retain(|x| *x != id);
                                }
                                dir.timetable = None;
                            });
                            onclose.call(());
                        },
                        {app.t("common.confirm")}
                    }
                } else {
                    button { class: "btn ghost small danger", onclick: move |_| confirm.set(true),
                        Icon { name: "trash" }
                        {app.t("direction.staff_delete")}
                    }
                }
            }
        }
    }
}

// ───────────────────────────── 3. Classes & grille-horaire ─────────────────────────────

#[component]
fn ClassesTab() -> Element {
    let app = use_app();
    let mut name = use_signal(String::new);
    let mut school = use_signal(String::new);
    let mut selected = use_signal(String::new);
    let data = app.data.read();
    let dir = &data.direction;
    if dir.schools.is_empty() {
        return rsx! {
            Empty { text: app.t("direction.need_school") }
        };
    }
    let schools = school_opts(dir);
    let cur_school = if schools.iter().any(|(i, _)| *i == school()) {
        school()
    } else {
        schools[0].0.clone()
    };
    let multi = dir.schools.len() > 1;
    let rows: Vec<(String, String, String, u32)> = dir
        .classes
        .iter()
        .map(|c| {
            (
                c.id.clone(),
                c.name.clone(),
                school_name(dir, &c.school_id),
                dir.requirements
                    .iter()
                    .filter(|r| r.class_id == c.id)
                    .map(|r| r.periods)
                    .sum(),
            )
        })
        .collect();
    drop(data);
    let cs = cur_school.clone();
    let mut add = move |_| {
        let n = name().trim().to_string();
        if n.is_empty() {
            return;
        }
        let c = DClass {
            id: new_id(),
            name: n,
            school_id: cs.clone(),
        };
        selected.set(c.id.clone());
        app.mutate(|d| d.direction.classes.push(c));
        name.set(String::new());
    };
    rsx! {
        div { class: "two-cols",
            div {
                Card { title: app.t("direction.class_add"),
                    div { class: "row",
                        input { value: "{name}", placeholder: app.t("direction.class_name"), oninput: move |e| name.set(e.value()) }
                        if multi {
                            Select { value: cur_school.clone(), options: schools.clone(), onchange: move |v: String| school.set(v) }
                        }
                        button { class: "btn primary", disabled: name().trim().is_empty(), onclick: move |_| add(()),
                            Icon { name: "plus" }
                            {app.t("common.add")}
                        }
                    }
                }
                Card {
                    if rows.is_empty() {
                        Empty { text: app.t("direction.classes_empty") }
                    } else {
                        ul { class: "rows",
                            for (id , n , sn , total) in rows {
                                {
                                    let id2 = id.clone();
                                    rsx! {
                                        li { key: "{id}", class: if *selected.read() == id { "clickable on" } else { "clickable" }, onclick: move |_| selected.set(id2.clone()),
                                            div { class: "row-main",
                                                strong { "{n}" }
                                                span {
                                                    if multi {
                                                        span { class: "muted small", "{sn}" }
                                                    }
                                                    span { class: "badge", {app.ta("direction.periods_week", &[("n", total.to_string())])} }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div {
                if selected.read().is_empty() {
                    Card { Empty { text: app.t("direction.class_select") } }
                } else {
                    ClassEditor { key: "{selected}", id: selected.read().clone(), onclose: move |_| selected.set(String::new()) }
                }
            }
        }
    }
}

#[component]
fn ClassEditor(id: String, onclose: EventHandler<()>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut new_subject = use_signal(String::new);
    let mut new_periods = use_signal(|| 2u32);
    let mut copy_from = use_signal(String::new);
    let mut confirm = use_signal(|| false);
    let data = app.data.read();
    let dir = &data.direction;
    let Some(c) = dir.class(&id).cloned() else {
        return rsx! {};
    };
    let school = dir.school(&c.school_id).cloned();
    let reqs: Vec<Requirement> = dir
        .requirements
        .iter()
        .filter(|r| r.class_id == id)
        .cloned()
        .collect();
    let total: u32 = reqs.iter().map(|r| r.periods).sum();
    let available: u32 = school
        .as_ref()
        .map(|s| {
            let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default();
            s.days
                .iter()
                .map(|&d| {
                    s.periods
                        .iter()
                        .filter(|p| !(s.wednesday_afternoon_off && d == 3 && p.start >= noon))
                        .count() as u32
                })
                .sum()
        })
        .unwrap_or(0);
    let others: Vec<(String, String)> = dir
        .classes
        .iter()
        .filter(|o| o.id != id)
        .map(|o| (o.id.clone(), o.name.clone()))
        .collect();
    let subjects = subject_options(&data, lang, &[]);
    let schools = school_opts(dir);
    let cur_subject = if subjects.iter().any(|(i, _)| *i == new_subject()) {
        new_subject()
    } else {
        subjects.first().map(|s| s.0.clone()).unwrap_or_default()
    };
    drop(data);
    let (i1, i2, i3, i4) = (id.clone(), id.clone(), id.clone(), id.clone());
    let subj2 = cur_subject.clone();
    let copy_sel = copy_from();
    rsx! {
        Card { title: c.name.clone(),
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("direction.class_name")} }
                    input { value: "{c.name}", onchange: move |e| { let v = e.value(); if !v.trim().is_empty() { upd_class(app, &i1, |c| c.name = v.trim().to_string()) } } }
                }
                div { class: "field",
                    span { {app.t("school.name")} }
                    Select { value: c.school_id.clone(), options: schools, onchange: move |v: String| upd_class(app, &i2, |c| c.school_id = v) }
                }
            }
            p { class: if total > available && available > 0 { "bad" } else { "muted" },
                {app.ta("direction.class_total", &[("total", total.to_string()), ("available", available.to_string())])}
            }
            if reqs.is_empty() {
                Empty { text: app.t("direction.reqs_empty") }
            } else {
                div { class: "table-wrap",
                    table { class: "table dir-reqs",
                        thead {
                            tr {
                                th { {app.t("direction.req_subject")} }
                                th { {app.t("direction.req_periods")} }
                                th { {app.t("direction.req_teacher")} }
                                th { {app.t("direction.req_room")} }
                                th { {app.t("direction.req_double")} }
                                th { {app.t("direction.req_co")} }
                                th {}
                            }
                        }
                        tbody {
                            for r in reqs {
                                ReqRow { key: "{r.id}", id: r.id.clone() }
                            }
                        }
                    }
                }
            }
            div { class: "subform",
                strong { {app.t("direction.req_add")} }
                div { class: "row",
                    Select { value: cur_subject.clone(), options: subjects, onchange: move |v: String| new_subject.set(v) }
                    input { class: "narrow", r#type: "number", min: "1", max: "20", value: "{new_periods}", onchange: move |e| if let Some(n) = parse_u32(&e.value()) { new_periods.set(n.clamp(1, 20)) } }
                    button {
                        class: "btn primary small",
                        disabled: subj2.is_empty(),
                        onclick: move |_| {
                            let r = Requirement { id: new_id(), class_id: i3.clone(), subject: subj2.clone(), periods: new_periods(), teacher_id: None, room: None, double: false, co_teacher_ids: vec![] };
                            app.mutate(|d| d.direction.requirements.push(r));
                        },
                        Icon { name: "plus" }
                        {app.t("common.add")}
                    }
                }
                if !others.is_empty() {
                    div { class: "row",
                        Select { value: copy_sel.clone(), options: others, placeholder: app.t("direction.copy_from"), onchange: move |v: String| copy_from.set(v) }
                        button {
                            class: "btn small",
                            disabled: copy_sel.is_empty(),
                            onclick: move |_| {
                                let src = copy_from.peek().to_string();
                                let target = i4.clone();
                                app.mutate(|d| {
                                    let room_names: Vec<String> = d.direction.class(&target).and_then(|c| d.direction.school(&c.school_id)).map(|s| s.rooms.iter().map(|r| r.name.clone()).collect()).unwrap_or_default();
                                    let have: Vec<String> = d.direction.requirements.iter().filter(|r| r.class_id == target).map(|r| r.subject.clone()).collect();
                                    let copies: Vec<Requirement> = d
                                        .direction
                                        .requirements
                                        .iter()
                                        .filter(|r| r.class_id == src && !have.contains(&r.subject))
                                        .map(|r| Requirement { id: new_id(), class_id: target.clone(), room: r.room.clone().filter(|x| room_names.contains(x)), ..r.clone() })
                                        .collect();
                                    d.direction.requirements.extend(copies);
                                });
                                copy_from.set(String::new());
                                app.notify(app.t("direction.copied"));
                            },
                            Icon { name: "grid" }
                            {app.t("direction.copy_reqs")}
                        }
                    }
                }
            }
            div { class: "row end",
                button { class: "btn ghost", onclick: move |_| onclose.call(()), {app.t("direction.close")} }
                if confirm() {
                    button { class: "btn ghost small", onclick: move |_| confirm.set(false), {app.t("common.cancel")} }
                    button {
                        class: "btn danger small",
                        onclick: move |_| {
                            let cid = id.clone();
                            app.mutate(|d| {
                                let dir = &mut d.direction;
                                dir.classes.retain(|c| c.id != cid);
                                dir.requirements.retain(|r| r.class_id != cid);
                                for a in &mut dir.activities {
                                    a.class_ids.retain(|x| *x != cid);
                                }
                                dir.timetable = None;
                            });
                            onclose.call(());
                        },
                        {app.t("common.confirm")}
                    }
                } else {
                    button { class: "btn ghost small danger", onclick: move |_| confirm.set(true),
                        Icon { name: "trash" }
                        {app.t("direction.class_delete")}
                    }
                }
            }
        }
    }
}

#[component]
fn ReqRow(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let sid = use_signal(|| id.clone());
    let data = app.data.read();
    let dir = &data.direction;
    let Some(r) = dir.requirements.iter().find(|r| r.id == id).cloned() else {
        return rsx! {};
    };
    let school = dir
        .class(&r.class_id)
        .and_then(|c| dir.school(&c.school_id))
        .cloned();
    let subjects = subject_options(&data, lang, std::slice::from_ref(&r.subject));
    let sch_id = school.as_ref().map(|s| s.id.clone()).unwrap_or_default();
    let (mut qualified, mut others): (Vec<&Staff>, Vec<&Staff>) = dir.staff.iter().partition(|s| {
        s.subjects.contains(&r.subject)
            && (s.school_ids.is_empty() || s.school_ids.contains(&sch_id))
    });
    qualified.sort_by(|a, b| a.name.cmp(&b.name));
    others.sort_by(|a, b| a.name.cmp(&b.name));
    let suffix = app.t("direction.not_qualified");
    let teacher_opts: Vec<(String, String)> = qualified
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .chain(
            others
                .iter()
                .map(|s| (s.id.clone(), format!("{} {suffix}", s.name))),
        )
        .collect();
    let room_opts: Vec<(String, String)> = school
        .as_ref()
        .map(|s| {
            s.rooms
                .iter()
                .map(|x| (x.name.clone(), x.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    let co_opts: Vec<(String, String)> = dir
        .staff
        .iter()
        .filter(|s| {
            !r.co_teacher_ids.contains(&s.id) && r.teacher_id.as_deref() != Some(s.id.as_str())
        })
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let co_names: Vec<(String, String)> = r
        .co_teacher_ids
        .iter()
        .map(|i| (i.clone(), staff_name(dir, i)))
        .collect();
    drop(data);
    rsx! {
        tr {
            td { Select { value: r.subject.clone(), options: subjects, onchange: move |v: String| upd_req(app, sid, |r| r.subject = v) } }
            td { input { class: "narrow", r#type: "number", min: "1", max: "20", value: "{r.periods}", onchange: move |e| if let Some(n) = parse_u32(&e.value()) { upd_req(app, sid, |r| r.periods = n.clamp(1, 20)) } } }
            td {
                Select {
                    value: r.teacher_id.clone().unwrap_or_default(),
                    options: teacher_opts,
                    placeholder: app.t("direction.auto_teacher"),
                    onchange: move |v: String| upd_req(app, sid, |r| r.teacher_id = (!v.is_empty()).then_some(v)),
                }
            }
            td {
                Select {
                    value: r.room.clone().unwrap_or_default(),
                    options: room_opts,
                    placeholder: app.t("direction.no_room"),
                    onchange: move |v: String| upd_req(app, sid, |r| r.room = (!v.is_empty()).then_some(v)),
                }
            }
            td { input { r#type: "checkbox", checked: r.double, onchange: move |e| upd_req(app, sid, |r| r.double = e.checked()) } }
            td {
                div { class: "chips",
                    for (cid , cn) in co_names {
                        Chip { key: "{cid}", label: cn, on: true, onclick: move |_| upd_req(app, sid, |r| r.co_teacher_ids.retain(|x| *x != cid)) }
                    }
                }
                Select {
                    value: String::new(),
                    options: co_opts,
                    placeholder: app.t("direction.co_add"),
                    onchange: move |v: String| if !v.is_empty() { upd_req(app, sid, |r| r.co_teacher_ids.push(v)) },
                }
            }
            td {
                button {
                    class: "btn ghost small danger",
                    title: app.t("common.delete"),
                    onclick: move |_| {
                        let rid = sid.peek().to_string();
                        app.mutate(|d| d.direction.requirements.retain(|r| r.id != rid));
                    },
                    Icon { name: "trash" }
                }
            }
        }
    }
}

// ───────────────────────────── 4. Horaire généré ─────────────────────────────

struct Cell {
    subject: String,
    who: String,
    school: String,
    room: String,
    travel: Option<(String, bool)>,
}

struct Grid {
    days: Vec<u8>,
    rows: Vec<(NaiveTime, NaiveTime)>,
    cells: HashMap<(u8, usize), Vec<Cell>>,
    /// Déplacements entre établissements (texte, trop juste ?).
    moves: Vec<(String, bool)>,
}

fn build_grid(app: AppState, data: &Data, entries: &[&Entry], teacher: Option<&Staff>) -> Grid {
    let lang = data.profile.lang;
    let dir = &data.direction;
    let multi = dir.schools.len() > 1;
    let mut days: Vec<u8> = dir
        .schools
        .iter()
        .flat_map(|s| s.days.clone())
        .chain(entries.iter().map(|e| e.weekday))
        .collect();
    days.sort_unstable();
    days.dedup();
    let mut rows: Vec<(NaiveTime, NaiveTime)> = entries.iter().map(|e| (e.start, e.end)).collect();
    rows.sort();
    rows.dedup();
    let mut cells: HashMap<(u8, usize), Vec<Cell>> = HashMap::new();
    let mut moves = vec![];
    let mut sorted: Vec<&Entry> = entries.to_vec();
    sorted.sort_by_key(|e| (e.weekday, e.start));
    for (i, e) in sorted.iter().enumerate() {
        let who = match teacher {
            Some(_) => dir
                .class(&e.class_id)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            None => e
                .teacher_id
                .iter()
                .chain(e.co_teacher_ids.iter())
                .map(|t| staff_name(dir, t))
                .collect::<Vec<_>>()
                .join(" + "),
        };
        let mut travel = None;
        if let (Some(st), true) = (teacher, i > 0) {
            let prev = sorted[i - 1];
            if prev.weekday == e.weekday && prev.school_id != e.school_id {
                let (from, to) = (dir.school(&prev.school_id), dir.school(&e.school_id));
                let mins = match (
                    from.and_then(|s| s.place.point),
                    to.and_then(|s| s.place.point),
                ) {
                    (Some(a), Some(b)) => Some(estimate_minutes_at(
                        a,
                        b,
                        st.travel_mode,
                        e.weekday,
                        prev.end,
                    )),
                    _ => None,
                };
                let gap = (e.start - prev.end).num_minutes();
                let tight = mins.is_some_and(|m| gap < m as i64);
                let fname = from.map(|s| s.name.clone()).unwrap_or_default();
                let tname = to.map(|s| s.name.clone()).unwrap_or_default();
                let text = match mins {
                    Some(m) => app.ta(
                        "direction.tt_from",
                        &[("school", fname.clone()), ("minutes", m.to_string())],
                    ),
                    None => app.ta("direction.tt_from_unknown", &[("school", fname.clone())]),
                };
                travel = Some((text, tight));
                moves.push((
                    app.ta(
                        "direction.tt_move",
                        &[
                            ("day", weekday_name(lang, e.weekday)),
                            ("from", fname),
                            ("to", tname),
                            ("time", hhmm(prev.end)),
                            (
                                "minutes",
                                mins.map(|m| m.to_string()).unwrap_or_else(|| "?".into()),
                            ),
                            ("gap", gap.to_string()),
                        ],
                    ),
                    tight,
                ));
            }
        }
        let Some(row) = rows.iter().position(|r| *r == (e.start, e.end)) else {
            continue;
        };
        cells.entry((e.weekday, row)).or_default().push(Cell {
            subject: data.subject_name(&e.subject, lang),
            who,
            school: if multi {
                school_name(dir, &e.school_id)
            } else {
                String::new()
            },
            room: e.room.clone().unwrap_or_default(),
            travel,
        });
    }
    Grid {
        days,
        rows,
        cells,
        moves,
    }
}

fn grid_html(app: AppState, g: &Grid, lang: Lang) -> String {
    let mut h = String::from("<table><thead><tr><th></th>");
    for d in &g.days {
        h.push_str(&format!("<th>{}</th>", esc(&weekday_name(lang, *d))));
    }
    h.push_str("</tr></thead><tbody>");
    for (ri, (s, e)) in g.rows.iter().enumerate() {
        h.push_str(&format!("<tr><th>{}–{}</th>", hhmm(*s), hhmm(*e)));
        for d in &g.days {
            h.push_str("<td>");
            for c in g.cells.get(&(*d, ri)).into_iter().flatten() {
                h.push_str(&format!(
                    "<div class=\"c\"><b>{}</b><br>{}",
                    esc(&c.subject),
                    esc(&c.who)
                ));
                if !c.school.is_empty() {
                    h.push_str(&format!("<br><i>{}</i>", esc(&c.school)));
                }
                if !c.room.is_empty() {
                    h.push_str(&format!("<br>{}", esc(&c.room)));
                }
                if let Some((t, _)) = &c.travel {
                    h.push_str(&format!("<br><small>{}</small>", esc(t)));
                }
                h.push_str("</div>");
            }
            h.push_str("</td>");
        }
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table>");
    let _ = app;
    h
}

fn export_html(app: AppState, data: &Data, by_class: bool) -> String {
    let lang = data.profile.lang;
    let dir = &data.direction;
    let mut body = String::new();
    if let Some(tt) = &dir.timetable {
        if by_class {
            for c in &dir.classes {
                let g = build_grid(app, data, &tt.for_class(&c.id), None);
                body.push_str(&format!(
                    "<section><h2>{} <small>{}</small></h2>{}</section>",
                    esc(&c.name),
                    esc(&school_name(dir, &c.school_id)),
                    grid_html(app, &g, lang)
                ));
            }
        } else {
            for s in &dir.staff {
                let entries = tt.for_staff(&s.id);
                if entries.is_empty() {
                    continue;
                }
                let g = build_grid(app, data, &entries, Some(s));
                body.push_str(&format!(
                    "<section><h2>{}</h2>{}</section>",
                    esc(&s.name),
                    grid_html(app, &g, lang)
                ));
            }
        }
    }
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>\
         body{{font-family:system-ui,sans-serif;margin:24px;color:#111}}h1{{font-size:20px}}h2{{font-size:17px;margin:18px 0 6px}}small{{color:#666;font-weight:400}}\
         table{{border-collapse:collapse;width:100%;font-size:12px}}th,td{{border:1px solid #bbb;padding:4px 6px;vertical-align:top;text-align:left}}\
         thead th{{background:#eee}}.c{{margin-bottom:4px}}section{{page-break-inside:avoid;margin-bottom:22px}}@media print{{section{{page-break-after:always}}}}</style></head><body><h1>{}</h1>{}</body></html>",
        lang.code(),
        esc(&app.t("direction.export_title")),
        esc(&app.t("direction.export_title")),
        body
    )
}

#[component]
fn TimetableTab() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut busy = use_signal(|| false);
    let mut elapsed = use_signal(|| 0u64);
    let mut by_class = use_signal(|| false);
    let mut sel = use_signal(String::new);
    let mut show_qr = use_signal(|| false);

    let generate = move |_| {
        if busy() {
            return;
        }
        let dir = app.data.read().direction.clone();
        busy.set(true);
        elapsed.set(0);
        spawn(async move {
            let ticker = spawn(async move {
                loop {
                    platform::sleep_ms(1000).await;
                    elapsed += 1;
                }
            });
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1);
            let res = platform::blocking(move || {
                solve(
                    &dir,
                    SolveOptions {
                        seed,
                        iterations: 400_000,
                        max_millis: 8000,
                    },
                    &|_| {},
                )
            })
            .await;
            ticker.cancel();
            busy.set(false);
            match res {
                Ok(tt) => {
                    let hard = tt.quality.hard_violations;
                    app.mutate(|d| d.direction.timetable = Some(tt));
                    if hard > 0 {
                        app.error(app.ta("direction.tt_done_hard", &[("n", hard.to_string())]));
                    } else {
                        app.notify(app.t("direction.tt_done"));
                    }
                }
                Err(e) => app.error(e),
            }
        });
    };

    let data = app.data.read();
    let dir = &data.direction;
    let n_reqs = dir.requirements.len();
    let head = rsx! {
        Card { title: app.t("direction.tt_title"),
            p { class: "muted", {app.t("direction.tt_intro")} }
            div { class: "row",
                button { class: "btn primary", disabled: busy() || n_reqs == 0, onclick: generate,
                    Icon { name: "refresh" }
                    if dir.timetable.is_some() { {app.t("direction.tt_regenerate")} } else { {app.t("direction.tt_generate")} }
                }
                if busy() {
                    span { class: "dir-spinner" }
                    span { class: "muted", {app.ta("direction.tt_busy", &[("s", elapsed().to_string())])} }
                }
                if n_reqs == 0 {
                    span { class: "warn", {app.t("direction.tt_no_reqs")} }
                }
            }
        }
    };
    let Some(tt) = dir.timetable.clone() else {
        return rsx! {
            {head}
            Empty { text: app.t("direction.tt_none") }
        };
    };

    // Indicateurs.
    let q = &tt.quality;
    let hours = format!("{} h", fmt_number(lang, q.gap_minutes as f64 / 60.0, 1));
    let conflicts: Vec<String> = tt
        .conflicts
        .iter()
        .map(|c| {
            let mut parts = vec![app.t(&c.kind.key())];
            if let Some(r) = c
                .requirement_id
                .as_ref()
                .and_then(|rid| dir.requirements.iter().find(|r| r.id == *rid))
            {
                parts.push(format!(
                    "{} · {}",
                    dir.class(&r.class_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_default(),
                    data.subject_name(&r.subject, lang)
                ));
            }
            if let Some(s) = &c.staff_id {
                parts.push(staff_name(dir, s));
            }
            if let Some(d) = c.weekday {
                parts.push(weekday_name(lang, d));
            }
            parts.join(" — ")
        })
        .collect();

    // Sélection de la vue.
    let teacher_view = !by_class();
    let options: Vec<(String, String)> = if teacher_view {
        dir.staff
            .iter()
            .map(|s| (s.id.clone(), s.name.clone()))
            .collect()
    } else {
        dir.classes
            .iter()
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect()
    };
    let cur = if options.iter().any(|(i, _)| *i == sel()) {
        sel()
    } else {
        options.first().map(|o| o.0.clone()).unwrap_or_default()
    };
    let teacher = if teacher_view { dir.staff(&cur) } else { None };
    let entries: Vec<&Entry> = if teacher_view {
        tt.for_staff(&cur)
    } else {
        tt.for_class(&cur)
    };
    let grid = build_grid(app, &data, &entries, teacher);
    let moves = grid
        .moves
        .iter()
        .map(|(t, b)| (t.clone(), *b))
        .collect::<Vec<_>>();

    // Partage.
    let share_info = teacher.map(|s| {
        let from = {
            let n = data.profile.display_name.trim();
            if n.is_empty() {
                dir.schools
                    .first()
                    .map(|x| x.name.clone())
                    .unwrap_or_default()
            } else {
                n.to_string()
            }
        };
        let sched = share::schedule_from_timetable(dir, &s.id, &from);
        let link = share::encode_link(&sched);
        let body = share::sms_body(&sched, lang);
        (s.phone.clone(), share::sms_link(&s.phone, &body), link)
    });
    let qr = match (&share_info, show_qr()) {
        (Some((_, _, link)), true) => Some(iteach_core::live::qr_svg(link)),
        _ => None,
    };
    drop(data);

    let export = move |_| {
        let html = export_html(app, &app.data.read(), by_class());
        let name = format!("{}.html", app.t("direction.export_file"));
        let result = app.store.read().write_export(&name, html.as_bytes());
        match result {
            Ok(path) => {
                if platform::open_path(&path).is_err() {
                    app.notify(app.ta("toast.exported", &[("path", path.display().to_string())]));
                } else {
                    app.notify(app.t("generator.print_hint"));
                }
            }
            Err(e) => app.error(e.to_string()),
        }
    };

    rsx! {
        {head}
        if q.hard_violations > 0 {
            div { class: "dir-alert",
                Icon { name: "alert" }
                strong { {app.ta("direction.tt_hard_banner", &[("n", q.hard_violations.to_string())])} }
            }
        }
        div { class: "stats-row",
            Stat { label: app.t("direction.q_hard"), value: q.hard_violations.to_string(), tone: if q.hard_violations > 0 { "bad" } else { "good" } }
            Stat { label: app.t("direction.q_gaps"), value: hours }
            Stat { label: app.t("direction.q_switches"), value: q.school_switches.to_string() }
            Stat { label: app.t("direction.q_travel"), value: format!("{} min", q.travel_minutes) }
            Stat { label: app.t("direction.q_prefs"), value: q.preference_misses.to_string() }
        }
        if !conflicts.is_empty() {
            Card { title: app.t("direction.tt_conflicts"),
                ul { class: "rows",
                    for (i , c) in conflicts.iter().enumerate() {
                        li { key: "{i}", class: "bad",
                            div { class: "row-main",
                                span { Icon { name: "alert" } " {c}" }
                            }
                        }
                    }
                }
            }
        }
        Card {
            div { class: "row",
                div { class: "tabs inline",
                    button { class: if teacher_view { "tab on" } else { "tab" }, onclick: move |_| { by_class.set(false); show_qr.set(false); }, {app.t("direction.view_teacher")} }
                    button { class: if teacher_view { "tab" } else { "tab on" }, onclick: move |_| { by_class.set(true); show_qr.set(false); }, {app.t("direction.view_class")} }
                }
                Select { value: cur.clone(), options, onchange: move |v: String| { sel.set(v); show_qr.set(false); } }
                button { class: "btn small", onclick: export,
                    Icon { name: "print" }
                    {app.t("direction.export_html")}
                }
            }
            if entries.is_empty() {
                Empty { text: app.t("direction.tt_empty_entity") }
            } else {
                div { class: "table-wrap",
                    table { class: "table dir-grid",
                        thead {
                            tr {
                                th {}
                                for d in grid.days.iter() {
                                    th { key: "{d}", {weekday_name(lang, *d)} }
                                }
                            }
                        }
                        tbody {
                            for (ri , (s , e)) in grid.rows.iter().enumerate() {
                                tr { key: "{ri}",
                                    th { class: "dir-time", "{hhmm(*s)}–{hhmm(*e)}" }
                                    for d in grid.days.iter() {
                                        td { key: "{d}",
                                            for (ci , c) in grid.cells.get(&(*d, ri)).into_iter().flatten().enumerate() {
                                                div { key: "{ci}", class: if c.travel.as_ref().is_some_and(|t| t.1) { "slot dir-tight" } else { "slot" },
                                                    strong { "{c.subject}" }
                                                    span { "{c.who}" }
                                                    if !c.school.is_empty() {
                                                        small { class: "muted", "{c.school}" }
                                                    }
                                                    if !c.room.is_empty() {
                                                        small { class: "muted", "{c.room}" }
                                                    }
                                                    if let Some((t , tight)) = &c.travel {
                                                        small { class: if *tight { "bad" } else { "dir-move" },
                                                            Icon { name: "car" }
                                                            " {t}"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !moves.is_empty() {
                div { class: "field",
                    span { {app.t("direction.tt_moves")} }
                    ul { class: "rows",
                        for (i , (t , tight)) in moves.iter().enumerate() {
                            li { key: "{i}", class: if *tight { "bad" } else { "" }, "{t}" }
                        }
                    }
                }
            }
        }
        if let Some((phone , sms , link)) = share_info {
            Card { title: app.t("direction.share_title"),
                p { class: "muted", {app.t("direction.share_note")} }
                div { class: "row",
                    if phone.trim().is_empty() {
                        span { class: "warn small", {app.t("direction.share_no_phone")} }
                    }
                    a { class: "btn primary", href: "{sms}", target: "_blank",
                        Icon { name: "message" }
                        {app.t("direction.share_sms")}
                    }
                    button {
                        class: "btn",
                        onclick: move |_| {
                            let js = format!("navigator.clipboard.writeText({})", serde_json::to_string(&link).unwrap_or_default());
                            document::eval(&js);
                            app.notify(app.t("generator.copied"));
                        },
                        Icon { name: "link" }
                        {app.t("direction.share_copy")}
                    }
                    button { class: if show_qr() { "btn on" } else { "btn" }, onclick: move |_| show_qr.set(!show_qr()),
                        Icon { name: "share" }
                        {app.t("direction.share_qr")}
                    }
                }
                if let Some(svg) = qr {
                    div { class: "dir-qr", dangerous_inner_html: svg }
                }
            }
        }
    }
}

// ───────────────────────────── 5. Activités & encadrement ─────────────────────────────

#[component]
fn ActivitiesTab() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut title = use_signal(String::new);
    let mut kind = use_signal(|| ActivityKind::Outing.id().to_string());
    let mut school = use_signal(String::new);
    let mut date = use_signal(|| platform::today().format("%Y-%m-%d").to_string());
    let data = app.data.read();
    let dir = &data.direction;
    if dir.schools.is_empty() {
        return rsx! {
            Empty { text: app.t("direction.need_school") }
        };
    }
    let schools = school_opts(dir);
    let cur_school = if schools.iter().any(|(i, _)| *i == school()) {
        school()
    } else {
        schools[0].0.clone()
    };
    let mut acts: Vec<(NaiveDate, NaiveTime, String)> = dir
        .activities
        .iter()
        .map(|a| (a.date, a.start, a.id.clone()))
        .collect();
    acts.sort();
    drop(data);
    let kinds: Vec<(String, String)> = ActivityKind::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let cs = cur_school.clone();
    let mut add = move |_| {
        let t = title().trim().to_string();
        let Ok(dt) = NaiveDate::parse_from_str(&date(), "%Y-%m-%d") else {
            return;
        };
        if t.is_empty() {
            return;
        }
        let k = ActivityKind::from_id(&kind());
        let a = Activity {
            id: new_id(),
            title: t,
            kind: k,
            school_id: cs.clone(),
            date: dt,
            start: NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default(),
            end: NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default(),
            place: Place::default(),
            class_ids: vec![],
            students: 0,
            staff_ids: vec![],
            rule: SupervisionRule::default_for(k, "secondaire"),
            travel_mode: TravelMode::PublicTransport,
        };
        app.mutate(|d| d.direction.activities.push(a));
        title.set(String::new());
    };
    let _ = lang;
    rsx! {
        Card { title: app.t("direction.act_add"),
            p { class: "muted", {app.t("direction.act_intro")} }
            div { class: "form-grid",
                label { class: "field wide",
                    span { {app.t("direction.act_title")} }
                    input { value: "{title}", oninput: move |e| title.set(e.value()) }
                }
                div { class: "field",
                    span { {app.t("direction.act_kind")} }
                    Select { value: kind(), options: kinds, onchange: move |v: String| kind.set(v) }
                }
                if schools.len() > 1 {
                    div { class: "field",
                        span { {app.t("direction.act_school")} }
                        Select { value: cur_school.clone(), options: schools, onchange: move |v: String| school.set(v) }
                    }
                }
                label { class: "field",
                    span { {app.t("direction.act_date")} }
                    input { r#type: "date", value: "{date}", onchange: move |e| date.set(e.value()) }
                }
            }
            div { class: "row",
                button { class: "btn primary", disabled: title().trim().is_empty(), onclick: move |_| add(()),
                    Icon { name: "plus" }
                    {app.t("common.add")}
                }
            }
        }
        if acts.is_empty() {
            Empty { text: app.t("direction.acts_empty") }
        }
        for (_ , _ , id) in acts {
            ActivityCard { key: "{id}", id: id.clone() }
        }
        p { class: "muted small", {app.t("direction.act_note")} }
    }
}

fn busy_text(app: AppState, b: &Busy) -> String {
    match b {
        Busy::Lesson(class, t) => app.ta(
            "direction.busy_lesson",
            &[("class", class.clone()), ("time", hhmm(*t))],
        ),
        Busy::Unavailable => app.t("direction.busy_unavailable"),
        Busy::OtherActivity(title) => {
            app.ta("direction.busy_activity", &[("title", title.clone())])
        }
    }
}

#[component]
fn ActivityCard(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let sid = use_signal(|| id.clone());
    let mut open = use_signal(|| false);
    let mut show_sugg = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let data = app.data.read();
    let dir = &data.direction;
    let Some(a) = dir.activities.iter().find(|a| a.id == id).cloned() else {
        return rsx! {};
    };
    let check = check_supervision(dir, &a);
    let sugg: Vec<(String, String, Vec<String>)> = if show_sugg() {
        suggest_supervisors(dir, &a)
            .into_iter()
            .take(10)
            .map(|(sid, quals)| {
                (
                    sid.clone(),
                    staff_name(dir, &sid),
                    quals.iter().map(|q| app.t(&q.key())).collect(),
                )
            })
            .collect()
    } else {
        vec![]
    };
    let busy: Vec<String> = check
        .busy
        .iter()
        .map(|(s, b)| format!("{} : {}", staff_name(dir, s), busy_text(app, b)))
        .collect();
    let missing_q: Vec<String> = check
        .missing_qualifications
        .iter()
        .map(|q| app.t(&q.key()))
        .collect();
    let departure = check.departure.map(|(t, m)| {
        app.ta(
            "direction.departure",
            &[
                ("school", school_name(dir, &a.school_id)),
                ("time", hhmm(t)),
                ("minutes", m.to_string()),
            ],
        )
    });
    let classes: Vec<(String, String)> = dir
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let staff: Vec<(String, String)> = dir
        .staff
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let schools = school_opts(dir);
    let n_staff_known = a
        .staff_ids
        .iter()
        .filter(|i| dir.staff(i).is_some())
        .count();
    drop(data);
    let kinds: Vec<(String, String)> = ActivityKind::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let ok = check.ok;
    let counts = app.ta(
        "direction.act_counts",
        &[
            ("required", check.required_adults.to_string()),
            ("assigned", check.assigned.to_string()),
            ("missing", check.missing_adults.to_string()),
        ],
    );
    let place = a.place.clone();
    let weekday = weekday_name(lang, a.date.weekday().number_from_monday() as u8);
    let _ = n_staff_known;
    rsx! {
        Card { class: if ok { "dir-act ok" } else { "dir-act ko" },
            div { class: "row-main",
                div {
                    strong { "{a.title}" }
                    span { class: "badge", {app.t(&a.kind.key())} }
                    br {}
                    small { class: "muted", "{weekday} {a.date.format(\"%d/%m/%Y\")} · {hhmm(a.start)}–{hhmm(a.end)}" if !a.place.label.is_empty() { " · {a.place.label}" } }
                }
                if ok {
                    span { class: "dir-status good",
                        Icon { name: "check" }
                        {app.t("direction.act_ok")}
                    }
                } else {
                    span { class: "dir-status bad",
                        Icon { name: "alert" }
                        {app.t("direction.act_ko")}
                    }
                }
            }
            p { class: if check.missing_adults > 0 { "bad" } else { "muted" }, "{counts}" }
            if !missing_q.is_empty() {
                p { class: "bad", {app.ta("direction.act_missing_quals", &[("list", missing_q.join(", "))])} }
            }
            for (i , b) in busy.iter().enumerate() {
                p { key: "{i}", class: "bad", Icon { name: "clock" } " {b}" }
            }
            if let Some(dep) = departure {
                p { class: "dir-departure", Icon { name: "car" } " {dep}" }
            } else {
                p { class: "muted small", {app.t("direction.act_no_departure")} }
            }
            div { class: "row",
                button { class: "btn small", onclick: move |_| open.set(!open()),
                    Icon { name: "edit" }
                    {app.t("direction.act_edit")}
                }
                button { class: "btn small", onclick: move |_| show_sugg.set(!show_sugg()),
                    Icon { name: "users" }
                    {app.t("direction.act_suggest")}
                }
            }
            if show_sugg() {
                div { class: "subform",
                    if sugg.is_empty() {
                        p { class: "muted", {app.t("direction.act_no_suggestion")} }
                    }
                    for (stid , name , quals) in sugg {
                        div { class: "row", key: "{stid}",
                            strong { "{name}" }
                            for q in quals {
                                span { class: "chip small", "{q}" }
                            }
                            button { class: "btn small primary", onclick: move |_| upd_act(app, sid, |a| if !a.staff_ids.contains(&stid) { a.staff_ids.push(stid.clone()) }),
                                Icon { name: "plus" }
                                {app.t("direction.act_add_staff")}
                            }
                        }
                    }
                }
            }
            if open() {
                div { class: "subform",
                    div { class: "form-grid",
                        label { class: "field wide",
                            span { {app.t("direction.act_title")} }
                            input { value: "{a.title}", onchange: move |e| { let v = e.value(); if !v.trim().is_empty() { upd_act(app, sid, |a| a.title = v.trim().to_string()) } } }
                        }
                        div { class: "field",
                            span { {app.t("direction.act_kind")} }
                            Select {
                                value: a.kind.id().to_string(),
                                options: kinds,
                                onchange: move |v: String| upd_act(app, sid, |a| {
                                    a.kind = ActivityKind::from_id(&v);
                                    a.rule = SupervisionRule::default_for(a.kind, "secondaire");
                                }),
                            }
                        }
                        div { class: "field",
                            span { {app.t("direction.act_school")} }
                            Select { value: a.school_id.clone(), options: schools, onchange: move |v: String| upd_act(app, sid, |a| a.school_id = v) }
                        }
                        label { class: "field",
                            span { {app.t("direction.act_date")} }
                            input { r#type: "date", value: "{a.date.format(\"%Y-%m-%d\")}", onchange: move |e| if let Ok(d) = NaiveDate::parse_from_str(&e.value(), "%Y-%m-%d") { upd_act(app, sid, |a| a.date = d) } }
                        }
                        label { class: "field",
                            span { {app.t("direction.act_start")} }
                            input { r#type: "time", value: hhmm(a.start), onchange: move |e| if let Some(t) = parse_hhmm(&e.value()) { upd_act(app, sid, |a| a.start = t) } }
                        }
                        label { class: "field",
                            span { {app.t("direction.act_end")} }
                            input { r#type: "time", value: hhmm(a.end), onchange: move |e| if let Some(t) = parse_hhmm(&e.value()) { upd_act(app, sid, |a| a.end = t) } }
                        }
                        label { class: "field",
                            span { {app.t("direction.act_students")} }
                            input { r#type: "number", min: "0", value: "{a.students}", onchange: move |e| if let Some(n) = parse_u32(&e.value()) { upd_act(app, sid, |a| a.students = n) } }
                        }
                        div { class: "field",
                            span { {app.t("direction.act_transport")} }
                            Select {
                                value: a.travel_mode.key().to_string(),
                                options: travel_opts(app),
                                onchange: move |v: String| if let Some(m) = travel_from_key(&v) { upd_act(app, sid, |a| a.travel_mode = m) },
                            }
                        }
                        label { class: "field wide",
                            span { {app.t("direction.act_place")} }
                            input { value: "{a.place.label}", onchange: move |e| upd_act(app, sid, |a| a.place.label = e.value().trim().to_string()) }
                        }
                    }
                    PlaceEditor { place, onchange: move |p: Place| upd_act(app, sid, |a| a.place = Place { label: a.place.label.clone(), ..p }) }
                    div { class: "field",
                        span { {app.t("direction.act_classes")} }
                        div { class: "chips",
                            for (cid , cn) in classes {
                                {
                                    let on = a.class_ids.contains(&cid);
                                    rsx! {
                                        Chip { key: "{cid}", label: cn, on, onclick: move |_| upd_act(app, sid, |a| toggle(&mut a.class_ids, cid.clone())) }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "field",
                        span { {app.t("direction.act_staff")} }
                        div { class: "chips",
                            for (stid , sn) in staff {
                                {
                                    let on = a.staff_ids.contains(&stid);
                                    rsx! {
                                        Chip { key: "{stid}", label: sn, on, onclick: move |_| upd_act(app, sid, |a| toggle(&mut a.staff_ids, stid.clone())) }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "field",
                        span { {app.t("direction.act_rule")} }
                        div { class: "row",
                            label { class: "row",
                                input { class: "narrow", r#type: "number", min: "1", value: "{a.rule.students_per_adult}", onchange: move |e| if let Some(n) = parse_u32(&e.value()) { upd_act(app, sid, |a| a.rule.students_per_adult = n.max(1)) } }
                                span { class: "muted", {app.t("direction.act_per_adult")} }
                            }
                            label { class: "row",
                                input { class: "narrow", r#type: "number", min: "1", value: "{a.rule.min_adults}", onchange: move |e| if let Some(n) = parse_u32(&e.value()) { upd_act(app, sid, |a| a.rule.min_adults = n.max(1)) } }
                                span { class: "muted", {app.t("direction.act_min_adults")} }
                            }
                        }
                        div { class: "chips",
                            for qu in Qualification::ALL {
                                Chip { key: "{qu.id()}", label: app.t(&qu.key()), on: a.rule.required.contains(&qu), onclick: move |_| upd_act(app, sid, |a| toggle(&mut a.rule.required, qu)) }
                            }
                        }
                    }
                }
            }
            div { class: "row end",
                if confirm() {
                    button { class: "btn ghost small", onclick: move |_| confirm.set(false), {app.t("common.cancel")} }
                    button {
                        class: "btn danger small",
                        onclick: move |_| {
                            let aid = sid.peek().to_string();
                            app.mutate(|d| d.direction.activities.retain(|a| a.id != aid));
                        },
                        {app.t("common.confirm")}
                    }
                } else {
                    button { class: "btn ghost small danger", onclick: move |_| confirm.set(true),
                        Icon { name: "trash" }
                        {app.t("direction.act_delete")}
                    }
                }
            }
        }
    }
}
