//! What each kind of thing goes for, at each market.
//!
//! Without this every sort of goods has one price, by what it takes to make, and all of them go up
//! and down together at a market (`trade::Prices::goods`). Here each has its own. It goes up as long
//! as people who come to a market want something nobody there has, and down as long as it lies
//! unsold. Nobody works out what it ought to be.
//!
//! What people do about it is their own business:
//!
//! - **buyers** do without what has got too dear for what they have and how much they care;
//! - **makers** make what pays best of what they can make and somebody wants, and nothing that
//!   doesn't pay for the food and the trouble that go into it;
//! - **masters** of a craft whose wares are dear take on more apprentices, and fewer where they
//!   are cheap;
//! - **merchant houses** live off the difference between two places, whatever it is, and no longer
//!   off a fixed one on ore, cloth and beer.
//!
//! Camps go by the prices of the nearest market, however far, up to `AREA` steps. No rolls are made here.
//! `--no-real-prices` leaves things as they were.

use crate::brewing;
use crate::camp;
use crate::cloth;
use crate::genes::Trait;
use crate::herds;
use crate::luxury;
use crate::mining::Deposit;
use crate::ores;
use crate::nomads;
use crate::publicworks;
use crate::sim::SimId;
use crate::tech::{Artifact, Tech};
use crate::trade;
use crate::world::World;
use crate::worth;
use std::collections::{BTreeMap, BTreeSet};

/// How many kinds of things there are to buy: what people make, wool, beer, plain and dyed cloth,
/// animals, ore and salt, and fine things.
pub const WARES: usize = Artifact::COUNT + 4 + herds::SPECIES + Deposit::COUNT + luxury::COUNT;
pub type Rates = [f32; WARES];

/// How fast a price moves in a month when everybody wants something nobody has, or the other
/// way round, and the share of the way back to the usual it goes by itself.
const MOVES: f32 = 0.12;
const FORGETS: f32 = 0.02;
/// The least and the most anything goes for next to the usual, with the old limits.
const LEAST: f32 = 0.3;
const MOST: f32 = 4.0;
/// How far people go by a market's prices, in steps.
const AREA: usize = 4;
/// What anyone would give for something, next to the usual, how much more the ambitious would,
/// and those with plenty to spend, and the food or coin that counts as plenty.
const GIVES: f32 = 1.0;
const VAIN: f32 = 1.0;
const RICH: f32 = 1.5;
const PLENTY: f32 = 20.0;
/// What it is worth to people to keep what they have more than one of, next to the usual price: a second tool for when the
/// first breaks, wool to spin and cloth to wear, beer to drink, ore for the smiths, and fine things to show or to melt down.
const SECOND: f32 = 0.35;
pub(crate) const TO_SPIN: f32 = 0.3;
const TO_DRINK: f32 = 0.45;
pub(crate) const TO_SMELT: f32 = 0.4;
const TO_SHOW: f32 = 0.4;
/// What a month's work is worth to someone who has nothing better to do.
pub(crate) const TOIL: f32 = 0.35;
/// How much prices sway how many learn a craft, and the least and the most they do.
const FEWER: f32 = 0.5;
const MORE: f32 = 2.5;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times someone went without because it was too dear, and wouldn't make something for
    /// what it would fetch.
    pub too_dear: u32,
    pub not_worth_it: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.real_prices && trade::on(world)
}

// ---- The kinds of things ----

pub(crate) const WOOL: usize = Artifact::COUNT;
pub(crate) const BEER: usize = WOOL + 1;
const CLOTH: usize = BEER + 1;
const BEASTS: usize = CLOTH + 2;
const ORE: usize = BEASTS + herds::SPECIES;
const FINE: usize = ORE + Deposit::COUNT;

pub(crate) fn thing(a: Artifact) -> usize {
    a as usize
}

pub(crate) fn cloth_of(dyed: bool) -> usize {
    CLOTH + dyed as usize
}

pub(crate) fn beasts(k: usize) -> usize {
    BEASTS + k
}

pub(crate) fn ore(kind: Deposit) -> usize {
    ORE + kind as usize
}

pub(crate) fn fine(kind: luxury::Luxury) -> usize {
    FINE + kind as usize
}

pub fn name(ware: usize) -> &'static str {
    match ware {
        WOOL => "wool",
        BEER => "beer",
        CLOTH => "cloth",
        k if k == CLOTH + 1 => "dyed cloth",
        k if k >= FINE => luxury::Luxury::ALL[k - FINE].name(),
        k if k >= ORE => Deposit::ALL[k - ORE].name(),
        k if k >= BEASTS => herds::NAMES[k - BEASTS],
        k => Artifact::ALL[k].name(),
    }
}

