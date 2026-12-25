//! Slavers: guilds that live by buying people, hunting them, and selling them.
//!
//! Where custom holds with slavery and there is coin and a market, those who own
//! people, or are grasping enough to want to, put their money together. Their
//! master buys slaves from owners who need the money or have several, from gangs
//! and bandits (see `kidnap`), and sends the guild's people and a few hired
//! fighters to seize some from tribes that are no friends of theirs. They sell
//! them further off, to households, to innkeepers (see `vice`) and
//! to whoever pays best, and share what they made.
//!
//! Peoples who hold that nobody is above another don't let them in, and neither
//! does anyone whose customs have turned against slavery: the guild is broken up.
//! Those it hunted don't forget it.
//!
//! The people a guild has to sell are its master's slaves like any other: they
//! work and eat with them until they are sold, and may run or rise.
//!
//! Everything here draws from `World::vice_rng`.

use crate::bondage;
use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::guilds::{self, GuildKind};
use crate::intertribal;
use crate::life;
use crate::maths;
use crate::money;
use crate::nobility;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::specialists;
use crate::trade;
use crate::vice;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::worth;
use rand::Rng;

/// Monthly chance that those who could found a guild do, coin its master must have,
/// and most who join them at the start.
pub(crate) const FOUND: f64 = 0.04;
pub(crate) const CAPITAL: f32 = 1.0;
pub(crate) const PARTNERS: usize = 5;
/// How far custom must favour slavery for a guild to be founded, and to go on.
const LAWFUL: f32 = 0.45;
const OUTLAWED: f32 = 0.35;
/// Equality from which a people has no slavers.
const EQUALS: f32 = 0.3;
/// Coin below which a guild with nobody to sell gives up, and how often it does.
const BROKE: f32 = 0.5;
const GIVE_UP: f64 = 0.05;
/// Most people they have to sell at a time.
const STOCK: usize = 6;
/// Monthly chance that they look for someone to buy, that an owner in need and one
/// with several sells, and what they pay next to the usual.
const BUYS: f64 = 0.5;
const IN_NEED: f64 = 0.5;
const HAS_SEVERAL: f64 = 0.08;
const WHOLESALE: f32 = 0.7;
/// Monthly chance that they go hunting with nobody left to sell, most hands they
/// hire for it, what each is paid, and fewest who go.
const HUNT: f32 = 0.08;
const HIRED: usize = 3;
const WAGE: f32 = 0.2;
const HUNTERS: usize = 3;
/// How far they go, how friendly a tribe may be, and most they bring back.
const REACH: usize = 6;
const NO_FRIENDS: f32 = 0.2;
const MOST_CAUGHT: usize = 2;
const TOO_OLD: u32 = 38 * 12;
/// Chance that one of those who are seen is killed, and how a hunt is taken.
const CUT_DOWN: f64 = 0.35;
const SOURED: f32 = 0.12;
const OUTRAGE: f32 = 0.6;
/// Monthly chance that they find a buyer for someone, what they ask next to the
/// usual, more from innkeepers, and the share of it that they divide.
const SELLS: f64 = 0.35;
const MARKUP: f32 = 1.2;
const HOUSE_PRICE: f32 = 1.4;
const DIVIDEND: f32 = 0.3;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub bought: u32,
    /// Hunts, people brought back from them, and hunters killed.
    pub hunts: u32,
    pub caught: u32,
    pub lost: u32,
    /// People sold, to an innkeeper among them, and what for.
    pub sold: u32,
    pub to_taverns: u32,
    pub sales: f32,
    pub outlawed: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.slavers && world.cfg.bondage && guilds::on(world)
}

/// Whether a people has nothing against owning others.
pub(crate) fn tolerated(world: &World, tribe: &Tribe) -> bool {
    nobility::equality(world, tribe) < EQUALS
}

/// Whether custom holds with trading in people.
pub(crate) fn lawful(world: &World, tribe: &Tribe) -> bool {
    bondage::slaving(&tribe.customs) >= crate::unfree::slaver_lawful(world, LAWFUL) && tolerated(world, tribe)
}

/// Whether someone would go into the trade: they own people, or are grasping.
pub(crate) fn would_deal(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.coin > 0.0 && (s.holds > 0 || crime::greed(s) > 0.0) && !specialists::is_priest(s)
}

