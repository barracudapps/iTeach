//! Page « temps de travail » : chronomètre, saisie manuelle, bilan de la
//! semaine (soirées, week-ends, congés), plafond personnel, historique.

use crate::components::{Card, Icon, PageHead, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use chrono::{Days, NaiveDate, NaiveTime};
use dioxus::prelude::*;
use iteach_core::i18n::{fmt_number, weekday_name};
use iteach_core::worktime::{self as core, Category, Session, WeekSummary};

/// Durée « 3 h 05 » (l'unité dépend de la langue).
fn hm(app: AppState, minutes: u32) -> String {
    format!(
        "{} {} {:02}",
        minutes / 60,
        app.t("worktime.unit_h"),
        minutes % 60
    )
}

fn clock(secs: i64) -> String {
    let s = secs.max(0);
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

fn class_name(app: AppState, id: &Option<String>) -> String {
    id.as_deref()
        .and_then(|c| app.data.read().class(c).map(|c| c.name.clone()))
        .unwrap_or_default()
}

/// Brouillon du formulaire d'ajout / de modification.
#[derive(Clone, PartialEq)]
struct Draft {
    id: Option<String>,
    date: String,
    from: String,
    to: String,
    category: Category,
    class_id: String,
    note: String,
}

impl Draft {
    fn new(today: NaiveDate) -> Draft {
        Draft {
            id: None,
            date: today.to_string(),
            from: "17:00".into(),
            to: "18:00".into(),
            category: Category::Preparation,
            class_id: String::new(),
            note: String::new(),
        }
    }

    fn from_session(s: &Session, now: chrono::NaiveDateTime) -> Draft {
        Draft {
            id: Some(s.id.clone()),
            date: s.start.date().to_string(),
            from: s.start.format("%H:%M").to_string(),
            to: s.end_at(now).format("%H:%M").to_string(),
            category: s.category,
            class_id: s.class_id.clone().unwrap_or_default(),
            note: s.note.clone(),
        }
    }

    /// Début et fin ; `None` si les champs sont invalides ou la fin n'est pas après le début.
    fn range(&self) -> Option<(chrono::NaiveDateTime, chrono::NaiveDateTime)> {
        let date = NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").ok()?;
        let from = NaiveTime::parse_from_str(&self.from, "%H:%M").ok()?;
        let to = NaiveTime::parse_from_str(&self.to, "%H:%M").ok()?;
        (to > from).then(|| (date.and_time(from), date.and_time(to)))
    }
}

/// Une colonne d'histogramme empilé par catégorie.
fn stack_column(
    by_category: [u32; 7],
    max: u32,
    label: String,
    total: String,
    today: bool,
) -> Element {
    let sum: u32 = by_category.iter().sum();
    rsx! {
        div { class: if today { "wt-col today" } else { "wt-col" },
            span { class: "wt-total", "{total}" }
            div { class: "wt-bar", title: "{total}",
                for (i, m) in by_category.iter().enumerate() {
                    if *m > 0 {
                        span {
                            key: "{i}",
                            class: "wt-seg wt-c{i}",
                            style: "height: {f64::from(*m) * 100.0 / f64::from(max.max(sum).max(1))}%",
                        }
                    }
                }
            }
            span { class: "wt-label", "{label}" }
        }
    }
}

#[component]
pub fn Worktime() -> Element {
    let app = use_app();
    let today = platform::today();
    let mut now = use_signal(platform::now);
    let mut cat = use_signal(|| Category::Preparation);
    let mut class_sel = use_signal(String::new);
    let mut draft = use_signal(|| None::<Draft>);
    let mut form_error = use_signal(|| false);

    // Chronomètre vivant : l'affichage se met à jour chaque seconde.
    use_future(move || async move {
        loop {
            platform::sleep_ms(1000).await;
            now.set(platform::now());
        }
    });

    let now_v = now();
    let data = app.data.read();
    let run = core::running(&data).cloned();
    let week = core::week_summary(&data, today, now_v);
    let hist = core::history(&data, today, 8, now_v);
    let limit = data.worktime.weekly_limit_hours;
    let mut sessions: Vec<Session> = data.worktime.sessions.clone();
    sessions.sort_by_key(|s| std::cmp::Reverse(s.start));
    sessions.truncate(40);
    let class_opts: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    drop(data);

    let active_cat = match &run {
        Some(r) => r.category,
        None => cat(),
    };
    let elapsed = run
        .as_ref()
        .map(|r| (now_v - r.start).num_seconds())
        .unwrap_or(0);

    let export = move |_| {
        let csv = core::to_csv(
            &app.data.read(),
            today - Days::new(730),
            today,
            app.lang(),
            platform::now(),
        );
        let file = format!("temps-de-travail-{today}.csv");
        match app.store.read().write_export(&file, csv.as_bytes()) {
            Ok(path) => {
                app.notify(app.ta("worktime.exported", &[("path", path.display().to_string())]));
                if let Err(e) = platform::open_path(&path) {
                    app.error(app.ta("worktime.export_error", &[("error", e)]));
                }
            }
            Err(e) => app.error(app.ta("worktime.export_error", &[("error", e.to_string())])),
        }
    };

    let max_day = week
        .days
        .iter()
        .map(|d| d.total())
        .max()
        .unwrap_or(0)
        .max(240);
    let max_week = hist.iter().map(|w| w.total).max().unwrap_or(0).max(600);
    let week_hours = f64::from(week.grand_total()) / 60.0;
    let over = limit.is_some_and(|l| week.over_limit(l));
    let limit_text = match limit {
        Some(l) if over => app.ta(
            "worktime.limit_over",
            &[
                ("limit", fmt_number(app.lang(), l, 1)),
                ("total", fmt_number(app.lang(), week_hours, 1)),
            ],
        ),
        Some(l) => app.ta(
            "worktime.limit_ok",
            &[
                ("limit", fmt_number(app.lang(), l, 1)),
                ("total", fmt_number(app.lang(), week_hours, 1)),
            ],
        ),
        None => app.t("worktime.limit_none"),
    };
    let limit_ratio = limit
        .filter(|l| *l > 0.0)
        .map(|l| (week_hours / l).min(1.0) * 100.0)
        .unwrap_or(0.0);

    rsx! {
        PageHead { title: app.t("worktime.title"), subtitle: app.t("worktime.subtitle"),
            button { class: "btn", onclick: move |_| { form_error.set(false); draft.set(Some(Draft::new(today))) },
                Icon { name: "plus" }
                {app.t("worktime.add")}
            }
            button { class: "btn primary", onclick: export,
                Icon { name: "download" }
                {app.t("worktime.export")}
            }
        }
        p { class: "muted wt-privacy",
            Icon { name: "lock" }
            " "
            {app.t("worktime.privacy")}
        }

        Card { class: "wt-timer",
            div { class: if run.is_some() { "wt-clock live" } else { "wt-clock" }, "{clock(elapsed)}" }
            if let Some(r) = run.clone() {
                p { class: "muted wt-since",
                    {app.ta("worktime.running", &[("time", r.start.format("%H:%M").to_string())])}
                    if r.class_id.is_some() {
                        " · {class_name(app, &r.class_id)}"
                    }
                }
            } else {
                p { class: "muted wt-since", {app.t("worktime.idle")} }
            }
            div { class: "chips wt-chips",
                for c in Category::ALL {
                    button {
                        key: "{c.id()}",
                        class: if active_cat == c { "chip on" } else { "chip" },
                        onclick: move |_| {
                            cat.set(c);
                            if core::running(&app.data.read()).is_some() {
                                app.mutate(|d| {
                                    if let Some(s) = d.worktime.sessions.iter_mut().find(|s| s.is_running()) {
                                        s.category = c;
                                    }
                                });
                            }
                        },
                        {app.t(&c.key())}
                    }
                }
            }
            div { class: "wt-controls",
                if run.is_none() {
                    Select {
                        value: class_sel(),
                        placeholder: app.t("worktime.no_class"),
                        options: class_opts.clone(),
                        onchange: move |v| class_sel.set(v),
                    }
                }
                if run.is_some() {
                    button {
                        class: "btn danger wt-big",
                        onclick: move |_| app.mutate(|d| { core::stop(d, platform::now()); }),
                        Icon { name: "stop" }
                        {app.t("worktime.stop")}
                    }
                } else {
                    button {
                        class: "btn primary wt-big",
                        onclick: move |_| {
                            let class = Some(class_sel()).filter(|c| !c.is_empty());
                            app.mutate(|d| { core::start(d, platform::now(), cat(), class); });
                        },
                        Icon { name: "play" }
                        {app.t("worktime.start")}
                    }
                }
            }
        }

        if let Some(dr) = draft() {
            DraftForm {
                draft: dr,
                class_opts: class_opts.clone(),
                error: form_error(),
                on_change: move |d| draft.set(Some(d)),
                on_close: move |_| { form_error.set(false); draft.set(None) },
                on_invalid: move |_| form_error.set(true),
            }
        }

        Card { title: app.t("worktime.this_week"),
            div { class: "stats-row",
                div { class: "stat",
                    span { class: "stat-value", {hm(app, week.grand_total())} }
                    span { class: "stat-label", {app.t("worktime.week_total")} }
                }
                div { class: "stat",
                    span { class: "stat-value", {hm(app, week.total)} }
                    span { class: "stat-label", {app.t("worktime.out_of_class")} }
                }
                div { class: "stat",
                    span { class: "stat-value", {hm(app, week.teaching)} }
                    span { class: "stat-label", {app.t("worktime.teaching")} }
                }
            }
            p { class: "muted wt-help", {app.t("worktime.teaching_help")} }
            div { class: "stats-row",
                {indicator(app, "clock", "worktime.evenings", "worktime.evenings_help", week.evening)}
                {indicator(app, "calendar", "worktime.weekends", "worktime.weekends_help", week.weekend)}
                {indicator(app, "sun", "worktime.holidays", "worktime.holidays_help", week.holiday)}
            }

            h3 { class: "wt-sub", {app.t("worktime.limit")} }
            div { class: if over { "wt-limit over" } else { "wt-limit" },
                if limit.is_some() {
                    div { class: "meter",
                        div {
                            class: if over { "meter-fill mid" } else { "meter-fill" },
                            style: "width: {limit_ratio}%",
                        }
                    }
                }
                p { class: if over { "wt-gentle" } else { "muted" }, "{limit_text}" }
                label { class: "field wt-limit-field",
                    span { {app.t("worktime.limit_label")} }
                    input {
                        r#type: "number",
                        min: "0",
                        max: "100",
                        step: "0.5",
                        inputmode: "decimal",
                        value: limit.map(|l| l.to_string()).unwrap_or_default(),
                        onchange: move |ev| {
                            let v = ev.value().replace(',', ".").trim().parse::<f64>().ok()
                                .filter(|v| *v > 0.0 && *v <= 100.0);
                            app.mutate(|d| d.worktime.weekly_limit_hours = v);
                        },
                    }
                    small { class: "muted", {app.t("worktime.limit_help")} }
                }
            }

            h3 { class: "wt-sub", {app.t("worktime.by_day")} }
            {legend(app)}
            div { class: "wt-chart",
                for (i, day) in week.days.iter().enumerate() {
                    {
                        let date = day.date.unwrap_or(week.monday);
                        let label = weekday_name(app.lang(), i as u8 + 1).chars().take(3).collect::<String>();
                        stack_column(day.by_category, max_day, label, hm(app, day.total()), date == today)
                    }
                }
            }
        }

        Card { title: app.t("worktime.history"),
            {legend(app)}
            div { class: "wt-chart",
                for w in hist.iter() {
                    {history_column(app, w, max_week, today)}
                }
            }
        }

        Card { title: app.t("worktime.sessions"),
            if sessions.is_empty() {
                p { class: "muted", {app.t("worktime.empty")} }
            }
            for s in sessions {
                {session_row(app, s, now_v, draft, form_error)}
            }
        }
    }
}

fn history_column(app: AppState, w: &WeekSummary, max: u32, today: NaiveDate) -> Element {
    let current = w.monday == core::monday_of(today);
    stack_column(
        w.by_category,
        max,
        w.monday.format("%d/%m").to_string(),
        hm(app, w.total),
        current,
    )
}

fn legend(app: AppState) -> Element {
    rsx! {
        div { class: "wt-legend",
            for c in Category::ALL {
                span { key: "{c.id()}",
                    i { class: "wt-dot wt-c{c.index()}" }
                    {app.t(&c.key())}
                }
            }
        }
    }
}

fn indicator(app: AppState, icon: &str, title: &str, help: &str, minutes: u32) -> Element {
    rsx! {
        div { class: if minutes > 0 { "stat wt-ind has" } else { "stat wt-ind" },
            span { class: "stat-label", Icon { name: icon.to_string() } " " {app.t(title)} }
            span { class: "stat-value", {hm(app, minutes)} }
            span { class: "stat-label", {app.t(help)} }
        }
    }
}

fn session_row(
    app: AppState,
    s: Session,
    now: chrono::NaiveDateTime,
    mut draft: Signal<Option<Draft>>,
    mut form_error: Signal<bool>,
) -> Element {
    let running = s.is_running();
    let edit = Draft::from_session(&s, now);
    let id = s.id.clone();
    let range = format!(
        "{} · {}–{}",
        s.start.format("%d/%m/%Y"),
        s.start.format("%H:%M"),
        if running {
            String::new()
        } else {
            s.end_at(now).format("%H:%M").to_string()
        }
    );
    let class = class_name(app, &s.class_id);
    rsx! {
        div { key: "{s.id}", class: "wt-session",
            div { class: "row-main",
                div { class: "wt-session-main",
                    b { "{range}" }
                    span { class: "chip small wt-cat", i { class: "wt-dot wt-c{s.category.index()}" } {app.t(&s.category.key())} }
                    if running {
                        span { class: "badge ok", {app.t("worktime.running_badge")} }
                    }
                    if !class.is_empty() {
                        span { class: "muted", "{class}" }
                    }
                }
                div { class: "wt-session-end",
                    b { {hm(app, s.minutes(now))} }
                    if !running {
                        button {
                            class: "btn small ghost",
                            onclick: move |_| { form_error.set(false); draft.set(Some(edit.clone())) },
                            Icon { name: "edit" }
                        }
                    }
                    button {
                        class: "btn small ghost danger",
                        onclick: move |_| {
                            let id = id.clone();
                            app.mutate_undoable(app.t("worktime.deleted"), move |d| core::delete(d, &id));
                        },
                        Icon { name: "trash" }
                    }
                }
            }
            if !s.note.trim().is_empty() {
                div { class: "muted wt-note", "{s.note}" }
            }
        }
    }
}

#[component]
fn DraftForm(
    draft: Draft,
    class_opts: Vec<(String, String)>,
    error: bool,
    on_change: EventHandler<Draft>,
    on_close: EventHandler<()>,
    on_invalid: EventHandler<()>,
) -> Element {
    let app = use_app();
    let title = if draft.id.is_some() {
        app.t("worktime.edit_title")
    } else {
        app.t("worktime.add_title")
    };
    let d = draft.clone();
    let save = move |_| {
        let Some((start, end)) = d.range() else {
            on_invalid.call(());
            return;
        };
        let class = Some(d.class_id.clone()).filter(|c| !c.is_empty());
        let (cat, note, id) = (d.category, d.note.trim().to_string(), d.id.clone());
        app.mutate(|data| match id {
            Some(id) => {
                let running = data.worktime.sessions.iter().find(|s| s.id == id).cloned();
                if let Some(mut s) = running {
                    s.start = start;
                    s.end = Some(end);
                    s.category = cat;
                    s.class_id = class;
                    s.note = note;
                    core::update(data, s);
                }
            }
            None => {
                core::add_manual(data, start, end, cat, class, note);
            }
        });
        app.notify(app.t("worktime.saved"));
        on_close.call(());
    };
    rsx! {
        Card { title,
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("worktime.date")} }
                    input {
                        r#type: "date",
                        value: "{draft.date}",
                        oninput: { let d = draft.clone(); move |ev| on_change.call(Draft { date: ev.value(), ..d.clone() }) },
                    }
                }
                label { class: "field",
                    span { {app.t("worktime.from")} }
                    input {
                        r#type: "time",
                        value: "{draft.from}",
                        oninput: { let d = draft.clone(); move |ev| on_change.call(Draft { from: ev.value(), ..d.clone() }) },
                    }
                }
                label { class: "field",
                    span { {app.t("worktime.to")} }
                    input {
                        r#type: "time",
                        value: "{draft.to}",
                        oninput: { let d = draft.clone(); move |ev| on_change.call(Draft { to: ev.value(), ..d.clone() }) },
                    }
                }
                div { class: "field",
                    span { {app.t("worktime.class")} }
                    Select {
                        value: draft.class_id.clone(),
                        placeholder: app.t("worktime.no_class"),
                        options: class_opts,
                        onchange: { let d = draft.clone(); move |v| on_change.call(Draft { class_id: v, ..d.clone() }) },
                    }
                }
            }
            div { class: "field",
                span { {app.t("worktime.category")} }
                div { class: "chips",
                    for c in Category::ALL {
                        button {
                            key: "{c.id()}",
                            class: if draft.category == c { "chip on" } else { "chip" },
                            onclick: { let d = draft.clone(); move |_| on_change.call(Draft { category: c, ..d.clone() }) },
                            {app.t(&c.key())}
                        }
                    }
                }
            }
            label { class: "field",
                span { {app.t("worktime.note")} }
                input {
                    r#type: "text",
                    placeholder: app.t("worktime.note_ph"),
                    value: "{draft.note}",
                    oninput: { let d = draft.clone(); move |ev| on_change.call(Draft { note: ev.value(), ..d.clone() }) },
                }
            }
            if error {
                p { class: "wt-error", {app.t("worktime.invalid_range")} }
            }
            div { class: "row end",
                button { class: "btn ghost", onclick: move |_| on_close.call(()), {app.t("worktime.cancel")} }
                button { class: "btn primary", onclick: save, {app.t("worktime.save")} }
            }
        }
    }
}
