//! Palette de commandes (Ctrl+K) : recherche globale et actions rapides.

use crate::components::Icon;
use crate::platform;
use crate::state::{use_app, AppState, Page};
use dioxus::prelude::*;

static OPEN: GlobalSignal<bool> = Signal::global(|| false);

/// Ouvre (ou ferme si déjà ouverte) la palette de commandes.
#[allow(dead_code)]
pub fn open_palette() {
    let mut open = OPEN.resolve();
    let v = !open();
    open.set(v);
}

const MAX_GROUP: usize = 8;
const MAX_TOTAL: usize = 30;

/// Écouteur clavier global : envoie « toggle », « open » ou « esc » à Rust.
const LISTENER_JS: &str = r#"
if (window.__iteachPalette) { window.__iteachPalette.dx = dioxus; }
else {
  window.__iteachPalette = { dx: dioxus };
  document.addEventListener('keydown', function (e) {
    var send = function (m) { try { window.__iteachPalette.dx.send(m); } catch (_) {} };
    var k = (e.key || '').toLowerCase();
    if ((e.ctrlKey || e.metaKey) && !e.altKey && k === 'k') {
      e.preventDefault(); send('toggle');
    } else if (e.key === 'Escape') {
      send('esc');
    } else if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      var t = e.target, tag = t && t.tagName ? t.tagName.toLowerCase() : '';
      if (tag === 'input' || tag === 'textarea' || tag === 'select' || (t && t.isContentEditable)) return;
      e.preventDefault(); send('open');
    }
  });
}
"#;

#[derive(Clone)]
enum Act {
    Go(Page),
    Tour,
    Doc(Option<String>),
}

#[derive(Clone)]
struct Item {
    group: usize,
    icon: &'static str,
    title: String,
    sub: String,
    act: Act,
    score: u32,
}

fn fold_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// Minuscules sans accents.
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(fold_char)
        .collect()
}

