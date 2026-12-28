//! What it costs to borrow.
//!
//! A coin now is better than a coin next year, most of all to the hungry and the impatient. Those who
//! can wait lend to those who can't, and want something for it. What they want has two parts.
//!
//! **The going rate** at each market is what a loan costs that is sure to be paid back. It is high where
//! coins are scarce, where few have any to spare, and where many are hungry or can't wait, and low where
//! purses are full. Camps go by that of the nearest market.
//!
//! **The risk** comes on top: a lender reckons how likely it is that they never see their money again, and
//! asks for as much more as makes up for it. That goes by the borrower's name (see `reputation`), what
//! they owe already next to the land, house and coin they have, by how many loans have gone bad among
//! their people of late, and by what a lender could do about it: nobody argues with a written record or
//! a written law, and kin and those of the same guild pay up anyway. Whoever is too great a risk gets nothing at any price, and whoever finds it too dear goes without.
//!
//! It is the same for everyone who lends: innkeepers (see `tabs`), merchant houses that let a customer
//! pay later (see `guilds`), and **the patient with coin to spare**, who lend it to neighbours who are hungry or
//! can't wait, and to merchant houses short of coin to trade with. Such a loan is for a year. Then the
//! debtor pays with all they have beyond what they need. Failing that the lender goes to
//! law, and whoever the debtor follows pays for them if they can and is owed it instead; or else the lender takes a
//! field, or has them bound to work it off, and in the end gives up on them and tells everyone. Under a written law
//! nobody can ask for more than twice what they lent.
//!
//! People hate those who take too much from them, more so when they are hungry and when their faith
//! teaches them to be mild. Those of such a faith ask less of their own, but for the risk.
//!
//! Draws from `World::interest_rng`. With `--no-interest-rates` innkeepers want the same of everyone, and
//! nobody else asks for anything.

use crate::banking::{self, Holder};
use crate::belief;
use crate::bondage;
use crate::brewing;
use crate::camp::{self, NO_CAMP};
use crate::civic;
use crate::coin;
use crate::farm;
use crate::genes::Trait;
use crate::guilds::{self, GuildKind};
use crate::marriage;
use crate::nobility;
use crate::pantheon;
use crate::reputation;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::tabs;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::worth;
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// What a safe loan costs in a year where nothing is out of the ordinary, and the least and the most it
/// ever does.
pub const USUAL: f32 = 0.2;
const LEAST: f32 = 0.04;
const MOST: f32 = 0.6;
/// What those who can't wait at all want for a year of it before they lend a coin, where no such limits are set.
const WAITS_FOR: f32 = 0.15;
/// How much of last month's rate is left in this month's.
const STICKY: f32 = 0.8;
/// Coin (or food, where there are no coins) for each head that is lent and wanted anywhere, and how much
/// someone who can't wait at all would like to have besides what the hungry need.
const SOME: f32 = 0.05;
const WANTS: f32 = 0.1;
/// Months of food for everyone that aren't there to be lent, and the share of the rest that is.
const PUT_BY: f32 = 3.0;
const LENT_OUT: f32 = 0.05;

/// The share of loans that people think go bad until they have seen how many do, how much each one they see changes
/// their mind, how much of what they have seen they forget in a month, and the least and most they ever expect.
const FAILS: f32 = 0.1;
const LEARNS: f32 = 0.05;
const FORGETS: f32 = 0.01;
const FEWEST: f32 = 0.03;
const MOSTLY: f32 = 0.3;
/// How much of that hangs on their name, what a bad record adds, and what hunger does.
const NAME: f32 = 1.5;
const RECORD: f32 = 1.0;
const FRAIL: f32 = 0.5;
/// What is left of it for someone who has far more than they owe, and the most that owing too much makes of it.
const SOUND: f32 = 0.4;
const OVER_THE_HEAD: f32 = 4.0;
/// What a plot is worth to a lender without a title to it, next to one with, and what a house is.
const UNTITLED: f32 = 0.5;
const HOUSE: f32 = 2.0;
/// What is left of it between close kin, and between those of one guild or who follow each other.
const KIN: f32 = 0.2;
const FELLOWS: f32 = 0.6;
/// What full written records take off it, and what a written law does.
const RECORDS: f32 = 0.35;
const LAW: f32 = 0.25;
/// The risk that lenders of no ambition take, what the most ambitious add, and how little someone is
/// trusted from whom everybody but their kin keeps their money.
const DARES: f32 = 0.2;
const BOLD: f32 = 0.2;
const RUINED: f32 = 0.5;

/// What anyone would pay in a year, next to the usual rate, what those who can't wait add, and the starving, and
/// those who need seed, which comes back many times over.
const BEARS: f32 = 0.6;
const CANT_WAIT: f32 = 2.0;
const DESPERATE: f32 = 4.0;
const SEED: f32 = 3.0;

/// Patience from which someone lends, coin they keep, and the share of the rest that they part with at once.
const PATIENT: f32 = 0.45;
const KEEPS: f32 = 1.0;
const PARTS_WITH: f32 = 0.5;
/// Monthly chance that someone who could do with a loan asks around, and least worth lending.
const ASKS: f64 = 0.2;
const WORTH_IT: f32 = 0.3;
/// Hunger from which people borrow for bread, and most they do; impatience from which others borrow, what for them is an
/// empty purse, and how much they want.
const HUNGRY: f32 = 0.15;
const BREAD: f32 = 2.0;
const RESTLESS: f32 = 0.55;
const EMPTY: f32 = 0.5;
const TREAT: f32 = 1.0;
/// Coin in its chest below which a merchant house that does well borrows, and how much.
const SHORT: f32 = 8.0;
const STAKE: f32 = 4.0;
/// Months a loan is for, after which the lender goes to law or takes what they can get, and after which they give up.
const TERM: u32 = 12;
const OVERDUE: u32 = 18;
const GIVEN_UP: u32 = 36;
/// Coin a debtor keeps when they pay early, and months of food when they have to, and when a judge makes them.
const SPENDING: f32 = 0.3;
const KEEPS_FOOD: f32 = 1.0;
const SPARED: f32 = 0.3;
/// Monthly chance that a judge makes them pay where nothing is written down.
const HEARD: f32 = 0.1;
/// What is owed from which it is worth taking a field, or someone, for it.
const TAKES_LAND: f32 = 1.5;
const TAKES_THEM: f32 = 2.0;

/// Rate from which people feel robbed, how sore they are at twice that, at most, and how much of it they hold
/// against the way things are.
const HARSH: f32 = 0.4;
const SORE: f32 = 0.12;
const SOREST: f32 = 0.35;
const FED_UP: f32 = 0.3;
/// How much less those whose faith teaches them to be mild ask for waiting of others who hold it.
const BRETHREN: f32 = 0.5;
/// Bad name of those who never paid, and how the lender and whoever lost a field feel about it.
const DISGRACE: f32 = 0.15;
const UNPAID: f32 = 0.3;
const TAKEN: f32 = 0.35;

/// Loans below this don't count towards what people pay on average.
const SMALL: f32 = 0.3;
/// How good or bad a name has to be to count as one, and what a coin buys where they are scarce and where there are many.
const GOOD_NAME: f32 = 0.1;
pub(crate) const SCARCE: f32 = 1.5;
pub(crate) const PLENTY: f32 = 0.8;
/// What one lender is owed from which people talk about it, by how much the next has to better that, and a loss they talk about.
const MIGHTY: f32 = 10.0;
const MORE: f32 = 10.0;
const BAD_LOSS: f32 = 5.0;
/// Rate and hunger at a market that people remember, and months until they tell of it again.
const FAMINE_RATE: f32 = 0.4;
const FAMINE: f32 = 0.12;
const REMEMBERED: u32 = 240;

