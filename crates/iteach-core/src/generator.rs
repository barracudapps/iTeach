//! Générateur de fiches d'exercices, d'interros et de devoirs.
//!
//! Une fiche est composée de sections ; chaque section produit des items
//! (énoncé + réponse + points) à partir d'un type d'exercice, d'un niveau
//! de difficulté et d'une graine. Rendu en HTML imprimable (avec corrigé
//! optionnel sur une page séparée) ou en texte brut.

use crate::i18n::{fmt_number, tr, tr_args, Lang};
use crate::model::{Question, QuestionKind};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetKind {
    /// Fiche d'exercices.
    #[default]
    Exercises,
    /// Interrogation / test (cadre de points, signature des parents).
    Test,
    /// Devoir à domicile.
    Homework,
}

impl SheetKind {
    pub const ALL: [SheetKind; 3] = [SheetKind::Exercises, SheetKind::Test, SheetKind::Homework];
    pub fn id(self) -> &'static str {
        match self {
            SheetKind::Exercises => "exercises",
            SheetKind::Test => "test",
            SheetKind::Homework => "homework",
        }
    }
    pub fn from_id(id: &str) -> SheetKind {
        SheetKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("sheet_kind.{}", self.id())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    #[default]
    Medium,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
    pub fn id(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Medium => "medium",
            Difficulty::Hard => "hard",
        }
    }
    pub fn from_id(id: &str) -> Difficulty {
        Difficulty::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("difficulty.{}", self.id())
    }
}

/// Type d'exercice généré.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExerciseKind {
    Addition,
    Subtraction,
    Multiplication,
    /// Tables de multiplication (révision des « tables »).
    Tables,
    Division,
    /// Calcul mental mélangé.
    MentalMath,
    /// Simplification de fractions.
    Fractions,
    /// Équations du premier degré.
    Equations,
    /// Pourcentages.
    Percentages,
    /// Conversions d'unités (système métrique).
    Units,
    /// Arrondis.
    Rounding,
    /// Vocabulaire (liste fournie par l'enseignant : « huis = maison »).
    Vocabulary,
    /// Questions tirées de la banque de questions.
    QuestionBank,
}

impl ExerciseKind {
    pub const ALL: [ExerciseKind; 13] = [
        ExerciseKind::Addition,
        ExerciseKind::Subtraction,
        ExerciseKind::Multiplication,
        ExerciseKind::Tables,
        ExerciseKind::Division,
        ExerciseKind::MentalMath,
        ExerciseKind::Fractions,
        ExerciseKind::Equations,
        ExerciseKind::Percentages,
        ExerciseKind::Units,
        ExerciseKind::Rounding,
        ExerciseKind::Vocabulary,
        ExerciseKind::QuestionBank,
    ];
    pub fn id(self) -> &'static str {
        match self {
            ExerciseKind::Addition => "addition",
            ExerciseKind::Subtraction => "subtraction",
            ExerciseKind::Multiplication => "multiplication",
            ExerciseKind::Tables => "tables",
            ExerciseKind::Division => "division",
            ExerciseKind::MentalMath => "mental_math",
            ExerciseKind::Fractions => "fractions",
            ExerciseKind::Equations => "equations",
            ExerciseKind::Percentages => "percentages",
            ExerciseKind::Units => "units",
            ExerciseKind::Rounding => "rounding",
            ExerciseKind::Vocabulary => "vocabulary",
            ExerciseKind::QuestionBank => "question_bank",
        }
    }
    pub fn from_id(id: &str) -> ExerciseKind {
        ExerciseKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or(ExerciseKind::Addition)
    }
    pub fn key(self) -> String {
        format!("exercise.{}", self.id())
    }
    pub fn instruction_key(self) -> String {
        format!("exercise_instr.{}", self.id())
    }
}

/// Paramètres d'une section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionSpec {
    pub exercise: ExerciseKind,
    pub count: usize,
    pub difficulty: Difficulty,
    pub points_each: f64,
}

