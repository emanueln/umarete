//! What a month of food is worth to whoever is offered it, and prices that nobody sets a limit to.
//!
//! **A further month of food** isn't worth the same to everyone. To someone with an empty store it is
//! worth more than a coin, and the longer they and theirs have gone without the more so. To someone who has a
//! year of it put by it is worth less: they would eat it a year from now, and by then the mice and
//! the damp have had their share. How big that share is goes by how they really keep their food: in
//! a granary, smoked, salted, in pits and pots, or none of that. The impatient mind the wait as well.
//!
//! So whoever is paid in food reckons what it is worth to them. Those with plenty ask for more of it, would
//! sooner have coin, or turn the deal down. Those who go hungry would sooner have food than anything. And
//! whoever has too much of it parts with it more easily.
//!
//! **Prices** have no floor and no ceiling here but what a chief decrees (see `pricefix`). They stop
//! where people stop them: whoever can't pay, or cares too little for what it has come to, no longer asks
//! for it; and nobody sells for less than a thing is worth to themselves. Grain goes for as much as
//! makes those who would sell some part with as much as others would buy, and they don't sell it for less than it brings where there is less of it.
//!
//! No rolls are made here. `--no-free-prices` puts the old limits back, and a month of food is a month of food again.

use crate::camp::NO_CAMP;
use crate::crime;
use crate::culture;
use crate::farm;
use crate::food;
use crate::guilds;
use crate::market;
use crate::maths::Maths;
use crate::money;
use crate::pits;
use crate::pricefix;
use crate::sim::{Sim, SimId};
use crate::speculation;
use crate::trade;
use crate::urban;
use crate::world::{Tribe, World};
use std::collections::BTreeMap;

/// Months of food in store with which another is worth what one usually is, and how much more it is worth for each
/// month less than that.
const ENOUGH: f32 = 2.0;
const SHORT: f32 = 0.35;
/// Below this nothing is divided by, and no price is a number any more. Nothing ever gets near it by itself.
pub(crate) const NEVER_ZERO: f32 = 1e-4;
/// Months in store below which whoever sells something counts as hungry, and above which as having plenty.
const HUNGRY: f32 = 1.0;
const PLENTY: f32 = 6.0;
/// Share of what it costs to have a slave that is what they eat.
const KEEP: f32 = 0.5;
/// How often the price of grain is halved in between until it is right.
const HALVES: u32 = 24;

/// What came of it, over a run. By how much those who were paid had in store: next to nothing, enough, and more than six months.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Months of food and coin that people took for what they sold, and other things by what they counted for in coin.
    pub food: [f64; 3],
    pub coin: [f64; 3],
    pub other: [f64; 3],
    /// Deals that came to nothing because the seller had food enough.
    pub turned_down: u32,
    /// The most and the least that anything went for next to the usual, and what it was.
    pub dearest: Option<(f32, usize)>,
    pub cheapest: Option<(f32, usize)>,
}

/// Where things stand at the end of a year: the least, the middling and the most that anything goes for, and what was paid so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub rates: [f32; 3],
    turned_down: u32,
    food: f64,
    to_full: f64,
    coin: f64,
}

pub fn on(world: &World) -> bool {
    world.cfg.free_prices && trade::on(world)
}

/// The least a price is taken for: `was` with the old limits, and hardly anything without.
pub(crate) fn least(world: &World, was: f32) -> f32 {
    if on(world) { NEVER_ZERO } else { was }
}

// ---- What there is to know of a store ----

/// Who eats from a store, what they need in a month, and what of it is lost in one, as it lies in the store and as grain.
#[derive(Clone, Debug)]
struct Store {
    fed: Vec<SimId>,
    need: f32,
    lost: [f32; 2],
}

/// What was worked out this month, as many ask about the same few stores.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// The month, and the tribe whose it is: people come, go and take up with others in their own.
    at: (u32, u32),
    /// Share of the food in store that each tribe loses, by its id, and who lives off whose store there.
    tribes: BTreeMap<u32, f32>,
    follow: BTreeMap<u32, BTreeMap<SimId, Vec<SimId>>>,
    stores: BTreeMap<SimId, Store>,
    /// What a further month of food is worth in camps without a market.
    camps: BTreeMap<(u32, usize), f32>,
}

/// What is known this month, with last month's forgotten.
fn known(world: &World) -> std::cell::RefMut<'_, Known> {
    let mut known = world.worth.borrow_mut();
    let at = (world.month, world.tribe.id);
    if known.at != at {
        *known = Known { at, ..Known::default() };
    }
    known
}

/// The tribe that someone lives in, whoever's month it is.
pub(crate) fn home(world: &World, id: SimId) -> &Tribe {
    let tribe = world.sim(id).tribe;
    if tribe == world.tribe.id { &world.tribe } else { world.tribe_index(tribe).map_or(&world.tribe, |t| &world.tribes[t]) }
}

/// Everyone who eats from a keeper's store: their own family, and those who follow them with theirs.
pub(crate) fn fed_by(world: &World, keeper: SimId) -> Vec<SimId> {
    let tribe = home(world, keeper);
    if !known(world).follow.contains_key(&tribe.id) {
        let mut follow: BTreeMap<SimId, Vec<SimId>> = BTreeMap::new();
        for &m in tribe.members.iter().filter(|&&m| world.sim(m).alive && if world.cfg.household_stores { world.sim(m).is_born() } else { world.sim(m).patron.is_some() }) {
            let top = trade::keeper(world, m);
            if top != m {
                follow.entry(top).or_default().push(m);
            }
        }
        known(world).follow.insert(tribe.id, follow);
    }
    let with = known(world).follow[&tribe.id].get(&keeper).cloned().unwrap_or_default();
    if world.cfg.household_stores {
        return std::iter::once(keeper).chain(with).collect();
    }
    let mut fed = farm::family(world, keeper);
    if !with.is_empty() {
        with.into_iter().for_each(|m| fed.extend(farm::family(world, m)));
        fed.sort_unstable();
        fed.dedup();
    }
    fed
}

