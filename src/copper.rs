//! Copper for those beyond the sea, on an island like Cyprus (see `Config::levant`).
//!
//! There is more of it in the hills here than anyone on the island has a use for, and where the ships come from
//! there is never enough. So they ask for it wherever they put in. Whoever sells what the tribe has (the
//! chief, or whoever has most say in the harbour) lets them have what the tribe's own smiths don't need, for
//! food if people go hungry, for tin if the smiths are short of it, for fine things, and for silver or coin.
//! The price is what comes of haggling: the more there is to be had the less a measure of it is worth to
//! them, and with war at home they can give less.
//!
//! Nobody carries ore across the sea. It is **smelted** first, over charcoal from the woods by the mines, and
//! where there are none left there is nothing to sell.
//!
//! People remember what a ship would have taken and what it paid, for some years. The chief has that much dug on top of what
//! the smiths are to have, or buys it from the neighbours, and keeps it out of the smiths' hands until a ship comes; but no
//! free miner is paid for it who costs more than it fetches. What it fetches is the chief's, but for a cut to whoever sold it.
//! Those without a harbour hear of it from the port they sold copper to, and dig more to sell there. Merchant houses take copper
//! along on their own voyages. All the rest follows from what there was before: ships come back to
//! ports that did well by them (see `offmap`), and what a chief has got for it is there to be envied, stolen and taxed.
//!
//! With `--no-levant`, `--no-offmap` or `--no-mining` there is none of this, and nothing here is asked. It
//! rolls on `World::offmap_rng`, for what a ship has room for and has brought to pay with.

use crate::banking::{self, Holder, Marks};
use crate::camp::NO_CAMP;
use crate::crime;
use crate::guilds;
use crate::levant;
use crate::luxury::{self, Luxury};
use crate::market;
use crate::mining::{self, Deposit};
use crate::money;
use crate::offmap::{self, Hold};
use crate::ores;
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::trade;
use crate::worth;
use crate::world::{ChronicleKind, World, people};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

const CU: usize = Deposit::Copper as usize;
const SN: usize = Deposit::Tin as usize;

/// What copper is worth over there next to what it usually is here, and how much of it at once makes
/// a measure worth half as much.
const ABROAD: f32 = 4.0;
const GLUT: f32 = 40.0;
/// Measures a ship has room for, the coin or silver it brings to pay for them on top of what it always has, and
/// the food.
const ROOM: (f32, f32) = (8.0, 24.0);
const PURSE: (f32, f32) = (3.0, 12.0);
const GRAIN: (f32, f32) = (6.0, 18.0);
/// How much more than the last ship gave they ask at first, and in how many steps they come down.
const ASKS_MORE: f32 = 1.3;
const HAGGLES: u32 = 3;
/// Less than this is not worth lighting a furnace for.
const LEAST: f32 = 0.2;
/// How much of what people think that ships will take is what the last one did, what is left of it a month
/// later, the least that is remembered, and how much of it those hear of who sold copper to a port.
const WORD: f32 = 0.5;
const FADES: f32 = 0.985;
const FORGOTTEN: f32 = 0.5;
const HEARSAY: f32 = 0.7;
/// Share of its stake that a house puts into copper.
const STAKED: f32 = 0.5;
/// What someone who sells the chief's copper in a harbour has of the price.
const CUT: f32 = 0.1;
/// A cargo that people talk about, and how much greater the next has to be.
const GREAT: f32 = 12.0;
const GREATER: f32 = 1.25;

/// What a people thinks that ships would take, and what they pay for a measure.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Demand {
    wanted: f32,
    paid: f32,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// What ships told peoples whose harbours they put in at, by tribe id, and which of those still have one.
    word: BTreeMap<u32, Demand>,
    harbours: BTreeSet<u32>,
    /// What others have heard of it from those they sold copper to. That is worth some digging, to sell to them again.
    heard: BTreeMap<u32, Demand>,
    /// What each people with a harbour has put by for the next ship, out of `Tribe::resources`.
    aside: BTreeMap<u32, f32>,
    /// Peoples who have sold any, and the greatest cargo there ever was.
    sellers: BTreeSet<u32>,
    greatest: f32,
    /// What went to each realm, by its place in `offmap::State::realms`.
    pub to: BTreeMap<usize, f32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Measures sold to ships, and how many cargoes; what houses took along, and how much of that went down or was robbed.
    pub sold: f64,
    pub cargoes: u32,
    pub shipped: f64,
    pub lost: f64,
    /// What houses paid for theirs, in coin.
    pub bought: f64,
    /// What was paid for it all, as food: in tin, in fine things, in food, and in coin or silver.
    pub worth: f64,
    pub for_tin: f64,
    pub for_fine: f64,
    pub for_food: f64,
    pub for_coin: f64,
    /// Charcoal it took, in woods stripped bare.
    pub charcoal: f64,
}

/// Where things stand at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    abroad: f32,
    cargoes: u32,
    worth: f32,
}

pub fn on(world: &World) -> bool {
    levant::on(world) && offmap::on(world) && mining::on(world)
}

// ---- What people make of it ----

/// How much copper a people thinks that ships would take.
fn wanted(world: &World, tribe: u32) -> f32 {
    world.copper.word.get(&tribe).map_or(0.0, |w| w.wanted)
}

/// How much of what a tribe has is put by for ships, and not for its smiths.
pub(crate) fn aside(world: &World, tribe: u32) -> f32 {
    world.copper.aside.get(&tribe).copied().unwrap_or(0.0)
}

/// How much more than that ships would take.
pub(crate) fn open(world: &World, tribe: u32) -> f32 {
    let there = if ores::on(world) { ores::to_ship(world, tribe) } else { aside(world, tribe) };
    if world.copper.harbours.contains(&tribe) { (wanted(world, tribe) - there).max(0.0) } else { 0.0 }
}

/// What people who dig for it themselves have heard: how much more ships would take, or neighbours who sell to them, and what they pay.
pub(crate) fn news(world: &World, tribe: u32) -> (f32, f32) {
    let open = open(world, tribe);
    let paid = |news: &BTreeMap<u32, Demand>| news.get(&tribe).map_or(0.0, |w| w.paid);
    if open > 0.0 { (open, paid(&world.copper.word)) } else { ((heard(world, tribe) - ores::to_ship(world, tribe)).max(0.0), paid(&world.copper.heard)) }
}

