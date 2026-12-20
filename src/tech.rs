//! Hunter-gatherer technology: invention, use, and how knowledge spreads.
//!
//! Knowledge belongs to individuals, not tribes. Inventive sims spend time and
//! food tinkering for a very small chance of inventing something; whoever knows
//! a technique uses it, and may teach it, depending on their traits and who is
//! asking. A technique that nobody alive knows is lost.

use crate::genes::Trait;
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tech {
    Cordage,
    SpearThrower,
    Bow,
    Nets,
    GrindingStone,
    Smoking,
    Herbalism,
    Clothing,
}

/// The set of techniques a sim knows, one bit per `Tech`.
pub type Knowledge = u16;

impl Tech {
    pub const COUNT: usize = 8;
    pub const ALL: [Tech; Tech::COUNT] = [
        Tech::Cordage,
        Tech::SpearThrower,
        Tech::Bow,
        Tech::Nets,
        Tech::GrindingStone,
        Tech::Smoking,
        Tech::Herbalism,
        Tech::Clothing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tech::Cordage => "cordage",
            Tech::SpearThrower => "spear-thrower",
            Tech::Bow => "bow",
            Tech::Nets => "nets",
            Tech::GrindingStone => "grinding stone",
            Tech::Smoking => "smoking and drying",
            Tech::Herbalism => "herbal medicine",
            Tech::Clothing => "sewn clothing",
        }
    }

    /// Techniques that must be known before this one can be invented or learned.
    pub fn requires(self) -> &'static [Tech] {
        match self {
            Tech::Bow => &[Tech::SpearThrower, Tech::Cordage],
            Tech::Nets | Tech::Clothing => &[Tech::Cordage],
            _ => &[],
        }
    }

    /// Multiplier on food gathered by someone who knows it.
    fn forage(self) -> f32 {
        match self {
            Tech::Cordage => 1.03,
            Tech::SpearThrower => 1.06,
            Tech::Bow => 1.08,
            Tech::Nets => 1.08,
            Tech::GrindingStone => 1.06,
            _ => 1.0,
        }
    }

    /// Multiplier on combat power.
    fn combat(self) -> f32 {
        match self {
            Tech::SpearThrower => 1.1,
            Tech::Bow => 1.15,
            _ => 1.0,
        }
    }

    fn bit(self) -> Knowledge {
        1 << self as u16
    }
}

pub fn knows(k: Knowledge, t: Tech) -> bool {
    k & t.bit() != 0
}

/// Not known yet, but everything it builds on is.
pub fn can_learn(k: Knowledge, t: Tech) -> bool {
    !knows(k, t) && t.requires().iter().all(|&r| knows(k, r))
}

pub fn forage_bonus(k: Knowledge) -> f32 {
    Tech::ALL.iter().filter(|&&t| knows(k, t)).map(|t| t.forage()).product()
}

pub fn combat_bonus(k: Knowledge) -> f32 {
    Tech::ALL.iter().filter(|&&t| knows(k, t)).map(|t| t.combat()).product()
}

/// Share of a month's foraging given up to tinker.
pub const TINKER_TIME: f32 = 0.25;
/// Food spent on materials and failed attempts, taken from reserves.
const TINKER_FOOD: f32 = 0.15;
/// Only sims with at least this much in reserve (negative food debt) tinker.
const TINKER_RESERVE: f32 = -0.3;
/// Monthly chance to tinker at inventiveness 100; scales with its square.
const TINKER_RATE: f64 = 0.5;
/// Chance that a month of tinkering at inventiveness 50 produces an invention;
/// scales with the square of inventiveness.
const INVENT_CHANCE: f64 = 1e-4;
/// Prestige for an invention, and for teaching anyone outside the family.
const INVENT_PRESTIGE: f32 = 5.0;
const TEACH_PRESTIGE: f32 = 1.0;
/// Monthly chance a knower gets an occasion to teach someone in the tribe.
const SHARE_RATE: f64 = 0.1;
/// Monthly chance a child picks something up from a parent, at full parental investment.
const CHILD_LEARN: f64 = 0.03;
/// Monthly chance per pair of neighbouring tribes of an occasion to teach across the border.
const ABROAD_RATE: f64 = 0.1;
/// Relation gained when someone teaches a neighbouring tribe.
const TEACH_WARMTH: f32 = 0.02;
/// Herbal medicine in the household: childbirth and old-age risks are scaled by these.
pub const HERBAL_CHILDBIRTH: f64 = 0.6;
pub const HERBAL_AGEING: f64 = 0.8;
/// Smoked and dried food spoils at this fraction of the usual rate.
pub const SMOKED_SPOILAGE: f32 = 0.5;
/// Sewn clothing cuts the food a body burns.
pub const CLOTHING_NEED: f32 = 0.93;