/// Share of someone's food that is lost in a month, in their store and as grain in their bins.
fn lost(world: &World, id: SimId) -> [f32; 2] {
    let tribe = home(world, id);
    let seen = known(world).tribes.get(&tribe.id).copied();
    let store = seen.unwrap_or_else(|| {
        let adults: Vec<&Sim> = tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && s.is_adult()).collect();
        let lost = food::spoilage(world, &adults, tribe.salted);
        known(world).tribes.insert(tribe.id, lost);
        lost
    });
    let adults: Vec<SimId> = std::iter::once(id).chain(crate::marriage::spouses(world.sim(id))).collect();
    let kept = pits::spoils(world, id);
    [store * urban::store_loss(world, world.sim(id).camp) * kept, farm::grain_spoilage_with(world, &adults, tribe.salted) * kept]
}

/// How much less a month of food is worth to someone for every month it has to wait, with so much in a store and so much in bins.
fn fades(world: &World, id: SimId, [has, bins]: [f32; 2], [store, grain]: [f32; 2]) -> f32 {
    let s = world.sim(id);
    // What spoils soonest is eaten first.
    let lost = if has + bins > 0.0 { (store * has + grain * bins) / (has + bins) } else { store };
    let waits = speculation::IMPATIENCE * (1.0 - s.norms[culture::RESTRAINT]).clamp(0.0, 1.0);
    // Where nothing spoils and nobody minds, all of it is as good as the first.
    (-((1.0 - lost) * (1.0 - waits)).max(NEVER_ZERO).log_e()).max(NEVER_ZERO)
}

/// What some people have to eat and how fast they get through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Table {
    /// What they eat in a month.
    need: f32,
    /// The food there is for all of them, less what they have gone without so far.
    has: f32,
    /// What of it whoever keeps their store could part with: the others' bins are their own.
    own: f32,
    /// How much less a month of food is worth for each month that it has to wait.
    fades: f32,
}

/// The table of whoever keeps the food that someone lives on, with all who eat there.
pub(crate) fn table(world: &World, id: SimId) -> Table {
    laid(world, trade::keeper(world, id))
}

/// The same for someone who puts what they are paid into bins of their own, even if they live off another's store. Their
/// part of that counts as well.
pub(crate) fn house(world: &World, id: SimId) -> Table {
    let keeper = trade::keeper(world, id);
    if keeper == id || world.cfg.household_stores {
        return laid(world, keeper);
    }
    let family = farm::family(world, id);
    let hunger: f32 = family.iter().map(|&f| world.sim(f).starvation.max(0.0)).sum();
    let need = family.iter().map(|&f| food::need(world, f)).sum::<f32>().max(NEVER_ZERO);
    let bins: f32 = family.iter().map(|&f| world.sim(f).grain.max(0.0)).sum();
    let theirs = world.sim(keeper).store.max(0.0) * (need / laid(world, keeper).need).min(1.0);
    Table { need, has: theirs + bins - hunger, own: world.sim(id).grain.max(0.0), fades: fades(world, id, [theirs, bins], lost(world, id)) }
}

/// Works out who eats from a store, once a month.
fn look_up(world: &World, keeper: SimId) {
    if !known(world).stores.contains_key(&keeper) {
        let fed = fed_by(world, keeper);
        let need = fed.iter().map(|&f| food::need(world, f)).sum::<f32>().max(NEVER_ZERO);
        let lost = lost(world, keeper);
        known(world).stores.insert(keeper, Store { fed, need, lost });
    }
}

/// Months of food that go bad in a month in the store and the bins that someone keeps.
pub(crate) fn rots(world: &World, id: SimId) -> f32 {
    let (s, [store, grain]) = (world.sim(id), lost(world, id));
    store * s.store.max(0.0) + grain * s.grain.max(0.0)
}

/// How many grown people live off the same store as someone, as far as what they eat goes.
pub(crate) fn mouths(world: &World, id: SimId) -> f32 {
    let keeper = trade::keeper(world, id);
    look_up(world, keeper);
    known(world).stores[&keeper].need.max(1.0)
}

fn laid(world: &World, keeper: SimId) -> Table {
    look_up(world, keeper);
    let known = known(world);
    let store = &known.stores[&keeper];
    // Those who follow someone eat from their own bins as well as from the store.
    let (mut hunger, mut bins) = (0.0, 0.0);
    for s in store.fed.iter().map(|&f| world.sim(f)).filter(|s| s.alive) {
        (hunger, bins) = (hunger + s.starvation.max(0.0), bins + s.grain.max(0.0));
    }
    let s = world.sim(keeper);
    let has = s.store.max(0.0);
    Table { need: store.need, has: has + bins - hunger, own: has + s.grain.max(0.0), fades: fades(world, keeper, [has, bins], store.lost) }
}

impl Table {
    /// Months the food lasts, less than none for those who have gone without.
    pub(crate) fn months(&self) -> f32 {
        self.has / self.need
    }

    /// What they eat in a month, and what whoever keeps the store could part with.
    pub(crate) fn need(&self) -> f32 {
        self.need
    }

    pub(crate) fn own(&self) -> f32 {
        self.own
    }

    /// What a further month of food is worth, next to what one usually is.
    pub(crate) fn further(&self) -> f32 {
        let short = ENOUGH - self.months();
        (short * if short > 0.0 { SHORT } else { self.fades }).e_to()
    }

    /// The same with so much more there, or less.
    pub(crate) fn with(self, food: f32) -> Table {
        Table { has: self.has + food, own: self.own + food, ..self }
    }

    /// What all the food up to so many months is worth to one of them, counted from where they have enough.
    fn all(&self, months: f32) -> f32 {
        let short = ENOUGH - months;
        if short > 0.0 { -((SHORT * short).e_to() - 1.0) / SHORT } else { (1.0 - (self.fades * short).e_to()) / self.fades }
    }

