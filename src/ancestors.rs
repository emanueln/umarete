//! Ancestors: the dead lie where their people camped, and the ground they lie
//! in comes to mean something.
//!
//! Every burial gives a tribe roots in a parcel, which fade over a few
//! generations. How much roots matter is a custom like any other (see
//! `culture`): people who honour their dead turn out more readily to defend
//! them, are slow to leave them even for better ground, and hold it against
//! whoever took them. Honouring them costs time every month, and goods that go
//! into the grave instead of to the heirs. Without roots it is all cost.
//!
//! A band that splits off has the same dead. So ground only counts as lost to
//! someone with no share in the graves there.

use crate::camp::NO_CAMP;
use crate::culture;
use crate::sim::SimId;
use crate::world::{Tribe, World};

/// One people's roots in a parcel: burials there, less what is forgotten.
#[derive(Clone, Debug, PartialEq)]
pub struct Roots {
    pub tribe: u32,
    pub dead: f32,
}

/// What a child's grave counts for next to an adult's.
const CHILD: f32 = 0.3;
/// Share of the dead forgotten each month: about two thirds within 80 years.
const FORGET: f32 = 0.001;
/// Below this nothing is remembered.
const FORGOTTEN: f32 = 0.1;
/// Burials at which a parcel holds its people half as much as it ever could.
const HALF: f32 = 20.0;
/// How much more readily people turn out for ground that holds them fully.
const STAND: f32 = 0.5;
/// Months of food people would forgo to stay by their dead.
const LOYALTY: f32 = 2.0;
/// How much better land looks where one's own dead lie.
const HOMELAND: f32 = 1.0;
/// Relations lost at once when ground with roots is taken, and each month that
/// someone else sits on it.
const DESECRATION: f32 = 0.5;
const GRIEVANCE: f32 = 0.01;
/// Share of working time that goes to rites where custom puts the dead first.
pub const RITES: f32 = 0.05;
/// Share of that which goes into the rites of a faith, where a tribe holds them.
const FOLDED: f32 = 0.5;
/// Share of a dead adult's food buried or feasted away there.
const GRAVE_GOODS: f32 = 0.3;

/// How deep a tribe's roots in a parcel go, 0 to 1.
pub fn depth(world: &World, tribe: u32, cell: usize) -> f32 {
    let Some(roots) = world.land.roots.get(cell) else { return 0.0 };
    let dead = roots.iter().find(|r| r.tribe == tribe).map_or(0.0, |r| r.dead);
    dead / (dead + HALF)
}

/// How strongly a parcel holds a tribe: its roots there, as far as custom
/// makes them matter, 0 to 1.
pub fn hold(world: &World, tribe: &Tribe, cell: usize) -> f32 {
    if !world.cfg.ancestors {
        return 0.0;
    }
    tribe.customs[culture::ANCESTORS] * depth(world, tribe.id, cell)
}

/// A tribe's claim to a parcel another holds: how far its roots there go
/// beyond the holder's.
pub fn claim(world: &World, tribe: &Tribe, cell: usize) -> f32 {
    let holder = world.land.owner[cell];
    if !world.cfg.ancestors || holder == tribe.id || holder == crate::land::NO_OWNER {
        return 0.0;
    }
    tribe.customs[culture::ANCESTORS] * (depth(world, tribe.id, cell) - depth(world, holder, cell)).max(0.0)
}

/// How much more readily people turn out to defend ground with this hold on them.
pub fn stand(hold: f32) -> f32 {
    1.0 + STAND * hold
}

/// The hold of the ground they camp on over a tribe's adults, on average.
pub fn hold_of_camps(world: &World, tribe: &Tribe) -> f32 {
    if !world.cfg.ancestors {
        return 0.0;
    }
    let adults = tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult() && s.camp != NO_CAMP);
    let (sum, n) = adults.fold((0.0, 0.0f32), |(sum, n), s| (sum + hold(world, tribe, s.camp), n + 1.0));
    sum / n.max(1.0)
}

