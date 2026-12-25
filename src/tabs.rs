//! What people owe the innkeeper.
//!
//! Whoever keeps a tavern has grain in the house, and everybody comes by. So it is
//! there that a village borrows: a drink when there is nothing to pay for it with,
//! food when the store is empty before the harvest, seed to sow. Those with coin pay
//! with that as far as it goes. The keeper chalks the rest up on a **tab**, more freely for those of good name and with land to lose, and
//! more freely still if they can keep accounts in writing. They want a quarter more
//! back, and a fifth on top for each year it stands, though not of their kin. Where loans have a
//! price (see `interest`) it is that instead, for the first year at once.
//!
//! It falls due at the harvest. Whoever has grain then pays with that, which is what
//! next year's beer is brewed from. After more than a year the keeper goes to whoever
//! the debtor follows, who pays if they can and is owed it instead. Failing that they lose
//! a field over it, or if they have none to spare works it off in the keeper's house
//! (see `bondage`). Where neither can be done the keeper writes it off in the end,
//! and tells everybody. A tab outlives both: the widowed owe it, and a keeper's
//! children collect it. Some would rather see the keeper dead (see `murder`), so
//! those who are owed much look for backing (see `dunning`).
//!
//! Draws from `World::vice_rng` only through `bondage` and `nobility`, which have
//! their own.

use crate::coin;
use crate::reputation;
use crate::bondage;
use crate::brewing;
use crate::camp;
use crate::crime;
use crate::dunning;
use crate::farm;
use crate::genes::Trait;
use crate::guilds;
use crate::interest::{self, Lender};
use crate::marriage;
use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use crate::worth;
use crate::writing;

/// What comes on top of a loan at once, and for each year it stands.
const MARKUP: f32 = 0.25;
const YEARLY: f32 = 0.2;
/// Food and drink that someone of good name can owe, how much more for each plot they
/// have up to so many, and how much more those who can write dare to lend.
const LIMIT: f32 = 1.5;
const PER_PLOT: f32 = 0.6;
const PLOTS: u32 = 5;
const ACCOUNTS: f32 = 1.5;
/// Drink anyone can owe for.
const ON_THE_SLATE: f32 = 0.6;
/// Food lent at a time, seed at most, and least worth lending.
const LOAN: f32 = 1.0;
const SEED: f32 = 1.6;
const LEAST: f32 = 0.1;
/// Hunger from which a household asks, and what it has left by then.
const HUNGRY: f32 = 0.2;
const EMPTY: f32 = 0.5;
/// Food people keep when they pay, for everyone at their table.
const MONTHS_KEPT: f32 = 1.0;
/// The same when somebody makes them.
const SPARED: f32 = 0.3;
/// A tab this small is as good as paid.
pub(crate) const NOTHING: f32 = 0.01;
/// Months after which a tab is overdue and written off, and what is owed from which
/// it is worth taking a field, or someone, for it.
const TERM: u32 = 15;
const WRITTEN_OFF: u32 = 36;
const TAKES_LAND: f32 = 1.5;
const TAKES_THEM: f32 = 2.0;
/// Bad name of those who never paid, and how the keeper feels about it.
const DISGRACE: f32 = 0.15;
const UNPAID: f32 = 0.3;
/// How a debtor feels about whoever took their field.
const TAKEN: f32 = 0.35;
/// What a keeper is owed in all from which people talk about it, and by how much the
/// next has to better that.
const MIGHTY: f32 = 15.0;
const MORE: f32 = 5.0;

/// What someone owes a tavern keeper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
    pub debtor: SimId,
    pub keeper: SimId,
    /// In months of food, interest and all.
    pub owed: f32,
    /// When it was last clear.
    pub since: u32,
    /// Whether whoever judges them both told the debtor to pay, if they were asked
    /// (see `dunning`).
    pub word: Option<bool>,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times the hungry got food and others seed, what was lent in all with the drink, and
    /// paid back.
    pub meals: u32,
    pub seed: u32,
    pub lent: f32,
    pub repaid: f32,
    /// Food and seed sold for coin, and what was put on top of loans.
    pub sold: f32,
    pub interest: f32,
    /// What patrons paid of that for those who follow them.
    pub vouched: f32,
    /// Plots taken for a tab, people bound for one, those a chief let off, and tabs
    /// written off and what they came to.
    pub plots: u32,
    pub bound: u32,
    pub let_off: u32,
    pub written_off: u32,
    pub lost: f32,
    /// Most that one keeper was ever owed.
    pub most: f32,
}

