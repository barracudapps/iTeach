//! Profils d'apprentissage dans l'interface : besoins de l'élève, pistes en
//! classe, documents adaptés suggérés, différenciation des fiches.

use crate::components::{Card, Empty, Icon};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::generator::{self, SheetSpec, Version};
use iteach_core::learning::{self, LearningNeed};
use iteach_core::model::{new_id, DocKind, Document};
use std::path::PathBuf;

/// Carte « Profil d'apprentissage » de la fiche élève.
#[component]
pub fn StudentLearning(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let needs = learning::needs_of(&app.data.read(), &id);
    let suggested: Vec<Document> = learning::suggest_documents(&app.data.read(), &id)
        .into_iter()
        .cloned()
        .collect();
    let adaptation = learning::Adaptation::for_needs(&needs);
    rsx! {
        Card { title: app.t("learning.title"), class: "learning-card",
            p { class: "muted small", {app.t("learning.help")} }
            div { class: "chips",
                for n in LearningNeed::ALL {
                    {
                        let on = needs.contains(&n);
                        let sid = id.clone();
                        rsx! {
                            button { key: "{n.id()}", class: if on { "chip on" } else { "chip" },
                                onclick: move |_| app.mutate(|d| if let Some(s) = d.students.iter_mut().find(|s| s.id == sid) {
                                    if on { s.needs.retain(|x| *x != n) } else { s.needs.push(n) }
                                }),
                                {app.t(&n.key())}
                            }
                        }
                    }
                }
            }
            if !needs.is_empty() {
                p { class: "vbadge-app", {adaptation.labels(lang).join(" · ")} }
                h3 { {app.t("learning.tips")} }
                ul { class: "rows",
                    for n in needs.iter() {
                        li { key: "{n.id()}", strong { {app.t(&n.key())} } span { class: "muted", {app.t(&n.tip_key())} } }
                    }
                }
                h3 { {app.t("learning.suggested_docs")} }
                if suggested.is_empty() { Empty { text: app.t("learning.no_suggested_docs") } }
                ul { class: "rows",
                    for d in suggested {
                        {
                            let path = d.path.clone().map(PathBuf::from);
                            rsx! {
                                li { key: "{d.id}",
                                    div { class: "row-main",
                                        span { Icon { name: "folder" } " {d.title}" }
                                        if platform::can_open_files() && path.is_some() {
                                            button { class: "btn small", onclick: move |_| if let Some(p) = &path { let _ = platform::open_path(p); }, {app.t("common.open")} }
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

/// Sélecteur « adapté pour » (documents).
#[component]
pub fn NeedChips(
    selected: Vec<LearningNeed>,
    onchange: EventHandler<Vec<LearningNeed>>,
) -> Element {
    let app = use_app();
    rsx! {
        div { class: "chips",
            for n in LearningNeed::ALL {
                {
                    let on = selected.contains(&n);
                    let sel = selected.clone();
                    rsx! {
                        button { key: "{n.id()}", class: if on { "chip small-chip on" } else { "chip small-chip" },
                            onclick: move |_| { let mut v = sel.clone(); if on { v.retain(|x| *x != n) } else { v.push(n) } onchange.call(v); },
                            {app.t(&n.key())}
                        }
                    }
                }
            }
        }
    }
}

/// Différenciation : une génération, une version par profil (ou par élève).
#[component]
pub fn DifferentiateCard(spec: SheetSpec, class_id: String, answers: bool) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut per_student = use_signal(|| false);
    if class_id.is_empty() {
        return rsx! {};
    }
    let data = app.data.read();
    let groups = learning::profiles_for_class(&data, &class_id);
    let total: usize = groups.iter().map(|g| g.1.len()).sum();
    let summary: Vec<(String, usize)> = groups
        .iter()
        .map(|(a, ids)| {
            (
                if a.is_standard() {
                    app.t("learning.standard_version")
                } else {
                    a.labels(lang).join(", ")
                },
                ids.len(),
            )
        })
        .collect();
    drop(data);
    rsx! {
        Card { title: app.t("learning.differentiate"),
            p { class: "muted small", {app.t("learning.differentiate_help")} }
            ul { class: "rows",
                for (label, n) in summary.iter() {
                    li { key: "{label}", div { class: "row-main", span { "{label}" } span { class: "badge", "{n}" } } }
                }
            }
            p { class: "muted small", {app.ta("learning.pack_summary", &[("versions", groups.len().to_string()), ("students", total.to_string())])} }
            label { class: "inline", input { r#type: "radio", checked: !per_student(), onchange: move |_| per_student.set(false) } {app.t("learning.by_profile")} }
            label { class: "inline", input { r#type: "radio", checked: per_student(), onchange: move |_| per_student.set(true) } {app.t("learning.per_student")} }
            button {
                class: "btn primary",
                onclick: move |_| {
                    let data = app.data.read();
                    let sheet = generator::generate(&spec, &data.questions, lang);
                    let versions: Vec<Version> = learning::profiles_for_class(&data, &class_id)
                        .into_iter()
                        .map(|(adaptation, ids)| Version {
                            adaptation,
                            names: if per_student() { ids.iter().filter_map(|i| data.student(i)).map(|s| format!("{} {}", s.first_name, s.last_name.to_uppercase())).collect() } else { vec![] },
                        })
                        .collect();
                    let html = generator::render_versions(&sheet, lang, answers, &versions);
                    let title = format!("{} – {}", if spec.title.trim().is_empty() { app.t(&spec.kind.key()) } else { spec.title.clone() }, app.t("learning.differentiate"));
                    let needs: Vec<LearningNeed> = data.students_of(&class_id).iter().flat_map(|s| s.needs.clone()).collect();
                    drop(data);
                    let result = app.store.read().import_file(&format!("{title}.html"), html.as_bytes());
                    match result {
                        Ok(path) => {
                            let doc = Document {
                                id: new_id(),
                                title,
                                kind: DocKind::Exercises,
                                path: Some(path.display().to_string()),
                                subject: None,
                                class_ids: vec![class_id.clone()],
                                tags: vec![app.t("generator.tag")],
                                created: platform::now(),
                                shares: vec![],
                                adapted_for: { let mut n = needs; n.sort(); n.dedup(); n },
                            };
                            app.mutate(|d| d.documents.push(doc));
                            app.notify(app.t("learning.pack_saved"));
                            let _ = platform::open_path(&path);
                        }
                        Err(e) => app.error(e.to_string()),
                    }
                },
                Icon { name: "sparkles" }
                {app.t("learning.generate_pack")}
            }
        }
    }
}
