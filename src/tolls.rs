//! Tolls: what chiefs take of the trade that goes over their land, and the
//! smugglers who go around them.
//!
//! A chief with people to spare for it, and a track or a road across their land,
//! has someone stand there. Whoever comes by with goods for barter or for a
//! merchant house leaves a share of the food and coin they carry, the more the less
//! generous the chief is. Friends pay less, and those tied by tribute nothing. Dear
//! roads are used less: a load that no longer pays stays at home (see `trade`), the
//! grass grows over the track, and then there is nothing left to stand by.
//!
//! Where a chief asks a lot, the grasping would rather go by night. Smugglers leave the
//! road, which takes them longer, and a gang whose boss lives there will show them the way
//! for a cut. If the chief's people catch them they lose half of what they carry, are beaten
//! where custom is harsh, and their name suffers. So nobody does it who doesn't
//! reckon to come out ahead: they weigh the toll against the odds of being caught there, and small
//! loads, low tolls and well-watched roads aren't worth it.
//!
//! Gifts, tribute and slaves on their way to a buyer pass free. Everything here draws
//! from `World::vice_rng`.

use crate::banking::{self, Holder};
use crate::coin;
use crate::statecraft;
use crate::letters;
use crate::bandits::Load;
use crate::crime;
use crate::culture;
use crate::genes::Trait;
use crate::guilds;
use crate::land::TRACK;
use crate::money;
use crate::sim::SimId;
use crate::specialists;
use crate::trade::{self, Cargo};
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Share of a load that the most generous chief asks for, and what the least
/// generous adds to it. Less than the last isn't worth standing there for.
const LEAST: f32 = 0.03;
const GREEDY: f32 = 0.12;
const WORTHWHILE: f32 = 0.02;
/// A load worth stopping, in months of food.
const LOAD: f32 = 0.3;
/// How a toll is taken by those who pay it.
const SOURED: f32 = 0.002;
/// A toll that is worth going around, and the share of a load there has to be in it for them, all told.
const DEAR: f32 = 0.08;
const PAYS: f32 = 0.02;
/// Chance that honest people smuggle for twice that, what the most
/// grasping add, how much more anyone does with a guide, and how much of it the fear of
/// the harshest customs leaves.
const TEMPTED: f32 = 0.03;
const GRASPING: f32 = 0.6;
const GUIDED: f32 = 1.5;
const AFRAID: f32 = 0.5;
/// What it takes out of everybody who goes around, in months of food.
const DETOUR: f32 = 0.02;
/// Chance of being caught at it, what a tribe that keeps together, a watch and each
/// of the chief's fighters add, and what a guide leaves of it.
const CAUGHT: f32 = 0.02;
const CLOSE_KNIT: f32 = 0.05;
const WATCHED: f32 = 0.12;
const FIGHTER: f32 = 0.01;
const MOST_FIGHTERS: usize = 4;
const BY_HIDDEN_WAYS: f32 = 0.5;
/// Share of a load they lose then, what a guide has of what they save, and what it
/// does to their name, to their temper and between the tribes.
const SEIZED: f32 = 0.5;
const CUT: f32 = 0.3;
const DISGRACE: f32 = 0.05;
const BITTER: f32 = 0.3;
const OFFENDED: f32 = 0.03;
/// Custom from which smugglers are beaten.
const HARSH: f32 = 0.5;
/// Share of a year's takings that is forgotten each month, and seizures worth telling of.
const FADES: f32 = 1.0 / 12.0;
const NOTABLE: f32 = 2.0;

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub paid: u32,
    pub taken: f32,
    /// Chiefs who took any.
    pub chiefs: u32,
    /// Journeys on which someone went around, what they saved by it, and those of
    /// them who had a gang to show them the way.
    pub smuggled: u32,
    pub saved: f32,
    pub guided: u32,
    pub cuts: f32,
    pub caught: u32,
    pub seized: f32,
}

pub fn on(world: &World) -> bool {
    world.cfg.tolls && trade::on(world)
}

