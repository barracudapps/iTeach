//! Stockage local : un fichier `data.json` (écriture atomique + sauvegarde
//! `.bak`) et un dossier `documents/` où sont centralisés les fichiers.
//! Les données restent sur l'appareil de l'enseignant (RGPD).

use crate::crypto::{self, DerivedKey};
use crate::model::{Data, DATA_VERSION};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Identifiant de l'application (bundle / package).
pub const APP_ID: &str = "be.barracudapps.iteach";

/// Dossier de données par défaut, selon la plateforme.
/// `ITEACH_DATA_DIR` permet de le remplacer (tests, démo, portable).
pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("ITEACH_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(target_os = "android") {
        return PathBuf::from(format!("/data/data/{APP_ID}/files"));
    }
    dirs::data_dir()
        .map(|d| d.join("iTeach"))
        .unwrap_or_else(|| PathBuf::from("iTeach-data"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    dir: PathBuf,
    /// Clé de chiffrement (si les données sont protégées par mot de passe).
    key: Option<DerivedKey>,
}

/// Erreur renvoyée quand les données chiffrées attendent le mot de passe.
pub const LOCKED: &str = "iteach:locked";

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Store {
        Store {
            dir: dir.into(),
            key: None,
        }
    }

    pub fn default_location() -> Store {
        Store::new(default_data_dir())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn data_file(&self) -> PathBuf {
        self.dir.join("data.json")
    }

    pub fn encrypted_file(&self) -> PathBuf {
        self.dir.join("data.enc")
    }

    /// Les données sont-elles chiffrées sur le disque ?
    pub fn is_encrypted(&self) -> bool {
        self.encrypted_file().exists()
    }

    pub fn is_unlocked(&self) -> bool {
        self.key.is_some()
    }

    /// Oublie la clé en mémoire (verrouillage manuel).
    pub fn lock(&mut self) {
        self.key = None;
    }

    /// Vérifie un mot de passe sans changer l'état (avant désactivation…).
    pub fn verify_password(&self, password: &str) -> bool {
        fs::read(self.encrypted_file())
            .ok()
            .and_then(|b| {
                DerivedKey::for_file(password, &b)
                    .ok()
                    .map(|k| k.decrypt(&b).is_ok())
            })
            .unwrap_or(false)
    }

    /// Déverrouille les données chiffrées avec le mot de passe.
    pub fn unlock(&mut self, password: &str) -> Result<Data, crypto::CryptoError> {
        let path = self.encrypted_file();
        let bytes = fs::read(&path).map_err(|_| crypto::CryptoError::NotEncrypted)?;
        let key = DerivedKey::for_file(password, &bytes)?;
        let plain = match key.decrypt(&bytes) {
            Ok(p) => p,
            Err(e) => {
                // Repli sur la sauvegarde chiffrée si le fichier principal est abîmé.
                let bak = fs::read(path.with_extension("enc.bak")).map_err(|_| e)?;
                DerivedKey::for_file(password, &bak)?.decrypt(&bak)?
            }
        };
        let data: Data = serde_json::from_slice(&plain)
            .map_err(|_| crypto::CryptoError::WrongPasswordOrCorrupted)?;
        self.key = Some(key);
        Ok(migrate(data))
    }

    /// Active le chiffrement : les données en clair sont écrasées puis supprimées.
    pub fn enable_encryption(&mut self, password: &str, data: &Data) -> Result<(), String> {
        self.key = Some(DerivedKey::new(password).map_err(|e| e.to_string())?);
        self.save(data).map_err(|e| e.to_string())?;
        for p in [
            self.data_file(),
            self.data_file().with_extension("json.bak"),
        ] {
            wipe(&p);
        }
        Ok(())
    }

    /// Désactive le chiffrement (après confirmation du mot de passe par l'appelant).
    pub fn disable_encryption(&mut self, data: &Data) -> io::Result<()> {
        self.key = None;
        self.save(data)?;
        for p in [
            self.encrypted_file(),
            self.encrypted_file().with_extension("enc.bak"),
        ] {
            let _ = fs::remove_file(p);
        }
        Ok(())
    }

    /// Change le mot de passe (nouveau sel).
    pub fn change_password(&mut self, password: &str, data: &Data) -> Result<(), String> {
        self.key = Some(DerivedKey::new(password).map_err(|e| e.to_string())?);
        self.save(data).map_err(|e| e.to_string())
    }

    /// Chiffre un contenu avec la clé courante (sauvegardes) ; en clair sinon.
    pub fn protect(&self, bytes: &[u8]) -> io::Result<Vec<u8>> {
        match &self.key {
            Some(k) => k.encrypt(bytes).map_err(io::Error::other),
            None => Ok(bytes.to_vec()),
        }
    }

    /// Ouvre une sauvegarde ou un contenu synchronisé : la clé de la session
    /// est essayée d'abord (même sel), sinon le mot de passe fourni.
    pub fn open_bytes(&self, bytes: &[u8], password: Option<&str>) -> Result<Data, String> {
        if let (true, Some(k)) = (crypto::is_encrypted(bytes), &self.key) {
            if let Ok(plain) = k.decrypt(bytes) {
                return restore_json(&String::from_utf8_lossy(&plain));
            }
        }
        restore_bytes(bytes, password)
    }

    pub fn documents_dir(&self) -> PathBuf {
        self.dir.join("documents")
    }

    pub fn exports_dir(&self) -> PathBuf {
        self.dir.join("exports")
    }

    /// Charge les données (données vides si le fichier n'existe pas encore).
    /// En cas de fichier corrompu, tente la sauvegarde `.bak`.
    pub fn load(&self) -> io::Result<Data> {
        if self.is_encrypted() {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, LOCKED));
        }
        let path = self.data_file();
        if !path.exists() {
            return Ok(Data::default());
        }
        match read_json(&path) {
            Ok(d) => Ok(migrate(d)),
            Err(e) => {
                let bak = path.with_extension("json.bak");
                if bak.exists() {
                    read_json(&bak).map(migrate)
                } else {
                    Err(e)
                }
            }
        }
    }

    /// Enregistre de façon atomique (fichier temporaire puis renommage).
    pub fn save(&self, data: &Data) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        restrict_dir(&self.dir);
        let (path, bytes, bak_ext) = match &self.key {
            Some(k) => {
                let json =
                    zeroize::Zeroizing::new(serde_json::to_vec(data).map_err(io::Error::other)?);
                (
                    self.encrypted_file(),
                    k.encrypt(&json).map_err(io::Error::other)?,
                    "enc.bak",
                )
            }
            None => (
                self.data_file(),
                serde_json::to_vec_pretty(data).map_err(io::Error::other)?,
                "json.bak",
            ),
        };
        let tmp = path.with_extension("tmp");
        write_private(&tmp, &bytes)?;
        if path.exists() {
            let _ = fs::copy(&path, path.with_extension(bak_ext));
            restrict_file(&path.with_extension(bak_ext));
        }
        fs::rename(&tmp, &path)
    }

    /// Copie un fichier dans le dossier de documents d'iTeach (centralisation)
    /// et renvoie son nouveau chemin. Les doublons de nom sont numérotés.
    pub fn import_file(&self, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let dir = self.documents_dir();
        fs::create_dir_all(&dir)?;
        restrict_dir(&self.dir);
        let target = unique_path(&dir, &sanitize_file_name(name));
        write_private(&target, bytes)?;
        Ok(target)
    }

    /// Écrit un fichier exporté (CSV, HTML, sauvegarde…) dans `exports/`.
    pub fn write_export(&self, name: &str, contents: &[u8]) -> io::Result<PathBuf> {
        let dir = self.exports_dir();
        fs::create_dir_all(&dir)?;
        let target = unique_path(&dir, &sanitize_file_name(name));
        write_private(&target, contents)?;
        Ok(target)
    }
}

