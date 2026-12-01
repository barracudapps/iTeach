//! « Créer depuis une photo » : une fiche papier photographiée devient des
//! questions modifiables (banque de questions) et une nouvelle fiche — version
//! adaptée, A/B, corrigé — en quelques clics. Lecture OCR sur l'appareil.

use crate::components::{Card, Icon, Select};
use crate::ocr::{self, Event};
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::generator::{ExerciseKind, SectionSpec, SheetSpec};
use iteach_core::i18n::Lang;
use iteach_core::model::{Question, QuestionKind};
use iteach_core::scan;

const BUTTON_ID: &str = "scan-photo-button";

#[derive(Clone, PartialEq)]
enum Step {
    Idle,
    Reading(f64),
    Ready,
}

#[component]
pub fn ScanCard(spec: Signal<SheetSpec>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut step = use_signal(|| Step::Idle);
    let mut ocr_lang = use_signal(|| lang.code().to_string());
    let mut text = use_signal(String::new);
    let mut drafts = use_signal(Vec::<(bool, Question)>::new);
    let mut subject = use_signal(String::new);

    let data = app.data.read();
    let subjects: Vec<(String, String)> = data
        .profile
        .subjects
        .iter()
        .map(|x| (x.clone(), data.subject_name(x, lang)))
        .collect();
    drop(data);

    let mut analyse = move || {
        let sub = subject();
        let qs = scan::to_questions(&text(), (!sub.is_empty()).then_some(sub.as_str()));
        drafts.set(qs.into_iter().map(|q| (true, q)).collect());
    };

    // Sélecteur de photo et lecture OCR (JavaScript), actifs tant que la carte est affichée.
    // `ITEACH_OCR_TEST=<image.jpg>` (bureau) : lit directement cette image (tests).
    use_future(move || async move {
        let test = std::env::var("ITEACH_OCR_TEST").ok().and_then(|p| {
            let bytes = std::fs::read(p).ok()?;
            Some((format!("data:image/jpeg;base64,{}", base64(&bytes)), lang))
        });
        ocr::watch(BUTTON_ID, test, |e| match e {
            Event::Started => {
                step.set(Step::Reading(0.0));
                drafts.set(vec![]);
            }
            Event::Progress(p) => step.set(Step::Reading(p)),
            Event::Done(t) => {
                if std::env::var("ITEACH_OCR_TEST").is_ok() {
                    println!("OCRTEST {t:?}");
                }
                text.set(t);
                step.set(Step::Ready);
                analyse();
            }
            Event::Error(e) => {
                step.set(Step::Idle);
                app.error(format!("{} ({e})", app.t("scan.error")));
            }
        })
        .await;
    });

    // Enregistre les questions cochées ; renvoie leurs identifiants (ordre conservé).
    let save = move || -> Vec<String> {
        let chosen: Vec<Question> = drafts()
            .into_iter()
            .filter(|(on, q)| *on && !q.prompt.trim().is_empty())
            .map(|(_, q)| q)
            .collect();
        let ids = chosen.iter().map(|q| q.id.clone()).collect();
        app.mutate(|d| d.questions.extend(chosen));
        ids
    };

    let n_selected = drafts().iter().filter(|(on, _)| *on).count();
    let languages: Vec<(String, String)> = Lang::ALL
        .iter()
        .map(|l| (l.code().to_string(), l.native_name().to_string()))
        .collect();

    rsx! {
        Card { title: app.t("scan.title"), class: "scan-card",
            p { class: "muted small", {app.t("scan.help")} }
            div { class: "row wrap scan-actions",
                button { id: BUTTON_ID, class: "btn primary", "data-lang": ocr::tess_lang(Lang::from_code(&ocr_lang()).unwrap_or(lang)),
                    Icon { name: "camera" }
                    {app.t("scan.photo")}
                }
                label { class: "field inline",
                    span { {app.t("scan.language")} }
                    Select { value: ocr_lang(), options: languages, onchange: move |v| ocr_lang.set(v) }
                }
            }
            p { class: "muted small", Icon { name: "lock" } " " {app.t("scan.privacy")} }
            if let Step::Reading(p) = step() {
                div { class: "scan-progress", role: "progressbar", "aria-valuenow": "{(p * 100.0).round()}", "aria-valuemin": "0", "aria-valuemax": "100",
                    div { class: "meter", div { class: "meter-fill", style: "width: {(p * 100.0).clamp(2.0, 100.0)}%" } }
                    small { class: "muted", {app.t("scan.reading")} }
                }
            }
            if step() == Step::Ready {
                label { class: "field",
                    span { {app.t("scan.text")} }
                    textarea { class: "scan-text", rows: "8", value: "{text}", oninput: move |e| text.set(e.value()) }
                }
                div { class: "row wrap",
                    label { class: "field inline",
                        span { {app.t("evaluation.subject")} }
                        Select { value: subject(), options: subjects.clone(), placeholder: app.t("common.none"), onchange: move |v| subject.set(v) }
                    }
                    button { class: "btn", onclick: move |_| analyse(), Icon { name: "refresh" } {app.t("scan.analyse")} }
                }
                if drafts().is_empty() {
                    p { class: "muted", {app.t("scan.none_found")} }
                }
                ol { class: "scan-drafts",
                    for (i, (on, q)) in drafts().into_iter().enumerate() {
                        li { key: "{q.id}", class: if on { "scan-draft" } else { "scan-draft off" },
                            div { class: "row wrap",
                                input { r#type: "checkbox", checked: on, "aria-label": app.t("scan.keep"),
                                    onchange: move |_| drafts.with_mut(|v| v[i].0 = !v[i].0) }
                                Select {
                                    value: q.kind.id().to_string(),
                                    options: QuestionKind::ALL.iter().map(|k| (k.id().to_string(), app.t(&k.key()))).collect::<Vec<_>>(),
                                    onchange: move |v: String| drafts.with_mut(|d| d[i].1.kind = QuestionKind::from_id(&v)),
                                }
                            }
                            input { class: "grow", value: "{q.prompt}", "aria-label": app.t("generator.question"),
                                oninput: move |e| drafts.with_mut(|d| d[i].1.prompt = e.value()) }
                            if q.kind == QuestionKind::Mcq {
                                input { class: "grow", value: "{q.choices.join(\" | \")}", placeholder: app.t("scan.choices"), "aria-label": app.t("scan.choices"),
                                    oninput: move |e| drafts.with_mut(|d| d[i].1.choices = e.value().split('|').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()) }
                            }
                            input { class: "grow", value: "{q.answer}", placeholder: app.t("scan.answer"), "aria-label": app.t("scan.answer"),
                                oninput: move |e| drafts.with_mut(|d| d[i].1.answer = e.value()) }
                        }
                    }
                }
                if n_selected > 0 {
                    div { class: "row wrap",
                        button { class: "btn",
                            onclick: move |_| {
                                let n = save().len();
                                drafts.set(vec![]);
                                step.set(Step::Idle);
                                app.notify(app.ta("scan.added", &[("count", n.to_string())]));
                            },
                            Icon { name: "plus" } {app.ta("scan.add_bank", &[("count", n_selected.to_string())])}
                        }
                        button { class: "btn primary",
                            onclick: move |_| {
                                let ids = save();
                                let n = ids.len();
                                let sub = subject();
                                spec.with_mut(|s| {
                                    s.sections = vec![SectionSpec { count: n, ..SectionSpec::new(ExerciseKind::QuestionBank) }];
                                    s.bank_ids = ids;
                                    s.bank_subject = None;
                                    if !sub.is_empty() { s.subject = sub; }
                                });
                                drafts.set(vec![]);
                                step.set(Step::Idle);
                                app.notify(app.ta("scan.sheet_ready", &[("count", n.to_string())]));
                                document::eval("document.querySelector('.gen-preview')?.scrollIntoView({behavior:'smooth'})");
                            },
                            Icon { name: "sparkles" } {app.t("scan.make_sheet")}
                        }
                    }
                }
            }
        }
    }
}

/// Encodage base64 (image de test).
fn base64(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16
            | (*ch.get(1).unwrap_or(&0) as u32) << 8
            | *ch.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= ch.len() {
                T[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}
