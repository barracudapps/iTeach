//! Observations de comportement : saisie rapide par étiquette, formulaire
//! détaillé, observations récentes, élèves à suivre et fiche de conseil de
//! classe imprimable. Des faits, jamais des jugements.

use crate::components::{Avatar, Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::{use_app, Page};
use chrono::{Datelike, NaiveDate};
use dioxus::prelude::*;
use iteach_core::attendance;
use iteach_core::behaviour::{self as core, Kind, Observation, Reason};
use iteach_core::bulletin;
use iteach_core::council;

/// Observation en cours de saisie détaillée.
#[derive(Clone, Debug, PartialEq)]
struct Draft {
    /// `None` = nouvelle observation.
    id: Option<String>,
    student_id: String,
    date: String,
    kind: Kind,
    tags: Vec<String>,
    note: String,
    follow_up: String,
    parents_informed: bool,
}

impl Draft {
    fn new(student_id: &str, kind: Kind, today: NaiveDate) -> Draft {
        Draft {
            id: None,
            student_id: student_id.to_string(),
            date: today.format("%Y-%m-%d").to_string(),
            kind,
            tags: vec![],
            note: String::new(),
            follow_up: String::new(),
            parents_informed: false,
        }
    }
    fn of(o: &Observation) -> Draft {
        Draft {
            id: Some(o.id.clone()),
            student_id: o.student_id.clone(),
            date: o.date.format("%Y-%m-%d").to_string(),
            kind: o.kind,
            tags: o.tags.clone(),
            note: o.note.clone(),
            follow_up: o.follow_up.clone(),
            parents_informed: o.parents_informed,
        }
    }
}

fn kind_class(kind: Kind) -> &'static str {
    match kind {
        Kind::Positive => "positive",
        Kind::Concern => "concern",
        Kind::Incident => "incident",
    }
}

fn reason_text(app: &crate::state::AppState, r: Reason) -> String {
    match r {
        Reason::Bullying => app.t("behaviour.reason_bullying"),
        Reason::Repeated(n) => app.ta("behaviour.reason_repeated", &[("n", n.to_string())]),
    }
}

/// Écrit le HTML dans le dossier d'exports puis l'ouvre (comme les bulletins).
fn export_html(app: &crate::state::AppState, name: &str, html: &str) {
    let result = app.store.read().write_export(name, html.as_bytes());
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
}