/// How much a people without a ship to sell to thinks that its neighbours would buy, for theirs.
pub(crate) fn heard(world: &World, tribe: u32) -> f32 {
    if open(world, tribe) > 0.0 { 0.0 } else { world.copper.heard.get(&tribe).map_or(0.0, |h| h.wanted) }
}

/// A tribe puts some more by for them.
pub(crate) fn put_by(world: &mut World, tribe: u32, amount: f32) {
    *world.copper.aside.entry(tribe).or_default() += amount;
}

/// Whether what the ships pay, or neighbours who sell to them, is worth it to someone who gives so much food for each measure dug.
pub(crate) fn pays(world: &World, tribe: u32, cost: f32) -> bool {
    let news = if open(world, tribe) > 0.0 { &world.copper.word } else { &world.copper.heard };
    news.get(&tribe).is_some_and(|w| w.paid >= cost)
}

/// Months go by, and people forget. What was put by for ships goes to the smiths when none are looked for any more or none
/// can come, and there is no more of it than thieves have left.
pub(crate) fn month(world: &mut World) {
    let state = &mut world.copper;
    for news in [&mut state.word, &mut state.heard] {
        news.values_mut().for_each(|w| w.wanted *= FADES);
        news.retain(|_, w| w.wanted >= FORGOTTEN);
    }
    world.copper.harbours = world.copper.word.keys().copied().filter(|&id| world.tribe_index(id).is_some_and(|t| offmap::has_harbour(world, t))).collect();
    let mut aside = std::mem::take(&mut world.copper.aside);
    aside.retain(|&id, kept| {
        let has = world.tribe_index(id).filter(|_| world.copper.harbours.contains(&id)).map_or(0.0, |t| world.tribes[t].resources[CU]);
        *kept = kept.min(has);
        *kept > 0.0
    });
    world.copper.aside = aside;
}

/// People in a harbour hear what ships would take, and for how much.
fn hear(world: &mut World, tribe: u32, news: Demand) {
    world.copper.harbours.insert(tribe);
    let w = world.copper.word.entry(tribe).or_insert(news);
    w.wanted += WORD * (news.wanted - w.wanted);
    w.paid += WORD * (news.paid - w.paid);
}

/// So much copper went from one people of the island to another. If those who bought it mean to sell it on they put it by, as
/// soon as their smiths have enough, and word of that comes back.
pub(crate) fn passed_on(world: &mut World, from: usize, to: usize, amount: f32) {
    let id = world.tribes[to].id;
    let Some(&theirs) = world.copper.word.get(&id) else { return };
    let more = amount.min(open(world, id)).min(mining::spare_copper(world, to));
    if more > 0.0 {
        put_by(world, id, more);
    }
    // They know what they got for it themselves: what it goes for where those live who bought it.
    let buyers = &world.tribes[to];
    let camp = buyers.chief.or(buyers.members.first().copied()).map_or(NO_CAMP, |b| world.sim(b).camp);
    let paid = mining::price(Deposit::Copper) * market::rate(world, camp, market::ore(Deposit::Copper));
    let from = world.tribes[from].id;
    let known = world.copper.heard.get(&from).map_or(0.0, |h| h.wanted);
    world.copper.heard.insert(from, Demand { wanted: known.max(HEARSAY * theirs.wanted), paid });
}

// ---- What there is to sell ----

/// What the tribe at `t` could sell from a camp: what is put by for ships, and what else its smiths don't need, as long as
/// someone knows how to smelt it and there is wood for that.
fn on_offer(world: &World, t: usize, cell: usize) -> [f32; 2] {
    if !smelters(world, t) {
        return [0.0; 2];
    }
    let wood = mining::could_smelt(world, t, cell);
    if ores::on(world) {
        let here: Vec<SimId> = world.tribe_population(&world.tribes[t]).filter(|s| s.camp == cell).map(|s| s.id).collect();
        return [0.0, ores::for_ships(world, &here).iter().map(|x| x.1).sum::<f32>().min(wood)];
    }
    let aside = aside(world, world.tribes[t].id).min(world.tribes[t].resources[CU]).min(wood);
    [aside, mining::spare_copper(world, t).max(0.0).min(wood - aside)]
}

fn smelters(world: &World, t: usize) -> bool {
    world.tribe_population(&world.tribes[t]).any(|s| s.alive && s.is_adult() && tech::knows(s.knows, Tech::Copperworking))
}

/// The lots of copper that go across the sea from a camp, by who sells them and whether they were put by for that: the tribe's, or where
/// it is all somebody's those of everyone there with more than they need.
fn sellers(world: &World, members: &[SimId], seller: SimId, [aside, spare]: [f32; 2]) -> Vec<(SimId, bool, f32)> {
    if !ores::on(world) {
        return vec![(seller, true, aside), (seller, false, spare)];
    }
    let mut left = spare;
    let lot = |(who, n): (SimId, f32)| {
        let n = n.min(left);
        left -= n;
        (who, false, n)
    };
    ores::for_ships(world, members).into_iter().map(lot).collect()
}

/// Someone sells copper from a camp across the sea, out of what was `put_by` or not: it is smelted, and gone from the island.
fn leaves(world: &mut World, t: usize, cell: usize, owner: SimId, amount: f32, put_by: bool) {
    if ores::on(world) {
        ores::leaves(world, owner, amount);
    }
    world.tribes[t].resources[CU] = (world.tribes[t].resources[CU] - amount).max(0.0);
    if let Some(kept) = world.copper.aside.get_mut(&world.tribes[t].id).filter(|_| put_by) {
        *kept = (*kept - amount).max(0.0);
    }
    world.stats.copper.charcoal += mining::smelt_copper(world, t, cell, amount) as f64;
}

/// Whose copper it is that `seller` sells in the harbour, and what part of the price is theirs. What was put by is the
/// chief's, who paid for it to be dug, but for something to whoever does the selling. The rest is sold like any other ore.
fn owner(world: &World, t: usize, seller: SimId, put_by: bool) -> (SimId, f32) {
    match world.tribes[t].chief.filter(|&c| put_by && c != seller && world.sim(c).alive) {
        Some(chief) => (chief, 1.0 - CUT),
        None => (seller, 1.0),
    }
}