/// Somebody standing by a road for a chief.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gate {
    tribe: usize,
    chief: SimId,
    cell: usize,
    rate: f32,
}

/// What a chief asks of people from tribe `sender`, as a share of their load.
fn rate(world: &World, t: usize, chief: SimId, sender: u32) -> f32 {
    let id = world.tribes[t].id;
    if trade::bound_by_tribute(world, id, sender) {
        return 0.0;
    }
    let greed = 1.0 - world.sim(chief).t(Trait::Generosity) / 100.0;
    (LEAST + GREEDY * greed) * (1.0 - world.relation(id, sender).clamp(0.0, 1.0)) * letters::toll(world, id, sender) * statecraft::toll(world, t, sender)
}

/// Every chief whose people stand by this path, in order, and where they do.
fn gates(world: &World, path: &[usize], sender: u32) -> Vec<Gate> {
    let mut all: Vec<Gate> = Vec::new();
    for &cell in path {
        let owner = world.land.owner[cell];
        if world.land.road[cell] < TRACK || owner == sender || owner == crate::land::NO_OWNER {
            continue;
        }
        let Some(t) = world.tribe_index(owner).filter(|&t| all.iter().all(|g| g.tribe != t)) else { continue };
        let tribe = &world.tribes[t];
        let Some(chief) = tribe.chief.filter(|&c| tribe.chiefdom && tribe.outcast.is_none() && world.sim(c).alive) else { continue };
        let rate = rate(world, t, chief, sender);
        if rate >= WORTHWHILE {
            all.push(Gate { tribe: t, chief, cell, rate });
        }
    }
    all
}

fn liable(cargo: Cargo) -> bool {
    matches!(cargo, Cargo::Barter | Cargo::Merchandise)
}

/// The share of a load that travellers reckon a path will cost them.
pub(crate) fn expected(world: &World, path: &[usize], sender: u32, cargo: Cargo) -> f32 {
    if !on(world) || !liable(cargo) {
        return 0.0;
    }
    1.0 - gates(world, path, sender).iter().map(|g| 1.0 - g.rate).product::<f32>()
}

/// What a chief is given goes into the store they feed people from, and their purse.
fn takes(world: &mut World, gate: &Gate, food: f32, coin: f32) {
    let tribe = world.tribes[gate.tribe].id;
    let keeper = trade::keeper(world, gate.chief);
    world.sim_mut(keeper).store += food;
    world.sim_mut(gate.chief).coin += coin;
    if !world.toll_takings.contains_key(&tribe) {
        world.stats.tolls.chiefs += 1;
        world.chronicle(ChronicleKind::Leadership, 1, tribe, format!("{} of the {} began to take a toll of those who trade across their land", person(gate.chief), people(tribe)));
    }
    *world.toll_takings.entry(tribe).or_default() += food + coin;
}

/// What they have of anything else is theirs already (see `money::lift`).
fn took(world: &mut World, gate: &Gate, in_kind: f32) {
    if in_kind > 0.0 {
        *world.toll_takings.entry(world.tribes[gate.tribe].id).or_default() += in_kind;
    }
}

/// The boss of a gang that lives in tribe `t` and could show smugglers around.
fn guide(world: &World, t: usize) -> Option<usize> {
    let tribe = &world.tribes[t];
    let here = |c: &crate::crews::Crew| c.run && c.ended.is_none() && world.sim(c.leader).alive && tribe.chief != Some(c.leader) && tribe.members.contains(&c.leader);
    world.crews.iter().position(here)
}

