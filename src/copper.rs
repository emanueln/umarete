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
//! free miner is paid for it who costs more than it fetches. Merchant houses take copper
//! along on their own voyages. All the rest follows from what there was before: ships come back to
//! ports that did well by them (see `offmap`), and what a chief has got for it is there to be envied, stolen and taxed.
//!
//! With `--no-levant`, `--no-offmap` or `--no-mining` there is none of this, and nothing here is asked. It
//! rolls on `World::offmap_rng`, for what a ship has room for and has brought to pay with.

use crate::guilds;
use crate::levant;
use crate::luxury::{self, Luxury};
use crate::market;
use crate::mining::{self, Deposit};
use crate::offmap::{self, Hold};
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
    /// By tribe id.
    word: BTreeMap<u32, Demand>,
    /// What each has put by for the next ship, out of `Tribe::resources`.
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
    (wanted(world, tribe) - aside(world, tribe)).max(0.0)
}

/// A tribe puts some more by for them.
pub(crate) fn put_by(world: &mut World, tribe: u32, amount: f32) {
    *world.copper.aside.entry(tribe).or_default() += amount;
}

/// Whether what the ships pay is worth it to someone who gives so much food for each measure dug.
pub(crate) fn pays(world: &World, tribe: u32, cost: f32) -> bool {
    world.copper.word.get(&tribe).is_some_and(|w| w.paid >= cost)
}

/// Months go by, and people forget. What was put by for ships goes to the smiths when none are looked for any more, and
/// there is no more of it than thieves have left.
pub(crate) fn month(world: &mut World) {
    for w in world.copper.word.values_mut() {
        w.wanted *= FADES;
    }
    world.copper.word.retain(|_, w| w.wanted >= FORGOTTEN);
    let mut aside = std::mem::take(&mut world.copper.aside);
    aside.retain(|&id, kept| {
        let has = world.tribe_index(id).filter(|_| world.copper.word.contains_key(&id)).map_or(0.0, |t| world.tribes[t].resources[CU]);
        *kept = kept.min(has);
        *kept > 0.0
    });
    world.copper.aside = aside;
}

/// A people hears what ships would take, and for how much.
fn hear(world: &mut World, tribe: u32, news: Demand) {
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
    let from = world.tribes[from].id;
    if HEARSAY * theirs.wanted > wanted(world, from) {
        let news = Demand { wanted: HEARSAY * theirs.wanted, paid: HEARSAY * theirs.paid };
        world.copper.word.insert(from, news);
    }
}

// ---- What there is to sell ----

/// What the tribe at `t` could sell from a camp: what its smiths don't need, as long as someone knows how to smelt it
/// and there is wood for that.
fn on_offer(world: &World, t: usize, cell: usize) -> f32 {
    if !smelters(world, t) {
        return 0.0;
    }
    let aside = aside(world, world.tribes[t].id).min(world.tribes[t].resources[CU]);
    (aside + mining::spare_copper(world, t).max(0.0)).min(mining::could_smelt(world, t, cell))
}

fn smelters(world: &World, t: usize) -> bool {
    world.tribe_population(&world.tribes[t]).any(|s| s.alive && s.is_adult() && tech::knows(s.knows, Tech::Copperworking))
}

