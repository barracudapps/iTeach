//! # iteach-core
//!
//! Logique métier d'iTeach, indépendante de toute interface graphique :
//! elle est partagée par toutes les plateformes (Android, iOS, macOS,
//! Windows, Linux) et entièrement couverte par des tests unitaires.
//!
//! | Module       | Rôle                                                        |
//! |--------------|-------------------------------------------------------------|
//! | `i18n`       | Traductions FR/NL/DE/EN, formats de nombres belges          |
//! | `catalog`    | Groupes d'enseignement, années et matières belges           |
//! | `model`      | Données : classes, élèves, évaluations, documents, planning |
//! | `stats`      | Moyennes, dispersion, tendances, répartition                |
//! | `advice`     | Conseils pédagogiques basés sur les résultats               |
//! | `generator`  | Fiches d'exercices, interros, devoirs (+ corrigés)          |
//! | `planning`   | Journée avec trajets, départ pour une sortie scolaire       |
//! | `storage`    | Fichier de données local, documents centralisés             |
//! | `export`     | Import / export CSV (format Excel belge)                    |
//! | `live`       | Quiz interactifs en direct (QR code, clé d'accès)           |
//! | `timetable`  | Mode Direction : génération d'horaires multi-établissements |
//! | `crypto`     | Chiffrement des données (Argon2id + XChaCha20-Poly1305)     |
//! | `reports`    | Commentaires de bulletin, conseil de classe, remplacement   |
//! | `share`      | Horaires par lien/SMS, paquets de collaboration             |
//! | `exchange`   | Échange de points direction / enseignants (liens, relevé, fusion) |
//! | `tools`      | Tirage au sort, groupes (hétérogènes, homogènes, aléatoires)|
//! | `calendar`   | Export / import iCalendar (.ics)                            |
//! | `holidays`   | Congés scolaires officiels des 3 Communautés                |
//! | `learning`   | Profils d'apprentissage et présentation adaptée            |
//! | `reminders`  | Tâches, rappels et alertes (départs, événements, encodage)  |
//! | `seating`    | Plan de classe (placement automatique, contraintes)         |
//! | `adapt`      | Adaptation automatique de documents par profil              |
//! | `attendance` | Prise des présences, demi-jours, alertes d'absentéisme    |
//! | `journal`    | Journal de classe / cahier de matières, devoirs            |
//! | `rubric`     | Grilles d'évaluation critériées                             |
//! | `progression`| Planification annuelle sur les cours disponibles           |
//! | `pia`        | Plan individuel d'apprentissage, aménagements raisonnables  |
//! | `risk`       | Élèves à suivre : détection précoce du décrochage           |
//! | `messages`   | Modèles de messages aux familles                            |
//! | `outing`     | Sorties scolaires : autorisations, coûts, liste du jour     |
//! | `behaviour`  | Observations de comportement, élèves à suivre              |
//! | `council`    | Fiche imprimable de conseil de classe                       |
//! | `bulletin`  | Bulletins imprimables par élève et synthèse de classe       |
//! | `sync`       | Sauvegardes automatiques, synchronisation par dossier partagé |
//! | `worktime`   | Temps de travail : chronomètre, soirées, week-ends, congés |
//! | `dacce`      | Synthèse par élève à recopier dans le DAccE (FWB)           |
//! | `meetings`   | Réunions de parents : créneaux, attribution, planning, .ics  |
//! | `substitute` | Dossier de remplacement imprimable pour le remplaçant       |
//! | `scan`       | Texte OCR d'une photo de fiche → questions brouillons       |
//! | `online`     | Géocodage, itinéraires, mises à jour (optionnel)            |

pub mod adapt;
pub mod advice;
pub mod attendance;
pub mod behaviour;
pub mod bulletin;
pub mod calendar;
pub mod catalog;
pub mod council;
pub mod crypto;
pub mod dacce;
pub mod demo;
pub mod exchange;
#[cfg(feature = "live")]
pub mod exchange_server;
pub mod export;
pub mod generator;
pub mod holidays;
pub mod i18n;
pub mod journal;
pub mod learning;
pub mod live;
#[cfg(feature = "live")]
pub mod live_server;
pub mod meetings;
pub mod messages;
pub mod model;
#[cfg(feature = "online")]
pub mod online;
pub mod outing;
pub mod pia;
pub mod planning;
pub mod progression;
pub mod reminders;
pub mod reports;
pub mod risk;
pub mod rng;
pub mod rubric;
pub mod scan;
pub mod seating;
pub mod share;
pub mod stats;
pub mod storage;
pub mod substitute;
pub mod sync;
pub mod timetable;
pub mod tools;
pub mod worktime;

/// Version de l'application (SemVer, synchronisée avec les tags Git).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
