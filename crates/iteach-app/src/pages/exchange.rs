//! Échange de points à la demande entre enseignants et direction.
//!
//! Demande par lien (sans donnée d'élève) → approbation de l'enseignant → relevé minimisé
//! transmis sur le réseau local (serveur à usage unique, chiffré) ou par fichier chiffré →
//! réception : vue Direction ou fusion dans une de mes classes.

use crate::components::{Card, Icon, Select};
use crate::platform;
use crate::state::{use_app, ActiveOffer};
use dioxus::prelude::*;
use iteach_core::exchange::{
    self, fold_name, Gradebook, GradesOffer, GradesRequest, Link, MergeOptions,
};
use iteach_core::exchange_server::{OfferStatus, OneShotServer};
use iteach_core::i18n::{fmt_number, fmt_percent};
use iteach_core::model::GradeValue;
use iteach_core::{share, stats};
use std::sync::{Arc, Mutex};

fn copy_to_clipboard(text: &str) {
    document::eval(&format!(
        "navigator.clipboard.writeText({})",
        serde_json::to_string(text).unwrap_or_default()
    ));
}

fn device_name() -> Option<String> {
    ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok())
        .filter(|s| !s.trim().is_empty())
}

/// Lien affiché avec Copier / SMS / e-mail.
#[component]
fn LinkActions(link: String, sms: String, subject: String, body: String) -> Element {
    let app = use_app();
    let copy = link.clone();
    let mail = format!(
        "mailto:?subject={}&body={}",
        platform::url_encode(&subject),
        platform::url_encode(&body)
    );
    rsx! {
        input { class: "grow", readonly: true, value: "{link}" }
        div { class: "row",
            button {
                class: "btn",
                onclick: move |_| {
                    copy_to_clipboard(&copy);
                    app.notify(app.t("generator.copied"));
                },
                Icon { name: "link" }
                {app.t("exchange.copy")}
            }
            a { class: "btn", href: share::sms_link("", &sms), target: "_blank",
                Icon { name: "message" }
                {app.t("exchange.sms")}
            }
            a { class: "btn", href: "{mail}", target: "_blank",
                Icon { name: "mail" }
                {app.t("exchange.mail")}
            }
        }
    }
}

// ───────────────────────────── Carte « Échange de points » ─────────────────────────────

#[component]
pub fn ExchangeCard() -> Element {
    let app = use_app();
    let mut name = use_signal(|| app.data.peek().profile.display_name.clone());
    let mut class = use_signal(String::new);
    let mut period = use_signal(String::new);
    let mut link = use_signal(|| None::<(String, String)>);
    let classes: Vec<String> = app
        .data
        .read()
        .classes
        .iter()
        .map(|c| c.name.clone())
        .collect();
    let can = !name().trim().is_empty() && !class().trim().is_empty();
    let offers = app.exchange.read().offers.clone();
    let received: Vec<String> = app
        .data
        .read()
        .received_gradebooks
        .iter()
        .map(|r| r.gradebook.id.clone())
        .collect();
    rsx! {
        Card { title: app.t("exchange.title"),
            p { class: "muted small", {app.t("exchange.intro")} }
            p { class: "warn small", {app.t("exchange.link_warning")} }
            h3 { {app.t("exchange.request_title")} }
            p { class: "muted small", {app.t("exchange.request_help")} }
            datalist { id: "ex-classes",
                for c in classes {
                    option { key: "{c}", value: "{c}" }
                }
            }
            div { class: "row",
                input { class: "grow", placeholder: app.t("exchange.requester"), value: "{name}", oninput: move |e| name.set(e.value()) }
                input { class: "grow", list: "ex-classes", placeholder: app.t("exchange.class"), value: "{class}", oninput: move |e| class.set(e.value()) }
                input { class: "grow", placeholder: app.t("exchange.period"), value: "{period}", oninput: move |e| period.set(e.value()) }
                button {
                    class: "btn primary",
                    disabled: !can,
                    onclick: move |_| {
                        let r = exchange::new_request(&name(), &class(), &period());
                        let l = exchange::encode_request(&r);
                        let body = app.ta(
                            "exchange.request_body",
                            &[("from", r.from.clone()), ("class", r.class.clone()), ("link", l.clone())],
                        );
                        link.set(Some((l, body)));
                    },
                    Icon { name: "share" }
                    {app.t("exchange.create_link")}
                }
            }
            if let Some((l, body)) = link() {
                p { class: "muted small", {app.t("exchange.link_ready")} }
                LinkActions { link: l, sms: body.clone(), subject: app.t("exchange.request_subject"), body }
            }
        }
        if !offers.is_empty() {
            Card { title: app.t("exchange.offers_title"),
                p { class: "muted small", {app.t("exchange.offers_help")} }
                for o in offers {
                    OfferRow { key: "{o.id}", offer: o }
                }
            }
        }
        if !received.is_empty() {
            Card { title: app.t("exchange.received_title"),
                p { class: "muted small", {app.t("exchange.received_help")} }
                for id in received {
                    ReceivedRow { key: "{id}", id }
                }
            }
        }
    }
}

