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

const CSS: &str = concat!(
    include_str!("../assets/style.css"),
    include_str!("../assets/live.css"),
    include_str!("../assets/direction.css"),
    include_str!("../assets/agenda.css"),
    include_str!("../assets/seating.css"),
    include_str!("../assets/palette.css"),
    include_str!("../assets/attendance.css"),
    include_str!("../assets/behaviour.css"),
    include_str!("../assets/journal.css"),
    include_str!("../assets/worktime.css"),
    include_str!("../assets/meetings.css"),
    include_str!("../assets/rubric.css"),
    include_str!("../assets/progression.css"),
    include_str!("../assets/pia.css"),
    include_str!("../assets/messages.css"),
    include_str!("../assets/bulletin.css"),
    include_str!("../assets/outing.css"),
    include_str!("../assets/risk.css"),
    include_str!("../assets/substitute.css"),
    include_str!("../assets/animations.css")
);

fn initial_data(store: &Store) -> (Data, Option<String>, bool) {
    // Données chiffrées : on attend le mot de passe (écran de verrouillage).
    if store.is_encrypted() {
        return (Data::default(), None, true);
    }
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
    // `ITEACH_THEME=light|dark|auto` (captures d'écran).
    if let Ok(t) = std::env::var("ITEACH_THEME") {
        data.profile.theme = iteach_core::model::Theme::from_id(&t);
    }
    (data, error, false)
}

#[component]
pub fn Root() -> Element {
    // `ITEACH_SCROLL=<px>` : position de défilement initiale (captures d'écran).
    use_effect(|| {
        if let Ok(y) = std::env::var("ITEACH_SCROLL") {
            document::eval(&format!(
                "setTimeout(()=>document.querySelector('main')?.scrollTo(0,{}),900)",
                y.parse::<u32>().unwrap_or(0)
            ));
        }
    });
    let store = use_signal(Store::default_location);
    let loaded = use_hook(|| initial_data(&store.peek()));
    let data = use_signal(|| loaded.0.clone());
    let page = use_signal(|| Page::from_env(&loaded.0));
    let toast = use_signal(|| None);
    let update = use_signal(|| None);
    let locked = use_signal(|| loaded.2);
    let pending_import = use_signal(|| None);
    let pending_link = use_signal(|| None);
    let incoming_gradebook = use_signal(|| None);
    let exchange = use_signal(crate::state::ExchangeRuntime::default);
    let tick = use_signal(|| 0u64);
    let undo = use_signal(|| None);
    let sync = use_signal(|| crate::state::SyncRuntime {
        state: iteach_core::sync::SyncState::load(store.peek().dir()),
        ..Default::default()
    });
    let tour = use_signal(|| {
        (loaded.0.profile.onboarded
            && !loaded.0.profile.tutorial_done
            && std::env::var("ITEACH_DEMO").is_err())
        .then_some(0)
    });
    let app = use_context_provider(|| AppState {
        data,
        page,
        store,
        toast,
        update,
        locked,
        pending_import,
        pending_link,
        incoming_gradebook,
        exchange,
        tick,
        tour,
        undo,
        sync,
    });
    pages::notifications::use_reminder_loop(app);

    use_hook(move || {
        if let Some(e) = loaded.1.clone() {
            app.error(format!("{} ({e})", app.t("toast.load_error")));
        }
        // Lien iteach:// passé au lancement (Windows, Linux). Bureau seulement :
        // sur Android, l'app est une bibliothèque chargée par la JVM et
        // `std::env::args()` lit un argv invalide (plantage au démarrage).
        #[cfg(feature = "desktop")]
        if let Some(link) = std::env::args()
            .skip(1)
            .find(|a| a.starts_with("iteach://"))
        {
            app.open_link(&link);
        }
    });

    // Liens iteach:// ouverts pendant l'exécution (macOS, iOS).
    #[cfg(feature = "desktop")]
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        if let dioxus::desktop::tao::event::Event::Opened { urls } = event {
            if let Some(u) = urls.first() {
                app.open_link(u.as_str());
            }
        }
    });
    #[cfg(all(feature = "mobile", not(feature = "desktop")))]
    dioxus::mobile::use_wry_event_handler(move |event, _| {
        if let dioxus::mobile::tao::event::Event::Opened { urls } = event {
            if let Some(u) = urls.first() {
                app.open_link(u.as_str());
            }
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
        div { class: "app", lang: lang.code(), "data-theme": app.data.read().profile.theme.id(), style: format!("zoom: {}%", app.data.read().profile.text_scale.clamp(80, 150)),
            div { class: "flag-stripe" }
            if locked() {
                LockScreen {}
            } else if !onboarded {
                pages::onboarding::Onboarding {}
            } else {
                div { class: "shell",
                    a { class: "skip-link", href: "#main-content", {app.t("common.skip_to_content")} }
                    Nav {}
                    main { class: "content", id: "main-content", tabindex: "-1",
                        div { class: "topbar",
                            button { class: "searchbar", onclick: move |_| pages::palette::open_palette(),
                                Icon { name: "search" }
                                span { {app.t("palette.open_hint")} }
                                kbd { "Ctrl K" }
                            }
                            pages::notifications::NotificationBell {}
                        }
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
                                Page::InClass => rsx! { pages::live::InClass {} },
                                Page::Attendance => rsx! { pages::attendance::Attendance {} },
                                Page::Behaviour => rsx! { pages::behaviour::Behaviour {} },
                                Page::Journal => rsx! { pages::journal::Journal {} },
                                Page::Worktime => rsx! { pages::worktime::Worktime {} },
                                Page::Meetings => rsx! { pages::meetings::Meetings {} },
                                Page::Progression => rsx! { pages::progression::Progression {} },
                                Page::Substitute => rsx! { pages::substitute::Substitute {} },
                                Page::Agenda => rsx! { pages::agenda::Agenda {} },
                                Page::Direction => rsx! { pages::direction::Direction {} },
                                Page::Settings => rsx! { pages::settings::Settings {} },
                            }
                        }
                    }
                }
                ImportDialog {}
                pages::exchange::ExchangeDialogs {}
                pages::sync::SyncPrompt {}
                pages::palette::CommandPalette {}
                pages::tutorial::Tour {}
            }
            ToastView {}
        }
    }
}

