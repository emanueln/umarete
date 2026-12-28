//! Whose the metal and the salt are.
//!
//! Every measure of copper, tin, iron, silver and salt belongs to somebody. It lies in their purse with whatever else
//! they were paid in (see `money`), and leaves it when they use it, sell it, give it away or lose it. A people has
//! nothing put by but what its people have.
//!
//! **Digging.** Whoever goes down a mine goes because it is worth it to them. They think of what they need themselves, of
//! what those around them asked for last month and nobody had, of what the ships pay, and of whether others would take it
//! from them; and against that of the food they won't find meanwhile, the sweat, and the roof. As one after another goes
//! there is less left to dig for, and so not everybody does. What they get out is theirs where the land is nobody's or
//! everybody's. Whoever has most of the fields on it has a part of what comes out from under them, and a chief who takes
//! tribute has a part of this as well. Either may pay for the work instead and keep what is dug, if it is worth more to them
//! than to whoever digs. The bound dig for those who hold them, who send them if that brings more than they do otherwise.
//!
//! **Making things.** Whoever has something made brings the metal for it: their own or their spouse's, or else what the
//! smith or anyone else at the camp will sell them. A smith, and whoever feeds one, buys some to have it at hand, a chief
//! what it takes to arm those who follow them, and whoever has most say in a harbour what the ships will take. A thing that
//! wears out leaves its scrap to whoever had it.
//!
//! **Salt** keeps the food of whoever has it. Those who live off another's store put theirs in there, as they do with
//! what they bring home to eat. That is the only thing here that is shared: metal belongs to whoever dug it even where all the food is pooled,
//! and a head who pools it pays for the tools of those who can't.
//!
//! No rolls are made here but those for the roof (see `mining`). `--no-own-metal` puts it all back on one pile for each
//! people, and so does anything without which there are no purses.

use crate::camp::{self, NO_CAMP};
use crate::banking;
use crate::copper;
use crate::land::NO_OWNER;
use crate::luxury;
use crate::market;
use crate::marriage;
use crate::mining::{self, BOUND_TIME, Deposit, FREE_TIME, MOST_MINERS, NO_ORE, Ores, REACH};
use crate::money::{self, Kind};
use crate::nobility;
use crate::offmap;
use crate::politics;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::steel;
use crate::tech::{self, Artifact, Knowledge};
use crate::tools;
use crate::trade;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::worth;
use std::collections::{BTreeMap, BTreeSet};

const CU: usize = Deposit::Copper as usize;
const SN: usize = Deposit::Tin as usize;
const AG: usize = Deposit::Silver as usize;
const SALT: usize = Deposit::Salt as usize;

/// Less than this nobody bothers with.
const PINCH: f32 = 0.02;
/// Blades, and sets of tools, that a smith likes to have the metal for, and most followers that a chief buys metal for at a time.
const BENCH: f32 = 2.0;
const TO_ARM: usize = 4;
/// Share of the fields on a parcel from which someone has a say in what is dug there, and the part of it that is theirs.
const LANDED: f32 = 0.2;
const RENT: f32 = 0.25;
/// What people count on having for what was asked for and nobody has paid for yet, and what someone hired gets at least next to what
/// they would have had otherwise.
const LIKELY: f32 = 0.8;
const WORTH_IT: f32 = 1.1;
/// Months of food that people would give for not being buried alive.
const DEAR_LIFE: f32 = 100.0;
/// Share of their food that someone puts into metal or salt in a month.
const PART: f32 = 0.1;
/// How many people someone asks for a kind of metal, those first who have most, before they give up.
const ASKS: usize = 3;
/// Measures that a raider carries off at most.
const CARRIES: f32 = 2.0;
/// Coin that someone has struck in a month at most, and the part of what that gains them which the chief has.
const STRIKES: f32 = 4.0;
const SEIGNIORAGE: f32 = 0.5;

/// On what terms someone digs: for themselves, for a wage, or because they are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Terms {
    Own,
    Hired(SimId),
    Held(SimId),
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// What came over the sea, what was used up in one way or another or sold to ships, and what was lost: to the damp, on the way,
    /// with the last of a people, or given to the gods (see `sacrifice`).
    pub brought: [f64; Deposit::COUNT],
    pub used: [f64; Deposit::COUNT],
    pub lost: [f64; Deposit::COUNT],
    /// Months spent digging by people on their own account, for a wage, and by the bound.
    pub months: [f64; 3],
    /// What whoever dug had of it by worth, and those with fields there, chiefs for their part, those who paid for it, and holders.
    pub got: [f64; 5],
    /// Wages paid, in months of food.
    pub wages: f64,
    /// What was bought at a camp, and what of that for something that was being made.
    pub bought: f64,
    pub for_making: f64,
    /// Copper sold to ships and houses, by chiefs and by others.
    pub abroad: [f64; 2],
    /// Months that a store was salted, and that anyone had one.
    pub salted: u32,
    pub stores: u32,
}

/// Where things stand at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    months: [f32; 3],
    wages: f32,
    /// What there is by worth, and which share of it chiefs have and the richest tenth of the grown-ups.
    held: f32,
    chiefs: f32,
    top: f32,
    taken: [f32; 2],
    abroad: [f32; 2],
}

/// What someone has a use for: to sell on or work into things, and for something of their own.
#[derive(Clone, Copy, Debug, Default)]
struct Wants {
    stock: Ores,
    own: Ores,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// Who has a use for how much metal, as of the start of the month.
    wants: BTreeMap<SimId, Wants>,
    /// Who at each camp had any metal or salt when somebody last looked.
    holders: BTreeMap<usize, Vec<SimId>>,
    /// What those of each camp of a tribe are still short of this month.
    short: BTreeMap<(u32, usize), Ores>,
    /// What was asked for and nobody had, by market, or by camp where there is none.
    asked: BTreeMap<(usize, usize), f32>,
    /// Who buys copper for the ships in each people, and how much more. What each people has at all, and what copper its own have no use for, as of
    /// the start of the month.
    harbours: BTreeMap<u32, (SimId, f32)>,
    held: BTreeMap<u32, Ores>,
    to_ship: BTreeMap<u32, f32>,
    /// Peoples whose chief has had a part of what is dug.
    claimed: BTreeSet<u32>,
}

pub fn on(world: &World) -> bool {
    world.cfg.own_metal && mining::on(world) && money::on(world)
}

/// How much of a kind someone has.
pub(crate) fn holds(s: &Sim, k: usize) -> f32 {
    s.purse.ore[k].max(0.0)
}

fn add(world: &mut World, id: SimId, k: usize, n: f32) {
    let has = &mut world.holdings_mut(id).purse.ore[k];
    *has = (*has + n).max(0.0);
}

/// Everything the people of a tribe have between them.
pub(crate) fn held(world: &World, tribe: &Tribe) -> Ores {
    let mut all = NO_ORE;
    for s in tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive) {
        all.iter_mut().zip(s.purse.ore).for_each(|(sum, n)| *sum += n);
    }
    all
}

// ---- The books ----

/// Someone's metal or salt is used up, or lost.
pub(crate) fn used(world: &mut World, kind: Deposit, n: f32) {
    if on(world) {
        world.stats.ores.used[kind as usize] += n as f64;
    }
}

pub(crate) fn lost(world: &mut World, kind: Deposit, n: f32) {
    if on(world) {
        world.stats.ores.lost[kind as usize] += n as f64;
    }
}

/// It came over the sea, and is someone's now.
pub(crate) fn brought(world: &mut World, kind: Deposit, n: f32) {
    if on(world) {
        world.stats.ores.brought[kind as usize] += n as f64;
    }
}

// ---- Who has a use for it ----

fn free(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month)
}

/// The best weapon and the best tools of metal that people who know so much can make.
fn best(world: &World, k: Knowledge) -> [Option<Artifact>; 2] {
    let known = |a: &Artifact| tech::knows(k, a.tech());
    let blade = steel::ladder(world).iter().rev().copied().find(known).filter(|_| world.cfg.war_prep);
    [blade, tools::TIERS.iter().rev().map(|t| t.artifact).find(known).filter(|_| tools::on(world))]
}

fn add_up(sum: &mut Ores, of: Ores, times: f32) {
    sum.iter_mut().zip(of).for_each(|(sum, n)| *sum += times * n);
}

/// Who would do what with metal this month. All tribes are in their places.
pub(crate) fn dawn(world: &mut World) {
    if !on(world) {
        return;
    }
    let last = std::mem::take(&mut world.ores);
    let mut state = State { asked: last.asked, claimed: last.claimed, ..State::default() };
    for tribe in world.tribes.iter() {
        let grown: Vec<&Sim> = tribe.members.iter().filter(|&&m| free(world, m)).map(|&m| world.sim(m)).collect();
        let mut crafts: BTreeMap<usize, Knowledge> = BTreeMap::new();
        for s in &grown {
            *crafts.entry(s.camp).or_default() |= s.knows;
        }
        let crafts: BTreeMap<usize, [Option<Artifact>; 2]> = crafts.into_iter().map(|(camp, k)| (camp, best(world, k))).collect();
        let mut to_arm = 0;
        for s in &grown {
            let [blade, set] = crafts[&s.camp];
            let blade = blade.filter(|&a| specialists::goes_to_war(s) && tech::lacks(world, &s.goods, a));
            if let Some(a) = set.filter(|&a| tools::wanted(world, s, a)).or(blade) {
                add_up(&mut state.wants.entry(s.id).or_default().own, mining::recipe(world, a).0, 1.0);
            }
            // Whoever they follow sees to a blade for them.
            if let Some(a) = blade.filter(|_| to_arm < TO_ARM)
                && let Some(chief) = tribe.chief.filter(|&c| c != s.id && (s.patron == Some(c) || s.retainer_of == Some(c)))
            {
                to_arm += 1;
                add_up(&mut state.wants.entry(chief).or_default().stock, mining::recipe(world, a).0, 1.0);
            }
            if specialists::is_smith(s) {
                for who in std::iter::once(s.id).chain(s.retainer_of) {
                    for a in best(world, s.knows).into_iter().flatten() {
                        add_up(&mut state.wants.entry(who).or_default().stock, mining::recipe(world, a).0, BENCH);
                    }
                }
            }
        }
        state.held.insert(tribe.id, held(world, tribe));
    }
    world.ores = state;
    for t in 0..world.tribes.len() {
        let spare: f32 = for_ships(world, &world.tribes[t].members).iter().map(|x| x.1).sum();
        world.ores.to_ship.insert(world.tribes[t].id, spare);
        let open = copper::open(world, world.tribes[t].id);
        if open > 0.0 && let Some(who) = offmap::harbourmaster(world, t) {
            world.ores.harbours.insert(world.tribes[t].id, (who, open));
        }
    }
}

