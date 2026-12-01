//! Modèle de données d'iTeach. Tout est sérialisé dans un seul fichier JSON
//! (voir `storage`). Les champs ajoutés plus tard doivent avoir une valeur
//! par défaut (`#[serde(default)]`) pour rester compatibles.

use crate::catalog::catalog;
use crate::i18n::Lang;
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

pub type Id = String;

/// Nouvel identifiant unique.
pub fn new_id() -> Id {
    uuid::Uuid::new_v4().to_string()
}

/// Version du schéma de données (incrémentée à chaque migration).
pub const DATA_VERSION: u32 = 1;

/// Coordonnées géographiques (WGS84).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

/// Lieu : une adresse et, si connues, ses coordonnées.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub label: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub point: Option<GeoPoint>,
}

/// Mode de déplacement de l'enseignant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelMode {
    #[default]
    Car,
    PublicTransport,
    Bike,
    Walk,
}

impl TravelMode {
    pub const ALL: [TravelMode; 4] = [
        TravelMode::Car,
        TravelMode::PublicTransport,
        TravelMode::Bike,
        TravelMode::Walk,
    ];
    pub fn key(self) -> &'static str {
        match self {
            TravelMode::Car => "travel.car",
            TravelMode::PublicTransport => "travel.public_transport",
            TravelMode::Bike => "travel.bike",
            TravelMode::Walk => "travel.walk",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            TravelMode::Car => "car",
            TravelMode::PublicTransport => "public_transport",
            TravelMode::Bike => "bike",
            TravelMode::Walk => "walk",
        }
    }
    pub fn from_id(id: &str) -> TravelMode {
        TravelMode::ALL
            .into_iter()
            .find(|m| m.id() == id)
            .unwrap_or_default()
    }
}

/// Thème de l'interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Suit le réglage du système.
    #[default]
    Auto,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];
    pub fn id(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
    pub fn from_id(id: &str) -> Theme {
        Theme::ALL
            .into_iter()
            .find(|t| t.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("theme.{}", self.id())
    }
}

/// Matière ajoutée librement par l'enseignant (hors catalogue).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomSubject {
    pub id: Id,
    pub name: String,
}

/// Profil de l'enseignant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub lang: Lang,
    /// Groupes d'enseignement (ids du catalogue : `primaire`, `cefa`…).
    #[serde(default)]
    pub groups: Vec<String>,
    /// Matières enseignées (ids du catalogue ou de `custom_subjects`).
    #[serde(default)]
    pub subjects: Vec<String>,
    #[serde(default)]
    pub custom_subjects: Vec<CustomSubject>,
    /// Seuil de réussite (ratio, 0,5 = 50 %).
    #[serde(default = "default_threshold")]
    pub pass_threshold: f64,
    #[serde(default)]
    pub travel_mode: TravelMode,
    #[serde(default)]
    pub home: Option<Place>,
    #[serde(default)]
    pub onboarded: bool,
    /// Vérifier les mises à jour au démarrage.
    #[serde(default = "yes")]
    pub check_updates: bool,
    /// Affiche le mode Direction (horaires des équipes, encadrement).
    #[serde(default)]
    pub direction_mode: bool,
    #[serde(default)]
    pub theme: Theme,
    /// Communauté (calendrier scolaire et congés officiels).
    #[serde(default)]
    pub community: crate::holidays::Community,
    /// Visite guidée terminée ou passée.
    #[serde(default)]
    pub tutorial_done: bool,
    /// Notifications système (ordinateur) pour les rappels.
    #[serde(default = "yes")]
    pub notifications: bool,
    /// Rappel avant l'heure de départ (minutes).
    #[serde(default = "default_reminder")]
    pub reminder_minutes: u32,
    /// Taille du texte de l'interface, en % (accessibilité : 90 à 130).
    #[serde(default = "default_text_scale")]
    pub text_scale: u32,
    /// Dossier de synchronisation (iCloud, OneDrive…) ; `None` = désactivée.
    /// Propre à l'appareil : jamais écrasé par une synchronisation.
    #[serde(default)]
    pub sync_dir: Option<String>,
    /// Nom de cet appareil (affiché sur les autres appareils).
    #[serde(default = "crate::sync::default_device_name")]
    pub device_name: String,
    /// Identifiant aléatoire de cet appareil (généré à l'activation).
    #[serde(default)]
    pub device_id: String,
}

