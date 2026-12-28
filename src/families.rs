//! How many children a household raises, and whose: newborns left to die in hard times, and
//! orphans taken in by those who have none.
//!
//! Without this every child born is raised, as far as there is food for it, and an orphan with no
//! kin is only put under a patron or the chief (see `life::take_in_orphans`). Peoples of these ages
//! shaped their families on purpose.
//!
//! **Newborns not raised.** A mother who can't feed another child may leave a newborn to die. Nobody
//! decides it for her, and nothing makes it a rule. What weighs on her is how hungry her hearth is,
//! whether another child of hers is still at the breast, and how many small ones she has already. How
//! much she cares for her children (`Trait::ParentalInvestment`) holds her back. A daughter is
//! left a little sooner where work is split by sex (`culture::DIVISION`), since sons will work the
//! fields and daughters marry out. A child that isn't raised dies (`DeathCause::Exposed`).
//!
//! **Orphans taken in.** Once a year a grown man or woman of thirty to fifty-five who has no living
//! child, is free and has fields or food put by may take in an orphan of their people: a child under
//! twelve whose father and mother are both dead or gone. Kin are taken in first, then those of the
//! same camp. The child eats at the new hearth, follows the one who took them in, and counts as their
//! child when the estate passes on, so a household without an heir gets one.
//!
//! Draws from `World::families_rng` only for newborns. With `--no-family-size` every child is raised
//! and nobody takes in an orphan, as before.

use rand::Rng;

use crate::camp;
use crate::culture;
use crate::genes::Trait;
use crate::sim::{DeathCause, SimId, ages};
use crate::social;
use crate::world::World;

/// Chance a mother with every reason to doesn't raise a newborn, before what holds her back.
const MOST: f64 = 0.6;
/// How much a child still at the breast weighs, and each small child beyond the first three.
const NURSING: f32 = 0.3;
const CROWDED: f32 = 0.1;
/// Months after its birth that a child is still at the breast.
const AT_THE_BREAST: u32 = 30;
/// Small children a mother takes in her stride.
const EASY: usize = 3;
/// How much sooner a daughter is left where all work is split by sex.
const DAUGHTERS: f32 = 0.5;
/// Ages, in years, of those who take in an orphan, and of orphans taken in.
const ADOPTERS: (u32, u32) = (30, 55);
const ORPHANS: u32 = 12;
/// Months of food someone without fields needs put by to take in a child.
const MEANS: f32 = 6.0;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Newborns not raised, of them daughters, and orphans taken in, of them by kin.
    pub exposed: u32,
    pub daughters: u32,
    pub adopted: u32,
    pub by_kin: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.family_size
}

/// How much reason the mother of a newborn has not to raise it, 0 to 1.
fn pressure(world: &World, mother: SimId, child: SimId) -> f32 {
    let m = world.sim(mother);
    let hungry = (m.starvation.max(0.0) / m.starvation_limit().max(1e-6)).clamp(0.0, 1.0);
    let small: Vec<SimId> = m.children.iter().copied().filter(|&c| c != child && world.sim(c).alive && world.sim(c).is_born() && !world.sim(c).is_adult()).collect();
    let nursing = small.iter().any(|&c| world.sim(c).age < ages::BIRTH + AT_THE_BREAST);
    let crowded = small.len().saturating_sub(EASY) as f32;
    (hungry + if nursing { NURSING } else { 0.0 } + CROWDED * crowded).min(1.0)
}

/// A child has just been born. Returns whether its mother leaves it to die.
pub(crate) fn born(world: &mut World, child: SimId) -> bool {
    if !on(world) {
        return false;
    }
    let Some(mother) = world.sim(child).mother.filter(|&m| world.sim(m).alive) else { return false };
    // Nobody gives up the child of whoever is played for them.
    if crate::living::is(world, mother) || world.sim(child).father.is_some_and(|f| crate::living::is(world, f)) {
        return false;
    }
    let push = pressure(world, mother, child);
    if push <= 0.0 {
        return false;
    }
    let cares = world.sim(mother).t(Trait::ParentalInvestment) / 100.0;
    let daughter = world.sim(child).is_female();
    let sooner = if daughter { 1.0 + DAUGHTERS * world.tribe_around(mother).customs[culture::DIVISION] } else { 1.0 };
    let p = (MOST * f64::from(push * sooner * (1.0 - cares).clamp(0.0, 1.0))).clamp(0.0, 1.0);
    if !world.families_rng.gen_bool(p) {
        return false;
    }
    world.stats.families.exposed += 1;
    world.stats.families.daughters += daughter as u32;
    world.kill(child, DeathCause::Exposed);
    true
}

