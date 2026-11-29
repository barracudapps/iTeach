//! Sauvegardes automatiques locales et synchronisation par dossier partagé
//! (iCloud Drive, OneDrive, Google Drive, Dropbox). Voir `iteach_core::sync`.
//!
//! La synchronisation exige un mot de passe (données chiffrées) : le fichier
//! déposé dans le dossier partagé est chiffré comme une sauvegarde manuelle.

use crate::components::{Card, Icon};
use crate::platform;
use crate::state::{use_app, AppState, Page, RemotePrompt};
use chrono::{DateTime, Local, Utc};
use dioxus::prelude::*;
use iteach_core::model::new_id;
use iteach_core::storage::Store;
use iteach_core::sync::{self, SyncDecision, SyncHeader, SyncState};
use std::path::PathBuf;

/// La sélection d'un dossier partagé n'a de sens que sur ordinateur.
const DESKTOP: bool = cfg!(feature = "desktop");
/// Une vérification du dossier partagé toutes les N « tics » (30 s) : 5 minutes.
const CHECK_EVERY_TICKS: u64 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Automatique : n'écrase jamais une version distante plus récente.
    Auto,
    /// Demandé par l'utilisateur : réaffiche une version ignorée.
    Manual,
    /// « Garder la mienne » : écrase la version distante.
    Force,
}

enum Outcome {
    Pushed(SyncHeader),
    Nothing,
    Remote(SyncHeader, bool),
    Err(String),
}

/// Texte d'erreur lisible pour un code de `iteach_core::sync`.
fn err_text(app: &AppState, code: &str) -> String {
    match code {
        "password_required" => app.t("sync.err_password_required"),
        "folder_missing" => app.t("sync.err_folder_missing"),
        "not_encrypted" => app.t("sync.err_not_encrypted"),
        "newer_format" => app.t("sync.err_newer_format"),
        "wrong_password" => app.t("sync.err_wrong_password"),
        other => other.to_string(),
    }
}

fn fmt_utc(s: &str) -> String {
    sync::parse_time(s)
        .map(|t| t.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string())
        .unwrap_or_else(|| s.to_string())
}

fn persist_state(app: &AppState, state: &SyncState) {
    let _ = state.save(app.store.peek().dir());
}

fn sync_enabled(app: &AppState) -> bool {
    let p = &app.data.peek().profile;
    p.sync_dir.as_deref().is_some_and(|d| !d.is_empty()) && !p.device_id.is_empty()
}

// ------------------------------------------------------------------ cycle de vie

/// Appelé après chaque enregistrement réussi des données.
pub fn after_save(app: &AppState) {
    let now = Utc::now();
    let mut rt = app.sync;
    {
        let mut w = rt.write();
        w.state.mark_local_save(now);
        persist_state(app, &w.state);
    }
    maybe_backup(*app);
    let ready = {
        let r = rt.peek();
        !r.busy && sync::debounce_ready(r.last_attempt, now)
    };
    if ready && sync_enabled(app) {
        run_cycle(*app, Mode::Auto);
    }
}

/// Sauvegarde automatique du jour si la dernière date de plus de 24 h.
fn maybe_backup(app: AppState) {
    if *app.locked.peek() || !app.data.peek().profile.onboarded {
        return;
    }
    let mut rt = app.sync;
    {
        let mut w = rt.write();
        if w.backup_busy || !sync::backup_due(&w.state, Utc::now()) {
            return;
        }
        w.backup_busy = true;
    }
    let store = app.store.peek().clone();
    let data = app.data.peek().clone();
    let today = platform::today();
    spawn(async move {
        let result = platform::blocking(move || {
            sync::write_backup(&store, &data, today).map_err(|e| e.to_string())
        })
        .await;
        let mut w = rt.write();
        w.backup_busy = false;
        if let Ok(Ok(_)) = result {
            w.state.last_backup_at = Some(sync::stamp(Utc::now()));
            persist_state(&app, &w.state);
        }
    });
}

