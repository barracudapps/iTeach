//! Centre de notifications : alertes (départ, événements, points à encoder,
//! suites à donner) et tâches. Les alertes urgentes déclenchent une
//! notification système sur ordinateur.

use crate::components::{Empty, Icon};
use crate::platform;
use crate::state::{use_app, AppState, Page};
use dioxus::prelude::*;
use iteach_core::model::new_id;
use iteach_core::reminders::{self, Alert, AlertKind, Task};

/// Alertes actuelles (recalculées à chaque « tic » de l'horloge de l'app).
pub fn current_alerts(app: &AppState) -> Vec<Alert> {
    let _ = (app.tick)();
    let data = app.data.read();
    reminders::compute(&data, platform::now(), data.profile.travel_mode)
}

/// Boucle de fond : recalcule toutes les 30 s et notifie les alertes urgentes nouvelles.
pub fn use_reminder_loop(app: AppState) {
    use_future(move || async move {
        let mut notified: std::collections::HashSet<String> = Default::default();
        platform::sleep_ms(3000).await;
        loop {
            let mut tick = app.tick;
            tick += 1;
            if !(app.locked)() && app.data.peek().profile.onboarded {
                let lang = app.lang();
                let alerts = {
                    let data = app.data.peek();
                    reminders::compute(&data, platform::now(), data.profile.travel_mode)
                };
                let enabled = app.data.peek().profile.notifications;
                for a in alerts.iter().filter(|a| a.urgent) {
                    if notified.insert(a.id.clone()) {
                        if enabled {
                            platform::system_notify(&a.title(lang), &a.body(lang));
                        }
                        app.notify(a.title(lang));
                    }
                }
            }
            platform::sleep_ms(30_000).await;
        }
    });
}

#[component]
pub fn NotificationBell() -> Element {
    let app = use_app();
    let mut open = use_signal(|| false);
    let alerts = current_alerts(&app);
    // Les tâches à échéance proche ou dépassée sont déjà des alertes.
    let count = alerts.len();
    rsx! {
        button {
            class: if count > 0 { "bell has" } else { "bell" },
            title: app.t("notif.title"),
            onclick: move |_| open.toggle(),
            Icon { name: "bell" }
            if count > 0 { span { class: "bell-count", "{count}" } }
        }
        if open() {
            div { class: "drawer-backdrop", onclick: move |_| open.set(false) }
            aside { class: "drawer",
                div { class: "row-main",
                    h2 { {app.t("notif.title")} }
                    button { class: "btn ghost small", onclick: move |_| open.set(false), "✕" }
                }
                if alerts.is_empty() { Empty { text: app.t("notif.empty"), illustration: "success" } }
                ul { class: "rows",
                    for a in alerts.iter() {
                        AlertRow { key: "{a.id}", alert: a.clone(), on_open: move |_| open.set(false) }
                    }
                }
                Tasks {}
                p { class: "muted small", {app.t("notif.help")} }
            }
        }
    }
}

#[component]
fn AlertRow(alert: Alert, on_open: EventHandler<()>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let id = alert.id.clone();
    let target = alert.target.clone();
    let kind = alert.kind;
    rsx! {
        li { class: if alert.urgent { "alert-row urgent" } else { "alert-row" },
            div { class: "row-main",
                span { class: "clickable",
                    onclick: move |_| {
                        let page = match (kind, target.clone()) {
                            (AlertKind::GradesMissing, Some(t)) => Some(Page::Grades(Some(t))),
                            (AlertKind::FollowUp | AlertKind::PiaReview, Some(t)) => Some(Page::Student(t)),
                            (AlertKind::Departure | AlertKind::EventSoon | AlertKind::OutingTomorrow, _) => Some(Page::Planning),
                            (AlertKind::AttendanceWarning | AlertKind::AttendanceReport, _) => Some(Page::Attendance),
                            (AlertKind::OutingConsents, _) => Some(Page::Agenda),
                            _ => None,
                        };
                        if let Some(p) = page { app.go(p); on_open.call(()); }
                    },
                    Icon { name: kind.icon() } " " strong { {alert.title(lang)} }
                }
                button { class: "btn ghost small", title: app.t("notif.dismiss"), onclick: move |_| app.mutate(|d| d.dismissed_alerts.push(id.clone())), "✕" }
            }
            small { class: "muted", {alert.body(lang)} }
        }
    }
}

/// Liste de tâches avec échéance (rappels).
#[component]
pub fn Tasks() -> Element {
    let app = use_app();
    let mut title = use_signal(String::new);
    let mut due = use_signal(String::new);
    let mut tasks: Vec<Task> = app.data.read().tasks.clone();
    tasks.sort_by_key(|t| (t.done, t.due.is_none(), t.due));
    let now = platform::now();
    rsx! {
        h3 { {app.t("notif.tasks")} }
        ul { class: "rows tasks",
            for t in tasks.iter() {
                {
                    let (id1, id2) = (t.id.clone(), t.id.clone());
                    let late = !t.done && t.due.is_some_and(|d| d < now);
                    rsx! {
                        li { key: "{t.id}", class: if t.done { "done" } else { "" },
                            div { class: "row-main",
                                label { class: "inline",
                                    input { r#type: "checkbox", checked: t.done, onchange: move |_| app.mutate(|d| if let Some(x) = d.tasks.iter_mut().find(|x| x.id == id1) { x.done = !x.done }) }
                                    span { "{t.title}" }
                                }
                                button { title: app.t("common.delete"), "aria-label": app.t("common.delete"), class: "btn ghost small danger", onclick: move |_| app.mutate_undoable(app.t("toast.deleted"), |d| d.tasks.retain(|x| x.id != id2)), Icon { name: "trash" } }
                            }
                            if let Some(d) = t.due { small { class: if late { "bad" } else { "muted" }, {d.format("%d/%m/%Y %H:%M").to_string()} } }
                        }
                    }
                }
            }
        }
        div { class: "row",
            input { class: "grow", placeholder: app.t("notif.task_placeholder"), value: "{title}", oninput: move |e| title.set(e.value()),
                onkeydown: move |e| if e.key() == Key::Enter && !title().trim().is_empty() { add_task(&app, &title(), &due()); title.set(String::new()); } }
            input { r#type: "datetime-local", value: "{due}", oninput: move |e| due.set(e.value()) }
            button { class: "btn", disabled: title().trim().is_empty(), onclick: move |_| { add_task(&app, &title(), &due()); title.set(String::new()); due.set(String::new()); }, Icon { name: "plus" } }
        }
    }
}

fn add_task(app: &AppState, title: &str, due: &str) {
    let t = Task {
        id: new_id(),
        title: title.trim().to_string(),
        due: chrono::NaiveDateTime::parse_from_str(due, "%Y-%m-%dT%H:%M").ok(),
        done: false,
        class_id: None,
        created: platform::now(),
    };
    app.mutate(|d| d.tasks.push(t));
}
