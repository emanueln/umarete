//! Descent: whether the seat, like the land, goes through sons, and what a ruler's widow does for a
//! child too young to rule.
//!
//! Without this the seat goes to the eldest child, son or daughter alike, and nobody minds whether
//! whoever they would like to lead is a man or a woman. Most peoples of these ages did mind.
//!
//! **Through fathers.** How far a people's land goes to sons only (`inheritance::Custom::sons`, or,
//! where there is no such custom, half of how far it splits work by sex) is how far power goes
//! through men too. Where land goes to sons more often than not, so does the seat: the eldest son
//! of the last ruler comes before any of his sisters, wherever custom calls for a child of the last
//! (a kingship, a hereditary chiefdom, the backing custom gives an heir). In a kingship a brother or
//! a nephew of the last ruler comes before a daughter, and a daughter follows only where there is no
//! man of the family to take it.
//!
//! **Who people want.** Whoever weighs whom they would sooner have lead (`heirs::liking`) thinks the
//! less of a woman for it, by as much as their people's land goes to sons. A woman may still be
//! backed for what she is and whom she has with her, and may still take the seat by force.
//!
//! **Who will fight for her.** When a woman fights for the seat or for her place, as challenger or
//! as the one challenged, each who came to her side stays out with the same chance as she is thought
//! the less of, so a woman with a following as strong as a man's brings fewer of them to the fight.
//!
//! **A mother for the seat.** Where a ruler dies leaving a child too young to rule as heir to a
//! kingship, the child's mother, if she is alive, free and among the people, minds the seat until
//! the child is grown, before any other kin. She may be loath to give it up when the time comes,
//! like anyone else who minded it.
//!
//! Who stays out is rolled on `World::descent_rng`, only for a woman's side where power goes
//! through fathers. `--no-descent` turns it off.

use crate::culture;
use crate::sim::{Sim, SimId};
use crate::world::World;
use rand::Rng;
use rand_chacha::ChaCha8Rng;

/// Share of land going to sons above which the eldest son comes before his sisters for the seat.
const THROUGH_FATHERS: f32 = 0.5;
/// What a woman loses in the eyes of those weighing whom to back, where all land goes to sons.
const SLIGHT: f32 = 0.5;
/// How far work split by sex speaks for sons where a people has no custom of inheritance.
const PLOWLESS: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Rulers seated, men and women, where power goes through fathers and where it doesn't.
    pub fathers_men: u32,
    pub fathers_women: u32,
    pub open_men: u32,
    pub open_women: u32,
    /// Those who would have fought for a woman and stayed out.
    pub held_back: u32,
    /// Mothers who came to mind the seat for a child, and anyone else who did.
    pub mothers: u32,
    pub regents: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.descent
}

/// How far power in the active tribe goes through men, 0 to 1.
pub(crate) fn fathers(world: &World) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let custom = if crate::inheritance::on(world) { crate::inheritance::custom(world, world.tribe.id) } else { None };
    custom.map_or(PLOWLESS * world.tribe.customs[culture::DIVISION], |c| c.sons).clamp(0.0, 1.0)
}

/// Whether the active tribe looks to sons before daughters for the seat.
pub(crate) fn sons_first(world: &World) -> bool {
    on(world) && fathers(world) > THROUGH_FATHERS
}

/// What puts someone ahead of their siblings for the seat: 1 for a son where sons come first.
pub(crate) fn first(world: &World, s: &Sim) -> u8 {
    (sons_first(world) && !s.is_female()) as u8
}

/// What being a woman takes from how much someone would like to see her lead.
pub(crate) fn slight(world: &World, c: &Sim) -> f32 {
    if on(world) && c.is_female() { SLIGHT * fathers(world) } else { 0.0 }
}

/// Some of those who came to `leader`'s side stay out, if she is a woman and power goes through fathers.
/// A fight only weighed beforehand rolls on its own `dice` and isn't counted (`settle` false).
pub(crate) fn hold_back(world: &mut World, leader: SimId, allies: &mut Vec<SimId>, mut dice: Option<&mut ChaCha8Rng>, settle: bool) {
    let p = slight(world, world.sim(leader));
    if p <= 0.0 || allies.is_empty() || !sons_first(world) {
        return;
    }
    let before = allies.len();
    allies.retain(|_| !dice.as_deref_mut().unwrap_or(&mut world.descent_rng).gen_bool(p as f64));
    if settle {
        world.stats.descent.held_back += (before - allies.len()) as u32;
    }
}

/// The mother of a child too young to rule, if she can mind the seat for them.
pub(crate) fn mother(world: &World, child: SimId) -> Option<SimId> {
    if !on(world) {
        return None;
    }
    let m = world.sim(child).mother?;
    let s = world.sim(m);
    (s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribe.members.contains(&m)).then_some(m)
}

/// A mother came to mind the seat.
pub(crate) fn minds(world: &mut World) {
    world.stats.descent.mothers += 1;
}

