//! Taverns, where people go to drink.
//!
//! In a village, at a market or in the season when everybody gathers, someone who
//! can brew (see `brewing`) and has more grain than they need opens a **tavern**.
//! People with something to spare come by of an evening. They go home with less to
//! complain of, and those who fell out drink on it, as often as not. Now and then
//! they come to blows instead, and some come every evening, until it shows in their
//! work.
//!
//! Those with nothing to spare drink on credit, and it is the keeper they turn to
//! when they run out of food (see `tabs`).
//!
//! From when there are coins the same house is a brothel: company is sold there as well
//! as beer (see `vice`). Where there is a tavern there are also more games, and its
//! keeper is the first after a gang boss to open a house for them. A chief has a
//! share of what a tavern takes. The strict shut some, sooner where company is sold.
//!
//! Everything here draws from `World::vice_rng`, but for fights.

use crate::market;
use crate::recourse;
use crate::reputation;
use crate::belief;
use crate::brewing;
use crate::crime;
use crate::culture;
use crate::digestion;
use crate::genes::Trait;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::tabs;
use crate::tech::{self, Tech};
use crate::vice::{self, House, Trade};
use crate::violence::{self, Cause, Grudge};
use crate::worth::{self, Local};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance that someone opens a tavern where there is none, grain they need for
/// it, and people about with something to spare.
const OPENS: f64 = 0.04;
const STOCKED: f32 = 5.0;
const GUESTS: usize = 8;
/// Beer a keeper likes to have in the house, and how much of it anyone gets through in
/// a month of evenings, what those cost, and what is left in it to live on.
const CELLAR: f32 = 2.0;
const MALT: f32 = 0.05;
const COSTS: f32 = 0.08;
const NOURISHES: f32 = 0.03;
/// What someone has to have besides, unless they can't stay away.
const SPARE: f32 = 1.5;
const THIRSTY: f32 = 0.5;
/// Monthly chance that someone comes by, and what a thirst adds.
const COMES: f32 = 0.2;
const CANT_STAY_AWAY: f32 = 0.7;
/// How much a month of it makes a habit, how much faster for the restless, and what
/// is left of it after a month.
const HABIT: f32 = 0.05;
const RESTLESS: f32 = 0.04;
const FADES: f32 = 0.95;
/// What it does for a grievance, and what is left of a grudge that is drunk on.
const CHEERS: f32 = 0.04;
const MADE_UP: f32 = 0.8;
/// Chance that two who sit together come to blows, where custom is fierce, and how
/// much a grudge between them adds.
const BRAWL: f32 = 0.004;
const OLD_SCORES: f32 = 0.08;
const INSULTED: f32 = 0.25;
/// Share of their work that is left of someone who drinks as hard as can be.
const HUNG_OVER: f32 = 0.75;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Months someone spent evenings there, how many of them on credit, and what they
    /// paid.
    pub evenings: u32,
    pub on_credit: u32,
    pub paid: f32,
    pub brawls: u32,
    /// Grudges that were drunk on.
    pub made_up: u32,
}

/// The share of their work someone does for all their drinking.
pub fn labour(thirst: f32) -> f32 {
    1.0 - (1.0 - HUNG_OVER) * ((thirst - THIRSTY) / (1.0 - THIRSTY)).clamp(0.0, 1.0)
}

fn spares(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    vice::of_age(s) && crime::wealth(world, id) >= if s.thirst >= THIRSTY { 2.0 * COSTS } else { SPARE }
}

/// A month in one place where people of the active tribe live close together.
pub(crate) fn evenings(world: &mut World, adults: &[SimId], cell: usize, there: &[SimId]) {
    if let Some(h) = vice::house_at(world, cell, Trade::Tavern) {
        let keeper = world.houses[h].keeper;
        if world.sim(keeper).alive && tech::knows(world.sim(keeper).knows, Tech::Brewing) {
            brewing::brew(world, keeper, CELLAR);
        }
        serve(world, adults, h, there);
        if world.sim(keeper).alive {
            tabs::lend(world, keeper, there);
        }
    } else {
        open(world, cell, there);
    }
}