// ---- What they go for ----

/// What someone who lives on a parcel would pay for each kind of thing, next to the usual.
pub(crate) fn rates(world: &World, cell: usize) -> Rates {
    world.market_of.get(&cell).and_then(|m| world.rates.get(m)).copied().unwrap_or([1.0; WARES])
}

/// The same for one of them.
pub(crate) fn rate(world: &World, cell: usize, ware: usize) -> f32 {
    world.market_of.get(&cell).and_then(|m| world.rates.get(m)).map_or(1.0, |r| r[ware])
}

/// The three dearest and the three cheapest kinds of things at a market, next to the usual.
pub fn extremes(world: &World, market: usize) -> [Vec<(usize, f32)>; 2] {
    let Some(rates) = world.rates.get(&market) else { return Default::default() };
    let mut all: Vec<(usize, f32)> = rates.iter().copied().enumerate().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    [all.iter().copied().filter(|x| x.1 >= 1.2).take(3).collect(), all.iter().rev().copied().filter(|x| x.1 <= 0.8).take(3).collect()]
}

/// Whose prices each camp goes by from now on: those of the nearest market.
pub(crate) fn find_areas(world: &mut World, camps: &[usize]) {
    if !on(world) {
        return;
    }
    let mut of = BTreeMap::new();
    for &cell in camps {
        let near = world.markets.iter().map(|m| (camp::distance(world, cell, m.cell), m.cell)).filter(|x| x.0 <= AREA).min();
        if let Some((_, market)) = near {
            of.insert(cell, market);
        }
    }
    world.market_of = of;
}

/// A price after a month in which so many had a thing to sell and so many wanted it.
pub(crate) fn moved(rate: f32, has: f32, wants: f32, sooner: f32) -> f32 {
    let (moves, forgets) = (MOVES * sooner, FORGETS * sooner);
    let pull = (wants - has) / (wants + has).max(1.0);
    (rate + forgets * (1.0 - rate)) * (1.0 + moves * pull)
}

/// Prices go up where more camps want a thing than have it to sell, and down where fewer do.
/// What nobody has ever brought to market has no price to move. `camps` are those with what
/// each of them has and wants.
pub(crate) fn move_prices(world: &mut World, camps: &[(usize, [bool; WARES], [bool; WARES])]) {
    let mut tallies: BTreeMap<usize, [(f32, f32); WARES]> = BTreeMap::new();
    for (cell, has, wants) in camps {
        let Some(&m) = world.market_of.get(cell) else { continue };
        let t = tallies.entry(m).or_insert([(0.0, 0.0); WARES]);
        for k in 0..WARES {
            t[k].0 += has[k] as u32 as f32;
            t[k].1 += wants[k] as u32 as f32;
        }
    }
    let seen: [bool; WARES] = std::array::from_fn(|k| camps.iter().any(|c| c.1[k]) || world.rates.values().any(|r| r[k] != 1.0));
    let mut rates = BTreeMap::new();
    for (m, t) in tallies {
        let mut now = world.rates.get(&m).copied().unwrap_or([1.0; WARES]);
        let sooner = publicworks::levels(world, m);
        for (rate, (has, wants)) in now.iter_mut().zip(t).zip(seen).filter(|x| x.1).map(|x| x.0) {
            *rate = moved(*rate, has, wants, sooner);
            // Nothing stops it here but those who no longer sell or buy, unless the old limits are on.
            *rate = if worth::on(world) { rate.max(worth::NEVER_ZERO) } else { rate.clamp(LEAST, MOST) };
        }
        rates.insert(m, now);
    }
    world.rates = rates;
}

// ---- What people do about it ----

/// The most that whoever pays would give for a thing next to the usual, by how much they care and how rich they are for
/// all they have to feed. There is no end to it: whoever has four times as much would give up to twice as much.
pub(crate) fn gives(world: &World, payer: SimId, means: f32) -> f32 {
    (GIVES + VAIN * world.sim(payer).t(Trait::Ambition).max(0.0) / 100.0) * (1.0 + RICH * (means.max(0.0) / (PLENTY * worth::mouths(world, payer))).sqrt())
}

