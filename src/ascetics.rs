//! Ascetics and religious orders: the devout who leave family and work for a life of poverty and prayer.
//!
//! **Taking it up.** Someone devout, with no child still to raise and no spouse, or old enough to have done with
//! all that, may give up their work and live by prayer and what others give them. Few do among peoples who
//! cannot write and live in camps: it is a way of life of towns and books, which grows with them. More take it up
//! the more devout they are, where their faith has come to prize it, where there are others like them already,
//! and in hard times, when people are going hungry; and hardly at all where their people has nearly as many as the
//! rest can keep. An ascetic does next to no work, takes no spouse and has no
//! children. They gain holy standing year by year, and those who live by them grow more devout.
//!
//! **Alms.** An ascetic whose household has nothing to spare is fed by the best-off of the devout of their faith in
//! their camp, who is the more looked up to for it.
//!
//! **Orders.** Where three or more ascetics of one faith live in one camp, they may come together into an order,
//! which takes in every ascetic of its faith who comes to live there after. It keeps a store, out of which it feeds
//! its members; the devout of its faith who are well off give to it each year; it clears land of its own on its
//! parcel with what it has put by, which those of the order work and which no one else may take up; and it goes on
//! when its founders are dead, for as long as it has members. A faith comes to prize the life the more of its people
//! take it up, and the more of them can read and live in towns.
//!
//! Draws from `World::ascetics_rng`. `--no-ascetics` turns it off; it needs belief.

use crate::belief::NO_FAITH;
use crate::camp::NO_CAMP;
use crate::culture;
use crate::household;
use crate::sim::{Sim, SimId, ages};
use crate::tech::{self, Tech};
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Monthly chance that someone as devout as can be takes it up, where their faith prizes it as much as can be and
/// they can read and live in a town; and what each of those counts for.
const TAKES_UP: f32 = 0.0045;
const UNPRIZED: f32 = 0.15;
const UNLETTERED: f32 = 0.03;
const LETTERED: f32 = 0.5;
const TOWN: f32 = 0.47;
const VILLAGE: f32 = 0.15;
/// The least devotion it takes, how many times as likely it is for each ascetic already in their camp, up to the
/// most, and how many times as likely when all their people are going hungry.
const DEVOUT: f32 = 0.5;
const NEAR: f32 = 0.5;
const MOST_NEAR: f32 = 3.0;
const HARD: f32 = 2.0;
/// Months of age after which someone with a spouse may still take it up.
const DONE_WITH_IT: u32 = ages::ADULT + 25 * 12;
/// Share of a people's grown-ups who can live on what the rest give, and how many any people can keep. Few more
/// take it up once they are near it.
const KEEPS: f32 = 0.02;
const KEEPS_ANY: f32 = 5.0;
/// Share of their work an ascetic still does.
pub(crate) const LEFT: f32 = 0.1;
/// Standing an ascetic gains each year, and how much more devout a few of those who live by them grow.
const HOLY: f32 = 0.5;
const INSPIRES: f32 = 0.02;
const INSPIRED: usize = 3;
/// Food in a household's store below which an ascetic asks for alms, what they are given, the least the giver keeps,
/// and standing for each month of food given.
const WANTS: f32 = 0.5;
const ALMS: f32 = 0.5;
const GIVER_KEEPS: f32 = 3.0;
const MERIT: f32 = 0.3;

/// Ascetics of one faith in one camp it takes to found an order, and the yearly chance that they do.
const GATHER: usize = 3;
const FOUNDS: f32 = 0.4;
/// Food out of its store that an order gives a member who is short, months of it it keeps back for each member
/// before clearing land, what a plot costs to clear, plots each member can work and food a worked plot yields a
/// month.
const FEEDS: f32 = 1.0;
const RESERVE: f32 = 6.0;
const PLOT_COST: f32 = 8.0;
const PLOTS_EACH: f32 = 3.0;
const YIELD: f32 = 0.5;
/// Share of what they have beyond what they keep that the devout who are well off give an order in a year, and what
/// they keep. Nobody gives an order more than it wants: a year's food for each member besides what it keeps back,
/// and the cost of the land they could work.
const GIFT: f32 = 0.02;
const GIFT_KEEPS: f32 = 12.0;
/// Years an order stands empty before it is no more.
const EMPTY_YEARS: u32 = 10;
/// How far a year a faith's prizing of the life goes towards what its people's ways have it, and how much a share of
/// its people who live it counts for.
const DRIFT: f32 = 0.05;
const LIVED: f32 = 20.0;

