//! Outils de classe : tirage au sort équitable d'un élève et constitution
//! de groupes (aléatoires, hétérogènes ou homogènes).

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Tirage « équitable » : chaque élève est tiré une fois avant que le cycle
/// ne recommence. Sérialisable pour que l'application puisse le conserver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FairPicker {
    ids: Vec<String>,
    seed: u64,
    /// Numéro du cycle en cours (fait varier le mélange).
    cycle: u64,
    /// Ordre de passage du cycle en cours (reste à tirer, dans l'ordre).
    queue: Vec<String>,
    /// Dernier élève tiré (évite une répétition à la jonction de deux cycles).
    #[serde(default)]
    last: Option<String>,
}

impl FairPicker {
    pub fn new(ids: Vec<String>, seed: u64) -> FairPicker {
        let mut p = FairPicker {
            ids,
            seed,
            cycle: 0,
            queue: Vec::new(),
            last: None,
        };
        p.refill();
        p
    }

    fn refill(&mut self) {
        let mut q = self.ids.clone();
        let mut rng = Rng::new(self.seed.wrapping_add(self.cycle.wrapping_mul(0x9E37_79B9)));
        rng.shuffle(&mut q);
        // Évite de tirer deux fois de suite le même élève entre deux cycles.
        if q.len() > 1 && q.last() == self.last.as_ref() {
            let n = q.len();
            q.swap(n - 1, 0);
        }
        // `next` dépile par la fin.
        self.queue = q;
    }

    /// Tire l'élève suivant ; `None` seulement si la liste est vide.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<String> {
        if self.ids.is_empty() {
            return None;
        }
        if self.queue.is_empty() {
            self.cycle += 1;
            self.refill();
        }
        let id = self.queue.pop();
        self.last.clone_from(&id);
        id
    }

    /// Nombre d'élèves pas encore tirés dans le cycle en cours.
    pub fn remaining(&self) -> usize {
        self.queue.len()
    }

    /// Recommence un cycle complet (même liste d'élèves).
    pub fn reset(&mut self) {
        self.cycle += 1;
        self.last = None;
        self.refill();
    }
}

/// Mode de constitution des groupes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupMode {
    #[default]
    Random,
    /// Groupes équilibrés : chaque groupe mélange forts et faibles.
    Heterogeneous,
    /// Groupes de niveau (différenciation, remédiation).
    Homogeneous,
}

impl GroupMode {
    pub const ALL: [GroupMode; 3] = [
        GroupMode::Random,
        GroupMode::Heterogeneous,
        GroupMode::Homogeneous,
    ];
    pub fn id(self) -> &'static str {
        match self {
            GroupMode::Random => "random",
            GroupMode::Heterogeneous => "heterogeneous",
            GroupMode::Homogeneous => "homogeneous",
        }
    }
    pub fn from_id(id: &str) -> GroupMode {
        GroupMode::ALL
            .into_iter()
            .find(|m| m.id() == id)
            .unwrap_or_default()
    }
    pub fn key(self) -> String {
        format!("tools.mode_{}", self.id())
    }
}

/// Nombre de groupes pour une taille visée (au moins 1).
pub fn groups_by_size(len: usize, size: usize) -> usize {
    len.div_ceil(size.max(1)).max(1)
}

/// Répartit les élèves en `n_groups` groupes dont les effectifs diffèrent d'au plus 1.
pub fn make_groups(
    students: &[(String, Option<f64>)],
    n_groups: usize,
    mode: GroupMode,
    seed: u64,
) -> Vec<Vec<String>> {
    if students.is_empty() {
        return Vec::new();
    }
    let n = n_groups.clamp(1, students.len());
    let mut rng = Rng::new(seed);
    let mut items: Vec<&(String, Option<f64>)> = students.iter().collect();
    // Mélange initial : départage les ex æquo et répartit ceux sans moyenne.
    rng.shuffle(&mut items);

    let mut groups: Vec<Vec<String>> = vec![Vec::new(); n];
    match mode {
        GroupMode::Random => {
            for (i, s) in items.iter().enumerate() {
                groups[i % n].push(s.0.clone());
            }
        }
        GroupMode::Heterogeneous => {
            let (mut with, without): (Vec<_>, Vec<_>) =
                items.into_iter().partition(|s| s.1.is_some());
            with.sort_by(|a, b| b.1.unwrap_or(0.0).total_cmp(&a.1.unwrap_or(0.0)));
            // Distribution en serpentin : 0..n-1 puis n-1..0, etc.
            for (i, s) in with.iter().enumerate() {
                let round = i / n;
                let pos = i % n;
                let g = if (round & 1) == 0 { pos } else { n - 1 - pos };
                groups[g].push(s.0.clone());
            }
            // Élèves sans moyenne : vers les groupes les moins remplis.
            for s in without {
                let g = (0..n).min_by_key(|&g| groups[g].len()).unwrap_or(0);
                groups[g].push(s.0.clone());
            }
        }
        GroupMode::Homogeneous => {
            let (mut with, without): (Vec<_>, Vec<_>) =
                items.into_iter().partition(|s| s.1.is_some());
            with.sort_by(|a, b| b.1.unwrap_or(0.0).total_cmp(&a.1.unwrap_or(0.0)));
            // Sans moyenne : placés à la fin (niveau inconnu).
            let ordered: Vec<&(String, Option<f64>)> = with.into_iter().chain(without).collect();
            let (base, extra) = (ordered.len() / n, ordered.len() % n);
            let mut it = ordered.into_iter();
            for (g, group) in groups.iter_mut().enumerate() {
                let size = base + usize::from(g < extra);
                group.extend(it.by_ref().take(size).map(|s| s.0.clone()));
            }
        }
    }
    // Équilibre final : l'effectif ne doit jamais s'écarter de plus de 1.
    if mode == GroupMode::Heterogeneous {
        rebalance(&mut groups);
    }
    groups
}