/// Whether someone is the master of a guild of slavers.
pub fn deals(world: &World, id: SimId) -> bool {
    on(world) && guilds::led_by(world, id).is_some_and(|g| world.guilds[g].kind == GuildKind::Slaver)
}

/// A month of the trade, with every tribe in its place.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for g in 0..world.guilds.len() {
        if world.guilds[g].ended.is_some() || world.guilds[g].kind != GuildKind::Slaver {
            continue;
        }
        let Some(a) = world.tribe_index(world.guilds[g].tribe).filter(|&a| world.tribes[a].members.contains(&world.guilds[g].master)) else { continue };
        let master = world.guilds[g].master;
        if bondage::slaving(&world.tribes[a].customs) < crate::unfree::slaver_outlawed(world, OUTLAWED) || !tolerated(world, &world.tribes[a]) {
            world.stats.slavers.outlawed += 1;
            let tribe = world.tribes[a].id;
            world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("The {} would have no more slavers, and drove the guild of {} out of the trade", people(tribe), person(master)));
            guilds::disband(world, g);
            continue;
        }
        sell(world, g, a);
        if stock(world, master).len() < crate::unfree::slaver_stock(world, STOCK) {
            buy(world, g, a);
            hunt(world, g, a);
        }
        if world.guilds[g].coffer < BROKE && stock(world, master).is_empty() && world.vice_rng.gen_bool(GIVE_UP) {
            guilds::disband(world, g);
        }
    }
    for t in 0..world.tribes.len() {
        if world.tribes[t].members.iter().any(|&id| !world.sim(id).alive) {
            world.activate(t);
            life::handle_deaths(world);
            world.activate(t);
        }
    }
}

/// The people a master has to sell.
fn stock(world: &World, master: SimId) -> Vec<SimId> {
    bondage::held_by(world, master).filter(|&id| bondage::for_sale(world, id) && world.sim(id).concubine_of.is_none() && !bondage::has_young(world, id)).collect()
}

/// Tribe `a`, and those next to it that aren't enemies.
fn partners(world: &World, a: usize) -> Vec<usize> {
    let us = world.tribes[a].id;
    let near = intertribal::neighbours_of(world, a).into_iter().filter(|&b| world.tribes[b].outcast.is_none() && world.relation(us, world.tribes[b].id) >= 0.0);
    std::iter::once(a).chain(near).collect()
}

/// They buy someone from an owner who has several, or needs what they pay.
fn buy(world: &mut World, g: usize, a: usize) {
    let master = world.guilds[g].master;
    if !world.vice_rng.gen_bool(BUYS) {
        return;
    }
    for t in partners(world, a) {
        let here: Vec<SimId> = world.bound.iter().copied().filter(|&id| world.sim(id).tribe == world.tribes[t].id).collect();
        for id in here {
            let Some(holder) = world.sim(id).bond.map(|b| b.holder) else { continue };
            let price = WHOLESALE * bondage::fetches(world, id, holder) / if worth::on(world) { worth::going(world, holder).1 } else { 1.0 };
            let could = holder != master
                && price <= world.guilds[g].coffer
                && bondage::for_sale(world, id)
                && bondage::could_hold(world, holder)
                && world.tribes[t].members.contains(&holder)
                && world.tribes[t].members.contains(&id)
                && world.sim(id).concubine_of.is_none()
                && !world.sim(id).sells_company
                && !bondage::has_young(world, id)
                && !deals(world, holder);
            if !could {
                continue;
            }
            let several = bondage::held_by(world, holder).count() >= 2;
            let chance = if bondage::in_need(world, holder) { IN_NEED } else if several { HAS_SEVERAL } else { 0.0 };
            if !world.vice_rng.gen_bool(chance) {
                continue;
            }
            world.guilds[g].coffer -= price;
            world.sim_mut(holder).coin += price;
            world.stats.guilds.coin_traded += price;
            bondage::pass_to(world, id, t, a, master);
            world.stats.slavers.bought += 1;
            world.guilds[g].deals += 1;
            return;
        }
    }
}

fn fit(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && specialists::goes_to_war(s)
}

