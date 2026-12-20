//! Tribal politics: choosing a chief, challenges to the chief's rule backed by
//! coalitions, factions pressing the chief or splitting off, and the chief's
//! choice of how food is distributed.

use crate::combat;
use crate::genes::Trait;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social::{self, Factions, kin_join_chance, kin_of};
use crate::world::World;
use clap::ValueEnum;
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};

/// How a tribe picks a new chief when the seat is empty. A cultural trait of the tribe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, ValueEnum)]
pub enum ElectionMethod {
    /// Ambitious adults fight a single-elimination bracket.
    Tournament,
    /// The oldest ambitious adult leads.
    Elder,
    /// Every adult votes. Clients vote for their patron if they stand; others weigh
    /// attractiveness, generosity and kinship.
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
    /// The chief's family and direct clients eat first and the chief takes a tribute.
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

    /// A chief's genes decide their policy: generous chiefs share; selfish ones
    /// who favour kin, or are very ambitious, look after their own.
    pub fn chosen_by(chief: &Sim) -> Policy {
        let generosity = chief.t(Trait::Generosity);
        let ambition = chief.t(Trait::Ambition);
        let kin_preference = chief.t(Trait::KinPreference);
        if generosity >= 60.0 {
            Policy::Need
        } else if generosity < 50.0 && (kin_preference >= 55.0 || ambition >= 60.0) {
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
/// Chance that each ally on the losing side dies.
const ALLY_DEATH_CHANCE: f64 = 0.05;
/// Most a voter's kin preference can add to a relative's appeal.
const KIN_VOTE_BONUS: f32 = 60.0;
/// Allies' combined combat power worth +1 on every attack roll (~1 average ally).
const POWER_PER_ROLL_BONUS: f32 = 150.0;
/// The sitting chief's edge on every attack roll: authority, position, a guard.
const INCUMBENCY: f32 = 2.0;
/// Ambitious adults who size up the chief each month.
const RIVALS: usize = 12;
/// Monthly decay of a faction's grievance.
const GRIEVANCE_DECAY: f32 = 0.9;
/// Grievance added each month for being shut out under a kin-first chief.
const EXCLUSION_GRIEVANCE: f32 = 0.2;
/// Grievance above which a faction presses the chief to share.
const ADVOCACY_THRESHOLD: f32 = 0.5;
/// Monthly chance a faction as strong as the chief's wins a concession.
const ADVOCACY_RATE: f64 = 0.2;
/// How long a concession (equal sharing) lasts, in months.
const CONCESSION_MONTHS: u32 = 24;
/// Grievance above which a faction considers leaving.
const SPLIT_THRESHOLD: f32 = 1.0;
/// Monthly chance a hopelessly outmatched, aggrieved faction leaves.
const SPLIT_RATE: f64 = 0.05;
/// Adults a faction needs to leave, and that must stay behind.
const MIN_SPLIT_ADULTS: usize = 4;

pub fn politics_stage(world: &mut World) {
    let factions = Factions::build(world);
    if world.tribe.chief.is_none() {
        hold_election(world, &factions);
    } else if world.cfg.challenges {
        challenge_stage(world, &factions);
    }
    let split = world.tribe.chief.is_some() && faction_stage(world, &factions);
    if !split {
        social::update_patrons(world, &factions);
    }
    factions.release(world);

    let conceded = world.month < world.tribe.concession_until;
    world.tribe.policy = match (world.cfg.forced_policy, world.tribe.chief) {
        (Some(p), _) => p,
        (None, Some(_)) if conceded => Policy::Equal,
        (None, Some(chief)) => Policy::chosen_by(world.sim(chief)),
        (None, None) => Policy::Merit,
    };
}

fn candidates(world: &World, f: &Factions) -> Vec<SimId> {
    f.adults.iter().copied().filter(|&id| world.sim(id).t(Trait::Ambition) > AMBITION_THRESHOLD).collect()
}

fn install_chief(world: &mut World, id: SimId) {
    world.tribe.chief = Some(id);
    world.tribe.last_chief = Some(id);
    world.tribe.chief_since = world.month;
    world.tribe.concession_until = 0;
    world.sim_mut(id).patron = None;
}

/// Called whenever a reign ends, by death or by losing a challenge.
pub fn end_reign(world: &mut World) {
    if world.tribe.chief.take().is_some() {
        let length = world.month - world.tribe.chief_since;
        world.stats.reigns.push(length);
    }
}

fn hold_election(world: &mut World, f: &Factions) {
    let winner = match world.tribe.election {
        ElectionMethod::Tournament => tournament(world, candidates(world, f)),
        ElectionMethod::Elder => candidates(world, f).into_iter().max_by_key(|&id| world.sim(id).age),
        ElectionMethod::Vote => vote(world, f),
        ElectionMethod::Hereditary => heir(world).or_else(|| tournament(world, candidates(world, f))),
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

fn vote(world: &mut World, f: &Factions) -> Option<SimId> {
    let candidates = candidates(world, f);
    if candidates.is_empty() {
        return None;
    }
    let standing: HashSet<SimId> = candidates.iter().copied().collect();
    let mut tally: HashMap<SimId, u32> = HashMap::new();
    for i in 0..f.len() {
        let voter = f.adults[i];
        let choice = if standing.contains(&voter) {
            voter
        } else if let Some(patron) = first_standing_patron(f, i, &standing) {
            patron
        } else {
            let mut best = (candidates[0], f32::MIN);
            for &c in &candidates {
                let (v, cand) = (&world.sims[voter as usize], &world.sims[c as usize]);
                let mut appeal = 0.5 * cand.t(Trait::Attractiveness) + 0.5 * cand.t(Trait::Generosity);
                if social::close_kin(v, cand) {
                    appeal += KIN_VOTE_BONUS * social::kin_bias(v);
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

/// Clients vote for the nearest patron up their chain who is standing.
fn first_standing_patron(f: &Factions, i: usize, standing: &HashSet<SimId>) -> Option<SimId> {
    let mut j = i;
    while f.patron[j] != social::NONE {
        j = f.patron[j] as usize;
        if standing.contains(&f.adults[j]) {
            return Some(f.adults[j]);
        }
    }
    None
}

/// The previous chief's eldest living adult child in this tribe, ambitious or not.
fn heir(world: &World) -> Option<SimId> {
    let last = world.sim(world.tribe.last_chief?);
    last.children
        .iter()
        .copied()
        .filter(|&c| {
            let s = world.sim(c);
            s.alive && s.is_adult() && world.tribe.members.contains(&c)
        })
        .max_by_key(|&c| world.sim(c).age)
}

/// Expected strength of a leader's side: their following, plus relatives outside it.
fn side_strength(world: &World, f: &Factions, i: usize) -> f32 {
    let id = f.adults[i];
    let kin_extra: f32 = kin_of(world, id)
        .into_iter()
        .filter(|&k| f.pos_of(k).is_none_or(|kp| f.root[kp] != f.root[i]))
        .map(|k| kin_join_chance(world.sim(k)) * world.sim(k).combat_power())
        .sum();
    f.expected[i] + kin_extra
}

/// Each month a few ambitious rivals size up the chief and their coalition. A
/// challenger needs a coalition of their own: alone against a well-backed chief
/// they rarely dare, and almost never win.
fn challenge_stage(world: &mut World, f: &Factions) {
    let Some(chief) = world.tribe.chief else { return };
    let Some(cp) = f.pos_of(chief) else { return };
    let chief_side = side_strength(world, f, cp);
    let contenders: Vec<SimId> = candidates(world, f).into_iter().filter(|&id| id != chief).collect();
    let contenders = social::sample(&contenders, RIVALS, &mut world.rng);

    let mut challenger = None;
    for id in contenders {
        let i = f.pos_of(id).expect("candidates are adults in the tribe");
        let sim = world.sim(id);
        let inside = f.is_below(i, cp);
        // A rebel inside the chief's following takes their own followers with them.
        let opposition = if inside { chief_side - f.expected[i] } else { chief_side };
        let own = side_strength(world, f, i);
        let confidence = (own / opposition.max(1.0)).clamp(0.0, 2.0) as f64;
        let grievance = world.sim(f.adults[f.root[i] as usize]).grievance.max(sim.grievance);
        let mut drive = ((sim.t(Trait::Ambition) - AMBITION_THRESHOLD) / (100.0 - AMBITION_THRESHOLD)) as f64;
        drive *= 1.0 + grievance as f64;
        if inside {
            drive *= 1.0 - sim.t(Trait::Loyalty) as f64 / 100.0;
        }
        if world.rng.gen_bool((CHALLENGE_RATE * drive * confidence * confidence).clamp(0.0, 1.0)) {
            challenger = Some((id, i));
            break;
        }
    }
    let Some((challenger, ci)) = challenger else { return };

    // Both sides rally: followers through their patron chains, then relatives.
    // Anyone related to both leaders stays out of it.
    let chief_kin: HashSet<SimId> = kin_of(world, chief).into_iter().collect();
    let challenger_kin: HashSet<SimId> = kin_of(world, challenger).into_iter().collect();
    let mut chief_allies: Vec<SimId> = f.rally(world, cp, Some(ci));
    let mut challenger_allies: Vec<SimId> = f.rally(world, ci, None);
    let taken: HashSet<SimId> = chief_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &chief_kin {
        if k != challenger && !challenger_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k) {
            if world.rng.gen_bool(kin_join_chance(world.sim(k)) as f64) {
                chief_allies.push(k);
            }
        }
    }
    let taken: HashSet<SimId> = chief_allies.iter().chain(&challenger_allies).copied().collect();
    for &k in &challenger_kin {
        if k != chief && !chief_kin.contains(&k) && !taken.contains(&k) && world.tribe.members.contains(&k) {
            if world.rng.gen_bool(kin_join_chance(world.sim(k)) as f64) {
                challenger_allies.push(k);
            }
        }
    }
    let bonus = |allies: &[SimId]| allies.iter().map(|&a| world.sim(a).combat_power()).sum::<f32>() / POWER_PER_ROLL_BONUS;
    let (chief_bonus, challenger_bonus) = (bonus(&chief_allies) + INCUMBENCY, bonus(&challenger_allies));

    world.stats.challenges += 1;
    world.stats.allies_in_challenges += (chief_allies.len() + challenger_allies.len()) as u32;
    let lone = challenger_allies.is_empty();
    if lone {
        world.stats.lone_challenges += 1;
    }
    let chief_holds = combat::duel_with_backing(
        &world.sims[chief as usize],
        chief_bonus,
        &world.sims[challenger as usize],
        challenger_bonus,
        &mut world.rng,
    );
    let (loser, losing_allies) = if chief_holds { (challenger, challenger_allies) } else { (chief, chief_allies) };
    if world.rng.gen_bool(LOSER_DEATH_CHANCE) {
        world.kill(loser, DeathCause::Challenge);
    }
    for ally in losing_allies {
        if world.rng.gen_bool(ALLY_DEATH_CHANCE) {
            world.kill(ally, DeathCause::Challenge);
        }
    }
    if chief_holds {
        return;
    }
    // A successful challenger always takes the seat. Elections only happen
    // when the seat is empty: at the start, or when a chief dies.
    world.stats.successful_challenges += 1;
    if lone {
        world.stats.lone_successes += 1;
    }
    end_reign(world);
    install_chief(world, challenger);
}

/// Factions outside the ruling one accumulate grievance when their members go
/// hungry or are shut out. An aggrieved faction presses the chief to share,
/// and wins a concession if it is strong enough; one too weak to press or to
/// fight may leave to found its own tribe. Returns whether a faction left.
fn faction_stage(world: &mut World, f: &Factions) -> bool {
    let Some(chief) = world.tribe.chief else { return false };
    let Some(cp) = f.pos_of(chief) else { return false };
    let ruling = f.root[cp] as usize;
    let n = f.len();
    let mut hunger = vec![0.0f32; n];
    let mut size = vec![0usize; n];
    for i in 0..n {
        let r = f.root[i] as usize;
        hunger[r] += world.sim(f.adults[i]).starvation.max(0.0);
        size[r] += 1;
    }
    let shut_out = world.tribe.policy == Policy::KinFirst;
    let chief_kin: HashSet<SimId> = kin_of(world, chief).into_iter().collect();
    let mut leaders: Vec<usize> = (0..n).filter(|&i| f.root[i] as usize == i).collect();
    for &r in &leaders {
        let leader = f.adults[r];
        let sim = world.sim_mut(leader);
        if r == ruling {
            sim.grievance = 0.0;
            continue;
        }
        let excluded = if shut_out && !chief_kin.contains(&leader) { EXCLUSION_GRIEVANCE } else { 0.0 };
        sim.grievance = sim.grievance * GRIEVANCE_DECAY + hunger[r] / size[r] as f32 + excluded;
    }

    let chief_side = side_strength(world, f, cp).max(1.0);
    leaders.shuffle(&mut world.rng);
    let mut pressed = false;
    for r in leaders {
        if r == ruling || size[r] < 2 {
            continue;
        }
        let grievance = world.sim(f.adults[r]).grievance;
        let pressure = side_strength(world, f, r) / chief_side;
        let sharing = matches!(world.tribe.policy, Policy::Need | Policy::Equal);
        if grievance > SPLIT_THRESHOLD
            && size[r] >= MIN_SPLIT_ADULTS
            && n - size[r] >= MIN_SPLIT_ADULTS
            && world.rng.gen_bool((SPLIT_RATE * (1.0 - pressure.min(1.0)) as f64).clamp(0.0, 1.0))
        {
            social::split(world, f, r);
            return true;
        }
        if !pressed && grievance > ADVOCACY_THRESHOLD && !sharing && world.month >= world.tribe.concession_until {
            pressed = true;
            if world.rng.gen_bool((ADVOCACY_RATE * pressure as f64).clamp(0.0, 1.0)) {
                world.tribe.concession_until = world.month + CONCESSION_MONTHS;
                world.stats.concessions += 1;
            }
        }
    }
    false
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
        let mut w = World::new(cfg, 42);
        w.activate(0);
        w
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
        w.tribe.members.extend([older, younger, child]);
        w.tribe.last_chief = Some(chief);
        assert_eq!(heir(&w), Some(older));
        w.sim_mut(older).alive = false;
        assert_eq!(heir(&w), Some(younger));
    }
}
