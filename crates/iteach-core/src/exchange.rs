//! Échange de points à la demande entre enseignants et direction.
//!
//! Aucun serveur central : la demande est un lien (sans donnée d'élève), l'enseignant
//! approuve, puis transmet un relevé **minimisé** (noms, évaluations, points : ni notes
//! personnelles, ni aménagements, ni contacts) soit par un serveur local à usage unique
//! (chiffré, clé dans le lien d'offre), soit par un fichier `.iteach` chiffré par mot de passe.
//!
//! Ce module contient uniquement de la logique pure (testée) ; le serveur à usage unique
//! se trouve dans `exchange_server` (fonctionnalité `live`).

use crate::crypto;
use crate::model::{new_id, Data, EvalKind, Evaluation, Grade, GradeValue, Student};
use crate::share::{self, b64url_decode, b64url_encode};
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

const REQUEST_PREFIX: &str = "iteach://grades-request?d=";
const OFFER_PREFIX: &str = "iteach://grades-offer?d=";
/// Taille maximale du code d'un lien (octets).
pub const MAX_LINK_BYTES: usize = 4 * 1024;
const MAX_STR: usize = 80;
const MAX_HOSTS: usize = 4;
/// Durée de vie d'une offre (secondes).
pub const OFFER_TTL_SECS: i64 = 600;
const MAX_STUDENTS: usize = 2_000;
const MAX_EVALUATIONS: usize = 500;
const MAX_GRADES: usize = 200_000;
const MAX_DOWNLOAD: usize = 32 * 1024 * 1024;