/// Someone who gave up family and work for prayer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ascetic {
    pub since: u32,
    pub faith: u32,
    pub order: Option<u32>,
}

/// A community of ascetics.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub id: u32,
    pub faith: u32,
    pub tribe: u32,
    pub cell: usize,
    pub founded: u32,
    pub founder: SimId,
    pub store: f32,
    pub plots: u32,
    pub members: u32,
    /// Since when it has had nobody, and when it was no more.
    pub empty: Option<u32>,
    pub ended: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub holy: BTreeMap<SimId, Ascetic>,
    pub orders: Vec<Order>,
    /// How far each faith prizes the life, 0 to 1.
    pub prized: BTreeMap<u32, f32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// People who took it up, those of them in a time when many went hungry, and those who died in it; months lived
    /// in it.
    pub took_up: u32,
    pub in_hard_times: u32,
    pub died: u32,
    pub months: f64,
    /// Alms given them, and by how many gifts.
    pub alms: f64,
    pub alms_given: u32,
    /// Orders founded and those that came to an end; food given them, food from their land, food they fed members
    /// and plots they cleared.
    pub orders: u32,
    pub ended: u32,
    pub gifts: f64,
    pub harvest: f64,
    pub fed: f64,
    pub cleared: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.ascetics && world.cfg.belief
}

/// Whether someone lives as an ascetic.
pub(crate) fn holy(world: &World, id: SimId) -> bool {
    on(world) && world.ascetics.holy.contains_key(&id)
}

/// How far someone's camp is a place of letters and towns, for them: what makes the life thinkable.
fn lettered(world: &World, s: &Sim) -> f32 {
    let letters = if tech::knows(s.knows, Tech::Writing) { LETTERED } else { 0.0 };
    let town = match urban::tier(world, s.camp) {
        Tier::Town => TOWN,
        Tier::Village => VILLAGE,
        Tier::Camp => 0.0,
    };
    UNLETTERED + letters + town
}

/// Whether someone has nothing to hold them to family and work: no child still to raise, and no spouse unless they
/// are old.
fn free_to_go(world: &World, s: &Sim) -> bool {
    !crate::living::is(world, s.id) && (s.partner.is_none() || s.age >= DONE_WITH_IT) && !s.children.iter().any(|&c| world.sim(c).alive && !world.sim(c).is_adult())
}

// ---- Each month in a people ----

/// Once a month in the active tribe: the devout may take up the life, ascetics are given alms, orders feed their
/// members and work their land, and once a year ascetics gain standing, orders are founded and given to.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    members.sort_unstable();
    if members.is_empty() {
        return;
    }
    let hungry = members.iter().filter(|&&id| world.sim(id).starvation > 0.0).count() as f32 / members.len() as f32;
    let mut in_camp: BTreeMap<usize, u32> = BTreeMap::new();
    for &id in &members {
        if world.ascetics.holy.contains_key(&id) {
            *in_camp.entry(world.sim(id).camp).or_default() += 1;
        }
    }
    take_up(world, &members, hungry, &in_camp);
    alms(world, &members);
    orders_month(world);
    if world.month.is_multiple_of(12) {
        yearly(world, &members);
    }
}

