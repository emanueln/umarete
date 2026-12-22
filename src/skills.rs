//! Skill comes with practice. Everyone gets better at what they spend their
//! time on and slowly loses what they don't use, so people who start out alike
//! drift apart, and work goes to whoever does it best.
//!
//! What a skill does is counted against someone of usual experience at that
//! work, so skill changes who brings in what more than how much there is. Talent stays in the
//! genes: intelligence makes a born forager and a quick learner.

use crate::genes::Trait;
use crate::sim::{Sim, SimId, ages};
use crate::specialists;
use crate::tech;
use crate::wild;
use crate::world::World;

pub const COUNT: usize = 7;
pub const HUNTING: usize = 0;
pub const GATHERING: usize = 1;
pub const FARMING: usize = 2;
pub const HERDING: usize = 3;
pub const CRAFTING: usize = 4;
pub const HEALING: usize = 5;
/// Built by training for war, by rules of its own (see `rest`).
pub const FIGHTING: usize = 6;
pub const NAMES: [&str; COUNT] = ["hunting", "gathering", "farming", "herding", "crafting", "healing", "fighting"];
pub type Skills = [f32; COUNT];

/// How good those who do a kind of work usually are at it, over all the time
/// spent on it: they do it as well as everyone did before skill counted.
const USUAL: Skills = [0.58, 0.51, 0.42, 0.32, 0.32, 0.22, 0.0];
/// What a master does better than a complete novice, next to usual work.
const SPAN: Skills = [0.6, 0.6, 0.5, 0.4, 0.8, 1.0, 0.0];
/// Share of what is left to learn that a full month of practice teaches. Crafts
/// and healing are done now and then, and each time teaches more.
const GAIN: Skills = [1.0 / 60.0, 1.0 / 60.0, 1.0 / 60.0, 1.0 / 60.0, 1.0 / 15.0, 1.0 / 15.0, 0.0];
/// Share of a skill that fades each month.
const FADE: f32 = 1.0 / 240.0;
/// How much faster children learn for each point by which a parent is better.
const BESIDE: f32 = 2.0;
/// How strongly a household leaves work to whoever does it best.
const LEAN: i32 = 4;
/// Part of a month that nursing someone takes.
const NURSING: f32 = 0.2;

/// What someone starts out with: founders know the wild. Where skill doesn't count, everyone
/// is as good as usual.
pub fn at_first(on: bool, age: u32) -> Skills {
    let usual = |k: usize| if on && (age < ages::ADULT || k > GATHERING) { 0.0 } else { USUAL[k] };
    std::array::from_fn(usual)
}

/// How well someone does a kind of work, 1 for usual experience.
pub fn effect(s: &Sim, k: usize) -> f32 {
    1.0 + SPAN[k] * (s.skills[k] - USUAL[k])
}

/// The same in a few years' time if they take it up: beginners count on half of what they have to learn.
fn in_time(s: &Sim, k: usize) -> f32 {
    1.0 + SPAN[k] * (s.skills[k] - USUAL[k]) * if s.skills[k] < USUAL[k] { 0.5 } else { 1.0 }
}

/// How well a household could expect to do some work.
pub fn prospects(world: &World, adults: &[SimId], k: usize) -> f32 {
    adults.iter().map(|&a| in_time(world.sim(a), k)).fold(0.0, f32::max)
}

/// How a household shares out work: more to those who do it better. Each
/// one's time next to an even split.
pub fn shares(world: &World, adults: &[SimId], k: usize) -> Vec<f32> {
    if !world.cfg.skills {
        return vec![1.0; adults.len()];
    }
    let good: Vec<f32> = adults.iter().map(|&a| effect(world.sim(a), k).powi(LEAN)).collect();
    let hands: Vec<f32> = adults.iter().map(|&a| world.sim(a).home_time()).collect();
    let all: f32 = good.iter().zip(&hands).map(|(g, h)| g * h).sum();
    let mean = all / hands.iter().sum::<f32>().max(1e-6);
    good.iter().map(|g| if mean > 0.0 { g / mean } else { 1.0 }).collect()
}

