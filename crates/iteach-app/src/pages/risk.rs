//! Élèves à suivre : badge de niveau, liste (tableau de bord, classe) et
//! signaux d'un élève. Aide à la décision, formulée sans stigmatiser.

use crate::state::{use_app, Page};
use dioxus::prelude::*;
use iteach_core::risk::{self, Assessment, Level};

fn level_class(level: Level) -> &'static str {
    match level {
        Level::None => "risk-badge risk-none",
        Level::Watch => "risk-badge risk-watch",
        Level::Concern => "risk-badge risk-concern",
        Level::Urgent => "risk-badge risk-urgent",
    }
}

/// Pastille du niveau de suivi.
#[component]
pub fn RiskBadge(level: Level) -> Element {
    let app = use_app();
    rsx! { span { class: level_class(level), {app.t(&level.key())} } }
}

/// Liste des élèves à suivre d'une classe (ou de toutes), du plus au moins
/// marqué. Un clic sur le nom ouvre la fiche ; « Pourquoi ? » déplie les
/// signaux et les pistes d'action.
#[component]
pub fn RiskList(class_id: Option<String>, limit: usize) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut open = use_signal(|| Option::<String>::None);
    let today = crate::platform::today();
    let rows: Vec<(String, String, Assessment)> = {
        let data = app.data.read();
        let list = match &class_id {
            Some(c) => risk::class_overview(&data, c, today)
                .into_iter()
                .filter(|(_, a)| a.level > Level::None)
                .take(limit)
                .collect(),
            None => risk::watchlist(&data, today, limit),
        };
        list.into_iter()
            .map(|(id, a)| {
                let name = data.student(&id).map(|s| s.full_name()).unwrap_or_default();
                let class = if class_id.is_none() {
                    data.student(&id)
                        .and_then(|s| data.class(&s.class_id))
                        .map(|c| c.name.clone())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                (
                    id,
                    if class.is_empty() {
                        name
                    } else {
                        format!("{name} · {class}")
                    },
                    a,
                )
            })
            .collect()
    };

    rsx! {
        div { class: "risk-list",
            p { class: "muted small risk-help", {app.t("risk.help")} }
            if rows.is_empty() {
                p { class: "muted", {app.t("risk.empty")} }
            }
            ul { class: "risk-rows",
                for (id, label, a) in rows {
                    {
                        let sid = id.clone();
                        let tid = id.clone();
                        let expanded = open().as_deref() == Some(id.as_str());
                        let main = a.main_signal().map(|s| s.text(lang)).unwrap_or_default();
                        rsx! {
                            li { key: "{id}", class: "risk-row",
                                div { class: "risk-head",
                                    RiskBadge { level: a.level }
                                    button { class: "risk-name", onclick: move |_| app.go(Page::Student(sid.clone())), "{label}" }
                                    button {
                                        class: "btn ghost small",
                                        aria_expanded: "{expanded}",
                                        onclick: move |_| {
                                            let next = if open().as_deref() == Some(tid.as_str()) { None } else { Some(tid.clone()) };
                                            open.set(next);
                                        },
                                        {app.t("risk.reasons")}
                                    }
                                }
                                p { class: "risk-main muted small", "{main}" }
                                if expanded {
                                    div { class: "risk-detail",
                                        small { class: "muted", {app.ta("risk.score", &[("score", a.score.to_string())])} }
                                        ul { class: "risk-signals",
                                            for (i, s) in a.signals.iter().enumerate() {
                                                li { key: "{i}", {s.text(lang)} }
                                            }
                                        }
                                        if !a.suggestions.is_empty() {
                                            strong { class: "small", {app.t("risk.suggestions_title")} }
                                            ul { class: "risk-suggestions",
                                                for (i, (k, args)) in a.suggestions.iter().enumerate() {
                                                    li { key: "{i}", {risk::text(lang, k, args)} }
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
}

/// Carte « Signaux » de la fiche élève : indicateurs et pistes d'action.
#[component]
pub fn StudentSignals(student_id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let a = risk::assess(&app.data.read(), &student_id, crate::platform::today());
    rsx! {
        crate::components::Card { title: app.t("risk.signals_title"), class: "risk-card",
            div { class: "risk-head",
                RiskBadge { level: a.level }
                small { class: "muted", {app.ta("risk.score", &[("score", a.score.to_string())])} }
            }
            p { class: "muted small", {app.t("risk.signals_help")} }
            if a.signals.is_empty() {
                p { class: "muted", {app.t("risk.signals_none")} }
            }
            ul { class: "risk-signals",
                for (i, s) in a.signals.iter().enumerate() {
                    li { key: "{i}", {s.text(lang)} }
                }
            }
            if !a.suggestions.is_empty() {
                strong { class: "small", {app.t("risk.suggestions_title")} }
                ul { class: "risk-suggestions",
                    for (i, (k, args)) in a.suggestions.iter().enumerate() {
                        li { key: "{i}", {risk::text(lang, k, args)} }
                    }
                }
            }
        }
    }
}