/// The devout who are free to go may take up the life.
fn take_up(world: &mut World, members: &[SimId], hungry: f32, in_camp: &BTreeMap<usize, u32>) {
    let chief = world.tribe.chief;
    // With as many as the others can keep, there are no alms to be had for one more.
    let living = in_camp.values().sum::<u32>() as f32;
    let full = living / (KEEPS * members.len() as f32).max(KEEPS_ANY);
    let room = (1.0 - full * full).max(0.0);
    for &id in members {
        let s = world.sim(id);
        let devotion = s.norms[culture::FAITH];
        if devotion < DEVOUT || s.faith == NO_FAITH || world.ascetics.holy.contains_key(&id) || Some(id) == chief || s.role.is_some() || s.is_bound(world.month) || s.camp == NO_CAMP || !free_to_go(world, s) {
            continue;
        }
        let prized = world.ascetics.prized.get(&s.faith).copied().unwrap_or(0.0);
        let near = (1.0 + NEAR * in_camp.get(&s.camp).copied().unwrap_or(0) as f32).min(MOST_NEAR);
        let chance = TAKES_UP * devotion * devotion * (UNPRIZED + (1.0 - UNPRIZED) * prized) * lettered(world, s) * near * (1.0 + HARD * hungry) * room;
        let (faith, camp, tribe) = (s.faith, s.camp, world.tribe.id);
        if !world.ascetics_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let order = world.ascetics.orders.iter().find(|o| o.ended.is_none() && o.tribe == tribe && o.cell == camp && o.faith == faith).map(|o| o.id);
        world.ascetics.holy.insert(id, Ascetic { since: world.month, faith, order });
        let t = &mut world.stats.ascetics;
        t.took_up += 1;
        t.in_hard_times += (hungry >= 0.25) as u32;
        if t.took_up == 1 {
            let text = format!("{} of the {} left family and work to live by prayer and what others gave", person(id), people(tribe));
            world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
        }
    }
}

/// Ascetics with nothing to eat at home are given some by the best-off of the devout of their faith in their camp.
fn alms(world: &mut World, members: &[SimId]) {
    let holy: Vec<SimId> = members.iter().copied().filter(|id| world.ascetics.holy.get(id).is_some_and(|a| a.order.is_none())).collect();
    for id in holy {
        let larder = household::owner(world, id);
        if world.sim(larder).store >= WANTS {
            continue;
        }
        let (camp, faith) = (world.sim(id).camp, world.sim(id).faith);
        let giver = members
            .iter()
            .copied()
            .filter(|&g| g != id && !crate::living::is(world, g) && !world.ascetics.holy.contains_key(&g) && world.sim(g).faith == faith && world.sim(g).camp == camp && world.sim(g).norms[culture::FAITH] >= DEVOUT)
            .map(|g| (household::owner(world, g), g))
            .filter(|&(h, _)| h != larder && !crate::living::is(world, h) && world.sim(h).store >= GIVER_KEEPS + ALMS)
            .max_by(|a, b| world.sim(a.0).store.total_cmp(&world.sim(b.0).store).then(b.1.cmp(&a.1)));
        let Some((from, g)) = giver else { continue };
        world.sim_mut(from).store -= ALMS;
        world.sim_mut(larder).store += ALMS;
        world.sim_mut(g).prestige += MERIT * ALMS;
        let t = &mut world.stats.ascetics;
        (t.alms, t.alms_given) = (t.alms + ALMS as f64, t.alms_given + 1);
    }
}

/// The active tribe's orders work their land and feed their members.
fn orders_month(world: &mut World) {
    let tribe = world.tribe.id;
    for i in 0..world.ascetics.orders.len() {
        let o = &world.ascetics.orders[i];
        if o.tribe != tribe || o.ended.is_some() {
            continue;
        }
        let (id, cell, plots) = (o.id, o.cell, o.plots);
        let mut them: Vec<SimId> = world.ascetics.holy.iter().filter(|(_, a)| a.order == Some(id)).map(|(&m, _)| m).filter(|&m| world.sim(m).alive && world.sim(m).tribe == tribe).collect();
        them.sort_unstable();
        let worked = if plots == 0 { 0.0 } else { (them.len() as f32 * PLOTS_EACH / plots as f32).min(1.0) };
        let ours = cell < world.land.len() && world.land.owner[cell] == tribe;
        let harvest = if ours { YIELD * plots as f32 * worked } else { 0.0 };
        let o = &mut world.ascetics.orders[i];
        o.store += harvest;
        o.members = them.len() as u32;
        world.stats.ascetics.harvest += harvest as f64;
        for m in them {
            let larder = household::owner(world, m);
            let short = world.sim(m).starvation > 0.0 || world.sim(larder).store < WANTS;
            let give = if short { FEEDS.min(world.ascetics.orders[i].store) } else { 0.0 };
            if give > 0.0 {
                world.ascetics.orders[i].store -= give;
                world.sim_mut(larder).store += give;
                world.stats.ascetics.fed += give as f64;
            }
        }
    }
}

