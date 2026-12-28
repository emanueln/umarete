//! What is the ruler's own, and what is the seat's.
//!
//! What a ruler has in store, and the coin that came to them as one, they hold for whoever sits there. It
//! stays behind when they die or lose the seat, and waits for the next to take it. What they brought
//! with them, and what they put by, is their own, and goes to their own kin.
//!
//! **Putting by.** Few rulers leave it at that. Of what the seat has more of than its people
//! need, the less generous among them move some to their own granary, purse and folds each
//! month, and to whoever has least of their house. The hungry mind that most.
//!
//! **Losing it.** Whoever is thrown out by a stranger is made to give up part of what they
//! have, and so is their house. If they were killed over it, only the house is. Someone who dies in
//! the seat any other way, hands it on or has kin after them keeps it all.
//!
//! **Food at the hearth.** Where every household keeps its own food, the seat's is under the common roof
//! (see `granary`) and goes with the key. Only coin waits in an empty seat. After the camp has eaten,
//! a ruler may put by some of what is left under the key.
//!
//! **An empty seat.** What it has waits a year for somebody to sit there, and then people share it out.
//! They do so at once when they give up having a ruler, or move in with others. Conquerors take it.
//!
//! `--no-privy` turns it off. It draws nothing of its own, though recorded granary skims are checked
//! against `World::vice_rng` in `court::month`.

use crate::banking::{self, Holder};
use crate::camp;
use crate::farm;
use crate::food;
use crate::genes::Trait;
use crate::granary;
use crate::herds;
use crate::household;
use crate::manors;
use crate::marriage;
use crate::nobility;
use crate::sim::{DeathCause, Sim, SimId};
use crate::social;
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;

/// Months of food for their followers that rulers leave alone, and the share of the rest that one
/// neither open-handed nor grasping puts by each month.
const KEEPS: f32 = 6.0;
const PUTS_BY: f32 = 0.02;
/// Months of food for a household that are worth having in the granary.
const GRANARY: f32 = 24.0;
/// Beasts are bought at so many times their meat, off whoever has so many times what a herd starts with,
/// until the household has so much meat on the hoof.
const PRICE: f32 = 1.5;
const TO_SPARE: f32 = 2.0;
const FOLDS: f32 = 120.0;
/// The most it sours people in a month, how much a ruler has to put by for each grown person for half of
/// that, in months of food, and how much more the hungry mind.
const SOURS: f32 = 0.006;
const MINDED: f32 = 0.1;
const HUNGRY: f32 = 5.0;
/// Most of what they have that is taken from a ruler who is thrown out, and next to that from their house.
const SEIZED: f32 = 0.6;
const HOUSE: f32 = 0.5;
/// Months the seat's wealth waits for somebody to sit there before people share it out.
const WAITS: u32 = 12;

/// What an empty seat has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vault {
    pub food: f32,
    pub coin: f32,
    pub since: u32,
    /// Who sat there last.
    pub by: SimId,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times it passed to somebody else, with how much food and coin.
    pub passed: u32,
    pub food: f64,
    pub coin: f64,
    /// Put by, in food, in coin and in beasts, by their meat.
    pub by_food: f64,
    pub by_coin: f64,
    pub beasts: f64,
    /// Rulers thrown out who had to give something up, and how much.
    pub seizures: u32,
    pub seized_food: f64,
    pub seized_coin: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.privy && world.cfg.hierarchy
}

/// What waits in a people's empty seat.
pub(crate) fn waiting(world: &World, tribe: u32) -> Vault {
    world.vaults.get(&tribe).copied().unwrap_or_default()
}

/// A reign ends in the active tribe: `chief` leaves what is the seat's behind.
pub(crate) fn leaves(world: &mut World, chief: SimId) {
    if on(world) {
        let (tribe, members) = (world.tribe.id, world.tribe.members.clone());
        leaves_to(world, tribe, &members, chief);
    }
}

/// The same for any people, whosever month it is.
pub(crate) fn leaves_to(world: &mut World, tribe: u32, members: &[SimId], chief: SimId) {
    if !on(world) {
        return;
    }
    // Someone who lives still has their own people to feed.
    let feeds = world.sim(chief).alive && world.sim(chief).patron.is_none();
    let theirs = if feeds { members.iter().filter(|&&m| camp::leader_anytime(world, m) == chief).count() as f32 / members.len().max(1) as f32 } else { 0.0 };
    let s = world.sim(chief);
    let own = world.purses.get(&chief).copied().unwrap_or(s.coin).clamp(0.0, s.coin.max(0.0));
    let (food, coin) = (if world.cfg.household_stores { 0.0 } else { s.store.max(0.0) * (1.0 - theirs.min(1.0)) }, s.coin.max(0.0) - own);
    world.purses.remove(&chief);
    banking::move_marks(world, Holder::Person(chief), Holder::Seat(tribe), coin, None);
    let s = world.sim_mut(chief);
    (s.store, s.coin) = (s.store - food, s.coin - coin);
    let since = world.month;
    let vault = world.vaults.entry(tribe).or_default();
    (vault.food, vault.coin, vault.since, vault.by) = (vault.food + food, vault.coin + coin, since, chief);
}

/// Someone takes the seat, and what goes with it.
pub(crate) fn seated(world: &mut World, id: SimId) {
    if !on(world) {
        return;
    }
    let (was, food) = if world.cfg.household_stores { granary::take_key(world, id) } else { (None, 0.0) };
    // Whoever just took another people's seat has that in hand already, and it isn't theirs (see `fell`).
    let own = world.sim(id).coin.max(0.0);
    world.purses.entry(id).or_insert(own);
    let Some(vault) = world.vaults.remove(&world.tribe.id) else { return };
    household::put(world, id, vault.food);
    banking::move_marks(world, Holder::Seat(world.tribe.id), Holder::Person(id), vault.coin, Some(1.0));
    world.sim_mut(id).coin += vault.coin;
    if vault.by == id {
        return;
    }
    let handed = if was == Some(vault.by)
        || was.is_some_and(|w| w != id) && granary::site(world, vault.by) == granary::site(world, id)
    {
        food
    } else {
        0.0
    };
    passed(world, vault.food + handed, vault.coin);
    let last = world.sim(vault.by);
    let thrown_out = last.alive || last.death == Some(DeathCause::Challenge) || crate::civil::on(world) && last.death == Some(DeathCause::Punishment);
    let same_house = last.noble_house.is_some() && last.noble_house == world.sim(id).noble_house;
    if thrown_out && !same_house && !world.tribe.state.chosen && !social::close_kin(last, world.sim(id)) {
        seize(world, id, vault.by);
    }
}