fn open(world: &mut World, cell: usize, there: &[SimId]) {
    let elsewhere = |id: SimId| world.houses.iter().any(|h| h.closed.is_none() && h.keeper == id && (h.trade == Trade::Tavern || h.cell != cell));
    let could = |&id: &SimId| {
        let s = world.sim(id);
        let free = s.alive && !s.is_bound(world.month) && !specialists::is_priest(s) && world.tribe.chief != Some(id) && !s.sells_company;
        free && vice::of_age(s) && belief::dry(world, s) == 0.0 && tech::knows(s.knows, Tech::Brewing) && s.grain >= STOCKED && !elsewhere(id)
    };
    let Some(keeper) = there.iter().copied().filter(could).max_by(|&a, &b| world.sim(a).grain.total_cmp(&world.sim(b).grain).then(b.cmp(&a))) else { return };
    if there.iter().filter(|&&x| x != keeper && spares(world, x)).count() < GUESTS || !world.vice_rng.gen_bool(OPENS) {
        return;
    }
    let first = !world.houses.iter().any(|h| h.trade == Trade::Tavern);
    let (month, tribe) = (world.month, world.tribe.id);
    world.houses.push(House { trade: Trade::Tavern, keeper, tribe, cell, opened: month, closed: None, takings: 0.0, last: month });
    world.stats.vice.opened[Trade::Tavern as usize] += 1;
    let tail = if first { ", the first anywhere" } else { "" };
    world.chronicle(ChronicleKind::Blood, 2 * first as u8, tribe, format!("{} of the {} opened a tavern{tail}", person(keeper), people(tribe)));
}

pub(crate) fn price(world: &World, h: usize, id: SimId) -> Option<f32> {
    let keeper = world.houses[h].keeper;
    let cost = COSTS * worth::asked(world, world.houses[h].cell, Local::Evening);
    (keeper != id && !reputation::shunned(world, world.tribe.id, keeper, None) && world.sim(keeper).beer >= MALT
        && (!worth::on(world) || cost >= MALT * worth::house(world, keeper).further()) && spares(world, id)
        && worth::can_pay(world, id, keeper, cost)).then_some(cost)
}

pub(crate) fn drink(world: &mut World, h: usize, id: SimId) {
    let keeper = world.houses[h].keeper;
    let cost = price(world, h, id).unwrap();
    let paid = worth::pay(world, id, keeper, cost).unwrap();
    pour(world, h, id, paid, true);
    reputation::poured(world, keeper, &[id], (MALT, NOURISHES));
    digestion::morning_after(world, id);
}

fn pour(world: &mut World, h: usize, id: SimId, paid: f32, pays: bool) {
    let keeper = world.houses[h].keeper;
    world.sim_mut(keeper).beer -= MALT;
    vice::earned(world, h, paid);
    let (feeds, habit) = digestion::beer(world, world.sim(id));
    let s = world.sim_mut(id);
    let restless = (1.0 + RESTLESS * (s.t(Trait::Ambition) - s.t(Trait::Tradition))).clamp(0.3, 3.0);
    s.thirst += HABIT * restless * habit * (1.0 - s.thirst);
    s.grievance = (s.grievance - CHEERS).max(0.0);
    s.starvation = (s.starvation - NOURISHES * feeds).max(s.starvation.min(-1.0));
    let tally = &mut world.stats.taverns;
    tally.evenings += 1;
    tally.on_credit += !pays as u32;
    tally.paid += paid;
}