/// What a people had of each at the start of the month.
pub(crate) fn had(world: &World, tribe: u32) -> Ores {
    world.ores.held.get(&tribe).copied().unwrap_or(NO_ORE)
}

/// The copper of theirs that ships could have: all but what somebody means to work.
pub(crate) fn to_ship(world: &World, tribe: u32) -> f32 {
    world.ores.to_ship.get(&tribe).copied().unwrap_or(0.0)
}

/// How much of a kind the people of a tribe have been looking for in vain this month.
pub(crate) fn lacking(world: &World, tribe: u32, kind: Deposit) -> f32 {
    world.ores.short.range((tribe, 0)..=(tribe, usize::MAX)).map(|(_, short)| short[kind as usize]).sum()
}

/// How much of a metal someone has a use for besides what ships would take, and how much of that is something of their own to be made.
fn room(world: &World, id: SimId, k: usize) -> (f32, f32) {
    let w = world.ores.wants.get(&id).copied().unwrap_or_default();
    // A jeweler makes do with copper where there is no silver.
    let rings = if k == CU && luxury::makes_jewelry(world, id) && holds(world.sim(id), AG) < luxury::SILVER { luxury::COPPER * luxury::STOCK } else { 0.0 };
    (w.stock[k] + w.own[k] + rings, w.own[k])
}

/// How much of a kind someone has a use for, and which share of its price that is worth to them. Nothing where `money` has to say: for salt,
/// and for silver but to those who would strike it into coins.
pub(crate) fn uses(world: &World, id: SimId, kind: Deposit) -> Option<(f32, f32)> {
    if !on(world) || kind == Deposit::Salt {
        return None;
    }
    if kind == Deposit::Silver {
        return (!luxury::makes_jewelry(world, id) && strikes(world, id, kind)).then_some((STRIKES / mining::SILVER_COIN, 1.0));
    }
    let ships = world.ores.harbours.get(&world.sim(id).tribe).filter(|h| h.0 == id && kind == Deposit::Copper).map_or(0.0, |h| h.1);
    let all = room(world, id, kind as usize).0 + ships;
    Some((all, if all > 0.0 { 1.0 } else { 0.0 }))
}

/// What someone could part with of a kind, having seen to what they want it for.
fn spare(world: &World, id: SimId, kind: Deposit) -> f32 {
    let has = holds(world.sim(id), kind as usize);
    if has <= 0.0 {
        return 0.0;
    }
    // Only as far as it is worth more to them than what it goes for.
    let (room, share) = money::uses(world, id, Kind::of(kind));
    if share >= 1.0 { (has - room).max(0.0) } else { has }
}

/// How much more of a kind someone would buy at what it goes for.
fn lacks(world: &World, id: SimId, kind: Deposit) -> f32 {
    let (room, share) = money::uses(world, id, Kind::of(kind));
    if share >= 1.0 { (room - holds(world.sim(id), kind as usize)).max(0.0) } else { 0.0 }
}

/// Whether it is any use to ask someone how much more of a kind they would buy: most have nothing to do with metal.
fn might_want(world: &World, id: SimId, kind: Deposit) -> bool {
    let harbour = || world.ores.harbours.get(&world.sim(id).tribe).is_some_and(|h| h.0 == id);
    match kind {
        Deposit::Salt => crate::household::keeps(world, id) || trade::keeper(world, id) == id,
        Deposit::Silver => true,
        _ => world.ores.wants.contains_key(&id) || kind == Deposit::Copper && (harbour() || luxury::makes_jewelry(world, id)),
    }
}

// ---- Buying and selling at home ----

/// Who at each camp has any.
fn look_round(world: &mut World, adults: &[SimId]) {
    let mut at: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for &id in adults.iter().filter(|&&id| free(world, id) && world.sim(id).purse.ore != NO_ORE) {
        at.entry(world.sim(id).camp).or_default().push(id);
    }
    for &id in adults {
        let camp = world.sim(id).camp;
        world.ores.holders.remove(&camp);
    }
    world.ores.holders.extend(at);
    // `kept` goes by them.
    world.sims.slightly();
}

/// What a kind goes for where someone lives.
fn each(world: &World, id: SimId, kind: Deposit) -> f32 {
    money::going(world, id, Kind::of(kind))
}

/// The people of the active tribe get what they need at home from those who can spare it: salt for their food, and metal to work or sell on.
/// What is still missing they ask others for.
pub(crate) fn exchange(world: &mut World, adults: &[SimId]) {
    look_round(world, adults);
    world.stats.ores.stores += adults.iter().map(|&id| world.sim(id)).filter(|s| crate::household::keeps(world, s.id) && s.store > 0.0).count() as u32;
    // Salt goes where the food is.
    for &id in adults.iter().filter(|&&id| !crate::household::keeps(world, id) && holds(world.sim(id), SALT) > 0.0).collect::<Vec<_>>() {
        let (has, keeper) = (holds(world.sim(id), SALT), trade::keeper(world, id));
        if keeper != id {
            let n = has.min(lacks(world, keeper, Deposit::Salt));
            add(world, id, SALT, -n);
            add(world, keeper, SALT, n);
        }
    }
    let mut camps: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for &id in adults.iter().filter(|&&id| free(world, id) && world.sim(id).camp != NO_CAMP) {
        camps.entry(world.sim(id).camp).or_default().push(id);
    }
    let tribe = world.tribe.id;
    for (camp, mut here) in camps {
        // Not always the same ones first.
        let turn = world.month as usize % here.len();
        here.rotate_left(turn);
        let mut short = NO_ORE;
        // What each of them could spend, looked up once if at all.
        let mut could_pay: BTreeMap<SimId, f32> = BTreeMap::new();
        let holders = world.ores.holders.get(&camp).cloned().unwrap_or_default();
        for kind in Deposit::ALL {
            let k = kind as usize;
            let mut buyers: Vec<(SimId, f32)> = here.iter().filter(|&&id| might_want(world, id, kind)).map(|&id| (id, lacks(world, id, kind))).filter(|b| b.1 > PINCH).collect();
            if buyers.is_empty() {
                continue;
            }
            let mut sellers: Vec<(f32, SimId)> = holders.iter().map(|&id| (spare(world, id, kind), id)).filter(|s| s.0 > PINCH).collect();
            sellers.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            for (buyer, missing) in &mut buyers {
                // Metal for something of their own is bought when it is made.
                let mut to_buy = if matches!(kind, Deposit::Salt | Deposit::Silver) { *missing } else { (*missing - room(world, *buyer, k).1).max(0.0) };
                for s in sellers.iter_mut().filter(|s| s.0 > PINCH && s.1 != *buyer).take(ASKS) {
                    if to_buy <= PINCH {
                        break;
                    }
                    let means = *could_pay.entry(*buyer).or_insert_with(|| means(world, *buyer));
                    let n = buy(world, (*buyer, means), s.1, kind, to_buy.min(s.0));
                    if n > 0.0 {
                        could_pay.remove(buyer);
                    }
                    (s.0, to_buy, *missing) = (s.0 - n, to_buy - n, *missing - n);
                }
            }
            for (buyer, missing) in buyers.into_iter().filter(|b| b.1 > PINCH) {
                // Nobody hears of what someone would have if they had anything to give for it.
                let means = *could_pay.entry(buyer).or_insert_with(|| means(world, buyer));
                let each = each(world, buyer, kind);
                if means >= PINCH * each && market::would_buy(world, buyer, means, each / mining::price(kind)) {
                    short[k] += missing.min(means / each);
                }
            }
        }
        world.ores.short.insert((tribe, camp), short);
    }
    look_round(world, adults);
}

/// What someone could spend on metal and salt in a month.
fn means(world: &World, id: SimId) -> f32 {
    PART * worth::table(world, id).own().max(0.0) + money::means(world, id) * worth::going(world, id).1
}

/// Someone buys as much of a kind from another as they can pay for out of their `means`, up to so much. Returns how much that was.
fn buy(world: &mut World, (buyer, means): (SimId, f32), seller: SimId, kind: Deposit, most: f32) -> f32 {
    let k = kind as usize;
    let mut n = most;
    if !marriage::married(world.sim(buyer), seller) {
        let each = each(world, seller, kind);
        let rate = each / mining::price(kind);
        n = n.min(means / each);
        if n <= PINCH || !market::would_buy(world, buyer, means, rate) || !market::would_sell(world, seller, market::ore(kind), rate) || worth::pay(world, buyer, seller, n * each).is_none() {
            return 0.0;
        }
        world.stats.ores.bought += (n * each) as f64;
        // They may have paid in some of the same.
        n = n.min(holds(world.sim(seller), k));
    }
    add(world, seller, k, -n);
    add(world, buyer, k, n);
    n
}

// ---- What goes into things ----