fn passed(world: &mut World, food: f32, coin: f32) {
    let t = &mut world.stats.privy;
    (t.passed, t.food, t.coin) = (t.passed + 1, t.food + food as f64, t.coin + coin as f64);
}

/// The new ruler has the last one, and their house, give up some of what they have.
fn seize(world: &mut World, to: SimId, from: SimId) {
    let c = world.sim(to);
    let share = SEIZED * (0.5 + 0.5 * c.t(Trait::Ambition) / 100.0) * (1.25 - 0.5 * c.t(Trait::Generosity) / 100.0);
    let house = world.sim(from).noble_house;
    let of: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| m != to && world.sim(m).alive && (m == from || house.is_some() && world.sim(m).noble_house == house)).collect();
    let (mut food, mut coin) = (0.0, 0.0);
    for id in of {
        let share = (if id == from { share } else { HOUSE * share }).min(1.0);
        let s = world.sim_mut(id);
        let (f, c) = (share * s.grain.max(0.0), share * s.coin.max(0.0));
        (s.grain, s.coin) = (s.grain - f, s.coin - c);
        banking::move_marks(world, Holder::Person(id), Holder::Person(to), c, Some(share));
        crate::demesne::seized(world, id, to, share);
        (food, coin) = (food + f, coin + c);
    }
    if food + coin <= 0.0 {
        return;
    }
    household::put(world, to, food);
    world.sim_mut(to).coin += coin;
    let t = &mut world.stats.privy;
    (t.seizures, t.seized_food, t.seized_coin) = (t.seizures + 1, t.seized_food + food as f64, t.seized_coin + coin as f64);
    let tribe = world.tribe.id;
    let pieces = world.coins(coin);
    let what = if pieces >= 1.0 { format!("{food:.0} food and {pieces:.0} coins") } else { format!("{food:.0} food") };
    if food + coin >= 10.0 {
        let whom = if world.sim(from).alive {
            format!("{}, who ruled the {} before, and from their kin", person(from), people(tribe))
        } else {
            format!("the house of {}, who had ruled the {}", person(from), people(tribe))
        };
        let text = format!("{} had {what} taken from {whom}", person(to));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

/// A people is no more: `victor` has what its seat had. Should they rule before the month is out, as bandits
/// do who seize a village, its coin is the seat's still.
pub(crate) fn fell(world: &mut World, tribe: u32, victor: SimId, granary: f32) {
    if let Some(vault) = world.vaults.remove(&tribe) {
        if world.cfg.household_stores {
            passed(world, granary, vault.coin);
        }
        let own = world.sim(victor).coin.max(0.0);
        world.purses.entry(victor).or_insert(own);
        household::put(world, victor, vault.food);
        banking::move_marks(world, Holder::Seat(tribe), Holder::Person(victor), vault.coin, Some(1.0));
        world.sim_mut(victor).coin += vault.coin;
    }
}

/// Those of a people who mind their own household share what its empty seat has.
pub(crate) fn share_out(world: &mut World, tribe: u32, members: &[SimId]) {
    if !world.vaults.contains_key(&tribe) {
        return;
    }
    let fit = |s: &Sim| s.alive && s.is_adult() && s.bond.is_none();
    let mut heads: Vec<SimId> = if world.cfg.household_stores {
        members.iter().copied().filter(|&m| fit(world.sim(m))).collect()
    } else {
        members.iter().copied().filter(|&m| fit(world.sim(m)) && world.sim(m).patron.is_none()).collect()
    };
    if heads.is_empty() {
        heads = members.iter().copied().filter(|&m| fit(world.sim(m))).collect();
    }
    if heads.is_empty() {
        return;
    }
    let v = world.vaults.remove(&tribe).unwrap_or_default();
    let n = heads.len() as f32;
    let mut marks = banking::take(world, Holder::Seat(tribe), v.coin, Some(1.0));
    for (i, h) in heads.into_iter().enumerate() {
        banking::put(world, Holder::Person(h), marks.share(1.0 / (n - i as f32)));
        household::put(world, h, v.food / n);
        world.sim_mut(h).coin += v.coin / n;
    }
}

/// Once a month: rulers put some by, and what no one came for is shared out.
pub(crate) fn upkeep(world: &mut World) {
    if !on(world) {
        return;
    }
    // Whoever rules no more has only what is their own.
    let mut purses = std::mem::take(&mut world.purses);
    purses.retain(|&id, _| world.tribes.iter().any(|t| t.chief == Some(id)));
    world.purses = purses;
    for t in 0..world.tribes.len() {
        if let Some(chief) = world.tribes[t].chief.filter(|&c| world.sim(c).alive) {
            put_by(world, t, chief);
        }
    }
    for tribe in world.vaults.keys().copied().collect::<Vec<_>>() {
        let Some(t) = world.tribe_index(tribe) else {
            // Nobody is left to sit there. Whoever did last has it, if they live.
            let v = world.vaults.remove(&tribe).unwrap_or_default();
            if world.sim(v.by).alive {
                household::put(world, v.by, v.food);
                banking::move_marks(world, Holder::Seat(tribe), Holder::Person(v.by), v.coin, Some(1.0));
                world.sim_mut(v.by).coin += v.coin;
            } else {
                banking::remove(world, Holder::Seat(tribe), v.coin, Some(1.0));
                world.stats.guilds.coin_buried += v.coin;
            }
            continue;
        };
        if world.month >= world.vaults[&tribe].since + WAITS {
            let members = world.tribes[t].members.clone();
            share_out(world, tribe, &members);
            continue;
        }
        // It spoils like anybody's.
        let adults: Vec<&Sim> = world.tribe_population(&world.tribes[t]).filter(|s| s.is_adult()).collect();
        let keeps = 1.0 - food::spoilage(world, &adults, world.tribes[t].salted);
        if let Some(v) = world.vaults.get_mut(&tribe) {
            v.food *= keeps;
        }
    }
}

/// A ruler moves some of what the seat has to their own household and house.
fn put_by(world: &mut World, t: usize, chief: SimId) {
    if crate::living::is(world, chief) { return; }
    let s = world.sim(chief);
    let greed = (1.5 - s.t(Trait::Generosity) / 100.0 - 0.5 * s.t(Trait::Loyalty) / 100.0).clamp(0.0, 1.5);
    let (coin, seed) = (s.coin.max(0.0), s.seed);
    let own = world.purses.get(&chief).copied().unwrap_or(coin).min(coin);
    // The camp has eaten already. Its bins hold at most another month or two.
    let cell = granary::site(world, chief);
    let over = if world.cfg.household_stores {
        world.tribes[t].granaries.get(&cell).filter(|g| g.keeper == chief).map_or(0.0, |g| g.food)
    } else {
        (s.store - KEEPS * writing::need_of_all(world, chief)).max(0.0)
    };
    let (food, purse) = (PUTS_BY * greed * over, PUTS_BY * greed * (coin - own));
    // Coin goes half to them, half to theirs, and food to where there is room for it.
    let poorest = poorest(world, t, chief);
    let given = if poorest.is_some() { 0.5 * purse } else { 0.0 };
    world.purses.insert(chief, own + purse - given);
    let mut spent = 0.0;
    for to in std::iter::once(chief).chain(poorest) {
        let half = if poorest.is_some() { 0.5 * food } else { food };
        let grain = half.min((GRANARY * food::need(world, to).max(1.0) - world.sim(to).grain).max(0.0));
        farm::add_grain(world.sim_mut(to), grain, seed);
        // Nobody lives off others by what they give themselves.
        if grain > 0.0 && to != chief {
            manors::paid(world, to, grain);
        }
        world.stats.privy.by_food += grain as f64;
        spent += grain + buy_beasts(world, t, to, half - grain, seed);
    }
    if let Some(p) = poorest {
        banking::move_marks(world, Holder::Person(chief), Holder::Person(p), given, None);
        world.sim_mut(p).coin += given;
    }
    world.sim_mut(chief).coin -= given;
    if !world.cfg.household_stores {
        world.sim_mut(chief).store -= spent;
    } else if spent > 0.0 {
        world.tribes[t].granaries.get_mut(&cell).expect("the chief holds the key").take(spent);
        if crate::court::on(world) && world.tribes[t].outcast.is_none() {
            crate::court::record(world, chief, chief, spent);
        }
    }
    world.stats.privy.by_coin += purse as f64;
    if spent + purse <= 0.0 {
        return;
    }
    mind(world, chief, spent + purse, world.tribes[t].members.clone());
}

/// People mind what goes missing, and mind it again when they learn how much it was.
pub(crate) fn mind(world: &mut World, chief: SimId, amount: f32, members: Vec<SimId>) {
    let house = world.sim(chief).noble_house;
    let grown = members.iter().filter(|&&id| world.sim(id).is_adult()).count().max(1);
    let each = amount / grown as f32;
    let sours = SOURS * each / (each + MINDED);
    for id in members {
        let s = world.sim(id);
        if id == chief || !s.alive || !s.is_adult() || house.is_some() && s.noble_house == house || social::close_kin(s, world.sim(chief)) {
            continue;
        }
        let minds = sours * (1.0 + HUNGRY * s.starvation.clamp(0.0, 1.0)) * (1.25 - 0.5 * s.t(Trait::Loyalty) / 100.0);
        world.sim_mut(id).grievance += minds;
    }
}

/// The grown child, or other grown member of a ruler's house among their people, who has least.
fn poorest(world: &World, t: usize, chief: SimId) -> Option<SimId> {
    let c = world.sim(chief);
    let fit = |id: SimId| {
        let s = world.sim(id);
        id != chief && s.alive && s.is_adult() && !s.is_bound(world.month) && !marriage::married(s, chief) && (nobility::noble(world, id) && s.noble_house == c.noble_house || c.children.contains(&id))
    };
    let has = |id: SimId| world.sim(id).grain + world.sim(id).coin;
    world.tribes[t].members.iter().copied().filter(|&id| fit(id)).min_by(|&a, &b| has(a).total_cmp(&has(b)).then(a.cmp(&b)))
}

/// Buys beasts for somebody's household off whoever has most of them. Returns what it cost.
fn buy_beasts(world: &mut World, t: usize, to: SimId, food: f32, seed: f32) -> f32 {
    let keeper = herds::keeper(world, to).unwrap_or(to);
    if food <= 0.0 || !world.cfg.husbandry || herds::meat(&world.sim(keeper).herd) >= FOLDS {
        return 0.0;
    }
    let spare = |id: SimId, k: usize| world.sim(id).herd[k] - TO_SPARE * herds::to_start(k);
    let mut best: Option<(f32, SimId, usize)> = None;
    for &id in &world.tribes[t].members {
        let s = world.sim(id);
        if !s.alive || id == keeper || world.tribes[t].chief == Some(id) || marriage::married(s, to) || s.noble_house.is_some() && s.noble_house == world.sim(to).noble_house {
            continue;
        }
        for k in 0..herds::HORSES {
            let n = spare(id, k);
            if n >= 1.0 && best.is_none_or(|b| n > b.0) {
                best = Some((n, id, k));
            }
        }
    }
    let Some((spare, from, k)) = best else { return 0.0 };
    let each = PRICE * herds::meat(&std::array::from_fn(|i| if i == k { 1.0 } else { 0.0 }));
    // Beasts are bought whole.
    let n = (food / each).min(spare).floor();
    if n < 1.0 {
        return 0.0;
    }
    let cost = n * each;
    let meat = herds::drive_off(world, from, k, n, Some(keeper));
    farm::add_grain(world.sim_mut(from), cost, seed);
    world.stats.privy.beasts += meat as f64;
    cost
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.privy;
    format!(
        "The seat's wealth: it passed to another ruler {} times, with {:.0} food and {:.0} coins; rulers put by {:.0} food, {:.0} coins and beasts with {:.0} food on them for their own; {} who were thrown out had to give up {:.0} food and {:.0} coins",
        t.passed, t.food, world.coins(t.coin), t.by_food, world.coins(t.by_coin), t.beasts, t.seizures, t.seized_food, world.coins(t.seized_coin)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics;
    use crate::world::Config;

    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { privy: true, hierarchy: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        let m: Vec<SimId> = w.tribe.members.iter().copied().filter(|&i| w.sim(i).is_adult()).collect();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.coin, s.patron, s.noble_house) = (0.0, 0.0, 0.0, None, None);
        }
        (w, m)
    }

    /// Someone who isn't kin to `of`.
    fn stranger(w: &World, m: &[SimId], of: SimId) -> SimId {
        m.iter().copied().find(|&x| x != of && !social::close_kin(w.sim(x), w.sim(of))).unwrap()
    }

    /// All the food and coin there is, in empty seats too.
    fn all(w: &World) -> (f32, f32) {
        let food = w.sims.iter().filter(|s| s.alive).map(|s| s.store + s.grain).sum::<f32>() + w.vaults.values().map(|v| v.food).sum::<f32>();
        (food, w.sims.iter().map(|s| s.coin).sum::<f32>() + w.vaults.values().map(|v| v.coin).sum::<f32>() + w.stats.guilds.coin_buried)
    }

    fn same(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.01
    }

    #[test]
    fn whoever_is_played_does_not_pocket_what_belongs_to_the_seat() {
        let (mut w, m) = world();
        politics::install_chief(&mut w, m[0]);
        w.sim_mut(m[0]).store = 10000.0;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 10.0);
        crate::living::play_here(&mut w, m[0]);
        w.activate(0);
        put_by(&mut w, 0, m[0]);
        assert_eq!(w.sim(m[0]).store, 10000.0);
    }

    #[test]
    fn what_is_the_seats_stays_with_it() {
        let (mut w, m) = world();
        let next = stranger(&w, &m, m[0]);
        w.sim_mut(m[0]).coin = 10.0;
        politics::install_chief(&mut w, m[0]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (300.0, 60.0);
        w.sim_mut(m[0]).alive = false;
        politics::end_reign(&mut w);
        assert_eq!((w.sim(m[0]).store, w.sim(m[0]).coin), (0.0, 10.0));
        politics::install_chief(&mut w, next);
        assert_eq!((w.sim(next).store, w.sim(next).coin, w.purses[&next]), (300.0, 50.0, 0.0));
        assert!(w.vaults.is_empty() && w.stats.privy.seizures == 0, "nobody was thrown out");
    }

    #[test]
    fn only_the_thrown_out_lose_some_of_their_own() {
        let lost = |chosen: bool, killed: bool| {
            let (mut w, m) = world();
            let next = stranger(&w, &m, m[0]);
            let kin = m.iter().copied().find(|&x| x != m[0] && x != next).unwrap();
            for id in [m[0], kin] {
                w.sim_mut(id).noble_house = Some(0);
                (w.sim_mut(id).coin, w.sim_mut(id).grain) = (40.0, 100.0);
            }
            politics::install_chief(&mut w, m[0]);
            let before = all(&w);
            politics::end_reign(&mut w);
            if killed {
                (w.sim_mut(m[0]).alive, w.sim_mut(m[0]).death) = (false, Some(DeathCause::Challenge));
            }
            w.tribe.state.chosen = chosen;
            politics::install_chief(&mut w, next);
            assert!(killed || same(before, all(&w)));
            assert_eq!(w.purses[&next], 0.0, "it is the seat's");
            [m[0], kin].map(|x| 40.0 - w.sim(x).coin)
        };
        let [own, kin] = lost(false, false);
        assert!(own > 5.0 && own < 40.0 && (kin - HOUSE * own).abs() < 1e-3);
        assert_eq!(lost(true, false), [0.0, 0.0], "handed on");
        assert_eq!(lost(false, true), [0.0, kin], "their house pays for one who was killed");
    }

    #[test]
    fn the_house_of_a_ruler_put_to_death_pays_too() {
        let lost = |civil_war: bool| {
            let (mut w, m) = world();
            w.cfg.civil_war = civil_war;
            let next = stranger(&w, &m, m[0]);
            let kin = m.iter().copied().find(|&x| x != m[0] && x != next).unwrap();
            politics::install_chief(&mut w, m[0]);
            for id in [m[0], kin] {
                w.sim_mut(id).noble_house = Some(0);
                (w.sim_mut(id).coin, w.sim_mut(id).grain) = (40.0, 100.0);
            }
            w.kill_by(m[0], DeathCause::Punishment, Some(next), None);
            politics::end_reign(&mut w);
            politics::install_chief(&mut w, next);
            40.0 - w.sim(kin).coin
        };
        assert!(lost(true) > 1.0);
        assert_eq!(lost(false), 0.0, "as it was without civil wars");
    }

    #[test]
    fn a_living_ruler_keeps_what_feeds_their_own_people() {
        let (mut w, m) = world();
        politics::install_chief(&mut w, m[0]);
        w.sim_mut(m[0]).store = 100.0;
        for x in w.tribe.members.clone() {
            w.sim_mut(x).patron = None;
        }
        let half = w.tribe.members.len() / 2;
        for x in w.tribe.members.iter().copied().filter(|&x| x != m[0]).take(half).collect::<Vec<_>>() {
            w.sim_mut(x).patron = Some(m[0]);
        }
        let part = (half + 1) as f32 / w.tribe.members.len() as f32;
        politics::end_reign(&mut w);
        assert!((w.sim(m[0]).store - 100.0 * part).abs() < 1e-2 && (w.vaults[&w.tribe.id].food - 100.0 * (1.0 - part)).abs() < 1e-2);
    }

    #[test]
    fn one_ruler_after_another_leaves_the_seat_as_it_was() {
        let (mut w, m) = world();
        let next = stranger(&w, &m, m[0]);
        politics::install_chief(&mut w, m[0]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (50.0, 20.0);
        let before = all(&w);
        politics::install_chief(&mut w, next);
        assert!(w.sim(m[0]).coin == 0.0 && w.sim(next).coin == 20.0 && !w.purses.contains_key(&m[0]));
        assert!(same(before, all(&w)));
    }

    #[test]
    fn an_empty_seat_waits_a_year() {
        let (mut w, m) = world();
        politics::install_chief(&mut w, m[0]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (1000.0, 100.0);
        w.sim_mut(m[0]).alive = false;
        politics::end_reign(&mut w);
        w.activate(0);
        w.cfg.spoilage = 0.0;
        for month in 0..WAITS {
            w.month = month;
            upkeep(&mut w);
            assert_eq!(w.vaults.values().next().map(|v| (v.food, v.coin)), Some((1000.0, 100.0)));
        }
        let before = all(&w);
        w.month = WAITS;
        upkeep(&mut w);
        assert!(w.vaults.is_empty() && same(before, all(&w)));
        let heads: Vec<f32> = m.iter().copied().filter(|&x| x != m[0]).map(|x| w.sim(x).coin).collect();
        assert!(heads.iter().filter(|&&c| c > 0.0).count() > 1 && w.sim(m[0]).coin == 0.0);
    }

    #[test]
    fn what_waits_spoils() {
        let (mut w, m) = world();
        politics::install_chief(&mut w, m[0]);
        w.sim_mut(m[0]).store = 1000.0;
        w.sim_mut(m[0]).alive = false;
        politics::end_reign(&mut w);
        w.activate(0);
        w.cfg.spoilage = 0.05;
        upkeep(&mut w);
        let left = w.vaults.values().next().unwrap().food;
        assert!((900.0..1000.0).contains(&left), "{left}");
    }

    #[test]
    fn the_last_ruler_of_a_people_that_is_gone_has_it_or_nobody() {
        for alive in [true, false] {
            let (mut w, m) = world();
            w.activate(0);
            w.vaults.insert(999, Vault { food: 30.0, coin: 7.0, since: 0, by: m[0] });
            w.sim_mut(m[0]).alive = alive;
            let coin = all(&w).1;
            upkeep(&mut w);
            assert!(w.vaults.is_empty() && (all(&w).1 - coin).abs() < 1e-3);
            assert_eq!((w.sim(m[0]).coin, w.stats.guilds.coin_buried), if alive { (7.0, 0.0) } else { (0.0, 7.0) });
        }
    }

    /// Two peoples between months, with a ruler each who has the seat's 200 food and 30 coins and 5 of their own.
    fn two() -> (World, SimId, SimId) {
        let cfg = Config { privy: true, hierarchy: true, farming: true, farming_tribes: 2, founding_tribes: 2, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        let rulers = [0, 1].map(|t| {
            w.activate(t);
            let chief = w.tribe.members.iter().copied().find(|&i| w.sim(i).is_adult()).unwrap();
            w.sim_mut(chief).coin = 5.0;
            politics::install_chief(&mut w, chief);
            (w.sim_mut(chief).store, w.sim_mut(chief).coin) = (200.0, 35.0);
            w.activate(t);
            chief
        });
        (w, rulers[0], rulers[1])
    }

    #[test]
    fn conquerors_have_what_the_seat_had() {
        let (mut w, a, b) = two();
        crate::intertribal::absorb(&mut w, 0, 1, a, &[a], &[1.0; crate::culture::COUNT]);
        assert!(w.vaults.is_empty() && !w.purses.contains_key(&b));
        assert!(w.sim(b).coin <= 5.0 && w.sim(a).coin >= 65.0 && w.sim(a).store > 200.0);
        assert_eq!(w.purses[&a], 5.0, "it is the seat's there too");
    }

    #[test]
    fn those_who_move_in_with_others_take_their_own_along() {
        let (mut w, a, b) = two();
        w.vaults.insert(w.tribes[1].id, Vault { food: 60.0, coin: 12.0, since: 0, by: b });
        for id in w.tribes[1].members.clone() {
            w.sim_mut(id).patron = None;
        }
        let (n, had) = (w.tribes[1].members.len() as f32, w.sims.clone());
        let heads: Vec<SimId> = w.tribes[1].members.iter().copied().filter(|&m| w.sim(m).is_adult()).collect();
        let before = all(&w);
        crate::intertribal::move_in(&mut w, 1, 0, a);
        assert!(w.vaults.is_empty() && same(before, all(&w)) && w.sim(a).coin == 35.0);
        assert!(!w.purses.contains_key(&b) && w.purses[&a] == 5.0, "they rule no more");
        // They keep their 5 coins, and share the seat's 30 and the 12 that waited with everybody.
        let coin = 42.0 / heads.len() as f32;
        for &h in &heads {
            let own = if h == b { 5.0 } else { had[h as usize].coin };
            assert!((w.sim(h).coin - own - coin).abs() < 1e-3);
        }
        // Food goes on to whoever took them in. Before that, they had what feeds themselves and as much as anybody of the rest.
        let (mut w, _, b) = two();
        let (tribe, members) = (w.tribes[1].id, w.tribes[1].members.clone());
        for &id in &members {
            w.sim_mut(id).patron = None;
        }
        leaves_to(&mut w, tribe, &members, b);
        assert!((w.sim(b).store - 200.0 / n).abs() < 1e-2 && (w.vaults[&tribe].food - 200.0 * (1.0 - 1.0 / n)).abs() < 1e-2);
        share_out(&mut w, tribe, &members);
        assert!((w.sim(b).store - 200.0 / n - 200.0 * (1.0 - 1.0 / n) / heads.len() as f32).abs() < 1e-2);
    }

    #[test]
    fn people_mind_much_put_by_more_than_a_little() {
        let minds = |store: f32| {
            let (mut w, m) = world();
            politics::install_chief(&mut w, m[0]);
            w.sim_mut(m[0]).store = store;
            w.sim_mut(m[0]).traits.set(Trait::Generosity, 10.0);
            for &id in &m {
                w.sim_mut(id).grievance = 0.0;
            }
            w.activate(0);
            // What feeds everybody is left alone, so this is what is over.
            w.sim_mut(m[0]).store += KEEPS * writing::need_of_all(&w, m[0]);
            put_by(&mut w, 0, m[0]);
            m.iter().map(|&i| w.sim(i).grievance).fold(0.0, f32::max)
        };
        let (none, little, more, much) = (minds(0.0), minds(5.0), minds(10.0), minds(10_000.0));
        assert_eq!(none, 0.0);
        assert!(little > 0.0 && (1.7..2.0).contains(&(more / little)), "nearly twice for twice as little: {little} {more}");
        assert!(much > 10.0 * little && much < 2.0 * SOURS * (1.0 + HUNGRY), "{much}");
    }

    #[test]
    fn rulers_dont_live_off_what_they_give_themselves() {
        let (mut w, m) = world();
        (w.cfg.manors, w.cfg.gentry) = (true, true);
        let kin = stranger(&w, &m, m[0]);
        politics::install_chief(&mut w, m[0]);
        for &id in &m {
            w.sim_mut(id).children.clear();
        }
        w.sim_mut(m[0]).partner = None;
        w.sim_mut(m[0]).children = vec![kin];
        let since = w.month;
        w.activate(0);
        for _ in 0..12 {
            // Room in the granary, and plenty to put there.
            (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain, w.sim_mut(kin).grain) = (20_000.0, 0.0, 0.0);
            put_by(&mut w, 0, m[0]);
            assert!(w.sim(m[0]).grain > 0.0 && w.sim(kin).grain > 0.0);
        }
        assert!(!w.livings.contains_key(&m[0]) && w.livings[&kin].now.paid > manors::LIVING);
        w.activate(0);
        for (month, noble) in [(12 * 5 - 1, false), (12 * 5, true)] {
            w.month = since + month;
            assert_eq!(manors::could_found(&w, m[0]), noble);
        }
        // Or with a living that others bring in.
        w.month = since;
        w.livings.insert(m[0], manors::Living { last: manors::Year { paid: manors::LIVING, ..Default::default() }, ..Default::default() });
        assert!(manors::could_found(&w, m[0]));
    }

    #[test]
    fn coin_goes_from_the_seat_to_the_purse_to_the_next_ruler() {
        for killed in [false, true] {
            let (mut w, m) = world();
            w.cfg.small_change = killed;
            let next = stranger(&w, &m, m[0]);
            let last = m.iter().copied().find(|&x| x != m[0] && x != next && !social::close_kin(w.sim(x), w.sim(next))).unwrap();
            for id in [m[0], m[1], next, last] {
                w.sim_mut(id).children.clear();
            }
            let kin = m.iter().copied().find(|x| ![m[0], next, last].contains(x)).unwrap();
            for id in [m[0], kin] {
                w.sim_mut(id).noble_house = Some(0);
            }
            (w.sim_mut(m[0]).coin, w.sim_mut(kin).coin) = (10.0, 40.0);
            politics::install_chief(&mut w, m[0]);
            // A hundred come in with the seat, and some of them are put by.
            w.sim_mut(m[0]).coin += 100.0;
            w.activate(0);
            let before = all(&w);
            put_by(&mut w, 0, m[0]);
            let own = w.purses[&m[0]];
            assert!(own > 10.0 && own < 15.0);
            let seat = w.sim(m[0]).coin - own;
            w.activate(0);
            // A stranger throws them out, and has the seat's coin and some of theirs.
            politics::end_reign(&mut w);
            assert!((w.vaults[&w.tribe.id].coin - seat).abs() < 1e-3 && (w.sim(m[0]).coin - own).abs() < 1e-3);
            if killed {
                (w.sim_mut(m[0]).alive, w.sim_mut(m[0]).death) = (false, Some(DeathCause::Challenge));
            }
            politics::install_chief(&mut w, next);
            let seized = w.stats.privy.seized_coin as f32;
            assert!(w.stats.privy.seizures == 1 && seized > 5.0 && (w.sim(next).coin - seat - seized).abs() < 1e-2);
            assert!(w.purses[&next] == 0.0 && ((w.sim(m[0]).coin - own).abs() < 1e-3) == killed);
            let text = &w.chronicle.iter().find(|e| e.text.contains(" coins taken from ")).expect("news").text;
            assert_eq!(text.contains("taken from the house of "), killed, "{text}");
            assert!(text.contains(&format!("{:.0} coins taken", if killed { seized * 100.0 } else { seized })), "{text}");
            // Those chosen after them have all of it, and take nothing.
            politics::end_reign(&mut w);
            w.tribe.state.chosen = true;
            politics::install_chief(&mut w, last);
            assert!((w.sim(last).coin - seat - seized).abs() < 1e-2 && w.sim(next).coin.abs() < 1e-3 && w.stats.privy.seizures == 1);
            w.activate(0);
            assert!((all(&w).1 - before.1).abs() < 0.01, "none was made or lost");
        }
    }

    #[test]
    fn coin_in_an_empty_seat_is_counted() {
        let (mut w, a, _) = two();
        (w.cfg.trade, w.cfg.camps, w.cfg.guilds) = (true, true, true);
        let before = crate::guilds::money(&w).0;
        w.activate(0);
        politics::end_reign(&mut w);
        w.activate(0);
        assert!(w.vaults.values().any(|v| v.coin == 30.0) && w.sim(a).coin == 5.0);
        assert!(before >= 70.0 && (crate::guilds::money(&w).0 - before).abs() < 1e-3);
    }

    #[test]
    fn rulers_put_some_by_and_people_mind() {
        let (mut w, m) = world();
        politics::install_chief(&mut w, m[0]);
        w.sim_mut(m[0]).store = 2000.0;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 10.0);
        w.sim_mut(m[0]).coin = 100.0;
        let sour = m.iter().map(|&i| w.sim(i).grievance).sum::<f32>();
        w.activate(0);
        let before = all(&w);
        upkeep(&mut w);
        assert!(w.sim(m[0]).store < 2000.0 && w.sim(m[0]).grain > 0.0 && w.purses[&m[0]] > 0.0);
        assert!(same(before, all(&w)) && w.sim(m[0]).grain <= 2000.0 * PUTS_BY * 1.5);
        assert!(m.iter().map(|&i| w.sim(i).grievance).sum::<f32>() > sour);
        // Nobody puts by what their people need to eat.
        w.sim_mut(m[0]).store = 1.0;
        let had = w.sim(m[0]).grain;
        put_by(&mut w, 0, m[0]);
        assert_eq!((w.sim(m[0]).store, w.sim(m[0]).grain), (1.0, had));
    }

    #[test]
    fn beasts_are_bought_whole_and_paid_for() {
        let (mut w, m) = world();
        w.cfg.husbandry = true;
        w.activate(0);
        let seller = stranger(&w, &m, m[0]);
        for &id in &m {
            w.sim_mut(id).herd = Default::default();
        }
        w.sim_mut(seller).herd[0] = 2.5 * TO_SPARE * herds::to_start(0);
        let had = w.sim(seller).herd[0];
        let each = PRICE * herds::meat(&[1.0, 0.0, 0.0]);
        assert_eq!(buy_beasts(&mut w, 0, m[0], 0.9 * each, 0.0), 0.0, "not enough for one");
        let paid = buy_beasts(&mut w, 0, m[0], 2.5 * each, 0.0);
        assert!((paid - 2.0 * each).abs() < 1e-3 && (w.sim(seller).grain - paid).abs() < 1e-3);
        assert_eq!((w.sim(m[0]).herd[0], w.sim(seller).herd[0]), (2.0, had - 2.0));
        buy_beasts(&mut w, 0, m[0], 1e6, 0.0);
        assert!(w.sim(seller).herd[0] >= TO_SPARE * herds::to_start(0), "they keep enough to go on with");
        w.tribes[0].chief = Some(seller);
        w.sim_mut(seller).herd[0] = 100.0;
        assert_eq!(buy_beasts(&mut w, 0, m[0], 1e6, 0.0), 0.0, "rulers don't sell to their own");
    }

    #[test]
    fn a_long_reign_makes_a_noble_and_heads_hold_on() {
        for privy in [false, true] {
            let (mut w, m) = world();
            (w.cfg.privy, w.cfg.manors, w.cfg.gentry) = (privy, true, true);
            w.tribe.chief = Some(m[0]);
            // Without it any office will do, from the first day.
            assert_eq!(manors::could_found(&w, m[0]), !privy);
            w.month = 12 * 5;
            assert!(manors::could_found(&w, m[0]) && !manors::could_found(&w, m[1]));
            let h = nobility::found(&mut w, m[1]) as usize;
            let (head, other) = (manors::sinks(&w, h, m[1]), manors::sinks(&w, h, m[2]));
            assert_eq!(head < other, privy);
            w.sim_mut(m[1]).grain = 100.0;
            assert_eq!(manors::sinks(&w, h, m[1]), if privy { 0.0 } else { other });
        }
    }

    #[test]
    fn without_it_the_next_ruler_gets_nothing() {
        let (mut w, m) = world();
        w.cfg.privy = false;
        politics::install_chief(&mut w, m[0]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (300.0, 60.0);
        politics::end_reign(&mut w);
        politics::install_chief(&mut w, m[1]);
        w.activate(0);
        upkeep(&mut w);
        assert!(w.sim(m[0]).store == 300.0 && w.sim(m[0]).coin == 60.0 && w.vaults.is_empty() && w.purses.is_empty());
    }

    /// Count each heap once, including those between tribes' months and in an empty seat.
    fn wealth(w: &World) -> (f64, f64) {
        let mut food = 0.0;
        let mut coin = f64::from(w.stats.guilds.coin_buried);
        for s in w.sims.iter() {
            food += f64::from(s.store) + f64::from(s.grain);
            coin += f64::from(s.coin);
        }
        for v in w.vaults.values() {
            food += f64::from(v.food);
            coin += f64::from(v.coin);
        }
        for tribe in w.tribes.iter().chain(std::iter::once(&*w.tribe)) {
            food += tribe.granaries.values().map(|g| f64::from(g.food)).sum::<f64>();
        }
        (food, coin)
    }

    #[test]
    fn a_chief_hands_on_the_key_and_the_seats_coin() {
        for thrown_out in [false, true] {
            let (mut w, m) = world();
            w.cfg.household_stores = true;
            let old = m[0];
            let next = stranger(&w, &m, old);
            w.sim_mut(old).coin = 8.0;
            w.sim_mut(old).store = 72.0;
            w.sim_mut(next).coin = 4.0;
            w.sim_mut(next).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(next).traits.set(Trait::Generosity, 0.0);
            politics::install_chief(&mut w, old);
            w.sim_mut(old).coin += 30.0;
            let cell = granary::site(&w, old);
            assert!(granary::open(&mut w, cell, &m, true, true));
            granary::deposit(&mut w, cell, old, 64.0);
            let before = wealth(&w);
            if !thrown_out {
                w.sim_mut(old).alive = false;
                politics::end_reign(&mut w);
                let v = waiting(&w, w.tribe.id);
                assert_eq!((v.food, v.coin), (0.0, 30.0));
                assert_eq!(wealth(&w), before);
            }
            politics::install_chief(&mut w, next);
            assert_eq!(granary::under_key(&w, next), 64.0);
            assert_eq!((w.sim(old).store, w.purses[&next]), (8.0, 4.0));
            assert_eq!((w.sim(old).coin, w.sim(next).coin), if thrown_out { (2.0, 40.0) } else { (8.0, 34.0) });
            let t = &w.stats.privy;
            assert_eq!((t.passed, t.food, t.coin, t.seizures), (1, 64.0, 30.0, thrown_out as u32));
            assert!(w.vaults.is_empty());
            assert_eq!(wealth(&w), before);
        }
    }

    #[test]
    fn conquest_adds_the_fallen_seats_heap_only_once() {
        let (mut w, a, b) = two();
        w.cfg.household_stores = true;
        let cell = granary::site(&w, a);
        for (t, keeper, food) in [(0, a, 16.0), (1, b, 32.0)] {
            w.tribes[t].granaries.insert(cell, granary::Granary { keeper, food, by_need: true });
        }
        let before = wealth(&w);
        crate::intertribal::absorb(&mut w, 0, 1, a, &[a], &[1.0; crate::culture::COUNT]);
        assert!(w.tribes[1].granaries.is_empty() && w.vaults.is_empty());
        let g = &w.tribes[0].granaries[&cell];
        assert_eq!((g.keeper, g.food), (a, 48.0));
        assert_eq!((w.sim(a).coin, w.purses[&a], w.sim(b).coin), (65.0, 5.0, 5.0));
        let t = &w.stats.privy;
        assert_eq!((t.passed, t.food, t.coin), (1, 32.0, 30.0));
        assert_eq!(wealth(&w), before);
    }

    #[test]
    fn what_the_chief_puts_by_from_the_common_heap_can_come_out() {
        let (mut w, m) = world();
        (w.cfg.household_stores, w.cfg.crime, w.cfg.embezzlement) = (true, true, true);
        let chief = m[0];
        let other = stranger(&w, &m, chief);
        let kin = m.iter().copied().find(|&id| id != chief && id != other && !marriage::married(w.sim(id), chief)).unwrap();
        w.sim_mut(chief).children = vec![kin];
        w.sim_mut(chief).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(chief).traits.set(Trait::Loyalty, 0.0);
        w.sim_mut(chief).traits.set(Trait::Intelligence, 100.0);
        politics::install_chief(&mut w, chief);
        w.sim_mut(chief).coin = 100.0;
        w.sim_mut(chief).store = 108.0;
        let cell = granary::site(&w, chief);
        assert!(granary::open(&mut w, cell, &m, true, true));
        granary::deposit(&mut w, cell, chief, 100.0);
        let before = wealth(&w);
        let sour = w.sim(other).grievance;
        w.activate(0);
        upkeep(&mut w);
        w.activate(0);
        assert_eq!((w.sim(chief).store, granary::under_key(&w, chief)), (8.0, 97.0));
        assert_eq!((w.sim(chief).grain, w.sim(kin).grain), (1.5, 1.5));
        assert_eq!((w.purses[&chief], w.sim(kin).coin), (1.5, 1.5));
        assert_eq!((w.stats.privy.by_food, w.stats.privy.by_coin), (3.0, 3.0));
        assert_eq!((w.skimmed[&chief].total, w.stats.court.chief_taken, w.stats.court.taken), (3.0, 3.0, 0.0));
        assert_eq!(wealth(&w), before);
        assert!(w.sim(other).grievance > sour);
        let sour = w.sim(other).grievance;
        w.sim_mut(chief).children.clear();
        w.sim_mut(chief).partner = None;
        for _ in 0..200 {
            crate::court::month(&mut w);
            if !w.skimmed.contains_key(&chief) {
                break;
            }
        }
        assert_eq!((w.stats.court.chief_found, w.stats.court.found_out, w.stats.court.convicted), (1, 0, 0));
        assert!(w.sim(other).grievance > sour);
        assert_eq!(wealth(&w), before);
    }

    #[test]
    fn two_camp_deposition_keeps_old_key_and_does_not_count_other_camp_granary_as_passed() {
        let (mut w, m) = world();
        (w.cfg.household_stores, w.cfg.camps) = (true, true);
        let (old, next, third) = (m[0], stranger(&w, &m, m[0]), m[2]);
        assert!(third != old && third != next);
        w.sim_mut(old).camp = 0;
        w.sim_mut(next).camp = 1;
        w.sim_mut(third).camp = 1;
        politics::install_chief(&mut w, old);
        w.tribe.granaries.insert(0, granary::Granary { keeper: old, food: 50.0, by_need: true });
        w.tribe.granaries.insert(1, granary::Granary { keeper: third, food: 40.0, by_need: true });
        let before = wealth(&w);
        politics::install_chief(&mut w, next);
        assert_eq!(w.tribe.granaries[&0].keeper, old);
        assert_eq!(w.tribe.granaries[&1].keeper, next);
        assert_eq!((w.stats.privy.passed, w.stats.privy.food), (1, 0.0));
        assert_eq!(wealth(&w), before);
    }

    #[test]
    fn a_family_keeps_its_food_where_every_household_has_its_own() {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        politics::install_chief(&mut w, m[0]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (200.0, 40.0);
        w.purses.insert(m[0], 10.0);
        w.sim_mut(m[0]).alive = false;
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[0]);
        politics::end_reign(&mut w);
        let v = waiting(&w, w.tribe.id);
        assert_eq!((v.food, v.coin), (0.0, 30.0));
        assert_eq!((w.sim(m[0]).store, w.sim(m[0]).coin), (200.0, 10.0));
        let before = w.sims.iter().map(|s| s.coin).sum::<f32>() + w.vaults.values().map(|v| v.coin).sum::<f32>();
        let (tribe, members) = (w.tribe.id, w.tribe.members.clone());
        share_out(&mut w, tribe, &members);
        assert!(w.vaults.is_empty() && w.sim(m[1]).coin > 0.0 && w.sim(m[2]).coin > 0.0);
        let after = w.sims.iter().map(|s| s.coin).sum::<f32>();
        assert!((after - before).abs() < 1e-3, "{before} {after}");
        // Without a common granary there is only coin to put by.
        politics::install_chief(&mut w, m[1]);
        w.sim_mut(m[1]).store = 500.0;
        let had = w.sim(m[1]).grain;
        put_by(&mut w, 0, m[1]);
        assert_eq!((w.sim(m[1]).store, w.sim(m[1]).grain), (500.0, had));
    }
}