/// The keeper someone owes most that nobody else knows of, and how much.
pub(crate) fn owes(world: &World, id: SimId) -> Option<(SimId, f32)> {
    world.tabs.iter().filter(|t| t.debtor == id && t.word != Some(true)).max_by(|a, b| a.owed.total_cmp(&b.owed).then(b.keeper.cmp(&a.keeper))).map(|t| (t.keeper, t.owed))
}

/// What a keeper is owed in all.
pub(crate) fn owed_to(world: &World, keeper: SimId) -> f32 {
    world.tabs.iter().filter(|t| t.keeper == keeper).map(|t| t.owed).sum()
}

/// Someone no longer owes a keeper anything.
pub(crate) fn wipe(world: &mut World, debtor: SimId, keeper: SimId) {
    world.tabs.retain(|t| (t.debtor, t.keeper) != (debtor, keeper));
}

fn owing(world: &World, debtor: SimId, keeper: SimId) -> f32 {
    world.tabs.iter().find(|t| (t.debtor, t.keeper) == (debtor, keeper)).map_or(0.0, |t| t.owed)
}

/// Most a keeper would let someone owe them in all.
fn limit(world: &World, keeper: SimId, id: SimId) -> f32 {
    let s = world.sim(id);
    let name = (1.0 - s.infamy).clamp(0.0, 1.0) * (0.5 + s.t(Trait::Loyalty) / 100.0);
    let plots: u32 = s.fields.iter().map(|f| f.plots).sum();
    let accounts = if world.cfg.writing && writing::literate(world.sim(keeper)) { ACCOUNTS } else { 1.0 };
    (LIMIT + PER_PLOT * plots.min(PLOTS) as f32) * name * accounts * reputation::trusted(world, world.tribe.id, id)
}

/// What a keeper wants on top of a loan, next to what they lend.
fn markup(world: &World, debtor: SimId, keeper: SimId, sum: f32) -> f32 {
    if !interest::on(world) { MARKUP } else if social::close_kin(world.sim(debtor), world.sim(keeper)) { 0.0 } else { interest::asks(world, keeper, debtor, sum).unwrap_or_else(|| interest::stands_at(world, keeper, debtor, sum)) }
}

