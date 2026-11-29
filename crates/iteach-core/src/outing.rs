//! Sorties scolaires : dossier administratif d'une sortie (autorisations
//! parentales, coûts et paiements, accompagnateurs, check-list) et
//! documents imprimables (autorisation avec talon-réponse, liste du jour,
//! suivi des paiements).
//!
//! Les remarques médicales (allergies, médicaments) sont des données
//! sensibles : elles n'apparaissent **que** sur la liste du jour, jamais sur
//! les autorisations remises aux familles. Le taux d'encadrement est une
//! recommandation configurable, pas un avis juridique.

use crate::i18n::{fmt_number, tr, tr_args, weekday_name, Lang};
use crate::learning::needs_of;
use crate::model::{Data, Event, EventKind, Id, Student};
use chrono::Datelike;
use serde::{Deserialize, Serialize};

/// Réponse des parents à l'autorisation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    #[default]
    Pending,
    Yes,
    No,
}

impl Consent {
    /// Passe à l'état suivant : en attente → oui → non → en attente.
    pub fn cycle(self) -> Consent {
        match self {
            Consent::Pending => Consent::Yes,
            Consent::Yes => Consent::No,
            Consent::No => Consent::Pending,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Consent::Pending => "pending",
            Consent::Yes => "yes",
            Consent::No => "no",
        }
    }
    pub fn key(self) -> String {
        format!("outing.consent.{}", self.id())
    }
}

/// Participation d'un élève.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutingPupil {
    pub student_id: Id,
    #[serde(default)]
    pub consent: Consent,
    /// Montant déjà payé (€).
    #[serde(default)]
    pub paid: f64,
    /// Allergies, médicaments… (sensible : liste du jour uniquement).
    #[serde(default)]
    pub medical_note: String,
    #[serde(default = "yes")]
    pub going: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub label: String,
    #[serde(default)]
    pub done: bool,
}

/// Dossier d'une sortie (lié à un `Event` de type sortie).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutingFile {
    pub event_id: Id,
    /// Coût total (car, entrées…) en €.
    #[serde(default)]
    pub cost_total: f64,
    /// Montant par élève imposé (remplace le calcul automatique).
    #[serde(default)]
    pub cost_per_pupil: Option<f64>,
    /// Subside / intervention de l'école ou de l'association de parents (€).
    #[serde(default)]
    pub subsidy: f64,
    #[serde(default)]
    pub pupils: Vec<OutingPupil>,
    /// Accompagnateurs (noms, fonctions).
    #[serde(default)]
    pub supervisors: Vec<String>,
    #[serde(default)]
    pub checklist: Vec<ChecklistItem>,
    #[serde(default)]
    pub meeting_point: String,
    #[serde(default)]
    pub return_time: String,
    #[serde(default)]
    pub emergency_phone: String,
    /// Ce qu'il faut emporter (pique-nique, vêtements…).
    #[serde(default)]
    pub what_to_bring: String,
    /// Nombre d'élèves par adulte (remplace la recommandation par défaut).
    #[serde(default)]
    pub ratio: Option<u32>,
    #[serde(default)]
    pub notes: String,
}

/// Clés de la check-list par défaut.
const DEFAULT_CHECKLIST: [&str; 8] = [
    "outing.chk.bus",
    "outing.chk.direction",
    "outing.chk.forms",
    "outing.chk.payment",
    "outing.chk.firstaid",
    "outing.chk.list",
    "outing.chk.medication",
    "outing.chk.phone",
];

/// Élèves des classes de l'événement, triés par nom.
fn event_students<'a>(data: &'a Data, ev: &Event) -> Vec<&'a Student> {
    let mut v: Vec<&Student> = ev
        .class_ids
        .iter()
        .flat_map(|c| data.students_of(c))
        .collect();
    v.sort_by(|a, b| {
        (a.last_name.to_lowercase(), a.first_name.to_lowercase())
            .cmp(&(b.last_name.to_lowercase(), b.first_name.to_lowercase()))
    });
    v.dedup_by(|a, b| a.id == b.id);
    v
}

