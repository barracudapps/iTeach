//! Page « Progression » (planification annuelle).

use crate::components::{Card, Icon, PageHead, Select};
use crate::platform;
use crate::state::use_app;
use chrono::NaiveDate;
use dioxus::prelude::*;
use iteach_core::holidays;
use iteach_core::progression::{self as core, Sequence};

fn fmt(d: Option<NaiveDate>) -> String {
    d.map(|d| d.format("%d/%m/%Y").to_string())
        .unwrap_or_default()
}

/// Valeur du sélecteur pour « toutes matières » (séquences sans matière).
const NO_SUBJECT: &str = "-";

#[component]
pub fn Progression() -> Element {
    let app = use_app();
    let today = platform::today();
    let mut sel_class = use_signal(String::new);
    let mut sel_subject = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut lessons = use_signal(|| "4".to_string());
    let mut objectives = use_signal(String::new);
    let mut not_before = use_signal(String::new);
    let mut import = use_signal(String::new);
    let mut copy_target = use_signal(String::new);

    let data = app.data.read();
    let lang = app.lang();
    let class_opts: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    if class_opts.is_empty() {
        return rsx! {
            PageHead { title: app.t("progression.title") }
            p { class: "muted", {app.t("progression.no_classes")} }
        };
    }
    let class_id = if class_opts.iter().any(|c| c.0 == sel_class()) {
        sel_class()
    } else {
        class_opts[0].0.clone()
    };
    let mut subjects: Vec<String> = data
        .slots
        .iter()
        .filter(|s| s.class_id.as_deref() == Some(class_id.as_str()))
        .filter_map(|s| s.subject.clone())
        .chain(
            data.progression
                .iter()
                .filter(|s| s.class_id == class_id)
                .filter_map(|s| s.subject.clone()),
        )
        .collect();
    subjects.sort();
    subjects.dedup();
    let subject_opts: Vec<(String, String)> = subjects
        .iter()
        .map(|s| (s.clone(), data.subject_name(s, lang)))
        .collect();
    // Sans choix explicite : la matière de la première séquence existante
    // (sinon la liste paraîtrait vide alors qu'une progression existe).
    let subject: Option<String> = match sel_subject().as_str() {
        "" => {
            let mine = data.progression.iter().filter(|s| s.class_id == class_id);
            if mine.clone().any(|s| s.subject.is_none()) {
                None
            } else {
                mine.min_by_key(|s| s.order).and_then(|s| s.subject.clone())
            }
        }
        NO_SUBJECT => None,
        s if subjects.iter().any(|x| x == s) => Some(s.to_string()),
        _ => subjects.first().cloned(),
    };
    let sub = subject.as_deref();

    let (year_first, year_last) = core::year_bounds(&data, today);
    let year_start = year_first;
    let plan = core::plan(&data, &class_id, sub, year_start);
    let status = core::status(&data, &class_id, sub, year_start, today);
    let seqs: Vec<Sequence> = core::sequences_for(&data, &class_id, sub)
        .into_iter()
        .cloned()
        .collect();
    let title_of = |id: &Option<String>| {
        id.as_ref()
            .and_then(|i| seqs.iter().find(|s| s.id == *i))
            .map(|s| s.title.clone())
            .unwrap_or_default()
    };
    let expected_title = title_of(&status.expected);
    let current_title = title_of(&status.current);
    let holiday_list: Vec<(NaiveDate, NaiveDate, String)> =
        holidays::periods_for(data.profile.community)
            .into_iter()
            .filter(|p| p.end >= year_first && p.start <= year_last)
            .map(|p| (p.start, p.end, p.label(lang)))
            .collect();
    let other_classes: Vec<(String, String)> = class_opts
        .iter()
        .filter(|c| c.0 != class_id)
        .cloned()
        .collect();
    let span = ((year_last - year_first).num_days().max(1)) as f64;
    let pct = |d: NaiveDate| ((d - year_first).num_days().max(0) as f64 / span * 100.0).min(100.0);
    // Mois pour l'axe : (libellé court, position %).
    let months: Vec<(String, f64)> = {
        use chrono::Datelike;
        let mut v = Vec::new();
        let mut d = NaiveDate::from_ymd_opt(year_first.year(), year_first.month(), 1);
        while let Some(m) = d {
            if m > year_last {
                break;
            }
            v.push((
                app.t(&format!("agenda.month_{}", m.month())),
                pct(m.max(year_first)),
            ));
            d = m.checked_add_months(chrono::Months::new(1));
        }
        v
    };
    let today_pct = pct(today);
    drop(data);

    let cls = class_id.clone();
    let export = {
        let (cid, sub) = (class_id.clone(), subject.clone());
        move |_| {
            let html = core::render_html(
                &app.data.read(),
                &cid,
                sub.as_deref(),
                year_start,
                app.lang(),
            );
            let name = app
                .data
                .read()
                .class(&cid)
                .map(|c| c.name.clone())
                .unwrap_or_default();
            let file = format!("progression-{name}-{today}.html");
            match app.store.read().write_export(&file, html.as_bytes()) {
                Ok(path) => {
                    app.notify(app.ta(
                        "progression.exported",
                        &[("path", path.display().to_string())],
                    ));
                    if let Err(e) = platform::open_path(&path) {
                        app.error(app.ta("progression.export_error", &[("error", e)]));
                    }
                }
                Err(e) => {
                    app.error(app.ta("progression.export_error", &[("error", e.to_string())]))
                }
            }
        }
    };

    let delta = status.delta;
    let banner = if delta > 0 {
        app.ta("progression.ahead", &[("n", delta.to_string())])
    } else if delta < 0 {
        app.ta("progression.behind", &[("n", (-delta).to_string())])
    } else {
        app.t("progression.on_track")
    };
    let banner_class = if delta < 0 {
        "prog-banner late"
    } else {
        "prog-banner"
    };

    rsx! {
        PageHead { title: app.t("progression.title"),
            button { class: "btn primary", onclick: export,
                Icon { name: "print" }
                {app.t("progression.export")}
            }
        }

        div { class: "row prog-filters",
            Select {
                value: class_id.clone(),
                options: class_opts.clone(),
                onchange: move |v| { sel_class.set(v); sel_subject.set(String::new()); },
            }
            Select {
                value: subject.clone().unwrap_or_else(|| NO_SUBJECT.to_string()),
                options: std::iter::once((NO_SUBJECT.to_string(), app.t("progression.all_subjects")))
                    .chain(subject_opts)
                    .collect::<Vec<_>>(),
                onchange: move |v| sel_subject.set(v),
            }
        }

        if !seqs.is_empty() {
            div { class: "{banner_class}",
                b { "{banner}" }
                div { class: "muted",
                    {app.ta("progression.status_detail", &[
                        ("actual", status.actual.to_string()),
                        ("expected", status.expected_lessons.to_string()),
                    ])}
                }
                if !expected_title.is_empty() && expected_title != current_title {
                    div { class: "muted", "{current_title} → {expected_title}" }
                }
            }
            if plan.overflow > 0 {
                p { class: "prog-warn",
                    {app.ta("progression.overflow", &[("n", plan.overflow.to_string())])}
                }
            }
            if plan.spare > 0 {
                p { class: "muted",
                    {app.ta("progression.spare", &[("n", plan.spare.to_string())])}
                }
            }
        }

        Card { title: app.t("progression.sequences"),
            if seqs.is_empty() {
                p { class: "muted", {app.t("progression.empty")} }
            }
            for (i, s) in seqs.iter().enumerate() {
                {
                    let pl = plan.items.get(i).cloned();
                    let (id_done, id_up, id_down, id_del) = (s.id.clone(), s.id.clone(), s.id.clone(), s.id.clone());
                    let done = s.done;
                    rsx! {
                        div { key: "{s.id}", class: if done { "prog-seq done" } else { "prog-seq" },
                            div { class: "row-main",
                                label { class: "prog-check",
                                    input {
                                        r#type: "checkbox",
                                        checked: done,
                                        onchange: move |ev| {
                                            let v = ev.checked();
                                            let id = id_done.clone();
                                            app.mutate(move |d| {
                                                if let Some(s) = d.progression.iter_mut().find(|s| s.id == id) { s.done = v; }
                                            });
                                        },
                                    }
                                    b { "{s.title}" }
                                }
                                div {
                                    button {
                                        class: "btn small ghost",
                                        title: app.t("progression.up"),
                                        onclick: move |_| { let id = id_up.clone(); app.mutate(move |d| { core::move_sequence(d, &id, true); }); },
                                        "↑"
                                    }
                                    button {
                                        class: "btn small ghost",
                                        title: app.t("progression.down"),
                                        onclick: move |_| { let id = id_down.clone(); app.mutate(move |d| { core::move_sequence(d, &id, false); }); },
                                        "↓"
                                    }
                                    button {
                                        class: "btn small ghost danger",
                                        onclick: move |_| {
                                            let id = id_del.clone();
                                            app.mutate_undoable(app.t("progression.deleted"), move |d| d.progression.retain(|x| x.id != id));
                                        },
                                        Icon { name: "trash" }
                                    }
                                }
                            }
                            div { class: "muted",
                                {app.ta("progression.lessons_n", &[("n", s.lessons.to_string())])}
                                if let Some(p) = &pl {
                                    if p.start.is_some() {
                                        " · {fmt(p.start)} → {fmt(p.end)}"
                                    } else {
                                        " · {app.t(\"progression.no_room\")}"
                                    }
                                }
                            }
                            if let Some(p) = &pl {
                                if p.missing > 0 {
                                    div { class: "prog-warn",
                                        {app.ta("progression.overflow_seq", &[("n", p.missing.to_string())])}
                                    }
                                }
                            }
                            if !s.objectives.trim().is_empty() {
                                div { class: "prog-obj", "{s.objectives}" }
                            }
                        }
                    }
                }
            }
        }

        if !seqs.is_empty() {
            Card { title: app.t("progression.timeline"),
                div { class: "prog-tl",
                    div { class: "prog-axis",
                        for (m, x) in months {
                            span { key: "{m}{x}", style: "left:{x}%", "{m}" }
                        }
                    }
                    div { class: "prog-track",
                        for (a, b, name) in holiday_list {
                            div {
                                key: "{a}",
                                class: "prog-hol",
                                title: "{name} ({fmt(Some(a))} → {fmt(Some(b))})",
                                style: "left:{pct(a)}%;width:{(pct(b) - pct(a)).max(0.4)}%",
                            }
                        }
                        div { class: "prog-today", style: "left:{today_pct}%" }
                    }
                    for (s, p) in seqs.iter().zip(plan.items.iter()) {
                        div { key: "{s.id}", class: "prog-line",
                            div { class: "prog-label", "{s.title}" }
                            div { class: "prog-track thin",
                                if let (Some(a), Some(b)) = (p.start, p.end) {
                                    div {
                                        class: if s.done { "prog-bar done" } else if p.missing > 0 { "prog-bar over" } else { "prog-bar" },
                                        title: "{fmt(Some(a))} → {fmt(Some(b))}",
                                        style: "left:{pct(a)}%;width:{(pct(b) - pct(a)).max(0.8)}%",
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Card { title: app.t("progression.add"),
            label { class: "field",
                span { {app.t("progression.add_title")} }
                input { value: "{title}", oninput: move |e| title.set(e.value()) }
            }
            div { class: "row",
                label { class: "field",
                    span { {app.t("progression.add_lessons")} }
                    input { r#type: "number", min: "1", value: "{lessons}", oninput: move |e| lessons.set(e.value()) }
                }
                label { class: "field",
                    span { {app.t("progression.add_not_before")} }
                    input { r#type: "date", value: "{not_before}", oninput: move |e| not_before.set(e.value()) }
                }
            }
            label { class: "field",
                span { {app.t("progression.add_objectives")} }
                textarea { rows: "2", value: "{objectives}", oninput: move |e| objectives.set(e.value()) }
            }
            div { class: "row end",
                button {
                    class: "btn primary",
                    disabled: title().trim().is_empty(),
                    onclick: {
                        let (cid, sub) = (class_id.clone(), subject.clone());
                        move |_| {
                            let mut s = Sequence::new(&cid, sub.as_deref(), &title(), lessons().trim().parse().unwrap_or(1).max(1));
                            s.objectives = objectives();
                            s.not_before = NaiveDate::parse_from_str(&not_before(), "%Y-%m-%d").ok();
                            app.mutate(move |d| core::add(d, s));
                            title.set(String::new());
                            objectives.set(String::new());
                            not_before.set(String::new());
                        }
                    },
                    {app.t("progression.add_button")}
                }
            }
        }

        Card { title: app.t("progression.import"),
            textarea {
                rows: "4",
                placeholder: app.t("progression.import_ph"),
                value: "{import}",
                oninput: move |e| import.set(e.value()),
            }
            div { class: "row end",
                button {
                    class: "btn",
                    disabled: import().trim().is_empty(),
                    onclick: {
                        let (cid, sub) = (class_id.clone(), subject.clone());
                        move |_| {
                            let text = import();
                            let mut n = 0;
                            app.mutate(|d| n = core::import_text(d, &cid, sub.as_deref(), &text));
                            app.notify(app.ta("progression.imported", &[("n", n.to_string())]));
                            import.set(String::new());
                        }
                    },
                    {app.t("progression.import_button")}
                }
            }
        }

        if !other_classes.is_empty() && !seqs.is_empty() {
            Card { title: app.t("progression.copy_to"),
                div { class: "row",
                    Select {
                        value: copy_target(),
                        placeholder: app.t("progression.class"),
                        options: other_classes,
                        onchange: move |v| copy_target.set(v),
                    }
                    button {
                        class: "btn",
                        disabled: copy_target().is_empty(),
                        onclick: {
                            let sub = subject.clone();
                            move |_| {
                                let to = copy_target();
                                let mut n = 0;
                                app.mutate(|d| n = core::duplicate_to_class(d, &cls, sub.as_deref(), &to));
                                app.notify(app.ta("progression.copied", &[("n", n.to_string())]));
                            }
                        },
                        {app.t("progression.copy_button")}
                    }
                }
            }
        }
    }
}