/// Score de correspondance (plus grand = meilleur), `None` si aucune.
fn score(query: &str, text: &str) -> Option<u32> {
    let q = fold(query.trim());
    if q.is_empty() {
        return Some(0);
    }
    let t = fold(text);
    let words: Vec<&str> = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let len_pen = (t.chars().count() as u32).min(40);
    if t.starts_with(&q) {
        return Some(200 - len_pen);
    }
    if words.iter().any(|w| w.starts_with(q.as_str())) {
        return Some(160 - len_pen);
    }
    if t.contains(&q) {
        return Some(120 - len_pen);
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if !q.contains(' ') && initials.starts_with(&q) {
        return Some(100 - len_pen);
    }
    if !q.contains(' ') && initials.contains(&q) {
        return Some(70 - len_pen);
    }
    // Plusieurs mots, dans n'importe quel ordre.
    let toks: Vec<&str> = q.split_whitespace().collect();
    if toks.len() > 1 && toks.iter().all(|k| words.iter().any(|w| w.starts_with(k))) {
        return Some(90 - len_pen);
    }
    None
}

fn best(query: &str, texts: &[&str]) -> Option<u32> {
    texts.iter().filter_map(|t| score(query, t)).max()
}

fn search(app: &AppState, query: &str) -> Vec<Item> {
    let d = app.data.read();
    let class_name = |id: &str| {
        d.classes
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    };
    let mut groups: Vec<Vec<Item>> = vec![Vec::new(); 6];

    let pages: [(Page, &str, &str); 17] = [
        (Page::Dashboard, "home", "nav.dashboard"),
        (Page::Classes, "users", "nav.classes"),
        (Page::Grades(None), "edit", "nav.grades"),
        (Page::Documents, "folder", "nav.documents"),
        (Page::Generator, "sparkles", "nav.generator"),
        (Page::Planning, "calendar", "nav.planning"),
        (Page::InClass, "zap", "nav.live"),
        (Page::Attendance, "check", "nav.attendance"),
        (Page::Behaviour, "shield", "nav.behaviour"),
        (Page::Journal, "book", "nav.journal"),
        (Page::Worktime, "clock", "nav.worktime"),
        (Page::Meetings, "users", "nav.meetings"),
        (Page::Progression, "layers", "nav.progression"),
        (Page::Substitute, "share", "nav.substitute"),
        (Page::Agenda, "calendar", "nav.agenda"),
        (Page::Direction, "grid", "nav.direction"),
        (Page::Settings, "settings", "nav.settings"),
    ];
    for (page, icon, key) in pages {
        let title = app.t(key);
        if let Some(s) = score(query, &title) {
            groups[0].push(Item {
                group: 0,
                icon,
                title,
                sub: String::new(),
                act: Act::Go(page),
                score: s,
            });
        }
    }
    let actions: [(&str, &str, Option<Page>); 11] = [
        ("plus", "palette.act_new_eval", Some(Page::Grades(None))),
        ("check", "palette.act_attendance", Some(Page::Attendance)),
        ("shield", "behaviour.act", Some(Page::Behaviour)),
        ("book", "palette.act_journal", Some(Page::Journal)),
        ("clock", "worktime.act", Some(Page::Worktime)),
        ("users", "meetings.act", Some(Page::Meetings)),
        ("zap", "palette.act_quiz", Some(Page::InClass)),
        ("sparkles", "palette.act_new_sheet", Some(Page::Generator)),
        ("download", "palette.act_export_agenda", Some(Page::Agenda)),
        ("settings", "nav.settings", Some(Page::Settings)),
        ("help", "palette.act_tour", None),
    ];
    for (icon, key, page) in actions {
        let title = app.t(key);
        if let Some(s) = score(query, &title) {
            groups[1].push(Item {
                group: 1,
                icon,
                title,
                sub: String::new(),
                act: page.map(Act::Go).unwrap_or(Act::Tour),
                score: s,
            });
        }
    }

    if !query.trim().is_empty() {
        for c in &d.classes {
            if let Some(s) = best(query, &[&c.name, &c.group]) {
                groups[2].push(Item {
                    group: 2,
                    icon: "users",
                    title: c.name.clone(),
                    sub: c.year.clone(),
                    act: Act::Go(Page::Class(c.id.clone())),
                    score: s,
                });
            }
        }
        for st in &d.students {
            let full = format!("{} {}", st.first_name, st.last_name);
            let rev = format!("{} {}", st.last_name, st.first_name);
            if let Some(s) = best(query, &[&full, &rev]) {
                groups[3].push(Item {
                    group: 3,
                    icon: "users",
                    title: st.full_name(),
                    sub: class_name(&st.class_id),
                    act: Act::Go(Page::Student(st.id.clone())),
                    score: s,
                });
            }
        }
        let mut evals: Vec<_> = d.evaluations.iter().collect();
        evals.sort_by_key(|e| std::cmp::Reverse(e.date));
        for e in evals {
            let cn = class_name(&e.class_id);
            if let Some(s) = best(query, &[&e.title, &cn, &e.subject]) {
                groups[4].push(Item {
                    group: 4,
                    icon: "edit",
                    title: e.title.clone(),
                    sub: format!("{} · {}", cn, e.date.format("%d/%m/%Y")),
                    act: Act::Go(Page::Grades(Some(e.id.clone()))),
                    score: s.saturating_sub(10),
                });
            }
        }
        for doc in &d.documents {
            let tags = doc.tags.join(" ");
            let ts = score(query, &doc.title);
            let gs = score(query, &tags).map(|s| s.saturating_sub(20));
            if let Some(s) = ts.into_iter().chain(gs).max() {
                groups[5].push(Item {
                    group: 5,
                    icon: "folder",
                    title: doc.title.clone(),
                    sub: doc.tags.join(", "),
                    act: Act::Doc(doc.path.clone()),
                    score: s,
                });
            }
        }
    }

    let mut out = Vec::new();
    for mut g in groups {
        g.sort_by_key(|i| std::cmp::Reverse(i.score)); // tri stable
        g.truncate(MAX_GROUP);
        out.extend(g);
    }
    out.truncate(MAX_TOTAL);
    out
}

fn activate(app: &AppState, act: &Act) {
    match act {
        Act::Go(p) => app.go(p.clone()),
        Act::Tour => crate::pages::tutorial::start(app),
        Act::Doc(path) => match path {
            Some(p) if platform::can_open_files() => {
                if let Err(e) = platform::open_path(std::path::Path::new(p)) {
                    app.error(e);
                }
            }
            _ => app.go(Page::Documents),
        },
    }
}

const GROUP_KEYS: [&str; 6] = [
    "palette.g_pages",
    "palette.g_actions",
    "palette.g_classes",
    "palette.g_students",
    "palette.g_evals",
    "palette.g_docs",
];

#[component]
pub fn CommandPalette() -> Element {
    let app = use_app();
    let mut open = OPEN.resolve();
    let mut query = use_signal(String::new);
    let mut sel = use_signal(|| 0usize);

    // Écouteur clavier global, enregistré une seule fois.
    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(LISTENER_JS);
            while let Ok(msg) = ev.recv::<String>().await {
                match msg.as_str() {
                    "toggle" => {
                        let v = !open();
                        if !v {
                            query.set(String::new());
                        }
                        sel.set(0);
                        open.set(v);
                    }
                    "open" => {
                        if !open() {
                            sel.set(0);
                            open.set(true);
                        }
                    }
                    "esc" if open() => {
                        query.set(String::new());
                        open.set(false);
                    }
                    _ => {}
                }
            }
        });
    });

    // Garde la sélection visible.
    use_effect(move || {
        let _ = sel();
        if open() {
            document::eval(
                "document.querySelector('.pal-item.sel')?.scrollIntoView({block:'nearest'})",
            );
        }
    });

    if !open() {
        return rsx! {};
    }

    let q = query();
    let items = search(&app, &q);
    let count = items.len();
    let cur = sel().min(count.saturating_sub(1));

    let mut close = move || {
        query.set(String::new());
        sel.set(0);
        open.set(false);
    };
    let mut run = move |i: usize, items: &[Item]| {
        if let Some(it) = items.get(i) {
            let act = it.act.clone();
            close();
            activate(&app, &act);
        }
    };

    let items_key = items.clone();
    rsx! {
        div { class: "pal-backdrop", onclick: move |_| close(),
            div {
                class: "pal-box",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": app.t("palette.title"),
                onclick: move |e| e.stop_propagation(),
                div { class: "pal-head",
                    svg {
                        class: "icon", view_box: "0 0 24 24", fill: "none", stroke: "currentColor",
                        stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round",
                        "aria-hidden": "true",
                        circle { cx: "11", cy: "11", r: "7" }
                        line { x1: "21", y1: "21", x2: "16.5", y2: "16.5" }
                    }
                    input {
                        class: "pal-input",
                        id: "palette-input",
                        r#type: "text",
                        autofocus: true,
                        autocomplete: "off",
                        spellcheck: false,
                        placeholder: app.t("palette.placeholder"),
                        value: "{q}",
                        onmounted: move |e| {
                            spawn(async move {
                                let _ = e.set_focus(true).await;
                            });
                        },
                        oninput: move |e| {
                            query.set(e.value());
                            sel.set(0);
                        },
                        onkeydown: move |e| match e.key() {
                            Key::ArrowDown => {
                                e.prevent_default();
                                if count > 0 { sel.set((cur + 1) % count); }
                            }
                            Key::ArrowUp => {
                                e.prevent_default();
                                if count > 0 { sel.set((cur + count - 1) % count); }
                            }
                            Key::Enter => {
                                e.prevent_default();
                                run(cur, &items_key);
                            }
                            Key::Escape => close(),
                            _ => {}
                        },
                    }
                    button { class: "pal-esc", onclick: move |_| close(), "Esc" }
                }
                div { class: "pal-list", role: "listbox",
                    if count == 0 {
                        div { class: "pal-empty", {app.ta("palette.empty", &[("q", q.clone())])} }
                    }
                    for (i, it) in items.iter().enumerate() {
                        if i == 0 || items[i - 1].group != it.group {
                            div { class: "pal-group", {app.t(GROUP_KEYS[it.group])} }
                        }
                        {
                            let items_c = items.clone();
                            rsx! {
                                div {
                                    key: "{i}",
                                    class: if i == cur { "pal-item sel" } else { "pal-item" },
                                    role: "option",
                                    "aria-selected": "{i == cur}",
                                    onmouseenter: move |_| if sel() != i { sel.set(i) },
                                    onclick: move |_| run(i, &items_c),
                                    span { class: "pal-ico", Icon { name: it.icon.to_string() } }
                                    span { class: "pal-title", "{it.title}" }
                                    if !it.sub.is_empty() {
                                        span { class: "pal-sub", "{it.sub}" }
                                    }
                                    if i == cur {
                                        span { class: "pal-enter", "↵" }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "pal-foot",
                    span { kbd { "↑" } kbd { "↓" } " " {app.t("palette.hint_nav")} }
                    span { kbd { "↵" } " " {app.t("palette.hint_open")} }
                    span { kbd { "Esc" } " " {app.t("palette.hint_close")} }
                }
            }
        }
    }
}
