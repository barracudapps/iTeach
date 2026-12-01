//! Congés propres à l'établissement : journées pédagogiques, congés
//! communaux, fermetures (en plus des congés officiels de la Communauté).

use crate::components::{Card, Empty, Icon, Select};
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::holidays::{DayOff, DayOffKind};
use iteach_core::model::new_id;

#[component]
pub fn DaysOffCard() -> Element {
    let app = use_app();
    let today = crate::platform::today().format("%Y-%m-%d").to_string();
    let mut start = use_signal(|| today.clone());
    let mut end = use_signal(|| today.clone());
    let mut label = use_signal(String::new);
    let mut kind = use_signal(|| DayOffKind::Pedagogical.id().to_string());
    let mut school = use_signal(String::new);
    let data = app.data.read();
    let mut days: Vec<DayOff> = data.days_off.clone();
    days.sort_by_key(|d| d.start);
    let schools: Vec<(String, String)> = data
        .schools
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let school_name = |id: &Option<String>| {
        id.as_deref()
            .and_then(|i| data.school(i))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| app.t("holiday.local_all_schools"))
    };
    rsx! {
        Card { title: app.t("holiday.local_title"),
            p { class: "muted small", {app.t("holiday.local_help")} }
            if days.is_empty() { Empty { text: app.t("holiday.local_empty") } }
            ul { class: "rows",
                for d in days.iter() {
                    {
                        let id = d.id.clone();
                        let lang = app.lang();
                        let text = iteach_core::holidays::Closure::Local(d).label(lang);
                        let when = if d.start == d.end { d.start.format("%d/%m/%Y").to_string() } else { format!("{} → {}", d.start.format("%d/%m"), d.end.format("%d/%m/%Y")) };
                        rsx! {
                            li { key: "{d.id}",
                                div { class: "row-main",
                                    span { strong { "{text}" } " · {when}" }
                                    button { title: app.t("common.delete"), "aria-label": app.t("common.delete"), class: "btn ghost small danger", onclick: move |_| app.mutate_undoable(app.t("toast.deleted"), |x| x.days_off.retain(|o| o.id != id)), Icon { name: "trash" } }
                                }
                                small { class: "muted", {format!("{} · {}", app.t(&d.kind.key()), school_name(&d.school_id))} }
                            }
                        }
                    }
                }
            }
            div { class: "form-grid subform",
                label { class: "field", span { {app.t("agenda.export_from")} } input { r#type: "date", value: "{start}", oninput: move |e| { start.set(e.value()); if end() < e.value() { end.set(e.value()) } } } }
                label { class: "field", span { {app.t("agenda.export_to")} } input { r#type: "date", value: "{end}", oninput: move |e| end.set(e.value()) } }
                label { class: "field", span { {app.t("evaluation.kind")} }
                    Select { value: kind(), options: DayOffKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(), onchange: move |v| kind.set(v) }
                }
                label { class: "field", span { {app.t("holiday.local_school")} }
                    Select { value: school(), options: schools.clone(), placeholder: app.t("holiday.local_all_schools"), onchange: move |v| school.set(v) }
                }
                label { class: "field wide", span { {app.t("holiday.local_label")} } input { value: "{label}", placeholder: app.t(&DayOffKind::from_id(&kind()).key()), oninput: move |e| label.set(e.value()) } }
            }
            button {
                class: "btn",
                onclick: move |_| {
                    let (Ok(a), Ok(b)) = (chrono::NaiveDate::parse_from_str(&start(), "%Y-%m-%d"), chrono::NaiveDate::parse_from_str(&end(), "%Y-%m-%d")) else {
                        app.error(app.t("evaluation.invalid_date"));
                        return;
                    };
                    let d = DayOff { id: new_id(), start: a.min(b), end: a.max(b), label: label().trim().to_string(), kind: DayOffKind::from_id(&kind()), school_id: Some(school()).filter(|s| !s.is_empty()) };
                    app.mutate(|x| x.days_off.push(d));
                    label.set(String::new());
                },
                Icon { name: "plus" }
                {app.t("holiday.local_add")}
            }
            p { class: "muted small", {app.t("holiday.region_note")} }
        }
    }
}
