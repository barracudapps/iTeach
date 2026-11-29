//! Premier lancement : langue, nom, groupes d'enseignement, matières,
//! première classe.

use crate::components::Icon;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::catalog::catalog;
use iteach_core::demo::demo_data;
use iteach_core::i18n::Lang;
use iteach_core::model::{new_id, Class, CustomSubject, Place, School};

/// Choix des groupes d'enseignement (réutilisé dans les paramètres).
#[component]
pub fn GroupPicker(selected: Vec<String>, onchange: EventHandler<Vec<String>>) -> Element {
    let app = use_app();
    let lang = app.lang();
    rsx! {
        div { class: "choice-grid",
            for g in catalog().groups.iter() {
                {
                    let id = g.id.clone();
                    let on = selected.contains(&id);
                    let sel = selected.clone();
                    rsx! {
                        label { key: "{id}", class: if on { "choice on" } else { "choice" },
                            input {
                                r#type: "checkbox",
                                checked: on,
                                onchange: move |_| {
                                    let mut v = sel.clone();
                                    if on { v.retain(|x| x != &id) } else { v.push(id.clone()) }
                                    onchange.call(v);
                                },
                            }
                            span { {g.name.get(lang)} }
                        }
                    }
                }
            }
        }
    }
}

/// Choix des matières pour les groupes donnés, avec matières personnalisées.
#[component]
pub fn SubjectPicker(
    groups: Vec<String>,
    selected: Vec<String>,
    custom: Vec<CustomSubject>,
    onchange: EventHandler<(Vec<String>, Vec<CustomSubject>)>,
) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut filter = use_signal(String::new);
    let mut new_subject = use_signal(String::new);
    let f = filter().to_lowercase();
    let subjects: Vec<(String, String)> = catalog()
        .subjects_for(&groups, lang)
        .into_iter()
        .map(|s| (s.id.clone(), s.name.get(lang).to_string()))
        .chain(custom.iter().map(|c| (c.id.clone(), c.name.clone())))
        .filter(|(_, n)| f.is_empty() || n.to_lowercase().contains(&f))
        .collect();
    let add_custom = {
        let selected = selected.clone();
        let custom = custom.clone();
        move || {
            let name = new_subject().trim().to_string();
            if name.is_empty() {
                return;
            }
            let id = format!("custom_{}", new_id());
            let mut c = custom.clone();
            c.push(CustomSubject {
                id: id.clone(),
                name,
            });
            let mut s = selected.clone();
            s.push(id);
            onchange.call((s, c));
            new_subject.set(String::new());
        }
    };
    let mut add_custom2 = add_custom.clone();
    let mut add_custom = add_custom;
    rsx! {
        input {
            class: "search",
            placeholder: app.t("common.search"),
            value: "{filter}",
            oninput: move |e| filter.set(e.value()),
        }
        div { class: "choice-grid subjects",
            for (id, name) in subjects {
                {
                    let on = selected.contains(&id);
                    let sel = selected.clone();
                    let cus = custom.clone();
                    rsx! {
                        label { key: "{id}", class: if on { "choice on" } else { "choice" },
                            input {
                                r#type: "checkbox",
                                checked: on,
                                onchange: move |_| {
                                    let mut v = sel.clone();
                                    if on { v.retain(|x| x != &id) } else { v.push(id.clone()) }
                                    onchange.call((v, cus.clone()));
                                },
                            }
                            span { "{name}" }
                        }
                    }
                }
            }
        }
        div { class: "row",
            input {
                placeholder: app.t("onboarding.custom_subject"),
                value: "{new_subject}",
                oninput: move |e| new_subject.set(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        add_custom2();
                    }
                },
            }
            button { class: "btn", onclick: move |_| add_custom(), Icon { name: "plus" } {app.t("common.add")} }
        }
    }
}