fn default_text_scale() -> u32 {
    100
}

fn default_reminder() -> u32 {
    15
}

fn default_threshold() -> f64 {
    0.5
}
fn yes() -> bool {
    true
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            display_name: String::new(),
            lang: Lang::detect(),
            groups: vec![],
            subjects: vec![],
            custom_subjects: vec![],
            pass_threshold: default_threshold(),
            travel_mode: TravelMode::Car,
            home: None,
            onboarded: false,
            check_updates: true,
            direction_mode: false,
            theme: Theme::Auto,
            community: crate::holidays::Community::default(),
            tutorial_done: false,
            notifications: true,
            reminder_minutes: 15,
            text_scale: 100,
            sync_dir: None,
            device_name: crate::sync::default_device_name(),
            device_id: String::new(),
        }
    }
}

/// Établissement scolaire (implantation) où l'enseignant preste.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct School {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub place: Place,
}

/// Classe (ou groupe-classe, cohorte, groupe de TP…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Class {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub school_id: Option<Id>,
    pub group: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub subjects: Vec<String>,
    #[serde(default = "default_color")]
    pub color: String,
}

fn default_color() -> String {
    "#2563eb".into()
}

/// Élève / étudiant·e / apprenant·e.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Student {
    pub id: Id,
    pub class_id: Id,
    pub last_name: String,
    pub first_name: String,
    /// Remarques libres de l'enseignant.
    #[serde(default)]
    pub notes: String,
    /// Aménagements raisonnables (dyslexie, temps majoré…).
    #[serde(default)]
    pub accommodations: String,
    /// Besoins spécifiques déclarés (profil d'apprentissage).
    #[serde(default)]
    pub needs: Vec<crate::learning::LearningNeed>,
}

impl Student {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.last_name.to_uppercase(), self.first_name)
    }
}

/// Type d'évaluation, avec le vocabulaire belge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvalKind {
    /// Interrogation (« interro »).
    #[default]
    Interro,
    /// Contrôle / bilan de fin de chapitre.
    Bilan,
    /// Examen (session de Noël, de juin…).
    Examen,
    /// Devoir à domicile.
    Devoir,
    /// Travail, projet, TFE.
    Travail,
    Oral,
    /// Évaluation formative (non comptée par défaut).
    Formative,
}

impl EvalKind {
    pub const ALL: [EvalKind; 7] = [
        EvalKind::Interro,
        EvalKind::Bilan,
        EvalKind::Examen,
        EvalKind::Devoir,
        EvalKind::Travail,
        EvalKind::Oral,
        EvalKind::Formative,
    ];
    pub fn id(self) -> &'static str {
        match self {
            EvalKind::Interro => "interro",
            EvalKind::Bilan => "bilan",
            EvalKind::Examen => "examen",
            EvalKind::Devoir => "devoir",
            EvalKind::Travail => "travail",
            EvalKind::Oral => "oral",
            EvalKind::Formative => "formative",
        }
    }
    pub fn from_id(id: &str) -> EvalKind {
        EvalKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("eval_kind.{}", self.id())
    }
}

/// Une évaluation (interro, examen…) donnée à une classe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    pub id: Id,
    pub class_id: Id,
    pub subject: String,
    pub title: String,
    pub date: NaiveDate,
    #[serde(default)]
    pub kind: EvalKind,
    /// Total de l'évaluation (« sur 20 »).
    pub max: f64,
    /// Pondération (1 = méthode belge des totaux de points).
    #[serde(default = "one")]
    pub weight: f64,
    /// Période / bulletin : « P1 », « Noël », « Juin »…
    #[serde(default)]
    pub period: String,
}

fn one() -> f64 {
    1.0
}

