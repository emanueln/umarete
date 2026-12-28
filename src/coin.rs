//! What people would rather have, and what becomes of it when they die.
//!
//! **Estates.** Whoever the dead owed is paid first, out of their purse and then their store:
//! the taverns where they had a tab, the merchant houses and neighbours that lent to them and
//! whoever feeds them. What is left goes to their spouse and children, or else to the nearest kin there are,
//! those at home before those abroad: parents, brothers and sisters, grandchildren,
//! grandparents, nephews and nieces, uncles and aunts. Without any it goes to whoever steps
//! into their place, to the chief, or to the eldest of those still there. Coin goes into the
//! ground only with the last of a people.
//!
//! **Coin first.** Food rots and has to be carried, and coin doesn't. So sellers would rather
//! have coin, unless they are hungry themselves, and everyone at a camp who has some puts in
//! for what it buys. Chiefs take tribute and tolls in coin as far as those who pay have it.
//! The hungry buy bread with what is in their purse, or their parents'. Craft guilds and
//! orders share out what their chests hold beyond what they need, and masters get most.
//!
//! **What a coin is worth.** The fewer coins there are for each head at a market, the more one of
//! them buys there, and so the less everything goes for. Merchants buy where that is little and sell
//! where it is much, and so bring coins to those who have few and goods to those who have many.
//!
//! No rolls are made here. `--no-estates`, `--no-coin-first` and `--no-dear-coin` leave things as
//! they were.

use crate::banking::{self, Holder, Marks};
use crate::camp;
use crate::food;
use crate::guilds::{self, GuildKind};
use crate::interest;
use crate::marriage;
use crate::money;
use crate::pricefix;
use crate::sim::SimId;
use crate::tabs;
use crate::trade;
use crate::world::World;
use crate::worth;
use crate::writing;
use std::collections::BTreeMap;

/// Hunger of those who have something to sell from which they want food for it, whatever
/// else there is: their own, and that of their camp.
pub(crate) const WANTS_FOOD: f32 = 0.2;
/// Share of their coin that anyone gives a chief at once, and months of food for all who eat
/// from their store below which a chief would rather have food.
const PARTS_WITH: f32 = 0.5;
const CHIEF_KEEPS: f32 = 1.0;
/// Hunger from which people buy bread, and months of their own food that nobody sells.
pub(crate) const BUYS_BREAD: f32 = 0.1;
pub(crate) const NOT_FOR_SALE: f32 = 2.0;
/// Coin for each of its people that a guild keeps in its chest, the share of the rest that
/// it gives out in a month, and how many parts of it the master has.
const CHEST: f32 = 0.3;
const GIVES_OUT: f32 = 0.3;
const MASTERS_PARTS: f32 = 3.0;
/// The same for a merchant house, which needs most of what it has to buy with.
const STOCK: f32 = 8.0;
const PAYS_OUT: f32 = 0.1;
/// Coin an employer has to have to give their people some, and how much each gets a month.
pub(crate) const PAYS_FROM: f32 = 1.0;
pub(crate) const PAYS: f32 = 0.15;

/// Coin for each grown head at a market with which one is worth a month of food, what is added
/// so that the first few coins aren't priceless, and the least and most one is ever worth.
const ENOUGH: f32 = 0.3;
const A_FEW: f32 = 0.02;
const LEAST_WORTH: f32 = 0.5;
const MOST_WORTH: f32 = 4.0;

/// What came of it, over a run, in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// What the dead still owed that was paid out of what they left, and coin that went to
    /// kin who weren't their spouse or children, to their chief, and to whoever was there.
    pub debts_paid: f32,
    pub to_kin: f32,
    pub to_chiefs: f32,
    pub to_others: f32,
    /// Tribute and tolls that chiefs had in coin instead of food.
    pub tribute: f32,
    pub tolls: f32,
    /// Bread bought by the hungry, and coin that guilds shared out.
    pub bread: f32,
    pub shared_out: f32,
}

pub(crate) fn estates(world: &World) -> bool {
    world.cfg.estates && guilds::on(world)
}