fn clip(s: &str) -> String {
    s.trim().chars().take(MAX_STR).collect()
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ─────────────────────────── Relevé de points ───────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GbStudent {
    /// Identifiant stable chez l'expéditeur.
    pub key: String,
    pub last_name: String,
    pub first_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GbEvaluation {
    pub id: String,
    pub subject: String,
    pub title: String,
    pub date: NaiveDate,
    #[serde(default)]
    pub kind: EvalKind,
    pub max: f64,
    pub weight: f64,
    #[serde(default)]
    pub period: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GbGrade {
    pub eval_id: String,
    pub student_key: String,
    pub value: GradeValue,
    #[serde(default)]
    pub comment: String,
}

/// Relevé de points d'une classe (données minimisées).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradebook {
    pub id: String,
    pub from_name: String,
    #[serde(default)]
    pub from_device: Option<String>,
    pub class_label: String,
    #[serde(default)]
    pub school_label: String,
    #[serde(default)]
    pub period: Option<String>,
    pub exported_at: NaiveDateTime,
    pub students: Vec<GbStudent>,
    pub evaluations: Vec<GbEvaluation>,
    pub grades: Vec<GbGrade>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GradebookSummary {
    pub students: usize,
    pub evaluations: usize,
    pub grades: usize,
}

impl Gradebook {
    pub fn summary(&self) -> GradebookSummary {
        GradebookSummary {
            students: self.students.len(),
            evaluations: self.evaluations.len(),
            grades: self.grades.len(),
        }
    }

    /// Clé stable (expéditeur + classe) : sert à remplacer un relevé plus ancien et à
    /// reconnaître les évaluations déjà importées.
    pub fn source_key(&self) -> String {
        let s = format!(
            "{}|{}",
            fold_name(&self.from_name),
            fold_name(&self.class_label)
        );
        format!("{:016x}", fnv1a(s.as_bytes()))
    }

    /// Contrôle et nettoie un relevé reçu (limites, valeurs, références orphelines).
    pub fn validated(mut self) -> Result<Gradebook, String> {
        if self.students.len() > MAX_STUDENTS
            || self.evaluations.len() > MAX_EVALUATIONS
            || self.grades.len() > MAX_GRADES
        {
            return Err("too_many".into());
        }
        self.from_name = clip(&self.from_name);
        self.class_label = clip(&self.class_label);
        self.school_label = clip(&self.school_label);
        self.from_device = self.from_device.take().map(|d| clip(&d));
        self.period = self
            .period
            .take()
            .map(|p| clip(&p))
            .filter(|p| !p.is_empty());
        if self.class_label.is_empty() {
            return Err("invalid".into());
        }
        self.evaluations
            .retain(|e| e.max.is_finite() && e.max > 0.0);
        for e in &mut self.evaluations {
            e.subject = clip(&e.subject);
            e.title = clip(&e.title);
            e.period = clip(&e.period);
            if !e.weight.is_finite() || e.weight <= 0.0 {
                e.weight = 1.0;
            }
        }
        for s in &mut self.students {
            s.key = clip(&s.key);
            s.last_name = clip(&s.last_name);
            s.first_name = clip(&s.first_name);
        }
        let evals: HashSet<&str> = self.evaluations.iter().map(|e| e.id.as_str()).collect();
        let students: HashSet<&str> = self.students.iter().map(|s| s.key.as_str()).collect();
        let max: HashMap<&str, f64> = self
            .evaluations
            .iter()
            .map(|e| (e.id.as_str(), e.max))
            .collect();
        self.grades.retain(|g| {
            evals.contains(g.eval_id.as_str())
                && students.contains(g.student_key.as_str())
                && match g.value {
                    GradeValue::Score(v) => {
                        v.is_finite() && v >= 0.0 && v <= max[g.eval_id.as_str()] * 10.0
                    }
                    _ => true,
                }
        });
        for g in &mut self.grades {
            g.comment = g.comment.chars().take(300).collect();
        }
        Ok(self)
    }
}

/// Construit le relevé d'une classe (éventuellement limité à une période).
pub fn build_gradebook(
    data: &Data,
    class_id: &str,
    period: Option<&str>,
    from_name: &str,
    from_device: Option<String>,
    exported_at: NaiveDateTime,
) -> Option<Gradebook> {
    let class = data.class(class_id)?;
    let period = period.map(str::trim).filter(|p| !p.is_empty());
    let evals: Vec<&Evaluation> = data
        .evaluations_of(class_id)
        .into_iter()
        .filter(|e| period.is_none_or(|p| fold_name(&e.period) == fold_name(p)))
        .collect();
    let students = data.students_of(class_id);
    let eval_ids: HashSet<&str> = evals.iter().map(|e| e.id.as_str()).collect();
    let student_ids: HashSet<&str> = students.iter().map(|s| s.id.as_str()).collect();
    Some(Gradebook {
        id: new_id(),
        from_name: from_name.trim().to_string(),
        from_device,
        class_label: class.name.clone(),
        school_label: class
            .school_id
            .as_deref()
            .and_then(|id| data.school(id))
            .map(|s| s.name.clone())
            .unwrap_or_default(),
        period: period.map(str::to_string),
        exported_at,
        students: students
            .iter()
            .map(|s| GbStudent {
                key: s.id.clone(),
                last_name: s.last_name.clone(),
                first_name: s.first_name.clone(),
            })
            .collect(),
        evaluations: evals
            .iter()
            .map(|e| GbEvaluation {
                id: e.id.clone(),
                subject: e.subject.clone(),
                title: e.title.clone(),
                date: e.date,
                kind: e.kind,
                max: e.max,
                weight: e.weight,
                period: e.period.clone(),
            })
            .collect(),
        grades: data
            .grades
            .iter()
            .filter(|g| {
                eval_ids.contains(g.evaluation_id.as_str())
                    && student_ids.contains(g.student_id.as_str())
            })
            .map(|g| GbGrade {
                eval_id: g.evaluation_id.clone(),
                student_key: g.student_id.clone(),
                value: g.value,
                comment: g.comment.clone(),
            })
            .collect(),
    })
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fold_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// Nom normalisé : minuscules, sans accents, ponctuation et espaces réduits.
pub fn fold_name(s: &str) -> String {
    let lower: String = s.to_lowercase().chars().map(fold_char).collect();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn name_keys(last: &str, first: &str) -> [String; 2] {
    let (l, f) = (fold_name(last), fold_name(first));
    [format!("{l} {f}"), format!("{f} {l}")]
}

// ─────────────────────────── Réception : relevés de la direction ───────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReceivedGradebook {
    pub gradebook: Gradebook,
    pub received_at: NaiveDateTime,
}

/// Ajoute un relevé reçu ; remplace un relevé plus ancien du même expéditeur et de la même classe.
pub fn upsert_received(
    list: &mut Vec<ReceivedGradebook>,
    gb: Gradebook,
    received_at: NaiveDateTime,
) {
    let key = gb.source_key();
    list.retain(|r| r.gradebook.source_key() != key);
    list.push(ReceivedGradebook {
        gradebook: gb,
        received_at,
    });
}

/// Relevé converti en `Data` temporaire pour réutiliser `stats` (moyennes, résumés).
/// La classe porte l'identifiant `gb`, les élèves leur clé, les évaluations leur id.
pub fn as_data(gb: &Gradebook) -> Data {
    use crate::model::Class;
    let mut d = Data::default();
    d.classes.push(Class {
        id: "gb".into(),
        name: gb.class_label.clone(),
        school_id: None,
        group: String::new(),
        year: String::new(),
        subjects: vec![],
        color: "#2563eb".into(),
    });
    d.students = gb
        .students
        .iter()
        .map(|s| Student {
            id: s.key.clone(),
            class_id: "gb".into(),
            last_name: s.last_name.clone(),
            first_name: s.first_name.clone(),
            notes: String::new(),
            accommodations: String::new(),
            needs: vec![],
        })
        .collect();
    d.evaluations = gb
        .evaluations
        .iter()
        .map(|e| Evaluation {
            id: e.id.clone(),
            class_id: "gb".into(),
            subject: e.subject.clone(),
            title: e.title.clone(),
            date: e.date,
            kind: e.kind,
            max: e.max,
            weight: e.weight,
            period: e.period.clone(),
        })
        .collect();
    d.grades = gb
        .grades
        .iter()
        .map(|g| Grade {
            evaluation_id: g.eval_id.clone(),
            student_id: g.student_key.clone(),
            value: g.value,
            comment: g.comment.clone(),
        })
        .collect();
    d
}

// ─────────────────────────── Réception : fusion dans une de mes classes ───────────────────────────

/// Identifiant local d'une évaluation importée : stable d'un import à l'autre, ce qui
/// permet de la METTRE À JOUR (et non de la dupliquer) lors d'un nouvel import.
pub fn local_eval_id(gb: &Gradebook, class_id: &str, eval_id: &str) -> String {
    let tag = fnv1a(format!("{}|{class_id}", gb.source_key()).as_bytes());
    format!("x{tag:016x}-{eval_id}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct GradeConflict {
    pub eval_id: String,
    pub student_id: String,
    pub mine: GradeValue,
    pub theirs: GradeValue,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MergePlan {
    /// (clé de l'expéditeur, élève local correspondant).
    pub students: Vec<(String, Option<String>)>,
    pub new_evaluations: usize,
    pub updated_evaluations: usize,
    pub new_grades: usize,
    pub same_grades: usize,
    pub conflicts: Vec<GradeConflict>,
}

impl MergePlan {
    pub fn matched(&self) -> usize {
        self.students.iter().filter(|(_, l)| l.is_some()).count()
    }
    pub fn unmatched(&self) -> usize {
        self.students.len() - self.matched()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeOptions {
    /// Créer les élèves sans correspondance (sinon : leurs points sont ignorés).
    pub create_unmatched: bool,
    /// En cas de conflit : prendre les points de l'expéditeur (sinon : garder les miens).
    pub prefer_theirs: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub evaluations_added: usize,
    pub evaluations_updated: usize,
    pub grades_added: usize,
    pub grades_replaced: usize,
    pub conflicts_kept: usize,
    pub students_created: usize,
    pub skipped: usize,
}

/// Correspondance élèves expéditeur → élèves de la classe, par nom normalisé
/// (ordre nom/prénom indifférent). Un nom ambigu localement reste sans correspondance.
fn match_students(data: &Data, class_id: &str, gb: &Gradebook) -> Vec<(String, Option<String>)> {
    let mut index: HashMap<String, Vec<&str>> = HashMap::new();
    for s in data.students_of(class_id) {
        let [a, b] = name_keys(&s.last_name, &s.first_name);
        index.entry(a.clone()).or_default().push(&s.id);
        if b != a {
            index.entry(b).or_default().push(&s.id);
        }
    }
    gb.students
        .iter()
        .map(|s| {
            let [a, _] = name_keys(&s.last_name, &s.first_name);
            let found = index
                .get(&a)
                .filter(|ids| ids.len() == 1)
                .map(|ids| ids[0].to_string());
            (s.key.clone(), found)
        })
        .collect()
}

pub fn plan_merge(data: &Data, class_id: &str, gb: &Gradebook) -> MergePlan {
    let students = match_students(data, class_id, gb);
    let map: HashMap<&str, &str> = students
        .iter()
        .filter_map(|(k, l)| l.as_deref().map(|l| (k.as_str(), l)))
        .collect();
    let mut plan = MergePlan {
        students: students.clone(),
        ..Default::default()
    };
    for e in &gb.evaluations {
        if data
            .evaluation(&local_eval_id(gb, class_id, &e.id))
            .is_some()
        {
            plan.updated_evaluations += 1;
        } else {
            plan.new_evaluations += 1;
        }
    }
    for g in &gb.grades {
        let Some(local) = map.get(g.student_key.as_str()) else {
            continue;
        };
        let eid = local_eval_id(gb, class_id, &g.eval_id);
        match data.grade(&eid, local) {
            None => plan.new_grades += 1,
            Some(m) if m.value == g.value => plan.same_grades += 1,
            Some(m) => plan.conflicts.push(GradeConflict {
                eval_id: eid,
                student_id: (*local).to_string(),
                mine: m.value,
                theirs: g.value,
            }),
        }
    }
    plan
}

pub fn apply_merge(
    data: &mut Data,
    class_id: &str,
    gb: &Gradebook,
    opts: MergeOptions,
) -> MergeReport {
    let mut rep = MergeReport::default();
    let mut map: HashMap<String, String> = match_students(data, class_id, gb)
        .into_iter()
        .filter_map(|(k, l)| l.map(|l| (k, l)))
        .collect();
    if opts.create_unmatched {
        for s in &gb.students {
            if !map.contains_key(&s.key) {
                let id = new_id();
                data.students.push(Student {
                    id: id.clone(),
                    class_id: class_id.to_string(),
                    last_name: s.last_name.clone(),
                    first_name: s.first_name.clone(),
                    notes: String::new(),
                    accommodations: String::new(),
                    needs: vec![],
                });
                map.insert(s.key.clone(), id);
                rep.students_created += 1;
            }
        }
    }
    for e in &gb.evaluations {
        let id = local_eval_id(gb, class_id, &e.id);
        let new = Evaluation {
            id: id.clone(),
            class_id: class_id.to_string(),
            subject: e.subject.clone(),
            title: e.title.clone(),
            date: e.date,
            kind: e.kind,
            max: e.max,
            weight: e.weight,
            period: e.period.clone(),
        };
        match data.evaluations.iter_mut().find(|x| x.id == id) {
            Some(x) => {
                *x = new;
                rep.evaluations_updated += 1;
            }
            None => {
                data.evaluations.push(new);
                rep.evaluations_added += 1;
            }
        }
    }
    for g in &gb.grades {
        let Some(local) = map.get(&g.student_key) else {
            rep.skipped += 1;
            continue;
        };
        let eid = local_eval_id(gb, class_id, &g.eval_id);
        match data
            .grades
            .iter_mut()
            .find(|m| m.evaluation_id == eid && &m.student_id == local)
        {
            None => {
                data.grades.push(Grade {
                    evaluation_id: eid,
                    student_id: local.clone(),
                    value: g.value,
                    comment: g.comment.clone(),
                });
                rep.grades_added += 1;
            }
            Some(m) if m.value == g.value => {}
            Some(m) if opts.prefer_theirs => {
                m.value = g.value;
                m.comment = g.comment.clone();
                rep.grades_replaced += 1;
            }
            Some(_) => rep.conflicts_kept += 1,
        }
    }
    rep
}

// ─────────────────────────── Liens : demande et offre ───────────────────────────

/// Demande de points : ne contient AUCUNE donnée d'élève.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradesRequest {
    pub v: u8,
    pub id: String,
    pub from: String,
    pub class: String,
    #[serde(default)]
    pub period: String,
    /// Création (secondes Unix).
    pub created: i64,
}

/// Offre de l'enseignant : où et avec quelle clé récupérer le relevé chiffré.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradesOffer {
    pub v: u8,
    pub id: String,
    /// « ip:port » du réseau local.
    pub hosts: Vec<String>,
    /// Jeton d'accès au serveur (jamais la clé de chiffrement).
    pub access: String,
    /// Clé de chiffrement (base64url, 256 bits) : ne quitte jamais le lien.
    pub key: String,
    pub class: String,
    pub from: String,
    /// Expiration (secondes Unix).
    pub expires: i64,
}

/// Lien reçu, quel qu'il soit.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Schedule(share::SharedSchedule),
    GradesRequest(GradesRequest),
    GradesOffer(GradesOffer),
}

pub fn new_request(from: &str, class: &str, period: &str) -> GradesRequest {
    GradesRequest {
        v: 1,
        id: new_id(),
        from: clip(from),
        class: clip(class),
        period: clip(period),
        created: now_unix(),
    }
}

pub fn encode_request(r: &GradesRequest) -> String {
    let json = serde_json::to_vec(r).unwrap_or_default();
    format!("{REQUEST_PREFIX}{}", b64url_encode(&json))
}

pub fn encode_offer(o: &GradesOffer) -> String {
    let json = serde_json::to_vec(o).unwrap_or_default();
    format!("{OFFER_PREFIX}{}", b64url_encode(&json))
}

/// Extrait le code base64url qui suit `prefix` (lien seul ou noyé dans un SMS).
fn code_after<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let i = text.find(prefix)? + prefix.len();
    let rest = &text[i..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '=')))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

fn decode_json<T: for<'de> Deserialize<'de>>(code: &str) -> Result<T, String> {
    if code.len() > MAX_LINK_BYTES {
        return Err("too_large".into());
    }
    let bytes = b64url_decode(code).ok_or("invalid")?;
    serde_json::from_slice(&bytes).map_err(|_| "invalid".to_string())
}

pub fn decode_request(text: &str) -> Result<GradesRequest, String> {
    let code = code_after(text, REQUEST_PREFIX).ok_or("invalid")?;
    let mut r: GradesRequest = decode_json(code)?;
    if r.v != 1 || r.id.is_empty() || r.id.len() > 64 {
        return Err("invalid".into());
    }
    r.from = clip(&r.from);
    r.class = clip(&r.class);
    r.period = clip(&r.period);
    if r.from.is_empty() || r.class.is_empty() {
        return Err("invalid".into());
    }
    Ok(r)
}

/// Adresses acceptées pour récupérer un relevé : réseau local uniquement.
pub fn is_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(_) => false,
    }
}

fn parse_key(s: &str) -> Option<[u8; 32]> {
    b64url_decode(s)?.try_into().ok()
}

pub fn decode_offer(text: &str) -> Result<GradesOffer, String> {
    let code = code_after(text, OFFER_PREFIX).ok_or("invalid")?;
    let mut o: GradesOffer = decode_json(code)?;
    if o.v != 1 || o.id.is_empty() || o.id.len() > 64 || o.access.len() < 16 || o.access.len() > 64
    {
        return Err("invalid".into());
    }
    if !o.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("invalid".into());
    }
    // Le jeton part dans un en-tête HTTP : alphabet base64url uniquement
    // (empêche l'injection d'en-têtes par un lien forgé).
    if !o
        .access
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid".into());
    }
    if parse_key(&o.key).is_none() {
        return Err("invalid".into());
    }
    if o.hosts.is_empty() || o.hosts.len() > MAX_HOSTS {
        return Err("invalid".into());
    }
    // Garde-fou : le lien ne peut pas nous faire contacter Internet.
    for h in &o.hosts {
        let addr: SocketAddr = h.parse().map_err(|_| "invalid".to_string())?;
        if addr.port() == 0 || !is_lan_ip(addr.ip()) {
            return Err("invalid".into());
        }
    }
    o.class = clip(&o.class);
    o.from = clip(&o.from);
    Ok(o)
}

