//! Page « journal » : cours du jour, éditeur, historique, devoirs à venir.

use crate::components::{Card, Icon, PageHead, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use chrono::{Days, NaiveDate};
use dioxus::prelude::*;
use iteach_core::journal::{self as core, Entry};

/// Devoirs d'une classe : id, jours chargés (date, total), entrées.
type DueGroup = (String, Vec<(NaiveDate, usize)>, Vec<Entry>);

fn class_name(app: AppState, id: &str) -> String {
    app.data
        .read()
        .class(id)
        .map(|c| c.name.clone())
        .unwrap_or_default()
}

fn subject_label(app: AppState, s: &Option<String>) -> String {
    s.as_deref()
        .map(|s| app.data.read().subject_name(s, app.lang()))
        .unwrap_or_default()
}

fn fmt_hm(t: chrono::NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

#[component]
pub fn Journal() -> Element {
    let app = use_app();
    let today = platform::today();
    let mut draft = use_signal(|| None::<Entry>);
    let mut f_class = use_signal(String::new);
    let mut f_subject = use_signal(String::new);

    let data = app.data.read();
    let lang = app.lang();
    let lessons: Vec<(chrono::NaiveTime, chrono::NaiveTime, Entry)> =
        core::lessons_for_day(&data, today)
            .into_iter()
            .filter_map(|l| {
                let e = match l.entry {
                    Some(e) => e.clone(),
                    None => Entry::from_slot(l.slot, today)?,
                };
                Some((l.slot.start, l.slot.end, e))
            })
            .collect();
    let missed = core::missing_entries(&data, today - Days::new(14), today - Days::new(1)).len();
    let due: Vec<DueGroup> = core::homework_due(&data, today, 14)
        .into_iter()
        .map(|c| {
            let over = c
                .overloaded_days()
                .iter()
                .map(|l| (l.date, l.total()))
                .collect();
            let items = c.items.iter().map(|e| (*e).clone()).collect();
            (c.class_id, over, items)
        })
        .collect();

    let class_opts: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let mut subjects: Vec<String> = data
        .journal
        .iter()
        .filter(|e| f_class().is_empty() || e.class_id == f_class())
        .filter_map(|e| e.subject.clone())
        .collect();
    subjects.sort();
    subjects.dedup();
    let subject_opts: Vec<(String, String)> = subjects
        .iter()
        .map(|s| (s.clone(), data.subject_name(s, lang)))
        .collect();
    let mut history: Vec<Entry> = data
        .journal
        .iter()
        .filter(|e| f_class().is_empty() || e.class_id == f_class())
        .filter(|e| f_subject().is_empty() || e.subject.as_deref() == Some(f_subject().as_str()))
        .cloned()
        .collect();
    history.sort_by_key(|e| std::cmp::Reverse(e.date));
    drop(data);

    // Export / copie : classe filtrée, ou première classe.
    let export_class = if f_class().is_empty() {
        class_opts.first().map(|c| c.0.clone())
    } else {
        Some(f_class())
    };
    let export = {
        let cid = export_class.clone();
        move |_| {
            let Some(cid) = cid.clone() else { return };
            let sub = Some(f_subject()).filter(|s| !s.is_empty());
            let html = core::render_html(
                &app.data.read(),
                &cid,
                sub.as_deref(),
                today - Days::new(30),
                today,
                app.lang(),
            );
            let file = format!("cahier-de-matieres-{}-{today}.html", class_name(app, &cid));
            match app.store.read().write_export(&file, html.as_bytes()) {
                Ok(path) => {
                    app.notify(app.ta("journal.exported", &[("path", path.display().to_string())]));
                    if let Err(e) = platform::open_path(&path) {
                        app.error(app.ta("journal.export_error", &[("error", e)]));
                    }
                }
                Err(e) => app.error(app.ta("journal.export_error", &[("error", e.to_string())])),
            }
        }
    };
    let copy = {
        let cid = export_class.clone();
        move |_| {
            let Some(cid) = cid.clone() else { return };
            let text = core::homework_text(
                &app.data.read(),
                &cid,
                today - Days::new(7),
                today + Days::new(14),
                app.lang(),
            );
            let js = format!(
                "navigator.clipboard.writeText({})",
                serde_json::to_string(&text).unwrap_or_default()
            );
            document::eval(&js);
            app.notify(app.t("journal.copied"));
        }
    };

    rsx! {
        PageHead { title: app.t("journal.title"), subtitle: String::new(),
            button { class: "btn", onclick: copy,
                {app.t("journal.copy_homework")}
            }
            button { class: "btn primary", onclick: export,
                Icon { name: "print" }
                {app.t("journal.export")}
            }
        }

        if missed > 0 {
            p { class: "journal-hint", {app.ta("journal.missed", &[("n", missed.to_string())])} }
        }

        if let Some(e) = draft() {
            Editor { entry: e, on_close: move |_| draft.set(None) }
        }

        Card { title: app.t("journal.today"),
            if lessons.is_empty() {
                p { class: "muted", {app.t("journal.no_lessons")} }
            }
            for (start, end, e) in lessons {
                {
                    let done = !e.is_blank();
                    let label = format!(
                        "{} · {}",
                        class_name(app, &e.class_id),
                        subject_label(app, &e.subject)
                    );
                    let e2 = e.clone();
                    rsx! {
                        button {
                            key: "{e.id}",
                            class: "journal-lesson",
                            onclick: move |_| draft.set(Some(e2.clone())),
                            span { class: "journal-time", "{fmt_hm(start)}–{fmt_hm(end)}" }
                            span { class: "journal-what", "{label}" }
                            span { class: if done { "badge ok" } else { "badge ko" },
                                if done { {app.t("journal.filled")} } else { {app.t("journal.missing")} }
                            }
                        }
                    }
                }
            }
        }

        Card { title: app.t("journal.homework_due"),
            if due.is_empty() {
                p { class: "muted", {app.t("journal.no_homework")} }
            }
            for (cid, over, items) in due {
                div { key: "{cid}", class: "journal-class",
                    h3 { {class_name(app, &cid)} }
                    for (date, n) in over {
                        p { class: "journal-warn",
                            {app.ta("journal.overload", &[
                                ("date", date.format("%d/%m").to_string()),
                                ("n", n.to_string()),
                            ])}
                        }
                    }
                    for e in items {
                        div { key: "{e.id}", class: "journal-hw",
                            b { {e.due.map(|d| d.format("%d/%m").to_string()).unwrap_or_default()} }
                            span { class: "muted", " {subject_label(app, &e.subject)}" }
                            div { class: "journal-text", "{e.homework}" }
                        }
                    }
                }
            }
        }

        Card { title: app.t("journal.history"),
            div { class: "row",
                Select {
                    value: f_class(),
                    placeholder: app.t("journal.all_classes"),
                    options: class_opts.clone(),
                    onchange: move |v| { f_class.set(v); f_subject.set(String::new()); },
                }
                Select {
                    value: f_subject(),
                    placeholder: app.t("journal.all_subjects"),
                    options: subject_opts,
                    onchange: move |v| f_subject.set(v),
                }
            }
            if history.is_empty() {
                p { class: "muted", {app.t("journal.empty")} }
            }
            for e in history {
                {
                    let (e_edit, id) = (e.clone(), e.id.clone());
                    rsx! {
                        div { key: "{e.id}", class: "journal-entry",
                            div { class: "row-main",
                                div {
                                    b { {e.date.format("%d/%m/%Y").to_string()} }
                                    span { class: "muted", " · {class_name(app, &e.class_id)} · {subject_label(app, &e.subject)}" }
                                }
                                div {
                                    button { title: app.t("common.edit"), "aria-label": app.t("common.edit"), class: "btn small ghost", onclick: move |_| draft.set(Some(e_edit.clone())),
                                        Icon { name: "edit" }
                                    }
                                    button {
                                        class: "btn small ghost danger",
                                        onclick: move |_| {
                                            let id = id.clone();
                                            app.mutate_undoable(app.t("journal.deleted"), move |d| d.journal.retain(|x| x.id != id));
                                        },
                                        Icon { name: "trash" }
                                    }
                                }
                            }
                            if !e.content.trim().is_empty() {
                                div { class: "journal-text", "{e.content}" }
                            }
                            if e.has_homework() {
                                div { class: "journal-text journal-hwline",
                                    b { {app.t("journal.homework")} }
                                    {format!(" {}{}", e.homework, e.due.map(|d| format!(" ({})", app.ta("journal.due_for", &[("date", d.format("%d/%m").to_string())]))).unwrap_or_default())}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Editor(entry: Entry, on_close: EventHandler<()>) -> Element {
    let app = use_app();
    let mut e = use_signal(|| entry.clone());
    let cur = e();
    let hint = {
        let data = app.data.read();
        core::next_steps(&data, &cur.class_id, cur.subject.as_deref(), cur.date).map(str::to_string)
    };
    let docs: Vec<(String, String)> = app
        .data
        .read()
        .documents
        .iter()
        .filter(|d| d.class_ids.is_empty() || d.class_ids.contains(&cur.class_id))
        .map(|d| (d.id.clone(), d.title.clone()))
        .collect();
    let next_date = core::next_lesson_date(
        &app.data.read(),
        &cur.class_id,
        cur.subject.as_deref(),
        cur.date,
    );
    let due_value = cur.due.map(|d| d.to_string()).unwrap_or_default();
    let title = format!(
        "{} · {} · {}",
        cur.date.format("%d/%m/%Y"),
        class_name(app, &cur.class_id),
        subject_label(app, &cur.subject)
    );

    rsx! {
        Card { class: "journal-editor", title,
            if let Some(h) = hint {
                div { class: "journal-hint",
                    b { {app.t("journal.where_were_we")} }
                    " {h}"
                }
            }
            label { class: "field",
                span { {app.t("journal.content")} }
                textarea {
                    rows: "4",
                    placeholder: app.t("journal.content_ph"),
                    value: "{cur.content}",
                    oninput: move |ev| e.write().content = ev.value(),
                }
            }
            label { class: "field",
                span { {app.t("journal.homework")} }
                textarea {
                    rows: "2",
                    value: "{cur.homework}",
                    oninput: move |ev| e.write().homework = ev.value(),
                }
            }
            div { class: "row",
                label { class: "field journal-due",
                    span { {app.t("journal.due")} }
                    input {
                        r#type: "date",
                        value: "{due_value}",
                        oninput: move |ev| e.write().due = NaiveDate::parse_from_str(&ev.value(), "%Y-%m-%d").ok(),
                    }
                }
                if let Some(nd) = next_date {
                    button { class: "btn small", onclick: move |_| e.write().due = Some(nd),
                        {format!("{} ({})", app.t("journal.due_next"), nd.format("%d/%m"))}
                    }
                }
            }
            label { class: "field",
                span { {app.t("journal.next_steps")} }
                textarea {
                    rows: "2",
                    value: "{cur.next_steps}",
                    oninput: move |ev| e.write().next_steps = ev.value(),
                }
            }
            div { class: "field",
                span { {app.t("journal.documents")} }
                if docs.is_empty() {
                    p { class: "muted", {app.t("journal.no_documents")} }
                }
                div { class: "chips",
                    for (id, t) in docs {
                        {
                            let on = cur.document_ids.contains(&id);
                            let id2 = id.clone();
                            rsx! {
                                button {
                                    key: "{id}",
                                    class: if on { "chip on" } else { "chip" },
                                    onclick: move |_| {
                                        let mut w = e.write();
                                        if on { w.document_ids.retain(|x| *x != id2) } else { w.document_ids.push(id2.clone()) }
                                    },
                                    "{t}"
                                }
                            }
                        }
                    }
                }
            }
            div { class: "row end",
                button { class: "btn ghost", onclick: move |_| on_close.call(()), {app.t("journal.cancel")} }
                button {
                    class: "btn primary",
                    onclick: move |_| {
                        let entry = e();
                        app.mutate(|d| core::upsert(d, entry));
                        app.notify(app.t("journal.saved"));
                        on_close.call(());
                    },
                    {app.t("journal.save")}
                }
            }
        }
    }
}
