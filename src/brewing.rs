//! Beer: who brews it, and the feasts it is brewed for.
//!
//! Whoever sows grain and has pots to keep it wet in finds out sooner or later what
//! becomes of it (`Tech::Brewing`). It takes grain that nobody needs before the
//! harvest, and unlike grain, a sealed jar is worth more than what went into it. It
//! goes three ways: to the taverns (see `taverns`), over the hills to those who
//! can't brew their own (see `trade`), and to the chief's **feasts**.
//!
//! After the harvest a chief with enough of it has everybody in to drink. They
//! think better of the chief for it, and so do friends from next door who were
//! asked. A proud one feasts in a lean year too, and is hated for it: people see
//! what became of the grain.
//!
//! Some faiths come to forbid it (`belief::Taboo::Drink`). Their people drink less
//! the stricter they are, their chiefs shut taverns and give no feasts, and they
//! think little of neighbours who do.
//!
//! Draws from `World::vice_rng`.

use crate::belief;
use crate::camp;
use crate::farm;
use crate::genes::Trait;
use crate::intertribal;
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::vice::{self, Trade};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;

/// Grain a household leaves alone, and months of food whoever feeds others leaves in
/// the store.
const KEEPS: f32 = 3.0;
const KEPT_IN_STORE: f32 = 3.0;
/// Most grain anyone brews in a month, and what goes sour in one.
const VAT: f32 = 1.0;
const SOUR: f32 = 0.03;
/// Beer someone keeps to sell, and has to be short of to buy.
const TO_SELL: f32 = 1.5;
/// Beer in a load that is sold, and what it is worth next to the grain.
pub const LOT: f32 = 1.0;
pub const PRICE: f32 = 1.7;
/// Beer everyone gets at a feast, fewest guests worth asking, and the monthly chance
/// of one in the months after the harvest.
const CUP: f32 = 0.06;
const COMPANY: usize = 8;
const FEASTS: f32 = 0.25;
/// Months from one to the next, and how long after the harvest it is time for it.
const YEARLY: u32 = 10;
const SEASON: u32 = 4;
/// What it does for grievances and for grudges against the chief, and what friends
/// among other tribes make of it.
const CHEERS: f32 = 0.12;
const FORGIVES: f32 = 0.7;
const HOSPITALITY: f32 = 0.04;
const FRIENDS: f32 = 0.1;
/// Hunger from which a year is lean and only the proud feast, and how it is taken.
const LEAN: f32 = 0.25;
const PROUD: f32 = 65.0;
const SHAMELESS: f32 = 0.12;
/// What a year next to people who drink costs a tribe that must not, at most.
const APPALLED: f32 = 0.05;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Grain that went into beer.
    pub brewed: f32,
    /// Feasts, who came, those given in a lean year, and chiefs of friends who were
    /// asked.
    pub feasts: u32,
    pub guests: u32,
    pub lean: u32,
    pub friends: u32,
    /// Beer sold to other camps, in months of the grain in it.
    pub sold: f32,
}

pub fn on(world: &World) -> bool {
    world.cfg.brewing
}

/// What someone could brew from: grain they don't need, then food from the store they
/// keep for others.
pub(crate) fn spare(world: &World, id: SimId) -> (f32, f32) {
    let s = world.sim(id);
    let grain = (s.grain - KEEPS - farm::seed_for(s)).max(0.0);
    let store = if crate::household::keeps(world, s.id) && s.store > KEPT_IN_STORE { (s.store - KEPT_IN_STORE * writing::need_of_all(world, id)).max(0.0) } else { 0.0 };
    (grain, store)
}

/// Someone brews until they have `wanted` jars, as far as their grain goes.
pub(crate) fn brew(world: &mut World, id: SimId, wanted: f32) {
    let short = (wanted - world.sim(id).beer).min(VAT);
    if short <= 0.0 {
        return;
    }
    let (grain, store) = spare(world, id);
    let from_grain = short.min(grain);
    let from_store = (short - from_grain).min(store);
    let s = world.sim_mut(id);
    s.grain -= from_grain;
    s.store -= from_store;
    s.beer += from_grain + from_store;
    world.stats.brewing.brewed += from_grain + from_store;
}

/// A month in the active tribe: what is left in the jars goes sour, someone
/// with grain to spare brews some to sell, and the chief may give a feast.
pub(crate) fn month(world: &mut World, adults: &[SimId]) {
    // One in each place is enough for whoever comes to buy.
    let mut stocked: Vec<usize> = Vec::new();
    for &id in adults {
        if world.sim(id).beer > 0.0 {
            world.sim_mut(id).beer *= 1.0 - SOUR;
        }
        let s = world.sim(id);
        if s.alive && !s.is_bound(world.month) && tech::knows(s.knows, Tech::Brewing) && s.grain > KEEPS && !stocked.contains(&s.camp) && belief::dry(world, s) == 0.0 {
            stocked.push(s.camp);
            brew(world, id, TO_SELL);
        }
    }
    feast(world, adults);
}