/// Décode n'importe quel lien `iteach://…`.
pub fn decode_link(text: &str) -> Result<Link, String> {
    if text.contains(REQUEST_PREFIX) {
        decode_request(text).map(Link::GradesRequest)
    } else if text.contains(OFFER_PREFIX) {
        decode_offer(text).map(Link::GradesOffer)
    } else {
        share::decode_link(text).map(Link::Schedule)
    }
}

// ─────────────────────────── Chiffrement du transfert ───────────────────────────

/// Secrets d'une offre : clé de chiffrement et jeton d'accès (aléatoires).
pub fn new_secrets() -> Result<([u8; 32], String), String> {
    let key = crypto::random_bytes::<32>().map_err(|e| e.to_string())?;
    let access = crypto::random_bytes::<16>().map_err(|e| e.to_string())?;
    Ok((key, b64url_encode(&access)))
}

/// Chiffre le relevé ; l'identifiant de l'offre est authentifié (données associées).
pub fn encrypt_gradebook(
    gb: &Gradebook,
    offer_id: &str,
    key: &[u8; 32],
) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(gb).map_err(|e| e.to_string())?;
    crypto::seal_with_key(key, offer_id.as_bytes(), &json).map_err(|e| e.to_string())
}

pub fn decrypt_gradebook(data: &[u8], offer_id: &str, key: &[u8; 32]) -> Result<Gradebook, String> {
    let plain = crypto::open_with_key(key, offer_id.as_bytes(), data)
        .map_err(|_| "wrong_key".to_string())?;
    let gb: Gradebook = serde_json::from_slice(&plain).map_err(|_| "invalid".to_string())?;
    gb.validated()
}