/// The guild's people and some hired hands go to seize people from those who are
/// no friends of theirs.
fn hunt(world: &mut World, g: usize, a: usize) {
    let (master, us) = (world.guilds[g].master, world.tribes[a].id);
    let max_stock = crate::unfree::slaver_stock(world, STOCK);
    let want = crate::unfree::slaver_hunt(world, HUNT) * bondage::slaving(&world.tribes[a].customs) * (1.0 - stock(world, master).len() as f32 / max_stock as f32);
    let from = world.sim(master).camp;
    if from == NO_CAMP || !world.vice_rng.gen_bool(want.clamp(0.0, 1.0) as f64) {
        return;
    }
    let mut party: Vec<SimId> = world.guilds[g].members.iter().copied().filter(|&m| fit(world, m) && camp::within_reach(world, master, m)).collect();
    let could = |&x: &SimId| fit(world, x) && !party.contains(&x) && world.sim(x).guild.is_none() && specialists::is_fighter(world.sim(x)) | (crime::greed(world.sim(x)) > 0.0) && camp::within_reach(world, master, x);
    let mut hands: Vec<SimId> = world.tribes[a].members.iter().copied().filter(could).collect();
    hands.sort_by(|&x, &y| world.sim(y).combat_power(world).total_cmp(&world.sim(x).combat_power(world)).then(x.cmp(&y)));
    for x in hands.into_iter().take(crate::unfree::slaver_hired(world, HIRED)) {
        if world.guilds[g].coffer < WAGE {
            break;
        }
        world.guilds[g].coffer -= WAGE;
        world.sim_mut(x).coin += WAGE;
        party.push(x);
    }
    if party.len() < HUNTERS {
        return;
    }
    // Bands of outcasts are nobody's friends.
    let prey = |t: usize| {
        let tribe = &world.tribes[t];
        t != a && !tribe.members.is_empty() && (tribe.outcast.is_some() || world.relation(us, tribe.id) < NO_FRIENDS && !trade::bound_by_tribute(world, us, tribe.id))
    };
    let mut marks: Vec<(usize, SimId)> = Vec::new();
    for t in (0..world.tribes.len()).filter(|&t| prey(t)) {
        let open = |&x: &SimId| {
            let s = world.sim(x);
            s.alive && s.is_adult() && s.age < TOO_OLD && s.camp != NO_CAMP && s.bond.is_none() && s.carrying.is_none() && world.tribes[t].chief != Some(x) && camp::distance(world, from, s.camp) <= REACH
        };
        marks.extend(world.tribes[t].members.iter().copied().filter(open).map(|x| (t, x)));
    }
    if marks.is_empty() {
        return;
    }
    world.stats.slavers.hunts += 1;
    let (t, first) = marks[maths::pick(&mut world.vice_rng, marks.len())];
    let (them, at) = (world.tribes[t].id, world.sim(first).camp);
    world.shift_relation(us, them, -SOURED);
    let seen = crime::SEEN_BASE + crime::SEEN_COHESION * world.tribes[t].cohesion + 0.3 * world.land.watch[at];
    if world.vice_rng.gen_bool(seen.clamp(0.0, 1.0) as f64) {
        if world.vice_rng.gen_bool(CUT_DOWN) {
            let man = party[maths::pick(&mut world.vice_rng, party.len())];
            let guard = world.tribes[t].members.iter().copied().filter(|&m| fit(world, m)).min_by_key(|&m| (camp::steps_to(world, m, at), m));
            world.stats.slavers.lost += 1;
            world.kill_by(man, DeathCause::Raid, guard, Some(format!("when they came hunting for slaves among the {}", people(them))));
        }
        return;
    }
    // Whoever was at the same camp goes with them.
    let mut there: Vec<SimId> = marks.iter().filter(|m| m.0 == t && m.1 != first && world.sim(m.1).camp == at).map(|m| m.1).collect();
    let mut caught = vec![first];
    let most_caught = crate::unfree::slaver_caught(world, MOST_CAUGHT);
    while caught.len() < most_caught.min(party.len() / 2) && !there.is_empty() {
        caught.push(there.swap_remove(maths::pick(&mut world.vice_rng, there.len())));
    }
    for &id in &caught {
        for k in social::kin_of(world, id).into_iter().filter(|k| !caught.contains(k)) {
            let hurt = OUTRAGE * social::kin_bias(world.sim(k));
            violence::resent(world, k, master, hurt, Cause::Carried(id));
        }
        bondage::capture(world, t, a, id, master);
    }
    world.stats.slavers.caught += caught.len() as u32;
    let who = if let [one] = caught[..] { person(one) } else { format!("{} people", caught.len()) };
    world.chronicle(ChronicleKind::War, 1, them, format!("Slavers under {} of the {} carried off {who} of the {}", person(master), people(us), people(them)));
}

