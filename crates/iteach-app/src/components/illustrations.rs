//! Illustrations vectorielles (états vides, accueil) et avatars.
//! Style plat, uniquement `currentColor` et variables CSS (thèmes clair/sombre).

#![allow(dead_code)] // Avatar : prêt pour les pages

use dioxus::prelude::*;

fn art(name: &str) -> &'static str {
    match name {
        "classes" => {
            r#"<path d="M10 36 40 14l30 22v30H10z" fill="var(--surface-2)" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><path d="M40 14v-8l10 3-10 3" fill="var(--accent)"/><rect x="33" y="46" width="14" height="20" rx="2" fill="var(--accent)"/><rect x="16" y="42" width="10" height="9" rx="1.5" fill="var(--accent-soft)" stroke="currentColor" stroke-width="1.5"/><rect x="54" y="42" width="10" height="9" rx="1.5" fill="var(--accent-soft)" stroke="currentColor" stroke-width="1.5"/><path d="M4 66h72" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#
        }
        "documents" => {
            r#"<rect x="14" y="14" width="40" height="52" rx="4" fill="var(--surface-2)" stroke="currentColor" stroke-width="2" transform="rotate(-6 34 40)"/><rect x="24" y="10" width="42" height="54" rx="4" fill="var(--surface)" stroke="currentColor" stroke-width="2"/><path d="M32 24h26M32 32h26M32 40h18" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" opacity=".5"/><rect x="32" y="48" width="14" height="8" rx="2" fill="var(--accent)"/>"#
        }
        "calendar" => {
            r#"<rect x="10" y="14" width="60" height="52" rx="6" fill="var(--surface)" stroke="currentColor" stroke-width="2"/><path d="M10 20a6 6 0 0 1 6-6h48a6 6 0 0 1 6 6v10H10z" fill="var(--accent)"/><path d="M26 8v12M54 8v12" stroke="currentColor" stroke-width="3" stroke-linecap="round"/><g fill="var(--accent-soft)" stroke="currentColor" stroke-width="1"><rect x="18" y="38" width="8" height="7" rx="1.5"/><rect x="32" y="38" width="8" height="7" rx="1.5"/><rect x="46" y="38" width="8" height="7" rx="1.5"/><rect x="18" y="51" width="8" height="7" rx="1.5"/></g><rect x="32" y="51" width="8" height="7" rx="1.5" fill="var(--accent)"/>"#
        }
        "quiz" => {
            r#"<rect x="22" y="6" width="36" height="68" rx="7" fill="var(--surface)" stroke="currentColor" stroke-width="2"/><path d="M34 11h12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><g fill="var(--accent)"><rect x="29" y="22" width="9" height="9" rx="1.5"/><rect x="42" y="22" width="9" height="9" rx="1.5"/><rect x="29" y="35" width="9" height="9" rx="1.5"/><rect x="42" y="35" width="4" height="4"/><rect x="47" y="40" width="4" height="4"/></g><rect x="29" y="52" width="22" height="9" rx="4.5" fill="var(--accent-soft)"/>"#
        }
        "success" => {
            r#"<circle cx="40" cy="42" r="22" fill="var(--good-soft)" stroke="var(--good)" stroke-width="3"/><path d="m30 42 7 7 14-15" fill="none" stroke="var(--good)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/><g stroke-linecap="round" stroke-width="3"><path d="M12 14l4 5" stroke="var(--accent)"/><path d="M66 12l-3 6" stroke="var(--mid)"/><path d="M70 40l6 1" stroke="var(--bad)"/><path d="M6 44l6-1" stroke="var(--mid)"/><path d="M40 6v6" stroke="var(--accent)"/></g>"#
        }
        "welcome" => {
            r#"<rect x="6" y="10" width="68" height="40" rx="4" fill="var(--accent-soft)" stroke="currentColor" stroke-width="2"/><path d="M14 22h26M14 30h18M14 38h22" stroke="var(--accent)" stroke-width="2.5" stroke-linecap="round"/><path d="M50 40l6-8 5 5 7-9" fill="none" stroke="var(--good)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/><circle cx="58" cy="58" r="6" fill="var(--mid-soft)" stroke="currentColor" stroke-width="2"/><path d="M47 76v-8a11 11 0 0 1 22 0v8z" fill="var(--accent)"/><path d="M24 50v26M14 76h20" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#
        }
        // "empty" et défaut : boîte vide.
        _ => {
            r#"<path d="M10 34 24 18h32l14 16v28a4 4 0 0 1-4 4H14a4 4 0 0 1-4-4z" fill="var(--surface-2)" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><path d="M10 34h18l3 7h18l3-7h18" fill="var(--surface)" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><g fill="var(--accent)"><circle cx="40" cy="8" r="2.5"/><circle cx="26" cy="12" r="2"/><circle cx="54" cy="12" r="2"/></g>"#
        }
    }
}

/// Illustration décorative ; `name` : empty, classes, documents, calendar, quiz, success, welcome.
#[component]
pub fn Illustration(name: String) -> Element {
    rsx! {
        svg {
            class: "illustration",
            view_box: "0 0 80 80",
            fill: "none",
            "aria-hidden": "true",
            dangerous_inner_html: art(&name),
        }
    }
}

/// Teinte déterministe (FNV-1a) à partir du nom.
fn hue_of(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.trim().to_lowercase().bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h % 360
}

fn initials_of(name: &str) -> String {
    let parts: Vec<char> = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .collect();
    parts
        .first()
        .into_iter()
        .chain(if parts.len() > 1 { parts.last() } else { None })
        .copied()
        .flat_map(char::to_uppercase)
        .collect()
}

/// Pastille d'initiales colorée.
#[component]
pub fn Avatar(name: String, #[props(default = 32)] size: u32) -> Element {
    let hue = hue_of(&name);
    let initials = initials_of(&name);
    let font = (size * 40 / 100).max(9);
    rsx! {
        span {
            class: "avatar",
            role: "img",
            "aria-label": "{name}",
            style: "width:{size}px;height:{size}px;font-size:{font}px;background:hsl({hue} 55% 38%);",
            "{initials}"
        }
    }
}
