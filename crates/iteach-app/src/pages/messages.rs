//! Messages aux familles : composeur (élève) et gestion des modèles (réglages).
//! Vie privée : jamais envoyé par iTeach, seulement copié ou remis à la
//! messagerie du système via `mailto:`.

use crate::components::{Card, Icon, Select};
use crate::platform;
use crate::state::{use_app, AppState};
use dioxus::prelude::*;
use iteach_core::i18n::Lang;
use iteach_core::messages::{self as core, Context, Template};
use iteach_core::model::new_id;

fn copy_text(app: AppState, text: &str) {
    let js = format!(
        "navigator.clipboard.writeText({})",
        serde_json::to_string(text).unwrap_or_default()
    );
    document::eval(&js);
    app.notify(app.t("messages.copied"));
}

fn lang_options() -> Vec<(String, String)> {
    Lang::ALL
        .iter()
        .map(|l| (l.code().to_string(), l.native_name().to_string()))
        .collect()
}

fn render_for(app: AppState, student_id: &str, tid: &str, lang: Lang) -> (String, String) {
    let data = app.data.read();
    let ctx = Context::for_student(&data, student_id, lang, platform::today());
    match core::all_templates(&data, lang)
        .iter()
        .find(|t| t.id == tid)
    {
        Some(t) => core::render(t, &ctx),
        None => (String::new(), String::new()),
    }
}

/// Composeur de message pour la famille d'un élève.
#[component]
pub fn MessageComposer(student_id: String) -> Element {
    let app = use_app();
    let mut tid = use_signal(|| "builtin:meeting".to_string());
    let mut lang = use_signal(move || app.lang());
    let init = render_for(app, &student_id, &tid(), lang());
    let mut subject = use_signal(|| init.0.clone());
    let mut body = use_signal(|| init.1.clone());
    let mut to = use_signal(String::new);

    let sid = student_id.clone();
    let mut regen = move |t: String, l: Lang| {
        let (s, b) = render_for(app, &sid, &t, l);
        subject.set(s);
        body.set(b);
    };

    let options: Vec<(String, String)> = core::all_templates(&app.data.read(), lang())
        .into_iter()
        .map(|t| (t.id, t.title))
        .collect();

    let sid_log = student_id.clone();
    let title_of = move || {
        core::all_templates(&app.data.read(), lang())
            .into_iter()
            .find(|t| t.id == tid())
            .map(|t| t.title)
            .unwrap_or_default()
    };
    let title_of2 = title_of;
    let open_mail = move |_| {
        let link = core::mailto_link(&to(), &subject(), &body());
        if platform::open_path(std::path::Path::new(&link)).is_err() {
            copy_text(app, &format!("{}\n\n{}", subject(), body()));
            app.error(app.t("messages.mail_failed"));
        }
    };
    let mut regen2 = regen.clone();
    let mut regen3 = regen.clone();

    rsx! {
        Card { title: app.t("messages.title"), class: "msg-composer",
            p { class: "msg-privacy", {app.t("messages.privacy")} }
            div { class: "form-grid",
                label { class: "field", span { {app.t("messages.template")} }
                    Select {
                        value: tid(),
                        options,
                        onchange: move |v: String| {
                            tid.set(v.clone());
                            regen(v, lang());
                        },
                    }
                }
                label { class: "field", span { {app.t("messages.family_lang")} }
                    Select {
                        value: lang().code().to_string(),
                        options: lang_options(),
                        onchange: move |v: String| {
                            let l = Lang::from_code(&v).unwrap_or_default();
                            lang.set(l);
                            regen2(tid(), l);
                        },
                    }
                }
                label { class: "field wide", span { {app.t("messages.to")} }
                    input {
                        r#type: "email",
                        placeholder: app.t("messages.to_ph"),
                        value: "{to}",
                        oninput: move |e| to.set(e.value()),
                    }
                }
                label { class: "field wide", span { {app.t("messages.subject")} }
                    input { value: "{subject}", oninput: move |e| subject.set(e.value()) }
                }
                label { class: "field wide", span { {app.t("messages.body")} }
                    textarea { rows: "12", value: "{body}", oninput: move |e| body.set(e.value()) }
                }
            }
            div { class: "msg-actions",
                button {
                    class: "btn",
                    onclick: move |_| copy_text(app, &format!("{}\n\n{}", subject(), body())),
                    {app.t("messages.copy")}
                }
                button { class: "btn primary", onclick: open_mail,
                    Icon { name: "mail" }
                    {app.t("messages.open_mail")}
                }
                button {
                    class: "btn ghost",
                    onclick: move |_| {
                        let title = title_of2();
                        let (id, l, now) = (sid_log.clone(), lang(), platform::now());
                        app.mutate(|d| {
                            core::log_contact(d, &id, &title, l, now);
                        });
                        app.notify(app.t("messages.logged"));
                    },
                    {app.t("messages.log")}
                }
                button { class: "btn ghost", onclick: move |_| regen3(tid(), lang()),
                    Icon { name: "refresh" }
                    {app.t("messages.reset")}
                }
            }
        }
    }
}