/// Something that is made at a camp: for whom, who pays for it, and by whom if that is settled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Order {
    pub user: SimId,
    pub payer: SimId,
    pub maker: Option<SimId>,
    pub camp: usize,
}

/// So much of a metal that someone gives for something to be made, and what they are owed for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part {
    who: SimId,
    k: usize,
    n: f32,
    sum: f32,
}

/// Where the metal for something comes from: from the household of whoever it is for, from that of whoever pays, then from the maker, and
/// then from whoever else there can spare it. Nothing if there isn't enough, or they can't pay for it or don't care to, unless they have to.
fn parts(world: &World, Order { user, payer, maker, camp }: Order, artifact: Artifact, has_to: bool) -> Option<Vec<Part>> {
    let mut parts: Vec<Part> = Vec::new();
    let p = world.sim(payer);
    let mut house: Vec<SimId> = Vec::with_capacity(4);
    let mut means: Option<f32> = None;
    for head in [user, payer] {
        for who in std::iter::once(head).chain(marriage::mates(world.sim(head)).filter(|&m| world.sim(m).alive && world.sim(m).tribe == p.tribe)) {
            if !house.contains(&who) {
                house.push(who);
            }
        }
    }
    for (k, need) in mining::recipe(world, artifact).0.into_iter().enumerate().filter(|x| x.1 > 0.0) {
        let kind = Deposit::ALL[k];
        let mut left = need;
        for &who in &house {
            let n = left.min(holds(world.sim(who), k));
            if n > 0.0 {
                parts.push(Part { who, k, n, sum: 0.0 });
                left -= n;
            }
        }
        if left <= 1e-5 {
            continue;
        }
        let there = world.ores.holders.get(&camp).map_or(&[][..], |h| h);
        if there.iter().chain(&maker).map(|&id| holds(world.sim(id), k)).sum::<f32>() < left {
            return None;
        }
        // Those who can't pay what it goes for needn't ask around.
        let could = || (p.store.max(0.0) + p.grain - artifact.food_cost(world)).max(0.0) + money::means(world, payer) * worth::going(world, payer).1;
        if !has_to {
            let (means, each) = (*means.get_or_insert_with(could), each(world, payer, kind));
            if means < left * each || !market::would_buy(world, payer, means, each / mining::price(kind)) {
                return None;
            }
        }
        let theirs = |id: SimId| !house.contains(&id) && free(world, id) && world.sim(id).tribe == p.tribe;
        // Those who can spare most are asked first, and not those who have most and need it all.
        let sort = |others: &mut Vec<(f32, SimId)>| others.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let asked = |id: SimId| theirs(id) && Some(id) != maker;
        let others: Vec<(f32, SimId)> = if kind == Deposit::Silver {
            // What people make of silver they settle when they are first asked, so nobody is who needn't be.
            let mut others = there.iter().copied().filter(|&id| asked(id)).map(|id| (spare(world, id, kind), id)).filter(|x| x.0 > 0.0).collect();
            sort(&mut others);
            others.into_iter().take(ASKS).collect()
        } else {
            let all = || {
                let mut all = there.iter().map(|&id| (spare(world, id, kind), id)).filter(|x| x.0 > 0.0).collect();
                sort(&mut all);
                all
            };
            world.kept.spare(world, (camp, k), all, |all| all.iter().copied().filter(|x| asked(x.1)).take(ASKS).collect())
        };
        let maker = maker.filter(|&m| theirs(m)).map(|m| (holds(world.sim(m), k), m));
        for (has, who) in maker.into_iter().chain(others) {
            let n = left.min(has);
            if n > 0.0 {
                parts.push(Part { who, k, n, sum: n * each(world, who, kind) });
                left -= n;
            }
            if left <= 1e-5 {
                break;
            }
        }
        if left > 1e-5 {
            return None;
        }
    }
    let due: f32 = parts.iter().map(|x| x.sum).sum();
    if due > 0.0 && !has_to {
        let food = (p.store.max(0.0) + p.grain - artifact.food_cost(world)).max(0.0);
        let means = means.unwrap_or(0.0);
        let first = parts.iter().find(|x| x.sum > 0.0)?.who;
        if means < due || worth::terms(world, &worth::house(world, first), first, payer, due, food).is_none() {
            return None;
        }
    }
    Some(parts)
}

/// Whether there is the metal for something that is to be made, and whoever pays could buy what isn't theirs. Always so for what isn't metal,
/// and where all of it lies on one pile.
pub(crate) fn could_have_made(world: &World, order: Order, artifact: Artifact) -> bool {
    !on(world) || !artifact.takes_ore() || parts(world, order, artifact, false).is_some()
}

/// The metal for something is melted. It goes into the fire before anything is paid, wages too, or someone might pay with it. Whoever has the thing made
/// has seen to it that they can. Returns what is owed for it (see `pays_for`), or nothing if the metal isn't there any more, and then nothing is made.
#[must_use]
pub(crate) fn gathers(world: &mut World, order: Order, artifact: Artifact) -> Option<Vec<Part>> {
    if !on(world) || !artifact.takes_ore() {
        return Some(Vec::new());
    }
    let parts = parts(world, order, artifact, true)?;
    for x in &parts {
        add(world, x.who, x.k, -x.n);
        used(world, Deposit::ALL[x.k], x.n);
    }
    Some(parts)
}

/// Those whose metal went into something get what it goes for.
pub(crate) fn pays_for(world: &mut World, payer: SimId, parts: Vec<Part>) {
    for x in parts.into_iter().filter(|x| x.sum > 0.0) {
        let paid = worth::pay(world, payer, x.who, x.sum).unwrap_or_else(|| worth::pay_off(world, payer, x.who, x.sum, None));
        world.stats.ores.bought += paid as f64;
        world.stats.ores.for_making += paid as f64;
    }
}

/// Both at once. Returns whether there is something to work with.
#[must_use]
pub(crate) fn melt_for(world: &mut World, order: Order, artifact: Artifact) -> bool {
    let Some(parts) = gathers(world, order, artifact) else { return false };
    pays_for(world, order.payer, parts);
    true
}

/// Whether those of a camp who sell so much metal to others have it on top of what goes into the things that are `forged` there meanwhile.
pub(crate) fn enough(world: &World, sellers: &[Option<SimId>; Deposit::COUNT], forged: &[Artifact], sold: &Ores) -> bool {
    !on(world) || sellers.iter().enumerate().all(|(k, who)| {
        let made: f32 = forged.iter().map(|&a| mining::recipe(world, a).0[k]).sum();
        sold[k] <= 0.0 || who.is_some_and(|who| sold[k] + made <= holds(world.sim(who), k) + 1e-5)
    })
}

/// Whether someone who makes things to sell has the metal for one by them.
pub(crate) fn stocked(world: &World, id: SimId, artifact: Artifact) -> bool {
    !on(world) || !artifact.takes_ore() || mining::recipe(world, artifact).0.into_iter().enumerate().all(|(k, need)| holds(world.sim(id), k) + 1e-5 >= need)
}

/// What the metal in a thing goes for at a camp, next to what the thing usually does.
pub(crate) fn in_it(world: &World, cell: usize, artifact: Artifact) -> f32 {
    if !on(world) || !artifact.takes_ore() {
        return 0.0;
    }
    let ore = mining::recipe(world, artifact).0;
    let sum: f32 = Deposit::ALL.into_iter().map(|d| ore[d as usize] * mining::price(d) * market::rate(world, cell, market::ore(d))).sum();
    sum / trade::price(world, artifact)
}

/// Someone melts as much of a metal of their own as they have, up to so much. Returns how much that was.
pub(crate) fn melt(world: &mut World, id: SimId, kind: Deposit, most: f32, charcoal: f32) -> f32 {
    let (camp, n) = (world.sim(id).camp, most.min(holds(world.sim(id), kind as usize)));
    if n <= 1e-3 || !mining::fire_up(world, camp, n * charcoal) {
        return 0.0;
    }
    add(world, id, kind as usize, -n);
    used(world, kind, n);
    n
}

/// Someone who sells a thing of metal makes it before anyone sets out with it, of what they have themselves (see `stocked`). Returns what went into it.
pub(crate) fn sets_to_work(world: &mut World, id: SimId, artifact: Artifact) -> Ores {
    if !on(world) || !artifact.takes_ore() {
        return NO_ORE;
    }
    let mut of = mining::recipe(world, artifact).0;
    for kind in Deposit::ALL {
        // Only what was taken can come back (see `thinks_better`).
        let n = &mut of[kind as usize];
        *n = n.min(holds(world.sim(id), kind as usize));
        add(world, id, kind as usize, -*n);
        used(world, kind, *n);
    }
    of
}

/// Nobody set out after all, and it was never made.
pub(crate) fn thinks_better(world: &mut World, id: SimId, of: Ores) {
    for kind in Deposit::ALL.into_iter().filter(|&k| of[k as usize] > 0.0) {
        add(world, id, kind as usize, of[kind as usize]);
        used(world, kind, -of[kind as usize]);
    }
}

/// Whoever had a thing has what is left of the metal in it.
pub(crate) fn scrap(world: &mut World, holder: SimId, kind: usize, n: f32) {
    add(world, holder, kind, n);
}

// ---- Coins ----

/// Whether someone would sooner have the coins that a metal makes than the metal.
fn strikes(world: &World, id: SimId, kind: Deposit) -> bool {
    if !money::knows_coins(world, world.sim(id).tribe) {
        return false;
    }
    let (coins, coin, metal) = (if kind == Deposit::Silver { mining::SILVER_COIN } else { mining::COPPER_COIN }, worth::going(world, id).1, each(world, id, kind));
    // Nobody strikes coins that buy less than the metal in them.
    coins * coin > metal && coins * coin * money::passes(world, id, Kind::Coin) > metal * money::passes(world, id, Kind::of(kind)) && money::would_strike(world, id, false)
}