/// Travellers of tribe `sender` pay their way along a path, or go around. Returns
/// the shares of their food and their coin that are left: what is gone is with
/// whoever took it already, as with bandits (see `bandits::waylay`).
pub(crate) fn pass(world: &mut World, path: &[usize], sender: u32, party: &[SimId], load: Load, cargo: Cargo) -> (f32, f32) {
    let (mut kept, mut coin_kept) = (1.0, 1.0);
    if !on(world) || !liable(cargo) || party.is_empty() {
        return (kept, coin_kept);
    }
    let gates = gates(world, path, sender);
    // Whoever travels for a merchant house does as its master likes.
    let head = load.house.map_or(party[0], |g| world.guilds[g as usize].master);
    for gate in gates {
        let (food, coin) = (load.food * kept, load.coin * coin_kept);
        // Goods can't be shared out by the road: a house pays for them in coin.
        let coffer = load.house.map_or(0.0, |g| (world.guilds[g as usize].coffer - load.goods).max(0.0));
        let goods = if load.house.is_some() { load.goods } else { 0.0 };
        // Wool, animals and metal by weight can be, where people pay each other in them.
        let kind = money::cart(world);
        if food + coin + goods + kind < LOAD {
            continue;
        }
        let (tribe, harsh) = (world.tribes[gate.tribe].id, world.tribes[gate.tribe].customs[culture::HARSHNESS]);
        let guide = guide(world, gate.tribe);
        let grasping = crime::greed(world.sim(head)) / crime::GREED;
        let guards = world.tribes[gate.tribe].members.iter().filter(|&&m| world.sim(m).retainer_of == Some(gate.chief) && specialists::is_fighter(world.sim(m))).count();
        let seen = CAUGHT + CLOSE_KNIT * world.tribes[gate.tribe].cohesion + WATCHED * world.land.watch[gate.cell] + FIGHTER * guards.min(MOST_FIGHTERS) as f32;
        let seen = (seen * if guide.is_some() { BY_HIDDEN_WAYS } else { 1.0 }).clamp(0.0, 1.0);
        // What they reckon to gain by it, as a share of the load.
        let whole = food + coin + goods + kind;
        let gain = gate.rate * (1.0 - if guide.is_some() { CUT } else { 0.0 }) * (1.0 - seen) - seen * (SEIZED - gate.rate) - DETOUR * party.len() as f32 / whole;
        let tempted = (TEMPTED + GRASPING * grasping) * (gain / (2.0 * PAYS)).min(1.5) * (1.0 - AFRAID * harsh) * if guide.is_some() { GUIDED } else { 1.0 };
        let smuggles = world.cfg.crime && gate.rate >= DEAR && gain >= PAYS && world.vice_rng.gen_bool(tempted.clamp(0.0, 0.95) as f64);
        if !smuggles {
            let due = (goods * gate.rate).min(coffer);
            let in_kind = money::lift(world, gate.rate, gate.chief, true);
            took(world, &gate, in_kind);
            if let Some(g) = load.house {
                banking::move_marks(world, Holder::House(g as usize), Holder::Person(gate.chief), due, None);
                world.guilds[g as usize].coffer -= due;
            }
            if coin::first(world) {
                // Chiefs would rather have coin: what there is in the load, and then in a purse.
                let toll = (food + coin) * gate.rate;
                let price = coin::at_the_door(world, gate.chief);
                let rest = food * gate.rate * price;
                let from_load = coin * gate.rate + rest.min(coin * (1.0 - gate.rate));
                let mut rest = (coin * gate.rate + rest - from_load).max(0.0);
                // Or whatever else a chief takes, out of the first one's own purse.
                if load.house.is_none() && money::on(world) {
                    rest -= guilds::settle(world, head, gate.chief, rest);
                }
                let own = match load.house {
                    Some(g) => {
                        let own = rest.min(coffer - due).max(0.0);
                        banking::move_marks(world, Holder::House(g as usize), Holder::Person(gate.chief), own, None);
                        world.guilds[g as usize].coffer -= own;
                        own
                    }
                    None if money::on(world) => 0.0,
                    None => rest.min(world.sim(head).coin).max(0.0),
                };
                if load.house.is_none() {
                    banking::move_marks(world, Holder::Person(head), Holder::Person(gate.chief), own, None);
                    world.sim_mut(head).coin -= own;
                }
                let in_food = (rest - own).max(0.0) / price;
                banking::road_paid(world, gate.chief, from_load / coin.max(f32::MIN_POSITIVE));
                takes(world, &gate, in_food, from_load + own + due);
                world.stats.guilds.coin_traded += from_load + own + due;
                world.stats.coin.tolls += from_load + own + due;
                world.stats.tolls.paid += 1;
                world.stats.tolls.taken += toll + due + in_kind;
                world.shift_relation(tribe, sender, -SOURED);
                kept *= if food > 0.0 { 1.0 - in_food / food } else { 1.0 };
                coin_kept *= if coin > 0.0 { 1.0 - from_load / coin } else { 1.0 };
                continue;
            }
            banking::road_paid(world, gate.chief, gate.rate);
            takes(world, &gate, food * gate.rate, coin * gate.rate + due);
            world.stats.tolls.paid += 1;
            world.stats.tolls.taken += (food + coin) * gate.rate + due + in_kind;
            world.shift_relation(tribe, sender, -SOURED);
            kept *= 1.0 - gate.rate;
            coin_kept *= 1.0 - gate.rate;
            continue;
        }
        world.stats.tolls.smuggled += 1;
        for &id in party {
            world.sim_mut(id).starvation += DETOUR;
        }
        if world.vice_rng.gen_bool(seen as f64) {
            let fine = (goods * SEIZED).min(coffer);
            let in_kind = money::lift(world, SEIZED, gate.chief, false);
            took(world, &gate, in_kind);
            if let Some(g) = load.house {
                banking::move_marks(world, Holder::House(g as usize), Holder::Person(gate.chief), fine, None);
                world.guilds[g as usize].coffer -= fine;
            }
            banking::road_paid(world, gate.chief, SEIZED);
            takes(world, &gate, food * SEIZED, coin * SEIZED + fine);
            let seized = (food + coin) * SEIZED + fine + in_kind;
            caught(world, &gate, sender, party[0], seized, harsh);
            kept *= 1.0 - SEIZED;
            coin_kept *= 1.0 - SEIZED;
            continue;
        }
        let saved = (food + coin + goods + kind) * gate.rate;
        world.stats.tolls.saved += saved;
        let Some(c) = guide else { continue };
        // Whoever knew the way has a part of what they saved.
        let boss = world.crews[c].leader;
        let share = CUT * gate.rate;
        let cut = share * (food + coin) + money::lift(world, share, boss, false);
        let keeper = trade::keeper(world, boss);
        world.sim_mut(keeper).store += share * food;
        banking::road_paid(world, boss, share);
        world.sim_mut(boss).coin += share * coin;
        world.crews[c].takings += cut;
        crate::bosses::busy(world, c);
        world.stats.tolls.guided += 1;
        world.stats.tolls.cuts += cut;
        kept *= 1.0 - share;
        coin_kept *= 1.0 - share;
    }
    (kept, coin_kept)
}

