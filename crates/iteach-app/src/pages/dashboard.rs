//! Tableau de bord configurable : widgets ajoutables, déplaçables,
//! paramétrables (classe, élève).

use crate::components::{
    tone, AdviceList, Card, Empty, Histogram, Icon, LineChart, Meter, PageHead, Select, Trend,
};
use crate::state::{use_app, Page};
use dioxus::prelude::*;
use iteach_core::advice;
use iteach_core::i18n::fmt_percent;
use iteach_core::model::{Widget, WidgetKind};
use iteach_core::planning;
use iteach_core::stats::{self, Filter};

#[component]
pub fn Dashboard() -> Element {
    let app = use_app();
    let mut editing = use_signal(|| false);
    let mut new_kind = use_signal(|| WidgetKind::ClassEvolution.id().to_string());
    let widgets = app.data.read().dashboard.clone();
    let name = app.data.read().profile.display_name.clone();
    let today = crate::platform::today();
    let subtitle = format!(
        "{} · {}",
        iteach_core::i18n::weekday_name(
            app.lang(),
            chrono::Datelike::weekday(&today).number_from_monday() as u8
        ),
        today.format("%d/%m/%Y")
    );

    rsx! {
        PageHead {
            title: if name.is_empty() { app.t("dashboard.hello_anonymous") } else { app.ta("dashboard.hello", &[("name", name.clone())]) },
            subtitle,
            button {
                class: if editing() { "btn primary" } else { "btn" },
                onclick: move |_| editing.toggle(),
                Icon { name: if editing() { "check" } else { "settings" } }
                if editing() { {app.t("dashboard.done")} } else { {app.t("dashboard.customize")} }
            }
        }
        div { class: "quick-actions",
            for (icon, key, page) in [
                ("edit", "dashboard.qa_grades", Page::Grades(None)),
                ("zap", "dashboard.qa_quiz", Page::InClass),
                ("sparkles", "dashboard.qa_sheet", Page::Generator),
                ("calendar", "dashboard.qa_agenda", Page::Agenda),
                ("book", "journal.qa", Page::Journal),
                ("clock", "worktime.qa", Page::Worktime),
            ] {
                button { key: "{key}", class: "qa", onclick: move |_| app.go(page.clone()),
                    span { class: "qa-icon", Icon { name: icon } }
                    span { {app.t(key)} }
                }
            }
        }
        if editing() {
            div { class: "card toolbar",
                span { {app.t("dashboard.add_widget")} }
                Select {
                    value: new_kind(),
                    options: WidgetKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(),
                    onchange: move |v| new_kind.set(v),
                }
                button {
                    class: "btn primary",
                    onclick: move |_| {
                        if let Some(k) = WidgetKind::from_id(&new_kind()) {
                            app.mutate(|d| {
                                let mut w = Widget::new(k);
                                w.class_id = d.classes.first().map(|c| c.id.clone()).filter(|_| k.needs_class());
                                w.student_id = d.students.first().map(|s| s.id.clone()).filter(|_| k.needs_student());
                                d.dashboard.push(w);
                            });
                        }
                    },
                    Icon { name: "plus" }
                    {app.t("common.add")}
                }
                button {
                    class: "btn ghost",
                    onclick: move |_| app.mutate(|d| d.dashboard = iteach_core::model::default_dashboard()),
                    {app.t("dashboard.reset")}
                }
            }
        }
        {
            let today = crate::platform::today();
            let due: Vec<(String, String, String)> = {
                let data = app.data.read();
                iteach_core::journal::homework_due(&data, today, 7)
                    .iter()
                    .flat_map(|c| c.items.iter())
                    .take(4)
                    .map(|e| {
                        (
                            e.id.clone(),
                            format!(
                                "{} · {}",
                                e.due.map(|d| d.format("%d/%m").to_string()).unwrap_or_default(),
                                data.class(&e.class_id).map(|c| c.name.as_str()).unwrap_or("")
                            ),
                            e.homework.clone(),
                        )
                    })
                    .collect()
            };
            rsx! {
                if !due.is_empty() {
                    Card { title: app.t("journal.dash_title"),
                        for (id, head, text) in due {
                            div { key: "{id}", class: "journal-hw",
                                b { "{head}" }
                                div { class: "journal-text", "{text}" }
                            }
                        }
                    }
                }
            }
        }
        {worktime_widget(app)}
        if !app.data.read().students.is_empty() {
            Card { title: app.t("risk.title"),
                crate::pages::risk::RiskList { class_id: None, limit: 5 }
            }
        }
        if widgets.is_empty() {
            Empty { text: app.t("dashboard.empty") }
        }
        div { class: "widgets",
            for (i, w) in widgets.iter().enumerate() {
                WidgetView { key: "{w.id}", widget: w.clone(), index: i, count: widgets.len(), editing: editing() }
            }
        }
    }
}

