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
    let adaptation = learning::adaptation_of(&app.data.read(), &id);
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

/// Interrupteur d'un modèle : clé du libellé, état, bascule.
type Toggle = (
    &'static str,
    bool,
    fn(&mut iteach_core::learning::Adaptation),
);

/// Modèles par profil : l'enseignant ajuste l'adaptation appliquée pour
/// chaque besoin (fiches, quiz, documents adaptés automatiquement).
#[component]
pub fn TemplatesCard() -> Element {
    use iteach_core::learning::{AdaptTemplate, Adaptation};
    let app = use_app();
    let lang = app.lang();
    let mut need = use_signal(|| LearningNeed::Dyslexia);
    let n = need();
    let templates = app.data.read().adapt_templates.clone();
    let a = Adaptation::template_for(n, &templates);
    let custom = templates.iter().any(|t| t.need == n);
    let set = move |f: &dyn Fn(&mut Adaptation)| {
        app.mutate(|d| {
            let mut cur = Adaptation::template_for(n, &d.adapt_templates);
            f(&mut cur);
            d.adapt_templates.retain(|t| t.need != n);
            d.adapt_templates.push(AdaptTemplate {
                need: n,
                adaptation: cur,
            });
        });
    };
    // Aperçu : une fiche d'exemple rendue avec ce modèle.
    let preview = {
        let mut spec = SheetSpec::default();
        spec.sections[0].count = 8;
        spec.title = app.t(&n.key());
        let sheet = generator::generate(&spec, &[], lang);
        generator::render_versions(
            &sheet,
            lang,
            false,
            &[Version {
                adaptation: a.clone(),
                names: vec![],
            }],
        )
    };
    let toggles: [Toggle; 12] = [
        ("adapt.dyslexia_font", a.dyslexia_friendly, |x| {
            x.dyslexia_friendly = !x.dyslexia_friendly
        }),
        ("adapt.reading_guide", a.reading_guide, |x| {
            x.reading_guide = !x.reading_guide
        }),
        ("adapt.one_per_page", a.one_section_per_page, |x| {
            x.one_section_per_page = !x.one_section_per_page
        }),
        ("adapt.color_safe", a.color_safe, |x| {
            x.color_safe = !x.color_safe
        }),
        ("adapt.high_contrast", a.high_contrast, |x| {
            x.high_contrast = !x.high_contrast
        }),
        ("adapt.answer_space", a.large_answer_space, |x| {
            x.large_answer_space = !x.large_answer_space
        }),
        ("adapt.math_aids", a.math_aids, |x| {
            x.math_aids = !x.math_aids
        }),
        ("adapt.pictograms", a.pictograms, |x| {
            x.pictograms = !x.pictograms
        }),
        ("adapt.structure", a.explicit_structure, |x| {
            x.explicit_structure = !x.explicit_structure
        }),
        ("adapt.challenge", a.challenge, |x| {
            x.challenge = !x.challenge
        }),
        ("adapt.extended_time", a.extended_time, |x| {
            x.extended_time = !x.extended_time
        }),
        ("learning.single_column", a.single_column, |x| {
            x.single_column = !x.single_column
        }),
    ];
    rsx! {
        Card { title: app.t("learning.templates_title"),
            p { class: "muted small", {app.t("learning.templates_help")} }
            div { class: "chips",
                for x in LearningNeed::ALL {
                    button { key: "{x.id()}", class: if x == n { "chip on" } else { "chip" }, onclick: move |_| need.set(x), {app.t(&x.key())} }
                }
            }
            div { class: "two-cols templates",
                div {
                    label { class: "field",
                        span { {app.ta("learning.font_size", &[("value", a.font_pct.to_string())])} }
                        input { r#type: "range", min: "100", max: "200", step: "5", value: "{a.font_pct}",
                            oninput: move |e| if let Ok(v) = e.value().parse::<u32>() { set(&move |x: &mut Adaptation| x.font_pct = v) } }
                    }
                    label { class: "field",
                        span { {app.t("learning.chunk")} }
                        select { onchange: move |e| { let v: usize = e.value().parse().unwrap_or(0); set(&move |x: &mut Adaptation| x.chunk = v) },
                            for c in [0usize, 3, 4, 5, 6, 8] {
                                option { key: "{c}", value: "{c}", selected: a.chunk == c, if c == 0 { {app.t("learning.chunk_none")} } else { "{c}" } }
                            }
                        }
                    }
                    div { class: "chips",
                        for (key, on, f) in toggles {
                            button { key: "{key}", class: if on { "chip on" } else { "chip" }, onclick: move |_| set(&f), {app.t(key)} }
                        }
                    }
                    div { class: "row",
                        if custom {
                            span { class: "badge", {app.t("learning.template_custom")} }
                            button { class: "btn ghost small", onclick: move |_| app.mutate(|d| d.adapt_templates.retain(|t| t.need != n)), Icon { name: "refresh" } {app.t("learning.template_reset")} }
                        } else {
                            span { class: "muted small", {app.t("learning.template_default")} }
                        }
                    }
                    label { class: "inline",
                        input { r#type: "checkbox", checked: app.data.read().auto_adapt_documents, onchange: move |_| app.mutate(|d| d.auto_adapt_documents = !d.auto_adapt_documents) }
                        {app.t("learning.auto_adapt")}
                    }
                }
                iframe { class: "preview template-preview", title: app.t("generator.preview"), "srcdoc": "{preview}" }
            }
        }
    }
}