fn serve(world: &mut World, adults: &[SimId], h: usize, there: &[SimId]) {
    let keeper = world.houses[h].keeper;
    if reputation::shunned(world, world.tribe.id, keeper, None) {
        return;
    }
    let mut guests: Vec<SimId> = Vec::new();
    // What an evening goes for here. A keeper would sooner keep the grain than pour for less than it is worth.
    let cell = world.houses[h].cell;
    let rate = worth::asked(world, cell, Local::Evening);
    let cost = COSTS * rate;
    let pours = !worth::on(world) || cost >= MALT * worth::house(world, keeper).further();
    worth::seen(world, cell, Local::Evening, if pours { world.sim(keeper).beer / MALT } else { 0.0 }, 0.0);
    for &id in there {
        if crate::living::is(world, id) || id == keeper || !world.sim(id).alive || world.sim(id).is_bound(world.month) || !vice::of_age(world.sim(id)) {
            continue;
        }
        if world.sim(keeper).beer < MALT {
            // The jars are empty until the harvest.
            break;
        }
        let hush = if recourse::secret(world, h) { recourse::SECRET_TRADE } else { 1.0 };
        let wants = (COMES + CANT_STAY_AWAY * world.sim(id).thirst) * (1.0 - belief::dry(world, world.sim(id))) * hush;
        if !world.vice_rng.gen_bool(wants.clamp(0.0, 1.0) as f64) {
            continue;
        }
        if worth::on(world) {
            let s = world.sim(id);
            if rate > market::gives(world, id, s.store.max(0.0) + s.grain + s.coin) {
                continue;
            }
            worth::seen(world, cell, Local::Evening, 0.0, 1.0);
            if !pours {
                continue;
            }
        }
        let pays = spares(world, id);
        if !pays && !tabs::drinks(world, id, keeper, cost) {
            continue;
        }
        let Some(paid) = (if pays { worth::pay(world, id, keeper, cost) } else { Some(0.0) }) else {
            continue;
        };
        pour(world, h, id, paid, pays);
        guests.push(id);
    }
    reputation::poured(world, keeper, &guests, (MALT, NOURISHES));
    for &id in &guests {
        digestion::morning_after(world, id);
    }
    guests.shuffle(&mut world.vice_rng);
    let ferocity = world.tribe.customs[culture::FEROCITY];
    for pair in guests.as_chunks::<2>().0 {
        let (a, b) = (pair[0], pair[1]);
        if !world.sim(a).alive || !world.sim(b).alive {
            continue;
        }
        let holds = |x: SimId, y: SimId| world.sim(x).grudges.iter().filter(|g| g.against == y).map(|g| g.weight).fold(0.0, f32::max);
        let (ab, ba) = (holds(a, b), holds(b, a));
        let (angry, other, sore) = if ba > ab { (b, a, ba) } else { (a, b, ab) };
        if world.vice_rng.gen_bool((BRAWL * (0.5 + ferocity) + OLD_SCORES * sore).clamp(0.0, 1.0) as f64) && !social::close_kin(world.sim(a), world.sim(b)) {
            world.stats.taverns.brawls += 1;
            let grudge = Grudge { against: other, weight: sore.max(INSULTED), cause: Cause::Beaten, feud: None };
            violence::attack(world, angry, other, grudge, adults, adults, true);
        } else if sore > 0.0 {
            world.stats.taverns.made_up += 1;
            for (x, y) in [(a, b), (b, a)] {
                world.sim_mut(x).grudges.iter_mut().filter(|g| g.against == y).for_each(|g| g.weight *= MADE_UP);
            }
        }
    }
}

/// A thirst fades with nothing to feed it.
pub(crate) fn sober_up(world: &mut World, id: SimId) {
    if world.sim(id).thirst > 0.0 {
        world.sim_mut(id).thirst *= FADES;
    }
}

