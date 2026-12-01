//! Visite guidée de prise en main : passable à tout moment, rejouable
//! depuis les Paramètres (ou le bouton « ? » du menu).

use crate::components::Icon;
use crate::state::{use_app, AppState, Page};
use dioxus::prelude::*;

/// Une étape : entrée de menu mise en évidence, page affichée, identifiant du texte.
type Step = (Option<&'static str>, Option<fn() -> Page>, &'static str);

pub const STEPS: [Step; 18] = [
    (None, Some(|| Page::Dashboard), "welcome"),
    (Some("dashboard"), Some(|| Page::Dashboard), "dashboard"),
    (Some("classes"), Some(|| Page::Classes), "classes"),
    (Some("grades"), Some(|| Page::Grades(None)), "grades"),
    (Some("live"), Some(|| Page::InClass), "live"),
    (Some("attendance"), Some(|| Page::Attendance), "attendance"),
    (Some("behaviour"), Some(|| Page::Behaviour), "behaviour"),
    (Some("journal"), Some(|| Page::Journal), "journal"),
    (Some("worktime"), Some(|| Page::Worktime), "worktime"),
    (Some("meetings"), Some(|| Page::Meetings), "meetings"),
    (
        Some("progression"),
        Some(|| Page::Progression),
        "progression",
    ),
    (Some("agenda"), Some(|| Page::Agenda), "agenda"),
    (Some("substitute"), Some(|| Page::Substitute), "substitute"),
    (Some("documents"), Some(|| Page::Documents), "documents"),
    (Some("generator"), Some(|| Page::Generator), "generator"),
    (Some("planning"), Some(|| Page::Planning), "planning"),
    (Some("settings"), Some(|| Page::Settings), "settings"),
    (None, Some(|| Page::Dashboard), "done"),
];

/// Entrée de menu à mettre en évidence pendant la visite.
pub fn focus_key(app: &AppState) -> Option<&'static str> {
    (app.tour)().and_then(|i| STEPS.get(i)).and_then(|s| s.0)
}

/// Lance (ou relance) la visite.
pub fn start(app: &AppState) {
    let mut t = app.tour;
    t.set(Some(0));
    app.go(Page::Dashboard);
}

fn finish(app: &AppState) {
    let mut t = app.tour;
    t.set(None);
    app.mutate(|d| d.profile.tutorial_done = true);
}

#[component]
pub fn Tour() -> Element {
    let app = use_app();
    let Some(step) = (app.tour)() else {
        return rsx! {};
    };
    let n = STEPS.len();
    let (_, _, id) = STEPS[step.min(n - 1)];
    let go_to = move |i: usize| {
        let mut t = app.tour;
        t.set(Some(i));
        if let Some(p) = STEPS[i].1 {
            app.go(p());
        }
    };
    let go_next = go_to;
    let go_prev = go_to;
    rsx! {
        div { class: "tour-backdrop" }
        section { class: "card tour-card", role: "dialog", "aria-live": "polite",
            div { class: "row-main",
                strong { Icon { name: "help" } " " {app.t(&format!("tour.{id}_title"))} }
                small { class: "muted", {format!("{}/{}", step + 1, n)} }
            }
            p { {app.t(&format!("tour.{id}_body"))} }
            div { class: "dots", for i in 0..n { span { key: "{i}", class: if i == step { "on" } else { "" } } } }
            div { class: "row",
                if step + 1 < n {
                    button { class: "btn ghost", onclick: move |_| finish(&app), {app.t("tour.skip")} }
                }
                div { class: "spacer" }
                if step > 0 {
                    button { class: "btn", onclick: move |_| go_prev(step - 1), {app.t("common.back")} }
                }
                if step + 1 < n {
                    button { class: "btn primary", onclick: move |_| go_next(step + 1), {app.t("common.next")} }
                } else {
                    button { class: "btn primary", onclick: move |_| finish(&app), {app.t("tour.finish")} }
                }
            }
        }
    }
}
