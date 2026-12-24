//! Where food is kept: pits in the ground, and clay pots.
//!
//! Whoever keeps more food than they get through soon digs a **pit** for it. Sealed with
//! clay, it holds no air, so hardly anything in it spoils, and a stranger walks right
//! over it. But it can't be moved. Those who move on leave in it what they can't carry,
//! and dig it out again if they come back. In a wet year it may fill with water, and
//! someone who finds it has it all.
//!
//! **Pots** keep food dry and shut in above the ground, as much as they hold. Whoever
//! knows how makes them for the store they live off. They crack, and break on the road.
//!
//! The food itself stays in a head's store or a household's granary (`Sim::store` and
//! `Sim::grain`). Pits and pots say how much of it is out of harm's way. Only what is
//! left behind is out of anyone's reach until it is dug up.

use crate::mining;
use crate::camp::NO_CAMP;
use crate::farm;
use crate::food;
use crate::sim::{Sim, SimId};
use crate::tech::{self, Tech};
use crate::world::World;
use rand::Rng;

/// Months of food for one person put by, at the least, before digging is worth it.
const WORTH_IT: f32 = 2.0;
/// Monthly chance that someone who could do with a pit digs one, and the food that a
/// month's worth of room costs in work.
const DIGS: f64 = 0.25;
const WORK: f32 = 0.06;
/// Most that one pit holds, in months of food, and how many someone keeps.
const HOLDS: f32 = 24.0;
const MOST: usize = 3;
/// What is left of what would spoil: in a sealed pit, and in a pot.
const SEALED: f32 = 0.2;
const POTTED: f32 = 0.6;

/// A common heap is kept under cover, and sealed where people dig pits.
pub(crate) fn granary_loss(world: &World) -> f32 {
    if world.cfg.pits { SEALED } else { POTTED }
}

/// Monthly chance that a pit falls in, and that one is under water in the wettest year,
/// and how much likelier that is by a river. What gets wet rots, by up to so much.
const FALLS_IN: f64 = 0.006;
const FLOODS: f32 = 0.05;
const BY_A_RIVER: f32 = 2.0;
const ROTS: f32 = 0.9;
/// How much better than usual a year must be for the ground to be wet, and the wettest.
const WET: f32 = 1.15;
const WETTEST: f32 = 1.8;
/// Chance that a thief knows where a pit is, a stranger's and that of whoever they
/// live off, and that raiders find it.
const FINDS: f64 = 0.2;
const INSIDER: f64 = 0.6;
const RAIDED: f64 = 0.35;
/// Monthly chance that somebody else digs up what was left behind, where others live.
const DUG_UP: f64 = 0.06;
/// Less than this isn't worth a trip back.
const SCRAPS: f32 = 0.1;
/// Months of food that the pots somebody makes in a month hold, and the share of pots
/// that crack in a month and that break when people move.
const MAKES: f32 = 0.4;
const CRACK: f32 = 0.025;
const ON_THE_ROAD: f32 = 0.35;

/// A hole in the ground, sealed with clay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pit {
    /// The parcel it was dug on.
    pub cell: u32,
    /// Months of food it holds.
    pub size: f32,
    /// What its owner left in it when they moved on.
    pub left: f32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub dug: u32,
    pub fell_in: u32,
    pub flooded: u32,
    /// Food that rotted in flooded ones.
    pub rotted: f64,
    /// Food that would have spoiled in the open, by what kept it: pits and pots.
    pub kept: [f64; 2],
    /// Food left behind in pits, dug out again, and found there by others.
    pub left: f64,
    pub back: f64,
    pub found: f64,
    /// Times raiders and thieves came across someone's pit, and times they missed it.
    pub raiders: [u32; 2],
    pub thieves: [u32; 2],
    /// Months of food that the pots made hold, and those of them that broke.
    pub pots: f64,
    pub broken: f64,
}

/// Where someone's food is.
fn place(world: &World, s: &Sim) -> Option<usize> {
    if s.camp != NO_CAMP { Some(s.camp) } else { world.tribes.iter().chain([&*world.tribe]).find(|t| t.id == s.tribe).and_then(|t| t.cells.first().copied()) }
}

/// Room in the pits someone has where they live.
fn room(world: &World, s: &Sim) -> f32 {
    if s.pits.is_empty() {
        return 0.0;
    }
    let here = place(world, s);
    s.pits.iter().filter(|p| Some(p.cell as usize) == here).map(|p| p.size).sum()
}