/// Prépare une offre : secrets, relevé chiffré. `hosts` = adresses « ip:port ».
pub fn create_offer(
    gb: &Gradebook,
    hosts: Vec<String>,
    from: &str,
) -> Result<(GradesOffer, Vec<u8>), String> {
    let (key, access) = new_secrets()?;
    let id = new_id();
    let ciphertext = encrypt_gradebook(gb, &id, &key)?;
    let offer = GradesOffer {
        v: 1,
        id,
        hosts,
        access,
        key: b64url_encode(&key),
        class: clip(&gb.class_label),
        from: clip(from),
        expires: now_unix() + OFFER_TTL_SECS,
    };
    Ok((offer, ciphertext))
}

fn http_get(addr: SocketAddr, path: &str, access: &str) -> Result<(u16, Vec<u8>), String> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|_| "unreachable".to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nX-Access: {access}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|_| "unreachable".to_string())?;
    let mut buf = vec![];
    (&mut s)
        .take(MAX_DOWNLOAD as u64 + 4096)
        .read_to_end(&mut buf)
        .map_err(|_| "unreachable".to_string())?;
    let split = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("invalid")?;
    let head = String::from_utf8_lossy(&buf[..split]).into_owned();
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("invalid")?;
    let body = buf[split + 4..].to_vec();
    if body.len() > MAX_DOWNLOAD {
        return Err("invalid".into());
    }
    Ok((status, body))
}

