//! Scan : transforme le texte brut (OCR, Tesseract) d'une photo de fiche ou
//! d'interrogation papier en questions brouillons pour la banque de questions.
//!
//! Le texte d'OCR est bruité (lignes coupées, césures, caractères parasites,
//! puces lues « e » ou « » », « l » pour « 1 »…). Ce module est de la logique
//! pure : nettoyage ([`clean`]), découpage ([`split_questions`]) puis
//! classement ([`to_questions`]). Le professeur relit toujours le résultat.

use crate::model::{new_id, Question, QuestionKind};

/// Genre de repère de début de ligne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// « 1. », « 1) », « 1 - ».
    Num,
    /// « Q1 ».
    Q,
    /// « Exercice 2 », « Vraag 3 »…
    Word,
    /// « I. », « II. ».
    Roman,
    /// « a) », « A. », « (a) ».
    Letter,
    /// « • », « - », « e », « » ».
    Bullet,
    /// Case à cocher : ☐ □ ○ o [ ] ( ).
    Check,
}

impl Kind {
    /// Numérotation « forte » : début d'une nouvelle question.
    fn strong(self) -> bool {
        matches!(self, Kind::Num | Kind::Q | Kind::Word | Kind::Roman)
    }
}

#[derive(Clone, Debug)]
struct Marker {
    kind: Kind,
    rest: String,
    /// Case visiblement cochée.
    checked: bool,
    /// Titre de section (« Exercice 2 : Les verbes », « I. Grammaire »).
    heading: bool,
}

fn marker(kind: Kind, rest: &str, checked: bool, heading: bool) -> Marker {
    Marker {
        kind,
        rest: rest.trim().to_string(),
        checked,
        heading,
    }
}

/// `Some(true)` pour un glyphe de case cochée, `Some(false)` pour une case vide.
fn box_glyph(c: char) -> Option<bool> {
    match c {
        '☐' | '□' | '○' | '◯' | '◻' | '⬜' | '❏' | '❑' => Some(false),
        '☒' | '☑' | '✓' | '✔' | '✅' | '⊠' | '■' | '●' | '◉' | '⬛' => Some(true),
        _ => None,
    }
}

fn is_option_letter(c: char) -> bool {
    c.is_ascii_alphabetic() && matches!(c.to_ascii_lowercase(), 'a'..='h')
}

fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

/// Retire un séparateur (`.` `:` `)` `-`) puis les espaces.
fn strip_sep(s: &str) -> &str {
    let s = s.trim_start();
    s.strip_prefix(['.', ':', ')', '-', '–', '—'])
        .unwrap_or(s)
        .trim()
}

const WORDS: [(&str, bool); 9] = [
    ("exercice", false),
    ("oefening", false),
    ("aufgabe", false),
    ("exercise", false),
    ("opdracht", false),
    ("übung", false),
    ("question", true),
    ("vraag", true),
    ("frage", true),
];