/// Shares of someone's food that are underground, and in pots.
fn shares(world: &World, s: &Sim) -> (f32, f32) {
    let food = s.store.max(0.0) + s.grain;
    if food <= 0.0 {
        return (0.0, 0.0);
    }
    let pit = (room(world, s) / food).min(1.0);
    (pit, (s.pots / food).min(1.0 - pit))
}

/// What is left of what would spoil of someone's food, for where they keep it.
pub(crate) fn spoils(world: &World, id: SimId) -> f32 {
    let own_salt = if world.sim(id).purse.salted { mining::SALTED_SPOILAGE } else { 1.0 };
    if !world.cfg.pits {
        return own_salt;
    }
    let (pit, pots) = shares(world, world.sim(id));
    own_salt * (1.0 - (1.0 - SEALED) * pit - (1.0 - POTTED) * pots)
}

/// Someone's food was looked after for a month, of which `lost` would have spoiled.
pub(crate) fn kept(world: &mut World, id: SimId, lost: f32) {
    if world.cfg.pits {
        let (pit, pots) = shares(world, world.sim(id));
        let k = &mut world.stats.pits.kept;
        k[0] += (lost * (1.0 - SEALED) * pit) as f64;
        k[1] += (lost * (1.0 - POTTED) * pots) as f64;
    }
}

/// Share of someone's food that raiders get at.
pub(crate) fn raided(world: &mut World, id: SimId) -> f32 {
    open_to(world, id, RAIDED, |t| &mut t.raiders)
}

/// Share of someone's food that a thief gets at.
pub(crate) fn sees(world: &mut World, thief: SimId, keeper: SimId) -> f32 {
    let inside = crate::household::larder(world, thief) == keeper || world.sim(keeper).tribe == world.sim(thief).tribe && farm::same_household(world, thief, keeper);
    open_to(world, keeper, if inside { INSIDER } else { FINDS }, |t| &mut t.thieves)
}

fn open_to(world: &mut World, id: SimId, finds: f64, tally: fn(&mut Tally) -> &mut [u32; 2]) -> f32 {
    if !world.cfg.pits || world.sim(id).pits.is_empty() {
        return 1.0;
    }
    let (pit, _) = shares(world, world.sim(id));
    if pit <= 0.0 {
        return 1.0;
    }
    let found = world.pits_rng.gen_bool(finds);
    tally(&mut world.stats.pits)[!found as usize] += 1;
    if found { 1.0 } else { 1.0 - pit }
}

/// Room for what these people would otherwise leave to rot if they moved.
pub(crate) fn could_leave(world: &World, members: &[SimId]) -> f32 {
    if !world.cfg.pits {
        return 0.0;
    }
    members.iter().map(|&id| world.sim(id)).filter(|s| !s.pits.is_empty()).map(|s| room(world, s).min(s.store.max(0.0) + s.grain)).sum()
}

/// These people are about to move, and can take along this share of their food. What
/// goes into the ground is left there. Pots break on the way.
pub(crate) fn leave(world: &mut World, members: &[SimId], keep: f32) {
    if !world.cfg.pits {
        return;
    }
    for &id in members {
        let s = world.sim(id);
        let (here, excess) = (place(world, s), (s.store.max(0.0) + s.grain) * (1.0 - keep));
        let s = &mut world.sims[id as usize];
        let mut excess = excess;
        for p in s.pits.iter_mut().filter(|p| Some(p.cell as usize) == here) {
            let goes = excess.min(p.size - p.left).max(0.0);
            p.left += goes;
            excess -= goes;
            world.stats.pits.left += goes as f64;
        }
        s.pits.retain(|p| p.left > SCRAPS);
        world.stats.pits.broken += (s.pots * ON_THE_ROAD) as f64;
        s.pots *= 1.0 - ON_THE_ROAD;
    }
}

/// Whoever takes over from someone has their pots and knows where their pits are.
pub(crate) fn pass_on(world: &mut World, dead: SimId, heir: SimId) {
    if !world.cfg.pits || dead == heir {
        return;
    }
    let s = world.sim_mut(dead);
    let (pits, pots) = (std::mem::take(&mut s.pits), std::mem::take(&mut s.pots));
    let h = world.sim_mut(heir);
    h.pots += pots;
    h.pits.extend(pits);
    h.pits.sort_by(|a, b| (b.left + b.size).total_cmp(&(a.left + a.size)));
    h.pits.truncate(MOST);
}

/// How wet the ground is on a parcel this year, 0 to 1.
fn wet(world: &World, cell: usize) -> f32 {
    ((world.land.weather[cell] - WET) / (WETTEST - WET)).clamp(0.0, 1.0)
}

