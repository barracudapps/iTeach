//! Sauvegardes automatiques locales et synchronisation par dossier partagé
//! (iCloud Drive, OneDrive, Google Drive, Dropbox…).
//!
//! Sécurité : la synchronisation **exige** des données chiffrées (mot de
//! passe) car le dossier choisi est en général copié sur un service tiers.
//! Le fichier `iteach-sync.iteach` contient un en-tête lisible (version,
//! appareil, date : **aucune donnée d'élève**) suivi du contenu chiffré
//! exactement comme une sauvegarde manuelle. Les sauvegardes automatiques ont
//! le même niveau de protection que le fichier de données (jamais moindre).

use crate::model::{Data, DATA_VERSION};
use crate::storage::Store;
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Nom du fichier de synchronisation dans le dossier partagé.
pub const SYNC_FILE: &str = "iteach-sync.iteach";
/// Fichier d'état local (jamais synchronisé).
pub const STATE_FILE: &str = "sync-state.json";
const MAGIC: &str = "ITEACHSYNC1";
/// Version du format du fichier de synchronisation.
pub const FORMAT: u32 = 1;
/// Délai minimal entre deux envois vers le dossier partagé.
pub const DEBOUNCE_SECS: i64 = 30;
/// Délai entre deux sauvegardes automatiques.
pub const BACKUP_EVERY_HOURS: i64 = 24;
/// Sauvegardes quotidiennes et hebdomadaires (lundis) conservées.
pub const KEEP_DAILY: usize = 7;
pub const KEEP_WEEKLY: usize = 4;
/// Taille maximale lue pour l'en-tête.
const MAX_HEADER: usize = 4096;

// ---------------------------------------------------------------- en-tête

/// En-tête public du fichier de synchronisation (sans donnée d'élève).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncHeader {
    pub format: u32,
    pub device_id: String,
    pub device_name: String,
    /// Date d'enregistrement (RFC 3339, UTC).
    pub saved_at: String,
    pub data_version: u32,
}

/// Nettoie le nom d'appareil (affiché dans l'autre appareil) : pas de
/// caractères de contrôle, 60 caractères au plus.
pub fn clean_device_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect();
    if s.is_empty() {
        "iTeach".into()
    } else {
        s
    }
}

/// Nom d'appareil par défaut (nom d'hôte si disponible).
pub fn default_device_name() -> String {
    ["HOSTNAME", "COMPUTERNAME", "HOST"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .map(|v| clean_device_name(&v))
        .find(|v| v != "iTeach")
        .unwrap_or_else(|| "iTeach".into())
}

/// Assemble `ITEACHSYNC1\n<en-tête JSON>\n<contenu>`.
pub fn encode_file(header: &SyncHeader, payload: &[u8]) -> Vec<u8> {
    let json = serde_json::to_string(header).unwrap_or_default();
    let mut out = Vec::with_capacity(MAGIC.len() + json.len() + 2 + payload.len());
    out.extend_from_slice(MAGIC.as_bytes());
    out.push(b'\n');
    out.extend_from_slice(json.as_bytes());
    out.push(b'\n');
    out.extend_from_slice(payload);
    out
}

/// Décode l'en-tête et renvoie aussi le début du contenu. Fonctionne sur un
/// fichier tronqué tant que l'en-tête est complet.
pub fn decode_file(bytes: &[u8]) -> Result<(SyncHeader, &[u8]), String> {
    let rest = bytes
        .strip_prefix(MAGIC.as_bytes())
        .and_then(|r| r.strip_prefix(b"\n"))
        .ok_or("not_a_sync_file")?;
    let end = rest
        .iter()
        .take(MAX_HEADER)
        .position(|b| *b == b'\n')
        .ok_or("bad_header")?;
    let header: SyncHeader = serde_json::from_slice(&rest[..end]).map_err(|_| "bad_header")?;
    if header.format > FORMAT {
        return Err("newer_format".into());
    }
    Ok((header, &rest[end + 1..]))
}

// ---------------------------------------------------------------- état local

/// État local de synchronisation (fichier `sync-state.json`, non synchronisé).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncState {
    /// Dernier enregistrement local des données.
    #[serde(default)]
    pub last_local_save_at: Option<String>,
    /// `saved_at` de la version du dossier partagé sur laquelle nos données
    /// sont basées (chargée, ou écrite par nous).
    #[serde(default)]
    pub last_sync_at: Option<String>,
    /// Version distante ignorée par l'utilisateur (`saved_at`).
    #[serde(default)]
    pub dismissed_remote_at: Option<String>,
    /// Dernière sauvegarde automatique.
    #[serde(default)]
    pub last_backup_at: Option<String>,
}

