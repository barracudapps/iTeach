//! Chiffrement des données sensibles (données d'élèves) au repos et des
//! paquets partagés : Argon2id (dérivation de clé à partir du mot de passe)
//! et XChaCha20-Poly1305 (chiffrement authentifié). Aucune donnée n'est
//! récupérable sans le mot de passe : il n'existe pas de « porte dérobée ».
//!
//! Format : `ITEACHENC1`, m_cost (u32 LE), t_cost (u32 LE), sel (16), nonce (24), texte chiffré.
//! L'en-tête complet est authentifié (données associées).

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

const MAGIC: &[u8; 10] = b"ITEACHENC1";
const HEADER: usize = 10 + 4 + 4 + 16 + 24;
/// Paramètres Argon2id (recommandation OWASP : 19 MiB, 2 passes).
const M_COST: u32 = 19 * 1024;
const T_COST: u32 = 2;
pub const MIN_PASSWORD_LEN: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub enum CryptoError {
    WeakPassword,
    WrongPasswordOrCorrupted,
    NotEncrypted,
    Random,
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CryptoError::WeakPassword => "weak_password",
            CryptoError::WrongPasswordOrCorrupted => "wrong_password",
            CryptoError::NotEncrypted => "not_encrypted",
            CryptoError::Random => "random",
        })
    }
}

impl std::error::Error for CryptoError {}

/// Clé dérivée gardée en mémoire (effacée à la libération).
#[derive(Clone)]
pub struct DerivedKey {
    key: Zeroizing<[u8; 32]>,
    salt: [u8; 16],
    m_cost: u32,
    t_cost: u32,
}

impl std::fmt::Debug for DerivedKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DerivedKey(***)")
    }
}

impl PartialEq for DerivedKey {
    fn eq(&self, other: &Self) -> bool {
        self.salt == other.salt && *self.key == *other.key
    }
}

/// Octets aléatoires du système.
pub fn random_bytes<const N: usize>() -> Result<[u8; N], CryptoError> {
    random::<N>()
}

fn random<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).map_err(|_| CryptoError::Random)?;
    Ok(b)
}

fn derive(
    password: &str,
    salt: &[u8; 16],
    m_cost: u32,
    t_cost: u32,
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let params = Params::new(m_cost, t_cost, 1, Some(32))
        .map_err(|_| CryptoError::WrongPasswordOrCorrupted)?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|_| CryptoError::WrongPasswordOrCorrupted)?;
    Ok(key)
}

/// Vérifie la robustesse minimale d'un mot de passe.
pub fn check_password(password: &str) -> Result<(), CryptoError> {
    let long = password.chars().count() >= MIN_PASSWORD_LEN;
    let varied =
        password.chars().any(|c| c.is_alphabetic()) && password.chars().any(|c| !c.is_alphabetic());
    if long && varied {
        Ok(())
    } else {
        Err(CryptoError::WeakPassword)
    }
}

impl DerivedKey {
    /// Nouvelle clé (nouveau sel) à partir d'un mot de passe.
    pub fn new(password: &str) -> Result<DerivedKey, CryptoError> {
        check_password(password)?;
        let salt = random::<16>()?;
        Ok(DerivedKey {
            key: derive(password, &salt, M_COST, T_COST)?,
            salt,
            m_cost: M_COST,
            t_cost: T_COST,
        })
    }

    /// Retrouve la clé d'un fichier chiffré existant.
    pub fn for_file(password: &str, data: &[u8]) -> Result<DerivedKey, CryptoError> {
        let (m_cost, t_cost, salt) = parse_header(data)?;
        Ok(DerivedKey {
            key: derive(password, &salt, m_cost, t_cost)?,
            salt,
            m_cost,
            t_cost,
        })
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let nonce = random::<24>()?;
        let mut out = Vec::with_capacity(HEADER + plaintext.len() + 16);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.m_cost.to_le_bytes());
        out.extend_from_slice(&self.t_cost.to_le_bytes());
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&nonce);
        let cipher = XChaCha20Poly1305::new(Key::from_slice(self.key.as_ref()));
        let ct = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &out[..HEADER],
                },
            )
            .map_err(|_| CryptoError::Random)?;
        out.extend_from_slice(&ct);
        Ok(out)
    }

    pub fn decrypt(&self, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        let (_, _, salt) = parse_header(data)?;
        if salt != self.salt {
            return Err(CryptoError::WrongPasswordOrCorrupted);
        }
        let cipher = XChaCha20Poly1305::new(Key::from_slice(self.key.as_ref()));
        cipher
            .decrypt(
                XNonce::from_slice(&data[HEADER - 24..HEADER]),
                Payload {
                    msg: &data[HEADER..],
                    aad: &data[..HEADER],
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| CryptoError::WrongPasswordOrCorrupted)
    }
}

