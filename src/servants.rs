//! Domestic staff: slaves kept in the house, and free people who serve in it for a wage.
//!
//! **Great households.** How many anyone can keep goes with how they stand: a chief
//! more than others, a king or queen more still, as do nobles, masters of guilds,
//! those of high rank, owners of great houses and whoever has much put by. That
//! raises both the most slaves and the most concubines they hold (see `bondage`).
//!
//! **House slaves.** A household that is well off takes some of those it owns out of
//! the fields and into the house, the weakest first and never more than half. They
//! forage less, don't work the plots or walls, and cost a little to clothe.
//!
//! **Servants.** It also takes on the poor and landless among its neighbours, who
//! give it part of their month for a wage, in coin where there is coin and in food
//! for the rest, and look to it as their patron. If the wage doesn't come they hold
//! it against whoever owes it, and after two months they walk out. Those who have
//! put enough by leave to set up for themselves.
//!
//! **What it buys.** A household with staff is nursed and kept better, so fewer of
//! them die of sickness and old age; they have more time for other things; and
//! whoever keeps many is thought the more of.
//!
//! It takes a lasting house to keep anyone in, and a surplus that keeps to hire
//! (see `settled`).
//!
//! Rolls are on `World::servants_rng`. `--no-domestic-staff` turns it all off.

use std::collections::BTreeMap;

use crate::bondage::{self, Kind};
use crate::camp;
use crate::coin;
use crate::farm;
use crate::guilds;
use crate::herds;
use crate::homes::{self, Make};
use crate::marriage;
use crate::maths::pick;
use crate::nobility;
use crate::settled;
use crate::sim::{SimId, ages};
use crate::social;
use crate::statecraft::{self, Regime};
use crate::violence::{self, Cause};
use crate::warbands;
use crate::worth;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;

/// Months of food put by from which a household keeps staff; half of it will do
/// for a chief, a noble or the master of a guild.
pub const RICH: f32 = 8.0;
/// Food put by beyond that for each further slave someone can hold, and the most that wealth adds.
const PER_SLAVE: f32 = 4.0;
const BY_WEALTH: f32 = 12.0;
/// Further slaves for a chief, for a king or queen on top of that, for a noble,
/// the master of a guild, the highest rank and the owner of a great house.
const CHIEF: usize = 4;
const CROWNED: usize = 8;
const NOBLE: usize = 4;
const MASTER: usize = 2;
const RANK: f32 = 4.0;
const GREAT_HOUSE: usize = 4;
/// Most anyone holds, however great, and most concubines.
const MOST_HELD: usize = 40;
const MOST_CONCUBINES: usize = 12;
/// Most staff of both kinds in one house: one, and one more for every two further slaves.
const MOST_STAFF: usize = 16;

/// Share of a month's work that a house slave, and a servant, gives the house
/// instead of finding food.
const HOUSE_TIME: f32 = 0.5;
const SERVANT_TIME: f32 = 0.25;
/// Food it costs a month to clothe a house slave.
const LIVERY: f32 = 0.1;
/// How much less often house slaves run.
pub const HOUSE_RUN: f32 = 0.6;

/// A servant's wage, in months of food a month.
const WAGE: f32 = 0.5;
/// Food a household holds back from wages, and months of wages it likes to have before it hires.
const KEEPS: f32 = 2.0;
const AHEAD: f32 = 12.0;
/// Months of wages left below which a house thinks of letting someone go, and how
/// often one that is so short does so before it is too late.
const RUNS_SHORT: f32 = 2.0;
const LETS_GO: f64 = 0.5;
/// Monthly chance that a house with room takes someone on.
const HIRES: f64 = 0.25;
/// Put by, in all, below which someone is poor enough to serve, and from which they leave service.
const POOR: f32 = 2.0;
const SAVED: f32 = 12.0;
/// What a month unpaid adds to a grudge, and months of it before someone walks out.
const UNPAID_HURT: f32 = 0.1;
const PATIENCE: u8 = 2;

/// Monthly chance that a great household with room buys someone for the house,
/// and what it pays next to the usual.
const BUYS: f64 = 0.1;
const PREMIUM: f32 = 1.25;

/// Staff from which a household is as well looked after as it can be; what that takes
/// off the danger of a sickness and of old age; and the free time it leaves.
const ENOUGH: f32 = 3.0;
const NURSED: f32 = 0.2;
const EASED: f64 = 0.15;
const SPARED: f32 = 0.15;
/// Standing a month for each on the staff, up to so many.
const SPLENDOUR: f32 = 0.05;
const COUNTED: usize = 10;

