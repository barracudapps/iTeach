//! État global de l'application, partagé par contexte Dioxus.

use dioxus::prelude::*;
use iteach_core::i18n::{self, Lang};
use iteach_core::model::Data;
use iteach_core::online::Release;
use iteach_core::storage::Store;

/// Pages de l'application.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Dashboard,
    Classes,
    Class(String),
    Student(String),
    Grades(Option<String>),
    Documents,
    Generator,
    Planning,
    Agenda,
    InClass,
    Attendance,
    Behaviour,
    Journal,
    Worktime,
    Meetings,
    Progression,
    Substitute,
    Direction,
    Settings,
}

impl Page {
    /// Page initiale (variable `ITEACH_PAGE`, utilisée pour les captures d'écran).
    pub fn from_env(data: &iteach_core::model::Data) -> Page {
        match std::env::var("ITEACH_PAGE").unwrap_or_default().as_str() {
            "class" => data
                .classes
                .first()
                .map(|c| Page::Class(c.id.clone()))
                .unwrap_or(Page::Classes),
            "student" => data
                .students
                .first()
                .map(|s| Page::Student(s.id.clone()))
                .unwrap_or(Page::Classes),
            "encode" => data
                .evaluations
                .last()
                .map(|e| Page::Grades(Some(e.id.clone())))
                .unwrap_or(Page::Grades(None)),
            "rubric" => data
                .rubrics
                .iter()
                .find_map(|r| r.evaluation_ids.first())
                .map(|e| Page::Grades(Some(e.clone())))
                .unwrap_or(Page::Grades(None)),
            "pia" => data
                .pias
                .first()
                .map(|p| Page::Student(p.student_id.clone()))
                .unwrap_or(Page::Classes),
            "classes" => Page::Classes,
            "grades" => Page::Grades(None),
            "documents" => Page::Documents,
            "generator" => Page::Generator,
            "planning" => Page::Planning,
            "live" => Page::InClass,
            "attendance" => Page::Attendance,
            "behaviour" => Page::Behaviour,
            "journal" => Page::Journal,
            "worktime" => Page::Worktime,
            "meetings" => Page::Meetings,
            "progression" => Page::Progression,
            "substitute" => Page::Substitute,
            "agenda" => Page::Agenda,
            "direction" => Page::Direction,
            "settings" => Page::Settings,
            _ => Page::Dashboard,
        }
    }

    /// Entrée de menu à mettre en évidence.
    pub fn nav_root(&self) -> &'static str {
        match self {
            Page::Dashboard => "dashboard",
            Page::Classes | Page::Class(_) | Page::Student(_) => "classes",
            Page::Grades(_) => "grades",
            Page::Documents => "documents",
            Page::Generator => "generator",
            Page::Planning => "planning",
            Page::InClass => "live",
            Page::Attendance => "attendance",
            Page::Behaviour => "behaviour",
            Page::Journal => "journal",
            Page::Worktime => "worktime",
            Page::Meetings => "meetings",
            Page::Progression => "progression",
            Page::Substitute => "substitute",
            Page::Agenda => "agenda",
            Page::Direction => "direction",
            Page::Settings => "settings",
        }
    }
}

/// Version distante proposée à l'utilisateur (synchronisation par dossier).
#[derive(Clone, Debug, PartialEq)]
pub struct RemotePrompt {
    pub header: iteach_core::sync::SyncHeader,
    /// Des modifications locales non synchronisées existent aussi.
    pub conflict: bool,
}

/// État d'exécution des sauvegardes automatiques et de la synchronisation.
#[derive(Clone, Debug, Default)]
pub struct SyncRuntime {
    /// État persistant (`sync-state.json`).
    pub state: iteach_core::sync::SyncState,
    pub prompt: Option<RemotePrompt>,
    pub last_attempt: Option<chrono::DateTime<chrono::Utc>>,
    /// Un envoi / une vérification est en cours.
    pub busy: bool,
    pub backup_busy: bool,
    pub started: bool,
    /// Dernier message d'erreur (code ou texte) de la synchronisation.
    pub error: Option<String>,
    /// Dernier en-tête distant observé.
    pub remote: Option<iteach_core::sync::SyncHeader>,
    pub ticks: u64,
}

/// Offre de points en cours : serveur local à usage unique (arrêté à la suppression).
#[derive(Clone)]
pub struct ActiveOffer {
    pub id: String,
    pub class: String,
    pub link: String,
    pub server: std::sync::Arc<std::sync::Mutex<iteach_core::exchange_server::OneShotServer>>,
}

