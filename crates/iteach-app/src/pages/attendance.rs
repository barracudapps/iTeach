//! Prise des présences : appel rapide par cours ou par demi-jour, alertes de
//! seuil, statistiques de classe, export CSV et impression.

use crate::components::{Avatar, Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::use_app;
use chrono::{Datelike, NaiveDate};
use dioxus::prelude::*;
use iteach_core::attendance::{self as core, Half, Level, Mark};

/// Classe, créneau et demi-journée proposés par défaut : le cours en cours
/// ou le prochain aujourd'hui, sinon le dernier du jour.
fn defaults(data: &iteach_core::model::Data) -> (String, Option<String>, Half) {
    let now = platform::now();
    let wd = now.date().weekday().number_from_monday() as u8;
    let mut today: Vec<_> = data
        .slots
        .iter()
        .filter(|s| s.weekday == wd && s.class_id.is_some())
        .collect();
    today.sort_by_key(|s| s.start);
    let pick = today
        .iter()
        .find(|s| s.end >= now.time())
        .or(today.last())
        .copied();
    match pick {
        Some(s) => (
            s.class_id.clone().unwrap_or_default(),
            Some(s.id.clone()),
            Half::of_time(s.start),
        ),
        None => (
            data.classes
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_default(),
            None,
            Half::of_time(now.time()),
        ),
    }
}

#[component]
pub fn Attendance() -> Element {
    let app = use_app();
    let init = defaults(&app.data.peek());
    let mut cid = use_signal(|| init.0.clone());
    let mut slot = use_signal(|| init.1.clone());
    let mut half = use_signal(|| init.2);
    let mut date = use_signal(|| platform::today().format("%Y-%m-%d").to_string());
    let today = platform::today();
    let day = NaiveDate::parse_from_str(&date(), "%Y-%m-%d").unwrap_or(today);

    let data = app.data.read();
    if data.classes.is_empty() {
        return rsx! {
            PageHead { title: app.t("attendance.title"), subtitle: app.t("attendance.subtitle") }
            Empty { text: app.t("attendance.no_class") }
        };
    }
    let class_id = if data.class(&cid()).is_some() {
        cid()
    } else {
        data.classes[0].id.clone()
    };
    let wd = day.weekday().number_from_monday() as u8;
    let mut slots: Vec<_> = data
        .slots
        .iter()
        .filter(|s| s.weekday == wd && s.class_id.as_deref() == Some(class_id.as_str()))
        .collect();
    slots.sort_by_key(|s| s.start);
    let slot_options: Vec<(String, String)> =
        std::iter::once((String::new(), app.t("attendance.whole_half")))
            .chain(slots.iter().map(|s| {
                let label = if s.label.is_empty() {
                    s.subject
                        .as_deref()
                        .map(|id| data.subject_name(id, app.lang()))
                        .unwrap_or_default()
                } else {
                    s.label.clone()
                };
                (
                    s.id.clone(),
                    format!(
                        "{} {}–{}",
                        label,
                        s.start.format("%H:%M"),
                        s.end.format("%H:%M")
                    )
                    .trim()
                    .to_string(),
                )
            }))
            .collect();
    // Créneau sélectionné valide pour ce jour ?
    let slot_now: Option<String> = slot().filter(|id| slots.iter().any(|s| &s.id == id));
    let slot_ref = slot_now.as_deref();
    let half_now = half();

    let students: Vec<_> = data
        .students_of(&class_id)
        .into_iter()
        .map(|s| {
            let rec = core::get_mark(&data, &s.id, day, half_now, slot_ref).cloned();
            let c = core::year_counters(&data, &s.id, today);
            (s.id.clone(), s.full_name(), rec, c)
        })
        .collect();
    let count = |m: Mark| {
        students
            .iter()
            .filter(|(_, _, r, _)| r.as_ref().map(|r| r.mark).unwrap_or(Mark::Present) == m)
            .count()
    };
    let (n_present, n_absent, n_late, n_excused) = (
        count(Mark::Present),
        count(Mark::Absent),
        count(Mark::Late),
        count(Mark::Excused),
    );

    let alerts = core::alerts(&data, today);
    let from = core::school_year_start(today);
    let stats = core::class_stats(&data, &class_id, from, today);
    let class_label = data.class_label(&class_id);
    drop(data);

    let (cid_a, cid_b, cid_c, cid_d) = (
        class_id.clone(),
        class_id.clone(),
        class_id.clone(),
        class_id.clone(),
    );
    let slot_a = slot_now.clone();
    let slot_b = slot_now.clone();
    let label_csv = class_label.clone();
    let label_html = class_label.clone();

    rsx! {
        PageHead { title: app.t("attendance.title"), subtitle: app.t("attendance.subtitle") }
        Card {
            div { class: "att-filters",
                label { class: "field", span { {app.t("attendance.class")} }
                    Select {
                        value: class_id.clone(),
                        options: app.data.read().classes.iter().map(|c| (c.id.clone(), app.data.read().class_label(&c.id))).collect::<Vec<_>>(),
                        onchange: move |v: String| { cid.set(v); slot.set(None); },
                    }
                }
                label { class: "field", span { {app.t("attendance.date")} }
                    input { r#type: "date", value: "{date}", oninput: move |e| { date.set(e.value()); slot.set(None); } }
                }
                label { class: "field", span { {app.t("attendance.lesson")} }
                    Select {
                        value: slot_now.clone().unwrap_or_default(),
                        options: slot_options,
                        onchange: move |v: String| {
                            if v.is_empty() {
                                slot.set(None);
                            } else {
                                if let Some(s) = app.data.read().slots.iter().find(|s| s.id == v) {
                                    half.set(Half::of_time(s.start));
                                }
                                slot.set(Some(v));
                            }
                        },
                    }
                }
                div { class: "field", span { {app.t("attendance.half_label")} }
                    div { class: "chips",
                        for h in [Half::Am, Half::Pm] {
                            button {
                                key: "{h.id()}",
                                class: if half_now == h { "chip on" } else { "chip" },
                                onclick: move |_| half.set(h),
                                {app.t(&h.key())}
                            }
                        }
                    }
                }
            }
            div { class: "att-summary",
                span { class: "att-count present", strong { "{n_present}" } " " {app.t("attendance.present_count")} }
                span { class: "att-count absent", strong { "{n_absent}" } " " {app.t("attendance.absent_count")} }
                span { class: "att-count late", strong { "{n_late}" } " " {app.t("attendance.late_count")} }
                span { class: "att-count excused", strong { "{n_excused}" } " " {app.t("attendance.excused_count")} }
            }
            div { class: "row",
                button {
                    class: "btn primary",
                    onclick: move |_| {
                        let s = slot_a.clone();
                        app.mutate(|d| core::mark_class_present(d, &cid_a, day, half_now, s.as_deref()));
                    },
                    Icon { name: "check" }
                    {app.t("attendance.all_present")}
                }
                button {
                    class: "btn",
                    onclick: move |_| {
                        let s = slot_b.clone();
                        let mut n = 0;
                        app.mutate(|d| n = core::copy_previous(d, &cid_b, day, half_now, s.as_deref()));
                        if n == 0 {
                            app.notify(app.t("attendance.nothing_to_copy"));
                        } else {
                            app.notify(app.ta("attendance.copied", &[("count", n.to_string())]));
                        }
                    },
                    Icon { name: "refresh" }
                    {app.t("attendance.copy_previous")}
                }
            }
            p { class: "muted small", {app.t("attendance.tap_hint")} }
            ul { class: "att-list",
                for (sid, name, rec, c) in students {
                    {
                        let mark = rec.as_ref().map(|r| r.mark).unwrap_or(Mark::Present);
                        let minutes = rec.as_ref().map(|r| r.minutes_late).unwrap_or(0);
                        let note = rec.as_ref().map(|r| r.note.clone()).unwrap_or_default();
                        let (sid1, sid2, sid3) = (sid.clone(), sid.clone(), sid.clone());
                        let (note1, note2) = (note.clone(), note.clone());
                        let (slot1, slot2, slot3) = (slot_now.clone(), slot_now.clone(), slot_now.clone());
                        let warn = if c.unjustified >= core::REPORT_THRESHOLD { "bad" } else if c.unjustified >= core::WARN_THRESHOLD { "mid" } else { "" };
                        rsx! {
                            li { key: "{sid}", class: "att-item {mark.id()}",
                                button {
                                    class: "att-tap",
                                    onclick: move |_| {
                                        let next = mark.next();
                                        let (m, n) = (if next == Mark::Late { minutes } else { 0 }, note1.clone());
                                        app.mutate(|d| core::set_mark(d, &sid1, day, half_now, slot1.as_deref(), next, m, &n));
                                    },
                                    Avatar { name: name.clone(), size: 44 }
                                    span { class: "att-name", "{name}" }
                                    if !warn.is_empty() {
                                        span { class: "pill {warn}", title: app.t("attendance.unjustified"), "{c.unjustified}" }
                                    }
                                    span { class: "att-status {mark.id()}", {app.t(&mark.key())} }
                                }
                                if mark != Mark::Present {
                                    div { class: "att-detail",
                                        if mark == Mark::Late {
                                            label { class: "att-min",
                                                span { {app.t("attendance.minutes")} }
                                                input {
                                                    r#type: "number", min: "0", max: "240", value: "{minutes}",
                                                    onchange: move |e| {
                                                        let m = e.value().trim().parse::<u32>().unwrap_or(0);
                                                        let n = note2.clone();
                                                        app.mutate(|d| core::set_mark(d, &sid2, day, half_now, slot2.as_deref(), Mark::Late, m, &n));
                                                    },
                                                }
                                            }
                                        }
                                        input {
                                            class: "att-note", value: "{note}", placeholder: app.t("attendance.note_placeholder"),
                                            onchange: move |e| {
                                                app.mutate(|d| core::set_mark(d, &sid3, day, half_now, slot3.as_deref(), mark, minutes, &e.value()));
                                            },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Card { title: app.t("attendance.alerts_title"),
            p { class: "muted small", {app.ta("attendance.alerts_help", &[("warn", core::WARN_THRESHOLD.to_string()), ("report", core::REPORT_THRESHOLD.to_string())])} }
            if alerts.is_empty() { Empty { text: app.t("attendance.alerts_none") } }
            ul { class: "rows",
                for a in alerts.iter() {
                    {
                        let data = app.data.read();
                        let name = data.student(&a.student_id).map(|s| s.full_name()).unwrap_or_default();
                        let class = data.class_label(&a.class_id);
                        let (cls, label) = match a.level {
                            Level::Report => ("bad", app.t("attendance.level_report")),
                            Level::Warning => ("mid", app.t("attendance.level_warning")),
                        };
                        rsx! {
                            li { key: "{a.student_id}",
                                div { class: "row-main",
                                    span { strong { "{name}" } " · " span { class: "muted", "{class}" } }
                                    span { class: "pill {cls}", "{a.unjustified} · {label}" }
                                }
                            }
                        }
                    }
                }
            }
        }
        Card { title: format!("{} – {}", app.t("attendance.stats_title"), class_label),
            p { class: "muted small", {app.ta("attendance.stats_period", &[("from", from.format("%d/%m/%Y").to_string())])} }
            div { class: "att-table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {app.t("attendance.student")} }
                        th { {app.t("attendance.unjustified")} }
                        th { {app.t("attendance.justified")} }
                        th { {app.t("attendance.lates")} }
                        th { {app.t("attendance.late_minutes")} }
                    } }
                    tbody {
                        for (sid, c) in stats.iter() {
                            tr { key: "{sid}",
                                td { {app.data.read().student(sid).map(|s| s.full_name()).unwrap_or_default()} }
                                td { class: if c.unjustified >= core::REPORT_THRESHOLD { "att-n bad" } else if c.unjustified >= core::WARN_THRESHOLD { "att-n mid" } else { "att-n" }, "{c.unjustified}" }
                                td { class: "att-n", "{c.justified}" }
                                td { class: "att-n", "{c.lates}" }
                                td { class: "att-n", "{c.late_minutes}" }
                            }
                        }
                    }
                }
            }
            div { class: "row",
                button {
                    class: "btn",
                    onclick: move |_| {
                        let csv = core::class_csv(&app.data.read(), &cid_c, from, today, app.lang());
                        let name = format!("{} – {}.csv", app.t("attendance.file"), label_csv);
                        let result = app.store.read().write_export(&name, csv.as_bytes());
                        match result {
                            Ok(p) => {
                                app.notify(app.ta("toast.exported", &[("path", p.display().to_string())]));
                                let _ = platform::open_path(&p);
                            }
                            Err(e) => app.error(e.to_string()),
                        }
                    },
                    Icon { name: "download" }
                    {app.t("attendance.export_csv")}
                }
                button {
                    class: "btn",
                    onclick: move |_| {
                        let html = core::class_html(&app.data.read(), &cid_d, from, today, app.lang());
                        let name = format!("{} – {}.html", app.t("attendance.file"), label_html);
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
                    {app.t("attendance.print")}
                }
            }
        }
    }
}