/// People of the active tribe have their own silver struck into coins, or copper where they have none, and the chief has a part of what
/// that gains them.
pub(crate) fn mint(world: &mut World, adults: &[SimId], most: f32) {
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    for &id in adults {
        for (kind, coins, fuel) in [(Deposit::Silver, mining::SILVER_COIN, mining::SILVER_COIN_FUEL), (Deposit::Copper, mining::COPPER_COIN, mining::COPPER_COIN_FUEL)] {
            let s = world.sim(id);
            if s.purse.ore[kind as usize] <= PINCH || s.coin >= most || s.starvation > 0.0 || s.is_bound(world.month) || kind == Deposit::Copper && holds(s, AG) > PINCH || !strikes(world, id, kind) {
                continue;
            }
            let has = if kind == Deposit::Copper { spare(world, id, kind) } else { holds(s, AG) };
            let gains = coins - each(world, id, kind) / worth::going(world, id).1;
            let metal = melt(world, id, kind, has.min(STRIKES.min(most - s.coin) / coins), fuel);
            if metal <= 0.0 {
                continue;
            }
            let alloy = if banking::on(world) && kind == Deposit::Silver {
                chief.map_or(0.0, |ruler| {
                    let copper = banking::alloys(world, ruler, metal, spare(world, ruler, Deposit::Copper));
                    melt(world, ruler, Deposit::Copper, copper, mining::COPPER_COIN_FUEL)
                })
            } else {
                0.0
            };
            let coin = if alloy > 0.0 { (metal + alloy) * coins } else { metal * coins };
            let fee = chief.filter(|&c| c != id).map_or(0.0, |_| SEIGNIORAGE * metal * gains + alloy * coins);
            world.holdings_mut(id).coin += coin - fee;
            if let Some(chief) = chief {
                world.holdings_mut(chief).coin += fee;
            }
            if banking::on(world) && kind == Deposit::Silver {
                banking::struck(world, id, chief.unwrap_or(id), metal, alloy, fee);
            }
            world.stats.guilds.coin_minted += coin;
            let t = &mut world.stats.mining;
            *if kind == Deposit::Silver { &mut t.silver_coins_minted } else { &mut t.copper_coins_minted } += coin;
        }
    }
}

// ---- Down the mine ----

/// What someone thinks a measure of a kind is worth: what it goes for, how much more they have a use for and how much that is worth to
/// them, and what they expect others to count it for.
#[derive(Clone, Copy, Debug)]
struct Eye {
    each: f32,
    room: f32,
    share: f32,
    passes: f32,
}

/// What there is to dig for, and how much of it is left once others have gone.
#[derive(Default)]
struct Outlook {
    eyes: BTreeMap<(SimId, usize), Eye>,
    asked: BTreeMap<(usize, usize), f32>,
    /// What ships would still take, and what they pay for a measure.
    ships: (f32, f32),
}

/// Where someone hears what is asked for: at their market, or in their camp.
fn place(world: &World, camp: usize) -> usize {
    world.market_of.get(&camp).copied().unwrap_or(camp)
}

impl Outlook {
    fn eye(&mut self, world: &World, id: SimId, kind: Deposit) -> Eye {
        *self.eyes.entry((id, kind as usize)).or_insert_with(|| {
            // Salt goes to whoever keeps the food they live on.
            let who = if kind == Deposit::Salt { trade::keeper(world, id) } else { id };
            let (room, share) = money::uses(world, who, Kind::of(kind));
            Eye { each: each(world, id, kind), room: (room - holds(world.sim(who), kind as usize)).max(0.0), share, passes: money::passes(world, id, Kind::of(kind)) }
        })
    }

    /// What so much of a kind is worth to someone. If they `go` for it, others find less to do.
    fn worth(&mut self, world: &World, id: SimId, kind: Deposit, n: f32, go: bool) -> f32 {
        let eye = self.eye(world, id, kind);
        let k = kind as usize;
        let at = (place(world, world.sim(id).camp), k);
        let own = n.min(eye.room);
        let mut left = n - own;
        let mut sum = own * eye.each * eye.share;
        let mut ships = 0.0;
        if kind == Deposit::Copper && self.ships.1 > eye.each {
            ships = left.min(self.ships.0);
            sum += ships * self.ships.1 * LIKELY;
            left -= ships;
        }
        let asked = left.min(self.asked.get(&at).copied().unwrap_or(0.0));
        sum += asked * eye.each * LIKELY.max(eye.passes) + (left - asked) * eye.each * eye.passes;
        if go {
            self.eyes.get_mut(&(id, k)).expect("just looked").room -= own;
            self.ships.0 -= ships;
            if let Some(open) = self.asked.get_mut(&at) {
                *open -= asked;
            }
        }
        sum
    }
}

/// Someone who could go, for how much of the month, and what that costs them, or whoever holds them.
#[derive(Clone, Copy, Debug)]
struct Hand {
    id: SimId,
    holder: Option<SimId>,
    time: f32,
    costs: f32,
}

/// Who has a part of what is dug on a parcel, and how much: someone with fields there, and the chief.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Claims {
    rent: Option<(SimId, f32)>,
    dues: Option<(SimId, f32)>,
}

impl Claims {
    /// What is left of it to someone who dug it or had it dug.
    fn leave(&self, world: &World, who: SimId) -> f32 {
        1.0 - self.parts(world, who).map(|p| p.map_or(0.0, |p| p.1)).iter().sum::<f32>()
    }

    /// Nobody pays themselves or those they live with.
    fn parts(&self, world: &World, who: SimId) -> [Option<(SimId, f32)>; 2] {
        [self.rent, self.dues].map(|p| p.filter(|p| p.0 != who && !marriage::married(world.sim(who), p.0)))
    }
}

/// A month of the active tribe at the mines and the salt pans.
pub(crate) fn month(world: &mut World) {
    let members = world.tribe.members.clone();
    // What time people had to spare last month, the mine included.
    let spared: Vec<f32> = members.iter().map(|&id| world.sim(id).free_time + world.sim(id).mining).collect();
    for &id in &members {
        world.holdings_mut(id).mining = 0.0;
    }
    // Outcasts hold no land to dig in.
    if world.tribe.outcast.is_none() {
        dig(world, &members, &spared);
    }
}

fn claims(world: &World, mines: &[usize]) -> Vec<Claims> {
    let tribe = &world.tribe;
    let chief = tribe.chief.filter(|&c| world.sim(c).alive && specialists::chiefdom_active(world));
    let dues = chief.map(|c| (c, politics::tribute_rate(world, c) * nobility::tribute_asked(world)));
    let mut plots: BTreeMap<usize, (u32, SimId)> = BTreeMap::new();
    for &id in tribe.members.iter().filter(|&&id| world.sim(id).alive) {
        for &m in mines {
            let cell = world.land.mines[m].cell;
            let n: u32 = world.sim(id).fields.iter().filter(|f| f.cell == cell).map(|f| f.plots).sum();
            let most = plots.entry(cell).or_insert((0, id));
            if n > most.0 {
                *most = (n, id);
            }
        }
    }
    let of = |&m: &usize| {
        let cell = world.land.mines[m].cell;
        // Nobody takes anything for what lies on no one's land.
        if world.land.owner[cell] != tribe.id {
            return Claims::default();
        }
        let rent = plots.get(&cell).filter(|p| p.0 > 0 && p.0 as f32 >= LANDED * world.land.plots[cell] as f32).map(|p| (p.1, RENT));
        Claims { rent, dues: dues.filter(|d| d.1 > 0.0) }
    };
    mines.iter().map(of).collect()
}

/// Those of the active tribe who could go down a mine, those first who have least to lose by it.
fn hands(world: &World, members: &[SimId], spared: &[f32]) -> Vec<Hand> {
    let mut hands: Vec<Hand> = Vec::new();
    for (&id, &spared) in members.iter().zip(spared) {
        let s = world.sim(id);
        if !mining::fit(world, s) || s.tinkering || world.tribe.chief == Some(id) {
            continue;
        }
        let holder = if s.is_bound(world.month) {
            match s.bond.map(|b| b.holder).filter(|&h| world.sim(h).alive && !crate::servants::indoors(world, id)) {
                Some(h) => Some(h),
                None => continue,
            }
        } else {
            None
        };
        let time = if holder.is_some() { BOUND_TIME } else { FREE_TIME };
        // What they don't gather meanwhile, if they have no time to spare. Nobody asks the bound how tired they are.
        let food = (time - spared).max(0.0) * s.foraged * worth::table(world, holder.unwrap_or(id)).further();
        hands.push(Hand { id, holder, time, costs: food + if holder.is_some() { 0.0 } else { market::TOIL * time } });
    }
    hands.sort_by(|a, b| a.costs.total_cmp(&b.costs).then(a.id.cmp(&b.id)));
    hands
}

