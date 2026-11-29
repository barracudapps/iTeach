//! Racine de l'application : chargement des données, navigation, notifications.

use crate::components::Icon;
use crate::pages;
use crate::platform;
use crate::state::{AppState, Page};
use dioxus::prelude::*;
use iteach_core::demo::demo_data;
use iteach_core::i18n::Lang;
use iteach_core::model::Data;
use iteach_core::storage::Store;

const CSS: &str = include_str!("../assets/style.css");

fn initial_data(store: &Store) -> (Data, Option<String>) {
    let (mut data, error) = match store.load() {
        Ok(d) => (d, None),
        Err(e) => (Data::default(), Some(e.to_string())),
    };
    // `ITEACH_DEMO=fr|nl|de|en` : démarre avec les données de démonstration.
    if let Ok(code) = std::env::var("ITEACH_DEMO") {
        if !data.profile.onboarded {
            data = demo_data(Lang::from_code(&code).unwrap_or_default());
            let _ = store.save(&data);
        }
    }
    (data, error)
}

#[component]
pub fn Root() -> Element {
    let store = use_signal(Store::default_location);
    let loaded = use_hook(|| initial_data(&store.peek()));
    let data = use_signal(|| loaded.0.clone());
    let page = use_signal(|| Page::from_env(&loaded.0));
    let toast = use_signal(|| None);
    let update = use_signal(|| None);
    let app = use_context_provider(|| AppState {
        data,
        page,
        store,
        toast,
        update,
    });

    use_hook(move || {
        if let Some(e) = loaded.1.clone() {
            app.error(format!("{} ({e})", app.t("toast.load_error")));
        }
    });

    // Vérification des mises à jour au démarrage.
    use_future(move || async move {
        if !app.data.peek().profile.check_updates {
            return;
        }
        if let Ok(Some(release)) = platform::check_update().await {
            let mut u = app.update;
            u.set(Some(release));
        }
    });

    let onboarded = data.read().profile.onboarded;
    let lang = app.lang();

    rsx! {
        style { {CSS} }
        div { class: "app", lang: lang.code(),
            div { class: "flag-stripe" }
            if !onboarded {
                pages::onboarding::Onboarding {}
            } else {
                div { class: "shell",
                    Nav {}
                    main { class: "content",
                        UpdateBanner {}
                        {
                            match page() {
                                Page::Dashboard => rsx! { pages::dashboard::Dashboard {} },
                                Page::Classes => rsx! { pages::classes::Classes {} },
                                Page::Class(id) => rsx! { pages::classes::ClassDetail { id } },
                                Page::Student(id) => rsx! { pages::student::StudentPage { id } },
                                Page::Grades(eval) => rsx! { pages::grades::Grades { evaluation: eval } },
                                Page::Documents => rsx! { pages::documents::Documents {} },
                                Page::Generator => rsx! { pages::generator::Generator {} },
                                Page::Planning => rsx! { pages::planning::Planning {} },
                                Page::Settings => rsx! { pages::settings::Settings {} },
                            }
                        }
                    }
                }
            }
            ToastView {}
        }
    }
}

#[component]
fn Nav() -> Element {
    let app = use_app_state();
    let current = (app.page)().nav_root();
    let items: [(&str, &str, Page); 7] = [
        ("dashboard", "home", Page::Dashboard),
        ("classes", "users", Page::Classes),
        ("grades", "edit", Page::Grades(None)),
        ("documents", "folder", Page::Documents),
        ("generator", "sparkles", Page::Generator),
        ("planning", "calendar", Page::Planning),
        ("settings", "settings", Page::Settings),
    ];
    let name = app.data.read().profile.display_name.clone();
    rsx! {
        nav { class: "nav",
            div { class: "brand",
                span { class: "logo", "i" }
                div {
                    strong { "iTeach" }
                    small { "{name}" }
                }
            }
            for (key, icon, page) in items {
                button {
                    key: "{key}",
                    class: if current == key { "nav-item active" } else { "nav-item" },
                    title: app.t(&format!("nav.{key}")),
                    onclick: move |_| app.go(page.clone()),
                    Icon { name: icon }
                    span { {app.t(&format!("nav.{key}"))} }
                }
            }
        }
    }
}

fn use_app_state() -> AppState {
    crate::state::use_app()
}

#[component]
fn UpdateBanner() -> Element {
    let app = use_app_state();
    let mut installing = use_signal(|| false);
    let Some(release) = (app.update)() else {
        return rsx! {};
    };
    let version = release.tag_name.clone();
    let download = release
        .asset_for_platform()
        .map(|a| a.browser_download_url.clone())
        .unwrap_or(release.html_url.clone());
    rsx! {
        div { class: "banner",
            Icon { name: "download" }
            span { {app.ta("update.available", &[("version", version.clone())])} }
            if platform::can_self_update() {
                button {
                    class: "btn primary small",
                    disabled: installing(),
                    onclick: move |_| async move {
                        installing.set(true);
                        #[cfg(feature = "desktop")]
                        match platform::install_update().await {
                            Ok(v) => app.notify(app.ta("update.installed", &[("version", v)])),
                            Err(e) => app.error(format!("{} ({e})", app.t("update.failed"))),
                        }
                        installing.set(false);
                    },
                    if installing() { {app.t("update.installing")} } else { {app.t("update.install")} }
                }
            }
            a { class: "btn small", href: "{download}", target: "_blank", {app.t("update.download")} }
            button {
                class: "btn ghost small",
                onclick: move |_| {
                    let mut u = app.update;
                    u.set(None);
                },
                "✕"
            }
        }
    }
}

#[component]
fn ToastView() -> Element {
    let app = use_app_state();
    let Some(t) = (app.toast)() else {
        return rsx! {};
    };
    rsx! {
        div {
            class: if t.error { "toast error" } else { "toast" },
            role: "status",
            onclick: move |_| {
                let mut toast = app.toast;
                toast.set(None);
            },
            "{t.message}"
        }
    }
}