/// Reconnaît le repère (numérotation, lettre, puce, case) au début d'une ligne.
fn parse_marker(line: &str) -> Option<Marker> {
    let l = line.trim();
    let first = l.chars().next()?;

    if let Some(checked) = box_glyph(first) {
        let rest = l[first.len_utf8()..].trim();
        return (!rest.is_empty()).then(|| marker(Kind::Check, rest, checked, false));
    }
    if first == '[' || first == '(' {
        let close = if first == '[' { ']' } else { ')' };
        if let Some(end) = l.find(close) {
            let inner = l[1..end].trim();
            let rest = l[end + 1..].trim();
            let state = match inner {
                "" => Some(false),
                "x" | "X" | "✓" | "✔" => Some(true),
                _ => None,
            };
            if !rest.is_empty() {
                if let Some(c) = state {
                    return Some(marker(Kind::Check, rest, c, false));
                }
                let mut it = inner.chars();
                if let (Some(c), None, '(') = (it.next(), it.next(), first) {
                    if is_option_letter(c) {
                        return Some(marker(Kind::Letter, rest, false, false));
                    }
                }
            }
        }
    }

    // « 1. » « 1) » « 1 - » (et « l) » / « | » lus à la place du « 1 »).
    let digits = l.bytes().take_while(u8::is_ascii_digit).count();
    let ocr_one = digits == 0 && (first == 'l' || first == '|');
    let n_len = if ocr_one { 1 } else { digits };
    if (1..=2).contains(&n_len) {
        let t = l[n_len..].trim_start();
        if let Some(c) = t.chars().next() {
            let rest = &t[c.len_utf8()..];
            let spaced = rest.is_empty() || rest.starts_with(char::is_whitespace);
            let alpha = rest
                .trim_start()
                .chars()
                .next()
                .is_some_and(char::is_alphabetic);
            match c {
                '.' | ')' if spaced || (!ocr_one && alpha) => {
                    return Some(marker(Kind::Num, rest, false, false));
                }
                ']' if !ocr_one && spaced => {
                    return Some(marker(Kind::Num, rest, false, false));
                }
                '-' | '–' | '—' if !ocr_one && alpha => {
                    return Some(marker(Kind::Num, rest, false, false));
                }
                _ => {}
            }
        }
    }

    // « Q1 »
    if first == 'Q' {
        let t = l[1..].trim_start();
        let n = t.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=2).contains(&n) && !t[n..].chars().next().is_some_and(char::is_alphanumeric) {
            return Some(marker(Kind::Q, strip_sep(&t[n..]), false, false));
        }
    }

    // « Exercice 2 », « Vraag 3 : … »
    let word: String = l.chars().take_while(|c| c.is_alphabetic()).collect();
    if let Some(&(_, is_question)) = WORDS.iter().find(|(w, _)| *w == word.to_lowercase()) {
        let t = l[word.len()..].trim_start();
        let n = t.bytes().take_while(u8::is_ascii_digit).count();
        let r = t
            .bytes()
            .take_while(|b| matches!(b, b'I' | b'V' | b'X'))
            .count();
        let n = if n > 0 { n } else { r };
        if (1..=4).contains(&n) && !t[n..].chars().next().is_some_and(char::is_alphanumeric) {
            let rest = strip_sep(&t[n..]);
            let heading =
                rest.is_empty() || (!is_question && word_count(rest) <= 4 && !rest.ends_with('?'));
            return Some(marker(Kind::Word, rest, false, heading));
        }
    }

    // « I. » « II. »
    let rl = l
        .bytes()
        .take_while(|b| matches!(b, b'I' | b'V' | b'X'))
        .count();
    if (1..=4).contains(&rl) {
        if let Some(rest) = l[rl..].strip_prefix(['.', ')']) {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                let rest = rest.trim();
                let heading = word_count(rest) <= 4 && !rest.ends_with('?');
                return Some(marker(Kind::Roman, rest, false, heading));
            }
        }
    }

    // « a) » « A. »
    if is_option_letter(first) {
        let after = &l[1..];
        let t = after.trim_start();
        let rest = if let Some(r) = t.strip_prefix([')', ']']) {
            Some(r)
        } else {
            after
                .strip_prefix('.')
                .filter(|r| r.starts_with(char::is_whitespace))
        };
        if let Some(r) = rest.filter(|r| !r.trim().is_empty()) {
            return Some(marker(Kind::Letter, r, false, false));
        }
    }

    // Puces et cases lues comme de simples lettres par l'OCR.
    let rest = &l[first.len_utf8()..];
    if rest.starts_with(char::is_whitespace) && !rest.trim().is_empty() {
        let alpha = rest
            .trim_start()
            .chars()
            .next()
            .is_some_and(char::is_alphabetic);
        match first {
            'x' | 'X' if alpha => return Some(marker(Kind::Check, rest, true, false)),
            'o' | 'O' | '©' | '°' => return Some(marker(Kind::Check, rest, false, false)),
            '•' | '·' | '▪' | '◦' | '‣' | '*' | '»' | '-' | '–' | '—' | 'e' => {
                return Some(marker(Kind::Bullet, rest, false, false));
            }
            _ => {}
        }
    }
    None
}

/// Ligne courte qui peut être une proposition de réponse.
fn option_like(rest: &str) -> bool {
    let r = rest.trim();
    !r.is_empty() && word_count(r) <= 8 && !r.ends_with('?')
}

fn is_option_line(line: &str) -> bool {
    parse_marker(line).is_some_and(|m| {
        matches!(m.kind, Kind::Letter | Kind::Bullet | Kind::Check) && option_like(&m.rest)
    })
}