fn parse_header(data: &[u8]) -> Result<(u32, u32, [u8; 16]), CryptoError> {
    if !is_encrypted(data) || data.len() < HEADER + 16 {
        return Err(CryptoError::NotEncrypted);
    }
    let m = u32::from_le_bytes(data[10..14].try_into().expect("4 octets"));
    let t = u32::from_le_bytes(data[14..18].try_into().expect("4 octets"));
    // Garde-fous contre un fichier forgé (coût mémoire démesuré).
    if !(8 * 1024..=256 * 1024).contains(&m) || !(1..=10).contains(&t) {
        return Err(CryptoError::WrongPasswordOrCorrupted);
    }
    Ok((m, t, data[18..34].try_into().expect("16 octets")))
}

pub fn is_encrypted(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

/// Chiffre en une fois (paquets partagés) : nouvelle clé, nouveau sel.
pub fn seal(password: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    DerivedKey::new(password)?.encrypt(plaintext)
}

/// Déchiffre en une fois.
pub fn open(password: &str, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    DerivedKey::for_file(password, data)?.decrypt(data)
}

const RAW_MAGIC: &[u8; 10] = b"ITEACHRAW1";

/// Chiffre avec une clé aléatoire de 256 bits (pas de mot de passe) : transferts à usage
/// unique dont la clé voyage dans un lien. `aad` lie le texte chiffré à un contexte.
pub fn seal_with_key(key: &[u8; 32], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let nonce = random::<24>()?;
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let mut full_aad = RAW_MAGIC.to_vec();
    full_aad.extend_from_slice(aad);
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: &full_aad,
            },
        )
        .map_err(|_| CryptoError::Random)?;
    let mut out = Vec::with_capacity(10 + 24 + ct.len());
    out.extend_from_slice(RAW_MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Déchiffre un texte produit par [`seal_with_key`].
pub fn open_with_key(
    key: &[u8; 32],
    aad: &[u8],
    data: &[u8],
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if data.len() < 10 + 24 + 16 || !data.starts_with(RAW_MAGIC) {
        return Err(CryptoError::NotEncrypted);
    }
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let mut full_aad = RAW_MAGIC.to_vec();
    full_aad.extend_from_slice(aad);
    cipher
        .decrypt(
            XNonce::from_slice(&data[10..34]),
            Payload {
                msg: &data[34..],
                aad: &full_aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::WrongPasswordOrCorrupted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_tamper() {
        let sealed = seal("Correct-Horse-9", b"Lucas DUBOIS: 12/20").unwrap();
        assert!(is_encrypted(&sealed));
        assert!(
            !sealed.windows(5).any(|w| w == b"Lucas"),
            "texte clair absent"
        );
        assert_eq!(
            &*open("Correct-Horse-9", &sealed).unwrap(),
            b"Lucas DUBOIS: 12/20"
        );
        assert_eq!(
            open("mauvais-mot-2", &sealed).unwrap_err(),
            CryptoError::WrongPasswordOrCorrupted
        );
        let mut tampered = sealed.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        assert!(open("Correct-Horse-9", &tampered).is_err());
        let mut header = sealed.clone();
        header[20] ^= 1; // sel modifié → authentification échoue
        assert!(open("Correct-Horse-9", &header).is_err());
        // Deux chiffrements du même contenu diffèrent (nonce aléatoire).
        assert_ne!(
            seal("Correct-Horse-9", b"x").unwrap(),
            seal("Correct-Horse-9", b"x").unwrap()
        );
    }

    #[test]
    fn password_policy() {
        assert_eq!(check_password("court1"), Err(CryptoError::WeakPassword));
        assert_eq!(
            check_password("seulementdeslettres"),
            Err(CryptoError::WeakPassword)
        );
        assert!(check_password("classe5A-2026").is_ok());
    }
}