/// Who here would sell beer, and who would buy some: a keeper whose jars are empty, or
/// a chief who has none and nobody to brew it.
pub(crate) fn sells(world: &World, members: &[SimId]) -> Option<SimId> {
    if !on(world) {
        return None;
    }
    let could = |id: &SimId| world.sim(*id).beer >= LOT && !world.sim(*id).is_bound(world.month);
    members.iter().copied().filter(could).find(|&id| vice::keeps(world, id, Trade::Tavern).is_none() && !leads(world, id))
}

pub(crate) fn buys(world: &World, members: &[SimId]) -> Option<SimId> {
    // Nobody wants what they have never tasted.
    if !on(world) || world.stats.inventions[Tech::Brewing as usize] == 0 {
        return None;
    }
    let hosts: Vec<SimId> = world.houses.iter().filter(|h| h.closed.is_none() && h.trade == Trade::Tavern).map(|h| h.keeper).collect();
    let chiefs: Vec<(u32, SimId)> = std::iter::once(&*world.tribe).chain(&world.tribes).filter_map(|t| Some((t.id, t.chief?))).collect();
    let thirsty = |id: &SimId| {
        let s = world.sim(*id);
        s.alive && s.is_adult() && s.beer < 0.5 * LOT && (chiefs.contains(&(s.tribe, *id)) || hosts.contains(id)) && belief::dry(world, s) == 0.0
    };
    members.iter().copied().find(thirsty)
}

fn leads(world: &World, id: SimId) -> bool {
    let tribe = world.sim(id).tribe;
    if world.tribe.id == tribe && world.tribe.chief == Some(id) {
        return true;
    }
    world.tribes.iter().any(|t| t.id == tribe && t.chief == Some(id))
}

fn feast(world: &mut World, adults: &[SimId]) {
    let tribe = world.tribe.id;
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive && world.tribe.outcast.is_none()) else { return };
    if world.feasts.get(&tribe).is_some_and(|&m| world.month < m + YEARLY) || belief::dry(world, world.sim(chief)) > 0.0 {
        return;
    }
    let near = |id: &SimId| *id != chief && world.sim(*id).alive && !world.sim(*id).sits_out && camp::within_reach(world, chief, *id);
    let guests: Vec<SimId> = adults.iter().copied().filter(near).collect();
    if guests.len() < COMPANY {
        return;
    }
    let need = CUP * guests.len() as f32;
    if tech::any_masters(world, adults, Tech::Brewing) {
        brew(world, chief, 1.2 * need);
    }
    if world.sim(chief).beer < need || !farm::after_harvest(world, SEASON) {
        return;
    }
    let hunger = guests.iter().map(|&g| world.sim(g).starvation.clamp(0.0, 1.0)).sum::<f32>() / guests.len() as f32;
    let (lean, ambition) = (hunger >= LEAN, world.sim(chief).t(Trait::Ambition));
    if lean && ambition < PROUD || !world.vice_rng.gen_bool((FEASTS * (0.5 + ambition / 100.0)) as f64) {
        return;
    }
    let first = world.stats.brewing.feasts == 0;
    world.sim_mut(chief).beer -= need;
    world.feasts.insert(tribe, world.month);
    for &g in &guests {
        let dry = belief::dry(world, world.sim(g));
        let hungry = world.sim(g).starvation > LEAN;
        let s = world.sim_mut(g);
        if hungry {
            s.grievance += SHAMELESS;
        } else {
            s.grievance = (s.grievance - CHEERS * (1.0 - dry)).max(0.0);
            s.grudges.iter_mut().filter(|x| x.against == chief).for_each(|x| x.weight *= FORGIVES);
        }
    }
    // The best of them, in an order that is the same every time.
    let mut friends: Vec<(u32, f32)> = world.relations.iter().filter(|&(&(a, b), &r)| r >= FRIENDS && (a == tribe || b == tribe)).map(|(&(a, b), &r)| (if a == tribe { b } else { a }, r)).collect();
    friends.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let friends: Vec<u32> = friends.into_iter().map(|f| f.0).take(2).collect();
    for &f in &friends {
        world.shift_relation(tribe, f, HOSPITALITY);
    }
    let t = &mut world.stats.brewing;
    t.feasts += 1;
    t.guests += guests.len() as u32;
    t.lean += lean as u32;
    t.friends += friends.len() as u32;
    if first || lean {
        let text = if lean {
            format!("{} of the {} gave a feast while others went hungry, and it was held against them", person(chief), people(tribe))
        } else {
            format!("{} gave the {} a feast after the harvest, the first with beer", person(chief), people(tribe))
        };
        world.chronicle(ChronicleKind::Leadership, if first { 1 } else { 0 }, tribe, text);
    }
}