/// What one of a kind usually goes for, or the lot that people buy at once. Of ore they buy what they can pay for.
pub(crate) fn usual(world: &World, ware: usize) -> f32 {
    match ware {
        WOOL => trade::WOOL * trade::WOOL_PRICE,
        BEER => brewing::LOT * brewing::PRICE,
        k if k >= FINE => luxury::price(luxury::Luxury::ALL[k - FINE]),
        k if k >= ORE => 0.0,
        k if k >= BEASTS => nomads::price(k - BEASTS, 1.0),
        k if k >= CLOTH => cloth::price(k > CLOTH),
        k => trade::price(world, Artifact::ALL[k]),
    }
}

/// Whether whoever pays would have a thing at what it goes for, with so much to spend.
pub(crate) fn would_buy(world: &World, payer: SimId, means: f32, rate: f32) -> bool {
    if worth::on(world) {
        return rate <= gives(world, payer, means);
    }
    rate <= GIVES || rate <= GIVES + VAIN * world.sim(payer).t(Trait::Ambition) / 100.0 + RICH * (means / PLENTY).min(1.0)
}

/// Whether someone would part with a thing they have for what it goes for, or sooner keep it. The hungry sell for less.
pub(crate) fn would_sell(world: &World, owner: SimId, ware: usize, rate: f32) -> bool {
    let keeps = match ware {
        WOOL => TO_SPIN,
        BEER => TO_DRINK,
        k if k >= FINE => TO_SHOW,
        k if k >= ORE => TO_SMELT,
        // They can always eat it, or ride it.
        k if k >= BEASTS => 1.0 / nomads::over_meat(k - BEASTS),
        _ => SECOND,
    };
    !worth::on(world) || rate >= keeps || rate * worth::table(world, owner).further() >= keeps
}

/// Whether it pays to make a thing at what it goes for, and what food does.
pub(crate) fn pays(world: &World, cell: usize, a: Artifact, rate: f32, grain: f32) -> bool {
    // A light thing takes someone a month at most.
    let trouble = a.food_cost(world) * grain + TOIL * a.work_cost(world).max(1.0);
    // Where the metal is somebody's it has its price as well.
    (rate - ores::in_it(world, cell, a)) * trade::price(world, a) >= trouble
}

/// What people make for others, what pays best first.
pub(crate) fn by_worth(world: &World, cell: usize) -> Vec<Artifact> {
    let mut all = Artifact::ALL.to_vec();
    if on(world) {
        let rates = rates(world, cell);
        // For the trouble it takes, and what it costs.
        let gain = |a: Artifact| (rates[thing(a)] * trade::price(world, a) - a.food_cost(world)) / a.work_cost(world).max(1.0);
        all.sort_by(|&x, &y| gain(y).total_cmp(&gain(x)));
    }
    all
}