/// Who taught whom, for the stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    Kin,
    Network,
    Tribe,
    Abroad,
}

/// Tinkering, invention and teaching within the active tribe. Runs before the
/// food stage, so a month spent tinkering shows up in what the sim gathers.
pub fn tech_stage(world: &mut World) {
    let month = world.month;
    let members = world.tribe.members.clone();
    for &id in &members {
        world.sims[id as usize].tinkering = false;
    }

    for &id in &members {
        let s = &world.sims[id as usize];
        if !s.alive || !s.is_adult() || s.is_bound(month) || s.starvation > TINKER_RESERVE {
            continue;
        }
        let inv = (s.t(Trait::Inventiveness) / 100.0) as f64;
        if !world.rng.gen_bool((TINKER_RATE * inv * inv).min(1.0)) {
            continue;
        }
        let known = s.knows;
        let sim = world.sim_mut(id);
        sim.tinkering = true;
        sim.starvation += TINKER_FOOD;
        world.stats.tinkering += 1;
        let options: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| can_learn(known, t)).collect();
        let Some(&t) = options.choose(&mut world.rng) else { continue };
        if world.rng.gen_bool((INVENT_CHANCE * (2.0 * inv).powi(2)).min(1.0)) {
            let sim = world.sim_mut(id);
            sim.knows |= t.bit();
            sim.prestige += INVENT_PRESTIGE;
            world.stats.inventions[t as usize] += 1;
            if world.stats.first_invented[t as usize].is_none() {
                let who = world.sim(id).name.clone();
                world.stats.first_invented[t as usize] = Some((month / 12, who, world.tribe.name.clone()));
            }
        }
    }

    // Adults teach when the occasion arises: half the time to a relative,
    // otherwise to whoever they happen to be with.
    for &id in &members {
        let s = &world.sims[id as usize];
        if s.knows == 0 || !s.alive || !s.is_adult() || s.is_bound(month) || !world.rng.gen_bool(SHARE_RATE) {
            continue;
        }
        let learner = if world.rng.gen_bool(0.5) {
            social::kin_of(world, id).choose(&mut world.rng).copied()
        } else {
            members.choose(&mut world.rng).copied()
        };
        let Some(learner) = learner.filter(|&l| l != id && world.sim(l).alive && world.sim(l).is_adult()) else {
            continue;
        };
        let (bond, willing) = willingness(world, id, learner);
        if teach(world, id, learner, willing) {
            world.stats.taught[bond as usize] += 1;
            if bond != Bond::Kin {
                world.sim_mut(id).prestige += TEACH_PRESTIGE;
            }
        }
    }

    // Children pick things up from their parents, as far as the parents invest in them.
    for &id in &members {
        let s = &world.sims[id as usize];
        if !s.alive || s.age < ages::FORAGING || s.is_adult() || !world.rng.gen_bool(CHILD_LEARN) {
            continue;
        }
        let parents: Vec<SimId> = [s.mother, s.father].into_iter().flatten().collect();
        let Some(&parent) = parents.choose(&mut world.rng) else {
            continue;
        };
        let p = world.sim(parent);
        if !p.alive || !world.tribe.members.contains(&parent) {
            continue;
        }
        let care = 0.5 + p.t(Trait::ParentalInvestment) / 100.0;
        if teach(world, parent, id, (care / 1.5) as f64) {
            world.stats.child_learned += 1;
        }
    }
}