/// Staff and slaves that are first worth telling of.
const GREAT_HOUSEHOLDS: [usize; 2] = [6, 12];
const RULERS_SLAVES: [u16; 3] = [12, 20, 30];

/// Someone who serves in a house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staff {
    pub master: SimId,
    /// Owned, rather than paid.
    pub owned: bool,
    /// Months in a row they haven't had their wage.
    pub unpaid: u8,
}

/// Who serves whom, and who is the better looked after for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub staff: BTreeMap<SimId, Staff>,
    /// How well each of a served household is looked after, 0 to 1.
    pub comfort: BTreeMap<SimId, f32>,
}

/// What came of it, over a run. Wages and livery in months of food, and coin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub taken_indoors: u32,
    pub hired: u32,
    pub rose: u32,
    pub walked_out: u32,
    pub let_go: u32,
    pub unpaid_months: u32,
    pub bought: u32,
    pub coin_paid: f64,
    pub food_paid: f64,
    pub livery: f64,
    /// The most there ever were at the end of a month, of each kind; the most in one
    /// house; the most slaves anyone owned, and any chief, king or queen.
    pub most_house_slaves: u32,
    pub most_servants: u32,
    pub largest: u32,
    pub most_held: u16,
    pub rulers_most: u16,
}

/// What is so at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub house_slaves: u32,
    pub servants: u32,
    /// Most slaves any chief, king or queen owns.
    pub rulers_slaves: u16,
    /// Coin paid in wages so far.
    pub coin_paid: f32,
}

pub fn on(world: &World) -> bool {
    world.cfg.domestic_staff
}

// ---- How great a household is ----

/// The tribe someone lives in, active or not.
fn home(world: &World, id: SimId) -> Option<&Tribe> {
    let at = world.sim(id).tribe;
    std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == at)
}

/// Food someone has put by, with what their coin would buy them.
fn means(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    s.store + s.grain + guilds::purse(world, id)
}

/// What buyers of slaves are ranked by: their store, and with it their coin.
pub(crate) fn buying_power(world: &World, id: SimId) -> f32 {
    world.sim(id).store + if on(world) { guilds::purse(world, id) } else { 0.0 }
}

/// Whether someone is a chief, a noble or the master of a guild.
fn stands_high(world: &World, id: SimId) -> bool {
    home(world, id).is_some_and(|t| t.chief == Some(id)) || nobility::noble(world, id) || guilds::formal_led_by(world, id).is_some()
}

fn keeps_staff(world: &World, id: SimId) -> bool {
    let means = means(world, id);
    (means >= RICH || means >= 0.5 * RICH && stands_high(world, id)) && settled::house(world, id)
}

/// How many more than others someone can hold, by how they stand and what they have.
pub(crate) fn greatness(world: &World, id: SimId) -> usize {
    let s = world.sim(id);
    let mut more = (RANK * s.rank.clamp(0.0, 1.0)) as usize;
    if let Some(t) = home(world, id).filter(|t| t.chief == Some(id)) {
        more += CHIEF + if statecraft::on(world) && t.state.regime == Regime::Kingship { CROWNED } else { 0 };
    }
    more += if nobility::noble(world, id) { NOBLE } else { 0 };
    more += if guilds::formal_led_by(world, id).is_some() { MASTER } else { 0 };
    more += if s.homes.iter().any(|h| h.stands() && h.size >= homes::GREAT && h.make > Make::Hut) { GREAT_HOUSE } else { 0 };
    more + ((means(world, id) - RICH) / PER_SLAVE).clamp(0.0, BY_WEALTH) as usize
}

/// Whether someone who holds `held` has room for one more, where others stop at `usual`.
pub(crate) fn has_room(world: &World, id: SimId, held: usize, usual: usize) -> bool {
    held < usual || on(world) && held < (usual + greatness(world, id)).min(MOST_HELD)
}

/// The same for concubines, where `usual` is what standing and custom allow.
pub(crate) fn has_room_for_concubine(world: &World, man: SimId, usual: usize) -> bool {
    let kept = world.sim(man).concubines.len();
    kept < usual || on(world) && kept < (usual + greatness(world, man) / 4).min(MOST_CONCUBINES)
}