/// What a measure is worth beyond the sea where so much comes at once, with prices there `dear` next to usual.
fn abroad(amount: f32, dear: f32) -> f32 {
    ABROAD * mining::price(Deposit::Copper) / dear / (1.0 + amount / GLUT)
}

// ---- Ships from there ----

/// What a ship that sets out for copper has room for, and what it brings to pay for it: coin or silver, and food.
pub(crate) fn lade(world: &mut World, calm: f32) -> [f32; 3] {
    if !on(world) {
        return [0.0; 3];
    }
    let rng = &mut world.offmap_rng;
    [ROOM, PURSE, GRAIN].map(|(least, most)| rng.gen_range(least..=most) * calm)
}

/// A foreign ship at a camp of the tribe at `t` asks for copper. `tin` is what people there want of that. Returns what
/// of it they got, what they sold the copper for in all, and what the ship makes on it.
pub(crate) fn sell(world: &mut World, t: usize, cell: usize, members: &[SimId], hold: &mut Hold, tin: f32, whose: &str) -> (f32, f32, f32) {
    let none = (0.0, 0.0, 0.0);
    if !on(world) || hold.room < LEAST || !smelters(world, t) {
        return none;
    }
    let Some(seller) = trade::treasurer(world, &world.tribes[t], members) else { return none };
    let id = world.tribes[t].id;
    let lots = on_offer(world, t, cell);
    let offer = lots[0] + lots[1];
    let has = offer.min(hold.room);
    let dear = hold.dear / offmap::MARKUP;
    let top = abroad(if has >= LEAST { offer } else { 0.0 }, dear);
    if has < LEAST {
        // They ask for it all the same.
        let wanted = hold.room.min(means(hold, tin) / top);
        hear(world, id, Demand { wanted, paid: top });
        return none;
    }
    // The least they take: what it usually goes for, or with free prices what they would sooner keep it than sell it for.
    let usual = mining::price(Deposit::Copper) * if worth::on(world) { market::TO_SMELT } else { 1.0 };
    let before = world.copper.word.get(&id).map_or(0.0, |w| ASKS_MORE * w.paid);
    let first = (mining::price(Deposit::Copper) * market::rate(world, cell, market::ore(Deposit::Copper))).max(before).max(usual);
    let asks = (0..HAGGLES).map(|step| first + (usual - first) * step as f32 / (HAGGLES - 1) as f32);
    let Some(each) = asks.into_iter().find(|&a| a <= top) else { return none };

    // What was put by goes first.
    let (mut amount, mut worth, mut got_tin) = (0.0, 0.0, 0.0);
    for (seller, put_by, lot) in sellers(world, members, seller, lots) {
        let [n, paid, some] = barter(world, t, cell, members, hold, (seller, put_by), lot.min(hold.room), each, tin - got_tin);
        (amount, worth, got_tin) = (amount + n, worth + paid, got_tin + some);
    }
    if amount <= 0.0 {
        return none;
    }
    // What it would have taken had there been more.
    let wanted = amount + hold.room.min(means(hold, tin - got_tin) / each);
    hear(world, id, Demand { wanted, paid: each });
    world.stats.copper.cargoes += 1;
    tell(world, id, amount, whose);
    (got_tin, worth, amount * (top - each))
}

/// What a ship has left to pay with, as food, where people want so much tin: that, coin or silver, and food.
fn means(hold: &Hold, tin: f32) -> f32 {
    hold.purse + (hold.grain + mining::price(Deposit::Tin) * tin.min(hold.tin).max(0.0) * hold.terms) * hold.dear
}

/// A ship pays for up to `lot` measures of copper at so much `each` with what it has: for those that `seller` sells for the
/// chief, if they were put by, or as the tribe's. Returns how many it could pay for, what it gave for them in all, and the tin
/// among that, of which people want up to `tin`.
#[allow(clippy::too_many_arguments)]
fn barter(world: &mut World, t: usize, cell: usize, members: &[SimId], hold: &mut Hold, (seller, put_by): (SimId, bool), lot: f32, each: f32, tin: f32) -> [f32; 3] {
    if lot <= 0.0 {
        return [0.0; 3];
    }
    let (owner, part) = owner(world, t, seller, put_by);
    let mut left = lot * each;
    // Whoever is hungry eats first, the hungriest before the others. What nobody has a use for comes last.
    let family = if ores::on(world) { crate::farm::family(world, owner) } else { Vec::new() };
    let mut hungry: Vec<SimId> = if family.is_empty() { members } else { &family }.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).starvation > 0.0).collect();
    hungry.sort_by(|&a, &b| world.sim(b).starvation.total_cmp(&world.sim(a).starvation).then(a.cmp(&b)));
    let first = (left / hold.dear).min(hold.grain);
    let mut still = first;
    for m in hungry {
        still = crime::eat_one(world, m, still);
    }
    let eaten = first - still;
    left -= eaten * hold.dear;
    let a_tin = mining::price(Deposit::Tin) * hold.asks();
    let got_tin = tin.min(hold.tin).min(left / a_tin).max(0.0);
    left -= got_tin * a_tin;
    let mut fine = 0.0;
    for kind in Luxury::ALL {
        let a_piece = luxury::price(kind) * hold.asks();
        while hold.fine[kind as usize] > 0 && a_piece <= left && luxury::would_have(world, &world.tribes[t], owner, kind) {
            hold.fine[kind as usize] -= 1;
            world.treasures.chests.entry(owner).or_default().own[kind as usize] += 1.0;
            world.stats.offmap.fine += 1;
            (left, fine) = (left - a_piece, fine + a_piece);
        }
    }
    let coin = left.min(hold.purse);
    left -= coin;
    let mut more = (left / hold.dear).min(hold.grain - eaten).max(0.0);
    if worth::on(world) && more > 0.0 {
        // They take food for the rest only as far as it is worth anything to them, and sell less copper for it.
        let table = worth::table(world, owner);
        let asks = table.asks(more).map_or(f32::INFINITY, |asks| asks.max(more));
        let due = more;
        // Nor does the ship give it for less than what is left of it at home.
        more = asks.min(hold.grain - eaten).min(table.buys(offmap::GETS_HOME));
        left -= if asks <= more { due } else { table.gains(more).min(due) } * hold.dear;
    } else {
        left -= more * hold.dear;
    }

    let worth = lot * each - left;
    let amount = (worth / each).min(lot);
    if amount <= 0.0 {
        return [0.0; 3];
    }
    (hold.purse, hold.grain, hold.tin, hold.room) = (hold.purse - coin, hold.grain - eaten - more, hold.tin - got_tin, hold.room - amount);
    if ores::on(world) {
        ores::tin_for(world, got_tin, &[(owner, 1.0)]);
    } else {
        world.tribes[t].resources[SN] += got_tin;
    }
    let coined = guilds::tribe_has_coinage(world, &world.tribes[t]);
    for (who, part) in [(owner, part), (seller, 1.0 - part)].into_iter().filter(|x| x.1 > 0.0) {
        let paid = part * coin;
        let in_silver = money::on(world) && mining::on(world) && !money::takes_coin(world, who);
        worth::note(world, who, part * more, if in_silver { 0.0 } else { paid }, if in_silver { paid } else { 0.0 });
        if coin > 0.0 {
            offmap::pay(world, t, who, paid, coined);
        }
        if more > 0.0 {
            trade::feed(world, who, members, part * more);
        }
    }
    leaves(world, t, cell, owner, amount, put_by);

    world.stats.offmap.tin += got_tin as f64;
    let tally = &mut world.stats.copper;
    (tally.sold, tally.worth) = (tally.sold + amount as f64, tally.worth + worth as f64);
    tally.for_tin += (got_tin * a_tin) as f64;
    tally.for_fine += fine as f64;
    tally.for_food += ((eaten + more) * hold.dear) as f64;
    tally.for_coin += coin as f64;
    [amount, worth, got_tin]
}