/// Once a year in the active tribe: ascetics gain standing and inspire those around them, orders are founded, the
/// well-off devout give to them, and they clear land.
fn yearly(world: &mut World, members: &[SimId]) {
    let tribe = world.tribe.id;
    let holy: Vec<SimId> = members.iter().copied().filter(|id| world.ascetics.holy.contains_key(id)).collect();
    for &id in &holy {
        world.sim_mut(id).prestige += HOLY;
        let camp = world.sim(id).camp;
        let near: Vec<SimId> = members.iter().copied().filter(|&m| m != id && world.sim(m).camp == camp && !world.ascetics.holy.contains_key(&m)).collect();
        for _ in 0..INSPIRED.min(near.len()) {
            let m = near[crate::maths::pick(&mut world.ascetics_rng, near.len())];
            let s = world.sim_mut(m);
            s.norms[culture::FAITH] = (s.norms[culture::FAITH] + INSPIRES).min(1.0);
        }
    }
    // Ascetics of one faith in one camp with no order may found one.
    let mut gathered: BTreeMap<(u32, usize), Vec<SimId>> = BTreeMap::new();
    for &id in &holy {
        let a = world.ascetics.holy[&id];
        if a.order.is_none() {
            gathered.entry((a.faith, world.sim(id).camp)).or_default().push(id);
        }
    }
    for ((faith, cell), them) in gathered {
        if them.len() < GATHER || cell == NO_CAMP || !world.ascetics_rng.gen_bool(FOUNDS as f64) {
            continue;
        }
        let existing = world.ascetics.orders.iter().find(|o| o.ended.is_none() && o.tribe == tribe && o.cell == cell && o.faith == faith).map(|o| o.id);
        let id = existing.unwrap_or(world.ascetics.orders.len() as u32 + 1);
        let founder = *them.iter().max_by(|&&a, &&b| world.sim(a).prestige.total_cmp(&world.sim(b).prestige).then(b.cmp(&a))).expect("three or more");
        if existing.is_none() {
            world.ascetics.orders.push(Order { id, faith, tribe, cell, founded: world.month, founder, store: 0.0, plots: 0, members: them.len() as u32, empty: None, ended: None });
            let t = &mut world.stats.ascetics;
            t.orders += 1;
            let rank = if t.orders == 1 { 2 } else { 1 };
            let text = format!("{founder} and {} others of the {} who lived by prayer came together as an order", them.len() - 1, people(tribe), founder = person(founder));
            world.chronicle(ChronicleKind::Tribe, rank, tribe, text);
        }
        for m in them {
            if let Some(a) = world.ascetics.holy.get_mut(&m) {
                a.order = Some(id);
            }
        }
    }
    // The well-off devout give to the orders of their faith, which clear land with what they have put by.
    for i in 0..world.ascetics.orders.len() {
        let o = &world.ascetics.orders[i];
        if o.tribe != tribe || o.ended.is_some() {
            continue;
        }
        let (faith, cell, members_now) = (o.faith, o.cell, o.members);
        let prized = world.ascetics.prized.get(&faith).copied().unwrap_or(0.0);
        let want = (members_now as f32 * PLOTS_EACH).ceil() as u32;
        let mut wanted = members_now as f32 * (RESERVE + 12.0) + PLOT_COST * want.saturating_sub(o.plots) as f32 - o.store;
        let mut given = 0.0;
        let mut seen: Vec<SimId> = Vec::new();
        for &g in members {
            let s = world.sim(g);
            if s.faith != faith || world.ascetics.holy.contains_key(&g) {
                continue;
            }
            let h = household::owner(world, g);
            if seen.contains(&h) {
                continue;
            }
            seen.push(h);
            let over = world.sim(h).store - GIFT_KEEPS;
            let gift = (GIFT * over * s.norms[culture::FAITH] * (0.5 + 0.5 * prized)).min(wanted);
            if gift > 0.0 {
                world.sim_mut(h).store -= gift;
                world.sim_mut(g).prestige += MERIT * gift;
                given += gift;
                wanted -= gift;
            }
        }
        world.ascetics.orders[i].store += given;
        world.stats.ascetics.gifts += given as f64;
        let ours = cell < world.land.len() && world.land.owner[cell] == tribe;
        if !ours {
            world.ascetics.orders[i].plots = 0;
            continue;
        }
        while world.ascetics.orders[i].plots < want && world.ascetics.orders[i].store >= PLOT_COST + RESERVE * members_now as f32 && world.land.room(cell) > 0 {
            let o = &mut world.ascetics.orders[i];
            (o.plots, o.store) = (o.plots + 1, o.store - PLOT_COST);
            world.land.plots[cell] += 1;
            world.stats.ascetics.cleared += 1;
        }
    }
}