/// Résultat d'un élève à une évaluation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum GradeValue {
    Score(f64),
    /// Absent (non justifié) : ne compte pas dans la moyenne mais est signalé.
    Absent,
    /// Absence justifiée / dispense (« Disp. »).
    Excused,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grade {
    pub evaluation_id: Id,
    pub student_id: Id,
    pub value: GradeValue,
    #[serde(default)]
    pub comment: String,
}

/// Catégorie de document centralisé.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    /// Cours / synthèse / préparation.
    #[default]
    Course,
    Exercises,
    Test,
    Correction,
    /// Administratif : journal de classe, PIA, bulletins…
    Admin,
    Other,
}

impl DocKind {
    pub const ALL: [DocKind; 6] = [
        DocKind::Course,
        DocKind::Exercises,
        DocKind::Test,
        DocKind::Correction,
        DocKind::Admin,
        DocKind::Other,
    ];
    pub fn id(self) -> &'static str {
        match self {
            DocKind::Course => "course",
            DocKind::Exercises => "exercises",
            DocKind::Test => "test",
            DocKind::Correction => "correction",
            DocKind::Admin => "admin",
            DocKind::Other => "other",
        }
    }
    pub fn from_id(id: &str) -> DocKind {
        DocKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("doc_kind.{}", self.id())
    }
}

/// Trace d'un partage de document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShareRecord {
    pub with: String,
    pub at: NaiveDateTime,
    #[serde(default)]
    pub path: String,
}

/// Document centralisé dans iTeach (fichier importé ou fiche générée).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub kind: DocKind,
    /// Chemin du fichier stocké dans le dossier de documents d'iTeach.
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub class_ids: Vec<Id>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created: NaiveDateTime,
    #[serde(default)]
    pub shares: Vec<ShareRecord>,
    /// Document conçu pour ces besoins (suggéré aux élèves concernés).
    #[serde(default)]
    pub adapted_for: Vec<crate::learning::LearningNeed>,
}

/// Plage horaire récurrente de l'horaire hebdomadaire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduleSlot {
    pub id: Id,
    /// 1 = lundi … 7 = dimanche.
    pub weekday: u8,
    pub start: NaiveTime,
    pub end: NaiveTime,
    #[serde(default)]
    pub class_id: Option<Id>,
    #[serde(default)]
    pub school_id: Option<Id>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub label: String,
    /// Origine de la plage si elle a été importée (horaire partagé par la direction…) :
    /// une nouvelle importation de la même origine remplace les anciennes plages.
    #[serde(default)]
    pub source: Option<String>,
}

/// Type d'événement ponctuel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// Sortie scolaire / excursion / classe verte.
    #[default]
    Outing,
    /// Conseil de classe.
    ClassCouncil,
    /// Réunion de parents.
    ParentMeeting,
    /// Réunion d'équipe / concertation.
    Meeting,
    /// Formation continuée.
    Training,
    /// Visite médicale scolaire (PSE / CLB / Kaleido).
    MedicalVisit,
    Other,
}

impl EventKind {
    pub const ALL: [EventKind; 7] = [
        EventKind::Outing,
        EventKind::MedicalVisit,
        EventKind::ClassCouncil,
        EventKind::ParentMeeting,
        EventKind::Meeting,
        EventKind::Training,
        EventKind::Other,
    ];
    pub fn id(self) -> &'static str {
        match self {
            EventKind::Outing => "outing",
            EventKind::ClassCouncil => "class_council",
            EventKind::ParentMeeting => "parent_meeting",
            EventKind::Meeting => "meeting",
            EventKind::Training => "training",
            EventKind::MedicalVisit => "medical_visit",
            EventKind::Other => "other",
        }
    }
    pub fn from_id(id: &str) -> EventKind {
        EventKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("event_kind.{}", self.id())
    }
}

/// Événement daté (sortie scolaire, conseil de classe…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub kind: EventKind,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    #[serde(default)]
    pub place: Place,
    #[serde(default)]
    pub class_ids: Vec<Id>,
    #[serde(default)]
    pub notes: String,
}

