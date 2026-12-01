//! Fiche élève (suite) : commentaire de bulletin proposé, journal des contacts
//! avec les parents, fiche de liaison et paquet chiffré pour un tuteur.

use crate::components::{Card, Empty, Icon, Select};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::model::{new_id, ContactChannel, ParentContact};
use iteach_core::reports;
use iteach_core::share::{self, PackageContent};
use iteach_core::stats::Filter;

#[component]
pub fn StudentExtras(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let suggestion = reports::bulletin_comment(&app.data.read(), &id, &Filter::default(), lang);
    let mut comment = use_signal(|| suggestion.clone());
    let mut channel = use_signal(|| ContactChannel::Meeting.id().to_string());
    let mut summary = use_signal(String::new);
    let mut follow_up = use_signal(String::new);
    let mut when = use_signal(|| crate::platform::now().format("%Y-%m-%dT%H:%M").to_string());
    let mut pkg_pw = use_signal(String::new);
    let contacts: Vec<ParentContact> = app
        .data
        .read()
        .contacts_of(&id)
        .into_iter()
        .cloned()
        .collect();
    let (id1, id2, id3) = (id.clone(), id.clone(), id.clone());
    let name = app
        .data
        .read()
        .student(&id)
        .map(|s| s.full_name())
        .unwrap_or_default();
    let name2 = name.clone();

    rsx! {
        crate::pages::learning::StudentLearning { id: id.clone() }
        crate::pages::risk::StudentSignals { student_id: id.clone() }
        AttendanceSummary { id: id.clone() }
        div { class: "two-cols",
            Card { title: app.t("extra.comment_title"),
                p { class: "muted small", {app.t("extra.comment_help")} }
                textarea { rows: "5", value: "{comment}", oninput: move |e| comment.set(e.value()) }
                div { class: "row",
                    button {
                        class: "btn",
                        onclick: move |_| {
                            let js = format!("navigator.clipboard.writeText({})", serde_json::to_string(&comment()).unwrap_or_default());
                            document::eval(&js);
                            app.notify(app.t("generator.copied"));
                        },
                        {app.t("generator.copy_text")}
                    }
                    button { class: "btn ghost", onclick: move |_| comment.set(suggestion.clone()), Icon { name: "refresh" } {app.t("extra.comment_reset")} }
                }
            }
            Card { title: app.t("extra.contacts_title"),
                if contacts.is_empty() { Empty { text: app.t("extra.contacts_empty") } }
                ul { class: "rows",
                    for c in contacts.iter() {
                        {
                            let cid = c.id.clone();
                            rsx! {
                                li { key: "{c.id}",
                                    div { class: "row-main",
                                        span { strong { {c.at.format("%d/%m/%Y %H:%M").to_string()} } " · " {app.t(&c.channel.key())} }
                                        button { title: app.t("common.delete"), "aria-label": app.t("common.delete"), class: "btn ghost small danger", onclick: move |_| app.mutate(|d| d.contacts.retain(|x| x.id != cid)), Icon { name: "trash" } }
                                    }
                                    span { "{c.summary}" }
                                    if !c.follow_up.is_empty() { small { class: "muted", "→ {c.follow_up}" } }
                                }
                            }
                        }
                    }
                }
                div { class: "form-grid subform",
                    label { class: "field", span { {app.t("extra.contact_when")} } input { r#type: "datetime-local", value: "{when}", oninput: move |e| when.set(e.value()) } }
                    label { class: "field", span { {app.t("extra.contact_channel")} }
                        Select { value: channel(), options: ContactChannel::ALL.iter().map(|c| (c.id().to_string(), app.t(&c.key()))).collect::<Vec<_>>(), onchange: move |v| channel.set(v) }
                    }
                    label { class: "field wide", span { {app.t("extra.contact_summary")} } textarea { rows: "2", value: "{summary}", oninput: move |e| summary.set(e.value()) } }
                    label { class: "field wide", span { {app.t("extra.contact_follow_up")} } input { value: "{follow_up}", oninput: move |e| follow_up.set(e.value()) } }
                }
                button {
                    class: "btn",
                    disabled: summary().trim().is_empty(),
                    onclick: move |_| {
                        let at = chrono::NaiveDateTime::parse_from_str(&when(), "%Y-%m-%dT%H:%M").unwrap_or_else(|_| crate::platform::now());
                        let c = ParentContact { id: new_id(), student_id: id1.clone(), at, channel: ContactChannel::from_id(&channel()), summary: summary().trim().to_string(), follow_up: follow_up().trim().to_string() };
                        app.mutate(|d| d.contacts.push(c));
                        summary.set(String::new());
                        follow_up.set(String::new());
                    },
                    Icon { name: "plus" }
                    {app.t("extra.contact_add")}
                }
            }
        }
        Card { title: app.t("extra.liaison_title"),
            p { class: "muted small", {app.t("extra.liaison_help")} }
            div { class: "row wrap",
                button {
                    class: "btn",
                    onclick: move |_| {
                        let html = share::liaison_html(&app.data.read(), &id2, app.lang());
                        let result = app.store.read().write_export(&format!("{} – {}.html", app.t("collab.liaison_title"), name), html.as_bytes());
                        match result {
                            Ok(p) => { if platform::open_path(&p).is_err() { app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])) } }
                            Err(e) => app.error(e.to_string()),
                        }
                    },
                    Icon { name: "print" }
                    {app.t("extra.liaison_print")}
                }
                input { r#type: "password", class: "grow", placeholder: app.t("extra.package_password"), value: "{pkg_pw}", oninput: move |e| pkg_pw.set(e.value()) }
                button {
                    class: "btn primary",
                    disabled: iteach_core::crypto::check_password(&pkg_pw()).is_err(),
                    onclick: move |_| {
                        let content = PackageContent { gradebook: None, questions: vec![], documents: vec![], schedule: false, students: vec![id3.clone()], note: String::new() };
                        let pkg = share::build_package(&app.data.read(), &content, &|_| None);
                        match share::export_package(&pkg, Some(&pkg_pw())) {
                            Ok(bytes) => {
                                let result = app.store.read().write_export(&format!("{} – {}.iteach", app.t("extra.liaison_file"), name2), &bytes);
                                match result {
                                    Ok(p) => { app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])); if let Some(dir) = p.parent() { let _ = platform::open_path(dir); } pkg_pw.set(String::new()); }
                                    Err(e) => app.error(e.to_string()),
                                }
                            }
                            Err(e) => app.error(e),
                        }
                    },
                    Icon { name: "lock" }
                    {app.t("extra.liaison_package")}
                }
            }
        }
    }
}

