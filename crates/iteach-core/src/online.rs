//! Services en ligne (fonctionnalité `online`) :
//! - géocodage d'adresses belges (OpenStreetMap Nominatim) ;
//! - temps de trajet routier (OSRM) ;
//! - vérification des nouvelles versions publiées sur GitHub.
//!
//! Toutes les fonctions sont bloquantes : à appeler hors du fil de l'UI.
//! Aucune donnée personnelle n'est envoyée, hormis l'adresse à géocoder.

use crate::model::{GeoPoint, TravelMode};
use serde::Deserialize;

pub const REPO: &str = "barracudapps/iTeach";
const USER_AGENT: &str = concat!(
    "iTeach/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/barracudapps/iTeach)"
);

fn get(url: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    ureq::get(url).header("User-Agent", USER_AGENT)
}

#[derive(Clone, Debug, PartialEq)]
pub struct GeoResult {
    pub label: String,
    pub point: GeoPoint,
}

#[derive(Deserialize)]
struct NominatimHit {
    display_name: String,
    lat: String,
    lon: String,
}

/// Recherche une adresse (limitée à la Belgique et aux pays voisins).
pub fn geocode(query: &str) -> Result<Vec<GeoResult>, String> {
    let hits: Vec<NominatimHit> = get("https://nominatim.openstreetmap.org/search")
        .query("format", "json")
        .query("limit", "5")
        .query("countrycodes", "be,nl,lu,fr,de")
        .query("q", query)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    Ok(hits
        .into_iter()
        .filter_map(|h| {
            Some(GeoResult {
                label: h.display_name,
                point: GeoPoint {
                    lat: h.lat.parse().ok()?,
                    lon: h.lon.parse().ok()?,
                },
            })
        })
        .collect())
}

#[derive(Deserialize)]
struct OsrmResponse {
    routes: Vec<OsrmRoute>,
}
#[derive(Deserialize)]
struct OsrmRoute {
    duration: f64,
}

/// Temps de trajet routier (minutes). Le serveur public OSRM ne connaît que
/// la voiture : pour les autres modes, l'estimation hors ligne est utilisée.
pub fn route_minutes(a: GeoPoint, b: GeoPoint, mode: TravelMode) -> Result<u32, String> {
    if mode != TravelMode::Car {
        return Ok(crate::planning::estimate_minutes(a, b, mode));
    }
    let url = format!(
        "https://router.project-osrm.org/route/v1/driving/{},{};{},{}?overview=false",
        a.lon, a.lat, b.lon, b.lat
    );
    let r: OsrmResponse = get(&url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    // + 5 min de stationnement, comme l'estimation hors ligne.
    r.routes
        .first()
        .map(|r| (r.duration / 60.0).ceil() as u32 + 5)
        .ok_or_else(|| "no route".into())
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn version(&self) -> Option<semver::Version> {
        semver::Version::parse(self.tag_name.trim_start_matches('v')).ok()
    }
    /// Fichier de la release adapté à la plateforme courante (APK, DMG, MSI…).
    pub fn asset_for_platform(&self) -> Option<&Asset> {
        let wanted: &[&str] = if cfg!(target_os = "android") {
            &[".apk"]
        } else if cfg!(target_os = "macos") {
            &[".dmg"]
        } else if cfg!(target_os = "windows") {
            &["-setup.exe", ".msi"]
        } else if cfg!(target_os = "linux") {
            &[".AppImage", ".deb"]
        } else {
            &[]
        };
        wanted
            .iter()
            .find_map(|ext| self.assets.iter().find(|a| a.name.ends_with(ext)))
    }
}

/// Dernière version publiée (release GitHub non brouillon, non pré-release).
pub fn latest_release() -> Result<Release, String> {
    get(&format!(
        "https://api.github.com/repos/{REPO}/releases/latest"
    ))
    .header("Accept", "application/vnd.github+json")
    .call()
    .map_err(|e| e.to_string())?
    .body_mut()
    .read_json()
    .map_err(|e| e.to_string())
}

/// `latest` est-elle plus récente que `current` (SemVer) ?
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (
        semver::Version::parse(latest.trim_start_matches('v')),
        semver::Version::parse(current.trim_start_matches('v')),
    ) {
        (Ok(l), Ok(c)) => l > c,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("garbage", "0.1.0"));
    }
}
