//! iTeach — application multiplateforme (Dioxus) pour les enseignants belges.
//!
//! La logique métier est dans `iteach-core` ; ce crate ne contient que
//! l'interface et l'intégration avec la plateforme (fichiers, mises à jour,
//! géolocalisation).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod components;
mod pages;
mod platform;
mod state;

fn main() {
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
        let window = WindowBuilder::new()
            .with_title("iTeach")
            .with_inner_size(LogicalSize::new(1280.0, 840.0))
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