/// How willing `teacher` is to show `learner` what they know, and why:
/// relatives by kin preference or generosity, a patron out of loyalty, others
/// by generosity tempered by how much the teacher favours kin.
fn willingness(world: &World, teacher: SimId, learner: SimId) -> (Bond, f64) {
    let (t, l) = (world.sim(teacher), world.sim(learner));
    let generous = t.t(Trait::Generosity) / 100.0;
    let kin = t.t(Trait::KinPreference) / 100.0;
    let w = if social::close_kin(t, l) {
        return (Bond::Kin, generous.max(kin) as f64);
    } else if t.patron == Some(learner) {
        (Bond::Network, t.t(Trait::Loyalty) / 100.0)
    } else if social::leader_of(world, teacher) == social::leader_of(world, learner) {
        (Bond::Network, generous)
    } else {
        (Bond::Tribe, generous * (1.0 - kin))
    };
    (w.0, w.1 as f64)
}

/// If the teacher is willing, show the learner one technique they can take
/// in; curious learners pick it up more easily. Returns whether they learned.
fn teach(world: &mut World, teacher: SimId, learner: SimId, willing: f64) -> bool {
    if !world.rng.gen_bool(willing.clamp(0.0, 1.0)) {
        return false;
    }
    let (known, theirs) = (world.sim(teacher).knows, world.sim(learner).knows);
    let options: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| knows(known, t) && can_learn(theirs, t)).collect();
    let Some(&t) = options.choose(&mut world.rng) else { return false };
    let aptitude = 0.3 + 0.5 * world.sim(learner).t(Trait::Inventiveness) as f64 / 100.0;
    if world.rng.gen_bool(aptitude) {
        world.sim_mut(learner).knows |= t.bit();
        true
    } else {
        false
    }
}

/// Teaching across borders: now and then someone meets a member of a
/// neighbouring tribe that isn't hostile. Generous people who don't favour
/// their own share what they know, more readily with friends.
pub fn share_abroad(world: &mut World) {
    let month = world.month;
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        for their_id in world.land.neighbouring_tribes(&world.tribes[a].cells, my_id) {
            let relation = world.relation(my_id, their_id);
            if relation < 0.0 || !world.rng.gen_bool(ABROAD_RATE) {
                continue;
            }
            let Some(b) = world.tribe_index(their_id) else { continue };
            let pick = |world: &World, t: usize, knower: bool| -> Vec<SimId> {
                world.tribes[t]
                    .members
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let s = world.sim(id);
                        s.alive && s.is_adult() && !s.is_bound(month) && (!knower || s.knows != 0)
                    })
                    .collect()
            };
            let (Some(&teacher), Some(&learner)) =
                (pick(world, a, true).choose(&mut world.rng), pick(world, b, false).choose(&mut world.rng))
            else {
                continue;
            };
            let t = world.sim(teacher);
            let willing = t.t(Trait::Generosity) / 100.0 * (1.0 - t.t(Trait::KinPreference) / 100.0) * (0.5 + relation / 2.0);
            if teach(world, teacher, learner, willing as f64) {
                world.stats.taught[Bond::Abroad as usize] += 1;
                world.sim_mut(teacher).prestige += TEACH_PRESTIGE;
                world.shift_relation(my_id, their_id, TEACH_WARMTH);
            }
        }
    }
}

/// Whether someone in the sim's household knows herbal medicine: the sim,
/// their partner or a parent.
pub fn healer_near(world: &World, s: &Sim) -> bool {
    [Some(s.id), s.partner, s.mother, s.father]
        .into_iter()
        .flatten()
        .any(|id| {
            let h = world.sim(id);
            h.alive && knows(h.knows, Tech::Herbalism)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prerequisites_gate_learning_and_bonuses_stack() {
        let none: Knowledge = 0;
        assert!(can_learn(none, Tech::Cordage));
        assert!(!can_learn(none, Tech::Bow), "the bow needs cordage and the spear-thrower");
        let k = Tech::Cordage.bit() | Tech::SpearThrower.bit();
        assert!(can_learn(k, Tech::Bow));
        assert!(!can_learn(k, Tech::Cordage), "already known");
        assert_eq!(forage_bonus(none), 1.0);
        assert!((forage_bonus(k) - 1.03 * 1.06).abs() < 1e-6);
        assert!(combat_bonus(k | Tech::Bow.bit()) > combat_bonus(k));
    }
}