/// Écrit un fichier lisible uniquement par l'utilisateur (Unix : 0600).
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(path, bytes)?;
    restrict_file(path);
    Ok(())
}

/// Écriture privée (0600) pour les modules voisins (sauvegardes, synchro).
pub(crate) fn write_private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_private(path, bytes)
}

pub(crate) fn restrict_dir_path(path: &Path) {
    restrict_dir(path);
}

fn restrict_file(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    let _ = path;
}

fn restrict_dir(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    let _ = path;
}

/// Écrase un fichier avec des zéros avant de le supprimer (au mieux : les SSD
/// et systèmes de fichiers journalisés peuvent conserver des copies).
fn wipe(path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        let _ = fs::write(path, vec![0u8; meta.len() as usize]);
        let _ = fs::remove_file(path);
    }
}

fn read_json(path: &Path) -> io::Result<Data> {
    let text = fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Migrations du schéma de données (version par version).
pub fn migrate(mut data: Data) -> Data {
    // v0 → v1 : pas de changement de structure, uniquement le numéro.
    if data.version < DATA_VERSION {
        data.version = DATA_VERSION;
    }
    data
}

/// Nom de fichier sûr sur toutes les plateformes.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "document".into()
    } else {
        cleaned.chars().take(120).collect()
    }
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    (2..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .expect("chemin libre")
}