/// Offre en cours : état, compte à rebours, arrêt.
#[component]
fn OfferRow(offer: ActiveOffer) -> Element {
    let app = use_app();
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            platform::sleep_ms(1000).await;
            tick += 1;
        }
    });
    let _ = tick();
    let (status, left) = {
        let s = offer.server.lock().unwrap_or_else(|e| e.into_inner());
        (s.status(), s.remaining_secs())
    };
    let label = match status {
        OfferStatus::Waiting => app.ta(
            "exchange.offer_waiting",
            &[("time", format!("{}:{:02}", left / 60, left % 60))],
        ),
        OfferStatus::Delivered => app.t("exchange.offer_delivered"),
        OfferStatus::Expired => app.t("exchange.offer_expired"),
        OfferStatus::Stopped => app.t("exchange.offer_stopped"),
    };
    let (id, server) = (offer.id.clone(), offer.server.clone());
    let sms = app.ta(
        "exchange.offer_body",
        &[("class", offer.class.clone()), ("link", offer.link.clone())],
    );
    rsx! {
        div { class: "card inner",
            div { class: "row",
                strong { class: "grow", "{offer.class}" }
                span { class: if status == OfferStatus::Waiting { "pill" } else { "pill muted" }, "{label}" }
                button {
                    class: "btn small",
                    onclick: move |_| {
                        server.lock().unwrap_or_else(|e| e.into_inner()).stop();
                        let mut rt = app.exchange;
                        rt.write().offers.retain(|o| o.id != id);
                    },
                    Icon { name: "trash" }
                    if status == OfferStatus::Waiting { {app.t("exchange.stop")} } else { {app.t("exchange.remove")} }
                }
            }
            if status == OfferStatus::Waiting {
                LinkActions { link: offer.link.clone(), sms: sms.clone(), subject: app.t("exchange.offer_subject"), body: sms }
            }
        }
    }
}

