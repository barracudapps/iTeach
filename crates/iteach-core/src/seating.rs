//! Plan de classe : disposition des places et placement des élèves.
//!
//! Les plans sont stockés à part (`seating.json`, chiffré si les données le
//! sont) : le modèle de données n'est pas modifié. La rangée 0 est la plus
//! proche du tableau.

use crate::i18n::{tr, Lang};
use crate::learning::LearningNeed;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MAX_SIDE: u8 = 12;

/// Contraintes de placement choisies par l'enseignant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Constraints {
    /// Paires d'élèves à ne pas placer côte à côte (voisinage à 8 cases).
    #[serde(default)]
    pub separate: Vec<(String, String)>,
    /// Élèves à placer devant (en plus de ceux dont les besoins l'exigent).
    #[serde(default)]
    pub front: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatingPlan {
    pub rows: u8,
    pub cols: u8,
    /// Identifiants d'élèves, ligne par ligne (rangée 0 = devant).
    pub seats: Vec<Option<String>>,
    /// Cases sans bureau (allées).
    pub disabled: Vec<bool>,
    /// Bureau / tableau affiché en haut (sinon en bas).
    pub teacher_front: bool,
    #[serde(default)]
    pub constraints: Constraints,
}

impl Default for SeatingPlan {
    fn default() -> Self {
        SeatingPlan::new(4, 6)
    }
}

impl SeatingPlan {
    pub fn new(rows: u8, cols: u8) -> SeatingPlan {
        let (rows, cols) = (rows.clamp(1, MAX_SIDE), cols.clamp(1, MAX_SIDE));
        let n = rows as usize * cols as usize;
        SeatingPlan {
            rows,
            cols,
            seats: vec![None; n],
            disabled: vec![false; n],
            teacher_front: true,
            constraints: Constraints::default(),
        }
    }

    /// Répare un plan incohérent (fichier modifié à la main).
    pub fn normalize(&mut self) {
        self.rows = self.rows.clamp(1, MAX_SIDE);
        self.cols = self.cols.clamp(1, MAX_SIDE);
        let n = self.cell_count();
        self.seats.resize(n, None);
        self.disabled.resize(n, false);
        let mut seen = HashSet::new();
        for i in 0..n {
            if self.disabled[i] {
                self.seats[i] = None;
            }
            if let Some(id) = &self.seats[i] {
                if !seen.insert(id.clone()) {
                    self.seats[i] = None;
                }
            }
        }
    }

    pub fn cell_count(&self) -> usize {
        self.rows as usize * self.cols as usize
    }

    pub fn idx(&self, row: usize, col: usize) -> usize {
        row * self.cols as usize + col
    }

    /// Nombre de bureaux disponibles.
    pub fn desks(&self) -> usize {
        self.disabled.iter().filter(|d| !**d).count()
    }

    /// Redimensionne en conservant les places existantes ; les élèves des
    /// cases supprimées redeviennent « non placés ».
    pub fn resize(&mut self, rows: u8, cols: u8) {
        let (rows, cols) = (rows.clamp(1, MAX_SIDE), cols.clamp(1, MAX_SIDE));
        let mut seats = vec![None; rows as usize * cols as usize];
        let mut disabled = vec![false; seats.len()];
        for r in 0..rows.min(self.rows) as usize {
            for c in 0..cols.min(self.cols) as usize {
                let (old, new) = (self.idx(r, c), r * cols as usize + c);
                seats[new] = self.seats.get(old).cloned().flatten();
                disabled[new] = self.disabled.get(old).copied().unwrap_or(false);
            }
        }
        self.rows = rows;
        self.cols = cols;
        self.seats = seats;
        self.disabled = disabled;
    }

    /// Bascule une case entre bureau et allée (l'élève éventuel est retiré).
    pub fn toggle_disabled(&mut self, idx: usize) {
        if idx < self.disabled.len() {
            self.disabled[idx] = !self.disabled[idx];
            if self.disabled[idx] {
                self.seats[idx] = None;
            }
        }
    }