fn dig(world: &mut World, members: &[SimId], spared: &[f32]) {
    let tribe = world.tribe.id;
    let known = mining::known(world, &world.tribe);
    let theirs = |m: &mining::Mine| (world.land.owner[m.cell] == tribe || world.land.owner[m.cell] == NO_OWNER) && mining::gives(world, m) && m.kind.workable(known);
    let mut mines: Vec<usize> = (0..world.land.mines.len()).filter(|&m| theirs(&world.land.mines[m])).collect();
    let camps: BTreeSet<usize> = members.iter().map(|&id| world.sim(id).camp).collect();
    let near = |world: &World, camp: usize, m: usize| camp == NO_CAMP || camp::distance(world, camp, world.land.mines[m].cell) <= REACH;
    mines.retain(|&m| camps.iter().any(|&c| near(world, c, m)));
    if mines.is_empty() {
        return;
    }
    let reach: BTreeMap<usize, Vec<usize>> = camps.iter().map(|&c| (c, (0..mines.len()).filter(|&i| near(world, c, mines[i])).collect())).collect();
    let claims = claims(world, &mines);
    let masons = tech::tribe_masters(world, tech::Tech::Masonry);
    let mut outlook = Outlook { asked: world.ores.asked.clone(), ships: copper::news(world, tribe), ..Outlook::default() };
    let mut crews: Vec<Vec<(Hand, Terms, f32)>> = vec![Vec::new(); mines.len()];
    for hand in hands(world, members, spared) {
        let edge = tools::at_hand(world, hand.id).picks;
        // The mine that is most worth it to them, on the terms they would go on: (what they gain, which, terms, wage).
        let mut best: Option<(f32, usize, Terms, f32)> = None;
        for &i in &reach[&world.sim(hand.id).camp] {
            if crews[i].len() >= MOST_MINERS {
                continue;
            }
            let mine = &world.land.mines[mines[i]];
            let (kind, n) = (mine.kind, mining::yields(world, mine) * hand.time * if mine.rock { edge } else { 1.0 });
            let costs = hand.costs + mining::danger(mine, hand.holder.is_some(), masons) * DEAR_LIFE;
            let owner = hand.holder.unwrap_or(hand.id);
            let own = outlook.worth(world, owner, kind, n * claims[i].leave(world, owner), false);
            let mut offer = |gain: f32, terms: Terms, wage: f32| {
                if gain > 0.0 && best.is_none_or(|b| gain > b.0) {
                    best = Some((gain, i, terms, wage));
                }
            };
            if let Some(holder) = hand.holder {
                offer(own - costs, Terms::Held(holder), 0.0);
                continue;
            }
            offer(own - costs, Terms::Own, 0.0);
            // Someone with a claim to it may pay them and keep it all, if both are the better for it.
            let wage = WORTH_IT * own.max(costs);
            let payer = claims[i].rent.map(|r| r.0).or(world.tribe.chief).filter(|&p| p != hand.id && !marriage::married(world.sim(hand.id), p) && free(world, p));
            if let Some(payer) = payer {
                let theirs = if own > costs { claims[i].parts(world, hand.id).into_iter().flatten().filter(|c| c.0 == payer).map(|c| c.1).sum() } else { 0.0 };
                let all = outlook.worth(world, payer, kind, n * claims[i].leave(world, payer), false);
                if all - wage > outlook.worth(world, payer, kind, n * theirs, false) {
                    offer(wage - costs, Terms::Hired(payer), wage);
                }
            }
        }
        let Some((_, i, terms, wage)) = best else { continue };
        let mine = &world.land.mines[mines[i]];
        let (kind, n) = (mine.kind, mining::yields(world, mine) * hand.time * if mine.rock { edge } else { 1.0 });
        let owner = match terms {
            Terms::Own => hand.id,
            Terms::Held(who) => who,
            Terms::Hired(payer) => {
                // They have nothing to do with it if the pay is not to be had after all.
                if worth::pay(world, payer, hand.id, wage).is_none() {
                    continue;
                }
                world.stats.ores.wages += wage as f64;
                if world.stats.ores.months[1] <= 0.0 {
                    let text = format!("{} of the {} paid others to dig {} and kept what they got, the first who ever did", person(payer), people(tribe), kind.name());
                    world.chronicle(ChronicleKind::Discovery, 1, tribe, text);
                }
                payer
            }
        };
        outlook.worth(world, owner, kind, n * claims[i].leave(world, owner), true);
        world.stats.ores.months[match terms {
            Terms::Own => 0,
            Terms::Hired(_) => 1,
            Terms::Held(_) => 2,
        }] += hand.time as f64;
        crews[i].push((hand, terms, n));
    }
    for ((m, claims), crew) in mines.into_iter().zip(claims).zip(crews).filter(|x| !x.1.is_empty()) {
        let going: Vec<(SimId, bool)> = crew.iter().map(|c| (c.0.id, c.0.holder.is_some())).collect();
        let all: f32 = crew.iter().map(|c| c.2).sum();
        let dug = mining::work(world, m, &going, masons);
        let kind = world.land.mines[m].kind;
        for (hand, terms, n) in crew {
            hand_out(world, kind, dug * n / all, hand.id, terms, &claims);
        }
    }
}

/// What someone dug goes to those it belongs to.
fn hand_out(world: &mut World, kind: Deposit, n: f32, digger: SimId, terms: Terms, claims: &Claims) {
    let (owner, place) = match terms {
        Terms::Own => (digger, 0),
        Terms::Hired(payer) => (payer, 3),
        Terms::Held(holder) => (holder, 4),
    };
    let mut left = n;
    for (at, (who, part)) in claims.parts(world, owner).into_iter().enumerate().filter_map(|(at, p)| Some((at, p?))) {
        add(world, who, kind as usize, part * n);
        left -= part * n;
        world.stats.ores.got[1 + at] += (part * n * mining::price(kind)) as f64;
        let tribe = world.tribe.id;
        if at == 1 && world.ores.claimed.insert(tribe) {
            let text = format!("{}, chief of the {}, claimed a part of all that is dug on their land", person(who), people(tribe));
            world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
        }
    }
    add(world, owner, kind as usize, left);
    world.stats.ores.got[place] += (left * mining::price(kind)) as f64;
}

// ---- To others, and across the sea ----

/// What a camp has to sell another: of each kind whoever can spare most, how much, and how much there is in all. And what it is short of.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Offers {
    pub sellers: [Option<SimId>; Deposit::COUNT],
    pub ores: Ores,
    pub all: Ores,
    pub wants: Ores,
}

pub(crate) fn offers(world: &World, tribe: u32, camp: usize, members: &[SimId]) -> Offers {
    let mut o = Offers { wants: world.ores.short.get(&(tribe, camp)).copied().unwrap_or(NO_ORE), ..Offers::default() };
    for &id in members.iter().filter(|&&id| world.sim(id).purse.ore != NO_ORE && free(world, id)) {
        for kind in Deposit::ALL {
            let (k, n) = (kind as usize, spare(world, id, kind));
            o.all[k] += n;
            if n > o.ores[k] {
                (o.ores[k], o.sellers[k]) = (n, Some(id));
            }
        }
    }
    // Nobody brings in from elsewhere what lies unsold at home.
    o.wants = std::array::from_fn(|k| (o.wants[k] - o.all[k]).max(0.0));
    o
}

/// All of them have seen what there was to be had this month and what not, by camp.
pub(crate) fn hear(world: &mut World, camps: &[(usize, Ores, Ores)]) {
    let mut asked: BTreeMap<(usize, usize), f32> = BTreeMap::new();
    for (camp, wants, has) in camps {
        for k in 0..Deposit::COUNT {
            *asked.entry((place(world, *camp), k)).or_default() += wants[k] - has[k];
        }
    }
    asked.retain(|_, n| *n > PINCH);
    world.ores.asked = asked;
}

/// Some leaves whoever sold it, for `to` or for those who robbed them on the way.
pub(crate) fn ship(world: &mut World, kind: Deposit, n: f32, (from, to): (SimId, SimId), robber: Option<u32>) {
    let k = kind as usize;
    let n = n.min(holds(world.sim(from), k));
    add(world, from, k, -n);
    match robber {
        Some(band) => {
            world.stats.mining.looted[k] += n;
            match head_of(world, band) {
                Some(head) => add(world, head, k, n),
                None => lost(world, kind, n),
            }
        }
        None => {
            world.stats.mining.traded[k] += n;
            add(world, to, k, n);
            let (home, tribe) = (world.sim(to).camp, world.sim(to).tribe);
            if let (Some(a), Some(b)) = (world.tribe_index(world.sim(from).tribe), world.tribe_index(tribe))
                && a != b
                && kind == Deposit::Copper
            {
                copper::passed_on(world, a, b, n);
            }
            if let Some(short) = world.ores.short.get_mut(&(tribe, home)) {
                short[k] = (short[k] - n).max(0.0);
            }
        }
    }
}

/// Whoever has the most say among a band, or a tribe.
fn head_of(world: &World, band: u32) -> Option<SimId> {
    let b = world.tribe_index(band)?;
    crate::outcasts::head(world, b).or(world.tribes[b].chief).filter(|&h| world.sim(h).alive)
}

/// What `from` got for several people goes to each of them by what they gave for it, whether or not all of that got to where it was going.
pub(crate) fn split(world: &mut World, from: SimId, kind: Deposit, n: f32, gave: &[(SimId, f32)]) {
    let all: f32 = gave.iter().map(|g| g.1).sum();
    let n = n.min(holds(world.sim(from), kind as usize));
    if all <= 0.0 || n <= 0.0 {
        return;
    }
    add(world, from, kind as usize, -n);
    for &(who, part) in gave {
        add(world, who, kind as usize, n * part / all);
    }
}

