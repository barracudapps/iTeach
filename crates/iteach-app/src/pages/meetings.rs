//! Page « réunions de parents » : paramètres de la soirée, créneaux, attribution
//! des familles (manuelle ou automatique), suivi, planning imprimable et export
//! `.ics` sans nom d'élève.

use crate::components::{Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use chrono::{NaiveDate, NaiveTime};
use dioxus::prelude::*;
use iteach_core::meetings::{self as core, Break, Meeting, MAX_MINUTES};

fn parse_time(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M").ok()
}

fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// Modifie une réunion puis régénère les créneaux ; avertit des attributions perdues.
fn reshape(app: AppState, id: &str, f: impl FnOnce(&mut Meeting)) {
    let mut lost = 0;
    app.mutate(|d| {
        if let Some(m) = core::find_mut(d, id) {
            f(m);
            lost = m.regenerate();
        }
    });
    if lost > 0 {
        app.notify(app.ta("meetings.lost", &[("n", lost.to_string())]));
    }
}

fn edit(app: AppState, id: &str, f: impl FnOnce(&mut Meeting)) {
    app.mutate(|d| {
        if let Some(m) = core::find_mut(d, id) {
            f(m);
        }
    });
}

#[component]
pub fn Meetings() -> Element {
    let app = use_app();
    let today = platform::today();
    let mut selected = use_signal(|| None::<String>);
    let mut confirm_delete = use_signal(|| false);

    let data = app.data.read();
    let mut all: Vec<&Meeting> = data.meetings.meetings.iter().collect();
    all.sort_by_key(|m| (m.date, m.start));
    let current_id = selected()
        .filter(|s| all.iter().any(|m| &m.id == s))
        .or_else(|| {
            all.iter()
                .find(|m| m.date >= today)
                .or(all.last())
                .map(|m| m.id.clone())
        });
    let tabs: Vec<(String, String)> = all
        .iter()
        .map(|m| (m.id.clone(), m.date.format("%d/%m/%Y").to_string()))
        .collect();
    let meeting = current_id
        .as_deref()
        .and_then(|i| core::find(&data, i))
        .cloned();
    let class_opts: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), data.class_label(&c.id)))
        .collect();
    let students: Vec<(String, String)> = meeting
        .as_ref()
        .map(|m| {
            m.students(&data)
                .iter()
                .map(|s| (s.id.clone(), s.full_name()))
                .collect()
        })
        .unwrap_or_default();
    let unassigned = meeting
        .as_ref()
        .map(|m| m.unassigned(&data).len())
        .unwrap_or(0);
    let html = meeting
        .as_ref()
        .map(|m| core::render_html(&data, m, app.lang()))
        .unwrap_or_default();
    drop(data);

    let new_meeting = move |_| {
        let mut m = Meeting::new(today);
        if let Some(c) = app.data.read().classes.first() {
            m.class_ids = vec![c.id.clone()];
        }
        let id = m.id.clone();
        app.mutate(|d| d.meetings.meetings.push(m));
        selected.set(Some(id));
        confirm_delete.set(false);
    };

    let head = rsx! {
        PageHead { title: app.t("meetings.title"), subtitle: app.t("meetings.subtitle"),
            button { class: "btn primary", onclick: new_meeting,
                Icon { name: "plus" }
                {app.t("meetings.new")}
            }
        }
        p { class: "muted mt-privacy",
            Icon { name: "lock" }
            " "
            {app.t("meetings.privacy")}
        }
    };

    let Some(m) = meeting else {
        return rsx! {
            {head}
            Card { Empty { text: app.t("meetings.empty") } }
        };
    };
    let mid = m.id.clone();
    let (assigned, done, total) = m.counts();
    let stats = app.ta(
        "meetings.stats",
        &[
            ("assigned", assigned.to_string()),
            ("total", total.to_string()),
            ("done", done.to_string()),
        ],
    );

    // Pause : la ligne s'insère avant le premier créneau qui commence après elle.
    let slot_rows: Vec<Element> = m
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let sid = s.id.clone();
            let cur = s.student_id.clone().unwrap_or_default();
            let opts: Vec<(String, String)> = students
                .iter()
                .filter(|(id, _)| {
                    *id == cur
                        || !m
                            .slots
                            .iter()
                            .any(|o| o.student_id.as_deref() == Some(id.as_str()))
                })
                .cloned()
                .collect();
            let brk: Vec<&Break> = m
                .breaks
                .iter()
                .filter(|b| {
                    b.minutes > 0
                        && b.start <= s.start
                        && (i == 0 || b.start > m.slots[i - 1].start)
                })
                .collect();
            rsx! {
                div { key: "{s.id}", class: "mt-item",
                for b in brk {
                    div { key: "b{i}-{b.start}", class: "mt-break muted",
                        Icon { name: "clock" }
                        " {hm(b.start)} · {b.minutes} min · "
                        {app.t("meetings.break")}
                    }
                }
                div { class: if s.done { "mt-slot done" } else { "mt-slot" },
                    span { class: "mt-n", "{i + 1}" }
                    span { class: "mt-time", "{hm(s.start)}–{hm(s.end)}" }
                    Select {
                        class: "mt-who",
                        value: cur.clone(),
                        placeholder: app.t("meetings.free"),
                        options: opts,
                        onchange: {
                            let (mid, sid) = (mid.clone(), sid.clone());
                            move |v: String| {
                                edit(app, &mid, |m| {
                                    m.assign(&sid, Some(v.as_str()).filter(|v| !v.is_empty()));
                                })
                            }
                        },
                    }
                    label { class: "mt-done",
                        input {
                            r#type: "checkbox",
                            checked: s.done,
                            disabled: cur.is_empty(),
                            onchange: {
                                let (mid, sid) = (mid.clone(), sid.clone());
                                move |e| {
                                    let v = e.checked();
                                    edit(app, &mid, |m| m.set_done(&sid, v))
                                }
                            },
                        }
                        span { {app.t("meetings.done")} }
                    }
                    input {
                        class: "mt-note",
                        r#type: "text",
                        maxlength: "300",
                        placeholder: app.t("meetings.note_ph"),
                        value: "{s.note}",
                        disabled: cur.is_empty(),
                        onchange: {
                            let (mid, sid) = (mid.clone(), sid.clone());
                            move |e| {
                                let v = e.value();
                                edit(app, &mid, |m| m.set_note(&sid, &v))
                            }
                        },
                    }
                }
            }
                }
        })
        .collect();

    let print = {
        let html = html.clone();
        let date = m.date;
        move |_| {
            let name = format!("{} – {date}.html", app.t("meetings.file"));
            match app.store.read().write_export(&name, html.as_bytes()) {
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
    let export = {
        let m = m.clone();
        move |_| {
            let ics = core::export_ics(&m, app.lang(), true, &core::now_stamp());
            let name = format!("{} – {}.ics", app.t("meetings.file"), m.date);
            match app.store.read().write_export(&name, ics.as_bytes()) {
                Ok(p) => app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])),
                Err(e) => app.error(e.to_string()),
            }
        }
    };

    rsx! {
        {head}

        if tabs.len() > 1 {
            div { class: "chips mt-tabs",
                for (id, label) in tabs {
                    button {
                        key: "{id}",
                        class: if id == mid { "chip on" } else { "chip" },
                        onclick: {
                            let id = id.clone();
                            move |_| { selected.set(Some(id.clone())); confirm_delete.set(false); }
                        },
                        "{label}"
                    }
                }
            }
        }

        Card { title: app.t("meetings.setup"),
            div { class: "mt-form",
                label { class: "field",
                    span { {app.t("meetings.date")} }
                    input {
                        r#type: "date",
                        value: "{m.date}",
                        onchange: {
                            let mid = mid.clone();
                            move |e| {
                                if let Ok(d) = NaiveDate::parse_from_str(&e.value(), "%Y-%m-%d") {
                                    edit(app, &mid, |m| m.date = d);
                                }
                            }
                        },
                    }
                }
                label { class: "field",
                    span { {app.t("meetings.from")} }
                    input {
                        r#type: "time",
                        value: "{hm(m.start)}",
                        onchange: {
                            let mid = mid.clone();
                            move |e| {
                                if let Some(t) = parse_time(&e.value()) {
                                    reshape(app, &mid, |m| m.start = t);
                                }
                            }
                        },
                    }
                }
                label { class: "field",
                    span { {app.t("meetings.to")} }
                    input {
                        r#type: "time",
                        value: "{hm(m.end)}",
                        onchange: {
                            let mid = mid.clone();
                            move |e| {
                                if let Some(t) = parse_time(&e.value()) {
                                    reshape(app, &mid, |m| m.end = t);
                                }
                            }
                        },
                    }
                }
                label { class: "field",
                    span { {app.t("meetings.slot_minutes")} }
                    input {
                        r#type: "number",
                        min: "1",
                        max: "{MAX_MINUTES}",
                        value: "{m.slot_minutes}",
                        onchange: {
                            let mid = mid.clone();
                            move |e| {
                                if let Ok(v) = e.value().parse::<u32>() {
                                    reshape(app, &mid, |m| m.slot_minutes = v.clamp(1, MAX_MINUTES));
                                }
                            }
                        },
                    }
                }
                label { class: "field",
                    span { {app.t("meetings.buffer")} }
                    input {
                        r#type: "number",
                        min: "0",
                        max: "60",
                        value: "{m.buffer_minutes}",
                        onchange: {
                            let mid = mid.clone();
                            move |e| {
                                if let Ok(v) = e.value().parse::<u32>() {
                                    reshape(app, &mid, |m| m.buffer_minutes = v.min(60));
                                }
                            }
                        },
                    }
                }
                label { class: "field",
                    span { {app.t("meetings.location")} }
                    input {
                        r#type: "text",
                        maxlength: "80",
                        placeholder: app.t("meetings.location_ph"),
                        value: "{m.location}",
                        onchange: {
                            let mid = mid.clone();
                            move |e| {
                                let v = e.value();
                                edit(app, &mid, |m| m.location = v.trim().to_string());
                            }
                        },
                    }
                }
            }

            h3 { class: "mt-sub", {app.t("meetings.classes")} }
            if class_opts.is_empty() {
                p { class: "muted", {app.t("meetings.no_classes")} }
            }
            div { class: "chips",
                for (cid, label) in class_opts {
                    button {
                        key: "{cid}",
                        class: if m.class_ids.contains(&cid) { "chip on" } else { "chip" },
                        onclick: {
                            let (mid, cid) = (mid.clone(), cid.clone());
                            move |_| {
                                edit(app, &mid, |m| {
                                    if let Some(p) = m.class_ids.iter().position(|c| *c == cid) {
                                        m.class_ids.remove(p);
                                    } else {
                                        m.class_ids.push(cid.clone());
                                    }
                                })
                            }
                        },
                        "{label}"
                    }
                }
            }

            h3 { class: "mt-sub", {app.t("meetings.breaks")} }
            for (i, b) in m.breaks.iter().enumerate() {
                div { key: "{i}", class: "mt-brk-row",
                    label { class: "field",
                        span { {app.t("meetings.break_from")} }
                        input {
                            r#type: "time",
                            value: "{hm(b.start)}",
                            onchange: {
                                let mid = mid.clone();
                                move |e| {
                                    if let Some(t) = parse_time(&e.value()) {
                                        reshape(app, &mid, |m| {
                                            if let Some(b) = m.breaks.get_mut(i) { b.start = t; }
                                        });
                                    }
                                }
                            },
                        }
                    }
                    label { class: "field",
                        span { {app.t("meetings.break_minutes")} }
                        input {
                            r#type: "number",
                            min: "1",
                            max: "{MAX_MINUTES}",
                            value: "{b.minutes}",
                            onchange: {
                                let mid = mid.clone();
                                move |e| {
                                    if let Ok(v) = e.value().parse::<u32>() {
                                        reshape(app, &mid, |m| {
                                            if let Some(b) = m.breaks.get_mut(i) { b.minutes = v.clamp(1, MAX_MINUTES); }
                                        });
                                    }
                                }
                            },
                        }
                    }
                    button {
                        class: "btn small ghost danger",
                        title: app.t("meetings.remove"),
                        onclick: {
                            let mid = mid.clone();
                            move |_| reshape(app, &mid, |m| { if i < m.breaks.len() { m.breaks.remove(i); } })
                        },
                        Icon { name: "trash" }
                    }
                }
            }
            div { class: "row",
                button {
                    class: "btn",
                    onclick: {
                        let mid = mid.clone();
                        move |_| reshape(app, &mid, |m| {
                            let start = NaiveTime::from_hms_opt(18, 30, 0).unwrap_or_default();
                            m.breaks.push(Break { start, minutes: 15 });
                        })
                    },
                    Icon { name: "plus" }
                    {app.t("meetings.add_break")}
                }
                button {
                    class: if confirm_delete() { "btn danger" } else { "btn ghost danger" },
                    onclick: {
                        let mid = mid.clone();
                        move |_| {
                            if confirm_delete() {
                                confirm_delete.set(false);
                                selected.set(None);
                                let mid = mid.clone();
                                app.mutate_undoable(app.t("meetings.delete"), move |d| {
                                    d.meetings.meetings.retain(|m| m.id != mid);
                                });
                            } else {
                                confirm_delete.set(true);
                            }
                        }
                    },
                    Icon { name: "trash" }
                    if confirm_delete() { {app.t("meetings.delete_sure")} } else { {app.t("meetings.delete")} }
                }
            }
        }

        Card { title: app.t("meetings.slots"),
            div { class: "mt-toolbar",
                span { class: "badge", "{stats}" }
                span { class: "muted",
                    if unassigned == 0 {
                        {app.t("meetings.all_assigned")}
                    } else {
                        {app.ta("meetings.unassigned_left", &[("n", unassigned.to_string())])}
                    }
                }
            }
            div { class: "row",
                button {
                    class: "btn primary",
                    disabled: m.slots.is_empty() || unassigned == 0,
                    onclick: {
                        let mid = mid.clone();
                        move |_| {
                            let mut n = 0;
                            app.mutate(|d| {
                                let snapshot = d.clone();
                                if let Some(m) = core::find_mut(d, &mid) {
                                    n = core::auto_assign(&snapshot, m, platform::today());
                                }
                            });
                            if n > 0 {
                                app.notify(app.ta("meetings.auto_done", &[("n", n.to_string())]));
                            } else {
                                app.notify(app.t("meetings.auto_none"));
                            }
                        }
                    },
                    Icon { name: "zap" }
                    {app.t("meetings.auto_assign")}
                }
                button {
                    class: "btn ghost",
                    disabled: assigned == 0,
                    onclick: {
                        let mid = mid.clone();
                        move |_| edit(app, &mid, |m| m.clear_assignments())
                    },
                    {app.t("meetings.clear")}
                }
                button { class: "btn", disabled: m.slots.is_empty(), onclick: print,
                    Icon { name: "print" }
                    {app.t("meetings.print")}
                }
                button { class: "btn", disabled: assigned == 0, onclick: export,
                    Icon { name: "download" }
                    {app.t("meetings.export_ics")}
                }
            }
            p { class: "muted small", {app.t("meetings.auto_hint")} }
            p { class: "muted small", {app.t("meetings.ics_hint")} }
            if m.slots.is_empty() {
                p { class: "mt-warn", {app.t("meetings.no_slots")} }
            }
            div { class: "mt-list",
                for row in slot_rows {
                    {row}
                }
            }
        }
    }
}