    pub fn position_of(&self, id: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.as_deref() == Some(id))
    }

    /// Échange le contenu de deux cases (ignoré si l'une est une allée).
    pub fn swap_cells(&mut self, a: usize, b: usize) {
        if a < self.seats.len() && b < self.seats.len() && !self.disabled[a] && !self.disabled[b] {
            self.seats.swap(a, b);
        }
    }

    /// Place un élève (déjà placé ou non) sur une case ; l'occupant est
    /// échangé s'il s'agit d'un déplacement, sinon il redevient non placé.
    pub fn place(&mut self, id: &str, target: usize) {
        if target >= self.seats.len() || self.disabled[target] {
            return;
        }
        match self.position_of(id) {
            Some(from) => self.seats.swap(from, target),
            None => self.seats[target] = Some(id.to_string()),
        }
    }

    pub fn unplace(&mut self, id: &str) {
        if let Some(i) = self.position_of(id) {
            self.seats[i] = None;
        }
    }

    /// Retire les élèves qui ne sont plus dans la classe.
    pub fn retain_students(&mut self, ids: &HashSet<String>) {
        for s in &mut self.seats {
            if s.as_ref().is_some_and(|id| !ids.contains(id)) {
                *s = None;
            }
        }
        self.constraints
            .separate
            .retain(|(a, b)| ids.contains(a) && ids.contains(b));
        self.constraints.front.retain(|a| ids.contains(a));
    }

    pub fn add_separate(&mut self, a: &str, b: &str) {
        let known = self
            .constraints
            .separate
            .iter()
            .any(|(x, y)| (x == a && y == b) || (x == b && y == a));
        if a != b && !a.is_empty() && !b.is_empty() && !known {
            self.constraints.separate.push((a.into(), b.into()));
        }
    }

    pub fn toggle_front(&mut self, id: &str) {
        let f = &mut self.constraints.front;
        if let Some(p) = f.iter().position(|x| x == id) {
            f.remove(p);
        } else {
            f.push(id.to_string());
        }
    }

    /// Ordre d'affichage des rangées (la rangée 0 reste proche du tableau).
    pub fn display_rows(&self) -> Vec<usize> {
        let rows: Vec<usize> = (0..self.rows as usize).collect();
        if self.teacher_front {
            rows
        } else {
            rows.into_iter().rev().collect()
        }
    }
}

/// Élève tel que vu par le placement automatique.
#[derive(Clone, Debug, PartialEq)]
pub struct StudentInfo {
    pub id: String,
    pub name: String,
    pub average: Option<f64>,
    pub needs: Vec<LearningNeed>,
}