    /// What so much more food is worth to them.
    pub(crate) fn gains(&self, food: f32) -> f32 {
        self.need * (self.all(self.months() + food / self.need) - self.all(self.months()))
    }

    /// What it is worth to them to keep so much of what they have.
    pub(crate) fn misses(&self, food: f32) -> f32 {
        -self.gains(-food)
    }

    /// The food that is worth so much to them, if any amount of it is.
    pub(crate) fn asks(&self, worth: f32) -> Option<f32> {
        let to = self.all(self.months()) + worth / self.need;
        let months = if to < 0.0 {
            ENOUGH - (1.0 - SHORT * to).log_e() / SHORT
        } else {
            let left = 1.0 - self.fades * to;
            if left <= NEVER_ZERO {
                return None;
            }
            ENOUGH - left.log_e() / self.fades
        };
        Some((self.need * (months - self.months())).max(0.0))
    }

    /// Months in store with which a further one is worth just so much, by the logarithm of that.
    fn until(&self, log: f32) -> f32 {
        ENOUGH - log / if log > 0.0 { SHORT } else { self.fades }
    }

    /// The food they would sell where a month of it goes for so much, and what they would buy.
    pub(crate) fn sells(&self, price: f32) -> f32 {
        self.sold(price.max(NEVER_ZERO).log_e())
    }

    pub(crate) fn buys(&self, price: f32) -> f32 {
        self.bought(price.max(NEVER_ZERO).log_e())
    }

    fn sold(&self, log: f32) -> f32 {
        (self.need * (self.months() - self.until(log))).min(self.has).min(self.own).max(0.0)
    }

    fn bought(&self, log: f32) -> f32 {
        (self.need * (self.until(log) - self.months())).max(0.0)
    }
}

// ---- What food goes for ----

/// Those in a camp who live off one store: their table, and what they could pay with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seat {
    pub table: Table,
    pub coin: f32,
    pub hands: f32,
    bins: f32,
}

/// Everyone in a camp, by whose food they live on.
pub(crate) fn seats(world: &World, members: &[SimId]) -> Vec<Seat> {
    let mut at: BTreeMap<SimId, Seat> = BTreeMap::new();
    for &id in members {
        let s = world.sim(id);
        let seat = at.entry(trade::keeper(world, id)).or_insert(Seat { table: Table { need: 0.0, has: 0.0, own: 0.0, fades: 0.0 }, coin: 0.0, hands: 0.0, bins: 0.0 });
        seat.table.need += food::need(world, id);
        seat.table.has += s.grain.max(0.0) - s.starvation.max(0.0);
        seat.bins += s.grain.max(0.0);
        if s.is_adult() && !s.is_bound(world.month) {
            seat.coin += s.coin;
            seat.hands += 1.0;
        }
    }
    for (&keeper, seat) in &mut at {
        seat.table.need = seat.table.need.max(NEVER_ZERO);
        let store = world.sim(keeper).store.max(0.0);
        // Everyone sells out of their own here.
        (seat.table.has, seat.table.own) = (seat.table.has + store, store + seat.bins);
        seat.table.fades = fades(world, keeper, [store, seat.bins], lost(world, keeper));
    }
    at.into_values().collect()
}

/// What a further month of food is worth to those in a camp, more for those who eat more.
pub(crate) fn mean(seats: &[Seat]) -> f32 {
    let need: f32 = seats.iter().map(|s| s.table.need).sum();
    if need <= 0.0 { 1.0 } else { seats.iter().map(|s| s.table.need * s.table.further()).sum::<f32>() / need }
}

/// People at another market, whom some here deal with: what a coin buys there, what is left of a load when it is there and
/// has paid for the way, and how much could be carried in a month.
pub(crate) struct Away<'a> {
    pub seats: Vec<&'a Seat>,
    pub coin: f32,
    pub keeps: f32,
    pub carry: f32,
}

/// How much more food some people would buy at a price, and can pay for, than others among them would sell.
fn short<'a>(seats: impl Iterator<Item = &'a Seat>, price: f32, coin: f32) -> f32 {
    let log = price.max(NEVER_ZERO).log_e();
    seats.map(|s| s.table.bought(log).min((s.coin * coin + market::TOIL * s.hands) / price) - s.table.sold(log)).sum()
}

/// What a month of food goes for among some people where a coin buys so much: as much as makes those to whom it is worth
/// less part with what those would have to whom it is worth more, and who can pay for it, in coin or with the work of their hands.
/// Those who are short of it `away` buy as well, as far as it can be carried to them.
pub(crate) fn settles<'a>(seats: impl Iterator<Item = &'a Seat> + Clone, coin: f32, away: &[Away]) -> Option<f32> {
    let mut worths = seats.clone().map(|s| s.table.further().max(NEVER_ZERO));
    let first = worths.next()?;
    let (mut low, mut high) = worths.fold((first, first), |(l, h), w| (l.min(w), h.max(w)));
    for a in away {
        high = a.seats.iter().map(|s| a.keeps * s.table.further()).fold(high, f32::max);
    }
    for _ in 0..HALVES {
        let price = (low * high).sqrt();
        // Those away only ever want more, so it is enough to ask as many of them as it takes.
        let mut more = short(seats.clone(), price, coin);
        for a in away {
            if more > 0.0 {
                break;
            }
            more += short(a.seats.iter().copied(), price / a.keeps, a.coin).clamp(0.0, a.carry);
        }
        *if more > 0.0 { &mut low } else { &mut high } = price;
    }
    Some((low * high).sqrt())
}

// ---- What people are paid ----

/// What a month of food goes for where someone lives, next to the usual, and what a coin buys. Nobody may ask more than a chief
/// allows, and where there is no market they go by what it is worth to those of the camp.
pub(crate) fn going(world: &World, id: SimId) -> (f32, f32) {
    let camp = world.sim(id).camp;
    let (grain, coin) = world.prices.get(&camp).map_or_else(|| (in_camp(world, id), 1.0), |p| (p.grain, p.coin.max(NEVER_ZERO)));
    ((pricefix::legal(world, camp, grain / coin) * coin).max(NEVER_ZERO), coin)
}