/// Dossier existant d'une sortie.
pub fn file<'a>(data: &'a Data, event_id: &str) -> Option<&'a OutingFile> {
    data.outings.iter().find(|f| f.event_id == event_id)
}

/// Crée le dossier (tous les élèves des classes, check-list par défaut dans
/// la langue du profil) ou ajoute les élèves arrivés depuis. Renvoie son
/// index dans `data.outings`, ou `None` si l'événement n'existe pas.
pub fn ensure_file(data: &mut Data, event_id: &str) -> Option<usize> {
    let ev = data.events.iter().find(|e| e.id == event_id)?.clone();
    let ids: Vec<Id> = event_students(data, &ev)
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let lang = data.profile.lang;
    let idx = match data.outings.iter().position(|f| f.event_id == event_id) {
        Some(i) => i,
        None => {
            data.outings.push(OutingFile {
                event_id: event_id.to_string(),
                cost_total: 0.0,
                cost_per_pupil: None,
                subsidy: 0.0,
                pupils: vec![],
                supervisors: vec![],
                checklist: DEFAULT_CHECKLIST
                    .iter()
                    .map(|k| ChecklistItem {
                        label: tr(lang, k),
                        done: false,
                    })
                    .collect(),
                meeting_point: ev.place.label.clone(),
                return_time: String::new(),
                emergency_phone: String::new(),
                what_to_bring: String::new(),
                ratio: None,
                notes: String::new(),
            });
            data.outings.len() - 1
        }
    };
    let f = &mut data.outings[idx];
    for id in ids {
        if !f.pupils.iter().any(|p| p.student_id == id) {
            f.pupils.push(OutingPupil {
                student_id: id,
                consent: Consent::Pending,
                paid: 0.0,
                medical_note: String::new(),
                going: true,
            });
        }
    }
    Some(idx)
}

/// Arrondi au multiple de 0,10 € supérieur.
pub fn round_up_10c(x: f64) -> f64 {
    ((x * 10.0 - 1e-9).ceil() / 10.0).max(0.0)
}

impl OutingFile {
    pub fn going_count(&self) -> usize {
        self.pupils.iter().filter(|p| p.going).count()
    }

    /// Montant demandé par élève : imposé, sinon (coût − subside) / élèves
    /// participants, arrondi aux 0,10 € supérieurs.
    pub fn cost_each(&self) -> f64 {
        if let Some(c) = self.cost_per_pupil {
            return c.max(0.0);
        }
        let n = self.going_count();
        if n == 0 {
            return 0.0;
        }
        round_up_10c(((self.cost_total - self.subsidy) / n as f64).max(0.0))
    }

    /// Total attendu des familles.
    pub fn total_due(&self) -> f64 {
        self.cost_each() * self.going_count() as f64
    }

    /// Total encaissé (élèves participants).
    pub fn total_paid(&self) -> f64 {
        self.pupils.iter().filter(|p| p.going).map(|p| p.paid).sum()
    }

    /// Reste à encaisser pour un élève (jamais négatif).
    pub fn outstanding_of(&self, p: &OutingPupil) -> f64 {
        if p.going {
            (self.cost_each() - p.paid).max(0.0)
        } else {
            0.0
        }
    }

    pub fn total_outstanding(&self) -> f64 {
        self.pupils.iter().map(|p| self.outstanding_of(p)).sum()
    }

    /// (oui, non, en attente) parmi les élèves participants.
    pub fn consent_counts(&self) -> (usize, usize, usize) {
        let c = |k| {
            self.pupils
                .iter()
                .filter(|p| p.going && p.consent == k)
                .count()
        };
        (c(Consent::Yes), c(Consent::No), c(Consent::Pending))
    }

