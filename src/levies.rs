//! Farmers who go to war when the fields can spare them.
//!
//! Most who fight are farmers. Between harvest and sowing there is little to do at
//! home, and that is when those who lead them set out; while the grain stands they
//! think twice about it. Fighters by trade go at any time.
//!
//! **Called up.** Whoever marched is gone for some months, longer for land than for
//! plunder, and longer still for a host that lies before a town. While they are gone
//! they do next to nothing for their household, and can't defend it either. If they
//! aren't back when it is time to sow or reap, the others do what they can, and there is
//! less to eat that year.
//!
//! Draws nothing of its own. `--no-levies` turns it off.

use crate::farm;
use crate::sim::SimId;
use crate::specialists;
use crate::world::World;

/// How much readier people with fields are to set out while the fields rest, and at any other time.
const SLACK: f64 = 1.8;
const BUSY: f64 = 0.6;
/// Months a raid, a war for land and a conquest take out of someone's year.
const RAID: u32 = 1;
const LAND: u32 = 2;
const CONQUEST: u32 = 4;
/// Share of their work that is left to their household.
const LEFT: f32 = 0.15;

/// How far someone goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum March {
    Raid,
    Land,
    Conquest,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub called: u32,
    pub months: u32,
    /// Months of those in which there was work in the fields.
    pub missed: u32,
    /// Wars begun by people with fields, and those of them begun while the fields rested.
    pub wars: u32,
    pub in_season: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.levies
}

/// Whether tribe `t` lives by its fields, so that somebody would be missed there.
fn ploughs(world: &World, t: usize) -> bool {
    world.tribes[t].members.iter().any(|&m| !world.sim(m).fields.is_empty())
}

/// Whether the harvest of tribe `a` is in and it isn't yet time to sow.
fn at_rest(world: &World, a: usize) -> bool {
    farm::rests(world, &world.tribes[a].cells)
}

/// How much readier tribe `a` is for war than it would be without regard to the season.
pub(crate) fn season(world: &World, a: usize) -> f64 {
    if !on(world) || !ploughs(world, a) {
        1.0
    } else if at_rest(world, a) {
        SLACK
    } else {
        BUSY
    }
}

/// People of tribe `a` marched: those who have a household to feed are gone for a while.
pub(crate) fn marched(world: &mut World, a: usize, party: &[SimId], how: March) {
    if !on(world) || !ploughs(world, a) {
        return;
    }
    let months = match how {
        March::Raid => RAID,
        March::Land => LAND,
        March::Conquest => CONQUEST,
    };
    world.stats.levies.wars += 1;
    world.stats.levies.in_season += at_rest(world, a) as u32;
    let until = world.month + 1 + months;
    let here = world.tribes[a].id;
    for &id in party {
        let s = world.sim(id);
        if s.alive && s.tribe == here && !s.is_bound(world.month) && !specialists::is_fighter(s) {
            world.levied.insert(id, until);
            world.stats.levies.called += 1;
        }
    }
}

/// Whether someone is out with the host this month.
pub(crate) fn out(world: &World, id: SimId) -> bool {
    world.levied.contains_key(&id)
}

/// Share of someone's work their household has this month.
pub(crate) fn left(world: &World, id: SimId) -> f32 {
    if out(world, id) { LEFT } else { 1.0 }
}

/// Once a month, before anyone sets to work: some are home again, and those who lie before a town are not.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut levied = std::mem::take(&mut world.levied);
    for s in &world.sieges {
        levied.extend(s.party.iter().copied().filter(|&id| !specialists::is_fighter(world.sim(id))).map(|id| (id, world.month + 2)));
    }
    levied.retain(|&id, until| *until > world.month && world.sim(id).alive);
    let missed = levied.keys().filter(|&&id| !farm::rests(world, &[world.sim(id).camp])).count() as u32;
    world.stats.levies.months += levied.len() as u32;
    world.stats.levies.missed += missed;
    world.levied = levied;
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.levies;
    format!(
        "Levies: farmers were called up {} times and gone for {} months, {} of them while there was work in the fields; {} of {} marches set out between harvest and sowing",
        t.called, t.months, t.missed, t.in_season, t.wars
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn whoever_marched_is_missed_at_home_until_they_are_back() {
        let mut w = World::new(Config { levies: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() }, 3);
        let id = *w.tribes[0].members.iter().find(|&&i| w.sim(i).is_adult()).unwrap();
        marched(&mut w, 0, &[id], March::Land);
        assert!(out(&w, id) && left(&w, id) == LEFT);
        for _ in 0..LAND {
            w.month += 1;
            month(&mut w);
            assert!(out(&w, id));
        }
        w.month += 1;
        month(&mut w);
        assert!(!out(&w, id) && left(&w, id) == 1.0);
        w.cfg.levies = false;
        marched(&mut w, 0, &[id], March::Land);
        assert!(!out(&w, id) && season(&w, 0) == 1.0);
    }

    #[test]
    fn they_would_rather_go_when_the_grain_is_in() {
        let mut w = World::new(Config { levies: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() }, 3);
        let ready: Vec<f64> = (0..12).map(|m| { w.month = m; season(&w, 0) }).collect();
        assert_eq!((ready.iter().filter(|&&r| r == SLACK).count(), ready.iter().filter(|&&r| r == BUSY).count()), (4, 8));
        assert!((ready.iter().sum::<f64>() / 12.0 - 1.0).abs() < 1e-9, "no more wars, only at another time");
    }
}
