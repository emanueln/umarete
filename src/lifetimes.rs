//! How many children a woman has, and how long people live who live long.
//!
//! Without this a farmer's wife weans each child after a year and has the next soon
//! after, until she is in her middle forties, and has ten in all. Few people
//! anywhere had so many who didn't try for it. Porridge lets a mother wean sooner,
//! but not by half; not every month that could bring a child does; and most women
//! have had their last by forty or so.
//!
//! Those who got through their childhood and their wars grew old: at sixty most had
//! some ten years to go, not two. So there are fewer children to feed for everyone who can work, and
//! more old people, who know a good deal.
//!
//! `--no-lifetimes` turns it off. It draws nothing of its own.

use crate::sim::{Sim, ages};
use crate::maths::Maths;
use crate::world::World;

/// How much sooner grain weans a child, and what is left of the chance that a
/// month brings one.
const PORRIDGE: f32 = 0.2;
const TAKES: f32 = 0.6;
/// Age from which women have children less and less readily, and from which none do.
const FEWER_FROM: f32 = 34.0 * 12.0;
const LAST: f32 = 44.0 * 12.0;
/// Years in which the danger of dying of old age goes up by e: 5 without this.
const YEARS: f64 = 7.5;

pub(crate) fn on(world: &World) -> bool {
    world.cfg.lifetimes
}

/// How much sooner babies are weaned on nothing but grain, where it is `usual` otherwise.
pub(crate) fn porridge(world: &World, usual: f32) -> f32 {
    if on(world) { PORRIDGE } else { usual }
}

/// What is left of a woman's chance to conceive.
pub(crate) fn readiness(world: &World, age: u32) -> f32 {
    if on(world) { TAKES * (1.0 - (age as f32 - FEWER_FROM) / (LAST - FEWER_FROM)).clamp(0.0, 1.0) } else { 1.0 }
}

/// What is left of the danger of dying of old age.
pub(crate) fn ageing(world: &World, s: &Sim) -> f64 {
    if !on(world) || s.age >= ages::MAX {
        return 1.0;
    }
    let past = s.age.saturating_sub(ages::SENESCENCE) as f64 / 12.0;
    (past / YEARS - past / 5.0).e_to()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn women_have_their_last_child_sooner_and_the_old_last_longer() {
        let mut w = World::new(Config { lifetimes: true, ..Config::bare() }, 3);
        let at = |w: &World, years: u32| readiness(w, years * 12);
        assert!(at(&w, 25) == TAKES && at(&w, 40) < 0.5 * TAKES && at(&w, 45) == 0.0);
        w.sims[0].age = 60 * 12;
        assert!(ageing(&w, &w.sims[0]) < 0.4);
        w.sims[0].age = 40 * 12;
        assert_eq!(ageing(&w, &w.sims[0]), 1.0);
        w.sims[0].age = ages::MAX;
        assert_eq!(ageing(&w, &w.sims[0]), 1.0, "nobody lives for ever");
        w.cfg.lifetimes = false;
        w.sims[0].age = 60 * 12;
        assert_eq!((at(&w, 40), ageing(&w, &w.sims[0]), porridge(&w, 0.5)), (1.0, 1.0, 0.5));
    }
}