/// Food the active tribe's people would forgo not to leave one parcel for
/// another: less, or nothing, if their dead lie there too.
pub fn reluctance(world: &World, need: f32, here: usize, there: usize) -> f32 {
    LOYALTY * need * (hold(world, &world.tribe, here) - hold(world, &world.tribe, there))
}

/// What land is worth to a tribe, next to what it yields.
pub fn dearness(hold: f32) -> f32 {
    1.0 + HOMELAND * hold
}

/// Share of their time the active tribe's people have left after rites.
pub fn after_rites(world: &World) -> f32 {
    if world.cfg.ancestors { 1.0 - RITES * world.tribe.customs[culture::ANCESTORS] } else { 1.0 }
}

/// The same after rites of faith too. A tribe that holds those remembers its dead
/// at them, which spares it part of the time that would take by itself.
pub fn after_all_rites(world: &World) -> f32 {
    let left = after_rites(world);
    if !crate::belief::holds_rites(world) {
        return left;
    }
    let (dead, faith) = (1.0 - left, 1.0 - crate::belief::after_rites(world));
    // It takes at least as long as either would alone.
    1.0 - (dead + faith - (FOLDED * dead).min(faith))
}

/// Bury one of the active tribe's dead at their camp, with a share of what
/// they had put by.
pub fn bury(world: &mut World, id: SimId) {
    let s = world.sim(id);
    if !world.cfg.ancestors || !s.is_born() || s.camp == NO_CAMP {
        return;
    }
    let (cell, adult, tribe) = (s.camp, s.is_adult(), world.tribe.id);
    let counts = if adult { 1.0 } else { CHILD };
    let roots = &mut world.land.roots[cell];
    match roots.iter_mut().find(|r| r.tribe == tribe) {
        Some(r) => r.dead += counts,
        None => roots.push(Roots { tribe, dead: counts }),
    }
    if adult {
        let share = GRAVE_GOODS * world.tribe.customs[culture::ANCESTORS];
        let s = world.sim_mut(id);
        let given = share * (s.store + s.grain);
        s.store *= 1.0 - share;
        s.grain *= 1.0 - share;
        world.stats.grave_goods += given as f64;
    }
}

/// A band that split off keeps the dead it shares with those it left.
pub fn share(world: &mut World, parent: u32, daughter: u32) {
    for roots in &mut world.land.roots {
        if let Some(dead) = roots.iter().find(|r| r.tribe == parent).map(|r| r.dead) {
            roots.push(Roots { tribe: daughter, dead });
        }
    }
}

/// A band that joins another brings its dead along.
pub fn merge(world: &mut World, band: u32, host: u32) {
    for roots in &mut world.land.roots {
        let Some(i) = roots.iter().position(|r| r.tribe == band) else { continue };
        let dead = roots.swap_remove(i).dead;
        match roots.iter_mut().find(|r| r.tribe == host) {
            Some(r) => r.dead += dead,
            None => roots.push(Roots { tribe: host, dead }),
        }
    }
}

/// Tribe `loser` lost a parcel to tribe `winner`: descendants of the dead
/// there won't forget it.
pub fn taken(world: &mut World, winner: usize, loser: usize, cell: usize) {
    let lost = claim(world, &world.tribes[loser], cell);
    if lost > 0.0 {
        let (w, l) = (world.tribes[winner].id, world.tribes[loser].id);
        world.shift_relation(w, l, -DESECRATION * lost);
    }
}