/// What a further month of food is worth to those who camp with someone.
fn in_camp(world: &World, id: SimId) -> f32 {
    let (tribe, camp) = (home(world, id), world.sim(id).camp);
    if camp == NO_CAMP {
        return table(world, id).further();
    }
    let seen = known(world).camps.get(&(tribe.id, camp)).copied();
    seen.unwrap_or_else(|| {
        let here: Vec<SimId> = tribe.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).camp == camp).collect();
        let worth = mean(&seats(world, &here));
        known(world).camps.insert((tribe.id, camp), worth);
        worth
    })
}

/// What a month of food goes for at the market that a camp goes by, next to the usual.
pub(crate) fn grain_at(world: &World, cell: usize) -> f32 {
    if !on(world) {
        return 1.0;
    }
    world.market_of.get(&cell).and_then(|m| world.prices.get(m)).map_or(1.0, |p| p.grain)
}

/// What a month of food has to be worth to someone who could have coin for it instead: what it goes for, and no less than it is to those who
/// have enough for now. Coin doesn't rot, and buys the same food when they need it, so nobody fills a store because it is cheap today.
fn over_coin(grain: f32) -> f32 {
    grain.max(1.0)
}

/// Whether someone would sooner have food for what they sell than the coin that buys as much there.
pub(crate) fn wants_food(world: &World, table: &Table, id: SimId) -> bool {
    table.further() > over_coin(going(world, id).0)
}

/// How something worth `value` coins is paid for by someone with `most` food and `purse` coin to spend, where a month of
/// food goes for `grain` coins and a coin buys what `coin` months usually are worth. Whoever is short of food has that until they have enough
/// for now, or a month of it is worth no more to them than it costs, then coin, and for what is left as much food as makes up for it. Nothing if there isn't
/// that much of it, or no amount would do.
pub(crate) fn split(seller: &Table, value: f32, most: f32, purse: f32, grain: f32, coin: f32) -> Option<(f32, f32)> {
    split_by(seller, value, most, grain, coin, |rest| rest.min(purse))
}

/// The same where what there is besides food depends on how much is left to pay (see `money`).
pub(crate) fn split_by(seller: &Table, value: f32, most: f32, grain: f32, coin: f32, others: impl FnOnce(f32) -> f32) -> Option<(f32, f32)> {
    let first = seller.buys(over_coin(grain * coin)).min(value / grain).min(most).max(0.0);
    let rest = (value - first * grain).max(0.0);
    let paid = others(rest).max(0.0);
    let left = rest - paid;
    if left <= 1e-4 * value {
        return Some((first, paid));
    }
    let more = seller.with(first).asks(left * coin)?.max(left / grain);
    (first + more <= most).then_some((first + more, paid))
}

/// The same between two people who live near each other, for something worth so many months of food as they usually are.
/// `seller` is the table that food would come to.
pub(crate) fn terms(world: &World, table: &Table, seller: SimId, buyer: SimId, value: f32, most: f32) -> Option<(f32, f32)> {
    let (grain, coin) = going(world, seller);
    if money::on(world) {
        return split_by(table, value / coin, most, grain / coin, coin, |rest| money::could_pay(world, buyer, seller, rest * coin) / coin);
    }
    let takes = guilds::on(world) && (guilds::reckons_in_coin(world, buyer) || guilds::reckons_in_coin(world, seller));
    let purse = if takes { crate::banking::value(world, buyer, seller) } else { 0.0 };
    split(table, value / coin, most, purse, grain / coin, coin)
}

/// What someone who is owed `value` gets out of so much food at most, where a month of it goes for `grain` and is worth
/// `misses` to whoever gives it: the food that changes hands, and what it counts for. Beyond where it is worth less to the one
/// than to the other nobody hands over any more.
fn fills(table: &Table, value: f32, most: f32, grain: f32, misses: f32) -> (f32, f32) {
    match table.asks(value).map(|asks| asks.max(value / grain)).filter(|&asks| asks <= most) {
        Some(asks) => (asks, value),
        None => {
            let food = most.min(table.buys(misses)).max(0.0);
            (food, table.gains(food).min(food * grain).min(value))
        }
    }
}

/// All the food someone has.
fn all_of(world: &World, id: SimId, store: SimId) -> f32 {
    world.sim(store).store.max(0.0) + world.sim(id).grain.max(0.0)
}

pub(crate) fn can_pay(world: &World, from: SimId, to: SimId, sum: f32) -> bool {
    let food = all_of(world, from, from);
    if money::on(world) {
        let (grain, coin) = going(world, to);
        return split_by(&house(world, to), sum / coin, food, grain / coin, coin, |rest| money::would_pay(world, from, to, rest * coin) / coin).is_some();
    }
    if on(world) { return terms(world, &house(world, to), to, from, sum, food).is_some(); }
    let takes = guilds::on(world) && (guilds::reckons_in_coin(world, from) || guilds::reckons_in_coin(world, to));
    food >= sum || takes && food + crate::banking::value(world, from, to) >= sum
}

/// Someone pays another a price that both agree on: in whatever is worth more to who is paid, and more food if they have plenty.
/// Nothing comes of it if no amount of what there is would do. Returns what was paid.
pub(crate) fn pay(world: &mut World, from: SimId, to: SimId, sum: f32) -> Option<f32> {
    pay_from(world, from, from, to, sum)
}

pub(crate) fn pay_from(world: &mut World, from: SimId, store: SimId, to: SimId, sum: f32) -> Option<f32> {
    if !on(world) {
        return Some(crime::pay_from(world, from, store, to, sum));
    }
    let table = house(world, to);
    let Some((food, coin)) = terms(world, &table, to, from, sum, all_of(world, from, store)) else {
        turned_down(world);
        return None;
    };
    hand(world, from, store, to, &table, food, coin);
    Some(sum)
}

