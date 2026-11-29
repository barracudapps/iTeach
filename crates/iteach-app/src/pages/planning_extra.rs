//! Planning (suite) : partage / import d'horaire par lien, dossier de
//! remplacement, calcul d'un trajet entre deux points à une heure donnée.

use crate::components::{Card, Icon, Select};
use crate::pages::planning::PlaceInput;
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::model::{Place, TravelMode};
use iteach_core::planning;
use iteach_core::share;

/// Partager son horaire (lien, SMS, QR) et importer celui reçu d'un collègue ou de la direction.
#[component]
pub fn ShareSchedule() -> Element {
    let app = use_app();
    let mut phone = use_signal(String::new);
    let mut show_qr = use_signal(|| false);
    let mut pasted = use_signal(String::new);
    let data = app.data.read();
    let from = if data.profile.display_name.is_empty() {
        "iTeach".to_string()
    } else {
        data.profile.display_name.clone()
    };
    let sched = share::schedule_from_data(&data, &from);
    let link = share::encode_link(&sched);
    let body = share::sms_body(&sched, app.lang());
    let link2 = link.clone();
    rsx! {
        Card { title: app.t("extra.share_title"),
            p { class: "muted small", {app.t("extra.share_help")} }
            div { class: "row wrap",
                input { r#type: "tel", class: "grow", placeholder: app.t("extra.phone"), value: "{phone}", oninput: move |e| phone.set(e.value()) }
                a { class: "btn primary", href: share::sms_link(&phone(), &body), target: "_blank", Icon { name: "message" } {app.t("extra.send_sms")} }
                button {
                    class: "btn",
                    onclick: move |_| {
                        document::eval(&format!("navigator.clipboard.writeText({})", serde_json::to_string(&link2).unwrap_or_default()));
                        app.notify(app.t("generator.copied"));
                    },
                    Icon { name: "link" }
                    {app.t("extra.copy_link")}
                }
                button { class: "btn ghost", onclick: move |_| show_qr.toggle(), {app.t("extra.qr")} }
            }
            if show_qr() {
                div { class: "qr", dangerous_inner_html: iteach_core::live::qr_svg(&link) }
            }
            h3 { {app.t("extra.import_title")} }
            div { class: "row",
                input { class: "grow", placeholder: "iteach://schedule?d=…", value: "{pasted}", oninput: move |e| pasted.set(e.value()) }
                button { class: "btn", disabled: pasted().trim().is_empty(), onclick: move |_| { app.open_link(&pasted()); pasted.set(String::new()); }, Icon { name: "download" } {app.t("extra.import")} }
            }
        }
    }
}

/// Dossier de remplacement en un clic (aucune note individuelle).
#[component]
pub fn SubstituteCard() -> Element {
    let app = use_app();
    let mut instructions = use_signal(String::new);
    rsx! {
        Card { title: app.t("extra.substitute_title"),
            p { class: "muted small", {app.t("extra.substitute_help")} }
            textarea { rows: "4", value: "{instructions}", placeholder: app.t("extra.substitute_placeholder"), oninput: move |e| instructions.set(e.value()) }
            button {
                class: "btn primary",
                onclick: move |_| {
                    let html = iteach_core::reports::substitute_html(&app.data.read(), &instructions(), app.lang());
                    let name = format!("{} {}.html", app.t("report.sub_title"), platform::today().format("%Y-%m-%d"));
                    let result = app.store.read().write_export(&name, html.as_bytes());
                    match result {
                        Ok(p) => { if platform::open_path(&p).is_err() { app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])) } }
                        Err(e) => app.error(e.to_string()),
                    }
                },
                Icon { name: "print" }
                {app.t("extra.substitute_create")}
            }
        }
    }
}

/// Trajet entre deux points (domicile, école, visite médicale, sortie…) à une heure donnée,
/// en tenant compte de la circulation habituelle.
#[component]
pub fn TripCalculator() -> Element {
    let app = use_app();
    let home = app.data.peek().profile.home.clone().unwrap_or_default();
    let mut from = use_signal(|| home);
    let mut to = use_signal(Place::default);
    let mut date = use_signal(|| platform::today().format("%Y-%m-%d").to_string());
    let mut time = use_signal(|| "09:00".to_string());
    let mut mode = use_signal(|| app.data.peek().profile.travel_mode);
    let mut margin = use_signal(|| 10u32);
    let schools: Vec<(String, String)> = app
        .data
        .read()
        .schools
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let arrival = chrono::NaiveDate::parse_from_str(&date(), "%Y-%m-%d")
        .ok()
        .zip(chrono::NaiveTime::parse_from_str(&time(), "%H:%M").ok())
        .map(|(d, t)| d.and_time(t));
    let result = match (from().point, to().point, arrival) {
        (Some(a), Some(b), Some(arr)) => {
            planning::departure_time(a, b, arr, mode(), margin(), &planning::offline_travel)
        }
        _ => None,
    };
    let pick_school = move |target: &str, id: String| {
        if let Some(s) = app.data.read().school(&id) {
            let p = Place {
                label: s.name.clone(),
                ..s.place.clone()
            };
            if target == "from" {
                from.set(p)
            } else {
                to.set(p)
            }
        }
    };
    let mut pick_from = pick_school;
    let mut pick_to = pick_school;
    rsx! {
        Card { title: app.t("extra.trip_title"),
            p { class: "muted small", {app.t("extra.trip_help")} }
            div { class: "row", strong { {app.t("planning.from")} } Select { value: String::new(), options: schools.clone(), placeholder: app.t("extra.pick_school"), onchange: move |v: String| pick_from("from", v) } }
            PlaceInput { place: from(), onchange: move |p| from.set(p) }
            div { class: "row", strong { {app.t("extra.to")} } Select { value: String::new(), options: schools.clone(), placeholder: app.t("extra.pick_school"), onchange: move |v: String| pick_to("to", v) } }
            PlaceInput { place: to(), onchange: move |p| to.set(p) }
            div { class: "form-grid",
                label { class: "field", span { {app.t("planning.date")} } input { r#type: "date", value: "{date}", oninput: move |e| date.set(e.value()) } }
                label { class: "field", span { {app.t("extra.arrive_at")} } input { r#type: "time", value: "{time}", oninput: move |e| time.set(e.value()) } }
                label { class: "field", span { {app.t("planning.mode")} }
                    Select { value: mode().id().to_string(), options: TravelMode::ALL.iter().map(|m| (m.id().to_string(), app.t(m.key()))).collect::<Vec<_>>(), onchange: move |v: String| mode.set(TravelMode::from_id(&v)) }
                }
                label { class: "field", span { {app.t("planning.margin")} } input { r#type: "number", min: "0", max: "120", value: "{margin}", oninput: move |e| margin.set(e.value().parse().unwrap_or(10)) } }
            }
            match result {
                Some((dep, minutes)) => rsx! {
                    p { class: "departure", Icon { name: "clock" } {app.ta("planning.leave_at", &[("time", dep.format("%H:%M").to_string()), ("minutes", minutes.to_string()), ("margin", margin().to_string())])} }
                    p { class: "muted small", {app.t("extra.traffic_note")} }
                },
                None => rsx! { p { class: "muted small", {app.t("planning.departure_unknown")} } },
            }
        }
    }
}
