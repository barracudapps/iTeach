//! Composants réutilisables : icônes, graphiques SVG, conseils, cartes.

pub mod file_picker;
pub mod illustrations;
#[allow(unused_imports)]
pub use illustrations::{Avatar, Illustration};

use crate::state::use_app;
use dioxus::prelude::*;
use iteach_core::advice::Advice;
use iteach_core::i18n::{fmt_percent, Lang};

/// Icônes au trait (style Feather, MIT).
fn icon_paths(name: &str) -> &'static str {
    match name {
        "layers" => {
            r#"<polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/>"#
        }
        "mail" => {
            r#"<path d="M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"/><polyline points="22 6 12 13 2 6"/>"#
        }
        "book" => {
            r#"<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>"#
        }
        "home" => {
            r#"<path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/>"#
        }
        "users" => {
            r#"<path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M23 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>"#
        }
        "edit" => r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4z"/>"#,
        "folder" => {
            r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"#
        }
        "sparkles" => {
            r#"<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="M19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z"/>"#
        }
        "calendar" => {
            r#"<rect x="3" y="4" width="18" height="18" rx="2"/><line x1="16" y1="2" x2="16" y2="6"/><line x1="8" y1="2" x2="8" y2="6"/><line x1="3" y1="10" x2="21" y2="10"/>"#
        }
        "settings" => {
            r#"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"#
        }
        "download" => {
            r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#
        }
        "upload" => {
            r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>"#
        }
        "car" => {
            r#"<path d="M5 17h14v-5l-2-5H7l-2 5z"/><circle cx="7.5" cy="17.5" r="1.5"/><circle cx="16.5" cy="17.5" r="1.5"/>"#
        }
        "pin" => {
            r#"<path d="M21 10c0 7-9 13-9 13s-9-6-9-13a9 9 0 0 1 18 0z"/><circle cx="12" cy="10" r="3"/>"#
        }
        "plus" => r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#,
        "trash" => {
            r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4h6v2"/>"#
        }
        "share" => {
            r#"<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.6" y1="13.5" x2="15.4" y2="17.5"/><line x1="15.4" y1="6.5" x2="8.6" y2="10.5"/>"#
        }
        "open" => {
            r#"<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/>"#
        }
        "alert" => {
            r#"<path d="M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12" y2="17"/>"#
        }
        "check" => r#"<polyline points="20 6 9 17 4 12"/>"#,
        "up" => r#"<polyline points="18 15 12 9 6 15"/>"#,
        "down" => r#"<polyline points="6 9 12 15 18 9"/>"#,
        "back" => r#"<polyline points="15 18 9 12 15 6"/>"#,
        "refresh" => {
            r#"<polyline points="23 4 23 10 17 10"/><path d="M20.5 15a9 9 0 1 1-2.1-9.4L23 10"/>"#
        }
        "print" => {
            r#"<polyline points="6 9 6 2 18 2 18 9"/><path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/><rect x="6" y="14" width="12" height="8"/>"#
        }
        "lightbulb" => {
            r#"<path d="M9 18h6"/><path d="M10 22h4"/><path d="M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z"/>"#
        }
        "clock" => r#"<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>"#,
        "search" => {
            r#"<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#
        }
        "bell" => {
            r#"<path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.7 21a2 2 0 0 1-3.4 0"/>"#
        }
        "help" => {
            r#"<circle cx="12" cy="12" r="10"/><path d="M9.1 9a3 3 0 0 1 5.8 1c0 2-3 3-3 3"/><line x1="12" y1="17" x2="12" y2="17"/>"#
        }
        "sun" => {
            r#"<circle cx="12" cy="12" r="5"/><line x1="12" y1="1" x2="12" y2="3"/><line x1="12" y1="21" x2="12" y2="23"/><line x1="4.2" y1="4.2" x2="5.6" y2="5.6"/><line x1="18.4" y1="18.4" x2="19.8" y2="19.8"/><line x1="1" y1="12" x2="3" y2="12"/><line x1="21" y1="12" x2="23" y2="12"/>"#
        }
        "zap" => r#"<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>"#,
        "grid" => {
            r#"<rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="14" y="14" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/>"#
        }
        "camera" => {
            r#"<path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/>"#
        }
        "lock" => {
            r#"<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
        }
        "message" => r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#,
        "shuffle" => {
            r#"<polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/>"#
        }
        "play" => r#"<polygon points="5 3 19 12 5 21 5 3"/>"#,
        "stop" => r#"<rect x="5" y="5" width="14" height="14" rx="2"/>"#,
        "shield" => r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>"#,
        "link" => {
            r#"<path d="M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7"/><path d="M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7"/>"#
        }
        _ => r#"<circle cx="12" cy="12" r="9"/>"#,
    }
}

