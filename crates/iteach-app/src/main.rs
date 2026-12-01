//! iTeach — application multiplateforme (Dioxus) pour les enseignants belges.
//!
//! La logique métier est dans `iteach-core` ; ce crate ne contient que
//! l'interface et l'intégration avec la plateforme (fichiers, mises à jour,
//! géolocalisation).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod components;
mod ocr;
mod pages;
mod platform;
mod state;

fn main() {
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
        // `ITEACH_WINDOW_SIZE=400x860` : taille de fenêtre (captures du format mobile).
        let (w, h) = std::env::var("ITEACH_WINDOW_SIZE")
            .ok()
            .and_then(|v| {
                v.split_once('x')
                    .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            })
            .unwrap_or((1280.0, 840.0));
        let window = WindowBuilder::new()
            .with_title("iTeach")
            .with_inner_size(LogicalSize::new(w, h))
            .with_min_inner_size(LogicalSize::new(380.0, 600.0));
        let config = Config::new()
            .with_window(window)
            .with_menu(None)
            .with_disable_context_menu(!cfg!(debug_assertions));
        dioxus::LaunchBuilder::desktop()
            .with_cfg(config)
            .launch(app::Root);
    }
    #[cfg(not(feature = "desktop"))]
    dioxus::launch(app::Root);
}