/// Déplace des élèves des groupes trop remplis vers les plus petits.
fn rebalance(groups: &mut [Vec<String>]) {
    loop {
        let (mut imax, mut imin) = (0, 0);
        for (i, g) in groups.iter().enumerate() {
            if g.len() > groups[imax].len() {
                imax = i;
            }
            if g.len() < groups[imin].len() {
                imin = i;
            }
        }
        if groups[imax].len() <= groups[imin].len() + 1 {
            return;
        }
        let moved = groups[imax].pop().unwrap_or_default();
        groups[imin].push(moved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn students(n: usize) -> Vec<(String, Option<f64>)> {
        (0..n)
            .map(|i| (format!("s{i}"), Some(0.2 + 0.03 * i as f64)))
            .collect()
    }

    fn mean_of(group: &[String], st: &[(String, Option<f64>)]) -> f64 {
        let v: Vec<f64> = group
            .iter()
            .filter_map(|id| st.iter().find(|s| &s.0 == id).and_then(|s| s.1))
            .collect();
        v.iter().sum::<f64>() / v.len() as f64
    }

    #[test]
    fn sizes_balanced_and_complete() {
        for mode in GroupMode::ALL {
            for (len, n) in [(23, 4), (24, 6), (5, 9), (7, 1), (10, 0)] {
                let mut st = students(len);
                if len > 3 {
                    st[1].1 = None;
                }
                let g = make_groups(&st, n, mode, 7);
                assert_eq!(g.len(), n.clamp(1, len));
                let max = g.iter().map(Vec::len).max().unwrap();
                let min = g.iter().map(Vec::len).min().unwrap();
                assert!(max - min <= 1, "{mode:?} {len} {n}");
                let all: HashSet<&String> = g.iter().flatten().collect();
                assert_eq!(all.len(), len);
                assert_eq!(g.iter().map(Vec::len).sum::<usize>(), len);
            }
        }
        assert!(make_groups(&[], 3, GroupMode::Random, 1).is_empty());
    }

    #[test]
    fn heterogeneous_is_more_even_than_homogeneous() {
        let st = students(24);
        let spread = |mode| {
            let g = make_groups(&st, 4, mode, 3);
            let m: Vec<f64> = g.iter().map(|x| mean_of(x, &st)).collect();
            m.iter().cloned().fold(f64::MIN, f64::max) - m.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!(spread(GroupMode::Heterogeneous) < spread(GroupMode::Homogeneous));
        assert!(spread(GroupMode::Heterogeneous) < 0.1);
    }

    #[test]
    fn deterministic_with_seed() {
        let st = students(17);
        for mode in GroupMode::ALL {
            assert_eq!(make_groups(&st, 4, mode, 9), make_groups(&st, 4, mode, 9));
        }
        assert_ne!(
            make_groups(&st, 4, GroupMode::Random, 1),
            make_groups(&st, 4, GroupMode::Random, 2)
        );
    }

    #[test]
    fn picker_covers_everyone_before_repeating() {
        let ids: Vec<String> = (0..6).map(|i| format!("s{i}")).collect();
        let mut p = FairPicker::new(ids.clone(), 5);
        assert_eq!(p.remaining(), 6);
        let mut prev: Option<String> = None;
        for _ in 0..4 {
            let round: Vec<String> = (0..6).map(|_| p.next().unwrap()).collect();
            let set: HashSet<&String> = round.iter().collect();
            assert_eq!(set.len(), 6);
            if let Some(pv) = &prev {
                assert_ne!(pv, &round[0]);
            }
            prev = round.last().cloned();
        }
        let json = serde_json::to_string(&p).unwrap();
        let mut q: FairPicker = serde_json::from_str(&json).unwrap();
        assert_eq!(p.next(), q.next());
        p.reset();
        assert_eq!(p.remaining(), 6);
        assert!(FairPicker::new(vec![], 1).next().is_none());
    }

    #[test]
    fn mode_ids_roundtrip() {
        for m in GroupMode::ALL {
            assert_eq!(GroupMode::from_id(m.id()), m);
            assert_eq!(m.key(), format!("tools.mode_{}", m.id()));
        }
    }

    #[test]
    fn groups_by_size_works() {
        assert_eq!(groups_by_size(23, 4), 6);
        assert_eq!(groups_by_size(0, 4), 1);
        assert_eq!(groups_by_size(5, 0), 5);
    }
}