/// How well work is done by people who each give it some of their time.
pub fn together(world: &World, given: &[(SimId, f32)], k: usize) -> f32 {
    let all: f32 = given.iter().map(|g| g.1).sum();
    if !world.cfg.skills || all <= 0.0 {
        return 1.0;
    }
    given.iter().map(|&(id, t)| t * effect(world.sim(id), k)).sum::<f32>() / all
}

/// The best of some people at a kind of work, and the first of equals.
pub fn best(world: &World, people: impl Iterator<Item = SimId>, k: usize) -> Option<SimId> {
    people.fold(None, |best, id| match best {
        Some(b) if world.sim(b).skills[k] >= world.sim(id).skills[k] => best,
        _ => Some(id),
    })
}

/// Someone spends a share of a month on a kind of work.
pub fn practise(world: &mut World, id: SimId, k: usize, time: f32) {
    if !world.cfg.skills || time <= 0.0 {
        return;
    }
    let s = world.sim(id);
    let level = s.skills[k];
    let mut gain = GAIN[k] * time * (0.5 + s.t(Trait::Intelligence) / 100.0);
    if !s.is_adult() {
        let parents = [s.mother, s.father].into_iter().flatten().filter(|&p| world.sim(p).alive && world.sim(p).tribe == s.tribe);
        gain *= 1.0 + BESIDE * parents.map(|p| world.sim(p).skills[k] - level).fold(0.0, f32::max);
    }
    world.sim_mut(id).skills[k] = level + gain.min(1.0) * (1.0 - level);
    // Children only help out in fields and with herds.
    if world.sim(id).is_adult() || k <= GATHERING {
        world.stats.practice[k].0 += time as f64;
        world.stats.practice[k].1 += (time * level) as f64;
    }
}

/// What a tribe's people learn from this month's work, and what fades.
/// `work` is the share of their time free of fields and herds that each spent foraging.
pub fn month(world: &mut World, members: &[SimId], work: &[f32]) {
    if !world.cfg.skills {
        return;
    }
    for (&id, &w) in members.iter().zip(work) {
        let s = world.sim(id);
        if !s.alive || s.age < ages::FORAGING {
            continue;
        }
        let out = w * s.working_month();
        let hunting = 1.0 - wild::gathers(world, id);
        let (mut farming, mut herding) = (s.farming * s.spare_time(), s.herding * s.spare_time());
        if !s.is_adult() {
            // Children help their parents.
            let grown = (s.age - ages::FORAGING) as f32 / (ages::ADULT - ages::FORAGING) as f32;
            for p in [s.mother, s.father].into_iter().flatten().map(|p| world.sim(p)).filter(|p| p.alive) {
                farming = f32::max(farming, grown * p.farming);
                herding = f32::max(herding, grown * p.herding);
            }
        }
        let crafting = if s.tinkering { tech::TINKER_TIME } else { 0.0 } + specialists::practice(s);
        for k in 0..FIGHTING {
            world.sim_mut(id).skills[k] *= 1.0 - FADE;
        }
        for (k, time) in [(HUNTING, out * hunting), (GATHERING, out * (1.0 - hunting)), (FARMING, farming), (HERDING, herding), (CRAFTING, crafting)] {
            practise(world, id, k, time);
        }
    }
}

/// Someone nurses a sick person for a while.
pub fn nurse(world: &mut World, healer: SimId) {
    practise(world, healer, HEALING, NURSING);
}