/// Those of a camp who have copper for ships, the most first, and how much.
pub(crate) fn for_ships(world: &World, members: &[SimId]) -> Vec<(SimId, f32)> {
    let mut all: Vec<(SimId, f32)> = members.iter().filter(|&&id| free(world, id)).map(|&id| (id, holds(world.sim(id), CU) - room(world, id, CU).0)).filter(|x| x.1 > PINCH).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// Someone's copper goes on board.
pub(crate) fn leaves(world: &mut World, owner: SimId, n: f32) {
    add(world, owner, CU, -n);
    used(world, Deposit::Copper, n);
    let chief = worth::home(world, owner).chief == Some(owner);
    world.stats.ores.abroad[!chief as usize] += n as f64;
}

/// Tin from a ship is theirs who paid for it, by what each gave.
pub(crate) fn tin_for(world: &mut World, n: f32, gave: &[(SimId, f32)]) {
    let all: f32 = gave.iter().map(|g| g.1).sum();
    for &(who, part) in gave.iter().filter(|_| all > 0.0) {
        add(world, who, SN, n * part / all);
    }
    brought(world, Deposit::Tin, n);
}

// ---- Spoils ----

/// Raiders take a share of what their victims have, as much as they can carry. The party shares it, its leader twice over.
pub(crate) fn loot(world: &mut World, victims: &[SimId], leader: SimId, party: &[SimId], share: f32) {
    let others: Vec<SimId> = party.iter().copied().filter(|&id| id != leader && world.sim(id).alive).collect();
    let all: f32 = victims.iter().map(|&id| world.sim(id).purse.ore.iter().sum::<f32>()).sum();
    if all <= 0.0 {
        return;
    }
    let share = share.min(CARRIES * (others.len() + 1) as f32 / all);
    let mut taken = NO_ORE;
    for &id in victims {
        for (k, sum) in taken.iter_mut().enumerate() {
            let n = share * holds(world.sim(id), k);
            add(world, id, k, -n);
            *sum += n;
        }
    }
    for (k, n) in taken.into_iter().enumerate().filter(|x| x.1 > 0.0) {
        let part = n / (others.len() + 2) as f32;
        others.iter().for_each(|&id| add(world, id, k, part));
        add(world, leader, k, n - part * others.len() as f32);
        world.stats.mining.looted[k] += n;
        world.stats.money.looted += (n * mining::price(Deposit::ALL[k])) as f64;
    }
}

/// Everyone in tributary `b` sends a share of what they have to the chief of `l`. What bandits took of it on the way is theirs.
pub(crate) fn pay_tribute(world: &mut World, (b, l): (usize, usize), share: f32, kept: f32, robbed_by: Option<u32>) {
    let Some(chief) = world.tribes[l].chief.filter(|&c| world.sim(c).alive) else { return };
    let robber = robbed_by.and_then(|band| head_of(world, band));
    for id in world.tribes[b].members.clone() {
        if world.sim(id).purse.ore == NO_ORE {
            continue;
        }
        for kind in Deposit::ALL {
            let k = kind as usize;
            let sent = share * holds(world.sim(id), k);
            add(world, id, k, -sent);
            add(world, chief, k, sent * kept);
            let gone = sent * (1.0 - kept);
            match robber {
                Some(r) => {
                    add(world, r, k, gone);
                    world.stats.mining.looted[k] += gone;
                }
                None => lost(world, kind, gone),
            }
        }
    }
}

/// Someone is gone from the island with all they had.
pub(crate) fn gone(world: &mut World, id: SimId) {
    if on(world) {
        let had = std::mem::take(&mut world.holdings_mut(id).purse.ore);
        Deposit::ALL.into_iter().for_each(|kind| lost(world, kind, had[kind as usize]));
    }
}

// ---- For those who look on ----

fn worth_of(s: &Sim) -> f32 {
    Deposit::ALL.into_iter().map(|d| holds(s, d as usize) * mining::price(d)).sum()
}

/// What there is by worth, the shares of some people in it, and that of the richest tenth.
type Owners = (f32, [f32; 3], f32);

/// What metal and salt there is by worth, and which shares of it chiefs have, those with fields over a mine, smiths and those who feed them, and the richest tenth of the grown-ups.
fn owners(world: &World) -> Owners {
    let chiefs: BTreeSet<SimId> = world.tribes.iter().filter_map(|t| t.chief).collect();
    let over: BTreeSet<usize> = world.land.mines.iter().filter(|m| m.opened.is_some()).map(|m| m.cell).collect();
    let feeds: BTreeSet<SimId> = world.population().filter(|s| specialists::is_smith(s)).flat_map(|s| std::iter::once(s.id).chain(s.retainer_of)).collect();
    let (mut all, mut of) = (Vec::new(), [0.0; 3]);
    for s in world.population() {
        let has = worth_of(s);
        if s.is_adult() || has > 0.0 {
            all.push(has);
        }
        match () {
            _ if chiefs.contains(&s.id) => of[0] += has,
            _ if s.fields.iter().any(|f| over.contains(&f.cell)) => of[1] += has,
            _ if feeds.contains(&s.id) => of[2] += has,
            _ => {}
        }
    }
    let sum: f32 = all.iter().sum();
    all.sort_by(|a, b| b.total_cmp(a));
    let top: f32 = all.iter().take(all.len().div_ceil(10)).sum();
    let whole = sum.max(worth::NEVER_ZERO);
    (sum, of.map(|x| x / whole), top / whole)
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.ores;
    let (held, of, top) = owners(world);
    let taken = [Kind::Tin, Kind::Iron].map(|k| world.stats.money.taken.iter().map(|when| when[k as usize][0] + when[k as usize][1]).sum::<f64>() as f32);
    Year { months: t.months.map(|x| x as f32), wages: t.wages as f32, held, chiefs: of[0], top, taken, abroad: t.abroad.map(|x| x as f32) }
}

pub(crate) const CSV_HEAD: &str = ",dug_for_themselves,dug_for_wages,dug_by_bound,mine_wages,metal_held,metal_of_chiefs,metal_of_richest_tenth,taken_tin,taken_iron,copper_sold_by_chiefs,copper_sold_by_others";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [own, hired, bound] = self.months;
        format!(",{own:.1},{hired:.1},{bound:.1},{:.1},{:.1},{:.3},{:.3},{:.1},{:.1},{:.1},{:.1}", self.wages, self.held, self.chiefs, self.top, self.taken[0], self.taken[1], self.abroad[0], self.abroad[1])
    }
}