/// Remplace les suites de points, soulignés ou « … » (poids ≥ 3) par `___`.
fn normalize_blanks(line: &str) -> String {
    fn flush(out: &mut String, run: &mut String, weight: &mut usize) {
        if *weight >= 3 {
            out.push_str("___");
        } else {
            out.push_str(run);
        }
        run.clear();
        *weight = 0;
    }
    let mut out = String::new();
    let mut run = String::new();
    let mut weight = 0;
    for c in line.chars() {
        match c {
            '.' | '_' => {
                run.push(c);
                weight += 1;
            }
            '…' => {
                run.push(c);
                weight += 3;
            }
            _ => {
                flush(&mut out, &mut run, &mut weight);
                out.push(c);
            }
        }
    }
    flush(&mut out, &mut run, &mut weight);
    out
}

/// Normalise le bruit d'OCR : fins de ligne, espaces, césures, lignes
/// coupées, lignes sans lettre ni chiffre, trous (`___`).
pub fn clean(text: &str) -> String {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{ad}', "");
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let l = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() {
            if lines.last().is_some_and(|p| !p.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        if !l.chars().any(char::is_alphanumeric) {
            continue;
        }
        let l = normalize_blanks(&l);
        lines.push(l.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        if let Some(prev) = out.last_mut() {
            if !prev.is_empty() && !l.is_empty() {
                let starts_lower = l.chars().next().is_some_and(char::is_lowercase);
                let hyphen = prev.ends_with('-')
                    && prev.chars().rev().nth(1).is_some_and(char::is_alphabetic)
                    && starts_lower;
                if hyphen {
                    prev.pop();
                    prev.push_str(&l);
                    continue;
                }
                let sentence_end = prev.ends_with(['.', '?', '!', ':', ';']);
                if starts_lower && !sentence_end && parse_marker(&l).is_none() {
                    prev.push(' ');
                    prev.push_str(&l);
                    continue;
                }
            }
        }
        out.push(l);
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n")
}

const HEADER_WORDS: [&str; 24] = [
    "nom",
    "prénom",
    "prenom",
    "date",
    "classe",
    "école",
    "professeur",
    "titulaire",
    "naam",
    "voornaam",
    "datum",
    "klas",
    "school",
    "leerkracht",
    "name",
    "vorname",
    "klasse",
    "schule",
    "lehrer",
    "class",
    "teacher",
    "note",
    "punten",
    "punkte",
];

const SCORE_WORDS: [&str; 12] = [
    "",
    "note",
    "punten",
    "punkte",
    "score",
    "points",
    "total",
    "totaal",
    "gesamt",
    "cote",
    "résultat",
    "ergebnis",
];

/// En-tête de fiche (nom, date, classe…), note « /20 » ou numéro de page.
fn is_header(line: &str) -> bool {
    let lower = line.trim().to_lowercase();
    for kw in HEADER_WORDS {
        if let Some(rest) = lower.strip_prefix(kw) {
            let rest = rest.trim_start();
            if rest.is_empty() || rest.starts_with(':') || rest.starts_with("___") {
                return true;
            }
        }
    }
    // « /20 », « 12/20 », « Total : ___ / 20 », « 2/4 »
    if let Some(pos) = lower.find(|c: char| c.is_ascii_digit() || c == '/' || c == '_') {
        let prefix = lower[..pos].trim().trim_end_matches(':').trim();
        let suffix = &lower[pos..];
        if SCORE_WORDS.contains(&prefix)
            && suffix.contains('/')
            && suffix.chars().any(|c| c.is_ascii_digit())
            && suffix
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '/' | '_' | ',' | '.' | ' '))
        {
            return true;
        }
    }
    // « Page 2 », « - 2 - », « 3 »
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    tokens.len() <= 3
        && tokens.iter().any(|t| t.chars().all(|c| c.is_ascii_digit()))
        && tokens.iter().all(|t| {
            (t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()))
                || matches!(
                    *t,
                    "-" | "–"
                        | "page"
                        | "pagina"
                        | "seite"
                        | "blz"
                        | "blz."
                        | "p."
                        | "pag."
                        | "sur"
                        | "van"
                        | "von"
                        | "of"
                )
        })
}