/// Gestion des modèles personnalisés (réglages).
#[component]
pub fn TemplatesCard() -> Element {
    let app = use_app();
    let mut editing = use_signal(|| None::<Template>);
    let templates: Vec<Template> = app.data.read().message_templates.clone();
    let builtin = core::builtin(app.lang());

    rsx! {
        Card { title: app.t("messages.tpl_title"), class: "msg-composer",
            p { class: "muted small", {app.t("messages.tpl_help")} }
            if templates.is_empty() {
                p { class: "muted", {app.t("messages.tpl_empty")} }
            }
            ul { class: "msg-tpl-list",
                for t in templates.iter().cloned() {
                    {
                        let (t_edit, tid) = (t.clone(), t.id.clone());
                        rsx! {
                            li { key: "{t.id}",
                                span { class: "msg-tpl-title", "{t.title}" }
                                span { class: "row",
                                    button { title: app.t("common.edit"), "aria-label": app.t("common.edit"), class: "btn ghost small", onclick: move |_| editing.set(Some(t_edit.clone())), Icon { name: "edit" } }
                                    button {
                                        class: "btn ghost small danger",
                                        title: app.t("messages.tpl_delete"),
                                        onclick: move |_| {
                                            let tid = tid.clone();
                                            app.mutate(|d| d.message_templates.retain(|x| x.id != tid));
                                            if editing().is_some_and(|e| e.id == tid) {
                                                editing.set(None);
                                            }
                                        },
                                        Icon { name: "trash" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "msg-actions",
                button {
                    class: "btn",
                    onclick: move |_| {
                        editing.set(Some(Template { id: new_id(), title: String::new(), subject: String::new(), body: String::new() }));
                    },
                    Icon { name: "plus" }
                    {app.t("messages.tpl_new")}
                }
            }
            h3 { {app.t("messages.tpl_builtin")} }
            ul { class: "msg-tpl-list",
                for t in builtin.into_iter() {
                    {
                        let t2 = t.clone();
                        rsx! {
                            li { key: "{t.id}",
                                span { "{t.title}" }
                                button {
                                    class: "btn ghost small",
                                    onclick: move |_| editing.set(Some(t2.duplicate())),
                                    {app.t("messages.tpl_duplicate")}
                                }
                            }
                        }
                    }
                }
            }
            if let Some(t) = editing() {
                TemplateEditor { key: "{t.id}", template: t, on_close: move |_| editing.set(None) }
            }
        }
    }
}

#[component]
fn TemplateEditor(template: Template, on_close: EventHandler<()>) -> Element {
    let app = use_app();
    let id = template.id.clone();
    let mut title = use_signal(|| template.title.clone());
    let mut subject = use_signal(|| template.subject.clone());
    let mut body = use_signal(|| template.body.clone());

    rsx! {
        div { class: "subform",
            label { class: "field", span { {app.t("messages.tpl_name")} }
                input { value: "{title}", oninput: move |e| title.set(e.value()) }
            }
            label { class: "field", span { {app.t("messages.subject")} }
                input { value: "{subject}", oninput: move |e| subject.set(e.value()) }
            }
            div { class: "msg-chips", title: app.t("messages.tpl_insert"),
                for (tok, key) in core::placeholders().iter().copied() {
                    button {
                        key: "{tok}",
                        class: "chip small-chip",
                        title: app.t(key),
                        onclick: move |_| body.with_mut(|b| b.push_str(&format!("{{{tok}}}"))),
                        "{{{tok}}}"
                    }
                }
            }
            label { class: "field", span { {app.t("messages.body")} }
                textarea { rows: "10", value: "{body}", oninput: move |e| body.set(e.value()) }
            }
            div { class: "msg-actions",
                button {
                    class: "btn primary",
                    disabled: title().trim().is_empty() || body().trim().is_empty(),
                    onclick: move |_| {
                        let t = Template {
                            id: id.clone(),
                            title: title().trim().to_string(),
                            subject: subject().trim().to_string(),
                            body: body(),
                        };
                        app.mutate(|d| match d.message_templates.iter_mut().find(|x| x.id == t.id) {
                            Some(x) => *x = t,
                            None => d.message_templates.push(t),
                        });
                        on_close.call(());
                    },
                    {app.t("messages.tpl_save")}
                }
                button { class: "btn ghost", onclick: move |_| on_close.call(()), {app.t("messages.tpl_cancel")} }
            }
        }
    }
}
