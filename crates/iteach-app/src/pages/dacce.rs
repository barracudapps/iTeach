//! Fiche élève : « Préparer le DAccE ». Synthèse à recopier dans l'application
//! officielle de la Fédération Wallonie-Bruxelles (copie par rubrique) ou à
//! imprimer. Aucune donnée d'élève ne quitte l'appareil.

use crate::components::{Card, Icon};
use crate::platform;
use crate::state::use_app;
use chrono::NaiveDate;
use dioxus::prelude::*;
use iteach_core::dacce::{self, Section};

fn copy_text(text: &str) {
    let js = format!(
        "navigator.clipboard.writeText({})",
        serde_json::to_string(text).unwrap_or_default()
    );
    document::eval(&js);
}

#[component]
pub fn DacceCard(student_id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let defaults = dacce::Options::new(platform::today());
    let mut from = use_signal(|| defaults.from.format("%Y-%m-%d").to_string());
    let mut to = use_signal(|| defaults.to.format("%Y-%m-%d").to_string());
    let mut sections = use_signal(|| defaults.sections.clone());
    let mut notes = use_signal(|| false);

    let opts = dacce::Options {
        from: NaiveDate::parse_from_str(&from(), "%Y-%m-%d").unwrap_or(defaults.from),
        to: NaiveDate::parse_from_str(&to(), "%Y-%m-%d").unwrap_or(defaults.to),
        sections: sections(),
        include_notes: notes(),
    };
    let synthesis = dacce::build(&app.data.read(), &student_id, &opts, lang);
    let Some(syn) = synthesis else {
        return rsx! {};
    };
    let all_text = syn.text();
    let html_syn = syn.clone();

    rsx! {
        Card { title: app.t("dacce.title"),
            p { class: "muted small", {app.t("dacce.help")} }
            div { class: "row wrap",
                label { class: "field", span { {app.t("dacce.from")} } input { r#type: "date", value: "{from}", oninput: move |e| from.set(e.value()) } }
                label { class: "field", span { {app.t("dacce.to")} } input { r#type: "date", value: "{to}", oninput: move |e| to.set(e.value()) } }
            }
            strong { {app.t("dacce.sections")} }
            div { class: "row wrap",
                for s in Section::ALL {
                    label { class: "inline", key: "{s.id()}",
                        input {
                            r#type: "checkbox",
                            checked: sections().contains(&s),
                            onchange: move |_| {
                                let mut v = sections.write();
                                if let Some(i) = v.iter().position(|x| *x == s) { v.remove(i); } else { v.push(s); }
                            }
                        }
                        {app.t(&s.key())}
                    }
                }
            }
            p { class: "muted small", {app.t("dacce.results_hint")} }
            label { class: "inline",
                input { r#type: "checkbox", checked: notes(), onchange: move |_| notes.toggle() }
                {app.t("dacce.include_notes")}
            }
            for b in syn.blocks.iter() {
                {
                    let text = b.text();
                    rsx! {
                        div { class: "dacce-block", key: "{b.section.id()}",
                            div { class: "row",
                                strong { "{b.title}" }
                                button {
                                    class: "btn ghost small",
                                    onclick: move |_| { copy_text(&text); app.notify(app.t("dacce.copied")); },
                                    {app.t("dacce.copy")}
                                }
                            }
                            ul { class: "rows",
                                for (i, l) in b.lines.iter().enumerate() {
                                    li { key: "{i}", "{l}" }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "row wrap",
                button {
                    class: "btn",
                    disabled: syn.blocks.is_empty(),
                    onclick: move |_| { copy_text(&all_text); app.notify(app.t("dacce.copied")); },
                    {app.t("dacce.copy_all")}
                }
                button {
                    class: "btn primary",
                    disabled: html_syn.blocks.is_empty(),
                    onclick: move |_| {
                        let html = dacce::render_html(&html_syn, app.lang());
                        let name = format!("{} – {}.html", app.t("dacce.file"), html_syn.student_name);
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
                    },
                    Icon { name: "print" }
                    {app.t("dacce.print")}
                }
            }
        }
    }
}