fn places(world: &World, id: SimId) -> usize {
    (1 + greatness(world, id) / 2).min(MOST_STAFF)
}

// ---- What the rest of the world asks ----

/// Whether someone owned serves in the house, and is not sent to fields, walls or mines.
pub(crate) fn indoors(world: &World, id: SimId) -> bool {
    on(world) && world.servants.staff.get(&id).is_some_and(|x| x.owned)
}

/// Share of a month's work someone gives to a house instead of finding food.
pub(crate) fn time(world: &World, id: SimId) -> f32 {
    if !on(world) {
        return 0.0;
    }
    world.servants.staff.get(&id).map_or(0.0, |x| if x.owned { HOUSE_TIME } else { SERVANT_TIME })
}

fn comfort(world: &World, id: SimId) -> f32 {
    if on(world) { world.servants.comfort.get(&id).copied().unwrap_or(0.0) } else { 0.0 }
}

/// What being looked after leaves of the danger of a sickness, and of old age.
pub(crate) fn nursed(world: &World, id: SimId) -> f32 {
    1.0 - NURSED * comfort(world, id)
}

pub(crate) fn eased(world: &World, id: SimId) -> f64 {
    1.0 - EASED * comfort(world, id) as f64
}

/// Free time someone has for having the chores done for them.
pub(crate) fn spared(world: &World, id: SimId) -> f32 {
    SPARED * comfort(world, id)
}

// ---- A month of it ----

/// Whether someone heads a household that could be served: grown and free, and not
/// a wife whose husband is there to head it.
fn heads(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive
        && s.is_adult()
        && s.bond.is_none()
        && !s.is_bound(world.month)
        && !world.servants.staff.contains_key(&id)
        && !s.partner.is_some_and(|p| s.is_female() && world.sim(p).alive && world.sim(p).tribe == s.tribe)
}

/// Households of the active tribe see to their staff: who serves indoors, their
/// wages, whom they take on, and whom they buy.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut theirs: BTreeMap<SimId, Vec<SimId>> = BTreeMap::new();
    for (&id, x) in &world.servants.staff {
        theirs.entry(x.master).or_default().push(id);
    }
    for master in world.tribe.members.clone() {
        if !heads(world, master) {
            continue;
        }
        let staff = theirs.remove(&master).unwrap_or_default();
        let keeps = keeps_staff(world, master);
        if staff.is_empty() && !keeps {
            continue;
        }
        let places = if keeps { places(world, master) } else { 0 };
        if world.cfg.bondage {
            indoors_and_out(world, master, places);
        }
        let paid: Vec<SimId> = staff.iter().copied().filter(|id| world.servants.staff.get(id).is_some_and(|x| !x.owned && x.master == master)).collect();
        if !paid.is_empty() {
            retrench(world, master, &paid);
        }
        for &id in &paid {
            if world.servants.staff.contains_key(&id) {
                pay(world, master, id);
            }
        }
        let serving = world.servants.staff.values().filter(|x| x.master == master).count();
        if serving < places {
            hire(world, master);
            if world.cfg.bondage {
                buy(world, master);
            }
        }
    }
}

/// Whether a slave could be taken into the house.
fn fit_for_house(world: &World, master: SimId, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && s.tribe == world.tribe.id && bondage::is_slave(s) && s.concubine_of.is_none() && world.month >= s.mined_until && camp::within_reach(world, id, master)
}

/// Bring into the house as many as there are places for, up to half of those
/// owned, and send the rest back out; and clothe those who stay.
fn indoors_and_out(world: &mut World, master: SimId, places: usize) {
    let mut fit: Vec<SimId> = bondage::held_by(world, master).filter(|&id| fit_for_house(world, master, id)).collect();
    let want = places.min(fit.len().div_ceil(2));
    // Those there already stay, and the weakest are taken in first.
    let inside = |world: &World, id: SimId| world.servants.staff.get(&id).is_some_and(|x| x.master == master);
    fit.sort_by(|&a, &b| {
        let key = |id: SimId| (!inside(world, id), world.sim(id).combat_power(world));
        let ((out_a, a_power), (out_b, b_power)) = (key(a), key(b));
        out_a.cmp(&out_b).then(a_power.total_cmp(&b_power)).then(a.cmp(&b))
    });
    for (i, id) in fit.into_iter().enumerate() {
        let was = inside(world, id);
        if i < want && clothe(world, master) {
            if !was {
                world.servants.staff.insert(id, Staff { master, owned: true, unpaid: 0 });
                world.stats.servants.taken_indoors += 1;
                if world.stats.servants.taken_indoors == 1 {
                    let tribe = world.tribe.id;
                    let text = format!("{} of the {} took {} out of the fields and into the house: the first anyone kept to wait on them", person(master), people(tribe), person(id));
                    world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
                }
            }
        } else if was {
            world.servants.staff.remove(&id);
        }
    }
}