/// Récupère puis déchiffre le relevé proposé (essaie chaque adresse du lien).
/// Erreurs : `expired`, `unreachable`, `forbidden`, `gone`, `wrong_key`, `invalid`.
pub fn fetch_offer(offer: &GradesOffer) -> Result<Gradebook, String> {
    if offer.expires < now_unix() {
        return Err("expired".into());
    }
    let key = parse_key(&offer.key).ok_or("invalid")?;
    let path = format!("/grades/{}", offer.id);
    let mut last = "unreachable".to_string();
    for h in &offer.hosts {
        let Ok(addr) = h.parse::<SocketAddr>() else {
            continue;
        };
        if !is_lan_ip(addr.ip()) {
            continue;
        }
        match http_get(addr, &path, &offer.access) {
            Ok((200, body)) => return decrypt_gradebook(&body, &offer.id, &key),
            Ok((403 | 429, _)) => last = "forbidden".into(),
            Ok((404 | 410, _)) => last = "gone".into(),
            Ok(_) => last = "invalid".into(),
            Err(e) => last = e,
        }
    }
    Err(last)
}

// ─────────────────────────── Fichier chiffré (.iteach) ───────────────────────────

/// Paquet `.iteach` contenant uniquement le relevé ; toujours chiffré par mot de passe.
pub fn gradebook_file(gb: Gradebook, password: &str) -> Result<Vec<u8>, String> {
    if password.is_empty() {
        return Err("password_required".into());
    }
    let pkg = share::Package {
        v: 1,
        created: gb.exported_at,
        author: gb.from_name.clone(),
        note: String::new(),
        questions: vec![],
        documents: vec![],
        schedule: None,
        students: vec![],
        gradebook: Some(gb),
    };
    share::export_package(&pkg, Some(password))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::i18n::Lang;

    fn at() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 3, 1)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
    }

    fn gradebook() -> (Data, String, Gradebook) {
        let d = demo_data(Lang::Fr);
        let cid = d
            .classes
            .iter()
            .find(|c| {
                d.evaluations.iter().any(|e| e.class_id == c.id) && !d.students_of(&c.id).is_empty()
            })
            .unwrap()
            .id
            .clone();
        let gb = build_gradebook(&d, &cid, None, "Mme Dupont", Some("pc".into()), at()).unwrap();
        (d, cid, gb)
    }

    #[test]
    fn build_is_minimised() {
        let (d, cid, gb) = gradebook();
        assert_eq!(gb.students.len(), d.students_of(&cid).len());
        assert!(!gb.grades.is_empty());
        let json = serde_json::to_string(&gb).unwrap();
        for forbidden in ["accommodations", "needs", "notes", "contacts", "class_id"] {
            assert!(!json.contains(forbidden), "{forbidden}");
        }
        // Période : filtre.
        let period = gb.evaluations[0].period.clone();
        let p = build_gradebook(&d, &cid, Some(&period), "X", None, at()).unwrap();
        assert!(p.evaluations.iter().all(|e| e.period == period));
        assert!(p
            .grades
            .iter()
            .all(|g| p.evaluations.iter().any(|e| e.id == g.eval_id)));
        assert!(build_gradebook(&d, "nope", None, "X", None, at()).is_none());
    }

    #[test]
    fn links_roundtrip_and_reject() {
        let r = new_request("Direction", "5A", "Noël");
        let link = encode_request(&r);
        assert!(link.len() < MAX_LINK_BYTES);
        assert_eq!(decode_request(&link).unwrap(), r);
        assert!(!link.contains("student"));
        let sms = format!("Bonjour, voici {link} merci");
        assert_eq!(decode_request(&sms).unwrap(), r);
        assert!(matches!(decode_link(&link), Ok(Link::GradesRequest(_))));
        // Falsification / troncature.
        assert!(decode_request(&link[..link.len() - 10]).is_err());
        assert!(decode_request(&format!("{REQUEST_PREFIX}{}", "A".repeat(5000))).is_err());
        assert!(decode_request(&format!("{REQUEST_PREFIX}!!!")).is_err());
        assert!(decode_link("iteach://schedule?d=zzz").is_err());

        let (_, _, gb) = gradebook();
        let (o, _) = create_offer(&gb, vec!["192.168.1.20:8747".into()], "Mme Dupont").unwrap();
        let l = encode_offer(&o);
        assert_eq!(decode_offer(&l).unwrap(), o);
        assert!(matches!(decode_link(&l), Ok(Link::GradesOffer(_))));
        // Hôte public refusé.
        let mut bad = o.clone();
        bad.hosts = vec!["8.8.8.8:80".into()];
        assert_eq!(decode_offer(&encode_offer(&bad)), Err("invalid".into()));
        let mut bad = o.clone();
        bad.key = "court".into();
        assert!(decode_offer(&encode_offer(&bad)).is_err());
        let mut bad = o;
        bad.v = 2;
        assert!(decode_offer(&encode_offer(&bad)).is_err());
    }

    #[test]
    fn encryption_wrong_key_fails() {
        let (_, _, gb) = gradebook();
        let (k, _) = new_secrets().unwrap();
        let ct = encrypt_gradebook(&gb, "offer1", &k).unwrap();
        let name = &gb.students[0].last_name;
        assert!(!ct.windows(name.len()).any(|w| w == name.as_bytes()));
        assert_eq!(decrypt_gradebook(&ct, "offer1", &k).unwrap().id, gb.id);
        let (k2, _) = new_secrets().unwrap();
        assert!(decrypt_gradebook(&ct, "offer1", &k2).is_err());
        assert!(decrypt_gradebook(&ct, "offer2", &k).is_err());
        let mut t = ct.clone();
        let n = t.len() - 1;
        t[n] ^= 1;
        assert!(decrypt_gradebook(&t, "offer1", &k).is_err());
    }

    #[test]
    fn file_requires_password_and_contains_personal_data() {
        let (_, _, gb) = gradebook();
        assert_eq!(
            gradebook_file(gb.clone(), ""),
            Err("password_required".into())
        );
        assert_eq!(
            gradebook_file(gb.clone(), "faible"),
            Err("weak_password".into())
        );
        let bytes = gradebook_file(gb.clone(), "Mot-de-passe-9").unwrap();
        assert!(crypto::is_encrypted(&bytes));
        assert!(share::read_package(&bytes, None).is_err());
        let p = share::read_package(&bytes, Some("Mot-de-passe-9")).unwrap();
        assert!(share::package_contains_personal_data(&p));
        assert_eq!(p.gradebook.unwrap(), gb);
    }

    #[test]
    fn old_packages_still_read() {
        let json = br#"{"v":1,"created":"2026-01-01T00:00:00","author":"A"}"#;
        let p = share::read_package(json, None).unwrap();
        assert!(p.gradebook.is_none());
    }

    #[test]
    fn received_upsert_replaces_same_sender_and_class() {
        let (_, _, gb) = gradebook();
        let mut list = vec![];
        upsert_received(&mut list, gb.clone(), at());
        let mut newer = gb.clone();
        newer.id = "autre".into();
        upsert_received(&mut list, newer, at());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].gradebook.id, "autre");
        let mut other = gb;
        other.from_name = "Autre".into();
        upsert_received(&mut list, other, at());
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn as_data_reuses_stats() {
        let (d, cid, gb) = gradebook();
        let tmp = as_data(&gb);
        let f = crate::stats::Filter::default();
        let s = &d.students_of(&cid)[0].id;
        assert_eq!(
            crate::stats::student_average(&d, s, &f),
            crate::stats::student_average(&tmp, s, &f)
        );
    }

    fn target(names: &[(&str, &str)]) -> (Data, String) {
        let mut d = Data::default();
        let c = crate::model::Class {
            id: "c1".into(),
            name: "5A".into(),
            school_id: None,
            group: String::new(),
            year: String::new(),
            subjects: vec![],
            color: "#000".into(),
        };
        d.classes.push(c);
        for (i, (l, f)) in names.iter().enumerate() {
            d.students.push(Student {
                id: format!("s{i}"),
                class_id: "c1".into(),
                last_name: (*l).into(),
                first_name: (*f).into(),
                notes: String::new(),
                accommodations: String::new(),
                needs: vec![],
            });
        }
        (d, "c1".into())
    }

    fn small_gb() -> Gradebook {
        Gradebook {
            id: "g".into(),
            from_name: "Mme Dupont".into(),
            from_device: None,
            class_label: "5A".into(),
            school_label: String::new(),
            period: None,
            exported_at: at(),
            students: vec![
                GbStudent {
                    key: "a".into(),
                    last_name: "Éloïse".into(),
                    first_name: "Zoé".into(),
                },
                GbStudent {
                    key: "b".into(),
                    last_name: "Martin".into(),
                    first_name: "Léo".into(),
                },
                GbStudent {
                    key: "c".into(),
                    last_name: "Inconnu".into(),
                    first_name: "Z".into(),
                },
            ],
            evaluations: vec![GbEvaluation {
                id: "e1".into(),
                subject: "Maths".into(),
                title: "Interro".into(),
                date: NaiveDate::from_ymd_opt(2026, 2, 1).unwrap(),
                kind: EvalKind::Interro,
                max: 20.0,
                weight: 1.0,
                period: "P1".into(),
            }],
            grades: ["a", "b", "c"]
                .iter()
                .enumerate()
                .map(|(i, k)| GbGrade {
                    eval_id: "e1".into(),
                    student_key: (*k).into(),
                    value: GradeValue::Score(10.0 + i as f64),
                    comment: String::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn merge_matches_accent_and_order_insensitive() {
        // « Eloise ZOE » (ordre inversé, sans accents) et « martin leo ».
        let (mut d, cid) = target(&[("ZOE", "eloise"), ("MARTIN", "Leo"), ("Autre", "X")]);
        let gb = small_gb();
        let plan = plan_merge(&d, &cid, &gb);
        assert_eq!((plan.matched(), plan.unmatched()), (2, 1));
        assert_eq!(plan.new_evaluations, 1);
        assert_eq!(plan.new_grades, 2);
        assert!(plan.conflicts.is_empty());

        let rep = apply_merge(&mut d, &cid, &gb, MergeOptions::default());
        assert_eq!(
            (rep.evaluations_added, rep.grades_added, rep.skipped),
            (1, 2, 1)
        );
        assert_eq!(d.students.len(), 3);
        // Ré-import : mise à jour, pas de doublon.
        let rep = apply_merge(&mut d, &cid, &gb, MergeOptions::default());
        assert_eq!(
            (
                rep.evaluations_added,
                rep.evaluations_updated,
                rep.grades_added
            ),
            (0, 1, 0)
        );
        assert_eq!(d.evaluations.len(), 1);
        assert_eq!(d.grades.len(), 2);
    }

    #[test]
    fn merge_creates_unmatched_and_handles_conflicts() {
        let (mut d, cid) = target(&[("ZOE", "eloise")]);
        let gb = small_gb();
        let rep = apply_merge(
            &mut d,
            &cid,
            &gb,
            MergeOptions {
                create_unmatched: true,
                prefer_theirs: false,
            },
        );
        assert_eq!(rep.students_created, 2);
        assert_eq!(rep.grades_added, 3);
        // Mon point change localement, l'expéditeur corrige le sien.
        let eid = local_eval_id(&gb, &cid, "e1");
        d.set_grade(&eid, "s0", Some(GradeValue::Score(5.0)));
        let plan = plan_merge(&d, &cid, &gb);
        assert_eq!(plan.conflicts.len(), 1);
        assert_eq!(plan.conflicts[0].mine, GradeValue::Score(5.0));
        let keep = apply_merge(&mut d, &cid, &gb, MergeOptions::default());
        assert_eq!((keep.conflicts_kept, keep.grades_replaced), (1, 0));
        assert_eq!(d.grade(&eid, "s0").unwrap().value, GradeValue::Score(5.0));
        let take = apply_merge(
            &mut d,
            &cid,
            &gb,
            MergeOptions {
                create_unmatched: true,
                prefer_theirs: true,
            },
        );
        assert_eq!(take.grades_replaced, 1);
        assert_eq!(d.grade(&eid, "s0").unwrap().value, GradeValue::Score(10.0));
        // Pas de doublon d'élèves créés au ré-import.
        assert_eq!(d.students.len(), 3);
    }

    #[test]
    fn ambiguous_names_stay_unmatched() {
        let (d, cid) = target(&[("Martin", "Léo"), ("MARTIN", "leo")]);
        let plan = plan_merge(&d, &cid, &small_gb());
        assert_eq!(plan.matched(), 0);
    }

    #[test]
    fn validated_drops_orphans_and_bad_values() {
        let mut gb = small_gb();
        gb.grades.push(GbGrade {
            eval_id: "zz".into(),
            student_key: "a".into(),
            value: GradeValue::Absent,
            comment: String::new(),
        });
        gb.grades.push(GbGrade {
            eval_id: "e1".into(),
            student_key: "a".into(),
            value: GradeValue::Score(f64::NAN),
            comment: String::new(),
        });
        let n = gb.grades.len();
        let v = gb.validated().unwrap();
        assert_eq!(v.grades.len(), n - 2);
    }

    #[test]
    fn offer_rejects_header_injection_in_access() {
        let (_, _, gb) = gradebook();
        let (mut o, _) = create_offer(&gb, vec!["192.168.1.10:8765".into()], "Mme Dupont").unwrap();
        assert!(decode_offer(&encode_offer(&o)).is_ok());
        o.access = "abcdefghijklmnop\r\nX-Evil: 1".into();
        assert!(decode_offer(&encode_offer(&o)).is_err());
    }
}
