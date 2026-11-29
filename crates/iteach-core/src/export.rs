//! Import / export CSV, au format attendu par Excel et LibreOffice en
//! Belgique (séparateur `;`, virgule décimale, BOM UTF-8).

use crate::i18n::{fmt_number, tr, Lang};
use crate::model::{Data, GradeValue};
use crate::stats::{self, Filter};

fn cell(s: &str) -> String {
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Tableau des points d'une classe : une ligne par élève, une colonne par
/// évaluation, puis la moyenne.
pub fn grades_csv(data: &Data, class_id: &str, filter: &Filter, lang: Lang) -> String {
    let evals: Vec<_> = data
        .evaluations_of(class_id)
        .into_iter()
        .filter(|e| filter.accepts(e))
        .collect();
    let mut out = String::from("\u{feff}");
    let mut header = vec![
        tr(lang, "student.last_name"),
        tr(lang, "student.first_name"),
    ];
    for e in &evals {
        header.push(format!(
            "{} ({}) /{}",
            e.title,
            e.date.format("%d/%m/%Y"),
            fmt_number(lang, e.max, 2)
        ));
    }
    header.push(format!("{} (%)", tr(lang, "stats.average")));
    out.push_str(&header.iter().map(|h| cell(h)).collect::<Vec<_>>().join(";"));
    out.push_str("\r\n");
    for s in data.students_of(class_id) {
        let mut row = vec![cell(&s.last_name), cell(&s.first_name)];
        for e in &evals {
            row.push(match data.grade(&e.id, &s.id).map(|g| g.value) {
                Some(GradeValue::Score(v)) => fmt_number(lang, v, 2),
                Some(GradeValue::Absent) => tr(lang, "grade.absent_short"),
                Some(GradeValue::Excused) => tr(lang, "grade.excused_short"),
                None => String::new(),
            });
        }
        row.push(
            stats::student_average(data, &s.id, filter)
                .map(|a| fmt_number(lang, a * 100.0, 1))
                .unwrap_or_default(),
        );
        out.push_str(&row.join(";"));
        out.push_str("\r\n");
    }
    out
}

/// Liste d'élèves collée depuis un tableur ou un fichier CSV.
/// Accepte « NOM;Prénom », « NOM, Prénom », tabulations, ou « Prénom NOM ».
/// Une ligne d'en-tête éventuelle est ignorée.
pub fn parse_students(text: &str) -> Vec<(String, String)> {
    let header_words = [
        "nom", "naam", "name", "last", "prénom", "voornaam", "vorname", "first",
    ];
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .enumerate()
        .filter(|(i, l)| {
            let low = l.to_lowercase();
            !(*i == 0 && header_words.iter().any(|w| low.starts_with(w)))
        })
        .filter_map(|(_, l)| {
            let parts: Vec<&str> = l
                .split([';', '\t', ','])
                .map(|p| p.trim().trim_matches('"').trim())
                .filter(|p| !p.is_empty())
                .collect();
            match parts.as_slice() {
                [last, first, ..] => Some((last.to_string(), first.to_string())),
                [single] => {
                    // « Prénom NOM » : les mots en majuscules forment le nom.
                    let words: Vec<&str> = single.split_whitespace().collect();
                    if words.len() < 2 {
                        return Some((single.to_string(), String::new()));
                    }
                    let upper: Vec<&str> = words
                        .iter()
                        .copied()
                        .filter(|w| w.chars().any(char::is_alphabetic) && w.to_uppercase() == *w)
                        .collect();
                    if !upper.is_empty() && upper.len() < words.len() {
                        let first: Vec<&str> = words
                            .iter()
                            .copied()
                            .filter(|w| !upper.contains(w))
                            .collect();
                        Some((upper.join(" "), first.join(" ")))
                    } else {
                        Some((words[1..].join(" "), words[0].to_string()))
                    }
                }
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_various_lists() {
        let v = parse_students("Nom;Prénom\nDUBOIS;Lucas\nPeeters, Emma\nJanssens\tNoah\nLouise LAMBERT\nArthur Maes\n");
        assert_eq!(
            v,
            vec![
                ("DUBOIS".into(), "Lucas".into()),
                ("Peeters".into(), "Emma".into()),
                ("Janssens".into(), "Noah".into()),
                ("LAMBERT".into(), "Louise".into()),
                ("Maes".into(), "Arthur".into()),
            ]
        );
    }

    #[test]
    fn csv_export() {
        let d = crate::demo::demo_data(Lang::Fr);
        let class = &d.classes[0];
        let csv = grades_csv(&d, &class.id, &Filter::default(), Lang::Fr);
        assert!(csv.starts_with('\u{feff}'));
        assert_eq!(csv.lines().count(), d.students_of(&class.id).len() + 1);
        assert!(csv.contains(';'));
    }
}
