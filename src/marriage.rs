//! Marriage, monogamous or polygynous.
//!
//! A woman has at most one husband (`partner`). A man's `partner` is his first
//! wife and `wives` holds any others. Whether a man may take another wife is a
//! matter of his tribe's custom (`Tribe::polygyny`, a cultural trait inherited
//! by daughter tribes) and of his standing among its men; whether he tries is
//! a matter of his own traits; whether she agrees, of her taste and his means.

use crate::genes::Trait;
use crate::sim::{Sim, SimId};
use crate::world::World;

/// Extra wives the highest-ranking man may take where polygyny is fully accepted.
const MAX_EXTRA_WIVES: f32 = 3.0;
/// Monthly chance, at full libido and ambition, that an eligible married man
/// looks for another wife.
const SEEK_RATE: f64 = 0.1;

/// Everyone a sim is married to.
pub fn spouses(s: &Sim) -> Vec<SimId> {
    s.partner.into_iter().chain(s.wives.iter().copied()).collect()
}

pub fn wife_count(s: &Sim) -> usize {
    s.partner.is_some() as usize + s.wives.len()
}

pub fn married(a: &Sim, b: SimId) -> bool {
    a.partner == Some(b) || a.wives.contains(&b)
}

/// Marry `woman` to `man`, as his first wife or a co-wife.
pub fn marry(world: &mut World, man: SimId, woman: SimId) {
    if married(world.sim(man), woman) {
        return;
    }
    world.sim_mut(woman).partner = Some(man);
    let m = world.sim_mut(man);
    if m.partner.is_none() {
        m.partner = Some(woman);
    } else {
        m.wives.push(woman);
    }
}

/// Dissolve the marriage between `a` and `b`, whichever is the husband. A man
/// who loses his first wife makes his next wife the first.
pub fn unpair(world: &mut World, a: SimId, b: SimId) {
    let (man, woman) = if world.sim(a).is_female() { (b, a) } else { (a, b) };
    if world.sim(woman).partner == Some(man) {
        world.sim_mut(woman).partner = None;
    }
    let m = world.sim_mut(man);
    if m.partner == Some(woman) {
        m.partner = if m.wives.is_empty() { None } else { Some(m.wives.remove(0)) };
    } else {
        m.wives.retain(|&w| w != woman);
    }
}

/// Every marriage among `ids`, as (husband, wife), first wives first.
pub fn couples_among(world: &World, ids: &[SimId]) -> Vec<(SimId, SimId)> {
    ids.iter()
        .filter(|&&id| !world.sim(id).is_female())
        .flat_map(|&man| spouses(world.sim(man)).into_iter().filter(|w| ids.contains(w)).map(move |w| (man, w)))
        .collect()
}

/// A man's standing among the tribe's men, 0 (lowest) to 1 (highest): by
/// prestige, the food store he keeps, his clients, his rank, and the chieftaincy.
pub fn standing(world: &World, members: &[SimId], chief: Option<SimId>) -> Vec<(SimId, f32)> {
    let men: Vec<SimId> = members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && s.is_adult() && !s.is_female()
        })
        .collect();
    let mut clients = std::collections::HashMap::new();
    for &id in members {
        if let Some(p) = world.sim(id).patron {
            *clients.entry(p).or_insert(0u32) += 1;
        }
    }
    let score = |id: SimId| {
        let s = world.sim(id);
        s.prestige + s.store + 3.0 * *clients.get(&id).unwrap_or(&0) as f32 + crate::specialists::standing(s) + if chief == Some(id) { 1e6 } else { 0.0 }
    };
    let mut ranked: Vec<(SimId, f32)> = men.iter().map(|&id| (id, score(id))).collect();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = ranked.len();
    ranked.iter().enumerate().map(|(i, &(id, _))| (id, if n > 1 { i as f32 / (n - 1) as f32 } else { 1.0 })).collect()
}

/// How many wives custom allows a man of this standing.
pub fn allowed_wives(polygyny: f32, standing: f32) -> usize {
    1 + (polygyny * standing * MAX_EXTRA_WIVES).floor() as usize
}

/// Whether custom lets this man take another wife, and he can feed one.
pub fn may_take_wife(s: &Sim, polygyny: f32, standing: f32) -> bool {
    wife_count(s) < allowed_wives(polygyny, standing) && s.starvation <= 0.0
}

/// Monthly chance that an eligible married man looks for another wife.
pub fn seeks_wife(s: &Sim) -> f64 {
    SEEK_RATE * (s.t(Trait::Libido) / 100.0 * (0.5 + s.t(Trait::Ambition) / 200.0)) as f64
}

/// Chance that a woman who would have a man agrees to be his co-wife: the
/// higher his standing, the better he provides.
pub fn accepts_cowife(standing: f32) -> f64 {
    (0.3 + 0.7 * standing) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::sim::Sex;
    use crate::world::Config;

    #[test]
    fn co_wives_are_married_and_unpaired_cleanly() {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 4,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            depletion: false,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: true,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            urbanisation: false,
            advanced_tech: false,
            warbands: false,
            bondage: false,
            castes: false,
            tongues: false,
            trade: false,
            bandits: false,
        };
        let mut w = World::new(cfg, 1);
        let m = w.tribes[0].members.clone();
        let (man, a, b) = (m[0], m[1], m[2]);
        w.sim_mut(man).sex = Sex::Male;
        for id in [a, b] {
            w.sim_mut(id).sex = Sex::Female;
        }
        marry(&mut w, man, a);
        marry(&mut w, man, b);
        assert_eq!(w.sim(man).partner, Some(a));
        assert_eq!(w.sim(man).wives, vec![b]);
        assert_eq!(w.sim(b).partner, Some(man));
        assert_eq!(couples_among(&w, &m), vec![(man, a), (man, b)]);
        unpair(&mut w, a, man);
        assert_eq!(w.sim(man).partner, Some(b), "the next wife becomes the first");
        assert!(w.sim(man).wives.is_empty());
        assert_eq!(w.sim(a).partner, None);
        assert_eq!(allowed_wives(0.0, 1.0), 1, "strict monogamy");
        assert_eq!(allowed_wives(1.0, 1.0), 4);
        assert_eq!(allowed_wives(1.0, 0.2), 1, "low standing: one wife");
    }
}