pub(crate) fn first(world: &World) -> bool {
    world.cfg.coin_first && guilds::on(world)
}

// ---- What the dead leave ----

/// Everyone the dead owed has what there is, before anyone inherits.
pub(crate) fn pay_off(world: &mut World, dead: SimId) {
    if world.cfg.household_stores && let Some(loans) = world.food_loans.remove(&dead) {
        for (lender, owed) in loans {
            let mut due = owed;
            if world.sim(lender).alive && world.sim(lender).tribe == world.sim(dead).tribe && camp::same(world, dead, lender) {
                let food = due.min(world.sim(dead).store.max(0.0));
                world.holdings_mut(dead).store -= food;
                crate::household::put(world, lender, food);
                due -= food;
                if estates(world) {
                    due -= guilds::settle(world, dead, lender, due);
                    world.stats.coin.debts_paid += owed - due;
                }
            }
            world.stats.defaulted += due;
        }
    }
    if !estates(world) {
        return;
    }
    let before = world.stats.coin.debts_paid;
    let paid = tabs::from_estate(world, dead) + guilds::from_estate(world, dead) + interest::from_estate(world, dead);
    world.stats.coin.debts_paid = before + paid;
    let to = camp::leader_of(world, dead);
    let owed = world.sim(dead).debt;
    if owed <= 0.0 || to == dead || !world.sim(to).alive {
        return;
    }
    let coin = guilds::settle(world, dead, to, owed);
    let s = world.sim_mut(dead);
    let food = (owed - coin).min(s.store).max(0.0);
    s.store -= food;
    s.debt = (owed - coin - food).max(0.0);
    crate::household::put(world, to, food);
    world.stats.coin.debts_paid += coin + food;
}

/// The nearest living kin of the dead, all of the same degree. Those of their own people
/// come before any others.
pub(crate) fn next_of_kin(world: &World, dead: SimId) -> Vec<SimId> {
    let of = |ids: &[SimId], next: &dyn Fn(SimId) -> Vec<SimId>| -> Vec<SimId> { ids.iter().flat_map(|&x| next(x)).collect() };
    let parents = |x: SimId| world.sim(x).mother.into_iter().chain(world.sim(x).father).collect::<Vec<_>>();
    let children = |x: SimId| world.sim(x).children.to_vec();
    let own: Vec<SimId> = marriage::mates(world.sim(dead)).chain(children(dead)).collect();
    let above = parents(dead);
    let siblings = of(&above, &children);
    let grandparents = of(&above, &parents);
    let degrees = [own, above, siblings.clone(), of(&children(dead), &children), grandparents.clone(), of(&siblings, &children), of(&grandparents, &children)];
    let home = world.sim(dead).tribe;
    for here in [true, false] {
        for degree in &degrees {
            let mut kin: Vec<SimId> = Vec::new();
            for &k in degree {
                let s = world.sim(k);
                if k != dead && s.alive && !s.is_bound(world.month) && (s.tribe == home || !here) && !kin.contains(&k) {
                    kin.push(k);
                }
            }
            if !kin.is_empty() {
                return kin;
            }
        }
    }
    Vec::new()
}