/// Food for whoever keeps the store someone lives off.
fn put_away(world: &mut World, id: SimId, food: f32) {
    let keeper = crate::household::owner(world, id);
    let keeps = crate::household::keeps(world, keeper);
    let s = world.sim_mut(keeper);
    if keeps {
        s.store += food;
    } else {
        farm::add_grain(s, food, farm::WILD_SEED);
    }
}

/// A month of digging, looking after what is in the ground, and making pots, in the
/// active tribe.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.pits {
        return;
    }
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_born()).collect();
    members.sort_unstable();
    for &id in &members {
        look_after(world, &members, id);
    }
    if world.cfg.advanced_tech {
        pots(world, &members);
    }
    for &id in &members {
        dig(world, id);
    }
}

/// What becomes of someone's pits this month.
fn look_after(world: &mut World, members: &[SimId], id: SimId) {
    if world.sim(id).pits.is_empty() {
        return;
    }
    let here = place(world, world.sim(id));
    let mut pits = std::mem::take(&mut world.sim_mut(id).pits);
    let (mut back, mut spoiled) = (0.0, 0.0);
    pits.retain_mut(|p| {
        let cell = p.cell as usize;
        let at_home = Some(cell) == here;
        if at_home && p.left > 0.0 {
            back += p.left;
            p.left = 0.0;
        }
        p.left *= 1.0 - world.cfg.spoilage * SEALED;
        let river = if world.land.has_river(cell) { BY_A_RIVER } else { 1.0 };
        let floods = (FLOODS * river * wet(world, cell)).min(1.0) as f64;
        if floods > 0.0 && world.pits_rng.gen_bool(floods) {
            let share = world.pits_rng.gen_range(0.0..=ROTS);
            world.stats.pits.flooded += 1;
            world.stats.pits.rotted += (p.left * share) as f64;
            if at_home {
                spoiled += share * p.size;
            }
            p.left *= 1.0 - share;
            // What can be saved is dug out. Nobody is there to save the rest.
            return !at_home && p.left > SCRAPS;
        }
        if world.pits_rng.gen_bool(FALLS_IN) {
            world.stats.pits.fell_in += 1;
            return false;
        }
        if !at_home
            && world.pits_rng.gen_bool(DUG_UP)
            && let Some(&finder) = members.iter().find(|&&m| m != id && place(world, world.sim(m)) == Some(cell) && crate::household::larder(world, m) == m)
        {
            world.stats.pits.found += p.left as f64;
            let food = std::mem::take(&mut p.left);
            put_away(world, finder, food);
        }
        at_home || p.left > SCRAPS
    });
    world.stats.pits.back += back as f64;
    world.sim_mut(id).pits = pits;
    if back > 0.0 {
        put_away(world, id, back);
    }
    if spoiled > 0.0 {
        let s = world.sim_mut(id);
        let food = s.store.max(0.0) + s.grain;
        let share = if food > 0.0 { (spoiled / food).min(ROTS) } else { 0.0 };
        s.grain *= 1.0 - share;
        if s.store > 0.0 {
            s.store *= 1.0 - share;
        }
        world.stats.pits.rotted += (food * share) as f64;
    }
}

/// Those who know how make pots, for their own granary first and then for the store
/// they live off. Old ones crack.
fn pots(world: &mut World, members: &[SimId]) {
    for &id in members {
        let s = world.sim_mut(id);
        let cracked = s.pots * CRACK;
        s.pots -= cracked;
        world.stats.pits.broken += cracked as f64;
    }
    for &id in members {
        let s = world.sim(id);
        if !s.is_adult() || s.sits_out || !tech::knows(s.knows, Tech::Pottery) {
            continue;
        }
        let wants = |world: &World, k: SimId| {
            let s = world.sim(k);
            s.store.max(0.0) + s.grain - room(world, s) - s.pots
        };
        let own = farm::grain_keeper(world, id);
        let Some(keeper) = own.into_iter().chain([crate::household::larder(world, id)]).find(|&k| world.sim(k).alive && wants(world, k) > 0.0) else { continue };
        let made = MAKES.min(wants(world, keeper));
        world.sim_mut(keeper).pots += made;
        world.stats.pits.pots += made as f64;
    }
}

