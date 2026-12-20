//! Tribal politics: choosing a chief, challenges to the chief's rule, and the
//! chief's choice of how food is distributed.

use crate::combat;
use crate::genes::Trait;
use crate::sim::{DeathCause, Sim, SimId};
use crate::world::World;
use clap::ValueEnum;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::HashMap;

/// How a tribe picks a new chief when the seat is empty. A cultural trait of the tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum ElectionMethod {
    /// Ambitious adults fight a single-elimination bracket.
    Tournament,
    /// The oldest ambitious adult leads.
    Elder,
    /// Every adult votes; appeal is attractiveness and generosity, with a bias towards kin.
    Vote,
    /// The previous chief's eldest living adult child inherits; otherwise a tournament.
    Hereditary,
}

impl ElectionMethod {
    pub const ALL: [ElectionMethod; 4] =
        [ElectionMethod::Tournament, ElectionMethod::Elder, ElectionMethod::Vote, ElectionMethod::Hereditary];

    pub fn name(self) -> &'static str {
        match self {
            ElectionMethod::Tournament => "tournament",
            ElectionMethod::Elder => "elder",
            ElectionMethod::Vote => "vote",
            ElectionMethod::Hereditary => "hereditary",
        }
    }
}

/// How the chief shares out food. See `food.rs` for the mechanics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum Policy {
    /// Keep what you gather; family and the store cover shortfalls. Also used with no chief.
    Merit,
    /// Pool everything and share it in proportion to need.
    Equal,
    /// Pool everything; feed children, pregnant women and the starving first.
    Need,
    /// The chief's family eats first and the chief takes a tribute.
    KinFirst,
}

impl Policy {
    pub const COUNT: usize = 4;
    pub const ALL: [Policy; Policy::COUNT] = [Policy::Merit, Policy::Equal, Policy::Need, Policy::KinFirst];

    pub fn name(self) -> &'static str {
        match self {
            Policy::Merit => "merit",
            Policy::Equal => "equal",
            Policy::Need => "need",
            Policy::KinFirst => "kin-first",
        }
    }

    /// A chief's genes decide their policy: generous chiefs share, ambitious and
    /// selfish ones look after their own.
    pub fn chosen_by(chief: &Sim) -> Policy {
        let generosity = chief.t(Trait::Generosity);
        let ambition = chief.t(Trait::Ambition);
        if generosity >= 60.0 {
            Policy::Need
        } else if ambition >= 60.0 && generosity < 50.0 {
            Policy::KinFirst
        } else if generosity >= 50.0 {
            Policy::Equal
        } else {
            Policy::Merit
        }
    }
}

const AMBITION_THRESHOLD: f32 = 50.0;
/// Monthly chance that a maximally ambitious, evenly matched sim challenges the chief.
const CHALLENGE_RATE: f64 = 0.01;
/// Chance that the loser of a challenge dies of their wounds.
const LOSER_DEATH_CHANCE: f64 = 0.2;
const KIN_VOTE_BONUS: f32 = 30.0;

pub fn politics_stage(world: &mut World) {
    if world.tribe.chief.is_none() {
        hold_election(world);
    } else if world.cfg.challenges {
        challenge_stage(world);
    }
    world.tribe.policy = match (world.cfg.forced_policy, world.tribe.chief) {
        (Some(p), _) => p,
        (None, Some(chief)) => Policy::chosen_by(world.sim(chief)),
        (None, None) => Policy::Merit,
    };
}

fn adults(world: &World) -> Vec<SimId> {
    world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect()
}

fn candidates(world: &World) -> Vec<SimId> {
    adults(world).into_iter().filter(|&id| world.sim(id).t(Trait::Ambition) > AMBITION_THRESHOLD).collect()
}

fn install_chief(world: &mut World, id: SimId) {
    world.tribe.chief = Some(id);
    world.tribe.last_chief = Some(id);
    world.tribe.chief_since = world.month;
}

/// Called whenever a reign ends, by death or by losing a challenge.
pub fn end_reign(world: &mut World) {
    if world.tribe.chief.take().is_some() {
        let length = world.month - world.tribe.chief_since;
        world.stats.reigns.push(length);
    }
}

fn hold_election(world: &mut World) {
    let winner = match world.cfg.election {
        ElectionMethod::Tournament => tournament(world, candidates(world)),
        ElectionMethod::Elder => candidates(world).into_iter().max_by_key(|&id| world.sim(id).age),
        ElectionMethod::Vote => vote(world),
        ElectionMethod::Hereditary => heir(world).or_else(|| tournament(world, candidates(world))),
    };
    if let Some(id) = winner {
        world.stats.elections += 1;
        install_chief(world, id);
    }
}

/// Single-elimination bracket in random order; an odd one out gets a bye.
fn tournament(world: &mut World, mut contenders: Vec<SimId>) -> Option<SimId> {
    contenders.shuffle(&mut world.rng);
    while contenders.len() > 1 {
        let mut next = Vec::with_capacity(contenders.len() / 2 + 1);
        for pair in contenders.chunks(2) {
            match *pair {
                [a, b] => {
                    let a_wins = combat::duel(&world.sims[a as usize], &world.sims[b as usize], &mut world.rng);
                    next.push(if a_wins { a } else { b });
                }
                [bye] => next.push(bye),
                _ => unreachable!(),
            }
        }
        contenders = next;
    }
    contenders.first().copied()
}