/// The coin of someone of the active tribe goes to their next of kin. Their `heir` has half
/// if they are one of them, and the others share the rest.
pub(crate) fn inherit(world: &mut World, dead: SimId, heir: Option<SimId>, coin: f32, mut marks: Marks) {
    let kin = next_of_kin(world, dead);
    if kin.is_empty() {
        let lives = |&x: &SimId| x != dead && world.sim(x).alive;
        let chief = world.tribe.chief.filter(lives);
        let eldest = || world.tribe.members.iter().copied().filter(lives).max_by_key(|&m| (world.sim(m).age, std::cmp::Reverse(m)));
        let Some(to) = heir.filter(lives).or(chief).or_else(eldest) else {
            banking::discard(world, marks);
            world.stats.guilds.coin_buried += coin;
            return;
        };
        banking::put(world, Holder::Person(to), marks);
        world.holdings_mut(to).coin += coin;
        *if chief == Some(to) { &mut world.stats.coin.to_chiefs } else { &mut world.stats.coin.to_others } += coin;
        return;
    }
    let d = world.sim(dead);
    if !marriage::mates(d).chain(d.children.iter().copied()).any(|k| k == kin[0]) {
        world.stats.coin.to_kin += coin;
    }
    let heir = heir.filter(|h| kin.contains(h) && kin.len() > 1);
    let share = if heir.is_some() { 0.5 * coin / (kin.len() - 1) as f32 } else { coin / kin.len() as f32 };
    let last = heir.unwrap_or(kin[0]);
    let mut left = coin;
    for &k in kin.iter().filter(|&&k| k != last) {
        banking::put(world, Holder::Person(k), marks.share(share / left.max(f32::MIN_POSITIVE)));
        world.holdings_mut(k).coin += share;
        left -= share;
    }
    banking::put(world, Holder::Person(last), marks);
    world.holdings_mut(last).coin += left;
}

// ---- What a coin is worth ----

pub(crate) fn dear(world: &World) -> bool {
    world.cfg.dear_coin && guilds::on(world)
}

/// What a coin buys among some people next to the usual, by how many they have between them.
/// What lies in the chests of guilds doesn't count: nobody sees it.
pub(crate) fn worth(world: &World, there: impl Iterator<Item = SimId>) -> f32 {
    if !dear(world) {
        return 1.0;
    }
    let (mut coin, mut heads) = (0.0, 0);
    for s in there.map(|id| world.sim(id)).filter(|s| s.alive) {
        coin += s.coin;
        heads += s.is_adult() as u32;
    }
    (ENOUGH / (coin / heads.max(1) as f32 + A_FEW)).sqrt().clamp(LEAST_WORTH, MOST_WORTH)
}

/// The same with no limit to it (see `worth`). Nothing where they have so few between them that nobody goes shopping with them:
/// then they go by what one was worth last.
pub(crate) fn worth_there(world: &World, there: impl Iterator<Item = SimId>) -> Option<f32> {
    let (mut coin, mut heads) = (0.0, 0);
    for s in there.map(|id| world.sim(id)).filter(|s| s.alive) {
        coin += s.coin;
        heads += s.is_adult() as u32;
    }
    (dear(world) && coin >= trade::SMALL_CHANGE).then(|| (ENOUGH * heads.max(1) as f32 / coin).sqrt())
}

/// What a month of food costs someone who pays for it in coin at a door or a gate and not at a
/// market: a coin, unless coins are worth more or less there.
pub(crate) fn at_the_door(world: &World, id: SimId) -> f32 {
    if dear(world) { price(world, id) } else { 1.0 }
}

// ---- What people take ----

/// What a month of food goes for where someone lives.
pub(crate) fn price(world: &World, id: SimId) -> f32 {
    if worth::on(world) {
        let (grain, coin) = worth::going(world, id);
        return grain / coin;
    }
    trade::going(world, world.sim(id).camp).grain.max(0.1)
}

/// A chief takes what someone owes them in food in coin instead, as far as the other has it,
/// unless there is little to eat in the chief's own store. Returns how much food that was.
pub(crate) fn instead(world: &mut World, from: SimId, chief: SimId, food: f32) -> f32 {
    if food <= 0.0 || guilds::purse_or_coin(world, from) <= 0.0 || !first(world) {
        return 0.0;
    }
    let c = world.sim(chief);
    if worth::on(world) {
        // Whatever is worth more to them: the food, or the coin that buys as much here.
        if c.starvation > 0.0 || worth::wants_food(world, &worth::table(world, chief), chief) {
            return 0.0;
        }
    } else if c.starvation > 0.0 || world.sim(crate::household::owner(world, chief)).store < CHIEF_KEEPS * writing::need_of_all(world, chief) {
        return 0.0;
    }
    let price = price(world, chief);
    let coin = guilds::settle(world, from, chief, (food * price).min(PARTS_WITH * guilds::purse_or_coin(world, from)));
    world.stats.coin.tribute += money::in_coins(world, coin) / price;
    coin / price
}

