//! Intégration avec la plateforme : tâches bloquantes hors du fil de l'UI,
//! ouverture de fichiers, géolocalisation, mises à jour automatiques.

use dioxus::prelude::*;
use iteach_core::model::GeoPoint;
use iteach_core::online::{self, Release};
use std::path::Path;

/// Exécute une fonction bloquante (réseau, disque) dans un fil séparé.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.await.map_err(|_| "task cancelled".to_string())
}

pub async fn sleep_ms(ms: u64) {
    let _ = blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

/// Ouvre un fichier, un dossier ou une URL avec l'application par défaut.
pub fn open_path(path: &Path) -> Result<(), String> {
    #[cfg(feature = "desktop")]
    {
        open::that_detached(path).map_err(|e| e.to_string())
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = path;
        Err("unsupported".into())
    }
}

pub fn can_open_files() -> bool {
    cfg!(feature = "desktop")
}

/// Position actuelle via l'API de géolocalisation de la WebView.
pub async fn current_position() -> Result<GeoPoint, String> {
    let mut ev = document::eval(
        r#"
        if (!navigator.geolocation) {
            dioxus.send({ ok: false, err: "unsupported" });
        } else {
            navigator.geolocation.getCurrentPosition(
                (p) => dioxus.send({ ok: true, lat: p.coords.latitude, lon: p.coords.longitude }),
                (e) => dioxus.send({ ok: false, err: e.message || "denied" }),
                { enableHighAccuracy: true, timeout: 15000, maximumAge: 60000 }
            );
        }
        "#,
    );
    let v: serde_json::Value = ev.recv().await.map_err(|e| format!("{e:?}"))?;
    if v["ok"].as_bool() == Some(true) {
        Ok(GeoPoint {
            lat: v["lat"].as_f64().unwrap_or_default(),
            lon: v["lon"].as_f64().unwrap_or_default(),
        })
    } else {
        Err(v["err"].as_str().unwrap_or("error").to_string())
    }
}

/// Vérifie si une version plus récente est publiée sur GitHub.
pub async fn check_update() -> Result<Option<Release>, String> {
    let release = blocking(online::latest_release).await??;
    Ok(online::is_newer(&release.tag_name, iteach_core::VERSION).then_some(release))
}

/// Installe automatiquement la dernière version (desktop : remplace l'exécutable).
/// Renvoie la version installée.
#[cfg(feature = "desktop")]
pub async fn install_update() -> Result<String, String> {
    blocking(|| {
        let status = self_update::backends::github::Update::configure()
            .repo_owner("barracudapps")
            .repo_name("iTeach")
            .bin_name("iteach")
            // Archive du binaire brut (pas le .dmg/.msi) : « iteach-vX.Y.Z-<cible>.tar.gz|zip ».
            .asset_identifier("iteach-v")
            .current_version(iteach_core::VERSION)
            .show_download_progress(false)
            .show_output(false)
            .no_confirm(true)
            .build()
            .map_err(|e| e.to_string())?
            .update()
            .map_err(|e| e.to_string())?;
        Ok(status.version().to_string())
    })
    .await?
}

pub fn can_self_update() -> bool {
    cfg!(feature = "desktop")
}

/// Encode une chaîne pour une URL (`mailto:`…).
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Date du jour (`ITEACH_TODAY=AAAA-MM-JJ` permet de la simuler : démo, captures).
pub fn today() -> chrono::NaiveDate {
    std::env::var("ITEACH_TODAY")
        .ok()
        .and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
        .unwrap_or_else(|| chrono::Local::now().date_naive())
}

/// Date et heure actuelles (cohérentes avec `today`).
pub fn now() -> chrono::NaiveDateTime {
    today().and_time(chrono::Local::now().time())
}

/// Identifiant d'application sous lequel envoyer les notifications macOS : celui
/// d'iTeach dans un paquet `.app`, sinon le Terminal (binaire lancé à la main).
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn macos_bundle_id() -> &'static str {
    let bundled = std::env::current_exe()
        .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(false);
    if bundled {
        "be.barracudapps.iteach"
    } else {
        "com.apple.Terminal"
    }
}

/// Notification système (ordinateur). Sur mobile, l'alerte reste dans l'application.
pub fn system_notify(title: &str, body: &str) {
    #[cfg(feature = "desktop")]
    {
        let (title, body) = (title.to_string(), body.to_string());
        std::thread::spawn(move || {
            // macOS : sans application déclarée, `mac-notification-sys` cherche un
            // identifiant par AppleScript ; macOS ouvre alors la boîte « Où se trouve… ? »
            // hors du thread principal et AppKit fait planter l'application.
            #[cfg(target_os = "macos")]
            {
                static SET: std::sync::Once = std::sync::Once::new();
                SET.call_once(|| {
                    let _ = notify_rust::set_application(macos_bundle_id());
                });
            }
            let _ = notify_rust::Notification::new()
                .appname("iTeach")
                .summary(&title)
                .body(&body)
                .show();
        });
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = (title, body);
    }
}
