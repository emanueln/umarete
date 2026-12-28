//! Writing: ledgers that say who owes what and whose field is whose.
//!
//! Whoever knows how to store grain may work out how to write down how much of
//! it there is, but only where someone has a use for it: under a chief. It
//! is a learned craft: a few masters teach it to apprentices (see
//! `tech::Tech::is_learned`). What counts is not that people can write
//! but that somebody does: a chief, or a wealthy head, feeds a scribe (see
//! `specialists`), and over about two years the tribe's records become
//! complete. Without one they go out of date, and in four years nobody can go
//! by them. Where there are no specialists, all who can write keep them
//! together, less well.
//!
//! With records a chief collects from far camps nearly as well as from near
//! ones, networks lend more and get back part of what is owed when a debtor
//! leaves or dies, and people hold their fields by title. Land with a title can
//! lie fallow for a year and still be theirs, be sold for food in a bad year,
//! and be defended before a judge whoever the judge's friends are. Its holders
//! pay the chief a fee for that. When the records are lost, so is all of this.
//!
//! Everything here draws from `World::writing_rng`.

use crate::civic;
use crate::bosses;
use crate::camp;
use crate::crime;
use crate::farm::{self, Field};
use crate::food;
use crate::genes::Trait;
use crate::guilds;
use crate::market;
use crate::maths;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::trade;
use crate::worth::{self, Local};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;

/// What a month of a scribe's work adds to the records, and what a month
/// without one takes away.
const KEEPING: f32 = 1.0 / 24.0;
const FADING: f32 = 1.0 / 48.0;
/// How complete records can be where nobody has the keeping of them for a living.
const AMATEUR: f32 = 0.7;
/// How many it takes to keep them that well where only a few can write.
const ENOUGH: f32 = 3.0;
/// Records from which fields get a title, and below which titles mean nothing.
pub const TITLE_THRESHOLD: f32 = 0.4;
pub const TITLE_LAPSE: f32 = 0.2;

/// Share of the trouble of collecting tribute from far away that full records
/// save, and of the ease of defying a judge from there.
pub const REACH: f32 = 0.75;
pub const ORDER: f32 = 0.5;
/// How much more people lend with full records.
pub const TRUST: f32 = 0.6;

/// Food paid for a plot, and the most plots one household sells in a month.
pub const SALE_PRICE: f32 = 3.0;
const MOST_SOLD: u32 = 2;
/// Debt from which someone would rather part with land.
const BURDEN: f32 = 1.5;
/// Months of food a buyer keeps for all they feed, besides seed.
const BUYERS_RESERVE: f32 = 4.0;
/// Plots in one sale from which people talk about it.
const MAJOR_SALE: u32 = MOST_SOLD;

/// Share of what a household has beyond its reserve that the chief takes each
/// month for each plot with a title, and the most for all of them.
const LAND_TAX: f32 = 0.005;
const MOST_TAXED: f32 = 0.05;
/// Months of food nobody is taxed on, besides seed.
const UNTAXED: f32 = 6.0;

/// Chance that someone of middling ambition claims a plot of the land a close
/// relative left to another, and that they try, in a year, to take one of a
/// neighbour's that is much better than theirs.
const INHERITANCE_RATE: f32 = 0.3;
const ENCROACHMENT_RATE: f32 = 0.1;
/// How far full records put people off that.
const DETERRENCE: f32 = 0.5;

/// Less food than this is a rounding error, not a debt.
pub const DUST: f32 = 1e-4;

/// What came of writing, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Food paid from what debtors who left or died had, and as a fee for titles.
    pub debt_recovered: f32,
    pub land_tax: f32,
    /// Fields that got a title, and that lost it with the records.
    pub titles_recorded: u32,
    pub titles_lapsed: u32,
    /// Times land was sold, how many plots, and the food paid.
    pub sales: u32,
    pub plots_sold: u32,
    pub sale_food: f32,
    /// Quarrels over land with a title to show and without, and how many of each
    /// left the land with its holder.
    pub disputes_by_record: u32,
    pub disputes_unrecorded: u32,
    pub upheld_by_record: u32,
    pub upheld_unrecorded: u32,
    /// How many of them were over land just inherited, and over a better plot.
    pub estates_contested: u32,
    pub encroachments: u32,
}

pub fn literate(s: &Sim) -> bool {
    tech::knows(s.knows, Tech::Writing)
}

/// How well someone is suited to keep records, 0 to 1: clever, careful to do
/// things as they are done, and trustworthy.
pub fn learning(s: &Sim) -> f32 {
    (s.t(Trait::Intelligence) + s.t(Trait::Tradition) + s.t(Trait::Loyalty)) / 300.0
}

/// Whether anyone in the active tribe has cause to work out how to write.
pub fn can_invent(world: &World) -> bool {
    world.cfg.writing && specialists::chiefdom_active(world)
}

/// How far the active tribe can go by its records, 0 to 1.
pub fn strength(world: &World) -> f32 {
    if world.cfg.writing { world.tribe.records } else { 0.0 }
}

/// Whether fields in the active tribe get and keep titles.
fn grants_titles(world: &World) -> bool {
    strength(world) >= TITLE_THRESHOLD
}

/// Plots a tribe's people work with a title and without, whether it is the
/// active one or not.
pub(crate) fn estate(world: &World, tribe: &Tribe) -> (usize, usize) {
    let fields = tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive).flat_map(|s| &s.fields);
    fields.fold((0, 0), |(titled, not), f| if f.titled { (titled + f.plots as usize, not) } else { (titled, not + f.plots as usize) })
}

/// How much of the work of keeping the active tribe's records is done this
/// month, and how complete they can get. None if nobody does it.
fn kept_by(world: &World) -> Option<(f32, f32)> {
    if world.tribe.outcast.is_some() {
        return None;
    }
    let mut living = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult());
    if world.cfg.specialists {
        let serves = |s: &Sim| specialists::is_scribe(s) && s.service > 0.0 && literate(s) && !s.is_bound(world.month);
        return living.any(serves).then_some((1.0, 1.0));
    }
    let (n, able) = living.fold((0u32, 0u32), |(n, able), s| (n + 1, able + literate(s) as u32));
    if world.cfg.castes {
        // Few can write, but it is what they are there for.
        let staffed = (able as f32 / ENOUGH).min(1.0);
        return (able > 0).then_some((staffed, staffed * AMATEUR));
    }
    (able > 0).then(|| (able as f32 / n as f32, AMATEUR))
}

/// The active tribe's records are kept for another month or go out of date, and
/// titles to its fields with them.
pub fn month(world: &mut World) {
    if !world.cfg.writing {
        return;
    }
    let kept = kept_by(world);
    let records = &mut world.tribe.records;
    match kept {
        Some((work, most)) if *records < most => *records = (*records + KEEPING * work).min(most),
        Some(_) => {}
        None => *records = (*records - FADING).max(0.0),
    }
    let (records, tribe) = (*records, world.tribe.id);
    if records < TITLE_LAPSE {
        let members = world.tribe.members.clone();
        void_titles(world, &members);
    } else if records >= TITLE_THRESHOLD && kept.is_some() {
        for id in world.tribe.members.clone() {
            let owner = &world.land.owner;
            let fields = world.sims[id as usize].fields.iter_mut();
            for f in fields.filter(|f| !f.titled && f.plots > 0 && f.fallow == 0 && owner[f.cell] == tribe) {
                f.titled = true;
                world.stats.writing.titles_recorded += 1;
            }
        }
    }
}

/// No record says any more whose these people's fields are.
pub fn void_titles(world: &mut World, holders: &[SimId]) {
    for &id in holders {
        for f in world.sims[id as usize].fields.iter_mut().filter(|f| f.titled) {
            f.titled = false;
            world.stats.writing.titles_lapsed += 1;
        }
    }
}

/// Who holds the old network debt. A household food loan carries its own
/// lender even when the borrower takes another patron.
pub fn creditor(world: &World, id: SimId) -> Option<SimId> {
    (strength(world) > 0.0).then(|| camp::leader_of(world, id)).filter(|&c| c != id)
}

/// A debtor leaves or has died, and as much of the debt as is on record is paid
/// from what food they have, as far as it goes.
pub fn recover(world: &mut World, id: SimId, creditor: Option<SimId>) {
    let records = strength(world);
    let Some(creditor) = creditor.filter(|&c| records > 0.0 && c != id && world.sim(c).alive) else { return };
    let s = world.sim_mut(id);
    let due = (s.debt * records).max(0.0);
    let from_store = due.min(s.store);
    let from_grain = (due - from_store).min(s.grain);
    s.store -= from_store;
    s.grain -= from_grain;
    let paid = from_store + from_grain;
    s.debt = (s.debt - paid).max(0.0);
    crate::household::put(world, creditor, paid);
    // What the food doesn't cover comes out of their purse.
    let coin = guilds::settle(world, id, creditor, due - paid);
    let s = world.sim_mut(id);
    s.debt = (s.debt - coin).max(0.0);
    world.stats.writing.debt_recovered += paid + coin;
}

/// Someone is about to leave tribe `t` of their own accord, and pays what is on
/// record there as `recover` has it. No tribe need be active.
pub fn settle_up(world: &mut World, t: usize, id: SimId) {
    if !world.cfg.writing || world.sim(id).debt <= 0.0 {
        return;
    }
    world.activate(t);
    let creditor = creditor(world, id);
    recover(world, id, creditor);
    world.activate(t);
}