/// Chalk something up, with what comes on top.
fn chalk_up(world: &mut World, debtor: SimId, keeper: SimId, sum: f32) {
    let kin = social::close_kin(world.sim(debtor), world.sim(keeper));
    let rate = markup(world, debtor, keeper, sum);
    let on_top = if kin { 0.0 } else { rate * sum };
    let owed = sum + on_top;
    let before = owed_to(world, keeper);
    let month = world.month;
    match world.tabs.iter_mut().find(|t| (t.debtor, t.keeper) == (debtor, keeper)) {
        Some(t) => t.owed += owed,
        None => world.tabs.push(Tab { debtor, keeper, owed, since: month, word: None }),
    }
    let owed = before + owed;
    let tally = &mut world.stats.tabs;
    let record = tally.most;
    tally.lent += sum;
    tally.interest += on_top;
    tally.most = record.max(owed);
    if interest::on(world) && !kin {
        interest::lent(world, Lender::Tavern, keeper, debtor, sum, rate);
        interest::earned(world, Lender::Tavern, on_top);
    }
    // Told of once, and again when somebody is owed a good deal more than that.
    if owed >= MIGHTY && (record / MORE).floor() < (owed / MORE).floor() {
        let debtors = world.tabs.iter().filter(|t| t.keeper == keeper).count();
        let tribe = world.tribe.id;
        let text = format!("{debtors} of the {} owed {}, who kept a tavern, {owed:.0} months of food between them, more than any innkeeper had been owed before", people(tribe), person(keeper));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

/// Whether a keeper lets someone drink who can't pay for it, and if so, chalks it up.
pub(crate) fn drinks(world: &mut World, id: SimId, keeper: SimId, cost: f32) -> bool {
    if world.sim(id).bond.is_some() || interest::on(world) && interest::asks(world, keeper, id, cost).is_none() {
        return false;
    }
    let owed = owing(world, id, keeper) + (1.0 + markup(world, id, keeper, cost)) * cost;
    if owed > ON_THE_SLATE.min(limit(world, keeper, id)) {
        return false;
    }
    chalk_up(world, id, keeper, cost);
    true
}

/// Food changes hands: out of a keeper's grain, and the store they keep for others.
fn part_with(world: &mut World, keeper: SimId, food: f32) {
    let (grain, _) = brewing::spare(world, keeper);
    let s = world.sim_mut(keeper);
    let from_grain = food.min(grain);
    s.grain -= from_grain;
    s.store -= food - from_grain;
}

/// Households near a tavern that are short of food or of seed buy it from its keeper, for
/// coin if they have any and otherwise on credit.
pub(crate) fn lend(world: &mut World, keeper: SimId, there: &[SimId]) {
    let sowing = farm::sowing_near(world);
    for &id in there {
        let s = world.sim(id);
        if id == keeper || !s.alive || s.bond.is_some() || farm::household(world, id).is_none() || farm::same_household(world, id, keeper) {
            continue;
        }
        let has = s.store.max(0.0) + s.grain;
        let hungry = has < EMPTY && farm::family(world, id).into_iter().any(|f| world.sim(f).starvation > HUNGRY);
        let bare = if sowing && s.fields.iter().any(|f| f.sown.is_none()) { (farm::seed_for(s) - s.grain).clamp(0.0, SEED) } else { 0.0 };
        let wants = if hungry { LOAN } else { bare };
        if wants < LEAST {
            continue;
        }
        let (grain, store) = brewing::spare(world, keeper);
        let price = coin::at_the_door(world, keeper);
        // Nobody sells what they would sooner keep for that.
        let (grain, store) = if worth::on(world) {
            let sells = worth::house(world, keeper).sells(worth::going(world, keeper).0);
            (grain.min(sells), store.min((sells - grain).max(0.0)))
        } else {
            (grain, store)
        };
        // Whoever has the coin for it needs no loan.
        let short = wants.min(grain + store) - guilds::purse(world, id) / price;
        let agreed = !interest::on(world) || short < LEAST || social::close_kin(world.sim(id), world.sim(keeper)) || interest::agree(world, keeper, id, short, !hungry);
        let could = if agreed { (limit(world, keeper, id) - owing(world, id, keeper)).max(0.0) / (1.0 + markup(world, id, keeper, short.max(0.0))) } else { 0.0 };
        let food = wants.min(grain + store).min(could + guilds::purse(world, id) / price);
        if food < LEAST {
            continue;
        }
        let seed = world.sim(keeper).seed;
        part_with(world, keeper, food);
        let paid = guilds::settle(world, id, keeper, food * price) / price;
        world.stats.tabs.sold += paid;
        if food > paid {
            chalk_up(world, id, keeper, food - paid);
        }
        let mut left = food;
        if hungry {
            for f in farm::family(world, id) {
                left = crime::eat_one(world, f, left);
            }
            world.stats.tabs.meals += 1;
        } else {
            world.stats.tabs.seed += 1;
        }
        farm::add_grain(world.sim_mut(id), left, seed);
    }
}

/// Whoever comes into a keeper's tabs: their eldest here, or whom they were married to.
pub(crate) fn successor(world: &World, keeper: SimId) -> Option<SimId> {
    let here = |&c: &SimId| world.sim(c).alive && world.sim(c).is_adult() && world.sim(c).tribe == world.tribe.id && world.sim(c).bond.is_none();
    let s = world.sim(keeper);
    s.children.iter().copied().filter(here).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c))).or_else(|| marriage::mates(s).find(here))
}

/// People of the active tribe pay what they can of their tabs, and keepers see to those
/// that are long overdue.
pub(crate) fn month(world: &mut World, adults: &[SimId]) {
    if world.tabs.is_empty() {
        return;
    }
    let here = |id: SimId| adults.binary_search(&id).is_ok();
    let mut left: Vec<Tab> = Vec::with_capacity(world.tabs.len());
    for mut t in std::mem::take(&mut world.tabs) {
        let ours = |world: &World, id: SimId| here(id) || world.sim(id).tribe == world.tribe.id;
        if !ours(world, t.keeper) {
            // Whoever collects it isn't here. Their own tribe sees to it.
            left.push(t);
            continue;
        }
        if !world.sim(t.keeper).alive {
            let Some(heir) = successor(world, t.keeper).filter(|&h| h != t.debtor) else { continue };
            t.keeper = heir;
        }
        if !world.sim(t.debtor).alive {
            let widowed = marriage::mates(world.sim(t.debtor)).find(|&m| here(m) && world.sim(m).alive && m != t.keeper);
            match widowed {
                Some(widowed) => t.debtor = widowed,
                None => {
                    lose(world, t);
                    continue;
                }
            }
        }
        if !here(t.debtor) {
            // They have gone off to live elsewhere, and won't be back to pay.
            lose(world, t);
            continue;
        }
        if let Some(t) = collect(world, t) {
            left.push(t);
        }
    }
    // One tab each, however they came by it.
    left.sort_by_key(|t| (t.keeper, t.debtor, t.since));
    left.dedup_by(|b, a| {
        let same = (a.keeper, a.debtor) == (b.keeper, b.debtor);
        if same {
            a.owed += b.owed;
            a.word = a.word.max(b.word);
        }
        same
    });
    world.tabs = left;
    dunning::month(world, adults);
}

