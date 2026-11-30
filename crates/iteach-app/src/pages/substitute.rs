//! Dossier pour le remplaçant : notes générales et par classe, période,
//! contenu, aperçu et impression (export HTML local ouvert dans le navigateur).

use crate::components::{Card, Empty, Icon, PageHead};
use crate::platform;
use crate::state::use_app;
use chrono::NaiveDate;
use dioxus::prelude::*;
use iteach_core::substitute::{self as core, Options};

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

#[component]
pub fn Substitute() -> Element {
    let app = use_app();
    let today = platform::today();
    let (d_from, d_to) = core::default_period(&app.data.read(), today);
    let mut from = use_signal(|| d_from.format("%Y-%m-%d").to_string());
    let mut to = use_signal(|| d_to.format("%Y-%m-%d").to_string());
    // Classes décochées (par défaut : toutes sont incluses).
    let mut excluded = use_signal(Vec::<String>::new);
    let mut students = use_signal(|| true);
    let mut seating = use_signal(|| true);
    let mut progress = use_signal(|| true);
    let mut adaptations = use_signal(|| false);
    let mut show_preview = use_signal(|| true);

    let data = app.data.read();
    if data.classes.is_empty() {
        return rsx! {
            PageHead { title: app.t("substitute.title"), subtitle: app.t("substitute.subtitle") }
            Card { Empty { text: app.t("substitute.no_classes") } }
        };
    }
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), data.class_label(&c.id)))
        .collect();
    let general = data.substitute.general.clone();
    let notes: Vec<(String, String, String, String)> = classes
        .iter()
        .map(|(id, label)| {
            let n = data.substitute.class_notes(id).cloned().unwrap_or_default();
            (
                id.clone(),
                label.clone(),
                n.routines,
                n.emergency_activities,
            )
        })
        .collect();

    let dates = parse_date(&from()).zip(parse_date(&to()));
    let valid_period = dates.is_some_and(|(a, b)| a <= b);
    let selected: Vec<String> = classes
        .iter()
        .filter(|(id, _)| !excluded.read().contains(id))
        .map(|(id, _)| id.clone())
        .collect();
    let opts = dates.filter(|_| valid_period).map(|(a, b)| Options {
        from: a,
        to: b,
        class_ids: selected.clone(),
        include_student_list: students(),
        include_adaptations: adaptations(),
        include_seating: seating(),
        include_progress: progress(),
    });
    let can_print = opts.is_some() && !selected.is_empty();
    let html = match (&opts, show_preview() && can_print) {
        (Some(o), true) => core::render_html(&data, o, app.lang()),
        _ => String::new(),
    };
    drop(data);

    // Impression : écrit le HTML dans le dossier d'exports puis l'ouvre.
    let print = {
        let opts = opts.clone();
        move |_| {
            let Some(o) = &opts else { return };
            let html = core::render_html(&app.data.read(), o, app.lang());
            let name = format!(
                "{} – {}.html",
                app.t("substitute.file"),
                o.from.format("%Y-%m-%d")
            );
            let result = app.store.read().write_export(&name, html.as_bytes());
            match result {
                Ok(p) => {
                    if platform::open_path(&p).is_err() {
                        app.notify(app.ta("toast.exported", &[("path", p.display().to_string())]));
                    } else {
                        app.notify(app.t("generator.print_hint"));
                    }
                }
                Err(e) => app.error(e.to_string()),
            }
        }
    };

    rsx! {
        PageHead { title: app.t("substitute.title"), subtitle: app.t("substitute.subtitle"),
            button { class: "btn primary", disabled: !can_print, onclick: print.clone(),
                Icon { name: "print" }
                {app.t("substitute.print")}
            }
        }

        Card { title: app.t("substitute.generate"), class: "sub-card",
            p { class: "muted", {app.t("substitute.generate_hint")} }
            div { class: "sub-gen",
                div {
                    div { class: "sub-dates",
                        label { class: "field",
                            span { {app.t("substitute.from")} }
                            input { r#type: "date", value: "{from}", oninput: move |e| {
                                let v = e.value();
                                // Garde la fin cohérente avec le début.
                                if parse_date(&v).zip(parse_date(&to())).is_some_and(|(a, b)| b < a) {
                                    to.set(v.clone());
                                }
                                from.set(v);
                            } }
                        }
                        label { class: "field",
                            span { {app.t("substitute.to")} }
                            input { r#type: "date", value: "{to}", oninput: move |e| to.set(e.value()) }
                        }
                    }
                    p { class: if valid_period { "muted small" } else { "sub-warn on" },
                        if valid_period { {app.t("substitute.period_hint")} } else { {app.t("substitute.invalid_period")} }
                    }
                    strong { {app.t("substitute.pick_classes")} }
                    div { class: "sub-checks",
                        for (id, label) in classes.iter().cloned() {
                            label { key: "{id}",
                                input {
                                    r#type: "checkbox",
                                    checked: !excluded.read().contains(&id),
                                    onchange: {
                                        let id = id.clone();
                                        move |e| {
                                            let mut ex = excluded.write();
                                            ex.retain(|x| *x != id);
                                            if !e.checked() { ex.push(id.clone()); }
                                        }
                                    },
                                }
                                span { "{label}" }
                            }
                        }
                    }
                    if selected.is_empty() {
                        p { class: "sub-warn on", {app.t("substitute.none_selected")} }
                    }
                }
                div {
                    strong { {app.t("substitute.pick_content")} }
                    div { class: "sub-checks",
                        label { input { r#type: "checkbox", checked: progress(), onchange: move |e| progress.set(e.checked()) } span { {app.t("substitute.opt_progress")} } }
                        label { input { r#type: "checkbox", checked: students(), onchange: move |e| students.set(e.checked()) } span { {app.t("substitute.opt_students")} } }
                        label { input { r#type: "checkbox", checked: seating(), onchange: move |e| seating.set(e.checked()) } span { {app.t("substitute.opt_seating")} } }
                        label { input { r#type: "checkbox", checked: adaptations(), onchange: move |e| adaptations.set(e.checked()) } span { {app.t("substitute.opt_adaptations")} } }
                        p { class: if adaptations() { "sub-warn on" } else { "sub-warn" }, {app.t("substitute.opt_adaptations_hint")} }
                    }
                }
            }
            div { class: "row",
                button { class: "btn primary", disabled: !can_print, onclick: print,
                    Icon { name: "print" }
                    {app.t("substitute.print")}
                }
                button { class: "btn ghost", onclick: move |_| show_preview.toggle(), {app.t("substitute.preview")} }
            }
            if !html.is_empty() {
                iframe { class: "sub-preview", title: app.t("substitute.preview"), "srcdoc": "{html}" }
            }
        }

        Card { title: app.t("substitute.general_label"),
            textarea {
                class: "sub-general",
                rows: "6",
                placeholder: app.t("substitute.general_ph"),
                value: "{general}",
                onchange: move |e| {
                    let v = e.value();
                    app.mutate(|d| d.substitute.general = v);
                },
            }
        }

        Card { title: app.t("substitute.class_notes"),
            p { class: "muted", {app.t("substitute.class_notes_hint")} }
            for (id, label, routines, emergency) in notes {
                div { key: "{id}", class: "sub-class",
                    h3 { "{label}" }
                    div { class: "sub-notes",
                        label { class: "field",
                            span { {app.t("substitute.routines")} }
                            textarea {
                                rows: "4",
                                placeholder: app.t("substitute.routines_ph"),
                                value: "{routines}",
                                onchange: {
                                    let id = id.clone();
                                    move |e| {
                                        let v = e.value();
                                        app.mutate(|d| d.substitute.edit_class(&id, |n| n.routines = v));
                                    }
                                },
                            }
                        }
                        label { class: "field",
                            span { {app.t("substitute.emergency")} }
                            textarea {
                                rows: "4",
                                placeholder: app.t("substitute.emergency_ph"),
                                value: "{emergency}",
                                onchange: {
                                    let id = id.clone();
                                    move |e| {
                                        let v = e.value();
                                        app.mutate(|d| d.substitute.edit_class(&id, |n| n.emergency_activities = v));
                                    }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}
