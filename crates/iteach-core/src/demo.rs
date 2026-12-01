//! Jeu de données de démonstration (fictif) : utile pour découvrir
//! l'application, pour les tests et pour les captures d'écran du README.

use crate::catalog::catalog;
use crate::i18n::Lang;
use crate::model::*;
use crate::rng::Rng;
use chrono::{NaiveDate, NaiveTime};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).expect("date valide")
}
fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).expect("heure valide")
}

fn pick(lang: Lang, fr: &str, nl: &str, de: &str, en: &str) -> String {
    match lang {
        Lang::Fr => fr,
        Lang::Nl => nl,
        Lang::De => de,
        Lang::En => en,
    }
    .to_string()
}

/// Données fictives : un·e enseignant·e qui preste dans deux implantations
/// (Namur et Gembloux), une classe de primaire et une de secondaire.
pub fn demo_data(lang: Lang) -> Data {
    let mut data = Data::default();
    let mut rng = Rng::new(2026);
    data.profile = Profile {
        display_name: pick(
            lang,
            "Mme Claire Lambert",
            "Mevr. Claire Lambert",
            "Frau Claire Lambert",
            "Ms Claire Lambert",
        ),
        lang,
        groups: vec!["primaire".into(), "secondaire".into()],
        subjects: vec![
            "mathematiques".into(),
            "francais".into(),
            "eveil_sciences".into(),
            "sciences".into(),
        ],
        onboarded: true,
        home: Some(Place {
            label: pick(lang, "Domicile", "Thuis", "Zuhause", "Home"),
            address: "Rue de Fer 1, 5000 Namur".into(),
            point: Some(GeoPoint {
                lat: 50.4651,
                lon: 4.8650,
            }),
        }),
        ..Profile::default()
    };

    let tilleuls = School {
        id: new_id(),
        name: pick(
            lang,
            "École communale des Tilleuls",
            "Gemeenteschool De Linden",
            "Gemeindeschule Linden",
            "Tilleuls Primary School",
        ),
        place: Place {
            label: "Namur".into(),
            address: "Rue des Tilleuls 12, 5000 Namur".into(),
            point: Some(GeoPoint {
                lat: 50.4669,
                lon: 4.8675,
            }),
        },
    };
    let coteaux = School {
        id: new_id(),
        name: pick(
            lang,
            "Institut des Coteaux",
            "Instituut De Heuvels",
            "Institut Coteaux",
            "Coteaux Secondary School",
        ),
        place: Place {
            label: "Gembloux".into(),
            address: "Avenue des Coteaux 5, 5030 Gembloux".into(),
            point: Some(GeoPoint {
                lat: 50.5615,
                lon: 4.6986,
            }),
        },
    };

    let cat = catalog();
    let p5 = Class {
        id: new_id(),
        name: format!("{} A", cat.year_name("primaire", "p5", lang)),
        school_id: Some(tilleuls.id.clone()),
        group: "primaire".into(),
        year: "p5".into(),
        subjects: vec![
            "mathematiques".into(),
            "francais".into(),
            "eveil_sciences".into(),
        ],
        color: "#2563eb".into(),
    };
    let s3 = Class {
        id: new_id(),
        name: format!("{} B", cat.year_name("secondaire", "s3", lang)),
        school_id: Some(coteaux.id.clone()),
        group: "secondaire".into(),
        year: "s3".into(),
        subjects: vec!["mathematiques".into(), "sciences".into()],
        color: "#db2777".into(),
    };

    let names_p5 = [
        ("Dubois", "Lucas"),
        ("Peeters", "Emma"),
        ("Janssens", "Noah"),
        ("Lambert", "Louise"),
        ("Maes", "Arthur"),
        ("Jacobs", "Olivia"),
        ("Willems", "Jules"),
        ("Claes", "Mila"),
        ("Goossens", "Victor"),
        ("Wouters", "Alice"),
        ("Dupont", "Nathan"),
        ("Mertens", "Lina"),
    ];
    let names_s3 = [
        ("Lejeune", "Adam"),
        ("Renard", "Zoé"),
        ("Hermans", "Elias"),
        ("Simon", "Juliette"),
        ("Martin", "Hugo"),
        ("Leclercq", "Chloé"),
        ("De Smet", "Rayan"),
        ("Michel", "Inès"),
        ("Laurent", "Théo"),
        ("Vermeulen", "Nora"),
    ];

    // (classe, élèves, profil : niveau de base, tendance par évaluation)
    let add_class = |class: &Class, names: &[(&str, &str)], data: &mut Data, rng: &mut Rng| {
        for (i, (last, first)) in names.iter().enumerate() {
            data.students.push(Student {
                id: new_id(),
                class_id: class.id.clone(),
                last_name: last.to_string(),
                first_name: first.to_string(),
                notes: String::new(),
                accommodations: if i == 3 {
                    pick(
                        lang,
                        "Dyslexie : police agrandie, temps majoré",
                        "Dyslexie: groter lettertype, extra tijd",
                        "Legasthenie: größere Schrift, mehr Zeit",
                        "Dyslexia: larger font, extra time",
                    )
                } else {
                    String::new()
                },
                // Profils d'apprentissage fictifs pour la démonstration.
                needs: match i {
                    1 => vec![crate::learning::LearningNeed::HighPotential],
                    3 => vec![crate::learning::LearningNeed::Dyslexia],
                    7 => vec![crate::learning::LearningNeed::ColorBlindness],
                    9 => vec![crate::learning::LearningNeed::Adhd],
                    _ => vec![],
                },
            });
        }
        let _ = rng;
    };
    add_class(&p5, &names_p5, &mut data, &mut rng);
    add_class(&s3, &names_s3, &mut data, &mut rng);

    let evals_p5: Vec<(&str, String, NaiveDate, f64, EvalKind)> = vec![
        (
            "mathematiques",
            pick(
                lang,
                "Interro – nombres jusqu'à 1 000 000",
                "Toets – getallen tot 1 000 000",
                "Test – Zahlen bis 1 000 000",
                "Quiz – numbers up to 1,000,000",
            ),
            d(2026, 9, 18),
            20.0,
            EvalKind::Interro,
        ),
        (
            "francais",
            pick(lang, "Dictée n° 1", "Dictee 1", "Diktat 1", "Dictation 1"),
            d(2026, 9, 25),
            10.0,
            EvalKind::Interro,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Interro – tables et division",
                "Toets – tafels en delen",
                "Test – Einmaleins und Division",
                "Quiz – times tables & division",
            ),
            d(2026, 10, 2),
            20.0,
            EvalKind::Interro,
        ),
        (
            "eveil_sciences",
            pick(
                lang,
                "Le cycle de l'eau",
                "De waterkringloop",
                "Der Wasserkreislauf",
                "The water cycle",
            ),
            d(2026, 10, 9),
            20.0,
            EvalKind::Bilan,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Bilan – fractions",
                "Toets – breuken",
                "Lernkontrolle – Brüche",
                "Test – fractions",
            ),
            d(2026, 10, 16),
            40.0,
            EvalKind::Bilan,
        ),
        (
            "francais",
            pick(
                lang,
                "Compréhension à la lecture",
                "Begrijpend lezen",
                "Leseverständnis",
                "Reading comprehension",
            ),
            d(2026, 10, 23),
            20.0,
            EvalKind::Bilan,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Interro – grandeurs",
                "Toets – meten",
                "Test – Größen",
                "Quiz – measures",
            ),
            d(2026, 11, 13),
            20.0,
            EvalKind::Interro,
        ),
        (
            "francais",
            pick(lang, "Dictée n° 2", "Dictee 2", "Diktat 2", "Dictation 2"),
            d(2026, 11, 20),
            10.0,
            EvalKind::Interro,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Interro – solides et figures",
                "Toets – vlakke figuren",
                "Test – Körper und Figuren",
                "Quiz – shapes and solids",
            ),
            d(2026, 11, 27),
            20.0,
            EvalKind::Interro,
        ),
    ];
    let evals_s3: Vec<(&str, String, NaiveDate, f64, EvalKind)> = vec![
        (
            "mathematiques",
            pick(
                lang,
                "Interro – calcul littéral",
                "Toets – letterrekenen",
                "Test – Termumformungen",
                "Quiz – algebra",
            ),
            d(2026, 9, 22),
            20.0,
            EvalKind::Interro,
        ),
        (
            "sciences",
            pick(
                lang,
                "Labo – masse volumique",
                "Labo – massadichtheid",
                "Labor – Dichte",
                "Lab – density",
            ),
            d(2026, 9, 29),
            10.0,
            EvalKind::Travail,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Interro – produits remarquables",
                "Toets – merkwaardige producten",
                "Test – binomische Formeln",
                "Quiz – special products",
            ),
            d(2026, 10, 6),
            20.0,
            EvalKind::Interro,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Bilan – équations",
                "Toets – vergelijkingen",
                "Lernkontrolle – Gleichungen",
                "Test – equations",
            ),
            d(2026, 10, 20),
            50.0,
            EvalKind::Bilan,
        ),
        (
            "sciences",
            pick(
                lang,
                "Bilan – la cellule",
                "Toets – de cel",
                "Lernkontrolle – die Zelle",
                "Test – the cell",
            ),
            d(2026, 11, 10),
            20.0,
            EvalKind::Bilan,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Interro – Pythagore",
                "Toets – Pythagoras",
                "Test – Pythagoras",
                "Quiz – Pythagoras",
            ),
            d(2026, 11, 17),
            20.0,
            EvalKind::Interro,
        ),
        (
            "mathematiques",
            pick(
                lang,
                "Interro – fonctions",
                "Toets – functies",
                "Test – Funktionen",
                "Quiz – functions",
            ),
            d(2026, 11, 24),
            20.0,
            EvalKind::Interro,
        ),
    ];

    let add_evals = |class: &Class,
                     evals: Vec<(&str, String, NaiveDate, f64, EvalKind)>,
                     data: &mut Data,
                     rng: &mut Rng,
                     s3: bool| {
        let students: Vec<Student> = data
            .students
            .iter()
            .filter(|s| s.class_id == class.id)
            .cloned()
            .collect();
        // Profil de chaque élève : niveau et tendance.
        let profiles: Vec<(f64, f64)> = students
            .iter()
            .enumerate()
            .map(|(i, _)| match i {
                0 => (0.38, -0.01), // en échec
                1 => (0.86, 0.005), // excellent·e
                2 => (0.72, -0.05), // en net recul
                3 => (0.52, 0.04),  // progresse (aménagements)
                4 => (0.60, 0.0),
                _ => (0.55 + rng.float() * 0.3, (rng.float() - 0.5) * 0.02),
            })
            .collect();
        for (n, (subject, title, date, max, kind)) in evals.into_iter().enumerate() {
            let e = Evaluation {
                id: new_id(),
                class_id: class.id.clone(),
                subject: subject.to_string(),
                title,
                date,
                kind,
                max,
                weight: 1.0,
                period: if date.month0() < 10 {
                    "P1".into()
                } else {
                    "P2".into()
                },
            };
            // La classe de secondaire rate le bilan d'équations (notion à revoir).
            let hard = if s3 && n == 3 { -0.2 } else { 0.0 };
            for (i, s) in students.iter().enumerate() {
                let (base, trend) = profiles[i];
                if (i == 6 && (n == 2 || n == 5)) || (i == 9 && n == 4) {
                    data.set_grade(
                        &e.id,
                        &s.id,
                        Some(if n == 5 {
                            GradeValue::Excused
                        } else {
                            GradeValue::Absent
                        }),
                    );
                    continue;
                }
                let noise = (rng.float() - 0.5) * 0.16;
                let ratio = (base + trend * n as f64 + noise + hard).clamp(0.05, 1.0);
                let score = ((ratio * max) * 2.0).round() / 2.0;
                data.set_grade(&e.id, &s.id, Some(GradeValue::Score(score)));
            }
            data.evaluations.push(e);
        }
    };
    use chrono::Datelike;
    add_evals(&p5, evals_p5, &mut data, &mut rng, false);
    add_evals(&s3, evals_s3, &mut data, &mut rng, true);

    // Horaire : primaire à Namur, secondaire à Gembloux le mardi et le jeudi après-midi.
    let slot = |wd: u8, s: NaiveTime, e: NaiveTime, class: &Class, subject: &str, room: &str| {
        ScheduleSlot {
            id: new_id(),
            weekday: wd,
            start: s,
            end: e,
            class_id: Some(class.id.clone()),
            school_id: None,
            subject: Some(subject.into()),
            room: room.into(),
            label: String::new(),
            source: None,
        }
    };
    for wd in 1..=5u8 {
        data.slots
            .push(slot(wd, t(8, 30), t(10, 10), &p5, "mathematiques", "1.04"));
        data.slots
            .push(slot(wd, t(10, 25), t(12, 5), &p5, "francais", "1.04"));
        match wd {
            2 | 4 => data
                .slots
                .push(slot(wd, t(13, 0), t(14, 40), &s3, "mathematiques", "B12")),
            3 => {}
            _ => data.slots.push(slot(
                wd,
                t(13, 30),
                t(15, 10),
                &p5,
                "eveil_sciences",
                "Labo",
            )),
        }
    }
    data.slots
        .push(slot(4, t(14, 50), t(15, 40), &s3, "sciences", "Labo 2"));

    // Journal de classe : quelques cours récents avec devoirs.
    {
        let journal_entry =
            |class: &Class,
             subject: &str,
             date: NaiveDate,
             content: String,
             homework: String,
             due: Option<NaiveDate>,
             next_steps: String| crate::journal::Entry {
                id: new_id(),
                class_id: class.id.clone(),
                subject: Some(subject.into()),
                date,
                slot_id: None,
                content,
                homework,
                due,
                document_ids: vec![],
                next_steps,
            };
        data.journal.push(journal_entry(
            &p5,
            "mathematiques",
            d(2026, 11, 26),
            pick(
                lang,
                "Addition de fractions de même dénominateur\nProblèmes du livre p. 48",
                "Breuken met dezelfde noemer optellen\nProbleemoplossing p. 48",
                "Addition von Brüchen mit gleichem Nenner\nTextaufgaben S. 48",
                "Adding fractions with the same denominator\nWord problems p. 48",
            ),
            pick(
                lang,
                "Exercices 3 et 4 p. 49",
                "Oefeningen 3 en 4 p. 49",
                "Übungen 3 und 4 S. 49",
                "Exercises 3 and 4 p. 49",
            ),
            Some(d(2026, 11, 30)),
            pick(
                lang,
                "Fractions de dénominateurs différents",
                "Breuken met verschillende noemers",
                "Brüche mit verschiedenen Nennern",
                "Fractions with different denominators",
            ),
        ));
        data.journal.push(journal_entry(
            &p5,
            "francais",
            d(2026, 11, 27),
            pick(
                lang,
                "Le passé composé : accord du participe passé",
                "De voltooid verleden tijd: verbuiging",
                "Das Perfekt: Bildung des Partizips",
                "The present perfect: forming the participle",
            ),
            pick(
                lang,
                "Apprendre la leçon de conjugaison",
                "De les over werkwoorden leren",
                "Die Konjugationsregel lernen",
                "Learn the conjugation lesson",
            ),
            Some(d(2026, 12, 1)),
            String::new(),
        ));
        data.journal.push(journal_entry(
            &s3,
            "mathematiques",
            d(2026, 11, 26),
            pick(
                lang,
                "Équations du premier degré à une inconnue",
                "Eerstegraadsvergelijkingen met één onbekende",
                "Lineare Gleichungen mit einer Unbekannten",
                "Linear equations with one unknown",
            ),
            pick(
                lang,
                "Série d'exercices 2 (feuille distribuée)",
                "Oefenreeks 2 (uitgedeeld blad)",
                "Übungsserie 2 (ausgeteiltes Blatt)",
                "Exercise set 2 (handout)",
            ),
            Some(d(2026, 12, 1)),
            pick(
                lang,
                "Équations avec parenthèses",
                "Vergelijkingen met haakjes",
                "Gleichungen mit Klammern",
                "Equations with brackets",
            ),
        ));
    }

    // Dossier pour le remplaçant : notes générales et par classe.
    {
        data.substitute.general = pick(
            lang,
            "Clés de la classe et photocopieuse : secrétariat (Mme Dubois). Le matériel de bricolage est dans l'armoire bleue. Récréation à 10 h 10 : surveillance de la cour avec M. Lambert. Local d'infirmerie : couloir du rez-de-chaussée.",
            "Sleutels van de klas en kopieermachine: secretariaat (mevr. Dubois). Knutselmateriaal staat in de blauwe kast. Speeltijd om 10.10 u: toezicht op de speelplaats samen met dhr. Lambert. Ziekenboeg: gang op het gelijkvloers.",
            "Klassenschlüssel und Kopierer: Sekretariat (Frau Dubois). Das Bastelmaterial steht im blauen Schrank. Pause um 10.10 Uhr: Hofaufsicht mit Herrn Lambert. Krankenzimmer: Flur im Erdgeschoss.",
            "Classroom keys and photocopier: school office (Ms Dubois). Craft supplies are in the blue cupboard. Break at 10:10: yard duty with Mr Lambert. Sick bay: ground-floor corridor.",
        );
        let routines = [
            pick(
                lang,
                "On entre en rang, les cartables sont rangés au porte-manteau. Le signal de silence est la clochette. On lève la main pour parler.",
                "We gaan in een rij binnen en de boekentassen hangen aan de kapstok. Het stilte-signaal is het belletje. We steken de vinger op om te spreken.",
                "Die Kinder gehen in einer Reihe hinein, die Schultaschen kommen an die Garderobe. Das Ruhesignal ist das Glöckchen. Zum Sprechen meldet man sich.",
                "Pupils enter in a line and hang their bags on the pegs. The quiet signal is the little bell. Hands up to speak.",
            ),
            pick(
                lang,
                "Les élèves de 3e connaissent le fonctionnement : le responsable du tableau efface, les devoirs sont ramassés en début de cours.",
                "De leerlingen van het derde jaar kennen de werking: de bordverantwoordelijke wist het bord, het huiswerk wordt aan het begin van de les opgehaald.",
                "Die Schüler der 3. Klasse kennen die Abläufe: Der Tafeldienst wischt die Tafel, die Hausaufgaben werden zu Stundenbeginn eingesammelt.",
                "Year 9 pupils know the routine: the board monitor wipes the board and homework is collected at the start of the lesson.",
            ),
        ];
        let emergency = [
            pick(
                lang,
                "Lecture silencieuse (bibliothèque de classe), puis dictée de mots ou problèmes de la farde « Secours » dans le tiroir du bureau.",
                "Stil lezen (klasbib), daarna woorddictee of vraagstukken uit de map « Nood » in de bureaulade.",
                "Stilles Lesen (Klassenbibliothek), danach Wortdiktat oder Textaufgaben aus der Mappe « Notfall » in der Schreibtischschublade.",
                "Silent reading (class library), then word dictation or word problems from the \"Emergency\" folder in the desk drawer.",
            ),
            pick(
                lang,
                "Séries d'exercices de la farde « Remplacement » (rouge) sur le bureau : équations, pourcentages, avec les corrigés.",
                "Oefenreeksen uit de map « Vervanging » (rood) op het bureau: vergelijkingen, procenten, met verbetersleutel.",
                "Übungsserien aus der roten Mappe « Vertretung » auf dem Pult: Gleichungen, Prozentrechnung, mit Lösungen.",
                "Exercise sets from the red \"Substitute\" folder on the desk: equations, percentages, with answer keys.",
            ),
        ];
        for ((class, r), e) in [&p5, &s3].into_iter().zip(routines).zip(emergency) {
            data.substitute.edit_class(&class.id, |n| {
                n.routines = r;
                n.emergency_activities = e;
            });
        }
        // Plan de classe de la classe de primaire : élèves placés dans l'ordre.
        let ids: Vec<String> = data
            .students_of(&p5.id)
            .iter()
            .map(|s| s.id.clone())
            .collect();
        let mut plan = crate::seating::SeatingPlan::new(4, 6);
        for (seat, id) in plan.seats.iter_mut().zip(ids) {
            *seat = Some(id);
        }
        data.seating.insert(p5.id.clone(), plan);
    }

    // Présences : quelques absences dans la classe de primaire.
    {
        use crate::attendance::{set_mark, Half, Mark};
        let pupils: Vec<String> = data
            .students_of(&p5.id)
            .iter()
            .map(|s| s.id.clone())
            .collect();
        if let [a, b, c, ..] = pupils.as_slice() {
            for (day, half) in [
                (9, Half::Am),
                (9, Half::Pm),
                (13, Half::Am),
                (17, Half::Am),
                (17, Half::Pm),
                (20, Half::Am),
            ] {
                set_mark(
                    &mut data,
                    a,
                    d(2026, 11, day),
                    half,
                    None,
                    Mark::Absent,
                    0,
                    "",
                );
            }
            set_mark(
                &mut data,
                b,
                d(2026, 11, 24),
                Half::Am,
                None,
                Mark::Excused,
                0,
                "",
            );
            set_mark(
                &mut data,
                c,
                d(2026, 11, 26),
                Half::Am,
                None,
                Mark::Late,
                10,
                "",
            );
        }
    }

    // Observations : traces factuelles autour du 26/11/2026 (P5).
    {
        use crate::behaviour::{add, Kind};
        let pupils: Vec<String> = data
            .students_of(&p5.id)
            .iter()
            .map(|s| s.id.clone())
            .collect();
        #[allow(clippy::type_complexity)]
        let entries: [(usize, Kind, &str, u32, [&str; 4], [&str; 4]); 7] = [
            (
                0,
                Kind::Concern,
                "homework_missing",
                10,
                [
                    "Devoir de math non remis (3e fois ce mois-ci).",
                    "Wiskundetaak niet ingediend (derde keer deze maand).",
                    "Mathe-Hausaufgabe nicht abgegeben (dritte Mal in diesem Monat).",
                    "Maths homework not handed in (third time this month).",
                ],
                [
                    "Mot dans le journal de classe.",
                    "Nota in de agenda.",
                    "Eintrag im Klassenbuch.",
                    "Note in the school diary.",
                ],
            ),
            (
                0,
                Kind::Concern,
                "late",
                17,
                [
                    "Arrive après la sonnerie, sans mot des parents.",
                    "Komt na de bel binnen, zonder briefje van de ouders.",
                    "Kommt nach dem Klingeln, ohne Entschuldigung der Eltern.",
                    "Arrives after the bell, no note from the parents.",
                ],
                ["", "", "", ""],
            ),
            (
                0,
                Kind::Incident,
                "conflict",
                24,
                [
                    "Dispute avec un camarade en rang, échange de coups de pied.",
                    "Ruzie met een klasgenoot in de rij, trappen uitgedeeld.",
                    "Streit mit einem Mitschüler in der Reihe, Tritte ausgetauscht.",
                    "Argument with a classmate in the line, kicks exchanged.",
                ],
                [
                    "Entretien avec les deux élèves, parents contactés.",
                    "Gesprek met beide leerlingen, ouders gecontacteerd.",
                    "Gespräch mit beiden Schülern, Eltern kontaktiert.",
                    "Talk with both pupils, parents contacted.",
                ],
            ),
            (
                1,
                Kind::Positive,
                "helpful",
                12,
                [
                    "A expliqué l'exercice à un camarade sans qu'on le lui demande.",
                    "Legde de oefening uitgebreid uit aan een klasgenoot, ongevraagd.",
                    "Hat einem Mitschüler die Aufgabe erklärt, ohne dazu aufgefordert zu werden.",
                    "Explained the exercise to a classmate without being asked.",
                ],
                ["", "", "", ""],
            ),
            (
                1,
                Kind::Positive,
                "progress",
                25,
                [
                    "Lecture à voix haute : 2 erreurs au lieu de 8 le mois passé.",
                    "Hardop lezen: 2 fouten in plaats van 8 vorige maand.",
                    "Lautes Lesen: 2 Fehler statt 8 im letzten Monat.",
                    "Reading aloud: 2 mistakes instead of 8 last month.",
                ],
                ["", "", "", ""],
            ),
            (
                2,
                Kind::Positive,
                "participation",
                26,
                [
                    "Lève la main et propose une réponse à chaque activité orale.",
                    "Steekt de hand op en geeft een antwoord bij elke mondelinge opdracht.",
                    "Meldet sich und gibt bei jeder mündlichen Aufgabe eine Antwort.",
                    "Raises a hand and offers an answer in every oral activity.",
                ],
                ["", "", "", ""],
            ),
            (
                3,
                Kind::Concern,
                "material_missing",
                23,
                [
                    "N'a pas son cahier de math pour la deuxième fois.",
                    "Heeft voor de tweede keer zijn wiskundeschrift niet bij.",
                    "Hat zum zweiten Mal sein Mathe-Heft nicht dabei.",
                    "Does not have the maths notebook for the second time.",
                ],
                ["", "", "", ""],
            ),
        ];
        for (n, kind, tag, day, note, follow) in entries {
            let Some(sid) = pupils.get(n) else { continue };
            if let Some(oid) = add(&mut data, sid, kind, Some(tag), d(2026, 11, day)) {
                if let Some(o) = data.observations.iter_mut().find(|o| o.id == oid) {
                    o.note = pick(lang, note[0], note[1], note[2], note[3]);
                    o.follow_up = pick(lang, follow[0], follow[1], follow[2], follow[3]);
                    o.parents_informed = tag == "conflict";
                }
            }
        }
    }

    data.events.push(Event {
        id: new_id(),
        title: pick(
            lang,
            "Sortie à la Citadelle de Namur",
            "Uitstap naar de Citadel van Namen",
            "Ausflug zur Zitadelle Namur",
            "Trip to Namur Citadel",
        ),
        kind: EventKind::Outing,
        start: d(2026, 12, 4).and_time(t(9, 30)),
        end: d(2026, 12, 4).and_time(t(12, 0)),
        place: Place {
            label: pick(
                lang,
                "Citadelle de Namur",
                "Citadel van Namen",
                "Zitadelle Namur",
                "Namur Citadel",
            ),
            address: "Route Merveilleuse 64, 5000 Namur".into(),
            point: Some(GeoPoint {
                lat: 50.4600,
                lon: 4.8580,
            }),
        },
        class_ids: vec![p5.id.clone()],
        notes: String::new(),
    });
    data.events.push(Event {
        id: new_id(),
        title: pick(
            lang,
            "Conseil de classe de Noël",
            "Klassenraad (kerst)",
            "Klassenrat (Weihnachten)",
            "Christmas class council",
        ),
        kind: EventKind::ClassCouncil,
        start: d(2026, 12, 17).and_time(t(16, 0)),
        end: d(2026, 12, 17).and_time(t(18, 0)),
        place: coteaux.place.clone(),
        class_ids: vec![s3.id.clone()],
        notes: String::new(),
    });

    data.questions = vec![
        Question {
            id: new_id(),
            subject: Some("eveil_sciences".into()),
            kind: QuestionKind::Mcq,
            prompt: pick(
                lang,
                "Comment appelle-t-on le passage de l'eau liquide à la vapeur ?",
                "Hoe noem je de overgang van vloeibaar water naar damp?",
                "Wie nennt man den Übergang von flüssigem Wasser zu Dampf?",
                "What do we call liquid water turning into vapour?",
            ),
            answer: pick(
                lang,
                "L'évaporation",
                "Verdamping",
                "Verdunstung",
                "Evaporation",
            ),
            choices: vec![
                pick(
                    lang,
                    "La condensation",
                    "Condensatie",
                    "Kondensation",
                    "Condensation",
                ),
                pick(
                    lang,
                    "La solidification",
                    "Stolling",
                    "Erstarrung",
                    "Freezing",
                ),
            ],
            points: 1.0,
            tags: vec![],
        },
        Question {
            id: new_id(),
            subject: Some("eveil_sciences".into()),
            kind: QuestionKind::TrueFalse,
            prompt: pick(
                lang,
                "La Meuse traverse Namur.",
                "De Maas stroomt door Namen.",
                "Die Maas fließt durch Namur.",
                "The Meuse flows through Namur.",
            ),
            answer: pick(lang, "Vrai", "Juist", "Richtig", "True"),
            choices: vec![],
            points: 1.0,
            tags: vec![],
        },
        Question {
            id: new_id(),
            subject: Some("francais".into()),
            kind: QuestionKind::FillBlank,
            prompt: pick(
                lang,
                "Les enfants ___ (jouer) dans la cour.",
                "De kinderen ___ (spelen) op de speelplaats.",
                "Die Kinder ___ (spielen) auf dem Hof.",
                "The children ___ (play) in the playground.",
            ),
            answer: pick(lang, "jouent", "spelen", "spielen", "play"),
            choices: vec![],
            points: 1.0,
            tags: vec![],
        },
    ];

    let mut evo = Widget::new(WidgetKind::ClassEvolution);
    evo.class_id = Some(s3.id.clone());
    let mut dist = Widget::new(WidgetKind::ClassDistribution);
    dist.class_id = Some(p5.id.clone());
    let mut stu = Widget::new(WidgetKind::StudentEvolution);
    stu.student_id = data
        .students
        .iter()
        .find(|s| s.class_id == p5.id)
        .map(|s| s.id.clone());
    data.dashboard = vec![
        Widget::new(WidgetKind::Today),
        Widget::new(WidgetKind::ClassAverages),
        Widget::new(WidgetKind::Advice),
        evo,
        Widget::new(WidgetKind::AtRisk),
        dist,
        stu,
        Widget::new(WidgetKind::Upcoming),
    ];

    // Progression : planification annuelle de mathématiques en P5.
    {
        let seqs: [(u32, [&str; 4]); 6] = [
            (
                24,
                [
                    "Les nombres jusqu'à 1 000 000",
                    "Getallen tot 1 000 000",
                    "Zahlen bis 1 000 000",
                    "Numbers up to 1,000,000",
                ],
            ),
            (30, ["Les fractions", "Breuken", "Brüche", "Fractions"]),
            (20, ["Les solides", "Ruimtefiguren", "Körper", "Solids"]),
            (
                25,
                [
                    "Les grandeurs : longueurs et masses",
                    "Grootheden: lengte en massa",
                    "Größen: Längen und Massen",
                    "Measures: length and mass",
                ],
            ),
            (
                30,
                [
                    "Les nombres décimaux",
                    "Kommagetallen",
                    "Dezimalzahlen",
                    "Decimal numbers",
                ],
            ),
            (
                25,
                [
                    "Proportionnalité et pourcentages",
                    "Evenredigheid en procenten",
                    "Proportionalität und Prozente",
                    "Proportionality and percentages",
                ],
            ),
        ];
        for (i, (n, t)) in seqs.iter().enumerate() {
            let mut q = crate::progression::Sequence::new(
                &p5.id,
                Some("mathematiques"),
                &pick(lang, t[0], t[1], t[2], t[3]),
                *n,
            );
            q.order = i as u32;
            q.done = i < 2;
            data.progression.push(q);
        }
    }

    // Grille critériée (démarche scientifique) sur l'évaluation de sciences
    // de novembre en 3e, avec les niveaux choisis pour chaque élève.
    if let Some(eval_id) = data
        .evaluations
        .iter()
        .find(|e| e.class_id == s3.id && e.subject == "sciences" && e.date == d(2026, 11, 10))
        .map(|e| e.id.clone())
    {
        if let Some(mut rubric) = crate::rubric::template("science", lang) {
            let rid = rubric.id.clone();
            let n = rubric.criteria.len();
            rubric.evaluation_ids.push(eval_id.clone());
            data.rubrics.push(rubric);
            let pupils: Vec<String> = data
                .students_of(&s3.id)
                .iter()
                .map(|s| s.id.clone())
                .collect();
            for (i, sid) in pupils.iter().enumerate() {
                let choices = (0..n).map(|c| Some((i + c * 2 + 1) % 4)).collect();
                crate::rubric::record(&mut data, &rid, &eval_id, sid, choices);
            }
        }
    }

    // PIA de l'élève dyslexique de P5 (préremplie d'après ses besoins).
    if let Some(sid) = data
        .students_of(&p5.id)
        .iter()
        .find(|s| s.needs.contains(&crate::learning::LearningNeed::Dyslexia))
        .map(|s| s.id.clone())
    {
        if let Some(pid) = crate::pia::create_for(&mut data, &sid, d(2026, 9, 25), lang) {
            if let Some(pia) = data.pias.iter_mut().find(|p| p.id == pid) {
                pia.review = Some(d(2026, 12, 3));
                pia.strengths = pick(
                    lang,
                    "Très bonne compréhension orale, participe volontiers.",
                    "Zeer goed mondeling begrip, neemt graag deel.",
                    "Sehr gutes Hörverständnis, beteiligt sich gern.",
                    "Very good listening comprehension, keen to take part.",
                );
                crate::pia::add_goal(
                    pia,
                    &pick(
                        lang,
                        "Lire un texte de 150 mots en moins de 3 minutes",
                        "Een tekst van 150 woorden in minder dan 3 minuten lezen",
                        "Einen Text mit 150 Wörtern in unter 3 Minuten lesen",
                        "Read a 150-word text in under 3 minutes",
                    ),
                    Some(d(2027, 1, 29)),
                );
                crate::pia::add_goal(
                    pia,
                    &pick(
                        lang,
                        "Utiliser seul·e la fiche-outil des homophones",
                        "Zelfstandig de hulpkaart voor homofonen gebruiken",
                        "Die Hilfskarte für Homophone selbstständig nutzen",
                        "Use the homophones tool card independently",
                    ),
                    Some(d(2026, 12, 18)),
                );
                if let Some(g) = pia.goals.get_mut(1) {
                    g.status = crate::pia::GoalStatus::InProgress;
                }
                pia.partners = pick(
                    lang,
                    "CPMS (Mme Leroy), logopède (mercredi)",
                    "CLB (mevr. Leroy), logopedist (woensdag)",
                    "Kaleido (Frau Leroy), Logopädin (Mittwoch)",
                    "CPMS (Mrs Leroy), speech therapist (Wednesday)",
                );
            }
        }
    }

    // Dossier de la sortie à la Citadelle : coûts, autorisations, paiements.
    if let Some(eid) = data
        .events
        .iter()
        .find(|e| e.kind == EventKind::Outing)
        .map(|e| e.id.clone())
    {
        if let Some(i) = crate::outing::ensure_file(&mut data, &eid) {
            let file = &mut data.outings[i];
            file.cost_total = 180.0;
            file.subsidy = 60.0;
            file.emergency_phone = "0470 12 34 56".into();
            for (n, p) in file.pupils.iter_mut().enumerate() {
                p.consent = if n % 5 == 3 {
                    crate::outing::Consent::Pending
                } else {
                    crate::outing::Consent::Yes
                };
                if n % 4 != 3 {
                    p.paid = 10.0;
                }
            }
            if let Some(p) = file.pupils.get_mut(2) {
                p.medical_note = pick(
                    lang,
                    "Allergie aux arachides (trousse avec auto-injecteur)",
                    "Pinda-allergie (EpiPen in de EHBO-tas)",
                    "Erdnussallergie (Autoinjektor im Erste-Hilfe-Set)",
                    "Peanut allergy (auto-injector in first-aid kit)",
                );
            }
            for item in file.checklist.iter_mut().take(3) {
                item.done = true;
            }
        }
    }

    // Temps de travail : huit semaines autour du 26/11/2026 (jeudi), avec des
    // soirées, des week-ends et un peu de travail pendant les congés d'automne.
    {
        use crate::worktime::Category::*;
        // (jours après le lundi, heure début, minutes, catégorie)
        let week_pattern: [(u64, u32, u32, crate::worktime::Category); 8] = [
            (0, 17, 90, Correction),
            (1, 20, 75, Preparation),
            (2, 13, 60, Meeting),
            (2, 21, 45, Correction),
            (3, 17, 120, Preparation),
            (4, 18, 60, Admin),
            (5, 10, 150, Correction),
            (6, 20, 90, Preparation),
        ];
        let first_monday = d(2026, 10, 5);
        let today = d(2026, 11, 26);
        let s5_id = p5.id.clone();
        for week in 0..8u64 {
            for (i, (day, hour, minutes, cat)) in week_pattern.iter().enumerate() {
                // Quelques variations d'une semaine à l'autre.
                if (week + i as u64) % 5 == 4 {
                    continue;
                }
                let date = first_monday + chrono::Days::new(week * 7 + day);
                if date > today || week == 3 {
                    continue;
                }
                let start = date.and_hms_opt(*hour, 0, 0).expect("heure valide");
                let minutes = i64::from(*minutes) + (week as i64 % 3) * 15;
                let note = match cat {
                    Correction => pick(lang, "Interrogations", "Toetsen", "Tests", "Quizzes"),
                    Admin => pick(lang, "Bulletins", "Rapporten", "Zeugnisse", "Reports"),
                    _ => String::new(),
                };
                let class_id = matches!(cat, Preparation | Correction).then(|| s5_id.clone());
                crate::worktime::add_manual(
                    &mut data,
                    start,
                    start + chrono::Duration::minutes(minutes),
                    *cat,
                    class_id,
                    note,
                );
            }
        }
        // Congés d'automne (27 et 28/10) : un peu de préparation quand même.
        for (day, hour, minutes, cat) in [(27, 9, 120, Preparation), (28, 14, 90, Correction)] {
            let start = d(2026, 10, day)
                .and_hms_opt(hour, 0, 0)
                .expect("heure valide");
            crate::worktime::add_manual(
                &mut data,
                start,
                start + chrono::Duration::minutes(minutes),
                cat,
                None,
                String::new(),
            );
        }
        data.worktime.weekly_limit_hours = Some(40.0);
    }

    // Réunion de parents : jeudi 10/12/2026, 17 h – 19 h, pause de 15 min.
    {
        let mut m = crate::meetings::Meeting::new(
            chrono::NaiveDate::from_ymd_opt(2026, 12, 10).unwrap_or_default(),
        );
        m.end = chrono::NaiveTime::from_hms_opt(19, 0, 0).unwrap_or_default();
        m.breaks.push(crate::meetings::Break {
            start: chrono::NaiveTime::from_hms_opt(18, 0, 0).unwrap_or_default(),
            minutes: 15,
        });
        m.location = "Local 12".into();
        m.class_ids = vec![p5.id.clone()];
        m.regenerate();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 26).unwrap_or_default();
        crate::meetings::auto_assign(&data, &mut m, today);
        data.meetings.meetings.push(m);
    }

    data.profile.direction_mode = true;
    data.profile.community = crate::holidays::for_lang(lang);
    data.direction = crate::timetable::demo_direction();
    data.schools = vec![tilleuls, coteaux];
    data.classes = vec![p5, s3];
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_is_coherent() {
        for lang in Lang::ALL {
            let d = demo_data(lang);
            assert_eq!(d.classes.len(), 2);
            for g in &d.grades {
                assert!(d.evaluation(&g.evaluation_id).is_some());
                assert!(d.student(&g.student_id).is_some());
            }
            assert!(d.slots.iter().all(|s| d.slot_place(s).is_some()));
        }
    }
}