pub fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

impl SyncState {
    pub fn load(dir: &Path) -> SyncState {
        fs::read_to_string(dir.join(STATE_FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        crate::storage::write_private_file(&dir.join(STATE_FILE), &json)
    }

    pub fn mark_local_save(&mut self, now: DateTime<Utc>) {
        self.last_local_save_at = Some(stamp(now));
    }

    /// Nos données correspondent à la version distante `saved_at`.
    pub fn mark_synced(&mut self, saved_at: &str) {
        self.last_sync_at = Some(saved_at.to_string());
        self.dismissed_remote_at = None;
    }

    /// Modifications locales non encore envoyées ?
    pub fn is_dirty(&self) -> bool {
        match (&self.last_local_save_at, &self.last_sync_at) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(l), Some(s)) => match (parse_time(l), parse_time(s)) {
                (Some(l), Some(s)) => l > s,
                _ => true,
            },
        }
    }

    pub fn is_dismissed(&self, remote: &SyncHeader) -> bool {
        self.dismissed_remote_at.as_deref() == Some(remote.saved_at.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncDecision {
    /// Rien à faire.
    UpToDate,
    /// Une version plus récente (autre appareil) existe, sans modification locale.
    RemoteNewer,
    /// Version distante plus récente **et** modifications locales non envoyées.
    Conflict,
    /// Seules nos modifications sont à envoyer.
    LocalNewer,
}

/// Compare l'état local et l'en-tête distant.
pub fn decide(state: &SyncState, own_device_id: &str, remote: &SyncHeader) -> SyncDecision {
    let dirty = state.is_dirty();
    let remote_new = remote.device_id != own_device_id
        && match (
            parse_time(&remote.saved_at),
            state.last_sync_at.as_deref().and_then(parse_time),
        ) {
            (Some(r), Some(s)) => r > s,
            (Some(_), None) => true,
            (None, _) => false,
        };
    match (remote_new, dirty) {
        (true, true) => SyncDecision::Conflict,
        (true, false) => SyncDecision::RemoteNewer,
        (false, true) => SyncDecision::LocalNewer,
        (false, false) => SyncDecision::UpToDate,
    }
}

/// Faut-il envoyer maintenant (au plus un envoi toutes les `DEBOUNCE_SECS`) ?
pub fn debounce_ready(last_attempt: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    match last_attempt {
        None => true,
        Some(t) => now - t >= Duration::seconds(DEBOUNCE_SECS) || now < t,
    }
}

/// Une sauvegarde automatique est-elle due (dernière > 24 h ou jamais) ?
pub fn backup_due(state: &SyncState, now: DateTime<Utc>) -> bool {
    match state.last_backup_at.as_deref().and_then(parse_time) {
        None => true,
        Some(t) => now - t >= Duration::hours(BACKUP_EVERY_HOURS) || now < t,
    }
}

/// Reporte sur les données distantes l'identité de CET appareil (le profil est
/// synchronisé, mais pas le dossier, le nom ni l'identifiant de l'appareil).
pub fn keep_device(local: &crate::model::Profile, remote: &mut Data) {
    remote.profile.sync_dir = local.sync_dir.clone();
    remote.profile.device_name = local.device_name.clone();
    remote.profile.device_id = local.device_id.clone();
}

// ---------------------------------------------------------------- sauvegardes

pub fn backup_name(date: NaiveDate) -> String {
    format!("iteach-{}.iteach", date.format("%Y%m%d"))
}

pub fn parse_backup_date(name: &str) -> Option<NaiveDate> {
    let d = name.strip_prefix("iteach-")?.strip_suffix(".iteach")?;
    if d.len() != 8 {
        return None;
    }
    NaiveDate::parse_from_str(d, "%Y%m%d").ok()
}

/// Noms à supprimer : on garde les 7 plus récentes sauvegardes quotidiennes,
/// plus les 4 dernières du lundi ; la sauvegarde du jour et celles datées du
/// futur (horloge déréglée) ne sont jamais supprimées ; les autres fichiers
/// ne sont jamais touchés.
pub fn rotation_to_delete(names: &[String], today: NaiveDate) -> Vec<String> {
    let mut dated: Vec<(NaiveDate, &String)> = names
        .iter()
        .filter_map(|n| parse_backup_date(n).map(|d| (d, n)))
        .collect();
    dated.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut keep: Vec<&String> = dated
        .iter()
        .filter(|(d, _)| *d >= today)
        .map(|(_, n)| *n)
        .collect();
    let daily: Vec<&(NaiveDate, &String)> = dated.iter().filter(|(d, _)| *d < today).collect();
    let n_daily = KEEP_DAILY.saturating_sub(keep.len());
    keep.extend(daily.iter().take(n_daily).map(|(_, n)| *n));
    keep.extend(
        daily
            .iter()
            .skip(n_daily)
            .filter(|(d, _)| d.weekday() == Weekday::Mon)
            .take(KEEP_WEEKLY)
            .map(|(_, n)| *n),
    );
    dated
        .iter()
        .filter(|(_, n)| !keep.contains(n))
        .map(|(_, n)| (*n).clone())
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupInfo {
    pub name: String,
    pub date: NaiveDate,
    pub size: u64,
}

pub fn backups_dir(store: &Store) -> PathBuf {
    store.dir().join("backups")
}

/// Sauvegardes automatiques, de la plus récente à la plus ancienne.
pub fn list_backups(store: &Store) -> Vec<BackupInfo> {
    let mut out: Vec<BackupInfo> = fs::read_dir(backups_dir(store))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            Some(BackupInfo {
                date: parse_backup_date(&name)?,
                size: e.metadata().ok()?.len(),
                name,
            })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.date));
    out
}

/// Écrit la sauvegarde du jour (chiffrée si les données le sont) puis applique
/// la rotation. Remplace la sauvegarde du même jour.
pub fn write_backup(store: &Store, data: &Data, today: NaiveDate) -> io::Result<String> {
    let dir = backups_dir(store);
    fs::create_dir_all(&dir)?;
    crate::storage::restrict_dir_path(store.dir());
    crate::storage::restrict_dir_path(&dir);
    let bytes = store.protect(crate::storage::backup_json(data).as_bytes())?;
    let name = backup_name(today);
    let tmp = dir.join("backup.tmp");
    crate::storage::write_private_file(&tmp, &bytes)?;
    fs::rename(&tmp, dir.join(&name))?;
    let names: Vec<String> = list_backups(store).into_iter().map(|b| b.name).collect();
    for old in rotation_to_delete(&names, today) {
        let _ = fs::remove_file(dir.join(old));
    }
    Ok(name)
}

/// Lit une sauvegarde automatique (nom de fichier validé).
pub fn read_backup(store: &Store, name: &str, password: Option<&str>) -> Result<Data, String> {
    if parse_backup_date(name).is_none() {
        return Err("bad_name".into());
    }
    let bytes = fs::read(backups_dir(store).join(name)).map_err(|e| e.to_string())?;
    store.open_bytes(&bytes, password)
}

// ---------------------------------------------------------------- dossier partagé

/// Écrit `iteach-sync.iteach` dans `dir`. Refuse si les données ne sont pas
/// chiffrées (aucun envoi en clair vers un dossier partagé).
pub fn push(
    store: &Store,
    dir: &Path,
    device_id: &str,
    device_name: &str,
    data: &Data,
    now: DateTime<Utc>,
) -> Result<SyncHeader, String> {
    if !store.is_unlocked() {
        return Err("password_required".into());
    }
    if !dir.is_dir() {
        return Err("folder_missing".into());
    }
    let json = zeroize::Zeroizing::new(serde_json::to_vec(data).map_err(|e| e.to_string())?);
    let payload = store.protect(&json).map_err(|e| e.to_string())?;
    let header = SyncHeader {
        format: FORMAT,
        device_id: device_id.to_string(),
        device_name: clean_device_name(device_name),
        saved_at: stamp(now),
        data_version: DATA_VERSION,
    };
    let bytes = encode_file(&header, &payload);
    let tmp = dir.join(".iteach-sync.tmp");
    crate::storage::write_private_file(&tmp, &bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dir.join(SYNC_FILE)).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(header)
}

/// Lit uniquement l'en-tête (`None` : pas encore de fichier).
pub fn read_remote_header(dir: &Path) -> Result<Option<SyncHeader>, String> {
    use std::io::Read;
    let path = dir.join(SYNC_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let mut buf = Vec::new();
    fs::File::open(&path)
        .and_then(|f| f.take((MAX_HEADER + 64) as u64).read_to_end(&mut buf))
        .map_err(|e| e.to_string())?;
    decode_file(&buf).map(|(h, _)| Some(h))
}

/// Charge les données du dossier partagé. La clé de la session est essayée
/// d'abord ; sinon le mot de passe fourni.
pub fn load_remote(
    store: &Store,
    dir: &Path,
    password: Option<&str>,
) -> Result<(SyncHeader, Data), String> {
    let bytes = fs::read(dir.join(SYNC_FILE)).map_err(|e| e.to_string())?;
    let (header, payload) = decode_file(&bytes)?;
    if !crate::crypto::is_encrypted(payload) {
        // Jamais de données en clair acceptées depuis un dossier partagé.
        return Err("not_encrypted".into());
    }
    let data = store.open_bytes(payload, password)?;
    Ok((header, crate::storage::migrate(data)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn header(id: &str, at: &str) -> SyncHeader {
        SyncHeader {
            format: FORMAT,
            device_id: id.into(),
            device_name: "Portable".into(),
            saved_at: at.into(),
            data_version: DATA_VERSION,
        }
    }

    #[test]
    fn header_roundtrip() {
        let h = header("abc", "2026-11-29T10:00:00.000Z");
        let bytes = encode_file(&h, b"ITEACHENC1\n\x00binaire\n");
        let (back, payload) = decode_file(&bytes).unwrap();
        assert_eq!(back, h);
        assert_eq!(payload, b"ITEACHENC1\n\x00binaire\n");
        // Fichier tronqué : l'en-tête reste lisible.
        let cut = &bytes[..bytes.len() - 5];
        assert_eq!(decode_file(cut).unwrap().0, h);
        assert!(decode_file(b"n'importe quoi").is_err());
        assert!(decode_file(b"ITEACHSYNC1\n{pas json}\nx").is_err());
        let newer = encode_file(
            &SyncHeader {
                format: 99,
                ..h.clone()
            },
            b"",
        );
        assert_eq!(decode_file(&newer).unwrap_err(), "newer_format");
    }

    #[test]
    fn device_name_cleaned() {
        assert_eq!(clean_device_name("  \n "), "iTeach");
        assert_eq!(clean_device_name("Mac\u{0}\n de Marie"), "Mac de Marie");
        assert_eq!(clean_device_name(&"x".repeat(200)).len(), 60);
    }

    #[test]
    fn decisions() {
        let mut s = SyncState::default();
        let remote = header("autre", "2026-11-29T10:00:00.000Z");
        // Premier démarrage, rien de local : on propose la version distante.
        assert_eq!(decide(&s, "moi", &remote), SyncDecision::RemoteNewer);
        // Données locales jamais envoyées : conflit.
        s.mark_local_save(parse_time("2026-11-28T09:00:00.000Z").unwrap());
        assert_eq!(decide(&s, "moi", &remote), SyncDecision::Conflict);
        // Version distante chargée : à jour.
        s.mark_synced(&remote.saved_at);
        s.last_local_save_at = Some("2026-11-29T10:00:00.000Z".into());
        assert_eq!(decide(&s, "moi", &remote), SyncDecision::UpToDate);
        // Modification locale après la synchro.
        s.mark_local_save(parse_time("2026-11-29T11:00:00.000Z").unwrap());
        assert_eq!(decide(&s, "moi", &remote), SyncDecision::LocalNewer);
        // L'autre appareil enregistre plus tard : conflit.
        let later = header("autre", "2026-11-29T12:00:00.000Z");
        assert_eq!(decide(&s, "moi", &later), SyncDecision::Conflict);
        // Sans modification locale : simple mise à jour distante.
        s.last_sync_at = Some("2026-11-29T11:00:00.000Z".into());
        assert_eq!(decide(&s, "moi", &later), SyncDecision::RemoteNewer);
        // Notre propre fichier n'est jamais « plus récent ».
        let mine = header("moi", "2026-11-29T13:00:00.000Z");
        assert_eq!(decide(&s, "moi", &mine), SyncDecision::UpToDate);
        // Ignorer mémorise la version.
        s.dismissed_remote_at = Some(later.saved_at.clone());
        assert!(s.is_dismissed(&later));
        assert!(!s.is_dismissed(&remote));
        // Horodatage illisible : on ne fait rien.
        let bad = header("autre", "hier");
        s.last_local_save_at = None;
        assert_eq!(decide(&s, "moi", &bad), SyncDecision::UpToDate);
    }

    #[test]
    fn debounce_and_backup_due() {
        let t0 = parse_time("2026-11-29T10:00:00Z").unwrap();
        assert!(debounce_ready(None, t0));
        assert!(!debounce_ready(Some(t0), t0 + Duration::seconds(29)));
        assert!(debounce_ready(Some(t0), t0 + Duration::seconds(30)));
        assert!(
            debounce_ready(Some(t0), t0 - Duration::seconds(5)),
            "horloge reculée"
        );
        let mut s = SyncState::default();
        assert!(backup_due(&s, t0));
        s.last_backup_at = Some(stamp(t0));
        assert!(!backup_due(&s, t0 + Duration::hours(23)));
        assert!(backup_due(&s, t0 + Duration::hours(24)));
    }

    #[test]
    fn rotation() {
        let today = d(2026, 11, 29); // dimanche
        let mut names: Vec<String> = (0..60)
            .map(|i| backup_name(today - Duration::days(i)))
            .collect();
        names.push("notes.txt".into());
        names.push("iteach-2026.iteach".into());
        let del = rotation_to_delete(&names, today);
        let kept: Vec<NaiveDate> = names
            .iter()
            .filter(|n| !del.contains(n))
            .filter_map(|n| parse_backup_date(n))
            .collect();
        // 7 quotidiennes (dont aujourd'hui) + 4 lundis plus anciens.
        assert_eq!(kept.len(), 7 + 4);
        assert!((0..7).all(|i| kept.contains(&(today - Duration::days(i)))));
        let older: Vec<_> = kept
            .iter()
            .filter(|k| **k < today - Duration::days(6))
            .collect();
        assert!(older.iter().all(|k| k.weekday() == Weekday::Mon));
        // Les fichiers étrangers ne sont jamais supprimés.
        assert!(!del.contains(&"notes.txt".to_string()));
        assert!(!del.contains(&"iteach-2026.iteach".to_string()));
        // Un futur (horloge déréglée) n'est jamais supprimé.
        let fut = backup_name(today + Duration::days(3));
        assert!(rotation_to_delete(&[fut], today).is_empty());
        assert!(rotation_to_delete(&[], today).is_empty());
    }

    #[test]
    fn backup_names() {
        let n = backup_name(d(2026, 3, 5));
        assert_eq!(n, "iteach-20260305.iteach");
        assert_eq!(parse_backup_date(&n), Some(d(2026, 3, 5)));
        assert_eq!(parse_backup_date("iteach-2026035.iteach"), None);
        assert_eq!(parse_backup_date("../iteach-20260305.iteach"), None);
    }

    #[test]
    fn backups_follow_data_protection() {
        let dir = tempfile::tempdir().unwrap();
        let data = crate::demo::demo_data(crate::i18n::Lang::Fr);
        // Données en clair : sauvegarde lisible, restaurable.
        let store = Store::new(dir.path());
        let name = write_backup(&store, &data, d(2026, 11, 1)).unwrap();
        assert_eq!(read_backup(&store, &name, None).unwrap(), data);
        // Chiffré : jamais de clair, restaurable avec la clé de session.
        let mut enc = Store::new(dir.path());
        enc.enable_encryption("Secret-2026!", &data).unwrap();
        let name2 = write_backup(&enc, &data, d(2026, 11, 2)).unwrap();
        let raw = fs::read(backups_dir(&enc).join(&name2)).unwrap();
        assert!(crate::crypto::is_encrypted(&raw));
        assert!(!String::from_utf8_lossy(&raw).contains("Dubois"));
        assert_eq!(read_backup(&enc, &name2, None).unwrap(), data);
        assert_eq!(
            crate::storage::restore_bytes(&raw, Some("Secret-2026!")).unwrap(),
            data
        );
        assert!(read_backup(&enc, "../data.enc", None).is_err());
        let list = list_backups(&enc);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, name2);
        // Rotation appliquée à l'écriture.
        for i in 0..20 {
            write_backup(&enc, &data, d(2026, 12, 1) + Duration::days(i)).unwrap();
        }
        assert!(list_backups(&enc).len() <= KEEP_DAILY + KEEP_WEEKLY + 2);
    }

    #[test]
    fn push_requires_password_and_encrypts() {
        let local = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        let data = crate::demo::demo_data(crate::i18n::Lang::Fr);
        let now = Utc::now();
        let plain = Store::new(local.path());
        assert_eq!(
            push(&plain, shared.path(), "a", "Mac", &data, now).unwrap_err(),
            "password_required"
        );
        assert!(!shared.path().join(SYNC_FILE).exists());

        let mut a = Store::new(local.path());
        a.enable_encryption("Secret-2026!", &data).unwrap();
        let h = push(&a, shared.path(), "a", "Mac\nde Marie", &data, now).unwrap();
        assert_eq!(h.device_name, "Mac de Marie");
        let raw = fs::read(shared.path().join(SYNC_FILE)).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Dubois"));
        assert_eq!(read_remote_header(shared.path()).unwrap(), Some(h.clone()));

        // Même appareil : clé de session. Autre appareil (autre sel) : mot de passe.
        assert_eq!(load_remote(&a, shared.path(), None).unwrap().1, data);
        let other = tempfile::tempdir().unwrap();
        let mut b = Store::new(other.path());
        b.enable_encryption("Secret-2026!", &data).unwrap();
        assert!(load_remote(&b, shared.path(), None).is_err());
        assert!(load_remote(&b, shared.path(), Some("faux-1234")).is_err());
        assert_eq!(
            load_remote(&b, shared.path(), Some("Secret-2026!"))
                .unwrap()
                .1,
            data
        );
        // Dossier vide / inexistant.
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(read_remote_header(empty.path()).unwrap(), None);
        assert_eq!(
            push(&a, &empty.path().join("absent"), "a", "Mac", &data, now).unwrap_err(),
            "folder_missing"
        );
    }

    #[test]
    fn keep_device_identity() {
        let mut local = Data::default();
        local.profile.device_id = "local".into();
        local.profile.sync_dir = Some("/x".into());
        local.profile.device_name = "Mac".into();
        let mut remote = Data::default();
        remote.profile.device_id = "remote".into();
        keep_device(&local.profile, &mut remote);
        assert_eq!(remote.profile.device_id, "local");
        assert_eq!(remote.profile.sync_dir.as_deref(), Some("/x"));
    }

    #[test]
    fn state_file_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(SyncState::load(dir.path()), SyncState::default());
        let mut s = SyncState::default();
        s.mark_local_save(Utc::now());
        assert!(s.is_dirty());
        s.save(dir.path()).unwrap();
        assert_eq!(SyncState::load(dir.path()), s);
    }
}