fn lose(world: &mut World, t: Tab) {
    world.stats.tabs.written_off += 1;
    world.stats.tabs.lost += t.owed;
    if interest::on(world) {
        interest::lost(world, Lender::Tavern, t.owed);
    }
}

/// Someone pays what they can. Returns what is left of their tab.
fn collect(world: &mut World, mut t: Tab) -> Option<Tab> {
    let (id, keeper) = (t.debtor, t.keeper);
    let age = world.month - t.since;
    let stuck = world.sim(keeper).is_bound(world.month) || world.sim(id).bond.is_some();
    if age > 0 && age < WRITTEN_OFF && age.is_multiple_of(12) && !stuck && !social::close_kin(world.sim(id), world.sim(keeper)) {
        let rate = if interest::on(world) { interest::stands_at(world, keeper, id, t.owed) } else { YEARLY };
        world.stats.tabs.interest += rate * t.owed;
        if interest::on(world) {
            interest::earned(world, Lender::Tavern, rate * t.owed);
        }
        t.owed *= 1.0 + rate;
    }
    // Those who have to pay do so as soon as they have anything.
    let has_to = t.word == Some(true) || age >= dunning::DUE && dunning::behind(world, keeper).is_some();
    let months = if has_to { SPARED } else { MONTHS_KEPT };
    settle(world, &mut t, months);
    if t.owed <= NOTHING {
        reputation::paid_back(world, world.tribe.id, id);
        return None;
    }
    if stuck {
        if age >= WRITTEN_OFF {
            lose(world, t);
            return None;
        }
        return Some(t);
    }
    if age < TERM {
        return Some(t);
    }
    vouched(world, &mut t);
    if t.owed <= NOTHING {
        return None;
    }
    if t.owed >= TAKES_LAND && farm::household(world, keeper).is_some() {
        take_land(world, &mut t);
        if t.owed <= NOTHING {
            return None;
        }
    }
    let bindable = world.cfg.bondage && t.owed >= TAKES_THEM && bondage::could_be_bound(world, id) && bondage::could_hold(world, keeper) && !bondage::family(world, id, keeper);
    if bindable {
        if nobility::lets_off(world) {
            world.stats.tabs.let_off += 1;
            world.stats.tabs.lost += t.owed;
            if interest::on(world) {
                interest::lost(world, Lender::Tavern, t.owed);
            }
            return None;
        }
        if bondage::bind(world, id, keeper, bondage::Kind::Debt, t.owed) {
            world.stats.tabs.bound += 1;
            let text = format!("{} could not pay {:.1} months of food owed at the tavern of {}, and was bound to work it off", person(id), t.owed, person(keeper));
            world.chronicle(ChronicleKind::Blood, 0, world.tribe.id, text);
        }
        return None;
    }
    if age >= WRITTEN_OFF {
        lose(world, t);
        reputation::defaulted(world, world.tribe.id, id);
        let s = world.sim_mut(id);
        s.infamy += DISGRACE * (1.0 - s.infamy);
        violence::resent(world, keeper, id, UNPAID, Cause::Unpaid);
        return None;
    }
    Some(t)
}