/// Who lends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lender {
    Tavern,
    House,
    Neighbour,
}

/// Coin that someone lent to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub debtor: SimId,
    pub lender: SimId,
    /// The merchant house it was for, whose master is the debtor.
    pub house: Option<u32>,
    /// What was lent, and what is owed by now.
    pub lent: f32,
    pub owed: f32,
    /// For a year.
    pub rate: f32,
    pub since: u32,
}

/// What loans cost at each market, who has lent to whom, and when a market's rate was last told of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub rates: BTreeMap<usize, f32>,
    pub notes: Vec<Note>,
    pub told: BTreeMap<usize, u32>,
    /// The share of loans that went bad of late, by people.
    pub burnt: BTreeMap<u32, f32>,
}

/// What came of it, over a run. Lists go by `Lender`, and names by good, neither and bad.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub loans: [u32; 3],
    pub lent: [f64; 3],
    /// What was put on top, and what was owed, interest and all, and never paid.
    pub interest: [f64; 3],
    pub lost: [f64; 3],
    pub defaults: [u32; 3],
    /// What people were asked for, by the borrower's name: how many, the sum of the rates, and of what came on top for
    /// the risk; and those who were refused.
    pub by_name: [(u32, f64, f64); 3],
    pub refused: [u32; 3],
    pub too_dear: u32,
    pub lowest: f32,
    pub highest: f32,
    /// Months of markets and the sum of their going rates, where coins are scarce, in between, and where there are many.
    pub by_coin: [(u32, f64); 3],
    /// Loans for bread, for want of patience, and to merchant houses.
    pub why: [u32; 3],
    /// Those a judge made pay something, and what others paid for those who follow them.
    pub ordered: u32,
    pub vouched: f64,
    /// Debtors who died or went off with what they owed.
    pub gone: u32,
    pub plots: u32,
    pub bound: u32,
    pub let_off: u32,
    /// Most that one lender was ever owed.
    pub most: f32,
}

pub fn on(world: &World) -> bool {
    world.cfg.interest_rates && guilds::on(world)
}

// ---- Those who can wait and those who can't ----

/// How well someone can wait for what they want, 0 to 1: those who think of their children and keep to the old ways can,
/// and the ambitious can't.
pub fn patience(s: &Sim) -> f32 {
    (0.4 * s.t(Trait::ParentalInvestment) + 0.3 * s.t(Trait::Tradition) + 0.3 * (100.0 - s.t(Trait::Ambition))).clamp(0.0, 100.0) / 100.0
}

fn hunger(world: &World, id: SimId) -> f32 {
    farm::family(world, id).into_iter().map(|f| world.sim(f).starvation).fold(0.0, f32::max).min(1.0)
}

/// The most someone would pay for a loan in a year.
fn bears(world: &World, id: SimId, seed: bool) -> f32 {
    bears_with(world.sim(id), hunger(world, id), seed)
}

fn bears_with(s: &Sim, hunger: f32, seed: bool) -> f32 {
    USUAL * (BEARS + CANT_WAIT * (1.0 - patience(s)) + DESPERATE * hunger + if seed { SEED } else { 0.0 })
}

// ---- The going rate ----

/// What a safe loan costs in a year where someone lives.
pub(crate) fn going(world: &World, cell: usize) -> f32 {
    let market = world.market_of.get(&cell).unwrap_or(&cell);
    world.credit.rates.get(market).copied().unwrap_or(USUAL)
}

/// What the going rate tends to, by what a coin buys, what there is to lend and is wanted for each head, and how
/// impatient people are.
fn tends_to(dear: f32, savings: f32, wants: f32, impatience: f32) -> f32 {
    unbounded(dear, savings, wants, impatience).clamp(LEAST, MOST)
}

/// The same with no limit to it.
fn unbounded(dear: f32, savings: f32, wants: f32, impatience: f32) -> f32 {
    USUAL * dear * ((wants + SOME) / (savings + SOME)).sqrt() * (0.5 + impatience)
}

/// Those who go by one market.
#[derive(Default)]
struct Area {
    heads: f32,
    savings: f32,
    food: f32,
    people: f32,
    hunger: f32,
    impatience: f32,
    /// What those want who would pay what a loan costs now.
    asked: f32,
    coined: bool,
}

/// Loans get dearer or cheaper at every market. All tribes are in their places.
pub(crate) fn markets(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut areas: BTreeMap<usize, Area> = BTreeMap::new();
    let free = worth::on(world);
    let coined: Vec<bool> = world.tribes.iter().map(|t| guilds::tribe_has_coinage(world, t)).collect();
    for (t, cell, members) in camp::all_camps(world) {
        let market = *world.market_of.get(&cell).unwrap_or(&cell);
        if cell == NO_CAMP || !world.prices.contains_key(&market) {
            continue;
        }
        let a = areas.entry(market).or_default();
        a.coined |= coined[t];
        for s in members.iter().map(|&id| world.sim(id)).filter(|s| s.alive) {
            a.people += 1.0;
            a.food += s.store.max(0.0) + s.grain;
            if s.is_adult() && s.bond.is_none() {
                a.heads += 1.0;
                let now = going(world, cell);
                // Who would sooner wait for less keeps their coin.
                if !free || now >= WAITS_FOR * (1.0 - patience(s)) {
                    a.savings += patience(s) * (s.coin - KEEPS).max(0.0);
                }
                let hungry = s.starvation.clamp(0.0, 1.0);
                if now <= bears_with(s, hungry, false) {
                    a.asked += hungry + WANTS * (1.0 - patience(s));
                }
                a.hunger += hungry;
                a.impatience += 1.0 - patience(s);
            }
        }
    }
    for g in guilds::houses(world) {
        let g = &world.guilds[g as usize];
        if let Some(a) = areas.get_mut(world.market_of.get(&g.cell).unwrap_or(&g.cell)) {
            a.savings += guilds::LENDS * g.coffer;
        }
    }
    let mut rates = BTreeMap::new();
    for (market, a) in areas {
        let heads = a.heads.max(1.0);
        let (hunger, impatience) = (a.hunger / heads, a.impatience / heads);
        // Where nobody knows coins it is food that is lent.
        let dear = if a.coined { world.prices[&market].coin } else { 1.0 };
        let savings = if a.coined { a.savings } else { LENT_OUT * (a.food - PUT_BY * a.people).max(0.0) };
        let to = if worth::on(world) {
            // Nothing stops it but those who find it too dear, or too little to part with their money for.
            unbounded(dear, savings / heads, a.asked / heads, impatience)
        } else {
            tends_to(dear, savings / heads, hunger + WANTS * impatience, impatience)
        };
        let rate = STICKY * world.credit.rates.get(&market).copied().unwrap_or(USUAL) + (1.0 - STICKY) * to;
        rates.insert(market, rate);
        if a.coined {
            let k = if dear >= SCARCE { 0 } else if dear > PLENTY { 1 } else { 2 };
            let by = &mut world.stats.interest.by_coin[k];
            *by = (by.0 + 1, by.1 + rate as f64);
        }
        if a.coined && rate >= FAMINE_RATE && hunger >= FAMINE && world.credit.told.get(&market).is_none_or(|&m| world.month >= m + REMEMBERED) {
            let Some(tribe) = world.markets.iter().find(|m| m.cell == market).map(|m| m.tribe) else { continue };
            world.credit.told.insert(market, world.month);
            let text = format!("So many went hungry where the {} trade that nobody there would lend a coin for less than {:.0} in the hundred a year, even to the safest", people(tribe), 100.0 * rate);
            world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
        }
    }
    world.credit.rates = rates;
    // Nobody is left to ask for it.
    let lives: BTreeSet<u32> = world.tribes.iter().map(|t| t.id).collect();
    let mut notes = std::mem::take(&mut world.credit.notes);
    notes.retain(|n| lives.contains(&world.sim(n.lender).tribe));
    world.credit.notes = notes;
    world.credit.burnt.retain(|t, x| {
        *x += FORGETS * (FAILS - *x);
        lives.contains(t)
    });
}

