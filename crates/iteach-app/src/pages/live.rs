//! « En classe » : quiz interactifs en direct (QR code) et outils de classe.

use crate::components::{Card, Empty, Icon, PageHead, Select};
use crate::platform;
use crate::state::{use_app, Page};
use dioxus::prelude::*;
use iteach_core::generator::{self, Difficulty, ExerciseKind, SectionSpec, SheetSpec};
use iteach_core::i18n::{fmt_number, fmt_percent};
use iteach_core::live::{
    self, Identity, LiveKind, LiveQuestion, Pace, Phase, Session, Settings, SharedFile,
};
use iteach_core::live_server::{local_ips, LiveServer};
use iteach_core::model::{new_id, EvalKind, Evaluation, GradeValue};
use iteach_core::rng::Rng;
use iteach_core::stats::{student_average, Filter};
use iteach_core::tools::{groups_by_size, make_groups, FairPicker, GroupMode};
use std::cell::RefCell;
use std::net::IpAddr;
use std::rc::Rc;
use std::time::Instant;

type Srv = Rc<RefCell<LiveServer>>;

thread_local! {
    /// Le serveur survit à la navigation : on le retrouve en revenant sur la page.
    static ACTIVE: RefCell<Option<Srv>> = const { RefCell::new(None) };
}

/// Copie de l'état de la session, prise brièvement sous verrou.
#[derive(Clone, PartialEq)]
struct Snap {
    session: Session,
    left: Option<u32>,
}

fn snapshot(srv: &LiveServer) -> Snap {
    let now = srv.now_ms();
    let g = srv.session();
    Snap {
        left: g.time_left(now),
        session: g.clone(),
    }
}

/// Applique une commande de l'enseignant à la session et rafraîchit l'instantané.
fn cmd(
    server: Signal<Option<Srv>>,
    mut snap: Signal<Option<Snap>>,
    f: impl FnOnce(&mut Session, u64),
) {
    let current = server.peek().clone();
    if let Some(s) = current {
        let srv = s.borrow();
        let now = srv.now_ms();
        f(&mut srv.session(), now);
        snap.set(Some(snapshot(&srv)));
    }
}

fn shutdown(mut server: Signal<Option<Srv>>, mut snap: Signal<Option<Snap>>) {
    let current = server.peek().clone();
    if let Some(s) = current {
        s.borrow_mut().stop();
    }
    ACTIVE.with(|a| *a.borrow_mut() = None);
    server.set(None);
    snap.set(None);
}

fn mmss(ms: u64) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}

fn pane(tab: usize, me: usize) -> &'static str {
    if tab == me {
        "live-pane"
    } else {
        "live-hidden"
    }
}

#[component]
pub fn InClass() -> Element {
    let app = use_app();
    let mut tab = use_signal(|| 0usize);
    const TABS: [&str; 4] = [
        "inclass.tab_quiz",
        "inclass.tab_picker",
        "inclass.tab_groups",
        "inclass.tab_timer",
    ];
    rsx! {
        PageHead { title: app.t("nav.live"), subtitle: app.t("inclass.subtitle") }
        div { class: "tabs",
            for (i, k) in TABS.iter().enumerate() {
                button {
                    key: "{i}",
                    class: if tab() == i { "tab on" } else { "tab" },
                    onclick: move |_| tab.set(i),
                    {app.t(k)}
                }
            }
        }
        div { class: pane(tab(), 0), QuizTab {} }
        div { class: pane(tab(), 1), PickerTab {} }
        div { class: pane(tab(), 2), GroupsTab {} }
        div { class: pane(tab(), 3), TimerTab {} }
    }
}

// ───────────────────────────── Quiz en direct ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
struct Cfg {
    title: Signal<String>,
    class_id: Signal<String>,
    identity: Signal<Identity>,
    pace: Signal<Pace>,
    leaderboard: Signal<bool>,
    questions: Signal<Vec<LiveQuestion>>,
    ssid: Signal<String>,
    wifi_pw: Signal<String>,
    files: Signal<Vec<String>>,
}

#[component]
fn QuizTab() -> Element {
    let mut server = use_signal(|| ACTIVE.with(|a| a.borrow().clone()));
    let mut snap = use_signal(|| server.peek().as_ref().map(|s| snapshot(&s.borrow())));
    let cfg = Cfg {
        title: use_signal(String::new),
        class_id: use_signal(String::new),
        identity: use_signal(|| Identity::FreeName),
        pace: use_signal(|| Pace::TeacherLed),
        leaderboard: use_signal(|| true),
        questions: use_signal(Vec::new),
        ssid: use_signal(String::new),
        wifi_pw: use_signal(String::new),
        files: use_signal(Vec::new),
    };
    use_future(move || async move {
        loop {
            platform::sleep_ms(1000).await;
            let current = server.peek().clone();
            if let Some(s) = current {
                let fresh = snapshot(&s.borrow());
                if snap.peek().as_ref() != Some(&fresh) {
                    snap.set(Some(fresh));
                }
            }
        }
    });
    let _ = &mut server;
    rsx! {
        if server().is_some() {
            Running { cfg, server, snap }
        } else {
            Setup { cfg, server, snap }
        }
    }
}

fn identity_id(i: Identity) -> &'static str {
    match i {
        Identity::FreeName => "free",
        Identity::Roster => "roster",
        Identity::Anonymous => "anonymous",
    }
}