fn vote(world: &mut World) -> Option<SimId> {
    let candidates = candidates(world);
    if candidates.is_empty() {
        return None;
    }
    let mut tally: HashMap<SimId, u32> = HashMap::new();
    for voter in adults(world) {
        let choice = if candidates.contains(&voter) {
            voter
        } else {
            let mut best = (candidates[0], f32::MIN);
            for &c in &candidates {
                let (v, cand) = (&world.sims[voter as usize], &world.sims[c as usize]);
                let mut appeal = 0.5 * cand.t(Trait::Attractiveness) + 0.5 * cand.t(Trait::Generosity);
                if close_kin(v, cand) {
                    appeal += KIN_VOTE_BONUS;
                }
                appeal += world.rng.gen_range(0.0..20.0f32);
                if appeal > best.1 {
                    best = (c, appeal);
                }
            }
            best.0
        };
        *tally.entry(choice).or_default() += 1;
    }
    // Ties go to the earlier candidate, so the result stays deterministic for a seed.
    candidates.into_iter().max_by_key(|c| (tally.get(c).copied().unwrap_or(0), std::cmp::Reverse(*c)))
}

fn close_kin(a: &Sim, b: &Sim) -> bool {
    a.mother == Some(b.id)
        || a.father == Some(b.id)
        || b.mother == Some(a.id)
        || b.father == Some(a.id)
        || a.partner == Some(b.id)
        || (a.mother.is_some() && a.mother == b.mother)
}

/// The previous chief's eldest living adult child, ambitious or not.
fn heir(world: &World) -> Option<SimId> {
    let last = world.sim(world.tribe.last_chief?);
    last.children
        .iter()
        .copied()
        .filter(|&c| {
            let s = world.sim(c);
            s.alive && s.is_adult()
        })
        .max_by_key(|&c| world.sim(c).age)
}

/// Like a lion pride: ambitious adults size up the chief (who weakens with age)
/// and may fight for the seat. At most one challenge per month.
fn challenge_stage(world: &mut World) {
    let Some(chief) = world.tribe.chief else { return };
    let mut contenders: Vec<SimId> = candidates(world).into_iter().filter(|&id| id != chief).collect();
    contenders.shuffle(&mut world.rng);
    let chief_power = world.sim(chief).combat_power().max(1.0);
    let mut challenger = None;
    for id in contenders {
        let sim = &world.sims[id as usize];
        let drive = ((sim.t(Trait::Ambition) - AMBITION_THRESHOLD) / (100.0 - AMBITION_THRESHOLD)) as f64;
        let confidence = (sim.combat_power() / chief_power).clamp(0.0, 2.0) as f64;
        if world.rng.gen_bool((CHALLENGE_RATE * drive * confidence * confidence).clamp(0.0, 1.0)) {
            challenger = Some(id);
            break;
        }
    }
    let Some(challenger) = challenger else { return };

    world.stats.challenges += 1;
    let chief_holds = combat::duel(&world.sims[chief as usize], &world.sims[challenger as usize], &mut world.rng);
    let loser = if chief_holds { challenger } else { chief };
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill(loser, DeathCause::Challenge);
    }
    if chief_holds {
        return;
    }
    // A successful challenger always takes the seat. Elections only happen
    // when the seat is empty: at the start, or when a chief dies.
    world.stats.successful_challenges += 1;
    end_reign(world);
    install_chief(world, challenger);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn world(election: ElectionMethod, population: u32) -> World {
        let cfg = Config {
            capacity: 100.0,
            starting_population: population,
            years: 0,
            election,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        World::new(cfg, 42)
    }

    #[test]
    fn tournament_picks_one_contender_and_does_not_grow() {
        // The Python bracket appended winners to the list it was iterating,
        // and duelled candidate 0 against themselves.
        let mut w = world(ElectionMethod::Tournament, 13);
        let contenders = w.tribe.members.clone();
        let winner = tournament(&mut w, contenders.clone()).unwrap();
        assert!(contenders.contains(&winner));
    }

    #[test]
    fn strongest_usually_wins_tournament() {
        let mut w = world(ElectionMethod::Tournament, 16);
        let contenders = w.tribe.members.clone();
        let strongest = *contenders.iter().max_by(|&&a, &&b| w.sim(a).combat_power().total_cmp(&w.sim(b).combat_power())).unwrap();
        let weakest = *contenders.iter().min_by(|&&a, &&b| w.sim(a).combat_power().total_cmp(&w.sim(b).combat_power())).unwrap();
        let (mut strong_wins, mut weak_wins) = (0, 0);
        for _ in 0..500 {
            let winner = tournament(&mut w, contenders.clone()).unwrap();
            strong_wins += (winner == strongest) as u32;
            weak_wins += (winner == weakest) as u32;
        }
        assert!(strong_wins > weak_wins, "strongest {strong_wins} vs weakest {weak_wins}");
    }

    #[test]
    fn heir_is_eldest_living_adult_child() {
        let mut w = world(ElectionMethod::Hereditary, 2);
        let chief = w.tribe.members[0];
        let other = w.tribe.members[1];
        let g = w.sim(chief).genome.clone();
        let older = w.add_sim(g.clone(), Some(other), Some(chief), crate::sim::ages::ADULT + 50);
        let younger = w.add_sim(g.clone(), Some(other), Some(chief), crate::sim::ages::ADULT + 10);
        let child = w.add_sim(g, Some(other), Some(chief), 30);
        w.sim_mut(chief).children = vec![younger, older, child];
        w.tribe.last_chief = Some(chief);
        assert_eq!(heir(&w), Some(older));
        w.sim_mut(older).alive = false;
        assert_eq!(heir(&w), Some(younger));
    }
}