/// Food a family eats in a month.
fn family_need(world: &World, id: SimId) -> f32 {
    farm::family(world, id).into_iter().map(|f| food::need(world, f)).sum()
}

/// Food eaten in a month by everyone who lives off what someone has: their
/// family and, if they keep a network's store, all who eat from it.
pub(crate) fn need_of_all(world: &World, id: SimId) -> f32 {
    fed_by(world, id).into_iter().map(|f| food::need(world, f)).sum()
}

/// All of those.
fn fed_by(world: &World, id: SimId) -> Vec<SimId> {
    if world.cfg.household_stores {
        return crate::worth::fed_by(world, crate::household::hearth(world, id));
    }
    if world.between_months() {
        return fed_among(world, id, &world.tribe_around(id).members);
    }
    let mut fed = farm::family(world, id);
    if crate::household::larder(world, id) == id {
        let follows = |&m: &SimId| m != id && world.sim(m).alive && world.sim(m).patron.is_some() && crate::household::larder(world, m) == id;
        for m in world.tribe.members.iter().copied().filter(follows) {
            fed.extend(farm::family(world, m));
        }
        fed.sort_unstable();
        fed.dedup();
    }
    fed
}

/// The same between tribes' months, for someone among these people.
pub(crate) fn need_among(world: &World, id: SimId, members: &[SimId]) -> f32 {
    if world.cfg.household_stores {
        let head = crate::household::hearth(world, id);
        return world.kept.hearths(world, members, |hearths| members.iter().zip(hearths).filter(|x| *x.1 == head).map(|x| food::need(world, *x.0)).sum());
    }
    fed_among(world, id, members).into_iter().map(|f| food::need(world, f)).sum()
}

fn fed_among(world: &World, id: SimId, members: &[SimId]) -> Vec<SimId> {
    if world.cfg.household_stores {
        let head = crate::household::hearth(world, id);
        return world.kept.hearths(world, members, |hearths| members.iter().zip(hearths).filter(|x| *x.1 == head).map(|x| *x.0).collect());
    }
    let mut fed = farm::family(world, id);
    for m in members.iter().copied().filter(|&m| m != id && world.sim(m).alive && world.sim(m).patron.is_some() && trade::keeper(world, m) == id) {
        fed.extend(farm::family(world, m));
    }
    fed.sort_unstable();
    fed.dedup();
    fed
}

fn family_hungry(world: &World, id: SimId) -> bool {
    farm::family(world, id).into_iter().any(|f| world.sim(f).starvation > 0.0)
}

/// What someone who holds land by title pays the chief for it this month, out of
/// what they have put by beyond what those they feed need. The harvest itself is
/// not taxed again: only what is still left over. `head` answers for them. What
/// they pay in coin goes to the chief at once, and the food is returned.
pub fn land_fee(world: &mut World, id: SimId, head: SimId) -> f32 {
    if !world.cfg.writing {
        return 0.0;
    }
    let s = world.sim(id);
    let plots: u32 = s.fields.iter().filter(|f| f.titled).map(|f| f.plots).sum();
    if plots == 0 || s.store + s.grain <= 0.0 || family_hungry(world, id) {
        return 0.0;
    }
    let over = s.store + s.grain - UNTAXED * need_of_all(world, id) - farm::seed_for(s);
    let fee = over.max(0.0) * (LAND_TAX * plots as f32).min(MOST_TAXED) * world.sim(head).pays * civic::assessed(world);
    let coin = world.tribe.chief.map_or(0.0, |chief| guilds::settle(world, id, chief, fee));
    pay(world, id, fee - coin);
    world.stats.writing.land_tax += fee;
    fee - coin
}

/// Someone hands over food they have: from their store, then their grain.
fn pay(world: &mut World, id: SimId, food: f32) {
    let s = world.sim_mut(id);
    let from_store = food.min(s.store);
    s.store -= from_store;
    s.grain = (s.grain - (food - from_store)).max(0.0);
}

/// Before sowing, households in the active tribe that go hungry or are deep in
/// debt may sell land they hold by title to someone with food to spare and too
/// little land.
pub fn land_market(world: &mut World) {
    if !world.cfg.writing || !grants_titles(world) {
        return;
    }
    let heads: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| farm::household(world, id).is_some()).collect();
    for &seller in &heads {
        let Some(short) = pressed(world, seller) else { continue };
        let camp = world.sim(seller).camp;
        let mut left = MOST_SOLD.min((short / plot(world, camp)).ceil().max(1.0) as u32);
        if worth::on(world) {
            let wanted = sought(world, &heads, seller);
            worth::seen(world, camp, Local::Land, left as f32, wanted as f32);
        }
        left = left.min(crate::tenants::free_plots(world, seller));
        while left > 0 && pressed(world, seller).is_some() {
            // Where land is wanted, a smallholder's food is as good as a lord's (see `agrarian`).
            let small = if crate::agrarian::on(world) { match_buyer(world, &heads, seller).filter(|b| !crate::tenants::lordly(world, b.0)) } else { None };
            let lord = match_lord(world, &heads, seller);
            let outbid = small.is_some() && lord.is_some_and(|l| !stays_on_last(world, seller, &l));
            if let Some((lord, field, most)) = lord.filter(|_| !outbid) {
                let plots = left.min(most);
                let piece = Field { plots, ..world.sim(seller).fields[field] };
                let keeps = crate::latifundia::keeps(world, lord, &piece);
                let plots = if keeps > 0 { keeps } else { plots };
                if sell(world, seller, lord, field, plots) {
                    if keeps > 0 {
                        crate::latifundia::sold_off(world, seller, lord, plots);
                    } else {
                        crate::tenants::stays(world, seller, lord, piece);
                    }
                    left -= plots;
                    continue;
                }
            }
            let Some((buyer, field, most)) = small.or_else(|| match_buyer(world, &heads, seller)) else { break };
            let plots = left.min(most);
            if !sell(world, seller, buyer, field, plots) {
                break;
            }
            world.stats.agrarian.outbid += if outbid { plots } else { 0 };
            crate::agrarian::give_back(world, buyer, plots);
            left -= plots;
        }
    }
}

/// Whether it is their last land that someone would sell, to a lord who would let them stay on it.
fn stays_on_last(world: &mut World, seller: SimId, &(lord, field, most): &(SimId, usize, u32)) -> bool {
    let piece = Field { plots: most, ..world.sim(seller).fields[field] };
    crate::tenants::free_plots(world, seller) <= MOST_SOLD && crate::latifundia::keeps(world, lord, &piece) == 0
}

/// The richest of the great nearby who can pay for a plot of someone's without a wish to plough it.
fn match_lord(world: &World, heads: &[SimId], seller: SimId) -> Option<(SimId, usize, u32)> {
    if !crate::tenants::on(world) {
        return None;
    }
    let price = plot(world, world.sim(seller).camp);
    let (field, f) = world.sim(seller).fields.iter().enumerate().find(|(_, f)| f.titled && f.sown.is_none())?;
    let riches = |id: SimId| world.sim(id).store + world.sim(id).grain + guilds::purse(world, id);
    let lords = heads.iter().copied().filter(|&b| b != seller && world.sim(b).alive && crate::tenants::lordly(world, b) && !farm::same_household(world, seller, b) && camp::within_reach(world, seller, b));
    let able = lords.map(|b| (b, affords(world, b, price))).filter(|x| x.1 > 0);
    able.max_by(|a, b| riches(a.0).total_cmp(&riches(b.0)).then(b.0.cmp(&a.0))).map(|(b, n)| (b, field, n.min(f.plots)))
}

/// Food a household lacks or owes so badly that it would sell land.
fn pressed(world: &World, id: SimId) -> Option<f32> {
    let s = world.sim(id);
    if !s.fields.iter().any(|f| f.titled && f.sown.is_none()) {
        return None;
    }
    let (need, has) = (family_need(world, id), s.store + s.grain);
    let hungry = family_hungry(world, id) && has < need;
    let hunger: f32 = farm::family(world, id).into_iter().map(|f| world.sim(f).starvation.max(0.0)).sum();
    if hungry {
        Some(need + hunger - has)
    } else {
        Some(s.debt).filter(|&d| d >= BURDEN)
    }
}

/// What a plot goes for on a parcel.
pub(crate) fn plot(world: &World, cell: usize) -> f32 {
    SALE_PRICE * worth::asked(world, cell, Local::Land)
}

/// How many plots like the first that someone would sell others want, and can pay for.
fn sought(world: &mut World, heads: &[SimId], seller: SimId) -> u32 {
    let Some(field) = world.sim(seller).fields.iter().find(|f| f.titled && f.sown.is_none()).copied() else { return 0 };
    let price = plot(world, world.sim(seller).camp);
    let others = heads.iter().copied().filter(|&b| b != seller && world.sim(b).alive && !farm::same_household(world, seller, b));
    let able: Vec<(SimId, u32)> = others.map(|b| (b, affords(world, b, price))).filter(|x| x.1 > 0).collect();
    // Tenants would sooner have what they rent (see `agrarian`).
    able.into_iter().map(|(b, most)| (farm::short_of(world, b, &field) + crate::agrarian::rather_own(world, b)).min(most)).sum()
}