/// What share of the goods made by the living the busiest tenth of those who
/// ever made any made.
pub fn busiest_tenth(world: &World) -> f32 {
    let mut made: Vec<u16> = world.population().map(|s| s.made).filter(|&n| n > 0).collect();
    made.sort_unstable_by(|a, b| b.cmp(a));
    let all: u32 = made.iter().map(|&n| n as u32).sum();
    let top: u32 = made.iter().take(made.len().div_ceil(10)).map(|&n| n as u32).sum();
    top as f32 / all.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::tech::Tech;
    use crate::world::Config;

    fn world() -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 6,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            depletion: true,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: false,
            husbandry: true,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: true,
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
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).traits.set(Trait::Intelligence, 50.0);
        }
        (w, m)
    }

    #[test]
    fn practice_builds_skill_ever_more_slowly_and_idleness_loses_it() {
        let (mut w, m) = world();
        let id = m[0];
        w.sim_mut(id).skills = [0.0; COUNT];
        let years = |w: &mut World, tinkering: bool| {
            let before = w.sim(id).skills[CRAFTING];
            for _ in 0..60 {
                w.sim_mut(id).tinkering = tinkering;
                month(w, &[id], &[0.5]);
            }
            w.sim(id).skills[CRAFTING] - before
        };
        let (first, second, idle) = (years(&mut w, true), years(&mut w, true), years(&mut w, false));
        assert!(first > 0.3 && second > 0.0 && second < first / 2.0, "{first} {second}");
        assert!(idle < 0.0 && w.sim(id).skills[CRAFTING] > 0.0, "{idle}");
        w.cfg.skills = false;
        assert_eq!(years(&mut w, true), 0.0);
    }

    #[test]
    fn quick_minds_and_children_of_the_skilled_learn_faster() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).traits.set(Trait::Intelligence, 100.0);
        for &id in &m[..2] {
            practise(&mut w, id, FARMING, 1.0);
        }
        assert!(w.sim(m[1]).skills[FARMING] > 1.4 * w.sim(m[0]).skills[FARMING]);
        let mut learns = |parent: SimId, skill: f32| {
            w.sim_mut(parent).skills[HERDING] = skill;
            let genome = w.sim(parent).genome.clone();
            let child = w.add_sim(genome, Some(parent), None, 120);
            w.sim_mut(child).traits.set(Trait::Intelligence, 50.0);
            w.sim_mut(child).tribe = w.sim(parent).tribe;
            practise(&mut w, child, HERDING, 0.5);
            w.sim(child).skills[HERDING]
        };
        assert!(learns(m[2], 0.8) > 2.0 * learns(m[3], 0.0));
    }

    #[test]
    fn usual_experience_works_as_well_as_before_and_masters_better() {
        let (mut w, m) = world();
        for (k, usual) in USUAL.into_iter().enumerate() {
            w.sim_mut(m[0]).skills[k] = usual;
            assert_eq!(effect(w.sim(m[0]), k), 1.0);
        }
        w.sim_mut(m[1]).skills[FARMING] = 0.9;
        w.sim_mut(m[0]).skills[FARMING] = 0.1;
        let shares = shares(&w, &m[..2], FARMING);
        assert!(shares[1] > 1.3 && shares[0] < 0.7 && (shares[0] + shares[1] - 2.0).abs() < 0.01, "{shares:?}");
        assert!(together(&w, &[(m[0], shares[0]), (m[1], shares[1])], FARMING) > 1.0);
        assert!(prospects(&w, &m[..1], FARMING) > effect(w.sim(m[0]), FARMING), "beginners count on learning");
    }

    #[test]
    fn the_better_crafter_gets_the_work() {
        let (mut w, m) = world();
        let (payer, novice, master) = (m[0], m[1], m[2]);
        for &id in &m {
            w.sim_mut(id).knows = 0;
        }
        for id in [novice, master] {
            w.sim_mut(id).patron = Some(payer);
            w.sim_mut(id).knows = tech::with(&[Tech::Cordage, Tech::SpearThrower]);
        }
        w.sim_mut(master).skills[CRAFTING] = 0.9;
        assert_eq!(best(&w, tech::craftsmen(&w, w.sim(payer)), CRAFTING), Some(master));
        w.sim_mut(master).skills[CRAFTING] = w.sim(novice).skills[CRAFTING];
        assert_eq!(best(&w, tech::craftsmen(&w, w.sim(payer)), CRAFTING), Some(novice), "the first of equals");
    }
}