impl StudentInfo {
    /// Besoins qui imposent une place à l'avant.
    pub fn needs_front(&self) -> bool {
        self.needs.iter().any(|n| {
            matches!(
                n,
                LearningNeed::LowVision | LearningNeed::HearingImpairment | LearningNeed::Adhd
            )
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceMode {
    Alphabetical,
    Random,
    /// Hétérogène selon la moyenne : voisins alternativement forts et faibles.
    Mixed,
    /// Tous les élèves à besoins d'abord (devant), puis les autres.
    FrontNeeds,
}

/// Cases voisines (8 directions).
pub fn neighbours(rows: usize, cols: usize, idx: usize) -> Vec<usize> {
    let (r, c) = ((idx / cols) as i64, (idx % cols) as i64);
    let mut v = Vec::new();
    for dr in -1..=1i64 {
        for dc in -1..=1i64 {
            let (nr, nc) = (r + dr, c + dc);
            if (dr, dc) != (0, 0) && nr >= 0 && nc >= 0 && nr < rows as i64 && nc < cols as i64 {
                v.push((nr * cols as i64 + nc) as usize);
            }
        }
    }
    v
}

fn adjacent(cols: usize, a: usize, b: usize) -> bool {
    let (ar, ac, br, bc) = (a / cols, a % cols, b / cols, b % cols);
    a != b && ar.abs_diff(br) <= 1 && ac.abs_diff(bc) <= 1
}

fn count_violations(seats: &[Option<String>], cols: usize, separate: &[(String, String)]) -> usize {
    let pos = |id: &str| seats.iter().position(|s| s.as_deref() == Some(id));
    separate
        .iter()
        .filter(|(a, b)| matches!((pos(a), pos(b)), (Some(x), Some(y)) if adjacent(cols, x, y)))
        .count()
}

/// Paires « à séparer » actuellement voisines dans le plan.
pub fn violations(plan: &SeatingPlan, constraints: &Constraints) -> Vec<(String, String)> {
    let cols = plan.cols as usize;
    let pos = |id: &str| plan.position_of(id);
    constraints
        .separate
        .iter()
        .filter(|(a, b)| matches!((pos(a), pos(b)), (Some(x), Some(y)) if adjacent(cols, x, y)))
        .cloned()
        .collect()
}

fn by_name(list: &mut [&StudentInfo]) {
    list.sort_by_key(|s| (s.name.to_lowercase(), s.id.clone()));
}

/// Ordonne un groupe selon le mode.
fn order_group<'a>(
    mut list: Vec<&'a StudentInfo>,
    mode: PlaceMode,
    rng: &mut Rng,
) -> Vec<&'a StudentInfo> {
    match mode {
        PlaceMode::Alphabetical => by_name(&mut list),
        PlaceMode::Random => {
            by_name(&mut list);
            rng.shuffle(&mut list);
        }
        PlaceMode::Mixed => {
            by_name(&mut list);
            let mean = {
                let v: Vec<f64> = list.iter().filter_map(|s| s.average).collect();
                if v.is_empty() {
                    0.0
                } else {
                    v.iter().sum::<f64>() / v.len() as f64
                }
            };
            // Du plus fort au plus faible (sans note : moyenne du groupe).
            list.sort_by(|a, b| {
                let (x, y) = (a.average.unwrap_or(mean), b.average.unwrap_or(mean));
                y.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Equal)
            });
            let (mut lo, mut hi) = (0usize, list.len());
            let mut out = Vec::with_capacity(list.len());
            let mut strong = true;
            while lo < hi {
                if strong {
                    out.push(list[lo]);
                    lo += 1;
                } else {
                    hi -= 1;
                    out.push(list[hi]);
                }
                strong = !strong;
            }
            list = out;
        }
        PlaceMode::FrontNeeds => {
            by_name(&mut list);
            let (mut needy, rest): (Vec<_>, Vec<_>) =
                list.into_iter().partition(|s| !s.needs.is_empty());
            needy.extend(rest);
            list = needy;
        }
    }
    list
}

/// Placement automatique. Renvoie les places (ligne par ligne).
/// Les élèves en surnombre restent non placés.
pub fn auto_place(
    students: &[StudentInfo],
    rows: usize,
    cols: usize,
    disabled: &[bool],
    mode: PlaceMode,
    seed: u64,
) -> Vec<Option<String>> {
    auto_place_with(
        students,
        rows,
        cols,
        disabled,
        mode,
        seed,
        &Constraints::default(),
    )
}

/// Comme [`auto_place`], avec les contraintes explicites de l'enseignant.
pub fn auto_place_with(
    students: &[StudentInfo],
    rows: usize,
    cols: usize,
    disabled: &[bool],
    mode: PlaceMode,
    seed: u64,
    constraints: &Constraints,
) -> Vec<Option<String>> {
    let n = rows * cols;
    let mut seats: Vec<Option<String>> = vec![None; n];
    let cells: Vec<usize> = (0..n)
        .filter(|i| !disabled.get(*i).copied().unwrap_or(false))
        .collect();
    let mut rng = Rng::new(seed);
    let (front, rest): (Vec<&StudentInfo>, Vec<&StudentInfo>) = students
        .iter()
        .partition(|s| s.needs_front() || constraints.front.contains(&s.id));
    let front_count = front.len().min(cells.len());
    let mut ordered = order_group(front, mode, &mut rng);
    ordered.extend(order_group(rest, mode, &mut rng));
    for (cell, s) in cells.iter().zip(&ordered) {
        seats[*cell] = Some(s.id.clone());
    }
    // Rangée la plus profonde autorisée aux élèves « devant ».
    let limit = front_count
        .checked_sub(1)
        .map(|k| cells[k] / cols)
        .unwrap_or(0);
    let is_front: HashSet<&str> = students
        .iter()
        .filter(|s| s.needs_front() || constraints.front.contains(&s.id))
        .map(|s| s.id.as_str())
        .collect();
    // Réparation locale : échanges qui réduisent les voisinages interdits.
    for _ in 0..8 {
        let before = count_violations(&seats, cols, &constraints.separate);
        if before == 0 {
            break;
        }
        for (a, b) in &constraints.separate {
            let pos =
                |s: &[Option<String>], id: &str| s.iter().position(|x| x.as_deref() == Some(id));
            let (Some(pa), Some(pb)) = (pos(&seats, a), pos(&seats, b)) else {
                continue;
            };
            if !adjacent(cols, pa, pb) {
                continue;
            }
            for mover in [pb, pa] {
                let id = seats[mover].clone().unwrap_or_default();
                let cur = count_violations(&seats, cols, &constraints.separate);
                let mut done = false;
                for &c in &cells {
                    if c == mover {
                        continue;
                    }
                    let other = seats[c].clone();
                    let ok_front =
                        |who: &str, to: usize| !is_front.contains(who) || to / cols <= limit;
                    if !ok_front(&id, c) || other.as_deref().is_some_and(|o| !ok_front(o, mover)) {
                        continue;
                    }
                    seats.swap(mover, c);
                    if count_violations(&seats, cols, &constraints.separate) < cur {
                        done = true;
                        break;
                    }
                    seats.swap(mover, c);
                }
                if done {
                    break;
                }
            }
        }
        if count_violations(&seats, cols, &constraints.separate) >= before {
            break;
        }
    }
    seats
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CSS: &str = r#"
@page { size: A4 landscape; margin: 12mm; }
* { box-sizing: border-box; }
body { font-family: system-ui, "Segoe UI", Arial, sans-serif; color: #111; margin: 0; }
h1 { font-size: 18pt; margin: 0 0 6mm; text-align: center; }
.board { background: #2f4f3e; color: #fff; text-align: center; padding: 3mm; border-radius: 2mm; font-weight: 600; letter-spacing: .08em; margin: 0 auto 6mm; width: 60%; }
.board.bottom { margin: 6mm auto 0; }
.grid { display: grid; gap: 3mm; }
.desk { border: 1.5px solid #333; border-radius: 2mm; min-height: 17mm; display: flex; align-items: center; justify-content: center; text-align: center; padding: 1.5mm; font-size: 11pt; font-weight: 600; word-break: break-word; }
.desk.empty { border-style: dashed; border-color: #aaa; background: #f0f0f0; }
.desk.none { border: none; background: transparent; }
"#;

/// Plan imprimable (A4 paysage) : grille, tableau côté « devant ».
pub fn render_html(
    plan: &SeatingPlan,
    names: &HashMap<String, String>,
    title: &str,
    lang: Lang,
) -> String {
    let board = format!(
        "<div class=\"board{}\">{}</div>",
        if plan.teacher_front { "" } else { " bottom" },
        esc(&tr(lang, "seating.board"))
    );
    let mut grid = format!(
        "<div class=\"grid\" style=\"grid-template-columns: repeat({}, 1fr)\">",
        plan.cols
    );
    for r in plan.display_rows() {
        for c in 0..plan.cols as usize {
            let i = plan.idx(r, c);
            if plan.disabled.get(i).copied().unwrap_or(false) {
                grid.push_str("<div class=\"desk none\"></div>");
            } else {
                match plan.seats.get(i).cloned().flatten() {
                    Some(id) => {
                        let name = names.get(&id).map(String::as_str).unwrap_or("?");
                        grid.push_str(&format!("<div class=\"desk\">{}</div>", esc(name)));
                    }
                    None => grid.push_str("<div class=\"desk empty\"></div>"),
                }
            }
        }
    }
    grid.push_str("</div>");
    let body = if plan.teacher_front {
        format!("{board}{grid}")
    } else {
        format!("{grid}{board}")
    };
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>{CSS}</style></head><body><h1>{}</h1>{body}</body></html>",
        lang.code(),
        esc(title),
        esc(title)
    )
}

// ---------------------------------------------------------------- stockage

/// Plans de classe par identifiant de classe. Ils sont enregistrés dans
/// `Data::seating` : même fichier, même chiffrement et mêmes sauvegardes que
/// le reste des données (pas de fichier séparé à protéger).
pub type Plans = HashMap<String, SeatingPlan>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    fn info(i: usize, avg: f64, needs: Vec<LearningNeed>) -> StudentInfo {
        StudentInfo {
            id: format!("s{i}"),
            name: format!("Élève {i:02}"),
            average: Some(avg),
            needs,
        }
    }

    fn class(n: usize) -> Vec<StudentInfo> {
        (0..n)
            .map(|i| {
                let needs = match i {
                    3 => vec![LearningNeed::LowVision],
                    7 => vec![LearningNeed::Adhd],
                    11 => vec![LearningNeed::HearingImpairment],
                    _ => vec![],
                };
                info(i, (i * 7 % 20) as f64, needs)
            })
            .collect()
    }

    const MODES: [PlaceMode; 4] = [
        PlaceMode::Alphabetical,
        PlaceMode::Random,
        PlaceMode::Mixed,
        PlaceMode::FrontNeeds,
    ];

    #[test]
    fn everyone_placed_once() {
        let st = class(20);
        let mut disabled = vec![false; 30];
        disabled[2] = true;
        disabled[8] = true;
        for mode in MODES {
            let seats = auto_place(&st, 5, 6, &disabled, mode, 5);
            let ids: Vec<&String> = seats.iter().flatten().collect();
            assert_eq!(ids.len(), 20);
            assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 20);
            assert!(seats[2].is_none() && seats[8].is_none());
        }
    }

    #[test]
    fn overflow_leaves_extra_unplaced() {
        let seats = auto_place(&class(10), 2, 3, &[false; 6], PlaceMode::Random, 1);
        assert_eq!(seats.iter().flatten().count(), 6);
    }

    #[test]
    fn needs_go_to_front() {
        let st = class(24);
        for mode in MODES {
            let seats = auto_place(&st, 4, 6, &[false; 24], mode, 9);
            for id in ["s3", "s7", "s11"] {
                let p = seats.iter().position(|s| s.as_deref() == Some(id)).unwrap();
                assert!(p / 6 <= 1, "{id} rangée {} ({mode:?})", p / 6);
            }
        }
    }

    #[test]
    fn explicit_front() {
        let st = class(24);
        let c = Constraints {
            front: vec!["s20".into()],
            ..Default::default()
        };
        let seats = auto_place_with(&st, 4, 6, &[false; 24], PlaceMode::Alphabetical, 0, &c);
        let p = seats
            .iter()
            .position(|s| s.as_deref() == Some("s20"))
            .unwrap();
        assert!(p / 6 <= 1);
    }

    #[test]
    fn separated_not_adjacent() {
        let st = class(24);
        let c = Constraints {
            separate: vec![
                ("s0".into(), "s1".into()),
                ("s4".into(), "s5".into()),
                ("s12".into(), "s13".into()),
            ],
            ..Default::default()
        };
        for mode in MODES {
            for seed in 0..5 {
                let seats = auto_place_with(&st, 4, 6, &[false; 24], mode, seed, &c);
                let mut plan = SeatingPlan::new(4, 6);
                plan.seats = seats;
                assert!(violations(&plan, &c).is_empty(), "{mode:?} seed {seed}");
            }
        }
    }

    #[test]
    fn deterministic_and_mixed_alternates() {
        let st = class(24);
        for mode in MODES {
            assert_eq!(
                auto_place(&st, 4, 6, &[false; 24], mode, 42),
                auto_place(&st, 4, 6, &[false; 24], mode, 42)
            );
        }
        assert_ne!(
            auto_place(&st, 4, 6, &[false; 24], PlaceMode::Random, 1),
            auto_place(&st, 4, 6, &[false; 24], PlaceMode::Random, 2)
        );
        let plain: Vec<StudentInfo> = (0..6).map(|i| info(i, i as f64 * 3.0, vec![])).collect();
        let seats = auto_place(&plain, 1, 6, &[false; 6], PlaceMode::Mixed, 0);
        // fort, faible, fort, faible… : s5, s0, s4, s1, s3, s2
        let got: Vec<&str> = seats.iter().flatten().map(String::as_str).collect();
        assert_eq!(got, ["s5", "s0", "s4", "s1", "s3", "s2"]);
    }

    #[test]
    fn neighbours_count() {
        assert_eq!(neighbours(3, 3, 4).len(), 8);
        assert_eq!(neighbours(3, 3, 0).len(), 3);
    }

    #[test]
    fn plan_editing() {
        let mut p = SeatingPlan::new(2, 2);
        p.place("a", 0);
        p.place("b", 3);
        p.place("a", 3);
        assert_eq!(
            (p.seats[0].as_deref(), p.seats[3].as_deref()),
            (Some("b"), Some("a"))
        );
        p.toggle_disabled(3);
        assert!(p.seats[3].is_none());
        p.resize(1, 3);
        assert_eq!(p.seats.len(), 3);
        assert_eq!(p.seats[0].as_deref(), Some("b"));
    }

    #[test]
    fn html_is_escaped_and_has_board() {
        let mut p = SeatingPlan::new(1, 2);
        p.place("a", 0);
        let names = HashMap::from([("a".to_string(), "<b>\"X\" & Y".to_string())]);
        let html = render_html(&p, &names, "Classe <1>", Lang::Fr);
        assert!(html.contains("&lt;b&gt;&quot;X&quot; &amp; Y"));
        assert!(html.contains("Classe &lt;1&gt;"));
        assert!(!html.contains("<b>"));
        assert!(html.contains("class=\"board\""));
        assert!(html.contains("desk empty"));
    }

    #[test]
    fn plans_live_in_data_and_follow_encryption() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::new(dir.path());
        let mut d = crate::model::Data::default();
        d.seating.insert("c1".into(), SeatingPlan::new(3, 4));
        store.enable_encryption("Test-pass-123", &d).unwrap();
        let raw = std::fs::read(store.encrypted_file()).unwrap();
        assert!(crate::crypto::is_encrypted(&raw));
        let mut again = Store::new(dir.path());
        let back = again.unlock("Test-pass-123").unwrap();
        assert_eq!(
            back.seating.get("c1").map(|p| (p.rows, p.cols)),
            Some((3, 4))
        );
    }
}