/// Écran de verrouillage : les données chiffrées attendent le mot de passe.
#[component]
fn LockScreen() -> Element {
    let app = use_app_state();
    let mut password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut unlock = move || {
        let pw = password();
        if pw.is_empty() || busy() {
            return;
        }
        busy.set(true);
        let mut store = app.store.peek().clone();
        spawn(async move {
            // Argon2id est volontairement coûteux : calcul hors du fil de l'interface.
            let result = platform::blocking(move || store.unlock(&pw).map(|d| (store, d))).await;
            busy.set(false);
            match result {
                Ok(Ok((store, data))) => {
                    let (mut s, mut d, mut l) = (app.store, app.data, app.locked);
                    s.set(store);
                    d.set(data);
                    l.set(false);
                    password.set(String::new());
                }
                _ => app.error(app.t("security.wrong_password")),
            }
        });
    };
    rsx! {
        div { class: "onboarding",
            div { class: "onboarding-card lock-card",
                div { class: "hero",
                    span { class: "logo big", Icon { name: "lock" } }
                    h1 { {app.t("security.locked_title")} }
                    p { class: "muted", {app.t("security.locked_text")} }
                }
                input {
                    r#type: "password",
                    autofocus: true,
                    placeholder: app.t("security.password"),
                    value: "{password}",
                    oninput: move |e| password.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { unlock() },
                }
                div { class: "row end",
                    button { class: "btn primary", disabled: busy(), onclick: move |_| unlock(),
                        if busy() { {app.t("security.unlocking")} } else { {app.t("security.unlock")} }
                    }
                }
                p { class: "muted small", {app.t("security.forgot")} }
            }
        }
    }
}