#[component]
pub fn Icon(name: String) -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            dangerous_inner_html: icon_paths(&name),
        }
    }
}

/// En-tête de page avec titre, sous-titre et actions.
#[component]
pub fn PageHead(
    title: String,
    #[props(default)] subtitle: String,
    #[props(default)] children: Element,
) -> Element {
    rsx! {
        div { class: "page-head",
            div {
                h1 { "{title}" }
                if !subtitle.is_empty() {
                    p { class: "muted", "{subtitle}" }
                }
            }
            div { class: "actions", {children} }
        }
    }
}

/// Carte avec titre optionnel.
#[component]
pub fn Card(
    #[props(default)] title: String,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    rsx! {
        section { class: "card {class}",
            if !title.is_empty() {
                h2 { "{title}" }
            }
            {children}
        }
    }
}

/// Indicateur chiffré.
#[component]
pub fn Stat(label: String, value: String, #[props(default)] tone: String) -> Element {
    rsx! {
        div { class: "stat {tone}",
            span { class: "stat-value", "{value}" }
            span { class: "stat-label", "{label}" }
        }
    }
}

#[component]
pub fn Empty(
    text: String,
    #[props(default = "empty".to_string())] illustration: String,
) -> Element {
    rsx! {
        div { class: "empty",
            Illustration { name: illustration }
            p { "{text}" }
        }
    }
}

/// Classe CSS selon le ratio et le seuil de réussite.
pub fn tone(ratio: f64, threshold: f64) -> &'static str {
    if ratio < threshold {
        "bad"
    } else if ratio < threshold + 0.15 {
        "mid"
    } else {
        "good"
    }
}

/// Flèche de tendance.
#[component]
pub fn Trend(value: Option<f64>) -> Element {
    let (sym, class) = match value {
        Some(t) if t >= 0.02 => ("↗", "trend up"),
        Some(t) if t <= -0.02 => ("↘", "trend down"),
        Some(_) => ("→", "trend flat"),
        None => ("·", "trend none"),
    };
    rsx! {
        span { class: "{class}", "{sym}" }
    }
}