/// The food and coin that someone who owes a sum gives for it as far as they can, with no more than `most` of their food, and how much
/// of it that settles.
pub(crate) fn owes(world: &World, from: SimId, to: SimId, sum: f32, most: f32) -> (f32, f32, f32) {
    let table = house(world, to);
    if sum <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    if let Some((food, coin)) = terms(world, &table, to, from, sum, most) {
        return (food, coin, sum);
    }
    let (grain, each) = going(world, to);
    let takes = guilds::on(world) && (guilds::reckons_in_coin(world, from) || guilds::reckons_in_coin(world, to));
    let coin = if money::on(world) {
        money::could_pay(world, from, to, sum) / each
    } else if takes {
        crate::banking::value(world, from, to).min(sum / each)
    } else {
        0.0
    };
    let (food, counts) = fills(&table, sum - coin * each, most, grain, house(world, from).further());
    (food, coin, counts + coin * each)
}

/// Someone pays another what they owe them as far as they can. Returns how much of it that settled.
pub(crate) fn pay_off(world: &mut World, from: SimId, to: SimId, sum: f32, most: Option<f32>) -> f32 {
    pay_off_from(world, from, from, to, sum, most)
}

pub(crate) fn pay_off_from(world: &mut World, from: SimId, store: SimId, to: SimId, sum: f32, most: Option<f32>) -> f32 {
    if !on(world) {
        return crime::pay_from(world, from, store, to, sum);
    }
    let (food, coin, settled) = owes(world, from, to, sum, most.unwrap_or(all_of(world, from, store)));
    let table = house(world, to);
    hand(world, from, store, to, &table, food, coin);
    settled
}

/// The same for whoever is owed a wage: so many months of food, or what buys as much.
pub(crate) fn earns(world: &mut World, from: SimId, to: SimId, months: f32) -> f32 {
    let grain = if on(world) { going(world, to).0 } else { 1.0 };
    pay_off(world, from, to, months * grain, None) / grain
}

/// Whether someone works for a wage of so many months of food, or what buys as much, out of no more than `most` of an employer's food.
pub(crate) fn hires(world: &mut World, from: SimId, to: SimId, months: f32, most: f32) -> bool {
    let hires = !on(world) || terms(world, &house(world, to), to, from, months * going(world, to).0, most).is_some();
    if !hires {
        turned_down(world);
    }
    hires
}

/// Someone answers for another's debt out of a store. Returns the food they gave, and how much of the debt that settled.
pub(crate) fn answers(world: &World, to: SimId, sum: f32, from: SimId, most: f32) -> (f32, f32) {
    fills(&house(world, to), sum, most, going(world, to).0, table(world, from).further())
}

fn hand(world: &mut World, from: SimId, store: SimId, to: SimId, table: &Table, food: f32, coin: f32) {
    paid(world, table, food, coin);
    guilds::settle(world, from, to, coin);
    if food > 0.0 {
        crime::pay_food(world, from, store, to, food);
    }
}

/// What the food in a chest or a hold is worth to a merchant house: what it is to its own people, or what it brings at the best market in reach, if
/// that is more. It has to be carried there, and to bring something in.
pub(crate) fn to_house(world: &World, house: u32) -> f32 {
    let g = &world.guilds[house as usize];
    let theirs = g.members.iter().filter(|&&m| world.sim(m).alive).map(|&m| table(world, m).further()).fold(0.0, f32::max);
    brings(world, g.cell).max(theirs).max(NEVER_ZERO)
}

/// What a month of food from a camp brings at the best market in reach, less what is lost on the way there and what makes it worth going.
pub(crate) fn brings(world: &World, cell: usize) -> f32 {
    let near = world.prices.iter().map(|(&at, p)| (p, crate::camp::distance(world, cell, at))).filter(|x| x.1 <= speculation::GOES);
    near.map(|(p, steps)| p.grain * (1.0 - speculation::ON_THE_WAY * steps as f32) / speculation::WORTH_IT).fold(0.0, f32::max)
}

/// The coin that a month of food is worth to someone once they have parted with so much.
pub(crate) fn parts(world: &World, id: SimId, food: f32) -> f32 {
    table(world, id).with(-food).further() / going(world, id).1
}

/// What a slave is worth to someone to whom a month of food is worth so much, next to the usual: the same work for more or less to eat.
pub(crate) fn hands(grain: f32) -> f32 {
    1.0 / (1.0 - KEEP + KEEP * grain.max(0.0))
}

// ---- What has a price in one place only ----

/// Things that each place has its own price for, as nobody brings them to market.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Local {
    House,
    Land,
    Horse,
    Evening,
}

/// What such things go for next to the usual, by parcel, and how many were to be had and wanted since prices last moved.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    now: BTreeMap<(usize, Local), f32>,
    seen: BTreeMap<(usize, Local), (f32, f32)>,
}

/// What something of a kind goes for on a parcel next to the usual.
pub(crate) fn asked(world: &World, cell: usize, kind: Local) -> f32 {
    if on(world) { world.asked.now.get(&(cell, kind)).copied().unwrap_or(1.0) } else { 1.0 }
}

/// So many of a kind were to be had on a parcel, and so many wanted by those who would pay what they go for.
pub(crate) fn seen(world: &mut World, cell: usize, kind: Local, has: f32, wants: f32) {
    if on(world) && has + wants > 0.0 {
        let seen = world.asked.seen.entry((cell, kind)).or_default();
        *seen = (seen.0 + has, seen.1 + wants);
    }
}

/// These go up and down each month as wares do at a market.
pub(crate) fn turn(world: &mut World) {
    let mut seen = std::mem::take(&mut world.asked.seen);
    seen.keys().for_each(|&at| _ = world.asked.now.entry(at).or_insert(1.0));
    world.asked.now.retain(|at, now| {
        let (has, wants) = seen.remove(at).unwrap_or_default();
        *now = market::moved(*now, has, wants, 1.0).max(NEVER_ZERO);
        (*now - 1.0).abs() > 1e-3
    });
}