    /// Élèves participants sans autorisation « oui ».
    pub fn missing_consents(&self) -> usize {
        self.going_count() - self.consent_counts().0
    }

    /// Élèves participants ayant une remarque médicale.
    pub fn medical_count(&self) -> usize {
        self.pupils
            .iter()
            .filter(|p| p.going && !p.medical_note.trim().is_empty())
            .count()
    }

    /// Check-list : (faits, total).
    pub fn checklist_progress(&self) -> (usize, usize) {
        (
            self.checklist.iter().filter(|c| c.done).count(),
            self.checklist.len(),
        )
    }

    /// Taux d'encadrement effectif (élèves par adulte).
    pub fn ratio_or(&self, default: u32) -> u32 {
        self.ratio.unwrap_or(default).max(1)
    }

    /// Accompagnateurs requis pour les élèves participants.
    pub fn supervisors_needed(&self, default_ratio: u32) -> usize {
        supervisors_required(self.going_count(), self.ratio_or(default_ratio))
    }
}

/// Recommandation par défaut : 1 adulte pour 15 élèves en primaire, 20 en
/// secondaire (configurable par sortie ; ce n'est pas un avis juridique).
pub fn default_ratio(data: &Data, ev: &Event) -> u32 {
    let primary = ev.class_ids.iter().filter_map(|c| data.class(c)).any(|c| {
        let g = c.group.to_lowercase();
        g.contains("prim") || g.contains("matern") || g.contains("kleuter")
    });
    if primary {
        15
    } else {
        20
    }
}

/// Nombre d'adultes requis : `ceil(élèves / ratio)`, au moins 2 s'il y a des élèves.
pub fn supervisors_required(pupils: usize, ratio: u32) -> usize {
    if pupils == 0 {
        return 0;
    }
    pupils.div_ceil(ratio.max(1) as usize).max(2)
}

/// Élèves participants ayant des besoins d'apprentissage déclarés ou une
/// remarque médicale (attention particulière pendant la sortie).
pub fn special_attention(data: &Data, f: &OutingFile) -> Vec<Id> {
    f.pupils
        .iter()
        .filter(|p| p.going)
        .filter(|p| !p.medical_note.trim().is_empty() || !needs_of(data, &p.student_id).is_empty())
        .map(|p| p.student_id.clone())
        .collect()
}

/// Sorties à venir (≤ `days` jours) dont le dossier existe, avec le nombre
/// d'autorisations manquantes (> 0) : pour les rappels.
pub fn upcoming_missing(data: &Data, today: chrono::NaiveDate, days: i64) -> Vec<(&Event, usize)> {
    data.events
        .iter()
        .filter(|e| e.kind == EventKind::Outing)
        .filter(|e| {
            let d = (e.start.date() - today).num_days();
            (0..=days).contains(&d)
        })
        .filter_map(|e| {
            let f = file(data, &e.id)?;
            let m = f.missing_consents();
            (m > 0).then_some((e, m))
        })
        .collect()
}

// ---------------------------------------------------------------------
// Documents imprimables
// ---------------------------------------------------------------------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn esc_ml(s: &str) -> String {
    esc(s.trim()).replace("\r\n", "\n").replace('\n', "<br>")
}

fn money(lang: Lang, v: f64) -> String {
    format!("{} €", fmt_number(lang, v, 2))
}

fn long_date(lang: Lang, ev: &Event) -> String {
    let d = ev.start.date();
    format!(
        "{} {}",
        weekday_name(lang, d.weekday().number_from_monday() as u8),
        d.format("%d/%m/%Y")
    )
}

fn place_of(ev: &Event) -> String {
    [ev.place.label.trim(), ev.place.address.trim()]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
}

