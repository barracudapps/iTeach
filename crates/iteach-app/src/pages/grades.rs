//! Encodage des points : une grille rapide par évaluation, avec virgule
//! décimale, absences (Abs.) et dispenses / absences justifiées (Disp.).

use crate::components::{tone, Card, Empty, Icon, PageHead, Select, Stat};
use crate::pages::classes::EvaluationForm;
use crate::pages::rubric::{RubricEditor, RubricGrading};
use crate::state::{use_app, Page};
use dioxus::prelude::*;
use iteach_core::i18n::{fmt_number, fmt_percent, parse_number};
use iteach_core::model::GradeValue;
use iteach_core::stats;

#[component]
pub fn Grades(evaluation: Option<String>) -> Element {
    match evaluation {
        Some(id) => rsx! { EncodeGrid { id } },
        None => rsx! { ChooseEvaluation {} },
    }
}

#[component]
fn ChooseEvaluation() -> Element {
    let app = use_app();
    let lang = app.lang();
    let data = app.data.read();
    let mut class_id = use_signal(|| {
        data.classes
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_default()
    });
    let mut creating = use_signal(|| false);
    let mut library = use_signal(|| false);
    let th = data.profile.pass_threshold;
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let evals: Vec<_> = data
        .evaluations_of(&class_id())
        .into_iter()
        .cloned()
        .collect();
    let n_students = data.students_of(&class_id()).len();

    rsx! {
        PageHead { title: app.t("nav.grades"), subtitle: app.t("grades.subtitle"),
            Select { value: class_id(), options: classes.clone(), onchange: move |v| { class_id.set(v); creating.set(false); } }
            button { class: if library() { "btn on" } else { "btn" }, onclick: move |_| library.toggle(), Icon { name: "grid" } {app.t("rubric.title")} }
            button { class: "btn primary", disabled: class_id().is_empty(), onclick: move |_| creating.toggle(), Icon { name: "plus" } {app.t("grades.new_evaluation")} }
        }
        if library() {
            RubricEditor {}
        }
        if classes.is_empty() {
            Empty { text: app.t("classes.empty") }
        }
        if creating() {
            Card { title: app.t("grades.new_evaluation"),
                EvaluationForm { class_id: class_id(), on_done: move |_| creating.set(false) }
            }
        }
        if !class_id().is_empty() && evals.is_empty() && !creating() {
            Empty { text: app.t("grades.no_evaluations"), illustration: "quiz" }
        }
        div { class: "cards",
            for e in evals.iter().rev() {
                {
                    let eid = e.id.clone();
                    let s = stats::evaluation_summary(&data, &e.id);
                    let encoded = data.grades.iter().filter(|g| g.evaluation_id == e.id).count();
                    rsx! {
                        button { key: "{e.id}", class: "class-card", onclick: move |_| app.go(Page::Grades(Some(eid.clone()))),
                            div { class: "class-card-head",
                                strong { "{e.title}" }
                                if let Some(s) = &s { span { class: "pill {tone(s.mean, th)}", {fmt_percent(lang, s.mean)} } }
                            }
                            small { class: "muted", {format!("{} · {} · /{}", e.date.format("%d/%m/%Y"), data.subject_name(&e.subject, lang), fmt_number(lang, e.max, 2))} }
                            span { class: if encoded < n_students { "muted warn" } else { "muted" }, {app.ta("grades.encoded_count", &[("done", encoded.to_string()), ("total", n_students.to_string())])} }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn EncodeGrid(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut confirm_delete = use_signal(|| false);
    // `ITEACH_TAB=rubric` ouvre l'onglet de la grille (captures d'écran).
    let mut rubric_tab = use_signal(|| std::env::var("ITEACH_TAB").is_ok_and(|t| t == "rubric"));
    let data = app.data.read();
    let Some(eval) = data.evaluation(&id).cloned() else {
        return rsx! { Empty { text: app.t("common.not_found") } };
    };
    let th = data.profile.pass_threshold;
    let students: Vec<_> = data
        .students_of(&eval.class_id)
        .into_iter()
        .cloned()
        .collect();
    let summary = stats::evaluation_summary(&data, &id);
    let class_name = data
        .class(&eval.class_id)
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let class_id = eval.class_id.clone();
    let id_del = id.clone();
    let max = eval.max;

    rsx! {
        button { class: "btn ghost back", onclick: move |_| app.go(Page::Class(class_id.clone())), Icon { name: "back" } "{class_name}" }
        PageHead {
            title: eval.title.clone(),
            subtitle: format!("{} · {} · {} · /{}", data.subject_name(&eval.subject, lang), app.t(&eval.kind.key()), eval.date.format("%d/%m/%Y"), fmt_number(lang, eval.max, 2)),
        }
        div { class: "stats-row",
            Stat { label: app.t("stats.average"), value: summary.as_ref().map(|s| format!("{} ({})", fmt_number(lang, s.mean * max, 2), fmt_percent(lang, s.mean))).unwrap_or("—".into()), tone: summary.as_ref().map(|s| tone(s.mean, th)).unwrap_or("").to_string() }
            Stat { label: app.t("stats.median"), value: summary.as_ref().map(|s| fmt_number(lang, s.median * max, 2)).unwrap_or("—".into()) }
            Stat { label: app.t("stats.min_max"), value: summary.as_ref().map(|s| format!("{} – {}", fmt_number(lang, s.min * max, 2), fmt_number(lang, s.max * max, 2))).unwrap_or("—".into()) }
            Stat { label: app.t("stats.success_rate"), value: summary.as_ref().map(|s| fmt_percent(lang, s.success_rate)).unwrap_or("—".into()) }
        }
        div { class: "rubric-tabs",
            button { class: if !rubric_tab() { "chip on" } else { "chip" }, onclick: move |_| rubric_tab.set(false), {app.t("rubric.tab_grades")} }
            button { class: if rubric_tab() { "chip on" } else { "chip" }, onclick: move |_| rubric_tab.set(true), {app.t("rubric.tab_rubric")} }
        }
        if rubric_tab() {
            RubricGrading { evaluation_id: id.clone() }
        } else {
        Card {
            p { class: "muted small", {app.t("grades.help")} }
            table { class: "table encode",
                thead { tr { th { {app.t("student.name")} } th { class: "num", {format!("/ {}", fmt_number(lang, max, 2))} } th {} th { class: "num", "%" } } }
                tbody {
                    for s in students.iter() {
                        {
                            let value = data.grade(&id, &s.id).map(|g| g.value);
                            let text = match value { Some(GradeValue::Score(v)) => fmt_number(lang, v, 2), _ => String::new() };
                            let (e1, e2, e3, s1, s2, s3) = (id.clone(), id.clone(), id.clone(), s.id.clone(), s.id.clone(), s.id.clone());
                            let ratio = match value { Some(GradeValue::Score(v)) if max > 0.0 => Some(v / max), _ => None };
                            rsx! {
                                tr { key: "{s.id}",
                                    td { {s.full_name()} }
                                    td { class: "num",
                                        input {
                                            class: if ratio.is_some_and(|r| r < th) { "score bad" } else { "score" },
                                            inputmode: "decimal",
                                            value: "{text}",
                                            disabled: matches!(value, Some(GradeValue::Absent | GradeValue::Excused)),
                                            onchange: move |e| {
                                                let raw = e.value();
                                                if raw.trim().is_empty() {
                                                    app.mutate(|d| d.set_grade(&e1, &s1, None));
                                                    return;
                                                }
                                                match parse_number(&raw) {
                                                    Some(v) if (0.0..=max).contains(&v) => app.mutate(|d| d.set_grade(&e1, &s1, Some(GradeValue::Score(v)))),
                                                    _ => app.error(app.ta("grades.invalid", &[("max", fmt_number(app.lang(), max, 2))])),
                                                }
                                            },
                                        }
                                    }
                                    td { class: "grade-flags",
                                        button {
                                            class: if value == Some(GradeValue::Absent) { "chip on" } else { "chip" },
                                            title: app.t("grade.absent"),
                                            onclick: move |_| app.mutate(|d| {
                                                let on = d.grade(&e2, &s2).map(|g| g.value) == Some(GradeValue::Absent);
                                                d.set_grade(&e2, &s2, (!on).then_some(GradeValue::Absent));
                                            }),
                                            {app.t("grade.absent_short")}
                                        }
                                        button {
                                            class: if value == Some(GradeValue::Excused) { "chip on" } else { "chip" },
                                            title: app.t("grade.excused"),
                                            onclick: move |_| app.mutate(|d| {
                                                let on = d.grade(&e3, &s3).map(|g| g.value) == Some(GradeValue::Excused);
                                                d.set_grade(&e3, &s3, (!on).then_some(GradeValue::Excused));
                                            }),
                                            {app.t("grade.excused_short")}
                                        }
                                    }
                                    td { class: "num", if let Some(r) = ratio { span { class: tone(r, th), {fmt_percent(lang, r)} } } }
                                }
                            }
                        }
                    }
                }
            }
        }
        }
        div { class: "danger-zone",
            if confirm_delete() {
                span { {app.t("grades.confirm_delete")} }
                button { class: "btn danger", onclick: move |_| { let cid = app.data.read().evaluation(&id_del).map(|e| e.class_id.clone()); app.mutate_undoable(app.t("toast.evaluation_deleted"), |d| d.remove_evaluation(&id_del)); app.go(cid.map(Page::Class).unwrap_or(Page::Grades(None))); }, {app.t("common.confirm")} }
                button { class: "btn ghost", onclick: move |_| confirm_delete.set(false), {app.t("common.cancel")} }
            } else {
                button { class: "btn ghost danger", onclick: move |_| confirm_delete.set(true), Icon { name: "trash" } {app.t("grades.delete_evaluation")} }
            }
        }
    }
}