/// Whether someone has a living child.
fn childless(world: &World, id: SimId) -> bool {
    !world.sim(id).children.iter().any(|&c| world.sim(c).alive)
}

/// A year has gone by: those without children take in orphans, and those taken in who have grown
/// up or died are let go, as are those who have lost whoever took them in, so that another may.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) {
        return;
    }
    let adopted = std::mem::take(&mut world.adopted);
    world.adopted = adopted.into_iter().filter(|&(c, a)| world.sim(c).alive && !world.sim(c).is_adult() && world.sim(a).alive && world.sim(a).tribe == world.sim(c).tribe).collect();
    for t in 0..world.tribes.len() {
        let members = world.tribes[t].members.clone();
        let gone = |world: &World, p: Option<SimId>| p.is_none_or(|p| !world.sim(p).alive || world.sim(p).tribe != world.tribes[t].id);
        let mut orphans: Vec<SimId> = members
            .iter()
            .copied()
            .filter(|&c| {
                let s = world.sim(c);
                s.alive && s.is_born() && s.age < ages::BIRTH + 12 * ORPHANS && s.bond.is_none() && !world.adopted.contains_key(&c) && gone(world, s.mother) && gone(world, s.father)
            })
            .collect();
        if orphans.is_empty() {
            continue;
        }
        let adopters: Vec<SimId> = members
            .iter()
            .copied()
            .filter(|&a| {
                let s = world.sim(a);
                let years = s.age.saturating_sub(ages::BIRTH) / 12;
                s.alive && s.is_adult() && s.bond.is_none() && (ADOPTERS.0..=ADOPTERS.1).contains(&years) && childless(world, a) && (!s.fields.is_empty() || s.store >= MEANS)
            })
            .collect();
        for a in adopters {
            if orphans.is_empty() {
                break;
            }
            // Brothers and sisters, and those close to a parent: aunts, uncles, grandparents, step-parents.
            let kin = |c: SimId| {
                let child = world.sim(c);
                [Some(c), child.mother, child.father].into_iter().flatten().any(|x| social::close_kin(world.sim(a), world.sim(x)))
            };
            let pick = orphans.iter().position(|&c| kin(c)).map(|i| (i, true)).or_else(|| orphans.iter().position(|&c| camp::same(world, a, c)).map(|i| (i, false)));
            let Some((i, by_kin)) = pick else { continue };
            let child = orphans.remove(i);
            world.adopted.insert(child, a);
            world.sims.touch();
            world.sim_mut(a).children.push(child);
            world.sim_mut(child).patron = Some(a);
            world.stats.families.adopted += 1;
            world.stats.families.by_kin += by_kin as u32;
        }
    }
}

/// How it stands at a year's end: newborns not raised and orphans taken in so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Year {
    pub exposed: u32,
    pub adopted: u32,
}

pub(crate) fn year(world: &World) -> Year {
    Year { exposed: world.stats.families.exposed, adopted: world.stats.families.adopted }
}

