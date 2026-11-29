//! Plan de classe (interface) : grille, glisser-déposer, placement automatique.

use crate::components::{Icon, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use dioxus::prelude::*;
use iteach_core::rng::Rng;
use iteach_core::seating::{self as core, PlaceMode, Plans, SeatingPlan as Plan, StudentInfo};
use iteach_core::stats::{self, Filter};
use std::collections::{HashMap, HashSet};

/// Accès partagé aux plans : toute modification est enregistrée aussitôt.
#[derive(Clone, Copy)]
struct Ctx {
    app: AppState,
    plans: Signal<Plans>,
    cid: Signal<String>,
}

impl Ctx {
    fn edit(self, f: impl FnOnce(&mut Plan)) {
        let cid = self.cid.peek().clone();
        let mut plans = self.plans;
        {
            let mut w = plans.write();
            let p = w.entry(cid).or_default();
            f(p);
            p.normalize();
        }
        // Enregistré avec les données (chiffrement, sauvegardes, annulation).
        let plans = self.plans.read().clone();
        self.app.mutate(|d| d.seating = plans);
    }
}

fn short_name(first: &str, last: &str) -> String {
    match last.chars().next() {
        Some(c) => format!("{first} {}.", c.to_uppercase()),
        None => first.to_string(),
    }
}

#[component]
pub fn SeatingPlan(class_id: String) -> Element {
    let app = use_app();
    let plans = use_signal(|| app.data.peek().seating.clone());
    let mut cid = use_signal(String::new);
    if *cid.peek() != class_id {
        cid.set(class_id.clone());
    }
    let ctx = Ctx { app, plans, cid };
    let mut open = use_signal(|| {
        plans
            .peek()
            .get(&class_id)
            .is_some_and(|p| p.seats.iter().any(Option::is_some))
    });
    let mut edit_layout = use_signal(|| false);
    let mut picked = use_signal(|| None::<String>);
    let mut dragging = use_signal(|| None::<String>);
    let mut over = use_signal(|| None::<usize>);
    let mut tray_over = use_signal(|| false);
    let mut pair_a = use_signal(String::new);
    let mut pair_b = use_signal(String::new);

    let plan: Plan = plans.read().get(&class_id).cloned().unwrap_or_default();
    let (infos, names, short): (
        Vec<StudentInfo>,
        HashMap<String, String>,
        HashMap<String, String>,
    ) = {
        let data = app.data.read();
        let students = data.students_of(&class_id);
        let infos = students
            .iter()
            .map(|s| StudentInfo {
                id: s.id.clone(),
                name: s.full_name(),
                average: stats::student_average(&data, &s.id, &Filter::default()),
                needs: s.needs.clone(),
            })
            .collect();
        let names = students
            .iter()
            .map(|s| (s.id.clone(), format!("{} {}", s.first_name, s.last_name)))
            .collect();
        let short = students
            .iter()
            .map(|s| (s.id.clone(), short_name(&s.first_name, &s.last_name)))
            .collect();
        (infos, names, short)
    };
    let class_name = app
        .data
        .read()
        .classes
        .iter()
        .find(|c| c.id == class_id)
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let ids: HashSet<String> = infos.iter().map(|s| s.id.clone()).collect();
    let placed: HashSet<&str> = plan
        .seats
        .iter()
        .flatten()
        .filter(|id| ids.contains(*id))
        .map(String::as_str)
        .collect();
    let unplaced: Vec<&StudentInfo> = infos
        .iter()
        .filter(|s| !placed.contains(s.id.as_str()))
        .collect();
    let bad_pairs = core::violations(&plan, &plan.constraints);
    let bad_ids: HashSet<&str> = bad_pairs
        .iter()
        .flat_map(|(a, b)| [a.as_str(), b.as_str()])
        .collect();
    let needs_of = |id: &str| -> Vec<iteach_core::learning::LearningNeed> {
        infos
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.needs.clone())
            .unwrap_or_default()
    };
    let missing = infos.len().saturating_sub(plan.desks());
    let total = infos.len();
    let (rows, cols) = (plan.rows, plan.cols);
    let compact = cols >= 9;
    let editing = edit_layout();
    let is_open = open();
    let picked_id = picked();
    let picked_front = picked_id
        .as_ref()
        .is_some_and(|id| plan.constraints.front.contains(id));
    let name_opts: Vec<(String, String)> = infos
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();

    // Placement automatique (remplace le plan actuel des places).
    let auto = {
        let infos = infos.clone();
        move |mode: PlaceMode| {
            let infos = infos.clone();
            ctx.edit(move |p| {
                let seed = if mode == PlaceMode::Random {
                    Rng::time_seed()
                } else {
                    0
                };
                p.seats = core::auto_place_with(
                    &infos,
                    p.rows as usize,
                    p.cols as usize,
                    &p.disabled,
                    mode,
                    seed,
                    &p.constraints,
                );
            });
            picked.set(None);
        }
    };
    let print = {
        let (names, class_name, plan) = (names.clone(), class_name.clone(), plan.clone());
        move |_| {
            let title = format!("{} — {}", app.t("seating.title"), class_name);
            let html = core::render_html(&plan, &names, &title, app.lang());
            let file = format!("plan-de-classe-{class_name}-{}.html", platform::today());
            let result = app.store.read().write_export(&file, html.as_bytes());
            match result {
                Ok(path) => {
                    app.notify(app.ta("seating.printed", &[("path", path.display().to_string())]));
                    if let Err(e) = platform::open_path(&path) {
                        app.error(app.ta("seating.print_error", &[("error", e)]));
                    }
                }
                Err(e) => app.error(app.ta("seating.print_error", &[("error", e.to_string())])),
            }
        }
    };

    rsx! {
        section { class: "card seating",
            button {
                class: "seating-toggle",
                "aria-expanded": "{is_open}",
                onclick: move |_| open.set(!is_open),
                Icon { name: "grid" }
                h2 { {app.t("seating.title")} }
                span { class: "muted", {app.ta("seating.summary", &[("placed", placed.len().to_string()), ("total", total.to_string())])} }
                span { class: if is_open { "chev open" } else { "chev" }, Icon { name: "down" } }
            }
            if is_open {
                div { class: "seating-body",
                    if infos.is_empty() {
                        p { class: "muted", {app.t("seating.empty")} }
                    } else {
                        div { class: "seat-bar",
                            span { class: "label", {app.t("seating.rows")} }
                            span { class: "stepper",
                                button { class: "btn small", disabled: rows <= 1, onclick: move |_| ctx.edit(|p| p.resize(rows - 1, cols)), "−" }
                                b { "{rows}" }
                                button { class: "btn small", disabled: rows >= core::MAX_SIDE, onclick: move |_| ctx.edit(|p| p.resize(rows + 1, cols)), "+" }
                            }
                            span { class: "label", {app.t("seating.cols")} }
                            span { class: "stepper",
                                button { class: "btn small", disabled: cols <= 1, onclick: move |_| ctx.edit(|p| p.resize(rows, cols - 1)), "−" }
                                b { "{cols}" }
                                button { class: "btn small", disabled: cols >= core::MAX_SIDE, onclick: move |_| ctx.edit(|p| p.resize(rows, cols + 1)), "+" }
                            }
                            button {
                                class: if editing { "btn small primary" } else { "btn small" },
                                onclick: move |_| edit_layout.set(!editing),
                                if editing { {app.t("seating.edit_done")} } else { {app.t("seating.edit_layout")} }
                            }
                            button {
                                class: "btn small",
                                onclick: move |_| ctx.edit(|p| p.teacher_front = !p.teacher_front),
                                if plan.teacher_front { {app.t("seating.teacher_top")} } else { {app.t("seating.teacher_bottom")} }
                            }
                        }
                        if editing {
                            p { class: "muted", {app.t("seating.edit_hint")} }
                        }
                        div { class: "seat-bar",
                            span { class: "label", {app.t("seating.auto")} }
                            button { class: "btn small", onclick: { let mut auto = auto.clone(); move |_| auto(PlaceMode::Alphabetical) }, {app.t("seating.mode_alpha")} }
                            button { class: "btn small", onclick: { let mut auto = auto.clone(); move |_| auto(PlaceMode::Mixed) }, {app.t("seating.mode_mixed")} }
                            button { class: "btn small", onclick: { let mut auto = auto.clone(); move |_| auto(PlaceMode::FrontNeeds) }, {app.t("seating.mode_front")} }
                            button { class: "btn small", onclick: { let mut auto = auto.clone(); move |_| auto(PlaceMode::Random) },
                                Icon { name: "shuffle" }
                                {app.t("seating.mode_redraw")}
                            }
                            button {
                                class: "btn small ghost danger",
                                onclick: move |_| { ctx.edit(|p| p.seats.iter_mut().for_each(|s| *s = None)); picked.set(None); },
                                {app.t("seating.clear")}
                            }
                            button { class: "btn small primary", onclick: print,
                                Icon { name: "print" }
                                {app.t("seating.print")}
                            }
                        }
                        p { class: "muted", style: "font-size: 13px; margin: 0 0 10px", {app.t("seating.auto_hint")} }
                        if missing > 0 {
                            p { class: "seat-warn", {app.ta("seating.no_desks", &[("missing", missing.to_string())])} }
                        }
                        if !bad_pairs.is_empty() {
                            p { class: "seat-warn", {app.ta("seating.conflicts", &[("n", bad_pairs.len().to_string())])} }
                        }

                        div { class: "seat-scroll",
                            if plan.teacher_front {
                                div { class: "seat-board", {app.t("seating.board")} }
                            }
                            div {
                                class: if compact { "seat-grid compact" } else { "seat-grid" },
                                style: "grid-template-columns: repeat({cols}, minmax(0, 1fr));",
                                for r in plan.display_rows() {
                                    for c in 0..cols as usize {
                                        {
                                            let i = plan.idx(r, c);
                                            let aisle = plan.disabled[i];
                                            let occupant = plan.seats[i].clone().filter(|id| ids.contains(id));
                                            let bad = occupant.as_deref().is_some_and(|id| bad_ids.contains(id));
                                            let is_picked = occupant.is_some() && occupant == picked_id;
                                            let mut cls = String::from("seat");
                                            if aisle { cls.push_str(" aisle"); }
                                            else if occupant.is_some() { cls.push_str(" filled"); }
                                            else { cls.push_str(" empty"); }
                                            if editing { cls.push_str(" editing"); }
                                            if bad { cls.push_str(" bad"); }
                                            if is_picked { cls.push_str(" picked"); }
                                            if over() == Some(i) && !aisle { cls.push_str(" over"); }
                                            if occupant.is_some() && dragging() == occupant { cls.push_str(" dragging"); }
                                            let label = occupant.as_ref().and_then(|id| short.get(id).cloned()).unwrap_or_default();
                                            let tip = match &occupant {
                                                Some(id) => {
                                                    let mut t = names.get(id).cloned().unwrap_or_default();
                                                    for n in needs_of(id) { t.push_str(&format!("\n• {}", app.t(&n.key()))); }
                                                    if bad { t.push_str(&format!("\n⚠ {}", app.t("seating.separate_violation"))); }
                                                    t
                                                }
                                                None => if aisle { app.t("seating.aisle") } else { app.t("seating.desk") },
                                            };
                                            let needs = occupant.as_deref().map(needs_of).unwrap_or_default();
                                            let drag_id = occupant.clone();
                                            let click_id = occupant.clone();
                                            rsx! {
                                                div {
                                                    key: "{i}",
                                                    class: "{cls}",
                                                    title: "{tip}",
                                                    draggable: occupant.is_some() && !editing,
                                                    ondragstart: move |_| dragging.set(drag_id.clone()),
                                                    ondragend: move |_| { dragging.set(None); over.set(None); },
                                                    ondragover: move |e| { e.prevent_default(); if over() != Some(i) { over.set(Some(i)); } },
                                                    ondragleave: move |_| if over() == Some(i) { over.set(None) },
                                                    ondrop: move |e| {
                                                        e.prevent_default();
                                                        over.set(None);
                                                        if let Some(id) = dragging.take() {
                                                            ctx.edit(|p| p.place(&id, i));
                                                        }
                                                    },
                                                    onclick: move |_| {
                                                        if editing {
                                                            ctx.edit(|p| p.toggle_disabled(i));
                                                        } else if aisle {
                                                        } else if let Some(sel) = picked() {
                                                            if click_id.as_deref() == Some(sel.as_str()) {
                                                                picked.set(None);
                                                            } else {
                                                                ctx.edit(|p| p.place(&sel, i));
                                                                picked.set(None);
                                                            }
                                                        } else if click_id.is_some() {
                                                            picked.set(click_id.clone());
                                                        }
                                                    },
                                                    if occupant.is_some() {
                                                        span { "{label}" }
                                                        if !needs.is_empty() {
                                                            span { class: "seat-badges",
                                                                for n in needs.iter().take(3) {
                                                                    span {
                                                                        key: "{n.id()}",
                                                                        class: if matches!(n, iteach_core::learning::LearningNeed::LowVision | iteach_core::learning::LearningNeed::HearingImpairment | iteach_core::learning::LearningNeed::Adhd) { "nbadge front" } else { "nbadge" },
                                                                        {app.t(&n.key()).chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()}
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
                            if !plan.teacher_front {
                                div { class: "seat-board", style: "margin: 10px auto 0", {app.t("seating.board")} }
                            }
                        }
                        p { class: "muted", style: "font-size: 13px", {app.t("seating.drag_hint")} }

                        if let Some(sel) = picked_id.clone() {
                            div { class: "seat-selbar",
                                b { {app.ta("seating.selected", &[("name", names.get(&sel).cloned().unwrap_or_default())])} }
                                button {
                                    class: "btn small",
                                    onclick: { let sel = sel.clone(); move |_| ctx.edit(|p| p.toggle_front(&sel)) },
                                    if picked_front { {app.t("seating.unset_front")} } else { {app.t("seating.set_front")} }
                                }
                                button {
                                    class: "btn small",
                                    onclick: { let sel = sel.clone(); move |_| { ctx.edit(|p| p.unplace(&sel)); picked.set(None); } },
                                    {app.t("seating.remove")}
                                }
                            }
                        }

                        div { class: "seat-sub", {app.t("seating.unplaced")} }
                        div {
                            class: if tray_over() { "seat-tray over" } else { "seat-tray" },
                            ondragover: move |e| { e.prevent_default(); tray_over.set(true); },
                            ondragleave: move |_| tray_over.set(false),
                            ondrop: move |e| {
                                e.prevent_default();
                                tray_over.set(false);
                                if let Some(id) = dragging.take() { ctx.edit(|p| p.unplace(&id)); }
                            },
                            if unplaced.is_empty() {
                                span { class: "muted", {app.t("seating.unplaced_none")} }
                            }
                            for s in unplaced {
                                {
                                    let id = s.id.clone();
                                    let drag_id = id.clone();
                                    let is_picked = picked_id.as_deref() == Some(s.id.as_str());
                                    let mut tip = names.get(&s.id).cloned().unwrap_or_default();
                                    for n in &s.needs { tip.push_str(&format!("\n• {}", app.t(&n.key()))); }
                                    rsx! {
                                        div {
                                            key: "{s.id}",
                                            class: if is_picked { "seat filled picked" } else { "seat filled" },
                                            title: "{tip}",
                                            draggable: true,
                                            ondragstart: move |_| dragging.set(Some(drag_id.clone())),
                                            ondragend: move |_| dragging.set(None),
                                            onclick: move |_| {
                                                match picked() {
                                                    Some(sel) if sel == id => picked.set(None),
                                                    Some(sel) => {
                                                        // Un élève placé est sélectionné : on lui prend sa place.
                                                        ctx.edit(|p| if let Some(pos) = p.position_of(&sel) { p.place(&id, pos) });
                                                        picked.set(None);
                                                    }
                                                    None => picked.set(Some(id.clone())),
                                                }
                                            },
                                            span { {short.get(&s.id).cloned().unwrap_or_default()} }
                                            if !s.needs.is_empty() {
                                                span { class: "seat-badges",
                                                    for n in s.needs.iter().take(3) {
                                                        span { key: "{n.id()}", class: "nbadge", {app.t(&n.key()).chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()} }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "seat-sub", {app.t("seating.separate")} }
                        p { class: "muted", style: "font-size: 13px; margin: 0 0 8px", {app.t("seating.separate_hint")} }
                        if plan.constraints.separate.is_empty() {
                            p { class: "muted", {app.t("seating.separate_none")} }
                        }
                        div { class: "seat-pairs",
                            for (n, (a, b)) in plan.constraints.separate.clone().into_iter().enumerate() {
                                {
                                    let violated = bad_pairs.contains(&(a.clone(), b.clone()));
                                    let label = format!("{} / {}", names.get(&a).cloned().unwrap_or_default(), names.get(&b).cloned().unwrap_or_default());
                                    rsx! {
                                        div { key: "{n}", class: if violated { "seat-pair bad" } else { "seat-pair" },
                                            span { "{label}" }
                                            button {
                                                class: "btn small ghost",
                                                title: app.t("seating.separate_remove"),
                                                onclick: move |_| ctx.edit(|p| { if n < p.constraints.separate.len() { p.constraints.separate.remove(n); } }),
                                                Icon { name: "trash" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "seat-form",
                            Select { value: pair_a(), options: name_opts.clone(), placeholder: app.t("seating.separate_first"), onchange: move |v: String| pair_a.set(v) }
                            Select { value: pair_b(), options: name_opts.clone(), placeholder: app.t("seating.separate_second"), onchange: move |v: String| pair_b.set(v) }
                            button {
                                class: "btn small",
                                disabled: pair_a().is_empty() || pair_b().is_empty() || pair_a() == pair_b(),
                                onclick: move |_| {
                                    let (a, b) = (pair_a(), pair_b());
                                    ctx.edit(|p| p.add_separate(&a, &b));
                                    pair_a.set(String::new());
                                    pair_b.set(String::new());
                                },
                                Icon { name: "plus" }
                                {app.t("seating.separate_add")}
                            }
                        }
                    }
                }
            }
        }
    }
}