/// Résumé des présences de l'élève sur l'année scolaire en cours.
#[component]
pub fn AttendanceSummary(id: String) -> Element {
    let app = use_app();
    let today = platform::today();
    let data = app.data.read();
    let c = iteach_core::attendance::year_counters(&data, &id, today);
    let from = iteach_core::attendance::school_year_start(today);
    let mut recent: Vec<_> = data
        .attendance
        .iter()
        .filter(|r| r.student_id == id && r.date >= from)
        .collect();
    recent.sort_by_key(|r| std::cmp::Reverse((r.date, r.half)));
    recent.truncate(5);
    let empty = c == iteach_core::attendance::Counters::default() && recent.is_empty();
    let cls = if c.unjustified >= iteach_core::attendance::REPORT_THRESHOLD {
        "pill bad"
    } else if c.unjustified >= iteach_core::attendance::WARN_THRESHOLD {
        "pill mid"
    } else {
        "pill good"
    };
    rsx! {
        Card { title: app.t("attendance.summary_title"),
            if empty {
                Empty { text: app.t("attendance.summary_empty") }
            } else {
                div { class: "att-summary-card",
                    span { class: "{cls}", {app.t("attendance.unjustified")} " : {c.unjustified}" }
                    span { class: "pill", {app.t("attendance.justified")} " : {c.justified}" }
                    span { class: "pill", {app.t("attendance.lates")} " : {c.lates} ({c.late_minutes} min)" }
                }
                ul { class: "rows",
                    for (i, r) in recent.iter().enumerate() {
                        li { key: "{i}",
                            span { strong { {r.date.format("%d/%m/%Y").to_string()} } " · " {app.t(&r.half.key())} " · " {app.t(&r.mark.key())} }
                            if !r.note.is_empty() { small { class: "muted", " — {r.note}" } }
                        }
                    }
                }
            }
        }
    }
}
