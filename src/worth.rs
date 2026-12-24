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

use crate::culture;
use crate::farm;
use crate::food;
use crate::guilds;
use crate::market;
use crate::maths::Maths;
use crate::pits;
use crate::sim::{Sim, SimId};
use crate::speculation;
use crate::trade;
use crate::urban;
use crate::world::World;
use crate::writing;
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
    /// Months of food and coin that people took for what they sold.
    pub food: [f64; 3],
    pub coin: [f64; 3],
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
    at: (u32, bool),
    /// Share of the food in store that each tribe loses, by its id.
    tribes: BTreeMap<u32, f32>,
    stores: BTreeMap<SimId, Store>,
}

/// What is known this month, with last month's forgotten.
fn known(world: &World) -> std::cell::RefMut<'_, Known> {
    let mut known = world.worth.borrow_mut();
    let at = (world.month, world.between_months());
    if known.at != at {
        *known = Known { at, ..Known::default() };
    }
    known
}

/// Share of someone's food that is lost in a month, in their store and as grain in their bins.
fn lost(world: &World, id: SimId) -> [f32; 2] {
    let tribe = world.tribe_around(id);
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

/// How much less a month of food is worth for every month it has to wait, with so much of what there is in grain.
fn fades(world: &World, id: SimId, [store, grain]: [f32; 2]) -> f32 {
    let s = world.sim(id);
    let (has, bins) = (s.store.max(0.0), s.grain.max(0.0));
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
    /// The food there is, less what they have gone without so far.
    has: f32,
    /// How much less a month of food is worth for each month that it has to wait.
    fades: f32,
}

/// The table of whoever keeps the food that someone lives on, with all who eat there.
pub(crate) fn table(world: &World, id: SimId) -> Table {
    laid(world, trade::keeper(world, id))
}

/// The same for someone who puts what they are paid into bins of their own, even if they live off another's store.
pub(crate) fn house(world: &World, id: SimId) -> Table {
    if trade::keeper(world, id) == id {
        return laid(world, id);
    }
    let family = farm::family(world, id);
    let hunger: f32 = family.iter().map(|&f| world.sim(f).starvation.max(0.0)).sum();
    let need: f32 = family.iter().map(|&f| food::need(world, f)).sum();
    Table { need: need.max(NEVER_ZERO), has: world.sim(id).grain.max(0.0) - hunger, fades: fades(world, id, lost(world, id)) }
}

fn laid(world: &World, keeper: SimId) -> Table {
    if !known(world).stores.contains_key(&keeper) {
        let fed = writing::fed_by(world, keeper);
        let need = fed.iter().map(|&f| food::need(world, f)).sum::<f32>().max(NEVER_ZERO);
        let lost = lost(world, keeper);
        known(world).stores.insert(keeper, Store { fed, need, lost });
    }
    let known = known(world);
    let store = &known.stores[&keeper];
    let hunger: f32 = store.fed.iter().map(|&f| world.sim(f)).filter(|s| s.alive).map(|s| s.starvation.max(0.0)).sum();
    let s = world.sim(keeper);
    Table { need: store.need, has: s.store.max(0.0) + s.grain.max(0.0) - hunger, fades: fades(world, keeper, store.lost) }
}

impl Table {
    /// Months the food lasts, less than none for those who have gone without.
    pub(crate) fn months(&self) -> f32 {
        self.has / self.need
    }

    /// How many grown people it feeds, as far as what they eat goes.
    pub(crate) fn mouths(&self) -> f32 {
        self.need.max(1.0)
    }

    /// What a further month of food is worth, next to what one usually is.
    pub(crate) fn further(&self) -> f32 {
        let short = ENOUGH - self.months();
        (short * if short > 0.0 { SHORT } else { self.fades }).e_to()
    }

    /// The same with so much more there, or less.
    pub(crate) fn with(self, food: f32) -> Table {
        Table { has: self.has + food, ..self }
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

    /// Months in store with which a further one is worth just so much.
    fn until(&self, price: f32) -> f32 {
        ENOUGH - price.max(NEVER_ZERO).log_e() / if price > 1.0 { SHORT } else { self.fades }
    }

    /// The food they would sell where a month of it goes for so much, and what they would buy.
    pub(crate) fn sells(&self, price: f32) -> f32 {
        (self.need * (self.months() - self.until(price))).min(self.has).max(0.0)
    }

    pub(crate) fn buys(&self, price: f32) -> f32 {
        (self.need * (self.until(price) - self.months())).max(0.0)
    }
}

// ---- What food goes for ----

/// Those in a camp who live off one store: their table, and what they could pay with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seat {
    pub table: Table,
    pub coin: f32,
    pub hands: f32,
}

/// Everyone in a camp, by whose food they live on.
pub(crate) fn seats(world: &World, members: &[SimId]) -> Vec<Seat> {
    let mut at: BTreeMap<SimId, Seat> = BTreeMap::new();
    for &id in members {
        let s = world.sim(id);
        let seat = at.entry(trade::keeper(world, id)).or_insert(Seat { table: Table { need: 0.0, has: 0.0, fades: 0.0 }, coin: 0.0, hands: 0.0 });
        seat.table.need += food::need(world, id);
        seat.table.has += s.grain.max(0.0) - s.starvation.max(0.0);
        if s.is_adult() && !s.is_bound(world.month) {
            seat.coin += s.coin;
            seat.hands += 1.0;
        }
    }
    for (&keeper, seat) in &mut at {
        seat.table.need = seat.table.need.max(NEVER_ZERO);
        seat.table.has += world.sim(keeper).store.max(0.0);
        seat.table.fades = fades(world, keeper, lost(world, keeper));
    }
    at.into_values().collect()
}

/// What a further month of food is worth to those in a camp, more for those who eat more.
pub(crate) fn mean(seats: &[Seat]) -> f32 {
    let need: f32 = seats.iter().map(|s| s.table.need).sum();
    if need <= 0.0 { 1.0 } else { seats.iter().map(|s| s.table.need * s.table.further()).sum::<f32>() / need }
}

/// What a month of food goes for among some people where a coin buys so much: as much as makes those to whom it is worth
/// less part with what those would have to whom it is worth more, and who can pay for it, in coin or with the work of their hands.
pub(crate) fn settles<'a>(seats: impl Iterator<Item = &'a Seat> + Clone, coin: f32) -> Option<f32> {
    let mut worths = seats.clone().map(|s| s.table.further());
    let first = worths.next()?;
    let (mut low, mut high) = worths.fold((first, first), |(l, h), w| (l.min(w), h.max(w)));
    for _ in 0..HALVES {
        let price = (low * high).sqrt();
        let more: f32 = seats.clone().map(|s| s.table.buys(price).min((s.coin * coin + market::TOIL * s.hands) / price) - s.table.sells(price)).sum();
        *if more > 0.0 { &mut low } else { &mut high } = price;
    }
    Some((low * high).sqrt())
}