#[component]
fn Setup(cfg: Cfg, server: Signal<Option<Srv>>, snap: Signal<Option<Snap>>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut title = cfg.title;
    let mut class_id = cfg.class_id;
    let mut identity = cfg.identity;
    let mut pace = cfg.pace;
    let mut leaderboard = cfg.leaderboard;
    let mut questions = cfg.questions;
    let mut ssid = cfg.ssid;
    let mut wifi_pw = cfg.wifi_pw;
    let mut files = cfg.files;

    let mut source = use_signal(|| 0usize);
    let mut bank_subject = use_signal(String::new);
    let mut bank_sel = use_signal(Vec::<String>::new);
    let mut gen_kind = use_signal(|| ExerciseKind::Multiplication);
    let mut gen_diff = use_signal(|| Difficulty::Medium);
    let mut gen_count = use_signal(|| 5usize);
    let mut act_kind = use_signal(|| LiveKind::Poll);
    let mut act_prompt = use_signal(String::new);
    let mut act_choices = use_signal(String::new);
    let mut act_answer = use_signal(String::new);

    let data = app.data.read();
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let subjects: Vec<(String, String)> = data
        .profile
        .subjects
        .iter()
        .map(|x| (x.clone(), data.subject_name(x, lang)))
        .collect();
    let bank: Vec<(String, String)> = data
        .questions
        .iter()
        .filter(|q| {
            bank_subject().is_empty() || q.subject.as_deref() == Some(bank_subject().as_str())
        })
        .map(|q| (q.id.clone(), q.prompt.clone()))
        .collect();
    let docs: Vec<(String, String)> = data
        .documents
        .iter()
        .filter(|d| d.path.is_some())
        .map(|d| (d.id.clone(), d.title.clone()))
        .collect();
    drop(data);

    let identity_options: Vec<(String, String)> =
        [Identity::FreeName, Identity::Roster, Identity::Anonymous]
            .into_iter()
            .map(|i| {
                (
                    identity_id(i).to_string(),
                    app.t(&format!("inclass.identity_{}", identity_id(i))),
                )
            })
            .collect();
    let pace_options = vec![
        ("teacher".to_string(), app.t("inclass.pace_teacher")),
        ("self".to_string(), app.t("inclass.pace_self")),
    ];
    let exercise_options: Vec<(String, String)> = ExerciseKind::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let difficulty_options: Vec<(String, String)> = Difficulty::ALL
        .iter()
        .map(|k| (k.id().to_string(), app.t(&k.key())))
        .collect();
    let activity_options: Vec<(String, String)> = [
        LiveKind::Poll,
        LiveKind::WordCloud,
        LiveKind::Short,
        LiveKind::Numeric,
    ]
    .into_iter()
    .map(|k| (k.id().to_string(), app.t(&k.key())))
    .collect();
    let teacher_led = pace() == Pace::TeacherLed;
    let pace_value = if teacher_led { "teacher" } else { "self" };
    let qs = questions();
    let all_selected = !bank.is_empty() && bank.iter().all(|(id, _)| bank_sel().contains(id));

    let add_bank = move |_| {
        let data = app.data.read();
        let sel = bank_sel();
        let mut rng = Rng::new(Rng::time_seed());
        let added: Vec<LiveQuestion> = data
            .questions
            .iter()
            .filter(|q| sel.contains(&q.id))
            .map(|q| LiveQuestion::from_bank(q, lang, &mut rng))
            .collect();
        drop(data);
        questions.write().extend(added);
        bank_sel.set(vec![]);
    };
    let add_generated = move |_| {
        let spec = SheetSpec {
            seed: Rng::time_seed(),
            sections: vec![SectionSpec {
                exercise: gen_kind(),
                count: gen_count(),
                difficulty: gen_diff(),
                points_each: 1.0,
            }],
            ..SheetSpec::default()
        };
        let sheet = generator::generate(&spec, &app.data.read().questions, lang);
        questions.write().extend(LiveQuestion::from_sheet(&sheet));
    };
    let add_activity = move |_| {
        let prompt = act_prompt().trim().to_string();
        if prompt.is_empty() {
            app.error(app.t("inclass.need_prompt"));
            return;
        }
        let kind = act_kind();
        let choices: Vec<String> = act_choices()
            .split('|')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        let answer = act_answer().trim().to_string();
        if kind == LiveKind::Poll && choices.len() < 2 {
            app.error(app.t("inclass.need_choices"));
            return;
        }
        if kind.graded() && answer.is_empty() {
            app.error(app.t("inclass.need_answer"));
            return;
        }
        questions.write().push(LiveQuestion {
            prompt,
            kind,
            choices: if kind == LiveKind::Poll {
                choices
            } else {
                vec![]
            },
            answer: if kind.graded() { answer } else { String::new() },
            points: if kind.graded() { 1.0 } else { 0.0 },
            time_limit: None,
        });
        act_prompt.set(String::new());
        act_choices.set(String::new());
        act_answer.set(String::new());
    };

    let start = move |_| {
        let qs = questions();
        if qs.is_empty() {
            app.error(app.t("inclass.need_questions"));
            return;
        }
        let id_mode = identity();
        let data = app.data.read();
        let students = if class_id().is_empty() {
            vec![]
        } else {
            data.students_of(&class_id())
        };
        if id_mode == Identity::Roster && students.is_empty() {
            drop(data);
            app.error(app.t("inclass.need_class"));
            return;
        }
        let roster: Vec<(String, String)> = if id_mode == Identity::Roster {
            students
                .iter()
                .map(|s| {
                    (
                        s.id.clone(),
                        format!("{} {}", s.first_name, s.last_name.to_uppercase()),
                    )
                })
                .collect()
        } else {
            vec![]
        };
        // Temps majoré : aménagements notés ou besoin spécifique qui le justifie.
        let extended_time: Vec<String> = students
            .iter()
            .filter(|s| {
                !s.accommodations.trim().is_empty() || s.needs.iter().any(|n| n.extended_time())
            })
            .map(|s| s.id.clone())
            .collect();
        let adaptations: Vec<(String, iteach_core::learning::Adaptation)> = students
            .iter()
            .filter(|s| !s.needs.is_empty())
            .map(|s| {
                (
                    s.id.clone(),
                    iteach_core::learning::Adaptation::for_needs_with(
                        &s.needs,
                        &data.adapt_templates,
                    ),
                )
            })
            .collect();
        let shared: Vec<SharedFile> = data
            .documents
            .iter()
            .filter(|d| files().contains(&d.id))
            .filter_map(|d| d.path.as_ref())
            .enumerate()
            .map(|(i, p)| SharedFile {
                id: i + 1,
                name: std::path::Path::new(p)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| p.clone()),
                path: std::path::PathBuf::from(p),
            })
            .collect();
        drop(data);
        let settings = Settings {
            title: if title().trim().is_empty() {
                app.t("inclass.default_title")
            } else {
                title().trim().to_string()
            },
            pace: pace(),
            identity: id_mode,
            show_leaderboard: leaderboard(),
            lang,
            roster,
            extended_time,
            adaptations,
        };
        let mut session = Session::new(settings, qs, Rng::time_seed());
        session.files = shared;
        match LiveServer::start(session) {
            Ok(s) => {
                let s: Srv = Rc::new(RefCell::new(s));
                snap.set(Some(snapshot(&s.borrow())));
                ACTIVE.with(|a| *a.borrow_mut() = Some(s.clone()));
                server.set(Some(s));
            }
            Err(e) => app.error(app.ta("inclass.start_error", &[("error", e.to_string())])),
        }
    };

    rsx! {
        div { class: "two-cols",
            div {
                Card { title: app.t("inclass.setup_title"),
                    div { class: "form-grid",
                        label { class: "field wide",
                            span { {app.t("inclass.session_title")} }
                            input { value: "{title}", placeholder: app.t("inclass.session_title_placeholder"), oninput: move |e| title.set(e.value()) }
                        }
                        label { class: "field",
                            span { {app.t("class.label")} }
                            Select { value: class_id(), options: classes, placeholder: app.t("common.none"), onchange: move |v: String| class_id.set(v) }
                        }
                        label { class: "field",
                            span { {app.t("inclass.identity")} }
                            Select {
                                value: identity_id(identity()).to_string(),
                                options: identity_options,
                                onchange: move |v: String| identity.set(match v.as_str() {
                                    "roster" => Identity::Roster,
                                    "anonymous" => Identity::Anonymous,
                                    _ => Identity::FreeName,
                                }),
                            }
                        }
                        label { class: "field",
                            span { {app.t("inclass.pace")} }
                            Select {
                                value: pace_value.to_string(),
                                options: pace_options,
                                onchange: move |v: String| pace.set(if v == "self" { Pace::SelfPaced } else { Pace::TeacherLed }),
                            }
                        }
                    }
                    if identity() == Identity::Roster && class_id().is_empty() {
                        p { class: "muted warn", {app.t("inclass.need_class")} }
                    }
                    label { class: "inline",
                        input { r#type: "checkbox", checked: leaderboard(), onchange: move |e| leaderboard.set(e.checked()) }
                        {app.t("inclass.leaderboard")}
                    }
                }
                Card { title: app.t("inclass.options_title"),
                    div { class: "subform",
                        strong { {app.t("inclass.wifi_title")} }
                        p { class: "muted small", {app.t("inclass.wifi_hint")} }
                        div { class: "form-grid",
                            label { class: "field",
                                span { {app.t("inclass.wifi_ssid")} }
                                input { value: "{ssid}", autocomplete: "off", oninput: move |e| ssid.set(e.value()) }
                            }
                            label { class: "field",
                                span { {app.t("inclass.wifi_password")} }
                                input { value: "{wifi_pw}", autocomplete: "off", oninput: move |e| wifi_pw.set(e.value()) }
                            }
                        }
                    }
                    strong { {app.t("inclass.files_title")} }
                    if docs.is_empty() {
                        p { class: "muted small", {app.t("inclass.files_none")} }
                    } else {
                        div { class: "live-scroll",
                            for (id, name) in docs {
                                label { key: "{id}", class: "inline",
                                    input {
                                        r#type: "checkbox",
                                        checked: files().contains(&id),
                                        onchange: {
                                            let id = id.clone();
                                            move |e| {
                                                let mut f = files.write();
                                                f.retain(|x| *x != id);
                                                if e.checked() { f.push(id.clone()); }
                                            }
                                        },
                                    }
                                    "{name}"
                                }
                            }
                        }
                    }
                }
            }
            div {
                Card { title: app.ta("inclass.questions_title", &[("n", qs.len().to_string())]),
                    div { class: "tabs",
                        for (i, k) in ["inclass.source_bank", "inclass.source_generated", "inclass.source_activity"].iter().enumerate() {
                            button { key: "{i}", class: if source() == i { "tab on" } else { "tab" }, onclick: move |_| source.set(i), {app.t(k)} }
                        }
                    }
                    if source() == 0 {
                        label { class: "field",
                            Select { value: bank_subject(), options: subjects, placeholder: app.t("common.all_subjects"), onchange: move |v: String| bank_subject.set(v) }
                        }
                        if bank.is_empty() {
                            Empty { text: app.t("inclass.bank_empty") }
                        } else {
                            div { class: "live-scroll",
                                for (id, prompt) in bank.clone() {
                                    label { key: "{id}", class: "inline",
                                        input {
                                            r#type: "checkbox",
                                            checked: bank_sel().contains(&id),
                                            onchange: {
                                                let id = id.clone();
                                                move |e| {
                                                    let mut s = bank_sel.write();
                                                    s.retain(|x| *x != id);
                                                    if e.checked() { s.push(id.clone()); }
                                                }
                                            },
                                        }
                                        span { class: "live-clip", "{prompt}" }
                                    }
                                }
                            }
                            div { class: "row",
                                button {
                                    class: "btn ghost small",
                                    onclick: {
                                        let ids: Vec<String> = bank.iter().map(|(id, _)| id.clone()).collect();
                                        move |_| bank_sel.set(if all_selected { vec![] } else { ids.clone() })
                                    },
                                    if all_selected { {app.t("inclass.select_none")} } else { {app.t("inclass.select_all")} }
                                }
                                button { class: "btn primary small", disabled: bank_sel().is_empty(), onclick: add_bank,
                                    Icon { name: "plus" }
                                    {app.ta("inclass.add_selected", &[("n", bank_sel().len().to_string())])}
                                }
                            }
                        }
                    } else if source() == 1 {
                        div { class: "form-grid",
                            label { class: "field",
                                span { {app.t("inclass.kind")} }
                                Select { value: gen_kind().id().to_string(), options: exercise_options, onchange: move |v: String| gen_kind.set(ExerciseKind::from_id(&v)) }
                            }
                            label { class: "field",
                                span { {app.t("inclass.difficulty")} }
                                Select { value: gen_diff().id().to_string(), options: difficulty_options, onchange: move |v: String| gen_diff.set(Difficulty::from_id(&v)) }
                            }
                            label { class: "field",
                                span { {app.t("inclass.count")} }
                                input {
                                    r#type: "number", min: "1", max: "50", value: "{gen_count}",
                                    oninput: move |e| if let Ok(n) = e.value().parse::<usize>() { gen_count.set(n.clamp(1, 50)) },
                                }
                            }
                        }
                        button { class: "btn primary small", onclick: add_generated, Icon { name: "zap" } {app.t("inclass.gen_add")} }
                    } else {
                        div { class: "subform",
                            label { class: "field",
                                span { {app.t("inclass.kind")} }
                                Select { value: act_kind().id().to_string(), options: activity_options, onchange: move |v: String| act_kind.set(LiveKind::from_id(&v)) }
                            }
                            label { class: "field",
                                span { {app.t("inclass.prompt")} }
                                input { value: "{act_prompt}", oninput: move |e| act_prompt.set(e.value()) }
                            }
                            if act_kind() == LiveKind::Poll {
                                label { class: "field",
                                    span { {app.t("inclass.choices")} }
                                    input { value: "{act_choices}", placeholder: app.t("inclass.choices_placeholder"), oninput: move |e| act_choices.set(e.value()) }
                                }
                            }
                            if act_kind().graded() {
                                label { class: "field",
                                    span { {app.t("inclass.expected")} }
                                    input { value: "{act_answer}", oninput: move |e| act_answer.set(e.value()) }
                                }
                            }
                            button { class: "btn primary small", onclick: add_activity, Icon { name: "plus" } {app.t("inclass.add_activity")} }
                        }
                    }
                    if qs.is_empty() {
                        Empty { text: app.t("inclass.no_questions") }
                    } else {
                        ul { class: "rows live-questions",
                            for (i, q) in qs.iter().enumerate() {
                                li { key: "{i}",
                                    div { class: "row-main",
                                        span { class: "live-clip", strong { "{i + 1}. " } "{q.prompt}" }
                                        span { class: "row",
                                            span { class: "badge", {app.t(&q.kind.key())} }
                                            if teacher_led {
                                                input {
                                                    class: "tiny", r#type: "number", min: "0", max: "3600",
                                                    title: app.t("inclass.time_limit_hint"),
                                                    placeholder: app.t("inclass.time_limit"),
                                                    value: q.time_limit.map(|t| t.to_string()).unwrap_or_default(),
                                                    oninput: move |e| {
                                                        let t = e.value().parse::<u32>().ok().filter(|t| *t > 0);
                                                        if let Some(q) = questions.write().get_mut(i) { q.time_limit = t; }
                                                    },
                                                }
                                            }
                                            button { class: "btn ghost small danger", onclick: move |_| { questions.write().remove(i); }, Icon { name: "trash" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "row end",
                        button { class: "btn primary", disabled: qs.is_empty(), onclick: start, Icon { name: "play" } {app.t("inclass.start")} }
                    }
                }
            }
        }
    }
}

#[component]
fn Running(cfg: Cfg, server: Signal<Option<Srv>>, snap: Signal<Option<Snap>>) -> Element {
    let app = use_app();
    let lang = app.lang();
    let mut ips = use_signal(local_ips);
    let mut ip_idx = use_signal(|| 0usize);
    let mut regular = use_signal(|| false);
    let Some(Snap {
        session: sess,
        left,
    }) = snap()
    else {
        return rsx! {};
    };
    let total_q = sess.questions.len();
    let teacher = sess.settings.pace == Pace::TeacherLed;
    let finished = sess.phase == Phase::Finished;

    let ip: Option<IpAddr> = ips().get(ip_idx()).copied();
    let url: Option<String> = ip.and_then(|ip| server.peek().as_ref().map(|s| s.borrow().url(ip)));
    let qr = url.as_deref().map(live::qr_svg).unwrap_or_default();
    let wifi_qr = if cfg.ssid.read().trim().is_empty() {
        String::new()
    } else {
        live::qr_svg(&live::wifi_qr_payload(
            cfg.ssid.read().trim(),
            &cfg.wifi_pw.read(),
        ))
    };
    let ip_options: Vec<(String, String)> = ips()
        .iter()
        .enumerate()
        .map(|(i, ip)| (i.to_string(), ip.to_string()))
        .collect();
    let phase_label = match sess.phase {
        Phase::Lobby => "inclass.phase_lobby",
        Phase::Question { .. } => "inclass.phase_question",
        Phase::Reveal { .. } => "inclass.phase_reveal",
        Phase::Finished => "inclass.results_title",
    };

    // Question courante (mode piloté).
    let current = match sess.phase {
        Phase::Question { index, .. } | Phase::Reveal { index } if teacher => Some(index),
        _ => None,
    };
    let revealed = matches!(sess.phase, Phase::Reveal { .. });
    let n_players = sess.participants.len();

    let mut ranking: Vec<_> = sess
        .participants
        .iter()
        .map(|p| (p.name.clone(), p.score(), p.cursor))
        .collect();
    ranking.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let total_points = sess.total_points();

    let export = {
        let sess = sess.clone();
        move |_| {
            let name = format!("{}.csv", sess.settings.title);
            let result = app
                .store
                .read()
                .write_export(&name, sess.results_csv().as_bytes());
            match result {
                Ok(path) => {
                    if !platform::can_open_files() || platform::open_path(&path).is_err() {
                        app.notify(
                            app.ta("toast.exported", &[("path", path.display().to_string())]),
                        );
                    }
                }
                Err(e) => app.error(app.ta("inclass.export_error", &[("error", e.to_string())])),
            }
        }
    };
    let save_eval = {
        let sess = sess.clone();
        move |_| {
            let class = cfg.class_id.peek().clone();
            let max = sess.total_points();
            if max <= 0.0 {
                app.error(app.t("evaluation.invalid_max"));
                return;
            }
            let Some(subject) = app
                .data
                .read()
                .class(&class)
                .map(|c| c.subjects.first().cloned().unwrap_or_default())
            else {
                app.error(app.t("common.not_found"));
                return;
            };
            let eval = Evaluation {
                id: new_id(),
                class_id: class,
                subject,
                title: sess.settings.title.clone(),
                date: platform::today(),
                kind: if regular() {
                    EvalKind::Interro
                } else {
                    EvalKind::Formative
                },
                max,
                weight: 1.0,
                period: String::new(),
            };
            let eid = eval.id.clone();
            let results = sess.roster_results();
            app.mutate(|d| {
                d.evaluations.push(eval);
                for (sid, pts, _) in &results {
                    d.set_grade(&eid, sid, Some(GradeValue::Score(*pts)));
                }
            });
            app.notify(app.t("inclass.eval_saved"));
            app.go(Page::Grades(Some(eid)));
        }
    };

    rsx! {
        if !finished {
            div { class: "two-cols",
                Card { title: app.t("inclass.join_title"), class: "live-join",
                    p { class: "muted", {app.t("inclass.scan_hint")} }
                    if ips().is_empty() {
                        p { class: "live-warning", Icon { name: "alert" } " " {app.t("inclass.no_network")} }
                        button { class: "btn small", onclick: move |_| { ips.set(local_ips()); ip_idx.set(0); }, Icon { name: "refresh" } {app.t("inclass.refresh_network")} }
                    } else {
                        div { class: "live-qrs",
                            if !wifi_qr.is_empty() {
                                div { class: "live-qr-box",
                                    div { class: "live-qr", dangerous_inner_html: wifi_qr }
                                    small { class: "muted", {app.t("inclass.wifi_scan")} }
                                }
                            }
                            div { class: "live-qr-box",
                                div { class: "live-qr", dangerous_inner_html: qr }
                                if !cfg.ssid.read().trim().is_empty() { small { class: "muted", {app.t("inclass.join_scan")} } }
                            }
                        }
                        if let Some(u) = url.clone() {
                            p { class: "live-url", "{u}" }
                        }
                        if ip_options.len() > 1 {
                            label { class: "field",
                                span { {app.t("inclass.ip_choice")} }
                                Select { value: ip_idx().to_string(), options: ip_options, onchange: move |v: String| ip_idx.set(v.parse().unwrap_or(0)) }
                            }
                        }
                    }
                    div { class: "live-key-label", {app.t("inclass.access_key")} }
                    div { class: "live-key", "{sess.key}" }
                }
                div {
                    Card { title: app.t(phase_label),
                        div { class: "row",
                            span { class: "badge", {app.ta("inclass.participants", &[("n", n_players.to_string())])} }
                            if sess.locked { span { class: "badge", Icon { name: "lock" } {app.t("inclass.locked_badge")} } }
                            if let Some(s) = left { if matches!(sess.phase, Phase::Question { .. }) { span { class: "badge live-time", Icon { name: "clock" } {app.ta("inclass.time_left", &[("s", s.to_string())])} } } }
                        }
                        div { class: "row",
                            match sess.phase {
                                Phase::Lobby => rsx! {
                                    button { class: "btn primary", onclick: move |_| cmd(server, snap, |s, now| s.start(now)), Icon { name: "play" } {app.t("inclass.btn_start")} }
                                },
                                Phase::Question { .. } => rsx! {
                                    if teacher {
                                        button { class: "btn primary", onclick: move |_| cmd(server, snap, |s, _| s.reveal()), Icon { name: "check" } {app.t("inclass.btn_reveal")} }
                                        button { class: "btn", onclick: move |_| cmd(server, snap, |s, now| s.next(now)), {app.t("inclass.btn_next")} }
                                    }
                                },
                                Phase::Reveal { .. } => rsx! {
                                    button { class: "btn primary", onclick: move |_| cmd(server, snap, |s, now| s.next(now)), {app.t("inclass.btn_next")} }
                                },
                                Phase::Finished => rsx! {},
                            }
                            if !matches!(sess.phase, Phase::Lobby) {
                                button { class: "btn", onclick: move |_| cmd(server, snap, |s, _| s.finish()), Icon { name: "stop" } {app.t("inclass.btn_finish")} }
                            }
                            button { class: "btn ghost", onclick: move |_| cmd(server, snap, |s, _| s.locked = !s.locked),
                                Icon { name: "lock" }
                                if sess.locked { {app.t("inclass.unlock")} } else { {app.t("inclass.lock")} }
                            }
                            button { class: "btn ghost danger", onclick: move |_| shutdown(server, snap), Icon { name: "stop" } {app.t("inclass.btn_stop")} }
                        }
                        if sess.phase == Phase::Lobby && sess.settings.pace == Pace::SelfPaced {
                            p { class: "muted small", {app.t("inclass.self_paced_hint")} }
                        }
                    }
                    if let Some(idx) = current {
                        QuestionPanel { sess: sess.clone(), idx, revealed }
                    }
                }
            }
        }
        if finished {
            Card { title: app.t("inclass.results_title"),
                if ranking.is_empty() {
                    Empty { text: app.t("inclass.results_none") }
                } else {
                    table { class: "table",
                        thead { tr { th { {app.t("inclass.col_name")} } th { {app.t("inclass.col_score")} } } }
                        tbody {
                            for (i, (name, score, _)) in ranking.iter().enumerate() {
                                tr { key: "{i}",
                                    td { "{name}" }
                                    td { {app.ta("inclass.score_of", &[("score", fmt_number(lang, *score, 2)), ("total", fmt_number(lang, total_points, 2))])} }
                                }
                            }
                        }
                    }
                }
                div { class: "row",
                    button { class: "btn", onclick: export, Icon { name: "download" } {app.t("inclass.export_csv")} }
                    if sess.settings.identity == Identity::Roster && !cfg.class_id.read().is_empty() {
                        label { class: "inline",
                            input { r#type: "checkbox", checked: regular(), onchange: move |e| regular.set(e.checked()) }
                            {app.t("inclass.save_eval_regular")}
                        }
                        button { class: "btn primary", onclick: save_eval, Icon { name: "check" } {app.t("inclass.save_eval")} }
                    }
                    span { class: "spacer" }
                    button { class: "btn", onclick: move |_| shutdown(server, snap), Icon { name: "refresh" } {app.t("inclass.new_session")} }
                }
                if sess.settings.identity != Identity::Roster {
                    p { class: "muted small", {app.t("inclass.eval_need_roster")} }
                }
            }
        }
        div { class: "two-cols",
            Card { title: app.ta("inclass.participants", &[("n", n_players.to_string())]),
                if sess.participants.is_empty() {
                    Empty { text: app.t("inclass.no_participants") }
                } else if !teacher && !finished && sess.phase != Phase::Lobby {
                    table { class: "table",
                        thead { tr { th { {app.t("inclass.col_name")} } th { {app.t("inclass.col_progress")} } th { {app.t("inclass.col_score")} } } }
                        tbody {
                            for p in sess.participants.iter() {
                                tr { key: "{p.id}",
                                    td { "{p.name}" }
                                    td { {app.ta("inclass.progress_cell", &[("cursor", p.cursor.min(total_q).to_string()), ("total", total_q.to_string())])} }
                                    td { {fmt_number(lang, p.score(), 2)} }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "chips",
                        for p in sess.participants.iter() {
                            span { key: "{p.id}", class: "chip small", "{p.name}" }
                        }
                    }
                }
                if !sess.files.is_empty() {
                    p { class: "muted small", strong { {app.t("inclass.files_shared")} " : " } {sess.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ")} }
                }
            }
            if sess.settings.show_leaderboard && !ranking.is_empty() && !finished {
                Card { title: app.t("inclass.leaderboard_title"),
                    ol { class: "live-board",
                        for (i, (name, score, _)) in ranking.iter().take(10).enumerate() {
                            li { key: "{i}", span { "{name}" } strong { {fmt_number(lang, *score, 2)} } }
                        }
                    }
                }
            }
            Card { title: app.t("inclass.feedback_title"),
                if sess.feedback.is_empty() {
                    Empty { text: app.t("inclass.feedback_none") }
                } else {
                    ul { class: "rows",
                        for (i, f) in sess.feedback.iter().enumerate().rev() {
                            li { key: "{i}",
                                small { class: "muted",
                                    {mmss(f.at_ms)} " · "
                                    if f.name.is_empty() { {app.t("inclass.feedback_anonymous")} } else { "{f.name}" }
                                }
                                span { "{f.text}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn QuestionPanel(sess: Session, idx: usize, revealed: bool) -> Element {
    let app = use_app();
    let lang = app.lang();
    let Some(q) = sess.questions.get(idx) else {
        return rsx! {};
    };
    let stats = sess.question_stats(idx);
    let max_count = stats.counts.iter().map(|c| c.1).max().unwrap_or(0).max(1);
    let max_word = stats.words.iter().map(|c| c.1).max().unwrap_or(0).max(1);
    let correct_norm = live::normalize(&q.answer);
    rsx! {
        Card { title: app.ta("inclass.question_n", &[("n", (idx + 1).to_string()), ("total", sess.questions.len().to_string())]),
            p { class: "live-prompt", "{q.prompt}" }
            div { class: "row",
                span { class: "badge", {app.t(&q.kind.key())} }
                span { class: "badge", {app.ta("inclass.answered", &[("a", stats.answered.to_string()), ("p", sess.participants.len().to_string())])} }
                if let Some(r) = stats.correct_rate { span { class: "badge", {app.ta("inclass.correct_rate", &[("rate", fmt_percent(lang, r))])} } }
            }
            if !stats.counts.is_empty() {
                div { class: "live-bars",
                    for (i, (choice, n)) in stats.counts.iter().enumerate() {
                        div { key: "{i}", class: if revealed && q.kind.graded() && live::normalize(choice) == correct_norm { "live-bar ok" } else { "live-bar" },
                            span { class: "live-bar-label", "{choice}" }
                            div { class: "live-bar-track", div { class: "live-bar-fill", style: "width: {*n as f64 / max_count as f64 * 100.0}%" } }
                            strong { "{n}" }
                        }
                    }
                }
            }
            if !stats.words.is_empty() {
                div { class: "live-cloud",
                    for (i, (w, n)) in stats.words.iter().enumerate() {
                        span { key: "{i}", class: "live-word", style: "font-size: {13.0 + 25.0 * *n as f64 / max_word as f64}px", "{w}" if *n > 1 { small { class: "muted", " ×{n}" } } }
                    }
                }
            }
            if revealed && q.kind.graded() {
                p { class: "live-answer", Icon { name: "check" } " " strong { "{q.answer}" } }
            }
        }
    }
}

// ───────────────────────────── Tirage au sort ─────────────────────────────

fn first_class(app: &crate::state::AppState) -> String {
    app.data
        .read()
        .classes
        .first()
        .map(|c| c.id.clone())
        .unwrap_or_default()
}

#[component]
fn PickerTab() -> Element {
    let app = use_app();
    let mut class_id = use_signal(|| first_class(&app));
    let mut absent = use_signal(Vec::<String>::new);
    let mut picker = use_signal(|| None::<FairPicker>);
    let mut current = use_signal(|| None::<String>);

    let data = app.data.read();
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let students: Vec<(String, String)> = data
        .students_of(&class_id())
        .iter()
        .map(|s| {
            (
                s.id.clone(),
                format!("{} {}", s.first_name, s.last_name.to_uppercase()),
            )
        })
        .collect();
    drop(data);
    let present: Vec<String> = students
        .iter()
        .filter(|(id, _)| !absent().contains(id))
        .map(|(id, _)| id.clone())
        .collect();
    let remaining = picker()
        .as_ref()
        .map(|p| p.remaining())
        .unwrap_or(present.len());
    let name =
        current().and_then(|id| students.iter().find(|(s, _)| *s == id).map(|s| s.1.clone()));
    let n_present = present.len();

    let next = {
        let present = present.clone();
        move |_| {
            let mut p = picker.write();
            let pk = p.get_or_insert_with(|| FairPicker::new(present.clone(), Rng::time_seed()));
            current.set(pk.next());
        }
    };
    rsx! {
        Card { title: app.t("tools.picker_title"),
            label { class: "field",
                span { {app.t("inclass.pick_class")} }
                Select {
                    value: class_id(),
                    options: classes,
                    onchange: move |v: String| { class_id.set(v); absent.set(vec![]); picker.set(None); current.set(None); },
                }
            }
            if students.is_empty() {
                Empty { text: app.t("tools.picker_empty") }
            } else {
                p { class: "muted small", {app.t("inclass.pick_present")} }
                div { class: "chips",
                    for (id, n) in students.iter() {
                        button {
                            key: "{id}",
                            class: if absent().contains(id) { "chip" } else { "chip on" },
                            onclick: {
                                let id = id.clone();
                                move |_| {
                                    let mut a = absent.write();
                                    if let Some(i) = a.iter().position(|x| *x == id) { a.remove(i); } else { a.push(id.clone()); }
                                    drop(a);
                                    picker.set(None);
                                    current.set(None);
                                }
                            },
                            "{n}"
                        }
                    }
                }
                div { class: "live-pick", {name.unwrap_or_else(|| app.t("inclass.pick_none"))} }
                div { class: "row",
                    button { class: "btn primary", disabled: n_present == 0, onclick: next, Icon { name: "shuffle" } {app.t("tools.picker_next")} }
                    button { class: "btn ghost", onclick: move |_| { picker.set(None); current.set(None); }, Icon { name: "refresh" } {app.t("tools.picker_reset")} }
                    span { class: "muted", {app.ta("tools.picker_remaining", &[("n", remaining.to_string())])} }
                }
            }
        }
    }
}

// ───────────────────────────── Groupes ─────────────────────────────

#[component]
fn GroupsTab() -> Element {
    let app = use_app();
    let mut class_id = use_signal(|| first_class(&app));
    let mut by_size = use_signal(|| false);
    let mut n = use_signal(|| 4usize);
    let mut mode = use_signal(GroupMode::default);
    let mut seed = use_signal(Rng::time_seed);

    let data = app.data.read();
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let students = data.students_of(&class_id());
    let names: Vec<(String, String)> = students
        .iter()
        .map(|s| {
            (
                s.id.clone(),
                format!("{} {}", s.first_name, s.last_name.to_uppercase()),
            )
        })
        .collect();
    let items: Vec<(String, Option<f64>)> = students
        .iter()
        .map(|s| {
            let avg = if mode() == GroupMode::Random {
                None
            } else {
                student_average(&data, &s.id, &Filter::default())
            };
            (s.id.clone(), avg)
        })
        .collect();
    drop(students);
    drop(data);
    let n_groups = if by_size() {
        groups_by_size(items.len(), n())
    } else {
        n().clamp(1, items.len().max(1))
    };
    let groups: Vec<Vec<String>> = make_groups(&items, n_groups, mode(), seed())
        .into_iter()
        .map(|g| {
            g.into_iter()
                .map(|id| {
                    names
                        .iter()
                        .find(|(s, _)| *s == id)
                        .map(|s| s.1.clone())
                        .unwrap_or(id)
                })
                .collect()
        })
        .collect();
    let mode_options: Vec<(String, String)> = GroupMode::ALL
        .iter()
        .map(|m| (m.id().to_string(), app.t(&m.key())))
        .collect();
    let by_value = if by_size() { "size" } else { "count" };
    let by_options = vec![
        ("count".to_string(), app.t("inclass.groups_by_count")),
        ("size".to_string(), app.t("inclass.groups_by_size")),
    ];
    let text = groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            format!(
                "{} : {}",
                app.ta("tools.group_n", &[("n", (i + 1).to_string())]),
                g.join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    rsx! {
        Card { title: app.t("tools.groups_title"),
            div { class: "form-grid",
                label { class: "field",
                    span { {app.t("inclass.pick_class")} }
                    Select { value: class_id(), options: classes, onchange: move |v: String| class_id.set(v) }
                }
                label { class: "field",
                    span { {app.t("inclass.groups_by")} }
                    Select { value: by_value.to_string(), options: by_options, onchange: move |v: String| by_size.set(v == "size") }
                }
                label { class: "field",
                    span { if by_size() { {app.t("tools.groups_size")} } else { {app.t("tools.groups_count")} } }
                    input {
                        r#type: "number", min: "1", max: "40", value: "{n}",
                        oninput: move |e| if let Ok(v) = e.value().parse::<usize>() { n.set(v.clamp(1, 40)) },
                    }
                }
                label { class: "field",
                    span { {app.t("tools.mode")} }
                    Select { value: mode().id().to_string(), options: mode_options, onchange: move |v: String| mode.set(GroupMode::from_id(&v)) }
                }
            }
            if mode() != GroupMode::Random {
                p { class: "muted small", {app.t("inclass.groups_avg_hint")} }
            }
            div { class: "row",
                button { class: "btn primary", disabled: groups.is_empty(), onclick: move |_| seed.set(Rng::time_seed()), Icon { name: "shuffle" } {app.t("inclass.groups_redo")} }
                button {
                    class: "btn ghost",
                    disabled: groups.is_empty(),
                    onclick: {
                        let text = text.clone();
                        move |_| {
                            let js = format!("navigator.clipboard.writeText({})", serde_json::to_string(&text).unwrap_or_default());
                            document::eval(&js);
                            app.notify(app.t("inclass.groups_copied"));
                        }
                    },
                    Icon { name: "share" }
                    {app.t("inclass.groups_copy")}
                }
            }
        }
        if groups.is_empty() {
            Empty { text: app.t("tools.picker_empty") }
        } else {
            div { class: "live-groups",
                for (i, g) in groups.iter().enumerate() {
                    Card { key: "{i}", title: app.ta("tools.group_n", &[("n", (i + 1).to_string())]),
                        ul { class: "live-group",
                            for name in g.iter() { li { key: "{name}", "{name}" } }
                        }
                    }
                }
            }
        }
    }
}

// ───────────────────────────── Minuteur ─────────────────────────────

#[component]
fn TimerTab() -> Element {
    let app = use_app();
    let mut total = use_signal(|| 300.0_f64);
    let mut base = use_signal(|| 0.0_f64);
    let mut started = use_signal(|| None::<Instant>);
    let mut tick = use_signal(|| 0u32);
    let mut done = use_signal(|| false);
    let mut custom = use_signal(String::new);

    use_future(move || async move {
        loop {
            platform::sleep_ms(250).await;
            let Some(t0) = *started.peek() else { continue };
            if base.peek().to_owned() + t0.elapsed().as_secs_f64() >= *total.peek() {
                started.set(None);
                base.set(*total.peek());
                done.set(true);
            }
            tick += 1;
        }
    });

    let _ = tick();
    let elapsed = base() + started().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
    let remaining = (total() - elapsed).max(0.0);
    let secs = remaining.ceil() as u64;
    let ratio = if total() > 0.0 {
        (remaining / total()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let running = started().is_some();
    let mut set_total = move |s: f64| {
        total.set(s);
        base.set(0.0);
        started.set(None);
        done.set(false);
    };

    rsx! {
        Card { title: app.t("inclass.tab_timer"),
            div { class: "row",
                for m in [1u32, 3, 5, 10, 15] {
                    button {
                        key: "{m}",
                        class: if (total() - m as f64 * 60.0).abs() < 0.5 { "chip on" } else { "chip" },
                        onclick: move |_| set_total(m as f64 * 60.0),
                        {app.ta("inclass.timer_min", &[("n", m.to_string())])}
                    }
                }
                label { class: "inline",
                    {app.t("inclass.timer_custom")}
                    input {
                        class: "tiny", inputmode: "decimal", value: "{custom}",
                        oninput: move |e| custom.set(e.value()),
                        onchange: move |e| {
                            if let Some(m) = iteach_core::i18n::parse_number(&e.value()).filter(|m| *m > 0.0 && *m <= 600.0) {
                                set_total(m * 60.0);
                            }
                        },
                    }
                }
            }
            div { class: if done() { "live-timer done" } else { "live-timer" },
                if done() { {app.t("inclass.timer_done")} } else { "{secs / 60}:{secs % 60:02}" }
            }
            div { class: "live-progress", div { class: "live-progress-fill", style: "width: {ratio * 100.0}%" } }
            div { class: "row",
                if running {
                    button { class: "btn primary", onclick: move |_| {
                        if let Some(t0) = started() { base += t0.elapsed().as_secs_f64(); }
                        started.set(None);
                    }, Icon { name: "stop" } {app.t("inclass.timer_pause")} }
                } else {
                    button { class: "btn primary", onclick: move |_| {
                        if remaining <= 0.0 { base.set(0.0); }
                        done.set(false);
                        started.set(Some(Instant::now()));
                    }, Icon { name: "play" } {app.t("inclass.timer_start")} }
                }
                button { class: "btn ghost", onclick: move |_| { base.set(0.0); started.set(None); done.set(false); }, Icon { name: "refresh" } {app.t("inclass.timer_reset")} }
            }
        }
    }
}