/// Relevé reçu (vue Direction) : tableau élèves × évaluations, moyennes en %.
#[component]
fn ReceivedRow(id: String) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut open = use_signal(|| false);
    let found = app
        .data
        .read()
        .received_gradebooks
        .iter()
        .find(|r| r.gradebook.id == id)
        .cloned();
    let Some(r) = found else {
        return rsx! {};
    };
    let gb = r.gradebook.clone();
    let title = app.ta(
        "exchange.received_from",
        &[
            ("from", gb.from_name.clone()),
            ("class", gb.class_label.clone()),
            ("date", r.received_at.format("%d/%m/%Y").to_string()),
        ],
    );
    let period = gb.period.clone().unwrap_or_default();
    let n = gb.summary();
    let (merge_gb, del_id) = (gb.clone(), id.clone());

    // Cellules calculées avec `stats` (moyenne = méthode belge des totaux de points).
    let tmp = exchange::as_data(&gb);
    let filter = stats::Filter::default();
    let mut students = gb.students.clone();
    students.sort_by_key(|s| (s.last_name.to_lowercase(), s.first_name.to_lowercase()));
    let rows: Vec<(String, Vec<String>, String)> = if open() {
        students
            .iter()
            .map(|s| {
                let cells = gb
                    .evaluations
                    .iter()
                    .map(|e| match tmp.grade(&e.id, &s.key).map(|g| g.value) {
                        Some(GradeValue::Score(v)) => fmt_number(lang, v, 2),
                        Some(GradeValue::Absent) => app.t("grade.absent_short"),
                        Some(GradeValue::Excused) => app.t("grade.excused_short"),
                        None => "–".to_string(),
                    })
                    .collect();
                let avg = stats::student_average(&tmp, &s.key, &filter)
                    .map(|a| fmt_percent(lang, a))
                    .unwrap_or_else(|| "–".into());
                (
                    format!("{} {}", s.last_name.to_uppercase(), s.first_name),
                    cells,
                    avg,
                )
            })
            .collect()
    } else {
        vec![]
    };
    let class_avg = stats::class_average(&tmp, "gb", &filter)
        .map(|a| fmt_percent(lang, a))
        .unwrap_or_else(|| "–".into());
    let heads: Vec<(String, String)> = gb
        .evaluations
        .iter()
        .map(|e| {
            (
                format!("{} · {} · {}", e.subject, e.title, e.date.format("%d/%m")),
                format!("{} /{}", e.title, fmt_number(lang, e.max, 2)),
            )
        })
        .collect();
    rsx! {
        div { class: "card inner",
            div { class: "row",
                div { class: "grow",
                    strong { "{title}" }
                    if !period.is_empty() {
                        span { class: "muted small", {format!(" · {period}")} }
                    }
                    div { class: "muted small",
                        {app.ta("exchange.summary", &[("students", n.students.to_string()), ("evals", n.evaluations.to_string()), ("grades", n.grades.to_string())])}
                    }
                }
                button { class: "btn small", onclick: move |_| open.toggle(), if open() { {app.t("common.hide")} } else { {app.t("common.show")} } }
                button {
                    class: "btn small",
                    onclick: move |_| {
                        let mut g = app.incoming_gradebook;
                        g.set(Some(merge_gb.clone()));
                    },
                    {app.t("exchange.merge_btn")}
                }
                button {
                    class: "btn small danger",
                    onclick: move |_| {
                        let id = del_id.clone();
                        app.mutate_undoable(app.t("exchange.deleted"), |d| d.received_gradebooks.retain(|r| r.gradebook.id != id));
                    },
                    Icon { name: "trash" }
                }
            }
            if open() {
                table { class: "table",
                    thead {
                        tr {
                            th { {app.t("exchange.pupil")} }
                            for (i, (tip, head)) in heads.iter().enumerate() {
                                th { key: "{i}", class: "num", title: "{tip}", "{head}" }
                            }
                            th { class: "num", {app.t("exchange.average")} }
                        }
                    }
                    tbody {
                        for (i, (name, cells, avg)) in rows.iter().enumerate() {
                            tr { key: "{i}",
                                td { "{name}" }
                                for (j, c) in cells.iter().enumerate() {
                                    td { key: "{j}", class: "num", "{c}" }
                                }
                                td { class: "num", strong { "{avg}" } }
                            }
                        }
                        tr {
                            td { strong { {app.t("exchange.class_average")} } }
                            for (j, _) in heads.iter().enumerate() {
                                td { key: "{j}" }
                            }
                            td { class: "num", strong { "{class_avg}" } }
                        }
                    }
                }
            }
        }
    }
}

// ───────────────────────────── Fenêtres (montées à la racine) ─────────────────────────────