// ---- Between peoples ----

/// The land orders hold, by parcel, where it is still their people's.
pub(crate) fn held(world: &World) -> Vec<(usize, u32)> {
    if !on(world) {
        return Vec::new();
    }
    world.ascetics.orders.iter().filter(|o| o.ended.is_none() && o.plots > 0 && o.cell < world.land.len() && world.land.owner[o.cell] == o.tribe).map(|o| (o.cell, o.plots)).collect()
}

/// At the turn of each year: the dead are counted, faiths prize the life more or less, and empty orders come to an
/// end.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    let dead: Vec<SimId> = world.ascetics.holy.keys().copied().filter(|&id| !world.sim(id).alive).collect();
    for id in dead {
        world.ascetics.holy.remove(&id);
        world.stats.ascetics.died += 1;
    }
    world.stats.ascetics.months += 12.0 * world.ascetics.holy.len() as f64;
    // Each faith's followers: how many, how many of them live it, how devout, lettered and townsfolk they are.
    let mut by: BTreeMap<u32, [f32; 5]> = BTreeMap::new();
    for s in world.population().filter(|s| s.alive && s.is_adult() && s.faith != NO_FAITH) {
        let f = by.entry(s.faith).or_default();
        f[0] += 1.0;
        f[1] += world.ascetics.holy.contains_key(&s.id) as u8 as f32;
        f[2] += s.norms[culture::FAITH];
        f[3] += tech::knows(s.knows, Tech::Writing) as u8 as f32;
        f[4] += (urban::tier(world, s.camp) == Tier::Town) as u8 as f32;
    }
    for (faith, [n, living, devout, letters, towns]) in by {
        let target = (LIVED * living / n + devout / n * (0.6 * letters + 0.4 * towns) / n).clamp(0.0, 1.0);
        let start = || crate::belief::info(world, faith).and_then(|i| i.from).and_then(|p| world.ascetics.prized.get(&p).copied()).unwrap_or(0.0);
        let had = world.ascetics.prized.get(&faith).copied().unwrap_or_else(start);
        world.ascetics.prized.insert(faith, had + DRIFT * (target - had));
    }
    let alive: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
    for o in world.ascetics.orders.iter_mut().filter(|o| o.ended.is_none()) {
        let members = world.ascetics.holy.values().filter(|a| a.order == Some(o.id)).count();
        if members > 0 && alive.contains(&o.tribe) {
            o.empty = None;
            continue;
        }
        let since = *o.empty.get_or_insert(month);
        if !alive.contains(&o.tribe) || month >= since + 12 * EMPTY_YEARS {
            (o.ended, o.plots) = (Some(month), 0);
            world.stats.ascetics.ended += 1;
        }
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub ascetics: u32,
    pub took_up: u32,
    pub orders: u32,
    pub order_plots: u32,
}

pub(crate) const CSV_HEAD: &str = ",ascetics,ascetics_ever,orders,order_plots";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{}", self.ascetics, self.took_up, self.orders, self.order_plots)
    }
}

fn living(world: &World) -> usize {
    world.ascetics.holy.keys().filter(|&&id| world.sim(id).alive).count()
}