// ---- The risk ----

fn people_of(world: &World, id: u32) -> Option<&Tribe> {
    std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == id)
}

/// How far a lender of a people can count on what is written down, 0 to 1.
fn enforced(world: &World, tribe: u32) -> f32 {
    let Some(t) = people_of(world, tribe) else { return 0.0 };
    let records = if world.cfg.writing { t.records } else { 0.0 };
    let law = civic::on(world) && t.arts.law.is_some();
    RECORDS * records + if law { LAW } else { 0.0 } + if law && crate::academies::on(world) { crate::academies::upheld(world, tribe) } else { 0.0 }
}

/// All that someone owes to innkeepers, merchant houses, neighbours, and whoever feeds them.
fn owes(world: &World, id: SimId) -> f32 {
    let tabs: f32 = world.tabs.iter().filter(|t| t.debtor == id).map(|t| t.owed).sum();
    let houses: f32 = world.guilds.iter().filter(|g| g.ended.is_none()).flat_map(|g| &g.loans).filter(|l| l.debtor == id).map(|l| l.owed).sum();
    tabs + houses + owed(world, id) + world.sim(id).debt.max(0.0)
}

/// What a lender could get out of someone who won't pay.
fn collateral(s: &Sim) -> f32 {
    let land: f32 = s.fields.iter().map(|f| f.plots as f32 * if f.titled { 1.0 } else { UNTITLED }).sum();
    writing::SALE_PRICE * land + if s.homes.is_empty() { 0.0 } else { HOUSE } + s.coin + s.store.max(0.0) + s.grain
}

/// What makes someone a risk to anybody who lends them so much more: how much they owe next to what they have,
/// what they have been caught at, and hunger.
fn burden(world: &World, id: SimId, more: f32) -> f32 {
    let s = world.sim(id);
    let load = (SOUND + (owes(world, id) + more) / (1.0 + collateral(s))).min(OVER_THE_HEAD);
    load * (1.0 + RECORD * s.infamy) * (1.0 + FRAIL * s.starvation.clamp(0.0, 1.0))
}

fn fellows(a: &Sim, b: &Sim) -> bool {
    a.guild.is_some() && a.guild == b.guild || a.patron == Some(b.id) || b.patron == Some(a.id)
}

/// The chance in a year that a lender never sees their money again, up to the greatest anyone would take.
fn risk(world: &World, lender: SimId, id: SimId, burden: f32) -> f32 {
    let (l, s) = (world.sim(lender), world.sim(id));
    let name = 1.0 + NAME * (1.0 - reputation::trusted(world, l.tribe, id));
    let ties = if marriage::married(l, id) || social::close_kin(l, s) { KIN } else if fellows(l, s) { FELLOWS } else { 1.0 };
    let fails = world.credit.burnt.get(&l.tribe).copied().unwrap_or(FAILS).clamp(FEWEST, MOSTLY);
    (fails * name * burden * ties * (1.0 - enforced(world, l.tribe))).clamp(0.0, DARES + BOLD)
}

/// What someone wants from another for a year of waiting: those who can't wait want more for it, and the mild
/// less of their own.
fn waits(world: &World, l: &Sim, s: &Sim) -> f32 {
    let mild = belief::mildness(world, l) * pantheon::common(world, l, s);
    going(world, l.camp) * (1.5 - patience(l)) * (1.0 - BRETHREN * mild)
}

/// What a lender wants for a year, whether they would lend or not, and the risk they see in it.
fn price(world: &World, lender: SimId, id: SimId, burden: f32) -> (f32, f32) {
    let (l, s) = (world.sim(lender), world.sim(id));
    let risk = risk(world, lender, id, burden);
    // Nobody is so mild as to give their money away.
    ((1.0 + waits(world, l, s)) / (1.0 - risk) - 1.0, risk)
}

/// Whether a lender would have anything to do with someone at such a risk.
fn dares(world: &World, lender: SimId, id: SimId, risk: f32) -> bool {
    let (l, s) = (world.sim(lender), world.sim(id));
    let trusts = social::close_kin(l, s) || reputation::trusted(world, l.tribe, id) >= RUINED;
    trusts && risk <= DARES + BOLD * l.t(Trait::Ambition) / 100.0
}

/// What a lender would want from someone for so much more over a year, if they would lend it at all.
pub(crate) fn asks(world: &World, lender: SimId, id: SimId, more: f32) -> Option<f32> {
    let (rate, risk) = price(world, lender, id, burden(world, id, more));
    dares(world, lender, id, risk).then_some(rate)
}

/// What a debt that is already there costs over the next year. `more` is what isn't on any list right now.
pub(crate) fn stands_at(world: &World, lender: SimId, id: SimId, more: f32) -> f32 {
    price(world, lender, id, burden(world, id, more)).0
}

/// Whether someone who needs a loan gets one from an innkeeper, and wants it for what it costs.
pub(crate) fn agree(world: &mut World, lender: SimId, id: SimId, more: f32, seed: bool) -> bool {
    match asks(world, lender, id, more) {
        None => {
            refused(world, lender, id);
            false
        }
        Some(rate) => {
            quoted(world, lender, id, rate);
            let takes = rate <= bears(world, id, seed);
            world.stats.interest.too_dear += !takes as u32;
            takes
        }
    }
}

/// The same for a customer who would pay a merchant house later, without keeping count of it.
pub(crate) fn may_owe(world: &World, lender: SimId, id: SimId) -> bool {
    asks(world, lender, id, TREAT).is_some_and(|rate| rate <= bears(world, id, false))
}

/// How good someone's name is where a lender lives: good, neither or bad.
fn standing(world: &World, lender: SimId, id: SimId) -> usize {
    let name = if reputation::on(world) { reputation::name(world, world.sim(lender).tribe, id) } else { 0.0 };
    if name >= GOOD_NAME { 0 } else if name > -GOOD_NAME { 1 } else { 2 }
}

/// Someone was asked for so much.
pub(crate) fn quoted(world: &mut World, lender: SimId, id: SimId, rate: f32) {
    let (k, safe) = (standing(world, lender, id), waits(world, world.sim(lender), world.sim(id)));
    let by = &mut world.stats.interest.by_name[k];
    *by = (by.0 + 1, by.1 + rate as f64, by.2 + (rate - safe) as f64);
}

/// People of the active tribe see another loan end, well or badly.
fn learn(world: &mut World, bad: bool) {
    let x = world.credit.burnt.entry(world.tribe.id).or_insert(FAILS);
    *x += LEARNS * (bad as u32 as f32 - *x);
}

