//! Grilles critériées : bibliothèque / éditeur et encodage par élève.

use crate::components::{Card, Empty, Icon};
use crate::platform;
use crate::state::{use_app, AppState};
use dioxus::prelude::*;
use iteach_core::i18n::{fmt_number, fmt_percent, parse_number};
use iteach_core::model::{Data, GradeValue};
use iteach_core::rubric::{self as core, Level, Rubric, Step};

fn upd(app: AppState, rid: &str, f: impl FnOnce(&mut Rubric)) {
    app.mutate(|d| {
        if let Some(r) = d.rubrics.iter_mut().find(|r| r.id == rid) {
            f(r);
        }
    });
}

fn export(app: AppState, name: &str, html: String) {
    let result = app.store.read().write_export(name, html.as_bytes());
    match result {
        Ok(path) => {
            app.notify(app.ta("rubric.printed", &[("path", path.display().to_string())]));
            if let Err(e) = platform::open_path(&path) {
                app.error(app.ta("rubric.print_error", &[("error", e)]));
            }
        }
        Err(e) => app.error(app.ta("rubric.print_error", &[("error", e.to_string())])),
    }
}

fn level_class(i: usize, n: usize) -> usize {
    if n <= 1 {
        3
    } else {
        ((i * 3) as f64 / (n - 1) as f64).round() as usize
    }
}