#[component]
pub fn Onboarding() -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut step = use_signal(|| 0usize);
    let profile = app.data.read().profile.clone();
    let mut class_name = use_signal(String::new);
    let mut class_group = use_signal(|| profile.groups.first().cloned().unwrap_or_default());
    let mut class_year = use_signal(String::new);
    let mut school_name = use_signal(String::new);
    let mut school_address = use_signal(String::new);

    let set_lang = move |l: Lang| app.mutate(|d| d.profile.lang = l);
    let finish = move |with_class: bool| {
        app.mutate(|d| {
            if with_class && !class_name().trim().is_empty() {
                let school_id = (!school_name().trim().is_empty()).then(|| {
                    let s = School {
                        id: new_id(),
                        name: school_name().trim().to_string(),
                        place: Place {
                            label: school_name().trim().to_string(),
                            address: school_address().trim().to_string(),
                            point: None,
                        },
                    };
                    let id = s.id.clone();
                    d.schools.push(s);
                    id
                });
                let group = if class_group().is_empty() {
                    d.profile.groups.first().cloned().unwrap_or_default()
                } else {
                    class_group()
                };
                d.classes.push(Class {
                    id: new_id(),
                    name: class_name().trim().to_string(),
                    school_id,
                    group,
                    year: class_year(),
                    subjects: d.profile.subjects.clone(),
                    color: "#2563eb".into(),
                });
            }
            d.profile.onboarded = true;
        });
    };

    let steps = [
        "onboarding.step_welcome",
        "onboarding.step_groups",
        "onboarding.step_subjects",
        "onboarding.step_class",
    ];
    let can_next = match step() {
        1 => !profile.groups.is_empty(),
        2 => !profile.subjects.is_empty(),
        _ => true,
    };

    rsx! {
        div { class: "onboarding",
            div { class: "onboarding-card",
                div { class: "steps",
                    for (i, s) in steps.iter().enumerate() {
                        span { key: "{i}", class: if i == step() { "step on" } else if i < step() { "step done" } else { "step" },
                            "{i + 1}. " {app.t(s)}
                        }
                    }
                }
                match step() {
                    0 => rsx! {
                        div { class: "hero",
                            span { class: "logo big", "i" }
                            h1 { {app.t("onboarding.welcome_title")} }
                            p { class: "muted", {app.t("onboarding.welcome_text")} }
                        }
                        div { class: "lang-row",
                            for l in Lang::ALL {
                                button {
                                    key: "{l.code()}",
                                    class: if l == lang { "btn primary" } else { "btn" },
                                    onclick: move |_| set_lang(l),
                                    {l.native_name()}
                                }
                            }
                        }
                        label { class: "field",
                            span { {app.t("onboarding.your_name")} }
                            input {
                                value: "{profile.display_name}",
                                placeholder: app.t("onboarding.name_placeholder"),
                                oninput: move |e| app.mutate(|d| d.profile.display_name = e.value()),
                            }
                        }
                    },
                    1 => rsx! {
                        h2 { {app.t("onboarding.groups_title")} }
                        p { class: "muted", {app.t("onboarding.groups_text")} }
                        GroupPicker {
                            selected: profile.groups.clone(),
                            onchange: move |v: Vec<String>| app.mutate(|d| d.profile.groups = v),
                        }
                    },
                    2 => rsx! {
                        h2 { {app.t("onboarding.subjects_title")} }
                        p { class: "muted", {app.t("onboarding.subjects_text")} }
                        SubjectPicker {
                            groups: profile.groups.clone(),
                            selected: profile.subjects.clone(),
                            custom: profile.custom_subjects.clone(),
                            onchange: move |(s, c): (Vec<String>, Vec<CustomSubject>)| app.mutate(|d| {
                                d.profile.subjects = s;
                                d.profile.custom_subjects = c;
                            }),
                        }
                    },
                    _ => rsx! {
                        h2 { {app.t("onboarding.class_title")} }
                        p { class: "muted", {app.t("onboarding.class_text")} }
                        div { class: "form-grid",
                            label { class: "field",
                                span { {app.t("class.name")} }
                                input { value: "{class_name}", placeholder: app.t("class.name_placeholder"), oninput: move |e| class_name.set(e.value()) }
                            }
                            label { class: "field",
                                span { {app.t("class.group")} }
                                select { onchange: move |e| { class_group.set(e.value()); class_year.set(String::new()); },
                                    for g in profile.groups.iter() {
                                        option { key: "{g}", value: "{g}", selected: *g == class_group(), {catalog().group_name(g, lang)} }
                                    }
                                }
                            }
                            label { class: "field",
                                span { {app.t("class.year")} }
                                select { onchange: move |e| class_year.set(e.value()),
                                    option { value: "", "—" }
                                    for y in catalog().group(&class_group()).map(|g| g.years.clone()).unwrap_or_default() {
                                        option { key: "{y.id}", value: "{y.id}", selected: y.id == class_year(), {y.name.get(lang)} }
                                    }
                                }
                            }
                            label { class: "field",
                                span { {app.t("school.name")} }
                                input { value: "{school_name}", oninput: move |e| school_name.set(e.value()) }
                            }
                            label { class: "field wide",
                                span { {app.t("school.address")} }
                                input { value: "{school_address}", placeholder: app.t("school.address_placeholder"), oninput: move |e| school_address.set(e.value()) }
                            }
                        }
                    },
                }
                div { class: "onboarding-actions",
                    if step() == 0 {
                        button {
                            class: "btn ghost",
                            onclick: move |_| {
                                let l = app.lang();
                                app.mutate(|d| *d = demo_data(l));
                            },
                            Icon { name: "sparkles" }
                            {app.t("onboarding.try_demo")}
                        }
                    } else {
                        button { class: "btn ghost", onclick: move |_| step -= 1, Icon { name: "back" } {app.t("common.back")} }
                    }
                    div { class: "spacer" }
                    if step() < 3 {
                        button { class: "btn primary", disabled: !can_next, onclick: move |_| step += 1, {app.t("common.next")} }
                    } else {
                        button { class: "btn", onclick: move |_| finish(false), {app.t("onboarding.skip")} }
                        button { class: "btn primary", onclick: move |_| finish(true), {app.t("onboarding.finish")} }
                    }
                }
            }
        }
    }
}