/// Découpe le texte en blocs de question (un par question, numérotation
/// retirée, propositions `a)`, `☐`… conservées avec leur repère).
///
/// Avec une numérotation (« 1. », « Q1 », « Exercice 2 », « I. »…), seule
/// celle-ci sépare les questions ; les lignes avant la première (titre) sont
/// ignorées. Sinon, les lignes vides, puces et lettres séparent les blocs.
pub fn split_questions(text: &str) -> Vec<String> {
    let cleaned = clean(text);
    let parsed: Vec<(&str, Option<Marker>)> = cleaned
        .lines()
        .filter(|l| l.is_empty() || !is_header(l))
        .map(|l| (l, parse_marker(l)))
        .collect();
    let strong = parsed
        .iter()
        .any(|(_, m)| m.as_ref().is_some_and(|m| m.kind.strong()));
    let mut blocks: Vec<Vec<String>> = Vec::new();

    if strong {
        // (lignes, consigne d'un titre de section)
        let mut cur: Option<(Vec<String>, bool)> = None;
        for (line, m) in parsed {
            if line.is_empty() {
                continue;
            }
            match m {
                Some(m) if m.kind.strong() => {
                    if let Some((lines, consigne)) = cur.take() {
                        // La consigne d'une section suivie de vraies questions n'en est pas une.
                        if !(consigne && !m.heading) {
                            blocks.push(lines);
                        }
                    }
                    cur = Some(if m.heading {
                        (Vec::new(), true)
                    } else if m.rest.is_empty() {
                        (Vec::new(), false)
                    } else {
                        (vec![m.rest], false)
                    });
                }
                _ => {
                    if let Some((lines, _)) = cur.as_mut() {
                        lines.push(line.to_string());
                    }
                }
            }
        }
        if let Some((lines, _)) = cur {
            blocks.push(lines);
        }
    } else {
        let mut cur: Vec<String> = Vec::new();
        for (line, m) in parsed {
            if line.is_empty() {
                blocks.push(std::mem::take(&mut cur));
                continue;
            }
            let has_stem = cur.first().is_some_and(|f| !is_option_line(f));
            match m {
                Some(m) if matches!(m.kind, Kind::Letter | Kind::Bullet) => {
                    if option_like(&m.rest) && has_stem {
                        cur.push(line.to_string());
                    } else {
                        blocks.push(std::mem::take(&mut cur));
                        cur.push(m.rest);
                    }
                }
                Some(m) if m.kind == Kind::Check => {
                    if !cur.is_empty() && !has_stem {
                        blocks.push(std::mem::take(&mut cur));
                    }
                    cur.push(line.to_string());
                }
                _ => {
                    // Une ligne ordinaire après des propositions ouvre une nouvelle question.
                    if cur.iter().skip(1).any(|l| is_option_line(l)) {
                        blocks.push(std::mem::take(&mut cur));
                    }
                    cur.push(line.to_string());
                }
            }
        }
        blocks.push(cur);
    }

    blocks
        .into_iter()
        .map(|b| b.join("\n"))
        .filter(|b| !b.trim().is_empty())
        .collect()
}

/// Retire une marque « cochée » au début ou à la fin d'une proposition.
fn strip_mark(text: &str) -> (String, bool) {
    let t = text.trim();
    if let Some(m) = parse_marker(t) {
        if m.kind == Kind::Check {
            return (m.rest, m.checked);
        }
    }
    for suffix in ["(x)", "(X)", "[x]", "[X]", "✓", "✔", "☒", "☑"] {
        if let Some(r) = t.strip_suffix(suffix) {
            if !r.trim().is_empty() {
                return (r.trim().to_string(), true);
            }
        }
    }
    (t.to_string(), false)
}

const TF_PHRASES: [&str; 14] = [
    "vrai ou faux",
    "vrai/faux",
    "v/f",
    "vrai - faux",
    "juist of fout",
    "juist/fout",
    "waar of onwaar",
    "waar/onwaar",
    "richtig oder falsch",
    "richtig/falsch",
    "true or false",
    "true/false",
    "right or wrong",
    "t/f",
];

const TF_WORDS: [&str; 10] = [
    "vrai", "faux", "juist", "fout", "waar", "onwaar", "richtig", "falsch", "true", "false",
];