#[component]
pub fn ExchangeDialogs() -> Element {
    let app = use_app();
    rsx! {
        match (app.pending_link)() {
            Some(Link::GradesRequest(r)) => rsx! { RequestDialog { req: r } },
            Some(Link::GradesOffer(o)) => rsx! { OfferDialog { offer: o } },
            _ => rsx! {},
        }
        if let Some(gb) = (app.incoming_gradebook)() {
            IncomingDialog { gb }
        }
    }
}

fn class_options(app: &crate::state::AppState) -> Vec<(String, String)> {
    app.data
        .read()
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect()
}

/// Classe dont le nom correspond (sans accents ni casse), sinon la première.
fn guess_class(app: &crate::state::AppState, label: &str) -> String {
    let d = app.data.read();
    d.classes
        .iter()
        .find(|c| fold_name(&c.name) == fold_name(label))
        .or(d.classes.first())
        .map(|c| c.id.clone())
        .unwrap_or_default()
}

#[derive(Clone, PartialEq)]
enum Stage {
    Choose,
    Offer(String),
    File(String),
}

/// L'enseignant reçoit une demande : il choisit la classe et la période, puis décide.
#[component]
fn RequestDialog(req: GradesRequest) -> Element {
    let app = use_app();
    let mut class_id = use_signal(|| guess_class(&app, &req.class));
    let mut period = use_signal(|| req.period.clone());
    let mut stage = use_signal(|| Stage::Choose);
    let mut file_mode = use_signal(|| false);
    let mut password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let from_name = app.data.read().profile.display_name.clone();
    let classes = class_options(&app);
    let periods: Vec<String> = stats::periods(&app.data.read(), &class_id());
    let build = {
        let from_name = from_name.clone();
        move || {
            let p = period();
            exchange::build_gradebook(
                &app.data.read(),
                &class_id(),
                Some(p.as_str()).filter(|p| !p.trim().is_empty()),
                &from_name,
                device_name(),
                chrono::Local::now().naive_local(),
            )
        }
    };
    let summary = build().map(|g| g.summary()).unwrap_or_default();
    let close = move || {
        let mut p = app.pending_link;
        p.set(None);
    };
    let (req_a, req_b) = (req.clone(), req.clone());
    let period_txt = if req.period.is_empty() {
        String::new()
    } else {
        app.ta("exchange.req_period", &[("period", req.period.clone())])
    };

    let build_lan = build.clone();
    let share_lan = move |_| {
        let Some(gb) = build_lan() else { return };
        let result = exchange::create_offer(&gb, vec![], &from_name).and_then(|(mut offer, ct)| {
            let srv =
                OneShotServer::start(&offer.id, &offer.access, ct).map_err(|e| e.to_string())?;
            let hosts = srv.hosts();
            if hosts.is_empty() {
                return Err("no_network".to_string());
            }
            offer.hosts = hosts;
            Ok((offer, srv))
        });
        match result {
            Ok((offer, srv)) => {
                let link = exchange::encode_offer(&offer);
                let mut rt = app.exchange;
                rt.write().offers.push(ActiveOffer {
                    id: offer.id.clone(),
                    class: gb.class_label.clone(),
                    link: link.clone(),
                    server: Arc::new(Mutex::new(srv)),
                });
                stage.set(Stage::Offer(link));
            }
            Err(e) if e == "no_network" => app.error(app.t("exchange.no_network")),
            Err(e) => app.error(format!("{} ({e})", app.t("exchange.server_error"))),
        }
    };

    let build_file = build.clone();
    let make_file = move |_| {
        let Some(gb) = build_file() else { return };
        let pw = password();
        if busy() {
            return;
        }
        busy.set(true);
        let name = format!(
            "{} {} {}.iteach",
            app.t("exchange.file_name"),
            gb.class_label,
            platform::today().format("%Y-%m-%d")
        );
        spawn(async move {
            // Argon2id : calcul hors du fil de l'interface.
            let result = platform::blocking(move || exchange::gradebook_file(gb, &pw)).await;
            busy.set(false);
            match result {
                Ok(Ok(bytes)) => {
                    let written = app.store.read().write_export(&name, &bytes);
                    match written {
                        Ok(p) => {
                            if let Some(dir) = p.parent() {
                                let _ = platform::open_path(dir);
                            }
                            password.set(String::new());
                            stage.set(Stage::File(p.display().to_string()));
                        }
                        Err(e) => app.error(e.to_string()),
                    }
                }
                Ok(Err(e)) => app.error(app.t(&format!("exchange.err_{e}"))),
                Err(e) => app.error(e),
            }
        });
    };

    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal card", role: "dialog",
                h2 { Icon { name: "share" } " " {app.t("exchange.req_title")} }
                match stage() {
                    Stage::Choose => rsx! {
                        p { {app.ta("exchange.req_text", &[("from", req_a.from.clone()), ("class", req_a.class.clone()), ("period", period_txt.clone())])} }
                        p { class: "muted small", {app.t("exchange.req_privacy")} }
                        if classes.is_empty() {
                            p { class: "warn small", {app.t("exchange.no_class")} }
                        } else {
                            label { class: "field",
                                span { {app.t("exchange.req_pick_class")} }
                                Select { value: class_id(), options: classes.clone(), onchange: move |v| class_id.set(v) }
                            }
                            datalist { id: "ex-periods",
                                for p in periods {
                                    option { key: "{p}", value: "{p}" }
                                }
                            }
                            label { class: "field",
                                span { {app.t("exchange.req_pick_period")} }
                                input { list: "ex-periods", value: "{period}", placeholder: app.t("exchange.all_periods"), oninput: move |e| period.set(e.value()) }
                            }
                            p { class: "muted small",
                                {app.ta("exchange.summary", &[("students", summary.students.to_string()), ("evals", summary.evaluations.to_string()), ("grades", summary.grades.to_string())])}
                            }
                            if summary.evaluations == 0 {
                                p { class: "warn small", {app.t("exchange.empty_warning")} }
                            }
                        }
                        if file_mode() {
                            label { class: "field",
                                span { {app.t("exchange.file_password")} }
                                input { r#type: "password", value: "{password}", oninput: move |e| password.set(e.value()) }
                            }
                            p { class: "muted small", {app.t("exchange.file_password_help")} }
                        }
                        div { class: "row end",
                            button { class: "btn ghost", onclick: move |_| close(), {app.t("exchange.refuse")} }
                            if !file_mode() {
                                button { class: "btn", disabled: classes.is_empty(), onclick: move |_| file_mode.set(true), Icon { name: "lock" } {app.t("exchange.share_file")} }
                                button { class: "btn primary", disabled: classes.is_empty() || summary.evaluations == 0, onclick: share_lan, Icon { name: "share" } {app.t("exchange.share_lan")} }
                            } else {
                                button { class: "btn ghost", onclick: move |_| file_mode.set(false), {app.t("common.back")} }
                                button { class: "btn primary", disabled: busy() || password().is_empty() || summary.evaluations == 0, onclick: make_file, Icon { name: "lock" } {app.t("exchange.create_file")} }
                            }
                        }
                    },
                    Stage::Offer(link) => {
                        let body = app.ta("exchange.offer_body", &[("class", req_b.class.clone()), ("link", link.clone())]);
                        rsx! {
                            p { {app.ta("exchange.offer_ready", &[("to", req_b.from.clone())])} }
                            p { class: "muted small", {app.t("exchange.offer_note")} }
                            LinkActions { link: link.clone(), sms: body.clone(), subject: app.t("exchange.offer_subject"), body }
                            p { class: "warn small", {app.t("exchange.link_warning")} }
                            div { class: "row end",
                                button { class: "btn primary", onclick: move |_| close(), {app.t("exchange.done")} }
                            }
                        }
                    },
                    Stage::File(path) => rsx! {
                        p { {app.ta("exchange.file_done", &[("path", path.clone())])} }
                        p { class: "warn small", {app.t("exchange.file_note")} }
                        div { class: "row end",
                            button { class: "btn primary", onclick: move |_| close(), {app.t("exchange.done")} }
                        }
                    },
                }
            }
        }
    }
}