/// Someone is about to be paid so much food and coin for what they sold.
pub(crate) fn note(world: &mut World, seller: SimId, food: f32, coin: f32, other: f32) {
    if on(world) && food + coin + other > 0.0 {
        let before = table(world, seller);
        paid_in(world, &before, [food, coin, other]);
    }
}

/// Someone whose table was like this was paid so much food and coin for what they sold.
/// As they just came to terms, some of the coin may be other things that count for as much (see `money`).
pub(crate) fn paid(world: &mut World, before: &Table, food: f32, coin: f32) {
    let coins = money::to_be_coin(world, coin);
    paid_in(world, before, [food, coins, coin - coins]);
}

fn paid_in(world: &mut World, before: &Table, [food, coin, other]: [f32; 3]) {
    let (k, t) = (class(before), &mut world.stats.worth);
    t.food[k] += food as f64;
    t.coin[k] += coin as f64;
    t.other[k] += other as f64;
}

fn class(table: &Table) -> usize {
    let months = table.months();
    if months < HUNGRY { 0 } else if months > PLENTY { 2 } else { 1 }
}

pub(crate) fn turned_down(world: &mut World) {
    world.stats.worth.turned_down += 1;
}

/// Something was sold for so much, next to the usual.
pub(crate) fn went_for(world: &mut World, ware: usize, rate: f32) {
    let t = &mut world.stats.worth;
    if t.dearest.is_none_or(|x| rate > x.0) {
        t.dearest = Some((rate, ware));
    }
    if t.cheapest.is_none_or(|x| rate < x.0) {
        t.cheapest = Some((rate, ware));
    }
}

// ---- For those who look on ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let mut all: Vec<f32> = world.rates.values().flatten().copied().filter(|&r| r != 1.0).collect();
    all.sort_by(f32::total_cmp);
    let rates = if all.is_empty() { [1.0; 3] } else { [all[0], all[all.len() / 2], all[all.len() - 1]] };
    let t = &world.stats.worth;
    Year { rates, turned_down: t.turned_down, food: t.food.iter().sum(), to_full: t.food[2], coin: t.coin.iter().sum() }
}

pub(crate) const CSV_HEAD: &str = ",price_lowest,price_median,price_highest,food_turned_down,paid_in_food,paid_in_food_to_full,paid_in_coin";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [low, mid, high] = self.rates;
        format!(",{low:.3},{mid:.3},{high:.3},{},{:.1},{:.1},{:.1}", self.turned_down, self.food, self.to_full, self.coin)
    }
}