/// Everyone grown in a camp who has some puts in for a price in coin, each by how much they have.
pub(crate) fn chip_in(world: &mut World, there: &[SimId], sum: f32) -> Marks {
    let purses: Vec<(SimId, f32)> = trade::moneyed(world, there).map(|s| (s.id, s.coin)).collect();
    let all: f32 = purses.iter().map(|p| p.1).sum();
    let mut marks = Marks::default();
    if all <= 0.0 {
        return marks;
    }
    let part = (sum / all).min(1.0);
    for (id, coin) in purses {
        marks.add(banking::take(world, Holder::Person(id), coin * part, None));
        world.holdings_mut(id).coin = (coin * (1.0 - part)).max(0.0);
    }
    world.stats.guilds.coin_traded += sum.min(all);
    marks
}

// ---- A month at home ----

/// What `seller` asks of the hungry `buyer` for `wants` months of food, if they sell at all.
pub(crate) fn asking(world: &World, seller: SimId, buyer: SimId, wants: f32) -> Option<f32> {
    let mut price = price(world, seller);
    if worth::on(world) {
        // Nobody sells what is worth more to them than it fetches, but the hungry give more than others do for it, up to what
        // it is worth to them and to what a chief allows.
        let asks = worth::parts(world, seller, wants);
        if asks > price {
            if asks > pricefix::legal(world, world.sim(seller).camp, worth::parts(world, buyer, 0.0)) {
                return None;
            }
            price = asks;
        }
    }
    Some(price)
}

/// The hungry of the active tribe buy bread with what coin they have, or their parents do
/// for them, from whoever has most put by at their camp.
pub(crate) fn bread(world: &mut World) {
    if !first(world) {
        return;
    }
    if pricefix::capped_tribe(world, world.tribe.id) {
        return pricefix::bread(world);
    }
    let mut sellers: BTreeMap<usize, SimId> = BTreeMap::new();
    let hungry = |s: &crate::sim::Sim| s.alive && s.starvation > BUYS_BREAD && s.bond.is_none();
    if !world.tribe.members.iter().any(|&m| hungry(world.sim(m))) {
        return;
    }
    for &m in &world.tribe.members {
        let s = world.sim(m);
        if s.alive && s.store > 0.0 && sellers.get(&s.camp).is_none_or(|&x| s.store > world.sim(x).store) {
            sellers.insert(s.camp, m);
        }
    }
    for id in world.tribe.members.clone() {
        if !hungry(world.sim(id)) {
            continue;
        }
        let s = world.sim(id);
        let Some(&seller) = sellers.get(&s.camp) else { continue };
        let parents = if s.is_adult() { [None, None] } else { [s.mother, s.father] };
        let home = s.tribe;
        for payer in std::iter::once(id).chain(parents.into_iter().flatten()) {
            let p = world.sim(payer);
            let wants = world.sim(id).starvation;
            if payer == seller || !p.alive || p.tribe != home || guilds::purse_or_coin(world, payer) <= 0.0 || wants <= 0.0 {
                continue;
            }
            let spare = world.sim(seller).store - NOT_FOR_SALE * food::need(world, seller);
            let Some(price) = asking(world, seller, id, wants) else { continue };
            let food = wants.min(guilds::purse_or_coin(world, payer) / price).min(spare).max(0.0);
            let paid = guilds::settle(world, payer, seller, food * price) / price;
            world.holdings_mut(seller).store -= paid;
            world.holdings_mut(id).starvation -= paid;
            world.stats.coin.bread += paid;
        }
    }
}

