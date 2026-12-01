//! Agenda : vue mois / semaine (cours, événements, évaluations, congés
//! scolaires), export et import iCalendar.

use crate::components::{Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime, Timelike};
use dioxus::prelude::*;
use iteach_core::calendar::{export_ics, import_events, parse_ics, IcsOptions};
use iteach_core::holidays::{
    closure_on, is_school_day_for, next_holiday, school_days_between_for, school_years, Community,
};
use iteach_core::i18n::weekday_name;
use iteach_core::model::{Data, Event, ScheduleSlot};

/// Première heure affichée en vue semaine.
const DAY_START: u32 = 7;
/// Dernière heure (exclue) affichée en vue semaine.
const DAY_END: u32 = 19;
/// Hauteur d'une heure, en pixels.
const HOUR_PX: f64 = 48.0;

fn first_of_month(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Days::new(d.weekday().num_days_from_monday() as u64)
}

fn dmy(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn mins(t: NaiveTime) -> u32 {
    t.hour() * 60 + t.minute()
}

/// Pastille affichée dans une case du mois.
struct Chip {
    text: String,
    class: String,
}

/// Événements touchant le jour `d`.
fn events_on(data: &Data, d: NaiveDate) -> Vec<&Event> {
    let mut v: Vec<&Event> = data
        .events
        .iter()
        .filter(|e| e.start.date() <= d && d <= e.end.date())
        .collect();
    v.sort_by_key(|e| e.start);
    v
}

fn evals_on(data: &Data, d: NaiveDate) -> Vec<&iteach_core::model::Evaluation> {
    data.evaluations.iter().filter(|e| e.date == d).collect()
}

fn tasks_on(data: &Data, d: NaiveDate) -> Vec<&iteach_core::reminders::Task> {
    data.tasks
        .iter()
        .filter(|t| t.due.map(|x| x.date()) == Some(d))
        .collect()
}

fn slots_on(data: &Data, d: NaiveDate) -> Vec<&ScheduleSlot> {
    if !is_school_day_for(data, d, None) {
        return vec![];
    }
    let wd = d.weekday().number_from_monday() as u8;
    let mut v: Vec<&ScheduleSlot> = data.slots.iter().filter(|s| s.weekday == wd).collect();
    v.sort_by_key(|s| s.start);
    v
}

fn chips_on(data: &Data, d: NaiveDate) -> Vec<Chip> {
    let mut chips = Vec::new();
    for e in events_on(data, d) {
        chips.push(Chip {
            text: e.title.clone(),
            class: format!("k-{}", e.kind.id()),
        });
    }
    for e in evals_on(data, d) {
        chips.push(Chip {
            text: format!("📝 {}", e.title),
            class: "k-eval".into(),
        });
    }
    for t in tasks_on(data, d).into_iter().filter(|t| !t.done) {
        chips.push(Chip {
            text: format!("☑ {}", t.title),
            class: "k-task".into(),
        });
    }
    chips
}

fn slot_title(data: &Data, s: &ScheduleSlot, lang: iteach_core::i18n::Lang) -> String {
    let class = s.class_id.as_deref().and_then(|c| data.class(c));
    [
        class.map(|c| c.name.clone()),
        s.subject.as_deref().map(|x| data.subject_name(x, lang)),
        Some(s.label.clone()).filter(|l| !l.is_empty()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

fn slot_color(data: &Data, s: &ScheduleSlot) -> String {
    s.class_id
        .as_deref()
        .and_then(|c| data.class(c))
        .map(|c| c.color.clone())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "#64748b".into())
}

fn slot_place(data: &Data, s: &ScheduleSlot) -> String {
    let school = data
        .slot_place(s)
        .map(|(sc, _)| sc.name.clone())
        .unwrap_or_default();
    [school, s.room.clone()]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Bloc positionné dans une colonne de la vue semaine.
struct Block {
    start: u32,
    end: u32,
    title: String,
    sub: String,
    class: String,
    color: Option<String>,
}

/// Colonne d'un jour : date, bandeau « toute la journée », blocs placés (bloc, piste, pistes).
type WeekColumn = (NaiveDate, Vec<Chip>, Vec<(Block, usize, usize)>);

/// Affecte une piste à chaque bloc : (piste, nombre de pistes du groupe).
fn lanes(items: &[(u32, u32)]) -> Vec<(usize, usize)> {
    fn flush(cluster: &mut Vec<usize>, ends: &mut Vec<u32>, res: &mut [(usize, usize)]) {
        for &i in cluster.iter() {
            res[i].1 = ends.len().max(1);
        }
        cluster.clear();
        ends.clear();
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].0);
    let mut res = vec![(0usize, 1usize); items.len()];
    let mut cluster: Vec<usize> = Vec::new();
    let mut ends: Vec<u32> = Vec::new();
    let mut cluster_end = 0;
    for i in order {
        let (s, e) = items[i];
        if !cluster.is_empty() && s >= cluster_end {
            flush(&mut cluster, &mut ends, &mut res);
            cluster_end = 0;
        }
        let lane = match ends.iter().position(|&le| le <= s) {
            Some(l) => l,
            None => {
                ends.push(0);
                ends.len() - 1
            }
        };
        ends[lane] = e;
        res[i].0 = lane;
        cluster.push(i);
        cluster_end = cluster_end.max(e);
    }
    flush(&mut cluster, &mut ends, &mut res);
    res
}

/// Événement affiché sur toute la journée (bandeau du haut) ?
fn is_all_day(e: &Event) -> bool {
    e.start.date() != e.end.date()
        || (mins(e.start.time()) == 0 && mins(e.end.time()) >= 23 * 60 + 59)
}

fn default_export_end(data: &Data, today: NaiveDate) -> NaiveDate {
    school_years()
        .iter()
        .find(|y| {
            y.community == data.profile.community && y.first_day <= today && today <= y.last_day
        })
        .map(|y| y.last_day)
        .unwrap_or_else(|| today.checked_add_months(Months::new(10)).unwrap_or(today))
}

#[component]
pub fn Agenda() -> Element {
    let app = use_app();
    let today = platform::today();
    let mut week_view = use_signal(|| false);
    let mut cursor = use_signal(move || today);
    let mut selected = use_signal(move || today);

    let community = app.data.read().profile.community;

    let title = if week_view() {
        let a = monday_of(cursor());
        app.ta(
            "agenda.week_of",
            &[("from", dmy(a)), ("to", dmy(a + Days::new(6)))],
        )
    } else {
        format!(
            "{} {}",
            app.t(&format!("agenda.month_{}", cursor().month())),
            cursor().year()
        )
    };

    let mut shift = move |dir: i32| {
        let c = cursor();
        let n = if week_view() {
            if dir < 0 {
                c.checked_sub_days(Days::new(7))
            } else {
                c.checked_add_days(Days::new(7))
            }
        } else {
            let f = first_of_month(c);
            if dir < 0 {
                f.checked_sub_months(Months::new(1))
            } else {
                f.checked_add_months(Months::new(1))
            }
        };
        if let Some(n) = n {
            cursor.set(n);
        }
    };

    rsx! {
        div { class: "agenda",
            PageHead { title: app.t("agenda.title"), subtitle: app.t("agenda.subtitle"),
                div { class: "ag-nav",
                    button { class: "btn small", title: app.t("agenda.prev"), onclick: move |_| shift(-1), "‹" }
                    button {
                        class: "btn small",
                        onclick: move |_| {
                            cursor.set(today);
                            selected.set(today);
                        },
                        {app.t("agenda.today")}
                    }
                    button { class: "btn small", title: app.t("agenda.next"), onclick: move |_| shift(1), "›" }
                }
                div { class: "ag-toggle",
                    button {
                        class: if !week_view() { "btn small primary" } else { "btn small" },
                        onclick: move |_| week_view.set(false),
                        {app.t("agenda.view_month")}
                    }
                    button {
                        class: if week_view() { "btn small primary" } else { "btn small" },
                        onclick: move |_| {
                            cursor.set(selected());
                            week_view.set(true);
                        },
                        {app.t("agenda.view_week")}
                    }
                }
            }

            div { class: "ag-layout",
                div { class: "ag-main",
                    Card { class: "ag-cal",
                        h2 { class: "ag-title", "{title}" }
                        if week_view() {
                            WeekView { cursor: cursor() }
                        } else {
                            MonthView {
                                cursor: cursor(),
                                selected: selected(),
                                onselect: move |d: NaiveDate| selected.set(d),
                            }
                        }
                    }
                    if !week_view() {
                        DayDetail { date: selected() }
                    }
                }
                div { class: "ag-side",
                    NextHolidayCard { today }
                    crate::pages::daysoff::DaysOffCard {}
                    Card { title: app.t("agenda.community"),
                        Select {
                            value: community.id().to_string(),
                            options: Community::ALL
                                .iter()
                                .map(|c| (c.id().to_string(), app.t(&c.key())))
                                .collect::<Vec<_>>(),
                            onchange: move |v: String| {
                                if let Some(c) = Community::from_id(&v) {
                                    app.mutate(|d| d.profile.community = c);
                                }
                            },
                        }
                        p { class: "muted ag-note", {app.t("agenda.community_note")} }
                    }
                    ExportCard { today }
                    ImportCard {}
                }
            }
        }
    }
}

#[component]
fn MonthView(cursor: NaiveDate, selected: NaiveDate, onselect: EventHandler<NaiveDate>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let data = app.data.read();
    let today = platform::today();
    let first = first_of_month(cursor);
    let start = monday_of(first);
    let days: Vec<NaiveDate> = (0..42).map(|i| start + Days::new(i)).collect();

    rsx! {
        div { class: "ag-month",
            for wd in 1..=7u8 {
                div { key: "{wd}", class: if wd >= 6 { "ag-dow weekend" } else { "ag-dow" },
                    {weekday_name(lang, wd).chars().take(3).collect::<String>()}
                }
            }
            for d in days {
                {
                    let chips = chips_on(&data, d);
                    let extra = chips.len().saturating_sub(3);
                    let holiday = closure_on(&data, d);
                    let mut class = String::from("ag-cell");
                    if d.month() != first.month() { class.push_str(" other"); }
                    if d.weekday().number_from_monday() >= 6 { class.push_str(" weekend"); }
                    if d == today { class.push_str(" today"); }
                    if d == selected { class.push_str(" sel"); }
                    if holiday.is_some() { class.push_str(" holiday"); }
                    rsx! {
                        div { key: "{d}", class: "{class}", onclick: move |_| onselect.call(d),
                            span { class: "ag-num", "{d.day()}" }
                            if let Some(p) = holiday {
                                span { class: "ag-hol", title: p.label(lang), {p.label(lang)} }
                            }
                            for (i, c) in chips.iter().take(3).enumerate() {
                                span { key: "{i}", class: "ag-chip {c.class}", title: "{c.text}", "{c.text}" }
                            }
                            if extra > 0 {
                                span { class: "ag-more", {app.ta("agenda.more", &[("count", extra.to_string())])} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn DayDetail(date: NaiveDate) -> Element {
    let app = use_app();
    // `ITEACH_OUTING=1` ouvre le dossier de la sortie du jour (captures d'écran).
    let mut managed = use_signal(move || {
        std::env::var("ITEACH_OUTING").ok().and_then(|_| {
            app.data
                .peek()
                .events
                .iter()
                .find(|e| e.kind == iteach_core::model::EventKind::Outing && e.start.date() == date)
                .map(|e| e.id.clone())
        })
    });
    let lang = app.lang();
    let data = app.data.read();
    let holiday = closure_on(&data, date);
    let slots = slots_on(&data, date);
    let events = events_on(&data, date);
    let evals = evals_on(&data, date);
    let tasks = tasks_on(&data, date);
    let nothing = slots.is_empty() && events.is_empty() && evals.is_empty() && tasks.is_empty();
    let heading = format!(
        "{} {}",
        weekday_name(lang, date.weekday().number_from_monday() as u8),
        dmy(date)
    );

    rsx! {
        Card { title: heading, class: "ag-detail",
            if let Some(p) = &holiday {
                p { class: "ag-banner", "🏖 {p.label(lang)} ({dmy(p.start())} → {dmy(p.end())})" }
            }
            if nothing && holiday.is_none() {
                Empty { text: app.t("planning.nothing") }
            }
            if !slots.is_empty() {
                h3 { {app.t("agenda.lessons")} }
                for s in slots {
                    div { key: "{s.id}", class: "ag-item", style: "--c: {slot_color(&data, s)}",
                        strong { {format!("{} – {}", hm(s.start), hm(s.end))} }
                        span { {slot_title(&data, s, lang)} }
                        small { class: "muted", {slot_place(&data, s)} }
                    }
                }
            }
            if !events.is_empty() {
                h3 { {app.t("agenda.events")} }
                for e in events {
                    div { key: "{e.id}", class: "ag-item k-{e.kind.id()}",
                        strong {
                            if is_all_day(e) { {app.t("agenda.all_day")} } else { {format!("{} – {}", hm(e.start.time()), hm(e.end.time()))} }
                        }
                        span { "{e.title}" }
                        small { class: "muted",
                            {app.t(&e.kind.key())}
                            if !e.place.label.is_empty() { {format!(" · {}", e.place.label)} }
                        }
                        if e.kind == iteach_core::model::EventKind::Outing {
                            {
                                let eid = e.id.clone();
                                let is_open = managed().as_deref() == Some(e.id.as_str());
                                rsx! {
                                    button { class: "btn ghost small",
                                        onclick: move |_| managed.set(if is_open { None } else { Some(eid.clone()) }),
                                        {app.t("outing.manage")}
                                    }
                                }
                            }
                        }
                    }
                    if e.kind == iteach_core::model::EventKind::Outing && managed().as_deref() == Some(e.id.as_str()) {
                        crate::pages::outing::OutingPanel { key: "o{e.id}", event_id: e.id.clone() }
                    }
                }
            }
            if !evals.is_empty() {
                h3 { {app.t("agenda.evaluations")} }
                for e in evals {
                    div { key: "{e.id}", class: "ag-item k-eval",
                        strong { "📝" }
                        span { "{e.title}" }
                        small { class: "muted",
                            {[data.class(&e.class_id).map(|c| c.name.clone()).unwrap_or_default(), data.subject_name(&e.subject, lang)]
                                .into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")}
                        }
                    }
                }
            }
            if !tasks.is_empty() {
                h3 { {app.t("agenda.tasks")} }
                for t in tasks {
                    div { key: "{t.id}", class: if t.done { "ag-item k-task done" } else { "ag-item k-task" },
                        strong { "☑" }
                        span { "{t.title}" }
                        if let Some(due) = t.due {
                            small { class: "muted", {hm(due.time())} }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn WeekView(cursor: NaiveDate) -> Element {
    let app = use_app();
    let lang = app.lang();
    let data = app.data.read();
    let today = platform::today();
    let monday = monday_of(cursor);
    let hours: Vec<u32> = (DAY_START..DAY_END).collect();
    let total_h = (DAY_END - DAY_START) as f64 * HOUR_PX;

    let columns: Vec<WeekColumn> = (0..7u64)
        .map(|i| {
            let d = monday + Days::new(i);
            let mut all_day: Vec<Chip> = Vec::new();
            let mut blocks: Vec<Block> = Vec::new();
            for e in events_on(&data, d) {
                if is_all_day(e) {
                    all_day.push(Chip {
                        text: e.title.clone(),
                        class: format!("k-{}", e.kind.id()),
                    });
                } else {
                    blocks.push(Block {
                        start: mins(e.start.time()),
                        end: mins(e.end.time()),
                        title: e.title.clone(),
                        sub: e.place.label.clone(),
                        class: format!("k-{}", e.kind.id()),
                        color: None,
                    });
                }
            }
            for e in evals_on(&data, d) {
                all_day.push(Chip {
                    text: format!("📝 {}", e.title),
                    class: "k-eval".into(),
                });
            }
            for t in tasks_on(&data, d).into_iter().filter(|t| !t.done) {
                all_day.push(Chip {
                    text: format!("☑ {}", t.title),
                    class: "k-task".into(),
                });
            }
            for s in slots_on(&data, d) {
                blocks.push(Block {
                    start: mins(s.start),
                    end: mins(s.end),
                    title: slot_title(&data, s, lang),
                    sub: slot_place(&data, s),
                    class: "slot".into(),
                    color: Some(slot_color(&data, s)),
                });
            }
            let lo = DAY_START * 60;
            let hi = DAY_END * 60;
            blocks.retain(|b| b.end > lo && b.start < hi);
            let spans: Vec<(u32, u32)> = blocks.iter().map(|b| (b.start, b.end)).collect();
            let ln = lanes(&spans);
            let placed = blocks
                .into_iter()
                .zip(ln)
                .map(|(b, (l, n))| (b, l, n))
                .collect();
            (d, all_day, placed)
        })
        .collect();

    rsx! {
        div { class: "ag-week-scroll",
            div { class: "ag-week",
                div { class: "wk-head",
                    div {}
                    for (d , _ , _) in columns.iter() {
                        div {
                            key: "{d}",
                            class: if *d == today { "wk-dh today" } else if closure_on(&data, *d).is_some() { "wk-dh holiday" } else { "wk-dh" },
                            span { {weekday_name(lang, d.weekday().number_from_monday() as u8).chars().take(3).collect::<String>()} }
                            strong { "{d.day()}" }
                        }
                    }
                }
                div { class: "wk-allday",
                    div { class: "wk-lbl", "" }
                    for (d , chips , _) in columns.iter() {
                        div { key: "{d}", class: if closure_on(&data, *d).is_some() { "wk-ad holiday" } else { "wk-ad" },
                            if let Some(p) = closure_on(&data, *d) {
                                span { class: "ag-hol", title: p.label(lang), {p.label(lang)} }
                            }
                            for (i, c) in chips.iter().enumerate() {
                                span { key: "{i}", class: "ag-chip {c.class}", title: "{c.text}", "{c.text}" }
                            }
                        }
                    }
                }
                div { class: "wk-body",
                    div { class: "wk-hours", style: "height: {total_h}px",
                        for h in hours {
                            span { key: "{h}", style: "top: {(h - DAY_START) as f64 * HOUR_PX}px", "{h}:00" }
                        }
                    }
                    for (d , _ , blocks) in columns.iter() {
                        div {
                            key: "{d}",
                            class: if closure_on(&data, *d).is_some() || d.weekday().number_from_monday() >= 6 { "wk-col dim" } else { "wk-col" },
                            style: "height: {total_h}px",
                            for (i, (b, lane, n)) in blocks.iter().enumerate() {
                                {
                                    let top = (b.start.max(DAY_START * 60) - DAY_START * 60) as f64 / 60.0 * HOUR_PX;
                                    let end = b.end.min(DAY_END * 60);
                                    let h = ((end - b.start.max(DAY_START * 60)) as f64 / 60.0 * HOUR_PX).max(20.0);
                                    let w = 100.0 / *n as f64;
                                    let l = w * *lane as f64;
                                    let color = b.color.clone().map(|c| format!("--c: {c};")).unwrap_or_default();
                                    rsx! {
                                        div {
                                            key: "{i}",
                                            class: "wk-block {b.class}",
                                            style: "top: {top}px; height: {h}px; left: {l}%; width: {w}%; {color}",
                                            title: "{b.title}",
                                            strong { "{b.title}" }
                                            if !b.sub.is_empty() {
                                                small { "{b.sub}" }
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
}

#[component]
fn NextHolidayCard(today: NaiveDate) -> Element {
    let app = use_app();
    let lang = app.lang();
    let community = app.data.read().profile.community;
    let next = next_holiday(community, today);
    rsx! {
        Card { title: app.t("agenda.next_title"),
            match next {
                None => rsx! { p { class: "muted", {app.t("agenda.next_none")} } },
                Some(p) => {
                    let ongoing = p.start <= today;
                    let left = if ongoing {
                        0
                    } else {
                        school_days_between_for(&app.data.read(), today, p.start - Days::new(1))
                    };
                    rsx! {
                        strong { class: "ag-next", {p.label(lang)} }
                        p { class: "muted",
                            {app.ta("agenda.next_range", &[("from", dmy(p.start)), ("to", dmy(p.end))])}
                        }
                        if ongoing {
                            p { class: "badge ok", {app.ta("agenda.next_ongoing", &[("date", dmy(p.end))])} }
                        } else {
                            p { class: "badge", {app.ta("agenda.school_days_left", &[("count", left.to_string())])} }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ExportCard(today: NaiveDate) -> Element {
    let app = use_app();
    let mut from = use_signal(move || today);
    let mut to = use_signal(move || default_export_end(&app.data.peek(), today));
    let mut slots = use_signal(|| true);
    let mut events = use_signal(|| true);
    let mut evals = use_signal(|| true);
    let mut skip = use_signal(|| true);
    let mut alarm = use_signal(String::new);

    let run = move |_| {
        let (a, b) = (from(), to());
        if b < a {
            return app.error(app.t("agenda.export_range_error"));
        }
        let data = app.data.read();
        let skip_dates: Vec<NaiveDate> = if skip() {
            a.iter_days()
                .take_while(|d| *d <= b)
                .filter(|d| closure_on(&data, *d).is_some())
                .collect()
        } else {
            vec![]
        };
        let opts = IcsOptions {
            from: a,
            to: b,
            include_slots: slots(),
            include_events: events(),
            include_evaluations: evals(),
            alarm_minutes: alarm().parse::<u32>().ok(),
            skip_dates,
        };
        let ics = export_ics(&data, &opts, data.profile.lang);
        drop(data);
        let result = app.store.read().write_export("iTeach.ics", ics.as_bytes());
        match result {
            Ok(path) => {
                app.notify(app.ta("agenda.exported", &[("path", path.display().to_string())]));
                if platform::can_open_files() {
                    if let Some(dir) = path.parent() {
                        let _ = platform::open_path(dir);
                    }
                }
            }
            Err(e) => app.error(app.ta("agenda.export_error", &[("error", e.to_string())])),
        }
    };

    let parse = |s: String| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok();

    rsx! {
        Card { title: app.t("agenda.export_title"),
            div { class: "ag-dates",
                label { class: "field",
                    span { {app.t("agenda.export_from")} }
                    input {
                        r#type: "date",
                        value: iso(from()),
                        onchange: move |e| {
                            if let Some(d) = parse(e.value()) {
                                from.set(d);
                            }
                        },
                    }
                }
                label { class: "field",
                    span { {app.t("agenda.export_to")} }
                    input {
                        r#type: "date",
                        value: iso(to()),
                        onchange: move |e| {
                            if let Some(d) = parse(e.value()) {
                                to.set(d);
                            }
                        },
                    }
                }
            }
            div { class: "ag-checks",
                label {
                    input { r#type: "checkbox", checked: slots(), onchange: move |e| slots.set(e.checked()) }
                    " {app.t(\"agenda.export_slots\")}"
                }
                label {
                    input { r#type: "checkbox", checked: events(), onchange: move |e| events.set(e.checked()) }
                    " {app.t(\"agenda.export_events\")}"
                }
                label {
                    input { r#type: "checkbox", checked: evals(), onchange: move |e| evals.set(e.checked()) }
                    " {app.t(\"agenda.export_evals\")}"
                }
                label {
                    input { r#type: "checkbox", checked: skip(), onchange: move |e| skip.set(e.checked()) }
                    " {app.t(\"agenda.export_skip\")}"
                }
            }
            label { class: "field",
                span { {app.t("agenda.export_alarm")} }
                Select {
                    value: alarm(),
                    options: vec![
                        (String::new(), app.t("agenda.alarm_none")),
                        ("10".to_string(), app.ta("agenda.alarm_min", &[("minutes", "10".into())])),
                        ("15".to_string(), app.ta("agenda.alarm_min", &[("minutes", "15".into())])),
                        ("30".to_string(), app.ta("agenda.alarm_min", &[("minutes", "30".into())])),
                    ],
                    onchange: move |v: String| alarm.set(v),
                }
            }
            button { class: "btn primary", onclick: run,
                Icon { name: "download" }
                " {app.t(\"agenda.export_button\")}"
            }
            p { class: "muted ag-note", {app.t("agenda.export_help")} }
        }
    }
}

#[component]
fn ImportCard() -> Element {
    let app: AppState = use_app();
    let on_import = move |files: Vec<crate::components::file_picker::PickedFile>| {
        let Some(file) = files.into_iter().next() else {
            return;
        };
        let bytes = file.bytes;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        match parse_ics(&text) {
            Ok(list) => {
                let mut count = 0;
                app.mutate(|d| count = import_events(d, &list));
                app.notify(app.ta("agenda.imported", &[("count", count.to_string())]));
            }
            Err(e) => app.error(app.ta("agenda.import_error", &[("error", e)])),
        }
    };
    rsx! {
        Card { title: app.t("agenda.import_title"),
            crate::components::file_picker::FilePicker { id: "agenda-ics-picker", accept: ".ics,text/calendar", onfiles: on_import,
                Icon { name: "upload" } {app.t("agenda.import_title")}
            }
            p { class: "muted ag-note", {app.t("agenda.import_help")} }
        }
    }
}
