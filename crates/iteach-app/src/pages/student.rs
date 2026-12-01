//! Fiche élève : moyennes par matière, évolution, conseils personnalisés,
//! remarques et aménagements raisonnables.

use crate::components::{tone, AdviceList, Card, Empty, Icon, LineChart, PageHead, Stat};
use crate::state::{use_app, Page};
use dioxus::prelude::*;
use iteach_core::advice;
use iteach_core::i18n::{fmt_number, fmt_percent};
use iteach_core::model::GradeValue;
use iteach_core::stats::{self, Filter};

#[component]
pub fn StudentPage(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut confirm_delete = use_signal(|| false);
    let data = app.data.read();
    let Some(student) = data.student(&id).cloned() else {
        return rsx! { Empty { text: app.t("common.not_found") } };
    };
    let class = data.class(&student.class_id).cloned();
    let th = data.profile.pass_threshold;
    let f = Filter::default();
    let avg = stats::student_average(&data, &id, &f);
    let class_avg = stats::class_average(&data, &student.class_id, &f);
    let series = stats::student_series(&data, &id, &f);
    let class_series = stats::class_series(&data, &student.class_id, &f);
    let values: Vec<f64> = series.iter().map(|p| p.value).collect();
    let trend = stats::trend(&values);
    let (abs, total) = stats::absences(&data, &id);
    let tips = advice::for_student(&data, &id, &f, lang);
    let subjects: Vec<(String, Option<f64>)> = class
        .as_ref()
        .map(|c| {
            c.subjects
                .iter()
                .map(|s| {
                    (
                        data.subject_name(s, lang),
                        stats::student_average(&data, &id, &Filter::subject(s.clone())),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let evals: Vec<_> = data
        .evaluations_of(&student.class_id)
        .into_iter()
        .cloned()
        .collect();
    let class_id = student.class_id.clone();
    let class_name = class.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let (id1, id2, id3, id4, id5) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());

    rsx! {
        button { class: "btn ghost back", onclick: move |_| app.go(Page::Class(class_id.clone())), Icon { name: "back" } "{class_name}" }
        div { class: "student-head", crate::components::Avatar { name: format!("{} {}", student.first_name, student.last_name), size: 56 } }
        PageHead { title: format!("{} {}", student.first_name, student.last_name), subtitle: data.class_label(&student.class_id) }
        div { class: "stats-row",
            Stat { label: app.t("stats.average"), value: avg.map(|a| fmt_percent(lang, a)).unwrap_or("—".into()), tone: avg.map(|a| tone(a, th)).unwrap_or("").to_string() }
            Stat { label: app.t("stats.class_average"), value: class_avg.map(|a| fmt_percent(lang, a)).unwrap_or("—".into()) }
            Stat {
                label: app.t("stats.trend"),
                value: match trend { Some(t) if t >= 0.02 => app.t("stats.trend_up"), Some(t) if t <= -0.02 => app.t("stats.trend_down"), Some(_) => app.t("stats.trend_flat"), None => "—".into() },
                tone: match trend { Some(t) if t >= 0.02 => "good", Some(t) if t <= -0.02 => "bad", _ => "" }.to_string(),
            }
            Stat { label: app.t("stats.absences"), value: format!("{abs} / {total}") }
        }
        div { class: "two-cols",
            Card { title: app.t("stats.evolution"),
                if series.is_empty() { Empty { text: app.t("stats.no_data") } } else {
                    LineChart {
                        values: values.clone(),
                        labels: series.iter().map(|p| p.label.clone()).collect::<Vec<_>>(),
                        compare: class_series.iter().map(|p| p.value).collect::<Vec<_>>(),
                        threshold: th,
                        lang,
                    }
                    p { class: "legend", span { class: "key main" } {app.t("stats.student")} span { class: "key compare" } {app.t("stats.class_average")} }
                }
            }
            Card { title: app.t("student.by_subject"),
                ul { class: "rows",
                    for (name, a) in subjects {
                        li { key: "{name}",
                            div { class: "row-main",
                                span { "{name}" }
                                if let Some(a) = a { strong { class: tone(a, th), {fmt_percent(lang, a)} } } else { span { class: "muted", "—" } }
                            }
                            if let Some(a) = a { crate::components::Meter { ratio: a, threshold: th } }
                        }
                    }
                }
            }
        }
        Card { title: app.ta("advice.for_student", &[("name", student.first_name.clone())]), class: "advice-card",
            AdviceList { items: tips }
        }
        // Clé = élève : l'état local des cartes est réinitialisé à chaque changement d'élève.
        for sid in std::iter::once(id.clone()) {
            Fragment { key: "{sid}",
                crate::pages::pia::PiaCard { student_id: sid.clone() }
                crate::pages::behaviour::BehaviourCard { student_id: sid.clone() }
                crate::pages::dacce::DacceCard { student_id: sid.clone() }
                crate::pages::messages::MessageComposer { student_id: sid.clone() }
            }
        }
        crate::pages::student_extra::StudentExtras { id: id.clone() }
        div { class: "two-cols",
            Card { title: app.t("student.results"),
                table { class: "table",
                    thead { tr { th { {app.t("evaluation.title")} } th { {app.t("evaluation.date")} } th { class: "num", {app.t("student.score")} } } }
                    tbody {
                        for e in evals.iter().rev() {
                            {
                                let eid = e.id.clone();
                                let cell = match data.grade(&e.id, &id).map(|g| g.value) {
                                    Some(GradeValue::Score(v)) => rsx! { span { class: tone(v / e.max, th), {format!("{}/{}", fmt_number(lang, v, 2), fmt_number(lang, e.max, 2))} } },
                                    Some(GradeValue::Absent) => rsx! { span { class: "badge", {app.t("grade.absent_short")} } },
                                    Some(GradeValue::Excused) => rsx! { span { class: "badge", {app.t("grade.excused_short")} } },
                                    None => rsx! { span { class: "muted", "—" } },
                                };
                                rsx! {
                                    tr { key: "{e.id}", class: "clickable", onclick: move |_| app.go(Page::Grades(Some(eid.clone()))),
                                        td { "{e.title}" br {} small { class: "muted", {data.subject_name(&e.subject, lang)} } }
                                        td { {e.date.format("%d/%m").to_string()} }
                                        td { class: "num", {cell} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Card { title: app.t("student.follow_up"),
                label { class: "field",
                    span { {app.t("student.accommodations")} }
                    textarea {
                        rows: "3",
                        value: "{student.accommodations}",
                        placeholder: app.t("student.accommodations_placeholder"),
                        onchange: move |e| app.mutate(|d| if let Some(s) = d.students.iter_mut().find(|s| s.id == id1) { s.accommodations = e.value() }),
                    }
                }
                label { class: "field",
                    span { {app.t("student.notes")} }
                    textarea {
                        rows: "5",
                        value: "{student.notes}",
                        placeholder: app.t("student.notes_placeholder"),
                        onchange: move |e| app.mutate(|d| if let Some(s) = d.students.iter_mut().find(|s| s.id == id2) { s.notes = e.value() }),
                    }
                }
                div { class: "form-grid",
                    label { class: "field",
                        span { {app.t("student.last_name")} }
                        input { value: "{student.last_name}", onchange: move |e| app.mutate(|d| if let Some(s) = d.students.iter_mut().find(|s| s.id == id3) { s.last_name = e.value() }) }
                    }
                    label { class: "field",
                        span { {app.t("student.first_name")} }
                        input { value: "{student.first_name}", onchange: move |e| app.mutate(|d| if let Some(s) = d.students.iter_mut().find(|s| s.id == id4) { s.first_name = e.value() }) }
                    }
                }
            }
        }
        div { class: "danger-zone",
            if confirm_delete() {
                span { {app.t("student.confirm_delete")} }
                button { class: "btn danger", onclick: move |_| { let cid = app.data.read().student(&id5).map(|s| s.class_id.clone()); app.mutate_undoable(app.t("toast.student_deleted"), |d| d.remove_student(&id5)); app.go(cid.map(Page::Class).unwrap_or(Page::Classes)); }, {app.t("common.confirm")} }
                button { class: "btn ghost", onclick: move |_| confirm_delete.set(false), {app.t("common.cancel")} }
            } else {
                button { class: "btn ghost danger", onclick: move |_| confirm_delete.set(true), Icon { name: "trash" } {app.t("student.delete")} }
            }
        }
    }
}