/// Plots someone can pay for without going short.
fn affords(world: &World, id: SimId, price: f32) -> u32 {
    let s = world.sim(id);
    let over = s.store + s.grain - farm::seed_for(s) + guilds::purse(world, id);
    if over < price || worth::on(world) && price > SALE_PRICE * market::gives(world, id, over) {
        return 0;
    }
    ((over - BUYERS_RESERVE * need_of_all(world, id)) / price).max(0.0) as u32
}

/// The richest who would work a bare field of someone's, which one, and how many
/// of its plots they want and can pay for: the first with a title that anyone
/// wants.
fn match_buyer(world: &mut World, heads: &[SimId], seller: SimId) -> Option<(SimId, usize, u32)> {
    let price = plot(world, world.sim(seller).camp);
    let mut rich: Vec<(SimId, u32)> = heads
        .iter()
        .filter(|&&b| b != seller && world.sim(b).alive && !farm::same_household(world, seller, b))
        .map(|&b| (b, affords(world, b, price)))
        .filter(|&(_, plots)| plots > 0)
        .collect();
    let riches = |id: SimId| world.sim(id).store + world.sim(id).grain + guilds::purse(world, id);
    rich.sort_by(|a, b| riches(b.0).total_cmp(&riches(a.0)));
    let fields: Vec<(usize, Field)> = world.sim(seller).fields.iter().copied().enumerate().filter(|(_, f)| f.titled && f.sown.is_none()).collect();
    rich.into_iter().find_map(|(b, afforded)| {
        fields.iter().find_map(|(i, f)| {
            let most = (farm::short_of(world, b, f) + crate::agrarian::rather_own(world, b)).min(afforded).min(f.plots);
            (most > 0).then_some((b, *i, most))
        })
    })
}

/// Plots with a title change hands for food, or for coin if the seller's family
/// has enough to eat. The seller settles their debt with
/// what their family doesn't need at once.
fn sell(world: &mut World, seller: SimId, buyer: SimId, field: usize, plots: u32) -> bool {
    let mut agreed = None;
    if worth::on(world) {
        // For whichever is worth more to them, or not at all if the buyer hasn't enough of either to make it worth their while.
        let b = world.sim(buyer);
        let spare = (b.store + b.grain - farm::seed_for(b) - BUYERS_RESERVE * need_of_all(world, buyer)).max(0.0);
        let table = worth::house(world, seller);
        agreed = worth::terms(world, &table, seller, buyer, plot(world, world.sim(seller).camp) * plots as f32, spare);
        let Some((food, coin)) = agreed else {
            worth::turned_down(world);
            return false;
        };
        worth::paid(world, &table, food, coin);
    }
    let piece = farm::carve(world, seller, field, plots);
    farm::hand_over(world, buyer, piece);
    let price = agreed.map_or(SALE_PRICE * piece.plots as f32, |(food, coin)| food + coin);
    let b = world.sim(buyer);
    let food = (b.store + b.grain - farm::seed_for(b)).max(0.0);
    let coins = agreed.map_or(if family_hungry(world, seller) { (price - food).max(0.0) } else { price }, |a| a.1);
    let coin = guilds::settle(world, buyer, seller, coins);
    pay(world, buyer, price - coin);
    let mut left = price - coin;
    let creditor = creditor(world, seller).filter(|_| !family_hungry(world, seller));
    if let Some(creditor) = creditor {
        let s = world.sim_mut(seller);
        let settled = s.debt.min(left);
        s.debt -= settled;
        left -= settled;
        crate::household::put(world, creditor, settled);
        let settled = guilds::settle(world, seller, creditor, world.sim(seller).debt.min(coin));
        world.holdings_mut(seller).debt -= settled;
    }
    // A follower's store is swept into their head's, who may be the buyer, so
    // theirs goes into the family's own granary.
    let keeper = crate::household::larder(world, seller);
    if world.cfg.household_stores || keeper == seller {
        world.holdings_mut(keeper).store += left;
    } else {
        let s = world.sim_mut(seller);
        // Food is food, not the seed of a good strain.
        let seed = if s.grain > 0.0 { s.seed } else { farm::WILD_SEED };
        farm::add_grain(s, left, seed);
    }
    let first = world.stats.writing.sales == 0;
    let t = &mut world.stats.writing;
    (t.sales, t.plots_sold, t.sale_food) = (t.sales + 1, t.plots_sold + piece.plots, t.sale_food + price);
    if first || piece.plots >= MAJOR_SALE {
        let tribe = world.tribe.id;
        let what = if piece.plots == 1 { "a plot of land".to_string() } else { format!("{} plots of land", piece.plots) };
        let mut text = format!("{} of the {} sold {} {what} for food", person(seller), people(tribe), person(buyer));
        if first {
            text += ", which nobody had ever done";
        }
        world.chronicle(ChronicleKind::Discovery, if first { 2 } else { 0 }, tribe, text);
    }
    true
}

/// Land that passed to someone's heir, as it was: each field's parcel and soil.
#[derive(Clone, Debug)]
pub struct Estate {
    tribe: u32,
    month: u32,
    dead: SimId,
    heir: SimId,
    land: Vec<(usize, Option<f32>)>,
}

/// An heir in the active tribe has come into land. Whether the dead's kin leave
/// it at that is settled when judges next sit.
pub fn note_estate(world: &mut World, dead: SimId, heir: SimId, fields: &[Field]) {
    if world.cfg.writing && world.cfg.crime && !fields.is_empty() {
        let land = fields.iter().map(|f| (f.cell, f.soil)).collect();
        world.estates.push(Estate { tribe: world.tribe.id, month: world.month, dead, heir, land });
    }
}

/// People may lay claim to a plot that someone else works, and it goes before a
/// judge: kin of a dead farmer to one that went to the heir, and before sowing
/// anyone who farms to a neighbour's that is much better than their own.
pub fn disputes(world: &mut World, adults: &[SimId]) {
    if !world.cfg.writing || !world.cfg.crime {
        return;
    }
    let (tribe, month) = (world.tribe.id, world.month);
    // Those of a tribe that is no more are never settled.
    let (mine, others): (Vec<Estate>, _) = std::mem::take(&mut world.estates).into_iter().filter(|e| e.month + 1 >= month).partition(|e| e.tribe == tribe);
    world.estates = others;
    for estate in mine {
        contest_estate(world, adults, &estate);
    }
    if farm::before_sowing(world) {
        encroach(world, adults);
    }
}

/// Whether someone works fields of their own, and so knows what a plot is worth.
fn farms(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !s.fields.is_empty() && tech::knows(s.knows, Tech::Cultivation) && farm::household(world, id).is_some()
}

/// Close kin of a dead farmer who farm nearby themselves may want a plot of what
/// the heir got. One of them at most goes through with it.
fn contest_estate(world: &mut World, adults: &[SimId], estate: &Estate) {
    let heir = estate.heir;
    for kin in social::kin_of(world, estate.dead) {
        if !world.sim(heir).alive || !adults.contains(&heir) {
            return;
        }
        if !adults.contains(&kin) || !farms(world, kin) || farm::same_household(world, kin, heir) {
            continue;
        }
        let owner = &world.land.owner;
        let left = |f: &&Field| owner[f.cell] == estate.tribe && estate.land.contains(&(f.cell, f.soil)) && camp::near_parcel(world, kin, f.cell);
        let Some(&field) = world.sim(heir).fields.iter().find(left) else { continue };
        if claim(world, kin, heir, field, INHERITANCE_RATE) {
            world.stats.writing.estates_contested += 1;
            return;
        }
    }
}

/// Farmers in the active tribe look over their neighbours' fields and may try to
/// take a plot of one that is much better than their own worst and than any
/// ground they could clear.
fn encroach(world: &mut World, adults: &[SimId]) {
    let tribe = world.tribe.id;
    let holders = world.tribe.members.iter().filter(|&&id| world.sim(id).alive);
    let worked: Vec<(SimId, Field)> =
        holders.flat_map(|&id| world.sim(id).fields.iter().filter(|f| world.land.owner[f.cell] == tribe).map(move |&f| (id, f))).collect();
    // The fields in reach of each camp, until one changes hands.
    let mut around: Vec<(usize, Vec<(SimId, Field)>)> = Vec::new();
    for &id in adults {
        if !world.sim(id).alive || !farms(world, id) {
            continue;
        }
        let camp = world.sim(id).camp;
        let i = around.iter().position(|x| x.0 == camp).unwrap_or_else(|| {
            // Someone else may have got it this very month.
            let still = |(h, f): &(SimId, Field)| camp::near_parcel(world, id, f.cell) && world.sim(*h).alive && world.sim(*h).fields.iter().any(|x| x.matches(f));
            around.push((camp, worked.iter().copied().filter(still).collect()));
            around.len() - 1
        });
        let better = farm::prime(world, id, &around[i].1);
        if better.is_empty() {
            continue;
        }
        let (holder, field) = better[maths::pick(&mut world.writing_rng, better.len())];
        if claim(world, id, holder, field, ENCROACHMENT_RATE) {
            around.clear();
            world.stats.writing.encroachments += 1;
        }
    }
}

