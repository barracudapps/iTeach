//! Plan individuel d'apprentissage (PIA) dans la fiche élève : objectifs,
//! aménagements raisonnables, réunion d'évaluation, document imprimable.

use crate::components::{Card, Icon};
use crate::platform;
use crate::state::use_app;
use chrono::NaiveDate;
use dioxus::prelude::*;
use iteach_core::pia::{self, GoalStatus, Pia};

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn fmt_date(d: Option<NaiveDate>) -> String {
    d.map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Carte « PIA » de la fiche élève.
#[component]
pub fn PiaCard(student_id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut new_goal = use_signal(String::new);
    let mut new_acc = use_signal(String::new);
    let mut pid_sig = use_signal(String::new);
    let today = platform::today();

    let current: Option<Pia> = pia::pia_of(&app.data.read(), &student_id).cloned();
    let Some(p) = current else {
        let sid = student_id.clone();
        return rsx! {
            Card { title: app.t("pia.title"), class: "pia-card",
                p { class: "muted small", {app.t("pia.none")} }
                button { class: "btn primary",
                    onclick: move |_| app.mutate(|d| { pia::create_for(d, &sid, today, lang); }),
                    Icon { name: "plus" }
                    {app.t("pia.create")}
                }
            }
        };
    };

    let pid = p.id.clone();
    if *pid_sig.peek() != pid {
        pid_sig.set(pid.clone());
    }
    let (done, total) = pia::progress(&p);
    let pct = (done * 100).checked_div(total).unwrap_or(0);
    let days_left = p.review.map(|r| (r - today).num_days());
    let suggestions: Vec<String> = {
        let data = app.data.read();
        let needs = data
            .student(&student_id)
            .map(|s| s.needs.clone())
            .unwrap_or_default();
        pia::suggestions_for(&needs, lang)
            .into_iter()
            .filter(|s| !p.accommodations.contains(s))
            .collect()
    };
    let sid_export = student_id.clone();

    // Modifie le PIA courant.
    let edit = move |f: Box<dyn FnOnce(&mut Pia)>| {
        let pid = pid_sig.peek().clone();
        app.mutate(|d| {
            if let Some(p) = d.pias.iter_mut().find(|p| p.id == pid) {
                f(p);
            }
        })
    };

    rsx! {
        Card { title: app.t("pia.title"), class: "pia-card",
            p { class: "muted small", {app.t("pia.help")} }
            div { class: "pia-progress", title: "{pct}%",
                div { class: "pia-bar", div { class: "pia-fill", style: "width: {pct}%" } }
                span { class: "small", {app.ta("pia.progress", &[("done", done.to_string()), ("total", total.to_string())])} }
            }
            label { class: "field",
                span { {app.t("pia.review_date")} }
                input { r#type: "date", value: fmt_date(p.review),
                    onchange: move |e| { let v = parse_date(&e.value()); edit(Box::new(move |p| p.review = v)) }
                }
            }
            if let Some(n) = days_left {
                if n < 0 {
                    p { class: "pia-warn", {app.t("pia.review_past")} }
                } else if n <= 7 {
                    p { class: "pia-warn", {app.ta("pia.review_due", &[("days", n.to_string())])} }
                }
            }
            label { class: "field",
                span { {app.t("pia.strengths")} }
                textarea { rows: "3", value: "{p.strengths}",
                    onchange: move |e| { let v = e.value(); edit(Box::new(move |p| p.strengths = v)) }
                }
            }
            label { class: "field",
                span { {app.t("pia.difficulties")} }
                textarea { rows: "3", value: "{p.difficulties}",
                    onchange: move |e| { let v = e.value(); edit(Box::new(move |p| p.difficulties = v)) }
                }
            }

            h3 { {app.t("pia.goals")} }
            p { class: "muted small", {app.t("pia.goal_status_hint")} }
            ul { class: "rows pia-goals",
                for (i, g) in p.goals.iter().cloned().enumerate() {
                    {
                        let late = matches!(g.status, GoalStatus::Planned | GoalStatus::InProgress)
                            && g.due.is_some_and(|d| d < today);
                        rsx! {
                            li { key: "{pid}-{i}", class: "pia-goal",
                                div { class: "row-main",
                                    strong { "{g.text}" }
                                    button { class: "icon-btn", title: app.t("pia.remove"),
                                        onclick: move |_| edit(Box::new(move |p| { if i < p.goals.len() { p.goals.remove(i); } })),
                                        Icon { name: "trash" }
                                    }
                                }
                                div { class: "row",
                                    button { class: "chip on pia-status-{g.status.id()}",
                                        onclick: move |_| edit(Box::new(move |p| { let n = p.goals.get(i).map(|g| g.status.next()); if let Some(n) = n { pia::set_goal_status(p, i, n); } })),
                                        {app.t(&g.status.key())}
                                    }
                                    input { r#type: "date", value: fmt_date(g.due), title: app.t("pia.due"),
                                        onchange: move |e| { let v = parse_date(&e.value()); edit(Box::new(move |p| if let Some(g) = p.goals.get_mut(i) { g.due = v })) }
                                    }
                                    if late { span { class: "pia-warn small", {app.t("pia.overdue")} } }
                                }
                                textarea { rows: "2", placeholder: app.t("pia.notes"), value: "{g.notes}",
                                    onchange: move |e| { let v = e.value(); edit(Box::new(move |p| if let Some(g) = p.goals.get_mut(i) { g.notes = v })) }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "row",
                input { placeholder: app.t("pia.goal_new"), value: "{new_goal}",
                    oninput: move |e| new_goal.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter {
                        let t = new_goal();
                        edit(Box::new(move |p| { pia::add_goal(p, &t, None); }));
                        new_goal.set(String::new());
                    }
                }
                button { class: "btn",
                    onclick: move |_| {
                        let t = new_goal();
                        edit(Box::new(move |p| { pia::add_goal(p, &t, None); }));
                        new_goal.set(String::new());
                    },
                    Icon { name: "plus" }
                    {app.t("pia.add")}
                }
            }

            h3 { {app.t("pia.accommodations")} }
            div { class: "chips",
                for (i, a) in p.accommodations.iter().cloned().enumerate() {
                    button { key: "{i}", class: "chip on", title: app.t("pia.remove"),
                        onclick: move |_| edit(Box::new(move |p| { if i < p.accommodations.len() { p.accommodations.remove(i); } })),
                        "{a} ×"
                    }
                }
            }
            div { class: "row",
                input { placeholder: app.t("pia.acc_new"), value: "{new_acc}",
                    oninput: move |e| new_acc.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter {
                        let t = new_acc();
                        edit(Box::new(move |p| { pia::add_accommodation(p, &t); }));
                        new_acc.set(String::new());
                    }
                }
                button { class: "btn",
                    onclick: move |_| {
                        let t = new_acc();
                        edit(Box::new(move |p| { pia::add_accommodation(p, &t); }));
                        new_acc.set(String::new());
                    },
                    Icon { name: "plus" }
                    {app.t("pia.add")}
                }
            }
            if !suggestions.is_empty() {
                p { class: "muted small", {app.t("pia.suggested")} }
                div { class: "chips",
                    for (i, s) in suggestions.into_iter().enumerate() {
                        button { key: "s{i}", class: "chip",
                            onclick: {
                                let s = s.clone();
                                move |_| edit(Box::new({ let s = s.clone(); move |p| { pia::add_accommodation(p, &s); } }))
                            },
                            "+ {s}"
                        }
                    }
                }
            }

            label { class: "field",
                span { {app.t("pia.partners")} }
                textarea { rows: "2", placeholder: app.t("pia.partners_ph"), value: "{p.partners}",
                    onchange: move |e| { let v = e.value(); edit(Box::new(move |p| p.partners = v)) }
                }
            }
            div { class: "row",
                button { class: "btn",
                    onclick: move |_| {
                        let html = {
                            let data = app.data.read();
                            pia::pia_of(&data, &sid_export).map(|p| pia::html(&data, p, lang))
                        };
                        let Some(html) = html else { return };
                        let who = app.data.read().student(&sid_export).map(|s| s.full_name()).unwrap_or_default();
                        let name = format!("{} – {}.html", app.t("pia.file"), who);
                        match app.store.read().write_export(&name, html.as_bytes()) {
                            Ok(path) => {
                                if platform::open_path(&path).is_err() {
                                    app.notify(app.ta("toast.exported", &[("path", path.display().to_string())]));
                                } else {
                                    app.notify(app.t("generator.print_hint"));
                                }
                            }
                            Err(e) => app.error(e.to_string()),
                        }
                    },
                    Icon { name: "print" }
                    {app.t("pia.print")}
                }
            }
        }
    }
}
