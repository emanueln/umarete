//! A stamp says who stands behind a coin. A scale says what is in it.
//!
//! A chief who needs coin now can have copper struck with some of the silver.
//! Payers part with the light coins first. People who have weighed them give
//! less for them, and word of a bad stamp gets ahead of whoever bears it.
//!
//! A deposit is a debt of the chest. The coins stay where they were put, save
//! what the keeper lends out. A bill lets one desk pay out on the word of
//! another. The paying desk gets a claim where the bill was written, and
//! opposite claims can be struck off without moving any coin down the road.

use crate::guilds::{self, GuildKind};
use crate::interest::{self, Lender};
use crate::maths::pick;
use crate::publicworks;
use crate::reputation;
use crate::genes::Trait;
use crate::sim::SimId;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::trade;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

const DUST: f32 = 1e-5;
const FINENESS: f32 = 0.5;
const RESERVE: f32 = 0.65;
const TERM: u32 = 24;
const TRUST: f32 = -0.18;
const BILL_FEE: f32 = 0.025;
const BILL_SHARE: f32 = 0.8;
const PARTNER_SHARE: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Desk {
    House(usize),
    Temple(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Holder {
    Person(SimId),
    House(usize),
    Temple(usize),
    Bank(Desk),
    Seat(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Stamp {
    // Base coins come first when their holder chooses what to part with.
    sound: bool,
    tribe: u32,
    ruler: SimId,
}

/// Only marked coin needs a second entry. The unmarked balance is full weight.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marks(BTreeMap<Stamp, f32>);

impl Marks {
    fn light(&self) -> f64 {
        self.0.iter().filter(|(stamp, _)| !stamp.sound).map(|(_, &amount)| amount as f64).sum()
    }

    pub(crate) fn counts(&self, world: &World, buyer: SimId, purse: f32) -> f32 {
        self.0.iter().fold(purse, |n, (&stamp, &amount)| n - (1.0 - rate(world, buyer, stamp)) * amount).max(0.0)
    }

    /// A merchant takes light coin first if it is accepted here, then sound coin.
    pub(crate) fn spend_at(&mut self, world: &mut World, buyer: SimId, purse: f32, due: f32) -> (f32, f32, Marks) {
        let (mut left, mut paid, mut clean, mut out) = (due, 0.0, purse, Self::default());
        self.0.retain(|&stamp, amount| {
            clean -= *amount;
            if left > DUST {
                let rate = rate(world, buyer, stamp);
                assayed(world, buyer, stamp, rate);
                if rate > 0.0 {
                    let take = (left / rate).min(*amount);
                    *amount -= take;
                    left -= take * rate;
                    paid += take;
                    spent(world, stamp, take);
                    out.0.insert(stamp, take);
                }
            }
            *amount > 0.0
        });
        let unmarked = left.min(clean).max(0.0);
        (due - left + unmarked, paid + unmarked, out)
    }

    pub(crate) fn add(&mut self, other: Self) {
        for (stamp, amount) in other.0 {
            *self.0.entry(stamp).or_default() += amount;
        }
    }

    /// A share of a purse or parcel, as when it is stolen or divided.
    pub(crate) fn share(&mut self, share: f32) -> Self {
        let mut out = Self::default();
        let share = share.clamp(0.0, 1.0);
        self.0.retain(|&stamp, amount| {
            let part = *amount * share;
            *amount -= part;
            if part > 0.0 {
                out.0.insert(stamp, part);
            }
            *amount > 0.0
        });
        out
    }

    fn spend(&mut self, mut amount: f32) -> Self {
        let mut out = Self::default();
        self.0.retain(|&stamp, held| {
            let part = amount.min(*held).max(0.0);
            if part > 0.0 {
                out.0.insert(stamp, part);
                *held -= part;
                amount -= part;
            }
            *held > 0.0
        });
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Loan {
    principal: f32,
    due: f32,
    rate: f32,
    since: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Bank {
    cash: f32,
    deposits: BTreeMap<SimId, f32>,
    loans: BTreeMap<SimId, Loan>,
    escrow: f32,
    /// Cash here that belongs to another desk, until their books can be set against ours.
    drafts: BTreeMap<Desk, f32>,
    run: bool,
}

impl Bank {
    fn deposits(&self) -> f32 {
        self.deposits.values().sum()
    }

    fn free(&self) -> f32 {
        (self.cash - self.reserved()).max(0.0)
    }

    fn reserved(&self) -> f32 {
        self.escrow + self.drafts.values().sum::<f32>()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bill {
    issuer: Desk,
    partner: Desk,
    bearer: usize,
    pub(crate) amount: f32,
    pub(crate) fee: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    marks: BTreeMap<Holder, Marks>,
    tasted: BTreeMap<(u32, Stamp), u8>,
    banks: BTreeMap<Desk, Bank>,
    bills: BTreeMap<u32, Bill>,
    serial: u32,
    pub tally: Tally,
    pub(crate) road: Marks,
    pub(crate) road_robbed: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub debasements: u32,
    pub extra_coin: f64,
    pub light_spent: f64,
    pub light_held: f64,
    pub light_removed: f64,
    pub exchanges: u32,
    pub exchanged: f64,
    pub discounts: u32,
    pub refusals: u32,
    pub deposits: f64,
    pub deposits_held: f64,
    pub cash_held: f64,
    pub lent_outstanding: f64,
    pub loans: u32,
    pub lent: f64,
    pub runs: u32,
    pub losses: f64,
    pub issued: u32,
    pub redeemed: u32,
    pub defaulted: u32,
    pub spared_bandits: f64,
    pub spared_pirates: f64,
}

pub fn on(world: &World) -> bool {
    world.cfg.banking
}

pub(crate) fn take(world: &mut World, from: Holder, amount: f32, fraction: Option<f32>) -> Marks {
    if !on(world) || amount <= 0.0 {
        return Marks::default();
    }
    let Some(marks) = world.banking.marks.get_mut(&from) else { return Marks::default() };
    let out = match fraction {
        Some(share) => marks.share(share),
        None => marks.spend(amount),
    };
    if marks.0.is_empty() {
        world.banking.marks.remove(&from);
    }
    out
}

pub(crate) fn put(world: &mut World, to: Holder, marks: Marks) {
    if on(world) && !marks.0.is_empty() {
        world.banking.marks.entry(to).or_default().add(marks);
    }
}

pub(crate) fn move_marks(world: &mut World, from: Holder, to: Holder, amount: f32, share: Option<f32>) {
    let marks = take(world, from, amount, share);
    put(world, to, marks);
}

/// Coin taken out of circulation, whether buried, melted, sunk or sent abroad.
pub(crate) fn discard(world: &mut World, marks: Marks) {
    world.banking.tally.light_removed += marks.light();
}

pub(crate) fn remove(world: &mut World, from: Holder, amount: f32, share: Option<f32>) {
    if on(world) {
        let marks = take(world, from, amount, share);
        discard(world, marks);
    }
}

pub(crate) fn road_sunk(world: &mut World, share: f32) {
    if on(world) {
        let marks = world.banking.road.share(share);
        discard(world, marks);
    }
}

pub(crate) fn road_robbed(world: &mut World, share: f32, pirates: bool) {
    if on(world) {
        let lost = &mut world.banking.road_robbed[pirates as usize];
        *lost += (1.0 - *lost) * share;
    }
}

pub(crate) fn road_paid(world: &mut World, to: SimId, share: f32) {
    if on(world) {
        let marks = world.banking.road.share(share);
        put(world, Holder::Person(to), marks);
    }
}

fn balance(world: &World, holder: Holder) -> f32 {
    match holder {
        Holder::Person(id) => world.sim(id).coin,
        Holder::House(g) => world.guilds[g].coffer,
        Holder::Temple(i) => world.public_works.all[i].coin,
        Holder::Bank(desk) => world.banking.banks.get(&desk).map_or(0.0, |b| b.cash),
        Holder::Seat(t) => world.vaults.get(&t).map_or(0.0, |v| v.coin),
    }
}

fn purse(world: &mut World, holder: Holder) -> &mut f32 {
    match holder {
        Holder::Person(id) => &mut world.holdings_mut(id).coin,
        Holder::House(g) => &mut world.guilds[g].coffer,
        Holder::Temple(i) => &mut world.public_works.all[i].coin,
        Holder::Bank(desk) => &mut world.banking.banks.entry(desk).or_default().cash,
        Holder::Seat(t) => &mut world.vaults.get_mut(&t).expect("seat holds its coin").coin,
    }
}

/// Move actual coin. Claims are changed separately by whoever keeps the book.
fn pay(world: &mut World, from: Holder, to: Holder, sum: f32, mixed: bool) -> f32 {
    let has = balance(world, from);
    let sum = sum.min(has).max(0.0);
    if sum > 0.0 && from != to {
        move_marks(world, from, to, sum, mixed.then_some(sum / has));
        *purse(world, from) -= sum;
        *purse(world, to) += sum;
    }
    sum
}

/// The call to the mint is most tempting when the chief needs a payroll or when
/// the silver on the bench is nearly gone. A prudent chief has a name to lose.
pub(crate) fn alloys(world: &mut World, ruler: SimId, silver: f32, copper: f32) -> f32 {
    if !on(world) || world.tribe.chief != Some(ruler) || silver <= DUST || copper <= DUST {
        return 0.0;
    }
    let s = world.sim(ruler);
    let home = s.tribe;
    let pressed = crate::sieges::busy(world, home) || world.tribe.civil_war.is_some()
        || world.tribes.iter().any(|t| t.id != home && world.relation(home, t.id) < -0.55)
        || world.sim(crate::household::owner(world, ruler)).store < crate::food::need(world, ruler);
    let short = silver < 0.35 && s.coin < 6.0;
    if !pressed && !short {
        return 0.0;
    }
    let name = reputation::regard(world, ruler).max(0.0);
    let seen = world.banking.tasted.get(&(home, Stamp { sound: false, tribe: home, ruler })).copied().unwrap_or(0);
    let chance = (0.2 + s.t(Trait::Ambition) / 200.0 - name * 0.35 - f32::from(seen) * 0.045).clamp(0.05, 0.85);
    if world.banking_rng.gen_bool(chance as f64) { silver.min(copper) } else { 0.0 }
}

/// Each matched measure of silver and copper strikes twice as many stamped pieces.
pub(crate) fn struck(world: &mut World, recipient: SimId, ruler: SimId, silver: f32, alloy: f32, fee: f32) {
    if !on(world) || silver <= DUST {
        return;
    }
    let tribe = world.sim(ruler).tribe;
    let rate = crate::mining::SILVER_COIN;
    let mut coins = Marks::default();
    if silver > alloy {
        coins.0.insert(Stamp { sound: true, tribe, ruler }, (silver - alloy) * rate);
    }
    if alloy > 0.0 {
        coins.0.insert(Stamp { sound: false, tribe, ruler }, 2.0 * alloy * rate);
        let tally = &mut world.banking.tally;
        tally.debasements += 1;
        tally.extra_coin += (alloy * rate) as f64;
        if tally.debasements == 1 {
            let text = format!("{} of the {} had copper beaten into their silver. Twice as many pieces bore the same stamp", person(ruler), people(tribe));
            world.chronicle(ChronicleKind::Discovery, 2, tribe, text);
        }
    }
    if fee > 0.0 && recipient != ruler {
        put(world, Holder::Person(ruler), coins.share(fee / ((silver + alloy) * rate)));
    }
    put(world, Holder::Person(recipient), coins);
}

fn skill(world: &World, buyer: SimId) -> u8 {
    let knows = world.sim(buyer).knows;
    1 + tech::knows(knows, Tech::Weights) as u8 + tech::knows(knows, Tech::Writing) as u8
}

pub(crate) fn rate(world: &World, to: SimId, stamp: Stamp) -> f32 {
    if stamp.sound {
        return 1.0;
    }
    let tribe = world.sim(to).tribe;
    let seen = world.banking.tasted.get(&(tribe, stamp)).copied().unwrap_or(0);
    if seen >= 7 && tribe != stamp.tribe {
        return 0.0;
    }
    let proof = seen.saturating_add(skill(world, to) - 1);
    1.0 - (1.0 - FINENESS) * (proof as f32 / 5.0).min(1.0)
}

/// An assay leaves a mark on the ruler's name as well as the price.
pub(crate) fn spent(world: &mut World, stamp: Stamp, amount: f32) {
    if !stamp.sound {
        world.banking.tally.light_spent += amount as f64;
    }
}

pub(crate) fn assayed(world: &mut World, to: SimId, stamp: Stamp, took: f32) {
    if !on(world) || stamp.sound {
        return;
    }
    let tribe = world.sim(to).tribe;
    let skill = skill(world, to);
    if took <= 0.0 {
        world.banking.tally.refusals += 1;
        return;
    }
    world.banking.tally.discounts += (took < 1.0) as u32;
    let seen = world.banking.tasted.entry((tribe, stamp)).or_default();
    let before = *seen;
    if world.banking_rng.gen_bool(0.28 + 0.2 * f64::from(skill)) {
        *seen = (*seen + skill).min(9);
    }
    let after = *seen;
    if before < 4 && after >= 4 {
        reputation::bad_mint(world, tribe, stamp.tribe, stamp.ruler);
        let text = format!("The {} weighed the silver of {} and found copper under the stamp", people(tribe), person(stamp.ruler));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
    if tribe != stamp.tribe && before < 7 && after >= 7 {
        let text = format!("Moneychangers among the {} turned away the stamp of {}", people(tribe), person(stamp.ruler));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

pub(crate) fn foreign(world: &mut World, to: Holder, amount: f32) {
    if on(world) && amount > 0.0 {
        let stamp = Stamp { sound: true, tribe: u32::MAX, ruler: u32::MAX };
        put(world, to, Marks(BTreeMap::from([(stamp, amount)])));
    }
}

pub(crate) fn bad_coin(world: &World, holder: Holder) -> impl Iterator<Item = (Stamp, f32)> + '_ {
    world.banking.marks.get(&holder).into_iter().flat_map(|marks| &marks.0)
        .filter(|(stamp, _)| !stamp.sound).map(|(&stamp, &amount)| (stamp, amount))
}

pub(crate) fn value(world: &World, from: SimId, to: SimId) -> f32 {
    accepted(world, Holder::Person(from), to)
}

pub(crate) fn accepted(world: &World, from: Holder, to: SimId) -> f32 {
    let coins = balance(world, from);
    world.banking.marks.get(&from).map_or(coins, |m| m.counts(world, to, coins))
}

pub(crate) fn tender(world: &mut World, from: Holder, to: Holder, examiner: SimId, due: f32) -> (f32, f32) {
    if from == to {
        return (0.0, 0.0);
    }
    let (value, paid, marks) = offered(world, from, examiner, due);
    if paid > 0.0 {
        *purse(world, to) += paid;
    }
    put(world, to, marks);
    (value, paid)
}

pub(crate) fn offered(world: &mut World, from: Holder, examiner: SimId, due: f32) -> (f32, f32, Marks) {
    if due <= 0.0 {
        return (0.0, 0.0, Marks::default());
    }
    let has = balance(world, from);
    let marked = world.banking.marks.remove(&from).unwrap_or_default();
    let (mut count, mut paid, mut issued, mut left) = (0.0, 0.0, Marks::default(), Marks::default());
    let mut clean = has;
    for (stamp, amount) in marked.0 {
        clean -= amount;
        let rate = rate(world, examiner, stamp);
        let part = if count < due && rate > 0.0 { ((due - count) / rate).min(amount) } else { 0.0 };
        if part > 0.0 || rate <= 0.0 && count < due {
            assayed(world, examiner, stamp, rate);
        }
        if part > 0.0 {
            issued.0.insert(stamp, part);
            paid += part;
            spent(world, stamp, part);
            count += part * rate;
        }
        if part < amount {
            left.0.insert(stamp, amount - part);
        }
    }
    let unmarked = (due - count).min(clean).max(0.0);
    paid += unmarked;
    put(world, from, left);
    if paid > 0.0 {
        *purse(world, from) -= paid;
    }
    (count + unmarked, paid, issued)
}

/// An agreed stock of one stamp, or the full-weight remainder.
pub(crate) fn pick_coins(world: &mut World, holder: Holder, stamp: Option<Stamp>, sum: f32) -> Marks {
    let Some(marks) = world.banking.marks.get_mut(&holder) else { return Marks::default() };
    let mut out = Marks::default();
    let mut left = sum;
    marks.0.retain(|&tag, amount| {
        if stamp == Some(tag) || stamp.is_none() && tag.sound {
            let part = left.min(*amount).max(0.0);
            if part > 0.0 {
                out.0.insert(tag, part);
                *amount -= part;
                left -= part;
            }
        }
        *amount > 0.0
    });
    if marks.0.is_empty() {
        world.banking.marks.remove(&holder);
    }
    out
}

fn holder(desk: Desk) -> Holder {
    match desk {
        Desk::House(g) => Holder::House(g),
        Desk::Temple(i) => Holder::Temple(i),
    }
}

fn tribe_of(world: &World, id: u32) -> Option<&Tribe> {
    std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == id)
}

fn office(world: &World, desk: Desk) -> (Option<SimId>, u32, usize) {
    match desk {
        Desk::House(g) => {
            let g = &world.guilds[g];
            (world.sim(g.master).alive.then_some(g.master), g.tribe, g.cell)
        }
        Desk::Temple(i) => {
            let work = &world.public_works.all[i];
            let keeper = tribe_of(world, work.tribe).and_then(|tribe| {
                let local = |id| {
                    let s = world.sim(id);
                    s.alive && s.tribe == work.tribe && s.camp == work.cell && s.is_adult() && !s.is_bound(world.month)
                };
                tribe.members.iter().copied().filter(|&id| local(id))
                    .find(|&id| specialists::is_priest(world.sim(id)) && world.sim(id).faith == work.faith)
                    .or_else(|| tribe.chief.filter(|&id| local(id)))
                    .or_else(|| tribe.members.iter().copied().find(|&id| local(id)))
            });
            (keeper, work.tribe, work.cell)
        }
    }
}

fn open(world: &World, desk: Desk) -> bool {
    match desk {
        Desk::House(g) => {
            let g = &world.guilds[g];
            g.ended.is_none() && world.sim(g.master).alive && matches!(g.kind, GuildKind::Merchant | GuildKind::Scribal)
        }
        Desk::Temple(i) => {
            let w = &world.public_works.all[i];
            w.kind == publicworks::Kind::Temple && w.done.is_some() && w.state >= 0.5 && office(world, desk).0.is_some()
        }
    }
}

fn deposit(world: &mut World, desk: Desk, id: SimId, sum: f32) -> f32 {
    if !open(world, desk) || sum <= DUST {
        return 0.0;
    }
    let (Some(keeper), tribe, _) = office(world, desk) else { return 0.0 };
    let from = Holder::Person(id);
    let foreign = world.sim(id).tribe != tribe || world.banking.marks.get(&from).is_some_and(|m| m.0.keys().any(|s| s.tribe != tribe));
    let rough = bad_coin(world, from).next().is_some();
    let fee = if rough { 0.04 } else if foreign { 0.02 } else { 0.0 };
    let (worth, paid, mut marks) = offered(world, from, keeper, sum);
    let charged = worth * fee;
    if paid > 0.0 {
        put(world, holder(desk), marks.share(charged / paid));
        *purse(world, holder(desk)) += charged;
        put(world, Holder::Bank(desk), marks);
        *purse(world, Holder::Bank(desk)) += paid - charged;
        // A claim is in the value accepted, even when the coins in the chest are light.
        *world.banking.banks.get_mut(&desk).expect("open book").deposits.entry(id).or_default() += worth - charged;
        world.banking.tally.deposits += (worth - charged) as f64;
    }
    worth - charged
}

/// The keeper buys unfamiliar coin on their own account, with full-weight
/// coin from the house's purse. Depositors' reserves stay in their chest.
fn exchange(world: &mut World, desk: Desk, id: SimId, stamp: Stamp, want: f32) -> f32 {
    if !open(world, desk) {
        return 0.0;
    }
    let (Some(keeper), tribe, _) = office(world, desk) else { return 0.0 };
    if id == keeper || stamp.sound && stamp.tribe == tribe {
        return 0.0;
    }
    let from = Holder::Person(id);
    let to = holder(desk);
    let rate = rate(world, keeper, stamp);
    assayed(world, keeper, stamp, rate);
    if rate <= 0.0 {
        return 0.0;
    }
    let price = rate * if stamp.sound { 0.98 } else { 0.96 };
    let held = world.banking.marks.get(&from).and_then(|m| m.0.get(&stamp)).copied().unwrap_or(0.0);
    let coin = want.min(held).min((sound(world, to) * 0.2) / price);
    if coin <= DUST {
        return 0.0;
    }
    let marks = pick_coins(world, from, Some(stamp), coin);
    let got = coin * price;
    pay_sound(world, to, from, got);
    *purse(world, from) -= coin;
    *purse(world, to) += coin;
    put(world, to, marks);
    let tally = &mut world.banking.tally;
    tally.exchanges += 1;
    tally.exchanged += coin as f64;
    got
}

fn withdraw(world: &mut World, desk: Desk, id: SimId, want: f32) -> f32 {
    let b = &world.banking.banks[&desk];
    let due = want.min(b.deposits.get(&id).copied().unwrap_or(0.0));
    let available = b.free();
    if due <= DUST {
        return 0.0;
    }
    let sound = due.min((sound(world, Holder::Bank(desk)) - b.reserved()).max(0.0));
    pay_sound(world, Holder::Bank(desk), Holder::Person(id), sound);
    let (mixed, _) = tender_limited(world, desk, id, due - sound, available - sound);
    let got = sound + mixed;
    let b = world.banking.banks.get_mut(&desk).expect("open book");
    let rest = b.deposits[&id] - got;
    if rest <= DUST { b.deposits.remove(&id); } else { b.deposits.insert(id, rest); }
    if b.deposits.is_empty() {
        b.run = false;
    } else if got + DUST < due && !b.run {
        b.run = true;
        world.banking.tally.runs += 1;
    }
    got
}

/// Cash earmarked for a bill cannot fund a withdrawal or a loan.
fn tender_limited(world: &mut World, desk: Desk, id: SimId, due: f32, available: f32) -> (f32, f32) {
    let cash = balance(world, Holder::Bank(desk));
    if cash <= 0.0 {
        return (0.0, 0.0);
    }
    let set_aside = (cash - available).clamp(0.0, cash);
    let reserve = world.banking.banks[&desk].reserved().min(set_aside);
    let mut reserved = pick_coins(world, Holder::Bank(desk), None, reserve);
    let rest = set_aside - reserve;
    reserved.add(take(world, Holder::Bank(desk), rest, Some(rest / (cash - reserve).max(DUST))));
    *purse(world, Holder::Bank(desk)) -= set_aside;
    let got = tender(world, Holder::Bank(desk), Holder::Person(id), id, due);
    let cash = purse(world, Holder::Bank(desk));
    *cash = (*cash + set_aside).max(0.0);
    put(world, Holder::Bank(desk), reserved);
    got
}

fn lend(world: &mut World, desk: Desk, id: SimId, want: f32) -> f32 {
    let (Some(keeper), _, _) = office(world, desk) else { return 0.0 };
    let b = &world.banking.banks[&desk];
    let principal: f32 = b.loans.values().map(|l| l.principal).sum();
    let deposits = b.deposits();
    let cash_to_spare = b.free() - deposits * RESERVE;
    let sum = want.min(cash_to_spare).min(deposits * (1.0 - RESERVE) - principal);
    if id == keeper || b.run || sum < 0.5 || b.loans.contains_key(&id)
        || !interest::on(world) || !interest::agree(world, keeper, id, sum, true)
    {
        return 0.0;
    }
    let rate = interest::stands_at(world, keeper, id, sum);
    let (lent, _) = tender_limited(world, desk, id, sum, cash_to_spare);
    if lent > DUST {
        world.banking.banks.get_mut(&desk).expect("open book").loans.insert(id, Loan { principal: lent, due: lent, rate, since: world.month });
        let tally = &mut world.banking.tally;
        tally.loans += 1;
        tally.lent += lent as f64;
        interest::lent(world, Lender::House, keeper, id, lent, rate);
    }
    lent
}

pub(crate) fn owed(world: &World, id: SimId) -> f32 {
    world.banking.banks.values().filter_map(|b| b.loans.get(&id)).map(|l| l.due).sum()
}

fn payment(world: &mut World, desk: Desk, id: SimId, estate: bool) {
    let (keeper, tribe, _) = office(world, desk);
    let Some(mut loan) = world.banking.banks.get_mut(&desk).and_then(|b| b.loans.remove(&id)) else { return };
    let age = world.month - loan.since;
    if !estate {
        let on_top = (loan.due * loan.rate / 12.0).min((loan.principal * 2.0 - loan.due).max(0.0));
        loan.due += on_top;
        interest::earned(world, Lender::House, on_top);
    }
    let purse = world.sim(id).coin;
    if let Some(keeper) = keeper
        && (estate || purse >= loan.due + 2.0 || age >= TERM)
    {
        let due = if estate { loan.due } else { loan.due.min((purse - 1.0).max(0.0)) };
        loan.due -= tender(world, Holder::Person(id), Holder::Bank(desk), keeper, due).0;
    }
    if loan.due <= DUST {
        reputation::paid_back(world, tribe, id);
    } else if estate || !world.sim(id).alive || age >= 2 * TERM {
        interest::lost(world, Lender::House, loan.due);
        reputation::defaulted(world, tribe, id);
    } else {
        world.banking.banks.get_mut(&desk).expect("open book").loans.insert(id, loan);
    }
}

fn estate_heir(world: &World, dead: SimId, heir: Option<SimId>) -> Option<SimId> {
    let living = |id| id != dead && world.sim(id).alive;
    heir.filter(|&id| living(id))
        .or_else(|| crate::coin::next_of_kin(world, dead).first().copied())
        .or_else(|| {
            let tribe = tribe_of(world, world.sim(dead).tribe)?;
            tribe.chief.filter(|&id| living(id)).or_else(|| tribe.members.iter().copied().find(|&id| living(id)))
        })
}

pub(crate) fn estate(world: &mut World, dead: SimId, heir: Option<SimId>) {
    if !on(world) || world.banking.banks.is_empty() {
        return;
    }
    let desks: Vec<_> = world.banking.banks.keys().copied().collect();
    let mut successor = None;
    for desk in desks {
        payment(world, desk, dead, true);
        let b = world.banking.banks.get_mut(&desk).expect("open book");
        let Some(claim) = b.deposits.remove(&dead) else { continue };
        let to = *successor.get_or_insert_with(|| estate_heir(world, dead, heir));
        if let Some(to) = to {
            *world.banking.banks.get_mut(&desk).expect("open book").deposits.entry(to).or_default() += claim;
        } else {
            write_off(world, desk, claim);
        }
    }
}

fn write_off(world: &mut World, desk: Desk, claim: f32) {
    let b = world.banking.banks.get_mut(&desk).expect("open book");
    if b.deposits.is_empty() {
        b.run = false;
    }
    world.banking.tally.losses += claim as f64;
}

pub(crate) fn departing(world: &mut World, id: SimId) {
    if !on(world) {
        return;
    }
    if !world.sim(id).alive {
        return estate(world, id, None);
    }
    let desks: Vec<_> = world.banking.banks.keys().copied().collect();
    for desk in desks {
        withdraw(world, desk, id, f32::MAX);
        let claim = world.banking.banks.get_mut(&desk).expect("open book").deposits.remove(&id).unwrap_or(0.0);
        write_off(world, desk, claim);
        payment(world, desk, id, true);
    }
}

pub(crate) fn cash(world: &World) -> f32 {
    world.banking.banks.values().map(|b| b.cash).sum()
}

/// The clear part of a chest goes back to its depositors, pro rata. Claims
/// against a robbed or failed chest are written down, including other desks'.
fn close(world: &mut World, desk: Desk, thief: Option<SimId>, sacked: bool) -> f32 {
    let Some(b) = world.banking.banks.get(&desk) else { return 0.0 };
    let (keeper, tribe, _) = office(world, desk);
    let cash = b.cash;
    let stolen = if sacked { cash * 0.7 } else { 0.0 };
    if let Some(to) = thief {
        pay(world, Holder::Bank(desk), Holder::Person(to), stolen, true);
    } else if stolen > 0.0 {
        remove(world, Holder::Bank(desk), stolen, Some(0.7));
        *purse(world, Holder::Bank(desk)) -= stolen;
    }
    let Bank { deposits, drafts, run, escrow, loans, .. } = world.banking.banks.get(&desk).expect("open book").clone();
    for loan in loans.values() {
        interest::lost(world, Lender::House, loan.due);
    }
    let claims = deposits.values().chain(drafts.values()).sum::<f32>() + escrow;
    let available = balance(world, Holder::Bank(desk));
    let ratio = (available / claims.max(DUST)).min(1.0);
    let mut lost = 0.0;
    for (partner, claim) in drafts {
        if open(world, partner) {
            lost += claim - pay(world, Holder::Bank(desk), holder(partner), claim * ratio, true);
        } else {
            lost += claim;
        }
    }
    let pending: Vec<_> = world.banking.bills.iter().filter(|(_, bill)| bill.issuer == desk).map(|(&id, &bill)| (id, bill)).collect();
    for (id, bill) in pending {
        world.banking.bills.remove(&id);
        world.banking.tally.defaulted += 1;
        let claim = bill.amount + bill.fee;
        lost += claim - pay_bearer(world, desk, bill.bearer, claim * ratio);
    }
    lost += repay_deposits(world, desk, deposits);
    let remaining = balance(world, Holder::Bank(desk));
    let looted = thief.is_some() && sacked;
    if let Some(to) = thief.filter(|_| looted).or(keeper) {
        pay(world, Holder::Bank(desk), Holder::Person(to), remaining, true);
    } else if remaining > 0.0 {
        remove(world, Holder::Bank(desk), remaining, Some(1.0));
        world.stats.guilds.coin_buried += remaining;
    }
    world.banking.banks.remove(&desk);
    // Recover the desk's claims from partners that still hold its remittance.
    let credits: Vec<_> = world.banking.banks.iter().filter_map(|(&other, bank)| bank.drafts.get(&desk).map(|&sum| (other, sum))).collect();
    for (other, sum) in credits {
        clear(world, other, desk, sum);
        if let Desk::House(g) = desk {
            pay_bearer(world, other, g, sum);
        }
    }
    world.banking.tally.losses += lost as f64;
    if claims > DUST {
        world.banking.tally.runs += !run as u32;
        let chest = match desk { Desk::Temple(_) => "the great temple's chest", Desk::House(_) => "the house's chest" };
        let text = format!("The {} came for their silver. There was {:.1} coin they would never see again from {chest}", people(tribe), world.coins(lost));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
    if looted { stolen + remaining } else { stolen }
}

/// Divide the remaining chest by depositor acceptance, offering the least
/// widely accepted stamps first so sound coin covers those who refuse them.
fn repay_deposits(world: &mut World, desk: Desk, deposits: BTreeMap<SimId, f32>) -> f32 {
    let from = Holder::Bank(desk);
    let cash = balance(world, from);
    let marks = take(world, from, cash, Some(1.0));
    *purse(world, from) = 0.0;
    let marked_total: f32 = marks.0.values().sum();
    let mut unmarked = (cash - marked_total).max(0.0);
    let mut dead_loss = 0.0f32;
    let mut owed: Vec<(SimId, f32)> = Vec::new();
    for (id, claim) in deposits {
        let to = if world.sim(id).alive { Some(id) } else { estate_heir(world, id, None) };
        if let Some(to) = to {
            owed.push((to, claim));
        } else {
            dead_loss += claim;
        }
    }
    let mut stamps: Vec<(Stamp, f32)> = marks.0.into_iter().collect();
    stamps.sort_by_key(|&(stamp, _)| {
        let willing = owed.iter().filter(|&&(to, _)| rate(world, to, stamp) > 0.0).count();
        (willing, stamp)
    });
    let mut total_paid = 0.0f32;
    let mut leftover = Marks::default();
    for (stamp, mut amount) in stamps {
        let rates: Vec<f32> = owed.iter().map(|&(to, _)| rate(world, to, stamp)).collect();
        let mut assayed_pair = vec![false; owed.len()];
        while amount > DUST {
            let total_left: f32 = owed.iter().zip(&rates).filter(|&(&(_, left), &r)| left > DUST && r > 0.0).map(|(&(_, left), _)| left).sum();
            if total_left <= DUST {
                break;
            }
            let (pool, mut moved) = (amount, 0.0f32);
            for (i, &mut (to, ref mut left)) in owed.iter_mut().enumerate() {
                let r = rates[i];
                if *left <= DUST || r <= 0.0 {
                    continue;
                }
                let take = (pool * (*left / total_left)).min(*left / r).min(amount);
                if take <= 0.0 {
                    continue;
                }
                if !assayed_pair[i] {
                    assayed(world, to, stamp, r);
                    assayed_pair[i] = true;
                }
                spent(world, stamp, take);
                world.holdings_mut(to).coin += take;
                let mut parcel = Marks::default();
                parcel.0.insert(stamp, take);
                put(world, Holder::Person(to), parcel);
                *left = (*left - take * r).max(0.0);
                amount -= take;
                total_paid += take;
                moved += take;
            }
            if moved <= DUST {
                break;
            }
        }
        if amount > 0.0 {
            leftover.0.insert(stamp, amount);
        }
    }
    while unmarked > DUST {
        let total_left: f32 = owed.iter().filter(|&&(_, left)| left > DUST).map(|&(_, left)| left).sum();
        if total_left <= DUST {
            break;
        }
        let (pool, mut moved) = (unmarked, 0.0f32);
        for &mut (to, ref mut left) in &mut owed {
            if *left <= DUST {
                continue;
            }
            let take = (pool * (*left / total_left)).min(*left).min(unmarked);
            if take <= 0.0 {
                continue;
            }
            world.holdings_mut(to).coin += take;
            *left = (*left - take).max(0.0);
            unmarked -= take;
            total_paid += take;
            moved += take;
        }
        if moved <= DUST {
            break;
        }
    }
    *purse(world, from) = (cash - total_paid).max(0.0);
    put(world, from, leftover);
    dead_loss + owed.into_iter().map(|(_, left)| left).sum::<f32>()
}

fn pay_bearer(world: &mut World, from: Desk, g: usize, sum: f32) -> f32 {
    let house = &world.guilds[g];
    if house.ended.is_none() {
        return pay(world, Holder::Bank(from), Holder::House(g), sum, true);
    }
    let heir = house.members.iter().copied().find(|&id| world.sim(id).alive)
        .or_else(|| world.sim(house.master).alive.then_some(house.master))
        .or_else(|| crate::coin::next_of_kin(world, house.master).first().copied());
    heir.map_or(0.0, |id| pay(world, Holder::Bank(from), Holder::Person(id), sum, true))
}

pub(crate) fn house_ended(world: &mut World, g: usize) {
    if on(world) {
        close(world, Desk::House(g), None, false);
    }
}

pub(crate) fn work_removed(world: &mut World, i: usize, finder: Option<SimId>) {
    if !on(world) {
        return;
    }
    close(world, Desk::Temple(i), None, false);
    let amount = world.public_works.all[i].coin;
    let marks = take(world, Holder::Temple(i), amount, Some(1.0));
    if let Some(id) = finder {
        put(world, Holder::Person(id), marks);
    } else {
        discard(world, marks);
    }
    let shift = |j| if j > i { j - 1 } else { j };
    world.banking.marks = std::mem::take(&mut world.banking.marks).into_iter().map(|(holder, marks)| {
        let holder = match holder {
            Holder::Temple(j) => Holder::Temple(shift(j)),
            Holder::Bank(Desk::Temple(j)) => Holder::Bank(Desk::Temple(shift(j))),
            _ => holder,
        };
        (holder, marks)
    }).collect();
    world.banking.banks = std::mem::take(&mut world.banking.banks).into_iter().map(|(desk, bank)| {
        (if let Desk::Temple(j) = desk { Desk::Temple(shift(j)) } else { desk }, bank)
    }).collect();
}

pub(crate) fn temple_sacked(world: &mut World, i: usize, to: Option<SimId>) -> f32 {
    if on(world) { close(world, Desk::Temple(i), to, true) } else { 0.0 }
}

pub(crate) fn month(world: &mut World) {
    if !on(world) || !guilds::on(world) {
        return;
    }
    let mut desks: Vec<_> = world.banking.banks.keys().copied().collect();
    for desk in desks {
        if !open(world, desk) {
            close(world, desk, None, false);
            continue;
        }
        let b = &world.banking.banks[&desk];
        let accounts: Vec<_> = b.deposits.keys().copied().collect();
        let loans: Vec<_> = b.loans.keys().copied().collect();
        for id in loans {
            payment(world, desk, id, !world.sim(id).alive);
        }
        for id in accounts {
            let s = world.sim(id);
            let bank = &world.banking.banks[&desk];
            let (keeper, tribe, _) = office(world, desk);
            let rush = bank.run || keeper.is_some_and(|id| reputation::name(world, s.tribe, id) < TRUST) || world.relation(s.tribe, tribe) < -0.4;
            if s.alive && (rush || s.coin < 1.0 && s.starvation > 0.0) {
                let want = if rush { f32::MAX } else { 2.0 };
                withdraw(world, desk, id, want);
            }
        }
        let bank = world.banking.banks.get_mut(&desk).expect("open book");
        if bank.run && bank.loans.is_empty() && !bank.deposits.is_empty() {
            close(world, desk, None, false);
        } else if bank.deposits.is_empty() || bank.free() >= bank.deposits() {
            bank.run = false;
        }
    }
    if !world.month.is_multiple_of(3) {
        return;
    }
    desks = guilds::houses(world).into_iter().map(|g| Desk::House(g as usize)).collect();
    desks.extend(world.public_works.all.iter().enumerate().filter(|(_, w)| w.kind == publicworks::Kind::Temple && w.done.is_some()).map(|(i, _)| Desk::Temple(i)));
    for desk in desks {
        if !open(world, desk) || world.banking.banks.get(&desk).is_some_and(|b| b.run) {
            continue;
        }
        let (Some(keeper), tribe, cell) = office(world, desk) else { continue };
        let changers: Vec<_> = world.banking.marks.iter().filter_map(|(&from, marks)| {
            let Holder::Person(id) = from else { return None };
            let s = world.sim(id);
            if !s.alive || !s.is_adult() || s.camp != cell || s.starvation <= 0.0 && s.coin >= 4.0 {
                return None;
            }
            marks.0.iter().find(|(stamp, coin)| **coin >= 0.1 && (!stamp.sound || stamp.tribe != tribe))
                .map(|(&stamp, &coin)| (id, stamp, coin))
        }).collect();
        if !changers.is_empty() {
            let (id, stamp, coin) = changers[pick(&mut world.banking_rng, changers.len())];
            exchange(world, desk, id, stamp, coin.min(2.0));
        }
        let savers: Vec<_> = world.population().filter(|s| s.camp == cell && s.id != keeper && s.is_adult() && s.coin >= 3.0
            && s.starvation <= 0.0 && reputation::name(world, s.tribe, keeper) >= TRUST).map(|s| s.id).collect();
        if !savers.is_empty() {
            let id = savers[pick(&mut world.banking_rng, savers.len())];
            let s = world.sim(id);
            // The chest is worth more to those who expect trouble at their own door.
            let fear = world.land.risk[cell] + 0.004 * (100.0 - s.t(Trait::Strength));
            let sum = (s.coin - 2.0) * 0.35;
            if world.banking_rng.gen_bool(fear.clamp(0.03, 0.8) as f64) {
                deposit(world, desk, id, sum);
            }
        }
        if world.banking.banks.get(&desk).is_none_or(|b| b.deposits() < 2.0) {
            continue;
        }
        let seekers: Vec<_> = world.population().filter(|s| s.camp == cell && s.id != keeper && s.is_adult()
            && s.bond.is_none() && s.coin < 2.0 && (s.starvation > 0.0 || !s.fields.is_empty())).map(|s| s.id).collect();
        if !seekers.is_empty() {
            let id = seekers[pick(&mut world.banking_rng, seekers.len())];
            lend(world, desk, id, 2.0);
        }
    }
}

fn written(world: &World, desk: Desk) -> bool {
    open(world, desk) && office(world, desk).0.is_some_and(|id| tech::knows(world.sim(id).knows, Tech::Writing))
}

fn trusted(world: &World, issuer: Desk, partner: Desk) -> bool {
    let (scribe, tribe, _) = office(world, issuer);
    let (_, foreign, _) = office(world, partner);
    scribe.is_some_and(|id| reputation::name(world, foreign, id) >= TRUST) && reputation::good_faith(world, foreign, tribe) >= 0.65
        && match issuer {
            Desk::House(g) => reputation::of_house(world, foreign, g as u32) >= TRUST,
            Desk::Temple(_) => false,
        }
}

fn sound(world: &World, from: Holder) -> f32 {
    balance(world, from) - bad_coin(world, from).map(|(_, n)| n).sum::<f32>()
}

fn pay_sound(world: &mut World, from: Holder, to: Holder, sum: f32) {
    if from != to && sum > 0.0 {
        let marks = pick_coins(world, from, None, sum);
        *purse(world, from) -= sum;
        *purse(world, to) += sum;
        put(world, to, marks);
    }
}

/// A house can write for itself or take its coin to a scribal order. The other
/// end must have enough in its own coffer and be willing to stand behind the seal.
pub(crate) fn offer(world: &World, house: usize, camps: (usize, usize), cost: f32, spare: f32, risk: f32) -> Option<Bill> {
    if !on(world) || risk <= BILL_FEE || cost <= 1.0 || !trade::is_market(world, camps.1) {
        return None;
    }
    let desks = |cell| world.guilds.iter().enumerate().filter(move |(_, g)| g.cell == cell)
        .map(|(g, _)| Desk::House(g)).filter(|&desk| written(world, desk));
    let issuer = desks(camps.0).find(|&d| d == Desk::House(house)).or_else(|| desks(camps.0).find(|&d| matches!(d, Desk::House(g) if world.guilds[g].kind == GuildKind::Scribal)))?;
    let coffer = Holder::House(house);
    let sound_left = sound(world, coffer).min(spare);
    let limit = (BILL_SHARE * cost).min((spare - cost) / BILL_FEE).min(sound_left / (1.0 + BILL_FEE));
    let (partner, amount) = desks(camps.1).filter(|&d| d != issuer && trusted(world, issuer, d))
        .map(|d| (d, limit.min(PARTNER_SHARE * sound(world, holder(d)))))
        .filter(|&(_, amount)| amount > 1.0)
        .fold(None, |best: Option<(Desk, f32)>, bid| if best.is_none_or(|(_, amount)| bid.1 > amount) { Some(bid) } else { best })?;
    Some(Bill { issuer, partner, bearer: house, amount, fee: BILL_FEE * amount })
}

pub(crate) fn issue(world: &mut World, bill: Bill) -> Option<u32> {
    if !on(world) || !written(world, bill.issuer) || !written(world, bill.partner)
        || sound(world, Holder::House(bill.bearer)) < bill.amount + bill.fee
    {
        return None;
    }
    pay_sound(world, Holder::House(bill.bearer), Holder::Bank(bill.issuer), bill.amount + bill.fee);
    world.banking.banks.get_mut(&bill.issuer).expect("open book").escrow += bill.amount + bill.fee;
    let id = world.banking.serial;
    world.banking.serial += 1;
    world.banking.bills.insert(id, bill);
    world.banking.tally.issued += 1;
    if id == 0 && let (Some(scribe), tribe, _) = office(world, bill.issuer) {
        let text = format!("A caravan of the {} set out with {}'s seal in place of a chest of coin", people(tribe), person(scribe));
        world.chronicle(ChronicleKind::Discovery, 2, tribe, text);
    }
    Some(id)
}

fn clear(world: &mut World, desk: Desk, partner: Desk, sum: f32) {
    let bank = world.banking.banks.get_mut(&desk).expect("open book");
    let debt = bank.drafts.get_mut(&partner).expect("the other desk has a claim");
    *debt -= sum;
    if *debt <= DUST {
        bank.drafts.remove(&partner);
    }
}

pub(crate) fn cancel(world: &mut World, id: u32) {
    let Some(bill) = world.banking.bills.remove(&id) else { return };
    world.banking.tally.issued -= 1;
    let sum = bill.amount + bill.fee;
    if let Some(bank) = world.banking.banks.get_mut(&bill.issuer) {
        bank.escrow -= sum;
        pay_sound(world, Holder::Bank(bill.issuer), Holder::House(bill.bearer), sum);
    }
}

/// The bearer takes coin out at the partner's market. The partner's claim
/// remains where the bill was written until another bill goes the other way.
pub(crate) fn redeem(world: &mut World, id: u32, cell: usize, robbed: [f32; 2]) -> f32 {
    let Some(bill) = world.banking.bills.get(&id).copied() else { return 0.0 };
    if office(world, bill.partner).2 != cell {
        return 0.0;
    }
    if !open(world, bill.issuer) {
        close(world, bill.issuer, None, false);
    }
    if world.banking.bills.remove(&id).is_none() {
        return 0.0;
    }
    if !written(world, bill.issuer) || !written(world, bill.partner) || !trusted(world, bill.issuer, bill.partner)
        || sound(world, holder(bill.partner)) < bill.amount
        || !world.banking.banks.contains_key(&bill.issuer)
    {
        world.banking.tally.defaulted += 1;
        // A still-open desk owes the bearer their stake back at home.
        if open(world, bill.issuer) && let Some(bank) = world.banking.banks.get_mut(&bill.issuer) {
            bank.escrow -= bill.amount + bill.fee;
            pay_sound(world, Holder::Bank(bill.issuer), Holder::House(bill.bearer), bill.amount);
            pay_sound(world, Holder::Bank(bill.issuer), holder(bill.issuer), bill.fee);
        }
        return 0.0;
    }
    let bank = world.banking.banks.get_mut(&bill.issuer).expect("open book");
    bank.escrow -= bill.amount + bill.fee;
    *bank.drafts.entry(bill.partner).or_default() += bill.amount;
    pay_sound(world, Holder::Bank(bill.issuer), holder(bill.issuer), bill.fee);
    let other = world.banking.banks.get(&bill.partner).and_then(|b| b.drafts.get(&bill.issuer)).copied().unwrap_or(0.0);
    if other > DUST {
        let same = other.min(bill.amount);
        clear(world, bill.issuer, bill.partner, same);
        clear(world, bill.partner, bill.issuer, same);
        pay_sound(world, Holder::Bank(bill.issuer), holder(bill.issuer), same);
        pay_sound(world, Holder::Bank(bill.partner), holder(bill.partner), same);
    }
    let paid = bill.amount;
    pay_sound(world, holder(bill.partner), Holder::House(bill.bearer), paid);
    let tally = &mut world.banking.tally;
    tally.redeemed += 1;
    tally.spared_bandits += (paid * robbed[0]) as f64;
    tally.spared_pirates += (paid * robbed[1]) as f64;
    paid
}

pub(crate) fn year(world: &World) -> Tally {
    if !on(world) {
        return Tally::default();
    }
    let mut tally = world.banking.tally;
    tally.light_held = world.banking.marks.values().map(Marks::light).sum();
    for bank in world.banking.banks.values() {
        tally.deposits_held += bank.deposits() as f64;
        tally.cash_held += bank.cash as f64;
        tally.lent_outstanding += bank.loans.values().map(|l| l.due as f64).sum::<f64>();
    }
    tally
}

pub(crate) const CSV_HEAD: &str = ",bank_debasements,bank_extra_coin,bank_assay_discounts,bank_mint_refusals,bank_deposits,bank_deposits_held,bank_cash,bank_lent_outstanding,bank_loans,bank_coin_lent,bank_runs,bank_losses,bills_issued,bills_redeemed,bills_defaulted,bill_coin_spared_bandits,bill_coin_spared_pirates,bank_light_coin_spent,bank_light_coin_held,bank_light_coin_removed,bank_exchanges,bank_coin_exchanged";

impl Tally {
    pub(crate) fn csv(self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        write!(out, ",{},{:.4},{},{},{:.4},{:.4},{:.4},{:.4},{},{:.4},{},{:.4},{},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{},{:.4}",
            self.debasements, self.extra_coin, self.discounts, self.refusals, self.deposits, self.deposits_held,
            self.cash_held, self.lent_outstanding, self.loans, self.lent, self.runs, self.losses, self.issued,
            self.redeemed, self.defaulted, self.spared_bandits, self.spared_pirates, self.light_spent,
            self.light_held, self.light_removed, self.exchanges, self.exchanged)
    }
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) {
        return String::new();
    }
    let t = year(world);
    if t.debasements == 0 && t.deposits == 0.0 && t.issued == 0 {
        return String::new();
    }
    format!("Banking. {:.1} in deposits, {:.1} out on loan, {} bills redeemed, and {:.1} extra coin struck with copper.",
        world.coins(t.deposits_held), world.coins(t.lent_outstanding), t.redeemed, world.coins(t.extra_coin))
}

pub(crate) fn summary(worlds: &[World]) -> Option<String> {
    let mut all = Tally::default();
    let mut enabled = false;
    for w in worlds.iter().filter(|w| on(w)) {
        enabled = true;
        let t = year(w);
        all.debasements += t.debasements;
        all.extra_coin += t.extra_coin;
        all.light_spent += t.light_spent;
        all.exchanges += t.exchanges;
        all.exchanged += t.exchanged;
        all.discounts += t.discounts;
        all.refusals += t.refusals;
        all.deposits += t.deposits;
        all.deposits_held += t.deposits_held;
        all.loans += t.loans;
        all.lent += t.lent;
        all.runs += t.runs;
        all.losses += t.losses;
        all.issued += t.issued;
        all.redeemed += t.redeemed;
        all.defaulted += t.defaulted;
        all.spared_bandits += t.spared_bandits;
        all.spared_pirates += t.spared_pirates;
    }
    enabled.then(|| format!("Banking: {} debasements struck {:.2} extra coin. {:.2} light coin tendered, {} discounts and {} refusals. {} exchanges changed {:.1} coin. {:.1} deposited, {:.1} held, {} loans lent {:.1}, and {} runs lost {:.1}. Bills issued/redeemed/defaulted: {}/{}/{}. Coin spared from bandits/pirates: {:.1}/{:.1}.",
        all.debasements, crate::coin::reported(worlds, all.extra_coin), crate::coin::reported(worlds, all.light_spent), all.discounts, all.refusals, all.exchanges, crate::coin::reported(worlds, all.exchanged), crate::coin::reported(worlds, all.deposits), crate::coin::reported(worlds, all.deposits_held), all.loans, crate::coin::reported(worlds, all.lent),
        all.runs, crate::coin::reported(worlds, all.losses), all.issued, all.redeemed, all.defaulted, crate::coin::reported(worlds, all.spared_bandits), crate::coin::reported(worlds, all.spared_pirates)))
}

impl State {
    pub(crate) fn fingerprint(&self, mut mix: impl FnMut(u32)) {
        let desk_id = |d: Desk| match d { Desk::House(g) => [0, g as u32], Desk::Temple(i) => [1, i as u32] };
        let stamp_id = |s: Stamp| [s.sound as u32, s.tribe, s.ruler];
        for (&holder, marks) in &self.marks {
            let key = match holder {
                Holder::Person(id) => [0, id],
                Holder::House(g) => [1, g as u32],
                Holder::Temple(i) => [2, i as u32],
                Holder::Bank(d) => [3 + desk_id(d)[0], desk_id(d)[1]],
                Holder::Seat(t) => [5, t],
            };
            key.into_iter().for_each(&mut mix);
            for (&stamp, &amount) in &marks.0 {
                stamp_id(stamp).into_iter().chain([amount.to_bits()]).for_each(&mut mix);
            }
        }
        for (&(tribe, stamp), &seen) in &self.tasted {
            [tribe, seen as u32].into_iter().chain(stamp_id(stamp)).for_each(&mut mix);
        }
        for (&desk, b) in &self.banks {
            desk_id(desk).into_iter().chain([b.cash.to_bits(), b.escrow.to_bits(), b.run as u32]).for_each(&mut mix);
            for (&id, &claim) in &b.deposits {
                [id, claim.to_bits()].into_iter().for_each(&mut mix);
            }
            for (&id, loan) in &b.loans {
                [id, loan.principal.to_bits(), loan.due.to_bits(), loan.rate.to_bits(), loan.since].into_iter().for_each(&mut mix);
            }
            for (&other, &sum) in &b.drafts {
                desk_id(other).into_iter().chain([sum.to_bits()]).for_each(&mut mix);
            }
        }
        for (&id, b) in &self.bills {
            [id, b.bearer as u32, b.amount.to_bits(), b.fee.to_bits()].into_iter().chain(desk_id(b.issuer)).chain(desk_id(b.partner)).for_each(&mut mix);
        }
        if self.serial > 0 {
            mix(self.serial);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bandits::{self, Hideout, Load};
    use crate::sim::DeathCause;
    use crate::world::Config;
    use rand::RngCore;

    fn close_to(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-3, "{a} != {b}");
    }

    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = guilds::tests::world(12);
        w.cfg.banking = true;
        w.cfg.reputation = true;
        w.cfg.interest_rates = true;
        for &id in a.iter().chain(&b) {
            let s = w.sim_mut(id);
            s.knows = tech::with(&[Tech::Coinage, Tech::Weights, Tech::Writing]);
            s.store = 12.0;
        }
        w.activate(0);
        (w, a, b)
    }

    fn all(w: &World) -> f32 {
        w.sims.iter().map(|s| s.coin).sum::<f32>() + w.guilds.iter().map(|g| g.coffer).sum::<f32>()
            + w.public_works.all.iter().map(|x| x.coin).sum::<f32>() + cash(w)
    }

    fn alloy(w: &mut World, id: SimId, n: f32) -> Stamp {
        let s = Stamp { sound: false, tribe: w.sim(id).tribe, ruler: id };
        let silver = n / (2.0 * crate::mining::SILVER_COIN);
        struck(w, id, id, silver, silver, 0.0);
        w.sim_mut(id).coin += n;
        s
    }

    pub(crate) fn marked_purse(w: &mut World, id: SimId, buyer: SimId, amount: f32, exposure: u8) -> Marks {
        let stamp = alloy(w, id, amount);
        w.banking.tasted.insert((w.sim(buyer).tribe, stamp), exposure);
        w.sim_mut(id).coin -= amount;
        take(w, Holder::Person(id), amount, None)
    }

    fn desks(w: &mut World, a: &[SimId], b: &[SimId]) -> (usize, usize) {
        let home = guilds::form(w, GuildKind::Scribal, a[0], &[a[1]]);
        w.activate(0);
        w.activate(1);
        let away = guilds::form(w, GuildKind::Merchant, b[0], &[b[1]]);
        w.activate(1);
        w.guilds[home].coffer = 30.0;
        w.guilds[away].coffer = 30.0;
        (home, away)
    }

    #[test]
    fn light_coin_goes_first_and_its_stamp_survives_loot_and_inheritance() {
        let (mut w, a, b) = world();
        w.sim_mut(a[0]).coin = 10.0;
        let stamp = alloy(&mut w, a[0], 8.0);
        assert_eq!(w.banking.tally.extra_coin, 4.0);
        let stock = all(&w);
        let (value, paid) = tender(&mut w, Holder::Person(a[0]), Holder::Person(a[1]), a[1], 2.4);
        close_to(value, 2.4);
        close_to(paid, 3.0);
        close_to(bad_coin(&w, Holder::Person(a[0])).next().unwrap().1, 5.0);
        close_to(bad_coin(&w, Holder::Person(a[1])).next().unwrap().1, 3.0);
        guilds::loot(&mut w, &[a[1]], b[0], &[b[0]], 0.5);
        assert_eq!(bad_coin(&w, Holder::Person(b[0])).next(), Some((stamp, 1.5)));
        w.sim_mut(a[1]).alive = false;
        guilds::bequeath(&mut w, a[1], Some(a[2]));
        assert_eq!(bad_coin(&w, Holder::Person(a[2])).next(), Some((stamp, 1.5)));
        close_to(all(&w), stock);
    }

    #[test]
    fn scales_and_writing_expose_the_stamp_and_foreigners_refuse_it() {
        let (mut w, a, b) = world();
        let stamp = alloy(&mut w, a[0], 20.0);
        let tribe = w.sim(b[0]).tribe;
        let before = all(&w);
        for _ in 0..30 {
            tender(&mut w, Holder::Person(a[0]), Holder::Person(b[0]), b[0], 0.1);
        }
        assert_eq!(rate(&w, b[0], stamp), 0.0);
        assert!(reputation::name(&w, tribe, a[0]) < 0.0);
        assert!(reputation::good_faith(&w, tribe, w.sim(a[0]).tribe) < 1.0);
        assert!(w.banking.tally.discounts > 0 && w.banking.tally.refusals > 0);
        close_to(all(&w), before);
    }

    #[test]
    fn a_chest_lends_only_what_it_can_spare_and_takes_back_real_coin() {
        let (mut w, a, _) = world();
        let h = guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1], a[2]]);
        let desk = Desk::House(h);
        let cell = w.sim(a[0]).camp;
        w.credit.rates.insert(cell, 0.01);
        w.sim_mut(a[1]).coin = 20.0;
        w.sim_mut(a[2]).starvation = 0.7;
        let before = all(&w);
        close_to(deposit(&mut w, desk, a[1], 10.0), 10.0);
        close_to(lend(&mut w, desk, a[2], 2.0), 2.0);
        close_to(w.banking.banks[&desk].cash, 8.0);
        close_to(withdraw(&mut w, desk, a[1], 3.0), 3.0);
        close_to(all(&w), before);
        pay(&mut w, Holder::Person(a[1]), Holder::Person(a[2]), 3.0, false);
        w.month += 1;
        payment(&mut w, desk, a[2], false);
        assert!(w.banking.banks[&desk].loans.is_empty());
        assert_eq!(w.banking.tally.loans, 1);
        close_to(withdraw(&mut w, desk, a[1], 7.0), 7.0);
        close_to(all(&w), before);
    }

    #[test]
    fn a_deposit_passes_to_the_living_even_when_the_dead_leave_no_goods() {
        for household_stores in [false, true] {
            let (mut w, a, _) = world();
            w.cfg.household_stores = household_stores;
            let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1]]));
            let (saver, heir) = (a[2], a[3]);
            w.sim_mut(saver).children.push(heir);
            w.sim_mut(saver).store = 0.0;
            w.sim_mut(saver).goods.fill(0);
            w.sim_mut(saver).coin = 5.0;
            close_to(deposit(&mut w, desk, saver, 5.0), 5.0);

            w.kill(saver, DeathCause::OldAge);
            crate::life::handle_deaths(&mut w);
            assert_eq!(w.banking.banks[&desk].deposits, BTreeMap::from([(heir, 5.0)]));
            close(&mut w, desk, None, false);
            close_to(w.sim(saver).coin, 0.0);
            close_to(w.sim(heir).coin, 5.0);
        }
    }

    #[test]
    fn lending_light_coin_leaves_the_physical_reserve_in_the_chest() {
        let (mut w, a, _) = world();
        let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1], a[2]]));
        let cell = w.sim(a[0]).camp;
        w.credit.rates.insert(cell, 0.01);
        w.sim_mut(a[2]).starvation = 0.7;
        let marks = marked_purse(&mut w, a[0], a[2], 10.0, 5);
        put(&mut w, Holder::Bank(desk), marks);
        let bank = w.banking.banks.entry(desk).or_default();
        bank.cash = 10.0;
        bank.deposits.insert(a[1], 10.0);

        close_to(lend(&mut w, desk, a[2], 2.0), 1.75);
        close_to(w.sim(a[2]).coin, 3.5);
        close_to(w.banking.banks[&desk].cash, 6.5);
    }

    #[test]
    fn liquidation_returns_the_value_of_light_coin_before_paying_surplus() {
        let (mut w, a, b) = world();
        let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1]]));
        let marks = marked_purse(&mut w, a[0], a[1], 10.0, 5);
        let stamp = marks.0.keys().next().copied().unwrap();
        put(&mut w, Holder::Bank(desk), marks);
        w.banking.tasted.insert((w.sim(b[1]).tribe, stamp), 7);
        let bank = w.banking.banks.entry(desk).or_default();
        bank.cash = 10.0;
        bank.deposits.insert(a[1], 5.0);
        bank.deposits.insert(b[1], 3.0);
        let before = all(&w);

        close(&mut w, desk, None, false);
        close_to(w.sim(a[1]).coin, 10.0);
        close_to(w.sim(b[1]).coin, 0.0);
        close_to(w.sim(a[0]).coin, 0.0);
        close_to(w.banking.tally.losses as f32, 3.0);
        close_to(all(&w), before);
    }

    #[test]
    fn liquidation_redistributes_by_acceptance_before_paying_surplus() {
        let (mut w, a, b) = world();
        let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1]]));
        let marks = marked_purse(&mut w, a[0], a[1], 10.0, 5);
        let stamp = marks.0.keys().next().copied().unwrap();
        put(&mut w, Holder::Bank(desk), marks);
        // b[1] refuses the light stamp (rate 0.0); a[1] accepts it at half value (rate 0.5).
        w.banking.tasted.insert((w.sim(b[1]).tribe, stamp), 7);
        assert_eq!(rate(&w, b[1], stamp), 0.0);
        assert_eq!(rate(&w, a[1], stamp), 0.5);
        let bank = w.banking.banks.entry(desk).or_default();
        bank.cash = 20.0;
        bank.deposits.insert(a[1], 7.5);
        bank.deposits.insert(b[1], 7.5);
        let before = all(&w);
        let light_before: f64 = w.banking.marks.values().map(Marks::light).sum();

        close(&mut w, desk, None, false);
        // a[1] takes all 10 light coins (worth 5.0) + 2.5 sound; b[1] takes 7.5 sound; keeper gets 0.
        close_to(w.sim(a[1]).coin, 12.5);
        close_to(w.sim(b[1]).coin, 7.5);
        close_to(w.sim(a[0]).coin, 0.0);
        close_to(w.banking.marks.get(&Holder::Person(a[1])).map_or(0.0, |m| m.light() as f32), 10.0);
        close_to(w.banking.marks.get(&Holder::Person(b[1])).map_or(0.0, |m| m.light() as f32), 0.0);
        assert!(w.banking.tally.losses < 1e-4, "losses {}", w.banking.tally.losses);
        close_to(all(&w), before);
        let light_after: f64 = w.banking.marks.values().map(Marks::light).sum();
        assert!((light_after - light_before).abs() < 1e-4);
    }

    #[test]
    fn a_temple_changes_keepers_after_death_and_conquest() {
        let (mut w, a, b) = world();
        w.cfg.public_works = true;
        let cell = w.sim(a[0]).camp;
        let temple = publicworks::temple(&mut w, 1, cell, a[0]);
        let desk = Desk::Temple(temple);
        w.tribe.chief = Some(a[0]);
        w.sim_mut(a[1]).coin = 10.0;
        close_to(deposit(&mut w, desk, a[1], 10.0), 10.0);

        w.kill(a[0], DeathCause::OldAge);
        w.tribe.chief = Some(a[2]);
        assert_eq!(office(&w, desk).0, Some(a[2]));

        w.activate(0);
        let conquerors = w.tribes[1].id;
        w.tribes[1].chief = Some(b[0]);
        w.tribes[1].cells.push(cell);
        for &id in &b {
            w.sim_mut(id).camp = cell;
        }
        w.land.owner[cell] = conquerors;
        publicworks::month(&mut w);
        assert_eq!(w.public_works.all[temple].by, a[0]);
        assert_eq!(office(&w, desk), (Some(b[0]), conquerors, cell));
        w.credit.rates.insert(cell, 0.01);
        w.sim_mut(b[1]).starvation = 0.7;
        close_to(lend(&mut w, desk, b[1], 2.0), 2.0);
    }

    #[test]
    fn a_withdrawal_from_an_empty_chest_tolerates_rounding_dust() {
        let (mut w, a, _) = world();
        let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1]]));
        let b = w.banking.banks.entry(desk).or_default();
        b.cash = -2.0861626e-7;
        b.deposits.insert(a[1], 5.0);
        let before = w.sim(a[1]).coin;

        assert_eq!(withdraw(&mut w, desk, a[1], 5.0), 0.0);
        assert_eq!(w.sim(a[1]).coin, before);
        assert_eq!(w.banking.banks[&desk].deposits[&a[1]], 5.0);
    }

    #[test]
    fn a_departing_saver_records_the_unpaid_claim_and_clears_the_run() {
        let (mut w, a, _) = world();
        let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1]]));
        let b = w.banking.banks.entry(desk).or_default();
        b.cash = 2.0;
        b.deposits.insert(a[1], 5.0);

        departing(&mut w, a[1]);
        close_to(w.sim(a[1]).coin, 2.0);
        close_to(w.banking.tally.losses as f32, 3.0);
        assert_eq!(w.banking.tally.runs, 1);
        assert!(w.banking.banks[&desk].deposits.is_empty());
        assert!(!w.banking.banks[&desk].run);
    }

    #[test]
    fn a_cancelled_bill_refunds_its_escrow_and_is_removed_from_issued_totals() {
        let (mut w, a, b) = world();
        let (home, _) = desks(&mut w, &a, &b);
        let camps = (w.sim(a[0]).camp, w.sim(b[0]).camp);
        let bill = offer(&w, home, camps, 10.0, 30.0, 0.2).unwrap();
        let note = issue(&mut w, bill).unwrap();
        cancel(&mut w, note);
        assert_eq!(w.banking.tally.issued, 0);
        assert!(w.banking.bills.is_empty());
        close_to(w.banking.banks[&bill.issuer].escrow, 0.0);
        close_to(w.guilds[home].coffer, 30.0);
    }

    #[test]
    fn sacks_and_failed_houses_leave_less_than_depositors_were_promised() {
        let (mut w, a, b) = world();
        let cell = w.sim(a[0]).camp;
        let temple = publicworks::temple(&mut w, 1, cell, a[0]);
        let desk = Desk::Temple(temple);
        w.sim_mut(a[1]).coin = 20.0;
        let before = all(&w);
        deposit(&mut w, desk, a[1], 10.0);
        let cell = w.sim(a[0]).camp;
        let (_, taken, _) = publicworks::robbed(&mut w, cell, Some(b[0]), None);
        close_to(taken, 7.0);
        close_to(w.sim(b[0]).coin, 7.0);
        assert_eq!(w.banking.tally.runs, 1);
        close_to(w.banking.tally.losses as f32, 7.0);
        close_to(all(&w), before);

        let g = guilds::form(&mut w, GuildKind::Merchant, a[2], &[a[3]]);
        let desk = Desk::House(g);
        w.credit.rates.insert(cell, 0.01);
        w.sim_mut(a[3]).starvation = 0.7;
        deposit(&mut w, desk, a[1], 10.0);
        close_to(lend(&mut w, desk, a[3], 2.0), 2.0);
        close_to(withdraw(&mut w, desk, a[1], 10.0), 8.0);
        guilds::disband(&mut w, g);
        assert_eq!(w.banking.tally.runs, 2);
        close_to(w.banking.tally.losses as f32, 9.0);
        close_to(all(&w), before);
        assert!(w.chronicle.iter().any(|e| e.text.contains("great temple's chest")));
        assert!(w.chronicle.iter().any(|e| e.text.contains("house's chest")));
    }

    #[test]
    fn a_bill_survives_a_road_toll_and_can_fail_for_want_of_an_issuer() {
        use rand::SeedableRng;
        let (mut trip, issuer, home, away, to, bill, note, before) = (0..40).find_map(|seed| {
            let (mut w, a, b) = world();
            let (home, away) = desks(&mut w, &a, &b);
            let (from, to) = (w.sim(a[0]).camp, w.sim(b[0]).camp);
            let before = all(&w);
            let bill = offer(&w, home, (from, to), 10.0, 30.0, 0.2).unwrap();
            let note = issue(&mut w, bill).unwrap();
            assert_eq!(redeem(&mut w, note, from, [0.0; 2]), 0.0);
            w.cfg.outcasts = true;
            w.cfg.bandits = true;
            w.tribes[1].chief = Some(b[0]);
            w.tribes[1].outcast = Some(crate::outcasts::Outcast { from: w.tribes[0].id, judge: None });
            w.tribes[1].hideout = Some(Hideout { cell: to, ..Hideout::default() });
            w.trade_rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            let ids = (w.tribes[0].id, w.tribes[1].id);
            // Bandits can take from the purse, while the value written down stays at home.
            let stamp = alloy(&mut w, a[1], 2.0);
            pay(&mut w, Holder::Person(a[1]), Holder::House(home), 2.0, false);
            w.banking.road = take(&mut w, Holder::House(home), 2.0, None);
            w.guilds[home].coffer -= 2.0;
            let p = bandits::waylay(&mut w, &[from, to], ids, &[a[1]], Load {
                coin: 2.0, house: Some(home as u32), ..Load::default()
            });
            let marks = std::mem::take(&mut w.banking.road);
            put(&mut w, Holder::House(home), marks);
            w.guilds[home].coffer += 2.0 * p.coin_kept;
            if p.coin_kept < 1.0 {
                let mark = bad_coin(&w, Holder::Person(b[0])).find(|&(s, _)| s == stamp).unwrap().1;
                close_to(mark, 2.0 * (1.0 - p.coin_kept));
            }
            (p.coin_kept < 1.0 && w.sim(a[0]).alive).then_some((w, a[0], home, away, to, bill, note, before + 2.0))
        }).expect("a bandit attack or toll");
        let robbed = trip.banking.road_robbed;
        close_to(redeem(&mut trip, note, to, robbed), 8.0);
        assert!(trip.banking.tally.spared_bandits > 0.0);
        close_to(all(&trip), before);

        let next = issue(&mut trip, bill).unwrap();
        trip.guilds[home].ended = Some(trip.month);
        trip.kill(issuer, DeathCause::OldAge);
        assert_eq!(redeem(&mut trip, next, to, [0.0; 2]), 0.0);
        assert_eq!((trip.banking.tally.issued, trip.banking.tally.redeemed, trip.banking.tally.defaulted), (2, 1, 1));
        close_to(trip.guilds[away].coffer, 30.0);
        close_to(all(&trip), before);
    }

    #[test]
    fn assaying_a_purse_for_sound_coin_leaves_the_fee_with_the_changer() {
        let (mut w, a, b) = world();
        let g = guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1]]);
        let desk = Desk::House(g);
        w.guilds[g].coffer = 20.0;
        let stamp = alloy(&mut w, b[0], 4.0);
        let before = all(&w);
        close_to(exchange(&mut w, desk, b[0], stamp, 2.0), 1.536);
        assert_eq!(bad_coin(&w, Holder::House(g)).next(), Some((stamp, 2.0)));
        close_to(sound(&w, Holder::Person(b[0])), 1.536);
        assert_eq!(w.banking.tally.exchanges, 1);
        close_to(all(&w), before);
    }

    #[test]
    fn a_sacked_temple_sends_its_marked_coin_to_raiders_and_depositors() {
        let (mut w, a, b) = world();
        let cell = w.sim(a[0]).camp;
        let desk = Desk::Temple(publicworks::temple(&mut w, 1, cell, a[0]));
        let stamp = alloy(&mut w, a[1], 10.0);
        let before = all(&w);
        close_to(deposit(&mut w, desk, a[1], 8.0), 7.68);
        let (_, taken, _) = publicworks::robbed(&mut w, cell, Some(b[0]), None);
        assert!(taken > 6.0);
        assert_eq!(bad_coin(&w, Holder::Person(b[0])).next().unwrap().0, stamp);
        close_to(all(&w), before);
        close_to(year(&w).light_held as f32, 10.0);
        assert!(w.banking.tally.losses > 0.0);
    }

    #[test]
    fn an_unpaid_loan_costs_the_chest_and_the_borrowers_name() {
        let (mut w, a, _) = world();
        let desk = Desk::House(guilds::form(&mut w, GuildKind::Merchant, a[0], &[a[1], a[2]]));
        let cell = w.sim(a[0]).camp;
        let tribe = w.sim(a[0]).tribe;
        w.credit.rates.insert(cell, 0.01);
        w.sim_mut(a[1]).coin = 20.0;
        w.sim_mut(a[2]).starvation = 0.7;
        let before = all(&w);
        deposit(&mut w, desk, a[1], 10.0);
        close_to(lend(&mut w, desk, a[2], 2.0), 2.0);
        pay(&mut w, Holder::Person(a[2]), Holder::Person(a[3]), 2.0, false);
        w.month += 2 * TERM;
        payment(&mut w, desk, a[2], false);
        assert!(w.banking.banks[&desk].loans.is_empty());
        assert!(reputation::name(&w, tribe, a[2]) < 0.0);
        close_to(withdraw(&mut w, desk, a[1], 10.0), 8.0);
        close_to(all(&w), before);
    }

    #[test]
    fn banking_off_leaves_no_marks_and_never_draws_from_its_stream() {
        let cfg = Config { grid: 6, founding_tribes: 2, starting_population: 12, banking: false, ..Config::flat() };
        let mut w = World::new(cfg, 41);
        let mut rng = w.banking_rng.clone();
        w.activate(0);
        let id = w.tribe.members[0];
        w.tribe.chief = Some(id);
        assert_eq!(alloys(&mut w, id, 1.0, 1.0), 0.0);
        struck(&mut w, id, id, 1.0, 0.5, 0.0);
        w.activate(0);
        for _ in 0..12 {
            w.step_month();
        }
        assert_eq!(w.banking, State::default());
        assert_eq!(w.banking_rng.next_u64(), rng.next_u64());
        let before = w.fingerprint();
        w.banking.serial = 17;
        assert_eq!(w.fingerprint(), before);
    }
}