/// The report's words on it, after those on prices.
pub(crate) fn line(worlds: &[World]) -> Option<String> {
    let all: Vec<&World> = worlds.iter().filter(|w| on(w)).collect();
    if all.is_empty() {
        return None;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| all.iter().map(|w| f(&w.stats.worth)).sum::<f64>();
    let share = |k: usize| {
        let (food, coin) = (sum(&|t| t.food[k]), sum(&|t| t.coin[k] + t.other[k]));
        if food + coin <= 0.0 { "nothing".to_string() } else { format!("{:.0}% of {:.0} in food", 100.0 * food / (food + coin), food + coin) }
    };
    let told = |x: Option<(f32, usize)>| x.map_or("nothing".to_string(), |(r, k)| format!("{} at {r:.2}", market::name(k)));
    let most = all.iter().filter_map(|w| w.stats.worth.dearest).max_by(|a, b| a.0.total_cmp(&b.0));
    let least = all.iter().filter_map(|w| w.stats.worth.cheapest).min_by(|a, b| a.0.total_cmp(&b.0));
    Some(format!(
        "; the dearest anything ever was next to the usual was {} and the cheapest {}. {:.0} deals came to nothing as the seller had food enough. Hungry sellers were paid {}, others {} and those with over six months in store {}",
        told(most),
        told(least),
        sum(&|t| t.turned_down as f64),
        share(0),
        share(1),
        share(2)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes;
    use crate::sim::ages;
    use crate::world::Config;

    /// Ten strangers who each live off their own store on parcel 0, where there is a market.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: 10, trade: true, guilds: true, real_prices: true, free_prices: true, ..Config::flat() };
        let mut w = World::new(cfg, 3);
        w.cfg.spoilage = 0.05;
        let people = w.tribes[0].members.clone();
        for &id in &people {
            let s = w.sim_mut(id);
            (s.age, s.camp, s.patron, s.partner, s.store, s.grain, s.starvation, s.coin, s.knows) = (ages::ADULT + 100, 0, None, None, 2.0, 0.0, 0.0, 0.0, 0);
        }
        w.prices.insert(0, trade::Prices::USUAL);
        w.market_of.insert(0, 0);
        (w, people)
    }

    fn laid(months: f32) -> Table {
        Table { need: 2.0, has: 2.0 * months, own: 2.0 * months, fades: 0.06 }
    }

    #[test]
    fn a_month_of_food_is_worth_more_to_the_hungry_than_to_those_with_a_full_store() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).store = 0.0;
        w.sim_mut(m[0]).starvation = 1.0;
        w.sim_mut(m[2]).store = 30.0;
        let [hungry, enough, full] = [0, 1, 2].map(|k| table(&w, m[k]).further());
        assert!(hungry > 2.0 && (enough - 1.0).abs() < 0.1 && full < 0.4, "{hungry} {enough} {full}");
        // The same store is worth more where less of it rots.
        w.cfg.spoilage = 0.01;
        w.month += 1;
        assert!(table(&w, m[2]).further() > 1.5 * full);
    }

    #[test]
    fn what_food_is_worth_adds_up() {
        for months in [-1.0, 0.5, 1.9, 4.0, 20.0] {
            let t = laid(months);
            for food in [0.1, 1.0, 5.0] {
                // Bit by bit it comes to as much as all at once.
                let bits: f32 = (0..100).map(|k| t.with(food * (k as f32 + 0.5) / 100.0).further() * food / 100.0).sum();
                assert!((t.gains(food) / bits - 1.0).abs() < 0.01, "{months} {food}");
                assert!((t.asks(t.gains(food)).unwrap() / food - 1.0).abs() < 0.02, "{months} {food}");
            }
        }
        // They sell down to what the price is worth to them and buy up to it.
        let (full, poor) = (laid(10.0), laid(0.0));
        assert!((full.with(-full.sells(0.9)).further() - 0.9).abs() < 1e-3 && full.buys(0.9) == 0.0);
        assert!((poor.with(poor.buys(1.5)).further() - 1.5).abs() < 1e-3 && poor.sells(1.5) == 0.0);
    }

    #[test]
    fn whoever_is_well_supplied_asks_for_more_food_or_for_coin_or_turns_it_down() {
        // A thing worth three coins, paid for by someone with food and no coin.
        let (hungry, some, full) = (laid(0.0), laid(6.0), laid(60.0));
        let food = |t: &Table| split(t, 3.0, 40.0, 0.0, 1.0, 1.0);
        assert_eq!(food(&hungry), Some((3.0, 0.0)));
        assert!(food(&some).unwrap().0 > 3.5);
        assert_eq!(food(&full), None, "there is no end to what they would ask");
        // With coin in hand the hungry have food all the same, and the others coin.
        let both = |t: &Table| split(t, 3.0, 40.0, 10.0, 1.0, 1.0);
        assert_eq!(both(&hungry), Some((3.0, 0.0)));
        assert_eq!((both(&some), both(&full)), (Some((0.0, 3.0)), Some((0.0, 3.0))));
        // In a dearth it takes less food to buy the same.
        assert!(split(&hungry, 3.0, 40.0, 0.0, 2.0, 1.0).unwrap().0 < 2.0);
        // Cheap food is no reason to have it instead of coin, but for those who are short.
        let cheap = |months: f32, purse: f32| split(&laid(months), 3.0, 400.0, purse, 0.3, 1.0).unwrap();
        assert_eq!(cheap(4.0, 10.0), (0.0, 3.0));
        assert!((cheap(1.0, 10.0).0 - 2.0).abs() < 1e-3 && cheap(4.0, 0.0).0 >= 10.0, "{:?} {:?}", cheap(1.0, 10.0), cheap(4.0, 0.0));
    }

    #[test]
    fn grain_goes_for_what_it_is_worth_to_those_who_are_there() {
        let seats = |stores: &[f32], coin: f32| -> Vec<Seat> { stores.iter().map(|&m| Seat { table: laid(m), coin, hands: 0.0, bins: 0.0 }).collect() };
        let price = |s: &[Seat]| settles(s.iter(), 1.0, &[]).unwrap();
        let (dearth, enough, glut) = (price(&seats(&[-3.0, -2.0, 0.0], 9.0)), price(&seats(&[1.0, 2.0, 4.0], 9.0)), price(&seats(&[30.0, 40.0, 50.0], 9.0)));
        assert!(dearth > 2.5 && (0.8..1.3).contains(&enough) && glut < 0.3, "{dearth} {enough} {glut}");
        // The hungry who have nothing to pay with don't make it dearer.
        let (paid, broke) = (price(&seats(&[0.0, 0.0, 10.0], 9.0)), price(&seats(&[0.0, 0.0, 10.0], 0.0)));
        assert!(broke < paid, "{broke} {paid}");
        assert_eq!(settles([].iter(), 1.0, &[]), None);
    }

    #[test]
    fn rent_is_paid_in_what_the_owner_would_have_and_nothing_is_lost() {
        let all = |w: &World| w.sims.iter().map(|s| s.store + s.grain).sum::<f32>();
        let paid = |store: f32, free: bool| {
            let (mut w, m) = world();
            w.cfg.free_prices = free;
            w.sim_mut(m[0]).store = 30.0;
            w.sim_mut(m[1]).store = store;
            let had = all(&w);
            let went = homes::pay(&mut w, m[0], m[1], 3.0);
            assert!((all(&w) - had).abs() < 1e-3);
            (went, 30.0 - w.sim(m[0]).store, w.stats.worth.turned_down)
        };
        let (went, food, _) = paid(0.0, true);
        assert!(went && (3.0..3.1).contains(&food), "someone with nothing takes it as it is: {food}");
        let (went, food, _) = paid(8.0, true);
        assert!(went && food > 3.5, "{food}");
        assert_eq!(paid(60.0, true), (false, 0.0, 1));
        assert_eq!(paid(60.0, false), (true, 3.0, 0), "a month of food is a month of food");
    }

    #[test]
    fn a_house_reckons_food_by_what_it_would_bring() {
        let (mut w, m) = world();
        w.guilds.push(guilds::Guild { kind: guilds::GuildKind::Merchant, master: m[0], members: vec![m[0]], tribe: 0, cell: 0, coffer: 0.0, larder: 0.0, founded: 0, ended: None, peak: 1, masters: 1, deals: 0, profit: 0.0, strike_until: 0, loans: Vec::new(), ring: false });
        w.sim_mut(m[0]).store = 40.0;
        let glut = to_house(&w, 0);
        let mut dear = trade::Prices::USUAL;
        dear.grain = 3.0;
        w.prices.insert(2, dear);
        let shortage = to_house(&w, 0);
        assert!(glut < 0.9 && shortage > 1.5, "{glut} {shortage}");
    }

    /// All the food there is, less what people have gone without.
    fn all(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum()
    }

    #[test]
    fn nothing_props_up_a_price_but_people_who_would_pay_it() {
        // Ten people with thirty months of food each: it was dear before, and nobody wants for any now.
        let full: Vec<Seat> = (0..10).map(|_| Seat { table: laid(30.0), coin: 9.0, hands: 1.0, bins: 0.0 }).collect();
        let glut = settles(full.iter(), 1.0, &[]).unwrap();
        assert!(glut < 0.25, "{glut}");
        // The hungry elsewhere bring it up, as far as it can be carried to them.
        let hungry: Vec<Seat> = (0..10).map(|_| Seat { table: laid(-2.0), coin: 90.0, hands: 1.0, bins: 0.0 }).collect();
        let with = |carry: f32| settles(full.iter(), 1.0, &[Away { seats: hungry.iter().collect(), coin: 1.0, keeps: 0.8, carry }]).unwrap();
        let (none, some, all) = (with(0.0), with(100.0), with(1e6));
        assert!((none / glut - 1.0).abs() < 1e-3 && some > glut && all > 1.5 * some, "{none} {some} {all}");
    }

    #[test]
    fn a_household_is_as_rich_as_all_who_eat_there_and_sells_only_what_its_keeper_has() {
        let (mut w, m) = world();
        for &id in &m[1..4] {
            (w.sim_mut(id).patron, w.sim_mut(id).store, w.sim_mut(id).grain, w.sim_mut(id).starvation) = (Some(m[0]), 0.0, 20.0, 0.5);
        }
        w.month += 1;
        let table = table(&w, m[0]);
        assert_eq!(fed_by(&w, m[0]).len(), 4);
        assert!((table.has - (2.0 + 60.0 - 1.5)).abs() < 1e-3 && table.own == 2.0, "{table:?}");
        assert!(table.sells(0.01) <= 2.0, "the others' bins are their own");
        // It is the same household to the market.
        let seat = seats(&w, &m[..4])[0];
        assert!((seat.table.further() / table.further() - 1.0).abs() < 0.02, "{:?} {table:?}", seat.table);
    }

    #[test]
    fn whoever_is_paid_for_work_or_owed_a_debt_has_what_is_worth_it_to_them() {
        let gone = |store: f32, coin: f32| {
            let (mut w, m) = world();
            // They know what a coin is.
            w.sim_mut(m[2]).knows |= crate::tech::with(&[crate::tech::Tech::Coinage]);
            (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin, w.sim_mut(m[1]).store) = (40.0, coin, store);
            let had = all(&w);
            let got = earns(&mut w, m[0], m[1], 2.0);
            assert!((all(&w) - had).abs() < 1e-3);
            (got, 40.0 - w.sim(m[0]).store, w.sim(m[1]).coin)
        };
        let (poor, some, full) = (gone(0.0, 0.0), gone(8.0, 0.0), gone(150.0, 0.0));
        assert!((poor.0 - 2.0).abs() < 1e-4 && poor.1 < 2.1, "{poor:?}");
        assert!((some.0 - 2.0).abs() < 1e-4 && some.1 > 2.3, "they want more of it for the same work: {some:?}");
        assert!(full.0 < 0.5, "food is no pay to them: {full:?}");
        assert_eq!(gone(150.0, 5.0), (2.0, 0.0, 2.0), "but coin is");
    }

    #[test]
    fn a_decree_on_grain_binds_what_is_paid_at_home() {
        let (mut w, m) = world();
        w.cfg.price_fixing = true;
        w.prices.insert(0, trade::Prices { grain: 3.0, ..trade::Prices::USUAL });
        w.land.owner[0] = w.tribes[0].id;
        assert_eq!(going(&w, m[0]).0, 3.0);
        w.price_caps.insert(w.tribes[0].id, pricefix::Decree { by: m[0], cap: 1.2, ..pricefix::tests::decree() });
        assert!((going(&w, m[0]).0 - 1.2).abs() < 1e-5);
        // So it takes more food to buy the same.
        w.sim_mut(m[1]).store = 0.0;
        assert!((terms(&w, &house(&w, m[1]), m[1], m[0], 1.2, 40.0).unwrap().0 - 1.0).abs() < 0.05);
    }

    #[test]
    fn who_lives_off_whom_is_the_same_in_any_tribes_month() {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 10, trade: true, guilds: true, free_prices: true, ..Config::flat() };
        let mut w = World::new(cfg, 3);
        let theirs = w.tribes[1].members.clone();
        for &id in &theirs {
            (w.sim_mut(id).patron, w.sim_mut(id).partner, w.sim_mut(id).store) = (Some(theirs[0]), None, 0.0);
        }
        w.sim_mut(theirs[0]).patron = None;
        w.sim_mut(theirs[0]).store = 30.0;
        let between = (table(&w, theirs[0]), house(&w, theirs[1]));
        assert_eq!(fed_by(&w, theirs[0]).len(), theirs.len());
        // Someone of the first tribe looks them up in their own month.
        w.activate(0);
        assert_eq!((table(&w, theirs[0]), house(&w, theirs[1])), between);
        w.activate(0);
        w.activate(1);
        assert_eq!((table(&w, theirs[0]), house(&w, theirs[1])), between);
    }

    #[test]
    fn in_a_famine_food_counts_for_more_even_far_from_any_market() {
        let (mut w, m) = world();
        w.prices.clear();
        w.market_of.clear();
        for &id in &m[1..] {
            (w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.0, 1.0);
        }
        w.sim_mut(m[0]).store = 10.0;
        w.month += 1;
        let (grain, coin) = going(&w, m[1]);
        assert!(grain > 1.5 && coin == 1.0, "{grain}");
        let food = terms(&w, &house(&w, m[1]), m[1], m[0], 3.0, 10.0).unwrap().0;
        assert!(food >= 3.0 / grain && food < 2.4, "{food} at {grain}");
    }

    #[test]
    fn what_has_a_price_in_one_place_only_goes_by_wanting_and_having() {
        let (mut w, _) = world();
        let mut months = |has: f32, wants: f32, n: u32| {
            for _ in 0..n {
                seen(&mut w, 4, Local::House, has, wants);
                turn(&mut w);
            }
            asked(&w, 4, Local::House)
        };
        assert_eq!(months(0.0, 0.0, 3), 1.0);
        let empty = months(3.0, 0.0, 24);
        let sought = months(1.0, 6.0, 60);
        assert!(empty < 0.6 && sought > 1.5, "{empty} {sought}");
        // What nobody has or wants any longer goes back to the usual.
        assert!((months(0.0, 0.0, 400) - 1.0).abs() < 0.01);
        assert_eq!(asked(&w, 5, Local::House), 1.0);
    }
}