fn refused(world: &mut World, lender: SimId, id: SimId) {
    let k = standing(world, lender, id);
    world.stats.interest.refused[k] += 1;
}

/// A loan is made at so much a year. Whoever thinks it too much holds it against the lender.
pub(crate) fn lent(world: &mut World, kind: Lender, lender: SimId, id: SimId, sum: f32, rate: f32) {
    let t = &mut world.stats.interest;
    t.lent[kind as usize] += sum as f64;
    if sum < SMALL {
        return;
    }
    t.loans[kind as usize] += 1;
    t.lowest = if t.lowest == 0.0 { rate } else { t.lowest.min(rate) };
    t.highest = t.highest.max(rate);
    if rate > HARSH {
        let s = world.sim(id);
        let sore = (SORE * (rate - HARSH) / HARSH * (1.0 + hunger(world, id)) * (1.0 + belief::mildness(world, s))).min(SOREST);
        violence::resent(world, id, lender, sore, Cause::Usury);
        world.sim_mut(id).grievance += FED_UP * sore;
    }
}

/// So much was put on top of what someone owes.
pub(crate) fn earned(world: &mut World, kind: Lender, sum: f32) {
    world.stats.interest.interest[kind as usize] += sum as f64;
}

/// So much was owed and won't be paid.
pub(crate) fn lost(world: &mut World, kind: Lender, sum: f32) {
    let t = &mut world.stats.interest;
    t.lost[kind as usize] += sum as f64;
    t.defaults[kind as usize] += 1;
}

// ---- Those who lend to their neighbours ----

/// A month of lending in the active tribe: debts are paid or seen to, and those who could do with a loan ask around.
pub(crate) fn month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() {
        return;
    }
    let mut adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    adults.sort_unstable();
    collect(world, &adults);
    if !guilds::tribe_has_coinage(world, &world.tribe) {
        return;
    }
    let lends = |&id: &SimId| {
        let s = world.sim(id);
        s.coin >= KEEPS + WORTH_IT && s.bond.is_none() && s.starvation <= 0.0 && patience(s) >= PATIENT
    };
    let lenders: Vec<SimId> = adults.iter().copied().filter(lends).collect();
    if lenders.is_empty() {
        return;
    }
    // One loan at a time.
    let owing: BTreeSet<SimId> = world.credit.notes.iter().map(|n| n.debtor).collect();
    for &id in adults.iter().filter(|&id| !owing.contains(id)) {
        let Some((wants, why, house)) = wants(world, id) else { continue };
        if world.interest_rng.gen_bool(ASKS) {
            borrow(world, &lenders, id, wants, why, house);
        }
    }
}

/// How much someone could do with borrowing, what for (as in `Tally::why`), and the house it is for.
fn wants(world: &World, id: SimId) -> Option<(f32, usize, Option<u32>)> {
    let s = world.sim(id);
    if s.bond.is_some() || s.camp == NO_CAMP {
        return None;
    }
    if let Some(g) = guilds::led_by(world, id).filter(|&g| world.guilds[g].kind == GuildKind::Merchant) {
        let h = &world.guilds[g];
        if h.coffer < SHORT && h.deals > 0 && h.profit > 0.0 {
            return Some((STAKE, 2, Some(g as u32)));
        }
    }
    if s.coin < BREAD && coin::first(world) {
        let short: f32 = farm::family(world, id).into_iter().map(|f| world.sim(f).starvation.max(0.0)).sum();
        let costs = short * coin::at_the_door(world, id) - s.coin;
        if hunger(world, id) >= HUNGRY && costs >= WORTH_IT {
            return Some((costs.min(BREAD), 0, None));
        }
    }
    (s.coin < EMPTY && 1.0 - patience(s) >= RESTLESS).then_some((TREAT, 1, None))
}