impl SectionSpec {
    pub fn new(exercise: ExerciseKind) -> SectionSpec {
        SectionSpec {
            exercise,
            count: 10,
            difficulty: Difficulty::Medium,
            points_each: 1.0,
        }
    }
}

/// Paramètres complets d'une fiche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetSpec {
    pub kind: SheetKind,
    pub title: String,
    pub subject: String,
    pub class_label: String,
    pub school: String,
    pub teacher: String,
    pub seed: u64,
    pub sections: Vec<SectionSpec>,
    /// Lignes « mot = traduction » pour les exercices de vocabulaire.
    pub vocabulary: String,
    /// Filtre de matière pour la banque de questions.
    pub bank_subject: Option<String>,
    /// Version adaptée (aménagements raisonnables : police agrandie,
    /// interlignage, une colonne, consignes en gras, zones de réponse larges).
    #[serde(default)]
    pub adapted: bool,
}

impl Default for SheetSpec {
    fn default() -> Self {
        SheetSpec {
            kind: SheetKind::Exercises,
            title: String::new(),
            subject: String::new(),
            class_label: String::new(),
            school: String::new(),
            teacher: String::new(),
            seed: 1,
            sections: vec![SectionSpec::new(ExerciseKind::Addition)],
            vocabulary: String::new(),
            bank_subject: None,
            adapted: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub prompt: String,
    pub answer: String,
    pub choices: Vec<String>,
    pub points: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub exercise: ExerciseKind,
    pub instruction: String,
    pub items: Vec<Item>,
}

impl Section {
    pub fn points(&self) -> f64 {
        self.items.iter().map(|i| i.points).sum()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub spec: SheetSpec,
    pub sections: Vec<Section>,
}

impl Sheet {
    pub fn total_points(&self) -> f64 {
        self.sections.iter().map(Section::points).sum()
    }
}

fn n(lang: Lang, v: f64) -> String {
    fmt_number(lang, v, 3)
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}

const BLANK: &str = "………";

fn arith(rng: &mut Rng, kind: ExerciseKind, diff: Difficulty, lang: Lang) -> (String, String) {
    let max = match diff {
        Difficulty::Easy => 20,
        Difficulty::Medium => 100,
        Difficulty::Hard => 1000,
    };
    match kind {
        ExerciseKind::Addition => {
            let (a, b) = (rng.range(1, max), rng.range(1, max));
            (format!("{a} + {b} = {BLANK}"), (a + b).to_string())
        }
        ExerciseKind::Subtraction => {
            let (a, b) = (rng.range(1, max), rng.range(1, max));
            let (a, b) = if a >= b { (a, b) } else { (b, a) };
            (format!("{a} − {b} = {BLANK}"), (a - b).to_string())
        }
        ExerciseKind::Multiplication => {
            let (ma, mb) = match diff {
                Difficulty::Easy => (10, 10),
                Difficulty::Medium => (99, 9),
                Difficulty::Hard => (999, 99),
            };
            let (a, b) = (rng.range(2, ma), rng.range(2, mb));
            (format!("{a} × {b} = {BLANK}"), (a * b).to_string())
        }
        ExerciseKind::Tables => {
            let (a, b) = (rng.range(1, 10), rng.range(1, 10));
            if diff == Difficulty::Easy || rng.chance(0.6) {
                (format!("{a} × {b} = {BLANK}"), (a * b).to_string())
            } else {
                (format!("{} : {b} = {BLANK}", a * b), a.to_string())
            }
        }
        ExerciseKind::Division => {
            let (mq, md) = match diff {
                Difficulty::Easy => (10, 10),
                Difficulty::Medium => (50, 12),
                Difficulty::Hard => (200, 25),
            };
            let (q, d) = (rng.range(1, mq), rng.range(2, md));
            if diff == Difficulty::Hard && rng.chance(0.5) {
                let r = rng.range(1, d - 1);
                let label = tr(lang, "gen.remainder");
                (
                    format!("{} : {d} = {BLANK} ({label} {BLANK})", q * d + r),
                    format!("{q} ({label} {r})"),
                )
            } else {
                (format!("{} : {d} = {BLANK}", q * d), q.to_string())
            }
        }
        _ => unreachable!(),
    }
}

fn generate_item(rng: &mut Rng, spec: &SectionSpec, lang: Lang) -> Option<(String, String)> {
    let diff = spec.difficulty;
    Some(match spec.exercise {
        k @ (ExerciseKind::Addition
        | ExerciseKind::Subtraction
        | ExerciseKind::Multiplication
        | ExerciseKind::Tables
        | ExerciseKind::Division) => arith(rng, k, diff, lang),
        ExerciseKind::MentalMath => {
            let kinds = [
                ExerciseKind::Addition,
                ExerciseKind::Subtraction,
                ExerciseKind::Tables,
                ExerciseKind::Division,
            ];
            let k = *rng.pick(&kinds)?;
            arith(
                rng,
                k,
                if diff == Difficulty::Hard {
                    Difficulty::Medium
                } else {
                    diff
                },
                lang,
            )
        }
        ExerciseKind::Fractions => {
            let max = match diff {
                Difficulty::Easy => 6,
                Difficulty::Medium => 12,
                Difficulty::Hard => 25,
            };
            let (mut a, mut b) = (rng.range(1, max), rng.range(2, max));
            if a == b {
                b += 1;
            }
            let g = gcd(a, b);
            (a, b) = (a / g, b / g);
            let k = rng.range(2, if diff == Difficulty::Easy { 5 } else { 9 });
            (
                format!("{}/{} = {BLANK}", a * k, b * k),
                if b == 1 {
                    a.to_string()
                } else {
                    format!("{a}/{b}")
                },
            )
        }
        ExerciseKind::Equations => {
            let m = match diff {
                Difficulty::Easy => 10,
                Difficulty::Medium => 20,
                Difficulty::Hard => 50,
            };
            let x = rng.range(-m / 2, m);
            let x = if diff == Difficulty::Easy { x.abs() } else { x };
            let a = if diff == Difficulty::Easy {
                1
            } else {
                rng.range(2, 9) * if rng.chance(0.2) { -1 } else { 1 }
            };
            let b = rng.range(-m, m);
            let c = a * x + b;
            let lhs = match (a, b) {
                (1, 0) => "x".to_string(),
                (1, b) if b > 0 => format!("x + {b}"),
                (1, b) => format!("x − {}", -b),
                (a, 0) => format!("{a}x"),
                (a, b) if b > 0 => format!("{a}x + {b}"),
                (a, b) => format!("{a}x − {}", -b),
            };
            (format!("{lhs} = {c}   →   x = {BLANK}"), x.to_string())
        }
        ExerciseKind::Percentages => {
            let pcts: &[i64] = match diff {
                Difficulty::Easy => &[10, 25, 50, 100],
                Difficulty::Medium => &[5, 10, 20, 25, 50, 75],
                Difficulty::Hard => &[3, 12, 15, 35, 45, 60, 120],
            };
            let p = *rng.pick(pcts)?;
            let base = rng.range(1, if diff == Difficulty::Easy { 20 } else { 80 }) * 10;
            let v = base as f64 * p as f64 / 100.0;
            let of = tr(lang, "gen.of");
            (format!("{p} % {of} {base} = {BLANK}"), n(lang, v))
        }
        ExerciseKind::Units => {
            // (unité source, unité cible, facteur multiplicatif)
            let conv: &[(&str, &str, f64)] = match diff {
                Difficulty::Easy => &[
                    ("m", "cm", 100.0),
                    ("kg", "g", 1000.0),
                    ("l", "cl", 100.0),
                    ("km", "m", 1000.0),
                ],
                Difficulty::Medium => &[
                    ("m", "mm", 1000.0),
                    ("cm", "m", 0.01),
                    ("g", "kg", 0.001),
                    ("dl", "l", 0.1),
                    ("km", "m", 1000.0),
                    ("h", "min", 60.0),
                ],
                Difficulty::Hard => &[
                    ("m²", "cm²", 10_000.0),
                    ("dm³", "l", 1.0),
                    ("ha", "m²", 10_000.0),
                    ("mm", "km", 0.000_001),
                    ("km/h", "m/s", 1.0 / 3.6),
                    ("t", "kg", 1000.0),
                ],
            };
            let (from, to, f) = *rng.pick(conv)?;
            let v = if diff == Difficulty::Easy {
                rng.range(1, 20) as f64
            } else {
                rng.range(1, 400) as f64 / 4.0
            };
            let v = if (from, to) == ("km/h", "m/s") {
                (rng.range(1, 40) * 9) as f64
            } else {
                v
            };
            (
                format!("{} {from} = {BLANK} {to}", n(lang, v)),
                n(lang, ((v * f) * 1e6).round() / 1e6),
            )
        }
        ExerciseKind::Rounding => {
            let v = rng.range(100, 99_999) as f64 / 100.0;
            let (key, digits) = match diff {
                Difficulty::Easy => ("gen.round_unit", 0),
                Difficulty::Medium => ("gen.round_tenth", 1),
                Difficulty::Hard => ("gen.round_hundredth", 2),
            };
            let v = if digits == 2 {
                v + rng.range(1, 9) as f64 / 1000.0
            } else {
                v
            };
            let p = 10f64.powi(digits);
            (
                format!("{} {} : {BLANK}", n(lang, v), tr(lang, key)),
                fmt_number(lang, (v * p).round() / p, digits as usize),
            )
        }
        ExerciseKind::Vocabulary | ExerciseKind::QuestionBank => return None,
    })
}

/// Analyse la liste de vocabulaire : une paire par ligne (`=`, `;`, tab ou ` - `).
pub fn parse_vocabulary(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            ["=", ";", "\t", " - ", ":"].iter().find_map(|sep| {
                l.split_once(sep)
                    .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
            })
        })
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
        .collect()
}

fn question_item(rng: &mut Rng, q: &Question, lang: Lang) -> Item {
    let mut choices = q.choices.clone();
    match q.kind {
        QuestionKind::Mcq => {
            if !q.answer.is_empty() && !choices.contains(&q.answer) {
                choices.push(q.answer.clone());
            }
            rng.shuffle(&mut choices);
        }
        QuestionKind::TrueFalse => choices = vec![tr(lang, "gen.true"), tr(lang, "gen.false")],
        _ => choices.clear(),
    }
    let prompt = match q.kind {
        QuestionKind::FillBlank => q.prompt.replace("___", BLANK),
        _ => q.prompt.clone(),
    };
    Item {
        prompt,
        answer: q.answer.clone(),
        choices,
        points: q.points,
    }
}

/// Génère une fiche à partir de ses paramètres et de la banque de questions.
pub fn generate(spec: &SheetSpec, bank: &[Question], lang: Lang) -> Sheet {
    let mut rng = Rng::new(spec.seed);
    let vocab = parse_vocabulary(&spec.vocabulary);
    let sections = spec
        .sections
        .iter()
        .map(|s| {
            let count = s.count.clamp(1, 100);
            let mut items = vec![];
            match s.exercise {
                ExerciseKind::Vocabulary => {
                    let mut pairs = vocab.clone();
                    rng.shuffle(&mut pairs);
                    for (a, b) in pairs.into_iter().take(count) {
                        // Difficile : dans les deux sens, au hasard.
                        let reverse = s.difficulty == Difficulty::Hard && rng.chance(0.5);
                        let (q, r) = if reverse { (b, a) } else { (a, b) };
                        items.push(Item {
                            prompt: format!("{q} → {BLANK}"),
                            answer: r,
                            choices: vec![],
                            points: s.points_each,
                        });
                    }
                }
                ExerciseKind::QuestionBank => {
                    let mut pool: Vec<&Question> = bank
                        .iter()
                        .filter(|q| {
                            spec.bank_subject
                                .as_ref()
                                .is_none_or(|sub| q.subject.as_ref() == Some(sub))
                        })
                        .collect();
                    rng.shuffle(&mut pool);
                    items.extend(
                        pool.into_iter()
                            .take(count)
                            .map(|q| question_item(&mut rng, q, lang)),
                    );
                }
                _ => {
                    let mut seen = std::collections::HashSet::new();
                    let mut tries = 0;
                    while items.len() < count && tries < count * 20 {
                        tries += 1;
                        if let Some((p, a)) = generate_item(&mut rng, s, lang) {
                            // Évite les doublons quand c'est possible.
                            if seen.insert(p.clone()) || tries > count * 10 {
                                items.push(Item {
                                    prompt: p,
                                    answer: a,
                                    choices: vec![],
                                    points: s.points_each,
                                });
                            }
                        }
                    }
                }
            }
            Section {
                exercise: s.exercise,
                instruction: tr(lang, &s.exercise.instruction_key()),
                items,
            }
        })
        .collect();
    Sheet {
        spec: spec.clone(),
        sections,
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const SHEET_CSS: &str = r#"
@page { size: A4; margin: 16mm; }
* { box-sizing: border-box; }
body { font-family: "Atkinson Hyperlegible", "Segoe UI", Arial, sans-serif; color: #111; margin: 0; padding: 24px; line-height: 1.45; }
header { display: grid; grid-template-columns: 1fr auto; gap: 8px 24px; border-bottom: 2px solid #111; padding-bottom: 10px; margin-bottom: 18px; }
header h1 { font-size: 22px; margin: 0; grid-column: 1 / -1; }
.meta { font-size: 13px; color: #333; }
.fields { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: 10px; font-size: 14px; margin-bottom: 18px; }
.fields span { border-bottom: 1px dotted #555; padding-bottom: 4px; }
.score { border: 2px solid #111; border-radius: 6px; padding: 6px 14px; font-size: 18px; font-weight: 700; text-align: center; align-self: start; }
section { margin-bottom: 20px; break-inside: avoid-page; }
h2 { font-size: 16px; margin: 0 0 8px; display: flex; justify-content: space-between; }
h2 small { font-weight: 400; color: #444; }
ol { margin: 0; padding-left: 26px; columns: 2; column-gap: 40px; }
ol.wide { columns: 1; }
li { margin: 0 0 10px; break-inside: avoid; font-size: 15px; }
li .choices { display: flex; flex-wrap: wrap; gap: 4px 18px; margin-top: 4px; font-size: 14px; }
li .ans { color: #b91c1c; font-weight: 700; }
.pts { color: #555; font-size: 12px; }
.signature { margin-top: 28px; display: grid; grid-template-columns: 1fr 1fr; gap: 24px; font-size: 13px; }
.signature div { border-top: 1px solid #555; padding-top: 4px; }
.key { break-before: page; }
footer { margin-top: 24px; font-size: 11px; color: #777; text-align: right; }
body.adapted { font-family: "Atkinson Hyperlegible", Verdana, Arial, sans-serif; font-size: 19px; line-height: 1.9; letter-spacing: .02em; word-spacing: .08em; }
body.adapted ol { columns: 1; }
body.adapted li { font-size: 20px; margin-bottom: 18px; }
body.adapted h2 { font-size: 20px; }
body.adapted h2 span { font-weight: 800; }
body.adapted .choices { gap: 10px 28px; font-size: 19px; }
"#;

/// Rendu HTML autonome et imprimable (A4). `answers` ajoute le corrigé.
pub fn render_html(sheet: &Sheet, lang: Lang, answers: bool) -> String {
    let spec = &sheet.spec;
    let title = if spec.title.trim().is_empty() {
        tr(lang, &spec.kind.key())
    } else {
        spec.title.clone()
    };
    let total = sheet.total_points();
    let mut h = String::new();
    h.push_str(&format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{}</title><style>{SHEET_CSS}</style></head><body>",
        lang.code(),
        esc(&title)
    ));
    if spec.adapted {
        h = h.replacen("<body>", "<body class=\"adapted\">", 1);
    }
    let body = |h: &mut String, with_answers: bool| {
        h.push_str("<header><h1>");
        h.push_str(&esc(&title));
        if with_answers {
            h.push_str(&format!(" — {}", esc(&tr(lang, "gen.answer_key"))));
        }
        h.push_str("</h1><div class=\"meta\">");
        let meta: Vec<String> = [
            &spec.school,
            &spec.class_label,
            &spec.subject,
            &spec.teacher,
        ]
        .iter()
        .filter(|s| !s.trim().is_empty())
        .map(|s| esc(s))
        .collect();
        h.push_str(&meta.join(" · "));
        h.push_str("</div>");
        if spec.kind == SheetKind::Test {
            h.push_str(&format!(
                "<div class=\"score\">{BLANK} / {}</div>",
                fmt_number(lang, total, 2)
            ));
        }
        h.push_str("</header>");
        if !with_answers {
            h.push_str(&format!(
                "<div class=\"fields\"><span>{} :</span><span>{} :</span><span>{} :</span></div>",
                esc(&tr(lang, "gen.name")),
                esc(&tr(lang, "gen.class")),
                esc(&tr(lang, "gen.date"))
            ));
        }
        for (i, s) in sheet.sections.iter().enumerate() {
            let wide = s
                .items
                .iter()
                .any(|it| !it.choices.is_empty() || it.prompt.chars().count() > 38);
            h.push_str(&format!(
                "<section><h2><span>{}. {}</span>",
                i + 1,
                esc(&s.instruction)
            ));
            if spec.kind == SheetKind::Test {
                h.push_str(&format!(
                    "<small>{BLANK} / {}</small>",
                    fmt_number(lang, s.points(), 2)
                ));
            }
            h.push_str(&format!(
                "</h2><ol class=\"{}\">",
                if wide { "wide" } else { "" }
            ));
            for it in &s.items {
                h.push_str("<li>");
                h.push_str(&esc(&it.prompt));
                if spec.kind == SheetKind::Test && it.points != 1.0 {
                    h.push_str(&format!(
                        " <span class=\"pts\">({} pt)</span>",
                        fmt_number(lang, it.points, 2)
                    ));
                }
                if !it.choices.is_empty() {
                    h.push_str("<div class=\"choices\">");
                    for c in &it.choices {
                        h.push_str(&format!("<span>☐ {}</span>", esc(c)));
                    }
                    h.push_str("</div>");
                }
                if with_answers {
                    h.push_str(&format!(
                        " <span class=\"ans\">→ {}</span>",
                        esc(&it.answer)
                    ));
                }
                h.push_str("</li>");
            }
            h.push_str("</ol></section>");
        }
        if spec.kind != SheetKind::Exercises && !with_answers {
            h.push_str(&format!(
                "<div class=\"signature\"><div>{}</div><div>{}</div></div>",
                esc(&tr(lang, "gen.teacher_signature")),
                esc(&tr(lang, "gen.parent_signature"))
            ));
        }
    };
    body(&mut h, false);
    if answers {
        h.push_str("<div class=\"key\">");
        body(&mut h, true);
        h.push_str("</div>");
    }
    h.push_str(&format!(
        "<footer>{}</footer></body></html>",
        esc(&tr_args(
            lang,
            "gen.footer",
            &[("seed", spec.seed.to_string())]
        ))
    ));
    h
}

/// Rendu texte brut (copier-coller dans un traitement de texte, un mail…).
pub fn render_text(sheet: &Sheet, lang: Lang, answers: bool) -> String {
    let mut out = String::new();
    let title = if sheet.spec.title.trim().is_empty() {
        tr(lang, &sheet.spec.kind.key())
    } else {
        sheet.spec.title.clone()
    };
    out.push_str(&format!(
        "{title}\n{}\n\n",
        "=".repeat(title.chars().count())
    ));
    for (i, s) in sheet.sections.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", i + 1, s.instruction));
        for (j, it) in s.items.iter().enumerate() {
            out.push_str(&format!("   {}) {}", j + 1, it.prompt));
            if !it.choices.is_empty() {
                out.push_str(&format!("  [{}]", it.choices.join(" / ")));
            }
            if answers {
                out.push_str(&format!("   → {}", it.answer));
            }
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_all() -> SheetSpec {
        SheetSpec {
            kind: SheetKind::Test,
            title: "Interro".into(),
            seed: 1234,
            sections: ExerciseKind::ALL
                .iter()
                .flat_map(|k| {
                    Difficulty::ALL.iter().map(move |d| SectionSpec {
                        exercise: *k,
                        count: 8,
                        difficulty: *d,
                        points_each: 1.0,
                    })
                })
                .collect(),
            vocabulary: "huis = maison\nhond = chien\nkat = chat".into(),
            ..Default::default()
        }
    }

    #[test]
    fn same_seed_same_sheet() {
        let a = generate(&spec_all(), &[], Lang::Fr);
        let b = generate(&spec_all(), &[], Lang::Fr);
        assert_eq!(a, b);
    }

    #[test]
    fn answers_are_correct() {
        let mut spec = SheetSpec::default();
        for k in [
            ExerciseKind::Addition,
            ExerciseKind::Multiplication,
            ExerciseKind::Subtraction,
        ] {
            spec.sections = vec![SectionSpec {
                exercise: k,
                count: 50,
                difficulty: Difficulty::Hard,
                points_each: 1.0,
            }];
            for it in &generate(&spec, &[], Lang::Fr).sections[0].items {
                let parts: Vec<&str> = it.prompt.split(' ').collect();
                let (a, b): (i64, i64) = (parts[0].parse().unwrap(), parts[2].parse().unwrap());
                let expected = match parts[1] {
                    "+" => a + b,
                    "×" => a * b,
                    _ => a - b,
                };
                assert_eq!(it.answer, expected.to_string(), "{}", it.prompt);
                assert!(expected >= 0);
            }
        }
    }

    #[test]
    fn every_kind_renders() {
        let bank = vec![Question {
            id: "q".into(),
            subject: None,
            kind: QuestionKind::Mcq,
            prompt: "Capitale de la Belgique ?".into(),
            answer: "Bruxelles".into(),
            choices: vec!["Namur".into(), "Anvers".into()],
            points: 2.0,
            tags: vec![],
        }];
        for lang in Lang::ALL {
            let sheet = generate(&spec_all(), &bank, lang);
            for s in &sheet.sections {
                assert!(!s.items.is_empty(), "{:?} vide", s.exercise);
                assert!(
                    !s.instruction.starts_with("exercise_instr."),
                    "consigne manquante {:?} {:?}",
                    s.exercise,
                    lang
                );
            }
            let html = render_html(&sheet, lang, true);
            assert!(html.contains("<html") && html.contains("Bruxelles"));
            let mut adapted = sheet.clone();
            adapted.spec.adapted = true;
            assert!(render_html(&adapted, lang, false).contains("<body class=\"adapted\">"));
            assert!(!render_text(&sheet, lang, true).is_empty());
        }
    }

    #[test]
    fn vocabulary_parsing() {
        let v = parse_vocabulary("huis = maison\n\nhond;chien\nkat\tchat\nfiets - vélo");
        assert_eq!(v.len(), 4);
        assert_eq!(v[3], ("fiets".into(), "vélo".into()));
    }
}
