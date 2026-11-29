//! Partage : horaires par lien (SMS, QR), paquets de collaboration, fiches de liaison.
//!
//! Les liens d'horaire ne contiennent JAMAIS de données d'élèves. Les paquets contenant
//! des données personnelles (fiches de liaison) sont obligatoirement chiffrés.

use crate::crypto;
use crate::i18n::{tr, tr_args, Lang};
use crate::model::{
    new_id, Class, Data, DocKind, Document, GeoPoint, Place, Question, ScheduleSlot, School,
};
use crate::timetable::DirectionData;
use chrono::{NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

// ─────────────────────────── Base64 ───────────────────────────

const B64_STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const B64_URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64_encode(bytes: &[u8], alphabet: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let chars = chunk.len() + 1;
        for i in 0..4 {
            if i < chars {
                out.push(alphabet[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else if pad {
                out.push('=');
            }
        }
    }
    out
}

fn b64_decode(text: &str, alphabet: &[u8; 64]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    let trimmed = text.trim_end_matches('=');
    for c in trimmed.bytes() {
        let v = alphabet.iter().position(|&a| a == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    // Un reste d'un seul caractère n'est pas valide.
    if trimmed.len() % 4 == 1 {
        return None;
    }
    Some(out)
}

/// Base64url sans remplissage (RFC 4648 §5).
pub fn b64url_encode(bytes: &[u8]) -> String {
    b64_encode(bytes, B64_URL, false)
}

/// Décodage base64url (le remplissage éventuel est toléré).
pub fn b64url_decode(text: &str) -> Option<Vec<u8>> {
    b64_decode(text, B64_URL)
}

fn b64_std_encode(bytes: &[u8]) -> String {
    b64_encode(bytes, B64_STD, true)
}

fn b64_std_decode(text: &str) -> Option<Vec<u8>> {
    b64_decode(text, B64_STD)
}

// ─────────────────────────── Horaire partagé ───────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedSchool {
    /// Nom.
    pub n: String,
    /// Adresse.
    #[serde(default)]
    pub a: String,
    /// Coordonnées (lat, lon).
    #[serde(default)]
    pub p: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedSlot {
    /// Jour (1 = lundi … 7 = dimanche).
    pub d: u8,
    /// Début « HH:MM ».
    pub s: String,
    /// Fin « HH:MM ».
    pub e: String,
    /// Libellé de classe.
    #[serde(default)]
    pub c: String,
    /// Identifiant du cours.
    #[serde(default)]
    pub j: String,
    /// Local.
    #[serde(default)]
    pub r: String,
    /// Indice de l'établissement.
    #[serde(default)]
    pub k: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedSchedule {
    pub v: u8,
    /// Nom de l'enseignant.
    pub owner: String,
    /// Expéditeur (direction, école…).
    pub from: String,
    pub schools: Vec<SharedSchool>,
    pub slots: Vec<SharedSlot>,
}

pub const SCHEME: &str = "iteach";
const LINK_PREFIX: &str = "iteach://schedule?d=";
const MAX_LINK_BYTES: usize = 64 * 1024;
const MAX_SLOTS: usize = 300;
const MAX_SCHOOLS: usize = 20;
const MAX_STR: usize = 120;

fn hhmm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

fn shared_school(name: &str, place: &Place) -> SharedSchool {
    SharedSchool {
        n: name.to_string(),
        a: place.address.clone(),
        p: place.point.map(|g| (g.lat, g.lon)),
    }
}

/// Horaire d'un membre du personnel (mode Direction) prêt à être envoyé.
pub fn schedule_from_timetable(d: &DirectionData, staff_id: &str, from: &str) -> SharedSchedule {
    let mut out = SharedSchedule {
        v: 1,
        owner: d
            .staff(staff_id)
            .map(|s| s.name.clone())
            .unwrap_or_default(),
        from: from.to_string(),
        schools: vec![],
        slots: vec![],
    };
    let Some(tt) = &d.timetable else { return out };
    let mut ids: Vec<String> = vec![];
    for e in tt.for_staff(staff_id) {
        let k = match ids.iter().position(|i| *i == e.school_id) {
            Some(k) => k,
            None => {
                ids.push(e.school_id.clone());
                out.schools.push(match d.school(&e.school_id) {
                    Some(s) => shared_school(&s.name, &s.place),
                    None => SharedSchool {
                        n: String::new(),
                        a: String::new(),
                        p: None,
                    },
                });
                ids.len() - 1
            }
        };
        out.slots.push(SharedSlot {
            d: e.weekday,
            s: hhmm(e.start),
            e: hhmm(e.end),
            c: d.class(&e.class_id)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            j: e.subject.clone(),
            r: e.room.clone().unwrap_or_default(),
            k,
        });
    }
    out
}

/// Horaire personnel de l'enseignant (ses plages) pour le partager avec un collègue.
pub fn schedule_from_data(data: &Data, from: &str) -> SharedSchedule {
    let mut out = SharedSchedule {
        v: 1,
        owner: data.profile.display_name.clone(),
        from: from.to_string(),
        schools: vec![],
        slots: vec![],
    };
    let mut ids: Vec<String> = vec![];
    let mut slots: Vec<&ScheduleSlot> = data.slots.iter().collect();
    slots.sort_by_key(|s| (s.weekday, s.start));
    for s in slots {
        let sid = s.school_id.clone().unwrap_or_default();
        let k = match ids.iter().position(|i| *i == sid) {
            Some(k) => k,
            None => {
                ids.push(sid.clone());
                out.schools.push(match data.school(&sid) {
                    Some(sc) => shared_school(&sc.name, &sc.place),
                    None => SharedSchool {
                        n: String::new(),
                        a: String::new(),
                        p: None,
                    },
                });
                ids.len() - 1
            }
        };
        let class = s
            .class_id
            .as_deref()
            .and_then(|c| data.class(c))
            .map(|c| c.name.clone())
            .unwrap_or_else(|| s.label.clone());
        out.slots.push(SharedSlot {
            d: s.weekday,
            s: hhmm(s.start),
            e: hhmm(s.end),
            c: class,
            j: s.subject.clone().unwrap_or_default(),
            r: s.room.clone(),
            k,
        });
    }
    out
}

/// Lien `iteach://schedule?d=…`.
pub fn encode_link(s: &SharedSchedule) -> String {
    let json = serde_json::to_vec(s).unwrap_or_default();
    format!("{LINK_PREFIX}{}", b64url_encode(&json))
}

fn clip(s: &str) -> String {
    s.chars().take(MAX_STR).collect()
}

fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

/// Décode un lien complet, un lien noyé dans un SMS, ou le code seul.
pub fn decode_link(text: &str) -> Result<SharedSchedule, String> {
    if text.len() > MAX_LINK_BYTES {
        return Err("too_large".into());
    }
    let code: String = match text.find(LINK_PREFIX) {
        Some(i) => text[i + LINK_PREFIX.len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '='))
            .collect(),
        None => text.chars().filter(|c| !c.is_whitespace()).collect(),
    };
    let bytes = b64url_decode(&code).ok_or("invalid")?;
    if bytes.len() > MAX_LINK_BYTES {
        return Err("too_large".into());
    }
    let mut s: SharedSchedule =
        serde_json::from_slice(&bytes).map_err(|_| "invalid".to_string())?;
    if s.v != 1 {
        return Err("version".into());
    }
    if s.slots.len() > MAX_SLOTS || s.schools.len() > MAX_SCHOOLS {
        return Err("too_many".into());
    }
    s.owner = clip(&s.owner);
    s.from = clip(&s.from);
    for sc in &mut s.schools {
        sc.n = clip(&sc.n);
        sc.a = clip(&sc.a);
        if let Some((lat, lon)) = sc.p {
            if !(lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0) {
                sc.p = None;
            }
        }
    }
    for sl in &mut s.slots {
        if !(1..=7).contains(&sl.d) {
            return Err("invalid".into());
        }
        let (Some(a), Some(b)) = (parse_hhmm(&sl.s), parse_hhmm(&sl.e)) else {
            return Err("invalid".into());
        };
        if b <= a {
            return Err("invalid".into());
        }
        if sl.k >= s.schools.len() {
            return Err("invalid".into());
        }
        sl.c = clip(&sl.c);
        sl.j = clip(&sl.j);
        sl.r = clip(&sl.r);
    }
    Ok(s)
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Lien `sms:` (accepté par iOS et Android) avec le texte prérempli.
pub fn sms_link(phone: &str, body: &str) -> String {
    let phone: String = phone
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    format!("sms:{phone}?&body={}", percent_encode(body))
}

/// Message SMS court contenant le lien.
pub fn sms_body(s: &SharedSchedule, lang: Lang) -> String {
    tr_args(
        lang,
        "share.sms_body",
        &[
            ("name", s.owner.clone()),
            ("from", s.from.clone()),
            ("link", encode_link(s)),
        ],
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub added_slots: usize,
    pub replaced_slots: usize,
    pub new_schools: usize,
}

/// Importe un horaire partagé. Idempotent : les plages de même origine sont remplacées.
pub fn import_schedule(data: &mut Data, s: &SharedSchedule) -> ImportSummary {
    let source = format!("shared:{}", s.from);
    let before = data.slots.len();
    data.slots
        .retain(|x| x.source.as_deref() != Some(source.as_str()));
    let mut sum = ImportSummary {
        replaced_slots: before - data.slots.len(),
        ..Default::default()
    };

    // Établissements.
    let mut school_ids: Vec<Option<String>> = vec![];
    for sc in &s.schools {
        let name = sc.n.trim();
        if name.is_empty() {
            school_ids.push(None);
            continue;
        }
        let found = data
            .schools
            .iter()
            .find(|x| x.name.trim().to_lowercase() == name.to_lowercase());
        let id = match found {
            Some(x) => x.id.clone(),
            None => {
                let id = new_id();
                data.schools.push(School {
                    id: id.clone(),
                    name: name.to_string(),
                    place: Place {
                        label: name.to_string(),
                        address: sc.a.clone(),
                        point: sc.p.map(|(lat, lon)| GeoPoint { lat, lon }),
                    },
                });
                sum.new_schools += 1;
                id
            }
        };
        school_ids.push(Some(id));
    }

    for sl in &s.slots {
        let (Some(start), Some(end)) = (parse_hhmm(&sl.s), parse_hhmm(&sl.e)) else {
            continue;
        };
        let label = sl.c.trim();
        let class_id = if label.is_empty() {
            None
        } else {
            data.classes
                .iter()
                .find(|c: &&Class| c.name.trim().to_lowercase() == label.to_lowercase())
                .map(|c| c.id.clone())
        };
        data.slots.push(ScheduleSlot {
            id: new_id(),
            weekday: sl.d,
            start,
            end,
            label: if class_id.is_none() {
                label.to_string()
            } else {
                String::new()
            },
            class_id,
            school_id: school_ids.get(sl.k).cloned().flatten(),
            subject: if sl.j.is_empty() {
                None
            } else {
                Some(sl.j.clone())
            },
            room: sl.r.clone(),
            source: Some(source.clone()),
        });
        sum.added_slots += 1;
    }
    sum
}

// ─────────────────────────── Paquets de collaboration ───────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageDoc {
    pub title: String,
    #[serde(default)]
    pub kind: DocKind,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub file_name: String,
    pub bytes_b64: String,
}

/// Fiche de liaison (tuteur, logopède, co-titulaire…).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StudentLiaison {
    pub name: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub accommodations: String,
    #[serde(default)]
    pub notes: String,
    /// (date, id du canal, résumé)
    #[serde(default)]
    pub contacts: Vec<(String, String, String)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Package {
    pub v: u8,
    pub created: NaiveDateTime,
    pub author: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default)]
    pub documents: Vec<PackageDoc>,
    #[serde(default)]
    pub schedule: Option<SharedSchedule>,
    #[serde(default)]
    pub students: Vec<StudentLiaison>,
    /// Relevé de points demandé par la direction ou un collègue (toujours chiffré).
    #[serde(default)]
    pub gradebook: Option<crate::exchange::Gradebook>,
}

#[derive(Clone, Debug, Default)]
pub struct PackageContent {
    pub gradebook: Option<crate::exchange::Gradebook>,
    pub questions: Vec<String>,
    pub documents: Vec<String>,
    pub schedule: bool,
    pub students: Vec<String>,
    pub note: String,
}

const MAX_BUILD_BYTES: usize = 25 * 1024 * 1024;
const MAX_READ_BYTES: usize = 30 * 1024 * 1024;

fn now() -> NaiveDateTime {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    chrono::DateTime::from_timestamp(secs, 0)
        .unwrap_or_default()
        .naive_utc()
}

/// Construit un paquet. `read_file` lit le contenu d'un document à partir de son chemin.
pub fn build_package(
    data: &Data,
    content: &PackageContent,
    read_file: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Package {
    let questions = data
        .questions
        .iter()
        .filter(|q| content.questions.contains(&q.id))
        .cloned()
        .collect();

    let mut documents = vec![];
    let mut total = 0usize;
    for d in data
        .documents
        .iter()
        .filter(|d| content.documents.contains(&d.id))
    {
        let Some(path) = d.path.as_deref() else {
            continue;
        };
        let Some(bytes) = read_file(path) else {
            continue;
        };
        if total + bytes.len() > MAX_BUILD_BYTES {
            continue;
        }
        total += bytes.len();
        let file_name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
        documents.push(PackageDoc {
            title: d.title.clone(),
            kind: d.kind,
            subject: d.subject.clone(),
            tags: d.tags.clone(),
            file_name,
            bytes_b64: b64_std_encode(&bytes),
        });
    }

    let students = data
        .students
        .iter()
        .filter(|s| content.students.contains(&s.id))
        .map(|s| StudentLiaison {
            name: s.full_name(),
            class: data
                .class(&s.class_id)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            accommodations: s.accommodations.clone(),
            notes: s.notes.clone(),
            contacts: data
                .contacts_of(&s.id)
                .into_iter()
                .map(|c| {
                    (
                        c.at.format("%Y-%m-%d").to_string(),
                        c.channel.id().to_string(),
                        c.summary.clone(),
                    )
                })
                .collect(),
        })
        .collect();

    Package {
        v: 1,
        created: now(),
        author: data.profile.display_name.clone(),
        note: content.note.clone(),
        questions,
        documents,
        schedule: content
            .schedule
            .then(|| schedule_from_data(data, &data.profile.display_name)),
        students,
        gradebook: content.gradebook.clone(),
    }
}

pub fn package_contains_personal_data(p: &Package) -> bool {
    !p.students.is_empty() || p.gradebook.is_some()
}

/// Sérialise le paquet. Mot de passe obligatoire s'il contient des données personnelles.
pub fn export_package(p: &Package, password: Option<&str>) -> Result<Vec<u8>, String> {
    let password = password.filter(|p| !p.is_empty());
    if package_contains_personal_data(p) && password.is_none() {
        return Err("password_required".into());
    }
    let json = serde_json::to_vec(p).map_err(|e| e.to_string())?;
    match password {
        Some(pw) => crypto::seal(pw, &json).map_err(|e| e.to_string()),
        None => Ok(json),
    }
}

/// Lit un paquet (chiffré ou non).
pub fn read_package(bytes: &[u8], password: Option<&str>) -> Result<Package, String> {
    if bytes.len() > MAX_READ_BYTES {
        return Err("invalid".into());
    }
    let plain: Vec<u8> = if crypto::is_encrypted(bytes) {
        let pw = password
            .filter(|p| !p.is_empty())
            .ok_or("password_required")?;
        crypto::open(pw, bytes)
            .map_err(|_| "wrong_password".to_string())?
            .to_vec()
    } else {
        bytes.to_vec()
    };
    let p: Package = serde_json::from_slice(&plain).map_err(|_| "invalid".to_string())?;
    if p.v != 1 {
        return Err("invalid".into());
    }
    Ok(p)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackageImport {
    pub questions: usize,
    pub documents: usize,
    pub schedule: Option<ImportSummary>,
    pub liaisons: usize,
}

/// Importe un paquet dans les données. `save_file(nom, octets)` renvoie le chemin stocké.
pub fn import_package(
    data: &mut Data,
    p: &Package,
    save_file: &dyn Fn(&str, &[u8]) -> Option<String>,
) -> PackageImport {
    let mut out = PackageImport::default();

    for q in &p.questions {
        let dup = data
            .questions
            .iter()
            .any(|x| x.prompt == q.prompt && x.answer == q.answer);
        if dup {
            continue;
        }
        let mut q = q.clone();
        q.id = new_id();
        data.questions.push(q);
        out.questions += 1;
    }

    for d in &p.documents {
        let Some(bytes) = b64_std_decode(&d.bytes_b64) else {
            continue;
        };
        let Some(path) = save_file(&d.file_name, &bytes) else {
            continue;
        };
        let mut tags = d.tags.clone();
        if !tags.iter().any(|t| t == "partagé") {
            tags.push("partagé".into());
        }
        data.documents.push(Document {
            id: new_id(),
            title: d.title.clone(),
            kind: d.kind,
            path: Some(path),
            subject: d.subject.clone(),
            class_ids: vec![],
            tags,
            created: now(),
            shares: vec![],
            adapted_for: vec![],
        });
        out.documents += 1;
    }

    if let Some(s) = &p.schedule {
        out.schedule = Some(import_schedule(data, s));
    }

    let date = p.created.format("%Y-%m-%d").to_string();
    for l in &p.students {
        let name = l.name.trim().to_lowercase();
        let Some(st) = data
            .students
            .iter_mut()
            .find(|s| s.full_name().trim().to_lowercase() == name)
        else {
            continue;
        };
        let mut block = format!("[Fiche de liaison — {}, {}]", p.author, date);
        if !l.notes.trim().is_empty() {
            block.push(' ');
            block.push_str(l.notes.trim());
        }
        for (d, ch, summary) in &l.contacts {
            block.push_str(&format!("\n- {d} ({ch}) : {summary}"));
        }
        if !st.notes.contains(&block) {
            if !st.notes.trim().is_empty() {
                st.notes.push_str("\n\n");
            }
            st.notes.push_str(&block);
        }
        if st.accommodations.trim().is_empty() {
            st.accommodations = l.accommodations.clone();
        }
        out.liaisons += 1;
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn esc_multiline(s: &str) -> String {
    esc(s).replace('\n', "<br>")
}

/// Fiche de liaison imprimable (HTML) pour un élève.
pub fn liaison_html(data: &Data, student_id: &str, lang: Lang) -> String {
    let Some(st) = data.student(student_id) else {
        return String::new();
    };
    let class = data
        .class(&st.class_id)
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let none = tr(lang, "collab.liaison_none");
    let or_none = |s: &str| {
        if s.trim().is_empty() {
            esc(&none)
        } else {
            esc_multiline(s.trim())
        }
    };

    let contacts = data.contacts_of(student_id);
    let contacts_html = if contacts.is_empty() {
        format!("<p>{}</p>", esc(&none))
    } else {
        let mut h = String::from("<ul>");
        for c in contacts {
            h.push_str(&format!(
                "<li><strong>{}</strong> ({}) — {}",
                c.at.format("%d/%m/%Y"),
                esc(&tr(lang, &c.channel.key())),
                esc(&c.summary)
            ));
            if !c.follow_up.trim().is_empty() {
                h.push_str(&format!(
                    "<br><em>{} : {}</em>",
                    esc(&tr(lang, "collab.liaison_follow_up")),
                    esc(&c.follow_up)
                ));
            }
            h.push_str("</li>");
        }
        h.push_str("</ul>");
        h
    };

    format!(
        "<!DOCTYPE html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><title>{title}</title>\
<style>body{{font-family:sans-serif;margin:2cm;color:#222}}h1{{font-size:20pt}}h2{{font-size:13pt;margin-top:1.2em;border-bottom:1px solid #999}}\
.conf{{margin-top:2em;font-size:9pt;color:#a00}}</style></head><body>\
<h1>{title} — {name}</h1><p><strong>{l_class}</strong> : {class}</p>\
<h2>{l_acc}</h2><p>{acc}</p><h2>{l_notes}</h2><p>{notes}</p><h2>{l_contacts}</h2>{contacts}\
<p class=\"conf\">{conf}</p></body></html>",
        lang = lang.code(),
        title = esc(&tr(lang, "collab.liaison_title")),
        name = esc(&st.full_name()),
        l_class = esc(&tr(lang, "collab.liaison_class")),
        class = esc(&class),
        l_acc = esc(&tr(lang, "collab.liaison_accommodations")),
        acc = or_none(&st.accommodations),
        l_notes = esc(&tr(lang, "collab.liaison_notes")),
        notes = or_none(&st.notes),
        l_contacts = esc(&tr(lang, "collab.liaison_contacts")),
        contacts = contacts_html,
        conf = esc(&tr(lang, "collab.liaison_confidential")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::timetable::{demo_direction, solve, SolveOptions};

    fn direction() -> DirectionData {
        let mut d = demo_direction();
        let t = solve(
            &d,
            SolveOptions {
                seed: 1,
                iterations: 3000,
                max_millis: 5000,
            },
            &|_| {},
        );
        d.timetable = Some(t);
        d
    }

    fn sample() -> SharedSchedule {
        let d = direction();
        let id = d
            .staff
            .iter()
            .find(|s| d.timetable.as_ref().unwrap().for_staff(&s.id).len() > 2)
            .expect("un enseignant avec des plages")
            .id
            .clone();
        schedule_from_timetable(&d, &id, "Direction")
    }

    #[test]
    fn base64_vectors() {
        let v: [(&str, &str); 7] = [
            ("", ""),
            ("f", "Zg"),
            ("fo", "Zm8"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ];
        for (i, o) in v {
            assert_eq!(b64url_encode(i.as_bytes()), o);
            assert_eq!(b64url_decode(o).unwrap(), i.as_bytes());
        }
        assert_eq!(b64url_encode(&[0xfb, 0xff, 0xfe]), "-__-");
        assert_eq!(b64url_decode("-__-").unwrap(), vec![0xfb, 0xff, 0xfe]);
        assert_eq!(b64_std_encode(b"fo"), "Zm8=");
        assert_eq!(b64_std_decode("Zm8=").unwrap(), b"fo");
        assert!(b64url_decode("a").is_none());
        assert!(b64url_decode("a+b/").is_none());
    }

    #[test]
    fn link_round_trip_and_sms() {
        let s = sample();
        assert!(!s.slots.is_empty());
        let link = encode_link(&s);
        assert!(link.starts_with("iteach://schedule?d="));
        assert_eq!(decode_link(&link).unwrap(), s);
        let sms = sms_body(&s, Lang::Fr);
        assert!(sms.contains(&link));
        assert_eq!(decode_link(&format!("Salut !\n{sms} Merci.")).unwrap(), s);
        assert_eq!(
            decode_link(link.trim_start_matches(LINK_PREFIX)).unwrap(),
            s
        );
        let own = schedule_from_data(&demo_data(Lang::Fr), "Moi");
        assert_eq!(decode_link(&encode_link(&own)).unwrap(), own);
    }

    #[test]
    fn sms_link_format() {
        assert_eq!(
            sms_link("+32 475/12 34 56", "A b&é"),
            "sms:+32475123456?&body=A%20b%26%C3%A9"
        );
    }

    #[test]
    fn rejects_bad_input() {
        let s = sample();
        let mut link = encode_link(&s);
        link.truncate(link.len() - 7);
        assert!(decode_link(&link).is_err());
        assert!(decode_link("n'importe quoi").is_err());
        assert!(decode_link(&"A".repeat(70_000)).is_err());
        let enc = |s: &SharedSchedule| encode_link(s);
        let mut b = s.clone();
        b.slots[0].d = 9;
        assert!(decode_link(&enc(&b)).is_err());
        let mut b = s.clone();
        b.slots[0].s = "25:99".into();
        assert!(decode_link(&enc(&b)).is_err());
        let mut b = s.clone();
        b.slots[0].k = 99;
        assert!(decode_link(&enc(&b)).is_err());
        let mut b = s.clone();
        b.v = 2;
        assert!(decode_link(&enc(&b)).is_err());
        let mut b = s.clone();
        b.slots = vec![b.slots[0].clone(); 301];
        assert!(decode_link(&enc(&b)).is_err());
        let mut b = s.clone();
        b.owner = "x".repeat(500);
        assert_eq!(decode_link(&enc(&b)).unwrap().owner.chars().count(), 120);
    }

    #[test]
    fn no_student_data_in_links() {
        let data = demo_data(Lang::Fr);
        assert!(!data.students.is_empty());
        let texts = [
            serde_json::to_string(&schedule_from_data(&data, "Moi")).unwrap(),
            serde_json::to_string(&sample()).unwrap(),
        ];
        // Le nom de l'enseignant (propriétaire) n'est pas une donnée d'élève.
        for st in data
            .students
            .iter()
            .filter(|s| !data.profile.display_name.contains(&s.last_name))
        {
            for t in &texts {
                assert!(!t.contains(&st.last_name), "{}", st.last_name);
            }
        }
    }

    #[test]
    fn import_is_idempotent() {
        let s = sample();
        let mut data = demo_data(Lang::Fr);
        let a = import_schedule(&mut data, &s);
        assert_eq!(a.added_slots, s.slots.len());
        assert_eq!(a.replaced_slots, 0);
        assert!(a.new_schools > 0);
        let strip = |d: &Data| {
            let mut v: Vec<_> = d
                .slots
                .iter()
                .map(|x| {
                    (
                        x.weekday,
                        x.start,
                        x.end,
                        x.class_id.clone(),
                        x.school_id.clone(),
                        x.subject.clone(),
                        x.room.clone(),
                        x.label.clone(),
                        x.source.clone(),
                    )
                })
                .collect();
            v.sort();
            v
        };
        let (n_slots, n_schools, snap) = (data.slots.len(), data.schools.len(), strip(&data));
        let b = import_schedule(&mut data, &s);
        assert_eq!(b.replaced_slots, s.slots.len());
        assert_eq!(b.new_schools, 0);
        assert_eq!((data.slots.len(), data.schools.len()), (n_slots, n_schools));
        assert_eq!(strip(&data), snap);
        assert!(data
            .slots
            .iter()
            .any(|x| x.source.as_deref() == Some("shared:Direction")));
    }

    fn pkg_content(data: &Data) -> PackageContent {
        PackageContent {
            gradebook: None,
            questions: data
                .questions
                .iter()
                .take(3)
                .map(|q| q.id.clone())
                .collect(),
            documents: vec![],
            schedule: true,
            students: data.students.iter().take(2).map(|s| s.id.clone()).collect(),
            note: "Pour toi".into(),
        }
    }

    #[test]
    fn package_with_students_is_encrypted() {
        let mut data = demo_data(Lang::Fr);
        data.students[0].notes = "Note perso".into();
        let p = build_package(&data, &pkg_content(&data), &|_| None);
        assert!(package_contains_personal_data(&p));
        assert_eq!(export_package(&p, None), Err("password_required".into()));
        let bytes = export_package(&p, Some("mot de passe solide 42")).unwrap();
        assert!(crypto::is_encrypted(&bytes));
        for st in &data.students {
            assert!(!String::from_utf8_lossy(&bytes).contains(&st.last_name));
        }
        assert_eq!(read_package(&bytes, None), Err("password_required".into()));
        assert_eq!(
            read_package(&bytes, Some("autre mot de passe 43")),
            Err("wrong_password".into())
        );
        let back = read_package(&bytes, Some("mot de passe solide 42")).unwrap();
        assert_eq!(back, p);
        assert_eq!(read_package(b"{}", None), Err("invalid".into()));
    }

    #[test]
    fn package_without_students_is_plain_and_dedups() {
        let src = demo_data(Lang::Fr);
        let mut c = pkg_content(&src);
        c.students.clear();
        let p = build_package(&src, &c, &|_| None);
        assert!(!package_contains_personal_data(&p));
        let bytes = export_package(&p, None).unwrap();
        assert!(!crypto::is_encrypted(&bytes));
        let back = read_package(&bytes, None).unwrap();
        let mut dst = Data::default();
        let r = import_package(&mut dst, &back, &|_, _| None);
        assert_eq!(r.questions, p.questions.len());
        assert!(r.schedule.is_some());
        let again = import_package(&mut dst, &back, &|_, _| None);
        assert_eq!(again.questions, 0);
        assert_eq!(dst.questions.len(), p.questions.len());
    }

    #[test]
    fn documents_round_trip() {
        let mut data = Data::default();
        data.documents.push(Document {
            id: "d1".into(),
            title: "Cours".into(),
            kind: DocKind::Course,
            path: Some("/x/cours.pdf".into()),
            subject: None,
            class_ids: vec![],
            tags: vec![],
            created: now(),
            shares: vec![],
            adapted_for: vec![],
        });
        let c = PackageContent {
            documents: vec!["d1".into()],
            ..Default::default()
        };
        let p = build_package(&data, &c, &|_| Some(vec![1, 2, 3, 4]));
        assert_eq!(p.documents[0].file_name, "cours.pdf");
        let mut dst = Data::default();
        let r = import_package(&mut dst, &p, &|n, b| {
            (n == "cours.pdf" && b == [1, 2, 3, 4]).then(|| "/y/cours.pdf".into())
        });
        assert_eq!(r.documents, 1);
        assert!(dst.documents[0].tags.contains(&"partagé".to_string()));
    }

    #[test]
    fn liaison_is_appended_and_html_escaped() {
        let mut src = demo_data(Lang::Fr);
        src.students[0].accommodations = "Temps majoré".into();
        src.students[0].notes = "<b>Attention</b>".into();
        let p = build_package(&src, &pkg_content(&src), &|_| None);
        let mut dst = demo_data(Lang::Fr);
        dst.students[0].accommodations.clear();
        dst.students[0].notes = "Déjà là".into();
        let r = import_package(&mut dst, &p, &|_, _| None);
        assert!(r.liaisons >= 1);
        assert!(dst.students[0].notes.starts_with("Déjà là"));
        assert!(dst.students[0].notes.contains("[Fiche de liaison"));
        assert_eq!(dst.students[0].accommodations, "Temps majoré");
        let html = liaison_html(&src, &src.students[0].id, Lang::Fr);
        assert!(html.contains("&lt;b&gt;Attention"));
        assert!(!html.contains("<b>Attention"));
        assert!(html.contains("Fiche de liaison"));
        assert!(!html.contains("collab."));
    }
}