pub(crate) fn year(world: &World) -> Year {
    let standing = world.ascetics.orders.iter().filter(|o| o.ended.is_none());
    Year { ascetics: living(world) as u32, took_up: world.stats.ascetics.took_up, orders: standing.clone().count() as u32, order_plots: standing.map(|o| o.plots).sum() }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.ascetics;
    let standing: Vec<&Order> = world.ascetics.orders.iter().filter(|o| o.ended.is_none()).collect();
    let outlived = standing.iter().filter(|o| !world.sim(o.founder).alive).count();
    let plots: u32 = standing.iter().map(|o| o.plots).sum();
    format!(
        "Ascetics: {} took up a life of prayer ({} when many went hungry), {} died in it and {} live it now, {:.0} years in all; {} alms of {:.0} food; {} orders founded and {} come to an end, {} standing ({outlived} of them outliving their founders) with {plots} plots, given {:.0} food, reaping {:.0} and feeding their members {:.0}",
        t.took_up, t.in_hard_times, t.died, living(world), t.months / 12.0, t.alms_given, t.alms, t.orders, t.ended, standing.len(), t.gifts, t.harvest, t.fed
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.ascetics.holy.is_empty() {
        return String::new();
    }
    let orders = world.ascetics.orders.iter().filter(|o| o.ended.is_none()).count();
    format!("Ascetics. {} live by prayer; {orders} orders stand.", living(world))
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&id, a) in &world.ascetics.holy {
        [id, a.since, a.faith, a.order.unwrap_or(0)].into_iter().for_each(&mut mix);
    }
    for o in &world.ascetics.orders {
        [o.id, o.tribe, o.cell as u32, o.store.to_bits(), o.plots, o.ended.unwrap_or(0)].into_iter().for_each(&mut mix);
    }
    for (&f, &p) in &world.ascetics.prized {
        [f, p.to_bits()].into_iter().for_each(&mut mix);
    }
    let draws = world.ascetics_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// One people of `n` grown-ups, all of one faith and as devout as can be, single and childless, with ascetics on
    /// or off.
    pub(crate) fn people_of(n: u32, on: bool, seed: u64) -> (World, Vec<SimId>, u32) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, ascetics: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.ascetics_rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        let (id, customs) = (w.tribe.id, w.tribe.customs);
        let god = crate::belief::found(&mut w, id, customs, None);
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.starvation, s.patron, s.store, s.faith) = (ages::ADULT + 100, None, 0, 0.0, None, 5.0, god);
            s.children.clear();
            s.norms[culture::FAITH] = 1.0;
        }
        w.tribe.faith = god;
        w.tribe.chief = Some(m[0]);
        (w, m, god)
    }

    #[test]
    fn whoever_is_played_neither_takes_vows_nor_gives_alms_unasked() {
        let (mut w, m, faith) = people_of(12, true, 2);
        w.ascetics.holy.insert(m[1], Ascetic { since: 0, faith, order: None });
        w.sim_mut(m[1]).store = 0.0;
        w.sim_mut(m[6]).store = 100.0;
        crate::living::play_here(&mut w, m[6]);
        assert!(!free_to_go(&w, w.sim(m[6])));
        alms(&mut w, &m);
        assert_eq!(w.sim(m[6]).store, 100.0);
    }

    #[test]
    fn the_devout_take_it_up_more_in_towns_of_letters_and_in_hard_times() {
        let count = |prized: f32, hungry: bool, letters: bool| {
            let mut n = 0;
            for seed in 0..6 {
                let (mut w, m, god) = people_of(30, true, seed);
                w.ascetics.prized.insert(god, prized);
                if letters {
                    m.iter().for_each(|&p| w.sim_mut(p).knows |= 1 << Tech::Writing as u32);
                }
                for _ in 0..120 {
                    if hungry {
                        m.iter().for_each(|&p| w.sim_mut(p).starvation = 0.5);
                    }
                    tribe_month(&mut w);
                    // Those who went make no room or lack of it for the rest: only how readily they go counts.
                    w.ascetics.holy.clear();
                }
                n += w.stats.ascetics.took_up;
            }
            n
        };
        let (unlettered, plain, prized, hard) = (count(1.0, false, false), count(0.0, false, true), count(1.0, false, true), count(1.0, true, true));
        assert!(prized > plain && hard > prized && prized > unlettered, "{unlettered} {plain} {prized} {hard}");
        assert!(unlettered < 5, "rare without letters or towns: {unlettered}");
    }

    #[test]
    fn nobody_more_takes_it_up_where_a_people_keeps_as_many_as_it_can() {
        let (mut w, m, faith) = people_of(30, true, 1);
        w.ascetics.prized.insert(faith, 1.0);
        for &p in &m {
            w.sim_mut(p).knows |= 1 << Tech::Writing as u32;
        }
        for &p in &m[1..=KEEPS_ANY as usize] {
            w.ascetics.holy.insert(p, Ascetic { since: 0, faith, order: None });
        }
        let in_camp = BTreeMap::from([(0, KEEPS_ANY as u32)]);
        for _ in 0..5000 {
            take_up(&mut w, &m, 1.0, &in_camp);
        }
        assert_eq!(w.stats.ascetics.took_up, 0);
        // With one fewer there is room again.
        w.ascetics.holy.remove(&m[1]);
        for _ in 0..5000 {
            take_up(&mut w, &m, 1.0, &BTreeMap::from([(0, KEEPS_ANY as u32 - 1)]));
        }
        assert!(w.stats.ascetics.took_up > 0);
    }

    #[test]
    fn ascetics_work_little_marry_nobody_and_have_no_children() {
        let (mut w, m, _) = people_of(6, true, 1);
        let faith = w.sim(m[1]).faith;
        w.ascetics.holy.insert(m[1], Ascetic { since: 0, faith, order: None });
        assert!(holy(&w, m[1]) && !holy(&w, m[2]));
        crate::life::set_labour(&mut w);
        assert!(w.sim(m[1]).labour < 0.2 && w.sim(m[2]).labour > 0.5);
        // Nobody with children still to raise goes.
        let child = m[5];
        w.sim_mut(child).age = 10;
        w.sim_mut(m[3]).children.push(child);
        assert!(!free_to_go(&w, w.sim(m[3])) && free_to_go(&w, w.sim(m[2])));
    }

    #[test]
    fn ascetics_are_fed_by_the_devout_and_gather_into_orders_that_hold_land() {
        let (mut w, m, god) = people_of(12, true, 2);
        let c = w.tribe.cells[0];
        m.iter().for_each(|&p| w.sim_mut(p).camp = c);
        for &p in &m[1..5] {
            w.ascetics.holy.insert(p, Ascetic { since: 0, faith: god, order: None });
            w.sim_mut(p).store = 0.0;
        }
        w.sim_mut(m[6]).store = 100.0;
        tribe_month(&mut w);
        assert!(w.stats.ascetics.alms_given >= 1 && w.sim(m[6]).store < 100.0 && w.sim(m[6]).prestige > 0.0);
        for _ in 0..10 {
            w.month = (w.month / 12 + 1) * 12;
            tribe_month(&mut w);
            if !w.ascetics.orders.is_empty() {
                break;
            }
        }
        assert_eq!(w.ascetics.orders.len(), 1);
        assert!(m[1..5].iter().all(|p| w.ascetics.holy[p].order == Some(1)));
        // Gifts from the well-off let it clear land of its own, which no one else takes up.
        w.land.plots[c] = 0;
        for _ in 0..10 {
            for &p in &m[5..] {
                w.sim_mut(p).store = 200.0;
            }
            w.month = (w.month / 12 + 1) * 12;
            tribe_month(&mut w);
        }
        let o = &w.ascetics.orders[0];
        assert!(o.plots > 0 && w.stats.ascetics.gifts > 0.0, "{o:?}");
        assert_eq!(held(&w), vec![(c, o.plots)]);
        // Its founders die; it takes in new members and goes on.
        let joiner = m[7];
        for &p in &m[1..5] {
            w.kill(p, crate::sim::DeathCause::OldAge);
        }
        w.ascetics.holy.insert(joiner, Ascetic { since: 0, faith: god, order: Some(1) });
        w.activate(0);
        new_year(&mut w);
        w.activate(0);
        assert_eq!(w.stats.ascetics.died, 4);
        assert!(w.ascetics.orders[0].ended.is_none());
    }

    #[test]
    fn switched_off_nobody_takes_it_up_and_nothing_is_drawn() {
        let (mut w, m, god) = people_of(20, false, 3);
        w.ascetics.prized.insert(god, 1.0);
        for _ in 0..120 {
            tribe_month(&mut w);
        }
        w.ascetics.holy.insert(m[1], Ascetic { since: 0, faith: god, order: None });
        assert!(!holy(&w, m[1]) && held(&w).is_empty());
        w.activate(0);
        new_year(&mut w);
        assert_eq!(w.ascetics_rng.get_word_pos(), 0);
        assert_eq!(w.stats.ascetics, Tally::default());
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
