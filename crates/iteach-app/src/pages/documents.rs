//! Documents : centralisation (copie dans le dossier d'iTeach), classement
//! par matière / classe / étiquette, ouverture et partage.

use crate::components::{Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::model::{new_id, DocKind, Document, ShareRecord};
use std::path::PathBuf;

#[component]
pub fn Documents() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut search = use_signal(String::new);
    let mut kind_filter = use_signal(String::new);
    let mut class_filter = use_signal(String::new);
    // Métadonnées appliquées aux fichiers ajoutés.
    let mut new_kind = use_signal(|| DocKind::Course.id().to_string());
    let mut new_subject = use_signal(String::new);
    let mut new_class = use_signal(String::new);
    let mut new_tags = use_signal(String::new);
    let mut new_needs = use_signal(Vec::<iteach_core::learning::LearningNeed>::new);
    let mut sharing = use_signal(|| None::<String>);
    let mut share_with = use_signal(String::new);

    let data = app.data.read();
    let q = search().to_lowercase();
    let mut docs: Vec<Document> = data
        .documents
        .iter()
        .filter(|d| {
            q.is_empty()
                || d.title.to_lowercase().contains(&q)
                || d.tags.iter().any(|t| t.to_lowercase().contains(&q))
        })
        .filter(|d| kind_filter().is_empty() || d.kind.id() == kind_filter())
        .filter(|d| class_filter().is_empty() || d.class_ids.contains(&class_filter()))
        .cloned()
        .collect();
    docs.sort_by_key(|d| std::cmp::Reverse(d.created));
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let subjects: Vec<(String, String)> = data
        .profile
        .subjects
        .iter()
        .map(|s| (s.clone(), data.subject_name(s, lang)))
        .collect();
    let kinds: Vec<(String, String)> = DocKind::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let docs_dir = app.store.read().documents_dir();

    let on_files = move |evt: FormEvent| async move {
        let mut added = 0;
        for file in evt.files() {
            let name = file.name();
            let bytes = match file.read_bytes().await {
                Ok(b) => b,
                Err(e) => {
                    app.error(format!("{name}: {e}"));
                    continue;
                }
            };
            let stored = app.store.read().import_file(&name, &bytes);
            match stored {
                Ok(path) => {
                    let title = std::path::Path::new(&name)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&name)
                        .to_string();
                    let doc = Document {
                        id: new_id(),
                        title,
                        kind: DocKind::from_id(&new_kind()),
                        path: Some(path.display().to_string()),
                        subject: Some(new_subject()).filter(|v| !v.is_empty()),
                        class_ids: if new_class().is_empty() {
                            vec![]
                        } else {
                            vec![new_class()]
                        },
                        tags: new_tags()
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect(),
                        created: crate::platform::now(),
                        shares: vec![],
                        adapted_for: new_needs(),
                    };
                    let auto = app.data.peek().auto_adapt_documents
                        && !doc.class_ids.is_empty()
                        && doc.adapted_for.is_empty()
                        && crate::pages::adapt_docs::supported(&name);
                    let source = doc.clone();
                    app.mutate(|d| d.documents.push(doc));
                    added += 1;
                    // Versions adaptées automatiques pour les profils de la classe.
                    if auto {
                        match crate::pages::adapt_docs::adapt_document(&app, &source, &name, &bytes)
                        {
                            Ok(n) if n > 0 => {
                                app.notify(app.ta("adapt_doc.adapted", &[("count", n.to_string())]))
                            }
                            Ok(_) => {}
                            Err(e) => app.error(format!("{name}: {e}")),
                        }
                    }
                }
                Err(e) => app.error(format!("{name}: {e}")),
            }
        }
        if added > 0 {
            app.notify(app.ta("documents.added", &[("count", added.to_string())]));
        }
    };

    rsx! {
        PageHead { title: app.t("nav.documents"), subtitle: app.t("documents.subtitle") }
        Card { title: app.t("documents.add"),
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("documents.kind")} }
                    Select { value: new_kind(), options: kinds.clone(), onchange: move |v| new_kind.set(v) }
                }
                label { class: "field",
                    span { {app.t("evaluation.subject")} }
                    Select { value: new_subject(), options: subjects.clone(), placeholder: app.t("common.none"), onchange: move |v| new_subject.set(v) }
                }
                label { class: "field",
                    span { {app.t("class.label")} }
                    Select { value: new_class(), options: classes.clone(), placeholder: app.t("common.none"), onchange: move |v| new_class.set(v) }
                }
                label { class: "field",
                    span { {app.t("documents.tags")} }
                    input { value: "{new_tags}", placeholder: app.t("documents.tags_placeholder"), oninput: move |e| new_tags.set(e.value()) }
                }
            }
            div { class: "field",
                span { {app.t("learning.adapted_for")} }
                crate::pages::learning::NeedChips { selected: new_needs(), onchange: move |v| new_needs.set(v) }
            }
            label { class: "dropzone",
                Icon { name: "upload" }
                span { {app.t("documents.choose_files")} }
                input { r#type: "file", multiple: true, onchange: on_files }
            }
            p { class: "muted small", {app.ta("documents.stored_in", &[("path", docs_dir.display().to_string())])} }
            p { class: "muted small", {app.t("adapt_doc.auto_note")} }
        }

        crate::pages::collab::CollabCard {}
        crate::pages::exchange::ExchangeCard {}
        div { class: "toolbar card",
            input { class: "search", placeholder: app.t("common.search"), value: "{search}", oninput: move |e| search.set(e.value()) }
            Select { value: kind_filter(), options: kinds.clone(), placeholder: app.t("documents.all_kinds"), onchange: move |v| kind_filter.set(v) }
            Select { value: class_filter(), options: classes.clone(), placeholder: app.t("dashboard.all_classes"), onchange: move |v| class_filter.set(v) }
        }

        if docs.is_empty() {
            Empty { text: app.t("documents.empty"), illustration: "documents" }
        }
        div { class: "cards",
            for doc in docs {
                {
                    let path = doc.path.clone().map(PathBuf::from);
                    let (id1, id2, id3) = (doc.id.clone(), doc.id.clone(), doc.id.clone());
                    let p_open = path.clone();
                    let p_del = path.clone();
                    let docs_dir2 = docs_dir.clone();
                    let classes_txt: Vec<String> = doc.class_ids.iter().filter_map(|c| data.class(c)).map(|c| c.name.clone()).collect();
                    let is_sharing = sharing() == Some(doc.id.clone());
                    let title = doc.title.clone();
                    rsx! {
                        div { key: "{doc.id}", class: "doc-card",
                            div { class: "class-card-head",
                                strong { "{doc.title}" }
                                span { class: "badge", {app.t(&doc.kind.key())} }
                            }
                            small { class: "muted",
                                {doc.created.format("%d/%m/%Y").to_string()}
                                if let Some(s) = &doc.subject { " · " {data.subject_name(s, lang)} }
                                if !classes_txt.is_empty() { " · " {classes_txt.join(", ")} }
                            }
                            if !doc.adapted_for.is_empty() {
                                small { class: "muted", {format!("{} : {}", app.t("learning.adapted_for"), doc.adapted_for.iter().map(|n| app.t(&n.key())).collect::<Vec<_>>().join(", "))} }
                            }
                            if !doc.tags.is_empty() {
                                div { class: "chips", for t in doc.tags.iter() { span { key: "{t}", class: "chip small", "#{t}" } } }
                            }
                            if !doc.shares.is_empty() {
                                small { class: "muted", {app.ta("documents.shared_n", &[("count", doc.shares.len().to_string())])} }
                            }
                            div { class: "row",
                                if platform::can_open_files() {
                                    button { class: "btn small", disabled: p_open.is_none(),
                                        onclick: move |_| if let Some(p) = &p_open { if let Err(e) = platform::open_path(p) { app.error(e) } },
                                        Icon { name: "open" } {app.t("common.open")}
                                    }
                                }
                                if path.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).is_some_and(crate::pages::adapt_docs::supported) && doc.adapted_for.is_empty() {
                                    {
                                        let src = doc.clone();
                                        let p2 = path.clone();
                                        rsx! {
                                            button { class: "btn small", title: app.t("adapt_doc.unsupported"),
                                                onclick: move |_| {
                                                    let Some(p) = &p2 else { return };
                                                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("document").to_string();
                                                    match std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| crate::pages::adapt_docs::adapt_document(&app, &src, &name, &b)) {
                                                        Ok(0) => app.notify(app.t("adapt_doc.none")),
                                                        Ok(n) => app.notify(app.ta("adapt_doc.adapted", &[("count", n.to_string())])),
                                                        Err(e) => app.error(e),
                                                    }
                                                },
                                                Icon { name: "sparkles" } {app.t("adapt_doc.adapt")}
                                            }
                                        }
                                    }
                                }
                                button { class: "btn small", onclick: move |_| { sharing.set(if is_sharing { None } else { Some(id1.clone()) }); share_with.set(String::new()); },
                                    Icon { name: "share" } {app.t("documents.share")}
                                }
                                button { class: "btn ghost small danger", title: app.t("common.delete"),
                                    onclick: move |_| {
                                        // Supprime le fichier uniquement s'il est dans le dossier d'iTeach.
                                        if let Some(p) = &p_del { if p.starts_with(&docs_dir2) { let _ = std::fs::remove_file(p); } }
                                        app.mutate(|d| d.documents.retain(|x| x.id != id2));
                                    },
                                    Icon { name: "trash" }
                                }
                            }
                            if is_sharing {
                                div { class: "share-box",
                                    p { class: "muted small", {app.t("documents.share_help")} }
                                    input { placeholder: app.t("documents.share_with"), value: "{share_with}", oninput: move |e| share_with.set(e.value()) }
                                    div { class: "row",
                                        button {
                                            class: "btn primary small",
                                            onclick: move |_| {
                                                let Some(src) = &path else { return };
                                                let bytes = match std::fs::read(src) { Ok(b) => b, Err(e) => { app.error(e.to_string()); return; } };
                                                let name = src.file_name().and_then(|n| n.to_str()).unwrap_or("document").to_string();
                                                let result = app.store.read().write_export(&name, &bytes);
                                                match result {
                                                    Ok(out) => {
                                                        let with = share_with().trim().to_string();
                                                        app.mutate(|d| if let Some(doc) = d.documents.iter_mut().find(|x| x.id == id3) {
                                                            doc.shares.push(ShareRecord { with: with.clone(), at: crate::platform::now(), path: out.display().to_string() });
                                                        });
                                                        app.notify(app.ta("toast.exported", &[("path", out.display().to_string())]));
                                                        if let Some(dir) = out.parent() { let _ = platform::open_path(dir); }
                                                        sharing.set(None);
                                                    }
                                                    Err(e) => app.error(e.to_string()),
                                                }
                                            },
                                            Icon { name: "download" } {app.t("documents.export_copy")}
                                        }
                                        a {
                                            class: "btn small",
                                            href: format!(
                                                "mailto:{}?subject={}&body={}",
                                                platform::url_encode(share_with().trim()),
                                                platform::url_encode(&title),
                                                platform::url_encode(&app.ta("documents.mail_body", &[("title", title.clone())]))
                                            ),
                                            target: "_blank",
                                            {app.t("documents.by_mail")}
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