/// Type de question de la banque de questions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    #[default]
    Open,
    /// QCM : `choices` contient les propositions, `answer` la bonne.
    Mcq,
    TrueFalse,
    /// Texte à trous : `prompt` contient `___` à la place du mot.
    FillBlank,
}

impl QuestionKind {
    pub const ALL: [QuestionKind; 4] = [
        QuestionKind::Open,
        QuestionKind::Mcq,
        QuestionKind::TrueFalse,
        QuestionKind::FillBlank,
    ];
    pub fn id(self) -> &'static str {
        match self {
            QuestionKind::Open => "open",
            QuestionKind::Mcq => "mcq",
            QuestionKind::TrueFalse => "true_false",
            QuestionKind::FillBlank => "fill_blank",
        }
    }
    pub fn from_id(id: &str) -> QuestionKind {
        QuestionKind::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("question_kind.{}", self.id())
    }
}

/// Question réutilisable pour générer des fiches et des tests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: Id,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub kind: QuestionKind,
    pub prompt: String,
    #[serde(default)]
    pub answer: String,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default = "one")]
    pub points: f64,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Canal d'un contact avec les parents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactChannel {
    #[default]
    Meeting,
    Phone,
    Email,
    /// Plateforme scolaire (Smartschool, Teams…).
    Platform,
    /// Journal de classe / agenda.
    Diary,
    Other,
}

impl ContactChannel {
    pub const ALL: [ContactChannel; 6] = [
        ContactChannel::Meeting,
        ContactChannel::Phone,
        ContactChannel::Email,
        ContactChannel::Platform,
        ContactChannel::Diary,
        ContactChannel::Other,
    ];
    pub fn id(self) -> &'static str {
        match self {
            ContactChannel::Meeting => "meeting",
            ContactChannel::Phone => "phone",
            ContactChannel::Email => "email",
            ContactChannel::Platform => "platform",
            ContactChannel::Diary => "diary",
            ContactChannel::Other => "other",
        }
    }
    pub fn from_id(id: &str) -> ContactChannel {
        ContactChannel::ALL
            .into_iter()
            .find(|k| k.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("contact_channel.{}", self.id())
    }
}

/// Contact horodaté avec les parents (traçabilité, préparation des réunions).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParentContact {
    pub id: Id,
    pub student_id: Id,
    pub at: NaiveDateTime,
    #[serde(default)]
    pub channel: ContactChannel,
    pub summary: String,
    /// Suite à donner.
    #[serde(default)]
    pub follow_up: String,
}

/// Type de widget du tableau de bord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    /// Moyenne de chaque classe.
    ClassAverages,
    /// Répartition des moyennes d'une classe.
    ClassDistribution,
    /// Évolution de la moyenne d'une classe, évaluation après évaluation.
    ClassEvolution,
    /// Évolution d'un élève.
    StudentEvolution,
    /// Élèves en difficulté.
    AtRisk,
    /// Conseils personnalisés.
    Advice,
    /// Horaire du jour avec trajets.
    Today,
    /// Événements à venir.
    Upcoming,
    /// Dernières évaluations.
    RecentEvaluations,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 9] = [
        WidgetKind::ClassAverages,
        WidgetKind::ClassDistribution,
        WidgetKind::ClassEvolution,
        WidgetKind::StudentEvolution,
        WidgetKind::AtRisk,
        WidgetKind::Advice,
        WidgetKind::Today,
        WidgetKind::Upcoming,
        WidgetKind::RecentEvaluations,
    ];
    pub fn id(self) -> &'static str {
        match self {
            WidgetKind::ClassAverages => "class_averages",
            WidgetKind::ClassDistribution => "class_distribution",
            WidgetKind::ClassEvolution => "class_evolution",
            WidgetKind::StudentEvolution => "student_evolution",
            WidgetKind::AtRisk => "at_risk",
            WidgetKind::Advice => "advice",
            WidgetKind::Today => "today",
            WidgetKind::Upcoming => "upcoming",
            WidgetKind::RecentEvaluations => "recent_evaluations",
        }
    }
    pub fn from_id(id: &str) -> Option<WidgetKind> {
        WidgetKind::ALL.into_iter().find(|k| k.id() == id)
    }
    pub fn key(self) -> String {
        format!("widget.{}", self.id())
    }
    /// Le widget porte-t-il sur une classe précise ?
    pub fn needs_class(self) -> bool {
        matches!(
            self,
            WidgetKind::ClassDistribution | WidgetKind::ClassEvolution
        )
    }
    pub fn needs_student(self) -> bool {
        matches!(self, WidgetKind::StudentEvolution)
    }
}