/// Bibliothèque de grilles : création (modèle ou vide), édition, suppression.
#[component]
pub fn RubricEditor() -> Element {
    let app = use_app();
    let mut editing = use_signal(|| None::<String>);
    let data = app.data.read();
    let lang = app.lang();

    if let Some(rid) = editing() {
        if data.rubrics.iter().any(|r| r.id == rid) {
            drop(data);
            return rsx! { RubricForm { id: rid, on_done: move |_| editing.set(None) } };
        }
    }

    let rubrics: Vec<Rubric> = data.rubrics.clone();
    let mut create = move |r: Rubric| {
        let id = r.id.clone();
        app.mutate(|d| d.rubrics.push(r));
        editing.set(Some(id));
    };
    rsx! {
        Card { title: app.t("rubric.library"), class: "rubric-lib",
            div { class: "row", style: "margin-top:0",
                for tid in core::TEMPLATE_IDS {
                    button { key: "{tid}", class: "btn small", onclick: move |_| { if let Some(r) = core::template(tid, lang) { create(r) } },
                        Icon { name: "plus" }
                        {app.t(&format!("rubric.tpl.{tid}.title"))}
                    }
                }
                button { class: "btn small primary", onclick: move |_| { let mut r = core::Rubric::blank(lang); r.title = app.t("rubric.untitled"); create(r) },
                    Icon { name: "plus" }
                    {app.t("rubric.blank")}
                }
            }
            if rubrics.is_empty() {
                Empty { text: app.t("rubric.empty") }
            }
            div { class: "rubric-list",
                for r in rubrics.iter() {
                    {
                        let (rid, rid2) = (r.id.clone(), r.id.clone());
                        let html = core::render_blank(r, lang);
                        let file = format!("{}.html", r.title);
                        rsx! {
                            div { key: "{r.id}", class: "rubric-item",
                                div {
                                    strong { "{r.title}" }
                                    small { class: "muted", {format!(" · {} {} · {}", r.criteria.len(), app.t("rubric.criteria").to_lowercase(), app.ta("rubric.max_points", &[("max", fmt_number(lang, r.max_points(), 2))]))} }
                                }
                                div { class: "row", style: "margin:0",
                                    button { class: "btn small", onclick: move |_| editing.set(Some(rid.clone())), Icon { name: "edit" } {app.t("rubric.edit")} }
                                    button { class: "btn small", title: app.t("rubric.print_blank"), onclick: move |_| export(app, &file, html.clone()), Icon { name: "print" } }
                                    button { class: "btn small", title: app.t("rubric.duplicate"), onclick: move |_| {
                                        app.mutate(|d| if let Some(src) = d.rubrics.iter().find(|r| r.id == rid2).cloned() {
                                            let mut c = src;
                                            c.id = iteach_core::model::new_id();
                                            c.title = format!("{} (2)", c.title);
                                            c.evaluation_ids.clear();
                                            d.rubrics.push(c);
                                        })
                                    }, Icon { name: "plus" } }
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
fn RubricForm(id: String, on_done: EventHandler<()>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut confirm = use_signal(|| false);
    let data = app.data.read();
    let Some(r) = data.rubrics.iter().find(|r| r.id == id).cloned() else {
        return rsx! {};
    };
    drop(data);
    let rid = id.clone();
    let rid_add = id.clone();
    let rid_del = id.clone();
    rsx! {
        Card { title: app.t("rubric.title"), class: "rubric-edit",
            label { class: "field",
                span { class: "label", {app.t("rubric.title_label")} }
                input { value: "{r.title}", onchange: { let rid = rid.clone(); move |e| { let v = e.value(); upd(app, &rid, |r| r.title = v) } } }
            }
            for (ci, c) in r.criteria.iter().enumerate() {
                {
                    let (r1, r2, r3, r4) = (id.clone(), id.clone(), id.clone(), id.clone());
                    let n_levels = c.levels.len();
                    rsx! {
                        div { key: "{ci}", class: "rubric-crit",
                            div { class: "rubric-crit-head",
                                input { class: "grow", placeholder: app.t("rubric.criterion"), "aria-label": app.t("rubric.criterion"), value: "{c.name}",
                                    onchange: move |e| { let v = e.value(); upd(app, &r1, |r| r.criteria[ci].name = v) } }
                                label { class: "rubric-w",
                                    span { class: "muted small", {app.t("rubric.weight")} }
                                    input { inputmode: "decimal", value: "{fmt_number(lang, c.weight, 2)}",
                                        onchange: move |e| if let Some(v) = parse_number(&e.value()).filter(|v| *v >= 0.0) { upd(app, &r2, |r| r.criteria[ci].weight = v) } }
                                }
                                button { class: "btn small ghost danger", title: app.t("rubric.remove_criterion"), "aria-label": app.t("rubric.remove_criterion"),
                                    disabled: r.criteria.len() <= 1,
                                    onclick: move |_| app.mutate(|d| core::remove_criterion(d, &r3, ci)),
                                    Icon { name: "trash" } }
                            }
                            for (li, l) in c.levels.iter().enumerate() {
                                {
                                    let (a, b, d_, e_) = (id.clone(), id.clone(), id.clone(), id.clone());
                                    rsx! {
                                        div { key: "{li}", class: "rubric-level lv{level_class(li, n_levels)}",
                                            input { placeholder: app.t("rubric.level_label"), "aria-label": app.t("rubric.level_label"), value: "{l.label}",
                                                onchange: move |e| { let v = e.value(); upd(app, &a, |r| r.criteria[ci].levels[li].label = v) } }
                                            input { class: "pts", inputmode: "decimal", "aria-label": app.t("rubric.points"), value: "{fmt_number(lang, l.points, 2)}",
                                                onchange: move |e| if let Some(v) = parse_number(&e.value()) { upd(app, &b, |r| r.criteria[ci].levels[li].points = v) } }
                                            input { class: "grow", placeholder: app.t("rubric.descriptor"), "aria-label": app.t("rubric.descriptor"), value: "{l.descriptor}",
                                                onchange: move |e| { let v = e.value(); upd(app, &d_, |r| r.criteria[ci].levels[li].descriptor = v) } }
                                            button { class: "btn small ghost danger", title: app.t("rubric.remove_level"), "aria-label": app.t("rubric.remove_level"),
                                                disabled: n_levels <= 2,
                                                onclick: move |_| app.mutate(|d| core::remove_level(d, &e_, ci, li)),
                                                Icon { name: "trash" } }
                                        }
                                    }
                                }
                            }
                            button { class: "btn small ghost", onclick: move |_| upd(app, &r4, |r| {
                                    let next = r.criteria[ci].levels.last().map(|l| l.points + 1.0).unwrap_or(0.0);
                                    r.criteria[ci].levels.push(Level { label: String::new(), descriptor: String::new(), points: next });
                                }), Icon { name: "plus" } {app.t("rubric.add_level")} }
                        }
                    }
                }
            }
            div { class: "row",
                button { class: "btn small", onclick: move |_| upd(app, &rid_add, |r| r.criteria.push(core::blank_criterion(lang, ""))), Icon { name: "plus" } {app.t("rubric.add_criterion")} }
                span { class: "muted", {app.ta("rubric.max_points", &[("max", fmt_number(lang, r.max_points(), 2))])} }
            }
            div { class: "row end",
                if confirm() {
                    span { {app.t("rubric.confirm_delete")} }
                    button { class: "btn danger", onclick: move |_| { let id = rid_del.clone(); app.mutate(|d| core::remove_rubric(d, &id)); on_done.call(()) }, {app.t("common.confirm")} }
                    button { class: "btn ghost", onclick: move |_| confirm.set(false), {app.t("common.cancel")} }
                } else {
                    button { class: "btn ghost danger", onclick: move |_| confirm.set(true), Icon { name: "trash" } {app.t("rubric.delete")} }
                    button { class: "btn primary", onclick: move |_| on_done.call(()), {app.t("rubric.done")} }
                }
            }
        }
    }
}

fn grade_text(app: AppState, d: &Data, eval: &str, sid: &str, max: f64) -> Option<String> {
    match d.grade(eval, sid).map(|g| g.value) {
        Some(GradeValue::Score(v)) => Some(format!(
            "{} / {}",
            fmt_number(app.lang(), v, 2),
            fmt_number(app.lang(), max, 2)
        )),
        _ => None,
    }
}

/// Encodage d'une évaluation avec une grille critériée.
#[component]
pub fn RubricGrading(evaluation_id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut pick = use_signal(String::new);
    let mut step = use_signal(|| Step::Half);
    let data = app.data.read();
    let Some(eval) = data.evaluation(&evaluation_id).cloned() else {
        return rsx! {};
    };
    let eid = evaluation_id.clone();
    let rubric = data
        .rubrics
        .iter()
        .find(|r| r.evaluation_ids.contains(&eid))
        .cloned();

    let Some(rubric) = rubric else {
        let opts: Vec<(String, String)> = data
            .rubrics
            .iter()
            .map(|r| (r.id.clone(), r.title.clone()))
            .collect();
        let cur = if pick().is_empty() {
            opts.first().map(|o| o.0.clone()).unwrap_or_default()
        } else {
            pick()
        };
        return rsx! {
            Card { title: app.t("rubric.tab_rubric"),
                p { class: "muted", {app.t("rubric.none_attached")} }
                if opts.is_empty() {
                    p { class: "muted", {app.t("rubric.empty")} }
                } else {
                    div { class: "row",
                        crate::components::Select { value: cur.clone(), options: opts, onchange: move |v| pick.set(v) }
                        button { class: "btn primary", onclick: move |_| {
                            let (rid, eid) = (cur.clone(), eid.clone());
                            app.mutate(|d| if let Some(r) = d.rubrics.iter_mut().find(|r| r.id == rid) { r.evaluation_ids.push(eid) });
                        }, {app.t("rubric.attach")} }
                    }
                }
            }
            RubricEditor {}
        };
    };

    let students: Vec<_> = data
        .students_of(&eval.class_id)
        .into_iter()
        .cloned()
        .collect();
    let sids: Vec<String> = students.iter().map(|s| s.id.clone()).collect();
    let stats = core::criterion_stats(&data, &rubric, &eid, &sids);
    let weakest = core::weakest(&stats).map(|w| (w.name.clone(), w.mean_ratio.unwrap_or(0.0)));
    let max = eval.max;
    let rub_max = rubric.max_points();
    let st = step();
    let bank = data.comment_bank.clone();

    let (rid_a, eid_a, rubric_a) = (rubric.id.clone(), eid.clone(), rubric.clone());
    let sids_a = sids.clone();
    let apply_all = move |_| {
        let mut n = 0;
        app.mutate(|d| {
            for sid in &sids_a {
                let ch = core::choices_for(d, &rubric_a, &eid_a, sid);
                if core::apply(d, &rid_a, &eid_a, sid, ch, st).is_some() {
                    n += 1;
                }
            }
        });
        app.notify(app.ta("rubric.applied_all", &[("n", n.to_string())]));
    };
    let (rubric_b, eid_b, sids_b) = (rubric.clone(), eid.clone(), sids.clone());
    let print_filled = {
        let data_snapshot = app.data;
        move |_| {
            let html = core::render_filled(&data_snapshot.read(), &rubric_b, &eid_b, &sids_b, lang);
            export(app, &format!("{}.html", rubric_b.title), html);
        }
    };
    let (rubric_c, rid_detach, eid_detach) = (rubric.clone(), rubric.id.clone(), eid.clone());

    rsx! {
        Card { title: rubric.title.clone(), class: "rubric-grading",
            div { class: "row", style: "margin-top:0",
                span { class: "muted", {app.ta("rubric.max_points", &[("max", fmt_number(lang, rub_max, 2))])} }
                span { class: "label", {app.t("rubric.rounding")} }
                button { class: if st == Step::Half { "chip on" } else { "chip" }, onclick: move |_| step.set(Step::Half), {app.t("rubric.round_half")} }
                button { class: if st == Step::Tenth { "chip on" } else { "chip" }, onclick: move |_| step.set(Step::Tenth), {app.t("rubric.round_tenth")} }
            }
            div { class: "row",
                button { class: "btn small primary", onclick: apply_all, Icon { name: "check" } {app.t("rubric.apply_all")} }
                button { class: "btn small", onclick: move |_| export(app, &format!("{}.html", rubric_c.title), core::render_blank(&rubric_c, lang)), Icon { name: "print" } {app.t("rubric.print_blank")} }
                button { class: "btn small", onclick: print_filled, Icon { name: "print" } {app.t("rubric.print_filled")} }
                button { class: "btn small ghost", onclick: move |_| {
                    let (rid, eid) = (rid_detach.clone(), eid_detach.clone());
                    app.mutate(|d| if let Some(r) = d.rubrics.iter_mut().find(|r| r.id == rid) { r.evaluation_ids.retain(|e| *e != eid) });
                }, {app.t("rubric.detach")} }
            }
        }
        Card { title: app.t("rubric.class_stats"),
            p { class: "muted small", {app.t("rubric.class_stats_hint")} }
            for (ci, s) in stats.iter().enumerate() {
                {
                    let n = s.counts.len();
                    rsx! {
                        div { key: "{ci}", class: "rubric-dist",
                            div { class: "rubric-dist-name", "{s.name}" }
                            div { class: "rubric-bar", role: "img",
                                "aria-label": format!("{}: {}", s.name, s.counts.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("/")),
                                for (li, c) in s.counts.iter().enumerate() {
                                    if *c > 0 {
                                        span { key: "{li}", class: "seg lv{level_class(li, n)}", style: "flex-grow:{c}", title: "{rubric.criteria[ci].levels[li].label}", "{c}" }
                                    }
                                }
                                if s.unrated > 0 {
                                    span { class: "seg none", style: "flex-grow:{s.unrated}", title: app.t("rubric.unrated"), "{s.unrated}" }
                                }
                            }
                        }
                    }
                }
            }
            if let Some((name, ratio)) = weakest {
                p { class: "rubric-weak", {app.ta("rubric.weakest", &[("name", name), ("pct", fmt_percent(lang, ratio))])} }
            }
        }
        BankManager {}
        if students.is_empty() {
            Empty { text: app.t("rubric.no_students") }
        }
        for s in students.iter() {
            {
                let ch = core::choices_for(&data, &rubric, &eid, &s.id);
                let (done, total) = rubric.progress(&ch);
                let raw = rubric.score_of(&ch);
                let live = raw.map(|r| {
                    let g = rubric.to_grade(&ch, max, st).unwrap_or(0.0);
                    format!("{} → {}", app.ta("rubric.raw_score", &[("score", fmt_number(lang, r, 2)), ("max", fmt_number(lang, rub_max, 2))]), app.ta("rubric.live_score", &[("score", fmt_number(lang, g, 2)), ("max", fmt_number(lang, max, 2))]))
                });
                let saved = grade_text(app, &data, &eid, &s.id, max);
                let feedback = rubric.feedback(&ch, lang);
                let name = s.full_name();
                let sid = s.id.clone();
                let comment = data.grade(&eid, &s.id).map(|g| g.comment.clone()).unwrap_or_default();
                let (eid_t, sid_t, eid_c, sid_c) = (eid.clone(), sid.clone(), eid.clone(), sid.clone());
                let (comment_g, comment_len) = (comment.clone(), comment.trim().len());
                let (bank_c, rubric_c2, ch_c) = (bank.clone(), rubric.clone(), ch.clone());
                let (rid1, eid1, sid1, rid2, eid2, sid2, rid3, eid3, sid3) = (rubric.id.clone(), eid.clone(), sid.clone(), rubric.id.clone(), eid.clone(), sid.clone(), rubric.id.clone(), eid.clone(), sid.clone());
                let (ch_apply, fb) = (ch.clone(), feedback.clone());
                rsx! {
                    details { key: "{s.id}", class: "rubric-student",
                        summary {
                            strong { "{name}" }
                            span { class: "muted", {app.ta("rubric.progress", &[("done", done.to_string()), ("total", total.to_string())])} }
                            if let Some(t) = &saved { span { class: "pill good", "{t}" } }
                        }
                        for (ci, c) in rubric.criteria.iter().enumerate() {
                            {
                                let n = c.levels.len();
                                rsx! {
                                    div { key: "{ci}", class: "rubric-row",
                                        div { class: "rubric-crit-name", "{c.name}" }
                                        div { class: "rubric-levels", role: "radiogroup", "aria-label": "{c.name}",
                                            for (li, l) in c.levels.iter().enumerate() {
                                                {
                                                    let on = ch.get(ci).copied().flatten() == Some(li);
                                                    let (rid, eid, sid, ch) = (rid1.clone(), eid1.clone(), sid1.clone(), ch.clone());
                                                    rsx! {
                                                        button { key: "{li}", role: "radio", "aria-checked": "{on}",
                                                            class: if on { "lvl on lv{level_class(li, n)}" } else { "lvl lv{level_class(li, n)}" },
                                                            title: "{l.descriptor}",
                                                            onclick: move |_| {
                                                                let mut ch = ch.clone();
                                                                ch[ci] = if on { None } else { Some(li) };
                                                                app.mutate(|d| core::record(d, &rid, &eid, &sid, ch));
                                                            },
                                                            "{l.label}"
                                                            small { {fmt_number(lang, c.weight * l.points, 2)} }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "rubric-bank",
                            span { class: "label", {app.t("rubric.bank.comment_label")} }
                            textarea { rows: "3", value: "{comment}", "aria-label": app.t("rubric.bank.comment_label"),
                                onchange: move |e| {
                                    let v = e.value();
                                    let mut ok = false;
                                    app.mutate(|d| ok = core::set_comment(d, &eid_t, &sid_t, &v));
                                    if !ok { app.error(app.t("rubric.comment_needs_grade")) }
                                } }
                            for (ci, c) in rubric.criteria.iter().enumerate() {
                                if let Some(li) = ch.get(ci).copied().flatten().filter(|l| *l < c.levels.len()) {
                                    {
                                        let tier = core::tier_of(li, c.levels.len());
                                        let sugg = core::suggestions(&bank, &c.name, tier, lang);
                                        let tier_name = app.t(&format!("rubric.bank.tier.{tier}"));
                                        let (cname, eid_s, sid_s, comment_s) = (c.name.clone(), eid.clone(), sid.clone(), comment.clone());
                                        rsx! {
                                            div { key: "{ci}", class: "rubric-sugg",
                                                span { class: "muted small", "{c.name} · {tier_name}" }
                                                for (si, sg) in sugg.into_iter().take(3).enumerate() {
                                                    {
                                                        let (eid_i, sid_i, label) = (eid_s.clone(), sid_s.clone(), sg.text.clone());
                                                        let title = if sg.uses > 0 { app.ta("rubric.bank.uses", &[("n", sg.uses.to_string())]) } else { app.t("rubric.bank.suggest") };
                                                        rsx! {
                                                            button { key: "{si}", class: "chip sugg", title: "{title}",
                                                                onclick: move |_| {
                                                                    let mut ok = false;
                                                                    app.mutate(|d| ok = core::insert_suggestion(d, &eid_i, &sid_i, &sg));
                                                                    if ok { app.notify(app.t("rubric.comment_saved")) } else { app.error(app.t("rubric.comment_needs_grade")) }
                                                                },
                                                                "{label}"
                                                            }
                                                        }
                                                    }
                                                }
                                                button { class: "btn small ghost", title: app.t("rubric.bank.save_level"),
                                                    disabled: comment_s.trim().is_empty(),
                                                    onclick: move |_| {
                                                        app.mutate(|d| { core::bank_add(d, &comment_s, Some(&cname), Some(tier)); });
                                                        app.notify(app.t("rubric.bank.saved"));
                                                    },
                                                    Icon { name: "plus" } {app.t("rubric.bank.save_level")} }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "row", style: "margin:0",
                                button { class: "btn small", disabled: feedback.is_empty(), onclick: move |_| {
                                    let text = core::compose(&bank_c, &rubric_c2, &ch_c, lang);
                                    let ids = core::compose_ids(&bank_c, &rubric_c2, &ch_c, lang);
                                    let mut ok = false;
                                    app.mutate(|d| {
                                        let cur = d.grade(&eid_c, &sid_c).map(|g| g.comment.clone()).unwrap_or_default();
                                        ok = core::set_comment(d, &eid_c, &sid_c, &core::append_comment(&cur, &text));
                                        if ok { for id in &ids { core::bank_use(d, id); } }
                                    });
                                    if ok { app.notify(app.t("rubric.comment_saved")) } else { app.error(app.t("rubric.comment_needs_grade")) }
                                }, {app.t("rubric.bank.compose")} }
                                button { class: "btn small ghost", disabled: comment_len == 0, onclick: move |_| {
                                    app.mutate(|d| { core::bank_add(d, &comment_g, None, None); });
                                    app.notify(app.t("rubric.bank.saved"));
                                }, {app.t("rubric.bank.save_general")} }
                            }
                        }
                        div { class: "rubric-foot",
                            if let Some(l) = &live {
                                strong { class: "rubric-live", "{l}" }
                            } else {
                                span { class: "muted", {app.t("rubric.incomplete")} }
                            }
                            div { class: "row", style: "margin:0",
                                button { class: "btn small primary", disabled: raw.is_none(), onclick: move |_| {
                                    let ch = ch_apply.clone();
                                    app.mutate(|d| { core::apply(d, &rid2, &eid2, &sid2, ch, st); });
                                }, {app.t("rubric.apply")} }
                                button { class: "btn small", disabled: feedback.is_empty(), onclick: move |_| {
                                    let _ = &rid3;
                                    let mut ok = false;
                                    app.mutate(|d| ok = core::set_comment(d, &eid3, &sid3, &fb));
                                    if ok { app.notify(app.t("rubric.comment_saved")) } else { app.error(app.t("rubric.comment_needs_grade")) }
                                }, {app.t("rubric.comment_hint")} }
                            }
                        }
                        if !feedback.is_empty() {
                            p { class: "muted small rubric-fb", "{feedback}" }
                        }
                    }
                }
            }
        }
    }
}

/// Gestion de la banque : modifier, supprimer, voir l'usage.
#[component]
fn BankManager() -> Element {
    let app = use_app();
    let mut bank = app.data.read().comment_bank.clone();
    bank.sort_by_key(|b| std::cmp::Reverse(b.uses));
    rsx! {
        Card { title: app.t("rubric.bank.title"), class: "rubric-bank-mgr",
            p { class: "muted small", {app.t("rubric.bank.hint")} }
            if bank.is_empty() {
                Empty { text: app.t("rubric.bank.empty") }
            }
            for b in bank.into_iter() {
                {
                    let (id1, id2) = (b.id.clone(), b.id.clone());
                    let scope = match (&b.criterion, b.tier) {
                        (Some(c), Some(t)) => format!("{c} · {}", app.t(&format!("rubric.bank.tier.{t}"))),
                        (Some(c), None) => c.clone(),
                        (None, Some(t)) => format!("{} · {}", app.t("rubric.bank.general"), app.t(&format!("rubric.bank.tier.{t}"))),
                        (None, None) => app.t("rubric.bank.general"),
                    };
                    let uses = app.ta("rubric.bank.uses", &[("n", b.uses.to_string())]);
                    rsx! {
                        div { key: "{b.id}", class: "rubric-bank-item",
                            div { class: "muted small", "{scope} · {uses}" }
                            div { class: "row", style: "margin:0",
                                input { class: "grow", value: "{b.text}", "aria-label": app.t("rubric.bank.edit"),
                                    onchange: move |e| { let v = e.value(); app.mutate(|d| core::bank_edit(d, &id1, &v)) } }
                                button { class: "btn small ghost danger", title: app.t("rubric.bank.delete"), "aria-label": app.t("rubric.bank.delete"),
                                    onclick: move |_| app.mutate(|d| core::bank_delete(d, &id2)),
                                    Icon { name: "trash" } }
                            }
                        }
                    }
                }
            }
        }
    }
}