/// Once a month between tribes: the dead are slowly forgotten, and people who
/// remember theirs resent whoever lives over them.
pub fn month(world: &mut World) {
    if !world.cfg.ancestors {
        return;
    }
    let living: Vec<u32> = world.tribes.iter().map(|t| t.id).chain(world.new_tribes.iter().map(|t| t.id)).collect();
    for roots in &mut world.land.roots {
        for r in roots.iter_mut() {
            r.dead *= 1.0 - FORGET;
        }
        roots.retain(|r| r.dead > FORGOTTEN && living.contains(&r.tribe));
    }
    let mut wrongs = Vec::new();
    for t in &world.tribes {
        for cell in 0..world.land.len() {
            let wrong = claim(world, t, cell);
            if wrong > 0.0 {
                wrongs.push((world.land.owner[cell], t.id, wrong));
            }
        }
    }
    for (holder, tribe, wrong) in wrongs {
        world.shift_relation(holder, tribe, -GRIEVANCE * wrong);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::DeathCause;
    use crate::politics::ElectionMethod;
    use crate::world::Config;

    fn world() -> World {
        let cfg = Config {
            capacity: 160.0,
            grid: 4,
            founding_tribes: 2,
            starting_population: 20,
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
            camps: true,
            restraint: false,
            war_prep: false,
            fire: true,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: true,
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
        for t in &mut w.tribes {
            t.customs[culture::ANCESTORS] = 1.0;
        }
        w
    }

    fn root(w: &mut World, cell: usize, tribe: u32, dead: f32) {
        w.land.roots[cell].push(Roots { tribe, dead });
    }

    #[test]
    fn the_dead_are_buried_at_their_camp_with_some_of_their_food() {
        let mut w = world();
        w.activate(0);
        let (id, cell) = (w.tribe.members[0], w.tribe.cells[0]);
        (w.sim_mut(id).camp, w.sim_mut(id).store, w.sim_mut(id).grain) = (cell, 4.0, 6.0);
        w.kill(id, DeathCause::OldAge);
        bury(&mut w, id);
        assert_eq!(w.land.roots[cell], vec![Roots { tribe: 0, dead: 1.0 }]);
        assert!((w.sim(id).store + w.sim(id).grain - 10.0 * (1.0 - GRAVE_GOODS)).abs() < 1e-4);
        assert!(after_rites(&w) < 1.0);
        w.tribe.customs[culture::ANCESTORS] = 0.0;
        assert_eq!((after_rites(&w), hold(&w, &w.tribe, cell)), (1.0, 0.0), "nobody minds the graves");
    }

    #[test]
    fn nothing_is_buried_or_remembered_without_ancestors() {
        let mut w = world();
        w.cfg.ancestors = false;
        w.activate(0);
        let (id, cell) = (w.tribe.members[0], w.tribe.cells[0]);
        (w.sim_mut(id).camp, w.sim_mut(id).store) = (cell, 4.0);
        bury(&mut w, id);
        assert!(w.land.roots[cell].is_empty() && w.sim(id).store == 4.0);
    }

    #[test]
    fn land_is_only_lost_to_those_with_no_share_in_the_graves() {
        let mut w = world();
        let cell = w.tribes[0].cells[0];
        root(&mut w, cell, 0, 40.0);
        assert_eq!(claim(&w, &w.tribes[0], cell), 0.0, "it is still theirs");
        w.land.owner[cell] = w.tribes[1].id;
        let lost = claim(&w, &w.tribes[0], cell);
        assert!(lost > 0.6, "{lost}");
        month(&mut w);
        assert!(w.relation(0, 1) < 0.0, "they resent it");
        // A band of their own people has the same dead.
        w.land.roots[cell].clear();
        root(&mut w, cell, 0, 40.0);
        share(&mut w, 0, 1);
        assert_eq!(claim(&w, &w.tribes[0], cell), 0.0);
    }

    #[test]
    fn the_dead_are_forgotten_in_a_few_generations() {
        let mut w = world();
        root(&mut w, 0, 0, 20.0);
        root(&mut w, 1, 99, 20.0);
        for _ in 0..12 * 80 {
            month(&mut w);
        }
        let left = w.land.roots[0][0].dead;
        assert!((6.0..9.0).contains(&left), "{left}");
        assert!(w.land.roots[1].is_empty(), "nobody is left to remember");
    }
}