/// Someone pays what they have beyond so many months of food for everyone at their
/// table, and their seed. Returns how much that was.
fn settle(world: &mut World, t: &mut Tab, months: f32) -> f32 {
    let (id, keeper) = (t.debtor, t.keeper);
    // Grain goes into the keeper's bins, to be brewed.
    let s = world.sim(id);
    let keeps = months * writing::need_of_all(world, id);
    let free = s.grain - keeps - farm::seed_for(s);
    if worth::on(world) {
        // It counts for what it is worth to the keeper.
        let most = free.max(0.0) + (s.store - keeps).max(0.0);
        let paid = worth::pay_off(world, id, keeper, t.owed, Some(most));
        t.owed = (t.owed - paid).max(0.0);
        world.stats.tabs.repaid += paid;
        return paid;
    }
    let grain = t.owed.min(free).max(0.0);
    let seed = s.seed;
    world.sim_mut(id).grain -= grain;
    farm::add_grain(world.sim_mut(keeper), grain, seed);
    let s = world.sim(id);
    let rest = (t.owed - grain).min(s.coin + (s.store - keeps).max(0.0)).max(0.0);
    let paid = grain + if rest > 0.0 { crime::pay(world, id, keeper, rest) } else { 0.0 };
    t.owed -= paid;
    world.stats.tabs.repaid += paid;
    paid
}

/// Tavern keepers whom someone dead owed have it out of what they left. Returns how much that was.
pub(crate) fn from_estate(world: &mut World, dead: SimId) -> f32 {
    let mut paid = 0.0;
    for k in 0..world.tabs.len() {
        let mut t = world.tabs[k];
        if t.debtor == dead && t.keeper != dead && world.sim(t.keeper).alive {
            paid += settle(world, &mut t, 0.0);
            world.tabs[k] = t;
        }
    }
    if paid > 0.0 {
        world.tabs.retain(|t| t.debtor != dead || t.owed > NOTHING);
    }
    paid
}

/// Someone is made to pay a keeper all they can, and whoever they follow to pay the
/// rest. Returns how much that was.
pub(crate) fn squeeze(world: &mut World, debtor: SimId, keeper: SimId) -> f32 {
    let Some(k) = world.tabs.iter().position(|t| (t.debtor, t.keeper) == (debtor, keeper)) else { return 0.0 };
    let mut t = world.tabs[k];
    let paid = settle(world, &mut t, SPARED) + vouched(world, &mut t);
    world.tabs[k] = t;
    paid
}

/// Whoever someone follows answers for them, out of the store they keep for their
/// people if there is enough in it, and is owed it instead.
fn vouched(world: &mut World, t: &mut Tab) -> f32 {
    let patron = camp::leader_of(world, t.debtor);
    if patron == t.debtor || patron == t.keeper || !world.sim(patron).alive {
        return 0.0;
    }
    let spare = brewing::spare(world, patron).1;
    let (food, paid) = if worth::on(world) { worth::answers(world, t.keeper, t.owed, patron, spare) } else { (t.owed.min(spare), t.owed.min(spare)) };
    if paid <= 0.0 {
        return 0.0;
    }
    world.sim_mut(patron).store -= food;
    world.sim_mut(t.debtor).debt += food;
    let seed = world.sim(t.keeper).seed;
    farm::add_grain(world.sim_mut(t.keeper), food, seed);
    t.owed -= paid;
    world.stats.tabs.repaid += paid;
    world.stats.tabs.vouched += paid;
    paid
}