#[component]
fn WidgetView(widget: Widget, index: usize, count: usize, editing: bool) -> Element {
    let app = use_app();
    let data = app.data.read();
    let lang = app.lang();
    let th = data.profile.pass_threshold;
    let wide = matches!(widget.kind, WidgetKind::Advice | WidgetKind::Today);
    let id = widget.id.clone();

    let mut title = app.t(&widget.kind.key());
    if let Some(c) = widget.class_id.as_deref().and_then(|c| data.class(c)) {
        title = format!("{title} — {}", c.name);
    }
    if let Some(s) = widget.student_id.as_deref().and_then(|s| data.student(s)) {
        title = format!("{title} — {} {}", s.first_name, s.last_name);
    }

    let body = match widget.kind {
        WidgetKind::ClassAverages => {
            let rows: Vec<_> = data
                .classes
                .iter()
                .map(|c| {
                    (
                        c.id.clone(),
                        data.class_label(&c.id),
                        stats::class_summary(&data, &c.id, &Filter::default()),
                    )
                })
                .collect();
            if rows.is_empty() {
                rsx! { Empty { text: app.t("classes.empty") } }
            } else {
                rsx! {
                    ul { class: "rows",
                        for (cid, label, s) in rows {
                            li { key: "{cid}", class: "clickable", onclick: move |_| app.go(Page::Class(cid.clone())),
                                div { class: "row-main",
                                    span { "{label}" }
                                    if let Some(s) = &s {
                                        strong { class: tone(s.mean, th), {fmt_percent(lang, s.mean)} }
                                    } else {
                                        span { class: "muted", "—" }
                                    }
                                }
                                if let Some(s) = &s {
                                    Meter { ratio: s.mean, threshold: th }
                                    small { class: "muted", {app.ta("stats.success_rate_n", &[("rate", fmt_percent(lang, s.success_rate)), ("count", s.count.to_string())])} }
                                }
                            }
                        }
                    }
                }
            }
        }
        WidgetKind::ClassDistribution => {
            let cid = widget
                .class_id
                .clone()
                .or_else(|| data.classes.first().map(|c| c.id.clone()))
                .unwrap_or_default();
            let values: Vec<f64> = stats::student_averages(&data, &cid, &Filter::default())
                .into_iter()
                .map(|(_, a)| a)
                .collect();
            if values.is_empty() {
                rsx! { Empty { text: app.t("stats.no_data") } }
            } else {
                rsx! {
                    Histogram { bins: stats::distribution(&values, 10), threshold: th }
                    p { class: "muted small", {app.t("stats.distribution_hint")} }
                }
            }
        }
        WidgetKind::ClassEvolution => {
            let cid = widget
                .class_id
                .clone()
                .or_else(|| data.classes.first().map(|c| c.id.clone()))
                .unwrap_or_default();
            let series = stats::class_series(&data, &cid, &Filter::default());
            if series.is_empty() {
                rsx! { Empty { text: app.t("stats.no_data") } }
            } else {
                rsx! {
                    LineChart {
                        values: series.iter().map(|p| p.value).collect::<Vec<_>>(),
                        labels: series.iter().map(|p| p.label.clone()).collect::<Vec<_>>(),
                        threshold: th,
                        lang,
                    }
                }
            }
        }
        WidgetKind::StudentEvolution => {
            let sid = widget.student_id.clone().unwrap_or_default();
            let series = stats::student_series(&data, &sid, &Filter::default());
            let class_id = data
                .student(&sid)
                .map(|s| s.class_id.clone())
                .unwrap_or_default();
            let class_series = stats::class_series(&data, &class_id, &Filter::default());
            if series.is_empty() {
                rsx! { Empty { text: app.t("stats.no_data") } }
            } else {
                let sid2 = sid.clone();
                rsx! {
                    div { class: "clickable", onclick: move |_| app.go(Page::Student(sid2.clone())),
                        LineChart {
                            values: series.iter().map(|p| p.value).collect::<Vec<_>>(),
                            labels: series.iter().map(|p| p.label.clone()).collect::<Vec<_>>(),
                            compare: class_series.iter().map(|p| p.value).collect::<Vec<_>>(),
                            threshold: th,
                            lang,
                        }
                    }
                    p { class: "legend", span { class: "key main" } {app.t("stats.student")} span { class: "key compare" } {app.t("stats.class_average")} }
                }
            }
        }
        WidgetKind::AtRisk => {
            let mut rows = vec![];
            for c in data
                .classes
                .iter()
                .filter(|c| widget.class_id.as_ref().is_none_or(|w| w == &c.id))
            {
                for r in stats::at_risk(&data, &c.id, &Filter::default()) {
                    if let Some(s) = data.student(&r.student_id) {
                        rows.push((
                            s.id.clone(),
                            s.full_name(),
                            c.name.clone(),
                            r.average,
                            r.trend,
                        ));
                    }
                }
            }
            rows.sort_by(|a, b| a.3.total_cmp(&b.3));
            if rows.is_empty() {
                rsx! { Empty { text: app.t("dashboard.no_risk") } }
            } else {
                rsx! {
                    ul { class: "rows",
                        for (sid, name, class, avg, trend) in rows.into_iter().take(8) {
                            li { key: "{sid}", class: "clickable", onclick: move |_| app.go(Page::Student(sid.clone())),
                                div { class: "row-main",
                                    span { "{name} " small { class: "muted", "{class}" } }
                                    span { Trend { value: trend } " " strong { class: tone(avg, th), {fmt_percent(lang, avg)} } }
                                }
                            }
                        }
                    }
                }
            }
        }
        WidgetKind::Advice => {
            let items = match widget.class_id.as_deref() {
                Some(c) => advice::for_class(&data, c, &Filter::default(), lang),
                None => advice::overview(&data, lang, 6),
            };
            rsx! { AdviceList { items, show_target: widget.class_id.is_none() } }
        }
        WidgetKind::Today => {
            let today = crate::platform::today();
            let plan = planning::day_plan(
                &data,
                today,
                None,
                data.profile.travel_mode,
                &planning::offline_travel,
            );
            rsx! {
                if plan.items.is_empty() {
                    Empty { text: app.t("planning.nothing_today") }
                } else {
                    crate::pages::planning::Timeline { plan: plan.clone(), compact: true }
                }
                button { class: "btn ghost small", onclick: move |_| app.go(Page::Planning), {app.t("dashboard.open_planning")} }
            }
        }
        WidgetKind::Upcoming => {
            let now = crate::platform::now();
            let mut events: Vec<_> = data
                .events
                .iter()
                .filter(|e| e.end >= now)
                .cloned()
                .collect();
            events.sort_by_key(|e| e.start);
            if events.is_empty() {
                rsx! { Empty { text: app.t("planning.no_events") } }
            } else {
                rsx! {
                    ul { class: "rows",
                        for e in events.into_iter().take(6) {
                            li { key: "{e.id}", class: "clickable", onclick: move |_| app.go(Page::Planning),
                                div { class: "row-main",
                                    span { "{e.title}" }
                                    span { class: "badge", {app.t(&e.kind.key())} }
                                }
                                small { class: "muted", {format!("{} · {}", e.start.format("%d/%m %H:%M"), e.place.label)} }
                            }
                        }
                    }
                }
            }
        }
        WidgetKind::RecentEvaluations => {
            let mut evals: Vec<_> = data.evaluations.iter().collect();
            evals.sort_by_key(|e| std::cmp::Reverse(e.date));
            if evals.is_empty() {
                rsx! { Empty { text: app.t("grades.no_evaluations") } }
            } else {
                rsx! {
                    ul { class: "rows",
                        for e in evals.into_iter().take(6) {
                            {
                                let s = stats::evaluation_summary(&data, &e.id);
                                let eid = e.id.clone();
                                let class = data.class(&e.class_id).map(|c| c.name.clone()).unwrap_or_default();
                                rsx! {
                                    li { key: "{e.id}", class: "clickable", onclick: move |_| app.go(Page::Grades(Some(eid.clone()))),
                                        div { class: "row-main",
                                            span { "{e.title} " small { class: "muted", "{class}" } }
                                            if let Some(s) = s {
                                                strong { class: tone(s.mean, th), {fmt_percent(lang, s.mean)} }
                                            }
                                        }
                                        small { class: "muted", {e.date.format("%d/%m/%Y").to_string()} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let students: Vec<(String, String)> = data
        .students
        .iter()
        .map(|s| {
            (
                s.id.clone(),
                format!(
                    "{} ({})",
                    s.full_name(),
                    data.class(&s.class_id)
                        .map(|c| c.name.as_str())
                        .unwrap_or("")
                ),
            )
        })
        .collect();
    let kind = widget.kind;
    let (id1, id2, id3, id4, id5) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());

    rsx! {
        Card { title, class: if wide { "widget wide" } else { "widget" },
            if editing {
                div { class: "widget-tools",
                    if kind.needs_class() || matches!(kind, WidgetKind::AtRisk | WidgetKind::Advice) {
                        Select {
                            value: widget.class_id.clone().unwrap_or_default(),
                            options: classes.clone(),
                            placeholder: if kind.needs_class() { String::new() } else { app.t("dashboard.all_classes") },
                            onchange: move |v: String| app.mutate(|d| {
                                if let Some(w) = d.dashboard.iter_mut().find(|w| w.id == id1) {
                                    w.class_id = (!v.is_empty()).then_some(v);
                                }
                            }),
                        }
                    }
                    if kind.needs_student() {
                        Select {
                            value: widget.student_id.clone().unwrap_or_default(),
                            options: students.clone(),
                            onchange: move |v: String| app.mutate(|d| {
                                if let Some(w) = d.dashboard.iter_mut().find(|w| w.id == id2) {
                                    w.student_id = (!v.is_empty()).then_some(v);
                                }
                            }),
                        }
                    }
                    button { class: "btn ghost small", disabled: index == 0, title: app.t("common.move_up"),
                        onclick: move |_| app.mutate(|d| if let Some(i) = d.dashboard.iter().position(|w| w.id == id3) { if i > 0 { d.dashboard.swap(i, i - 1) } }),
                        Icon { name: "up" }
                    }
                    button { class: "btn ghost small", disabled: index + 1 >= count, title: app.t("common.move_down"),
                        onclick: move |_| app.mutate(|d| if let Some(i) = d.dashboard.iter().position(|w| w.id == id4) { if i + 1 < d.dashboard.len() { d.dashboard.swap(i, i + 1) } }),
                        Icon { name: "down" }
                    }
                    button { class: "btn ghost small danger", title: app.t("common.delete"),
                        onclick: move |_| app.mutate(|d| d.dashboard.retain(|w| w.id != id5)),
                        Icon { name: "trash" }
                    }
                }
            }
            {body}
        }
    }
}

/// Petit widget « temps de travail » : chrono en cours ou total de la semaine.
fn worktime_widget(app: crate::state::AppState) -> Element {
    let now = crate::platform::now();
    let data = app.data.read();
    let run = iteach_core::worktime::running(&data).cloned();
    let week = iteach_core::worktime::week_summary(&data, now.date(), now);
    drop(data);
    if run.is_none() && week.total == 0 {
        return rsx! {};
    }
    let hours = |m: u32| iteach_core::i18n::fmt_number(app.lang(), f64::from(m) / 60.0, 1);
    let text = match run {
        Some(r) => {
            let mins = r.minutes(now);
            app.ta(
                "worktime.dash_running",
                &[
                    ("category", app.t(&r.category.key())),
                    ("time", format!("{}:{:02}", mins / 60, mins % 60)),
                ],
            )
        }
        None => app.ta(
            "worktime.dash_week",
            &[
                ("total", hours(week.total)),
                ("evenings", hours(week.evening)),
            ],
        ),
    };
    rsx! {
        Card { title: app.t("worktime.dash_title"),
            div { class: "row-main",
                span { "{text}" }
                button { title: app.t("nav.worktime"), "aria-label": app.t("nav.worktime"), class: "btn small", onclick: move |_| app.go(Page::Worktime), Icon { name: "clock" } }
            }
        }
    }
}