/// Once a year, those whose faith forbids beer look at what goes on next door.
/// All tribes are in their places.
pub(crate) fn upkeep(world: &mut World) {
    if !on(world) || !world.cfg.belief || !world.month.is_multiple_of(12) {
        return;
    }
    let drinks = |world: &World, id: u32| world.houses.iter().any(|h| h.closed.is_none() && h.tribe == id && h.trade == Trade::Tavern) || world.feasts.get(&id).is_some_and(|&m| world.month < m + 12);
    for t in 0..world.tribes.len() {
        let strict = belief::sober(world, &world.tribes[t]);
        if strict <= 0.0 || world.tribes[t].outcast.is_some() {
            continue;
        }
        let us = world.tribes[t].id;
        for n in intertribal::neighbours_of(world, t) {
            let them = world.tribes[n].id;
            if belief::sober(world, &world.tribes[n]) == 0.0 && drinks(world, them) {
                world.shift_relation(us, them, -APPALLED * strict);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief::Taboo;
    use crate::bosses::tests::world as tribe;
    use crate::violence::{self, Cause};

    /// A tribe of fourteen led by the first, who has plenty of grain and is not proud.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m) = tribe(14, 1);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.patron, s.sits_out, s.starvation, s.grievance) = (0.0, 0.0, None, false, 0.0, 1.0);
        }
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 50.0);
        w.sim_mut(m[0]).grain = 20.0;
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::Brewing]);
        (w, m)
    }

    fn harvest(w: &mut World) {
        w.month = (0..12).find(|&x| { w.month = x; farm::after_harvest(w, 1) }).unwrap();
    }

    /// Everyone in the tribe holds with a faith that forbids beer, and strictly.
    fn forbid(w: &mut World, m: &[SimId]) {
        w.cfg.belief = true;
        let id = belief::found(w, w.tribe.id, w.tribe.customs, None);
        w.faiths[id as usize - 1].taboo = Taboo::Drink;
        w.tribe.faith = id;
        w.tribe.customs[crate::culture::TABOO] = 1.0;
        m.iter().for_each(|&x| w.sim_mut(x).faith = id);
    }

    #[test]
    fn people_brew_what_they_can_spare_and_it_goes_sour() {
        let (mut w, m) = world(1);
        (w.sim_mut(m[1]).grain, w.sim_mut(m[2]).grain) = (4.0, 4.0);
        w.tribe.chief = None;
        (0..5).for_each(|_| month(&mut w, &m));
        assert!((w.sim(m[1]).grain - KEEPS).abs() < 1e-4 && w.sim(m[1]).beer > 0.8);
        assert_eq!((w.sim(m[2]).grain, w.sim(m[2]).beer), (4.0, 0.0), "they don't know how");
        (0..100).for_each(|_| month(&mut w, &m));
        assert!(w.sim(m[1]).beer < 0.1);
    }

    #[test]
    fn a_feast_after_the_harvest_is_good_for_the_chief() {
        let (mut w, m) = world(2);
        w.sim_mut(m[3]).starvation = 0.0;
        violence::resent(&mut w, m[4], m[0], 0.5, Cause::Beaten);
        w.relations.insert((w.tribe.id, w.tribe.id + 5), 0.5);
        harvest(&mut w);
        (0..60).for_each(|_| feast(&mut w, &m));
        let t = &w.stats.brewing;
        assert_eq!((t.feasts, t.guests, t.lean, t.friends), (1, 13, 0, 1), "one a year");
        assert!((w.sim(m[3]).grievance - (1.0 - CHEERS)).abs() < 1e-4 && w.sim(m[4]).grudges[0].weight < 0.5);
        assert!(w.relation(w.tribe.id, w.tribe.id + 5) > 0.5);
        // Out of season, or with nobody who can brew, there are none.
        for knows in [true, false] {
            let (mut w, m) = world(2);
            harvest(&mut w);
            w.month += if knows { SEASON } else { 0 };
            if !knows {
                m.iter().for_each(|&x| w.sim_mut(x).knows = 0);
            }
            (0..60).for_each(|_| feast(&mut w, &m));
            assert_eq!(w.stats.brewing.feasts, 0);
        }
    }

    #[test]
    fn only_the_proud_feast_while_others_starve_and_are_hated_for_it() {
        for ambition in [50.0, 90.0] {
            let (mut w, m) = world(3);
            m[1..].iter().for_each(|&x| w.sim_mut(x).starvation = 0.8);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, ambition);
            harvest(&mut w);
            (0..60).for_each(|_| feast(&mut w, &m));
            assert_eq!(w.stats.brewing.lean, (ambition > PROUD) as u32);
            assert_eq!(w.sim(m[5]).grievance > 1.0, ambition > PROUD);
        }
    }

    #[test]
    fn a_faith_may_forbid_it() {
        let (mut w, m) = world(4);
        forbid(&mut w, &m);
        w.sim_mut(m[1]).grain = 10.0;
        harvest(&mut w);
        (0..60).for_each(|_| month(&mut w, &m));
        assert!(w.stats.brewing == Tally::default() && belief::dry(&w, w.sim(m[1])) == 1.0);
        // Nobody thinks to forbid what nobody has tasted.
        let forbidden = |brewed: bool| {
            let (mut w, _) = world(5);
            w.cfg.belief = true;
            w.stats.inventions[Tech::Brewing as usize] = brewed as u32;
            (0..12).for_each(|_| { belief::found(&mut w, 1, [0.5; crate::culture::COUNT], None); });
            w.faiths.iter().filter(|f| f.taboo == Taboo::Drink).count()
        };
        assert!(forbidden(false) == 0 && forbidden(true) >= 2);
    }
}
