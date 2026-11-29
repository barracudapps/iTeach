//! Collaboration : créer et importer des paquets .iteach (questions,
//! documents, horaire) à échanger avec des collègues ou des tuteurs.

use crate::components::{Card, Icon};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::share::{self, PackageContent};

#[component]
pub fn CollabCard() -> Element {
    let app = use_app();
    let mut selected_docs = use_signal(Vec::<String>::new);
    let mut with_questions = use_signal(|| true);
    let mut with_schedule = use_signal(|| false);
    let mut note = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut import_pw = use_signal(String::new);
    let data = app.data.read();
    let docs: Vec<(String, String)> = data
        .documents
        .iter()
        .filter(|d| d.path.is_some())
        .map(|d| (d.id.clone(), d.title.clone()))
        .collect();
    let n_questions = data.questions.len();

    let on_import = move |evt: FormEvent| async move {
        let Some(file) = evt.files().into_iter().next() else {
            return;
        };
        let bytes = match file.read_bytes().await {
            Ok(b) => b,
            Err(e) => return app.error(e.to_string()),
        };
        let pw = import_pw();
        match share::read_package(&bytes, Some(pw.as_str()).filter(|p| !p.is_empty())) {
            Ok(pkg) => {
                // Relevé de points : l'enseignant choisit le mode d'import (fenêtre racine).
                if let Some(gb) = pkg.gradebook.clone() {
                    match gb.validated() {
                        Ok(gb) => {
                            let mut g = app.incoming_gradebook;
                            g.set(Some(gb));
                        }
                        Err(_) => app.error(app.t("exchange.err_invalid")),
                    }
                    import_pw.set(String::new());
                    return;
                }
                let store = app.store.peek().clone();
                let mut summary = None;
                app.mutate(|d| {
                    summary = Some(share::import_package(d, &pkg, &|name, bytes| {
                        store
                            .import_file(name, bytes)
                            .ok()
                            .map(|p| p.display().to_string())
                    }))
                });
                if let Some(s) = summary {
                    app.notify(app.ta(
                        "extra.package_imported",
                        &[
                            ("questions", s.questions.to_string()),
                            ("documents", s.documents.to_string()),
                            ("liaisons", s.liaisons.to_string()),
                        ],
                    ));
                    if let Some(sched) = s.schedule {
                        let _ = sched;
                    }
                }
                import_pw.set(String::new());
            }
            Err(e) => app.error(app.t(&format!("extra.package_error_{e}"))),
        }
    };

    rsx! {
        Card { title: app.t("extra.collab_title"),
            p { class: "muted small", {app.t("extra.collab_help")} }
            label { class: "inline", input { r#type: "checkbox", checked: with_questions(), onchange: move |_| with_questions.toggle() } {app.ta("extra.collab_questions", &[("count", n_questions.to_string())])} }
            label { class: "inline", input { r#type: "checkbox", checked: with_schedule(), onchange: move |_| with_schedule.toggle() } {app.t("extra.collab_schedule")} }
            if !docs.is_empty() {
                div { class: "chips",
                    for (id, title) in docs {
                        {
                            let on = selected_docs().contains(&id);
                            rsx! {
                                button { key: "{id}", class: if on { "chip on" } else { "chip" },
                                    onclick: move |_| { let mut v = selected_docs.write(); if on { v.retain(|x| x != &id) } else { v.push(id.clone()) } },
                                    "{title}"
                                }
                            }
                        }
                    }
                }
            }
            div { class: "row",
                input { class: "grow", placeholder: app.t("extra.collab_note"), value: "{note}", oninput: move |e| note.set(e.value()) }
                input { r#type: "password", class: "grow", placeholder: app.t("extra.collab_password"), value: "{password}", oninput: move |e| password.set(e.value()) }
                button {
                    class: "btn primary",
                    onclick: move |_| {
                        let d = app.data.read();
                        let content = PackageContent {
                            gradebook: None,
                            questions: if with_questions() { d.questions.iter().map(|q| q.id.clone()).collect() } else { vec![] },
                            documents: selected_docs(),
                            schedule: with_schedule(),
                            students: vec![],
                            note: note(),
                        };
                        let pkg = share::build_package(&d, &content, &|path| std::fs::read(path).ok());
                        drop(d);
                        let pw = password();
                        match share::export_package(&pkg, Some(pw.as_str()).filter(|p| !p.is_empty())) {
                            Ok(bytes) => {
                                let name = format!("{} {}.iteach", app.t("extra.collab_file"), platform::today().format("%Y-%m-%d"));
                                let result = app.store.read().write_export(&name, &bytes);
                                match result {
                                    Ok(p) => { app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])); if let Some(dir) = p.parent() { let _ = platform::open_path(dir); } }
                                    Err(e) => app.error(e.to_string()),
                                }
                            }
                            Err(e) => app.error(e),
                        }
                    },
                    Icon { name: "share" }
                    {app.t("extra.collab_create")}
                }
            }
            h3 { {app.t("extra.collab_import")} }
            div { class: "row",
                input { r#type: "password", class: "grow", placeholder: app.t("extra.collab_import_password"), value: "{import_pw}", oninput: move |e| import_pw.set(e.value()) }
                label { class: "btn", Icon { name: "upload" } {app.t("extra.collab_choose")}
                    input { r#type: "file", accept: ".iteach", class: "hidden-file", onchange: on_import }
                }
            }
        }
    }
}