/// A guild, an order or a house gives its people some of what it doesn't need.
pub(crate) fn share_out(world: &mut World, g: usize) {
    if !first(world) {
        return;
    }
    let guild = &world.guilds[g];
    let (keeps, gives) = match guild.kind {
        GuildKind::Craft | GuildKind::Scribal => (CHEST, GIVES_OUT),
        GuildKind::Merchant => (STOCK, PAYS_OUT),
        GuildKind::Slaver => return,
    };
    let extra = gives * (guild.coffer - keeps * guild.members.len() as f32);
    let (master, members) = (guild.master, guild.members.clone());
    if extra <= 0.0 || members.is_empty() {
        return;
    }
    let parts = |m: SimId| if m == master { MASTERS_PARTS } else { 1.0 };
    let all: f32 = members.iter().map(|&m| parts(m)).sum();
    world.guilds[g].coffer -= extra;
    let mut marks = banking::take(world, Holder::House(g), extra, None);
    let mut left = all;
    for &m in &members {
        banking::put(world, Holder::Person(m), marks.share(parts(m) / left));
        left -= parts(m);
        world.holdings_mut(m).coin += extra * parts(m) / all;
    }
    world.stats.guilds.coin_traded += extra;
    world.stats.coin.shared_out += extra;
}

/// A purse is kept in the old units, about a month's food apiece. Count out
/// the small coins only when telling the sum, before rounding it for the page.
impl World {
    pub(crate) fn coins(&self, amount: impl Into<f64>) -> f64 {
        amount.into() * if self.cfg.small_change { 100.0 } else { 1.0 }
    }
}

