//! Founding peoples that arrive from a later age than the usual.
//!
//! Nobody has to begin with stone. Those who come to the island later in the world's
//! history bring with them what people elsewhere had worked out by then: all that the
//! ages before had to offer, and what gives their own age its name. The rest of their
//! age they still have to work out, and everything that has to grow in a place, such as
//! houses, towns, roads, kings and debts, is left to them.
//!
//! What everyone does everyone knows. The learned crafts have their masters, a few for
//! each. They come with tools and arms of their age's metal and with animals, and in
//! greater numbers: whoever has ships, carts and a chief to follow doesn't come alone.
//!
//! Draws no random numbers.

use crate::cloth;
use crate::eras::{self, ERAS, Era};
use crate::herds::{HORSES, SPECIES};
use crate::mining;
use crate::sim::SimId;
use crate::tech::{self, Artifact, CASTE_LEAST, Knowledge, Tech};
use crate::tools;
use crate::world::{Config, World};

/// Grown people a founding people of each age has, if nobody says otherwise.
pub const PEOPLE: [u32; ERAS] = [20, 20, 40, 60, 80];
/// Grown people for each master of a learned craft, over the least there are of any.
const A_MASTER: usize = 20;
/// Animals that each grown person of a farming people brings.
const HERD: [f32; SPECIES] = [3.0, 0.3, 0.2];
/// One in this many comes armed.
const ARMED: usize = 3;

/// How many founding peoples arrive as farmers: as many as asked for, or, from a later
/// age than the first, everyone who doesn't come with herds, if none were.
pub fn farmers(from: Era, asked: u32, herding: u32, tribes: u32) -> u32 {
    if from == Era::Stone || asked > 0 { asked.min(tribes) } else { tribes.saturating_sub(herding) }
}

pub(crate) fn on(cfg: &Config) -> bool {
    cfg.start_era != Era::Stone
}

/// A craft with all that it builds on.
fn whole(t: Tech) -> Knowledge {
    t.requires().iter().fold(tech::with(&[t]), |k, &r| k | whole(r))
}

/// Founding tribe `t`, which has its fields or herds already, gets what else its age has.
pub(crate) fn arrive(world: &mut World, t: usize) {
    let era = world.cfg.start_era;
    world.activate(t);
    let (tribe, name) = (world.tribe.id, world.tribe.name.clone());
    let knows = eras::brought(world, &world.tribe, era);
    let has = |t: Tech| tech::knows(knows, t);
    let (learned, shared): (Vec<Tech>, Vec<Tech>) = Tech::ALL.into_iter().filter(|&t| has(t)).partition(|t| world.cfg.castes && t.is_learned());
    let grown: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    let everyone = tech::with(&shared);
    for id in world.tribe.members.clone() {
        world.sim_mut(id).knows |= everyone;
    }
    if grown.is_empty() {
        return world.activate(t);
    }
    // Each craft has masters of its own, as far as there are people enough.
    let masters = (CASTE_LEAST + grown.len() / A_MASTER).min(grown.len());
    for (i, &craft) in learned.iter().enumerate() {
        for k in 0..masters {
            world.sim_mut(grown[(i * masters + k) % grown.len()]).knows |= whole(craft) & knows;
        }
    }
    let metal = mining::on(world);
    let (tool, arm) = match era {
        _ if !metal && era == Era::Copper => (None, None),
        Era::Stone | Era::Neolithic => (None, None),
        Era::Copper => (Some(Artifact::CopperTools), Some(Artifact::CopperWeapon)),
        Era::Bronze => (Some(Artifact::BronzeTools), Some(Artifact::BronzeWeapon)),
        Era::Iron => (Some(Artifact::IronTools), Some(Artifact::IronWeapon)),
    };
    let (tool, arm) = if has(era.mark()) { (tool.filter(|_| tools::on(world)), arm) } else { (None, None) };
    let coat = if has(Tech::Weaving) && cloth::on(world) { Artifact::Woollens } else { Artifact::Clothing };
    let (animals, horses) = (world.cfg.husbandry && !world.tribe.nomads, world.cfg.horses && has(Tech::Horsemanship));
    for (i, &id) in grown.iter().enumerate() {
        let s = world.sim_mut(id);
        let mut give = |a: Artifact| s.goods[a as usize] = s.goods[a as usize].max(1);
        give(coat);
        tool.into_iter().for_each(&mut give);
        if i % ARMED == 0 {
            arm.into_iter().for_each(&mut give);
            if has(Tech::Shield) {
                give(Artifact::Shield);
            }
        }
        if animals {
            (0..SPECIES).filter(|&k| k != HORSES || horses).for_each(|k| s.herd[k] += HERD[k]);
        }
    }
    if animals {
        world.stats.first_herd.get_or_insert((0, name.clone()));
    }
    // Nobody later on is the first to do what they already did.
    for craft in learned.into_iter().chain(shared) {
        world.chronicle_invention(tribe, craft as usize);
        world.stats.first_invented[craft as usize].get_or_insert((0, "founders".into(), name.clone()));
    }
    world.activate(t);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begun(era: Era, farming: u32, herding: u32) -> World {
        let cfg = Config { founding_tribes: 2, starting_population: PEOPLE[era as usize], start_era: era, farming_tribes: farming, pastoral_tribes: herding, years: 1, ..Config::default() };
        World::new(cfg, 5)
    }

    #[test]
    fn a_people_lives_in_the_age_it_comes_from() {
        for era in Era::ALL.into_iter().skip(1) {
            for (farming, herding) in [(2, 0), (1, 1)] {
                let mut w = begun(era, farming, herding);
                w.step();
                for t in &w.tribes {
                    assert_eq!((t.era, t.reached), (era, era), "{farming} farming, {herding} herding");
                }
                assert!(w.chronicle.iter().all(|e| !e.text.contains("entered the")), "they came so");
            }
        }
    }

    #[test]
    fn nobody_knows_a_craft_without_what_it_builds_on_and_few_know_the_learned_ones() {
        let w = begun(Era::Iron, 2, 0);
        for s in &w.sims {
            for t in Tech::ALL.into_iter().filter(|&t| tech::knows(s.knows, t)) {
                assert!(t.requires().iter().all(|&r| tech::knows(s.knows, r)), "{} without its ground", t.name());
            }
        }
        let share = |t: Tech| w.sims.iter().filter(|s| tech::knows(s.knows, t)).count();
        assert_eq!(share(Tech::Pottery), w.sims.len());
        assert!((2..w.sims.len() / 2).contains(&share(Tech::Ironworking)), "{} smiths", share(Tech::Ironworking));
        assert_eq!(share(Tech::Coinage), 0, "left to be worked out");
    }

    #[test]
    fn those_who_forage_come_with_stone_whatever_the_others_have() {
        let mut w = begun(Era::Bronze, 1, 0);
        w.step();
        assert_eq!((w.tribes[0].era, w.tribes[1].era), (Era::Bronze, Era::Stone));
        assert_eq!([farmers(Era::Bronze, 0, 1, 4), farmers(Era::Bronze, 2, 0, 4), farmers(Era::Stone, 0, 0, 4), farmers(Era::Iron, 9, 0, 4)], [3, 2, 0, 4]);
    }
}