/// Take food out of someone's store, and then their grain, as far as it goes.
fn take_food(world: &mut World, id: SimId, food: f32) {
    let s = world.sim_mut(id);
    let store = food.min(s.store).max(0.0);
    s.store -= store;
    s.grain -= (food - store).min(s.grain).max(0.0);
}

fn clothe(world: &mut World, master: SimId) -> bool {
    let s = world.sim(master);
    if s.store + s.grain < KEEPS + LIVERY {
        return false;
    }
    take_food(world, master, LIVERY);
    world.stats.servants.livery += LIVERY as f64;
    true
}

/// A house that sees its means running out may let the last it took on go while it
/// can still part as friends.
fn retrench(world: &mut World, master: SimId, paid: &[SimId]) {
    let spare = world.sim(master).store + world.sim(master).grain + guilds::purse(world, master) - KEEPS;
    if spare >= RUNS_SHORT * WAGE * paid.len() as f32 || !world.servants_rng.gen_bool(LETS_GO) {
        return;
    }
    if let Some(&id) = paid.iter().max() {
        world.servants.staff.remove(&id);
        world.stats.servants.let_go += 1;
    }
}

/// A month's wage: in coin as far as the master has it and it is taken, and the
/// rest in food. What can't be found is held against them.
fn pay(world: &mut World, master: SimId, id: SimId) {
    // Someone who has put enough by sets up for themselves, and stays a friend of the house.
    if means(world, id) >= SAVED {
        world.servants.staff.remove(&id);
        world.stats.servants.rose += 1;
        if world.stats.servants.rose == 1 {
            let tribe = world.tribe.id;
            let text = format!("{} of the {} left the service of {} with enough put by to set up for themselves", person(id), people(tribe), person(master));
            world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
        }
        return;
    }
    let rate = coin::at_the_door(world, id);
    let spare = (world.sim(master).store + world.sim(master).grain - KEEPS).max(0.0);
    let (food, coin, short) = if worth::on(world) {
        // Whatever is worth more to them comes first, and whoever has plenty wants more food for the same work.
        let grain = worth::going(world, id).0;
        let (food, coin, settled) = worth::owes(world, master, id, WAGE * grain, spare);
        let table = worth::house(world, id);
        worth::paid(world, &table, food, coin);
        (food, guilds::settle(world, master, id, coin), WAGE - settled / grain)
    } else {
        let coin = guilds::pay_coin(world, master, id, WAGE * rate, spare);
        let owed = (WAGE - coin / rate).max(0.0);
        let food = owed.min(spare);
        (food, coin, owed - food)
    };
    take_food(world, master, food);
    let keeper = crate::household::larder(world, id);
    if world.cfg.household_stores || keeper == id {
        world.holdings_mut(keeper).store += food;
    } else {
        farm::add_grain(world.sim_mut(id), food, farm::WILD_SEED);
    }
    world.stats.servants.coin_paid += coin as f64;
    world.stats.servants.food_paid += food as f64;
    let Some(x) = world.servants.staff.get_mut(&id) else { return };
    if short < 0.01 {
        x.unpaid = 0;
        return;
    }
    x.unpaid += 1;
    let months = x.unpaid;
    world.stats.servants.unpaid_months += 1;
    violence::resent(world, id, master, UNPAID_HURT * months as f32, Cause::Unpaid);
    if months >= PATIENCE {
        walk_out(world, master, id);
    }
}

fn walk_out(world: &mut World, master: SimId, id: SimId) {
    world.servants.staff.remove(&id);
    if world.sim(id).patron == Some(master) {
        world.sim_mut(id).patron = None;
    }
    world.stats.servants.walked_out += 1;
    let tribe = world.tribe.id;
    let first = world.stats.servants.walked_out == 1;
    let tail = if first { ", the first anywhere to do so" } else { "" };
    let text = format!("{}, unpaid for two months, walked out of the house of {} of the {}{tail}", person(id), person(master), people(tribe));
    world.chronicle(ChronicleKind::Tribe, if first { 2 } else { 0 }, tribe, text);
}