/// Widget configuré par l'enseignant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub id: Id,
    pub kind: WidgetKind,
    #[serde(default)]
    pub class_id: Option<Id>,
    #[serde(default)]
    pub student_id: Option<Id>,
    #[serde(default)]
    pub subject: Option<String>,
}

impl Widget {
    pub fn new(kind: WidgetKind) -> Widget {
        Widget {
            id: new_id(),
            kind,
            class_id: None,
            student_id: None,
            subject: None,
        }
    }
}

pub fn default_dashboard() -> Vec<Widget> {
    [
        WidgetKind::Today,
        WidgetKind::ClassAverages,
        WidgetKind::Advice,
        WidgetKind::AtRisk,
        WidgetKind::Upcoming,
    ]
    .into_iter()
    .map(Widget::new)
    .collect()
}

/// L'ensemble des données de l'enseignant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Data {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub profile: Profile,
    #[serde(default)]
    pub schools: Vec<School>,
    #[serde(default)]
    pub classes: Vec<Class>,
    #[serde(default)]
    pub students: Vec<Student>,
    #[serde(default)]
    pub evaluations: Vec<Evaluation>,
    #[serde(default)]
    pub grades: Vec<Grade>,
    #[serde(default)]
    pub documents: Vec<Document>,
    #[serde(default)]
    pub slots: Vec<ScheduleSlot>,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default = "default_dashboard")]
    pub dashboard: Vec<Widget>,
    #[serde(default)]
    pub contacts: Vec<ParentContact>,
    /// Mode Direction (horaires des équipes).
    #[serde(default)]
    pub direction: crate::timetable::DirectionData,
    #[serde(default)]
    pub tasks: Vec<crate::reminders::Task>,
    /// Alertes masquées par l'enseignant.
    #[serde(default)]
    pub dismissed_alerts: Vec<String>,
    /// Jours sans cours propres à l'établissement (journées pédagogiques, congés locaux…).
    #[serde(default)]
    pub days_off: Vec<crate::holidays::DayOff>,
    /// Modèles d'adaptation personnalisés par profil d'apprentissage.
    #[serde(default)]
    pub adapt_templates: Vec<crate::learning::AdaptTemplate>,
    /// Plans de classe (par classe).
    #[serde(default)]
    pub seating: crate::seating::Plans,
    /// Adapter automatiquement les documents importés pour les profils de la classe.
    #[serde(default = "yes")]
    pub auto_adapt_documents: bool,
    /// Prise des présences (seuls les élèves non présents sont stockés).
    #[serde(default)]
    pub attendance: Vec<crate::attendance::Record>,
    /// Observations de comportement (positives, points d'attention, incidents).
    #[serde(default)]
    pub observations: Vec<crate::behaviour::Observation>,
    /// Journal de classe / cahier de matières.
    #[serde(default)]
    pub journal: Vec<crate::journal::Entry>,
    /// Grilles d'évaluation critériées.
    #[serde(default)]
    pub rubrics: Vec<crate::rubric::Rubric>,
    /// Niveaux attribués avec les grilles critériées.
    #[serde(default)]
    pub rubric_scores: Vec<crate::rubric::Score>,
    /// Banque de commentaires réutilisables pour les grilles critériées.
    #[serde(default)]
    pub comment_bank: Vec<crate::rubric::BankComment>,
    /// Planification annuelle (séquences par classe et matière).
    #[serde(default)]
    pub progression: Vec<crate::progression::Sequence>,
    /// Plans individuels d'apprentissage.
    #[serde(default)]
    pub pias: Vec<crate::pia::Pia>,
    /// Modèles de messages aux familles créés par l'enseignant.
    #[serde(default)]
    pub message_templates: Vec<crate::messages::Template>,
    /// Dossiers des sorties scolaires.
    #[serde(default)]
    pub outings: Vec<crate::outing::OutingFile>,
    /// Relevés de points reçus d'enseignants (vue Direction).
    #[serde(default)]
    pub received_gradebooks: Vec<crate::exchange::ReceivedGradebook>,
    /// Temps de travail (chronomètre, sessions, plafond hebdomadaire).
    #[serde(default)]
    pub worktime: crate::worktime::WorkLog,
    /// Dossier pour le remplaçant : notes générales et par classe.
    #[serde(default)]
    pub substitute: crate::substitute::SubstituteInfo,
    /// Réunions de parents (créneaux, attributions, notes privées).
    #[serde(default)]
    pub meetings: crate::meetings::MeetingBook,
}