/// Courbe d'évolution (ratios 0–1), avec série de comparaison optionnelle.
#[component]
pub fn LineChart(
    values: Vec<f64>,
    labels: Vec<String>,
    #[props(default)] compare: Vec<f64>,
    threshold: f64,
    lang: Lang,
) -> Element {
    if values.is_empty() {
        return rsx! {};
    }
    let (w, h, pl, pr, pt, pb) = (340.0, 160.0, 34.0, 10.0, 10.0, 22.0);
    let n = values.len().max(compare.len());
    let step = if n > 1 {
        (w - pl - pr) / (n - 1) as f64
    } else {
        0.0
    };
    let x = move |i: usize| {
        if n > 1 {
            pl + i as f64 * step
        } else {
            (w + pl - pr) / 2.0
        }
    };
    let y = move |v: f64| pt + (1.0 - v.clamp(0.0, 1.0)) * (h - pt - pb);
    let pts = |vals: &[f64]| {
        vals.iter()
            .enumerate()
            .map(|(i, v)| format!("{:.1},{:.1}", x(i), y(*v)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let main_line = pts(&values);
    let cmp_line = pts(&compare);
    let ty = y(threshold);
    let area = format!(
        "{:.1},{:.1} {} {:.1},{:.1}",
        x(0),
        y(0.0),
        main_line,
        x(values.len() - 1),
        y(0.0)
    );
    rsx! {
        svg { class: "chart", view_box: "0 0 {w} {h}", role: "img",
            for g in [0.0, 0.25, 0.5, 0.75, 1.0] {
                line { class: "grid", x1: "{pl}", x2: "{w - pr}", y1: "{y(g)}", y2: "{y(g)}" }
                text { class: "axis", x: "{pl - 6.0}", y: "{y(g) + 3.0}", text_anchor: "end", {fmt_percent(lang, g)} }
            }
            line { class: "threshold", x1: "{pl}", x2: "{w - pr}", y1: "{ty}", y2: "{ty}" }
            polygon { class: "area", points: "{area}" }
            if !compare.is_empty() {
                polyline { class: "line compare", points: "{cmp_line}" }
            }
            polyline { class: "line", points: "{main_line}" }
            for (i, v) in values.iter().enumerate() {
                circle {
                    class: if *v < threshold { "dot bad" } else { "dot" },
                    cx: "{x(i)}",
                    cy: "{y(*v)}",
                    r: "3.5",
                    title { {format!("{} — {}", labels.get(i).cloned().unwrap_or_default(), fmt_percent(lang, *v))} }
                }
            }
        }
    }
}

/// Histogramme de répartition (10 tranches de 10 %).
#[component]
pub fn Histogram(bins: Vec<usize>, threshold: f64) -> Element {
    let max = bins.iter().copied().max().unwrap_or(0).max(1);
    let n = bins.len().max(1);
    rsx! {
        div { class: "histogram",
            for (i, c) in bins.iter().enumerate() {
                div { class: "hbin", key: "{i}",
                    span { class: "hcount", if *c > 0 { "{c}" } }
                    div {
                        class: if ((i as f64 + 0.5) / n as f64) < threshold { "hbar bad" } else { "hbar" },
                        style: "height: {(*c as f64 / max as f64 * 100.0).max(2.0)}%",
                    }
                    span { class: "hlabel", "{i * 100 / n}" }
                }
            }
        }
    }
}

/// Barre de progression horizontale (ratio 0–1).
#[component]
pub fn Meter(ratio: f64, threshold: f64) -> Element {
    rsx! {
        div { class: "meter",
            div { class: "meter-fill {tone(ratio, threshold)}", style: "width: {(ratio * 100.0).clamp(0.0, 100.0)}%" }
            div { class: "meter-threshold", style: "left: {threshold * 100.0}%" }
        }
    }
}

/// Liste de conseils.
#[component]
pub fn AdviceList(items: Vec<Advice>, #[props(default)] show_target: bool) -> Element {
    let app = use_app();
    let lang = app.lang();
    let data = app.data.read();
    if items.is_empty() {
        return rsx! {
            Empty { text: app.t("advice.none") }
        };
    }
    rsx! {
        ul { class: "advice-list",
            for (i, a) in items.iter().enumerate() {
                li { key: "{i}", class: "advice {a.severity.css()}",
                    div { class: "advice-head",
                        Icon { name: if a.severity.css() == "positive" { "check" } else if a.severity.css() == "info" { "lightbulb" } else { "alert" } }
                        strong { {a.title(lang)} }
                    }
                    if show_target {
                        small { class: "muted", {iteach_core::advice::target_label(&data, &a.target, lang)} }
                    }
                    p { {a.body(lang)} }
                }
            }
        }
    }
}

/// Sélecteur générique : liste (valeur, libellé).
#[component]
pub fn Select(
    value: String,
    options: Vec<(String, String)>,
    onchange: EventHandler<String>,
    #[props(default)] placeholder: String,
    #[props(default)] class: String,
) -> Element {
    rsx! {
        select { class: "{class}", onchange: move |e| onchange.call(e.value()),
            if !placeholder.is_empty() {
                option { value: "", selected: value.is_empty(), "{placeholder}" }
            }
            for (v, l) in options {
                option { key: "{v}", value: "{v}", selected: v == value, "{l}" }
            }
        }
    }
}