/// Le demandeur reçoit l'offre : téléchargement sur le réseau local.
#[component]
fn OfferDialog(offer: GradesOffer) -> Element {
    let app = use_app();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let o = offer.clone();
    let fetch = move |_| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        let o = o.clone();
        spawn(async move {
            let result = platform::blocking(move || exchange::fetch_offer(&o)).await;
            busy.set(false);
            match result {
                Ok(Ok(gb)) => {
                    let mut g = app.incoming_gradebook;
                    g.set(Some(gb));
                    let mut p = app.pending_link;
                    p.set(None);
                }
                Ok(Err(code)) => error.set(Some(app.t(&format!("exchange.err_{code}")))),
                Err(e) => error.set(Some(e)),
            }
        });
    };
    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal card", role: "dialog",
                h2 { Icon { name: "download" } " " {app.t("exchange.offer_title")} }
                p { {app.ta("exchange.offer_text", &[("from", offer.from.clone()), ("class", offer.class.clone())])} }
                p { class: "muted small", {app.t("exchange.offer_fetch_help")} }
                if let Some(e) = error() {
                    p { class: "warn", "{e}" }
                }
                div { class: "row end",
                    button {
                        class: "btn ghost",
                        onclick: move |_| {
                            let mut p = app.pending_link;
                            p.set(None);
                        },
                        {app.t("common.cancel")}
                    }
                    button { class: "btn primary", disabled: busy(), onclick: fetch,
                        if busy() { {app.t("exchange.fetching")} } else { {app.t("exchange.fetch")} }
                    }
                }
            }
        }
    }
}

