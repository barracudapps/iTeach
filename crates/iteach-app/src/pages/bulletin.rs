//! Bulletins imprimables : période, options, commentaires modifiables par
//! élève, aperçu et impression (export HTML local ouvert dans le navigateur).

use crate::components::{tone, Card, Empty, Icon, Select};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::bulletin::{self, BulletinOptions};
use iteach_core::i18n::{fmt_number, fmt_percent};
use std::collections::HashMap;

#[component]
pub fn BulletinCard(class_id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut period = use_signal(String::new);
    let mut attendance = use_signal(|| true);
    let mut comment_on = use_signal(|| true);
    let mut class_avg = use_signal(|| true);
    let mut competences = use_signal(|| false);
    let mut signatures = use_signal(|| true);
    let mut note = use_signal(String::new);
    let mut selected = use_signal(String::new);
    // Commentaires modifiés (id élève → texte) : uniquement en local.
    let mut edits = use_signal(HashMap::<String, String>::new);

    let data = app.data.read();
    let students: Vec<(String, String)> = data
        .students_of(&class_id)
        .iter()
        .map(|s| (s.id.clone(), s.full_name()))
        .collect();
    if students.is_empty() {
        return rsx! {
            Card { title: app.t("bulletin.card_title"), Empty { text: app.t("bulletin.no_students") } }
        };
    }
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
    let opts = BulletinOptions {
        period: (!period_value.is_empty()).then(|| period_value.clone()),
        include_attendance: attendance(),
        include_comment: comment_on(),
        include_class_average: class_avg(),
        include_competences: competences(),
        teacher_note: note(),
        show_signatures: signatures(),
    };
    let th = data.profile.pass_threshold;
    let bulletins: Vec<_> = students
        .iter()
        .map(|(id, _)| bulletin::student_bulletin(&data, id, &opts, lang))
        .collect();
    let sel_id = if students.iter().any(|(id, _)| *id == selected()) {
        selected()
    } else {
        students[0].0.clone()
    };
    let preview = bulletins
        .iter()
        .find(|b| b.student_id == sel_id)
        .cloned()
        .expect("élève sélectionné");
    let preview_comment = edits
        .read()
        .get(&sel_id)
        .cloned()
        .unwrap_or_else(|| preview.comment.clone());
    let preview_period = preview
        .period
        .clone()
        .unwrap_or_else(|| app.t("bulletin.whole_year"));
    drop(data);

    // Impression : écrit le HTML dans le dossier d'exports puis l'ouvre.
    let print = {
        let class_id = class_id.clone();
        let opts = opts.clone();
        move |ids: Vec<String>, label: String| {
            let html = bulletin::render_html(
                &app.data.read(),
                &class_id,
                &ids,
                &opts,
                &edits.read(),
                app.lang(),
            );
            let name = format!("{} – {}.html", app.t("bulletin.file"), label);
            let result = app.store.read().write_export(&name, html.as_bytes());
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
    };
    let print_class = {
        let print = print.clone();
        let ids: Vec<String> = students.iter().map(|(i, _)| i.clone()).collect();
        let label = app.data.peek().class_label(&class_id);
        move |_| print(ids.clone(), label.clone())
    };
    let print_one = {
        let print = print.clone();
        let sid = sel_id.clone();
        let label = preview.student_name.clone();
        move |_| print(vec![sid.clone()], label.clone())
    };

    rsx! {
        Card { title: app.t("bulletin.card_title"), class: "bul-card",
            p { class: "muted", {app.t("bulletin.card_hint")} }
            div { class: "bul-opts",
                label { class: "field",
                    span { {app.t("bulletin.period")} }
                    Select {
                        value: period_value.clone(),
                        options: period_options,
                        onchange: move |v: String| period.set(v),
                    }
                }
                div { class: "bul-checks",
                    label { input { r#type: "checkbox", checked: attendance(), onchange: move |e| attendance.set(e.checked()) } " {app.t(\"bulletin.opt_attendance\")}" }
                    label { input { r#type: "checkbox", checked: comment_on(), onchange: move |e| comment_on.set(e.checked()) } " {app.t(\"bulletin.opt_comment\")}" }
                    label { input { r#type: "checkbox", checked: class_avg(), onchange: move |e| class_avg.set(e.checked()) } " {app.t(\"bulletin.opt_class_average\")}" }
                    label { input { r#type: "checkbox", checked: competences(), onchange: move |e| competences.set(e.checked()) } " {app.t(\"bulletin.opt_competences\")}" }
                    label { input { r#type: "checkbox", checked: signatures(), onchange: move |e| signatures.set(e.checked()) } " {app.t(\"bulletin.opt_signatures\")}" }
                }
            }
            label { class: "field",
                span { {app.t("bulletin.note_label")} }
                input { value: "{note}", oninput: move |e| note.set(e.value()) }
            }
            div { class: "row",
                button { class: "btn primary", onclick: print_class,
                    Icon { name: "print" }
                    {app.t("bulletin.print_class")}
                }
            }

            h3 { {app.t("bulletin.pupils")} }
            ul { class: "rows bul-list",
                for b in bulletins.iter() {
                    {
                        let sid = b.student_id.clone();
                        let sid_edit = b.student_id.clone();
                        let generated = b.comment.clone();
                        let current = edits.read().get(&b.student_id).cloned().unwrap_or_else(|| b.comment.clone());
                        let edited = edits.read().contains_key(&b.student_id);
                        let is_sel = b.student_id == sel_id;
                        rsx! {
                            li { key: "{b.student_id}", class: if is_sel { "bul-pupil sel" } else { "bul-pupil" },
                                div { class: "row-main",
                                    button { class: "btn ghost small bul-name", onclick: move |_| selected.set(sid.clone()),
                                        "{b.student_name}"
                                    }
                                    if let Some(o) = b.overall {
                                        span { class: tone(o, th), {fmt_percent(lang, o)} }
                                    } else {
                                        span { class: "muted", "—" }
                                    }
                                }
                                if comment_on() {
                                    textarea {
                                        class: "bul-comment",
                                        rows: "3",
                                        value: "{current}",
                                        oninput: move |e| { edits.write().insert(sid_edit.clone(), e.value()); },
                                    }
                                    if edited {
                                        button {
                                            class: "btn ghost small",
                                            onclick: {
                                                let id = b.student_id.clone();
                                                move |_| { edits.write().remove(&id); }
                                            },
                                            title: "{generated}",
                                            {app.t("bulletin.reset_comment")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            h3 { {app.t("bulletin.preview")} }
            div { class: "bul-preview",
                div { class: "bul-head",
                    if !preview.school_name.is_empty() { div { class: "muted", "{preview.school_name}" } }
                    strong { "{preview.student_name}" }
                    div { class: "muted",
                        "{preview.class_name} · {preview.school_year} · {preview_period}"
                    }
                }
                div { class: "att-table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {app.t("bulletin.subject")} }
                            th { class: "num", {app.t("bulletin.points")} }
                            th { class: "num", {app.t("bulletin.percent")} }
                            if class_avg() { th { class: "num", {app.t("bulletin.class_average")} } }
                            th { class: "num", {app.t("bulletin.evaluations")} }
                        } }
                        tbody {
                            if preview.rows.is_empty() {
                                tr { td { colspan: "5", class: "muted", {app.t("bulletin.no_results")} } }
                            }
                            for r in preview.rows.iter() {
                                tr { key: "{r.subject_id}", class: if r.below { "bul-below" } else { "" },
                                    td { "{r.name}" }
                                    td { class: "num", "{fmt_number(lang, r.points, 1)}/{fmt_number(lang, r.total, 1)}" }
                                    td { class: "num", {fmt_percent(lang, r.ratio)} }
                                    if class_avg() {
                                        td { class: "num", {r.class_average.map(|a| fmt_percent(lang, a)).unwrap_or_else(|| "–".into())} }
                                    }
                                    td { class: "num", "{r.evaluations}" }
                                }
                            }
                        }
                        if let Some(o) = preview.overall {
                            tfoot { tr { class: if preview.overall_below { "bul-below" } else { "" },
                                td { strong { {app.t("bulletin.overall")} } }
                                td {}
                                td { class: "num", strong { {fmt_percent(lang, o)} } }
                                if class_avg() {
                                    td { class: "num", {preview.class_average.map(|a| fmt_percent(lang, a)).unwrap_or_else(|| "–".into())} }
                                }
                                td {}
                            } }
                        }
                    }
                }
                if competences() {
                    if let Some(c) = &preview.strongest {
                        p { class: "bul-line", strong { {app.t("bulletin.strongest")} ": " } "{c.name} ({fmt_percent(lang, c.ratio)})" }
                    }
                    if let Some(c) = &preview.weakest {
                        p { class: "bul-line", strong { {app.t("bulletin.weakest")} ": " } "{c.name} ({fmt_percent(lang, c.ratio)})" }
                    }
                }
                if comment_on() && !preview_comment.trim().is_empty() {
                    div { class: "bul-box",
                        strong { {app.t("bulletin.comment")} }
                        p { "{preview_comment}" }
                    }
                }
                if let Some(a) = &preview.attendance {
                    p { class: "bul-line",
                        strong { {app.t("bulletin.attendance")} ": " }
                        "{app.t(\"bulletin.unjustified\")} {a.unjustified} · {app.t(\"bulletin.justified\")} {a.justified} · {app.t(\"bulletin.lates\")} {a.lates}"
                    }
                }
                if signatures() {
                    div { class: "bul-sign",
                        div { {app.t("bulletin.sign_teacher")} }
                        div { {app.t("bulletin.sign_direction")} }
                        div { {app.t("bulletin.sign_parents")} }
                    }
                }
            }
            div { class: "row",
                button { class: "btn", onclick: print_one,
                    Icon { name: "print" }
                    {app.t("bulletin.print_student")}
                }
            }
        }
    }
}