/// The chief's people found smugglers, and took what they could.
fn caught(world: &mut World, gate: &Gate, sender: u32, smuggler: SimId, seized: f32, harsh: f32) {
    let tribe = world.tribes[gate.tribe].id;
    world.stats.tolls.caught += 1;
    world.stats.tolls.seized += seized;
    let beaten = harsh >= HARSH && world.sim(smuggler).alive;
    if beaten {
        world.sim_mut(smuggler).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
    }
    let s = world.sim_mut(smuggler);
    s.infamy += DISGRACE * (1.0 - s.infamy);
    violence::resent(world, smuggler, gate.chief, BITTER, Cause::Robbed);
    world.shift_relation(tribe, sender, -OFFENDED);
    if seized >= NOTABLE {
        let end = if beaten { ", and had them beaten" } else { "" };
        let text = format!("{} of the {} caught {} of the {} smuggling and took {seized:.0} months of food off them{end}", person(gate.chief), people(tribe), person(smuggler), people(sender));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
}

/// Last year's tolls are slowly forgotten.
pub fn month(world: &mut World) {
    for sum in world.toll_takings.values_mut() {
        *sum *= 1.0 - FADES;
    }
}

/// About what a tribe's chief took in tolls over the last year.
pub fn yearly(world: &World, tribe: u32) -> f32 {
    world.toll_takings.get(&tribe).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: [usize; 5] = [0, 1, 2, 3, 4];

    /// Two tribes of ten, four steps apart (see `guilds`). The second holds the
    /// road from parcel 2 on, and its chief takes a toll there.
    fn world(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = crate::guilds::tests::world(10);
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        let id = w.tribes[1].id;
        for c in 2..5 {
            (w.land.owner[c], w.land.road[c]) = (id, 0.5);
        }
        w.tribes[1].cells = vec![2, 3, 4];
        (w.tribes[1].chief, w.tribes[1].chiefdom, w.tribes[1].cohesion) = (Some(b[0]), true, 0.0);
        w.tribes[1].customs[culture::HARSHNESS] = 0.6;
        w.sim_mut(b[0]).traits.set(Trait::Generosity, 0.0);
        (w, a, b)
    }

    fn load(food: f32, coin: f32) -> Load {
        Load { food, goods: 0.0, coin, house: None, fine: false }
    }

    #[test]
    fn a_chief_takes_a_share_of_what_goes_over_their_road() {
        let (mut w, a, b) = world(1);
        let us = w.tribes[0].id;
        w.cfg.crime = false;
        let share = expected(&w, &PATH, us, Cargo::Barter);
        assert!((share - (LEAST + GREEDY)).abs() < 1e-5);
        let (kept, coin) = pass(&mut w, &PATH, us, &a[..2], load(10.0, 4.0), Cargo::Barter);
        assert!((1.0 - kept - share).abs() < 1e-5 && kept == coin);
        assert!((w.sim(b[0]).store - 10.0 * share).abs() < 1e-4 && (w.sim(b[0]).coin - 4.0 * share).abs() < 1e-4, "nothing is lost");
        assert!((yearly(&w, w.tribes[1].id) - 14.0 * share).abs() < 1e-3);
        // Not of gifts, nor of friends, nor where there is no road or no chief of any means.
        assert_eq!(pass(&mut w, &PATH, us, &a[..2], load(10.0, 4.0), Cargo::Gift), (1.0, 1.0));
        assert_eq!(expected(&w, &PATH, w.tribes[1].id, Cargo::Barter), 0.0, "their own people");
        w.tribes[1].chiefdom = false;
        assert_eq!(expected(&w, &PATH, us, Cargo::Barter), 0.0);
        w.tribes[1].chiefdom = true;
        w.land.road.fill(0.0);
        assert_eq!(expected(&w, &PATH, us, Cargo::Barter), 0.0);
        w.land.road.fill(0.5);
        let them = w.tribes[1].id;
        w.shift_relation(us, them, 1.0);
        assert_eq!(expected(&w, &PATH, us, Cargo::Barter), 0.0);
    }

    #[test]
    fn the_grasping_smuggle_and_lose_half_when_caught() {
        let (mut honest, mut smuggled, mut caught) = (0, 0, 0);
        for seed in 0..200 {
            let (mut w, a, b) = world(seed);
            let us = w.tribes[0].id;
            pass(&mut w, &PATH, us, &a[..2], load(10.0, 0.0), Cargo::Barter);
            honest += w.stats.tolls.smuggled;
            let (mut w, ..) = world(seed);
            w.sim_mut(a[0]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(a[0]).traits.set(Trait::Generosity, 0.0);
            let (kept, _) = pass(&mut w, &PATH, us, &a[..2], load(10.0, 0.0), Cargo::Barter);
            let t = w.stats.tolls.clone();
            smuggled += t.smuggled;
            caught += t.caught;
            assert!((w.sim(b[0]).store - 10.0 * (1.0 - kept)).abs() < 1e-4);
            if t.caught == 1 {
                assert!(kept == 1.0 - SEIZED && w.sim(a[0]).beaten_until > w.month && w.sim(a[0]).infamy > 0.0);
                assert!(w.sim(a[0]).grudges.iter().any(|g| g.against == b[0]));
            } else if t.smuggled == 1 {
                assert!(kept == 1.0 && t.saved > 0.0);
            }
        }
        assert!(honest < 25 && smuggled > 60 && (1..smuggled / 5).contains(&caught), "{honest} {smuggled} {caught}");
    }

    #[test]
    fn nobody_smuggles_unless_it_pays() {
        let tried = |set: &dyn Fn(&mut World, SimId), food: f32| -> (u32, f32) {
            let (mut n, mut gain) = (0, 0.0);
            for seed in 0..300 {
                let (mut w, a, b) = world(seed);
                let us = w.tribes[0].id;
                w.sim_mut(a[0]).traits.set(Trait::Ambition, 100.0);
                w.sim_mut(a[0]).traits.set(Trait::Generosity, 0.0);
                set(&mut w, b[0]);
                pass(&mut w, &PATH, us, &a[..2], load(food, 0.0), Cargo::Barter);
                n += w.stats.tolls.smuggled;
                gain += w.stats.tolls.saved - w.stats.tolls.seized;
            }
            (n, gain)
        };
        let (n, gain) = tried(&|_, _| (), 10.0);
        assert!(n > 100 && gain > 0.0, "a high toll: {n} {gain}");
        assert_eq!(tried(&|w, chief| w.sim_mut(chief).traits.set(Trait::Generosity, 70.0), 10.0).0, 0, "a low toll");
        assert_eq!(tried(&|_, _| (), 0.32).0, 0, "hardly anything to carry");
        assert_eq!(tried(&|w, _| w.land.watch.fill(2.0), 10.0).0, 0, "a watched road");
    }

    #[test]
    fn a_gang_that_lives_there_shows_the_way_for_a_cut() {
        let mut guided = 0;
        for seed in 0..60 {
            let (mut w, a, b) = world(seed);
            let us = w.tribes[0].id;
            let boss = b[1];
            w.activate(1);
            let c = crate::bosses::gather(&mut w, boss, &b[2..5], "for a test");
            w.activate(1);
            w.sim_mut(a[0]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(a[0]).traits.set(Trait::Generosity, 0.0);
            let (kept, _) = pass(&mut w, &PATH, us, &a[..2], load(10.0, 0.0), Cargo::Barter);
            if w.stats.tolls.guided == 1 {
                guided += 1;
                assert!(kept < 1.0 && w.crews[c].takings > 0.0 && (w.sim(boss).store - 10.0 * (1.0 - kept)).abs() < 1e-4);
            }
        }
        assert!(guided > 20, "{guided}");
    }

    #[test]
    fn a_house_pays_for_its_goods_out_of_its_coffer() {
        let (mut w, a, b) = world(1);
        let us = w.tribes[0].id;
        w.cfg.crime = false;
        w.activate(0);
        let g = crate::guilds::form(&mut w, crate::guilds::GuildKind::Merchant, a[0], &a[1..4]);
        w.activate(0);
        w.guilds[g].coffer = 12.0;
        let goods = Load { food: 0.0, goods: 10.0, coin: 0.0, house: Some(g as u32), fine: false };
        assert_eq!(pass(&mut w, &PATH, us, &a[..2], goods, Cargo::Merchandise).0, 1.0 - LEAST - GREEDY);
        assert!((w.guilds[g].coffer - 10.5).abs() < 1e-4 && (w.sim(b[0]).coin - 1.5).abs() < 1e-4);
        // Never what they still have to pay for the goods with.
        w.guilds[g].coffer = 10.5;
        pass(&mut w, &PATH, us, &a[..2], goods, Cargo::Merchandise);
        assert!((w.guilds[g].coffer - 10.0).abs() < 1e-4);
    }
}
