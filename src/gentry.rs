//! What keeps a family noble, and who gets the seats.
//!
//! **Office goes to the well-born.** Where some are held to be better than others by
//! birth, rulers look among the great houses for someone to govern in their name,
//! and are chosen from among them. A commoner who comes to rule or govern
//! all the same is one of the great before long.
//!
//! **A name has to be kept up.** Nobles are few because it takes land, rents, a full
//! storehouse or an office to live like one. Whoever has nothing of the kind, and nobody
//! close to them who does, is one of the free folk again after some years, and a house
//! goes under when it has nothing left at all.
//!
//! Drawn on `World::nobility_rng` like the rest of it. `--no-gentry` turns it off.

use crate::eras::Era;
use crate::guilds;
use crate::nobility;
use crate::sim::SimId;
use crate::tenants;
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// How much more fit to govern someone is for their name, next to kinship and a good head.
const WELL_BORN: f32 = 1.2;
/// What a name counts for at the least, where people don't hold that all are equal.
const SOME: f32 = 0.3;
/// How much more of a claim to the seat a noble has than `nobility::deference` allows them.
const BY_RIGHT: f32 = 1.5;
/// Monthly chance that whoever holds office comes to be held for noble.
const RAISED: f64 = 1.0 / 18.0;
/// Yearly chance that someone with nothing to live on like a noble is one no longer.
const SINKS: f64 = 0.25;
/// Plots of a household's own and rented out, and food put by for each, that are enough to live like one.
const LAND: u32 = 8;
const STORES: f32 = 20.0;

pub(crate) fn on(world: &World) -> bool {
    world.cfg.gentry && world.cfg.hierarchy
}

/// Whether the active tribe has rulers people look up to: not where all are equal, nor among
/// those who live by huts and hunting.
pub(crate) fn looks_up(world: &World) -> bool {
    world.tribe.chiefdom && world.tribe.era >= Era::Copper && nobility::equality(world, &world.tribe) <= 0.0
}

/// What a name adds to someone's fitness to govern in the active tribe.
pub(crate) fn fit(world: &World, id: SimId) -> f32 {
    if on(world) && looks_up(world) && nobility::noble(world, id) { WELL_BORN * nobility::aristocracy(world, &world.tribe).max(SOME) } else { 0.0 }
}

/// How much more, or less, what someone's birth does for their claim to the seat is worth.
pub(crate) fn by_right(world: &World) -> f32 {
    if on(world) { BY_RIGHT } else { 1.0 }
}

/// Whether someone rules or governs.
pub(crate) fn in_office(world: &World, id: SimId) -> bool {
    world.tribes.iter().chain([&*world.tribe]).any(|t| t.chief == Some(id) || t.state.governors.iter().any(|g| g.who == id) || t.realm.provinces.iter().any(|p| p.governor == Some(id)))
}

/// Whether someone has enough to live like a noble.
fn of_means(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let land = s.fields.iter().map(|f| f.plots).sum::<u32>() + tenants::rented(world, id);
    land >= LAND || world.sim(crate::household::owner(world, id)).store + s.grain + guilds::purse(world, id) >= STORES || warbands::war_party(world, id).is_some()
}

/// Once a month in the active tribe: those in office come to be held for noble.
pub(crate) fn raise(world: &mut World) {
    if !on(world) || !looks_up(world) {
        return;
    }
    let mut seats: Vec<SimId> = world.tribe.chief.into_iter().chain(world.tribe.state.governors.iter().map(|g| g.who)).chain(world.tribe.realm.provinces.iter().filter_map(|p| p.governor)).collect();
    seats.sort_unstable();
    seats.dedup();
    for id in seats {
        let s = world.sim(id);
        if !s.alive || s.is_bound(world.month) || nobility::noble(world, id) || s.tribe != world.tribe.id || crate::privy::on(world) && !crate::manors::could_found(world, id) || !world.nobility_rng.gen_bool(RAISED) {
            continue;
        }
        // Whoever married into a house is taken for one of it.
        match world.sim(id).partner.and_then(|p| nobility::house_of(world, p)).map(|h| h.id) {
            Some(h) => nobility::join(world, h, id),
            None => {
                nobility::found(world, id);
            }
        }
        world.stats.nobility.raised += 1;
    }
}