/// Someone with a good deal put by digs a pit for what isn't in one yet.
fn dig(world: &mut World, id: SimId) {
    let s = world.sim(id);
    let bare = s.store.max(0.0) + s.grain - room(world, s);
    if bare <= WORTH_IT.max(2.0 * food::need(world, id)) || s.pits.len() >= MOST || !s.is_adult() || s.moving > 0.0 {
        return;
    }
    let Some(cell) = place(world, s) else { return };
    if !world.pits_rng.gen_bool(DIGS) {
        return;
    }
    let size = bare.min(HOLDS);
    let cost = WORK * size;
    let s = world.sim_mut(id);
    let from_store = cost.min(s.store.max(0.0));
    s.store -= from_store;
    s.grain = (s.grain - (cost - from_store)).max(0.0);
    s.pits.push(Pit { cell: cell as u32, size, left: 0.0 });
    world.stats.pits.dug += 1;
}

/// Pits in use, the share of all food that is underground, and the share in pots.
pub fn now(world: &World) -> (u32, f32, f32) {
    let (mut pits, mut under, mut potted, mut food) = (0, 0.0f32, 0.0f32, 0.0f32);
    for s in world.population() {
        let (a, b) = shares(world, s);
        let has = s.store.max(0.0) + s.grain;
        pits += s.pits.len() as u32;
        under += a * has;
        potted += b * has;
        food += has;
    }
    (pits, under / food.max(0.01), potted / food.max(0.01))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// The only tribe, which is the active one, in a usual year: one head keeps a store
    /// for everybody.
    fn world() -> (World, Vec<SimId>) {
        let mut w = World::new(Config { pits: true, camps: true, crime: true, advanced_tech: true, spoilage: 0.05, ..Config::bare() }, 7);
        w.activate(0);
        let m = w.tribe.members.clone();
        let home = w.tribe.cells[0];
        for &id in &m {
            let tribe = w.tribe.id;
            let s = w.sim_mut(id);
            (s.tribe, s.camp, s.patron, s.store, s.grain, s.age, s.knows, s.moving, s.partner) = (tribe, home, (id != m[0]).then_some(m[0]), 0.0, 0.0, 300, 0, 0.0, None);
        }
        w.land.weather.fill(1.0);
        w.sim_mut(m[0]).store = 40.0;
        (w, m)
    }

    fn pit(cell: usize, size: f32) -> Pit {
        Pit { cell: cell as u32, size, left: 0.0 }
    }

    #[test]
    fn those_with_plenty_dig_and_little_spoils_in_the_ground() {
        let (mut w, m) = world();
        for _ in 0..40 {
            for &id in &m {
                dig(&mut w, id);
            }
        }
        let s = w.sim(m[0]);
        assert!((1..=MOST).contains(&s.pits.len()) && room(&w, s) >= s.store - 2.0 * WORTH_IT, "{:?} for {}", s.pits, s.store);
        assert!(s.store < 40.0 && s.store > 35.0, "it takes work: {}", s.store);
        assert!(m[1..].iter().all(|&id| w.sim(id).pits.is_empty()), "nobody else has anything to keep");
        assert!(spoils(&w, m[0]) < 0.35);
        // Half of it in a pit, or in pots.
        w.sim_mut(m[0]).pits = vec![pit(w.tribe.cells[0], 0.5 * w.sim(m[0]).store)];
        assert!((spoils(&w, m[0]) - (0.5 + 0.5 * SEALED)).abs() < 1e-3);
        w.sim_mut(m[0]).pots = 100.0;
        assert!((spoils(&w, m[0]) - (0.5 * POTTED + 0.5 * SEALED)).abs() < 1e-3);
        // It is no good to anyone elsewhere.
        w.sim_mut(m[0]).pots = 0.0;
        w.sim_mut(m[0]).camp = w.tribe.cells[1];
        assert_eq!(spoils(&w, m[0]), 1.0);
        w.cfg.pits = false;
        w.sim_mut(m[0]).camp = w.tribe.cells[0];
        assert_eq!((spoils(&w, m[0]), raided(&mut w, m[0]), could_leave(&w, &m)), (1.0, 1.0, 0.0));
    }

    #[test]
    fn a_wet_year_gets_into_pits_and_more_so_by_a_river() {
        let rotted = |weather: f32, river: bool| {
            let (mut w, m) = world();
            let home = w.tribe.cells[0];
            w.land.weather[home] = weather;
            if river {
                w.land.river_edge[home] = 1;
            }
            for _ in 0..2_000 {
                w.sim_mut(m[0]).store = 40.0;
                w.sim_mut(m[0]).pits = vec![pit(home, 40.0)];
                look_after(&mut w, &m, m[0]);
            }
            assert_eq!(w.stats.pits.flooded > 0, w.stats.pits.rotted > 0.0);
            w.stats.pits.flooded
        };
        assert_eq!((rotted(0.6, true), rotted(1.0, true)), (0, 0));
        let (damp, wettest, river) = (rotted(1.4, false), rotted(1.8, false), rotted(1.8, true));
        assert!(damp > 10 && wettest > damp && river > wettest * 3 / 2, "{damp} {wettest} {river}");
    }

    #[test]
    fn what_is_underground_is_hard_to_find_but_no_secret_to_those_it_feeds() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).patron = None;
        w.sim_mut(m[0]).pits = vec![pit(w.tribe.cells[0], 30.0)];
        let mut got = [0.0f32; 3];
        for _ in 0..1_000 {
            got[0] += sees(&mut w, m[1], m[0]) / 1_000.0;
            got[1] += sees(&mut w, m[2], m[0]) / 1_000.0;
            got[2] += raided(&mut w, m[0]) / 1_000.0;
        }
        assert!(got[0] > 0.3 && got[1] > got[0] + 0.2 && got[2] > got[0], "{got:?}");
        assert!(got[1] < 0.85 && w.stats.pits.thieves[0] > 300 && w.stats.pits.raiders[1] > 300);
        w.sim_mut(m[0]).pits.clear();
        assert_eq!(sees(&mut w, m[1], m[0]), 1.0, "everybody sees what is in the open");
    }

    #[test]
    fn what_cannot_be_carried_waits_in_the_ground() {
        let (mut w, m) = world();
        let (home, away) = (w.tribe.cells[0], w.tribe.cells[1]);
        w.sim_mut(m[0]).pits = vec![pit(home, 15.0)];
        w.sim_mut(m[0]).pots = 10.0;
        assert_eq!(could_leave(&w, &m), 15.0);
        leave(&mut w, &m, 0.5);
        for &id in &m {
            w.sim_mut(id).camp = away;
        }
        w.sim_mut(m[0]).store *= 0.5;
        assert_eq!((w.sim(m[0]).pits[0].left, w.sim(m[0]).store), (15.0, 20.0), "as much as it holds");
        assert!((w.sim(m[0]).pots - 6.5).abs() < 1e-3, "some pots broke");
        for _ in 0..6 {
            look_after(&mut w, &m, m[0]);
        }
        let left = w.sim(m[0]).pits.first().map_or(0.0, |p| p.left);
        assert!(left > 13.0 && left < 15.0, "{left}");
        for &id in &m {
            w.sim_mut(id).camp = home;
        }
        let before = w.sim(m[0]).store;
        look_after(&mut w, &m, m[0]);
        assert!((w.sim(m[0]).store - before - left).abs() < 1e-3);
        // Left near others, somebody finds it in the end.
        leave(&mut w, &m[..1], 0.2);
        w.sim_mut(m[0]).camp = away;
        (w.sim_mut(m[1]).patron, w.sim_mut(m[1]).store) = (None, 0.0);
        for _ in 0..200 {
            look_after(&mut w, &m, m[0]);
        }
        assert!(w.sim(m[1]).store > 1.0 && w.stats.pits.found > 1.0 && w.sim(m[0]).pits.is_empty());
    }

    #[test]
    fn potters_make_as_many_pots_as_there_is_food_for_and_they_crack() {
        let (mut w, m) = world();
        for _ in 0..12 {
            pots(&mut w, &m);
        }
        assert_eq!(w.sim(m[0]).pots, 0.0, "nobody knows how");
        w.sim_mut(m[3]).knows = tech::with(&[Tech::Pottery]);
        pots(&mut w, &m);
        assert_eq!(w.sim(m[0]).pots, MAKES);
        for _ in 0..600 {
            pots(&mut w, &m);
        }
        let held = w.sim(m[0]).pots;
        assert!(held > 0.8 * MAKES / CRACK && held <= 40.0, "{held}");
        w.sim_mut(m[0]).store = 5.0;
        pots(&mut w, &m);
        assert!(w.sim(m[0]).pots < held, "no more than are needed");
        // An heir has them, and knows where the pits are.
        w.sim_mut(m[0]).pits = vec![pit(3, 9.0)];
        pass_on(&mut w, m[0], m[4]);
        assert!(w.sim(m[4]).pots > 5.0 && w.sim(m[4]).pits.len() == 1 && w.sim(m[0]).pits.is_empty());
    }

    #[test]
    fn stores_last_longer_with_pits_in_a_whole_world() {
        let kept = |pits: bool| {
            let mut w = World::new(Config { years: 40, pits, ..Config::default().plain() }, 3);
            w.run();
            assert_eq!(w.stats.pits == Tally::default(), !pits);
            w.stats.pits.kept[0] - w.stats.pits.rotted
        };
        assert!(kept(true) > 1_000.0 && kept(false) == 0.0);
    }
}