/// Someone sells copper from a camp across the sea: it is smelted, and gone from the island.
fn leaves(world: &mut World, t: usize, cell: usize, amount: f32) {
    world.tribes[t].resources[CU] = (world.tribes[t].resources[CU] - amount).max(0.0);
    if let Some(kept) = world.copper.aside.get_mut(&world.tribes[t].id) {
        *kept = (*kept - amount).max(0.0);
    }
    world.stats.copper.charcoal += mining::smelt_copper(world, t, cell, amount) as f64;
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
    let offer = on_offer(world, t, cell);
    let has = offer.min(hold.room);
    let dear = hold.dear / offmap::MARKUP;
    let top = abroad(if has >= LEAST { offer } else { 0.0 }, dear);
    if has < LEAST {
        // They ask for it all the same.
        let wanted = hold.room.min((hold.purse + hold.grain) / top);
        hear(world, id, Demand { wanted, paid: top });
        return none;
    }
    // The least they take: what it usually goes for, or with free prices what they would sooner keep it than sell it for.
    let usual = mining::price(Deposit::Copper) * if worth::on(world) { market::TO_SMELT } else { 1.0 };
    let before = world.copper.word.get(&id).map_or(0.0, |w| ASKS_MORE * w.paid);
    let first = (mining::price(Deposit::Copper) * market::rate(world, cell, market::ore(Deposit::Copper))).max(before).max(usual);
    let asks = (0..HAGGLES).map(|step| first + (usual - first) * step as f32 / (HAGGLES - 1) as f32);
    let Some(each) = asks.into_iter().find(|&a| a <= top) else { return none };

    // Whoever is hungry takes food first. What nobody has a use for comes last.
    let mut left = has * each;
    let hungry: f32 = members.iter().map(|&m| world.sim(m)).filter(|s| s.alive).map(|s| s.starvation.max(0.0)).sum();
    let mut food = (left / hold.dear).min(hold.grain).min(hungry);
    left -= food * hold.dear;
    let a_tin = mining::price(Deposit::Tin) * hold.dear;
    let got_tin = tin.min(hold.tin).min(left / a_tin).max(0.0);
    left -= got_tin * a_tin;
    let mut fine = 0.0;
    for kind in Luxury::ALL {
        let a_piece = luxury::price(kind) * hold.dear;
        while hold.fine[kind as usize] > 0 && a_piece <= left && luxury::would_have(world, &world.tribes[t], seller, kind) {
            hold.fine[kind as usize] -= 1;
            world.treasures.chests.entry(seller).or_default().own[kind as usize] += 1.0;
            world.stats.offmap.fine += 1;
            (left, fine) = (left - a_piece, fine + a_piece);
        }
    }
    let coin = left.min(hold.purse);
    left -= coin;
    if worth::on(world) {
        // They take food for the rest only as far as it is worth anything to them, and sell less copper for it.
        let table = worth::table(world, seller).with(food);
        let due = left / hold.dear;
        let more = table.asks(due).map_or(hold.grain - food, |asks| asks.max(due)).min(hold.grain - food).max(0.0);
        (food, left) = (food + more, left - more.min(table.gains(more)) * hold.dear);
        left = if left < 1e-3 * has * each { 0.0 } else { left };
    } else {
        let more = (left / hold.dear).min(hold.grain - food);
        (food, left) = (food + more, left - more * hold.dear);
    }

    let worth = has * each - left;
    let amount = (worth / each).min(has);
    if amount <= 0.0 {
        return none;
    }
    (hold.purse, hold.grain, hold.tin, hold.room) = (hold.purse - coin, hold.grain - food, hold.tin - got_tin, hold.room - amount);
    world.tribes[t].resources[SN] += got_tin;
    worth::note(world, seller, food, coin);
    if coin > 0.0 {
        let coined = guilds::tribe_has_coinage(world, &world.tribes[t]);
        offmap::pay(world, t, seller, coin, coined);
    }
    if food > 0.0 {
        trade::feed(world, seller, members, food);
    }
    leaves(world, t, cell, amount);
    // What it would have taken had there been more.
    let wanted = amount + hold.room.min((hold.purse + hold.grain) / each);
    hear(world, id, Demand { wanted, paid: each });

    world.stats.offmap.tin += got_tin as f64;
    let tally = &mut world.stats.copper;
    (tally.sold, tally.cargoes, tally.worth) = (tally.sold + amount as f64, tally.cargoes + 1, tally.worth + worth as f64);
    tally.for_tin += (got_tin * a_tin) as f64;
    tally.for_fine += fine as f64;
    tally.for_food += (food * hold.dear) as f64;
    tally.for_coin += coin as f64;
    tell(world, id, amount, whose);
    (got_tin, worth, amount * (top - each))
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
pub(crate) fn load(world: &mut World, t: usize, cell: usize, camp: &[SimId], stake: f32, turmoil: f32) -> [f32; 3] {
    let none = [0.0; 3];
    if !on(world) {
        return none;
    }
    let Some(seller) = trade::treasurer(world, &world.tribes[t], camp) else { return none };
    let each = mining::price(Deposit::Copper) * market::rate(world, cell, market::ore(Deposit::Copper)).max(if worth::on(world) { market::TO_SMELT } else { 1.0 });
    let dear = offmap::dear(turmoil) / offmap::MARKUP;
    // With more than this on board they would make less in all.
    let best = GLUT * ((abroad(0.0, dear) / each).sqrt() - 1.0);
    let n = on_offer(world, t, cell).min(ROOM.1).min(STAKED * stake / each).min(best);
    let there = abroad(n, dear);
    if n < LEAST {
        return none;
    }
    leaves(world, t, cell, n);
    world.sim_mut(seller).coin += n * each;
    world.stats.guilds.coin_traded += n * each;
    world.stats.copper.shipped += n as f64;
    [n, n * each, n * there]
}

// ---- For those who look on ----

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.copper;
    Year { abroad: (t.sold + t.shipped) as f32, cargoes: t.cargoes, worth: t.worth as f32 }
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
        "Copper across the sea: {gone:.0} of {dug:.0} measures dug, sold by {peoples} {}: {:.0} in {:.0} cargoes to foreign ships, worth {:.0} food ({:.0} of it in tin, {:.0} in fine things, {:.0} in food, {:.0} in coin or silver), and {:.0} on board of the houses' own ships, {:.0} of it lost; {:.0} woods' worth of charcoal burned to smelt it",
        if peoples == 1 { "people" } else { "peoples" },
        sum(&|t| t.sold), sum(&|t| t.cargoes as f64), sum(&|t| t.worth), sum(&|t| t.for_tin), sum(&|t| t.for_fine), sum(&|t| t.for_food), sum(&|t| t.for_coin),
        sum(&|t| t.shipped), sum(&|t| t.lost), sum(&|t| t.charcoal)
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
        Hold { tin: 0.0, fine: [0; luxury::COUNT], purse: 100.0, dear: MARKUP, room: 20.0, grain: 0.0 }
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
    fn those_inland_hear_of_it_from_the_port_they_sell_to() {
        let (mut w, _) = world();
        (w.tribes[0].resources[CU], w.tribes[1].resources[CU]) = (0.0, 30.0);
        mining::ship(&mut w, Deposit::Copper, 5.0, (1, 0), None);
        assert_eq!(wanted(&w, 1), 0.0, "the port has heard nothing either");
        hear(&mut w, 0, Demand { wanted: 10.0, paid: 3.0 });
        mining::ship(&mut w, Deposit::Copper, 5.0, (1, 0), None);
        assert_eq!((w.tribes[0].resources[CU], w.tribes[1].resources[CU]), (10.0, 20.0));
        assert!((wanted(&w, 1) - 7.0).abs() < 1e-4);
        assert!(aside(&w, 0) > 0.0 && aside(&w, 0) <= 5.0);
    }

    #[test]
    fn a_house_takes_copper_along_and_pays_for_it_at_home() {
        let (mut w, m) = world();
        w.tribes[0].resources[CU] = 30.0;
        let [n, cost, fetches] = load(&mut w, 0, HERE, &m, 40.0, 0.0);
        assert!(n > 0.0 && cost <= STAKED * 40.0 + 1e-3 && fetches > cost, "{n} {cost} {fetches}");
        assert!((w.sim(m[0]).coin - cost).abs() < 1e-3 && (30.0 - w.tribes[0].resources[CU] - n).abs() < 1e-3);
        assert!(w.stats.copper.charcoal > 0.0);
        assert_eq!(load(&mut w, 1, THERE, &m, 40.0, 0.0)[0], 0.0, "those have none");
        w.tribes[0].resources[CU] = 30.0;
        let [less, _, war] = load(&mut w, 0, HERE, &m, 40.0, 1.0);
        assert!(war / less < 0.5 * fetches / n, "with war over there it hardly pays: {less} for {war}");
    }

    #[test]
    fn copper_draws_ships_to_the_ports_that_sell_it() {
        let calls = |has: f32| {
            let (mut w, _) = world();
            offmap::tests::open_the_sea(&mut w);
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