fn classes_of(data: &Data, ev: &Event) -> String {
    ev.class_ids
        .iter()
        .filter_map(|c| data.class(c))
        .map(|c| c.name.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

const STYLE: &str = "body{font-family:system-ui,Arial,sans-serif;color:#111;margin:0;padding:18px;font-size:13px}\
h1{font-size:20px;margin:0 0 4px}h2{font-size:15px;margin:14px 0 6px}\
table{border-collapse:collapse;width:100%}th,td{border:1px solid #999;padding:4px 6px;text-align:left;vertical-align:top}\
th{background:#eee}.slip{page-break-after:always;padding-bottom:12px}.slip:last-child{page-break-after:auto}\
.cut{border-top:2px dashed #555;margin:18px 0 8px;padding-top:4px;font-size:12px;color:#444}\
.line{display:inline-block;border-bottom:1px solid #000;min-width:180px;height:1em}\
.box{display:inline-block;width:12px;height:12px;border:1px solid #000;margin:0 4px -2px 8px}\
.sens{background:#fff4e5}.num{text-align:right;white-space:nowrap}.muted{color:#555}\
@media print{body{padding:0}}";

fn page(lang: Lang, title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>{STYLE}</style></head><body>{body}</body></html>",
        lang.code(),
        esc(title)
    )
}

fn p(lang: Lang, key: &str) -> String {
    tr(lang, &format!("outing.p.{key}"))
}

/// Autorisations parentales avec talon-réponse, une page par élève, dans la
/// langue `lang` choisie pour l'impression. `pending_only` ne garde que les
/// élèves participants dont l'autorisation n'est pas encore « oui ».
/// Aucune donnée médicale n'y figure.
pub fn consent_slips(
    data: &Data,
    f: &OutingFile,
    lang: Lang,
    pending_only: bool,
) -> Option<String> {
    let ev = data.events.iter().find(|e| e.id == f.event_id)?;
    let school = ev
        .class_ids
        .iter()
        .filter_map(|c| data.class(c))
        .find_map(|c| c.school_id.as_deref().and_then(|i| data.school(i)))
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let teacher = data.profile.display_name.clone();
    let class = classes_of(data, ev);
    let place = place_of(ev);
    let depart = ev.start.format("%H:%M").to_string();
    let back = if f.return_time.trim().is_empty() {
        ev.end.format("%H:%M").to_string()
    } else {
        f.return_time.trim().to_string()
    };
    let meeting = if f.meeting_point.trim().is_empty() {
        place.clone()
    } else {
        f.meeting_point.trim().to_string()
    };
    let cost = f.cost_each();
    let mut body = String::new();
    for pu in f
        .pupils
        .iter()
        .filter(|x| x.going && (!pending_only || x.consent != Consent::Yes))
    {
        let Some(s) = data.student(&pu.student_id) else {
            continue;
        };
        let name = format!("{} {}", s.first_name, s.last_name);
        let mut rows = String::new();
        let mut row = |k: &str, v: &str| {
            if !v.trim().is_empty() {
                rows.push_str(&format!(
                    "<tr><th>{}</th><td>{}</td></tr>",
                    esc(&p(lang, k)),
                    esc_ml(v)
                ));
            }
        };
        row("date", &long_date(lang, ev));
        row("place", &place);
        row("meeting", &meeting);
        row("departure", &depart);
        row("return", &back);
        row(
            "cost",
            &if cost > 0.0 {
                money(lang, cost)
            } else {
                p(lang, "free")
            },
        );
        row("bring", &f.what_to_bring);
        row("info", &ev.notes);
        row("phone", &f.emergency_phone);
        body.push_str(&format!(
            "<section class=\"slip\"><p class=\"muted\">{} {}</p><h1>{}</h1><h2>{}</h2>\
<p>{}</p><table>{rows}</table>\
<p>{}</p>\
<div class=\"cut\">✂ {}</div>\
<h2>{}</h2>\
<p>{}</p>\
<p><span class=\"box\"></span> {}<br><span class=\"box\"></span> {}</p>\
<p>{} <span class=\"line\"></span></p>\
<p>{} <span class=\"line\"></span></p>\
<p>{} <span class=\"line\"></span> &nbsp; {} <span class=\"line\" style=\"min-width:260px\"></span></p></section>",
            esc(&school),
            esc(&teacher),
            esc(&p(lang, "title")),
            esc(&ev.title),
            esc(&tr_args(
                lang,
                "outing.p.intro",
                &[("class", class.clone()), ("place", place.clone())]
            )),
            esc(&p(lang, "money_note")),
            esc(&p(lang, "return_slip")),
            esc(&p(lang, "reply")),
            esc(&tr_args(
                lang,
                "outing.p.statement",
                &[("student", name.clone()), ("class", class.clone())]
            )),
            esc(&p(lang, "yes")),
            esc(&p(lang, "no")),
            esc(&p(lang, "med_line")),
            esc(&p(lang, "parent_name")),
            esc(&p(lang, "date_line")),
            esc(&p(lang, "signature")),
        ));
    }
    Some(page(lang, &ev.title, &body))
}

/// Liste du jour : élèves participants, autorisation, remarques médicales
/// (sensibles), besoins d'apprentissage, numéro d'urgence, accompagnateurs.
pub fn day_list(data: &Data, f: &OutingFile, lang: Lang) -> Option<String> {
    let ev = data.events.iter().find(|e| e.id == f.event_id)?;
    let mut rows = String::new();
    let mut n = 0;
    let mut pupils: Vec<(&OutingPupil, &Student)> = f
        .pupils
        .iter()
        .filter(|x| x.going)
        .filter_map(|x| data.student(&x.student_id).map(|s| (x, s)))
        .collect();
    pupils.sort_by_key(|(_, s)| (s.last_name.to_lowercase(), s.first_name.to_lowercase()));
    for (pu, s) in pupils {
        n += 1;
        let needs = needs_of(data, &s.id)
            .iter()
            .map(|x| tr(lang, &x.key()))
            .collect::<Vec<_>>()
            .join(", ");
        let note = pu.medical_note.trim();
        let attn = !note.is_empty() || !needs.is_empty();
        rows.push_str(&format!(
            "<tr{}><td class=\"num\">{n}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><span class=\"box\"></span></td></tr>",
            if attn { " class=\"sens\"" } else { "" },
            esc(&s.full_name()),
            match pu.consent {
                Consent::Yes => "✔".to_string(),
                _ => format!("✘ {}", esc(&tr(lang, &pu.consent.key()))),
            },
            esc_ml(note),
            esc(&needs),
        ));
    }
    let sup = if f.supervisors.is_empty() {
        "—".to_string()
    } else {
        f.supervisors
            .iter()
            .map(|s| esc(s))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let body = format!(
        "<h1>{}</h1><p>{} · {} · {}</p>\
<p><strong>{}</strong> {}<br><strong>{}</strong> {}<br><strong>{}</strong> {}<br><strong>{}</strong> {}</p>\
<table><tr><th>#</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>{rows}</table>\
<p class=\"muted\">🔒 {}</p>",
        esc(&format!("{} — {}", p(lang, "daylist"), ev.title)),
        esc(&long_date(lang, ev)),
        esc(&ev.start.format("%H:%M").to_string()),
        esc(&place_of(ev)),
        esc(&p(lang, "phone")),
        esc(if f.emergency_phone.trim().is_empty() {
            "—"
        } else {
            f.emergency_phone.trim()
        }),
        esc(&p(lang, "supervisors")),
        sup,
        esc(&p(lang, "meeting")),
        esc(&if f.meeting_point.trim().is_empty() {
            place_of(ev)
        } else {
            f.meeting_point.clone()
        }),
        esc(&p(lang, "return")),
        esc(&f.return_time),
        esc(&p(lang, "col_pupil")),
        esc(&p(lang, "col_consent")),
        esc(&p(lang, "col_medical")),
        esc(&p(lang, "col_needs")),
        esc(&p(lang, "col_present")),
        esc(&p(lang, "confidential")),
    );
    Some(page(lang, &ev.title, &body))
}

/// Feuille de suivi des paiements.
pub fn payment_sheet(data: &Data, f: &OutingFile, lang: Lang) -> Option<String> {
    let ev = data.events.iter().find(|e| e.id == f.event_id)?;
    let mut pupils: Vec<(&OutingPupil, &Student)> = f
        .pupils
        .iter()
        .filter(|x| x.going)
        .filter_map(|x| data.student(&x.student_id).map(|s| (x, s)))
        .collect();
    pupils.sort_by_key(|(_, s)| (s.last_name.to_lowercase(), s.first_name.to_lowercase()));
    let mut rows = String::new();
    for (pu, s) in pupils {
        rows.push_str(&format!(
            "<tr><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
            esc(&s.full_name()),
            money(lang, f.cost_each()),
            money(lang, pu.paid),
            money(lang, f.outstanding_of(pu)),
        ));
    }
    rows.push_str(&format!(
        "<tr><th>{}</th><th class=\"num\">{}</th><th class=\"num\">{}</th><th class=\"num\">{}</th></tr>",
        esc(&p(lang, "total")),
        money(lang, f.total_due()),
        money(lang, f.total_paid()),
        money(lang, f.total_outstanding()),
    ));
    let body = format!(
        "<h1>{}</h1><p>{} · {}</p>\
<p>{}: {} · {}: {} · {}: {}</p>\
<table><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>{rows}</table>",
        esc(&format!("{} — {}", p(lang, "payments"), ev.title)),
        esc(&long_date(lang, ev)),
        esc(&classes_of(data, ev)),
        esc(&p(lang, "total_cost")),
        money(lang, f.cost_total),
        esc(&p(lang, "subsidy")),
        money(lang, f.subsidy),
        esc(&p(lang, "cost_each")),
        money(lang, f.cost_each()),
        esc(&p(lang, "col_pupil")),
        esc(&p(lang, "due")),
        esc(&p(lang, "paid")),
        esc(&p(lang, "outstanding")),
    );
    Some(page(lang, &ev.title, &body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_data;
    use crate::model::{new_id, Place};
    use chrono::NaiveDate;

    fn setup() -> (Data, String) {
        let mut d = demo_data(Lang::Fr);
        d.outings.clear(); // la démo contient déjà un dossier de sortie
        let class = d.classes[0].id.clone();
        let id = new_id();
        d.events.push(Event {
            id: id.clone(),
            title: "Musée <Z>".into(),
            kind: EventKind::Outing,
            start: NaiveDate::from_ymd_opt(2026, 12, 4)
                .unwrap()
                .and_hms_opt(8, 30, 0)
                .unwrap(),
            end: NaiveDate::from_ymd_opt(2026, 12, 4)
                .unwrap()
                .and_hms_opt(15, 30, 0)
                .unwrap(),
            place: Place {
                label: "Musée".into(),
                ..Default::default()
            },
            class_ids: vec![class],
            notes: String::new(),
        });
        (d, id)
    }

    #[test]
    fn creates_file_with_pupils_and_checklist() {
        let (mut d, id) = setup();
        let n = event_students(&d, &d.events.last().unwrap().clone()).len();
        assert!(n > 0);
        let i = ensure_file(&mut d, &id).unwrap();
        assert_eq!(d.outings[i].pupils.len(), n);
        assert_eq!(d.outings[i].checklist.len(), DEFAULT_CHECKLIST.len());
        assert!(!d.outings[i].checklist[0].label.starts_with("outing."));
        // Idempotent.
        ensure_file(&mut d, &id);
        assert_eq!(d.outings.len(), 1);
        assert_eq!(d.outings[0].pupils.len(), n);
        assert!(ensure_file(&mut d, "nope").is_none());
    }

    #[test]
    fn cost_rounding_and_totals() {
        let (mut d, id) = setup();
        ensure_file(&mut d, &id);
        let f = &mut d.outings[0];
        f.pupils.truncate(3);
        f.cost_total = 100.0;
        f.subsidy = 10.0;
        assert!((f.cost_each() - 30.0).abs() < 1e-9);
        f.cost_total = 100.0;
        f.subsidy = 0.0;
        assert!((f.cost_each() - 33.4).abs() < 1e-9);
        f.cost_per_pupil = Some(20.0);
        assert!((f.total_due() - 60.0).abs() < 1e-9);
        f.pupils[0].paid = 25.0;
        f.pupils[1].paid = 5.0;
        assert!((f.total_paid() - 30.0).abs() < 1e-9);
        assert!((f.total_outstanding() - 35.0).abs() < 1e-9);
        f.pupils[2].going = false;
        assert!((f.cost_each() - 20.0).abs() < 1e-9);
        assert_eq!(f.going_count(), 2);
    }

    #[test]
    fn supervisors_and_consents() {
        assert_eq!(supervisors_required(0, 15), 0);
        assert_eq!(supervisors_required(5, 15), 2);
        assert_eq!(supervisors_required(31, 15), 3);
        assert_eq!(supervisors_required(40, 20), 2);
        assert_eq!(supervisors_required(41, 20), 3);
        assert_eq!(Consent::Pending.cycle().cycle().cycle(), Consent::Pending);
        let (mut d, id) = setup();
        ensure_file(&mut d, &id);
        let f = &mut d.outings[0];
        let n = f.going_count();
        f.pupils[0].consent = Consent::Yes;
        f.pupils[1].consent = Consent::No;
        assert_eq!(f.consent_counts(), (1, 1, n - 2));
        assert_eq!(f.missing_consents(), n - 1);
        let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let up = upcoming_missing(&d, today, 7);
        assert_eq!(up.len(), 1);
        assert!(upcoming_missing(&d, today, 2).is_empty());
    }

    #[test]
    fn medical_notes_only_on_day_list() {
        let (mut d, id) = setup();
        ensure_file(&mut d, &id);
        d.outings[0].pupils[0].medical_note = "Allergie <arachides>".into();
        d.outings[0].emergency_phone = "0470 00 00 00".into();
        let f = d.outings[0].clone();
        assert_eq!(f.medical_count(), 1);
        assert!(special_attention(&d, &f).contains(&f.pupils[0].student_id));
        for lang in Lang::ALL {
            let slips = consent_slips(&d, &f, lang, false).unwrap();
            assert!(!slips.contains("arachides"));
            assert!(slips.contains("Musée &lt;Z&gt;"));
            assert!(!slips.contains("outing."), "clé non traduite ({lang:?})");
            let list = day_list(&d, &f, lang).unwrap();
            assert!(list.contains("Allergie &lt;arachides&gt;"));
            assert!(list.contains("0470 00 00 00"));
            assert!(!list.contains("outing."));
            let pay = payment_sheet(&d, &f, lang).unwrap();
            assert!(!pay.contains("arachides"));
            assert!(!pay.contains("outing."));
        }
    }

    #[test]
    fn slips_pending_only() {
        let (mut d, id) = setup();
        ensure_file(&mut d, &id);
        let f = &mut d.outings[0];
        for p in f.pupils.iter_mut() {
            p.consent = Consent::Yes;
        }
        f.pupils[0].consent = Consent::Pending;
        let f = f.clone();
        let html = consent_slips(&d, &f, Lang::Nl, true).unwrap();
        assert_eq!(html.matches("class=\"slip\"").count(), 1);
        let all = consent_slips(&d, &f, Lang::Nl, false).unwrap();
        assert_eq!(all.matches("class=\"slip\"").count(), f.pupils.len());
    }
}