/// Confirmation avant d'importer un horaire reçu par lien (jamais d'import silencieux).
#[component]
fn ImportDialog() -> Element {
    let app = use_app_state();
    let Some(sched) = (app.pending_import)() else {
        return rsx! {};
    };
    let lang = app.lang();
    let days: Vec<String> = {
        let mut d: Vec<u8> = sched.slots.iter().map(|s| s.d).collect();
        d.sort_unstable();
        d.dedup();
        d.into_iter()
            .map(|w| iteach_core::i18n::weekday_name(lang, w))
            .collect()
    };
    let schools: Vec<String> = sched.schools.iter().map(|s| s.n.clone()).collect();
    let s2 = sched.clone();
    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal card", role: "dialog",
                h2 { Icon { name: "calendar" } " " {app.t("import.title")} }
                p { {app.ta("import.summary", &[("from", sched.from.clone()), ("owner", sched.owner.clone()), ("count", sched.slots.len().to_string())])} }
                p { class: "muted small", {format!("{} · {}", days.join(", "), schools.join(", "))} }
                p { class: "muted small", {app.t("import.replace_note")} }
                div { class: "row end",
                    button { class: "btn ghost", onclick: move |_| { let mut p = app.pending_import; p.set(None); }, {app.t("common.cancel")} }
                    button {
                        class: "btn primary",
                        onclick: move |_| {
                            let mut summary = None;
                            app.mutate(|d| summary = Some(iteach_core::share::import_schedule(d, &s2)));
                            if let Some(s) = summary {
                                app.notify(app.ta("import.done", &[("added", s.added_slots.to_string()), ("replaced", s.replaced_slots.to_string())]));
                            }
                            let mut p = app.pending_import;
                            p.set(None);
                            app.go(Page::Planning);
                        },
                        {app.t("import.confirm")}
                    }
                }
            }
        }
    }
}

#[component]
fn Nav() -> Element {
    let app = use_app_state();
    let current = (app.page)().nav_root();
    let focus = pages::tutorial::focus_key(&app);
    let mut items: Vec<(&str, &str, Page)> = vec![
        ("dashboard", "home", Page::Dashboard),
        ("classes", "users", Page::Classes),
        ("grades", "edit", Page::Grades(None)),
        ("live", "zap", Page::InClass),
        ("attendance", "check", Page::Attendance),
        ("behaviour", "shield", Page::Behaviour),
        ("journal", "book", Page::Journal),
        ("worktime", "clock", Page::Worktime),
        ("meetings", "users", Page::Meetings),
        ("progression", "layers", Page::Progression),
        ("substitute", "share", Page::Substitute),
        ("agenda", "calendar", Page::Agenda),
        ("documents", "folder", Page::Documents),
        ("generator", "sparkles", Page::Generator),
        ("planning", "car", Page::Planning),
    ];
    if app.data.read().profile.direction_mode {
        items.push(("direction", "grid", Page::Direction));
    }
    items.push(("settings", "settings", Page::Settings));
    let name = app.data.read().profile.display_name.clone();
    let mut more = use_signal(|| false);
    // Mobile : 4 entrées dans la barre du bas, les autres dans « Plus ».
    const PRIMARY: [&str; 4] = ["dashboard", "classes", "grades", "live"];
    let secondary_active = !PRIMARY.contains(&current);
    rsx! {
        nav { class: "nav",
            div { class: "brand",
                span { class: "logo", "i" }
                div {
                    strong { "iTeach" }
                    small { "{name}" }
                }
                button { class: "btn ghost small help-btn", title: app.t("tour.replay"), onclick: move |_| pages::tutorial::start(&app), Icon { name: "help" } }
            }
            for (key, icon, page) in items.iter().cloned() {
                button {
                    key: "{key}",
                    class: format!(
                        "nav-item{}{}{}",
                        if current == key { " active" } else { "" },
                        if focus == Some(key) { " tour-focus" } else { "" },
                        if PRIMARY.contains(&key) { "" } else { " secondary" }
                    ),
                    title: app.t(&format!("nav.{key}")),
                    onclick: move |_| { more.set(false); app.go(page.clone()) },
                    Icon { name: icon }
                    span { {app.t(&format!("nav.{key}"))} }
                }
            }
            button {
                class: if secondary_active { "nav-item more-btn active" } else { "nav-item more-btn" },
                onclick: move |_| more.toggle(),
                Icon { name: "grid" }
                span { {app.t("nav.more")} }
            }
            if more() {
                div { class: "sheet-backdrop", onclick: move |_| more.set(false) }
                div { class: "sheet",
                    for (key, icon, page) in items.iter().filter(|(k, _, _)| !PRIMARY.contains(k)).cloned() {
                        button {
                            key: "{key}",
                            class: if current == key { "sheet-item active" } else { "sheet-item" },
                            onclick: move |_| { more.set(false); app.go(page.clone()) },
                            Icon { name: icon }
                            span { {app.t(&format!("nav.{key}"))} }
                        }
                    }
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
            span { "{t.message}" }
            if t.undo {
                button {
                    class: "toast-undo",
                    onclick: move |e| {
                        e.stop_propagation();
                        app.undo_last();
                    },
                    {app.t("toast.undo")}
                }
            }
        }
    }
}