// ---- What people are paid ----

/// What a month of food goes for where someone lives, next to the usual, and what a coin buys.
pub(crate) fn going(world: &World, id: SimId) -> (f32, f32) {
    world.prices.get(&world.sim(id).camp).map_or((1.0, 1.0), |p| (p.grain.max(NEVER_ZERO), p.coin.max(NEVER_ZERO)))
}

/// What a month of food goes for at the market that a camp goes by, next to the usual.
pub(crate) fn grain_at(world: &World, cell: usize) -> f32 {
    if !on(world) {
        return 1.0;
    }
    world.market_of.get(&cell).and_then(|m| world.prices.get(m)).map_or(1.0, |p| p.grain)
}

/// Whether someone would sooner have food for what they sell than the coin that buys as much there.
pub(crate) fn wants_food(world: &World, table: &Table, id: SimId) -> bool {
    table.further() > going(world, id).0
}

/// How something worth `value` coins is paid for by someone with `most` food and `purse` coin to spend, where a month of
/// food goes for `grain` coins and a coin buys what `coin` months usually are worth. Whoever is short of food has that until a month of it is worth
/// no more to them than it costs, then coin, and for what is left as much food as makes up for it. Nothing if there isn't
/// that much of it, or no amount would do.
pub(crate) fn split(seller: &Table, value: f32, most: f32, purse: f32, grain: f32, coin: f32) -> Option<(f32, f32)> {
    let first = seller.buys(grain * coin).min(value / grain).min(most).max(0.0);
    let rest = (value - first * grain).max(0.0);
    let paid = rest.min(purse).max(0.0);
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
    let takes = guilds::on(world) && (guilds::reckons_in_coin(world, buyer) || guilds::reckons_in_coin(world, seller));
    split(table, value / coin, most, if takes { world.sim(buyer).coin } else { 0.0 }, grain / coin, coin)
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

/// What a slave goes for where food does for so much, next to the usual: the same work for more or less to eat.
pub(crate) fn hands(grain: f32) -> f32 {
    1.0 / (1.0 - KEEP + KEEP * grain.max(0.0))
}

/// Someone is about to be paid so much food and coin for what they sold.
pub(crate) fn note(world: &mut World, seller: SimId, food: f32, coin: f32) {
    if on(world) && food + coin > 0.0 {
        let before = table(world, seller);
        paid(world, &before, food, coin);
    }
}

/// Someone whose table was like this was paid so much food and coin for what they sold.
pub(crate) fn paid(world: &mut World, before: &Table, food: f32, coin: f32) {
    let (k, t) = (class(before), &mut world.stats.worth);
    t.food[k] += food as f64;
    t.coin[k] += coin as f64;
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
        let (food, coin) = (sum(&|t| t.food[k]), sum(&|t| t.coin[k]));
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
        Table { need: 2.0, has: 2.0 * months, fades: 0.06 }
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
    }

    #[test]
    fn grain_goes_for_what_it_is_worth_to_those_who_are_there() {
        let seats = |stores: &[f32], coin: f32| -> Vec<Seat> { stores.iter().map(|&m| Seat { table: laid(m), coin, hands: 0.0 }).collect() };
        let price = |s: &[Seat]| settles(s.iter(), 1.0).unwrap();
        let (dearth, enough, glut) = (price(&seats(&[-3.0, -2.0, 0.0], 9.0)), price(&seats(&[1.0, 2.0, 4.0], 9.0)), price(&seats(&[30.0, 40.0, 50.0], 9.0)));
        assert!(dearth > 2.5 && (0.8..1.3).contains(&enough) && glut < 0.3, "{dearth} {enough} {glut}");
        // The hungry who have nothing to pay with don't make it dearer.
        let (paid, broke) = (price(&seats(&[0.0, 0.0, 10.0], 9.0)), price(&seats(&[0.0, 0.0, 10.0], 0.0)));
        assert!(broke < paid, "{broke} {paid}");
        assert_eq!(settles([].iter(), 1.0), None);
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
        w.guilds.push(guilds::Guild { kind: guilds::GuildKind::Merchant, master: m[0], members: vec![m[0]], tribe: 0, cell: 0, coffer: 0.0, larder: 0.0, founded: 0, ended: None, peak: 1, masters: 1, deals: 0, profit: 0.0, strike_until: 0, loans: Vec::new() });
        w.sim_mut(m[0]).store = 40.0;
        let glut = to_house(&w, 0);
        let mut dear = trade::Prices::USUAL;
        dear.grain = 3.0;
        w.prices.insert(2, dear);
        let shortage = to_house(&w, 0);
        assert!(glut < 0.9 && shortage > 1.5, "{glut} {shortage}");
    }
}
