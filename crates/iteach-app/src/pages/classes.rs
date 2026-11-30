//! Classes : liste, création, fiche de classe (élèves, évaluations, analyse).

use crate::components::{
    tone, AdviceList, Card, Empty, Histogram, Icon, LineChart, PageHead, Select, Stat, Trend,
};
use crate::platform;
use crate::state::{use_app, Page};
use dioxus::prelude::*;
use iteach_core::advice;
use iteach_core::catalog::catalog;
use iteach_core::export;
use iteach_core::i18n::{fmt_number, fmt_percent, parse_number};
use iteach_core::model::{new_id, Class, EvalKind, Evaluation, Student};
use iteach_core::stats::{self, Filter};

const COLORS: [&str; 8] = [
    "#2563eb", "#db2777", "#059669", "#d97706", "#7c3aed", "#dc2626", "#0891b2", "#4b5563",
];

/// Formulaire de création / modification d'une classe.
#[component]
fn ClassForm(existing: Option<Class>, on_done: EventHandler<()>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let profile = app.data.read().profile.clone();
    let schools: Vec<(String, String)> = app
        .data
        .read()
        .schools
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let init = existing.clone().unwrap_or_else(|| Class {
        id: new_id(),
        name: String::new(),
        school_id: schools.first().map(|s| s.0.clone()),
        group: profile
            .groups
            .first()
            .cloned()
            .unwrap_or_else(|| "primaire".into()),
        year: String::new(),
        subjects: profile.subjects.clone(),
        color: COLORS[app.data.read().classes.len() % COLORS.len()].into(),
    });
    let mut class = use_signal(|| init);
    let is_new = existing.is_none();
    let c = class();
    let groups: Vec<String> = if profile.groups.is_empty() {
        catalog().groups.iter().map(|g| g.id.clone()).collect()
    } else {
        profile.groups.clone()
    };
    let mut all_subjects: Vec<String> = profile.subjects.clone();
    for s in &c.subjects {
        if !all_subjects.contains(s) {
            all_subjects.push(s.clone());
        }
    }

    rsx! {
        Card { title: if is_new { app.t("classes.new") } else { app.t("classes.edit") },
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("class.name")} }
                    input { value: "{c.name}", placeholder: app.t("class.name_placeholder"), oninput: move |e| class.write().name = e.value() }
                }
                label { class: "field",
                    span { {app.t("class.school")} }
                    Select {
                        value: c.school_id.clone().unwrap_or_default(),
                        options: schools.clone(),
                        placeholder: app.t("common.none"),
                        onchange: move |v: String| class.write().school_id = (!v.is_empty()).then_some(v),
                    }
                }
                label { class: "field",
                    span { {app.t("class.group")} }
                    Select {
                        value: c.group.clone(),
                        options: groups.iter().map(|g| (g.clone(), catalog().group_name(g, lang))).collect::<Vec<_>>(),
                        onchange: move |v: String| { let mut w = class.write(); w.group = v; w.year.clear(); },
                    }
                }
                label { class: "field",
                    span { {app.t("class.year")} }
                    Select {
                        value: c.year.clone(),
                        options: catalog().group(&c.group).map(|g| g.years.iter().map(|y| (y.id.clone(), y.name.get(lang).to_string())).collect()).unwrap_or_default(),
                        placeholder: "—".to_string(),
                        onchange: move |v: String| class.write().year = v,
                    }
                }
                div { class: "field wide",
                    span { {app.t("class.subjects")} }
                    div { class: "chips",
                        for s in all_subjects {
                            {
                                let on = c.subjects.contains(&s);
                                let name = app.data.read().subject_name(&s, lang);
                                rsx! {
                                    button {
                                        key: "{s}",
                                        class: if on { "chip on" } else { "chip" },
                                        onclick: move |_| { let mut w = class.write(); if on { w.subjects.retain(|x| x != &s) } else { w.subjects.push(s.clone()) } },
                                        "{name}"
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "field wide",
                    span { {app.t("class.color")} }
                    div { class: "chips",
                        for col in COLORS {
                            button {
                                key: "{col}",
                                class: if c.color == col { "swatch on" } else { "swatch" },
                                style: "background: {col}",
                                onclick: move |_| class.write().color = col.to_string(),
                            }
                        }
                    }
                }
            }
            div { class: "row end",
                button { class: "btn ghost", onclick: move |_| on_done.call(()), {app.t("common.cancel")} }
                button {
                    class: "btn primary",
                    disabled: c.name.trim().is_empty(),
                    onclick: move |_| {
                        let c = class();
                        app.mutate(|d| match d.classes.iter_mut().find(|x| x.id == c.id) {
                            Some(x) => *x = c.clone(),
                            None => d.classes.push(c.clone()),
                        });
                        app.notify(app.t("toast.saved"));
                        on_done.call(());
                    },
                    {app.t("common.save")}
                }
            }
        }
    }
}

#[component]
pub fn Classes() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut creating = use_signal(|| false);
    let data = app.data.read();
    let th = data.profile.pass_threshold;
    rsx! {
        PageHead { title: app.t("nav.classes"), subtitle: app.t("classes.subtitle"),
            button { class: "btn primary", onclick: move |_| creating.set(true), Icon { name: "plus" } {app.t("classes.new")} }
        }
        if creating() {
            ClassForm { existing: None, on_done: move |_| creating.set(false) }
        }
        if data.classes.is_empty() && !creating() {
            Empty { text: app.t("classes.empty"), illustration: "classes" }
        }
        div { class: "cards",
            for c in data.classes.iter() {
                {
                    let cid = c.id.clone();
                    let summary = stats::class_summary(&data, &c.id, &Filter::default());
                    let n = data.students_of(&c.id).len();
                    let school = c.school_id.as_deref().and_then(|s| data.school(s)).map(|s| s.name.clone()).unwrap_or_default();
                    rsx! {
                        button { key: "{c.id}", class: "class-card", style: "--accent: {c.color}", onclick: move |_| app.go(Page::Class(cid.clone())),
                            div { class: "class-card-head",
                                strong { "{c.name}" }
                                if let Some(s) = &summary {
                                    span { class: "pill {tone(s.mean, th)}", {fmt_percent(lang, s.mean)} }
                                }
                            }
                            small { class: "muted", {format!("{} · {}", catalog().group_name(&c.group, lang), school)} }
                            span { class: "muted", {app.ta("classes.n_students", &[("count", n.to_string())])} }
                            div { class: "chips",
                                for s in c.subjects.iter().take(4) {
                                    span { key: "{s}", class: "chip small", {data.subject_name(s, lang)} }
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
pub fn ClassDetail(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut editing = use_signal(|| false);
    let mut subject = use_signal(String::new);
    let mut confirm_delete = use_signal(|| false);
    let mut new_last = use_signal(String::new);
    let mut new_first = use_signal(String::new);
    let mut import_text = use_signal(String::new);
    let mut show_import = use_signal(|| false);
    let mut show_eval_form = use_signal(|| false);

    let data = app.data.read();
    let Some(class) = data.class(&id).cloned() else {
        return rsx! { Empty { text: app.t("common.not_found") } };
    };
    let th = data.profile.pass_threshold;
    let filter = Filter {
        subject: Some(subject()).filter(|v| !v.is_empty()),
        ..Default::default()
    };
    let summary = stats::class_summary(&data, &id, &filter);
    let students = data
        .students_of(&id)
        .into_iter()
        .cloned()
        .collect::<Vec<Student>>();
    let evals: Vec<Evaluation> = data
        .evaluations_of(&id)
        .into_iter()
        .filter(|e| filter.accepts(e))
        .cloned()
        .collect();
    let averages: Vec<f64> = stats::student_averages(&data, &id, &filter)
        .into_iter()
        .map(|(_, a)| a)
        .collect();
    let series = stats::class_series(&data, &id, &filter);
    let tips = advice::for_class(&data, &id, &filter, lang);
    let school = class
        .school_id
        .as_deref()
        .and_then(|s| data.school(s))
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let subtitle = [
        catalog().group_name(&class.group, lang),
        catalog().year_name(&class.group, &class.year, lang),
        school,
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let subject_options: Vec<(String, String)> = class
        .subjects
        .iter()
        .map(|s| (s.clone(), data.subject_name(s, lang)))
        .collect();

    let (id_add, id_imp, id_csv, id_del) = (id.clone(), id.clone(), id.clone(), id.clone());
    let add_student = move |_| {
        let (l, f) = (
            new_last().trim().to_string(),
            new_first().trim().to_string(),
        );
        if l.is_empty() && f.is_empty() {
            return;
        }
        app.mutate(|d| {
            d.students.push(Student {
                id: new_id(),
                class_id: id_add.clone(),
                last_name: l,
                first_name: f,
                notes: String::new(),
                accommodations: String::new(),
                needs: vec![],
            })
        });
        new_last.set(String::new());
        new_first.set(String::new());
    };
    let import = move |_| {
        let list = export::parse_students(&import_text());
        let n = list.len();
        app.mutate(|d| {
            for (l, f) in list {
                d.students.push(Student {
                    id: new_id(),
                    class_id: id_imp.clone(),
                    last_name: l,
                    first_name: f,
                    notes: String::new(),
                    accommodations: String::new(),
                    needs: vec![],
                });
            }
        });
        import_text.set(String::new());
        show_import.set(false);
        app.notify(app.ta("classes.imported", &[("count", n.to_string())]));
    };
    let class_name = class.name.clone();
    let export_csv = move |_| {
        let f = Filter {
            subject: Some(subject()).filter(|v| !v.is_empty()),
            ..Default::default()
        };
        let csv = export::grades_csv(&app.data.read(), &id_csv, &f, app.lang());
        let name = format!("{} – {}.csv", app.t("classes.grades_file"), class_name);
        let result = app.store.read().write_export(&name, csv.as_bytes());
        match result {
            Ok(path) => {
                app.notify(app.ta("toast.exported", &[("path", path.display().to_string())]));
                let _ = platform::open_path(&path);
            }
            Err(e) => app.error(e.to_string()),
        }
    };

    rsx! {
        button { class: "btn ghost back", onclick: move |_| app.go(Page::Classes), Icon { name: "back" } {app.t("nav.classes")} }
        PageHead { title: class.name.clone(), subtitle,
            Select { value: subject(), options: subject_options.clone(), placeholder: app.t("common.all_subjects"), onchange: move |v| subject.set(v) }
            button { class: "btn", onclick: export_csv, Icon { name: "download" } {app.t("classes.export_csv")} }
            button {
                class: "btn",
                onclick: {
                    let cid = id.clone();
                    let cname = class.name.clone();
                    move |_| {
                        let html = iteach_core::reports::class_council_html(&app.data.read(), &cid, app.lang());
                        let result = app.store.read().write_export(&format!("{} – {}.html", app.t("report.council_title"), cname), html.as_bytes());
                        match result {
                            Ok(p) => { if platform::open_path(&p).is_err() { app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])) } }
                            Err(e) => app.error(e.to_string()),
                        }
                    }
                },
                Icon { name: "print" }
                {app.t("extra.council")}
            }
            button { class: "btn", onclick: move |_| app.go(Page::Substitute),
                Icon { name: "share" }
                {app.t("substitute.title")}
            }
            button { class: "btn", onclick: move |_| editing.toggle(), Icon { name: "edit" } {app.t("common.edit")} }
        }
        if editing() {
            ClassForm { existing: Some(class.clone()), on_done: move |_| editing.set(false) }
        }

        div { class: "stats-row",
            Stat { label: app.t("stats.average"), value: summary.as_ref().map(|s| fmt_percent(lang, s.mean)).unwrap_or("—".into()), tone: summary.as_ref().map(|s| tone(s.mean, th)).unwrap_or("").to_string() }
            Stat { label: app.t("stats.median"), value: summary.as_ref().map(|s| fmt_percent(lang, s.median)).unwrap_or("—".into()) }
            Stat { label: app.t("stats.success_rate"), value: summary.as_ref().map(|s| fmt_percent(lang, s.success_rate)).unwrap_or("—".into()) }
            Stat { label: app.t("stats.spread"), value: summary.as_ref().map(|s| fmt_percent(lang, s.std_dev)).unwrap_or("—".into()) }
            Stat { label: app.t("classes.students"), value: students.len().to_string() }
        }

        div { class: "two-cols",
            Card { title: app.t("classes.students"),
                if students.is_empty() {
                    Empty { text: app.t("classes.no_students") }
                } else {
                    table { class: "table",
                        thead { tr { th { {app.t("student.name")} } th { class: "num", {app.t("stats.average")} } th { class: "num", {app.t("stats.trend")} } th { class: "num", {app.t("stats.absences")} } } }
                        tbody {
                            for s in students.iter() {
                                {
                                    let sid = s.id.clone();
                                    let avg = stats::student_average(&data, &s.id, &filter);
                                    let vals: Vec<f64> = stats::student_series(&data, &s.id, &filter).iter().map(|p| p.value).collect();
                                    // Absences aux évaluations + demi-jours injustifiés (présences).
                                    let (abs, _) = stats::absences(&data, &s.id);
                                    let half = iteach_core::attendance::year_counters(&data, &s.id, crate::platform::today()).unjustified;
                                    let abs_title = app.ta("class.absences_detail", &[("evals", abs.to_string()), ("halves", half.to_string())]);
                                    rsx! {
                                        tr { key: "{s.id}", class: "clickable", onclick: move |_| app.go(Page::Student(sid.clone())),
                                            td { span { class: "name-cell", crate::components::Avatar { name: s.full_name(), size: 26 } {s.full_name()} } if !s.accommodations.is_empty() { span { class: "badge", title: "{s.accommodations}", "AR" } } }
                                            td { class: "num", if let Some(a) = avg { span { class: tone(a, th), {fmt_percent(lang, a)} } } else { "—" } }
                                            td { class: "num", Trend { value: stats::trend(&vals) } }
                                            td { class: "num", title: "{abs_title}",
                                                if abs > 0 { "{abs}" }
                                                if half > 0 { span { class: if half >= iteach_core::attendance::REPORT_THRESHOLD { "badge ko" } else { "badge" }, "{half} ½j" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "row",
                    input { placeholder: app.t("student.last_name"), value: "{new_last}", oninput: move |e| new_last.set(e.value()) }
                    input { placeholder: app.t("student.first_name"), value: "{new_first}", oninput: move |e| new_first.set(e.value()) }
                    button { class: "btn", onclick: add_student, Icon { name: "plus" } {app.t("common.add")} }
                    button { class: "btn ghost", onclick: move |_| show_import.toggle(), Icon { name: "upload" } {app.t("classes.import")} }
                }
                if show_import() {
                    p { class: "muted small", {app.t("classes.import_help")} }
                    textarea { rows: "6", value: "{import_text}", placeholder: "DUBOIS;Lucas\nPEETERS;Emma", oninput: move |e| import_text.set(e.value()) }
                    div { class: "row end",
                        span { class: "muted", {app.ta("classes.import_preview", &[("count", export::parse_students(&import_text()).len().to_string())])} }
                        button { class: "btn primary", onclick: import, {app.t("classes.import")} }
                    }
                }
            }

            Card { title: app.t("classes.evaluations"),
                if evals.is_empty() {
                    Empty { text: app.t("grades.no_evaluations") }
                } else {
                    table { class: "table",
                        thead { tr { th { {app.t("evaluation.title")} } th { {app.t("evaluation.date")} } th { class: "num", "/" } th { class: "num", {app.t("stats.average")} } } }
                        tbody {
                            for e in evals.iter().rev() {
                                {
                                    let eid = e.id.clone();
                                    let s = stats::evaluation_summary(&data, &e.id);
                                    rsx! {
                                        tr { key: "{e.id}", class: "clickable", onclick: move |_| app.go(Page::Grades(Some(eid.clone()))),
                                            td { "{e.title}" br {} small { class: "muted", {format!("{} · {}", data.subject_name(&e.subject, lang), app.t(&e.kind.key()))} } }
                                            td { {e.date.format("%d/%m").to_string()} }
                                            td { class: "num", {fmt_number(lang, e.max, 2)} }
                                            td { class: "num", if let Some(s) = s { span { class: tone(s.mean, th), {fmt_percent(lang, s.mean)} } } else { "—" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                button { class: "btn", onclick: move |_| show_eval_form.toggle(), Icon { name: "plus" } {app.t("grades.new_evaluation")} }
                if show_eval_form() {
                    EvaluationForm { class_id: id.clone(), on_done: move |_| show_eval_form.set(false) }
                }
            }
        }

        div { class: "two-cols",
            Card { title: app.t("stats.distribution"),
                if averages.is_empty() { Empty { text: app.t("stats.no_data") } } else {
                    Histogram { bins: stats::distribution(&averages, 10), threshold: th }
                    p { class: "muted small", {app.t("stats.distribution_hint")} }
                }
            }
            Card { title: app.t("stats.evolution"),
                if series.is_empty() { Empty { text: app.t("stats.no_data") } } else {
                    LineChart { values: series.iter().map(|p| p.value).collect::<Vec<_>>(), labels: series.iter().map(|p| p.label.clone()).collect::<Vec<_>>(), threshold: th, lang }
                }
            }
        }
        crate::pages::seating::SeatingPlan { class_id: id.clone() }
        Card { title: app.t("risk.title"), crate::pages::risk::RiskList { class_id: Some(id.clone()), limit: 8 } }
        crate::pages::bulletin::BulletinCard { class_id: id.clone() }

        Card { title: app.t("advice.title"), class: "advice-card",
            AdviceList { items: tips }
        }
        div { class: "danger-zone",
            if confirm_delete() {
                span { {app.t("classes.confirm_delete")} }
                button { class: "btn danger", onclick: move |_| { app.mutate_undoable(app.t("toast.class_deleted"), |d| d.remove_class(&id_del)); app.go(Page::Classes); }, {app.t("common.confirm")} }
                button { class: "btn ghost", onclick: move |_| confirm_delete.set(false), {app.t("common.cancel")} }
            } else {
                button { class: "btn ghost danger", onclick: move |_| confirm_delete.set(true), Icon { name: "trash" } {app.t("classes.delete")} }
            }
        }
    }
}

/// Création rapide d'une évaluation, puis ouverture de l'encodage.
#[component]
pub fn EvaluationForm(class_id: String, on_done: EventHandler<()>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let class = app.data.read().class(&class_id).cloned();
    let subjects: Vec<(String, String)> = class
        .as_ref()
        .map(|c| {
            c.subjects
                .iter()
                .map(|s| (s.clone(), app.data.read().subject_name(s, lang)))
                .collect()
        })
        .unwrap_or_default();
    let mut title = use_signal(String::new);
    let mut subject = use_signal(|| subjects.first().map(|s| s.0.clone()).unwrap_or_default());
    let mut date = use_signal(|| crate::platform::today().format("%Y-%m-%d").to_string());
    let mut kind = use_signal(|| EvalKind::Interro.id().to_string());
    let mut max = use_signal(|| "20".to_string());
    let mut weight = use_signal(|| "1".to_string());
    let mut period = use_signal(String::new);
    let class_id2 = class_id.clone();

    rsx! {
        div { class: "form-grid subform",
            label { class: "field wide",
                span { {app.t("evaluation.title")} }
                input { value: "{title}", placeholder: app.t("evaluation.title_placeholder"), oninput: move |e| title.set(e.value()) }
            }
            label { class: "field",
                span { {app.t("evaluation.subject")} }
                Select { value: subject(), options: subjects.clone(), onchange: move |v| subject.set(v) }
            }
            label { class: "field",
                span { {app.t("evaluation.kind")} }
                Select { value: kind(), options: EvalKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(), onchange: move |v| kind.set(v) }
            }
            label { class: "field",
                span { {app.t("evaluation.date")} }
                input { r#type: "date", value: "{date}", oninput: move |e| date.set(e.value()) }
            }
            label { class: "field",
                span { {app.t("evaluation.max")} }
                input { inputmode: "decimal", value: "{max}", oninput: move |e| max.set(e.value()) }
            }
            label { class: "field",
                span { {app.t("evaluation.weight")} }
                input { inputmode: "decimal", value: "{weight}", oninput: move |e| weight.set(e.value()) }
            }
            label { class: "field",
                span { {app.t("evaluation.period")} }
                input { value: "{period}", placeholder: app.t("evaluation.period_placeholder"), oninput: move |e| period.set(e.value()) }
            }
        }
        div { class: "row end",
            button { class: "btn ghost", onclick: move |_| on_done.call(()), {app.t("common.cancel")} }
            button {
                class: "btn primary",
                onclick: move |_| {
                    let Some(m) = parse_number(&max()).filter(|m| *m > 0.0) else {
                        app.error(app.t("evaluation.invalid_max"));
                        return;
                    };
                    let Ok(d) = chrono::NaiveDate::parse_from_str(&date(), "%Y-%m-%d") else {
                        app.error(app.t("evaluation.invalid_date"));
                        return;
                    };
                    let e = Evaluation {
                        id: new_id(),
                        class_id: class_id2.clone(),
                        subject: subject(),
                        title: if title().trim().is_empty() { app.t(&EvalKind::from_id(&kind()).key()) } else { title().trim().to_string() },
                        date: d,
                        kind: EvalKind::from_id(&kind()),
                        max: m,
                        weight: parse_number(&weight()).filter(|w| *w > 0.0).unwrap_or(1.0),
                        period: period().trim().to_string(),
                    };
                    let eid = e.id.clone();
                    app.mutate(|d| d.evaluations.push(e));
                    on_done.call(());
                    app.go(Page::Grades(Some(eid)));
                },
                {app.t("grades.create_and_encode")}
            }
        }
    }
}