fn classify(block: &str, subject: Option<&str>) -> Option<Question> {
    let mut stem: Vec<&str> = Vec::new();
    let mut opts: Vec<(String, bool)> = Vec::new();
    for (i, line) in block.lines().enumerate() {
        if i > 0 {
            if let Some(m) = parse_marker(line) {
                if matches!(m.kind, Kind::Letter | Kind::Bullet | Kind::Check)
                    && option_like(&m.rest)
                {
                    let (text, marked) = strip_mark(&m.rest);
                    opts.push((text, marked || m.checked));
                    continue;
                }
            }
        }
        stem.push(line);
    }
    let prompt = stem.join("\n").trim().to_string();
    if !prompt.chars().any(char::is_alphanumeric) {
        return None;
    }
    let answer_of = |opts: &[(String, bool)]| {
        opts.iter()
            .find(|(_, m)| *m)
            .map(|(t, _)| t.clone())
            .unwrap_or_default()
    };
    let lower = prompt.to_lowercase();
    let tf_options = opts.len() == 2
        && opts
            .iter()
            .all(|(t, _)| TF_WORDS.contains(&t.trim_end_matches('.').to_lowercase().as_str()));
    let (kind, answer, choices) = if tf_options || TF_PHRASES.iter().any(|p| lower.contains(p)) {
        let answer: String = answer_of(&opts)
            .chars()
            .filter(|c| c.is_alphabetic())
            .collect();
        let answer = if TF_WORDS.contains(&answer.to_lowercase().as_str()) {
            answer
        } else {
            String::new()
        };
        (QuestionKind::TrueFalse, answer, Vec::new())
    } else if opts.len() >= 2 {
        let answer = answer_of(&opts);
        let choices = opts.into_iter().map(|(t, _)| t).collect();
        (QuestionKind::Mcq, answer, choices)
    } else if prompt.contains("___") {
        (QuestionKind::FillBlank, String::new(), Vec::new())
    } else {
        (QuestionKind::Open, String::new(), Vec::new())
    };
    Some(Question {
        id: new_id(),
        subject: subject.map(str::to_string),
        kind,
        prompt,
        answer,
        choices,
        points: 1.0,
        tags: vec!["scan".into()],
    })
}