/// Once a year for house `h`: whoever can't live like a noble any more is one no longer.
pub(crate) fn sink(world: &mut World, h: usize) {
    if !on(world) || world.noble_houses[h].ended.is_some() || !(world.month as usize + h).is_multiple_of(12) {
        return;
    }
    let members = world.noble_houses[h].members.clone();
    let fine: Vec<bool> = members.iter().map(|&m| world.sim(m).is_adult() && (of_means(world, m) || in_office(world, m))).collect();
    let kept = |world: &World, m: SimId| {
        let s = world.sim(m);
        members.iter().zip(&fine).any(|(&k, &f)| f && (k == m || s.partner == Some(k) || s.mother == Some(k) || s.father == Some(k) || world.sim(k).father == Some(m) || world.sim(k).mother == Some(m)))
    };
    let poor: Vec<SimId> = members.iter().copied().filter(|&m| world.sim(m).is_adult() && !kept(world, m)).collect();
    let (poor, sinks) = if crate::manors::on(world) { (crate::manors::unprovided(world, h), None) } else { (poor, Some(SINKS)) };
    for m in poor {
        let sinks = sinks.unwrap_or_else(|| crate::manors::sinks(world, h, m));
        if !world.nobility_rng.gen_bool(sinks) {
            continue;
        }
        // Their young go with them, unless the other parent is still of the house.
        let young: Vec<SimId> = world.sim(m).children.iter().copied().filter(|&c| {
            let c = world.sim(c);
            let other = if c.mother == Some(m) { c.father } else { c.mother };
            c.alive && !c.is_adult() && c.noble_house == Some(h as u32) && !other.is_some_and(|o| world.sim(o).alive && world.sim(o).noble_house == Some(h as u32))
        }).collect();
        for x in young.into_iter().chain([m]) {
            nobility::leave(world, h, x);
            world.stats.nobility.poor += 1;
        }
    }
    if world.noble_houses[h].members.is_empty() {
        let head = world.noble_houses[h].head;
        let tribe = world.noble_houses[h].tribe;
        let text = format!("The last of the noble house of {} among the {}, {}, had nothing left to live like a noble on", world.noble_houses[h].name, people(tribe), person(head));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        nobility::end(world, h, "was forgotten");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn a_house_with_nothing_goes_under_and_one_with_land_does_not() {
        let mut w = World::new(Config { gentry: true, hierarchy: true, ..Config::bare() }, 3);
        w.activate(0);
        let m: Vec<SimId> = w.tribe.members.iter().copied().filter(|&i| w.sim(i).is_adult() && w.sim(i).partner.is_none()).take(2).collect();
        for &id in &m {
            nobility::found(&mut w, id);
            (w.sim_mut(id).store, w.sim_mut(id).grain) = (0.0, 0.0);
        }
        w.sim_mut(m[1]).store = 2.0 * STORES;
        let (a, b) = (w.sim(m[0]).noble_house.unwrap() as usize, w.sim(m[1]).noble_house.unwrap() as usize);
        for month in 0..12 * 40 {
            w.month = month;
            sink(&mut w, a);
            sink(&mut w, b);
        }
        assert!(!nobility::noble(&w, m[0]) && nobility::noble(&w, m[1]));
        assert!(w.noble_houses[a].ended.is_some() && w.noble_houses[b].ended.is_none());
    }

    #[test]
    fn whoever_rules_is_noble_before_long() {
        let mut w = World::new(Config { gentry: true, hierarchy: true, ..Config::bare() }, 3);
        w.activate(0);
        let chief = *w.tribe.members.iter().find(|&&i| w.sim(i).is_adult()).unwrap();
        w.tribe.chief = Some(chief);
        (w.tribe.chiefdom, w.tribe.era, w.tribe.customs[crate::culture::HIERARCHY]) = (true, Era::Bronze, 0.45);
        for _ in 0..12 * 20 {
            raise(&mut w);
        }
        assert!(nobility::noble(&w, chief) && w.stats.nobility.raised == 1);
    }
}