/// They sell those they have, to whoever pays best in reach, but never back to
/// their own people.
fn sell(world: &mut World, g: usize, a: usize) {
    let master = world.guilds[g].master;
    for id in stock(world, master) {
        if !world.vice_rng.gen_bool(crate::unfree::slaver_sells(world, SELLS)) {
            continue;
        }
        let usual = bondage::going_rate(world, id);
        let home = world.sim(id).captured_from.map(|x| x.1);
        let mut best: Option<((bool, f32), usize, SimId)> = None;
        let mut reach = partners(world, a);
        for b in reach.clone() {
            reach.extend(partners(world, b));
        }
        reach.sort_unstable();
        reach.dedup();
        for b in reach.into_iter().filter(|&b| Some(world.tribes[b].id) != home) {
            for &m in world.tribes[b].members.iter().filter(|&&m| m != master) {
                let house = vice::of_age(world.sim(id)) && vice::keeps_brothel(world, m);
                let price = usual * if house { HOUSE_PRICE } else { MARKUP };
                let kin = |s: &Sim| bondage::family(world, id, s.id);
                if world.sim(m).alive && bondage::could_buy(world, m, price) && !deals(world, m) && !kin(world.sim(m)) && (house || tolerated(world, &world.tribes[b])) {
                    let score = (house, crime::wealth(world, m));
                    if best.as_ref().is_none_or(|(x, ..)| score > *x) {
                        best = Some((score, b, m));
                    }
                }
            }
        }
        let Some(((house, _), b, buyer)) = best else { continue };
        let price = usual * if house { HOUSE_PRICE } else { MARKUP };
        if !bondage::agrees(world, buyer, master, price) {
            continue;
        }
        let (_, coin) = bondage::settle_price(world, buyer, master, price);
        // What came in coin is the guild's, and whoever holds the food keeps it, and anything else they took.
        let coin = money::in_coins(world, coin);
        world.sim_mut(master).coin -= coin;
        world.guilds[g].coffer += coin;
        bondage::pass_to(world, id, a, b, buyer);
        let share = DIVIDEND * coin / world.guilds[g].members.len().max(1) as f32;
        for m in world.guilds[g].members.clone() {
            world.guilds[g].coffer -= share;
            world.sim_mut(m).coin += share;
        }
        let guild = &mut world.guilds[g];
        guild.deals += 1;
        guild.profit += price;
        let tally = &mut world.stats.slavers;
        tally.sold += 1;
        tally.to_taverns += house as u32;
        tally.sales += price;
        if house {
            let text = format!("{}, a slaver, sold {} to {}, who kept a tavern", person(master), person(id), person(buyer));
            world.chronicle(ChronicleKind::Blood, 1, world.tribes[b].id, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::vice::{House, Trade};

    /// Two tribes of ten who hold with slavery, four steps apart. The first of tribe 0
    /// is master of a guild of five with this much coin, and has nobody to sell.
    fn world(seed: u64, coin: f32) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = guilds::tests::world(10);
        w.cfg.disease = false;
        w.vice_rng = rand::SeedableRng::seed_from_u64(seed);
        for t in &mut w.tribes {
            t.cohesion = 0.0;
            for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
                t.customs[c] = 0.9;
            }
        }
        for &id in a.iter().chain(&b) {
            let s = w.sim_mut(id);
            (s.mother, s.father, s.children, s.carrying, s.sits_out) = (None, None, Vec::new(), None, false);
            s.sex = crate::sim::Sex::Male;
        }
        w.activate(0);
        let g = guilds::form(&mut w, GuildKind::Slaver, a[0], &a[1..5]);
        w.activate(0);
        w.guilds[g].coffer = coin;
        assert!(g == 0 && deals(&w, a[0]) && lawful(&w, &w.tribes[0]));
        (w, a, b)
    }

    fn bound_to(w: &World, holder: SimId) -> usize {
        bondage::held_by(w, holder).count()
    }

    #[test]
    fn they_hunt_people_who_are_no_friends_of_theirs() {
        let mut caught = 0;
        for seed in 0..100 {
            let (mut w, a, b) = world(seed, 5.0);
            for _ in 0..20 {
                hunt(&mut w, 0, 0);
            }
            let t = w.stats.slavers.clone();
            caught += t.caught;
            assert_eq!(bound_to(&w, a[0]), t.caught as usize);
            assert!(b.iter().all(|&x| w.sim(x).bond.is_none() || w.tribes[0].members.contains(&x)));
            assert!(a.iter().all(|&x| w.sim(x).bond.is_none()), "not their own");
        }
        assert!(caught > 20, "{caught}");
        // Friends are left alone.
        let (mut w, a, _) = world(1, 5.0);
        let (us, them) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(us, them, 1.0);
        (0..200).for_each(|_| hunt(&mut w, 0, 0));
        assert!(w.stats.slavers.hunts == 0 && bound_to(&w, a[0]) == 0);
    }

    #[test]
    fn they_buy_from_owners_in_need_and_sell_dearer() {
        let (mut w, a, b) = world(3, 20.0);
        let (slave, owner, rich) = (b[0], a[6], a[7]);
        bondage::capture(&mut w, 1, 0, slave, owner);
        w.sim_mut(slave).tribe = w.tribes[0].id;
        w.sim_mut(owner).starvation = 0.5;
        (0..50).for_each(|_| buy(&mut w, 0, 0));
        assert_eq!((w.sim(slave).bond.map(|b| b.holder), w.stats.slavers.bought), (Some(a[0]), 1));
        let cost = 20.0 - w.guilds[0].coffer;
        assert!(cost > 0.0 && (w.sim(owner).coin - cost).abs() < 1e-4);
        w.sim_mut(owner).starvation = 0.0;
        // Among their own people somebody richer would pay for them, only to set them free.
        w.sim_mut(b[1]).store = 90.0;
        w.sim_mut(rich).store = 40.0;
        (0..50).for_each(|_| sell(&mut w, 0, 0));
        assert_eq!(w.sim(slave).bond.map(|b| b.holder), Some(rich));
        assert!(w.stats.slavers.sold == 1 && w.stats.slavers.sales > cost);
    }

    #[test]
    fn innkeepers_pay_more() {
        let coins = crate::tech::with(&[crate::tech::Tech::Coinage]);
        let (mut w, a, b) = world(4, 5.0);
        let (slave, keeper, rich) = (b[0], a[6], a[7]);
        bondage::capture(&mut w, 1, 0, slave, a[0]);
        (w.sim_mut(keeper).store, w.sim_mut(rich).store) = (30.0, 60.0);
        w.sim_mut(a[5]).knows |= coins;
        w.sim_mut(slave).age = 25 * 12;
        w.houses.push(House { trade: Trade::Tavern, keeper, tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        (0..50).for_each(|_| sell(&mut w, 0, 0));
        assert!(w.sim(slave).bond.map(|b| b.holder) == Some(keeper) && w.stats.slavers.to_taverns == 1);
        // Where they don't know what a coin is, a tavern only sells beer.
        let (mut w, a, b) = world(4, 5.0);
        bondage::capture(&mut w, 1, 0, b[0], a[0]);
        (w.sim_mut(a[6]).store, w.sim_mut(b[0]).age) = (30.0, 25 * 12);
        a.iter().for_each(|&x| w.sim_mut(x).knows = 0);
        w.houses.push(House { trade: Trade::Tavern, keeper: a[6], tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        (0..50).for_each(|_| sell(&mut w, 0, 0));
        assert_eq!(w.stats.slavers.to_taverns, 0);
        // And nobody under age goes to one.
        let (mut w, a, b) = world(4, 5.0);
        bondage::capture(&mut w, 1, 0, b[0], a[0]);
        (w.sim_mut(a[6]).store, w.sim_mut(b[0]).age) = (30.0, 17 * 12);
        w.sim_mut(a[5]).knows |= coins;
        w.houses.push(House { trade: Trade::Tavern, keeper: a[6], tribe: w.tribes[0].id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        (0..50).for_each(|_| sell(&mut w, 0, 0));
        assert_eq!(w.stats.slavers.to_taverns, 0);
    }

    #[test]
    fn a_people_that_turns_against_slavery_drives_them_out() {
        let (mut w, _, _) = world(5, 20.0);
        for c in [culture::HARSHNESS, culture::HEREDITARY, culture::HIERARCHY, culture::FEROCITY] {
            w.tribes[0].customs[c] = 0.05;
        }
        month(&mut w);
        assert!(w.guilds[0].ended.is_some() && w.stats.slavers.outlawed == 1);
    }
}