/// Someone who has their eye on a plot of another's may claim it: the ambitious
/// sooner, those with a tie to the holder or in fear of them less so, and anyone
/// less if the records speak against it. Returns whether they do.
fn claim(world: &mut World, claimant: SimId, holder: SimId, field: Field, rate: f32) -> bool {
    let document = (field.titled && grants_titles(world)).then(|| strength(world));
    let freedom = (1.0 - crime::bond(world, claimant, holder)) * bosses::daring(world, claimant, holder);
    let chance = rate * 2.0 * world.sim(claimant).t(Trait::Ambition) / 100.0 * freedom * (1.0 - DETERRENCE * document.unwrap_or(0.0));
    let claims = world.writing_rng.gen_bool(chance.clamp(0.0, 1.0) as f64);
    if claims {
        contest(world, claimant, holder, Field { plots: 1, ..field }, document);
    }
    claims
}

/// Someone claims a plot of another's, who may have the records on their side.
/// Returns whether the holder has it in the end.
fn contest(world: &mut World, claimant: SimId, holder: SimId, piece: Field, document: Option<f32>) -> bool {
    let (v, upheld) = crime::dispute(world, claimant, holder, piece, document);
    let t = &mut world.stats.writing;
    let (quarrels, kept) = if document.is_some() {
        (&mut t.disputes_by_record, &mut t.upheld_by_record)
    } else {
        (&mut t.disputes_unrecorded, &mut t.upheld_unrecorded)
    };
    *quarrels += 1;
    if let crime::Verdict::Waiting(_) = v {
        v.then(world, move |world, v| {
            if v != crime::Verdict::Convicted { return; }
            let t = &mut world.stats.writing;
            if document.is_some() { t.upheld_by_record += 1; } else { t.upheld_unrecorded += 1; }
        });
    } else { *kept += upheld as u32; }
    upheld
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::Policy;
    use crate::sim::DeathCause;
    use crate::specialists::Role;
    use crate::world::Config;
    use crate::{culture, intertribal, life, marriage};

    /// Only farming and writing switched on. Tests turn on what else they need.
    fn plain() -> Config {
        Config { capacity: 300.0, starting_population: 6, spoilage: 0.0, writing: true, ..Config::bare() }
    }

    /// Fed, unrelated adults with middling traits, everyone their own head and
    /// nobody knowing anything yet.
    fn tribe(cfg: Config) -> (World, Vec<SimId>) {
        let mut w = World::new(cfg, 3);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
            (s.starvation, s.age, s.store, s.grain, s.knows) = (-1.0, 300, 0.0, 0.0, 0);
            (s.partner, s.patron, s.foraged) = (None, None, 3.0);
        }
        (w, m)
    }

    fn field(w: &mut World, id: SimId, cell: usize, plots: u32, titled: bool) {
        let f = Field { cell, plots, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(id).fields.push(f);
        w.land.plots[cell] += plots;
    }

    fn plots(w: &World, id: SimId) -> u32 {
        w.sim(id).fields.iter().map(|f| f.plots).sum()
    }

    fn months(w: &mut World, n: u32) {
        for _ in 0..n {
            month(w);
            w.month += 1;
        }
    }

    const WRITER: &[Tech] = &[Tech::Fire, Tech::GrindingStone, Tech::Cultivation, Tech::Granary, Tech::Writing];

    // ---- Knowing how, and records ----

    #[test]
    fn writing_is_worked_out_only_under_a_chief_and_by_those_with_a_granary() {
        let attempt = |chiefdom: bool, granary: bool, writing: bool| {
            let (mut w, m) = tribe(Config { specialists: true, writing, ..plain() });
            w.tribe.chiefdom = chiefdom;
            w.tribe.chief = chiefdom.then_some(m[0]);
            // All but writing is known already, so nothing else is left to find.
            let known: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| t != Tech::Writing && (granary || t != Tech::Granary)).collect();
            let known = tech::with(&known);
            for _ in 0..4000 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.knows, s.starvation) = (s.knows | known, -1.0);
                    // Beyond anyone real, or it would take them too long, and
                    // keeping it to themselves.
                    [Trait::Generosity, Trait::KinPreference, Trait::Loyalty].into_iter().for_each(|t| s.traits.set(t, 0.0));
                    s.traits.set(Trait::Inventiveness, 1000.0);
                }
                tech::tech_stage(&mut w);
                if m.iter().any(|&id| literate(w.sim(id))) {
                    return true;
                }
            }
            false
        };
        assert!(attempt(true, true, true), "though there is nothing else left for them to find");
        assert!(!attempt(false, true, true), "nobody to count for");
        assert!(!attempt(true, true, false));
        assert!(!can_invent(&tribe(Config { specialists: true, ..plain() }).0));
        assert!(!tech::can_learn(tech::with(&[Tech::Cultivation]), Tech::Writing), "nothing to count");
    }

    #[test]
    fn a_chief_takes_on_the_best_who_can_write_and_records_build_up() {
        let cfg = Config { specialists: true, starting_population: 12, ..plain() };
        let (mut w, m) = tribe(cfg);
        for &id in &m[1..] {
            w.sim_mut(id).patron = Some(m[0]);
        }
        (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
        w.sim_mut(m[0]).store = 500.0;
        for _ in 0..100 {
            specialists::manage_retainers(&mut w);
        }
        assert_eq!(w.stats.specialists.scribes_hired, 0, "nobody can write");

        // Two can, and one of them is made for it.
        for &id in &m[4..6] {
            // They know no craft, or they'd be taken on as smiths.
            w.sim_mut(id).knows = tech::with(&[Tech::Writing]);
        }
        for t in [Trait::Intelligence, Trait::Tradition, Trait::Loyalty] {
            w.sim_mut(m[5]).traits.set(t, 90.0);
        }
        assert!(learning(w.sim(m[5])) > learning(w.sim(m[4])));
        let mut waited = 0;
        while w.stats.specialists.scribes_hired == 0 {
            // Room at the table: only a scribe is wanted.
            for &id in &m {
                let s = w.sim_mut(id);
                (s.role, s.retainer_of, s.service) = (None, None, 0.0);
            }
            for _ in 0..3 {
                specialists::manage_retainers(&mut w);
            }
            waited += 1;
            assert!(waited < 200, "somebody is hired in the end");
        }
        assert!(specialists::is_scribe(w.sim(m[5])));
        for _ in 0..50 {
            specialists::manage_retainers(&mut w);
        }
        assert_eq!(m.iter().filter(|&&id| specialists::is_scribe(w.sim(id))).count(), 1, "one is enough");

        w.sim_mut(m[5]).service = 1.0;
        months(&mut w, 12);
        assert!((strength(&w) - 0.5).abs() < 1e-4);
        months(&mut w, 20);
        assert!((strength(&w) - 1.0).abs() < 1e-6);
        // One who forgot how, or is held captive, writes nothing.
        w.sim_mut(m[5]).knows = 0;
        months(&mut w, 1);
        assert!(strength(&w) < 1.0);
    }

    #[test]
    fn a_scribe_let_go_takes_writing_to_a_neighbouring_chiefdom() {
        let cfg = Config { specialists: true, founding_tribes: 2, starting_population: 24, ..plain() };
        let mut w = World::new(cfg, 6);
        let half = w.land.len() / 2;
        for t in 0..2 {
            let id = w.tribes[t].id;
            w.tribes[t].cells = (0..w.land.len()).filter(|&c| c / half == t).collect();
            for c in w.tribes[t].cells.clone() {
                w.land.owner[c] = id;
            }
            let m = w.tribes[t].members.clone();
            for &id in &m {
                let s = w.sim_mut(id);
                (s.starvation, s.age, s.store, s.grain, s.knows) = (-1.0, 300, 0.0, 0.0, 0);
                s.patron = (id != m[0]).then_some(m[0]);
            }
            (w.tribes[t].chief, w.tribes[t].chiefdom) = (Some(m[0]), true);
        }
        let (poor, rich) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        let host = w.sim_mut(rich[0]);
        host.store = 500.0;
        host.traits.set(Trait::Generosity, 100.0);
        host.traits.set(Trait::KinPreference, 0.0);
        let scribe = poor[1];
        w.sim_mut(scribe).knows = tech::with(WRITER);
        let mut tries = 0;
        while !w.tribes[1].members.contains(&scribe) {
            w.activate(0);
            specialists::take_on(&mut w, poor[0], scribe, Role::Scribe);
            specialists::manage_retainers(&mut w);
            assert!(w.sim(scribe).role.is_none(), "their chief has nothing to feed them with");
            // Put the tribe back in its place.
            w.activate(0);
            specialists::seek_service(&mut w);
            tries += 1;
            assert!(tries < 100, "someone takes them in");
        }
        let s = w.sim(scribe);
        assert_eq!((s.role, s.retainer_of), (Some(Role::Scribe), Some(rich[0])));
        assert!(literate(s) && rich.iter().all(|&id| !literate(w.sim(id))), "the first there who can write");
        w.activate(1);
        months(&mut w, 1);
        assert!(strength(&w) > 0.0, "and the records are begun");
    }

    #[test]
    fn records_fade_and_titles_lapse_when_nobody_keeps_them() {
        for with_specialists in [true, false] {
            let (mut w, m) = tribe(Config { specialists: with_specialists, ..plain() });
            (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
            let cell = w.tribe.cells[0];
            field(&mut w, m[2], cell, 2, false);
            w.sim_mut(m[1]).knows = tech::with(WRITER);
            if with_specialists {
                specialists::take_on(&mut w, m[0], m[1], Role::Scribe);
            } else {
                for &id in &m {
                    w.sim_mut(id).knows = tech::with(WRITER);
                }
            }
            months(&mut w, 9);
            assert!(!w.sim(m[2]).fields[0].titled, "not enough is written down yet");
            months(&mut w, 100);
            let most = if with_specialists { 1.0 } else { AMATEUR };
            assert!((strength(&w) - most).abs() < 1e-6);
            assert!(w.sim(m[2]).fields[0].titled);
            assert_eq!(w.stats.writing.titles_recorded, 1);

            // Their only scribe dies, or all who can write forget it.
            if with_specialists {
                w.sim_mut(m[1]).alive = false;
            } else {
                for &id in &m {
                    w.sim_mut(id).knows = 0;
                }
            }
            months(&mut w, 1);
            let before = strength(&w);
            assert!(before < most && w.sim(m[2]).fields[0].titled, "what is written down lasts a while");
            months(&mut w, 48);
            assert_eq!(strength(&w), 0.0);
            assert!(!w.sim(m[2]).fields[0].titled);
            assert_eq!(w.stats.writing.titles_lapsed, 1);
            // And with them everything they were good for.
            w.sim_mut(m[2]).debt = 2.0;
            w.sim_mut(m[2]).store = 50.0;
            assert_eq!(creditor(&w, m[2]), None);
            recover(&mut w, m[2], Some(m[0]));
            assert_eq!((w.sim(m[2]).debt, w.sim(m[2]).store), (2.0, 50.0));
            assert_eq!(land_fee(&mut w, m[2], m[2]), 0.0);
            assert!(!grants_titles(&w));
        }
    }

    #[test]
    fn a_few_who_can_write_keep_worse_records_than_many() {
        let kept = |able: usize| {
            let (mut w, m) = tribe(plain());
            for &id in &m[..able] {
                w.sim_mut(id).knows = tech::with(WRITER);
            }
            months(&mut w, 6);
            strength(&w)
        };
        assert!(kept(0) == 0.0 && kept(1) > 0.0 && kept(6) > 2.0 * kept(1));
    }

    // ---- Accounts ----

    /// Two camps, the second far from the chief's.
    fn two_camps() -> (World, Vec<SimId>, Vec<SimId>, Vec<SimId>) {
        let (mut w, m) = tribe(Config { camps: true, challenges: true, starting_population: 12, ..plain() });
        let (near, far) = m.split_at(6);
        for &id in &m {
            w.sim_mut(id).camp = 0;
        }
        let there = w.land.len() - 1;
        for &id in far {
            (w.sim_mut(id).camp, w.sim_mut(id).patron) = (there, Some(far[0]));
        }
        w.sim_mut(far[0]).patron = None;
        w.tribe.chief = Some(near[0]);
        for &id in &near[1..] {
            w.sim_mut(id).patron = Some(near[0]);
        }
        assert!(camp::apart(&w, near[0], far[0]) >= 3);
        let (near, far) = (near.to_vec(), far.to_vec());
        (w, m, near, far)
    }

    #[test]
    fn a_far_camp_pays_more_of_its_tribute_where_there_are_records() {
        let paid = |records: f32, writing: bool| {
            let (mut w, _, _, far) = two_camps();
            (w.tribe.records, w.cfg.writing) = (records, writing);
            w.sim_mut(far[0]).pays = 1.0;
            for &id in &far {
                w.sim_mut(id).grain = 100.0;
            }
            food::food_stage(&mut w);
            assert!(w.stats.tribute_asked > 0.0);
            w.stats.tribute_paid / w.stats.tribute_asked
        };
        let (without, with) = (paid(0.0, true), paid(1.0, true));
        assert!(with > 1.05 * without && with < 1.0, "{with} vs {without}");
        assert_eq!(paid(1.0, false), without, "not if switched off");
    }

    #[test]
    fn people_lend_more_where_it_is_written_down() {
        let lent = |records: f32| {
            let (mut w, m) = tribe(plain());
            w.tribe.records = records;
            w.sim_mut(m[1]).patron = Some(m[0]);
            w.sim_mut(m[0]).store = 1000.0;
            // The land gives next to nothing, and nobody gives anything away.
            w.tribe.territory = 0.5;
            for &id in &m {
                w.sim_mut(id).traits.set(Trait::Generosity, 0.0);
            }
            w.cfg.forced_policy = Some(Policy::Merit);
            for _ in 0..40 {
                w.sim_mut(m[1]).credit = 0.5;
                w.sim_mut(m[1]).starvation = -1.0;
                food::food_stage(&mut w);
            }
            w.sim(m[1]).debt
        };
        let (without, with) = (lent(0.0), lent(1.0));
        assert!(without > 0.0 && (with / without - 1.0 - TRUST).abs() < 0.01, "{with} vs {without}");
    }

    #[test]
    fn debts_on_record_are_paid_by_those_who_leave() {
        let leave = |records: f32, store: f32, grain: f32| {
            let (mut w, m) = tribe(plain());
            w.tribe.records = records;
            let s = w.sim_mut(m[1]);
            (s.patron, s.debt, s.store, s.grain, s.credit) = (Some(m[0]), 2.0, store, grain, 0.8);
            social::change_patron(&mut w, m[1], Some(m[2]));
            assert_eq!(w.sim(m[1]).debt, 0.0);
            assert!((w.stats.writing.debt_recovered + w.stats.defaulted - 2.0).abs() < 1e-5);
            (w.sim(m[0]).store, w.stats.defaulted, w.sim(m[1]).credit, w.sim(m[1]).grain)
        };
        assert_eq!(leave(0.0, 0.0, 5.0), (0.0, 2.0, 0.0, 5.0), "their word is all there is");
        let (got, lost, credit, left) = leave(1.0, 0.5, 5.0);
        assert!((got - 2.0).abs() < 1e-5 && lost.abs() < 1e-5 && (left - 3.5).abs() < 1e-5);
        assert_eq!(credit, 0.8, "nobody holds a paid debt against them");
        let (got, lost, credit, _) = leave(0.5, 0.0, 5.0);
        assert!((got - 1.0).abs() < 1e-5 && (lost - 1.0).abs() < 1e-5 && (credit - 0.4).abs() < 1e-5, "half is on record");
        let (got, lost, _, left) = leave(1.0, 0.0, 0.5);
        assert!((got - 0.5).abs() < 1e-5 && (lost - 1.5).abs() < 1e-5 && left == 0.0, "they have no more");
    }

    #[test]
    fn what_a_debtor_leaves_unpaid_costs_them_as_much_trust() {
        let credit = |writing: bool, records: f32, unpaid: f32| {
            let (mut w, m) = tribe(Config { writing, ..plain() });
            w.tribe.records = records;
            let s = w.sim_mut(m[1]);
            (s.patron, s.debt, s.grain, s.credit) = (Some(m[0]), 2.0, 2.0 - unpaid, 0.8);
            social::change_patron(&mut w, m[1], None);
            assert_eq!(w.sim(m[1]).debt, 0.0);
            w.sim(m[1]).credit
        };
        assert!((credit(true, 1.0, 0.04) - 0.8 * 0.98).abs() < 1e-4, "nearly all paid");
        assert_eq!(credit(true, 1.0, 0.5 * DUST), 0.8, "a rounding error");
        assert_eq!(credit(true, 0.0, 0.0), 0.0, "nothing on record, nothing paid");
        assert_eq!(credit(false, 1.0, 0.0), 0.0);
    }

    /// Two tribes of independent, childless people, neither active.
    fn neighbours(cfg: Config) -> (World, Vec<SimId>, Vec<SimId>) {
        let mut w = World::new(Config { founding_tribes: 2, ..cfg }, 3);
        for t in 0..2 {
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.starvation, s.age, s.store, s.grain) = (-1.0, 300, 0.0, 0.0);
                (s.partner, s.patron) = (None, None);
                s.wives.clear();
            }
        }
        let (here, there) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, here, there)
    }

    #[test]
    fn emigrants_settle_debts_on_record_and_captives_cannot() {
        let owing = |writing: bool| {
            let (mut w, here, there) = neighbours(Config { writing, ..plain() });
            w.tribes[0].records = 0.5;
            let s = w.sim_mut(here[1]);
            // The only one young enough to carry off.
            (s.patron, s.debt, s.grain, s.age) = (Some(here[0]), 2.0, 6.0, 250);
            (w, here, there)
        };
        let after = |w: &World, here: &[SimId]| {
            assert!(w.tribes[1].members.contains(&here[1]));
            assert_eq!(w.sim(here[1]).debt, 0.0);
            assert_eq!(w.tribe.id, u32::MAX, "no tribe is left active");
            (w.sim(here[0]).store, w.stats.writing.debt_recovered, w.stats.defaulted)
        };
        let (mut w, here, there) = owing(true);
        intertribal::move_household(&mut w, 0, 1, &[here[1]], there[0]);
        assert_eq!(after(&w, &here), (1.0, 1.0, 1.0), "as much as is on record");
        assert_eq!(w.sim(here[1]).grain, 5.0);

        let (mut w, here, there) = owing(false);
        intertribal::move_household(&mut w, 0, 1, &[here[1]], there[0]);
        assert_eq!(after(&w, &here), (0.0, 0.0, 2.0));

        let (mut w, here, there) = owing(true);
        intertribal::plunder(&mut w, 1, 0, None, there[0], &there);
        assert_eq!(after(&w, &here), (0.0, 0.0, 2.0), "nobody asks a captive to pay up first");
    }

    #[test]
    fn a_household_that_emigrates_pays_who_they_all_answered_to() {
        let (mut w, here, there) = neighbours(plain());
        w.tribes[0].records = 1.0;
        let (head, man, wife) = (here[0], here[1], here[2]);
        w.sim_mut(man).sex = crate::sim::Sex::Male;
        w.sim_mut(wife).sex = crate::sim::Sex::Female;
        marriage::marry(&mut w, man, wife);
        for (id, patron) in [(man, head), (wife, man)] {
            let s = w.sim_mut(id);
            (s.patron, s.debt, s.grain) = (Some(patron), 1.0, 3.0);
        }
        intertribal::move_household(&mut w, 0, 1, &[man, wife], there[0]);
        assert_eq!((w.sim(head).store, w.stats.defaulted), (2.0, 0.0));
    }

    #[test]
    fn debts_on_record_are_paid_before_anyone_inherits() {
        let die = |records: f32| {
            let (mut w, m) = tribe(plain());
            w.tribe.records = records;
            let g = w.sim(m[1]).genome.clone();
            let child = w.add_sim(g, Some(m[1]), None, 300);
            w.tribe.members.push(child);
            w.sim_mut(child).patron = Some(m[0]);
            let s = w.sim_mut(m[1]);
            (s.patron, s.debt, s.store, s.grain) = (Some(m[0]), 2.0, 0.0, 6.0);
            w.kill(m[1], DeathCause::OldAge);
            life::handle_deaths(&mut w);
            (w.sim(m[0]).store, w.stats.defaulted, w.stats.writing.debt_recovered)
        };
        assert_eq!(die(0.0), (0.0, 2.0, 0.0));
        let (got, lost, tallied) = die(1.0);
        assert!((got - 2.0).abs() < 1e-5 && lost.abs() < 1e-5 && (tallied - 2.0).abs() < 1e-5);
    }

    #[test]
    fn holders_of_titles_pay_for_them_out_of_plenty_alone() {
        let (mut w, m) = tribe(plain());
        w.tribe.records = 1.0;
        let cell = w.tribe.cells[0];
        field(&mut w, m[1], cell, 4, true);
        field(&mut w, m[2], cell, 4, false);
        for &id in &m[..3] {
            (w.sim_mut(id).store, w.sim_mut(id).pays) = (100.0, 1.0);
        }
        let fee = land_fee(&mut w, m[1], m[1]);
        assert!(fee > 0.0 && (w.sim(m[1]).store + fee - 100.0).abs() < 1e-4);
        assert_eq!(w.stats.writing.land_tax, fee);
        assert_eq!(land_fee(&mut w, m[2], m[2]), 0.0, "no title, no fee");
        w.sim_mut(m[1]).starvation = 0.5;
        assert_eq!(land_fee(&mut w, m[1], m[1]), 0.0, "not from the hungry");
        w.sim_mut(m[1]).starvation = -1.0;
        w.sim_mut(m[1]).store = UNTAXED * family_need(&w, m[1]);
        assert_eq!(land_fee(&mut w, m[1], m[1]), 0.0, "nor from those with only enough");
    }

    #[test]
    fn what_a_heads_followers_eat_is_neither_taxed_nor_spent() {
        let (mut w, m) = tribe(plain());
        w.tribe.records = 1.0;
        let cell = w.tribe.cells[0];
        field(&mut w, m[1], cell, 4, true);
        let own = family_need(&w, m[1]);
        assert_eq!(need_of_all(&w, m[1]), own);
        // Plenty for one, and not for five.
        (w.sim_mut(m[1]).store, w.sim_mut(m[1]).pays) = (3.0 * UNTAXED * own, 1.0);
        let store = w.sim(m[1]).store;
        assert!(affords(&w, m[1], SALE_PRICE) > 0);
        assert!(land_fee(&mut w, m[1], m[1]) > 0.0);
        w.sim_mut(m[1]).store = store;
        for &id in &m[2..] {
            w.sim_mut(id).patron = Some(m[1]);
        }
        let g = w.sim(m[2]).genome.clone();
        let child = w.add_sim(g, Some(m[2]), None, 60);
        w.tribe.members.push(child);
        w.sim_mut(m[2]).children.push(child);
        let all: f32 = m[1..].iter().chain([&child]).map(|&id| food::need(&w, id)).sum();
        assert!((need_of_all(&w, m[1]) - all).abs() < 1e-4, "and their children");
        assert_eq!(need_of_all(&w, m[2]), family_need(&w, m[2]), "a follower keeps no store");
        // It comes to the same once the tribe is back in its place.
        w.activate(0);
        assert!(w.between_months() && w.tribe.members.is_empty());
        assert!((need_of_all(&w, m[1]) - all).abs() < 1e-4 && need_of_all(&w, m[2]) == family_need(&w, m[2]));
        w.activate(0);
        assert_eq!((affords(&w, m[1], SALE_PRICE), land_fee(&mut w, m[1], m[1])), (0, 0.0));
        // Out of what is left over beyond that, both.
        w.sim_mut(m[1]).store = 2.0 * UNTAXED * all;
        assert!(affords(&w, m[1], SALE_PRICE) > 0 && land_fee(&mut w, m[1], m[1]) > 0.0);
        assert!(w.sim(m[1]).store > UNTAXED * all);
    }

    // ---- Land ----

    #[test]
    fn land_with_a_title_can_lie_bare_for_a_year_but_not_two() {
        let (mut w, m) = tribe(plain());
        w.tribe.records = 1.0;
        let cell = w.tribe.cells[0];
        field(&mut w, m[0], cell, 2, true);
        field(&mut w, m[1], cell, 2, false);
        // They know how to farm but have no seed, nor the reserves to look for any.
        let year = |w: &mut World| {
            for _ in 0..12 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.grain, s.store, s.starvation, s.foraged, s.brought) = (0.0, 0.0, 0.0, 0.5, 0.5);
                }
                farm::farm_stage(w);
                w.month += 1;
            }
        };
        for &id in &m[..2] {
            w.sim_mut(id).knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
        }
        year(&mut w);
        assert_eq!((plots(&w, m[0]), plots(&w, m[1])), (2, 0));
        assert_eq!((w.land.plots[cell], w.sim(m[0]).fields[0].fallow), (2, 1));
        year(&mut w);
        assert_eq!((plots(&w, m[0]), w.land.plots[cell]), (0, 0), "nobody can keep land for ever and not use it");
    }

    #[test]
    fn a_field_sown_again_is_not_fallow() {
        let (mut w, m) = tribe(plain());
        w.tribe.records = 1.0;
        let cell = w.tribe.cells[0];
        field(&mut w, m[0], cell, 2, true);
        w.sim_mut(m[0]).fields[0].fallow = 1;
        w.sim_mut(m[0]).knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
        for _ in 0..12 {
            let s = w.sim_mut(m[0]);
            (s.grain, s.seed, s.foraged, s.brought) = (10.0, 1.0, 0.5, 0.5);
            farm::farm_stage(&mut w);
            w.month += 1;
            if w.sim(m[0]).fields.iter().any(|f| f.sown.is_some()) {
                break;
            }
        }
        let f = w.sim(m[0]).fields.iter().find(|f| f.sown.is_some()).expect("they sow it");
        assert!(f.titled && f.fallow == 0);
    }

    /// Someone hungry with land and a rich farmer with none, on their own.
    fn poor_and_rich() -> (World, Vec<SimId>, usize) {
        let (mut w, m) = tribe(plain());
        w.tribe.records = 1.0;
        let cell = w.tribe.cells[0];
        field(&mut w, m[0], cell, 3, true);
        w.sim_mut(m[0]).starvation = 1.0;
        let s = w.sim_mut(m[1]);
        (s.store, s.foraged, s.brought) = (40.0, 0.5, 0.5);
        s.knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
        (w, m, cell)
    }

    #[test]
    fn the_hungry_sell_land_for_food() {
        let (mut w, m, cell) = poor_and_rich();
        let food = |w: &World| m.iter().map(|&id| w.sim(id).store + w.sim(id).grain).sum::<f32>();
        let (before, cleared) = (food(&w), w.land.plots[cell]);
        land_market(&mut w);
        let sold = plots(&w, m[1]);
        assert!(sold >= 1 && sold + plots(&w, m[0]) == 3);
        assert!(w.sim(m[1]).fields.iter().all(|f| f.titled && f.cell == cell), "with its title");
        assert_eq!(w.land.plots[cell], cleared);
        assert!((food(&w) - before).abs() < 1e-4);
        assert!((w.sim(m[0]).store + w.sim(m[0]).grain - SALE_PRICE * sold as f32).abs() < 1e-4);
        let t = &w.stats.writing;
        assert_eq!((t.plots_sold, t.sale_food), (sold, SALE_PRICE * sold as f32));
        assert!(t.sales >= 1 && w.chronicle.iter().any(|e| e.text.contains("nobody had ever done")));
    }

    #[test]
    fn land_debts_and_the_fee_are_paid_in_coin_where_people_have_it() {
        // Someone in debt but not hungry takes coin, and pays with it.
        let sale = |coins: bool, hungry: bool| {
            let (mut w, m, _) = poor_and_rich();
            (w.cfg.trade, w.cfg.camps, w.cfg.guilds) = (true, true, coins);
            w.sim_mut(m[3]).knows |= tech::with(&[Tech::Coinage]);
            (w.sim_mut(m[1]).coin, w.sim_mut(m[0]).patron, w.sim_mut(m[0]).debt) = (30.0, Some(m[2]), 2.0);
            w.sim_mut(m[0]).starvation = if hungry { 1.0 } else { -1.0 };
            for &id in &m {
                w.sim_mut(id).camp = w.tribe.cells[0];
            }
            land_market(&mut w);
            assert!(w.stats.writing.sales > 0);
            assert!((m.iter().map(|&id| w.sim(id).coin).sum::<f32>() - 30.0).abs() < 1e-4);
            (w.sim(m[1]).coin < 30.0, w.sim(m[1]).store < 40.0, w.sim(m[2]).coin)
        };
        assert_eq!(sale(true, false), (true, false, 2.0));
        assert_eq!(sale(true, true), (false, true, 0.0), "the hungry want food");
        assert_eq!(sale(false, false), (false, true, 0.0));
        let (mut w, m) = tribe(plain());
        (w.cfg.trade, w.cfg.camps, w.cfg.guilds, w.tribe.records, w.tribe.chief) = (true, true, true, 1.0, Some(m[0]));
        let cell = w.tribe.cells[0];
        field(&mut w, m[1], cell, 4, true);
        w.sim_mut(m[3]).knows |= tech::with(&[Tech::Coinage]);
        (w.sim_mut(m[1]).store, w.sim_mut(m[1]).pays, w.sim_mut(m[1]).coin) = (100.0, 1.0, 50.0);
        assert_eq!(land_fee(&mut w, m[1], m[1]), 0.0, "no food is owed besides");
        assert!(w.stats.writing.land_tax > 0.0 && w.sim(m[0]).coin == w.stats.writing.land_tax && w.sim(m[1]).store == 100.0);
    }

    #[test]
    fn nobody_sells_without_need_title_or_buyer() {
        type Change = fn(&mut World, &[SimId]);
        let cases: [(&str, Change); 5] = [
            ("nobody is hungry", |w, m| w.sim_mut(m[0]).starvation = -1.0),
            ("there is no title", |w, m| w.sim_mut(m[0]).fields[0].titled = false),
            ("the records are poor", |w, _| w.tribe.records = 0.3),
            ("nobody is rich", |w, m| w.sim_mut(m[1]).store = 2.0),
            ("they are one household", |w, m| {
                w.sim_mut(m[0]).partner = Some(m[1]);
                w.sim_mut(m[1]).partner = Some(m[0]);
            }),
        ];
        for (what, change) in cases {
            let (mut w, m, _) = poor_and_rich();
            change(&mut w, &m);
            land_market(&mut w);
            assert_eq!((w.stats.writing.sales, plots(&w, m[1])), (0, 0), "{what}");
        }
    }

    #[test]
    fn a_debtor_sells_land_to_pay_what_they_owe() {
        let (mut w, m, _) = poor_and_rich();
        let s = w.sim_mut(m[0]);
        (s.starvation, s.debt, s.patron) = (-1.0, 2.0, Some(m[2]));
        land_market(&mut w);
        assert_eq!(w.stats.writing.sales, 1);
        assert_eq!((w.sim(m[0]).debt, w.sim(m[2]).store), (0.0, 2.0));
        assert!((w.sim(m[0]).grain - (SALE_PRICE - 2.0)).abs() < 1e-5, "the rest is theirs");
    }

    #[test]
    fn a_seller_parts_with_two_plots_at_most_and_a_buyer_takes_no_more_than_they_want() {
        let (mut w, m, cell) = poor_and_rich();
        w.sim_mut(m[0]).fields[0].plots = 8;
        // Deep in debt to nobody who is there, so no sale settles it.
        (w.sim_mut(m[0]).starvation, w.sim_mut(m[0]).debt) = (-1.0, 100.0);
        // Both can pay for many; the richer has almost all the land they can work.
        for (id, store) in [(m[1], 60.0), (m[2], 40.0)] {
            let s = w.sim_mut(id);
            (s.store, s.foraged, s.brought) = (store, 0.5, 0.5);
            s.knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
        }
        let offered = w.sim(m[0]).fields[0];
        let most = farm::short_of(&mut w, m[1], &offered);
        assert!(most > 1);
        field(&mut w, m[1], cell, most - 1, false);
        assert_eq!(farm::short_of(&mut w, m[1], &offered), 1);
        assert!(farm::short_of(&mut w, m[2], &offered) > 1 && affords(&w, m[1], SALE_PRICE) > 1 && affords(&w, m[2], SALE_PRICE) > 1);
        land_market(&mut w);
        let bought = |id: SimId| w.sim(id).fields.iter().filter(|f| f.titled).map(|f| f.plots).sum::<u32>();
        assert_eq!((bought(m[1]), bought(m[2]), plots(&w, m[0])), (1, 1, 6));
        assert!(pressed(&w, m[0]).is_some(), "they would have sold more");
    }

    /// Share of 400 claims in which the holder keeps their land. The judge is
    /// the claimant's parent and patron.
    fn upheld(document: Option<f32>) -> f32 {
        let mut kept = 0;
        for seed in 0..400 {
            let (mut w, m) = tribe(Config { crime: true, ..plain() });
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            w.tribe.chief = Some(m[0]);
            w.tribe.records = document.unwrap_or(0.0);
            w.sim_mut(m[1]).mother = Some(m[0]);
            w.sim_mut(m[0]).traits.set(Trait::KinPreference, 100.0);
            for &id in &m[1..] {
                w.sim_mut(id).patron = Some(m[0]);
            }
            let cell = w.tribe.cells[0];
            field(&mut w, m[2], cell, 3, document.is_some());
            let piece = Field { plots: 1, ..w.sim(m[2]).fields[0] };
            let held = contest(&mut w, m[1], m[2], piece, document);
            assert_eq!(plots(&w, m[1]) + plots(&w, m[2]), 3, "no land is made or lost");
            assert_eq!(held, plots(&w, m[2]) == 3);
            assert!(w.sim(m[1]).alive && w.tribe.members.contains(&m[1]), "it's only land");
            assert_eq!(w.stats.writing.disputes_by_record, document.is_some() as u32);
            assert_eq!(w.stats.writing.disputes_unrecorded, document.is_none() as u32);
            kept += held as u32;
        }
        kept as f32 / 400.0
    }

    #[test]
    fn a_title_holds_even_before_the_claimants_own_kin() {
        let (word, title) = (upheld(None), upheld(Some(1.0)));
        assert!(title > 0.9, "{title}");
        assert!(word < 0.35, "without one, family decides: {word}");
        let partly = upheld(Some(0.5));
        assert!(word < partly && partly < title, "{word} {partly} {title}");
    }

    #[test]
    fn land_won_back_is_the_very_plot_that_was_taken() {
        let (mut kept, mut lost) = (0, 0);
        for seed in 0..40 {
            let (mut w, m) = tribe(Config { crime: true, soil: true, ..plain() });
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            w.tribe.chief = Some(m[0]);
            let cell = w.tribe.cells[0];
            // Good land with a title and bad without on one parcel, where the
            // claimant has worse still.
            field(&mut w, m[2], cell, 3, true);
            field(&mut w, m[2], cell, 3, false);
            field(&mut w, m[1], cell, 2, false);
            for (id, i, soil, seed) in [(m[2], 0, 0.9, 1.1), (m[2], 1, 0.3, 0.7), (m[1], 0, 0.1, 0.4)] {
                (w.sim_mut(id).fields[i].soil, w.sim_mut(id).fields[i].seed) = (Some(soil), seed);
            }
            let before = [m[1], m[2]].map(|id| w.sim(id).fields.clone());
            let piece = Field { plots: 1, ..before[1][0] };
            if contest(&mut w, m[1], m[2], piece, None) {
                assert_eq!([m[1], m[2]].map(|id| w.sim(id).fields.clone()), before, "each has just what they had");
                kept += 1;
            } else {
                assert_eq!(w.sim(m[1]).fields, [before[0][0], piece]);
                assert_eq!(w.sim(m[2]).fields, [Field { plots: 2, ..piece }, before[1][1]]);
                lost += 1;
            }
        }
        assert!(kept > 0 && lost > 0, "{kept} {lost}");
    }

    /// What came of the quarrels in many small worlds.
    fn count(quarrel: impl Fn(u64) -> Tally) -> Tally {
        (0..400).map(quarrel).fold(Tally::default(), |mut all, t| {
            all.disputes_by_record += t.disputes_by_record;
            all.disputes_unrecorded += t.disputes_unrecorded;
            all.upheld_by_record += t.upheld_by_record;
            all.upheld_unrecorded += t.upheld_unrecorded;
            all.estates_contested += t.estates_contested;
            all.encroachments += t.encroachments;
            all
        })
    }

    /// Whether titles were mostly upheld, and more so than people's word.
    fn titles_hold(titled: &Tally, word: &Tally) {
        assert!(titled.disputes_by_record > 0 && titled.disputes_unrecorded == 0, "{titled:?}");
        assert!(word.disputes_unrecorded > titled.disputes_by_record && word.disputes_by_record == 0, "titles put people off: {word:?}");
        let held = |kept: u32, of: u32| kept as f32 / of as f32;
        let (with, without) = (held(titled.upheld_by_record, titled.disputes_by_record), held(word.upheld_unrecorded, word.disputes_unrecorded));
        assert!(with > 0.85 && without < 0.7, "{with} {without}");
    }

    #[test]
    fn kin_of_a_dead_farmer_may_contest_what_the_heir_got() {
        let bequest = |cfg: &Config, titled: bool, farms: bool, wait: u32| {
            count(|seed| {
                let (mut w, m) = tribe(Config { crime: true, ..cfg.clone() });
                w.rng = rand::SeedableRng::seed_from_u64(seed);
                w.writing_rng = rand::SeedableRng::seed_from_u64(1000 + seed);
                w.tribe.chief = Some(m[0]);
                w.tribe.records = titled as u32 as f32;
                let (dead, heir, sibling) = (m[2], m[3], m[1]);
                for (child, age) in [(heir, 320), (sibling, 300)] {
                    (w.sim_mut(child).mother, w.sim_mut(child).age) = (Some(dead), age);
                    w.sim_mut(dead).children.push(child);
                }
                w.sim_mut(sibling).traits.set(Trait::Ambition, 100.0);
                w.sim_mut(sibling).knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
                let cell = w.tribe.cells[0];
                field(&mut w, dead, cell, 3, titled);
                if farms {
                    field(&mut w, sibling, cell, 1, false);
                }
                w.kill(dead, DeathCause::OldAge);
                life::handle_deaths(&mut w);
                assert_eq!(plots(&w, heir), 3);
                assert_eq!(w.stats.accusations, 0, "nobody judges at the graveside");
                assert_eq!(w.estates.len(), (cfg.writing && w.cfg.crime) as usize);
                w.month += wait;
                // Not the season for eyeing a neighbour's land.
                while farm::before_sowing(&w) {
                    w.month += 1;
                    w.estates.iter_mut().for_each(|e| e.month += 1);
                }
                disputes(&mut w, &m.iter().copied().filter(|&id| id != dead).collect::<Vec<_>>());
                assert!(w.estates.is_empty() || !cfg.writing, "settled once and for all");
                assert_eq!(plots(&w, heir) + plots(&w, sibling), 3 + farms as u32);
                assert!(plots(&w, heir) >= 2, "one plot at most");
                w.stats.writing.clone()
            })
        };
        let (titled, word) = (bequest(&plain(), true, true, 1), bequest(&plain(), false, true, 1));
        assert_eq!((titled.estates_contested, titled.encroachments), (titled.disputes_by_record, 0));
        titles_hold(&titled, &word);
        let none = |t: Tally| assert_eq!(t.disputes_by_record + t.disputes_unrecorded, 0);
        none(bequest(&plain(), false, false, 1));
        none(bequest(&plain(), false, true, 2));
        none(bequest(&Config { writing: false, ..plain() }, false, true, 1));
    }

    #[test]
    fn farmers_encroach_on_much_better_land_before_sowing() {
        // Soil of the claimant's plot and of the neighbour's.
        let eyed = |titled: bool, own: f32, theirs: f32, open: bool, season: bool, crime: bool| {
            count(|seed| {
                let (mut w, m) = tribe(Config { crime, soil: true, ..plain() });
                w.rng = rand::SeedableRng::seed_from_u64(seed);
                w.writing_rng = rand::SeedableRng::seed_from_u64(1000 + seed);
                w.tribe.chief = Some(m[0]);
                w.tribe.records = titled as u32 as f32;
                w.land.fertility.fill(1.0);
                w.land.weather.fill(1.0);
                let s = w.sim_mut(m[1]);
                s.knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
                s.traits.set(Trait::Ambition, 100.0);
                let cell = w.tribe.cells[0];
                field(&mut w, m[1], cell, 2, false);
                field(&mut w, m[2], cell, 3, titled);
                w.sim_mut(m[1]).fields[0].soil = Some(own);
                w.sim_mut(m[2]).fields[0].soil = Some(theirs);
                if !open {
                    for c in w.tribe.cells.clone() {
                        w.land.plots[c] += w.land.room(c);
                    }
                }
                while farm::before_sowing(&w) != season {
                    w.month += 1;
                }
                disputes(&mut w, &m);
                assert_eq!(plots(&w, m[1]) + plots(&w, m[2]), 5);
                assert!(plots(&w, m[2]) >= 2, "one plot at most");
                w.stats.writing.clone()
            })
        };
        let (titled, word) = (eyed(true, 0.1, 1.0, false, true, true), eyed(false, 0.1, 1.0, false, true, true));
        assert_eq!((titled.encroachments, titled.estates_contested), (titled.disputes_by_record, 0));
        titles_hold(&titled, &word);
        for (what, t) in [
            ("theirs is hardly better", eyed(false, 0.9, 1.0, false, true, true)),
            ("there is open ground as good", eyed(false, 0.1, 1.0, true, true, true)),
            ("it is not the season", eyed(false, 0.1, 1.0, false, false, true)),
            ("nobody does wrong", eyed(false, 0.1, 1.0, false, true, false)),
        ] {
            assert_eq!(t.disputes_by_record + t.disputes_unrecorded, 0, "{what}");
        }
    }

    // ---- Whole worlds ----

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there was writing (at 4032e53, inventing as rarely as now).
        // Taken again when faiths came to be reformed from within; without belief they had not changed.
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(7, 0, 0x84c2_447d), (3, 4, 0xd683_51d0)] {
            let mut w = World::new(Config { years: 40, farming_tribes, writing: false, urbanisation: false, advanced_tech: false, warbands: false, bondage: false, castes: false, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
            let mut fresh = w.writing_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert_eq!(w.writing_rng.gen_range(0..u64::MAX), fresh.gen_range(0..u64::MAX), "no draws");
            assert!(w.sims.iter().all(|s| !literate(s) && !specialists::is_scribe(s)));
            assert!(w.sims.iter().flat_map(|s| &s.fields).all(|f| !f.titled && f.fallow == 0));
            assert!(w.tribes.iter().all(|t| t.records == 0.0));
            assert_eq!(format!("{:?}", w.stats.writing), format!("{:?}", Tally::default()));
        }
    }

    #[test]
    fn writing_takes_hold_in_a_whole_world() {
        let mut w = World::new(Config { years: 60, farming_tribes: 4, bondage: false, ..Config::flat() }, 2);
        w.run();
        let t = &w.stats.writing;
        assert!(w.stats.first_invented[Tech::Writing as usize].is_some());
        assert!(w.stats.specialists.scribes_hired > 0 && t.titles_recorded > 0 && t.land_tax > 0.0, "{t:?}");
        assert!(w.stats.yearly.iter().any(|y| y.scribes > 0 && y.records_mean > 0.0 && y.titled_plots > 0));
        // Every plot in a field is a plot cleared on its parcel, sold or not. Those
        // of people who left or died this month are only struck off the next.
        let mut held = vec![0; w.land.len()];
        for s in w.sims.iter().filter(|s| s.alive) {
            for f in &s.fields {
                held[f.cell] += f.plots;
            }
        }
        assert!(held.iter().zip(&w.land.plots).all(|(held, cleared)| held <= cleared));
        assert!(w.sims.iter().filter(|s| s.alive).all(|s| s.store >= -DUST && s.grain >= -DUST && s.debt >= -DUST));
        assert!(t.estates_contested > 0 && t.encroachments > 0, "{t:?}");
        assert_eq!(t.estates_contested + t.encroachments, t.disputes_by_record + t.disputes_unrecorded);
    }

    #[test]
    fn a_few_who_can_write_keep_records_for_everyone() {
        let kept = |castes: bool, able: usize| {
            let (mut w, m) = tribe(Config { castes, starting_population: 30, ..plain() });
            m[..able].iter().for_each(|&id| w.sim_mut(id).knows = tech::with(&[Tech::Writing]));
            months(&mut w, 60);
            strength(&w)
        };
        assert!((kept(true, 3) - AMATEUR).abs() < 1e-4 && (kept(true, 9) - AMATEUR).abs() < 1e-4);
        assert!(kept(true, 2) > TITLE_THRESHOLD && kept(true, 1) < TITLE_THRESHOLD && kept(true, 0) == 0.0);
        assert!(kept(false, 3) < TITLE_THRESHOLD);
    }

    #[test]
    fn a_chief_with_no_records_takes_on_a_scribe_before_more_fighters() {
        let hired = |castes: bool, records: f32| {
            let (mut w, m) = tribe(Config { castes, specialists: true, starting_population: 24, ..plain() });
            m[1..].iter().for_each(|&id| w.sim_mut(id).patron = Some(m[0]));
            (w.tribe.chief, w.tribe.chiefdom, w.tribe.records) = (Some(m[0]), true, records);
            w.sim_mut(m[0]).store = 500.0;
            // One can write, and there are smiths to be had.
            w.sim_mut(m[4]).knows = tech::with(&[Tech::Writing]);
            m[6..9].iter().for_each(|&id| w.sim_mut(id).knows = tech::with(&[Tech::Cordage, Tech::Nets]));
            specialists::take_on(&mut w, m[0], m[5], Role::Fighter);
            while !m.iter().any(|&id| id != m[5] && w.sim(id).role.is_some()) {
                specialists::manage_retainers(&mut w);
            }
            m.iter().find(|&&id| id != m[5] && w.sim(id).role.is_some()).and_then(|&id| w.sim(id).role)
        };
        assert_eq!(hired(true, 0.0), Some(Role::Scribe));
        assert_eq!([hired(true, 0.9), hired(false, 0.0)], [Some(Role::Smith); 2]);
    }
}