/// A keeper takes a plot for every so much they are owed, but never someone's last.
fn take_land(world: &mut World, t: &mut Tab) {
    let mut taken = 0;
    while t.owed >= TAKES_LAND && world.sim(t.debtor).fields.iter().map(|f| f.plots).sum::<u32>() > 1 {
        // What stands on it goes with it, so rather a bare one.
        let fields = &world.sim(t.debtor).fields;
        let Some(k) = (0..fields.len()).min_by_key(|&k| (fields[k].sown.is_some(), k)) else { break };
        let price = writing::plot(world, world.sim(t.debtor).camp);
        let piece = farm::carve(world, t.debtor, k, 1);
        farm::hand_over(world, t.keeper, piece);
        t.owed = (t.owed - price).max(0.0);
        taken += 1;
    }
    if taken > 0 {
        world.stats.tabs.plots += taken;
        violence::resent(world, t.debtor, t.keeper, TAKEN, Cause::Unpaid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::tests::world as tribe;
    use crate::sim::Sex;

    /// A tribe of eight households of one; the second keeps a tavern and has plenty.
    fn world() -> (World, Vec<SimId>) {
        let (mut w, m) = tribe(8, 1);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.store, s.grain, s.coin, s.patron, s.sits_out, s.starvation, s.infamy) = (0.0, 0.0, 0.0, None, false, 0.0, 0.0);
            (s.sex, s.age, s.mother, s.father, s.partner) = (Sex::Male, 30 * 12, None, None, None);
            s.fields.clear();
            s.traits.set(Trait::Loyalty, 50.0);
        }
        w.tribe.customs[crate::culture::HIERARCHY] = 1.0;
        w.sim_mut(m[1]).grain = 30.0;
        (w, m)
    }

    fn field(plots: u32) -> farm::Field {
        farm::Field { cell: 0, plots, sown: Some(1), growth: 1.0, seed: 0.3, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    #[test]
    fn the_hungry_borrow_and_pay_with_the_harvest() {
        let (mut w, m) = world();
        w.sim_mut(m[2]).starvation = 0.6;
        lend(&mut w, m[1], &m);
        assert_eq!(w.tabs, [Tab { debtor: m[2], keeper: m[1], owed: LOAN * (1.0 + MARKUP), since: w.month, word: None }]);
        assert!(w.sim(m[2]).starvation < 1e-4 && (w.sim(m[2]).grain - 0.4).abs() < 1e-4 && w.sim(m[1]).grain == 29.0);
        month(&mut w, &m);
        assert_eq!(w.tabs.len(), 1, "they have nothing yet");
        w.sim_mut(m[2]).grain = 12.0;
        month(&mut w, &m);
        assert!(w.tabs.is_empty() && (w.sim(m[1]).grain - 29.0 - LOAN * (1.0 + MARKUP)).abs() < 1e-3);
        assert!((w.stats.tabs.repaid - LOAN * (1.0 + MARKUP)).abs() < 1e-3);
    }

    #[test]
    fn those_with_coin_buy_food_with_it_and_owe_the_rest() {
        let (mut w, m) = world();
        w.cfg.guilds = true;
        w.sim_mut(m[1]).knows |= crate::tech::with(&[crate::tech::Tech::Coinage]);
        for (id, coin) in [(m[2], 5.0), (m[3], 0.4)] {
            (w.sim_mut(id).starvation, w.sim_mut(id).coin) = (0.6, coin);
        }
        lend(&mut w, m[1], &m);
        assert!((w.sim(m[2]).coin - 4.0).abs() < 1e-4 && w.sim(m[2]).starvation < 1e-4 && owing(&w, m[2], m[1]) == 0.0);
        assert!(w.sim(m[3]).coin == 0.0 && (owing(&w, m[3], m[1]) - 0.6 * (1.0 + MARKUP)).abs() < 1e-4);
        assert!((w.sim(m[1]).coin - 1.4).abs() < 1e-4 && w.sim(m[1]).grain == 28.0);
        let t = &w.stats.tabs;
        assert!((t.sold - 1.4).abs() < 1e-4 && (t.lent - 0.6).abs() < 1e-4 && (t.interest - 0.6 * MARKUP).abs() < 1e-4);
    }

    #[test]
    fn a_debt_grows_every_year_but_not_between_kin() {
        for kin in [false, true] {
            let (mut w, m) = world();
            if kin {
                (w.sim_mut(m[1]).mother, w.sim_mut(m[2]).mother) = (Some(m[7]), Some(m[7]));
            }
            chalk_up(&mut w, m[2], m[1], 0.4);
            let (lent, since) = (w.tabs[0].owed, w.month);
            assert!((lent - if kin { 0.4 } else { 0.5 }).abs() < 1e-5);
            for passed in 1..=12 {
                w.month = since + passed;
                month(&mut w, &m);
                let grown = if passed == 12 && !kin { 1.0 + YEARLY } else { 1.0 };
                assert!((w.tabs[0].owed - lent * grown).abs() < 1e-5);
            }
            assert!((w.stats.tabs.interest - if kin { 0.0 } else { 0.2 }).abs() < 1e-5);
        }
    }

    #[test]
    fn a_keeper_lends_more_to_those_with_land_and_a_good_name() {
        let (mut w, m) = world();
        let plain = limit(&w, m[1], m[2]);
        w.sim_mut(m[3]).fields.push(field(4));
        w.sim_mut(m[4]).infamy = 0.8;
        assert!(limit(&w, m[1], m[3]) > 2.0 * plain && limit(&w, m[1], m[4]) < 0.5 * plain);
        w.cfg.writing = true;
        w.sim_mut(m[1]).knows |= crate::tech::with(&[crate::tech::Tech::Writing]);
        assert_eq!(limit(&w, m[1], m[2]), plain * ACCOUNTS);
        // Nobody drinks on credit for ever.
        let drunk = (0..50).filter(|_| drinks(&mut w, m[2], m[1], 0.08)).count();
        assert!(drunk == 6 && owes(&w, m[2]).is_some_and(|t| t.0 == m[1] && t.1 <= ON_THE_SLATE));
        // The most anyone was ever owed is worth telling of, but not every month.
        for _ in 0..3 {
            chalk_up(&mut w, m[6], m[7], 13.0);
            wipe(&mut w, m[6], m[7]);
        }
        assert_eq!(w.chronicle.iter().filter(|e| e.text.contains("kept a tavern")).count(), 1);
        // A keeper with nothing to spare lends nothing.
        w.sim_mut(m[1]).grain = 3.0;
        w.sim_mut(m[5]).starvation = 0.9;
        lend(&mut w, m[1], &m);
        assert_eq!((w.tabs.len(), w.stats.tabs.meals), (1, 0));
    }

    #[test]
    fn whoever_never_pays_loses_their_land_and_then_their_freedom() {
        let (mut w, m) = world();
        w.sim_mut(m[2]).fields.push(field(3));
        w.tabs.push(Tab { debtor: m[2], keeper: m[1], owed: 7.9, since: 0, word: None });
        w.month = TERM - 1;
        month(&mut w, &m);
        assert_eq!((w.stats.tabs.plots, w.tabs[0].owed), (0, 7.9), "not yet");
        w.month = TERM;
        month(&mut w, &m);
        assert_eq!((w.stats.tabs.plots, w.sim(m[1]).fields[0].plots, w.sim(m[2]).fields[0].plots), (2, 2, 1));
        assert!((w.tabs[0].owed - 1.9).abs() < 1e-3 && w.sim(m[2]).grudges.iter().any(|g| g.against == m[1]));
        let bound = |bondage: bool| {
            let (mut w, m) = world();
            (w.cfg.bondage, w.cfg.hierarchy) = (bondage, false);
            w.tabs.push(Tab { debtor: m[2], keeper: m[1], owed: 4.0, since: 0, word: None });
            w.month = WRITTEN_OFF + 1;
            month(&mut w, &m);
            assert!(w.tabs.is_empty());
            (w.sim(m[2]).bond.is_some_and(|b| b.holder == m[1]), w.stats.tabs.bound, w.stats.tabs.written_off, w.sim(m[2]).infamy > 0.0)
        };
        assert_eq!((bound(true), bound(false)), ((true, 1, 0, false), (false, 0, 1, true)));
    }

    #[test]
    fn a_patron_answers_for_those_who_follow_them() {
        let (mut w, m) = world();
        w.sim_mut(m[2]).patron = Some(m[3]);
        w.sim_mut(m[3]).store = 20.0;
        w.tabs.push(Tab { debtor: m[2], keeper: m[1], owed: 2.0, since: 0, word: None });
        w.month = TERM - 1;
        month(&mut w, &m);
        assert_eq!((w.tabs.len(), w.sim(m[2]).debt), (1, 0.0));
        w.month = TERM;
        month(&mut w, &m);
        assert_eq!((w.tabs.len(), w.sim(m[2]).debt, w.sim(m[3]).store, w.stats.tabs.vouched), (0, 2.0, 18.0, 2.0));
    }

    #[test]
    fn a_tab_outlives_them_both() {
        let (mut w, m) = world();
        w.tabs = vec![Tab { debtor: m[2], keeper: m[1], owed: 1.0, since: 0, word: None }, Tab { debtor: m[2], keeper: m[3], owed: 1.0, since: 0, word: None }];
        (w.sim_mut(m[1]).children, w.sim_mut(m[2]).partner, w.sim_mut(m[4]).partner) = (vec![m[3]], Some(m[4]), Some(m[2]));
        (w.sim_mut(m[1]).alive, w.sim_mut(m[2]).alive) = (false, false);
        w.month = 1;
        month(&mut w, &m);
        assert_eq!(w.tabs, [Tab { debtor: m[4], keeper: m[3], owed: 2.0, since: 0, word: None }]);
        w.sim_mut(m[3]).alive = false;
        month(&mut w, &m);
        assert!(w.tabs.is_empty(), "nobody is left to collect it");
    }

    #[test]
    fn a_debt_paid_in_grain_counts_for_what_that_is_worth_to_the_keeper() {
        // What of a debt of three is left, and the food that went for it.
        let left = |keeper: f32, free: bool| {
            let (mut w, m) = world();
            (w.cfg.trade, w.cfg.guilds, w.cfg.free_prices) = (true, true, free);
            (w.sim_mut(m[1]).grain, w.sim_mut(m[2]).grain) = (keeper, 12.0);
            let had: f32 = w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum();
            let mut t = Tab { debtor: m[2], keeper: m[1], owed: 3.0, since: w.month, word: None };
            let paid = settle(&mut w, &mut t, 1.0);
            assert!((paid + t.owed - 3.0).abs() < 1e-4);
            assert!((w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum::<f32>() - had).abs() < 1e-3);
            (t.owed, 12.0 - w.sim(m[2]).grain)
        };
        assert_eq!(left(300.0, false).0, 0.0, "a month of food is a month of food");
        let (poor, some, full) = (left(0.0, true), left(12.0, true), left(600.0, true));
        assert!(poor.0 < 1e-4 && poor.1 < 3.1 && some.0 < 1e-4 && some.1 > 3.3, "{poor:?} {some:?}");
        assert!(full.0 > 1.5, "{full:?}");
    }

    #[test]
    fn uncollectible_tabs_do_not_compound_for_ever() {
        // A bound debtor or a bound keeper keeps neither debt nor phantom interest growing,
        // and the tab is written off once it reaches WRITTEN_OFF.
        for keeper_bound in [false, true] {
            let (mut w, m) = world();
            w.cfg.bondage = true;
            w.cfg.hierarchy = false;
            let bound_id = if keeper_bound { m[1] } else { m[2] };
            let holder = m[3];
            assert!(bondage::bind(&mut w, bound_id, holder, bondage::Kind::Debt, 100.0));
            let food_before: f32 = w.sims.iter().map(|s| s.store + s.grain).sum();
            let coin_before: f32 = w.sims.iter().map(|s| s.coin).sum();
            let initial = 2.5;
            w.tabs.push(Tab { debtor: m[2], keeper: m[1], owed: initial, since: 0, word: None });
            for passed in 1..=360 {
                w.month = passed;
                month(&mut w, &m);
                if passed < WRITTEN_OFF {
                    assert_eq!(w.tabs.len(), 1, "keeper_bound={keeper_bound} month {passed}");
                    assert_eq!(w.tabs[0].owed, initial, "no compounding while bound");
                    assert_eq!(w.stats.tabs.interest, 0.0, "no phantom interest while bound");
                } else {
                    assert!(w.tabs.is_empty(), "written off at WRITTEN_OFF");
                }
            }
            assert_eq!(w.stats.tabs.written_off, 1);
            assert!((w.stats.tabs.lost - initial).abs() < 1e-5);
            assert_eq!(w.stats.tabs.interest, 0.0);
            assert_eq!(w.stats.tabs.bound, 0);
            assert!((w.sims.iter().map(|s| s.store + s.grain).sum::<f32>() - food_before).abs() < 1e-5);
            assert!((w.sims.iter().map(|s| s.coin).sum::<f32>() - coin_before).abs() < 1e-5);
        }
        // A non-bindable tab compounds at months 12 and 24, then is written off at 36
        // without booking a phantom year of interest on the month it is lost.
        let (mut w, m) = world();
        (w.cfg.bondage, w.cfg.hierarchy) = (false, false);
        let food_before: f32 = w.sims.iter().map(|s| s.store + s.grain).sum();
        let coin_before: f32 = w.sims.iter().map(|s| s.coin).sum();
        let initial = 1.0;
        w.tabs.push(Tab { debtor: m[2], keeper: m[1], owed: initial, since: 0, word: None });
        for passed in 1..=360 {
            w.month = passed;
            month(&mut w, &m);
        }
        let expected_owed = initial * (1.0 + YEARLY) * (1.0 + YEARLY);
        let expected_interest = expected_owed - initial;
        assert!(w.tabs.is_empty());
        assert_eq!(w.stats.tabs.written_off, 1);
        assert!((w.stats.tabs.lost - expected_owed).abs() < 1e-5);
        assert!((w.stats.tabs.interest - expected_interest).abs() < 1e-5);
        assert!(w.sim(m[2]).infamy > 0.0);
        assert!((w.sims.iter().map(|s| s.store + s.grain).sum::<f32>() - food_before).abs() < 1e-5);
        assert!((w.sims.iter().map(|s| s.coin).sum::<f32>() - coin_before).abs() < 1e-5);
    }
}