impl Default for Data {
    fn default() -> Self {
        Data {
            version: DATA_VERSION,
            profile: Profile::default(),
            schools: vec![],
            classes: vec![],
            students: vec![],
            evaluations: vec![],
            grades: vec![],
            documents: vec![],
            slots: vec![],
            events: vec![],
            questions: vec![],
            dashboard: default_dashboard(),
            contacts: vec![],
            direction: Default::default(),
            tasks: vec![],
            dismissed_alerts: vec![],
            days_off: vec![],
            adapt_templates: vec![],
            seating: Default::default(),
            auto_adapt_documents: true,
            attendance: vec![],
            observations: vec![],
            journal: vec![],
            rubrics: vec![],
            rubric_scores: vec![],
            comment_bank: vec![],
            progression: vec![],
            pias: vec![],
            message_templates: vec![],
            outings: vec![],
            received_gradebooks: vec![],
            substitute: Default::default(),
            meetings: Default::default(),
            worktime: Default::default(),
        }
    }
}

impl Data {
    pub fn class(&self, id: &str) -> Option<&Class> {
        self.classes.iter().find(|c| c.id == id)
    }
    pub fn school(&self, id: &str) -> Option<&School> {
        self.schools.iter().find(|s| s.id == id)
    }
    pub fn student(&self, id: &str) -> Option<&Student> {
        self.students.iter().find(|s| s.id == id)
    }
    pub fn evaluation(&self, id: &str) -> Option<&Evaluation> {
        self.evaluations.iter().find(|e| e.id == id)
    }

    /// Élèves d'une classe, triés par nom puis prénom.
    pub fn students_of(&self, class_id: &str) -> Vec<&Student> {
        let mut v: Vec<&Student> = self
            .students
            .iter()
            .filter(|s| s.class_id == class_id)
            .collect();
        v.sort_by_key(|s| (s.last_name.to_lowercase(), s.first_name.to_lowercase()));
        v
    }

    /// Évaluations d'une classe, par ordre chronologique.
    pub fn evaluations_of(&self, class_id: &str) -> Vec<&Evaluation> {
        let mut v: Vec<&Evaluation> = self
            .evaluations
            .iter()
            .filter(|e| e.class_id == class_id)
            .collect();
        v.sort_by_key(|e| (e.date, e.title.clone()));
        v
    }

    pub fn grade(&self, evaluation_id: &str, student_id: &str) -> Option<&Grade> {
        self.grades
            .iter()
            .find(|g| g.evaluation_id == evaluation_id && g.student_id == student_id)
    }

    /// Encode (ou efface avec `None`) le résultat d'un élève.
    pub fn set_grade(&mut self, evaluation_id: &str, student_id: &str, value: Option<GradeValue>) {
        let pos = self
            .grades
            .iter()
            .position(|g| g.evaluation_id == evaluation_id && g.student_id == student_id);
        match (pos, value) {
            (Some(i), Some(v)) => self.grades[i].value = v,
            (Some(i), None) => {
                self.grades.remove(i);
            }
            (None, Some(v)) => self.grades.push(Grade {
                evaluation_id: evaluation_id.into(),
                student_id: student_id.into(),
                value: v,
                comment: String::new(),
            }),
            (None, None) => {}
        }
    }