/// Sauvegarde immédiate (bouton).
fn backup_now(app: AppState) {
    let store = app.store.peek().clone();
    let data = app.data.peek().clone();
    let today = platform::today();
    let mut rt = app.sync;
    spawn(async move {
        let result = platform::blocking(move || {
            sync::write_backup(&store, &data, today).map_err(|e| e.to_string())
        })
        .await;
        match result {
            Ok(Ok(_)) => {
                let mut w = rt.write();
                w.state.last_backup_at = Some(sync::stamp(Utc::now()));
                persist_state(&app, &w.state);
                drop(w);
                app.notify(app.t("sync.backup_done"));
            }
            Ok(Err(e)) | Err(e) => app.error(format!("{} ({e})", app.t("sync.backup_error"))),
        }
    });
}

/// Vérifie le dossier partagé et envoie nos modifications si c'est sûr.
pub fn run_cycle(app: AppState, mode: Mode) {
    if *app.locked.peek() || !sync_enabled(&app) || !app.store.peek().is_unlocked() {
        return;
    }
    let profile = app.data.peek().profile.clone();
    let dir = PathBuf::from(profile.sync_dir.clone().unwrap_or_default());
    let mut rt = app.sync;
    {
        let mut w = rt.write();
        if w.busy {
            return;
        }
        w.busy = true;
        w.last_attempt = Some(Utc::now());
        if mode == Mode::Manual {
            w.state.dismissed_remote_at = None;
        }
        if mode != Mode::Auto {
            w.error = None;
        }
    }
    let now = Utc::now();
    let store = app.store.peek().clone();
    let data = app.data.peek().clone();
    let state = rt.peek().state.clone();
    let (id, name) = (profile.device_id.clone(), profile.device_name.clone());
    spawn(async move {
        let outcome = platform::blocking(move || {
            cycle_blocking(&store, &dir, &id, &name, &data, &state, mode, now)
        })
        .await
        .unwrap_or_else(Outcome::Err);
        let mut message = None;
        {
            let mut w = rt.write();
            w.busy = false;
            match outcome {
                Outcome::Pushed(h) => {
                    w.state.mark_synced(&h.saved_at);
                    w.remote = Some(h);
                    w.error = None;
                    persist_state(&app, &w.state);
                    if mode != Mode::Auto {
                        message = Some((
                            false,
                            app.t(if mode == Mode::Force {
                                "sync.kept"
                            } else {
                                "sync.sent"
                            }),
                        ));
                    }
                }
                Outcome::Nothing => {
                    if mode == Mode::Manual {
                        message = Some((false, app.t("sync.up_to_date")));
                    }
                }
                Outcome::Remote(h, conflict) => {
                    w.remote = Some(h.clone());
                    if !w.state.is_dismissed(&h) {
                        w.prompt = Some(RemotePrompt {
                            header: h,
                            conflict,
                        });
                    }
                }
                Outcome::Err(e) => {
                    let text = err_text(&app, &e);
                    w.error = Some(text.clone());
                    if mode != Mode::Auto {
                        message = Some((true, format!("{} ({text})", app.t("sync.error"))));
                    }
                }
            }
        }
        match message {
            Some((true, m)) => app.error(m),
            Some((false, m)) => app.notify(m),
            None => {}
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn cycle_blocking(
    store: &Store,
    dir: &std::path::Path,
    id: &str,
    name: &str,
    data: &iteach_core::model::Data,
    state: &SyncState,
    mode: Mode,
    now: DateTime<Utc>,
) -> Outcome {
    let push = || match sync::push(store, dir, id, name, data, now) {
        Ok(h) => Outcome::Pushed(h),
        Err(e) => Outcome::Err(e),
    };
    match sync::read_remote_header(dir) {
        Err(e) => Outcome::Err(e),
        Ok(None) => push(),
        Ok(Some(h)) => match sync::decide(state, id, &h) {
            SyncDecision::UpToDate => {
                if mode == Mode::Force {
                    push()
                } else {
                    Outcome::Nothing
                }
            }
            SyncDecision::LocalNewer => push(),
            d @ (SyncDecision::RemoteNewer | SyncDecision::Conflict) => {
                if mode == Mode::Force {
                    push()
                } else {
                    Outcome::Remote(h, d == SyncDecision::Conflict)
                }
            }
        },
    }
}

// ------------------------------------------------------------------ dialogue racine

/// Pilote en arrière-plan (démarrage, horloge de l'app) et affiche l'invite
/// « Une version plus récente est disponible ».
#[component]
pub fn SyncPrompt() -> Element {
    let app = use_app();
    let mut password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);

    // Démarrage puis horloge de l'application (30 s).
    use_effect(move || {
        let _ = (app.tick)();
        if *app.locked.peek() {
            return;
        }
        let mut rt = app.sync;
        let (first, ticks, dirty) = {
            let mut w = rt.write();
            let first = !w.started;
            w.started = true;
            w.ticks += 1;
            (first, w.ticks, w.state.is_dirty())
        };
        if first {
            maybe_backup(app);
        }
        if !sync_enabled(&app) {
            return;
        }
        let ready = {
            let r = rt.peek();
            !r.busy && r.prompt.is_none() && sync::debounce_ready(r.last_attempt, Utc::now())
        };
        if ready && (first || dirty || ticks % CHECK_EVERY_TICKS == 0) {
            run_cycle(app, Mode::Auto);
        }
    });

    let Some(prompt) = app.sync.read().prompt.clone() else {
        return rsx! {};
    };
    let device = prompt.header.device_name.clone();
    let args = [
        ("device", device.clone()),
        ("date", fmt_utc(&prompt.header.saved_at)),
    ];

    let mut load = {
        move |_: ()| {
            if busy() {
                return;
            }
            busy.set(true);
            error.set(String::new());
            let store = app.store.peek().clone();
            let dir = PathBuf::from(app.data.peek().profile.sync_dir.clone().unwrap_or_default());
            let pw = password();
            let Some(header) = app.sync.peek().prompt.as_ref().map(|p| p.header.clone()) else {
                return;
            };
            spawn(async move {
                let result = platform::blocking(move || {
                    let pw = (!pw.is_empty()).then_some(pw.as_str());
                    sync::load_remote(&store, &dir, pw)
                })
                .await;
                busy.set(false);
                match result {
                    Ok(Ok((loaded, mut remote))) => {
                        let local = app.data.peek().clone();
                        sync::keep_device(&local.profile, &mut remote);
                        let (mut undo, mut data) = (app.undo, app.data);
                        undo.set(Some(local));
                        data.set(remote.clone());
                        if let Err(e) = app.store.peek().save(&remote) {
                            app.error(format!("{} ({e})", app.t("toast.save_error")));
                        }
                        let mut rt = app.sync;
                        {
                            let mut w = rt.write();
                            // Nos données correspondent maintenant à la version distante.
                            w.state.last_local_save_at = Some(loaded.saved_at.clone());
                            w.state.mark_synced(&loaded.saved_at);
                            w.prompt = None;
                            persist_state(&app, &w.state);
                        }
                        password.set(String::new());
                        app.go(Page::Dashboard);
                        app.notify_undoable(
                            app.ta("sync.loaded", &[("device", header.device_name)]),
                        );
                    }
                    Ok(Err(e)) | Err(e) => error.set(err_text(&app, &e)),
                }
            });
        }
    };

    let h_ignore = prompt.header.clone();
    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal card", role: "dialog",
                h2 { Icon { name: "refresh" } " " {app.t("sync.prompt_title")} }
                p { {app.ta("sync.prompt_newer", &args)} }
                if prompt.conflict {
                    p { class: "muted small", {app.t("sync.prompt_conflict")} }
                }
                input {
                    r#type: "password",
                    placeholder: app.t("sync.prompt_password"),
                    value: "{password}",
                    oninput: move |e| password.set(e.value()),
                    onkeydown: {
                        let mut load = load;
                        move |e: KeyboardEvent| if e.key() == Key::Enter { load(()) }
                    },
                }
                if !error().is_empty() {
                    p { class: "muted small", role: "alert", "{error}" }
                }
                div { class: "row end wrap",
                    button {
                        class: "btn ghost",
                        disabled: busy(),
                        onclick: move |_| {
                            let mut rt = app.sync;
                            let mut w = rt.write();
                            w.state.dismissed_remote_at = Some(h_ignore.saved_at.clone());
                            w.prompt = None;
                            persist_state(&app, &w.state);
                            password.set(String::new());
                            error.set(String::new());
                        },
                        {app.t("sync.ignore")}
                    }
                    if prompt.conflict {
                        button {
                            class: "btn",
                            disabled: busy(),
                            onclick: move |_| {
                                let mut rt = app.sync;
                                rt.write().prompt = None;
                                run_cycle(app, Mode::Force);
                            },
                            {app.t("sync.keep_mine")}
                        }
                    }
                    button { class: "btn primary", disabled: busy(), onclick: move |_| load(()), {app.t("sync.load")} }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ carte des paramètres

#[component]
pub fn SyncCard() -> Element {
    let app = use_app();
    let profile = app.data.read().profile.clone();
    let rt = app.sync.read().clone();
    let encrypted = app.store.read().is_unlocked();
    let enabled = profile.sync_dir.as_deref().is_some_and(|d| !d.is_empty());
    let mut folder = use_signal(|| profile.sync_dir.clone().unwrap_or_default());
    let mut confirm = use_signal(|| None::<String>);
    let mut restore_pw = use_signal(String::new);
    let mut need_pw = use_signal(|| false);

    let backups = sync::list_backups(&app.store.read());

    let status = if !enabled {
        app.t("sync.status_off")
    } else if let Some(at) = &rt.state.last_sync_at {
        app.ta("sync.status_last", &[("date", fmt_utc(at))])
    } else {
        app.t("sync.status_never")
    };

    let enable = move |_| {
        let path = folder().trim().to_string();
        if !app.store.peek().is_unlocked() {
            app.error(app.t("sync.err_password_required"));
            return;
        }
        if path.is_empty() || !std::path::Path::new(&path).is_dir() {
            app.error(app.t("sync.err_folder_missing"));
            return;
        }
        app.mutate(|d| {
            if d.profile.device_id.is_empty() {
                d.profile.device_id = new_id();
            }
            d.profile.device_name = sync::clean_device_name(&d.profile.device_name);
            d.profile.sync_dir = Some(path);
        });
        app.notify(app.t("sync.enabled"));
        let mut r = app.sync;
        r.write().ticks = 0;
        run_cycle(app, Mode::Manual);
    };

    let restore = move |name: String, date: String| {
        let store = app.store.peek().clone();
        let pw = restore_pw();
        spawn(async move {
            let n = name.clone();
            let result = platform::blocking(move || {
                sync::read_backup(&store, &n, (!pw.is_empty()).then_some(pw.as_str()))
            })
            .await;
            match result {
                Ok(Ok(mut restored)) => {
                    let local = app.data.peek().clone();
                    sync::keep_device(&local.profile, &mut restored);
                    let (mut undo, mut data) = (app.undo, app.data);
                    undo.set(Some(local));
                    data.set(restored);
                    app.save();
                    confirm.set(None);
                    need_pw.set(false);
                    restore_pw.set(String::new());
                    app.notify_undoable(app.ta("sync.restored", &[("date", date)]));
                }
                Ok(Err(e)) | Err(e) => {
                    need_pw.set(true);
                    app.error(format!(
                        "{} ({})",
                        app.t("sync.restore_error"),
                        err_text(&app, &e)
                    ));
                }
            }
        });
    };

    rsx! {
        Card { title: app.t("sync.title"),
            h3 { {app.t("sync.backups_title")} }
            p { class: "muted small", {app.t("sync.backups_help")} }
            if backups.is_empty() {
                p { class: "muted", {app.t("sync.backups_empty")} }
            }
            for b in backups.iter().take(12).cloned() {
                {
                    let date = b.date.format("%d/%m/%Y").to_string();
                    let asking = confirm().as_deref() == Some(b.name.as_str());
                    let name = b.name.clone();
                    let name2 = b.name.clone();
                    let (d1, d2) = (date.clone(), date.clone());
                    rsx! {
                        div { key: "{b.name}", class: "row wrap",
                            strong { "{date}" }
                            span { class: "muted small", {app.ta("sync.backup_size", &[("size", (b.size.div_ceil(1024)).to_string())])} }
                            if asking {
                                span { class: "small", {app.ta("sync.restore_confirm", &[("date", d1)])} }
                                if need_pw() {
                                    input {
                                        r#type: "password",
                                        placeholder: app.t("sync.restore_password"),
                                        value: "{restore_pw}",
                                        oninput: move |e| restore_pw.set(e.value()),
                                    }
                                }
                                button { class: "btn primary small", onclick: move |_| restore(name.clone(), d2.clone()), {app.t("common.confirm")} }
                                button { class: "btn ghost small", onclick: move |_| { confirm.set(None); need_pw.set(false); }, {app.t("common.cancel")} }
                            } else {
                                button { class: "btn small", onclick: move |_| confirm.set(Some(name2.clone())), Icon { name: "upload" } {app.t("sync.restore")} }
                            }
                        }
                    }
                }
            }
            div { class: "row",
                button { class: "btn", onclick: move |_| backup_now(app), Icon { name: "download" } {app.t("sync.backup_now")} }
            }

            h3 { {app.t("sync.folder_title")} }
            p { class: "muted small", {app.t("sync.folder_help")} }
            if !DESKTOP {
                p { class: "muted", {app.t("sync.folder_mobile")} }
            } else {
                if !encrypted {
                    p { class: "muted", role: "alert", Icon { name: "lock" } " " {app.t("sync.folder_why_password")} }
                }
                label { class: "field",
                    span { {app.t("sync.folder_label")} }
                    input {
                        value: "{folder}",
                        disabled: enabled,
                        placeholder: app.t("sync.folder_placeholder"),
                        oninput: move |e| folder.set(e.value()),
                    }
                }
                label { class: "field",
                    span { {app.t("sync.device_name")} }
                    input {
                        value: "{profile.device_name}",
                        maxlength: "60",
                        onchange: move |e| app.mutate(|d| d.profile.device_name = sync::clean_device_name(&e.value())),
                    }
                }
                p { class: "muted", "{status}" }
                if enabled && rt.state.is_dirty() {
                    p { class: "muted small", {app.t("sync.status_pending")} }
                }
                if let Some(h) = rt.remote.as_ref().filter(|h| rt.state.is_dismissed(h)) {
                    p { class: "muted small", {app.ta("sync.status_ignored", &[("device", h.device_name.clone())])} }
                }
                if let Some(e) = &rt.error {
                    p { class: "muted small", role: "alert", {format!("{} ({e})", app.t("sync.error"))} }
                }
                div { class: "row wrap",
                    if enabled {
                        button { class: "btn", disabled: rt.busy, onclick: move |_| run_cycle(app, Mode::Manual),
                            Icon { name: "refresh" }
                            if rt.busy { {app.t("sync.checking")} } else { {app.t("sync.check_now")} }
                        }
                        button { class: "btn", disabled: rt.busy, onclick: move |_| run_cycle(app, Mode::Force), {app.t("sync.send_now")} }
                        button {
                            class: "btn ghost",
                            onclick: move |_| {
                                app.mutate(|d| d.profile.sync_dir = None);
                                app.notify(app.t("sync.disabled"));
                            },
                            {app.t("sync.disable")}
                        }
                    } else {
                        button { class: "btn primary", disabled: !encrypted, onclick: enable, {app.t("sync.enable")} }
                    }
                }
            }
        }
    }
}