/// Relevé reçu : vue Direction ou fusion dans une de mes classes.
#[component]
fn IncomingDialog(gb: Gradebook) -> Element {
    let app = use_app();
    let mut merge = use_signal(|| false);
    let mut class_id = use_signal(|| guess_class(&app, &gb.class_label));
    let mut create_unmatched = use_signal(|| false);
    let mut prefer_theirs = use_signal(|| false);
    let classes = class_options(&app);
    let n = gb.summary();
    let plan = (merge() && !class_id().is_empty())
        .then(|| exchange::plan_merge(&app.data.read(), &class_id(), &gb));
    // Aperçu des correspondances : (nom reçu, nom local).
    let preview: Vec<(String, String)> = plan
        .as_ref()
        .map(|p| {
            let d = app.data.read();
            gb.students
                .iter()
                .map(|s| {
                    let local = p
                        .students
                        .iter()
                        .find(|(k, _)| k == &s.key)
                        .and_then(|(_, l)| l.as_deref())
                        .and_then(|id| d.student(id))
                        .map(|st| st.full_name())
                        .unwrap_or_else(|| "—".into());
                    (
                        format!("{} {}", s.last_name.to_uppercase(), s.first_name),
                        local,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let (gb_a, gb_b) = (gb.clone(), gb.clone());
    let close = move || {
        let mut g = app.incoming_gradebook;
        g.set(None);
    };
    let confirm = move |_| {
        if merge() {
            let cid = class_id();
            if cid.is_empty() {
                return;
            }
            let opts = MergeOptions {
                create_unmatched: create_unmatched(),
                prefer_theirs: prefer_theirs(),
            };
            let mut rep = None;
            app.mutate(|d| rep = Some(exchange::apply_merge(d, &cid, &gb_a, opts)));
            if let Some(r) = rep {
                app.notify(app.ta(
                    "exchange.imported_merge",
                    &[
                        (
                            "evals",
                            (r.evaluations_added + r.evaluations_updated).to_string(),
                        ),
                        ("grades", (r.grades_added + r.grades_replaced).to_string()),
                        ("created", r.students_created.to_string()),
                        ("kept", r.conflicts_kept.to_string()),
                    ],
                ));
            }
        } else {
            let g = gb_b.clone();
            let now = chrono::Local::now().naive_local();
            app.mutate(|d| exchange::upsert_received(&mut d.received_gradebooks, g, now));
            app.notify(app.ta(
                "exchange.imported_direction",
                &[("class", gb_b.class_label.clone())],
            ));
        }
        close();
    };
    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal card", role: "dialog", style: "max-height: 90vh; overflow: auto;",
                h2 { Icon { name: "download" } " " {app.t("exchange.incoming_title")} }
                p {
                    {app.ta("exchange.incoming_text", &[("from", gb.from_name.clone()), ("class", gb.class_label.clone()), ("school", gb.school_label.clone())])}
                }
                p { class: "muted small",
                    {app.ta("exchange.summary", &[("students", n.students.to_string()), ("evals", n.evaluations.to_string()), ("grades", n.grades.to_string())])}
                }
                div { class: "chips",
                    button { class: if !merge() { "chip on" } else { "chip" }, onclick: move |_| merge.set(false), {app.t("exchange.mode_direction")} }
                    button { class: if merge() { "chip on" } else { "chip" }, onclick: move |_| merge.set(true), {app.t("exchange.mode_merge")} }
                }
                if !merge() {
                    p { class: "muted small", {app.t("exchange.mode_direction_help")} }
                } else if classes.is_empty() {
                    p { class: "warn small", {app.t("exchange.no_class")} }
                } else {
                    p { class: "muted small", {app.t("exchange.mode_merge_help")} }
                    label { class: "field",
                        span { {app.t("exchange.target_class")} }
                        Select { value: class_id(), options: classes.clone(), onchange: move |v| class_id.set(v) }
                    }
                    if let Some(p) = plan.clone() {
                        p { {app.ta("exchange.matched", &[("matched", p.matched().to_string()), ("unmatched", p.unmatched().to_string())])} }
                        p { class: "muted small", {app.ta("exchange.new_evals", &[("new", p.new_evaluations.to_string()), ("updated", p.updated_evaluations.to_string())])} }
                        div { style: "max-height: 200px; overflow: auto;",
                            table { class: "table",
                                thead { tr { th { {app.t("exchange.received_name")} } th { {app.t("exchange.local_name")} } } }
                                tbody {
                                    for (i, (a, b)) in preview.iter().enumerate() {
                                        tr { key: "{i}", td { "{a}" } td { "{b}" } }
                                    }
                                }
                            }
                        }
                        if p.unmatched() > 0 {
                            label { class: "inline",
                                input { r#type: "checkbox", checked: create_unmatched(), onchange: move |_| create_unmatched.toggle() }
                                {app.t("exchange.create_unmatched")}
                            }
                            if !create_unmatched() {
                                p { class: "muted small", {app.t("exchange.skip_unmatched")} }
                            }
                        }
                        if !p.conflicts.is_empty() {
                            p { class: "warn", {app.ta("exchange.conflicts", &[("count", p.conflicts.len().to_string())])} }
                            div { class: "chips",
                                button { class: if !prefer_theirs() { "chip on" } else { "chip" }, onclick: move |_| prefer_theirs.set(false), {app.t("exchange.keep_mine")} }
                                button { class: if prefer_theirs() { "chip on" } else { "chip" }, onclick: move |_| prefer_theirs.set(true), {app.t("exchange.take_theirs")} }
                            }
                        }
                    }
                }
                div { class: "row end",
                    button { class: "btn ghost", onclick: move |_| close(), {app.t("common.cancel")} }
                    button { class: "btn primary", disabled: merge() && class_id().is_empty(), onclick: confirm, {app.t("exchange.import")} }
                }
            }
        }
    }
}