/// Texte d'OCR → questions brouillons (QCM, vrai/faux, texte à trous, question
/// ouverte). Les réponses restent vides sauf proposition visiblement cochée.
pub fn to_questions(text: &str, subject: Option<&str>) -> Vec<Question> {
    split_questions(text)
        .iter()
        .filter_map(|b| classify(b, subject))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(qs: &[Question]) -> Vec<QuestionKind> {
        qs.iter().map(|q| q.kind).collect()
    }

    #[test]
    fn clean_normalizes_noise() {
        let t = "Le  chat\r\n   dort...  \r\n\r\n\r\n___\r\nLe vide ……… ici\n";
        assert_eq!(clean(t), "Le chat dort___\n\nLe vide ___ ici");
        assert_eq!(clean(""), "");
        assert_eq!(clean("  \n ~~ \n"), "");
    }

    #[test]
    fn clean_joins_hyphenation_and_wrapped_lines() {
        assert_eq!(
            clean("Fais un exer-\ncice sur les fractions."),
            "Fais un exercice sur les fractions."
        );
        assert_eq!(
            clean("Quelle est la capitale\nde la Belgique ?\nPourquoi\nPas de jonction"),
            "Quelle est la capitale de la Belgique ?\nPourquoi\nPas de jonction"
        );
        // Une proposition « b) » ne se rattache pas à la ligne précédente.
        assert_eq!(clean("a) Paris\nb) Londres"), "a) Paris\nb) Londres");
        // Idempotent.
        let c = clean("Le chat ....... sur\nle tapis.");
        assert_eq!(clean(&c), c);
    }

    #[test]
    fn numbering_styles() {
        let t = "1. Premier\n2) Deuxième\n3 - Troisième\nQ4 Quatrième\nQuestion 5 : Cinquième ?\nl) Sixième";
        let b = split_questions(t);
        assert_eq!(
            b,
            vec![
                "Premier",
                "Deuxième",
                "Troisième",
                "Quatrième",
                "Cinquième ?",
                "Sixième"
            ]
        );
        // Les nombres décimaux ne sont pas des numéros.
        assert_eq!(
            split_questions("1. Calcule\n3.5 + 2 = ?"),
            vec!["Calcule\n3.5 + 2 = ?"]
        );
    }

    #[test]
    fn section_headings_are_dropped() {
        let t = "Interrogation d'histoire\nExercice 1\nComplète les phrases.\n1. Le roi ___ en 1830.\n2. Qui a régné ?\nI. Grammaire\nII. Explique pourquoi la guerre a éclaté en Europe.";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 3);
        assert_eq!(qs[0].kind, QuestionKind::FillBlank);
        assert_eq!(qs[0].prompt, "Le roi ___ en 1830.");
        assert_eq!(
            qs[2].prompt,
            "Explique pourquoi la guerre a éclaté en Europe."
        );
    }

    #[test]
    fn french_exam_with_mcq_header_and_truefalse() {
        let t = "Nom : ____________  Prénom : ........\nDate : ../../....   Classe : 6B\nContrôle de géographie        /20\n\n1. Quelle est la capitale de la Bel-\ngique ?\na) Bruxelles\nb) Paris\nc) Liège\nd) Anvers\n\n2) Complète : la Meuse traverse ......... .\n3 - Vrai ou faux : la Meuse traverse Namur.\n4. Explique pourquoi l'eau de mer est salée.\nPage 2\n";
        let qs = to_questions(t, Some("geographie"));
        assert_eq!(
            kinds(&qs),
            vec![
                QuestionKind::Mcq,
                QuestionKind::FillBlank,
                QuestionKind::TrueFalse,
                QuestionKind::Open
            ]
        );
        assert_eq!(qs[0].prompt, "Quelle est la capitale de la Belgique ?");
        assert_eq!(qs[0].choices, vec!["Bruxelles", "Paris", "Liège", "Anvers"]);
        assert_eq!(qs[0].answer, "");
        assert_eq!(qs[0].subject.as_deref(), Some("geographie"));
        assert_eq!(qs[0].points, 1.0);
        assert_eq!(qs[0].tags, vec!["scan".to_string()]);
        assert!(qs[1].prompt.contains("___"));
        assert!(qs[3].prompt.ends_with("salée."));
        assert!(!qs.iter().any(|q| q.prompt.contains("Page")));
    }

    #[test]
    fn mcq_marked_answer_variants() {
        let t = "1. Capitale de la France ?\na) Rome\nb) (x) Paris\nc) Madrid\n2. Plus grand océan ?\n☐ Atlantique\n☒ Pacifique\n☐ Indien\n3. Combien de côtés a un triangle ?\n[ ] deux\n[x] trois\n[ ] quatre\n4. Couleur du ciel ?\nA. Bleu ✓\nB. Rouge";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 4);
        assert!(qs.iter().all(|q| q.kind == QuestionKind::Mcq));
        assert_eq!(qs[0].answer, "Paris");
        assert_eq!(qs[0].choices, vec!["Rome", "Paris", "Madrid"]);
        assert_eq!(qs[1].answer, "Pacifique");
        assert_eq!(qs[2].answer, "trois");
        assert_eq!(qs[3].answer, "Bleu");
        assert_eq!(qs[3].choices, vec!["Bleu", "Rouge"]);
    }

    #[test]
    fn ocr_checkbox_and_bullet_glyphs() {
        let t = "1. Quel animal vole ?\no chat\no oiseau\no poisson\n2. Quel fruit est jaune ?\n» pomme\n» banane";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[0].choices, vec!["chat", "oiseau", "poisson"]);
        assert_eq!(qs[1].kind, QuestionKind::Mcq);
        assert_eq!(qs[1].choices, vec!["pomme", "banane"]);
    }

    #[test]
    fn dutch_sample() {
        let t = "Naam: ..........\nDatum: ........ Klas: 5A\nOefening 1\n1. Wat is de hoofdstad van België?\n☐ Brussel\n☒ Parijs\n☐ Luik\nVraag 2: Juist of fout? De Maas stroomt door Namen.\nVraag 3. De hond ........ in de tuin.\n4. Leg uit waarom het regent.\n12 / 20";
        let qs = to_questions(t, Some("nl"));
        assert_eq!(
            kinds(&qs),
            vec![
                QuestionKind::Mcq,
                QuestionKind::TrueFalse,
                QuestionKind::FillBlank,
                QuestionKind::Open
            ]
        );
        assert_eq!(qs[0].answer, "Parijs");
        assert_eq!(qs[1].prompt, "Juist of fout? De Maas stroomt door Namen.");
        assert_eq!(qs[2].prompt, "De hond ___ in de tuin.");
    }

    #[test]
    fn german_sample() {
        let t = "Name: ______ Vorname: ______\nKlasse 6\nAufgabe 1\nFrage 1: Richtig oder falsch? Berlin ist die Hauptstadt.\no richtig\no falsch\nFrage 2: Wie heißt die Hauptstadt von Öster-\nreich?\nFrage 3: Ergänze: Ich ____ gern Eis.\nSeite 3";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 3);
        assert_eq!(qs[0].kind, QuestionKind::TrueFalse);
        assert!(qs[0].choices.is_empty());
        assert_eq!(qs[1].kind, QuestionKind::Open);
        assert_eq!(qs[1].prompt, "Wie heißt die Hauptstadt von Österreich?");
        assert_eq!(qs[2].kind, QuestionKind::FillBlank);
        assert_eq!(qs[2].prompt, "Ergänze: Ich ___ gern Eis.");
    }

    #[test]
    fn english_sample_with_q_numbers() {
        let t = "Name:\nClass:\nQ1 What is the capital of England?\nA. Paris\nB. London\nC. Berlin\nQ2 True or false: The sun is a star.\n(x) True\n( ) False\nQ3 The cat sat on the ____ .\nExercise 4\nWrite two sentences about your holidays.";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 4);
        assert_eq!(qs[0].kind, QuestionKind::Mcq);
        assert_eq!(qs[0].choices.len(), 3);
        assert_eq!(qs[1].kind, QuestionKind::TrueFalse);
        assert_eq!(qs[1].answer, "True");
        assert_eq!(qs[2].kind, QuestionKind::FillBlank);
        assert_eq!(qs[3].kind, QuestionKind::Open);
        assert_eq!(qs[3].prompt, "Write two sentences about your holidays.");
    }

    #[test]
    fn truefalse_by_options_only() {
        let t = "1. La Terre est plate.\n☐ Vrai\n☒ Faux";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 1);
        assert_eq!(qs[0].kind, QuestionKind::TrueFalse);
        assert_eq!(qs[0].answer, "Faux");
        assert_eq!(qs[0].prompt, "La Terre est plate.");
    }

    #[test]
    fn long_lettered_sub_questions_stay_in_prompt() {
        let t = "1. Observe la carte.\na) Écris le nom du plus grand fleuve que tu vois ici sur la carte.\nb) Colorie les montagnes en brun sur la carte ci-dessous, avec soin.\n2. Fin ?";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[0].kind, QuestionKind::Open);
        assert!(qs[0].prompt.contains("a) Écris"));
        assert!(qs[0].prompt.contains("b) Colorie"));
    }

    #[test]
    fn no_numbering_falls_back_to_blank_lines() {
        let t = "Quelle est la capitale de la France ?\n\nLe chat ____ sur le tapis.\n\nExplique la photosynthèse.";
        let qs = to_questions(t, None);
        assert_eq!(
            kinds(&qs),
            vec![
                QuestionKind::Open,
                QuestionKind::FillBlank,
                QuestionKind::Open
            ]
        );
    }

    #[test]
    fn bullets_without_numbering() {
        let t = "• Quel est le plus long fleuve de Belgique ?\n• Combien de provinces compte la Wallonie ?\n- Quel pays borde la Belgique au nord ?";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 3);
        assert_eq!(qs[0].prompt, "Quel est le plus long fleuve de Belgique ?");

        let t = "Quelle est la capitale ?\n- Paris\n- Bruxelles\n- Rome\n\nQuelle couleur ?\n- rouge\n- bleu";
        let qs = to_questions(t, None);
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[0].choices, vec!["Paris", "Bruxelles", "Rome"]);
    }

    #[test]
    fn roman_numbers_split() {
        let t = "I. Quel est le but de ce texte, selon toi ?\nII. Que ressent le héros à la fin de l'histoire ?";
        assert_eq!(split_questions(t).len(), 2);
    }

    #[test]
    fn empty_or_noise_input() {
        assert!(to_questions("", None).is_empty());
        assert!(to_questions("  \n\n ", None).is_empty());
        assert!(to_questions("Nom :\nPrénom :\nDate :\n/20\n3", None).is_empty());
        assert!(split_questions("-----\n~~~").is_empty());
    }

    #[test]
    fn unique_ids() {
        let qs = to_questions("1. A ?\n2. B ?", None);
        assert_eq!(qs.len(), 2);
        assert_ne!(qs[0].id, qs[1].id);
    }
}