impl PartialEq for ActiveOffer {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// Échange de points : offres en cours (non persistées, elles s'éteignent avec l'application).
#[derive(Clone, Default)]
pub struct ExchangeRuntime {
    pub offers: Vec<ActiveOffer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub message: String,
    pub error: bool,
    pub id: u64,
    /// Propose « Annuler » (restaure l'instantané `AppState::undo`).
    pub undo: bool,
}

/// Contexte applicatif. Toutes les valeurs sont des signaux (`Copy`).
#[derive(Clone, Copy)]
pub struct AppState {
    pub data: Signal<Data>,
    pub page: Signal<Page>,
    pub store: Signal<Store>,
    pub toast: Signal<Option<Toast>>,
    pub update: Signal<Option<Release>>,
    /// Données chiffrées en attente du mot de passe.
    pub locked: Signal<bool>,
    /// Horaire reçu par lien (iteach://…), en attente de confirmation.
    pub pending_import: Signal<Option<iteach_core::share::SharedSchedule>>,
    /// Demande ou offre de points reçue par lien, en attente de décision.
    pub pending_link: Signal<Option<iteach_core::exchange::Link>>,
    /// Relevé reçu (offre ou fichier), en attente du choix du mode d'import.
    pub incoming_gradebook: Signal<Option<iteach_core::exchange::Gradebook>>,
    /// Offres de points en cours.
    pub exchange: Signal<ExchangeRuntime>,
    /// Horloge de l'application (incrémentée toutes les 30 s : rappels).
    pub tick: Signal<u64>,
    /// Étape de la visite guidée en cours (None = pas de visite).
    pub tour: Signal<Option<usize>>,
    /// Instantané des données avant la dernière suppression (annulation).
    pub undo: Signal<Option<Data>>,
    /// Sauvegardes automatiques et synchronisation.
    pub sync: Signal<SyncRuntime>,
}

impl AppState {
    pub fn lang(&self) -> Lang {
        self.data.read().profile.lang
    }

    pub fn t(&self, key: &str) -> String {
        i18n::tr(self.lang(), key)
    }

    pub fn ta(&self, key: &str, args: &[(&str, String)]) -> String {
        i18n::tr_args(self.lang(), key, args)
    }

    pub fn go(&self, page: Page) {
        let mut p = self.page;
        p.set(page);
        // Revenir en haut de la page lors d'un changement d'écran.
        document::eval("document.querySelector('main')?.scrollTo(0,0)");
    }

    /// Modifie les données puis les enregistre.
    pub fn mutate(&self, f: impl FnOnce(&mut Data)) {
        let mut data = self.data;
        f(&mut data.write());
        self.save();
    }

    /// Traite un lien iteach:// (ou un SMS qui en contient un) : demande confirmation.
    pub fn open_link(&self, text: &str) {
        use iteach_core::exchange::Link;
        match iteach_core::exchange::decode_link(text) {
            Ok(Link::Schedule(s)) => {
                let mut p = self.pending_import;
                p.set(Some(s));
            }
            Ok(link) => {
                let mut p = self.pending_link;
                p.set(Some(link));
            }
            Err(e) => self.error(format!("{} ({e})", self.t("import.invalid_link"))),
        }
    }

    pub fn save(&self) {
        if (self.locked)() {
            return;
        }
        let result = self.store.read().save(&self.data.read());
        match result {
            Ok(()) => crate::pages::sync::after_save(self),
            Err(e) => self.error(format!("{} ({e})", self.t("toast.save_error"))),
        }
    }

    /// Suppression annulable : instantané, modification, toast « Annuler ».
    pub fn mutate_undoable(&self, message: impl Into<String>, f: impl FnOnce(&mut Data)) {
        let mut undo = self.undo;
        undo.set(Some(self.data.peek().clone()));
        self.mutate(f);
        self.show_with(message.into(), false, true);
    }

    /// Restaure les données d'avant la dernière suppression.
    pub fn undo_last(&self) {
        let mut undo = self.undo;
        if let Some(previous) = undo.take() {
            let mut data = self.data;
            data.set(previous);
            self.save();
            let mut toast = self.toast;
            toast.set(None);
            self.notify(self.t("toast.undone"));
        }
    }

    fn show(&self, message: String, error: bool) {
        self.show_with(message, error, false);
    }

    fn show_with(&self, message: String, error: bool, undo: bool) {
        let mut toast = self.toast;
        let id = toast.peek().as_ref().map(|t| t.id + 1).unwrap_or(1);
        toast.set(Some(Toast {
            message,
            error,
            id,
            undo,
        }));
        spawn(async move {
            crate::platform::sleep_ms(if error {
                7000
            } else if undo {
                8000
            } else {
                3500
            })
            .await;
            if toast.peek().as_ref().map(|t| t.id) == Some(id) {
                toast.set(None);
            }
        });
    }

    pub fn notify(&self, message: impl Into<String>) {
        self.show(message.into(), false);
    }

    /// Notification avec bouton « Annuler » (restaure `undo`).
    pub fn notify_undoable(&self, message: impl Into<String>) {
        self.show_with(message.into(), false, true);
    }

    pub fn error(&self, message: impl Into<String>) {
        self.show(message.into(), true);
    }
}

pub fn use_app() -> AppState {
    use_context::<AppState>()
}
