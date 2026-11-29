//! Quiz interactifs en direct (état pur, sans réseau : voir `live_server`).
//!
//! L'enseignant ouvre une session protégée par une clé d'accès ; les élèves
//! la rejoignent depuis leur navigateur (QR code) sur le réseau local.
//! Activités : QCM, vrai/faux, réponse courte, réponse numérique, sondage,
//! nuage de mots ; questions anonymes / ticket de sortie ; documents partagés.
//! Deux rythmes : piloté par l'enseignant (question par question) ou autonome.

use crate::generator::{self, Sheet};
use crate::i18n::{parse_number, tr, Lang};
use crate::model::{Question, QuestionKind};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Type d'activité.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveKind {
    Mcq,
    TrueFalse,
    /// Réponse courte (comparaison sans casse ni accents superflus).
    Short,
    /// Réponse numérique (virgule ou point, tolérance).
    Numeric,
    /// Sondage : pas de bonne réponse.
    Poll,
    /// Nuage de mots : réponses libres agrégées.
    WordCloud,
}

impl LiveKind {
    pub const ALL: [LiveKind; 6] = [
        LiveKind::Mcq,
        LiveKind::TrueFalse,
        LiveKind::Short,
        LiveKind::Numeric,
        LiveKind::Poll,
        LiveKind::WordCloud,
    ];
    pub fn id(self) -> &'static str {
        match self {
            LiveKind::Mcq => "mcq",
            LiveKind::TrueFalse => "true_false",
            LiveKind::Short => "short",
            LiveKind::Numeric => "numeric",
            LiveKind::Poll => "poll",
            LiveKind::WordCloud => "word_cloud",
        }
    }
    pub fn from_id(id: &str) -> LiveKind {
        LiveKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or(LiveKind::Mcq)
    }
    pub fn key(self) -> String {
        format!("live_kind.{}", self.id())
    }
    /// L'activité est-elle notée (a une bonne réponse) ?
    pub fn graded(self) -> bool {
        !matches!(self, LiveKind::Poll | LiveKind::WordCloud)
    }
    pub fn has_choices(self) -> bool {
        matches!(self, LiveKind::Mcq | LiveKind::TrueFalse | LiveKind::Poll)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveQuestion {
    pub prompt: String,
    pub kind: LiveKind,
    #[serde(default)]
    pub choices: Vec<String>,
    /// Bonne réponse (texte du choix, ou valeur attendue).
    #[serde(default)]
    pub answer: String,
    pub points: f64,
    /// Limite de temps (secondes) en mode piloté.
    #[serde(default)]
    pub time_limit: Option<u32>,
}

impl LiveQuestion {
    /// Convertit une question de la banque.
    pub fn from_bank(q: &Question, lang: Lang, rng: &mut Rng) -> LiveQuestion {
        let (kind, mut choices) = match q.kind {
            QuestionKind::Mcq => {
                let mut c = q.choices.clone();
                if !q.answer.is_empty() && !c.contains(&q.answer) {
                    c.push(q.answer.clone());
                }
                (LiveKind::Mcq, c)
            }
            QuestionKind::TrueFalse => (
                LiveKind::TrueFalse,
                vec![tr(lang, "gen.true"), tr(lang, "gen.false")],
            ),
            QuestionKind::FillBlank | QuestionKind::Open => {
                let numeric = parse_number(&q.answer).is_some();
                (
                    if numeric {
                        LiveKind::Numeric
                    } else {
                        LiveKind::Short
                    },
                    vec![],
                )
            }
        };
        if kind == LiveKind::Mcq {
            rng.shuffle(&mut choices);
        }
        LiveQuestion {
            prompt: q.prompt.clone(),
            kind,
            choices,
            answer: q.answer.clone(),
            points: q.points,
            time_limit: None,
        }
    }

    /// Convertit les items d'une fiche générée (calcul, vocabulaire…).
    pub fn from_sheet(sheet: &Sheet) -> Vec<LiveQuestion> {
        sheet
            .sections
            .iter()
            .flat_map(|s| {
                s.items.iter().map(move |it| {
                    let prompt = format!("{} {}", s.instruction, it.prompt.replace("………", "?"));
                    let kind = if !it.choices.is_empty() {
                        LiveKind::Mcq
                    } else if parse_number(&it.answer).is_some() {
                        LiveKind::Numeric
                    } else {
                        LiveKind::Short
                    };
                    LiveQuestion {
                        prompt,
                        kind,
                        choices: it.choices.clone(),
                        answer: it.answer.clone(),
                        points: it.points,
                        time_limit: None,
                    }
                })
            })
            .collect()
    }

    /// La réponse donnée est-elle correcte ? (`None` si non notée)
    pub fn check(&self, value: &str) -> Option<bool> {
        if !self.kind.graded() {
            return None;
        }
        Some(match self.kind {
            LiveKind::Numeric => match (parse_number(value), parse_number(&self.answer)) {
                (Some(v), Some(a)) => (v - a).abs() <= 1e-6_f64.max(a.abs() * 1e-6),
                _ => normalize(value) == normalize(&self.answer),
            },
            _ => normalize(value) == normalize(&self.answer),
        })
    }
}

/// Normalise une réponse : minuscules, espaces, ponctuation finale, articles élidés.
pub fn normalize(s: &str) -> String {
    let lower = s.trim().to_lowercase().replace(['’', '`'], "'");
    let words: Vec<&str> = lower.split_whitespace().collect();
    words
        .join(" ")
        .trim_end_matches(['.', '!', '?', ';'])
        .trim()
        .to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pace {
    /// L'enseignant fait avancer les questions.
    TeacherLed,
    /// Chaque élève avance à son rythme.
    SelfPaced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Identity {
    /// Nom libre.
    FreeName,
    /// Choix dans la liste des élèves de la classe (résultats exportables).
    Roster,
    /// Anonyme (pseudonyme attribué) : idéal pour les sondages.
    Anonymous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Phase {
    Lobby,
    Question { index: usize, started_ms: u64 },
    Reveal { index: usize },
    Finished,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub value: String,
    pub at_ms: u64,
    pub correct: Option<bool>,
    pub points: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Participant {
    pub id: usize,
    #[serde(skip_serializing)]
    pub token: String,
    pub name: String,
    /// Élève de la classe correspondant (mode « liste de classe »).
    pub student_id: Option<String>,
    pub answers: BTreeMap<usize, Answer>,
    /// Question courante en mode autonome.
    pub cursor: usize,
}

impl Participant {
    pub fn score(&self) -> f64 {
        self.answers.values().map(|a| a.points).sum()
    }
}

/// Message envoyé par un élève (question anonyme, ticket de sortie).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feedback {
    pub at_ms: u64,
    /// Vide si envoyé anonymement.
    pub name: String,
    pub text: String,
}

/// Document proposé au téléchargement pendant la session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedFile {
    pub id: usize,
    pub name: String,
    #[serde(skip)]
    pub path: std::path::PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub title: String,
    pub pace: Pace,
    pub identity: Identity,
    pub show_leaderboard: bool,
    pub lang: Lang,
    /// (id élève, « Prénom NOM ») pour le mode liste de classe.
    pub roster: Vec<(String, String)>,
    /// Élèves bénéficiant d'un temps majoré (aménagements raisonnables) : ×1,5.
    pub extended_time: Vec<String>,
    /// Présentation adaptée de chaque élève de la liste (profils + modèles de l'enseignant).
    pub adaptations: Vec<(String, crate::learning::Adaptation)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub settings: Settings,
    pub key: String,
    pub questions: Vec<LiveQuestion>,
    pub phase: Phase,
    pub participants: Vec<Participant>,
    pub feedback: Vec<Feedback>,
    pub files: Vec<SharedFile>,
    /// Plus personne ne peut rejoindre.
    pub locked: bool,
    rng: Rng,
}

pub const MAX_PARTICIPANTS: usize = 300;
const MAX_TEXT: usize = 280;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveError {
    BadKey,
    BadToken,
    Locked,
    Full,
    InvalidName,
    NameTaken,
    NotOpen,
    AlreadyAnswered,
    TimeUp,
}

impl LiveError {
    pub fn code(&self) -> &'static str {
        match self {
            LiveError::BadKey => "bad_key",
            LiveError::BadToken => "bad_token",
            LiveError::Locked => "locked",
            LiveError::Full => "full",
            LiveError::InvalidName => "invalid_name",
            LiveError::NameTaken => "name_taken",
            LiveError::NotOpen => "not_open",
            LiveError::AlreadyAnswered => "already_answered",
            LiveError::TimeUp => "time_up",
        }
    }
}

/// Clé d'accès lisible (sans caractères ambigus : 0/O, 1/I/L).
pub fn access_key(rng: &mut Rng) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    (0..6)
        .map(|_| ALPHABET[rng.range(0, ALPHABET.len() as i64 - 1) as usize] as char)
        .collect()
}

/// Jeton personnel d'un élève : aléa du système (UUID v4, 122 bits).
fn token(_rng: &mut Rng) -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

fn clean(text: &str, max: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

impl Session {
    pub fn new(settings: Settings, questions: Vec<LiveQuestion>, seed: u64) -> Session {
        let rng = Rng::new(seed ^ 0x51ED_CAFE);
        // La clé d'accès utilise l'aléa du système, pas la graine (non prévisible).
        let key = access_key(&mut Rng::new(uuid::Uuid::new_v4().as_u64_pair().0));
        Session {
            settings,
            key,
            questions,
            phase: Phase::Lobby,
            participants: vec![],
            feedback: vec![],
            files: vec![],
            locked: false,
            rng,
        }
    }

    pub fn check_key(&self, key: &str) -> Result<(), LiveError> {
        if key.trim().eq_ignore_ascii_case(&self.key) {
            Ok(())
        } else {
            Err(LiveError::BadKey)
        }
    }

    fn participant_mut(&mut self, token: &str) -> Result<&mut Participant, LiveError> {
        self.participants
            .iter_mut()
            .find(|p| p.token == token)
            .ok_or(LiveError::BadToken)
    }

    pub fn participant(&self, token: &str) -> Option<&Participant> {
        self.participants.iter().find(|p| p.token == token)
    }

    /// Rejoindre la session. `name` est le nom libre ou l'id d'élève (mode liste).
    pub fn join(&mut self, key: &str, name: &str) -> Result<(usize, String), LiveError> {
        self.check_key(key)?;
        if self.locked {
            return Err(LiveError::Locked);
        }
        if self.participants.len() >= MAX_PARTICIPANTS {
            return Err(LiveError::Full);
        }
        let (display, student_id) = match self.settings.identity {
            Identity::Anonymous => {
                let n = self.participants.len() + 1;
                (
                    format!("{} {n}", tr(self.settings.lang, "live.anonymous_name")),
                    None,
                )
            }
            Identity::Roster => {
                let (id, label) = self
                    .settings
                    .roster
                    .iter()
                    .find(|(id, _)| id == name)
                    .cloned()
                    .ok_or(LiveError::InvalidName)?;
                // Reconnexion : même élève → même participant (nouveau jeton).
                if let Some(p) = self
                    .participants
                    .iter_mut()
                    .find(|p| p.student_id.as_deref() == Some(&id))
                {
                    let t = token(&mut self.rng);
                    p.token = t.clone();
                    return Ok((p.id, t));
                }
                (label, Some(id))
            }
            Identity::FreeName => {
                let n = clean(name, 30);
                if n.chars().count() < 2 {
                    return Err(LiveError::InvalidName);
                }
                if self
                    .participants
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(&n))
                {
                    return Err(LiveError::NameTaken);
                }
                (n, None)
            }
        };
        let id = self.participants.len() + 1;
        let t = token(&mut self.rng);
        self.participants.push(Participant {
            id,
            token: t.clone(),
            name: display,
            student_id,
            answers: BTreeMap::new(),
            cursor: 0,
        });
        Ok((id, t))
    }

    /// Question ouverte aux réponses pour ce participant (selon le rythme).
    fn open_question(&self, p: &Participant) -> Option<usize> {
        match (self.settings.pace, self.phase) {
            (Pace::TeacherLed, Phase::Question { index, .. }) => Some(index),
            (Pace::SelfPaced, Phase::Question { .. }) if p.cursor < self.questions.len() => {
                Some(p.cursor)
            }
            _ => None,
        }
    }

    pub fn time_left(&self, now_ms: u64) -> Option<u32> {
        self.time_left_for(None, now_ms)
    }

    /// Temps restant pour un participant (temps majoré éventuel).
    pub fn time_left_for(&self, p: Option<&Participant>, now_ms: u64) -> Option<u32> {
        let extended = p
            .and_then(|p| p.student_id.as_ref())
            .is_some_and(|id| self.settings.extended_time.contains(id));
        match (self.settings.pace, self.phase) {
            (Pace::TeacherLed, Phase::Question { index, started_ms }) => {
                let base = self.questions.get(index)?.time_limit? as u64 * 1000;
                let limit = if extended { base * 3 / 2 } else { base };
                Some((limit.saturating_sub(now_ms.saturating_sub(started_ms)) / 1000) as u32)
            }
            _ => None,
        }
    }

    pub fn answer(
        &mut self,
        token: &str,
        index: usize,
        value: &str,
        now_ms: u64,
    ) -> Result<Option<bool>, LiveError> {
        let p = self
            .participants
            .iter()
            .find(|p| p.token == token)
            .ok_or(LiveError::BadToken)?;
        let time_left = self.time_left_for(Some(p), now_ms);
        if self.open_question(p) != Some(index) {
            return Err(LiveError::NotOpen);
        }
        if p.answers.contains_key(&index) {
            return Err(LiveError::AlreadyAnswered);
        }
        if time_left == Some(0) {
            return Err(LiveError::TimeUp);
        }
        let q = self.questions[index].clone();
        let value = clean(value, MAX_TEXT);
        let correct = q.check(&value);
        let pace = self.settings.pace;
        let p = self.participant_mut(token)?;
        p.answers.insert(
            index,
            Answer {
                value,
                at_ms: now_ms,
                correct,
                points: if correct == Some(true) { q.points } else { 0.0 },
            },
        );
        if pace == Pace::SelfPaced {
            p.cursor += 1;
        }
        Ok(correct)
    }

    pub fn send_feedback(
        &mut self,
        token: &str,
        text: &str,
        anonymous: bool,
        now_ms: u64,
    ) -> Result<(), LiveError> {
        let text = clean(text, MAX_TEXT);
        if text.is_empty() {
            return Ok(());
        }
        let name = self
            .participant(token)
            .ok_or(LiveError::BadToken)?
            .name
            .clone();
        let name = if anonymous { String::new() } else { name };
        if self.feedback.len() < 2000 {
            self.feedback.push(Feedback {
                at_ms: now_ms,
                name,
                text,
            });
        }
        Ok(())
    }

    // ── Commandes de l'enseignant ──

    pub fn start(&mut self, now_ms: u64) {
        if !self.questions.is_empty() {
            self.phase = Phase::Question {
                index: 0,
                started_ms: now_ms,
            };
        }
    }

    pub fn reveal(&mut self) {
        if let Phase::Question { index, .. } = self.phase {
            self.phase = if self.settings.pace == Pace::TeacherLed {
                Phase::Reveal { index }
            } else {
                Phase::Finished
            };
        }
    }

    /// Question suivante (ou fin).
    pub fn next(&mut self, now_ms: u64) {
        let current = match self.phase {
            Phase::Lobby => {
                self.start(now_ms);
                return;
            }
            Phase::Question { index, .. } | Phase::Reveal { index } => index,
            Phase::Finished => return,
        };
        self.phase = if current + 1 < self.questions.len() {
            Phase::Question {
                index: current + 1,
                started_ms: now_ms,
            }
        } else {
            Phase::Finished
        };
    }

    pub fn finish(&mut self) {
        self.phase = Phase::Finished;
    }

    pub fn total_points(&self) -> f64 {
        self.questions
            .iter()
            .filter(|q| q.kind.graded())
            .map(|q| q.points)
            .sum()
    }

    /// Statistiques d'une question.
    pub fn question_stats(&self, index: usize) -> QuestionStats {
        let Some(q) = self.questions.get(index) else {
            return QuestionStats::default();
        };
        let answers: Vec<&Answer> = self
            .participants
            .iter()
            .filter_map(|p| p.answers.get(&index))
            .collect();
        let mut counts: Vec<(String, usize)> = q.choices.iter().map(|c| (c.clone(), 0)).collect();
        let mut words: BTreeMap<String, usize> = BTreeMap::new();
        for a in &answers {
            if let Some(c) = counts
                .iter_mut()
                .find(|(c, _)| normalize(c) == normalize(&a.value))
            {
                c.1 += 1;
            } else if !q.kind.has_choices() {
                *words.entry(normalize(&a.value)).or_default() += 1;
            }
        }
        let mut words: Vec<(String, usize)> =
            words.into_iter().filter(|(w, _)| !w.is_empty()).collect();
        words.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let correct = answers.iter().filter(|a| a.correct == Some(true)).count();
        QuestionStats {
            answered: answers.len(),
            correct_rate: (q.kind.graded() && !answers.is_empty())
                .then(|| correct as f64 / answers.len() as f64),
            counts,
            words,
        }
    }

    /// Classement (score décroissant, puis rapidité).
    pub fn leaderboard(&self) -> Vec<(String, f64)> {
        let mut v: Vec<(&Participant, f64, u64)> = self
            .participants
            .iter()
            .map(|p| {
                (
                    p,
                    p.score(),
                    p.answers.values().map(|a| a.at_ms).sum::<u64>(),
                )
            })
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.2.cmp(&b.2)));
        v.into_iter().map(|(p, s, _)| (p.name.clone(), s)).collect()
    }

    /// Résultats par élève de la classe : (id élève, points, total) — pour créer une évaluation.
    pub fn roster_results(&self) -> Vec<(String, f64, f64)> {
        let total = self.total_points();
        self.participants
            .iter()
            .filter_map(|p| p.student_id.clone().map(|id| (id, p.score(), total)))
            .collect()
    }

    /// Export CSV (`;`, format Excel belge).
    pub fn results_csv(&self) -> String {
        let lang = self.settings.lang;
        let mut out = String::from("\u{feff}");
        out.push_str(&tr(lang, "student.name"));
        for i in 0..self.questions.len() {
            out.push_str(&format!(";Q{}", i + 1));
        }
        out.push_str(&format!(";{}\r\n", tr(lang, "student.score")));
        for p in &self.participants {
            out.push_str(&p.name.replace(';', ","));
            for i in 0..self.questions.len() {
                let cell = p
                    .answers
                    .get(&i)
                    .map(|a| a.value.replace([';', '\n', '\r'], " "))
                    .unwrap_or_default();
                out.push(';');
                out.push_str(&cell);
            }
            out.push_str(&format!(
                ";{}\r\n",
                crate::i18n::fmt_number(lang, p.score(), 2)
            ));
        }
        out
    }

    /// État envoyé à un élève (jamais la bonne réponse avant la correction).
    pub fn student_view(&self, token: &str, now_ms: u64) -> Result<serde_json::Value, LiveError> {
        let p = self.participant(token).ok_or(LiveError::BadToken)?;
        let phase = match self.phase {
            Phase::Lobby => "lobby",
            Phase::Question { .. } => "question",
            Phase::Reveal { .. } => "reveal",
            Phase::Finished => "finished",
        };
        let index = match (self.settings.pace, self.phase) {
            (Pace::SelfPaced, Phase::Question { .. }) => Some(p.cursor),
            (_, Phase::Question { index, .. } | Phase::Reveal { index }) => Some(index),
            _ => None,
        };
        let question = index.and_then(|i| self.questions.get(i)).map(|q| {
            serde_json::json!({ "prompt": q.prompt, "kind": q.kind.id(), "choices": q.choices, "points": q.points })
        });
        let mine = index.and_then(|i| p.answers.get(&i));
        let reveal = match self.phase {
            Phase::Reveal { index } => {
                let q = &self.questions[index];
                let st = self.question_stats(index);
                Some(
                    serde_json::json!({ "answer": q.answer, "counts": st.counts, "words": st.words.iter().take(30).collect::<Vec<_>>(), "rate": st.correct_rate }),
                )
            }
            _ => None,
        };
        let done_self_paced =
            self.settings.pace == Pace::SelfPaced && p.cursor >= self.questions.len();
        let rank = self
            .leaderboard()
            .iter()
            .position(|(n, _)| n == &p.name)
            .map(|r| r + 1);
        Ok(serde_json::json!({
            "title": self.settings.title,
            "phase": if done_self_paced && phase == "question" { "done" } else { phase },
            "index": index,
            "total": self.questions.len(),
            "question": if done_self_paced { serde_json::Value::Null } else { question.unwrap_or(serde_json::Value::Null) },
            "answered": mine.is_some(),
            "my_answer": mine.map(|a| a.value.clone()),
            "my_correct": if matches!(self.phase, Phase::Reveal { .. }) || self.settings.pace == Pace::SelfPaced { mine.and_then(|a| a.correct) } else { None },
            "reveal": reveal,
            "time_left": self.time_left_for(Some(p), now_ms),
            "name": p.name,
            "score": p.score(),
            "max": self.total_points(),
            "rank": if self.settings.show_leaderboard { rank } else { None },
            "players": self.participants.len(),
            "files": self.files.iter().map(|f| serde_json::json!({ "id": f.id, "name": f.name })).collect::<Vec<_>>(),
            "adapt": p.student_id.as_ref()
                .and_then(|id| self.settings.adaptations.iter().find(|(s, _)| s == id))
                .map(|(_, a)| a.css_classes())
                .unwrap_or_default(),
        }))
    }

    /// Informations publiques avant d'avoir rejoint (titre, mode d'identité, liste de classe).
    pub fn lobby_view(&self) -> serde_json::Value {
        serde_json::json!({
            "title": self.settings.title,
            "identity": match self.settings.identity { Identity::FreeName => "free", Identity::Roster => "roster", Identity::Anonymous => "anonymous" },
            "roster": if self.settings.identity == Identity::Roster { self.settings.roster.iter().map(|(id, n)| serde_json::json!({"id": id, "name": n})).collect::<Vec<_>>() } else { vec![] },
            "locked": self.locked,
            "lang": self.settings.lang.code(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuestionStats {
    pub answered: usize,
    pub correct_rate: Option<f64>,
    /// Nombre de réponses par choix.
    pub counts: Vec<(String, usize)>,
    /// Réponses libres regroupées (nuage de mots, réponses courtes).
    pub words: Vec<(String, usize)>,
}

/// Construit une session à partir d'une fiche du générateur.
pub fn questions_from_generator(
    spec: &generator::SheetSpec,
    bank: &[Question],
    lang: Lang,
) -> Vec<LiveQuestion> {
    LiveQuestion::from_sheet(&generator::generate(spec, bank, lang))
}

/// Contenu d'un QR code « rejoindre le Wi-Fi » (format standard lu par iOS/Android).
pub fn wifi_qr_payload(ssid: &str, password: &str) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace(';', "\\;")
            .replace(',', "\\,")
            .replace(':', "\\:")
            .replace('"', "\\\"")
    };
    if password.is_empty() {
        format!("WIFI:T:nopass;S:{};;", esc(ssid))
    } else {
        format!("WIFI:T:WPA;S:{};P:{};;", esc(ssid), esc(password))
    }
}

/// QR code au format SVG.
#[cfg(feature = "live")]
pub fn qr_svg(text: &str) -> String {
    use qrcode::render::svg;
    match qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(240, 240)
            .quiet_zone(true)
            .build(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(pace: Pace, identity: Identity) -> Session {
        let q = vec![
            LiveQuestion {
                prompt: "2+2".into(),
                kind: LiveKind::Numeric,
                choices: vec![],
                answer: "4".into(),
                points: 1.0,
                time_limit: Some(20),
            },
            LiveQuestion {
                prompt: "Capitale ?".into(),
                kind: LiveKind::Mcq,
                choices: vec!["Bruxelles".into(), "Namur".into()],
                answer: "Bruxelles".into(),
                points: 2.0,
                time_limit: None,
            },
            LiveQuestion {
                prompt: "Un mot ?".into(),
                kind: LiveKind::WordCloud,
                choices: vec![],
                answer: String::new(),
                points: 0.0,
                time_limit: None,
            },
        ];
        let settings = Settings {
            title: "Test".into(),
            pace,
            identity,
            show_leaderboard: true,
            lang: Lang::Fr,
            roster: vec![
                ("s1".into(), "Lucas DUBOIS".into()),
                ("s2".into(), "Emma PEETERS".into()),
            ],
            extended_time: vec!["s2".into()],
            adaptations: vec![(
                "s1".into(),
                crate::learning::Adaptation::for_needs(&[crate::learning::LearningNeed::Dyslexia]),
            )],
        };
        Session::new(settings, q, 7)
    }

    #[test]
    fn teacher_led_flow() {
        let mut s = session(Pace::TeacherLed, Identity::FreeName);
        assert_eq!(s.join("WRONG", "Lucas"), Err(LiveError::BadKey));
        let key = s.key.clone();
        let (_, t1) = s.join(&key.to_lowercase(), "Lucas").unwrap();
        let (_, t2) = s.join(&key, "Emma").unwrap();
        assert_eq!(s.join(&key, "lucas"), Err(LiveError::NameTaken));
        assert_eq!(s.answer(&t1, 0, "4", 0), Err(LiveError::NotOpen));
        s.start(1_000);
        assert_eq!(s.answer(&t1, 0, "4,0", 2_000), Ok(Some(true)));
        assert_eq!(
            s.answer(&t1, 0, "5", 2_500),
            Err(LiveError::AlreadyAnswered)
        );
        assert_eq!(s.answer(&t2, 0, "5", 30_000), Err(LiveError::TimeUp));
        // La bonne réponse n'est jamais envoyée avant la correction.
        assert!(s.student_view(&t1, 3_000).unwrap()["reveal"].is_null());
        s.reveal();
        assert_eq!(s.student_view(&t1, 3_000).unwrap()["reveal"]["answer"], "4");
        s.next(4_000);
        s.answer(&t2, 1, "bruxelles", 5_000).unwrap();
        s.next(6_000);
        s.answer(&t1, 2, "Gaufre", 7_000).unwrap();
        s.answer(&t2, 2, "gaufre ", 7_100).unwrap();
        assert_eq!(s.question_stats(2).words[0], ("gaufre".into(), 2));
        s.next(8_000);
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(s.leaderboard()[0], ("Emma".into(), 2.0));
        assert!(s.results_csv().lines().count() == 3);
    }

    #[test]
    fn self_paced_and_roster() {
        let mut s = session(Pace::SelfPaced, Identity::Roster);
        let key = s.key.clone();
        assert_eq!(s.join(&key, "intrus"), Err(LiveError::InvalidName));
        let (id, t) = s.join(&key, "s1").unwrap();
        let (id2, t2) = s.join(&key, "s1").unwrap(); // reconnexion
        assert_eq!(id, id2);
        assert_ne!(t, t2);
        s.start(0);
        assert_eq!(s.answer(&t2, 0, "4", 10), Ok(Some(true)));
        assert_eq!(s.answer(&t2, 1, "Namur", 20), Ok(Some(false)));
        assert_eq!(s.student_view(&t2, 30).unwrap()["index"], 2);
        assert!(s.student_view(&t2, 30).unwrap()["adapt"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c == "a-dys"));
        assert_eq!(s.roster_results(), vec![("s1".into(), 1.0, 3.0)]);
        s.locked = true;
        assert_eq!(s.join(&key, "s2"), Err(LiveError::Locked));
    }

    #[test]
    fn conversions_and_wifi() {
        let mut spec = generator::SheetSpec::default();
        spec.sections[0].count = 5;
        let qs = questions_from_generator(&spec, &[], Lang::Fr);
        assert_eq!(qs.len(), 5);
        assert!(qs.iter().all(|q| q.kind == LiveKind::Numeric));
        assert_eq!(
            wifi_qr_payload("Classe;5A", "p:ss"),
            "WIFI:T:WPA;S:Classe\\;5A;P:p\\:ss;;"
        );
        let key = access_key(&mut Rng::new(1));
        assert_eq!(key.len(), 6);
        assert!(!key.contains('O') && !key.contains('0'));
    }

    #[cfg(feature = "live")]
    #[test]
    fn qr_is_svg() {
        assert!(qr_svg("http://192.168.1.10:8737/?k=ABC123").contains("<svg"));
    }
}
