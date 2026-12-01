//! Générateur de fiches d'exercices, d'interros et de devoirs, avec aperçu
//! imprimable, corrigé, et banque de questions réutilisables.

use crate::components::{Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::generator::{self, Difficulty, ExerciseKind, SectionSpec, SheetKind, SheetSpec};
use iteach_core::i18n::{fmt_number, parse_number};
use iteach_core::model::{new_id, DocKind, Document, Question, QuestionKind};
use iteach_core::rng::Rng;

#[component]
pub fn Generator() -> Element {
    let app = use_app();
    let lang = app.lang();
    let profile = app.data.read().profile.clone();
    let mut spec = use_signal(|| SheetSpec {
        teacher: profile.display_name.clone(),
        seed: Rng::time_seed(),
        ..SheetSpec::default()
    });
    let mut answers = use_signal(|| true);
    let mut class_id = use_signal(String::new);

    let data = app.data.read();
    let s = spec();
    let sheet = generator::generate(&s, &data.questions, lang);
    let html = generator::render_html(&sheet, lang, answers());
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let subjects: Vec<(String, String)> = data
        .profile
        .subjects
        .iter()
        .map(|x| (x.clone(), data.subject_name(x, lang)))
        .collect();
    let exercise_options: Vec<(String, String)> = ExerciseKind::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let difficulty_options: Vec<(String, String)> = Difficulty::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let uses_vocab = s
        .sections
        .iter()
        .any(|x| x.exercise == ExerciseKind::Vocabulary);
    let uses_bank = s
        .sections
        .iter()
        .any(|x| x.exercise == ExerciseKind::QuestionBank);
    let total = sheet.total_points();

    let file_title = move || {
        let s = spec();
        let base = if s.title.trim().is_empty() {
            app.t(&s.kind.key())
        } else {
            s.title.trim().to_string()
        };
        if s.class_label.is_empty() {
            base
        } else {
            format!("{base} – {}", s.class_label)
        }
    };
    let html_save = html.clone();
    let save_doc = move |_| {
        let name = format!("{}.html", file_title());
        let result = app.store.read().import_file(&name, html_save.as_bytes());
        match result {
            Ok(path) => {
                let s = spec();
                let doc = Document {
                    id: new_id(),
                    title: file_title(),
                    kind: if s.kind == SheetKind::Test {
                        DocKind::Test
                    } else {
                        DocKind::Exercises
                    },
                    path: Some(path.display().to_string()),
                    subject: data_subject_id(&app, &s.subject),
                    class_ids: if class_id().is_empty() {
                        vec![]
                    } else {
                        vec![class_id()]
                    },
                    tags: vec![app.t("generator.tag")],
                    created: crate::platform::now(),
                    shares: vec![],
                    adapted_for: vec![],
                };
                app.mutate(|d| d.documents.push(doc));
                app.notify(app.t("generator.saved"));
            }
            Err(e) => app.error(e.to_string()),
        }
    };
    let html_print = html.clone();
    let print = move |_| {
        let name = format!("{}.html", file_title());
        let result = app.store.read().write_export(&name, html_print.as_bytes());
        match result {
            Ok(path) => {
                if platform::open_path(&path).is_err() {
                    app.notify(app.ta("toast.exported", &[("path", path.display().to_string())]));
                } else {
                    app.notify(app.t("generator.print_hint"));
                }
            }
            Err(e) => app.error(e.to_string()),
        }
    };
    let text = generator::render_text(&sheet, lang, answers());

    rsx! {
        PageHead { title: app.t("nav.generator"), subtitle: app.t("generator.subtitle") }
        div { class: "generator",
            div { class: "gen-form",
                crate::pages::scan::ScanCard { spec }
                Card { title: app.t("generator.sheet"),
                    div { class: "form-grid",
                        label { class: "field",
                            span { {app.t("generator.kind")} }
                            Select {
                                value: s.kind.id().to_string(),
                                options: SheetKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(),
                                onchange: move |v: String| spec.write().kind = SheetKind::from_id(&v),
                            }
                        }
                        label { class: "field",
                            span { {app.t("generator.title")} }
                            input { value: "{s.title}", placeholder: app.t(&s.kind.key()), oninput: move |e| spec.write().title = e.value() }
                        }
                        label { class: "field",
                            span { {app.t("class.label")} }
                            Select {
                                value: class_id(),
                                options: classes.clone(),
                                placeholder: app.t("common.none"),
                                onchange: move |v: String| {
                                    class_id.set(v.clone());
                                    let d = app.data.read();
                                    let mut w = spec.write();
                                    match d.class(&v) {
                                        Some(c) => {
                                            w.class_label = c.name.clone();
                                            w.school = c.school_id.as_deref().and_then(|s| d.school(s)).map(|s| s.name.clone()).unwrap_or_default();
                                            if let Some(sub) = c.subjects.first() { w.subject = d.subject_name(sub, app.lang()); }
                                        }
                                        None => { w.class_label.clear(); w.school.clear(); }
                                    }
                                },
                            }
                        }
                        label { class: "field",
                            span { {app.t("evaluation.subject")} }
                            Select {
                                value: subjects.iter().find(|(_, n)| *n == s.subject).map(|x| x.0.clone()).unwrap_or_default(),
                                options: subjects.clone(),
                                placeholder: app.t("common.none"),
                                onchange: move |v: String| { let name = if v.is_empty() { String::new() } else { app.data.read().subject_name(&v, app.lang()) }; spec.write().subject = name; },
                            }
                        }
                    }
                }
                Card { title: app.ta("generator.sections", &[("points", fmt_number(lang, total, 2))]),
                    for (i, sec) in s.sections.iter().enumerate() {
                        div { key: "{i}", class: "section-row",
                            Select { value: sec.exercise.id().to_string(), options: exercise_options.clone(), onchange: move |v: String| spec.write().sections[i].exercise = ExerciseKind::from_id(&v) }
                            Select { value: sec.difficulty.id().to_string(), options: difficulty_options.clone(), onchange: move |v: String| spec.write().sections[i].difficulty = Difficulty::from_id(&v) }
                            label { class: "inline", title: app.t("generator.count"),
                                "#"
                                input { class: "tiny", r#type: "number", min: "1", max: "100", value: "{sec.count}",
                                    oninput: move |e| if let Ok(n) = e.value().parse::<usize>() { spec.write().sections[i].count = n.clamp(1, 100) } }
                            }
                            label { class: "inline", title: app.t("generator.points_each"),
                                "pt"
                                input { class: "tiny", inputmode: "decimal", value: "{fmt_number(lang, sec.points_each, 2)}",
                                    onchange: move |e| if let Some(p) = parse_number(&e.value()) { spec.write().sections[i].points_each = p.max(0.0) } }
                            }
                            button { class: "btn ghost small danger", disabled: s.sections.len() <= 1, onclick: move |_| { spec.write().sections.remove(i); }, Icon { name: "trash" } }
                        }
                    }
                    button { class: "btn", onclick: move |_| spec.write().sections.push(SectionSpec::new(ExerciseKind::Multiplication)), Icon { name: "plus" } {app.t("generator.add_section")} }
                    if uses_vocab {
                        label { class: "field",
                            span { {app.t("generator.vocabulary")} }
                            textarea { rows: "6", value: "{s.vocabulary}", placeholder: "huis = maison\nhond = chien\nde fiets = le vélo", oninput: move |e| spec.write().vocabulary = e.value() }
                        }
                    }
                    if uses_bank {
                        label { class: "field",
                            span { {app.t("generator.bank_subject")} }
                            Select { value: s.bank_subject.clone().unwrap_or_default(), options: subjects.clone(), placeholder: app.t("common.all_subjects"), onchange: move |v: String| spec.write().bank_subject = (!v.is_empty()).then_some(v) }
                        }
                    }
                }
                div { class: "row wrap",
                    button { class: "btn", onclick: move |_| spec.write().seed = Rng::time_seed(), Icon { name: "refresh" } {app.t("generator.new_variant")} }
                    label { class: "inline", input { r#type: "checkbox", checked: answers(), onchange: move |_| answers.toggle() } {app.t("generator.with_answers")} }
                    label { class: "inline", title: app.t("extra.adapted_help"), input { r#type: "checkbox", checked: s.adapted, onchange: move |_| { let mut w = spec.write(); w.adapted = !w.adapted; } } {app.t("extra.adapted")} }
                }
                div { class: "row wrap",
                    button { class: "btn primary", onclick: save_doc, Icon { name: "folder" } {app.t("generator.save")} }
                    button { class: "btn", onclick: print, Icon { name: "print" } {app.t("generator.print")} }
                    button {
                        class: "btn ghost",
                        onclick: move |_| {
                            let t = text.clone();
                            let js = format!("navigator.clipboard.writeText({})", serde_json::to_string(&t).unwrap_or_default());
                            document::eval(&js);
                            app.notify(app.t("generator.copied"));
                        },
                        {app.t("generator.copy_text")}
                    }
                }
                crate::pages::learning::DifferentiateCard { spec: spec(), class_id: class_id(), answers: answers() }
                QuestionBank {}
            }
            div { class: "gen-preview",
                iframe { class: "preview", title: app.t("generator.preview"), "srcdoc": "{html}" }
            }
        }
    }
}

fn data_subject_id(app: &crate::state::AppState, name: &str) -> Option<String> {
    let d = app.data.read();
    let lang = d.profile.lang;
    d.profile
        .subjects
        .iter()
        .find(|s| d.subject_name(s, lang) == name)
        .cloned()
}

/// Banque de questions réutilisables (QCM, vrai/faux, texte à trous, ouvertes).
#[component]
fn QuestionBank() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut open = use_signal(|| false);
    let mut kind = use_signal(|| QuestionKind::Open.id().to_string());
    let mut subject = use_signal(String::new);
    let mut prompt = use_signal(String::new);
    let mut answer = use_signal(String::new);
    let mut choices = use_signal(String::new);
    let mut points = use_signal(|| "1".to_string());
    let data = app.data.read();
    let subjects: Vec<(String, String)> = data
        .profile
        .subjects
        .iter()
        .map(|x| (x.clone(), data.subject_name(x, lang)))
        .collect();
    let questions = data.questions.clone();

    rsx! {
        Card { title: app.ta("generator.bank", &[("count", questions.len().to_string())]),
            button { class: "btn ghost", onclick: move |_| open.toggle(), if open() { {app.t("common.hide")} } else { {app.t("common.show")} } }
            if open() {
                if questions.is_empty() { Empty { text: app.t("generator.bank_empty") } }
                ul { class: "rows",
                    for q in questions.iter() {
                        {
                            let qid = q.id.clone();
                            rsx! {
                                li { key: "{q.id}",
                                    div { class: "row-main",
                                        span { "{q.prompt}" }
                                        span {
                                            span { class: "badge", {app.t(&q.kind.key())} }
                                            button { title: app.t("common.delete"), "aria-label": app.t("common.delete"), class: "btn ghost small danger", onclick: move |_| app.mutate(|d| d.questions.retain(|x| x.id != qid)), Icon { name: "trash" } }
                                        }
                                    }
                                    small { class: "muted", "→ {q.answer}" }
                                }
                            }
                        }
                    }
                }
                div { class: "form-grid subform",
                    label { class: "field",
                        span { {app.t("generator.question_kind")} }
                        Select { value: kind(), options: QuestionKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(), onchange: move |v| kind.set(v) }
                    }
                    label { class: "field",
                        span { {app.t("evaluation.subject")} }
                        Select { value: subject(), options: subjects.clone(), placeholder: app.t("common.none"), onchange: move |v| subject.set(v) }
                    }
                    label { class: "field wide",
                        span { {app.t("generator.question")} }
                        input { value: "{prompt}", placeholder: app.t("generator.question_placeholder"), oninput: move |e| prompt.set(e.value()) }
                    }
                    label { class: "field",
                        span { {app.t("generator.answer")} }
                        input { value: "{answer}", oninput: move |e| answer.set(e.value()) }
                    }
                    label { class: "field",
                        span { {app.t("generator.points")} }
                        input { inputmode: "decimal", value: "{points}", oninput: move |e| points.set(e.value()) }
                    }
                    if kind() == QuestionKind::Mcq.id() {
                        label { class: "field wide",
                            span { {app.t("generator.choices")} }
                            input { value: "{choices}", placeholder: "Namur | Anvers | Liège", oninput: move |e| choices.set(e.value()) }
                        }
                    }
                }
                button {
                    class: "btn",
                    disabled: prompt().trim().is_empty(),
                    onclick: move |_| {
                        let q = Question {
                            id: new_id(),
                            subject: Some(subject()).filter(|v| !v.is_empty()),
                            kind: QuestionKind::from_id(&kind()),
                            prompt: prompt().trim().to_string(),
                            answer: answer().trim().to_string(),
                            choices: choices().split('|').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
                            points: parse_number(&points()).unwrap_or(1.0),
                            tags: vec![],
                        };
                        app.mutate(|d| d.questions.push(q));
                        prompt.set(String::new());
                        answer.set(String::new());
                        choices.set(String::new());
                    },
                    Icon { name: "plus" }
                    {app.t("generator.add_question")}
                }
            }
        }
    }
}