    /// Supprime une classe et tout ce qui en dépend.
    pub fn remove_class(&mut self, class_id: &str) {
        let students: Vec<Id> = self
            .students
            .iter()
            .filter(|s| s.class_id == class_id)
            .map(|s| s.id.clone())
            .collect();
        let evals: Vec<Id> = self
            .evaluations
            .iter()
            .filter(|e| e.class_id == class_id)
            .map(|e| e.id.clone())
            .collect();
        self.grades
            .retain(|g| !students.contains(&g.student_id) && !evals.contains(&g.evaluation_id));
        self.observations.retain(|o| o.class_id != class_id);
        self.students.retain(|s| s.class_id != class_id);
        self.evaluations.retain(|e| e.class_id != class_id);
        self.classes.retain(|c| c.id != class_id);
        for s in &mut self.slots {
            if s.class_id.as_deref() == Some(class_id) {
                s.class_id = None;
            }
        }
        for d in &mut self.documents {
            d.class_ids.retain(|c| c != class_id);
        }
        self.dashboard
            .retain(|w| w.class_id.as_deref() != Some(class_id));
    }

    pub fn remove_student(&mut self, student_id: &str) {
        self.grades.retain(|g| g.student_id != student_id);
        self.contacts.retain(|c| c.student_id != student_id);
        self.observations.retain(|o| o.student_id != student_id);
        self.students.retain(|s| s.id != student_id);
        self.dashboard
            .retain(|w| w.student_id.as_deref() != Some(student_id));
    }

    pub fn remove_evaluation(&mut self, evaluation_id: &str) {
        self.grades.retain(|g| g.evaluation_id != evaluation_id);
        self.evaluations.retain(|e| e.id != evaluation_id);
    }

    /// Nom localisé d'une matière (catalogue ou matière personnalisée).
    pub fn subject_name(&self, id: &str, lang: Lang) -> String {
        if let Some(s) = catalog().subject(id) {
            return s.name.get(lang).to_string();
        }
        self.profile
            .custom_subjects
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    /// Contacts avec les parents d'un élève, du plus récent au plus ancien.
    pub fn contacts_of(&self, student_id: &str) -> Vec<&ParentContact> {
        let mut v: Vec<&ParentContact> = self
            .contacts
            .iter()
            .filter(|c| c.student_id == student_id)
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.at));
        v
    }

    /// Libellé complet d'une classe : « 5e primaire A – École des Tilleuls ».
    pub fn class_label(&self, class_id: &str) -> String {
        match self.class(class_id) {
            Some(c) => match c.school_id.as_deref().and_then(|s| self.school(s)) {
                Some(s) => format!("{} – {}", c.name, s.name),
                None => c.name.clone(),
            },
            None => String::new(),
        }
    }

    /// Lieu d'une plage horaire (implantation de la classe ou de la plage).
    pub fn slot_place(&self, slot: &ScheduleSlot) -> Option<(&School, &Place)> {
        let school_id = slot.school_id.clone().or_else(|| {
            slot.class_id
                .as_deref()
                .and_then(|c| self.class(c))
                .and_then(|c| c.school_id.clone())
        })?;
        self.school(&school_id).map(|s| (s, &s.place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_grade_roundtrip() {
        let mut d = Data::default();
        d.set_grade("e", "s", Some(GradeValue::Score(12.0)));
        d.set_grade("e", "s", Some(GradeValue::Score(14.0)));
        assert_eq!(d.grades.len(), 1);
        assert_eq!(d.grade("e", "s").unwrap().value, GradeValue::Score(14.0));
        d.set_grade("e", "s", None);
        assert!(d.grades.is_empty());
    }

    #[test]
    fn old_files_still_load() {
        // Un fichier minimal (ancienne version) doit se charger avec les valeurs par défaut.
        let d: Data = serde_json::from_str(r#"{"profile":{"display_name":"Mme Dupont"}}"#).unwrap();
        assert_eq!(d.profile.pass_threshold, 0.5);
        assert!(!d.dashboard.is_empty());
    }
}