/// Runs in a report share one configuration.
pub(crate) fn reported(worlds: &[World], amount: impl Into<f64>) -> f64 {
    let amount = amount.into();
    worlds.first().map_or(amount, |world| world.coins(amount))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bandits::Load;
    use crate::sim::DeathCause;
    use crate::tech::{self, Tech};
    use crate::tolls;
    use crate::trade::Cargo;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3 * a.abs().max(1.0)
    }

    /// Two peoples who know coins, the first of them active, with both switches on.
    fn world(n: u32) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = guilds::tests::world(n);
        (w.cfg.estates, w.cfg.coin_first) = (true, true);
        for &id in a.iter().chain(&b) {
            w.sim_mut(id).knows |= tech::with(&[Tech::Coinage]);
        }
        w.activate(0);
        (w, a, b)
    }

    #[test]
    fn small_change_counts_the_same_purse_in_hundredths() {
        let (mut w, a, _) = world(4);
        w.sim_mut(a[0]).coin = 4.125;
        let before = w.fingerprint();
        w.cfg.small_change = true;
        assert_eq!(w.coins(w.sim(a[0]).coin), 412.5);
        assert_eq!(w.coins(4.0), 400.0);
        w.cfg.small_change = false;
        assert_eq!(w.coins(w.sim(a[0]).coin), 4.125);
        assert_eq!(w.fingerprint(), before);
    }

    fn has(w: &World, ids: &[SimId]) -> Vec<f32> {
        ids.iter().map(|&id| w.sim(id).coin).collect()
    }

    /// `child` is one of the couple's.
    fn born(w: &mut World, child: SimId, mother: SimId, father: SimId) {
        (w.sim_mut(child).mother, w.sim_mut(child).father) = (Some(mother), Some(father));
        for p in [mother, father] {
            w.sim_mut(p).children.push(child);
        }
    }

    #[test]
    fn an_orphans_coin_goes_to_their_brothers_and_sisters_and_not_into_the_ground() {
        let (mut w, a, b) = world(10);
        for &c in &[a[2], a[3], a[4], b[4]] {
            born(&mut w, c, a[0], a[1]);
        }
        w.sim_mut(a[2]).coin = 6.0;
        for x in [a[0], a[1], a[2]] {
            w.sim_mut(x).alive = false;
        }
        guilds::bequeath(&mut w, a[2], None);
        assert_eq!(has(&w, &[a[2], a[3], a[4], b[4]]), [0.0, 3.0, 3.0, 0.0], "those at home come first");
        assert_eq!((w.stats.guilds.coin_buried, w.stats.coin.to_kin), (0.0, 6.0));
        // Then those abroad, before any chief.
        for x in [a[3], a[4]] {
            w.sim_mut(x).alive = false;
        }
        w.tribe.chief = Some(a[5]);
        guilds::bequeath(&mut w, a[3], None);
        assert_eq!(has(&w, &[a[3], a[5], b[4]]), [0.0, 0.0, 3.0]);
    }

    #[test]
    fn a_parent_comes_before_brothers_and_spouses_and_children_before_all() {
        let (mut w, a, _) = world(12);
        born(&mut w, a[2], a[0], a[1]);
        born(&mut w, a[3], a[0], a[1]);
        assert_eq!(next_of_kin(&w, a[2]), [a[0], a[1]]);
        born(&mut w, a[4], a[5], a[2]);
        w.sim_mut(a[2]).partner = Some(a[5]);
        assert_eq!(next_of_kin(&w, a[2]), [a[5], a[4]]);
        for x in [a[0], a[1], a[2], a[5]] {
            w.sim_mut(x).alive = false;
        }
        assert_eq!(next_of_kin(&w, a[4]), [a[3]], "an uncle");
        assert!(next_of_kin(&w, a[7]).is_empty());
    }

    #[test]
    fn without_kin_it_goes_to_the_chief_or_the_eldest_and_is_buried_only_with_the_last_of_them() {
        let (mut w, a, _) = world(6);
        w.sim_mut(a[0]).alive = false;
        for (chief, to) in [(Some(a[1]), 1), (None, 2)] {
            w.tribe.chief = chief;
            w.sim_mut(a[2]).age = 700;
            w.sim_mut(a[0]).coin = 2.0;
            guilds::bequeath(&mut w, a[0], None);
            assert_eq!(w.sim(a[to]).coin, 2.0);
        }
        assert_eq!((w.stats.coin.to_chiefs, w.stats.coin.to_others), (2.0, 2.0));
        for &x in &a {
            w.sim_mut(x).alive = false;
        }
        guilds::bequeath(&mut w, a[2], None);
        assert_eq!(w.stats.guilds.coin_buried, 2.0);
    }

    #[test]
    fn whoever_the_dead_owed_is_paid_before_anyone_inherits() {
        let (mut w, a, _) = world(8);
        born(&mut w, a[1], a[0], a[2]);
        let g = guilds::form(&mut w, GuildKind::Merchant, a[3], &[a[4]]);
        w.guilds[g].loans.push(guilds::Loan { debtor: a[0], owed: 3.0, since: 0 });
        (w.sim_mut(a[0]).coin, w.sim_mut(a[0]).store) = (4.0, 1.0);
        (w.sim_mut(a[0]).patron, w.sim_mut(a[0]).debt) = (Some(a[5]), 1.5);
        w.kill(a[0], DeathCause::OldAge);
        pay_off(&mut w, a[0]);
        assert!(close(w.guilds[g].coffer, 3.0) && w.guilds[g].loans.is_empty());
        assert!(close(w.stats.coin.debts_paid, 4.5) && w.sim(a[0]).debt == 0.0);
        assert!(close(w.sim(a[5]).coin + w.sim(a[5]).store, 1.5));
        guilds::bequeath(&mut w, a[0], None);
        assert!(w.sim(a[0]).coin == 0.0 && w.stats.guilds.coin_buried == 0.0);
    }

    #[test]
    fn a_chief_with_enough_to_eat_would_rather_have_coin() {
        let (mut w, a, _) = world(6);
        w.sim_mut(a[1]).coin = 4.0;
        assert_eq!(instead(&mut w, a[1], a[0], 1.0), 0.0, "there is nothing to eat at the chief's");
        w.sim_mut(a[0]).store = 50.0;
        assert!(close(instead(&mut w, a[1], a[0], 1.0), 1.0));
        assert_eq!(has(&w, &a[..2]), [1.0, 3.0]);
        assert!(close(instead(&mut w, a[1], a[0], 9.0), 1.5), "nobody gives more than half of what they have");
        w.cfg.coin_first = false;
        assert_eq!(instead(&mut w, a[1], a[0], 1.0), 0.0);
    }

    #[test]
    fn an_overlord_counts_who_eats_from_their_store_before_taking_coin_for_tribute() {
        let (mut w, a, b) = world(6);
        // Tribute is paid while no tribe is active.
        w.activate(0);
        w.sim_mut(b[0]).coin = 4.0;
        w.sim_mut(a[0]).store = 1.5 * CHIEF_KEEPS * writing::need_of_all(&w, a[0]);
        assert!(close(instead(&mut w, b[0], a[0], 1.0), 1.0));
        for &id in &a[1..] {
            w.sim_mut(id).patron = Some(a[0]);
        }
        assert_eq!(instead(&mut w, b[0], a[0], 1.0), 0.0, "there are others to feed now");
    }

    #[test]
    fn tolls_are_paid_in_coin_as_far_as_there_is_any() {
        let (mut w, a, b) = world(10);
        (w.cfg.tolls, w.cfg.crime) = (true, false);
        let (us, them) = (w.tribes[0].id, w.tribes[1].id);
        for c in 2..5 {
            (w.land.owner[c], w.land.road[c]) = (them, 0.5);
        }
        w.tribes[1].cells = vec![2, 3, 4];
        (w.tribes[1].chief, w.tribes[1].chiefdom) = (Some(b[0]), true);
        w.sim_mut(b[0]).traits.set(crate::genes::Trait::Generosity, 0.0);
        let path = [1, 2, 3, 4, 5];
        let share = tolls::expected(&w, &path, us, Cargo::Barter);
        assert!(share > 0.0);
        let load = Load { food: 10.0, goods: 0.0, coin: 0.0, house: None, fine: false };
        w.sim_mut(a[0]).coin = 5.0;
        assert_eq!(tolls::pass(&mut w, &path, us, &a[..2], load, Cargo::Barter), (1.0, 1.0));
        assert!(close(w.sim(b[0]).coin, 10.0 * share) && close(w.sim(a[0]).coin, 5.0 - 10.0 * share));
        w.sim_mut(a[0]).coin = 0.0;
        let (kept, _) = tolls::pass(&mut w, &path, us, &a[..2], load, Cargo::Barter);
        assert!(close(kept, 1.0 - share) && close(w.sim(b[0]).store, 10.0 * share), "food will do where there is none");
    }

    #[test]
    fn the_hungry_buy_bread_and_parents_buy_it_for_their_children() {
        let (mut w, a, _) = world(8);
        born(&mut w, a[1], a[2], a[3]);
        w.sim_mut(a[1]).age = 60;
        w.sim_mut(a[0]).store = 40.0;
        (w.sim_mut(a[1]).starvation, w.sim_mut(a[4]).starvation, w.sim_mut(a[5]).starvation) = (0.4, 0.4, 0.4);
        (w.sim_mut(a[2]).coin, w.sim_mut(a[4]).coin) = (3.0, 0.1);
        bread(&mut w);
        assert!(close(w.sim(a[1]).starvation, 0.0) && w.sim(a[4]).starvation < 0.4 && w.sim(a[5]).starvation == 0.4);
        let coin: f32 = has(&w, &a).iter().sum();
        assert!(close(coin, 3.1) && w.sim(a[0]).coin > 0.1 && w.sim(a[4]).coin == 0.0);
        assert!(close(40.0 - w.sim(a[0]).store, w.stats.coin.bread));
    }

    #[test]
    fn the_hungry_get_bread_from_a_neighbour_who_would_keep_it_at_what_grain_goes_for() {
        let bought = |store: f32, free: bool, cap: Option<f32>| {
            let (mut w, a, _) = world(8);
            (w.cfg.trade, w.cfg.free_prices, w.cfg.price_fixing) = (true, free, true);
            for &id in &a {
                w.sim_mut(id).store = 0.0;
            }
            (w.sim_mut(a[0]).store, w.sim_mut(a[4]).starvation, w.sim_mut(a[4]).coin) = (store, 0.4, 3.0);
            let cell = w.sim(a[0]).camp;
            w.prices.insert(cell, trade::Prices { grain: 0.3, ..trade::Prices::USUAL });
            if let Some(cap) = cap {
                // Another people's chief says what grain may cost here.
                w.land.owner[cell] = w.tribes[1].id;
                w.price_caps.insert(w.tribes[1].id, pricefix::Decree { by: a[0], cap, ..pricefix::tests::decree() });
            }
            bread(&mut w);
            (0.4 - w.sim(a[4]).starvation, 3.0 - w.sim(a[4]).coin)
        };
        let (some, full) = (bought(5.0, true, None), bought(200.0, true, None));
        assert!(close(some.0, 0.4) && some.1 / some.0 > 0.6, "they pay what it is worth to who has it: {some:?}");
        assert!(close(full.0, 0.4) && close(full.1, 0.12), "or what it goes for, if that is more: {full:?}");
        assert_eq!(bought(1.0, true, None).0, 0.0, "nobody sells what they need themselves");
        assert!(close(bought(5.0, false, None).1, 0.12));
        assert_eq!(bought(5.0, true, Some(0.4)).0, 0.0, "not above what a chief allows");
    }

    #[test]
    fn a_coin_buys_more_where_there_are_few() {
        let (mut w, a, _) = world(10);
        let of = |w: &World| worth(w, a.iter().copied());
        assert_eq!(of(&w), 1.0, "unless it is switched on");
        w.cfg.dear_coin = true;
        let mut last = f32::INFINITY;
        for each in [0.0, 0.02, 0.1, 0.28, 1.0, 50.0] {
            for &id in &a {
                w.sim_mut(id).coin = each;
            }
            let now = of(&w);
            assert!(now < last && (LEAST_WORTH..=MOST_WORTH).contains(&now), "{each}: {now}");
            assert!(each != 0.28 || close(now, 1.0));
            last = now;
        }
        // And so the hungry get more bread for one.
        w.sim_mut(a[0]).store = 40.0;
        (w.sim_mut(a[1]).coin, w.sim_mut(a[1]).starvation) = (0.1, 0.5);
        let cell = w.sim(a[0]).camp;
        w.prices.insert(cell, trade::Prices { coin: 4.0, ..Default::default() });
        for &id in &a[2..] {
            w.sim_mut(id).coin = 0.0;
        }
        bread(&mut w);
        assert!(close(w.sim(a[1]).starvation, 0.1) && w.sim(a[1]).coin.abs() < 1e-6);
    }

    #[test]
    fn everyone_with_coin_puts_in_for_what_a_camp_buys() {
        let (mut w, a, _) = world(6);
        for (&id, coin) in a.iter().zip([6.0, 3.0, 1.0, 0.0]) {
            w.sim_mut(id).coin = coin;
        }
        chip_in(&mut w, &a, 5.0);
        assert!(has(&w, &a[..4]).iter().zip([3.0, 1.5, 0.5, 0.0]).all(|(x, y)| close(*x, y)));
    }

    #[test]
    fn a_craft_guild_shares_out_what_it_does_not_need_and_its_master_has_most() {
        let (mut w, a, _) = world(8);
        let g = guilds::form(&mut w, GuildKind::Craft, a[0], &[a[1], a[2]]);
        w.guilds[g].coffer = 10.9;
        share_out(&mut w, g);
        assert!(close(w.guilds[g].coffer, 7.9));
        assert!(has(&w, &a[..3]).iter().zip([1.8, 0.6, 0.6]).all(|(x, y)| close(*x, y)));
        w.guilds[g].coffer = 0.9;
        share_out(&mut w, g);
        assert_eq!(w.guilds[g].coffer, 0.9, "it keeps something for hard times");
        // A house keeps more, to buy with.
        let g = guilds::form(&mut w, GuildKind::Merchant, a[3], &[a[4]]);
        w.guilds[g].coffer = 56.0;
        share_out(&mut w, g);
        assert!(close(w.guilds[g].coffer, 52.0) && close(w.sim(a[3]).coin, 3.0) && close(w.sim(a[4]).coin, 1.0));
    }
}
