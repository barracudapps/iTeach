//! Communication avec les familles : modèles de messages (convocation,
//! absence, devoir non remis, félicitations, sortie scolaire…) avec champs
//! à compléter (`{student}`, `{class}`, `{date}`…), dans la langue de la
//! famille, envoi par e-mail (mailto) ou copie, et trace dans le journal des
//! contacts.
//!
//! Vie privée : les messages contiennent des données d'élèves. Ils ne sont
//! jamais envoyés par iTeach lui-même : affichés localement, copiés ou remis
//! au client de messagerie du système via `mailto:`.

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::attendance;
use crate::i18n::Lang;
use crate::journal;
use crate::model::{new_id, ContactChannel, Data, EventKind, Id, ParentContact};

/// Valeur affichée quand un champ n'a pas pu être rempli.
pub const MISSING: &str = "[…]";

/// Un modèle de message personnalisé par l'enseignant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub subject: String,
    pub body: String,
}

impl Template {
    pub fn is_builtin(&self) -> bool {
        self.id.starts_with("builtin:")
    }

    /// Copie personnalisable (nouvel identifiant).
    pub fn duplicate(&self) -> Template {
        Template {
            id: new_id(),
            ..self.clone()
        }
    }
}

/// Champs disponibles : (jeton sans accolades, clé i18n du libellé).
pub fn placeholders() -> &'static [(&'static str, &'static str)] {
    &[
        ("student", "messages.ph.student"),
        ("first_name", "messages.ph.first_name"),
        ("class", "messages.ph.class"),
        ("school", "messages.ph.school"),
        ("teacher", "messages.ph.teacher"),
        ("date", "messages.ph.date"),
        ("subject", "messages.ph.subject"),
        ("absences", "messages.ph.absences"),
        ("homework", "messages.ph.homework"),
        ("event", "messages.ph.event"),
    ]
}

/// Valeurs de remplacement des champs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub lang: Lang,
    pub student: String,
    pub first_name: String,
    pub class: String,
    pub school: String,
    pub teacher: String,
    pub date: String,
    pub subject: String,
    pub absences: String,
    pub homework: String,
    pub event: String,
}

fn fmt_date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

impl Context {
    /// Remplit le contexte depuis les données d'un élève.
    pub fn for_student(data: &Data, student_id: &str, lang: Lang, today: NaiveDate) -> Context {
        let mut c = Context {
            lang,
            date: fmt_date(today),
            teacher: data.profile.display_name.clone(),
            ..Context::default()
        };
        let Some(s) = data.student(student_id) else {
            return c;
        };
        c.student = format!("{} {}", s.first_name, s.last_name);
        c.first_name = s.first_name.clone();
        c.absences = attendance::year_counters(data, student_id, today)
            .unjustified
            .to_string();
        if let Some(class) = data.class(&s.class_id) {
            c.class = class.name.clone();
            if let Some(school) = class.school_id.as_deref().and_then(|i| data.school(i)) {
                c.school = school.name.clone();
            }
            c.homework = journal::homework_due(data, today, 14)
                .into_iter()
                .filter(|h| h.class_id == class.id)
                .flat_map(|h| h.items.into_iter())
                .map(|e| match e.due {
                    Some(d) => format!("{} ({})", e.homework.trim(), fmt_date(d)),
                    None => e.homework.trim().to_string(),
                })
                .collect::<Vec<_>>()
                .join(" ; ");
            if let Some(ev) = data
                .events
                .iter()
                .filter(|e| {
                    e.kind == EventKind::Outing
                        && e.class_ids.contains(&class.id)
                        && e.start.date() >= today
                })
                .min_by_key(|e| e.start)
            {
                c.event = format!("{} ({})", ev.title, fmt_date(ev.start.date()));
            }
            if let Some(sub) = class.subjects.first() {
                c.subject = data.subject_name(sub, lang);
            }
        }
        c
    }

    fn value(&self, key: &str) -> Option<&str> {
        Some(match key {
            "student" => &self.student,
            "first_name" => &self.first_name,
            "class" => &self.class,
            "school" => &self.school,
            "teacher" => &self.teacher,
            "date" => &self.date,
            "subject" => &self.subject,
            "absences" => &self.absences,
            "homework" => &self.homework,
            "event" => &self.event,
            _ => return None,
        })
    }
}

