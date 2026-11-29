//! Paramètres : profil, langue, groupes et matières, seuil de réussite,
//! mises à jour, sauvegarde / restauration des données.

use crate::components::{Card, Icon, PageHead, Select};
use crate::pages::onboarding::{GroupPicker, SubjectPicker};
use crate::platform;
use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::demo::demo_data;
use iteach_core::i18n::Lang;
use iteach_core::model::{CustomSubject, Data, TravelMode};
use iteach_core::storage;

#[component]
pub fn Settings() -> Element {
    let app = use_app();
    let lang = app.lang();
    let profile = app.data.read().profile.clone();
    let mut confirm = use_signal(|| None::<&'static str>);
    let mut checking = use_signal(|| false);
    let mut update_status = use_signal(String::new);
    let dir = app.store.read().dir().to_path_buf();
    let dir2 = dir.clone();

    let mut restore_pw = use_signal(String::new);
    let on_restore = move |evt: FormEvent| async move {
        let Some(file) = evt.files().into_iter().next() else {
            return;
        };
        match file.read_bytes().await {
            Ok(bytes) => match storage::restore_bytes(
                &bytes,
                Some(&restore_pw())
                    .filter(|p| !p.is_empty())
                    .map(String::as_str),
            ) {
                Ok(mut d) => {
                    // Le fichier restauré garde l'identité de CET appareil (synchro).
                    iteach_core::sync::keep_device(&app.data.peek().profile, &mut d);
                    app.mutate(|data| *data = d);
                    app.notify(app.t("settings.restored"));
                }
                Err(e) => app.error(format!("{} ({e})", app.t("settings.restore_error"))),
            },
            Err(e) => app.error(e.to_string()),
        }
    };

    rsx! {
        PageHead { title: app.t("nav.settings") }
        div { class: "two-cols",
            Card { title: app.t("settings.profile"),
                label { class: "field",
                    span { {app.t("onboarding.your_name")} }
                    input { value: "{profile.display_name}", onchange: move |e| app.mutate(|d| d.profile.display_name = e.value()) }
                }
                div { class: "field",
                    span { {app.t("settings.language")} }
                    div { class: "lang-row",
                        for l in Lang::ALL {
                            button { key: "{l.code()}", class: if l == lang { "btn primary" } else { "btn" }, onclick: move |_| app.mutate(|d| d.profile.lang = l), {l.native_name()} }
                        }
                    }
                }
                label { class: "field",
                    span { {app.ta("settings.threshold", &[("value", format!("{:.0}", profile.pass_threshold * 100.0))])} }
                    input {
                        r#type: "range", min: "30", max: "80", step: "5",
                        value: "{(profile.pass_threshold * 100.0).round()}",
                        oninput: move |e| if let Ok(v) = e.value().parse::<f64>() { app.mutate(|d| d.profile.pass_threshold = v / 100.0) },
                    }
                    small { class: "muted", {app.t("settings.threshold_help")} }
                }
                label { class: "field",
                    span { {app.t("settings.travel_mode")} }
                    Select {
                        value: profile.travel_mode.id().to_string(),
                        options: TravelMode::ALL.iter().map(|m| (m.id().to_string(), app.t(m.key()))).collect::<Vec<_>>(),
                        onchange: move |v: String| app.mutate(|d| d.profile.travel_mode = TravelMode::from_id(&v)),
                    }
                }
            }
            Card { title: app.t("settings.updates"),
                p { {app.ta("common.version", &[("version", iteach_core::VERSION.to_string())])} }
                label { class: "inline",
                    input { r#type: "checkbox", checked: profile.check_updates, onchange: move |_| app.mutate(|d| d.profile.check_updates = !d.profile.check_updates) }
                    {app.t("settings.auto_check")}
                }
                div { class: "row",
                    button {
                        class: "btn",
                        disabled: checking(),
                        onclick: move |_| async move {
                            checking.set(true);
                            match platform::check_update().await {
                                Ok(Some(r)) => {
                                    update_status.set(app.ta("update.available", &[("version", r.tag_name.clone())]));
                                    let mut u = app.update;
                                    u.set(Some(r));
                                }
                                Ok(None) => update_status.set(app.t("update.up_to_date")),
                                Err(e) => update_status.set(format!("{} ({e})", app.t("update.check_failed"))),
                            }
                            checking.set(false);
                        },
                        Icon { name: "refresh" }
                        {app.t("update.check")}
                    }
                }
                if !update_status().is_empty() { p { class: "muted", "{update_status}" } }
                p { class: "muted small", {app.t("settings.updates_help")} }
                a { class: "btn ghost small", href: "https://github.com/barracudapps/iTeach/releases", target: "_blank", {app.t("settings.releases")} }
            }
        }
        Card { title: app.t("onboarding.groups_title"),
            GroupPicker { selected: profile.groups.clone(), onchange: move |v: Vec<String>| app.mutate(|d| d.profile.groups = v) }
        }
        Card { title: app.t("onboarding.subjects_title"),
            SubjectPicker {
                groups: profile.groups.clone(),
                selected: profile.subjects.clone(),
                custom: profile.custom_subjects.clone(),
                onchange: move |(s, c): (Vec<String>, Vec<CustomSubject>)| app.mutate(|d| { d.profile.subjects = s; d.profile.custom_subjects = c; }),
            }
        }
        crate::pages::security::PreferencesCard {}
        crate::pages::learning::TemplatesCard {}
        crate::pages::messages::TemplatesCard {}
        crate::pages::security::SecurityCard {}
        crate::pages::sync::SyncCard {}
        Card { title: app.t("settings.data"),
            p { class: "muted small", {app.ta("settings.data_location", &[("path", dir.display().to_string())])} }
            p { class: "muted small", {app.t("settings.privacy")} }
            div { class: "row wrap",
                if platform::can_open_files() {
                    button { class: "btn", onclick: move |_| { if let Err(e) = platform::open_path(&dir2) { app.error(e) } }, Icon { name: "folder" } {app.t("settings.open_folder")} }
                }
                button {
                    class: "btn",
                    onclick: move |_| {
                        // Sauvegarde chiffrée avec le même mot de passe si les données sont protégées.
                        let json = storage::backup_json(&app.data.read());
                        let encrypted = app.store.read().is_unlocked();
                        let ext = if encrypted { "iteachbak" } else { "json" };
                        let name = format!("iteach-{}-{}.{ext}", app.t("settings.backup_file"), chrono::Local::now().format("%Y%m%d-%H%M"));
                        let result = app.store.read().protect(json.as_bytes()).and_then(|b| app.store.read().write_export(&name, &b));
                        match result {
                            Ok(p) => { app.notify(app.ta("toast.exported", &[("path", p.display().to_string())])); if let Some(d) = p.parent() { let _ = platform::open_path(d); } }
                            Err(e) => app.error(e.to_string()),
                        }
                    },
                    Icon { name: "download" }
                    {app.t("settings.backup")}
                }
                label { class: "btn",
                    Icon { name: "upload" }
                    {app.t("settings.restore")}
                    input { r#type: "file", accept: ".json,.iteachbak", class: "hidden-file", onchange: on_restore }
                }
                input { r#type: "password", class: "grow", placeholder: app.t("security.backup_password"), value: "{restore_pw}", oninput: move |e| restore_pw.set(e.value()) }
            }
            div { class: "danger-zone",
                match confirm() {
                    Some(action) => rsx! {
                        span { {app.t(if action == "demo" { "settings.confirm_demo" } else { "settings.confirm_reset" })} }
                        button {
                            class: "btn danger",
                            onclick: move |_| {
                                let l = app.lang();
                                if action == "demo" {
                                    app.mutate(|d| *d = demo_data(l));
                                } else {
                                    app.mutate(|d| { *d = Data::default(); d.profile.lang = l; });
                                }
                                confirm.set(None);
                                app.go(crate::state::Page::Dashboard);
                            },
                            {app.t("common.confirm")}
                        }
                        button { class: "btn ghost", onclick: move |_| confirm.set(None), {app.t("common.cancel")} }
                    },
                    None => rsx! {
                        button { class: "btn ghost", onclick: move |_| confirm.set(Some("demo")), Icon { name: "sparkles" } {app.t("settings.load_demo")} }
                        button { class: "btn ghost danger", onclick: move |_| confirm.set(Some("reset")), Icon { name: "trash" } {app.t("settings.reset")} }
                    },
                }
            }
        }
        Card { title: app.t("settings.about"),
            p { {app.t("settings.about_text")} }
            div { class: "row wrap",
                a { class: "btn ghost small", href: "https://github.com/barracudapps/iTeach", target: "_blank", "GitHub" }
                a { class: "btn ghost small", href: "https://github.com/barracudapps/iTeach#readme", target: "_blank", {app.t("settings.documentation")} }
                a { class: "btn ghost small", href: "https://github.com/barracudapps/iTeach/issues/new", target: "_blank", {app.t("settings.report_bug")} }
                a { class: "btn ghost small", href: "https://github.com/barracudapps/iTeach/blob/main/PRIVACY.md", target: "_blank", {app.t("settings.privacy_policy")} }
            }
        }
    }
}