/// How many more or fewer would learn a craft than otherwise, for what its wares go for among
/// a people: the dearest of them counts.
pub(crate) fn drawn_to(world: &World, members: &[SimId], t: Tech) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let camps: BTreeSet<usize> = members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.camp != camp::NO_CAMP).map(|s| s.camp).collect();
    if camps.is_empty() {
        return 1.0;
    }
    let mut best: Option<f32> = None;
    for a in Artifact::ALL.into_iter().filter(|&a| cloth::craft(world, a) == t) {
        let here = camps.iter().map(|&c| rate(world, c, thing(a))).sum::<f32>() / camps.len() as f32;
        best = Some(best.map_or(here, |b| b.max(here)));
    }
    best.unwrap_or(1.0).clamp(FEWER, MORE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// A people of six who camp on parcel 0, where there is a market.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 6, trade: true, real_prices: true, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        let people = w.tribes[0].members.clone();
        for &id in &people {
            w.sim_mut(id).camp = 0;
        }
        w.market_of.insert(0, 0);
        (w, people)
    }

    fn only(k: usize) -> [bool; WARES] {
        std::array::from_fn(|i| i == k)
    }

    const NOTHING: [bool; WARES] = [false; WARES];

    #[test]
    fn what_many_want_gets_dearer_and_what_lies_unsold_cheaper() {
        let (mut w, _) = world();
        assert!(on(&w));
        // Salt is to be had somewhere else, and nobody here has any; there is more beer than anyone wants.
        let camps = [(0, only(BEER), only(ore(Deposit::Salt))), (5, only(ore(Deposit::Salt)), NOTHING)];
        let mut last = rates(&w, 0);
        for _ in 0..8 {
            move_prices(&mut w, &camps);
            let now = rates(&w, 0);
            assert!(now[ore(Deposit::Salt)] > last[ore(Deposit::Salt)] && now[BEER] < last[BEER]);
            last = now;
        }
        for _ in 0..200 {
            move_prices(&mut w, &camps);
        }
        assert!(rate(&w, 0, ore(Deposit::Salt)) == MOST && rate(&w, 0, BEER) == LEAST);
        // Where nobody has anything to sell or to ask for, it forgets.
        for _ in 0..200 {
            move_prices(&mut w, &[(0, NOTHING, NOTHING)]);
        }
        assert!((rate(&w, 0, ore(Deposit::Salt)) - 1.0).abs() < 0.1 && (rate(&w, 0, BEER) - 1.0).abs() < 0.1);
    }

    #[test]
    fn nobody_puts_a_price_on_what_was_never_brought_to_market() {
        let (mut w, _) = world();
        for _ in 0..50 {
            move_prices(&mut w, &[(0, NOTHING, only(thing(Artifact::Chariot)))]);
        }
        assert_eq!(rate(&w, 0, thing(Artifact::Chariot)), 1.0);
    }

    #[test]
    fn the_well_off_and_the_vain_pay_more_than_others() {
        let (mut w, people) = world();
        let id = people[0];
        let most = |w: &World, means: f32| (10..50).map(|x| x as f32 / 10.0).filter(|&r| would_buy(w, id, means, r)).fold(0.0, f32::max);
        w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
        let (poor, rich) = (most(&w, 0.0), most(&w, 100.0));
        w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
        assert!(poor == 1.0 && rich > 2.0 && most(&w, 0.0) > poor && most(&w, 100.0) > rich);
    }

    #[test]
    fn a_price_rests_where_buyers_or_sellers_leave_off_and_nowhere_else() {
        // Someone wants salt that is never brought here, and someone else tries to sell beer nobody drinks.
        let rests = |means: f32| {
            let (mut w, people) = world();
            (w.cfg.free_prices, w.cfg.guilds) = (true, true);
            let (salt, ambition) = (ore(Deposit::Salt), 50.0);
            for &id in &people[..2] {
                w.sim_mut(id).traits.set(Trait::Ambition, ambition);
                (w.sim_mut(id).store, w.sim_mut(id).starvation) = (3.0, 0.0);
            }
            let mut last = (0.0, 0.0);
            for _ in 0..400 {
                let wants = would_buy(&w, people[0], means, rate(&w, 0, salt));
                let sells = would_sell(&w, people[1], BEER, rate(&w, 0, BEER));
                let camps = [(0, if sells { only(BEER) } else { NOTHING }, if wants { only(salt) } else { NOTHING }), (5, only(salt), NOTHING)];
                move_prices(&mut w, &camps);
                last = (rate(&w, 0, salt), rate(&w, 0, BEER));
            }
            (last, gives(&w, people[0], means))
        };
        let ((poor, beer), most) = rests(2.0);
        assert!((poor / most - 1.0).abs() < 2.0 * MOVES, "{poor} {most}");
        assert!((beer / TO_DRINK - 1.0).abs() < 2.0 * MOVES, "{beer}");
        // A rich one drives it far above where it used to stop.
        let ((rich, _), most) = rests(1000.0);
        assert!(rich > 1.5 * MOST && (rich / most - 1.0).abs() < 2.0 * MOVES, "{rich} {most}");
    }

    #[test]
    fn nobody_makes_what_does_not_pay_and_dear_wares_draw_people_to_a_craft() {
        let (mut w, people) = world();
        let a = Artifact::Bow;
        assert!(pays(&w, 0, a, 1.0, 1.0) && !pays(&w, 0, a, LEAST, 1.0));
        let craft = cloth::craft(&w, a);
        assert_eq!(drawn_to(&w, &people, craft), 1.0);
        let mut now = [1.0; WARES];
        for b in Artifact::ALL.into_iter().filter(|&b| cloth::craft(&w, b) == craft) {
            now[thing(b)] = 2.0;
        }
        w.rates.insert(0, now);
        assert_eq!(drawn_to(&w, &people, craft), 2.0);
        assert_eq!(by_worth(&w, 0)[0].tech(), a.tech(), "what pays best comes first");
        // A craft nobody sells anything of goes on as it was.
        assert_eq!(drawn_to(&w, &people, Tech::Writing), 1.0);
        w.cfg.real_prices = false;
        assert_eq!(drawn_to(&w, &people, craft), 1.0);
        assert_eq!(by_worth(&w, 0), Artifact::ALL);
    }
}