/// The active tribe has a new ruler.
pub(crate) fn seated(world: &mut World, ruler: SimId) {
    if !on(world) {
        return;
    }
    // Whoever minds the seat for a child is counted apart.
    if world.tribe.state.minds.is_some() {
        world.stats.descent.regents += 1;
        return;
    }
    let woman = world.sim(ruler).is_female();
    let through = sons_first(world);
    let t = &mut world.stats.descent;
    match (through, woman) {
        (true, false) => t.fathers_men += 1,
        (true, true) => t.fathers_women += 1,
        (false, false) => t.open_men += 1,
        (false, true) => t.open_women += 1,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub women: u32,
    pub rulers: u32,
}

pub(crate) const CSV_HEAD: &str = ",women_seated,rulers_seated";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{}", self.women, self.rulers)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.descent;
    Year { women: t.fathers_women + t.open_women, rulers: t.fathers_men + t.fathers_women + t.open_men + t.open_women }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.descent;
    let share = |w: u32, m: u32| if w + m > 0 { 100.0 * w as f32 / (w + m) as f32 } else { 0.0 };
    format!(
        "Descent: where power went through fathers {} rulers were seated, {} of them women ({:.0}%); elsewhere {}, {} of them women ({:.0}%); besides, {} minded the seat for a child, {} of them the child's mother; {} who came to a woman's side in a fight stayed out",
        t.fathers_men + t.fathers_women,
        t.fathers_women,
        share(t.fathers_women, t.fathers_men),
        t.open_men + t.open_women,
        t.open_women,
        share(t.open_women, t.open_men),
        t.regents,
        t.mothers,
        t.held_back
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// One people whose land goes to sons as often as `sons`.
    fn people(on: bool, sons: f32) -> World {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: 8, descent: on, inheritance: true, farming: true, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.activate(0);
        let id = w.tribe.id;
        w.heirship.insert(id, crate::inheritance::Custom { sons, ..Default::default() });
        w
    }

    fn set_sons(w: &mut World, sons: f32) {
        let id = w.tribe.id;
        w.heirship.insert(id, crate::inheritance::Custom { sons, ..Default::default() });
    }

    #[test]
    fn power_goes_through_fathers_as_far_as_land_goes_to_sons() {
        let mut w = people(true, 0.8);
        assert!(sons_first(&w));
        assert!((fathers(&w) - 0.8).abs() < 1e-6);
        set_sons(&mut w, 0.4);
        assert!(!sons_first(&w));
        // Without a custom of inheritance, work split by sex speaks half way: not far enough alone.
        w.cfg.inheritance = false;
        w.tribe.customs[culture::DIVISION] = 1.0;
        assert!((fathers(&w) - 0.5).abs() < 1e-6 && !sons_first(&w));
        let off = people(false, 1.0);
        assert!(!sons_first(&off));
        assert_eq!(fathers(&off), 0.0);
    }

    #[test]
    fn sons_come_first_and_women_are_slighted_only_where_power_goes_through_fathers() {
        let mut w = people(true, 1.0);
        let mut m = w.tribe.members.clone();
        m.sort_unstable();
        let (son, daughter) = {
            let a = m.iter().copied().find(|&x| !w.sim(x).is_female());
            let b = m.iter().copied().find(|&x| w.sim(x).is_female());
            (a, b)
        };
        let (Some(son), Some(daughter)) = (son, daughter) else { return };
        assert_eq!((first(&w, w.sim(son)), first(&w, w.sim(daughter))), (1, 0));
        assert!(slight(&w, w.sim(daughter)) > 0.0);
        assert_eq!(slight(&w, w.sim(son)), 0.0);
        set_sons(&mut w, 0.0);
        assert_eq!((first(&w, w.sim(son)), slight(&w, w.sim(daughter))), (0, 0.0));
    }

    #[test]
    fn some_stay_out_of_a_womans_fight_only_where_power_goes_through_fathers() {
        let mut w = people(true, 1.0);
        let mut m = w.tribe.members.clone();
        m.sort_unstable();
        let Some(her) = m.iter().copied().find(|&x| w.sim(x).is_female()) else { return };
        let Some(him) = m.iter().copied().find(|&x| !w.sim(x).is_female()) else { return };
        let side: Vec<SimId> = (0..400).map(|_| m[0]).collect();
        let mut theirs = side.clone();
        hold_back(&mut w, him, &mut theirs, None, true);
        assert_eq!((theirs.len(), w.descent_rng.get_word_pos()), (400, 0), "nobody stays out of a man's fight");
        let mut hers = side.clone();
        hold_back(&mut w, her, &mut hers, None, true);
        // Half of them stay out.
        assert!((160..=240).contains(&hers.len()), "{}", hers.len());
        assert_eq!(w.stats.descent.held_back as usize, 400 - hers.len());
        // Weighing a fight beforehand leaves no trace.
        let (rng, tally) = (w.descent_rng.clone(), w.stats.descent);
        let mut dice: ChaCha8Rng = rand::SeedableRng::seed_from_u64(1);
        let mut weighed = side.clone();
        hold_back(&mut w, her, &mut weighed, Some(&mut dice), false);
        assert!((160..=240).contains(&weighed.len()), "{}", weighed.len());
        assert!(rng == w.descent_rng && tally == w.stats.descent);
        set_sons(&mut w, 0.2);
        let mut open = side.clone();
        hold_back(&mut w, her, &mut open, None, true);
        assert_eq!(open.len(), 400);
        let mut off = people(false, 1.0);
        let mut all = side;
        hold_back(&mut off, her, &mut all, None, true);
        assert_eq!((all.len(), off.descent_rng.get_word_pos()), (400, 0));
    }

    #[test]
    fn a_living_free_mother_minds_the_seat() {
        let mut w = people(true, 0.5);
        let mut m = w.tribe.members.clone();
        m.sort_unstable();
        let Some(mum) = m.iter().copied().find(|&x| w.sim(x).is_female()) else { return };
        let child = m.iter().copied().find(|&x| x != mum).unwrap();
        w.sim_mut(child).mother = Some(mum);
        w.sim_mut(mum).age = 30 * 12;
        assert_eq!(mother(&w, child), Some(mum));
        w.sim_mut(mum).alive = false;
        assert_eq!(mother(&w, child), None);
        let off = people(false, 0.5);
        assert_eq!(mother(&off, child), None);
    }
}