/// Remplace les `{champs}` ; un champ connu mais vide devient `[…]`, un jeton
/// inconnu reste tel quel.
pub fn fill(text: &str, ctx: &Context) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(j)
                if after[..j]
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_') =>
            {
                match ctx.value(&after[..j]) {
                    Some(v) if !v.trim().is_empty() => out.push_str(v),
                    Some(_) => out.push_str(MISSING),
                    None => {
                        out.push('{');
                        out.push_str(&after[..=j]);
                    }
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Objet et corps rendus.
pub fn render(template: &Template, ctx: &Context) -> (String, String) {
    (fill(&template.subject, ctx), fill(&template.body, ctx))
}

fn greeting(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Madame, Monsieur,",
        Lang::Nl => "Beste ouder(s),",
        Lang::De => "Sehr geehrte Eltern,",
        Lang::En => "Dear parent(s),",
    }
}

fn closing(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Je vous prie d'agréer, Madame, Monsieur, mes salutations distinguées.",
        Lang::Nl => "Met vriendelijke groeten,",
        Lang::De => "Mit freundlichen Grüßen",
        Lang::En => "Kind regards,",
    }
}

/// (id, [(titre, objet, corps)] pour FR, NL, DE, EN).
type Row = (
    &'static str,
    [(&'static str, &'static str, &'static str); 4],
);

const ROWS: &[Row] = &[
    ("meeting", [
        ("Convocation à un entretien", "Entretien concernant {student}",
         "Je souhaiterais vous rencontrer au sujet de {student} ({class}). Pourriez-vous me faire savoir quand vous seriez disponible ? Je vous propose le {date} ou toute autre date qui vous conviendrait."),
        ("Uitnodiging voor een gesprek", "Gesprek over {student}",
         "Graag zou ik u spreken over {student} ({class}). Laat me gerust weten wanneer het u past. Ik stel {date} voor, of een andere datum die u beter uitkomt."),
        ("Einladung zu einem Gespräch", "Gespräch über {student}",
         "Ich würde gerne mit Ihnen über {student} ({class}) sprechen. Bitte teilen Sie mir mit, wann es Ihnen passt. Ich schlage den {date} vor oder einen anderen Termin nach Ihrer Wahl."),
        ("Meeting invitation", "Meeting about {student}",
         "I would like to meet you to talk about {student} ({class}). Could you let me know when you are available? I suggest {date}, or any other date that suits you."),
    ]),
    ("absence", [
        ("Absences", "Absences de {student}",
         "Je me permets de vous contacter au sujet des absences de {student} ({class}) : {absences} demi-jour(s) d'absence injustifiée à ce jour. Je vous remercie de bien vouloir me faire parvenir un justificatif ou de me contacter."),
        ("Afwezigheden", "Afwezigheden van {student}",
         "Ik neem contact op over de afwezigheden van {student} ({class}): tot nu toe {absences} halve dag(en) onwettig afwezig. Mag ik u vragen een attest te bezorgen of contact met mij op te nemen?"),
        ("Fehlzeiten", "Fehlzeiten von {student}",
         "Ich melde mich wegen der Fehlzeiten von {student} ({class}): bisher {absences} unentschuldigte halbe Tage. Bitte reichen Sie eine Entschuldigung nach oder nehmen Sie Kontakt mit mir auf."),
        ("Absences", "Absences of {student}",
         "I am writing about the absences of {student} ({class}): {absences} unjustified half-day(s) so far. Please send a justification or get in touch with me."),
    ]),
    ("homework_missing", [
        ("Devoir non remis", "Devoir de {student}",
         "{first_name} n'a pas remis le travail demandé ({subject}). Travaux à rendre : {homework}. Je vous remercie de bien vouloir y veiller."),
        ("Huiswerk niet afgegeven", "Huiswerk van {student}",
         "{first_name} heeft het gevraagde werk niet afgegeven ({subject}). Te maken taken: {homework}. Mag ik u vragen hierop toe te zien?"),
        ("Hausaufgabe fehlt", "Hausaufgabe von {student}",
         "{first_name} hat die verlangte Arbeit nicht abgegeben ({subject}). Zu erledigen: {homework}. Ich bitte Sie, darauf zu achten."),
        ("Missing homework", "Homework of {student}",
         "{first_name} has not handed in the requested work ({subject}). Work due: {homework}. Thank you for your support."),
    ]),
    ("congrats", [
        ("Félicitations", "Félicitations pour {student}",
         "J'ai le plaisir de vous informer que {first_name} fait du très bon travail en classe ({class}). Je tenais à l'en féliciter et à vous en faire part."),
        ("Felicitaties", "Felicitaties voor {student}",
         "Met plezier laat ik u weten dat {first_name} heel goed werk levert in de klas ({class}). Ik wilde hem/haar daarmee feliciteren en u dit meedelen."),
        ("Glückwunsch", "Glückwunsch für {student}",
         "Es freut mich, Ihnen mitzuteilen, dass {first_name} im Unterricht ({class}) sehr gute Arbeit leistet. Ich wollte dies lobend erwähnen."),
        ("Congratulations", "Congratulations to {student}",
         "I am delighted to let you know that {first_name} is doing very well in class ({class}). I wanted to congratulate and share this with you."),
    ]),
    ("outing", [
        ("Sortie scolaire", "Sortie scolaire : {event}",
         "Nous organisons la sortie suivante : {event}. Je vous remercie de compléter l'autorisation pour {student} ({class}) et de la remettre avant le {date}."),
        ("Schooluitstap", "Schooluitstap: {event}",
         "We organiseren volgende uitstap: {event}. Gelieve de toestemming voor {student} ({class}) in te vullen en terug te bezorgen vóór {date}."),
        ("Schulausflug", "Schulausflug: {event}",
         "Wir organisieren folgenden Ausflug: {event}. Bitte füllen Sie die Einverständniserklärung für {student} ({class}) aus und geben Sie sie bis zum {date} zurück."),
        ("School outing", "School outing: {event}",
         "We are organising the following outing: {event}. Please complete the permission slip for {student} ({class}) and return it by {date}."),
    ]),
    ("behaviour", [
        ("Comportement", "Comportement de {student}",
         "Je souhaite vous faire part de difficultés de comportement rencontrées avec {student} ({class}). Je pense qu'un échange nous permettrait de trouver ensemble des pistes. N'hésitez pas à me contacter."),
        ("Gedrag", "Gedrag van {student}",
         "Ik wil u graag op de hoogte brengen van gedragsproblemen met {student} ({class}). Een gesprek lijkt me nuttig om samen oplossingen te zoeken. Neem gerust contact met mij op."),
        ("Verhalten", "Verhalten von {student}",
         "Ich möchte Sie über Verhaltensprobleme mit {student} ({class}) informieren. Ein Gespräch würde helfen, gemeinsam Lösungen zu finden. Bitte nehmen Sie Kontakt mit mir auf."),
        ("Behaviour", "Behaviour of {student}",
         "I would like to share some behavioural difficulties with {student} ({class}). A conversation would help us find solutions together. Please feel free to contact me."),
    ]),
    ("material", [
        ("Matériel manquant", "Matériel de {student}",
         "{first_name} n'avait pas son matériel pour le cours ({subject}). Je vous remercie de bien vouloir veiller à ce qu'il/elle l'ait lors des prochains cours."),
        ("Ontbrekend materiaal", "Materiaal van {student}",
         "{first_name} had het materiaal voor de les ({subject}) niet bij. Mag ik u vragen erop toe te zien dat dit de volgende lessen wel in orde is?"),
        ("Fehlendes Material", "Material von {student}",
         "{first_name} hatte das Material für den Unterricht ({subject}) nicht dabei. Bitte achten Sie darauf, dass es in den nächsten Stunden vorhanden ist."),
        ("Missing equipment", "Equipment of {student}",
         "{first_name} did not have the required equipment for the lesson ({subject}). Please make sure it is available in the next lessons."),
    ]),
    ("report_card", [
        ("Bulletin", "Bulletin de {student}",
         "Le bulletin de {student} ({class}) est disponible. Je reste à votre disposition pour en discuter, notamment lors de la réunion de parents du {date}."),
        ("Rapport", "Rapport van {student}",
         "Het rapport van {student} ({class}) is beschikbaar. Ik blijf beschikbaar om het te bespreken, onder meer tijdens het oudercontact op {date}."),
        ("Zeugnis", "Zeugnis von {student}",
         "Das Zeugnis von {student} ({class}) liegt vor. Ich stehe Ihnen gerne für ein Gespräch zur Verfügung, u. a. beim Elternabend am {date}."),
        ("Report card", "Report card of {student}",
         "The report card of {student} ({class}) is available. I am happy to discuss it, for instance at the parents' meeting on {date}."),
    ]),
];

fn lang_index(lang: Lang) -> usize {
    match lang {
        Lang::Fr => 0,
        Lang::Nl => 1,
        Lang::De => 2,
        Lang::En => 3,
    }
}

/// Modèles intégrés dans la langue demandée (identifiants stables).
pub fn builtin(lang: Lang) -> Vec<Template> {
    let i = lang_index(lang);
    ROWS.iter()
        .map(|(id, texts)| {
            let (title, subject, core) = texts[i];
            Template {
                id: format!("builtin:{id}"),
                title: title.into(),
                subject: subject.into(),
                body: format!(
                    "{}\n\n{}\n\n{}\n{{teacher}}",
                    greeting(lang),
                    core,
                    closing(lang)
                ),
            }
        })
        .collect()
}

/// Modèles intégrés puis personnalisés.
pub fn all_templates(data: &Data, lang: Lang) -> Vec<Template> {
    let mut v = builtin(lang);
    v.extend(data.message_templates.iter().cloned());
    v
}

/// Lien `mailto:` (RFC 6068 : pourcent-encodage UTF-8, sauts de ligne CRLF).
pub fn mailto_link(to: &str, subject: &str, body: &str) -> String {
    fn enc(s: &str, keep: &[u8]) -> String {
        let mut out = String::new();
        for b in s.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || keep.contains(&b) {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    }
    let crlf = |s: &str| {
        s.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\r\n")
    };
    format!(
        "mailto:{}?subject={}&body={}",
        enc(to.trim(), b"@,"),
        enc(&crlf(subject), b""),
        enc(&crlf(body), b"")
    )
}

/// Note l'envoi dans le journal des contacts (résumé, pas le message complet).
pub fn log_contact(
    data: &mut Data,
    student_id: &str,
    template_title: &str,
    lang: Lang,
    now: NaiveDateTime,
) -> Id {
    let summary = match lang {
        Lang::Fr => format!("Message aux parents : {template_title}"),
        Lang::Nl => format!("Bericht aan de ouders: {template_title}"),
        Lang::De => format!("Nachricht an die Eltern: {template_title}"),
        Lang::En => format!("Message to parents: {template_title}"),
    };
    let id = new_id();
    data.contacts.push(ParentContact {
        id: id.clone(),
        student_id: student_id.to_string(),
        at: now,
        channel: ContactChannel::Email,
        summary,
        follow_up: String::new(),
    });
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_complete_in_all_languages() {
        for lang in Lang::ALL {
            let b = builtin(lang);
            assert_eq!(b.len(), 8);
            assert!(b.iter().all(|t| t.is_builtin() && !t.body.is_empty()));
            assert!(b[0].body.starts_with(greeting(lang)));
        }
        assert_eq!(builtin(Lang::Fr)[0].id, "builtin:meeting");
    }

    #[test]
    fn builtin_tokens_are_all_known() {
        for lang in Lang::ALL {
            for t in builtin(lang) {
                let ctx = Context::default();
                let out = fill(&format!("{} {}", t.subject, t.body), &ctx);
                assert!(!out.contains('{'), "{}: {out}", t.id);
            }
        }
    }

    #[test]
    fn fill_known_empty_unknown() {
        let ctx = Context {
            student: "Léa Martin".into(),
            ..Context::default()
        };
        assert_eq!(
            fill("{student} / {class} / {zzz} / {", &ctx),
            "Léa Martin / […] / {zzz} / {"
        );
    }

    #[test]
    fn render_from_data() {
        let mut data = Data::default();
        data.profile.display_name = "Mme Dupont".into();
        data.classes.push(crate::model::Class {
            id: "c1".into(),
            name: "3A".into(),
            school_id: None,
            group: "secondaire".into(),
            year: String::new(),
            subjects: vec![],
            color: "#000".into(),
        });
        data.students.push(crate::model::Student {
            id: "s1".into(),
            class_id: "c1".into(),
            last_name: "Martin".into(),
            first_name: "Léa".into(),
            notes: String::new(),
            accommodations: String::new(),
            needs: vec![],
        });
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let ctx = Context::for_student(&data, "s1", Lang::Fr, today);
        let t = &builtin(Lang::Fr)[1];
        let (subj, body) = render(t, &ctx);
        assert_eq!(subj, "Absences de Léa Martin");
        assert!(body.contains("3A"));
        assert!(body.ends_with("Mme Dupont"));
        let (_, out) = render(&builtin(Lang::Fr)[4], &ctx);
        assert!(out.contains(MISSING)); // pas de sortie planifiée
    }

    #[test]
    fn mailto_encoding() {
        let l = mailto_link("a@b.be", "Allô é", "Ligne1\nLigne2 & co");
        assert_eq!(
            l,
            "mailto:a@b.be?subject=All%C3%B4%20%C3%A9&body=Ligne1%0D%0ALigne2%20%26%20co"
        );
    }

    #[test]
    fn log_adds_summary_only() {
        let mut data = Data::default();
        let now = NaiveDate::from_ymd_opt(2026, 11, 29)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        log_contact(&mut data, "s1", "Absences", Lang::Fr, now);
        assert_eq!(data.contacts.len(), 1);
        assert_eq!(data.contacts[0].channel, ContactChannel::Email);
        assert!(data.contacts[0].summary.contains("Absences"));
    }
}