/// The first copper a people sells across the sea is remembered, and so is a greater cargo than ever.
fn tell(world: &mut World, id: u32, amount: f32, whose: &str) {
    let first = world.copper.sellers.is_empty();
    let theirs = world.copper.sellers.insert(id);
    if theirs {
        let tail = if first { ", the first that ever left the island" } else { "" };
        let text = format!("The {} sold copper across the sea, to a ship of {whose}{tail}", people(id));
        world.chronicle(ChronicleKind::Discovery, if first { 3 } else { 2 }, id, text);
    }
    if amount >= GREAT.max(GREATER * world.copper.greatest) {
        world.copper.greatest = amount;
        let text = format!("A ship of {whose} went home from the {} with {amount:.0} measures of copper. Nobody had ever seen so much go on board", people(id));
        world.chronicle(ChronicleKind::Discovery, 2, id, text);
    }
}

// ---- Houses that go there ----

/// A house buys copper in the harbour out of its stake, to take along to a realm with so much `turmoil`. Returns how
/// much, what it cost, and what it fetches there.
pub(crate) fn load(world: &mut World, t: usize, cell: usize, camp: &[SimId], stake: f32, turmoil: f32, marks: &mut Marks) -> [f32; 3] {
    let none = [0.0; 3];
    if !on(world) {
        return none;
    }
    let Some(seller) = trade::treasurer(world, &world.tribes[t], camp) else { return none };
    let local = mining::price(Deposit::Copper) * market::rate(world, cell, market::ore(Deposit::Copper)).max(if worth::on(world) { market::TO_SMELT } else { 1.0 });
    // What was put by for ships goes for no less than they gave.
    let known = world.copper.word.get(&world.tribes[t].id).map_or(0.0, |w| w.paid);
    let [aside, spare] = on_offer(world, t, cell);
    let dear = offmap::dear(turmoil) / offmap::MARKUP;
    let mut lots = sellers(world, camp, seller, [aside, spare]);
    if ores::on(world) {
        lots.retain(|l| money::takes_coin(world, l.0));
    } else {
        lots.reverse();
    }
    let (mut n, mut cost) = (0.0, 0.0);
    for (seller, put_by, there) in lots {
        let each = if put_by || ores::on(world) { local.max(known) } else { local };
        // With more than this on board another measure brings in less than it costs.
        let best = GLUT * ((abroad(0.0, dear) / each).sqrt() - 1.0);
        let lot = there.min(best.min(ROOM.1) - n).min((STAKED * stake - cost) / each);
        if lot < LEAST {
            continue;
        }
        let (owner, part) = owner(world, t, seller, put_by);
        leaves(world, t, cell, owner, lot, put_by);
        let sum = lot * each;
        let mut marked = marks.share(sum / (stake - cost).max(f32::MIN_POSITIVE));
        banking::put(world, Holder::Person(owner), marked.share(part));
        banking::put(world, Holder::Person(seller), marked);
        world.sim_mut(owner).coin += part * lot * each;
        world.sim_mut(seller).coin += (1.0 - part) * lot * each;
        (n, cost) = (n + lot, cost + lot * each);
    }
    world.stats.guilds.coin_traded += cost;
    let tally = &mut world.stats.copper;
    (tally.shipped, tally.bought) = (tally.shipped + n as f64, tally.bought + cost as f64);
    [n, cost, n * abroad(n, dear)]
}

// ---- For those who look on ----

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.copper;
    Year { abroad: (t.sold + t.shipped) as f32, cargoes: t.cargoes, worth: (t.worth + t.bought) as f32 }
}

/// The CSV's columns, and a row of them.
pub(crate) const CSV_HEAD: &str = ",copper_abroad,copper_cargoes,copper_income";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{:.1},{},{:.1}", self.abroad, self.cargoes, self.worth)
    }
}