/// Someone goes round those in reach with coin to spare, and takes it from whoever wants least for it.
fn borrow(world: &mut World, lenders: &[SimId], id: SimId, wants: f32, why: usize, house: Option<u32>) {
    let mut burden = burden(world, id, wants);
    if let Some(h) = house {
        // The house answers for it with what it has, and is owed.
        burden = burden.min(SOUND + wants / (1.0 + guilds::wealth(world, h)));
    }
    let spare = |l: SimId| PARTS_WITH * (world.sim(l).coin - KEEPS);
    let near = |&l: &SimId| l != id && spare(l) >= WORTH_IT.min(wants) && camp::within_reach(world, l, id) && !farm::same_household(world, l, id) && !marriage::married(world.sim(l), id);
    let mut best: Option<(f32, SimId)> = None;
    let mut asked = None;
    for l in lenders.iter().copied().filter(near) {
        asked = asked.or(Some(l));
        let (rate, risk) = price(world, l, id, burden);
        if dares(world, l, id, risk) && best.is_none_or(|b| rate < b.0) {
            best = Some((rate, l));
        }
    }
    let Some((rate, lender)) = best else {
        if let Some(l) = asked {
            refused(world, l, id);
        }
        return;
    };
    let sum = wants.min(spare(lender));
    quoted(world, lender, id, rate);
    // A house reckons with what it makes of it on the road.
    if rate > bears(world, id, house.is_some()) {
        world.stats.interest.too_dear += 1;
        return;
    }
    banking::move_marks(world, Holder::Person(lender), house.map_or(Holder::Person(id), |g| Holder::House(g as usize)), sum, None);
    world.sim_mut(lender).coin -= sum;
    match house {
        Some(h) => world.guilds[h as usize].coffer += sum,
        None => world.sim_mut(id).coin += sum,
    }
    world.stats.guilds.coin_traded += sum;
    let first = world.stats.interest.loans[Lender::Neighbour as usize] == 0;
    world.credit.notes.push(Note { debtor: id, lender, house, lent: sum, owed: sum, rate, since: world.month });
    world.stats.interest.why[why] += 1;
    lent(world, Lender::Neighbour, lender, id, sum, rate);
    let tribe = world.tribe.id;
    if first {
        let text = format!("{} of the {} lent {} {pieces:.1} coin for a year at {:.0} in the hundred, and nobody had ever lent out coin for gain before", person(lender), people(tribe), person(id), 100.0 * rate, pieces = world.coins(sum));
        world.chronicle(ChronicleKind::Discovery, 2, tribe, text);
    }
    let owed: f32 = world.credit.notes.iter().filter(|n| n.lender == lender).map(|n| n.owed).sum();
    let record = world.stats.interest.most;
    world.stats.interest.most = record.max(owed);
    if owed >= MIGHTY && (record / MORE).floor() < (owed / MORE).floor() {
        let n = world.credit.notes.iter().filter(|n| n.lender == lender).count();
        let text = format!("{n} of the {} owed {} {pieces:.0} coin between them, more than any moneylender had been owed before", people(tribe), person(lender), pieces = world.coins(owed));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

/// Everyone who lent something in the active tribe has it back with interest, or sees to it.
fn collect(world: &mut World, adults: &[SimId]) {
    if world.credit.notes.is_empty() {
        return;
    }
    let mut left: Vec<Note> = Vec::with_capacity(world.credit.notes.len());
    for mut n in std::mem::take(&mut world.credit.notes) {
        if world.sim(n.lender).tribe != world.tribe.id {
            left.push(n);
            continue;
        }
        if !world.sim(n.lender).alive {
            match tabs::successor(world, n.lender).filter(|&h| h != n.debtor) {
                Some(heir) => n.lender = heir,
                None => continue,
            }
        }
        if let Some(h) = n.house {
            let g = &world.guilds[h as usize];
            if g.ended.is_none() { n.debtor = g.master } else { n.house = None }
        }
        let here = |id: SimId| adults.binary_search(&id).is_ok();
        if !world.sim(n.debtor).alive {
            let widowed = marriage::mates(world.sim(n.debtor)).find(|&m| here(m) && world.sim(m).alive && m != n.lender);
            match widowed {
                Some(widowed) => n.debtor = widowed,
                None => {
                    lost(world, Lender::Neighbour, n.owed);
                    learn(world, true);
                    world.stats.interest.gone += 1;
                    continue;
                }
            }
        }
        if n.debtor == n.lender {
            continue;
        }
        if n.house.is_none() && !here(n.debtor) {
            // They have gone off to live elsewhere, and everybody knows why.
            world.stats.interest.gone += 1;
            default(world, n);
            continue;
        }
        let before = world.stats.interest.defaults[Lender::Neighbour as usize];
        match see_to(world, n) {
            Some(n) => left.push(n),
            // Those who defaulted have been told of.
            None if world.stats.interest.defaults[Lender::Neighbour as usize] == before => learn(world, false),
            None => {}
        }
    }
    world.credit.notes = left;
}

/// A month of a loan. Returns what is left of it.
fn see_to(world: &mut World, mut n: Note) -> Option<Note> {
    let mut on_top = n.owed * n.rate / 12.0;
    if civic::on(world) && world.tribe.arts.law.is_some() {
        on_top = on_top.min(2.0 * n.lent - n.owed).max(0.0);
    }
    n.owed += on_top;
    earned(world, Lender::Neighbour, on_top);
    let age = world.month - n.since;
    let purse = n.house.map_or(world.sim(n.debtor).coin, |h| world.guilds[h as usize].coffer);
    if purse >= n.owed + if n.house.is_some() { SHORT } else { SPENDING } {
        pays(world, &mut n, None);
    } else if age >= TERM {
        pays(world, &mut n, Some(KEEPS_FOOD));
    }
    if n.owed <= tabs::NOTHING {
        reputation::paid_back(world, world.tribe.id, n.debtor);
        return None;
    }
    if age < OVERDUE || world.sim(n.debtor).bond.is_some() && age < GIVEN_UP {
        return Some(n);
    }
    let (id, lender) = (n.debtor, n.lender);
    let ours = world.sim(id).tribe == world.tribe.id && world.sim(id).bond.is_none() && world.sim(lender).bond.is_none() && !bondage::family(world, id, lender);
    if ours && world.tribe.chief != Some(id) {
        // What is written down is soon settled.
        let written = enforced(world, world.tribe.id);
        let heard = (HEARD + written).min(1.0);
        // With more kinds of case, the debtor answers for it before a judge (see `wrongs`).
        if world.interest_rng.gen_bool(heard as f64) {
            use crate::crime::Verdict;
            let v = if crate::wrongs::on(world) { crate::wrongs::debt_case(world, lender, id, written) } else { Verdict::Convicted };
            if let Verdict::Waiting(_) = v {
                // Keep the note on the books until judgment. An estate may pay it in the meantime.
                v.then(world, move |world, v| {
                    let Some(i) = world.credit.notes.iter().position(|x| x.debtor == id && x.lender == lender && x.since == n.since) else { return };
                    let note = world.credit.notes.remove(i);
                    if let Some(left) = ordered(world, note, age, v == Verdict::Convicted) { world.credit.notes.insert(i, left); }
                    else if age < GIVEN_UP { learn(world, false); }
                });
                return Some(n);
            }
            return ordered(world, n, age, v == Verdict::Convicted);
        }
    }
    ordered(world, n, age, false)
}

fn ordered(world: &mut World, mut n: Note, age: u32, collect: bool) -> Option<Note> {
    if collect {
        let (id, lender) = (n.debtor, n.lender);
        let before = n.owed;
        pays(world, &mut n, Some(SPARED));
        vouched(world, &mut n);
        world.stats.interest.ordered += (n.owed < before) as u32;
        if n.owed <= tabs::NOTHING {
            return None;
        }
        if n.owed >= TAKES_LAND && farm::household(world, lender).is_some() {
            take_land(world, &mut n);
        }
        if world.cfg.bondage && n.owed >= TAKES_THEM && bondage::could_be_bound(world, id) && bondage::could_hold(world, lender) {
            return take_them(world, n);
        }
    }
    if n.owed <= tabs::NOTHING {
        return None;
    }
    if age >= GIVEN_UP {
        default(world, n);
        return None;
    }
    Some(n)
}

/// Whoever someone follows pays the rest for them, if there is enough in the store they keep, and is owed it instead.
fn vouched(world: &mut World, n: &mut Note) {
    let patron = camp::leader_of(world, n.debtor);
    if n.house.is_some() || n.owed <= tabs::NOTHING || patron == n.debtor || patron == n.lender || !world.sim(patron).alive {
        return;
    }
    let price = coin::at_the_door(world, n.lender);
    let food = (n.owed / price).min(brewing::spare(world, patron).1).max(0.0);
    world.sim_mut(patron).store -= food;
    world.sim_mut(n.debtor).debt += food;
    if world.cfg.household_stores {
        // It goes home with the rest of their food, and not in with the seed.
        crate::household::put(world, n.lender, food);
    } else {
        farm::add_grain(world.sim_mut(n.lender), food, farm::WILD_SEED);
    }
    n.owed -= food * price;
    world.stats.interest.vouched += (food * price) as f64;
}

/// A lender takes someone who can't pay to work it off, unless custom won't have it.
fn take_them(world: &mut World, n: Note) -> Option<Note> {
    if nobility::lets_off(world) {
        world.stats.interest.let_off += 1;
        lost(world, Lender::Neighbour, n.owed);
        learn(world, true);
        return None;
    }
    if bondage::bind(world, n.debtor, n.lender, bondage::Kind::Debt, n.owed) {
        world.stats.interest.bound += 1;
        let text = format!("{} had borrowed {:.1} coin from {} at {:.0} in the hundred, could not pay the {:.1} it had come to, and was bound to work it off", person(n.debtor), world.coins(n.lent), person(n.lender), 100.0 * n.rate, world.coins(n.owed));
        world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
    }
    None
}

/// A lender takes a plot for every so much they are owed, but never someone's last.
fn take_land(world: &mut World, n: &mut Note) {
    let mut taken = 0;
    while n.owed >= TAKES_LAND && world.sim(n.debtor).fields.iter().map(|f| f.plots).sum::<u32>() > 1 {
        let fields = &world.sim(n.debtor).fields;
        let Some(k) = (0..fields.len()).min_by_key(|&k| (fields[k].sown.is_some(), k)) else { break };
        let price = writing::plot(world, world.sim(n.debtor).camp);
        let piece = farm::carve(world, n.debtor, k, 1);
        farm::hand_over(world, n.lender, piece);
        n.owed = (n.owed - price).max(0.0);
        taken += 1;
    }
    if taken > 0 {
        world.stats.interest.plots += taken;
        violence::resent(world, n.debtor, n.lender, TAKEN, Cause::Usury);
    }
}

/// A lender gives up on someone, and tells everybody.
fn default(world: &mut World, n: Note) {
    lost(world, Lender::Neighbour, n.owed);
    learn(world, true);
    let tribe = world.tribe.id;
    reputation::defaulted(world, tribe, n.debtor);
    let s = world.sim_mut(n.debtor);
    s.infamy += DISGRACE * (1.0 - s.infamy);
    violence::resent(world, n.lender, n.debtor, UNPAID, Cause::Unpaid);
    if n.owed >= BAD_LOSS {
        let whose = if n.house.is_some() { ", who heads a merchant house," } else { "" };
        let text = format!("{} never saw the {:.1} coin again that they had lent {}{whose} at {:.0} in the hundred. It had come to {:.0} by then", person(n.lender), world.coins(n.lent), person(n.debtor), 100.0 * n.rate, world.coins(n.owed));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
}

/// Someone pays what they can in coin, and with food beyond so many months of it for all at their table, at what
/// it goes for.
fn pays(world: &mut World, n: &mut Note, months: Option<f32>) {
    if let Some(h) = n.house {
        let g = &mut world.guilds[h as usize];
        let coin = n.owed.min(g.coffer).max(0.0);
        g.coffer -= coin;
        // What it borrowed was never its own.
        g.profit -= coin.min((n.owed - n.lent).max(0.0));
        banking::move_marks(world, Holder::House(h as usize), Holder::Person(n.lender), coin, None);
        world.sim_mut(n.lender).coin += coin;
        world.stats.guilds.coin_traded += coin;
        n.owed -= coin;
        return;
    }
    let (id, lender) = (n.debtor, n.lender);
    n.owed -= guilds::settle(world, id, lender, n.owed);
    let Some(months) = months.filter(|_| n.owed > tabs::NOTHING) else { return };
    let price = coin::at_the_door(world, lender);
    let s = world.sim(id);
    let (keeps, seed) = (months * writing::need_of_all(world, id), s.seed);
    let grain = (n.owed / price).min(s.grain - keeps - farm::seed_for(s)).max(0.0);
    let store = (n.owed / price - grain).min(s.store - keeps).max(0.0);
    let s = world.sim_mut(id);
    s.grain -= grain;
    s.store -= store;
    let keeper = crate::household::owner(world, lender);
    let keeps = crate::household::keeps(world, keeper);
    let l = world.sim_mut(lender);
    farm::add_grain(l, grain, seed);
    // What followers put in a store is their patron's.
    if keeps { world.sim_mut(keeper).store += store } else { farm::add_grain(l, store, farm::WILD_SEED) }
    n.owed -= (grain + store) * price;
}

/// What someone owes their neighbours.
pub(crate) fn owed(world: &World, id: SimId) -> f32 {
    let owed = world.credit.notes.iter().filter(|n| n.debtor == id && n.house.is_none()).map(|n| n.owed).sum();
    if crate::banking::on(world) { owed + crate::banking::owed(world, id) } else { owed }
}

/// A chief strikes off what someone owes their neighbours. Returns whom, and how much.
pub(crate) fn strike_off(world: &mut World, id: SimId) -> Vec<(SimId, f32)> {
    let gone: Vec<Note> = world.credit.notes.iter().filter(|n| n.debtor == id && n.house.is_none()).copied().collect();
    world.credit.notes.retain(|n| n.debtor != id || n.house.is_some());
    for n in &gone {
        lost(world, Lender::Neighbour, n.owed);
    }
    gone.into_iter().map(|n| (n.lender, n.owed)).collect()
}

/// Neighbours whom someone dead owed have it out of what they left. Returns how much that was.
pub(crate) fn from_estate(world: &mut World, dead: SimId) -> f32 {
    let mut paid = 0.0;
    for k in 0..world.credit.notes.len() {
        let mut n = world.credit.notes[k];
        if n.debtor == dead && n.lender != dead && n.house.is_none() && world.sim(n.lender).alive {
            let before = n.owed;
            pays(world, &mut n, Some(0.0));
            paid += before - n.owed;
            world.credit.notes[k] = n;
        }
    }
    if paid > 0.0 {
        world.credit.notes.retain(|n| n.debtor != dead || n.owed > tabs::NOTHING);
    }
    paid
}

/// What is owed on such loans now, and the going rate on average over all markets.
pub(crate) fn now(world: &World) -> (f32, f32) {
    let rates = &world.credit.rates;
    (world.credit.notes.iter().fold(0.0, |all, n| all + n.owed), rates.values().fold(0.0, |all, r| all + r) / rates.len().max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::{self, Tech};
    use crate::trade::{Market, Prices};

    /// Two peoples who know coins, each in a village with a market, and the first of them active.
    fn world() -> (World, Vec<SimId>) {
        let (mut w, a, b) = guilds::tests::world(12);
        (w.cfg.interest_rates, w.cfg.reputation, w.cfg.coin_first) = (true, true, true);
        for &id in a.iter().chain(&b) {
            w.sim_mut(id).knows |= tech::with(&[Tech::Coinage]);
            (w.sim_mut(id).mother, w.sim_mut(id).father) = (None, None);
            w.sim_mut(id).homes.clear();
        }
        for t in 0..2 {
            let (cell, tribe) = (w.tribes[t].cells[0], w.tribes[t].id);
            w.markets.push(Market { cell, tribe, people: 12, deals: 0, food: 0.0 });
            w.prices.insert(cell, Prices::USUAL);
        }
        w.activate(0);
        (w, a)
    }

    fn field(plots: u32, titled: bool) -> farm::Field {
        farm::Field { cell: 0, plots, sown: Some(1), growth: 1.0, seed: 0.3, density: 1.0, manure: 0.0, soil: None, titled, fallow: 0, sow_again: None, kind: Default::default() }
    }

    fn patient(w: &mut World, id: SimId, how: f32) {
        let t = &mut w.sim_mut(id).traits;
        t.set(Trait::ParentalInvestment, how);
        t.set(Trait::Tradition, how);
        t.set(Trait::Ambition, 100.0 - how);
    }

    /// Someone with coin to lend, and someone who asks for it, whatever the odds.
    fn lend(w: &mut World, lender: SimId, id: SimId) -> Option<Note> {
        borrow(w, &[lender], id, 2.0, 0, None);
        w.credit.notes.last().copied()
    }

    #[test]
    fn loans_are_dear_where_coins_are_scarce_and_people_hungry() {
        let usual = tends_to(1.0, 0.1, 0.1, 0.5);
        assert!((usual - USUAL).abs() < 1e-5);
        assert!(tends_to(2.0, 0.1, 0.1, 0.5) > 1.9 * usual && tends_to(0.5, 0.1, 0.1, 0.5) < 0.6 * usual);
        assert!(tends_to(1.0, 0.1, 0.4, 0.5) > usual && tends_to(1.0, 0.4, 0.1, 0.5) < usual, "for those who want it and have it to lend");
        assert!(tends_to(1.0, 0.1, 0.1, 0.8) > usual, "and where nobody can wait");
        assert_eq!((tends_to(4.0, 0.0, 1.0, 1.0), tends_to(0.5, 50.0, 0.0, 0.1)), (MOST, LEAST));
        // Each market has a rate of its own, which takes a while to get there.
        let (mut w, _) = world();
        w.activate(0);
        let (rich, poor) = (w.markets[0].cell, w.markets[1].cell);
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).coin = 4.0;
        }
        w.prices.get_mut(&rich).expect("a price").coin = 0.6;
        w.prices.get_mut(&poor).expect("a price").coin = 2.5;
        let mut before = (USUAL, USUAL);
        for _ in 0..24 {
            markets(&mut w);
            let now = (going(&w, rich), going(&w, poor));
            assert!(now.0 < before.0 && now.1 > before.1);
            before = now;
        }
        assert!(before.0 < 0.1 && before.1 > 0.4, "{before:?}");
    }

    #[test]
    fn a_lender_goes_by_name_land_debts_and_what_is_written_down() {
        let (mut w, m) = world();
        let tribe = w.tribe.id;
        let rate = |w: &World, id: SimId| asks(w, m[0], id, 1.0).expect("a loan");
        let plain = rate(&w, m[1]);
        assert!(plain > going(&w, w.sim(m[0]).camp), "nobody is quite safe");
        // Land, more so with a title to it.
        w.sim_mut(m[2]).fields.push(field(3, false));
        w.sim_mut(m[3]).fields.push(field(3, true));
        assert!(rate(&w, m[3]) < rate(&w, m[2]) && rate(&w, m[2]) < plain);
        // Kin with land pay hardly more than the going rate.
        (w.sim_mut(m[0]).mother, w.sim_mut(m[3]).mother) = (Some(m[9]), Some(m[9]));
        assert!(rate(&w, m[3]) - USUAL < 0.02);
        // What they owe already.
        w.credit.notes.push(Note { debtor: m[2], lender: m[8], house: None, lent: 5.0, owed: 5.0, rate: 0.2, since: 0 });
        assert!(rate(&w, m[2]) > plain);
        // A good name, and a bad one.
        for _ in 0..10 {
            reputation::paid_back(&mut w, tribe, m[4]);
        }
        reputation::defaulted(&mut w, tribe, m[5]);
        assert!(rate(&w, m[4]) < plain && rate(&w, m[5]) > plain);
        // Records and law.
        w.cfg.writing = true;
        w.tribe.records = 1.0;
        let written = rate(&w, m[1]);
        assert!(written < plain);
        (w.cfg.civic, w.cfg.advanced_tech) = (true, true);
        w.tribe.arts.law = Some(civic::Law { since: 0, by: m[0], harsh: 0.5 });
        assert!(rate(&w, m[1]) < written);
    }

    #[test]
    fn nobody_lends_to_those_with_a_ruined_name_at_any_price() {
        let (mut w, m) = world();
        let tribe = w.tribe.id;
        for _ in 0..4 {
            assert!(asks(&w, m[0], m[1], 1.0).is_some() || reputation::trusted(&w, w.tribe.id, m[1]) < 0.7);
            reputation::defaulted(&mut w, tribe, m[1]);
        }
        assert_eq!(asks(&w, m[0], m[1], 1.0), None);
        w.sim_mut(m[0]).coin = 9.0;
        w.sim_mut(m[1]).starvation = 0.9;
        assert_eq!((lend(&mut w, m[0], m[1]), w.stats.interest.refused), (None, [0, 0, 1]));
        // Nor to those who are up to their ears in debt, with nothing to show for it.
        w.sim_mut(m[2]).debt = 9.0;
        assert_eq!(asks(&w, m[0], m[2], 1.0), None);
    }

    #[test]
    fn the_patient_lend_and_those_who_cannot_wait_borrow() {
        let (mut w, m) = world();
        patient(&mut w, m[0], 90.0);
        patient(&mut w, m[1], 10.0);
        assert!(patience(w.sim(m[0])) > 0.85 && patience(w.sim(m[1])) < 0.15);
        assert!(bears(&w, m[1], false) > bears(&w, m[2], false) && bears(&w, m[0], false) < bears(&w, m[2], false));
        assert_eq!((wants(&w, m[1]), wants(&w, m[0]), wants(&w, m[2])), (Some((TREAT, 1, None)), None, None));
        w.sim_mut(m[2]).starvation = 0.8;
        assert!(wants(&w, m[2]).is_some_and(|x| x.1 == 0) && bears(&w, m[2], false) > bears(&w, m[1], false), "the hungry most of all");
        w.sim_mut(m[2]).starvation = 0.0;
        for &id in &m[..3] {
            w.sim_mut(id).coin = 0.0;
        }
        // The impatient don't lend, however much they have.
        w.sim_mut(m[1]).coin = 20.0;
        w.sim_mut(m[0]).coin = 7.0;
        let coin: f32 = m.iter().map(|&id| w.sim(id).coin).sum();
        patient(&mut w, m[3], 5.0);
        (0..60).for_each(|_| month(&mut w));
        let n = w.credit.notes.iter().find(|n| n.debtor == m[3]).expect("a loan");
        assert!(w.credit.notes.iter().all(|n| n.lender == m[0]) && n.rate > USUAL);
        assert!((m.iter().map(|&id| w.sim(id).coin).sum::<f32>() - coin).abs() < 1e-3);
        assert_eq!(w.chronicle.iter().filter(|e| e.text.contains("lent out coin for gain")).count(), 1);
    }

    #[test]
    fn a_loan_is_paid_back_with_interest() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).coin = 5.0;
        w.sim_mut(m[1]).starvation = 0.5;
        let n = lend(&mut w, m[0], m[1]).expect("a loan");
        assert_eq!((n.owed, w.sim(m[0]).coin, w.sim(m[1]).coin), (2.0, 3.0, 2.0));
        w.month += 6;
        collect(&mut w, &m);
        assert_eq!(w.credit.notes.len(), 1, "it isn't due yet");
        let owed = w.credit.notes[0].owed;
        assert!((owed - 2.0 * (1.0 + n.rate / 12.0)).abs() < 1e-4);
        w.sim_mut(m[1]).coin = 9.0;
        collect(&mut w, &m);
        assert!(w.credit.notes.is_empty() && w.sim(m[0]).coin > 5.0);
        assert!(reputation::name(&w, w.tribe.id, m[1]) > 0.0);
    }

    #[test]
    fn whoever_never_pays_has_a_worse_name_and_pays_more_the_next_time() {
        let (mut w, m) = world();
        let before = asks(&w, m[4], m[1], 1.0).expect("a loan");
        w.credit.notes.push(Note { debtor: m[1], lender: m[0], house: None, lent: 1.0, owed: 1.0, rate: 0.3, since: 0 });
        w.month = GIVEN_UP;
        w.cfg.bondage = false;
        collect(&mut w, &m);
        assert!(w.credit.notes.is_empty() && w.stats.interest.defaults[Lender::Neighbour as usize] == 1);
        assert!(reputation::name(&w, w.tribe.id, m[1]) < -0.2 && w.sim(m[0]).grudges.iter().any(|g| g.against == m[1]));
        assert!(asks(&w, m[4], m[1], 1.0).is_none_or(|r| r > before));
    }

    #[test]
    fn a_debtor_loses_their_land_and_then_their_freedom() {
        let (mut w, m) = world();
        (w.cfg.bondage, w.cfg.hierarchy, w.cfg.writing) = (true, false, true);
        w.tribe.records = 1.0;
        w.sim_mut(m[1]).fields.push(field(3, true));
        w.credit.notes.push(Note { debtor: m[1], lender: m[0], house: None, lent: 6.0, owed: 9.0, rate: 0.5, since: 0 });
        w.month = OVERDUE;
        for _ in 0..12 {
            collect(&mut w, &m);
        }
        assert_eq!((w.stats.interest.plots, w.stats.interest.bound), (2, 1));
        assert!(w.sim(m[1]).bond.is_some_and(|b| b.holder == m[0]) && w.credit.notes.is_empty());
    }

    #[test]
    fn a_patron_pays_for_those_who_follow_them_and_a_chief_can_strike_debts_off() {
        let (mut w, m) = world();
        w.cfg.writing = true;
        w.tribe.records = 1.0;
        w.sim_mut(m[1]).patron = Some(m[2]);
        w.sim_mut(m[2]).store = 40.0;
        let note = |debtor: SimId| Note { debtor, lender: m[0], house: None, lent: 2.0, owed: 3.0, rate: 0.3, since: 0 };
        w.credit.notes = vec![note(m[1]), note(m[3])];
        w.month = OVERDUE;
        w.cfg.bondage = false;
        (0..12).for_each(|_| collect(&mut w, &m));
        assert_eq!(w.credit.notes.iter().map(|n| n.debtor).collect::<Vec<_>>(), [m[3]]);
        assert!(w.sim(m[1]).debt > 2.9 && w.sim(m[2]).store < 38.0 && w.stats.interest.vouched > 2.9);
        // Whoever has seen loans go bad asks for more.
        let before = asks(&w, m[0], m[4], 1.0).expect("a loan");
        (0..5).for_each(|_| learn(&mut w, true));
        assert!(asks(&w, m[0], m[4], 1.0).expect("a loan") > before);
        let gone = strike_off(&mut w, m[3]);
        assert!(gone.len() == 1 && gone[0].0 == m[0] && gone[0].1 > 3.0 && w.credit.notes.is_empty());
    }

    #[test]
    fn food_a_patron_pays_a_lender_does_not_spoil_the_seed() {
        for stores in [false, true] {
            let (mut w, m) = world();
            w.cfg.household_stores = stores;
            (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain, w.sim_mut(m[0]).seed) = (0.0, 5.0, 0.9);
            w.sim_mut(m[1]).patron = Some(m[2]);
            w.sim_mut(m[2]).store = 40.0;
            let mut n = Note { debtor: m[1], lender: m[0], house: None, lent: 2.0, owed: 3.0, rate: 0.3, since: 0 };
            vouched(&mut w, &mut n);
            let (paid, home) = (40.0 - w.sim(m[2]).store, crate::household::owner(&w, m[0]));
            assert!(paid > 0.0 && n.owed < 1e-3);
            let got = if stores { w.sim(home).store } else { w.sim(m[0]).grain - 5.0 };
            assert!((got - paid).abs() < 1e-4, "{got} of {paid}");
            assert_eq!(w.sim(m[0]).seed == 0.9, stores);
        }
    }

    #[test]
    fn under_a_written_law_a_debt_never_more_than_doubles() {
        let (mut w, m) = world();
        for law in [false, true] {
            (w.cfg.civic, w.cfg.advanced_tech) = (law, law);
            w.tribe.arts.law = Some(civic::Law { since: 0, by: m[0], harsh: 0.5 });
            w.credit.notes = vec![Note { debtor: m[1], lender: m[0], house: None, lent: 1.0, owed: 1.9, rate: 1.0, since: w.month }];
            (0..3).for_each(|_| collect(&mut w, &m));
            assert_eq!(w.credit.notes[0].owed > 2.0, !law);
        }
    }

    #[test]
    fn people_hate_usurers_and_the_mild_ask_less_of_their_own() {
        let (mut w, m) = world();
        for (id, rate) in [(m[1], 0.3), (m[2], 1.2)] {
            lent(&mut w, Lender::Neighbour, m[0], id, 2.0, rate);
        }
        let sore = |w: &World, id: SimId| w.sim(id).grudges.iter().any(|g| g.against == m[0] && g.cause == Cause::Usury);
        assert!(!sore(&w, m[1]) && sore(&w, m[2]) && w.sim(m[2]).grievance > 0.0);
        w.cfg.belief = true;
        let mut customs = w.tribe.customs;
        customs[crate::culture::HARSHNESS] = 0.0;
        let before = asks(&w, m[0], m[3], 1.0).expect("a loan");
        let faith = belief::found(&mut w, 0, customs, None);
        w.faiths[faith as usize - 1].tenets[crate::culture::HARSHNESS] = Some(0.0);
        for &id in &[m[0], m[3]] {
            (w.sim_mut(id).faith, w.sim_mut(id).norms[crate::culture::FAITH]) = (faith, 1.0);
        }
        let mild = asks(&w, m[0], m[3], 1.0).expect("a loan");
        assert!(((1.0 + mild) * (1.0 + USUAL) - (1.0 + before) * (1.0 + (1.0 - BRETHREN) * USUAL)).abs() < 1e-4, "and still more than nothing for the risk");
        assert!((asks(&w, m[0], m[4], 1.0).expect("a loan") - before).abs() < 1e-4, "but not of others");
    }

    #[test]
    fn a_merchant_house_borrows_to_trade_with_and_pays_out_of_its_chest() {
        let (mut w, m) = world();
        let g = guilds::form(&mut w, GuildKind::Merchant, m[1], &[m[2]]);
        w.activate(0);
        w.activate(0);
        (w.guilds[g].coffer, w.guilds[g].deals, w.guilds[g].profit) = (3.0, 5, 9.0);
        w.sim_mut(m[0]).coin = 12.0;
        assert_eq!(wants(&w, m[1]), Some((STAKE, 2, Some(g as u32))));
        borrow(&mut w, &[m[0]], m[1], STAKE, 2, Some(g as u32));
        assert_eq!((w.guilds[g].coffer, w.sim(m[0]).coin, w.credit.notes.len()), (7.0, 8.0, 1));
        w.guilds[g].coffer = 20.0;
        w.month += 3;
        collect(&mut w, &m);
        assert!(w.credit.notes.is_empty() && w.sim(m[0]).coin > 12.0 && w.guilds[g].profit < 9.0);
    }

    #[test]
    fn innkeepers_and_houses_ask_for_what_a_loan_is_worth() {
        // A house lets nobody pay later whom it doesn't trust, and what they owe it grows.
        let (mut w, m) = world();
        let tribe = w.tribe.id;
        let g = guilds::form(&mut w, GuildKind::Merchant, m[0], &[m[2]]);
        w.guilds[g].coffer = 10.0;
        let h = g as u32;
        assert_eq!(guilds::credit(&w, h, m[1]), 0.0, "too dear for someone with nothing");
        w.sim_mut(m[1]).fields.push(field(4, true));
        assert!(guilds::credit(&w, h, m[1]) > 0.0);
        w.sim_mut(m[3]).fields.push(field(4, true));
        reputation::defaulted(&mut w, tribe, m[3]);
        reputation::defaulted(&mut w, tribe, m[3]);
        reputation::defaulted(&mut w, tribe, m[3]);
        assert_eq!(guilds::credit(&w, h, m[3]), 0.0);
        w.sim_mut(m[1]).coin = 0.0;
        guilds::charge(&mut w, h, m[1], 1.0);
        guilds::month(&mut w);
        assert!(w.guilds[g].loans[0].owed > 1.0 && w.stats.interest.interest[Lender::House as usize] > 0.0);
        // The same drink costs more on the slate of someone who never pays.
        let owed = |w: &mut World, id: SimId| {
            assert!(tabs::drinks(w, id, m[4], 0.1));
            tabs::owed_to(w, m[4])
        };
        reputation::defaulted(&mut w, tribe, m[6]);
        let good = owed(&mut w, m[5]);
        let both = owed(&mut w, m[6]);
        assert!(good > 0.1 && both - good > good);
    }
}
