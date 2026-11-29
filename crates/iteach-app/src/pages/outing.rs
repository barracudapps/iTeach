//! Dossier d'une sortie scolaire : autorisations parentales, coûts et
//! paiements, accompagnateurs, check-list et documents imprimables.
//! Les remarques médicales sont repliées par défaut (données sensibles).

use crate::components::{Icon, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use dioxus::prelude::*;
use iteach_core::i18n::{fmt_number, parse_number, Lang};
use iteach_core::outing::{self as core, ChecklistItem, OutingFile};
use std::collections::HashSet;

fn eur(lang: Lang, v: f64) -> String {
    format!("{} €", fmt_number(lang, v, 2))
}

/// Modifie le dossier de la sortie (et sauvegarde).
fn edit(app: AppState, event_id: &str, f: impl FnOnce(&mut OutingFile)) {
    app.mutate(|d| {
        if let Some(file) = d.outings.iter_mut().find(|o| o.event_id == event_id) {
            f(file);
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Doc {
    Slips,
    DayList,
    Payments,
}

fn export(app: AppState, event_id: &str, doc: Doc, lang: Lang, pending_only: bool) {
    let (html, name) = {
        let data = app.data.read();
        let Some(f) = core::file(&data, event_id) else {
            return;
        };
        let html = match doc {
            Doc::Slips => core::consent_slips(&data, f, lang, pending_only),
            Doc::DayList => core::day_list(&data, f, lang),
            Doc::Payments => core::payment_sheet(&data, f, lang),
        };
        let name = match doc {
            Doc::Slips => "autorisations",
            Doc::DayList => "liste-du-jour",
            Doc::Payments => "paiements",
        };
        (html, name)
    };
    let Some(html) = html else {
        app.error(app.t("outing.missing_event"));
        return;
    };
    let file = format!("sortie-{name}-{}.html", &event_id[..event_id.len().min(8)]);
    match app.store.read().write_export(&file, html.as_bytes()) {
        Ok(path) => {
            app.notify(app.ta("outing.exported", &[("path", path.display().to_string())]));
            if let Err(e) = platform::open_path(&path) {
                app.error(app.ta("outing.export_error", &[("error", e)]));
            }
        }
        Err(e) => app.error(app.ta("outing.export_error", &[("error", e.to_string())])),
    }
}

#[component]
pub fn OutingPanel(event_id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut open_med = use_signal(HashSet::<String>::new);
    let mut print_lang = use_signal(move || lang.code().to_string());
    let mut pending_only = use_signal(|| false);
    let mut new_item = use_signal(String::new);
    let mut new_sup = use_signal(String::new);

    let data = app.data.read();
    let Some(ev) = data.events.iter().find(|e| e.id == event_id) else {
        return rsx! { p { class: "muted", {app.t("outing.missing_event")} } };
    };
    let Some(f) = core::file(&data, &event_id) else {
        let id = event_id.clone();
        return rsx! {
            div { class: "outing",
                p { class: "muted", {app.t("outing.create_help")} }
                button { class: "btn primary", onclick: move |_| app.mutate(|d| { core::ensure_file(d, &id); }),
                    Icon { name: "plus" } " " {app.t("outing.create")}
                }
            }
        };
    };

    let default_ratio = core::default_ratio(&data, ev);
    let ratio = f.ratio_or(default_ratio);
    let needed = f.supervisors_needed(default_ratio);
    let (yes, _no, _pending) = f.consent_counts();
    let (done, total_items) = f.checklist_progress();
    let attention = core::special_attention(&data, f).len();
    let each = f.cost_each();
    let supervisors_ok = f.supervisors.len() >= needed;
    let p_lang = Lang::from_code(&print_lang()).unwrap_or(lang);

    let rows: Vec<(String, String, core::OutingPupil)> = {
        let mut v: Vec<_> = f
            .pupils
            .iter()
            .filter_map(|p| {
                data.student(&p.student_id)
                    .map(|s| (s.full_name(), p.student_id.clone(), p.clone()))
            })
            .collect();
        v.sort_by_key(|a| a.0.to_lowercase());
        v
    };

    let id = event_id.clone();
    rsx! {
        div { class: "outing",
            div { class: "out-chips",
                span { class: if f.missing_consents() == 0 { "out-chip good" } else { "out-chip warn" },
                    {app.ta("outing.chip_consents", &[("yes", yes.to_string()), ("total", f.going_count().to_string())])}
                }
                span { class: if f.total_outstanding() <= 0.005 { "out-chip good" } else { "out-chip warn" },
                    {app.ta("outing.chip_paid", &[("paid", eur(lang, f.total_paid())), ("due", eur(lang, f.total_due()))])}
                }
                span { class: if supervisors_ok { "out-chip good" } else { "out-chip warn" },
                    {app.ta("outing.chip_supervisors", &[("listed", f.supervisors.len().to_string()), ("needed", needed.to_string())])}
                }
                span { class: "out-chip",
                    {app.ta("outing.chip_checklist", &[("done", done.to_string()), ("total", total_items.to_string())])}
                }
                if f.medical_count() > 0 {
                    span { class: "out-chip", Icon { name: "lock" } " " {app.ta("outing.chip_medical", &[("count", f.medical_count().to_string())])} }
                }
                if attention > 0 {
                    span { class: "out-chip", {app.ta("outing.chip_attention", &[("count", attention.to_string())])} }
                }
            }
            p { class: "muted small", Icon { name: "lock" } " " {app.t("outing.privacy")} }

            h3 { {app.t("outing.costs")} }
            div { class: "out-grid",
                label { class: "field",
                    span { {app.t("outing.cost_total")} }
                    input { inputmode: "decimal", value: fmt_number(lang, f.cost_total, 2),
                        onchange: { let id = id.clone(); move |e| if let Some(v) = parse_number(&e.value()) { edit(app, &id, |f| f.cost_total = v.max(0.0)) } } }
                }
                label { class: "field",
                    span { {app.t("outing.subsidy")} }
                    input { inputmode: "decimal", value: fmt_number(lang, f.subsidy, 2),
                        onchange: { let id = id.clone(); move |e| if let Some(v) = parse_number(&e.value()) { edit(app, &id, |f| f.subsidy = v.max(0.0)) } } }
                }
                label { class: "field",
                    span { {app.t("outing.cost_each")} }
                    input { inputmode: "decimal", value: fmt_number(lang, each, 2),
                        onchange: { let id = id.clone(); move |e| if let Some(v) = parse_number(&e.value()) { edit(app, &id, |f| f.cost_per_pupil = Some(v.max(0.0))) } } }
                }
            }
            div { class: "row small",
                if f.cost_per_pupil.is_some() {
                    span { class: "muted", {app.t("outing.cost_override")} }
                    button { class: "btn ghost small", onclick: { let id = id.clone(); move |_| edit(app, &id, |f| f.cost_per_pupil = None) }, {app.t("outing.cost_reset")} }
                } else {
                    span { class: "muted", {app.ta("outing.cost_auto", &[("amount", eur(lang, each))])} }
                }
            }

            h3 { {app.t("outing.practical")} }
            div { class: "out-grid",
                label { class: "field",
                    span { {app.t("outing.meeting_point")} }
                    input { value: "{f.meeting_point}", onchange: { let id = id.clone(); move |e| edit(app, &id, |f| f.meeting_point = e.value()) } }
                }
                label { class: "field",
                    span { {app.t("outing.return_time")} }
                    input { r#type: "time", value: "{f.return_time}", onchange: { let id = id.clone(); move |e| edit(app, &id, |f| f.return_time = e.value()) } }
                }
                label { class: "field",
                    span { {app.t("outing.emergency_phone")} }
                    input { r#type: "tel", value: "{f.emergency_phone}", onchange: { let id = id.clone(); move |e| edit(app, &id, |f| f.emergency_phone = e.value()) } }
                }
            }
            label { class: "field",
                span { {app.t("outing.what_to_bring")} }
                textarea { rows: "2", value: "{f.what_to_bring}", onchange: { let id = id.clone(); move |e| edit(app, &id, |f| f.what_to_bring = e.value()) } }
            }

            h3 { {app.t("outing.pupils")} }
            p { class: "muted small", {app.t("outing.consent_hint")} }
            ul { class: "rows out-pupils",
                for (name, sid, p) in rows {
                    {
                        let open = open_med().contains(&sid);
                        let has_note = !p.medical_note.trim().is_empty();
                        let left = f.outstanding_of(&p);
                        let (s1, s2, s3, s4) = (sid.clone(), sid.clone(), sid.clone(), sid.clone());
                        let (id1, id2, id3) = (id.clone(), id.clone(), id.clone());
                        rsx! {
                            li { key: "{sid}", class: if p.going { "out-pupil" } else { "out-pupil off" },
                                div { class: "out-pupil-main",
                                    label { class: "inline out-name",
                                        input { r#type: "checkbox", checked: p.going, title: app.t("outing.col_going"),
                                            onchange: move |_| edit(app, &id1, |f| if let Some(x) = f.pupils.iter_mut().find(|x| x.student_id == s1) { x.going = !x.going }) }
                                        span { "{name}" }
                                    }
                                    if p.going {
                                        button { class: "out-consent c-{p.consent.id()}", title: app.t("outing.consent_hint"),
                                            onclick: move |_| edit(app, &id2, |f| if let Some(x) = f.pupils.iter_mut().find(|x| x.student_id == s2) { x.consent = x.consent.cycle() }),
                                            match p.consent {
                                                core::Consent::Yes => "✔ ",
                                                core::Consent::No => "✘ ",
                                                core::Consent::Pending => "… ",
                                            }
                                            {app.t(&p.consent.key())}
                                        }
                                        input { class: "out-paid", inputmode: "decimal", title: app.t("outing.col_paid"), value: fmt_number(lang, p.paid, 2),
                                            onchange: move |e| if let Some(v) = parse_number(&e.value()) { edit(app, &id3, |f| if let Some(x) = f.pupils.iter_mut().find(|x| x.student_id == s3) { x.paid = v.max(0.0) }) } }
                                        if each > 0.0 {
                                            small { class: if left > 0.005 { "out-due bad" } else { "out-due good" },
                                                if left > 0.005 { {app.ta("outing.due_left", &[("amount", eur(lang, left))])} } else { {app.t("outing.settled")} }
                                            }
                                        }
                                        button { class: if has_note { "btn ghost small out-med has" } else { "btn ghost small out-med" },
                                            title: app.t("outing.medical_show"),
                                            onclick: move |_| { let mut o = open_med.write(); if !o.remove(&s4) { o.insert(s4.clone()); } },
                                            Icon { name: "lock" }
                                        }
                                    } else {
                                        small { class: "muted", {app.t("outing.not_going")} }
                                    }
                                }
                                if open && p.going {
                                    {
                                        let (s5, id5) = (sid.clone(), id.clone());
                                        rsx! {
                                            textarea { class: "out-medical", rows: "2", placeholder: app.t("outing.medical_ph"), value: "{p.medical_note}",
                                                onchange: move |e| edit(app, &id5, |f| if let Some(x) = f.pupils.iter_mut().find(|x| x.student_id == s5) { x.medical_note = e.value() }) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            h3 { {app.t("outing.supervisors")} }
            p { class: if supervisors_ok { "muted small" } else { "bad small" },
                {app.ta("outing.supervisors_needed", &[("needed", needed.to_string()), ("pupils", f.going_count().to_string()), ("ratio", ratio.to_string())])}
            }
            div { class: "out-chips",
                for (i, s) in f.supervisors.iter().enumerate() {
                    {
                        let id = id.clone();
                        rsx! {
                            span { key: "{i}", class: "out-chip",
                                "{s} "
                                button { class: "out-x", onclick: move |_| edit(app, &id, |f| { if i < f.supervisors.len() { f.supervisors.remove(i); } }), "✕" }
                            }
                        }
                    }
                }
            }
            div { class: "row",
                input { class: "grow", placeholder: app.t("outing.supervisor_ph"), value: "{new_sup}", oninput: move |e| new_sup.set(e.value()),
                    onkeydown: { let id = id.clone(); move |e| if e.key() == Key::Enter && !new_sup().trim().is_empty() { let n = new_sup().trim().to_string(); edit(app, &id, |f| f.supervisors.push(n)); new_sup.set(String::new()); } } }
                button { class: "btn", disabled: new_sup().trim().is_empty(),
                    onclick: { let id = id.clone(); move |_| { let n = new_sup().trim().to_string(); edit(app, &id, |f| f.supervisors.push(n)); new_sup.set(String::new()); } },
                    Icon { name: "plus" } " " {app.t("outing.add_supervisor")}
                }
            }
            div { class: "row small",
                label { class: "inline",
                    span { class: "muted", {app.t("outing.supervisors_ratio")} " " }
                    input { class: "out-ratio", r#type: "number", min: "1", value: "{ratio}",
                        onchange: { let id = id.clone(); move |e| if let Ok(v) = e.value().trim().parse::<u32>() { edit(app, &id, |f| f.ratio = Some(v.max(1))) } } }
                }
            }
            p { class: "muted small", {app.t("outing.supervisors_note")} }

            h3 { {app.t("outing.checklist")} }
            ul { class: "rows out-check",
                for (i, c) in f.checklist.iter().enumerate() {
                    {
                        let (id1, id2) = (id.clone(), id.clone());
                        rsx! {
                            li { key: "{i}", class: if c.done { "done" } else { "" },
                                label { class: "inline",
                                    input { r#type: "checkbox", checked: c.done,
                                        onchange: move |_| edit(app, &id1, |f| if let Some(x) = f.checklist.get_mut(i) { x.done = !x.done }) }
                                    span { "{c.label}" }
                                }
                                button { class: "btn ghost small danger", onclick: move |_| edit(app, &id2, |f| { if i < f.checklist.len() { f.checklist.remove(i); } }), Icon { name: "trash" } }
                            }
                        }
                    }
                }
            }
            div { class: "row",
                input { class: "grow", placeholder: app.t("outing.item_ph"), value: "{new_item}", oninput: move |e| new_item.set(e.value()),
                    onkeydown: { let id = id.clone(); move |e| if e.key() == Key::Enter && !new_item().trim().is_empty() { let l = new_item().trim().to_string(); edit(app, &id, |f| f.checklist.push(ChecklistItem { label: l, done: false })); new_item.set(String::new()); } } }
                button { class: "btn", disabled: new_item().trim().is_empty(),
                    onclick: { let id = id.clone(); move |_| { let l = new_item().trim().to_string(); edit(app, &id, |f| f.checklist.push(ChecklistItem { label: l, done: false })); new_item.set(String::new()); } },
                    Icon { name: "plus" } " " {app.t("outing.add_item")}
                }
            }

            h3 { {app.t("outing.print")} }
            div { class: "row out-print",
                label { class: "inline",
                    span { class: "muted", {app.t("outing.print_lang")} " " }
                    Select { value: print_lang(), options: Lang::ALL.iter().map(|l| (l.code().to_string(), l.native_name().to_string())).collect::<Vec<_>>(),
                        onchange: move |v: String| print_lang.set(v) }
                }
                label { class: "inline",
                    input { r#type: "checkbox", checked: pending_only(), onchange: move |_| pending_only.toggle() }
                    span { {app.t("outing.pending_only")} }
                }
            }
            div { class: "row out-print",
                button { class: "btn", onclick: { let id = id.clone(); move |_| export(app, &id, Doc::Slips, p_lang, pending_only()) }, Icon { name: "print" } " " {app.t("outing.print_slips")} }
                button { class: "btn", onclick: { let id = id.clone(); move |_| export(app, &id, Doc::DayList, p_lang, false) }, Icon { name: "print" } " " {app.t("outing.print_daylist")} }
                button { class: "btn", onclick: { let id = id.clone(); move |_| export(app, &id, Doc::Payments, p_lang, false) }, Icon { name: "print" } " " {app.t("outing.print_payments")} }
            }

            label { class: "field",
                span { {app.t("outing.notes")} }
                textarea { rows: "2", value: "{f.notes}", onchange: { let id = id.clone(); move |e| edit(app, &id, |f| f.notes = e.value()) } }
            }
        }
    }
}