pub(crate) const CSV_HEAD: &str = ",newborns_not_raised,orphans_taken_in";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{}", self.exposed, self.adopted)
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.families;
    let share = 100.0 * t.exposed as f64 / f64::from(world.stats.births.max(1));
    format!(
        "Families: {} newborns not raised ({:.1}% of births), {} of them daughters; {} orphans taken in by those with no child of their own, {} of them by kin; {} raised by them now",
        t.exposed, share, t.daughters, t.adopted, t.by_kin, world.adopted.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn nobody_is_left_without_it() {
        let cfg = Config { starting_population: 30, family_size: false, ..Config::bare() };
        let mut w = World::new(cfg, 1);
        let rng = w.families_rng.clone();
        let child = w.tribes[0].members[0];
        assert!(!born(&mut w, child));
        new_year(&mut w);
        assert_eq!(w.families_rng, rng, "no draws");
        assert!(w.adopted.is_empty());
    }

    #[test]
    fn an_orphan_is_taken_in_and_again_when_that_one_dies() {
        let cfg = Config { starting_population: 30, family_size: true, ..Config::bare() };
        let mut w = World::new(cfg, 1);
        let m = w.tribes[0].members.clone();
        let (child, first, second) = (m[0], m[1], m[2]);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner, s.bond) = (ages::BIRTH + 12 * 60, None, None, None, None);
            s.children.clear();
        }
        w.sim_mut(child).age = ages::BIRTH + 12 * 5;
        let willing = |w: &mut World, id: SimId| (w.sim_mut(id).age, w.sim_mut(id).store) = (ages::BIRTH + 12 * 40, MEANS);
        willing(&mut w, first);
        new_year(&mut w);
        assert_eq!(w.adopted.get(&child), Some(&first));
        assert_eq!(crate::household::hearth(&w, child), first);
        assert!(social::close_kin(w.sim(first), w.sim(child)) && social::close_kin(w.sim(child), w.sim(first)), "they never marry");
        willing(&mut w, second);
        new_year(&mut w);
        assert_eq!(w.adopted.get(&child), Some(&first), "they stay where they are");
        w.kill(first, DeathCause::OldAge);
        new_year(&mut w);
        assert_eq!(w.adopted.get(&child), Some(&second));
        assert_eq!(w.stats.families.adopted, 2);
    }

    #[test]
    fn an_aunt_comes_before_a_stranger() {
        let cfg = Config { starting_population: 30, family_size: true, ..Config::bare() };
        let mut w = World::new(cfg, 1);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner, s.bond) = (ages::BIRTH + 12 * 60, None, None, None, None);
            s.children.clear();
        }
        // Their mother and her sister are both daughters of someone long dead.
        let (stranger, orphan, mother, aunt, grandmother) = (m[5], m[1], m[2], m[3], m[4]);
        let first = m[0];
        for c in [first, orphan] {
            w.sim_mut(c).age = ages::BIRTH + 12 * 5;
        }
        w.sim_mut(orphan).mother = Some(mother);
        w.sim_mut(mother).mother = Some(grandmother);
        w.sim_mut(aunt).mother = Some(grandmother);
        w.kill(mother, DeathCause::OldAge);
        w.kill(grandmother, DeathCause::OldAge);
        (w.sim_mut(aunt).age, w.sim_mut(aunt).store) = (ages::BIRTH + 12 * 40, MEANS);
        new_year(&mut w);
        assert_eq!(w.adopted.get(&orphan), Some(&aunt));
        assert!(!w.adopted.contains_key(&first) && !w.adopted.values().any(|&a| a == stranger));
        assert_eq!(w.stats.families.by_kin, 1);
    }

    #[test]
    fn a_mother_with_every_reason_may_not_raise_a_newborn() {
        let cfg = Config { starting_population: 30, family_size: true, ..Config::bare() };
        let mut w = World::new(cfg, 1);
        let m = w.tribes[0].members.clone();
        let (mother, child) = (m[0], m[1]);
        w.sim_mut(mother).children = vec![child];
        (w.sim_mut(child).mother, w.sim_mut(child).age) = (Some(mother), ages::BIRTH);
        w.sim_mut(mother).starvation = 0.0;
        let rng = w.families_rng.clone();
        assert!(!born(&mut w, child) && w.families_rng == rng, "with no reason not to, she raises it");
        w.sim_mut(mother).starvation = w.sim(mother).starvation_limit();
        assert!(w.sim(mother).t(Trait::ParentalInvestment) < 100.0);
        assert!((0..2000).any(|_| born(&mut w, child)));
        assert!(!w.sim(child).alive);
        assert_eq!((w.stats.families.exposed, w.stats.deaths[DeathCause::Exposed as usize]), (1, 1));
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
