//! Sécurité : chiffrement des données au repos, changement de mot de passe,
//! verrouillage manuel, mode Direction.

use crate::components::{Card, Icon};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::crypto::check_password;

#[component]
pub fn SecurityCard() -> Element {
    let app = use_app();
    let mut pw = use_signal(String::new);
    let mut pw2 = use_signal(String::new);
    let mut current = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let encrypted = app.store.read().is_unlocked();
    let strong = check_password(&pw()).is_ok();
    let same = pw() == pw2();
    let direction = app.data.read().profile.direction_mode;

    // Active le chiffrement ou change le mot de passe (Argon2id hors du fil de l'interface).
    let apply = move |_| {
        if !strong || !same || busy() {
            return;
        }
        if encrypted && !app.store.read().verify_password(&current()) {
            app.error(app.t("security.wrong_password"));
            return;
        }
        busy.set(true);
        let mut store = app.store.peek().clone();
        let data = app.data.peek().clone();
        let password = pw();
        spawn(async move {
            let result = platform::blocking(move || {
                let r = if store.is_unlocked() {
                    store.change_password(&password, &data)
                } else {
                    store.enable_encryption(&password, &data)
                };
                r.map(|_| store)
            })
            .await;
            busy.set(false);
            match result {
                Ok(Ok(store)) => {
                    let mut s = app.store;
                    s.set(store);
                    pw.set(String::new());
                    pw2.set(String::new());
                    current.set(String::new());
                    app.notify(app.t("security.enabled"));
                }
                Ok(Err(e)) | Err(e) => app.error(format!("{} ({e})", app.t("toast.save_error"))),
            }
        });
    };

    rsx! {
        Card { title: app.t("security.title"),
            div { class: "row",
                Icon { name: if encrypted { "lock" } else { "shield" } }
                strong { class: if encrypted { "good" } else { "warn" },
                    if encrypted { {app.t("security.status_on")} } else { {app.t("security.status_off")} }
                }
            }
            p { class: "muted small", {app.t("security.explain")} }
            div { class: "form-grid",
                if encrypted {
                    label { class: "field",
                        span { {app.t("security.current_password")} }
                        input { r#type: "password", value: "{current}", oninput: move |e| current.set(e.value()) }
                    }
                }
                label { class: "field",
                    span { if encrypted { {app.t("security.new_password")} } else { {app.t("security.password")} } }
                    input { r#type: "password", value: "{pw}", autocomplete: "new-password", oninput: move |e| pw.set(e.value()) }
                }
                label { class: "field",
                    span { {app.t("security.confirm_password")} }
                    input { r#type: "password", value: "{pw2}", autocomplete: "new-password", oninput: move |e| pw2.set(e.value()) }
                }
            }
            if !pw().is_empty() && !strong {
                p { class: "warn small", {app.t("security.weak")} }
            }
            if !pw2().is_empty() && !same {
                p { class: "warn small", {app.t("security.mismatch")} }
            }
            p { class: "bad small", {app.t("security.no_recovery")} }
            div { class: "row wrap",
                button { class: "btn primary", disabled: !strong || !same || busy(), onclick: apply,
                    Icon { name: "lock" }
                    if encrypted { {app.t("security.change")} } else { {app.t("security.enable")} }
                }
                if encrypted {
                    button {
                        class: "btn",
                        onclick: move |_| {
                            // Verrouillage : la clé et les données quittent la mémoire.
                            let (mut s, mut d, mut l) = (app.store, app.data, app.locked);
                            s.write().lock();
                            d.set(Default::default());
                            l.set(true);
                        },
                        Icon { name: "lock" }
                        {app.t("security.lock_now")}
                    }
                    button {
                        class: "btn ghost danger",
                        onclick: move |_| {
                            if !app.store.read().verify_password(&current()) {
                                app.error(app.t("security.wrong_password"));
                                return;
                            }
                            let data = app.data.peek().clone();
                            let mut store = app.store;
                            let result = store.write().disable_encryption(&data);
                            match result {
                                Ok(()) => app.notify(app.t("security.disabled")),
                                Err(e) => app.error(e.to_string()),
                            }
                        },
                        {app.t("security.disable")}
                    }
                }
            }
            p { class: "muted small", {app.t("security.documents_note")} }
        }
        Card { title: app.t("security.direction_mode_title"),
            label { class: "inline",
                input { r#type: "checkbox", checked: direction, onchange: move |_| app.mutate(|d| d.profile.direction_mode = !d.profile.direction_mode) }
                {app.t("security.direction_mode_toggle")}
            }
            p { class: "muted small", {app.t("security.direction_mode_help")} }
        }
    }
}

/// Préférences : thème, Communauté (congés), notifications, visite guidée.
#[component]
pub fn PreferencesCard() -> Element {
    use iteach_core::holidays::Community;
    use iteach_core::model::Theme;
    let app = use_app();
    let p = app.data.read().profile.clone();
    rsx! {
        Card { title: app.t("prefs.title"),
            div { class: "field",
                span { {app.t("prefs.theme")} }
                div { class: "chips",
                    for t in Theme::ALL {
                        button { key: "{t.id()}", class: if p.theme == t { "chip on" } else { "chip" }, onclick: move |_| app.mutate(|d| d.profile.theme = t),
                            Icon { name: match t { Theme::Light => "sun", Theme::Dark => "lock", Theme::Auto => "refresh" } } " " {app.t(&t.key())}
                        }
                    }
                }
            }
            div { class: "field",
                span { {app.t("prefs.community")} }
                div { class: "chips",
                    for c in Community::ALL {
                        button { key: "{c.id()}", class: if p.community == c { "chip on" } else { "chip" }, onclick: move |_| app.mutate(|d| d.profile.community = c), {app.t(&c.key())} }
                    }
                }
            }
            label { class: "inline",
                input { r#type: "checkbox", checked: p.notifications, onchange: move |_| app.mutate(|d| d.profile.notifications = !d.profile.notifications) }
                {app.t("prefs.notifications")}
            }
            label { class: "field",
                span { {app.ta("prefs.reminder", &[("minutes", p.reminder_minutes.to_string())])} }
                input { r#type: "range", min: "5", max: "60", step: "5", value: "{p.reminder_minutes}",
                    oninput: move |e| if let Ok(v) = e.value().parse::<u32>() { app.mutate(|d| d.profile.reminder_minutes = v) } }
            }
            p { class: "muted small", {app.t("prefs.notifications_help")} }
            label { class: "field",
                span { {app.ta("prefs.text_scale", &[("percent", p.text_scale.to_string())])} }
                input { r#type: "range", min: "90", max: "130", step: "10", value: "{p.text_scale}",
                    oninput: move |e| if let Ok(v) = e.value().parse::<u32>() { app.mutate(|d| d.profile.text_scale = v) } }
            }
            button { class: "btn", onclick: move |_| crate::pages::tutorial::start(&app), Icon { name: "help" } {app.t("tour.replay")} }
        }
    }
}