/// Exporte toutes les données (sauvegarde JSON lisible).
pub fn backup_json(data: &Data) -> String {
    serde_json::to_string_pretty(data).unwrap_or_default()
}

/// Restaure une sauvegarde JSON.
pub fn restore_json(text: &str) -> Result<Data, String> {
    serde_json::from_str(text)
        .map(migrate)
        .map_err(|e| e.to_string())
}

/// Restaure une sauvegarde, chiffrée (mot de passe requis) ou non.
pub fn restore_bytes(bytes: &[u8], password: Option<&str>) -> Result<Data, String> {
    if crypto::is_encrypted(bytes) {
        let plain = crypto::open(password.unwrap_or(""), bytes).map_err(|e| e.to_string())?;
        restore_json(&String::from_utf8_lossy(&plain))
    } else {
        restore_json(&String::from_utf8_lossy(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_and_documents() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut d = store.load().unwrap();
        d.profile.display_name = "M. Janssens".into();
        store.save(&d).unwrap();
        store.save(&d).unwrap();
        assert_eq!(store.load().unwrap().profile.display_name, "M. Janssens");
        assert!(store.data_file().with_extension("json.bak").exists());

        let a = store.import_file("cours/1.pdf", b"x").unwrap();
        let b = store.import_file("cours/1.pdf", b"y").unwrap();
        assert_ne!(a, b);
        assert!(b.file_name().unwrap().to_str().unwrap().contains("(2)"));

        // Fichier corrompu → repli sur la sauvegarde.
        fs::write(store.data_file(), "{oups").unwrap();
        assert_eq!(store.load().unwrap().profile.display_name, "M. Janssens");
    }

    #[test]
    fn encryption_at_rest() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::new(dir.path());
        let d = crate::demo::demo_data(crate::i18n::Lang::Fr);
        store.save(&d).unwrap();
        store.enable_encryption("Secret-2026!", &d).unwrap();
        assert!(!store.data_file().exists(), "plus de copie en clair");
        let raw = fs::read(store.encrypted_file()).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Dubois"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(store.encrypted_file())
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        let locked = Store::new(dir.path());
        assert_eq!(locked.load().unwrap_err().to_string(), LOCKED);
        let mut again = Store::new(dir.path());
        assert!(again.unlock("mauvais-1234").is_err());
        assert_eq!(again.unlock("Secret-2026!").unwrap(), d);
        // Sauvegarde exportée chiffrée et restaurable.
        let backup = again.protect(backup_json(&d).as_bytes()).unwrap();
        assert_eq!(restore_bytes(&backup, Some("Secret-2026!")).unwrap(), d);
        assert!(restore_bytes(&backup, None).is_err());
        again.disable_encryption(&d).unwrap();
        assert_eq!(Store::new(dir.path()).load().unwrap(), d);
    }

    #[test]
    fn backup_roundtrip() {
        let d = crate::demo::demo_data(crate::i18n::Lang::Nl);
        assert_eq!(restore_json(&backup_json(&d)).unwrap(), d);
    }
}