#[component]
pub fn Behaviour() -> Element {
    let app = use_app();
    let today = platform::today();
    let mut cid = use_signal(String::new);
    let mut quick_kind = use_signal(|| Kind::Positive);
    let mut filter = use_signal(|| Option::<Kind>::None);
    let mut draft = use_signal(|| Option::<Draft>::None);
    let mut period = use_signal(String::new);

    let data = app.data.read();
    if data.classes.is_empty() {
        return rsx! {
            PageHead { title: app.t("behaviour.title"), subtitle: app.t("behaviour.subtitle") }
            Empty { text: app.t("behaviour.no_class") }
        };
    }
    let class_id = if data.class(&cid()).is_some() {
        cid()
    } else {
        data.classes[0].id.clone()
    };
    let class_options: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), data.class_label(&c.id)))
        .collect();
    let kind_now = quick_kind();
    let from30 = today - chrono::Duration::days(core::WINDOW_DAYS - 1);
    let pupils: Vec<(String, String, core::Counts, bool)> = data
        .students_of(&class_id)
        .iter()
        .map(|s| {
            (
                s.id.clone(),
                s.full_name(),
                core::counts(&data, &s.id, from30, today),
                core::needs_attention(&data, &s.id, today),
            )
        })
        .collect();
    let name_of = |id: &str| data.student(id).map(|s| s.full_name()).unwrap_or_default();
    let recent: Vec<Observation> = core::recent(&data, Some(&class_id), filter(), 30)
        .into_iter()
        .cloned()
        .collect();
    let follow: Vec<(String, String, Vec<Reason>)> =
        core::attention_list(&data, Some(&class_id), today)
            .into_iter()
            .map(|(id, r)| (name_of(&id), id, r))
            .collect();
    let mut period_options = vec![(String::new(), app.t("bulletin.whole_year"))];
    period_options.extend(
        bulletin::periods(&data, &class_id)
            .into_iter()
            .map(|p| (p.clone(), p)),
    );
    let period_value = if period_options.iter().any(|(v, _)| *v == period()) {
        period()
    } else {
        String::new()
    };
    let class_label = data.class_label(&class_id);
    let recent_rows: Vec<(Observation, String)> = recent
        .into_iter()
        .map(|o| {
            let n = name_of(&o.student_id);
            (o, n)
        })
        .collect();
    let draft_name = draft()
        .map(|dr| name_of(&dr.student_id))
        .unwrap_or_default();
    drop(data);

    let print_council = {
        let class_id = class_id.clone();
        let period_value = period_value.clone();
        let label = class_label.clone();
        move |_| {
            let data = app.data.read();
            let sheet = council::sheet(
                &data,
                &class_id,
                (!period_value.is_empty()).then_some(period_value.as_str()),
                today,
                app.lang(),
            );
            let y = attendance::school_year_start(today).year();
            let html = council::render_html(
                &sheet,
                &format!("{y}-{}", y + 1),
                &data.profile.display_name,
                app.lang(),
            );
            drop(data);
            let name = format!("{} – {}.html", app.t("council.file"), label);
            export_html(&app, &name, &html);
        }
    };

    rsx! {
        PageHead { title: app.t("behaviour.title"), subtitle: app.t("behaviour.subtitle") }
        Card {
            label { class: "field bh-class",
                span { {app.t("behaviour.class")} }
                Select {
                    value: class_id.clone(),
                    options: class_options,
                    onchange: move |v: String| { cid.set(v); draft.set(None); },
                }
            }
            p { class: "bh-hint", Icon { name: "lightbulb" } " " {app.t("behaviour.hint")} }
        }

        if let Some(dr) = draft() {
            Card { title: app.t("behaviour.detail_title"), class: "bh-form",
                p { class: "muted small", "{draft_name}" }
                div { class: "form-grid",
                    label { class: "field",
                        span { {app.t("behaviour.date")} }
                        input { r#type: "date", value: "{dr.date}", oninput: move |e| { if let Some(d) = draft.write().as_mut() { d.date = e.value(); } } }
                    }
                    div { class: "field",
                        span { {app.t("behaviour.kind_label")} }
                        div { class: "chips",
                            for k in Kind::ALL {
                                button {
                                    key: "{k.id()}",
                                    class: if dr.kind == k { "chip bh-chip {kind_class(k)} on" } else { "chip bh-chip {kind_class(k)}" },
                                    onclick: move |_| {
                                        if let Some(d) = draft.write().as_mut() {
                                            d.kind = k;
                                            d.tags.retain(|t| k.tags().contains(&t.as_str()));
                                        }
                                    },
                                    {app.t(&k.key())}
                                }
                            }
                        }
                    }
                    div { class: "field wide",
                        span { {app.t("behaviour.tags")} }
                        div { class: "chips",
                            for t in dr.kind.tags().iter().copied() {
                                button {
                                    key: "{t}",
                                    class: if dr.tags.iter().any(|x| x == t) { "chip bh-chip {kind_class(dr.kind)} on" } else { "chip bh-chip {kind_class(dr.kind)}" },
                                    onclick: move |_| {
                                        if let Some(d) = draft.write().as_mut() {
                                            if let Some(i) = d.tags.iter().position(|x| x == t) {
                                                d.tags.remove(i);
                                            } else {
                                                d.tags.push(t.to_string());
                                            }
                                        }
                                    },
                                    {app.t(&core::tag_key(t))}
                                }
                            }
                        }
                    }
                    label { class: "field wide",
                        span { {app.t("behaviour.note")} }
                        textarea { rows: "3", value: "{dr.note}", placeholder: app.t("behaviour.note_placeholder"), oninput: move |e| { if let Some(d) = draft.write().as_mut() { d.note = e.value(); } } }
                    }
                    label { class: "field wide",
                        span { {app.t("behaviour.follow_up")} }
                        textarea { rows: "2", value: "{dr.follow_up}", placeholder: app.t("behaviour.follow_up_placeholder"), oninput: move |e| { if let Some(d) = draft.write().as_mut() { d.follow_up = e.value(); } } }
                    }
                }
                label { class: "inline",
                    input { r#type: "checkbox", checked: dr.parents_informed, onchange: move |e| { if let Some(d) = draft.write().as_mut() { d.parents_informed = e.checked(); } } }
                    " {app.t(\"behaviour.parents_informed\")}"
                }
                div { class: "row",
                    button {
                        class: "btn primary",
                        onclick: move |_| {
                            let Some(dr) = draft.peek().clone() else { return };
                            let date = NaiveDate::parse_from_str(&dr.date, "%Y-%m-%d").unwrap_or(today);
                            app.mutate(|d| {
                                let id = match &dr.id {
                                    Some(id) => Some(id.clone()),
                                    None => core::add(d, &dr.student_id, dr.kind, None, date),
                                };
                                if let Some(o) = id.and_then(|id| d.observations.iter_mut().find(|o| o.id == id)) {
                                    o.date = date;
                                    o.kind = dr.kind;
                                    o.tags = dr.tags.clone();
                                    o.note = dr.note.trim().to_string();
                                    o.follow_up = dr.follow_up.trim().to_string();
                                    o.parents_informed = dr.parents_informed;
                                }
                            });
                            draft.set(None);
                        },
                        Icon { name: "check" }
                        {app.t("behaviour.save")}
                    }
                    button { class: "btn ghost", onclick: move |_| draft.set(None), {app.t("behaviour.cancel")} }
                }
            }
        }

        Card { title: app.t("behaviour.quick_title"),
            p { class: "muted small", {app.t("behaviour.quick_hint")} }
            div { class: "chips bh-kinds",
                for k in Kind::ALL {
                    button {
                        key: "{k.id()}",
                        class: if kind_now == k { "chip bh-chip {kind_class(k)} on" } else { "chip bh-chip {kind_class(k)}" },
                        onclick: move |_| quick_kind.set(k),
                        {app.t(&k.key())}
                    }
                }
            }
            ul { class: "bh-grid",
                for (sid, name, c, attention) in pupils {
                    {
                        let sid_open = sid.clone();
                        let sid_detail = sid.clone();
                        let name_for_toast = name.clone();
                        rsx! {
                            li { key: "{sid}", class: if attention { "bh-pupil attention" } else { "bh-pupil" },
                                div { class: "bh-pupil-head",
                                    Avatar { name: name.clone(), size: 32 }
                                    button { class: "bh-name", onclick: move |_| app.go(Page::Student(sid_open.clone())), "{name}" }
                                    span { class: "bh-counts",
                                        span { class: "bh-n positive", title: app.t("behaviour.kind.positive"), "{c.positive}" }
                                        span { class: "bh-n concern", title: app.t("behaviour.kind.concern"), "{c.concern}" }
                                        span { class: "bh-n incident", title: app.t("behaviour.kind.incident"), "{c.incident}" }
                                    }
                                }
                                div { class: "chips",
                                    for t in kind_now.tags().iter().copied() {
                                        {
                                            let sid_tap = sid.clone();
                                            let nm = name_for_toast.clone();
                                            rsx! {
                                                button {
                                                    key: "{t}",
                                                    class: "chip bh-chip {kind_class(kind_now)}",
                                                    onclick: move |_| {
                                                        app.mutate(|d| { core::add(d, &sid_tap, kind_now, Some(t), today); });
                                                        app.notify(app.ta("behaviour.added", &[("name", nm.clone())]));
                                                    },
                                                    {app.t(&core::tag_key(t))}
                                                }
                                            }
                                        }
                                    }
                                    button {
                                        class: "chip small-chip bh-more",
                                        onclick: move |_| draft.set(Some(Draft::new(&sid_detail, kind_now, today))),
                                        {app.t("behaviour.detail")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        div { class: "two-cols",
            Card { title: app.t("behaviour.attention_title"),
                p { class: "muted small", {app.ta("behaviour.attention_help", &[("n", core::ATTENTION_THRESHOLD.to_string()), ("days", core::WINDOW_DAYS.to_string())])} }
                if follow.is_empty() { Empty { text: app.t("behaviour.attention_none") } }
                ul { class: "rows",
                    for (name, sid, reasons) in follow {
                        {
                            let go = sid.clone();
                            rsx! {
                                li { key: "{sid}",
                                    div { class: "row-main",
                                        button { class: "bh-name", onclick: move |_| app.go(Page::Student(go.clone())), "{name}" }
                                    }
                                    for (i, r) in reasons.iter().enumerate() {
                                        span { key: "{i}", class: "pill bad bh-reason", {reason_text(&app, *r)} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Card { title: app.t("behaviour.council_title"),
                p { class: "muted small", {app.t("behaviour.council_hint")} }
                label { class: "field",
                    span { {app.t("behaviour.council_period")} }
                    Select { value: period_value.clone(), options: period_options, onchange: move |v: String| period.set(v) }
                }
                div { class: "row",
                    button { class: "btn primary", onclick: print_council,
                        Icon { name: "print" }
                        {app.t("behaviour.council_print")}
                    }
                }
            }
        }

        Card { title: app.t("behaviour.recent_title"),
            div { class: "chips",
                button { class: if filter().is_none() { "chip on" } else { "chip" }, onclick: move |_| filter.set(None), {app.t("behaviour.filter_all")} }
                for k in Kind::ALL {
                    button {
                        key: "{k.id()}",
                        class: if filter() == Some(k) { "chip bh-chip {kind_class(k)} on" } else { "chip bh-chip {kind_class(k)}" },
                        onclick: move |_| filter.set(Some(k)),
                        {app.t(&k.key())}
                    }
                }
            }
            if recent_rows.is_empty() { Empty { text: app.t("behaviour.empty") } }
            ul { class: "bh-list",
                for (o, name) in recent_rows {
                    ObservationRow { key: "{o.id}", obs: o.clone(), name, on_edit: move |o: Observation| draft.set(Some(Draft::of(&o))) }
                }
            }
        }
    }
}

/// Une observation dans une liste : date, nature, étiquettes, faits et suite.
#[component]
fn ObservationRow(
    obs: Observation,
    #[props(default)] name: String,
    #[props(default)] on_edit: EventHandler<Observation>,
    #[props(default = true)] editable: bool,
) -> Element {
    let app = use_app();
    let id = obs.id.clone();
    let o2 = obs.clone();
    rsx! {
        li { class: "bh-item {kind_class(obs.kind)}",
            div { class: "bh-item-head",
                span { class: "bh-date", {obs.date.format("%d/%m/%Y").to_string()} }
                if !name.is_empty() { strong { "{name}" } }
                span { class: "pill bh-kind {kind_class(obs.kind)}", {app.t(&obs.kind.key())} }
                for t in obs.tags.iter() {
                    span { key: "{t}", class: "chip small", {app.t(&core::tag_key(t))} }
                }
                if obs.parents_informed { span { class: "badge", {app.t("behaviour.parents_short")} } }
            }
            if !obs.note.is_empty() { p { class: "bh-note", "{obs.note}" } }
            if !obs.follow_up.is_empty() { p { class: "bh-follow muted small", "→ {obs.follow_up}" } }
            if editable {
                div { class: "row",
                    button { class: "btn ghost small", onclick: move |_| on_edit.call(o2.clone()), Icon { name: "edit" } {app.t("behaviour.detail")} }
                    button {
                        class: "btn ghost small danger",
                        onclick: move |_| { let id = id.clone(); app.mutate_undoable(app.t("behaviour.deleted"), |d| d.observations.retain(|o| o.id != id)); },
                        Icon { name: "trash" }
                        {app.t("behaviour.delete")}
                    }
                }
            }
        }
    }
}

/// Carte « Observations » de la fiche élève : compteurs et chronologie.
#[component]
pub fn BehaviourCard(student_id: String) -> Element {
    let app = use_app();
    let today = platform::today();
    let data = app.data.read();
    let all: Vec<Observation> = core::of_student(&data, &student_id)
        .into_iter()
        .cloned()
        .collect();
    let from30 = today - chrono::Duration::days(core::WINDOW_DAYS - 1);
    let c30 = core::counts(&data, &student_id, from30, today);
    let total = core::counts(&data, &student_id, NaiveDate::MIN, NaiveDate::MAX);
    let reasons = core::attention_reasons(&data, &student_id, today);
    drop(data);
    rsx! {
        Card { title: app.t("behaviour.card_title"), class: "bh-card",
            if !reasons.is_empty() {
                div { class: "bh-reasons",
                    for (i, r) in reasons.iter().enumerate() {
                        span { key: "{i}", class: "pill bad bh-reason", {reason_text(&app, *r)} }
                    }
                }
            }
            div { class: "bh-summary",
                span { class: "muted small", {app.t("behaviour.card_counts")} }
                span { class: "bh-n positive", "{c30.positive}" }
                span { class: "bh-n concern", "{c30.concern}" }
                span { class: "bh-n incident", "{c30.incident}" }
                span { class: "muted small", {app.t("behaviour.card_total")} }
                span { class: "bh-n positive", "{total.positive}" }
                span { class: "bh-n concern", "{total.concern}" }
                span { class: "bh-n incident", "{total.incident}" }
            }
            p { class: "bh-hint small", {app.t("behaviour.hint")} }
            if all.is_empty() { p { class: "muted", {app.t("behaviour.card_none")} } }
            ul { class: "bh-list",
                for o in all.into_iter().take(8) {
                    ObservationRow { key: "{o.id}", obs: o.clone(), editable: false }
                }
            }
            div { class: "row",
                button { class: "btn", onclick: move |_| app.go(Page::Behaviour), Icon { name: "plus" } {app.t("behaviour.act")} }
            }
        }
    }
}