/// How much sooner than usual someone finds out how to brew: only with grain to
/// spare, but then it all but happens by itself.
pub(crate) fn use_for(world: &World, id: SimId) -> f64 {
    let keeper = crate::household::larder(world, id);
    if world.sim(id).grain.max(world.sim(keeper).grain) >= 1.0 { 8.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;

    /// A tribe of fourteen with something to spare, the second of whom brews.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = tribe(14, 1);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.patron, s.sits_out, s.age, s.mother, s.father) = (4.0, None, false, 30 * 12, None, None);
        }
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::Brewing]);
        w.sim_mut(m[1]).grain = 10.0;
        (w, m)
    }

    fn opened(seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = world(seed);
        (0..400).for_each(|_| if w.houses.is_empty() { evenings(&mut w, &m, 0, &m) });
        assert!(w.houses.len() == 1 && w.houses[0].keeper == m[1] && w.houses[0].trade == Trade::Tavern);
        (w, m)
    }

    #[test]
    fn whoever_brews_and_has_grain_to_spare_opens_a_tavern() {
        opened(1);
        for (grain, knows) in [(2.0, true), (10.0, false)] {
            let (mut w, m) = world(1);
            w.sim_mut(m[1]).grain = grain;
            if !knows {
                w.sim_mut(m[1]).knows = 0;
            }
            (0..400).for_each(|_| evenings(&mut w, &m, 0, &m));
            assert!(w.houses.is_empty());
        }
    }

    #[test]
    fn a_keeper_with_a_full_store_pours_nothing_for_more_food() {
        let paid = |grain: f32| {
            let (mut w, m) = world(1);
            (w.cfg.trade, w.cfg.free_prices) = (true, true);
            w.sim_mut(m[1]).grain = grain;
            let food = |w: &World| w.sims.iter().map(|s| s.store + s.grain).sum::<f32>();
            let had = food(&w);
            let paid = worth::pay(&mut w, m[0], m[1], COSTS);
            assert!((food(&w) - had).abs() < 1e-2);
            (paid, 4.0 - w.sim(m[0]).store)
        };
        let (little, full) = (paid(0.0), paid(3000.0));
        assert!(little.0 == Some(COSTS) && little.1 >= 0.9 * COSTS, "{little:?}");
        assert_eq!(full, (None, 0.0));
    }

    #[test]
    fn a_tavern_cheers_people_up_and_is_paid_for_it() {
        let (mut w, m) = opened(2);
        m[2..].iter().for_each(|&x| w.sim_mut(x).grievance = 1.0);
        violence::resent(&mut w, m[3], m[4], 0.4, Cause::Beaten);
        let had = crime::wealth(&w, m[1]);
        (0..30).for_each(|_| evenings(&mut w, &m, 0, &m));
        let drunk = MALT * w.stats.taverns.evenings as f32;
        assert!(w.stats.taverns.evenings > 40 && (w.stats.brewing.brewed - drunk - w.sim(m[1]).beer).abs() < 1e-3);
        assert!(crime::wealth(&w, m[1]) > had && w.houses[0].takings > 0.0, "it pays better than bread");
        assert!(m[2..].iter().filter(|&&x| w.sim(x).grievance < 1.0).count() > 8 && w.sim(m[5]).thirst > 0.0);
        assert!(w.sim(m[1]).grain >= 3.0 - 1e-4, "never the household's own");
    }

    #[test]
    fn hard_drinkers_do_less_work() {
        assert_eq!((labour(0.0), labour(THIRSTY), labour(1.0)), (1.0, 1.0, HUNG_OVER));
        let (mut w, m) = world(1);
        w.sim_mut(m[2]).thirst = 0.9;
        (0..60).for_each(|_| sober_up(&mut w, m[2]));
        assert!(w.sim(m[2]).thirst < 0.1);
    }

    #[test]
    fn old_scores_are_settled_there_one_way_or_the_other() {
        let (mut fought, mut made_up) = (0, 0);
        for seed in 0..60 {
            let (mut w, m) = opened(seed);
            violence::resent(&mut w, m[3], m[4], 0.9, Cause::Beaten);
            (w.sim_mut(m[3]).thirst, w.sim_mut(m[4]).thirst) = (1.0, 1.0);
            let there = [m[1], m[3], m[4]];
            (0..5).for_each(|_| evenings(&mut w, &m, 0, &there));
            fought += w.stats.taverns.brawls;
            made_up += w.stats.taverns.made_up;
        }
        assert!(fought > 3 && made_up > 20, "{fought} {made_up}");
    }
}