/// A line for the report, or nothing where nobody beyond the sea wants copper.
pub(crate) fn summary(worlds: &[World]) -> Option<String> {
    let all: Vec<&World> = worlds.iter().filter(|w| on(w)).collect();
    if all.is_empty() {
        return None;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| all.iter().map(|w| f(&w.stats.copper)).sum::<f64>();
    let dug: f64 = all.iter().map(|w| w.stats.mining.mined[CU] as f64).sum();
    let peoples: usize = all.iter().map(|w| w.copper.sellers.len()).sum();
    let gone = sum(&|t| t.sold + t.shipped);
    Some(format!(
        "Copper across the sea: {gone:.0} of {dug:.0} measures dug, sold by {peoples} {}: {:.0} in {:.0} cargoes to foreign ships, worth {:.0} food ({:.0} of it in tin, {:.0} in fine things, {:.0} in food, {:.0} in coin or silver), and {:.0} on board of the houses' own ships, bought for {:.0} coin, {:.0} of it lost; {:.0} woods' worth of charcoal burned to smelt it",
        if peoples == 1 { "people" } else { "peoples" },
        sum(&|t| t.sold), sum(&|t| t.cargoes as f64), sum(&|t| t.worth), sum(&|t| t.for_tin), sum(&|t| t.for_fine), sum(&|t| t.for_food), sum(&|t| t.for_coin),
        sum(&|t| t.shipped), sum(&|t| t.bought), sum(&|t| t.lost), sum(&|t| t.charcoal)
    ))
}

/// For the live view: what the ships of a realm have taken home, or nothing where they don't come for it.
pub(crate) fn shown(world: &World, r: usize) -> String {
    if on(world) { format!(",{:.0}", world.copper.to.get(&r).copied().unwrap_or(0.0)) } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Terrain;
    use crate::mining::Mine;
    use crate::offmap::MARKUP;
    use crate::ships::tests::{HERE, THERE};
    use crate::wild;
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    /// Two tribes of a dozen on either side of a sea, on an island like Cyprus, with woods all over. The first can smelt
    /// copper, and has a chief with a year's food.
    fn world() -> (World, Vec<SimId>) {
        let mut w = crate::ships::tests::world();
        w.cfg = Config { offmap: true, mining: true, fire: true, depletion: true, luxuries: true, levant: true, ..w.cfg };
        w.offmap_rng = SeedableRng::seed_from_u64(1);
        offmap::tests::open_the_sea(&mut w);
        w.land.stock_wild(&mut ChaCha8Rng::seed_from_u64(2));
        w.land.mines.clear();
        for t in 0..2 {
            w.tribes[t].chief = Some(w.tribes[t].members[0]);
        }
        let m = w.tribes[0].members.clone();
        for &id in &m {
            w.sim_mut(id).knows |= tech::with(&[Tech::Copperworking]);
        }
        w.sim_mut(m[0]).store = 12.0;
        (w, m)
    }

    fn ship() -> Hold {
        Hold { tin: 0.0, fine: [0; luxury::COUNT], purse: 100.0, dear: MARKUP, terms: 1.0, room: 20.0, grain: 0.0, cargo_left: crate::ships::Hull::Merchantman.hold() }
    }

    fn woods(w: &World) -> f32 {
        w.land.wild.as_ref().unwrap().stock.iter().map(|s| s[wild::PLANTS]).sum()
    }

    fn lode(cell: usize) -> Mine {
        Mine { cell, kind: Deposit::Copper, initial: 900.0, reserves: 900.0, opened: Some(0), exhausted: false, depth: 1.0, miners: 0, slaves: 0, last_yield: 0.0, rock: true }
    }

    #[test]
    fn a_ship_pays_the_chief_for_what_the_smiths_can_do_without() {
        for coined in [false, true] {
            let (mut w, m) = world();
            w.cfg.guilds = coined;
            for &id in m.iter().filter(|_| coined) {
                w.sim_mut(id).knows |= tech::with(&[Tech::Coinage]);
            }
            w.tribes[0].resources[CU] = 30.0;
            let (spare, before) = (mining::spare_copper(&w, 0), woods(&w));
            assert!(spare > 5.0 && spare < 30.0, "the smiths keep some: {spare}");
            let mut hold = ship();
            let (tin, worth, gain) = sell(&mut w, 0, HERE, &m, &mut hold, 5.0, "the Far");
            let gone = 30.0 - w.tribes[0].resources[CU];
            assert!((gone - spare.min(20.0)).abs() < 1e-3 && (20.0 - hold.room - gone).abs() < 1e-3, "{gone} of {spare}");
            assert!(tin == 0.0 && gain >= 0.0 && worth >= gone * mining::price(Deposit::Copper) - 1e-3, "{worth} {gain}");
            // Nothing is paid that wasn't on board, and all of it comes to the chief, or to the tribe as silver.
            let ag = Deposit::Silver as usize;
            let got = w.sim(m[0]).coin + w.tribes[0].resources[ag] * mining::price(Deposit::Silver);
            assert!((100.0 - hold.purse - worth).abs() < 1e-3 && (got - worth).abs() < 1e-3, "{got} for {worth}");
            assert_eq!(coined, w.tribes[0].resources[ag] == 0.0);
            // It was smelted here.
            assert!(woods(&w) < before && w.stats.copper.charcoal > 0.0 && w.stats.mining.charcoal_burned > 0.0);
            assert!((w.stats.copper.sold - gone as f64).abs() < 1e-3);
            assert!(w.chronicle.iter().any(|e| e.text.contains("the first that ever left the island")));
        }
    }

    #[test]
    fn they_pay_in_tin_in_food_and_in_fine_things_as_well() {
        let (mut w, m) = world();
        w.tribes[0].resources[CU] = 40.0;
        w.sim_mut(m[3]).starvation = 0.5;
        w.sim_mut(m[0]).traits.set(crate::genes::Trait::Ambition, 100.0);
        let mut hold = Hold { tin: 3.0, fine: [1; luxury::COUNT], purse: 2.0, grain: 10.0, ..ship() };
        let eaten = |w: &World| m.iter().map(|&id| w.sim(id).store - w.sim(id).starvation).sum::<f32>();
        let before = eaten(&w);
        let (tin, worth, _) = sell(&mut w, 0, HERE, &m, &mut hold, 2.0, "the Far");
        assert_eq!((tin, hold.tin, w.tribes[0].resources[SN]), (2.0, 1.0, 2.0), "no more than they want");
        let fine: f32 = w.treasures.chests.get(&m[0]).map_or(0.0, |c| c.own.iter().sum());
        assert_eq!(fine as u32, luxury::COUNT as u32 - hold.fine.iter().sum::<u32>());
        assert!(fine > 0.0);
        assert!((eaten(&w) - before - (10.0 - hold.grain)).abs() < 1e-3, "all the food got to somebody");
        let t = &w.stats.copper;
        assert!(hold.grain < 10.0 && (t.for_tin + t.for_fine + t.for_food + t.for_coin - worth as f64).abs() < 1e-2, "{t:?}");
        assert!((t.worth - worth as f64).abs() < 1e-6);
    }

    #[test]
    fn a_measure_fetches_less_where_there_is_much_of_it_or_war_beyond_the_sea() {
        let price = |has: f32, dear: f32| {
            let (mut w, m) = world();
            w.tribes[0].resources[CU] = has;
            hear(&mut w, 0, Demand { wanted: 1.0, paid: 9.0 });
            let mut hold = Hold { dear: MARKUP * dear, ..ship() };
            let (_, worth, _) = sell(&mut w, 0, HERE, &m, &mut hold, 0.0, "the Far");
            worth / (20.0 - hold.room)
        };
        let usual = mining::price(Deposit::Copper);
        assert!(abroad(10.0, 1.0) > abroad(40.0, 1.0) && abroad(10.0, 1.0) > abroad(10.0, 2.0));
        // Those who ask for the moon come down to what it usually goes for.
        assert!((price(20.0, 1.0) - usual).abs() < 1e-3);
        // Where they can't pay even that nobody sells.
        let (mut w, m) = world();
        w.tribes[0].resources[CU] = 60.0;
        assert_eq!(sell(&mut w, 0, HERE, &m, &mut Hold { dear: 5.0 * MARKUP, ..ship() }, 0.0, "the Far").1, 0.0);
        assert_eq!(w.tribes[0].resources[CU], 60.0);
        // Whoever knows what the last one gave asks for more.
        let (mut w, m) = world();
        w.tribes[0].resources[CU] = 20.0;
        hear(&mut w, 0, Demand { wanted: 1.0, paid: 2.0 });
        let mut hold = ship();
        let (_, worth, _) = sell(&mut w, 0, HERE, &m, &mut hold, 0.0, "the Far");
        assert!((worth / (20.0 - hold.room) - 2.0 * ASKS_MORE).abs() < 1e-3);
    }

    #[test]
    fn nobody_sells_what_they_cannot_smelt() {
        let nothing = |spoil: &dyn Fn(&mut World)| {
            let (mut w, m) = world();
            w.tribes[0].resources[CU] = 30.0;
            spoil(&mut w);
            let sold = sell(&mut w, 0, HERE, &m, &mut ship(), 0.0, "the Far");
            sold == (0.0, 0.0, 0.0) && w.tribes[0].resources[CU] == 30.0 && w.stats.copper.sold == 0.0
        };
        assert!(nothing(&|w| w.land.wild.as_mut().unwrap().stock.iter_mut().for_each(|s| s[wild::PLANTS] = 0.1)), "no wood");
        assert!(nothing(&|w| w.sims.iter_mut().for_each(|s| s.knows = 0)), "nobody knows how");
        assert!(nothing(&|w| w.cfg.levant = false));
        assert!(!nothing(&|_| ()));
    }

    #[test]
    fn the_woods_by_the_mines_go_first() {
        let (mut w, m) = world();
        let far = HERE - 16;
        w.land.mines = vec![lode(far)];
        w.land.owner[far] = w.tribes[0].id;
        w.tribes[0].cells.push(far);
        w.tribes[0].resources[CU] = 30.0;
        let at = |w: &World, c: usize| w.land.wild.as_ref().unwrap().stock[c][wild::PLANTS];
        let around = |w: &World| w.land.neighbours(far).into_iter().chain([far]).map(|c| at(w, c)).sum::<f32>();
        let before = (around(&w), at(&w, HERE));
        sell(&mut w, 0, HERE, &m, &mut ship(), 0.0, "the Far");
        assert!((before.0 - around(&w) - w.stats.copper.charcoal as f32).abs() < 1e-3 && w.stats.copper.charcoal > 0.0);
        assert_eq!(at(&w, HERE), before.1, "the harbour's own stand");
    }

    #[test]
    fn word_of_what_ships_pay_sends_people_down_the_mine() {
        // Hills by the camp, and smiths who have all they want.
        let dug = |news: Option<Demand>| {
            let (mut w, m) = world();
            w.land.terrain[HERE] = Terrain::Hills;
            w.land.mines = vec![lode(HERE)];
            w.tribes[0].resources[CU] = 60.0;
            w.activate(0);
            if let Some(news) = news {
                hear(&mut w, 0, news);
            }
            let before = w.sim(m[0]).store;
            mining::month(&mut w);
            let more = w.tribe.resources[CU] - 60.0;
            assert!((900.0 - w.land.mines[0].reserves - more).abs() < 1e-3, "out of the ground, and into the store");
            assert!((aside(&w, 0) - more).abs() < 1e-3, "all of it for ships");
            (more, before - w.sim(m[0]).store)
        };
        assert_eq!(dug(None), (0.0, 0.0));
        let (more, wages) = dug(Some(Demand { wanted: 10.0, paid: 9.0 }));
        assert!(more > 0.0 && wages > 0.0, "{more} for {wages}");
        assert_eq!(dug(Some(Demand { wanted: 10.0, paid: 1.0 })), (0.0, 0.0), "not worth a wage");
    }

    #[test]
    fn what_is_put_by_for_ships_is_kept_from_smiths_and_neighbours_until_nobody_looks_for_one() {
        let (mut w, _) = world();
        let blade = [tech::Artifact::CopperWeapon];
        w.tribes[0].resources[CU] = 5.0;
        hear(&mut w, 0, Demand { wanted: 6.0, paid: 3.0 });
        assert!(mining::can_forge(&w, Some(0), HERE, &blade));
        put_by(&mut w, 0, 4.5);
        assert!(!mining::can_forge(&w, Some(0), HERE, &blade));
        assert_eq!(mining::dealings(&w, 0).0[CU], 0.0);
        assert!(mining::dealings(&w, 0).1[CU] >= 1.5, "and they would buy the rest");
        // Thieves had most of it.
        w.tribes[0].resources[CU] = 2.0;
        month(&mut w);
        assert_eq!(aside(&w, 0), 2.0);
        for _ in 0..12 * 30 {
            month(&mut w);
        }
        assert!(aside(&w, 0) == 0.0 && w.copper.word.is_empty());
        assert!(mining::can_forge(&w, Some(0), HERE, &blade));
        assert_eq!(w.tribes[0].resources[CU], 2.0, "and none of it is lost");
    }

    #[test]
    fn those_inland_hear_of_it_from_the_port_and_go_on_selling_to_it() {
        let (mut w, _) = world();
        // The second people live out of sight of the sea, by a lode, and know how to dig it.
        let inland = THERE + 1;
        for id in w.tribes[1].members.clone() {
            let s = w.sim_mut(id);
            (s.camp, s.knows) = (inland, tech::with(&[Tech::Copperworking]));
        }
        assert!(offmap::has_harbour(&w, 0) && !offmap::has_harbour(&w, 1));
        w.land.owner[inland] = w.tribes[1].id;
        w.land.mines = vec![lode(inland)];
        let chief = w.tribes[1].members[0];
        w.sim_mut(chief).store = 40.0;
        (w.tribes[0].resources[CU], w.tribes[1].resources[CU]) = (30.0, 60.0);
        let digs = |w: &mut World| {
            w.activate(1);
            mining::month(w);
            w.activate(1);
            assert_eq!(aside(w, 1), 0.0, "none of it is kept from anyone");
            std::mem::replace(&mut w.tribes[1].resources[CU], 60.0) - 60.0
        };
        mining::ship(&mut w, Deposit::Copper, 5.0, (1, 0), None);
        assert_eq!(heard(&w, 1), 0.0, "the port has heard nothing either");
        w.tribes[1].resources[CU] = 60.0;
        assert_eq!(digs(&mut w), 0.0, "they have all they want");
        let offers = mining::dealings(&w, 1);
        hear(&mut w, 0, Demand { wanted: 100.0, paid: 9.0 });
        mining::ship(&mut w, Deposit::Copper, 5.0, (1, 0), None);
        w.tribes[1].resources[CU] = 60.0;
        assert_eq!(heard(&w, 1), HEARSAY * 100.0);
        let usual = mining::price(Deposit::Copper);
        assert!(pays(&w, 1, usual) && !pays(&w, 1, usual + 0.1), "what they were paid, not what ships pay the port");
        assert_eq!(digs(&mut w), 0.0, "which is less than a wage");
        // Copper has got dear in the port.
        let mut rates = [1.0; market::WARES];
        rates[market::ore(Deposit::Copper)] = 3.0;
        w.rates.insert(HERE, rates);
        w.market_of.insert(HERE, HERE);
        mining::ship(&mut w, Deposit::Copper, 5.0, (1, 0), None);
        w.tribes[1].resources[CU] = 60.0;
        assert_eq!(mining::dealings(&w, 1), offers, "as much to sell as before, and nothing to buy");
        assert!(open(&w, 1) == 0.0 && aside(&w, 0) == 10.0, "the port keeps it for ships");
        assert!(digs(&mut w) > 0.0);
        // Nor does a people that has left the sea keep any for ships.
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).camp = HERE - 1;
        }
        month(&mut w);
        assert_eq!((open(&w, 0), aside(&w, 0)), (0.0, 0.0));
    }

    /// The chief lives inland, and somebody else has most say in the harbour. Returns the people there.
    fn chief_away(w: &mut World, m: &[SimId]) -> Vec<SimId> {
        w.sim_mut(m[0]).camp = HERE - 1;
        w.sim_mut(m[4]).rank = 2.0;
        w.cfg.guilds = true;
        for &id in m {
            w.sim_mut(id).knows |= tech::with(&[Tech::Coinage]);
        }
        m[1..].to_vec()
    }

    #[test]
    fn a_chief_inland_is_paid_for_what_was_put_by_and_whoever_sells_it_has_a_cut() {
        for put in [0.0, 10.0] {
            let (mut w, m) = world();
            let port = chief_away(&mut w, &m);
            w.tribes[0].resources[CU] = 10.0;
            put_by(&mut w, 0, put);
            let spare = mining::spare_copper(&w, 0).max(0.0);
            let mut hold = ship();
            let (_, worth, _) = sell(&mut w, 0, HERE, &port, &mut hold, 0.0, "the Far");
            let [chiefs, sellers] = [m[0], m[4]].map(|id| w.sim(id).coin);
            assert!((chiefs + sellers - worth).abs() < 1e-3 && worth > 0.0, "{chiefs} {sellers} {worth}");
            if put > 0.0 {
                assert!(spare == 0.0 && (chiefs - (1.0 - CUT) * worth).abs() < 1e-3, "{chiefs} of {worth}");
            } else {
                assert_eq!(chiefs, 0.0, "the rest is sold as it always was");
            }
            // The same with a house.
            let (mut w, m) = world();
            let port = chief_away(&mut w, &m);
            w.tribes[0].resources[CU] = 10.0;
            put_by(&mut w, 0, put);
            let [_, cost, _] = load(&mut w, 0, HERE, &port, 40.0, 0.0, &mut Marks::default());
            assert!((w.sim(m[0]).coin - if put > 0.0 { (1.0 - CUT) * cost } else { 0.0 }).abs() < 1e-3 && cost > 0.0);
            assert!((w.sim(m[0]).coin + w.sim(m[4]).coin - cost).abs() < 1e-3);
        }
    }

    #[test]
    fn the_hungry_of_the_harbour_eat_first_whoever_they_belong_to() {
        let (mut w, m) = world();
        w.tribes[0].resources[CU] = 30.0;
        for (id, hunger) in [(m[5], 0.5), (m[7], 0.9)] {
            w.sim_mut(id).starvation = hunger;
        }
        let store = w.sim(m[0]).store;
        let mut hold = Hold { grain: 1.0, purse: 0.0, ..ship() };
        sell(&mut w, 0, HERE, &m, &mut hold, 0.0, "the Far");
        assert!(w.sim(m[7]).starvation.abs() < 1e-5 && (w.sim(m[5]).starvation - 0.4).abs() < 1e-5, "the hungriest before the others");
        assert_eq!((w.sim(m[0]).store, hold.grain), (store, 0.0));
        assert!((w.stats.copper.for_food - MARKUP as f64).abs() < 1e-5);
    }

    #[test]
    fn a_house_gives_no_less_than_ships_do_for_what_was_put_by() {
        let price = |paid: f32, put: f32| {
            let (mut w, m) = world();
            w.tribes[0].resources[CU] = 10.0;
            hear(&mut w, 0, Demand { wanted: 10.0, paid });
            put_by(&mut w, 0, put);
            let [n, cost, fetches] = load(&mut w, 0, HERE, &m, 80.0, 0.0, &mut Marks::default());
            assert!(n == 0.0 || fetches > cost && (w.stats.copper.bought - cost as f64).abs() < 1e-6);
            if n > 0.0 { cost / n } else { 0.0 }
        };
        let usual = mining::price(Deposit::Copper);
        assert!((price(2.5, 10.0) - 2.5).abs() < 1e-3);
        assert!((price(0.5, 10.0) - usual).abs() < 1e-3 && (price(2.5, 0.0) - usual).abs() < 1e-3);
        assert_eq!(price(ABROAD * usual, 10.0), 0.0, "there is nothing in it for the house");
    }

    #[test]
    fn the_first_tin_is_told_of_though_it_went_for_copper() {
        let (mut w, _) = world();
        w.stats.offmap.stops = 1;
        w.tribes[0].resources[CU] = 30.0;
        let mut hold = Hold { tin: 5.0, ..ship() };
        offmap::tests::lies_at(&mut w, 0, HERE, &mut hold);
        assert!(w.stats.copper.for_tin > 0.0 && w.stats.offmap.tin > 0.0);
        let told = |w: &World| w.chronicle.iter().filter(|e| e.text.contains("the first tin that ever came over the sea")).count();
        assert_eq!(told(&w), 1);
        w.month += 12 * 60;
        w.tribes[0].resources = [0.0; Deposit::COUNT];
        w.tribes[0].resources[CU] = 30.0;
        offmap::tests::lies_at(&mut w, 0, HERE, &mut Hold { tin: 5.0, ..ship() });
        assert_eq!(told(&w), 1, "only once");
    }

    #[test]
    fn copper_draws_ships_to_the_ports_that_sell_it() {
        let calls = |has: f32| {
            let (mut w, _) = world();
            for m in 0..12 * 40 {
                w.month = m;
                w.tribes[0].resources = [0.0; Deposit::COUNT];
                w.tribes[0].resources[CU] = has;
                w.land.wild.as_mut().unwrap().stock.iter_mut().for_each(|s| s[wild::PLANTS] = 1.0);
                offmap::tests::ships_call(&mut w);
            }
            (w.stats.offmap.calls, w.stats.copper.sold)
        };
        let (none, some) = (calls(0.0), calls(40.0));
        assert!(none.1 == 0.0 && some.1 > 100.0 && some.0 as f32 > 1.5 * none.0 as f32, "{none:?} {some:?}");
    }

    #[test]
    fn there_is_much_copper_in_the_hills_inland() {
        let count = |w: &World, kind: Deposit| w.land.mines.iter().filter(|m| m.kind == kind).count();
        for seed in 0..8 {
            let [w, plain] = [true, false].map(|levant| World::new(Config { levant, ..Config::default() }, seed));
            assert!(count(&w, Deposit::Copper) >= 24 && count(&plain, Deposit::Copper) <= 14, "seed {seed}");
            assert!(count(&w, Deposit::Tin) == 0 && count(&w, Deposit::Silver) <= 4);
            let lodes: Vec<&Mine> = w.land.mines.iter().filter(|m| m.kind == Deposit::Copper).collect();
            assert!(lodes.iter().all(|m| matches!(w.land.terrain[m.cell], Terrain::Hills | Terrain::Mountain) && m.reserves >= 800.0));
            let inland = lodes.iter().filter(|m| !w.land.is_coastal(m.cell)).count();
            assert!(2 * inland > lodes.len(), "seed {seed}: {inland} of {}", lodes.len());
            // Alone in the world it has tin of its own, and nobody comes for copper.
            let alone = World::new(Config { offmap: false, ..Config::default() }, seed);
            assert!(count(&alone, Deposit::Tin) > 0 && !on(&alone));
            // A small map has a few as well.
            for grid in [6, 8] {
                let small = World::new(Config { grid, across_km: 32.0, founding_tribes: 2, ..Config::default() }, seed);
                let high = small.land.terrain.iter().filter(|t| matches!(t, Terrain::Hills | Terrain::Mountain)).count();
                assert!(count(&small, Deposit::Copper) >= high.min(3), "seed {seed}, {grid}");
            }
        }
    }

    #[test]
    fn what_the_smiths_mean_to_work_leaves_room_for_the_ships() {
        let (mut w, m) = world();
        w.cfg = Config { own_metal: true, emergent_money: true, free_prices: true, guilds: true, trade: true, ..w.cfg };
        assert!(ores::on(&w));
        let (smith, id) = (m[1], w.tribes[0].id);
        (w.sim_mut(smith).role, w.sim_mut(smith).retainer_of) = (Some(crate::specialists::Role::Smith), Some(m[0]));
        w.sim_mut(smith).purse.ore[CU] = 1.0;
        hear(&mut w, id, Demand { wanted: 4.0, paid: 9.0 });
        let wanted = wanted(&w, id);
        ores::dawn(&mut w);
        assert!(ores::had(&w, id)[CU] == 1.0 && ores::to_ship(&w, id) == 0.0);
        assert!((open(&w, id) - wanted).abs() < 1e-5 && (news(&w, id).0 - wanted).abs() < 1e-5);
        // What is over once someone has seen to a blade of their own is as good as on board.
        let blade = mining::recipe(&w, crate::tech::Artifact::CopperWeapon).0[CU];
        w.sim_mut(m[2]).purse.ore[CU] = blade + 1.5;
        ores::dawn(&mut w);
        assert!((open(&w, id) - (wanted - 1.5)).abs() < 1e-5, "{}", open(&w, id));
    }

    #[test]
    fn there_is_none_of_it_with_the_switch_off() {
        let mut w = World::new(Config { grid: 8, years: 5, levant: false, ..Config::default() }, 11);
        w.run();
        assert!(!on(&w) && w.stats.copper == Tally::default() && w.copper.word.is_empty() && w.copper.aside.is_empty());
        assert!(summary(std::slice::from_ref(&w)).is_none() && shown(&w, 0).is_empty());
        let rng = w.offmap_rng.clone();
        assert_eq!(lade(&mut w, 1.0), [0.0; 3]);
        assert!(w.offmap_rng == rng, "nobody drew from it");
        assert!(!Config::bare().levant && Config::default().levant);
    }
}