/// Whether someone is poor and landless enough to serve in this house, and would:
/// the wage beats what they would have found in the time, or they are hungry.
fn would_serve(world: &World, master: SimId, id: SimId) -> bool {
    let s = world.sim(id);
    let landless = |x: SimId| world.sim(x).fields.is_empty() && !herds::has_any(&world.sim(x).herd);
    id != master
        && s.alive
        && s.is_adult()
        && s.age < ages::SENESCENCE
        && s.bond.is_none()
        && !s.is_bound(world.month)
        && !s.sits_out
        && s.role.is_none()
        && means(world, id) < POOR
        && landless(id)
        && s.partner.is_none_or(|p| landless(p) && means(world, p) < RICH)
        && !world.servants.staff.contains_key(&id)
        && world.tribe.chief != Some(id)
        && !stands_high(world, id)
        && warbands::led_by(world, id).is_none()
        && (s.starvation > 0.0 || WAGE >= SERVANT_TIME * s.foraged)
        && !bondage::family(world, id, master)
        && camp::within_reach(world, id, master)
}

fn hire(world: &mut World, master: SimId) {
    let serving = world.servants.staff.values().filter(|x| x.master == master && !x.owned).count();
    let spare = world.sim(master).store + world.sim(master).grain + guilds::purse(world, master) - KEEPS;
    // Where keeping one takes a surplus that keeps, only that counts towards it.
    let spare = if settled::on(world) { spare.min(settled::kept(world, master) - KEEPS) } else { spare };
    if spare < AHEAD * WAGE * (serving + 1) as f32 || !world.servants_rng.gen_bool(HIRES) {
        return;
    }
    let could: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| would_serve(world, master, id)).collect();
    if could.is_empty() {
        return;
    }
    let id = could[pick(&mut world.servants_rng, could.len())];
    world.servants.staff.insert(id, Staff { master, owned: false, unpaid: 0 });
    if !social::would_cycle(world, id, master) {
        world.sim_mut(id).patron = Some(master);
    }
    world.stats.servants.hired += 1;
    if world.stats.servants.hired == 1 {
        let tribe = world.tribe.id;
        let text = format!("{} of the {} took {} on as a servant for a wage: the first anyone anywhere was paid to keep house", person(master), people(tribe), person(id));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

/// A great household with room buys someone from a household that owns several
/// and has less, at more than the usual price.
fn buy(world: &mut World, master: SimId) {
    if greatness(world, master) == 0 || !world.servants_rng.gen_bool(BUYS) {
        return;
    }
    let mine = buying_power(world, master);
    let sellers: Vec<SimId> = world.tribe.members.iter().copied().filter(|&h| {
        h != master && world.sim(h).holds >= 2 && bondage::could_hold(world, h) && buying_power(world, h) < 0.5 * mine && camp::within_reach(world, master, h)
    }).collect();
    for holder in sellers {
        let spare = bondage::held_by(world, holder).find(|&x| bondage::for_sale(world, x) && world.sim(x).concubine_of.is_none() && world.sim(x).partner.is_none() && !bondage::has_young(world, x) && !indoors(world, x));
        let Some(id) = spare else { continue };
        let price = PREMIUM * bondage::going_rate(world, id);
        if !bondage::could_buy(world, master, price) || bondage::family(world, id, master) || !bondage::agrees(world, master, holder, price) {
            continue;
        }
        bondage::settle_price(world, master, holder, price);
        bondage::hand_over(world, id, master);
        world.stats.bondage.sold_home += 1;
        world.stats.bondage.sale_food += price;
        world.stats.servants.bought += 1;
        return;
    }
}

// ---- Keeping the books ----

/// Once a month, with every tribe in its place: those whose house or whose service
/// is gone leave the books, each served household is looked after accordingly, and
/// whoever keeps many is thought the more of.
pub fn upkeep(world: &mut World) {
    if !on(world) {
        return;
    }
    world.servants.comfort.clear();
    let held = world.tribes.iter().filter_map(|t| t.chief.map(|c| (t.id, c))).map(|(t, c)| (world.sim(c).holds, t, c)).max_by_key(|x| (x.0, std::cmp::Reverse(x.2)));
    let most = world.bound.iter().filter_map(|&id| world.sim(id).bond).map(|b| world.sim(b.holder).holds).max().unwrap_or(0);
    world.stats.servants.most_held = world.stats.servants.most_held.max(most);
    if let Some((n, tribe, chief)) = held {
        tell_of_a_ruler(world, tribe, chief, n);
    }
    if world.servants.staff.is_empty() {
        return;
    }
    let mut place = BTreeMap::new();
    for t in &world.tribes {
        for &m in &t.members {
            place.insert(m, t.id);
        }
    }
    let mut staff = std::mem::take(&mut world.servants.staff);
    staff.retain(|&id, x| {
        let (s, m) = (world.sim(id), world.sim(x.master));
        let there = s.alive && m.alive && m.bond.is_none() && place.contains_key(&id) && place.get(&id) == place.get(&x.master);
        there && if x.owned { s.concubine_of.is_none() && s.bond.is_some_and(|b| b.kind == Kind::Slave && b.holder == x.master) } else { s.bond.is_none() && !s.is_bound(world.month) }
    });
    let mut houses: BTreeMap<SimId, usize> = BTreeMap::new();
    for x in staff.values() {
        *houses.entry(x.master).or_default() += 1;
    }
    let owned = staff.values().filter(|x| x.owned).count() as u32;
    let tally = &mut world.stats.servants;
    tally.most_house_slaves = tally.most_house_slaves.max(owned);
    tally.most_servants = tally.most_servants.max(staff.len() as u32 - owned);
    world.servants.staff = staff;
    for (&master, &n) in &houses {
        world.holdings_mut(master).prestige += SPLENDOUR * n.min(COUNTED) as f32;
        let looked_after = (n as f32 / ENOUGH).min(1.0);
        let m = world.sim(master);
        let young = |&c: &SimId| {
            let c = world.sim(c);
            c.alive && c.partner.is_none() && place.get(&c.id) == place.get(&master) && !world.servants.staff.contains_key(&c.id)
        };
        let household: Vec<SimId> = std::iter::once(master).chain(marriage::mates(m).filter(|&p| world.sim(p).alive)).chain(m.children.iter().copied().filter(young)).collect();
        for id in household {
            world.servants.comfort.insert(id, looked_after);
        }
        tell_of_a_house(world, master, n);
    }
}

/// The first houses to grow great are talked of.
fn tell_of_a_house(world: &mut World, master: SimId, n: usize) {
    let before = world.stats.servants.largest as usize;
    if n <= before {
        return;
    }
    world.stats.servants.largest = n as u32;
    if GREAT_HOUSEHOLDS.iter().any(|&g| before < g && n >= g) {
        let owned = world.servants.staff.values().filter(|x| x.master == master && x.owned).count();
        let tribe = world.sim(master).tribe;
        let text = format!("{} of the {} keeps a household of {n} to wait on them, {owned} owned and {} paid: more than anyone before", person(master), people(tribe), n - owned);
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

fn tell_of_a_ruler(world: &mut World, tribe: u32, chief: SimId, n: u16) {
    let before = world.stats.servants.rulers_most;
    if n <= before {
        return;
    }
    world.stats.servants.rulers_most = n;
    if RULERS_SLAVES.iter().any(|&g| before < g && n >= g) {
        let regime = world.tribe_index(tribe).map_or(Regime::Chiefs, |t| world.tribes[t].state.regime);
        let title = statecraft::title(world, regime, chief);
        let text = format!("{}, {title} of the {}, owns {n} slaves, more than any ruler before", person(chief), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

// ---- What is told of it ----

/// House slaves and servants now.
pub fn count(world: &World) -> (u32, u32) {
    let alive = world.servants.staff.iter().filter(|(id, _)| world.sim(**id).alive);
    alive.fold((0, 0), |(o, p), (_, x)| if x.owned { (o + 1, p) } else { (o, p + 1) })
}

pub fn counts(world: &World) -> Counts {
    if !on(world) {
        return Counts::default();
    }
    let (house_slaves, servants) = count(world);
    let rulers_slaves = world.tribes.iter().filter_map(|t| t.chief).map(|c| world.sim(c).holds).max().unwrap_or(0);
    Counts { house_slaves, servants, rulers_slaves, coin_paid: world.stats.servants.coin_paid as f32 }
}

/// The report's lines on them, over some worlds.
pub fn summary(worlds: &[World]) -> Option<String> {
    if !worlds.iter().any(on) {
        return None;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| worlds.iter().map(|w| f(&w.stats.servants)).sum::<f64>();
    let most = |f: &dyn Fn(&Tally) -> u32| worlds.iter().map(|w| f(&w.stats.servants)).max().unwrap_or(0);
    let now = worlds.iter().map(count).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    Some(format!(
        "Servants: {} house slaves and {} paid servants now ({} and {} at most); {:.0} slaves taken indoors and {:.0} bought for the house; {:.0} hired, paid {:.0} coin and {:.0} food, {:.0} let go, {:.0} months unpaid, {:.0} walked out and {:.0} set up for themselves; {:.0} food on their clothes. The largest household had {}; the most slaves anyone owned was {}, and any chief, king or queen {}",
        now.0,
        now.1,
        most(&|t| t.most_house_slaves),
        most(&|t| t.most_servants),
        sum(&|t| t.taken_indoors as f64),
        sum(&|t| t.bought as f64),
        sum(&|t| t.hired as f64),
        crate::coin::reported(worlds, sum(&|t| t.coin_paid)),
        sum(&|t| t.food_paid),
        sum(&|t| t.let_go as f64),
        sum(&|t| t.unpaid_months as f64),
        sum(&|t| t.walked_out as f64),
        sum(&|t| t.rose as f64),
        sum(&|t| t.livery),
        most(&|t| t.largest),
        most(&|t| t.most_held as u32),
        most(&|t| t.rulers_most as u32),
    ))
}

/// For the live view: a tribe's house slaves and servants, or nothing at all when off.
pub(crate) fn shown(world: &World, tribe: &Tribe) -> String {
    if !on(world) {
        return String::new();
    }
    let ours = tribe.members.iter().filter_map(|id| world.servants.staff.get(id)).fold((0, 0), |(o, p), x| if x.owned { (o + 1, p) } else { (o, p + 1) });
    format!(",\"staff\":[{},{}]", ours.0, ours.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::genes::Trait;
    use crate::sim::Sex;
    use crate::urban::Tier;
    use crate::world::Config;

    /// One tribe of fed, single, unrelated men of 24 with nothing, who hold with no rank.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, years: 0, bondage: true, domestic_staff: true, ..Config::bare() };
        let mut w = World::new(cfg, 6);
        w.tribes[0].customs = [0.5; culture::COUNT];
        w.tribes[0].chief = None;
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.starvation, s.sex, s.rank, s.foraged) = (None, None, 299, -1.0, Sex::Male, 0.0, 1.0);
            (s.wives, s.mother, s.father, s.children) = (Vec::new(), None, None, Vec::new());
            (s.store, s.grain, s.camp) = (0.0, 0.0, 0);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        let m = w.tribes[0].members.clone();
        w.activate(0);
        for &id in &m {
            w.sim_mut(id).tribe = w.tribe.id;
        }
        (w, m)
    }

    fn end(w: &mut World) {
        w.activate(0);
        bondage::upkeep(w);
        upkeep(w);
        w.activate(0);
    }

    fn own(w: &mut World, holder: SimId, slaves: &[SimId]) {
        for &id in slaves {
            bondage::bind(w, id, holder, Kind::Slave, 0.0);
        }
    }

    #[test]
    fn the_great_can_hold_more() {
        let (mut w, m) = world(4);
        assert!(has_room(&w, m[0], 7, 8) && !has_room(&w, m[0], 8, 8));
        w.tribe.chief = Some(m[0]);
        assert!(has_room(&w, m[0], 11, 8) && !has_room(&w, m[0], 12, 8));
        w.tribe.state.regime = Regime::Kingship;
        w.cfg.statecraft = true;
        assert!(has_room(&w, m[0], 19, 8));
        w.sim_mut(m[0]).store = 200.0;
        assert!(has_room(&w, m[0], 31, 8) && !has_room(&w, m[0], 40, 8));
        w.cfg.domestic_staff = false;
        assert!(!has_room(&w, m[0], 8, 8));
    }

    #[test]
    fn the_well_off_take_slaves_indoors_who_leave_the_fields() {
        let (mut w, m) = world(6);
        own(&mut w, m[0], &m[1..5]);
        month(&mut w);
        assert_eq!(count(&w), (0, 0), "too poor");
        w.sim_mut(m[0]).store = 20.0;
        month(&mut w);
        assert_eq!(count(&w).0, 2, "half of them");
        let inside: Vec<SimId> = w.servants.staff.keys().copied().collect();
        assert!(inside.iter().all(|&x| !bondage::workers(&w, m[0]).contains(&x) && bondage::dependents(&w, m[0]).contains(&x)));
        assert!(w.sim(m[0]).store < 20.0 && w.stats.servants.livery > 0.0);
        end(&mut w);
        assert!(comfort(&w, m[0]) > 0.0 && nursed(&w, m[0]) < 1.0 && eased(&w, m[0]) < 1.0 && comfort(&w, m[5]) == 0.0);
        // Nobody who is gone stays on the books.
        bondage::free(&mut w, inside[0]);
        end(&mut w);
        assert_eq!(count(&w).0, 1);
    }

    #[test]
    fn servants_are_paid_and_walk_out_when_they_are_not() {
        let (mut w, m) = world(6);
        w.sim_mut(m[0]).store = 40.0;
        (0..100).for_each(|_| hire(&mut w, m[0]));
        let served = w.servants.staff.keys().copied().collect::<Vec<_>>();
        assert!(served.len() > 1 && served.iter().all(|&x| w.sim(x).patron == Some(m[0])));
        let id = served[0];
        let before = w.sim(id).store + w.sim(id).grain;
        pay(&mut w, m[0], id);
        assert!((w.sim(id).store + w.sim(id).grain - before - WAGE).abs() < 1e-4);
        assert!((w.stats.servants.food_paid - WAGE as f64).abs() < 1e-4);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain) = (0.0, 0.0);
        pay(&mut w, m[0], id);
        assert!(w.servants.staff.contains_key(&id));
        pay(&mut w, m[0], id);
        assert!(!w.servants.staff.contains_key(&id) && w.sim(id).patron.is_none() && w.stats.servants.walked_out == 1);
    }

    #[test]
    fn under_a_tent_nobody_keeps_servants_nor_on_food_that_rots() {
        let hires = |village: bool, grain: f32, store: f32| {
            let (mut w, m) = world(6);
            (w.cfg.settled_trades, w.cfg.urbanisation, w.cfg.camps, w.cfg.homes) = (true, true, true, true);
            w.land.tier[0] = if village { Tier::Village } else { Tier::Camp };
            (w.sim_mut(m[0]).grain, w.sim_mut(m[0]).store, w.sim_mut(m[0]).roof) = (grain, store, 0.5);
            own(&mut w, m[0], &m[1..5]);
            (0..100).for_each(|_| month(&mut w));
            (w.stats.servants.hired > 0, w.stats.servants.taken_indoors > 0, m[1..5].iter().all(|&x| w.sim(x).bond.is_some()))
        };
        assert_eq!(hires(true, 40.0, 0.0), (true, true, true));
        assert_eq!(hires(false, 40.0, 0.0), (false, false, true), "a hut that will be left behind");
        assert_eq!(hires(true, 0.0, 12.0), (false, true, true), "most of it will be gone within the year");
    }

    #[test]
    fn only_the_poor_and_landless_serve_and_the_thrifty_move_on() {
        let (mut w, m) = world(4);
        w.sim_mut(m[0]).store = 40.0;
        assert!(would_serve(&w, m[0], m[1]));
        w.sim_mut(m[1]).store = POOR;
        assert!(!would_serve(&w, m[0], m[1]), "not poor");
        w.sim_mut(m[1]).store = 0.0;
        w.sim_mut(m[1]).foraged = 4.0;
        assert!(!would_serve(&w, m[0], m[1]), "does better alone");
        w.sim_mut(m[1]).foraged = 1.0;
        w.servants.staff.insert(m[1], Staff { master: m[0], owned: false, unpaid: 0 });
        w.sim_mut(m[1]).store = SAVED;
        pay(&mut w, m[0], m[1]);
        assert!(w.servants.staff.is_empty() && w.stats.servants.rose == 1);
    }

    #[test]
    fn a_great_house_buys_from_a_lesser_one() {
        let (mut w, m) = world(6);
        own(&mut w, m[1], &m[2..5]);
        w.sim_mut(m[0]).store = 60.0;
        w.sim_mut(m[1]).holds = 3;
        (0..200).for_each(|_| {
            if w.stats.servants.bought == 0 {
                buy(&mut w, m[0]);
            }
        });
        assert_eq!(bondage::held_by(&w, m[0]).count(), 1);
        assert!(w.sim(m[1]).store > 0.0 && w.sim(m[0]).store < 60.0);
    }
}