/// The report's words on it.
pub(crate) fn print(worlds: &[World]) {
    let all: Vec<&World> = worlds.iter().filter(|w| on(w)).collect();
    if all.is_empty() {
        return;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| all.iter().map(|w| f(&w.stats.ores)).sum::<f64>();
    let share = |x: f64, of: f64| 100.0 * x / of.max(1e-6);
    let now: Vec<_> = all.iter().map(|w| owners(w)).collect();
    let held: f32 = now.iter().map(|n| n.0).sum();
    let part = |f: &dyn Fn(&Owners) -> f32| 100.0 * now.iter().map(|n| n.0 * f(n)).sum::<f32>() / held.max(worth::NEVER_ZERO);
    let (chiefs, landed, smiths) = (part(&|n| n.1[0]), part(&|n| n.1[1]), part(&|n| n.1[2]));
    println!(
        "Whose metal and salt: {held:.0} months of food's worth in people's own hands: {chiefs:.0}% chiefs', {landed:.0}% that of others with fields over a mine, {smiths:.0}% that of smiths and those who feed them, {:.0}% everyone else's; the richest tenth have {:.0}%",
        (100.0 - chiefs - landed - smiths).max(0.0),
        part(&|n| n.2)
    );
    let (months, got) = (sum(&|t| t.months.iter().sum()), sum(&|t| t.got.iter().sum()));
    println!(
        "  {months:.0} months at the mines: {:.0}% on their own account, {:.0}% for a wage ({:.0} months of food in all), {:.0}% by the bound. Of what was dug those who dug it had {:.0}%, those with the fields above {:.0}%, chiefs as their due {:.0}%, those who paid for it {:.0}%, and holders {:.0}%",
        share(sum(&|t| t.months[0]), months),
        share(sum(&|t| t.months[1]), months),
        sum(&|t| t.wages),
        share(sum(&|t| t.months[2]), months),
        share(sum(&|t| t.got[0]), got),
        share(sum(&|t| t.got[1]), got),
        share(sum(&|t| t.got[2]), got),
        share(sum(&|t| t.got[3]), got),
        share(sum(&|t| t.got[4]), got)
    );
    let abroad = sum(&|t| t.abroad.iter().sum());
    println!(
        "  Neighbours sold each other {:.0} months of food's worth of it, {:.0} for something that was being made; stores were salted for {:.0} months, {:.0}% of the time there was food in them; {abroad:.0} measures of copper went to ships and houses, {:.0}% of it chiefs'",
        sum(&|t| t.bought),
        sum(&|t| t.for_making),
        sum(&|t| t.salted as f64),
        share(sum(&|t| t.salted as f64), sum(&|t| t.stores as f64)),
        share(sum(&|t| t.abroad[0]), abroad)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bondage::{self, Kind as Held};
    use crate::farm::Field;
    use crate::land::{Land, Terrain};
    use crate::mining::Mine;
    use crate::money::tests::expects;
    use crate::specialists::Role;
    use crate::tech::Tech;
    use crate::world::Config;
    use crate::{guilds, rest};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const HERE: usize = 9;
    const THERE: usize = 30;
    const FE: usize = Deposit::Iron as usize;

    /// Two peoples of twelve grown strangers each with food for a while and nothing else, on wooded plains. Someone knows copper.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 12, tech_eras: false, ..Config::default() };
        let mut w = World::new(cfg, 42);
        *w.land = Land::on(8, 600.0, vec![Terrain::Plains; 64], &mut ChaCha8Rng::seed_from_u64(1));
        w.land.stock_wild(&mut ChaCha8Rng::seed_from_u64(2));
        for (t, camp) in [(0, HERE), (1, THERE)] {
            let id = w.tribes[t].id;
            (w.tribes[t].cells, w.tribes[t].camp, w.tribes[t].resources) = (vec![camp], camp, NO_ORE);
            w.tribes[t].groves.clear();
            w.land.owner[camp] = id;
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.age, s.partner, s.patron, s.retainer_of, s.role, s.bond, s.camp, s.tribe) = (300, None, None, None, None, None, camp, id);
                (s.store, s.grain, s.starvation, s.knows, s.carrying, s.coin, s.foraged, s.free_time) = (6.0, 0.0, 0.0, 0, None, 0.0, 1.0, 0.5);
                (s.wives, s.children, s.fields, s.purse) = Default::default();
                s.goods = [0; Artifact::COUNT];
            }
            w.tribes[t].chief = None;
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.sim_mut(a[0]).knows = tech::with(&[Tech::Copperworking, Tech::Saltmaking]);
        w.activate(0);
        (w, a, b)
    }

    fn mine(w: &mut World, kind: Deposit, cell: usize) {
        w.land.mines.push(Mine { cell, kind, initial: 500.0, reserves: 500.0, opened: None, exhausted: false, depth: 0.0, miners: 0, slaves: 0, last_yield: 0.0, rock: kind != Deposit::Salt });
    }

    fn field() -> Field {
        Field { cell: HERE, plots: 4, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: Some(0.8), titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    /// Someone thinks nobody would refuse any of it.
    fn sure_of(w: &mut World, ids: &[SimId], kind: Deposit) {
        ids.iter().for_each(|&id| expects(w, id, Kind::of(kind), 1.0));
    }

    fn has(w: &World, id: SimId, kind: Deposit) -> f32 {
        holds(w.sim(id), kind as usize)
    }

    fn give(w: &mut World, id: SimId, kind: Deposit, n: f32) {
        w.sim_mut(id).purse.ore[kind as usize] = n;
    }

    fn all(w: &World, kind: Deposit) -> f32 {
        w.sims.iter().map(|s| s.purse.ore[kind as usize]).sum()
    }

    // ---- Digging ----

    #[test]
    fn free_people_keep_what_they_dig_and_go_only_if_it_is_worth_it() {
        let digs = |sure: bool, owner: Option<u32>| {
            let (mut w, a, _) = world();
            mine(&mut w, Deposit::Copper, HERE);
            if let Some(owner) = owner {
                w.land.owner[HERE] = owner;
            }
            if sure {
                sure_of(&mut w, &a, Deposit::Copper);
            }
            mining::month(&mut w);
            (w, a)
        };
        let (w, a) = digs(false, None);
        assert!(all(&w, Deposit::Copper) == 0.0 && a.iter().all(|&id| w.sim(id).mining == 0.0), "nobody has any use for it");
        for owner in [None, Some(NO_OWNER)] {
            let (w, a) = digs(true, owner);
            let went: Vec<SimId> = a.iter().copied().filter(|&id| w.sim(id).mining > 0.0).collect();
            assert!(!went.is_empty() && went.len() <= MOST_MINERS, "{went:?}");
            assert!(a.iter().all(|&id| (has(&w, id, Deposit::Copper) > 0.0) == went.contains(&id)));
            assert!((all(&w, Deposit::Copper) - w.stats.mining.mined[CU]).abs() < 1e-5 && w.tribe.resources == NO_ORE);
        }
        // Someone else's land is theirs to dig in.
        let (w, _) = digs(true, Some(u32::MAX - 7));
        assert_eq!(w.stats.mining.mined[CU], 0.0);
    }

    #[test]
    fn whoever_has_the_fields_and_whoever_leads_have_their_part() {
        let (mut w, a, _) = world();
        w.sim_mut(a[3]).fields.push(field());
        w.land.plots[HERE] = 4;
        let c = Claims { rent: Some((a[3], RENT)), dues: Some((a[4], 0.2)) };
        assert_eq!(claims(&w, &[]), vec![]);
        mine(&mut w, Deposit::Copper, HERE);
        assert_eq!(claims(&w, &[0]), vec![Claims { rent: Some((a[3], RENT)), dues: None }]);
        hand_out(&mut w, Deposit::Copper, 1.0, a[5], Terms::Own, &c);
        let parts = [a[5], a[3], a[4]].map(|id| has(&w, id, Deposit::Copper));
        assert!(parts.iter().zip([0.8 - RENT, RENT, 0.2]).all(|(x, y)| (x - y).abs() < 1e-5), "{parts:?}");
        // Nobody pays themselves.
        hand_out(&mut w, Deposit::Copper, 1.0, a[3], Terms::Own, &c);
        assert!((has(&w, a[3], Deposit::Copper) - RENT - 0.8).abs() < 1e-5);
        // Whoever pays for the work has it all but for the chief's part, and whoever did it none.
        hand_out(&mut w, Deposit::Copper, 1.0, a[6], Terms::Hired(a[7]), &Claims::default());
        assert_eq!([a[6], a[7]].map(|id| has(&w, id, Deposit::Copper)), [0.0, 1.0]);
        w.land.owner[HERE] = NO_OWNER;
        assert_eq!(claims(&w, &[0]), vec![Claims::default()], "nobody has a say in what is nobody's");
    }

    #[test]
    fn someone_who_wants_it_more_pays_others_to_dig() {
        let (mut w, a, _) = world();
        mine(&mut w, Deposit::Copper, HERE);
        w.sim_mut(a[3]).fields.push(field());
        w.land.plots[HERE] = 4;
        sure_of(&mut w, &a[3..4], Deposit::Copper);
        a.iter().filter(|&&id| id != a[3]).for_each(|&id| (w.sim_mut(id).store, w.sim_mut(id).free_time) = (1.0, 1.0));
        w.sim_mut(a[3]).store = 60.0;
        // They have better things to do.
        w.sim_mut(a[3]).sits_out = true;
        mining::month(&mut w);
        assert!(w.stats.ores.months[1] > 0.0 && w.stats.ores.months[0] == 0.0 && w.stats.ores.wages > 0.0, "{:?}", w.stats.ores);
        assert!(has(&w, a[3], Deposit::Copper) > 0.0 && (has(&w, a[3], Deposit::Copper) - all(&w, Deposit::Copper)).abs() < 1e-6 && w.sim(a[3]).store < 60.0);
    }

    #[test]
    fn the_bound_dig_for_whoever_holds_them() {
        let (mut w, a, _) = world();
        mine(&mut w, Deposit::Copper, HERE);
        sure_of(&mut w, &a[1..2], Deposit::Copper);
        w.sim_mut(a[1]).sits_out = true;
        w.sim_mut(a[1]).grain = 8.0;
        assert!(bondage::bind(&mut w, a[2], a[1], Held::Slave, 1.0));
        mining::month(&mut w);
        assert_eq!((w.sim(a[2]).mining, has(&w, a[2], Deposit::Copper)), (BOUND_TIME, 0.0));
        assert!(has(&w, a[1], Deposit::Copper) > 0.0 && w.land.mines[0].slaves == 1 && w.stats.ores.months == [0.0, 0.0, BOUND_TIME as f64]);
    }

    // ---- What it goes into ----

    #[test]
    fn nobody_is_armed_with_a_neighbours_copper_unless_they_pay_for_it() {
        let blade = Artifact::CopperWeapon;
        let need = |w: &World| mining::recipe(w, blade).0[CU];
        let could = |copper: [f32; 2], store: f32| {
            let (mut w, a, _) = world();
            (0..2).for_each(|i| give(&mut w, a[i], Deposit::Copper, copper[i]));
            w.sim_mut(a[0]).store = store;
            look_round(&mut w, &a);
            let order = Order { user: a[0], payer: a[0], maker: None, camp: HERE };
            let could = could_have_made(&w, order, blade);
            let before = [a[0], a[1]].map(|id| (has(&w, id, Deposit::Copper), w.sim(id).store));
            if could {
                assert!(melt_for(&mut w, order, blade));
            }
            let after = [a[0], a[1]].map(|id| (has(&w, id, Deposit::Copper), w.sim(id).store));
            assert!((w.stats.ores.used[CU] as f32 - if could { need(&w) } else { 0.0 }).abs() < 1e-5);
            (could, before, after)
        };
        assert!(!could([0.0, 0.0], 60.0).0, "there is none");
        assert!(!could([0.0, 5.0], 0.0).0, "they have nothing to give for it");
        let (can, before, after) = could([0.0, 5.0], 60.0);
        assert!(can && after[0].1 < before[0].1 && after[1].1 > before[1].1 && after[1].0 < before[1].0, "{after:?}");
        let (can, before, after) = could([2.0, 5.0], 0.0);
        assert!(can && after[0].0 < before[0].0 && after[1] == before[1], "of their own they need nobody's: {after:?}");
    }

    #[test]
    fn those_who_know_how_forge_with_their_own_and_have_the_scrap() {
        let forges = |copper: f32| {
            let (mut w, a, _) = world();
            give(&mut w, a[0], Deposit::Copper, copper);
            for _ in 0..8 {
                w.sim_mut(a[0]).starvation = -1.0;
                rest::spend_free_time(&mut w, &a, &vec![0.1; a.len()]);
            }
            (w.sim(a[0]).goods[Artifact::CopperWeapon as usize], has(&w, a[0], Deposit::Copper), w, a[0])
        };
        assert_eq!(forges(0.0).0, 0);
        let (made, left, mut w, id) = forges(1.5);
        assert!(made == 1 && left < 1.5 - 0.9, "{left}");
        mining::scrap(&mut w, id, Artifact::CopperWeapon);
        assert!(has(&w, id, Deposit::Copper) > left && w.tribe.resources == NO_ORE);
    }

    #[test]
    fn a_smith_buys_what_they_work_and_others_sell_it() {
        let (mut w, a, _) = world();
        (w.sim_mut(a[0]).role, w.sim_mut(a[0]).retainer_of) = (Some(Role::Smith), Some(a[1]));
        w.sim_mut(a[1]).store = 80.0;
        give(&mut w, a[2], Deposit::Copper, 9.0);
        w.activate(0);
        money::dawn(&mut w);
        dawn(&mut w);
        w.activate(0);
        exchange(&mut w, &a);
        let bought = has(&w, a[0], Deposit::Copper) + has(&w, a[1], Deposit::Copper);
        assert!(bought > 0.0 && (bought + has(&w, a[2], Deposit::Copper) - 9.0).abs() < 1e-4 && w.sim(a[2]).store + w.sim(a[2]).grain > 6.0, "{bought}");
    }

    #[test]
    fn salt_keeps_the_food_of_those_who_have_it() {
        let (mut w, a, _) = world();
        for id in [a[0], a[1]] {
            w.sim_mut(id).store = 30.0;
        }
        give(&mut w, a[0], Deposit::Salt, 1.0);
        mining::month(&mut w);
        money::month(&mut w);
        assert!(w.sim(a[0]).purse.salted && !w.sim(a[1]).purse.salted && !w.tribe.salted);
        // What those who live off a patron's store bring goes into it.
        let (mut w, a, _) = world();
        w.cfg.household_stores = false;
        w.sim_mut(a[1]).patron = Some(a[0]);
        w.sim_mut(a[0]).store = 30.0;
        give(&mut w, a[1], Deposit::Salt, 0.1);
        give(&mut w, a[1], Deposit::Copper, 0.1);
        exchange(&mut w, &a);
        assert_eq!([a[0], a[1]].map(|id| (has(&w, id, Deposit::Salt), has(&w, id, Deposit::Copper))), [(0.1, 0.0), (0.0, 0.1)]);
        // Where each hearth keeps its store, a client has their own to salt.
        let (mut w, a, _) = world();
        assert!(w.cfg.household_stores);
        w.sim_mut(a[1]).patron = Some(a[0]);
        w.sim_mut(a[0]).store = 30.0;
        give(&mut w, a[1], Deposit::Salt, 0.1);
        exchange(&mut w, &a);
        assert_eq!([a[0], a[1]].map(|id| has(&w, id, Deposit::Salt)), [0.0, 0.1]);
        // A wife eats at her husband's hearth, and her salt goes there.
        let (mut w, a, _) = world();
        (w.sim_mut(a[0]).sex, w.sim_mut(a[1]).sex) = (crate::sim::Sex::Male, crate::sim::Sex::Female);
        crate::marriage::marry(&mut w, a[0], a[1]);
        w.sim_mut(a[0]).store = 30.0;
        give(&mut w, a[1], Deposit::Salt, 0.1);
        exchange(&mut w, &a);
        assert_eq!([a[0], a[1]].map(|id| has(&w, id, Deposit::Salt)), [0.1, 0.0]);
    }

    #[test]
    fn whoever_can_spare_it_is_asked_though_others_have_more() {
        let (mut w, a, _) = world();
        let blade = Artifact::CopperWeapon;
        // As many as are asked have more than the last, and need all they have.
        for &id in &a[1..=ASKS] {
            give(&mut w, id, Deposit::Copper, 5.0);
            w.ores.wants.insert(id, Wants { stock: [10.0, 0.0, 0.0, 0.0, 0.0], own: NO_ORE });
        }
        give(&mut w, a[ASKS + 1], Deposit::Copper, 2.0);
        w.sim_mut(a[0]).store = 60.0;
        look_round(&mut w, &a);
        let order = Order { user: a[0], payer: a[0], maker: None, camp: HERE };
        assert!(could_have_made(&w, order, blade) && melt_for(&mut w, order, blade));
        assert!(a[1..=ASKS].iter().all(|&id| has(&w, id, Deposit::Copper) == 5.0));
        assert!((2.0 - has(&w, a[ASKS + 1], Deposit::Copper) - mining::recipe(&w, blade).0[CU]).abs() < 1e-5);
    }

    #[test]
    fn metal_that_is_gone_costs_nobody_anything() {
        let (mut w, a, _) = world();
        give(&mut w, a[1], Deposit::Copper, 5.0);
        w.sim_mut(a[0]).store = 60.0;
        look_round(&mut w, &a);
        let (order, blade) = (Order { user: a[0], payer: a[0], maker: None, camp: HERE }, Artifact::CopperWeapon);
        assert!(could_have_made(&w, order, blade));
        give(&mut w, a[1], Deposit::Copper, 0.0);
        let stores = |w: &World| [a[0], a[1]].map(|id| (w.sim(id).store, w.sim(id).grain, w.sim(id).coin));
        let before = stores(&w);
        assert!(gathers(&mut w, order, blade).is_none() && !melt_for(&mut w, order, blade));
        assert!(stores(&w) == before && w.stats.ores == Tally::default());

        // A blade of one's own that there is no copper for is put aside, and nobody goes hungry for it.
        let (mut w, a, _) = world();
        w.sim_mut(a[0]).project = Some(crate::sim::Project { artifact: blade, progress: 0.0, recipient: a[0], payer: None });
        w.sim_mut(a[0]).starvation = -1.0;
        rest::spend_free_time(&mut w, &a, &vec![0.1; a.len()]);
        assert!(w.sim(a[0]).project.is_none() && w.sim(a[0]).goods[blade as usize] == 0 && w.stats.ores.used == [0.0; Deposit::COUNT]);
    }

    #[test]
    fn nobody_pays_with_the_copper_that_goes_into_their_blade() {
        let (mut w, a, _) = world();
        let blade = Artifact::CopperWeapon;
        let need = mining::recipe(&w, blade).0[CU];
        let own = 0.5 * need;
        give(&mut w, a[0], Deposit::Copper, own);
        give(&mut w, a[1], Deposit::Copper, 5.0);
        w.sim_mut(a[0]).store = blade.food_cost(&w);
        sure_of(&mut w, &a, Deposit::Copper);
        money::dawn(&mut w);
        look_round(&mut w, &a);
        let order = Order { user: a[0], payer: a[0], maker: None, camp: HERE };
        let came = all(&w, Deposit::Copper) as f64;
        assert!(melt_for(&mut w, order, blade));
        assert_eq!(has(&w, a[0], Deposit::Copper), 0.0);
        assert!((has(&w, a[1], Deposit::Copper) - (5.0 - (need - own))).abs() < 1e-5);
        let there = all(&w, Deposit::Copper) as f64 + w.stats.ores.used[CU] + w.stats.ores.lost[CU];
        assert!((came - there).abs() < 1e-5 && (w.stats.ores.used[CU] - need as f64).abs() < 1e-5, "{came} came and {there} is accounted for");
    }

    // ---- What becomes of it ----

    #[test]
    fn it_goes_to_heirs_raiders_and_overlords() {
        let (mut w, a, b) = world();
        let child = a[5];
        w.sim_mut(a[4]).children.push(child);
        give(&mut w, a[4], Deposit::Iron, 3.0);
        w.sim_mut(a[4]).alive = false;
        money::inherit(&mut w, a[4], None);
        assert_eq!((has(&w, child, Deposit::Iron), has(&w, a[4], Deposit::Iron)), (3.0, 0.0));
        // Nobody carries more than they can, and whoever leads has twice as much.
        let party = [b[0], b[1], b[2]];
        guilds::loot(&mut w, &a, b[0], &party, 0.5);
        let got = party.map(|id| has(&w, id, Deposit::Iron));
        assert!((got[0] - 0.75).abs() < 1e-5 && (got[1] - 0.375).abs() < 1e-5 && got[1] == got[2], "{got:?}");
        assert_eq!(w.stats.mining.looted[FE], 1.5);
        give(&mut w, child, Deposit::Iron, 100.0);
        loot(&mut w, &a, b[0], &party, 0.5);
        assert!((all(&w, Deposit::Iron) - 101.5).abs() < 1e-3 && (has(&w, child, Deposit::Iron) - 94.0).abs() < 1e-3);
        // An overlord's chief has a share of everybody's.
        w.activate(0);
        w.tribes[1].chief = Some(b[5]);
        mining::pay_tribute(&mut w, (0, 1), 0.1, 0.5, None);
        assert!((has(&w, b[5], Deposit::Iron) - 4.7).abs() < 1e-3 && (w.stats.ores.lost[FE] - 4.7).abs() < 1e-3);
    }

    #[test]
    fn without_it_or_without_purses_nothing_changes() {
        for off in [Config { own_metal: false, ..Config::default() }, Config { emergent_money: false, ..Config::default() }, Config { mining: false, ..Config::default() }] {
            let (mut w, a, _) = world();
            w.cfg = off;
            assert!(!on(&w) && uses(&w, a[0], Deposit::Copper).is_none() && stocked(&w, a[0], Artifact::CopperWeapon) && year(&w) == Year::default());
            assert!(could_have_made(&w, Order { user: a[0], payer: a[0], maker: None, camp: HERE }, Artifact::CopperWeapon));
            used(&mut w, Deposit::Salt, 1.0);
            dawn(&mut w);
            assert!(w.stats.ores == Tally::default() && w.ores.wants.is_empty());
        }
    }

    #[test]
    fn over_a_run_all_of_it_is_somewhere() {
        let mut w = World::new(Config { years: 60, farming_tribes: 4, tech_eras: false, homes: false, ..Config::default() }, 1);
        while w.month < 60 * 12 && !w.is_extinct() {
            w.step_month();
            assert!(w.tribes.iter().all(|t| t.resources == NO_ORE && !t.salted));
        }
        let (m, o) = (&w.stats.mining, &w.stats.ores);
        assert!(m.mined[CU] > 0.0 && m.mined[SALT] > 0.0 && m.copper_weapons > 0 && o.salted > 0 && o.months[0] > 0.0, "{m:?} {o:?}");
        for kind in Deposit::ALL {
            let k = kind as usize;
            assert!(w.sims.iter().all(|s| s.purse.ore[k] >= 0.0 && s.purse.ore[k].is_finite()));
            let came = m.mined[k] as f64 + m.scrapped[k] as f64 + o.brought[k];
            let there: f64 = w.sims.iter().map(|s| s.purse.ore[k] as f64).sum::<f64>() + o.used[k] + o.lost[k];
            assert!((came - there).abs() < 0.5 + 0.005 * came, "{}: {came} came and {there} is accounted for", kind.name());
        }
    }
}
