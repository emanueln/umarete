//! Bondage: people owned, and people bound for a debt or a fine.
//!
//! Captives of war are slaves, for good unless somebody ransoms or frees them or
//! they get away. Those who can't pay what they owe, or sell themselves in a
//! famine, work for whoever fed them until it is paid off, and so do thieves who
//! can't make good what they took. A man may keep women he owns as concubines,
//! apart from his wives; their children are born free. Slaves may marry each other
//! and stay slaves, and where custom holds with it so are their children. The bound work their
//! holder's fields, herds, walls and monuments before the holder's own family
//! does, and eat from the same granary. Holders sell slaves when they are short
//! and sometimes free them; the bound run away, and where there are many of
//! them and they are treated harshly, they rise, all together: enough of them who
//! win take land and become a people of their own.
//!
//! `Sim::bond` says what binds someone. `bound_until` and `patron` follow it, so
//! the rest of the simulation need only ask `Sim::is_bound`. Everything here is
//! decided on draws of its own (`World::bondage_rng`).

use crate::banking::{self, Holder};
use crate::camp;
use crate::crews;
use crate::crime;
use crate::culture;
use crate::farm;
use crate::food;
use crate::guilds;
use crate::genes::Trait;
use crate::herds;
use crate::intertribal;
use crate::market;
use crate::marriage;
use crate::maths::{Maths, pick};
use crate::mining;
use crate::money;
use crate::outcasts;
use crate::rest;
use crate::servants;
use crate::nobility;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::social;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::tongue;
use crate::trade;
use crate::urban;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::worth;
use crate::world::{ChronicleKind, World, people, person};
use crate::{belief, writing};
use rand::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Taken in war: owned, until ransomed, freed or gone.
    Slave,
    /// Working off what they owe, or were fed in a famine.
    Debt,
    /// Working off what they stole and couldn't give back.
    Penal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bond {
    pub kind: Kind,
    pub holder: SimId,
    /// Food still to be worked off. Nothing for slaves.
    pub owed: f32,
    /// The month it began, or they were last sold.
    pub since: u32,
}

/// What came of it all, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub enslaved_war: u32,
    /// War captives that peoples who keep no stores took in as their own.
    pub taken_in: u32,
    pub debt_bound: u32,
    pub penal_bound: u32,
    pub self_indentured: u32,
    pub concubines_taken: u32,
    /// Children born to a concubine and her owner.
    pub concubine_births: u32,
    /// Slaves who married each other, and children who were slaves from birth.
    pub slave_marriages: u32,
    pub born_bound: u32,
    pub sold_home: u32,
    pub sold_abroad: u32,
    /// What was paid for them, in food.
    pub sale_food: f32,
    /// Debts and fines worked off.
    pub freed_debt: u32,
    pub freed_manumitted: u32,
    /// Freed as the mother of a child of an owner who died, was carried off or was bound.
    pub freed_widowed: u32,
    pub escapes_home: u32,
    pub escapes_wild: u32,
    pub escapes_caught: u32,
    pub revolts: u32,
    pub revolts_won: u32,
    /// Tribes founded by those who won.
    pub revolts_freed_tribes: u32,
    /// Deaths in revolts and the reprisals after them, on either side.
    pub revolt_deaths: u32,
    /// Adult-months the bound put into fields and herds, and walls, monuments and drains.
    pub field_work: f32,
    pub forced_work: f32,
}

/// Longest anyone works off a debt or a fine, in months.
const LONGEST: u32 = 120;
/// Debt at which a creditor takes the debtor instead, and where custom is harsh.
const DEFAULT: f32 = 3.0;
const DEFAULT_HARSH: f32 = 2.5;
const HARSH: f32 = 0.6;
/// How hungry someone is before they sell themselves, their monthly chance of it
/// at the very worst, what they are given and what they owe for it.
const DESPERATE: f32 = 0.65;
const SELL_SELF: f64 = 0.4;
const FAMINE_FOOD: f32 = 1.5;
const FAMINE_DEBT: f32 = 2.5;
/// What a household has put by, beyond a month's food, to take someone in for it.
const WEALTHY: f32 = 6.0;
/// Shortfall in a thief's restitution that is worth holding them for.
const FINE: f32 = 1.0;
/// Less than this left to pay is nothing.
const PAID_UP: f32 = 1e-3;

/// Food a month's work in the holder's fields, at their walls or down a mine takes off a debt,
/// and a month's foraging where the network pools it.
pub(crate) const WORKED_OFF: f32 = 0.30;
const FORAGED_OFF: f32 = 0.10;

/// Age from which a woman may be kept as a concubine, and until which a man looks
/// for one among those he owns: 18 and 38 years after birth.
const CONCUBINE_AGE: u32 = 18 * 12 + ages::BIRTH;
const CONCUBINE_UNTIL: u32 = 38 * 12 + ages::BIRTH;
/// Most concubines anyone keeps, however high they stand.
const MOST_CONCUBINES: usize = 4;
/// Monthly chance, at full libido, that a man takes a concubine he could have.
const TAKE_RATE: f64 = 0.1;
/// What a concubine's child is born with, next to a wife's.
const CONCUBINE_CHILD: f32 = 0.9;

/// Monthly chance that an unmarried slave marries another of the same holder, and
/// how much less often it is one held elsewhere in reach.
const PAIR_RATE: f64 = 0.15;
const PAIR_APART: f64 = 0.5;

/// Chance that one of the conquered is enslaved, what a custom of slavery adds to
/// it, the age from which nobody is, and the most, as a share of the adults.
const ENSLAVED: f32 = 0.25;
const ENSLAVED_SLAVERS: f32 = 0.55;
pub(crate) const TOO_OLD: u32 = 42 * 12;
const MOST_ENSLAVED: f32 = 0.75;
/// How far custom must favour slavery for a tribe to go to war for slaves.
const SLAVERS: f32 = 0.45;
/// Raiders it then takes to bring each captive home, and the most they bring,
/// without a warband and with one.
const SLAVERS_PER_CAPTIVE: usize = 2;
const MOST_RAIDED: usize = 3;
/// How much sooner each of the beaten is taken in a fight for land where custom
/// favours slavery most, and the age until which they are where it does at all.
const FIELD_SLAVERS: f64 = 0.4;
const FIELD_AGE: u32 = 35 * 12;
/// How often a holder who would let a captive serving out their time go for a
/// ransom lets a slave go, and how much of that custom that favours slavery takes away.
const RANSOMED: f32 = 0.15;
const NOT_FOR_RANSOM: f32 = 0.8;

/// What a slave in their prime is worth, in food, and the least share of it.
pub(crate) const PRICE: f32 = 6.0;
const LEAST_WORTH: f32 = 0.67;
/// A holder this short of food, or this far in debt, would sell.
const SHORT: f32 = 1.5;
const SELL_RATE: f64 = 0.15;
const SELL_ABROAD_RATE: f64 = 0.05;
/// The same for one who isn't short of anything, but has slaves to spare.
const SELL_SPARE_RATE: f64 = 0.01;
/// Food a buyer keeps after paying, and for each they hold already; and the most they hold.
const BUYER_KEEPS: f32 = 2.0;
const KEEP_EACH: f32 = 1.0;
const MOST_HELD: usize = 8;
/// How a sale warms relations between tribes.
const TRADE_WARMTH: f32 = 0.03;

/// Generosity and years of service it takes to be set free, the harshness of
/// custom that rules it out, how often it happens and how it is thought of.
const GENEROUS: f32 = 60.0;
const LENIENT: f32 = 0.5;
const LONG_SERVED: u32 = 8 * 12;
const MANUMIT_RATE: f64 = 0.02;
/// The same where owner and slave share a faith and the owner is devout.
const MANUMIT_BRETHREN: f64 = 0.05;
const MANUMIT_PRESTIGE: f32 = 2.0;

/// Plots a household works for each of the bound beyond what feeds them.
pub const SURPLUS_PLOTS: f32 = 1.5;
/// Share of their free time the bound are kept at walls, monuments and drains.
const TOIL_SHARE: f32 = 0.8;
/// Hunger to which they are worked for it, and where custom is cruel.
const TOIL_RESERVE: f32 = rest::TRAIN_RESERVE;
const TOIL_CRUEL: f32 = 0.1;
const CRUEL: f32 = 0.75;

/// Monthly chance someone bound tries to get away, and what adds to it.
const RUN_RATE: f32 = 0.0015;
const RUN_HUNGER: f32 = 0.03;
const RUN_HARSH: f32 = 0.004;
const RUN_BEATEN: f32 = 0.015;
const RUN_UNWATCHED: f32 = 0.005;
/// And for those lately sent down a mine: they have little left to lose.
const RUN_MINED: f32 = 0.008;
/// The same for someone made to sell their company in a house.
const RUN_SOLD: f32 = 0.015;
/// How much less those run who are working off a debt, those with a husband or
/// wife here, and mothers of small children.
const RUN_MARRIED: f32 = 0.3;
const RUN_DEBTOR: f32 = 0.3;
const RUN_MOTHER: f32 = 0.05;
/// Chance of getting away, less where custom is harsh.
const RUN_SUCCESS: f32 = 0.7;
const RUN_HUNTED: f32 = 0.35;
/// Chance that someone caught is killed, where custom is cruel.
const KILLED_CAUGHT: f64 = 0.2;

/// How many bound adults it takes to rise, and what share of a tribe's adults.
const REVOLT_LEAST: usize = 4;
const REVOLT_SHARE: f32 = 0.12;
/// How many it takes where custom is harsh, whatever their share.
const REVOLT_HARSH: usize = 6;
const REVOLT_RATE: f32 = 0.003;
/// How much likelier it is when all of them have lately been down a mine.
const REVOLT_MINED: f32 = 1.5;
/// People who break free together, children included, who can found a tribe.
const FREE_PEOPLE: usize = 12;
/// Share of the free who are at hand to stop them.
const AT_HAND: f64 = 0.3;
/// What nothing to lose adds to the rebels' strength.
const DESPERATION: f32 = 1.25;
/// Chance of dying in it for the losers and the winners.
const REVOLT_LOST: f64 = 0.2;
const REVOLT_WON: f64 = 0.07;
/// Food victorious rebels carry off per freed person, from stores and granaries.
const REBEL_CARRY: f32 = 3.0;

// ---- The bond itself ----

/// Whether someone is owned, rather than working something off.
pub fn is_slave(s: &Sim) -> bool {
    s.bond.is_some_and(|b| b.kind == Kind::Slave)
}

/// Whether someone is put to work for whoever holds them, before the holder's own
/// household does any: anyone bound but a concubine.
pub fn toils(s: &Sim) -> bool {
    s.bond.is_some() && s.concubine_of.is_none() && s.is_adult()
}

/// Whom a woman has children with: her husband, or else the man who keeps her.
pub fn mate(world: &World, s: &Sim) -> Option<SimId> {
    if world.cfg.bondage { s.partner.or(s.concubine_of) } else { s.partner }
}

/// Whom each holder has held since the month began, so that nobody has to go through everyone bound anywhere
/// to find their own.
#[derive(Default)]
pub(crate) struct Holdings {
    /// Whether someone has held anybody, which few have.
    ever: Vec<bool>,
    whom: std::collections::HashMap<SimId, Vec<SimId>>,
}

impl Holdings {
    fn note(&mut self, holder: SimId, id: SimId) {
        if self.ever.len() <= holder as usize {
            self.ever.resize(holder as usize + 1, false);
        }
        self.ever[holder as usize] = true;
        let whom = self.whom.entry(holder).or_default();
        if !whom.contains(&id) {
            whom.push(id);
        }
    }
}

/// Note who holds whom as a month begins; from then on `bind` and `hand_over` do.
pub(crate) fn count_held(world: &mut World) {
    let mut holdings = Holdings::default();
    for &id in &world.bound {
        if let Some(bond) = world.sim(id).bond {
            holdings.note(bond.holder, id);
        }
    }
    world.holdings = holdings;
}

/// Those among the bound whom any of these could hold, in the order they were bound.
fn held_among(world: &World, holders: impl Iterator<Item = SimId>) -> Vec<SimId> {
    if world.bound.is_empty() {
        return Vec::new();
    }
    // Between months anyone may be put in anyone's hands.
    if !world.is_stepping() {
        return world.bound.clone();
    }
    let known = &world.holdings;
    let mut whom: Vec<SimId> = Vec::new();
    for h in holders {
        if known.ever.get(h as usize) == Some(&true) {
            whom.extend(known.whom.get(&h).into_iter().flatten());
        }
        debug_assert!(world.bound.iter().all(|b| world.sim(*b).bond.is_none_or(|x| x.holder != h) || whom.contains(b)), "{h} holds someone nobody noted");
    }
    if whom.is_empty() { whom } else { world.bound.iter().copied().filter(|id| whom.contains(id)).collect() }
}

/// Everyone someone holds, children among them included, in the order they were bound.
pub fn held_by(world: &World, holder: SimId) -> impl Iterator<Item = SimId> + '_ {
    held_among(world, std::iter::once(holder)).into_iter().filter(move |&id| {
        let s = world.sim(id);
        s.alive && s.bond.is_some_and(|b| b.holder == holder)
    })
}

/// The bound adults who work for a household and live by it. Not concubines, and
/// nobody who is one of the household's own.
pub fn workers(world: &World, head: SimId) -> Vec<SimId> {
    let h = world.sim(head);
    let held = held_among(world, std::iter::once(head).chain(marriage::mates(h)));
    if held.is_empty() {
        return held;
    }
    let ours = |id: SimId| id == head || marriage::married(h, id);
    let works = |&id: &SimId| {
        let s = world.sim(id);
        s.alive
            && s.is_adult()
            && s.concubine_of.is_none()
            && !ours(id)
            && !servants::indoors(world, id)
            && s.bond.is_some_and(|b| ours(b.holder))
            && camp::within_reach(world, id, head)
    };
    held.into_iter().filter(works).collect()
}

/// Whoever eats from a household's granary for being bound to it: its workers,
/// its concubines and the children it holds, with their own small children. A
/// bound man's children eat with their mother, unless she is gone.
pub fn dependents(world: &World, head: SimId) -> Vec<SimId> {
    let h = world.sim(head);
    let held = held_among(world, std::iter::once(head).chain(marriage::mates(h)));
    if held.is_empty() {
        return held;
    }
    let ours = |id: SimId| id == head || marriage::married(h, id);
    let fed = |&id: &SimId| {
        let s = world.sim(id);
        s.alive && !ours(id) && s.bond.is_some_and(|b| ours(b.holder)) && camp::within_reach(world, id, head)
    };
    // Whether a child's mother is held here too, or isn't there to feed them.
    let with_us = |child: SimId| {
        world.sim(child).mother.is_none_or(|m| {
            let m = world.sim(m);
            !m.alive || m.tribe != h.tribe || m.bond.is_some_and(|b| ours(b.holder))
        })
    };
    let mut all: Vec<SimId> = held.into_iter().filter(fed).collect();
    for i in 0..all.len() {
        for child in farm::young(world, all[i]) {
            if !all.contains(&child) && with_us(child) {
                all.push(child);
            }
        }
    }
    all
}

/// Who a household's work is shared among: the bound, then the household itself.
pub fn with_workers(world: &World, adults: &[SimId]) -> Vec<SimId> {
    let mut all = adults.to_vec();
    all.extend(workers(world, adults[0]));
    all
}

/// Everyone in any tribe who follows someone.
fn followers(world: &World, id: SimId) -> Vec<SimId> {
    let everywhere = std::iter::once(&*world.tribe).chain(&world.tribes).flat_map(|t| t.members.iter().copied());
    everywhere.filter(|&m| m != id && world.sim(m).alive && world.sim(m).patron == Some(id)).collect()
}

/// Someone follows `patron`, unless that would close a circle.
fn follow(world: &mut World, id: SimId, patron: Option<SimId>) {
    let patron = patron.filter(|&p| !social::would_cycle(world, id, p));
    world.sim_mut(id).patron = patron;
}

/// Someone pays what they can of a sum from their store, then their grain, and then their purse.
/// Returns how much that was.
fn pay(world: &mut World, from: SimId, to: SimId, sum: f32) -> f32 {
    let s = world.sim_mut(from);
    let store = sum.min(s.store).max(0.0);
    let grain = (sum - store).min(s.grain).max(0.0);
    s.store -= store;
    s.grain -= grain;
    let seed = s.seed;
    crate::household::put(world, to, store);
    farm::add_grain(world.sim_mut(to), grain, seed);
    store + grain + guilds::settle(world, from, to, sum - store - grain)
}

/// `holder` gets hold of someone in their tribe. Whoever followed or was held by
/// them passes to the holder, and what they had goes to a free spouse or else to
/// the holder. What they owed already is added to what they work off for their
/// creditor, or else paid from their food as far as it goes. The rest of that
/// food counts towards a debt or a fine: whoever can pay it all isn't bound.
/// Returns whether they are.
pub(crate) fn bind(world: &mut World, id: SimId, holder: SimId, kind: Kind, mut owed: f32) -> bool {
    if id == holder || !world.sim(id).alive || !world.sim(holder).alive || world.sim(holder).bond.is_some() {
        return false;
    }
    if kind == Kind::Slave && !room_for(world, holder, 1) {
        return false;
    }
    let creditor = Some(camp::leader_anytime(world, id)).filter(|&c| c != id && world.sim(c).alive);
    let debt = std::mem::take(&mut world.holdings_mut(id).debt);
    if kind != Kind::Slave && creditor == Some(holder) {
        owed += debt;
    } else {
        let paid = creditor.map_or(0.0, |c| pay(world, id, c, debt));
        world.stats.defaulted += debt - paid;
    }
    if kind != Kind::Slave {
        owed += claimed(world, id, holder);
        owed -= pay(world, id, holder, owed);
        if owed < PAID_UP {
            return false;
        }
    }
    settle_loans(world, id);
    part(world, id);
    for c in world.sim(id).concubines.clone() {
        if carries_on_his_line(world, c, id) {
            free(world, c);
            world.stats.bondage.freed_widowed += 1;
        }
    }
    for c in world.sim(id).concubines.clone() {
        part(world, c);
    }
    specialists::release(world, id);
    warbands::leave(world, id);
    guilds::leave(world, id);
    crews::leave(world, id);
    let above = world.sim(id).patron.filter(|&p| p != holder);
    for f in followers(world, id) {
        world.sim_mut(f).patron = if f == holder { above } else { Some(holder) };
    }
    // The holder may have been further down the same chain.
    if social::would_cycle(world, id, holder) {
        world.sim_mut(holder).patron = above.filter(|&p| !social::would_cycle(world, holder, p));
    }
    let incoming = 1 + (kind == Kind::Slave) as usize;
    for b in held_by(world, id).collect::<Vec<_>>() {
        if family(world, b, holder) || is_slave(world.sim(b)) && !room_for(world, holder, incoming) {
            let_go(world, b);
        } else if let Some(bond) = &mut world.sim_mut(b).bond {
            bond.holder = holder;
            world.holdings.note(holder, b);
        }
    }
    surrender(world, id, holder);
    let (month, camp) = (world.month, world.sim(holder).camp);
    let s = world.sim_mut(id);
    s.bond = Some(Bond { kind, holder, owed, since: month });
    s.bound_until = if kind == Kind::Slave { u32::MAX } else { month + LONGEST };
    s.patron = Some(holder);
    s.grievance = 0.0;
    s.protector = None;
    s.project = None;
    s.camp = camp;
    world.holdings.note(holder, id);
    if !world.bound.contains(&id) {
        world.bound.push(id);
    }
    true
}

/// What someone borrowed in food at the hearth of whoever is about to hold them,
/// which they work off with the rest.
fn claimed(world: &mut World, id: SimId, holder: SimId) -> f32 {
    let Some(mut loans) = world.food_loans.remove(&id) else { return 0.0 };
    let home = crate::household::hearth(world, holder);
    let mut sum = 0.0;
    loans.retain(|&lender, owed| {
        let theirs = lender == holder || world.sim(lender).alive && crate::household::hearth(world, lender) == home;
        sum += if theirs { *owed } else { 0.0 };
        !theirs
    });
    if !loans.is_empty() {
        world.food_loans.insert(id, loans);
    }
    sum
}

/// Whoever else lent someone food has what there is before they are bound, and
/// loses the rest. A holder doesn't answer for it.
fn settle_loans(world: &mut World, id: SimId) {
    for (lender, owed) in world.food_loans.remove(&id).into_iter().flatten() {
        let l = world.sim(lender);
        let near = l.alive && l.tribe == world.sim(id).tribe && camp::same(world, id, lender);
        let paid = if near { pay(world, id, lender, owed) } else { 0.0 };
        world.stats.defaulted += owed - paid;
    }
}

/// Whoever was working something off is their holder's from now on.
pub(crate) fn own(world: &mut World, id: SimId) {
    let s = world.sim_mut(id);
    if let Some(b) = &mut s.bond {
        (b.kind, b.owed) = (Kind::Slave, 0.0);
        s.bound_until = u32::MAX;
    }
}

/// What someone bound leaves: fields, grain, store, coin and animals.
fn surrender(world: &mut World, id: SimId, holder: SimId) {
    let free = |&p: &SimId| world.sim(p).alive && world.sim(p).bond.is_none() && world.sim(p).tribe == world.sim(id).tribe;
    let taker = marriage::spouses(world.sim(id)).into_iter().find(free).unwrap_or(holder);
    let s = world.sim_mut(id);
    let (fields, grain, seed) = (std::mem::take(&mut s.fields), std::mem::take(&mut s.grain), s.seed);
    let (herd, wool, store) = (std::mem::take(&mut s.herd), std::mem::take(&mut s.wool), std::mem::take(&mut s.store));
    let coin = std::mem::take(&mut s.coin);
    banking::move_marks(world, Holder::Person(id), Holder::Person(taker), coin, Some(1.0));
    money::take(world, id, 1.0, taker);
    farm::take_over(world, taker, fields, grain, seed);
    let t = world.sim_mut(taker);
    herds::join(t, &herd);
    t.wool += wool;
    t.store += store;
    t.coin += coin;
}

/// Someone is free, and still a client of whoever held them.
pub(crate) fn free(world: &mut World, id: SimId) {
    part(world, id);
    let s = world.sim_mut(id);
    (s.bond, s.bound_until, s.captured_from) = (None, 0, None);
    world.bound.retain(|&b| b != id);
}

/// Someone already bound changes hands, or goes free if it is to their own family.
pub(crate) fn hand_over(world: &mut World, id: SimId, to: SimId) {
    part(world, id);
    if family(world, id, to) {
        let_go(world, id);
        return;
    }
    let (month, camp) = (world.month, world.sim(to).camp);
    let s = world.sim_mut(id);
    if let Some(b) = &mut s.bond {
        (b.holder, b.since) = (to, month);
    }
    s.camp = camp;
    world.holdings.note(to, id);
    follow(world, id, Some(to));
}

/// The same from tribe `a` to tribe `b`, which may be one and the same.
pub(crate) fn pass_to(world: &mut World, id: SimId, a: usize, b: usize, to: SimId) {
    if a != b {
        part(world, id);
        intertribal::move_sim(world, a, b, id);
    }
    hand_over(world, id, to);
}

/// Work or food takes something off what someone owes.
pub fn work_off(world: &mut World, id: SimId, food: f32) {
    let food = crate::unfree::counts(world, food);
    if let Some(b) = world.sim_mut(id).bond.as_mut().filter(|b| b.kind != Kind::Slave) {
        b.owed -= food;
    }
}

/// Everyone's month of work for their holder counts towards what they owe.
pub fn credit_work(world: &mut World, members: &[SimId], work: &[f32]) {
    if world.bound.is_empty() {
        return;
    }
    for (&id, &w) in members.iter().zip(work) {
        let s = world.sim(id);
        let Some(bond) = s.bond.filter(|_| s.alive && s.is_adult()) else { continue };
        let done = s.farming + s.herding;
        world.stats.bondage.field_work += done;
        // Elsewhere what they bring in is counted as it is taken (see `food::merit`).
        let pooled = world.cfg.household_stores || crate::politics::policy_of(world, camp::leader_of(world, bond.holder)) != crate::politics::Policy::Merit;
        let foraged = if pooled { FORAGED_OFF * w * (1.0 - done).max(0.0) } else { 0.0 };
        work_off(world, id, WORKED_OFF * done + foraged);
    }
}

// ---- Concubines ----

/// Concubines a man may keep, by his standing among men and what custom makes of
/// several wives. One is always allowed.
pub fn allowed_concubines(polygyny: f32, standing: f32) -> usize {
    (1 + (2.0 * standing + polygyny).floor() as usize).min(MOST_CONCUBINES)
}

/// Whether a man could take a woman he owns, or could be given, as his concubine.
/// `standing` is his among the men of a tribe with this custom of polygyny.
fn could_keep(world: &World, man: SimId, woman: SimId, polygyny: f32, standing: f32) -> bool {
    let (m, w) = (world.sim(man), world.sim(woman));
    let siblings = m.father.is_some() && m.father == w.father;
    !crate::living::is(world, man)
        && m.alive
        && m.is_adult()
        && !m.is_female()
        && m.bond.is_none()
        && servants::has_room_for_concubine(world, man, allowed_concubines(polygyny, standing))
        && w.alive
        && w.is_female()
        && w.age >= CONCUBINE_AGE
        && w.partner.is_none()
        && w.concubine_of.is_none()
        && is_slave(w)
        && (w.bond.is_some_and(|b| b.holder == man) || room_for(world, man, 1))
        && !siblings
        && !social::close_kin(m, w)
}

/// A man takes a slave as his concubine; from here on he is the one who holds her.
fn take(world: &mut World, man: SimId, woman: SimId) {
    if world.sim(woman).bond.is_some_and(|b| b.holder != man) {
        hand_over(world, woman, man);
    }
    world.sim_mut(woman).concubine_of = Some(man);
    world.sim_mut(man).concubines.push(woman);
    let first = world.stats.bondage.concubines_taken == 0;
    world.stats.bondage.concubines_taken += 1;
    let tribe = world.sim(man).tribe;
    if first {
        let text = format!("{} of the {} took {}, whom he owned, as a concubine: the first anyone ever kept", person(man), people(tribe), person(woman));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

/// A woman is no man's concubine any more.
fn part(world: &mut World, woman: SimId) {
    if let Some(man) = world.sim_mut(woman).concubine_of.take() {
        world.sim_mut(man).concubines.retain(|&c| c != woman);
    }
}

/// Whether a woman has a living child by the man who keeps her, or kept her.
fn bore_him_a_child(world: &World, woman: SimId, man: SimId) -> bool {
    world.sim(woman).children.iter().map(|&c| world.sim(c)).any(|c| c.alive && c.is_born() && c.father == Some(man))
}

/// Whether a woman has a living child by the man who keeps her, or carries one.
fn carries_on_his_line(world: &World, woman: SimId, man: SimId) -> bool {
    let carried = world.sim(woman).carrying.map(|c| world.sim(c));
    bore_him_a_child(world, woman, man) || carried.is_some_and(|c| c.alive && c.father == Some(man))
}

/// A captive woman may be taken as a concubine by one of the war party of tribe
/// `a`: its leader first.
pub(crate) fn claim_captive(world: &mut World, a: usize, captive: SimId, leader: SimId, party: &[SimId]) -> bool {
    let polygyny = world.tribes[a].customs[culture::POLYGYNY];
    let could = |world: &World, id: SimId| {
        let standing = world.tribes[a].standing.get(&id).copied().unwrap_or(0.0);
        world.tribes[a].members.contains(&id) && could_keep(world, id, captive, polygyny, standing)
    };
    let man = if could(world, leader) {
        leader
    } else {
        let able: Vec<SimId> = party.iter().copied().filter(|&id| could(world, id)).collect();
        if able.is_empty() {
            return false;
        }
        able[pick(&mut world.bondage_rng, able.len())]
    };
    take(world, man, captive);
    true
}

/// What rank a child of these two is born with, next to a free wife's.
pub fn birth_share(world: &World, mother: SimId, father: SimId) -> f32 {
    if world.sim(mother).concubine_of == Some(father) { CONCUBINE_CHILD } else { 1.0 }
}

/// A child has been born: count it if a concubine bore it to her owner.
pub fn born(world: &mut World, child: SimId) {
    let s = world.sim(child);
    let to_owner = s.mother.is_some_and(|m| s.father.is_some() && world.sim(m).concubine_of == s.father);
    world.stats.bondage.concubine_births += to_owner as u32;
    if world.cfg.bondage {
        born_to_bondage(world, child);
    }
}

/// Where custom holds with it, a slave's child belongs to whoever holds her. A
/// concubine's never does, nor anyone their holder's own family.
fn born_to_bondage(world: &mut World, child: SimId) {
    let Some(mother) = world.sim(child).mother.map(|m| world.sim(m)).filter(|m| is_slave(m) && m.concubine_of.is_none()) else { return };
    let Some(holder) = mother.bond.map(|b| b.holder).filter(|&h| could_hold(world, h) && !family(world, child, h)) else { return };
    let chance = world.tribe.customs[culture::HEREDITARY].clamp(0.0, 1.0);
    if world.bondage_rng.gen_bool(chance as f64) && bind(world, child, holder, Kind::Slave, 0.0) {
        world.stats.bondage.born_bound += 1;
    }
}

// ---- How people come to be bound ----

/// Someone from tribe `b` is carried off to tribe `a`, to be `holder`'s slave,
/// or if they were taken from `a` in the first place, to be free again.
/// Returns whether they were brought back.
pub(crate) fn capture(world: &mut World, b: usize, a: usize, captive: SimId, holder: SimId) -> bool {
    let respondent = intertribal::respondent(world, b, captive);
    let (home, theirs) = (world.tribes[a].id, world.tribes[b].id);
    let freed = world.sim(captive).captured_from.is_some_and(|(_, t)| t == home);
    if world.cfg.provisioned_bondage && !freed && (!could_hold(world, holder) || !room_for(world, holder, 1)) {
        return false;
    }
    let patron = world.sim(captive).captured_from.map(|x| x.0);
    let kept = world.sim(captive).captured_from.filter(|_| world.sim(captive).bond.is_some());
    // Whoever they held stays with their heirs.
    let staying = world.tribes[b].members.clone();
    pass_on(world, captive, &staying);
    herds::leave_behind(world, b, captive);
    farm::leave_behind(world, b, &[captive]);
    part(world, captive);
    crate::household::torn_away(world, a, captive);
    intertribal::move_sim(world, b, a, captive);
    warbands::leave(world, captive);
    guilds::leave(world, captive);
    if freed {
        free(world, captive);
        let patron = patron.filter(|&p| p != captive && world.sim(p).alive && world.tribes[a].members.contains(&p)).or(Some(holder));
        follow(world, captive, patron);
        return true;
    }
    bind(world, captive, holder, Kind::Slave, 0.0);
    // Someone taken from their captors still has the same home, and someone nobody
    // there answers for can still find the way to it.
    world.holdings_mut(captive).captured_from = kept.or(Some((respondent.unwrap_or(captive), theirs)));
    world.stats.bondage.enslaved_war += 1;
    world.stats.captives += 1;
    world.stats.female_captives += world.sim(captive).is_female() as u32;
    true
}

/// How far a tribe's customs favour slavery: harsh ones, and those by which
/// slaves' children are slaves.
pub(crate) fn slaving(customs: &culture::Customs) -> f32 {
    0.5 * customs[culture::HARSHNESS] + 0.5 * customs[culture::HEREDITARY]
}

/// Durable stores and tended fields give a people somewhere to keep captives.
fn footing(world: &World, tribe: &crate::world::Tribe) -> f32 {
    if !world.cfg.provisioned_bondage {
        return 1.0;
    }
    let settled: f32 = world.tribe_population(tribe).filter(|s| s.alive && s.is_adult()).map(|s| {
        if !s.fields.is_empty() || s.grain >= 3.0 || !s.pits.is_empty() { 1.0 } else { 0.0 }
    }).sum();
    (0.10 + 4.0 * settled / tribe.members.len().max(1) as f32).min(1.0)
}

pub(crate) fn local_slaving(world: &World, tribe: &crate::world::Tribe) -> f32 {
    slaving(&tribe.customs) * footing(world, tribe)
}

/// The hearth must put meals by for its own people first. A field can feed
/// workers at the next harvest, and a fixed store lets food last between seasons.
/// Larger holdings need more reserves per head to see everyone through a lean spell.
pub(crate) fn room_for(world: &World, holder: SimId, incoming: usize) -> bool {
    room_after(world, holder, incoming, 0.0)
}

pub(crate) fn room_after(world: &World, holder: SimId, incoming: usize, spent_food: f32) -> bool {
    if !world.cfg.provisioned_bondage {
        return true;
    }
    let head = crate::household::hearth(world, holder);
    let s = world.sim(head);
    let store = (s.store - spent_food).max(0.0);
    let fixed = !s.fields.is_empty() || !s.pits.is_empty() || s.grain >= 3.0;
    let stores = s.grain + if fixed { store } else { 0.20 * store };
    let plots: u32 = s.fields.iter().map(|f| f.plots).sum();
    let reserve = stores + (plots as f32).min(12.0) - 3.0 * food::need(world, head);
    let keepers = std::iter::once(head).chain(marriage::mates(s).filter(|&p| crate::household::hearth(world, p) == head));
    let held = keepers.map(|p| held_by(world, p).count()).sum::<usize>();
    let mouths = (held + incoming) as f32;
    // Beyond a small household, carrying and keeping food for everyone gets harder.
    let beyond = (mouths - 6.0).max(0.0);
    reserve >= mouths * (2.0 + mouths) + beyond * beyond * beyond
}

/// Share of a people's food, from fields and herds, below which they keep no stores worth a slave's work.
const STORES: f32 = 1.0 / 3.0;

/// Whether the people at `a` live off fields or herds. Foragers who move on as the game does have
/// no stores for a slave to work for or eat from, and no way to keep one from walking off: those
/// who took captives took them in as their own, mostly women as wives.
fn keeps_slaves(world: &World, a: usize) -> bool {
    if !world.cfg.stores_for_slaves {
        return true;
    }
    let grown: Vec<&Sim> = world.tribes[a].members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).collect();
    let stored: f32 = grown.iter().map(|s| s.sources[crate::diet::CROPS] + s.sources[crate::diet::HERDS]).sum();
    !grown.is_empty() && stored / grown.len() as f32 >= STORES
}

/// Someone carried off from tribe `b` by tribe `a` in a raid or a fight over land: a slave, unless
/// their captors keep no stores, who then take them in as one of their own, following whoever
/// brought them home. Returns whether they were brought back.
pub(crate) fn carry_off(world: &mut World, b: usize, a: usize, captive: SimId, holder: SimId) -> bool {
    let theirs = world.sim(captive).captured_from.is_some_and(|(_, t)| t == world.tribes[a].id);
    if theirs || keeps_slaves(world, a) {
        return capture(world, b, a, captive, holder);
    }
    let staying = world.tribes[b].members.clone();
    pass_on(world, captive, &staying);
    herds::leave_behind(world, b, captive);
    farm::leave_behind(world, b, &[captive]);
    part(world, captive);
    crate::household::torn_away(world, a, captive);
    intertribal::move_sim(world, b, a, captive);
    warbands::leave(world, captive);
    guilds::leave(world, captive);
    free(world, captive);
    follow(world, captive, Some(holder));
    world.stats.bondage.taken_in += 1;
    world.stats.captives += 1;
    world.stats.female_captives += world.sim(captive).is_female() as u32;
    true
}

/// How willing a holder in this tribe is to take a ransom, next to elsewhere.
pub(crate) fn takes_ransom(world: &World, tribe: usize) -> f64 {
    if world.cfg.bondage { (RANSOMED * (1.0 - NOT_FOR_RANSOM * local_slaving(world, &world.tribes[tribe]))) as f64 } else { 1.0 }
}

/// Most captives that so many raiders of tribe `a` bring home, if others would
/// bring `usual`: more where custom favours slavery, and more again for a warband.
pub(crate) fn most_captives(world: &World, a: usize, raiders: usize, warband: bool, usual: usize) -> usize {
    if local_slaving(world, &world.tribes[a]) < SLAVERS {
        return usual;
    }
    (raiders / SLAVERS_PER_CAPTIVE).min(MOST_RAIDED + warband as usize).max(usual)
}

/// Tribe `a` won a fight for land from tribe `b`, and those who won it take one or
/// two of the others along, or three where custom favours slavery. Returns how many.
pub(crate) fn field_captives(world: &mut World, a: usize, b: usize, defenders: &[SimId], leader: SimId, party: &[SimId], warband: bool) -> usize {
    let chief = world.tribes[b].chief;
    let support = footing(world, &world.tribes[a]);
    let slaving = slaving(&world.tribes[a].customs) * support;
    let oldest = crate::unfree::field_age(world, a, if slaving >= SLAVERS { FIELD_AGE } else { intertribal::CAPTIVE_MAX_AGE });
    let mut fallen: Vec<SimId> = defenders
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && s.age < oldest && Some(id) != chief && world.tribes[b].members.contains(&id)
        })
        .collect();
    let chance = (if warband { 0.8 } else { 0.4 } + FIELD_SLAVERS * slaving as f64).min(0.95) * support as f64;
    let mut taken = 0;
    let limit = crate::unfree::field_cap(world, a, fallen.len(), if slaving >= SLAVERS { 3 } else { 2 });
    for _ in 0..limit {
        if fallen.is_empty() || !world.bondage_rng.gen_bool(chance) {
            break;
        }
        let i = pick(&mut world.bondage_rng, fallen.len());
        let captive = fallen.swap_remove(i);
        let theirs = world.sim(captive).captured_from.is_some_and(|(_, t)| t == world.tribes[a].id);
        if !theirs && belief::spares_captive(world, leader, captive) {
            continue;
        }
        if carry_off(world, b, a, captive, leader) {
            claim_captive(world, a, captive, leader, party);
            taken += 1;
        }
    }
    taken
}

/// Of a conquered people, now among those of tribe `a`, some of those not yet old
/// are shared out as slaves among the conqueror and the captains who came along.
/// Couples stay married, and go to one master if both are enslaved.
pub(crate) fn conquered(world: &mut World, a: usize, spared: &[SimId], chief: Option<SimId>, conqueror: SimId, party: &[SimId], customs: &culture::Customs) {
    if !keeps_slaves(world, a) {
        return;
    }
    let mut masters = vec![conqueror];
    masters.extend(party.iter().copied().filter(|&p| {
        p != conqueror && world.sim(p).alive && warbands::led_by(world, p).is_some() && world.tribes[a].members.contains(&p)
    }));
    let adults: Vec<SimId> = spared.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    let mut left = (MOST_ENSLAVED * adults.len() as f32) as usize;
    let chance = ((ENSLAVED + ENSLAVED_SLAVERS * slaving(customs)) * footing(world, &world.tribes[a])).clamp(0.0, 1.0) as f64;
    let mut next = 0;
    for &id in &adults {
        if left == 0 {
            break;
        }
        // Those they held already pass to whoever holds their holders.
        if Some(id) == chief || world.sim(id).age >= TOO_OLD || world.sim(id).bond.is_some() || !world.bondage_rng.gen_bool(chance) {
            continue;
        }
        if belief::spares_captive(world, conqueror, id) {
            continue;
        }
        let spouses = marriage::spouses(world.sim(id));
        let theirs = spouses.iter().filter_map(|&p| world.sim(p).bond).map(|b| b.holder).find(|h| masters.contains(h));
        let holder = if world.cfg.provisioned_bondage && theirs.is_none() {
            (0..masters.len()).map(|i| masters[(next + i) % masters.len()]).find(|&h| room_for(world, h, 1))
        } else {
            Some(theirs.unwrap_or(masters[next % masters.len()]))
        };
        let Some(holder) = holder else { break };
        if !bind(world, id, holder, Kind::Slave, 0.0) && world.cfg.provisioned_bondage {
            next += 1;
            continue;
        }
        // There is no home left to go back to.
        world.holdings_mut(id).captured_from = None;
        world.stats.bondage.enslaved_war += 1;
        next += 1;
        left -= 1;
    }
}

/// Whether someone has a household of their own to keep, or has been driven out
/// already: neither is held for a debt or a fine.
fn exempt(world: &World, id: SimId) -> bool {
    crate::unfree::needed_at_home(world, id) || world.exiles.iter().any(|x| x.0 == id)
}

/// Whether someone is unmarried with nobody who answers to them, and could be bound.
pub(crate) fn could_be_bound(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let leads = || {
        let follows = |&m: &SimId| {
            let f = world.sim(m);
            m != id && f.alive && f.is_adult() && f.patron == Some(id) && f.bond.is_none() && !marriage::married(s, m)
        };
        world.tribe.members.iter().any(follows)
    };
    s.alive && s.is_adult() && s.bond.is_none() && !exempt(world, id) && world.tribe.chief != Some(id) && warbands::led_by(world, id).is_none() && !leads()
}

/// Whether someone could hold others: grown and free.
pub(crate) fn could_hold(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && s.bond.is_none()
}

/// Nobody binds their own family.
pub(crate) fn family(world: &World, a: SimId, b: SimId) -> bool {
    marriage::married(world.sim(a), b) || social::close_kin(world.sim(a), world.sim(b))
}

/// After a month's meals: creditors take those who owe them too much, and the
/// starving sell themselves to whoever has food.
pub fn debt_stage(world: &mut World) {
    if !world.cfg.bondage {
        return;
    }
    let harsh = world.tribe.customs[culture::HARSHNESS] >= HARSH;
    let limit = if harsh { DEFAULT_HARSH } else { DEFAULT };
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        let claim = world.food_loans.get(&id).and_then(|loans| loans.iter()
            .filter(|&(&lender, &owed)| owed >= limit && could_hold(world, lender) && !family(world, id, lender)
                && camp::same(world, id, lender) && world.tribe.members.contains(&lender))
            .max_by(|a, b| a.1.total_cmp(b.1)).map(|(&lender, &owed)| (lender, owed)));
        if !s.alive || claim.is_none() && s.debt < limit && s.starvation <= DESPERATE || !could_be_bound(world, id) {
            continue;
        }
        if let Some((lender, owed)) = claim && !nobility::lets_off(world) {
            let loans = world.food_loans.get_mut(&id).unwrap();
            loans.remove(&lender);
            if loans.is_empty() {
                world.food_loans.remove(&id);
            }
            world.stats.bondage.debt_bound += bind(world, id, lender, Kind::Debt, owed) as u32;
        }
        if world.sim(id).bond.is_none() && world.sim(id).debt >= limit && !nobility::lets_off(world) {
            call_in(world, id, limit);
        }
        if world.sim(id).bond.is_none() && world.sim(id).starvation > DESPERATE && !crate::living::is(world, id) && !nobility::lets_off(world) {
            sell_oneself(world, id);
        }
    }
}

/// A creditor wants their food back, or the debtor's work.
fn call_in(world: &mut World, id: SimId, limit: f32) {
    let creditor = writing::creditor(world, id).unwrap_or_else(|| camp::leader_of(world, id));
    if creditor == id || !could_hold(world, creditor) || family(world, id, creditor) || !world.tribe.members.contains(&creditor) {
        return;
    }
    // Whoever has food pays with that first.
    let s = world.sim_mut(id);
    let grain = s.grain.min(s.debt);
    let store = s.store.min(s.debt - grain).max(0.0);
    s.grain -= grain;
    s.store -= store;
    s.debt -= grain + store;
    crate::household::put(world, creditor, grain + store);
    let coin = guilds::settle(world, id, creditor, world.sim(id).debt);
    world.holdings_mut(id).debt -= coin;
    if world.sim(id).debt < limit {
        return;
    }
    let owed = std::mem::take(&mut world.holdings_mut(id).debt);
    world.stats.bondage.debt_bound += bind(world, id, creditor, Kind::Debt, owed) as u32;
}

fn buyer(world: &World, id: SimId) -> Option<SimId> {
    let spare = |world: &World, h: SimId| world.sim(h).store - food::need(world, h);
    let rich = |&h: &SimId| {
        h != id && could_hold(world, h) && spare(world, h) >= WEALTHY && camp::within_reach(world, id, h) && !family(world, id, h) && room_after(world, h, 1, FAMINE_FOOD)
    };
    world.tribe.members.iter().copied().filter(rich).max_by(|&a, &b| spare(world, a).total_cmp(&spare(world, b)).then(b.cmp(&a)))
}

pub(crate) fn terms(world: &World, id: SimId) -> Result<String, &'static str> {
    if !world.cfg.bondage { return Err("nobody buys another’s labour here"); }
    if world.sim(id).is_bound(world.month) || crate::kidnap::held(world, id) { return Err("you are not free"); }
    if !could_be_bound(world, id) { return Err("you cannot leave your household or following"); }
    if world.sim(id).starvation <= DESPERATE { return Err("you are not hungry enough to sell yourself"); }
    let master = buyer(world, id).ok_or("no household nearby has enough to spare")?;
    let (kind, debt) = crate::unfree::famine_bond(world, FAMINE_DEBT);
    let cost = if kind == Kind::Slave { "become a slave".into() } else { format!("owe {debt:.1} months of work, less what you can pay now") };
    Ok(format!("Take {FAMINE_FOOD} months of food from {} and {cost}.", world.sim(master).name))
}

/// Someone starving gives themself up for food unless they can pay for it.
pub(crate) fn sell_oneself(world: &mut World, id: SimId) {
    let Some(master) = buyer(world, id) else { return };
    let chance = SELL_SELF * ((world.sim(id).starvation - DESPERATE) / (1.0 - DESPERATE)).clamp(0.0, 1.0) as f64;
    let chance = chance.max(0.05) * footing(world, &world.tribe) as f64;
    if !crate::living::is(world, id) && !world.bondage_rng.gen_bool(chance) {
        return;
    }
    let (kind, owed) = crate::unfree::famine_bond(world, FAMINE_DEBT);
    let bound = bind(world, id, master, kind, owed);
    world.holdings_mut(master).store -= FAMINE_FOOD;
    world.holdings_mut(id).starvation -= FAMINE_FOOD;
    world.stats.bondage.self_indentured += bound as u32;
}

/// A thief who couldn't make good what they took works for the victim's network
/// instead, or if that can't be, for whoever judged them. Returns whether they do.
pub(crate) fn hold_for_fine(world: &mut World, thief: SimId, victim: SimId, judge: SimId, shortfall: f32) -> bool {
    let s = world.sim(thief);
    if !world.cfg.bondage || shortfall < FINE || !s.alive || !s.is_adult() || s.bond.is_some() || exempt(world, thief) || world.tribe.chief == Some(thief) {
        return false;
    }
    let could = |&h: &SimId| h != thief && could_hold(world, h) && world.tribe.members.contains(&h) && !family(world, thief, h);
    let Some(holder) = [camp::leader_of(world, victim), judge].into_iter().chain(world.tribe.chief).find(could) else { return false };
    if nobility::lets_off(world) {
        return false;
    }
    let bound = bind(world, thief, holder, Kind::Penal, shortfall);
    world.stats.bondage.penal_bound += bound as u32;
    bound
}

// ---- A month of it at home ----

/// Owners in the active tribe take concubines, sell those they can't feed and free
/// some, and slaves marry.
pub fn month(world: &mut World) {
    if !world.cfg.bondage || world.bound.is_empty() {
        return;
    }
    keep_company(world);
    slave_marriages(world);
    trade_and_manumission(world);
}

/// The bound of the active tribe.
fn held_here(world: &World) -> Vec<SimId> {
    if world.bound.is_empty() {
        return Vec::new();
    }
    let mut here = world.tribe.members.clone();
    here.sort_unstable();
    world.bound.iter().copied().filter(|id| world.sim(*id).alive && world.sim(*id).bond.is_some() && here.binary_search(id).is_ok()).collect()
}

fn keep_company(world: &mut World) {
    let polygyny = world.tribe.customs[culture::POLYGYNY];
    for id in held_here(world) {
        let s = world.sim(id);
        let Some(man) = s.bond.map(|b| b.holder).filter(|_| s.age < CONCUBINE_UNTIL) else { continue };
        let standing = world.tribe.standing.get(&man).copied().unwrap_or(0.0);
        if !could_keep(world, man, id, polygyny, standing) {
            continue;
        }
        let chance = TAKE_RATE * world.sim(man).t(Trait::Libido) as f64 / 100.0;
        if world.bondage_rng.gen_bool(chance.clamp(0.0, 1.0)) {
            take(world, man, id);
        }
    }
}

/// Whether a slave could marry another: grown, unmarried and nobody's concubine.
fn could_pair(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive
        && s.is_adult()
        && is_slave(s)
        && s.partner.is_none()
        && s.concubine_of.is_none()
        && !s.is_grieving(world.month)
        && (!s.is_female() || s.age < CONCUBINE_UNTIL)
}

/// Slaves of the active tribe marry each other, mostly within one household. They
/// stay with whoever holds them, and it allies nobody.
fn slave_marriages(world: &mut World) {
    let single: Vec<SimId> = held_here(world).into_iter().filter(|&id| could_pair(world, id)).collect();
    let (mut women, men): (Vec<SimId>, Vec<SimId>) = single.into_iter().partition(|&id| world.sim(id).is_female());
    for man in men {
        let holder = |id: SimId| world.sim(id).bond.map(|b| b.holder);
        let (m, theirs) = (world.sim(man), holder(man));
        let related = |w: SimId| {
            let w = world.sim(w);
            social::close_kin(m, w) || m.father.is_some() && m.father == w.father
        };
        let could: Vec<SimId> = women.iter().copied().filter(|&w| !related(w) && !crate::living::is(world, man) && !crate::living::is(world, w)).collect();
        let mut near: Vec<SimId> = could.iter().copied().filter(|&w| holder(w) == theirs).collect();
        let mut chance = PAIR_RATE;
        if near.is_empty() {
            near = could.into_iter().filter(|&w| camp::same(world, man, w)).collect();
            chance *= PAIR_APART;
        }
        if near.is_empty() || !world.bondage_rng.gen_bool(chance) {
            continue;
        }
        let woman = near[pick(&mut world.bondage_rng, near.len())];
        women.retain(|&w| w != woman);
        marriage::marry(world, man, woman);
        world.stats.bondage.slave_marriages += 1;
    }
}

/// What a slave is worth, in food: less past their prime, or before it.
pub fn price(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    if worth::on(world) && s.is_adult() {
        // There is less and less work left in them, but always some.
        return PRICE * (-(s.age.saturating_sub(300) as f32) / 360.0).e_to();
    }
    let least = if worth::on(world) { 0.0 } else { LEAST_WORTH };
    let youth = if s.is_adult() { 1.0 - s.age.saturating_sub(300) as f32 / 360.0 } else { s.age as f32 / ages::ADULT as f32 };
    PRICE * youth.clamp(least, 1.0)
}

/// What a slave goes for where their holder lives.
pub(crate) fn going_rate(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    price(world, id) * s.bond.map_or(1.0, |b| guilds::slave_index(world, b.holder))
}

/// Whether an owner is so short that they would part with a slave.
pub(crate) fn in_need(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    // Followers' food is in the store of whoever leads them.
    let own = crate::household::kept(world, id) == id;
    s.debt >= SHORT || s.starvation > 0.0 || own && s.store + s.grain < SHORT
}

/// Whether an owner may sell someone at all: not the mother of his child, nor the
/// husband or wife of anyone free.
pub(crate) fn for_sale(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let free = |&p: &SimId| world.sim(p).alive && !is_slave(world.sim(p));
    s.alive && s.is_adult() && is_slave(s) && !marriage::spouses(s).iter().any(free) && s.concubine_of.is_none_or(|m| !bore_him_a_child(world, id, m) && s.carrying.is_none())
}

/// Whether someone is married, while their holder has a slave to sell who isn't.
fn others_first(world: &World, id: SimId, holder: SimId) -> bool {
    let single = |id: SimId| world.sim(id).partner.is_none();
    !single(id) && held_by(world, holder).any(|x| single(x) && for_sale(world, x))
}

/// Children of a slave who belong to the same holder: they go where she does.
fn her_young(world: &World, id: SimId) -> Vec<SimId> {
    let holder = |id: SimId| world.sim(id).bond.map(|b| b.holder);
    if !world.sim(id).is_female() {
        return Vec::new();
    }
    farm::young(world, id).filter(|&c| holder(c).is_some() && holder(c) == holder(id)).collect()
}

/// Whether someone has the food or the coin for a slave, and use for one.
pub(crate) fn could_buy(world: &World, id: SimId, price: f32) -> bool {
    if crate::living::is(world, id) { return false; }
    let held = held_by(world, id).count();
    let price = (price - guilds::purse(world, id)).max(0.0);
    let cap = crate::unfree::most_held(world, MOST_HELD);
    // A great household's coin answers for the keep of those beyond the usual, though not for the price.
    could_hold(world, id) && world.sim(id).store >= price + BUYER_KEEPS + KEEP_EACH * held.min(cap) as f32 && servants::has_room(world, id, held, cap)
        && (held <= cap || servants::buying_power(world, id) >= price + BUYER_KEEPS + KEEP_EACH * held as f32)
        && room_after(world, id, 1, price)
}

/// Holders short of food sell a slave to someone in the tribe who has plenty, and
/// generous ones set some free.
pub fn trade_and_manumission(world: &mut World) {
    let lenient = world.tribe.customs[culture::HARSHNESS] < LENIENT;
    for id in held_here(world) {
        let Some(bond) = world.sim(id).bond.filter(|b| b.kind == Kind::Slave && could_hold(world, b.holder)) else { continue };
        let holder = bond.holder;
        // The devout would rather not own people of their own faith.
        let brethren = belief::frees_brethren(world, holder, id);
        if brethren || lenient && world.sim(holder).t(Trait::Generosity) >= GENEROUS {
            // Nobody serves before they are grown.
            let s = world.sim(id);
            let served = world.month.saturating_sub(bond.since).min(s.age.saturating_sub(ages::ADULT)) >= LONG_SERVED;
            let rate = crate::unfree::manumit_rate(world, brethren, if brethren { MANUMIT_BRETHREN } else { MANUMIT_RATE });
            if s.is_adult() && (served || bore_him_a_child(world, id, holder)) && world.bondage_rng.gen_bool(rate) {
                free(world, id);
                world.holdings_mut(holder).prestige += MANUMIT_PRESTIGE;
                world.stats.bondage.freed_manumitted += 1;
                let tribe = world.tribe.id;
                world.chronicle(ChronicleKind::Leadership, 0, tribe, format!("{} of the {} set {} free", person(holder), people(tribe), person(id)));
                continue;
            }
        }
        if in_need(world, holder) && for_sale(world, id) && !others_first(world, id, holder) && world.bondage_rng.gen_bool(SELL_RATE) {
            sell(world, id, holder);
        }
    }
}

/// `holder` sells a slave to the richest household in reach.
pub(crate) fn sell(world: &mut World, id: SimId, holder: SimId) -> bool {
    let price = going_rate(world, id);
    let incoming = if world.cfg.provisioned_bondage { 1 + her_young(world, id).len() } else { 1 };
    let food_spent = |b: SimId| {
        let owed = if camp::leader_of(world, holder) == b { world.sim(holder).debt.min(price) } else { 0.0 };
        let net = price - owed;
        agreed(world, b, holder, net).map_or((net - guilds::purse(world, b)).max(0.0), |a| a.0)
    };
    let near = |&b: &SimId| b != holder && could_buy(world, b, price) && camp::within_reach(world, holder, b)
        && (!world.cfg.provisioned_bondage || room_after(world, b, incoming, food_spent(b)));
    let richest = |a: &SimId, b: &SimId| servants::buying_power(world, *a).total_cmp(&servants::buying_power(world, *b)).then(b.cmp(a));
    let Some(buyer) = world.tribe.members.iter().copied().filter(near).max_by(richest) else { return false };
    if !agrees(world, buyer, holder, price) || !parts_with(world, holder) {
        return false;
    }
    // What the seller owes the buyer already comes off the price.
    let owed = if camp::leader_of(world, holder) == buyer { world.sim(holder).debt.min(price) } else { 0.0 };
    world.holdings_mut(holder).debt -= owed;
    settle_price(world, buyer, holder, price - owed);
    let young = her_young(world, id);
    hand_over(world, id, buyer);
    for child in young {
        hand_over(world, child, buyer);
    }
    world.stats.bondage.sold_home += 1;
    world.stats.bondage.sale_food += price;
    true
}

/// A buyer pays from their store. A seller who keeps no store of their own puts
/// it in their granary, or it would go straight to whoever leads them. Whatever
/// they can they pay in coin, unless the seller needs something to eat. Returns
/// how much food and coin that was.
pub(crate) fn settle_price(world: &mut World, buyer: SimId, seller: SimId, price: f32) -> (f32, f32) {
    if let Some((food, coin)) = agreed(world, buyer, seller, price) {
        let coin = guilds::settle(world, buyer, seller, coin);
        hand_food(world, buyer, seller, food);
        return (food, coin);
    }
    let has = (world.sim(buyer).store - BUYER_KEEPS).max(0.0);
    let coin = guilds::pay_coin(world, buyer, seller, price, has);
    let food = price - coin;
    hand_food(world, buyer, seller, food);
    (food, coin)
}

/// The food and coin that make up a price to whoever is paid it, if the buyer has enough of either (see `worth`).
fn agreed(world: &World, buyer: SimId, seller: SimId, price: f32) -> Option<(f32, f32)> {
    if !worth::on(world) {
        return None;
    }
    let has = (world.sim(buyer).store - BUYER_KEEPS).max(0.0);
    let (food, coin) = worth::terms(world, &worth::house(world, seller), seller, buyer, price, has)?;
    // They would sooner go without than give more than it is worth to them.
    let misses = worth::table(world, buyer).misses(food) + coin * worth::going(world, seller).1;
    (misses <= price * bids(world, buyer) / guilds::slave_index(world, seller).max(worth::NEVER_ZERO)).then_some((food, coin))
}

/// The most that someone would give for a slave next to the usual: by how rich they are, and by what is left of the work
/// when the slave has been fed.
fn bids(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    market::gives(world, id, s.store.max(0.0) + s.coin) * worth::hands(worth::table(world, id).further())
}

/// What a slave goes for where someone lives, whoever holds them now.
pub(crate) fn fetches(world: &World, id: SimId, near: SimId) -> f32 {
    price(world, id) * if worth::on(world) { guilds::slave_index(world, near) } else { 1.0 }
}

/// How many slaves some people have to sell at so much next to the usual, and how many of them would buy one.
pub(crate) fn for_sale_among(world: &World, there: impl Iterator<Item = SimId>, index: f32) -> (f32, f32) {
    let (mut has, mut wants) = (0.0, 0.0);
    if world.bound.is_empty() {
        return (has, wants);
    }
    for id in there.filter(|&id| could_hold(world, id)) {
        let s = world.sim(id);
        if in_need(world, id) {
            let theirs = held_by(world, id).filter(|&x| for_sale(world, x)).count();
            if theirs > 0 && index >= worth::hands(worth::house(world, id).further()) {
                has += theirs as f32;
            }
        } else if s.store + s.coin >= PRICE * index && could_buy(world, id, PRICE * index) && index <= bids(world, id) {
            wants += 1.0;
        }
    }
    (has, wants)
}

/// Whether two people come to terms on a price.
pub(crate) fn agrees(world: &mut World, buyer: SimId, seller: SimId, price: f32) -> bool {
    let agrees = !worth::on(world) || agreed(world, buyer, seller, price).is_some();
    if !agrees {
        worth::turned_down(world);
    }
    agrees
}

/// Whether a holder in need gets as much for a slave as one is worth to them, with the food it takes to keep one.
fn parts_with(world: &World, holder: SimId) -> bool {
    !worth::on(world) || guilds::slave_index(world, holder) >= worth::hands(worth::house(world, holder).further())
}

fn hand_food(world: &mut World, buyer: SimId, seller: SimId, food: f32) {
    world.holdings_mut(buyer).store -= food;
    let keeper = crate::household::kept(world, seller);
    if world.cfg.household_stores || keeper == seller {
        world.holdings_mut(keeper).store += food;
    } else {
        farm::add_grain(world.sim_mut(seller), food, farm::WILD_SEED);
    }
}

// ---- Work ----

/// Those a household holds pick up what it knows by working alongside.
pub fn learn(world: &mut World, workers: &[SimId], known: bool, t: Tech, chance: f64) {
    for &id in workers.iter().filter(|_| known) {
        if tech::can_learn(world.sim(id).knows, t) && world.bondage_rng.gen_bool(chance) {
            world.learn(id, tech::with(&[t]));
            world.stats.field_learned += 1;
        }
    }
}

/// Someone bound spends most of what time is left on their holder's walls, on the
/// tribe's monument, whatever they believe themselves, and on its drains. It is
/// hard work and costs food: they are kept at it as long as they can stand it.
/// Returns the time it took.
pub fn toil(world: &mut World, id: SimId, free: f32, site: Option<belief::Site>) -> f32 {
    let s = world.sim(id);
    let Some(bond) = s.bond.filter(|_| toils(s) && !s.sits_out && free > 0.0 && !servants::indoors(world, id)) else { return 0.0 };
    let limit = if world.tribe.customs[culture::HARSHNESS] >= CRUEL { TOIL_CRUEL } else { TOIL_RESERVE };
    let mut left = (TOIL_SHARE * free).min(((limit - s.starvation) / rest::TRAIN_FOOD).max(0.0));
    let before = left;
    if left <= 0.0 {
        return 0.0;
    }
    // Someone who knows how tells them what to do.
    let told = |t: Tech| [Some(bond.holder), world.tribe.chief].into_iter().flatten().any(|h| world.sim(h).alive && tech::knows(world.sim(h).knows, t));
    let (walls, drains) = (told(Tech::Fortification), told(Tech::Sanitation));
    let at = s.camp;
    if walls && world.cfg.war_prep && world.cfg.camps && at != camp::NO_CAMP && world.tribe.outcast.is_none() {
        let cap = urban::fort_cap(world, at);
        let now = world.land.fort[at].clamp(0.0, cap);
        let pace = tech::mason_pace(world, id);
        let time = left.min(urban::wall_needs(now, cap) / pace);
        if time > 0.0 {
            world.land.fort[at] = urban::raise_wall(now, time * pace, cap);
            world.holdings_mut(id).starvation += rest::TRAIN_FOOD * time;
            world.stats.fort_time += time as f64;
            left -= time;
        }
    }
    if let Some(site) = site.filter(|s| left > 0.0 && camp::near_parcel(world, id, s.cell)) {
        left -= belief::raise(world, id, left, site, true);
    }
    if drains && left > 0.0 {
        left -= urban::dig(world, id, left);
    }
    let time = before - left;
    world.stats.bondage.forced_work += time;
    work_off(world, id, WORKED_OFF * time);
    time
}

// ---- Beyond the tribe: sales, flight and revolt ----

/// A month of it between tribes: all must be in their places.
pub fn abroad(world: &mut World) {
    if !world.cfg.bondage || world.bound.is_empty() {
        return;
    }
    abroad_trade(world);
    for t in 0..world.tribes.len() {
        revolt_stage(world, t);
    }
    runaways(world);
}

/// Which tribe each of the bound lives in, by its place in `World::tribes`.
pub(crate) fn homes(world: &World) -> std::collections::HashMap<SimId, usize> {
    let bound: std::collections::HashSet<SimId> = world.bound.iter().copied().collect();
    let everyone = world.tribes.iter().enumerate().flat_map(|(t, tribe)| tribe.members.iter().map(move |&m| (m, t)));
    everyone.filter(|(m, _)| bound.contains(m)).collect()
}

/// Neighbours who aren't enemies buy slaves from those who have several, or need food.
pub fn abroad_trade(world: &mut World) {
    let homes = homes(world);
    for id in world.bound.clone() {
        let Some(&a) = homes.get(&id) else { continue };
        let Some(holder) = world.sim(id).bond.map(|b| b.holder).filter(|&h| for_sale(world, id) && could_hold(world, h)) else { continue };
        // Whoever is sold across the border leaves their family behind.
        if has_young(world, id) || others_first(world, id, holder) {
            continue;
        }
        let spare = held_by(world, holder).filter(|&s| is_slave(world.sim(s))).count() >= 2;
        // Nobody hears of a man's concubine being for sale unless he is in need.
        let needs = in_need(world, holder);
        let willing = needs || spare && world.sim(id).concubine_of.is_none() && world.sim(id).partner.is_none();
        let rate = if needs { SELL_ABROAD_RATE } else { SELL_SPARE_RATE };
        if !willing || !world.tribes[a].members.contains(&holder) || !world.bondage_rng.gen_bool(rate) {
            continue;
        }
        let price = going_rate(world, id);
        let mine = world.tribes[a].id;
        let mut offers: Vec<(usize, SimId)> = Vec::new();
        for b in intertribal::neighbours_of(world, a) {
            let theirs = world.tribes[b].id;
            // Not to their own people, who would let them go.
            if world.relation(mine, theirs) < 0.0 || world.sim(id).captured_from.is_some_and(|(_, t)| t == theirs) {
                continue;
            }
            offers.extend(world.tribes[b].members.iter().copied().filter(|&m| could_buy(world, m, price)).map(|m| (b, m)));
        }
        let richest = |x: &(usize, SimId), y: &(usize, SimId)| servants::buying_power(world, x.1).total_cmp(&servants::buying_power(world, y.1)).then(y.1.cmp(&x.1));
        if let Some((b, buyer)) = offers.into_iter().max_by(richest) {
            if !agrees(world, buyer, holder, price) || needs && !parts_with(world, holder) {
                continue;
            }
            if trade::on(world) {
                let (from, to) = (world.sim(holder).camp, world.sim(buyer).camp);
                if !trade::dares(world, a, b, from, to, price) {
                    world.stats.trade.halted += 1;
                    continue;
                }
                // No sale without someone fit to fetch the price.
                let porters = trade::porters(world, a, from, price, Some(holder));
                if porters.is_empty() {
                    continue;
                }
                let (food, coin) = sell_abroad(world, id, (a, holder), (b, buyer));
                // The price has to be brought home.
                let coin = money::in_coins(world, coin);
                if banking::on(world) {
                    world.banking.road = banking::take(world, Holder::Person(holder), coin, None);
                    world.holdings_mut(holder).coin -= coin;
                }
                let passage = money::carried_home(world, holder, |world| trade::escort_payment(world, (a, b), (from, to), &porters, (food, coin), trade::Cargo::Slaves));
                if banking::on(world) {
                    let marks = std::mem::take(&mut world.banking.road);
                    banking::put(world, Holder::Person(holder), marks);
                }
                trade::meet(world, &porters, buyer);
                let banks = banking::on(world);
                let s = world.sim_mut(holder);
                s.coin = if banks { s.coin + coin * passage.coin_kept } else { (s.coin - coin * (1.0 - passage.coin_kept)).max(0.0) };
                let robbed = food * (1.0 - passage.kept);
                let from_store = robbed.min(s.store);
                s.store -= from_store;
                s.grain = (s.grain - (robbed - from_store)).max(0.0);
                continue;
            }
            sell_abroad(world, id, (a, holder), (b, buyer));
        }
    }
}

/// Returns how much food and coin was paid.
pub(crate) fn sell_abroad(world: &mut World, id: SimId, (a, seller): (usize, SimId), (b, buyer): (usize, SimId)) -> (f32, f32) {
    let price = going_rate(world, id);
    let paid = settle_price(world, buyer, seller, price);
    part(world, id);
    intertribal::move_sim(world, a, b, id);
    hand_over(world, id, buyer);
    world.stats.bondage.sold_abroad += 1;
    world.stats.bondage.sale_food += price;
    world.shift_relation(world.tribes[a].id, world.tribes[b].id, TRADE_WARMTH);
    paid
}

/// Whether someone has small children around them.
pub(crate) fn has_young(world: &World, id: SimId) -> bool {
    let near = |&c: &SimId| {
        let c = world.sim(c);
        c.alive && c.age < ages::FORAGING && c.tribe == world.sim(id).tribe
    };
    world.sim(id).children.iter().any(near)
}

/// Monthly chance that someone bound in tribe `t` tries to get away.
pub(crate) fn urge_to_run(world: &World, t: usize, id: SimId) -> f32 {
    let s = world.sim(id);
    let Some(bond) = s.bond else { return 0.0 };
    let h = world.sim(bond.holder);
    let unwatched = !camp::within_reach(world, id, bond.holder) || h.sits_out || h.combat_power(world) < 0.7 * s.combat_power(world);
    let urge = RUN_RATE
        + RUN_HUNGER * s.starvation.max(0.0)
        + RUN_HARSH * world.tribes[t].customs[culture::HARSHNESS]
        + if world.month < s.beaten_until { RUN_BEATEN } else { 0.0 }
        + if unwatched { RUN_UNWATCHED } else { 0.0 }
        + if mining::sent_down(world, s) { RUN_MINED } else { 0.0 }
        + if s.sells_company { RUN_SOLD } else { 0.0 };
    let ties = if has_young(world, id) || s.carrying.is_some() { RUN_MOTHER } else if s.partner.is_some() { RUN_MARRIED } else { 1.0 } * if bond.kind == Kind::Slave { 1.0 } else { RUN_DEBTOR };
    let kept = if servants::indoors(world, id) { servants::HOUSE_RUN } else { 1.0 };
    (urge * crate::unfree::runs(world) * ties * kept * (1.25 - 0.5 * s.t(Trait::Loyalty) / 100.0)).clamp(0.0, 1.0)
}

/// Where someone was taken from, if it is next to tribe `t`.
fn way_home(world: &World, t: usize, id: SimId) -> Option<usize> {
    let (_, home) = world.sim(id).captured_from?;
    intertribal::neighbours_of(world, t).into_iter().find(|&b| world.tribes[b].id == home)
}

fn runaways(world: &mut World) {
    let homes = homes(world);
    for id in world.bound.clone() {
        let s = world.sim(id);
        // Those who rose this month may be gone already.
        let Some(&t) = homes.get(&id).filter(|_| s.alive && s.is_adult() && s.bond.is_some()) else { continue };
        if !world.tribes[t].members.contains(&id) {
            continue;
        }
        if crate::living::is(world, id) { continue; }
        let urge = urge_to_run(world, t, id);
        if world.bondage_rng.gen_bool(urge as f64) {
            run_away(world, t, id);
        }
    }
}

fn gets_away(harsh: f32) -> f64 {
    (RUN_SUCCESS - RUN_HUNTED * harsh).clamp(0.0, 1.0) as f64
}

pub(crate) fn escape(world: &World, t: usize, id: SimId) -> Result<(f64, String), &'static str> {
    let s = world.sim(id);
    if s.bond.is_none() && (!s.is_bound(world.month) || s.patron.is_none()) { return Err("nobody holds you"); }
    let route = if world.cfg.outcasts || way_home(world, t, id).is_some() { 1.0 } else { nobility::refuge_chance(world, t) };
    if route == 0.0 { return Err("there is nowhere to run"); }
    let harsh = world.tribes[t].customs[culture::HARSHNESS];
    let risk = if harsh >= CRUEL { "If caught you may be beaten or killed." } else { "If caught you will be beaten." };
    Ok((route * gets_away(harsh), risk.into()))
}

/// Someone runs: home if they can, or else into the wild.
pub(crate) fn run_away(world: &mut World, t: usize, id: SimId) {
    let s = world.sim(id);
    let Some(holder) = s.bond.map(|b| b.holder).or(s.patron.filter(|_| s.is_bound(world.month))) else { return };
    let home = way_home(world, t, id);
    let refuge = if home.is_none() { nobility::sanctuary(world, t) } else { None };
    if home.is_none() && refuge.is_none() && !world.cfg.outcasts {
        return;
    }
    let harsh = world.tribes[t].customs[culture::HARSHNESS];
    let tribe = world.tribes[t].id;
    if !world.bondage_rng.gen_bool(gets_away(harsh)) {
        world.stats.bondage.escapes_caught += 1;
        if harsh >= CRUEL && world.bondage_rng.gen_bool(KILLED_CAUGHT) {
            world.kill_by(id, DeathCause::Punishment, Some(holder), Some("for running away".into()));
        } else {
            world.holdings_mut(id).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        }
        return;
    }
    if let Some(b) = home {
        go_home(world, t, b, &[id]);
        world.stats.bondage.escapes_home += 1;
        let text = format!("{}, a captive of the {}, got away and came home to the {}", person(id), people(tribe), people(world.tribes[b].id));
        world.chronicle(ChronicleKind::Tribe, 1, world.tribes[b].id, text);
    } else if let Some(b) = refuge {
        free(world, id);
        nobility::arrived(world, t, b, 1);
        intertribal::move_sim(world, t, b, id);
        let host = nobility::host(world, b).filter(|&h| h != id);
        follow(world, id, host);
        let fallback = world.tribes[b].members.iter().map(|&m| world.sim(m).camp).find(|&c| c != camp::NO_CAMP).or_else(|| world.tribes[b].cells.first().copied()).unwrap_or(world.sim(id).camp);
        world.sim_mut(id).camp = host.map_or(fallback, |h| world.sim(h).camp);
        let text = format!("{}, who was held by the {}, got away and found refuge among the {}, where all stand equal", person(id), people(tribe), people(world.tribes[b].id));
        world.chronicle(ChronicleKind::Tribe, 1, world.tribes[b].id, text);
    } else {
        free(world, id);
        outcasts::take_to_the_wild(world, t, &[id]);
        world.stats.bondage.escapes_wild += 1;
    }
    violence::resent(world, id, holder, 0.6, Cause::Beaten);
}

/// Someone taken from tribe `b` is among their own people again, with any family
/// who got away with them.
fn go_home(world: &mut World, t: usize, b: usize, family: &[SimId]) {
    let couples = marriage::couples_among(world, family);
    for &id in family {
        let kin = world.sim(id).captured_from.map(|x| x.0).filter(|&p| world.sim(p).alive && world.tribes[b].members.contains(&p));
        free(world, id);
        intertribal::move_sim(world, t, b, id);
        follow(world, id, kin);
    }
    for (man, wife) in couples {
        marriage::marry(world, man, wife);
    }
}

/// Where the bound are many, all of a tribe's may rise together, whoever holds them.
fn revolt_stage(world: &mut World, t: usize) {
    let Some((chance, bound)) = revolt_chance(world, t) else { return };
    if world.bondage_rng.gen_bool(chance as f64) {
        revolt(world, t, &bound);
    }
}

/// Monthly chance that the bound of tribe `t` rise, and who they are, if there are
/// enough of them to.
pub(crate) fn revolt_chance(world: &World, t: usize) -> Option<(f32, Vec<SimId>)> {
    let adults: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    let bound: Vec<SimId> = adults.iter().copied().filter(|&id| world.sim(id).bond.is_some()).collect();
    let harsh = world.tribes[t].customs[culture::HARSHNESS];
    let fit = bound.iter().filter(|&&id| !world.sim(id).sits_out).count();
    let many = bound.len() as f32 >= REVOLT_SHARE * adults.len() as f32 || harsh >= HARSH && bound.len() >= REVOLT_HARSH;
    if fit < REVOLT_LEAST || !many {
        return None;
    }
    let hunger = bound.iter().map(|&id| world.sim(id).starvation.max(0.0)).sum::<f32>() / bound.len() as f32;
    let share = bound.len() as f32 / adults.len() as f32 / REVOLT_SHARE;
    let led = world.tribes[t].chief.is_some_and(|c| world.sim(c).alive);
    let guarded = adults.iter().any(|&id| warbands::war_party(world, id).is_some());
    let weak = 1.0 + if led { 0.0 } else { 0.5 } + if guarded { 0.0 } else { 0.3 };
    let mined = bound.iter().filter(|&&id| mining::sent_down(world, world.sim(id))).count() as f32 / bound.len() as f32;
    let chance = REVOLT_RATE * crate::unfree::rises(world) * (0.4 + 1.6 * harsh) * (1.0 + 3.0 * hunger) * share.min(3.0) * weak * (1.0 + REVOLT_MINED * mined) * nobility::quiet(world, &world.tribes[t]);
    Some((chance.clamp(0.0, 1.0), bound))
}

/// The bound of tribe `t` rise against whoever holds them: all who are fit to.
pub(crate) fn revolt(world: &mut World, t: usize, bound: &[SimId]) -> bool {
    let harsh = world.tribes[t].customs[culture::HARSHNESS];
    let division = world.tribes[t].customs[culture::DIVISION];
    let mut rebels: Vec<SimId> = bound.iter().copied().filter(|&id| !world.sim(id).sits_out).collect();
    let mut masters: Vec<SimId> = rebels.iter().filter_map(|&id| world.sim(id).bond.map(|b| b.holder)).filter(|&h| world.sim(h).alive).collect();
    masters.sort_unstable();
    masters.dedup();
    if rebels.len() < REVOLT_LEAST / 2 || masters.is_empty() {
        return false;
    }
    let chief = world.tribes[t].chief.filter(|&c| world.sim(c).alive);
    let mut guards = masters.clone();
    for id in world.tribes[t].members.clone() {
        let s = world.sim(id);
        if guards.contains(&id) || !s.alive || !s.is_adult() || s.bond.is_some() || !specialists::goes_to_war(s) {
            continue;
        }
        let sworn = s.warband.is_some() || specialists::is_fighter(s) || chief == Some(id);
        let comes = if sworn { 0.8 } else { AT_HAND * culture::fights(s, division) as f64 };
        if world.bondage_rng.gen_bool(comes.clamp(0.0, 1.0)) {
            guards.push(id);
        }
    }
    let power = |side: &[SimId]| side.iter().map(|&id| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, side)).sum::<f32>();
    let (ours, theirs) = ((power(&rebels) * DESPERATION).to_the(1.5), power(&guards).to_the(1.5));
    let won = theirs <= 0.0 || world.bondage_rng.gen_bool((ours / (ours + theirs)).clamp(0.0, 1.0) as f64);
    world.stats.bondage.revolts += 1;

    let mark = world.chronicle.len();
    let (tribe, leader) = (world.tribes[t].id, boldest(world, &rebels));
    let mut dead = 0;
    for (side, lost) in [(&rebels, !won), (&guards, won)] {
        for &id in side {
            // Those known to be cruel are sought out.
            let hated = lost && won && masters.contains(&id) && harsh >= HARSH;
            let risk = if hated { 0.5 * harsh as f64 } else if lost { REVOLT_LOST } else { REVOLT_WON };
            if world.bondage_rng.gen_bool(risk) {
                world.kill_by(id, DeathCause::Raid, None, Some("in a revolt of the bound".into()));
                dead += 1;
            }
        }
    }
    rebels.retain(|&id| world.sim(id).alive);
    if won {
        world.stats.bondage.revolts_won += 1;
        rebels.sort_by(|&a, &b| world.sim(b).combat_power(world).total_cmp(&world.sim(a).combat_power(world)).then(a.cmp(&b)));
        let freed = with_families(world, t, &rebels, bound);
        let n = freed.iter().filter(|&&id| world.sim(id).bond.is_some() || bound.contains(&id)).count();
        take_food(world, &freed, &masters);
        let land = if freed.len() >= FREE_PEOPLE { land_to_seize(world, t, (freed.len() / 8).clamp(1, 3)) } else { Vec::new() };
        if !land.is_empty() {
            freed.iter().for_each(|&id| free(world, id));
            let new = outcasts::found_free(world, t, &freed, &land);
            world.stats.bondage.revolts_freed_tribes += 1;
            let text = format!("{} led {n} of those held by the {} in a rising, won their freedom, and founded the {}", person(leader), people(tribe), people(new));
            world.chronicle_battle(mark, ChronicleKind::War, 3, new, text, None);
            if let Some(b) = world.tribe_index(new) {
                let [speaks, spoken] = [b, t].map(|x| world.tribes[x].language.family);
                tongue::tell_revival(world, new, speaks, tribe, spoken);
                nobility::freed(world, b);
                belief::liberation_faith(world, b, leader_of_the_freed(world, b, leader), true);
            }
        } else {
            let gone = break_out(world, t, &freed);
            let text = format!("{} led {n} of those held by the {} in a revolt, and they won their freedom{gone}", person(leader), people(tribe));
            world.chronicle_battle(mark, ChronicleKind::War, 3, tribe, text, None);
        }
    } else {
        let month = world.month;
        for &id in &rebels {
            if world.bondage_rng.gen_bool((0.3 * harsh * harsh).clamp(0.0, 1.0) as f64) || id == leader && harsh >= HARSH {
                world.kill_by(id, DeathCause::Punishment, chief.or(masters.iter().copied().find(|&m| world.sim(m).alive)), Some("for rising against their holders".into()));
                dead += 1;
            } else {
                world.holdings_mut(id).beaten_until = month + 1 + crime::BEATEN_MONTHS;
            }
        }
        let text = format!("{} led a revolt of those held by the {}, and it was put down", person(leader), people(tribe));
        world.chronicle_battle(mark, ChronicleKind::War, 2, tribe, text, None);
    }
    world.stats.bondage.revolt_deaths += dead;
    won
}

/// Who leads the tribe that rebels founded, if `leader` fell in the rising.
fn leader_of_the_freed(world: &World, b: usize, leader: SimId) -> SimId {
    if world.sim(leader).alive { leader } else { outcasts::head(world, b).unwrap_or(leader) }
}

/// Whoever the others would follow into a fight.
fn boldest(world: &World, rebels: &[SimId]) -> SimId {
    let bold = |id: SimId| world.sim(id).combat_power(world) * (0.5 + world.sim(id).t(Trait::Ambition) / 100.0);
    rebels.iter().copied().max_by(|&a, &b| bold(a).total_cmp(&bold(b)).then(b.cmp(&a))).expect("there are rebels")
}

/// Those of tribe `t` who go free with the rebels: husbands and wives who are held
/// too, or were when it began (`bound`), and all their children who aren't grown.
fn with_families(world: &World, t: usize, rebels: &[SimId], bound: &[SimId]) -> Vec<SimId> {
    let members = &world.tribes[t].members;
    let mut all = rebels.to_vec();
    for &id in rebels {
        for p in marriage::spouses(world.sim(id)) {
            let s = world.sim(p);
            if s.alive && (s.bond.is_some() || bound.contains(&p)) && members.contains(&p) && !all.contains(&p) {
                all.push(p);
            }
        }
    }
    let children: Vec<SimId> = members.iter().copied().filter(|&c| goes_along(world, t, c, &all)).collect();
    all.extend(children);
    all
}

/// Whether someone is the child of any of `adults`, too young to stay behind:
/// children go with their mother, or with their father if she isn't there.
fn goes_along(world: &World, t: usize, child: SimId, adults: &[SimId]) -> bool {
    let here = |&p: &SimId| world.sim(p).alive && world.tribes[t].members.contains(&p);
    let s = world.sim(child);
    s.alive && s.is_born() && !s.is_adult() && s.mother.filter(here).or(s.father.filter(here)).is_some_and(|p| adults.contains(&p))
}

/// Rebels who won take what food they can carry from those who held them.
fn take_food(world: &mut World, freed: &[SimId], masters: &[SimId]) {
    let adults: Vec<SimId> = freed.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    let bearers = if adults.is_empty() { freed } else { &adults };
    if bearers.is_empty() {
        return;
    }
    let mut wanted = REBEL_CARRY * freed.len() as f32;
    let (mut got_store, mut got_grain, mut weighted_seed) = (0.0f32, 0.0f32, 0.0f32);
    for &m in masters {
        if wanted <= 0.0 {
            break;
        }
        let s = world.sim_mut(m);
        let from_store = s.store.min(wanted).max(0.0);
        s.store -= from_store;
        wanted -= from_store;
        got_store += from_store;
        if wanted > 0.0 && s.grain > 0.0 {
            let from_grain = s.grain.min(wanted).max(0.0);
            let seed = s.seed;
            s.grain -= from_grain;
            wanted -= from_grain;
            got_grain += from_grain;
            weighted_seed += from_grain * seed;
        }
    }
    let each_store = got_store / bearers.len() as f32;
    let each_grain = got_grain / bearers.len() as f32;
    let seed = if got_grain > 0.0 { weighted_seed / got_grain } else { 0.0 };
    for &id in bearers {
        let s = world.sim_mut(id);
        s.store += each_store;
        if each_grain > 0.0 {
            farm::add_grain(s, each_grain, seed);
        }
    }
}

/// Ground that people who rose in tribe `t` could make their own: up to `want`
/// contiguous border parcels away from the main camp, preferring fertile land
/// and leaving the old tribe at least one parcel; or if it has but one, open
/// land beside it.
fn land_to_seize(world: &World, t: usize, want: usize) -> Vec<usize> {
    let tribe = &world.tribes[t];
    if tribe.outcast.is_some() || want == 0 {
        return Vec::new();
    }
    if tribe.cells.len() < 2 {
        let mut open = world.land.open_frontier(&tribe.cells, tech::outfit(world, tribe));
        open.sort_by(|&a, &b| world.land.fertility.arable(b).total_cmp(&world.land.fertility.arable(a)).then(a.cmp(&b)));
        return open.into_iter().take(want).collect();
    }
    let main = intertribal::main_camp(world, t);
    let border = |c: usize| world.land.neighbours(c).into_iter().any(|n| world.land.owner[n] != tribe.id);
    let away = |c: usize| main.map_or(0, |m| camp::distance(world, m, c));
    let arable = |c: usize| (world.land.fertility.arable(c) * 1000.0) as i32;
    let rank = |c: usize| (Some(c) != main, !belief::holds(world, tribe, c), border(c), arable(c), away(c), std::cmp::Reverse(c));
    let Some(first) = tribe.cells.iter().copied().max_by_key(|&c| rank(c)) else { return Vec::new() };
    let mut seized = vec![first];
    let cap = want.min(tribe.cells.len() - 1);
    while seized.len() < cap {
        let next = tribe
            .cells
            .iter()
            .copied()
            .filter(|c| !seized.contains(c) && Some(*c) != main && seized.iter().any(|&s| world.land.neighbours(s).contains(c)))
            .max_by_key(|&c| (!belief::holds(world, tribe, c), arable(c), away(c), std::cmp::Reverse(c)));
        match next {
            Some(c) => seized.push(c),
            None => break,
        }
    }
    seized
}

/// Rebels who won go: each family home if the people of one of them are near, or
/// else all together into the wild. Returns the end of the story, in words.
fn break_out(world: &mut World, t: usize, freed: &[SimId]) -> &'static str {
    if freed.is_empty() {
        return ", though none lived to see it";
    }
    let mut together = Vec::new();
    let mut gone: Vec<SimId> = Vec::new();
    for &id in freed {
        if gone.contains(&id) {
            continue;
        }
        let mut family = vec![id];
        let mut i = 0;
        while i < family.len() {
            let spouses = marriage::spouses(world.sim(family[i])).into_iter();
            family.extend(spouses.filter(|p| freed.contains(p) && !family.contains(p)).collect::<Vec<_>>());
            i += 1;
        }
        let young: Vec<SimId> = freed.iter().copied().filter(|&c| !family.contains(&c) && goes_along(world, t, c, &family)).collect();
        family.extend(young);
        gone.extend(&family);
        match family.iter().find_map(|&f| way_home(world, t, f)) {
            Some(b) => {
                go_home(world, t, b, &family);
                world.stats.bondage.escapes_home += family.len() as u32;
            }
            None => {
                family.iter().for_each(|&f| free(world, f));
                together.extend(family);
            }
        }
    }
    if together.is_empty() {
        return " and went home";
    }
    if !world.cfg.outcasts {
        return "";
    }
    outcasts::take_to_the_wild(world, t, &together);
    world.stats.bondage.escapes_wild += together.len() as u32;
    " and went into the wild together"
}

// ---- Keeping the books ----

/// Someone in the active tribe has died: whoever they held passes to an heir, and
/// if they were a concubine, she is no longer.
pub fn died(world: &mut World, dead: SimId) {
    if !world.cfg.bondage {
        return;
    }
    part(world, dead);
    if held_by(world, dead).next().is_some() {
        let members = world.tribe.members.clone();
        pass_on(world, dead, &members);
    }
}

/// Those someone held, who died, left or was carried off, pass to their eldest free
/// child, spouse, strongest follower or patron among `members`; but the mother of
/// his child, or who carries one, goes free, and so does
/// anyone with nobody left to hold them but their own children.
fn pass_on(world: &mut World, dead: SimId, members: &[SimId]) {
    let here = |world: &World, h: SimId| h != dead && could_hold(world, h) && members.contains(&h);
    let d = world.sim(dead);
    let mut heirs: Vec<SimId> = d.children.iter().copied().filter(|&c| here(world, c)).collect();
    heirs.sort_by_key(|&c| (std::cmp::Reverse(world.sim(c).age), c));
    heirs.extend(marriage::spouses(d).into_iter().filter(|&p| here(world, p)));
    let followers = members.iter().copied().filter(|&m| world.sim(m).patron == Some(dead) && here(world, m));
    heirs.extend(followers.max_by(|&a, &b| world.sim(a).combat_power(world).total_cmp(&world.sim(b).combat_power(world)).then(b.cmp(&a))));
    heirs.extend(d.patron.filter(|&p| here(world, p)));
    // Those who went along with someone still alive are still theirs.
    for id in held_by(world, dead).filter(|id| members.contains(id)).collect::<Vec<_>>() {
        let mother = world.sim(id).concubine_of == Some(dead) && carries_on_his_line(world, id, dead);
        let heir = heirs.iter().copied().find(|&h| h != id && !social::close_kin(world.sim(h), world.sim(id)) && (!is_slave(world.sim(id)) || room_for(world, h, 1)));
        if mother {
            free(world, id);
            world.stats.bondage.freed_widowed += 1;
            follow(world, id, heir);
        } else if let Some(h) = heir {
            // Time served counts on.
            let since = world.sim(id).bond.map(|b| b.since);
            hand_over(world, id, h);
            if let (Some(b), Some(since)) = (&mut world.sim_mut(id).bond, since) {
                b.since = since;
            }
            world.stats.captives_inherited += 1;
        } else {
            free(world, id);
            world.sim_mut(id).patron = None;
            world.stats.captives_freed += 1;
        }
    }
}

/// Once a month, with every tribe in its place: those whose holder died, was bound
/// or left pass on or go free, those who have paid are let go, and everyone's
/// patron is whoever holds them.
pub fn upkeep(world: &mut World) {
    if !world.cfg.bondage {
        return;
    }
    crate::unfree::month(world);
    if !world.bound.is_empty() {
        settle_books(world);
    }
    for t in 0..world.tribes.len() {
        for i in 0..world.tribes[t].members.len() {
            let id = world.tribes[t].members[i];
            world.holdings_mut(id).holds = 0;
        }
    }
    for id in world.bound.clone() {
        if let Some(b) = world.sim(id).bond.filter(|b| b.kind == Kind::Slave) {
            world.holdings_mut(b.holder).holds += 1;
        }
    }
}

fn settle_books(world: &mut World) {
    let mut place = vec![u32::MAX; world.sims.len()];
    for (t, tribe) in world.tribes.iter().enumerate() {
        for &m in &tribe.members {
            place[m as usize] = t as u32;
        }
    }
    for id in world.bound.clone() {
        let s = world.sim(id);
        if !s.alive || s.bond.is_none() || place[id as usize] == u32::MAX {
            free(world, id);
            continue;
        }
        let bond = s.bond.expect("just checked");
        let at = place[id as usize];
        if world.tribes[at as usize].chief == Some(id) {
            free(world, id);
            world.sim_mut(id).patron = None;
            continue;
        }
        let h = world.sim(bond.holder);
        // Whoever goes off to another people leaves those they held to their family, as the dead do.
        if !h.alive || (h.bond.is_none() && place[bond.holder as usize] != at) {
            let members = world.tribes[at as usize].members.clone();
            pass_on(world, bond.holder, &members);
        } else if let Some(over) = h.bond {
            if over.holder != id && could_hold(world, over.holder) && place[over.holder as usize] == at && (!is_slave(s) || room_for(world, over.holder, 1)) {
                hand_over(world, id, over.holder);
            } else {
                let_go(world, id);
            }
        }
    }
    let month = world.month;
    for id in world.bound.clone() {
        let s = world.sim(id);
        let Some(bond) = s.bond else { continue };
        // The month to come is the first they would no longer be bound.
        if bond.kind != Kind::Slave && (bond.owed <= 0.0 || month + 1 >= s.bound_until) {
            free(world, id);
            follow(world, id, Some(bond.holder));
            world.stats.bondage.freed_debt += 1;
            continue;
        }
        // Nobody free answers to someone who doesn't answer for themself.
        for f in world.tribes[place[id as usize] as usize].members.clone() {
            if f != id && world.sim(f).patron == Some(id) {
                let to = Some(bond.holder).filter(|&h| h != f);
                follow(world, f, to);
            }
        }
        let s = world.sim_mut(id);
        s.patron = Some(bond.holder);
        s.bound_until = if bond.kind == Kind::Slave { u32::MAX } else { s.bound_until };
        if social::would_cycle(world, id, bond.holder) {
            world.sim_mut(bond.holder).patron = None;
        }
        if married_since(world, id) {
            part(world, id);
        }
    }
    let gone: Vec<SimId> = world.bound.iter().copied().filter(|&id| world.sim(id).bond.is_none()).collect();
    world.bound.retain(|id| !gone.contains(id));
}

/// Whether a concubine has since been married.
fn married_since(world: &World, id: SimId) -> bool {
    world.sim(id).concubine_of.is_some() && world.sim(id).partner.is_some()
}

/// Whoever held someone is gone, and nobody took their place.
fn let_go(world: &mut World, id: SimId) {
    free(world, id);
    world.sim_mut(id).patron = None;
    world.stats.captives_freed += 1;
}

/// People owned, people working something off, and concubines, over all tribes.
pub fn count(world: &World) -> (u32, u32, u32) {
    let held = || world.bound.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_born());
    let slaves = held().filter(|s| is_slave(s)).count() as u32;
    (slaves, held().filter(|s| s.bond.is_some()).count() as u32 - slaves, held().filter(|s| s.concubine_of.is_some()).count() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crime::Deed;
    use crate::food::food_stage;
    use crate::life;
    use crate::rest::TRAIN_FOOD;
    use crate::sim::Sex;
    use crate::world::Config;

    /// Next to nothing but people, and what binds them.
    fn bare(tribes: u32, n: u32) -> Config {
        Config {
            grid: 8,
            founding_tribes: tribes,
            starting_population: n,
            years: 0,
            challenges: false,
            crime: false,
            spoilage: 0.0,
            farming: false,
            farming_tribes: 0,
            depletion: false,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: false,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            urbanisation: false,
            advanced_tech: false,
            warbands: false,
            ..Config::flat()
        }
    }

    /// Fed, single, unrelated men of 24, all alike, everyone their own head.
    fn alike(w: &mut World) {
        for t in &mut w.tribes {
            t.customs = [0.5; culture::COUNT];
            t.customs[culture::POLYGYNY] = 0.0;
            t.customs[culture::DIVISION] = 0.0;
        }
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.starvation, s.foraged, s.sex) = (None, None, 299, -1.0, 3.0, Sex::Male);
            (s.wives, s.mother, s.father, s.children) = (Vec::new(), None, None, Vec::new());
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
    }

    /// The only tribe, which is the active one.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let mut w = World::new(bare(1, n), 6);
        alike(&mut w);
        let m = w.tribes[0].members.clone();
        w.activate(0);
        (w, m)
    }

    /// Two tribes next to each other, neither of them active.
    fn neighbours(n: u32) -> (World, Vec<SimId>, Vec<SimId>) {
        let mut w = World::new(bare(2, n), 6);
        alike(&mut w);
        for c in 0..w.land.len() {
            let t = (c % w.land.side >= w.land.side / 2) as usize;
            w.land.owner[c] = w.tribes[t].id;
        }
        for t in 0..2 {
            w.tribes[t].cells = (0..w.land.len()).filter(|&c| w.land.owner[c] == w.tribes[t].id).collect();
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        assert_eq!(intertribal::neighbours_of(&w, 0), vec![1]);
        (w, a, b)
    }

    fn slave(w: &mut World, id: SimId, holder: SimId) {
        bind(w, id, holder, Kind::Slave, 0.0);
    }

    #[test]
    fn whoever_is_played_neither_buys_a_slave_nor_takes_a_concubine() {
        let (mut w, m) = world(8);
        woman(&mut w, m[1]);
        slave(&mut w, m[1], m[0]);
        w.sim_mut(m[0]).store = 40.0;
        assert!(could_buy(&w, m[0], 6.0) && could_keep(&w, m[0], m[1], 0.0, 0.5));
        crate::living::play_here(&mut w, m[0]);
        assert!(!could_buy(&w, m[0], 6.0));
        assert!(!could_keep(&w, m[0], m[1], 0.0, 0.5));
    }

    #[test]
    fn stores_let_a_household_keep_captives_until_the_food_is_spoken_for() {
        let (mut w, a, b) = neighbours(8);
        w.cfg.provisioned_bondage = true;
        let holder = a[0];
        (w.sim_mut(holder).store, w.sim_mut(holder).grain) = (6.0, 0.0);
        for &id in &a {
            let s = w.sim_mut(id);
            s.fields.clear();
            s.pits.clear();
            s.grain = 0.0;
        }
        for c in [culture::HARSHNESS, culture::HEREDITARY] {
            w.tribes[0].customs[c] = 0.9;
        }
        assert!(local_slaving(&w, &w.tribes[0]) < SLAVERS);
        assert!(!capture(&mut w, 1, 0, b[0], holder));
        assert!(w.tribes[1].members.contains(&b[0]) && w.sim(b[0]).bond.is_none());
        for &id in &a {
            w.sim_mut(id).grain = 3.0;
        }
        w.sim_mut(holder).grain = 8.0;
        assert!(local_slaving(&w, &w.tribes[0]) >= SLAVERS);
        assert!(capture(&mut w, 1, 0, b[0], holder));
        assert!(capture(&mut w, 1, 0, b[1], holder));
        assert!(!capture(&mut w, 1, 0, b[2], holder));
        assert_eq!((held_by(&w, holder).count(), w.stats.bondage.enslaved_war), (2, 2));
        w.sim_mut(holder).grain = 4000.0;
        assert!(room_for(&w, holder, 18));
        assert!(!room_for(&w, holder, 28), "even a large store has limits");
    }

    #[test]
    fn a_starving_person_can_sell_themselves_to_a_hearth_that_can_feed_them() {
        let (mut w, m) = world(6);
        w.cfg.provisioned_bondage = true;
        let (holder, hungry) = (m[0], m[1]);
        w.sim_mut(holder).store = 10.0;
        w.sim_mut(hungry).starvation = 0.95;
        for _ in 0..100 {
            sell_oneself(&mut w, hungry);
        }
        assert!(w.bound.is_empty());
        w.sim_mut(holder).grain = 8.0;
        for _ in 0..100 {
            sell_oneself(&mut w, hungry);
            if !w.bound.is_empty() {
                break;
            }
        }
        let b = bond(&w, hungry);
        assert_eq!((b.kind, b.holder, w.stats.bondage.self_indentured), (Kind::Debt, holder, 1));
    }

    #[test]
    fn the_old_capture_path_ignores_stores_and_adds_no_draws() {
        use rand::RngCore;

        let (mut w, a, b) = neighbours(8);
        assert!(!w.cfg.provisioned_bondage);
        let mut bondage = w.bondage_rng.clone();
        let mut vice = w.vice_rng.clone();
        assert!(capture(&mut w, 1, 0, b[0], a[0]));
        assert_eq!(w.bondage_rng.next_u64(), bondage.next_u64());
        assert_eq!(w.vice_rng.next_u64(), vice.next_u64());
    }

    fn woman(w: &mut World, id: SimId) {
        w.sim_mut(id).sex = Sex::Female;
    }

    /// `woman` is a slave of `man`'s, and his concubine.
    fn concubine(w: &mut World, id: SimId, man: SimId) {
        woman(w, id);
        slave(w, id, man);
        take(w, man, id);
    }

    /// A child of these two, of this age.
    fn child(w: &mut World, mother: SimId, father: SimId, age: u32) -> SimId {
        let genome = w.sim(mother).genome.clone();
        let c = w.add_sim(genome, Some(mother), Some(father), age);
        w.tribe.members.push(c);
        w.sim_mut(mother).children.push(c);
        w.sim_mut(father).children.push(c);
        c
    }

    /// All the food in store, in granaries and in people's bodies.
    fn food(w: &World) -> f32 {
        w.sims.iter().filter(|s| s.alive).map(|s| s.store + s.grain - s.starvation).sum()
    }

    fn bond(w: &World, id: SimId) -> Bond {
        w.sim(id).bond.expect("is bound")
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    // ---- War captives ----

    #[test]
    fn the_conquered_pay_whoever_fed_them_before_they_are_carried_off() {
        let mut w = World::new(Config { camps: true, ..bare(1, 8) }, 1);
        let m = w.tribes[0].members.clone();
        for &id in &m[..3] {
            let s = w.sim_mut(id);
            (s.age, s.camp, s.patron, s.store, s.grain, s.debt) = (300, 0, None, 0.0, 0.0, 0.0);
        }
        (w.sim_mut(m[1]).patron, w.sim_mut(m[1]).debt, w.sim_mut(m[1]).store) = (Some(m[2]), 2.0, 5.0);
        // No tribe is active when one conquers another.
        assert!(w.between_months() && bind(&mut w, m[1], m[0], Kind::Slave, 0.0));
        assert_eq!((w.sim(m[2]).store, w.stats.defaulted), (2.0, 0.0));
    }

    #[test]
    fn raiders_captives_are_slaves_for_good() {
        let (mut w, a, b) = neighbours(40);
        intertribal::plunder(&mut w, 0, 1, None, a[0], &a);
        let taken: Vec<SimId> = b.iter().copied().filter(|m| w.tribes[0].members.contains(m)).collect();
        assert!(!taken.is_empty() && taken.len() as u32 == w.stats.bondage.enslaved_war && w.stats.captives == w.stats.bondage.enslaved_war);
        for id in taken {
            assert_eq!((bond(&w, id).kind, bond(&w, id).holder), (Kind::Slave, a[0]));
            assert_eq!((w.sim(id).bound_until, w.sim(id).patron), (u32::MAX, Some(a[0])));
            assert!(w.sim(id).is_bound(1_000_000) && w.bound.contains(&id));
        }
        // Without it they serve ten years.
        let (mut w, a, b) = neighbours(40);
        w.cfg.bondage = false;
        intertribal::plunder(&mut w, 0, 1, None, a[0], &a);
        let taken: Vec<SimId> = b.iter().copied().filter(|m| w.tribes[0].members.contains(m)).collect();
        assert!(!taken.is_empty() && taken.iter().all(|&id| w.sim(id).bound_until == 120 && w.sim(id).bond.is_none()));
    }

    #[test]
    fn a_fight_for_land_won_brings_captives() {
        let taken = |warband: bool, slaving: f32| -> usize {
            (0..40)
                .map(|i| {
                    let (mut w, a, b) = neighbours(40);
                    (w.tribes[0].customs[culture::HARSHNESS], w.tribes[0].customs[culture::HEREDITARY]) = (slaving, slaving);
                    for _ in 0..i {
                        w.bondage_rng.gen_range(0..2u32);
                    }
                    let n = field_captives(&mut w, 0, 1, &b[..4], a[0], &a, warband);
                    let bound: Vec<SimId> = b.iter().copied().filter(|&m| w.sim(m).bond.is_some()).collect();
                    assert!(n <= if slaving > SLAVERS { 3 } else { 2 } && bound.len() == n);
                    assert!(bound.iter().all(|m| b[..4].contains(m) && bond(&w, *m).holder == a[0] && w.tribes[0].members.contains(m)));
                    n
                })
                .sum()
        };
        let (with, without, slavers) = (taken(true, 0.0), taken(false, 0.0), taken(true, 1.0));
        assert!(without > 0 && with > without && slavers > with, "{with}, {without} and {slavers}");
    }

    #[test]
    fn some_of_a_conquered_people_are_enslaved() {
        let share = |harshness: f32| {
            let (mut w, a, b) = neighbours(80);
            w.sim_mut(b[1]).age = TOO_OLD;
            w.tribes[1].chief = Some(b[0]);
            let mut customs = w.tribes[0].customs;
            (customs[culture::HARSHNESS], customs[culture::SPARE_MEN]) = (harshness, 1.0);
            intertribal::absorb(&mut w, 0, 1, a[0], &a[..5], &customs);
            assert!(w.sim(b[0]).bond.is_none() && w.sim(b[1]).bond.is_none(), "not the chief, nor the old");
            let bound = b.iter().filter(|&&m| w.sim(m).bond.is_some()).count();
            assert!(4 * bound <= 3 * b.len() && bound as u32 == w.stats.bondage.enslaved_war);
            assert!(b.iter().filter_map(|&m| w.sim(m).bond).all(|b| b.kind == Kind::Slave && b.holder == a[0]));
            bound
        };
        let (kind, harsh) = (share(0.0), share(1.0));
        assert!(kind > 0 && harsh > kind, "{kind} and {harsh}");
    }

    #[test]
    fn a_slave_costs_what_they_are_worth() {
        let (mut w, m) = world(4);
        assert_eq!(price(&w, m[0]), 6.0);
        w.sim_mut(m[0]).age = 45 * 12;
        assert!((4.0..5.0).contains(&price(&w, m[0])));
        w.sim_mut(m[0]).age = 60;
        assert!((4.0..5.0).contains(&price(&w, m[0])));
    }

    #[test]
    fn a_ransom_buys_a_slave_free_but_not_a_concubine() {
        let set = |kept: bool| {
            let (mut w, a, b) = neighbours(20);
            woman(&mut w, b[0]);
            capture(&mut w, 1, 0, b[0], a[0]);
            w.sim_mut(b[0]).captured_from = Some((b[1], w.tribes[1].id));
            if kept {
                take(&mut w, a[0], b[0]);
            }
            for id in [a[0], b[1]] {
                w.sim_mut(id).traits.set(Trait::Generosity, 100.0);
            }
            w.sim_mut(b[0]).traits.set(Trait::Loyalty, 100.0);
            w.sim_mut(b[1]).store = 50.0;
            for _ in 0..200 {
                intertribal::ransoms(&mut w);
            }
            (w, a, b)
        };
        let (w, a, b) = set(false);
        assert!(w.sim(b[0]).bond.is_none() && !w.sim(b[0]).is_bound(0) && w.bound.is_empty());
        assert!(w.tribes[1].members.contains(&b[0]) && close(w.sim(b[1]).store, 44.0) && close(w.sim(a[0]).store, 6.0));
        assert!(w.sim(b[0]).debt < DEFAULT_HARSH, "nor is she held for it at home");
        let (w, a, b) = set(true);
        assert_eq!(bond(&w, b[0]).holder, a[0]);
        assert_eq!(w.stats.ransoms, 0);
    }

    #[test]
    fn someone_taken_back_by_their_own_people_is_free() {
        let (mut w, a, b) = neighbours(20);
        capture(&mut w, 1, 0, b[0], a[0]);
        assert!(w.sim(b[0]).bond.is_some());
        capture(&mut w, 0, 1, b[0], b[1]);
        assert!(w.sim(b[0]).bond.is_none() && w.bound.is_empty() && w.tribes[1].members.contains(&b[0]));
    }

    #[test]
    fn whoever_is_bound_loses_what_they_had_and_led() {
        let (mut w, m) = world(8);
        w.sim_mut(m[0]).patron = Some(m[1]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[1]).patron = Some(m[3]);
        slave(&mut w, m[4], m[1]);
        (w.sim_mut(m[1]).store, w.sim_mut(m[1]).grain, w.sim_mut(m[1]).herd[0]) = (2.0, 3.0, 5.0);
        let before = food(&w);
        // Bound to someone who followed them.
        slave(&mut w, m[1], m[0]);
        assert!(close(food(&w), before));
        assert_eq!((w.sim(m[1]).store, w.sim(m[1]).grain, w.sim(m[0]).herd[0]), (0.0, 0.0, 5.0));
        assert_eq!([0, 1, 2, 4].map(|i: usize| w.sim(m[i]).patron), [Some(m[3]), Some(m[0]), Some(m[0]), Some(m[0])]);
        assert_eq!(bond(&w, m[4]).holder, m[0]);
        // Nobody who is held holds anyone.
        slave(&mut w, m[5], m[1]);
        assert!(w.sim(m[5]).bond.is_none());
        assert!(m.iter().all(|&x| w.sim(x).patron.is_none_or(|p| !social::would_cycle(&w, x, p))));
    }

    // ---- Concubines ----

    #[test]
    fn concubines_are_allowed_by_standing_even_among_the_monogamous() {
        assert_eq!([0.0, 0.5, 1.0].map(|s| allowed_concubines(0.0, s)), [1, 2, 3]);
        assert_eq!(allowed_concubines(1.0, 1.0), 4);
        let (mut w, m) = world(8);
        w.sim_mut(m[0]).traits.set(Trait::Libido, 100.0);
        for &x in &m[1..5] {
            woman(&mut w, x);
            slave(&mut w, x, m[0]);
        }
        w.tribe.standing = [(m[0], 0.5)].into_iter().collect();
        for _ in 0..500 {
            keep_company(&mut w);
        }
        assert_eq!(w.sim(m[0]).concubines.len(), 2);
        assert_eq!(w.stats.bondage.concubines_taken, 2);
        assert!(w.sim(m[0]).partner.is_none() && w.sim(m[0]).wives.is_empty() && marriage::wife_count(w.sim(m[0])) == 0);
        for &c in &w.sim(m[0]).concubines {
            assert!(w.sim(c).concubine_of == Some(m[0]) && w.sim(c).partner.is_none());
        }
    }

    #[test]
    fn only_a_grown_woman_who_is_owned_and_no_relative_is_taken() {
        let (mut w, m) = world(4);
        let refused = |w: &World| !could_keep(w, m[0], m[1], 0.0, 1.0);
        slave(&mut w, m[1], m[0]);
        assert!(refused(&w), "a man");
        woman(&mut w, m[1]);
        assert!(!refused(&w));
        w.sim_mut(m[1]).age = CONCUBINE_AGE - 1;
        assert!(refused(&w), "too young");
        w.sim_mut(m[1]).age = 299;
        w.sim_mut(m[1]).mother = Some(m[2]);
        w.sim_mut(m[0]).mother = Some(m[2]);
        assert!(refused(&w), "his sister");
        w.sim_mut(m[1]).mother = None;
        w.sim_mut(m[1]).bond.as_mut().unwrap().kind = Kind::Debt;
        assert!(refused(&w), "only working off a debt");
        w.sim_mut(m[1]).bond.as_mut().unwrap().kind = Kind::Slave;
        w.sim_mut(m[1]).partner = Some(m[3]);
        assert!(refused(&w), "married");
    }

    #[test]
    fn a_concubines_children_are_the_owners_and_born_free() {
        let (mut w, m) = world(6);
        concubine(&mut w, m[1], m[0]);
        w.cfg.specialists = true;
        w.sim_mut(m[0]).rank = 1.0;
        for _ in 0..200 {
            life::reproduction_stage(&mut w);
        }
        let baby = w.sim(m[1]).carrying.expect("conceived");
        for _ in 0..ages::BIRTH {
            life::aging_stage(&mut w);
        }
        let b = w.sim(baby);
        assert!(b.is_born() && b.father == Some(m[0]) && b.mother == Some(m[1]));
        assert!(b.bond.is_none() && b.bound_until == 0 && w.sim(m[0]).children.contains(&baby));
        assert!(b.rank > 0.5 && b.rank < 0.7, "a little below a wife's: {}", b.rank);
        assert_eq!(w.stats.bondage.concubine_births, 1);
        // Without anyone keeping her she has none.
        let (mut w, m) = world(6);
        woman(&mut w, m[1]);
        slave(&mut w, m[1], m[0]);
        for _ in 0..200 {
            life::reproduction_stage(&mut w);
        }
        assert!(w.sim(m[1]).carrying.is_none());
    }

    #[test]
    fn an_owners_death_frees_the_mother_of_his_child_only() {
        let (mut w, m) = world(10);
        for &x in &m[1..4] {
            concubine(&mut w, x, m[0]);
        }
        slave(&mut w, m[4], m[0]);
        child(&mut w, m[1], m[0], 30);
        // A grown son of hers and his: heir to the rest, never to his own mother.
        let son = child(&mut w, m[2], m[0], 300);
        w.sim_mut(son).sex = Sex::Male;
        let since = bond(&w, m[4]).since;
        w.month = 5;
        w.kill(m[0], DeathCause::OldAge);
        life::handle_deaths(&mut w);
        for x in [m[1], m[2]] {
            assert!(w.sim(x).bond.is_none() && w.sim(x).concubine_of.is_none() && !w.sim(x).is_bound(w.month));
        }
        assert_eq!(w.stats.bondage.freed_widowed, 2);
        for x in [m[3], m[4]] {
            assert_eq!((bond(&w, x).holder, w.sim(x).patron, w.sim(x).concubine_of), (son, Some(son), None));
        }
        assert_eq!(bond(&w, m[4]).since, since);
        assert!(w.sim(m[0]).concubines.is_empty());
    }

    #[test]
    fn concubines_eat_at_the_table_but_are_no_field_hands() {
        let (mut w, m) = world(6);
        concubine(&mut w, m[1], m[0]);
        slave(&mut w, m[2], m[0]);
        let baby = child(&mut w, m[1], m[0], 30);
        assert_eq!(workers(&w, m[0]), vec![m[2]]);
        let mut table = farm::table(&w, m[0]);
        table.sort_unstable();
        assert_eq!(table, vec![m[0], m[1], m[2], baby], "everyone once");
        // Nor is a wife, or anyone twice, when her husband holds her.
        marriage::marry(&mut w, m[0], m[3]);
        slave(&mut w, m[4], m[3]);
        assert_eq!(workers(&w, m[0]), vec![m[2], m[4]]);
    }

    #[test]
    fn concubines_leave_with_their_owner() {
        let (mut w, m) = world(6);
        concubine(&mut w, m[1], m[0]);
        w.activate(0);
        assert_eq!(intertribal::household(&w, 0, m[0]), vec![m[0], m[1]]);
        assert!(social::kin_of(&w, m[0]).contains(&m[1]) && social::close_kin(w.sim(m[1]), w.sim(m[0])));
    }

    #[test]
    fn the_bound_neither_marry_nor_fight() {
        let (mut w, m) = world(6);
        for &x in &m[3..] {
            woman(&mut w, x);
        }
        for &x in &m[1..5] {
            slave(&mut w, x, m[0]);
        }
        for _ in 0..100 {
            life::mating_stage(&mut w);
        }
        assert!(m[1..5].iter().all(|&x| w.sim(x).partner.is_none()));
        assert_eq!(w.sim(m[0]).partner, Some(m[5]));
        w.sims.iter_mut().for_each(|s| s.traits.set(Trait::Loyalty, 100.0));
        w.tribe.cohesion = 1.0;
        let f = social::Factions::build(&mut w);
        let at = f.pos_of(m[0]).unwrap();
        assert!(f.rally(&mut w, at, &[]).iter().all(|&x| w.sim(x).bond.is_none()));
        assert!(!specialists::goes_to_war(w.sim(m[1])));
    }

    // ---- Debts and fines ----

    #[test]
    fn whoever_owes_too_much_works_it_off() {
        let owing = |debt: f32, harsh: f32, set: fn(&mut World, &[SimId])| {
            let (mut w, m) = world(6);
            w.tribe.customs[culture::HARSHNESS] = harsh;
            w.sim_mut(m[1]).patron = Some(m[0]);
            w.sim_mut(m[1]).debt = debt;
            set(&mut w, &m);
            debt_stage(&mut w);
            (w, m)
        };
        let nothing = |_: &mut World, _: &[SimId]| {};
        let (w, m) = owing(3.0, 0.5, nothing);
        let b = bond(&w, m[1]);
        assert_eq!((b.kind, b.holder, b.owed, w.sim(m[1]).debt), (Kind::Debt, m[0], 3.0, 0.0));
        assert_eq!((w.sim(m[1]).bound_until, w.sim(m[1]).patron, w.stats.bondage.debt_bound), (120, Some(m[0]), 1));
        assert!(owing(2.6, 0.5, nothing).0.bound.is_empty());
        assert_eq!(owing(2.6, 0.7, nothing).0.bound.len(), 1);
        // Not the chief, nor someone others follow, nor family; and grain pays first.
        assert!(owing(3.0, 0.5, |w, m| w.tribe.chief = Some(m[1])).0.bound.is_empty());
        assert!(owing(3.0, 0.5, |w, m| w.sim_mut(m[2]).patron = Some(m[1])).0.bound.is_empty());
        assert!(owing(3.0, 0.5, |w, m| w.sim_mut(m[1]).father = Some(m[0])).0.bound.is_empty());
        let (w, m) = owing(3.0, 0.5, |w, m| w.sim_mut(m[1]).grain = 1.0);
        assert!(w.bound.is_empty() && close(w.sim(m[1]).debt, 2.0) && close(w.sim(m[0]).store, 1.0));
    }

    #[test]
    fn a_debtors_fields_pass_to_their_wife_or_their_holder() {
        let bound = |married: bool| {
            let (mut w, m) = world(6);
            woman(&mut w, m[2]);
            if married {
                marriage::marry(&mut w, m[1], m[2]);
            }
            let field = farm::Field { cell: w.tribe.cells[0], plots: 3, sown: None, growth: 0.0, seed: 0.3, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
            w.sim_mut(m[1]).fields.push(field);
            bind(&mut w, m[1], m[0], Kind::Debt, 3.0);
            assert!(w.sim(m[1]).fields.is_empty());
            let plots = |id: SimId| w.sim(id).fields.iter().map(|f| f.plots).sum::<u32>();
            // She keeps the house going, on her own.
            assert_eq!(farm::household(&w, m[2]), Some(vec![m[2]]));
            assert_eq!(farm::household(&w, m[1]), None);
            (plots(m[0]), plots(m[2]))
        };
        assert_eq!((bound(false), bound(true)), ((3, 0), (0, 3)));
    }

    #[test]
    fn the_hungry_choose_whether_to_sell_themselves_and_whether_to_run() {
        use crate::{god::Act::*, living::{act, offered, Deed::*}};
        let (mut w, m) = world(6);
        let id = m[1];
        w.cfg.outcasts = true;
        w.sim_mut(id).starvation = 0.95;
        w.sim_mut(m[0]).store = 10.0;
        crate::living::play_here(&mut w, id);
        let dice = w.bondage_rng.clone();
        for _ in 0..100 { debt_stage(&mut w); }
        assert!(w.bound.is_empty());
        w.activate(0);
        assert!(act(&mut w, Do(Escape)).is_err());
        offered(&w, SellSelf);
        act(&mut w, Do(SellSelf)).unwrap();
        assert_eq!(bond(&w, id).holder, m[0]);
        assert_eq!(w.stats.bondage.self_indentured, 1);
        assert!(act(&mut w, Do(SellSelf)).is_err());
        for _ in 0..100 { runaways(&mut w); }
        assert_eq!(offered(&w, Escape), Some(gets_away(0.5)));
        assert!(w.bondage_rng == dice);
        act(&mut w, Do(Escape)).unwrap();
        assert_eq!(w.stats.bondage.escapes_caught + w.stats.bondage.escapes_wild, 1);
        assert!(act(&mut w, Do(Escape)).is_err());
    }

    #[test]
    fn the_starving_sell_themselves_for_food() {
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).starvation, w.sim_mut(m[0]).store) = (0.95, 5.0);
        for _ in 0..100 {
            debt_stage(&mut w);
        }
        assert!(w.bound.is_empty(), "nobody has enough to spare");
        w.sim_mut(m[0]).store = 10.0;
        let before = food(&w);
        for _ in 0..100 {
            debt_stage(&mut w);
        }
        let b = bond(&w, m[1]);
        assert_eq!((b.kind, b.holder, b.owed, w.stats.bondage.self_indentured), (Kind::Debt, m[0], FAMINE_DEBT, 1));
        assert!(close(w.sim(m[0]).store, 8.5) && close(w.sim(m[1]).starvation, -0.55) && close(food(&w), before));
    }

    #[test]
    fn a_thief_who_cant_pay_works_for_the_victim() {
        let caught = |on: bool, store: f32| {
            let (mut w, m) = world(6);
            (w.cfg.bondage, w.cfg.crime) = (on, true);
            w.tribe.customs[culture::HARSHNESS] = 0.7;
            (w.sim_mut(m[1]).starvation, w.sim_mut(m[1]).store) = (0.0, store);
            w.tribe.chief = Some(m[2]);
            crime::sentence(&mut w, m[1], m[0], Deed::Food(2.5), m[2]);
            (w, m)
        };
        let (w, m) = caught(true, 0.5);
        let b = bond(&w, m[1]);
        assert_eq!((b.kind, b.holder, w.stats.bondage.penal_bound), (Kind::Penal, m[0], 1));
        assert!(close(b.owed, 2.0) && close(w.sim(m[0]).store, 0.5));
        assert!(w.exiles.is_empty() && w.sim(m[1]).beaten_until == 0, "that is punishment enough");
        assert!(caught(true, 2.0).0.bound.is_empty(), "too little to hold anyone for");
        let (w, _) = caught(false, 0.5);
        assert!(w.bound.is_empty() && w.stats.exiled + w.stats.beatings == 1);
    }

    #[test]
    fn work_pays_a_debt_off_in_a_year_or_two() {
        let (mut w, m) = world(6);
        bind(&mut w, m[1], m[0], Kind::Debt, 3.0);
        slave(&mut w, m[2], m[0]);
        let mut months = 0;
        while w.sim(m[1]).bond.is_some() {
            for &x in &m[1..3] {
                w.sim_mut(x).farming = 0.5;
            }
            credit_work(&mut w, &m, &[1.0; 6]);
            w.activate(0);
            upkeep(&mut w);
            w.activate(0);
            w.month += 1;
            months += 1;
        }
        assert!((12..=24).contains(&months), "{months}");
        assert_eq!((w.stats.bondage.freed_debt, w.sim(m[1]).bound_until, w.sim(m[1]).patron), (1, 0, Some(m[0])));
        assert!(is_slave(w.sim(m[2])), "a slave has nothing to pay off");
    }

    #[test]
    fn nobody_works_off_a_debt_for_more_than_ten_years() {
        let (mut w, m) = world(4);
        bind(&mut w, m[1], m[0], Kind::Penal, 100.0);
        w.activate(0);
        for _ in 0..LONGEST {
            assert!(w.sim(m[1]).bond.is_some() && w.sim(m[1]).is_bound(w.month));
            upkeep(&mut w);
            w.month += 1;
        }
        assert!(w.sim(m[1]).bond.is_none() && !w.sim(m[1]).is_bound(w.month));
    }

    // ---- Bound owners, kin and what was owed ----

    #[test]
    fn the_bound_inherit_no_fields() {
        let (mut w, m) = world(6);
        let son = child(&mut w, m[1], m[0], 300);
        let staying = w.tribe.members.clone();
        assert_eq!(farm::heir(&w, m[0], &staying), Some(son));
        slave(&mut w, son, m[2]);
        assert_eq!(farm::heir(&w, m[0], &staying), None);
        w.sim_mut(m[0]).patron = Some(m[3]);
        assert_eq!(farm::heir(&w, m[0], &staying), Some(m[3]));
    }

    #[test]
    fn an_owner_who_is_bound_frees_the_mothers_of_his_children() {
        let (mut w, m) = world(8);
        for &x in &m[1..4] {
            concubine(&mut w, x, m[0]);
        }
        child(&mut w, m[1], m[0], 30);
        let genome = w.sim(m[2]).genome.clone();
        let unborn = w.add_sim(genome, Some(m[2]), Some(m[0]), 3);
        w.sim_mut(m[2]).carrying = Some(unborn);
        slave(&mut w, m[0], m[5]);
        assert!([m[1], m[2]].iter().all(|&x| w.sim(x).bond.is_none() && w.sim(x).concubine_of.is_none() && !w.bound.contains(&x)));
        assert_eq!((bond(&w, m[3]).holder, w.sim(m[3]).concubine_of, w.stats.bondage.freed_widowed), (m[5], None, 2));
        assert!(w.sim(m[0]).concubines.is_empty());
    }

    #[test]
    fn a_captured_owners_slaves_stay_with_his_heirs() {
        let (mut w, a, b) = neighbours(20);
        concubine(&mut w, b[1], b[0]);
        slave(&mut w, b[2], b[0]);
        let genome = w.sim(b[1]).genome.clone();
        let baby = w.add_sim(genome, Some(b[1]), Some(b[0]), 30);
        w.tribes[1].members.push(baby);
        w.sim_mut(b[1]).children.push(baby);
        w.sim_mut(b[0]).children.push(baby);
        w.sim_mut(b[3]).father = Some(b[0]);
        w.sim_mut(b[0]).children.push(b[3]);
        capture(&mut w, 1, 0, b[0], a[0]);
        assert_eq!((bond(&w, b[0]).holder, bond(&w, b[2]).holder), (a[0], b[3]));
        assert!(w.sim(b[1]).bond.is_none() && w.sim(b[1]).concubine_of.is_none() && w.sim(b[0]).concubines.is_empty());
        assert!([b[1], b[2], baby].iter().all(|x| w.tribes[1].members.contains(x)));
    }

    #[test]
    fn nobody_comes_to_be_held_by_their_own_family() {
        // Their holder is bound to their husband.
        let (mut w, m) = world(8);
        woman(&mut w, m[1]);
        marriage::marry(&mut w, m[0], m[1]);
        slave(&mut w, m[1], m[2]);
        slave(&mut w, m[3], m[2]);
        slave(&mut w, m[2], m[0]);
        assert!(w.sim(m[1]).bond.is_none() && !w.bound.contains(&m[1]));
        assert_eq!(bond(&w, m[3]).holder, m[0]);
        // The same, found out by the monthly upkeep.
        let (mut w, m) = world(8);
        woman(&mut w, m[1]);
        marriage::marry(&mut w, m[0], m[1]);
        slave(&mut w, m[2], m[0]);
        slave(&mut w, m[1], m[3]);
        w.sim_mut(m[1]).bond.as_mut().unwrap().holder = m[2];
        w.activate(0);
        upkeep(&mut w);
        assert!(w.sim(m[1]).bond.is_none() && w.sim(m[1]).patron.is_none() && !w.bound.contains(&m[1]));
    }

    #[test]
    fn a_concubines_children_are_planned_for_once() {
        let (mut w, m) = world(6);
        concubine(&mut w, m[1], m[0]);
        let before = farm::yearly_keep(&w, m[0]);
        assert!(close(before, 12.0 * food::need(&w, m[1])));
        let baby = child(&mut w, m[1], m[0], 30);
        assert!(dependents(&w, m[0]).contains(&baby));
        assert!(close(farm::yearly_keep(&w, m[0]), before));
        assert!(close(farm::yearly_need(&w, &[m[0]]), 12.0 * (food::need(&w, m[0]) + food::need(&w, baby))));
    }

    #[test]
    fn a_bound_fathers_children_eat_with_their_mother() {
        let (mut w, m) = world(8);
        woman(&mut w, m[2]);
        let c = child(&mut w, m[2], m[1], 60);
        slave(&mut w, m[1], m[0]);
        assert_eq!(dependents(&w, m[0]), vec![m[1]], "she is free");
        slave(&mut w, m[2], m[3]);
        assert_eq!((dependents(&w, m[0]), dependents(&w, m[3])), (vec![m[1]], vec![m[2], c]), "held elsewhere");
        slave(&mut w, m[2], m[0]);
        assert_eq!(dependents(&w, m[0]), vec![m[1], m[2], c], "held here, and once");
        w.kill(m[2], DeathCause::Sickness);
        assert_eq!(dependents(&w, m[0]), vec![m[1], c], "dead");
    }

    #[test]
    fn someone_retaken_whom_nobody_answered_for_follows_whoever_brought_them() {
        let (mut w, a, b) = neighbours(20);
        capture(&mut w, 1, 0, b[0], a[0]);
        w.sim_mut(b[0]).captured_from = Some((b[0], w.tribes[1].id));
        capture(&mut w, 0, 1, b[0], b[1]);
        assert_eq!((w.sim(b[0]).bond, w.sim(b[0]).patron), (None, Some(b[1])));
    }

    #[test]
    fn what_was_owed_before_is_worked_off_or_paid() {
        // The holder is the creditor.
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).patron, w.sim_mut(m[1]).debt) = (Some(m[0]), 1.0);
        assert!(bind(&mut w, m[1], m[0], Kind::Penal, 2.0));
        assert_eq!((bond(&w, m[1]).owed, w.sim(m[1]).debt, w.stats.defaulted), (3.0, 0.0, 0.0));
        // Someone else is: they are paid first, and what is left counts.
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).patron, w.sim_mut(m[1]).debt, w.sim_mut(m[1]).grain) = (Some(m[2]), 1.0, 1.5);
        let before = food(&w);
        assert!(bind(&mut w, m[1], m[0], Kind::Penal, 2.0));
        assert!(close(bond(&w, m[1]).owed, 1.5) && close(w.sim(m[2]).grain, 1.0) && close(w.sim(m[0]).grain, 0.5));
        assert!(close(food(&w), before) && w.stats.defaulted == 0.0);
        // Nothing to pay them with.
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).patron, w.sim_mut(m[1]).debt) = (Some(m[2]), 1.0);
        assert!(bind(&mut w, m[1], m[0], Kind::Penal, 2.0));
        assert_eq!((bond(&w, m[1]).owed, w.stats.defaulted), (2.0, 1.0));
    }

    #[test]
    fn whoever_has_the_food_pays_and_stays_free() {
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).store, w.sim_mut(m[1]).grain) = (0.5, 4.0);
        let before = food(&w);
        assert!(!bind(&mut w, m[1], m[0], Kind::Debt, 2.5));
        assert!(w.sim(m[1]).bond.is_none() && w.bound.is_empty() && close(w.sim(m[1]).grain, 2.0) && close(food(&w), before));
        // In a famine too: food for grain, and nobody is held.
        (w.sim_mut(m[1]).starvation, w.sim_mut(m[1]).grain, w.sim_mut(m[0]).store) = (0.95, 4.0, 10.0);
        while w.sim(m[1]).starvation > DESPERATE {
            debt_stage(&mut w);
        }
        assert!(w.bound.is_empty() && w.stats.bondage.self_indentured == 0);
        assert!(close(w.sim(m[1]).grain, 1.5) && close(w.sim(m[0]).store, 8.5));
    }

    #[test]
    fn neither_the_married_nor_the_banished_are_held_for_debts_or_fines() {
        let (mut w, m) = world(8);
        assert!(could_be_bound(&w, m[1]));
        w.exiles.push((m[1], w.tribe.id));
        assert!(!could_be_bound(&w, m[1]) && !hold_for_fine(&mut w, m[1], m[0], m[0], 3.0));
        woman(&mut w, m[3]);
        marriage::marry(&mut w, m[2], m[3]);
        for x in [m[2], m[3]] {
            assert!(!could_be_bound(&w, x) && !hold_for_fine(&mut w, x, m[0], m[0], 3.0));
        }
        assert!(hold_for_fine(&mut w, m[4], m[0], m[0], 3.0));
        slave(&mut w, m[2], m[0]);
        assert!(is_slave(w.sim(m[2])), "war spares no husband");
    }

    #[test]
    fn a_woman_is_looked_at_until_38() {
        assert_eq!(CONCUBINE_UNTIL - CONCUBINE_AGE, 20 * 12);
    }

    // ---- Work ----

    /// A farmer whose five plots are sown, with or without two slaves.
    fn farm_world(held: bool) -> (World, Vec<SimId>) {
        let (mut w, m) = world(6);
        w.cfg.farming = true;
        let cell = w.tribe.cells[0];
        w.sim_mut(m[0]).knows |= tech::with(&[Tech::Cultivation]);
        w.sim_mut(m[0]).fields.push(farm::Field { cell, plots: 5, sown: Some(1), growth: 0.0, seed: 0.3, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() });
        if held {
            slave(&mut w, m[1], m[0]);
            slave(&mut w, m[2], m[0]);
        }
        (w, m)
    }

    #[test]
    fn slaves_work_the_fields_before_their_owner() {
        let after = |held: bool| {
            let (mut w, m) = farm_world(held);
            farm::farm_stage(&mut w);
            ([0, 1, 2].map(|i: usize| w.sim(m[i]).farming), w.sim(m[0]).fields[0].growth)
        };
        let ((alone, by_himself), (shared, together)) = (after(false), after(true));
        assert!(alone[0] > 0.2 && alone[1] == 0.0);
        assert!(shared[1] > 0.0 && shared[1] == shared[2] && shared[0] < alone[0], "{shared:?}");
        assert!(together >= by_himself && by_himself > 0.0);
    }

    #[test]
    fn slaves_tend_the_herd_before_their_owner() {
        let after = |held: bool| {
            let (mut w, m) = world(6);
            w.cfg.husbandry = true;
            w.sim_mut(m[0]).knows |= tech::with(&[Tech::Husbandry]);
            w.sim_mut(m[0]).herd[0] = 10.0;
            if held {
                slave(&mut w, m[1], m[0]);
            }
            herds::herd_stage(&mut w);
            (w.sim(m[0]).herding, w.sim(m[1]).herding)
        };
        let (alone, shared) = (after(false), after(true));
        assert!(alone.0 > 0.0 && alone.1 == 0.0);
        assert!(shared.1 > 0.0 && shared.0 < alone.0, "{alone:?} {shared:?}");
    }

    #[test]
    fn those_who_are_held_eat_from_the_owners_granary() {
        let (mut w, m) = world(6);
        slave(&mut w, m[1], m[0]);
        concubine(&mut w, m[2], m[0]);
        for &x in &m {
            // Nobody finds anything to eat.
            (w.sim_mut(x).labour, w.sim_mut(x).starvation) = (0.0, 0.2);
        }
        w.sim_mut(m[0]).grain = 20.0;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        food_stage(&mut w);
        let hunger = |i: usize| w.sim(m[i]).starvation;
        assert!(hunger(1) < hunger(3) - 0.3 && hunger(2) < hunger(3) - 0.3, "{:?}", [0, 1, 2, 3].map(hunger));
        assert!(w.sim(m[1]).debt == 0.0 && w.sim(m[0]).grain < 20.0);
    }

    #[test]
    fn slaves_are_put_to_the_walls_and_drains_as_far_as_they_can_stand() {
        let mut cfg = bare(1, 40);
        (cfg.camps, cfg.war_prep, cfg.urbanisation) = (true, true, true);
        let mut w = World::new(cfg, 6);
        alike(&mut w);
        let m = w.tribes[0].members.clone();
        w.activate(0);
        let at = w.tribe.cells[0];
        m.iter().for_each(|&x| w.sim_mut(x).camp = at);
        slave(&mut w, m[1], m[0]);
        assert_eq!(toil(&mut w, m[1], 0.5, None), 0.0, "nobody knows how to build anything");
        w.sim_mut(m[0]).knows |= tech::with(&[Tech::Fortification]);
        let time = toil(&mut w, m[1], 0.5, None);
        assert!(close(time, 0.4) && w.land.fort[at] > 0.0 && close(w.sim(m[1]).starvation, -1.0 + 0.4 * TRAIN_FOOD));
        assert_eq!(w.stats.bondage.forced_work, time);
        w.land.fort[at] = 2.0;
        w.sim_mut(m[0]).knows |= tech::with(&[Tech::Sanitation]);
        w.land.filth[at] = 100.0;
        assert!(toil(&mut w, m[1], 0.5, None) > 0.0 && w.land.sanitation[at] > 0.0);
        // Never past what they have to spare, unless custom is cruel.
        w.land.fort[at] = 0.0;
        w.sim_mut(m[1]).starvation = -0.1;
        assert_eq!(toil(&mut w, m[1], 0.5, None), 0.0);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        assert!(toil(&mut w, m[1], 0.5, None) > 0.0);
        w.sim_mut(m[1]).starvation = 0.5;
        assert_eq!(toil(&mut w, m[1], 0.5, None), 0.0);
        assert_eq!(toil(&mut w, m[2], 0.5, None), 0.0, "the free do as they like");
    }

    #[test]
    fn slaves_raise_monuments_to_a_faith_not_their_own() {
        let mut w = World::new(Config { belief: true, ..bare(1, 20) }, 6);
        alike(&mut w);
        let m = w.tribes[0].members.clone();
        w.activate(0);
        let faith = w.tribe.faith;
        assert_ne!(faith, belief::NO_FAITH);
        w.tribe.customs[culture::FAITH] = 1.0;
        w.tribe.chief = Some(m[0]);
        m.iter().for_each(|&x| w.sim_mut(x).faith = faith);
        w.sim_mut(m[1]).faith = faith + 1;
        let site = belief::site(&w).expect("devout enough to build");
        assert_eq!(belief::build(&mut w, m[1], 0.5, site), 0.0, "not of their own accord");
        slave(&mut w, m[1], m[0]);
        assert!(toil(&mut w, m[1], 0.5, Some(site)) > 0.0);
        assert!(w.land.monument[site.cell].is_some_and(|x| x.faith == faith && x.progress > 0.0));
    }

    // ---- Sales and freedom ----

    #[test]
    fn a_hungry_owner_sells_to_a_rich_one() {
        let (mut w, m) = world(6);
        slave(&mut w, m[1], m[0]);
        w.sim_mut(m[2]).store = 20.0;
        w.sim_mut(m[0]).store = 5.0;
        for _ in 0..200 {
            trade_and_manumission(&mut w);
        }
        assert_eq!((bond(&w, m[1]).holder, w.stats.bondage.sold_home), (m[0], 0), "no need");
        w.sim_mut(m[0]).store = 0.0;
        let before = food(&w);
        for _ in 0..200 {
            trade_and_manumission(&mut w);
        }
        assert_eq!((bond(&w, m[1]).holder, w.sim(m[1]).patron), (m[2], Some(m[2])));
        assert!(close(food(&w), before) && close(w.sim(m[0]).store, 6.0) && close(w.sim(m[2]).store, 14.0));
        assert_eq!((w.stats.bondage.sold_home, w.stats.bondage.sale_food), (1, 6.0));
    }

    #[test]
    fn the_mother_of_his_child_is_not_for_sale() {
        let (mut w, m) = world(6);
        concubine(&mut w, m[1], m[0]);
        assert!(for_sale(&w, m[1]));
        let c = child(&mut w, m[1], m[0], 30);
        assert!(!for_sale(&w, m[1]));
        w.kill(c, DeathCause::Sickness);
        assert!(for_sale(&w, m[1]));
        bind(&mut w, m[2], m[0], Kind::Debt, 3.0);
        assert!(!for_sale(&w, m[2]), "a debtor isn't owned");
    }

    #[test]
    fn a_follower_who_sells_abroad_lives_off_their_patrons_store_there_too() {
        for belonging in [true, false] {
            let (mut w, a, b) = neighbours(20);
            (w.cfg.camps, w.cfg.belonging) = (true, belonging);
            for &id in &a[..2] {
                (w.sim_mut(id).camp, w.sim_mut(id).store, w.sim_mut(id).grain, w.sim_mut(id).debt) = (0, 0.0, 0.0, 0.0);
            }
            w.sim_mut(a[0]).patron = Some(a[1]);
            assert_eq!(in_need(&w, a[0]), !belonging, "an empty store of one's own says nothing");
            w.sim_mut(b[0]).store = 20.0;
            settle_price(&mut w, b[0], a[0], 6.0);
            assert_eq!([w.sim(a[0]).store, w.sim(a[0]).grain], if belonging { [0.0, 6.0] } else { [6.0, 0.0] });
        }
    }

    #[test]
    fn neighbours_buy_slaves_but_not_their_own_people_or_from_enemies() {
        let trade = |relation: f32, theirs: bool| {
            let (mut w, a, b) = neighbours(20);
            for &x in &a[1..3] {
                slave(&mut w, x, a[0]);
                w.sim_mut(x).captured_from = theirs.then_some((b[1], w.tribes[1].id));
            }
            w.sim_mut(b[0]).store = 12.0;
            w.shift_relation(w.tribes[0].id, w.tribes[1].id, relation);
            let before = food(&w);
            for _ in 0..300 {
                abroad_trade(&mut w);
            }
            assert!(close(food(&w), before));
            (w, a, b)
        };
        let (w, a, b) = trade(0.2, false);
        assert_eq!((w.stats.bondage.sold_abroad, w.stats.bondage.sale_food), (1, 6.0));
        let sold = a[1..3].iter().copied().find(|&x| w.tribes[1].members.contains(&x)).expect("one went");
        assert_eq!((bond(&w, sold).holder, w.sim(sold).patron), (b[0], Some(b[0])));
        assert!(!w.tribes[0].members.contains(&sold) && close(w.sim(a[0]).store, 6.0) && close(w.sim(b[0]).store, 6.0));
        assert_eq!(trade(-0.5, false).0.stats.bondage.sold_abroad, 0);
        assert_eq!(trade(0.2, true).0.stats.bondage.sold_abroad, 0);
    }

    #[test]
    fn a_generous_owner_frees_those_who_served_long() {
        let after = |generosity: f32, harshness: f32, years: u32| {
            let (mut w, m) = world(6);
            slave(&mut w, m[1], m[0]);
            w.sim_mut(m[0]).traits.set(Trait::Generosity, generosity);
            (w.tribe.customs[culture::HARSHNESS], w.month, w.sim_mut(m[0]).store) = (harshness, 12 * years, 10.0);
            for _ in 0..500 {
                trade_and_manumission(&mut w);
            }
            (w, m)
        };
        let (w, m) = after(80.0, 0.2, 9);
        assert!(w.sim(m[1]).bond.is_none() && w.sim(m[1]).patron == Some(m[0]) && w.bound.is_empty());
        assert_eq!((w.stats.bondage.freed_manumitted, w.sim(m[0]).prestige), (1, 2.0));
        assert_eq!([after(40.0, 0.2, 9), after(80.0, 0.7, 9), after(80.0, 0.2, 5)].map(|x| x.0.bound.len()), [1; 3]);
    }

    // ---- Resistance ----

    #[test]
    fn hunger_and_beatings_drive_people_to_run_and_children_hold_them() {
        let (mut w, m) = world(6);
        slave(&mut w, m[1], m[0]);
        w.activate(0);
        let calm = urge_to_run(&w, 0, m[1]);
        w.sim_mut(m[1]).starvation = 0.8;
        let hungry = urge_to_run(&w, 0, m[1]);
        w.sim_mut(m[1]).beaten_until = 3;
        let beaten = urge_to_run(&w, 0, m[1]);
        w.tribes[0].customs[culture::HARSHNESS] = 1.0;
        let harsh = urge_to_run(&w, 0, m[1]);
        assert!(0.0 < calm && calm < hungry && hungry < beaten && beaten < harsh);
        w.activate(0);
        child(&mut w, m[1], m[2], 20);
        w.activate(0);
        assert!(urge_to_run(&w, 0, m[1]) < 0.1 * harsh);
    }

    #[test]
    fn runaways_go_home_or_into_the_wild_or_are_caught() {
        let (mut home, mut wild, mut caught) = (0, 0, 0);
        for i in 0..60 {
            let (mut w, a, b) = neighbours(20);
            w.cfg.outcasts = true;
            capture(&mut w, 1, 0, b[0], a[0]);
            let far = i % 2 == 1;
            w.sim_mut(b[0]).captured_from = if far { None } else { Some((b[1], w.tribes[1].id)) };
            for _ in 0..i {
                w.bondage_rng.gen_range(0..2u32);
            }
            run_away(&mut w, 0, b[0]);
            let t = &w.stats.bondage;
            if t.escapes_caught == 1 {
                caught += 1;
                assert!(w.sim(b[0]).beaten_until > 0 && bond(&w, b[0]).holder == a[0]);
                continue;
            }
            assert!(w.sim(b[0]).bond.is_none() && w.bound.is_empty() && !w.tribes[0].members.contains(&b[0]));
            if far {
                wild += t.escapes_wild;
                assert!(w.tribes.last().unwrap().outcast.is_some() && w.tribes.last().unwrap().members == vec![b[0]]);
            } else {
                home += t.escapes_home;
                assert!(w.tribes[1].members.contains(&b[0]) && w.sim(b[0]).patron == Some(b[1]));
            }
        }
        assert!(home > 5 && wild > 5 && caught > 5, "{home} {wild} {caught}");
    }

    #[test]
    fn a_harsh_tribe_with_many_slaves_faces_revolt() {
        let (mut won, mut lost) = (0, 0);
        for i in 0..40 {
            let mut w = World::new(bare(1, 24), 6);
            alike(&mut w);
            w.cfg.outcasts = true;
            let m = w.tribes[0].members.clone();
            w.tribes[0].customs[culture::HARSHNESS] = 1.0;
            // One too few to found a tribe.
            for &x in &m[1..FREE_PEOPLE] {
                slave(&mut w, x, m[0]);
            }
            w.sim_mut(m[0]).store = 6.0;
            for _ in 0..i {
                w.bondage_rng.gen_range(0..2u32);
            }
            let bound = w.bound.clone();
            let victory = revolt(&mut w, 0, &bound);
            assert_eq!((w.stats.bondage.revolts, w.stats.bondage.revolts_won), (1, victory as u32));
            assert!(w.chronicle.last().is_some_and(|e| e.kind == ChronicleKind::War && e.rank == if victory { 3 } else { 2 }));
            if victory {
                won += 1;
                let band = w.tribes.last().unwrap();
                assert!(band.outcast.is_some() && band.members.len() as u32 == w.stats.bondage.escapes_wild);
                assert!(band.members.iter().all(|&x| w.sim(x).bond.is_none() && bound.contains(&x)));
                assert!(w.sim(m[0]).store < 6.0);
            } else {
                lost += 1;
                assert!(bound.iter().all(|&x| w.sim(x).bond.is_some()) && w.tribes.len() == 1);
                assert!(bound.iter().any(|&x| w.sim(x).beaten_until > 0));
                assert!(w.stats.bondage.revolt_deaths > 0);
            }
        }
        assert!(won > 5 && lost > 5, "{won} won, {lost} lost");
        // A few held among many never rise, however harshly.
        let mut w = World::new(bare(1, 40), 6);
        alike(&mut w);
        let m = w.tribes[0].members.clone();
        w.tribes[0].customs[culture::HARSHNESS] = 1.0;
        for &x in &m[1..4] {
            slave(&mut w, x, m[0]);
        }
        for _ in 0..2000 {
            revolt_stage(&mut w, 0);
        }
        assert_eq!(w.stats.bondage.revolts, 0);
        slave(&mut w, m[4], m[0]);
        for &x in &m[5..12] {
            slave(&mut w, x, m[0]);
        }
        for _ in 0..2000 {
            revolt_stage(&mut w, 0);
        }
        assert!(w.stats.bondage.revolts > 0);
    }

    #[test]
    fn enough_rebels_who_win_found_a_tribe_with_their_families() {
        let mut won = 0;
        for i in 0..20 {
            let mut w = World::new(bare(1, 40), 6);
            alike(&mut w);
            let m = w.tribes[0].members.clone();
            // Held by three of them, and one couple with a child born bound.
            for (k, &x) in m[3..19].iter().enumerate() {
                slave(&mut w, x, m[k % 3]);
            }
            woman(&mut w, m[4]);
            marriage::marry(&mut w, m[3], m[4]);
            w.activate(0);
            let c = child(&mut w, m[4], m[3], 60);
            slave(&mut w, c, m[1]);
            w.activate(0);
            // Someone sitting it out stays behind unless they are family.
            (w.sim_mut(m[4]).sits_out, w.sim_mut(m[5]).sits_out) = (true, true);
            w.sim_mut(m[4]).traits.set(Trait::Loyalty, 0.0);
            for &x in &m[3..19] {
                w.sim_mut(x).norms[culture::HEREDITARY] = 0.0;
            }
            w.tribes[0].customs[culture::HEREDITARY] = 1.0;
            w.cfg.hierarchy = true;
            w.tribes[0].customs[culture::HIERARCHY] = 0.9;
            for _ in 0..i {
                w.bondage_rng.gen_range(0..2u32);
            }
            let land = w.tribes[0].cells.len();
            let bound: Vec<SimId> = w.bound.iter().copied().filter(|&x| w.sim(x).is_adult()).collect();
            if !revolt(&mut w, 0, &bound) || !w.sim(m[3]).alive {
                continue;
            }
            won += 1;
            assert_eq!((w.stats.bondage.revolts_won, w.stats.bondage.revolts_freed_tribes, w.tribes.len()), (1, 1, 2));
            let (old, new) = (&w.tribes[0], &w.tribes[1]);
            assert!(new.outcast.is_none() && new.members.len() >= FREE_PEOPLE && new.customs[culture::HEREDITARY] < 0.1);
            assert!(new.customs[culture::HIERARCHY] <= 0.15 && old.customs[culture::HIERARCHY] > 0.8, "and nobody is above another among them");
            assert!((1..=3).contains(&new.cells.len()) && old.cells.len() == land - new.cells.len());
            assert!(new.cells.iter().all(|&c| !old.cells.contains(&c) && w.land.owner[c] == new.id));
            assert!(new.members.iter().all(|&x| w.sim(x).bond.is_none() && w.sim(x).bound_until == 0 && !old.members.contains(&x)));
            assert!([m[3], m[4], c].iter().all(|x| new.members.contains(x)) && w.sim(m[3]).partner == Some(m[4]));
            assert!(is_slave(w.sim(m[5])) && w.bound.iter().all(|&x| x == m[5] || !w.sim(x).alive));
            let branch = w.lineage.iter().find(|b| b.id == new.id).expect("a people of their own");
            assert_eq!((branch.parent, branch.founders), (Some(old.id), new.members.len()));
            let news = w.chronicle.last().unwrap();
            assert!(news.rank == 3 && news.kind == ChronicleKind::War && news.text.contains("in a rising, won their freedom, and founded the"), "{}", news.text);
            for _ in 0..24 {
                w.step_month();
            }
        }
        assert!(won > 3, "{won}");
    }

    #[test]
    fn everyone_who_is_fit_rises_whoever_holds_them() {
        let rises = |held: usize, harsh: f32, n: u32| {
            let mut w = World::new(bare(1, n), 6);
            alike(&mut w);
            let m = w.tribes[0].members.clone();
            w.tribes[0].customs[culture::HARSHNESS] = harsh;
            for (k, &x) in m[held..2 * held].iter().enumerate() {
                slave(&mut w, x, m[k]);
            }
            for _ in 0..3000 {
                revolt_stage(&mut w, 0);
            }
            w.stats.bondage.revolts > 0
        };
        assert!(rises(5, 0.2, 40), "one in eight, each held by someone else");
        assert!(!rises(5, 0.2, 60) && !rises(5, 1.0, 60), "too few of many");
        assert!(rises(6, 1.0, 60) && !rises(6, 0.2, 60), "unless they are treated harshly");
    }

    // ---- Marriages and children ----

    #[test]
    fn slaves_marry_each_other_and_stay_slaves() {
        let (mut w, m) = world(12);
        for &x in &m[1..4] {
            slave(&mut w, x, m[0]);
        }
        slave(&mut w, m[4], m[5]);
        [m[1], m[4], m[6]].iter().for_each(|&x| woman(&mut w, x));
        bind(&mut w, m[6], m[0], Kind::Debt, 3.0);
        concubine(&mut w, m[7], m[0]);
        for _ in 0..500 {
            slave_marriages(&mut w);
        }
        assert_eq!(w.stats.bondage.slave_marriages, 2);
        let his = w.sim(m[1]).partner.expect("of one household");
        assert!(m[2..4].contains(&his) && w.sim(his).partner == Some(m[1]));
        assert!(w.sim(m[4]).partner.is_some_and(|p| p != his && m[2..4].contains(&p)), "or of two");
        assert!([m[6], m[7]].iter().all(|&x| w.sim(x).partner.is_none()), "neither a debtor nor a concubine");
        for x in [m[1], his] {
            assert_eq!((bond(&w, x).kind, bond(&w, x).holder, w.sim(x).patron), (Kind::Slave, m[0], Some(m[0])));
            assert_eq!(farm::household(&w, x), None, "no farm of their own");
            assert_eq!(workers(&w, m[0]).iter().filter(|&&y| y == x).count(), 1);
        }
        assert!(w.tribe.alliances.is_empty());
        assert_eq!(farm::household(&w, m[0]), Some(vec![m[0]]));
    }

    #[test]
    fn a_slaves_child_is_a_slave_where_custom_says_so_but_never_a_concubines() {
        let born = |custom: f32, kept: bool| {
            let (mut w, m) = world(6);
            w.tribe.customs[culture::HEREDITARY] = custom;
            if kept {
                concubine(&mut w, m[1], m[0]);
            } else {
                woman(&mut w, m[1]);
                slave(&mut w, m[1], m[0]);
                slave(&mut w, m[2], m[0]);
                marriage::marry(&mut w, m[2], m[1]);
            }
            for _ in 0..200 {
                life::reproduction_stage(&mut w);
            }
            let baby = w.sim(m[1]).carrying.expect("conceived");
            assert_eq!(w.sim(baby).father, Some(if kept { m[0] } else { m[2] }));
            for _ in 0..ages::BIRTH {
                assert!(w.sim(baby).bond.is_none(), "not before birth");
                life::aging_stage(&mut w);
            }
            (w, m, baby)
        };
        for (custom, kept) in [(0.0, false), (0.0, true), (1.0, true)] {
            let (w, _, baby) = born(custom, kept);
            assert!(w.sim(baby).bond.is_none() && w.stats.bondage.born_bound == 0 && !w.bound.contains(&baby));
        }
        let (mut w, m, baby) = born(1.0, false);
        let b = bond(&w, baby);
        assert_eq!((b.kind, b.holder, w.stats.bondage.born_bound, w.stats.bondage.enslaved_war), (Kind::Slave, m[0], 1, 0));
        assert_eq!((w.sim(baby).bound_until, w.sim(baby).patron, w.sim(baby).captured_from), (u32::MAX, Some(m[0]), None));
        // Fed there, once, but no worker, nor for sale, nor anyone to run or be freed alone.
        let mut table = farm::table(&w, m[0]);
        table.sort_unstable();
        assert_eq!(table, vec![m[0], m[1], m[2], baby]);
        assert!(!workers(&w, m[0]).contains(&baby) && !toils(w.sim(baby)) && !for_sale(&w, baby));
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        (w.tribe.customs[culture::HARSHNESS], w.month) = (0.0, 90);
        for _ in 0..500 {
            trade_and_manumission(&mut w);
        }
        assert!(is_slave(w.sim(baby)));
        // Grown, they work like anyone else, and have no house of their own.
        w.sim_mut(m[0]).grain = 50.0;
        w.sim_mut(baby).age = ages::ADULT - 1;
        life::aging_stage(&mut w);
        assert!(workers(&w, m[0]).contains(&baby) && farm::household(&w, baby).is_none() && w.sim(baby).grain == 0.0);
    }

    #[test]
    fn a_married_slave_is_sold_last_with_her_children_and_is_parted_only_abroad() {
        let couple = |w: &mut World, m: &[SimId]| {
            woman(w, m[1]);
            for &x in &m[1..4] {
                slave(w, x, m[0]);
            }
            marriage::marry(w, m[2], m[1]);
        };
        let (mut w, m) = world(8);
        couple(&mut w, &m);
        let baby = child(&mut w, m[1], m[2], 30);
        slave(&mut w, baby, m[0]);
        assert!(others_first(&w, m[1], m[0]) && !others_first(&w, m[3], m[0]));
        w.sim_mut(m[5]).store = 50.0;
        assert!(sell(&mut w, m[1], m[0]));
        assert_eq!([m[1], baby, m[2]].map(|x| bond(&w, x).holder), [m[5], m[5], m[0]]);
        assert_eq!((w.sim(m[1]).partner, w.sim(m[2]).partner), (Some(m[2]), Some(m[1])), "still married");
        let (mut w, a, b) = neighbours(20);
        couple(&mut w, &a);
        sell_abroad(&mut w, a[1], (0, a[0]), (1, b[0]));
        assert!(w.sim(a[1]).partner.is_none() && w.sim(a[2]).partner.is_none() && bond(&w, a[1]).holder == b[0]);
    }

    #[test]
    fn slaves_are_paid_for_in_coin_at_what_they_go_for() {
        let (mut w, m) = world(8);
        (w.cfg.trade, w.cfg.camps, w.cfg.guilds) = (true, true, true);
        slave(&mut w, m[1], m[0]);
        for &id in &m {
            w.sim_mut(id).camp = w.tribe.cells[0];
        }
        let usual = price(&w, m[1]);
        (w.sim_mut(m[5]).store, w.sim_mut(m[5]).coin) = (5.0, 40.0);
        w.prices.insert(w.tribe.cells[0], crate::trade::Prices { slave: 1.5, ..Default::default() });
        assert_eq!(going_rate(&w, m[1]), usual, "nobody knows coins");
        w.sim_mut(m[4]).knows |= tech::with(&[Tech::Coinage]);
        assert_eq!(going_rate(&w, m[1]), 1.5 * usual);
        assert!(sell(&mut w, m[1], m[0]));
        assert_eq!(bond(&w, m[1]).holder, m[5]);
        assert!((w.sim(m[0]).coin - 1.5 * usual).abs() < 1e-4 && (w.sim(m[5]).coin + 1.5 * usual - 40.0).abs() < 1e-4);
        assert_eq!(w.sim(m[5]).store, 5.0, "they keep their food");
    }

    #[test]
    fn slaving_peoples_take_more_and_couples_stay_together() {
        let (mut w, a, b) = neighbours(60);
        (w.tribes[0].customs[culture::HARSHNESS], w.tribes[0].customs[culture::HEREDITARY]) = (0.2, 0.2);
        assert_eq!(most_captives(&w, 0, 12, true, 3), 3);
        for k in [culture::HARSHNESS, culture::HEREDITARY] {
            w.tribes[0].customs[k] = 1.0;
        }
        assert_eq!((most_captives(&w, 0, 12, true, 3), most_captives(&w, 0, 12, false, 3), most_captives(&w, 0, 4, true, 1)), (4, 3, 2));
        woman(&mut w, b[2]);
        marriage::marry(&mut w, b[1], b[2]);
        warbands::form(&mut w, a[1], &a[2..5]);
        let mut customs = w.tribes[0].customs;
        (customs[culture::SPARE_MEN], customs[culture::SPARE_WOMEN]) = (1.0, 1.0);
        w.cfg.warbands = true;
        intertribal::absorb(&mut w, 0, 1, a[0], &a[..5], &customs);
        assert!(w.stats.bondage.enslaved_war as usize > b.len() / 2);
        assert_eq!(w.sim(b[1]).partner, Some(b[2]));
        if let (Some(x), Some(y)) = (w.sim(b[1]).bond, w.sim(b[2]).bond) {
            assert_eq!(x.holder, y.holder);
        }
    }

    // ---- Keeping the books ----

    #[test]
    fn upkeep_sets_right_whatever_the_month_did() {
        let (mut w, a, b) = neighbours(20);
        for &x in &a[1..5] {
            slave(&mut w, x, a[0]);
        }
        // Someone else's client, a follower of their own, a holder who left, and one enslaved.
        w.sim_mut(a[1]).patron = Some(a[6]);
        w.sim_mut(a[7]).patron = Some(a[1]);
        slave(&mut w, a[8], b[0]);
        slave(&mut w, a[2], a[9]);
        slave(&mut w, a[9], a[6]);
        upkeep(&mut w);
        assert_eq!((w.sim(a[1]).patron, w.sim(a[7]).patron), (Some(a[0]), Some(a[0])));
        assert!(w.sim(a[8]).bond.is_none() && w.sim(a[8]).patron.is_none() && w.sim(a[8]).bound_until == 0);
        assert_eq!(bond(&w, a[2]).holder, a[6]);
        // A holder who died with nobody to follow them.
        w.kill(a[0], DeathCause::OldAge);
        upkeep(&mut w);
        assert!(w.sim(a[3]).bond.is_none_or(|b| b.holder != a[0]) && w.sims.iter().all(|s| s.bond.is_none_or(|b| b.holder != a[0])));
        assert!(w.bound.iter().all(|&x| w.sim(x).bond.is_some()));
    }

    // ---- Whole worlds ----

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there was bondage (at 40f0efc, with intelligence
        // in the place of food skill), but for fighters joining their employer's warband.
        // Taken again when faiths came to be reformed from within; without belief they had not changed.
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(6, 0, 0xb2ed_33f6), (9, 4, 0xfacd_cfed)] {
            let mut w = World::new(Config { years: 40, farming_tribes, bondage: false, castes: false, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
            let fresh = w.bondage_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert!(w.bondage_rng == fresh, "no draws");
            assert!(w.tribes.iter().all(|t| t.customs[culture::HEREDITARY] == 0.0) && w.sims.iter().all(|s| s.norms[culture::HEREDITARY] == 0.0 && s.holds == 0));
            assert!(w.stats.captives > 0, "and raiders took captives all the same");
            assert!(w.bound.is_empty() && w.sims.iter().all(|s| s.bond.is_none() && s.concubine_of.is_none() && s.concubines.is_empty()));
            assert!(w.stats.yearly.iter().all(|y| (y.slaves, y.indentured, y.concubines) == (0, 0, 0)));
            assert_eq!(format!("{:?}", w.stats.bondage), format!("{:?}", Tally::default()));
        }
    }

    #[test]
    fn bondage_takes_hold_in_a_whole_world_and_keeps_its_books() {
        let run = || {
            let mut w = World::new(Config { years: 40, farming_tribes: 4, ..Config::flat().lawful() }, 56);
            for _ in 0..40 * 12 {
                w.step();
                for s in w.population() {
                    assert_eq!(s.bond.is_some(), s.is_bound(w.month), "{}", s.id);
                    let Some(b) = s.bond else {
                        assert!(s.concubine_of.is_none());
                        continue;
                    };
                    assert_eq!(s.patron, Some(b.holder));
                    for p in marriage::spouses(s).into_iter().map(|p| w.sim(p)).filter(|p| p.alive) {
                        assert_eq!(w.tribe_of_sim(p.id), w.tribe_of_sim(s.id), "couples live in one tribe");
                    }
                    // Sickness comes after the books are closed.
                    let h = w.sim(b.holder);
                    assert!(h.bond.is_none() && (h.alive || h.died + 1 == w.month) && w.bound.contains(&s.id));
                    assert!(s.concubine_of.is_none_or(|o| o == b.holder && h.concubines.contains(&s.id) && s.partner.is_none()));
                }
            }
            w
        };
        let w = run();
        let t = &w.stats.bondage;
        assert!(t.enslaved_war > 0 && t.debt_bound > 0 && t.penal_bound > 0 && t.self_indentured > 0, "{t:?}");
        assert!(t.concubines_taken > 0 && t.concubine_births > 0 && t.freed_debt > 0 && t.field_work > 0.0, "{t:?}");
        assert!(w.stats.yearly.iter().any(|y| y.slaves > 0 && y.indentured > 0 && y.concubines > 0));
        assert_eq!(run().fingerprint(), w.fingerprint());
    }

    #[test]
    fn victorious_rebels_loot_masters_granaries_and_seize_enough_land() {
        let mut w = World::new(bare(1, 25), 4);
        alike(&mut w);
        let m = w.tribes[0].members.clone();
        // Masters hold grain (not wild store), as in farming tribes.
        for &master in &m[..3] {
            w.sim_mut(master).store = 0.0;
            farm::add_grain(w.sim_mut(master), 40.0, 0.85);
        }
        let rebels = &m[3..21];
        take_food(&mut w, rebels, &m[..3]);
        let looted_grain: f32 = rebels.iter().map(|&id| w.sim(id).grain).sum();
        assert!(looted_grain > 40.0, "rebels should loot grain from granaries: {looted_grain}");
        assert!(rebels.iter().all(|&id| (w.sim(id).seed - 0.85).abs() < 1e-4));
        let seized = land_to_seize(&w, 0, (rebels.len() / 8).clamp(1, 3));
        assert!(seized.len() >= 2 && seized.len() <= 3, "large revolt should seize 2-3 parcels: {seized:?}");
    }

    #[test]
    fn a_devout_owner_frees_a_slave_of_the_same_faith() {
        let freed = |shared: bool, devotion: f32, hereditary: f32| {
            let mut w = World::new(Config { belief: true, ..bare(1, 6) }, 6);
            alike(&mut w);
            w.activate(0);
            let m = w.tribe.members.clone();
            slave(&mut w, m[1], m[0]);
            (w.sim_mut(m[0]).faith, w.sim_mut(m[1]).faith) = (1, if shared { 1 } else { 2 });
            w.sim_mut(m[0]).norms[culture::FAITH] = devotion;
            (w.tribe.customs[culture::HEREDITARY], w.month, w.sim_mut(m[0]).store) = (hereditary, 12 * 9, 10.0);
            (0..200).for_each(|_| trade_and_manumission(&mut w));
            w.sim(m[1]).bond.is_none()
        };
        assert!(freed(true, 0.9, 0.2), "though not generous");
        assert_eq!([freed(false, 0.9, 0.2), freed(true, 0.3, 0.2), freed(true, 0.9, 0.8)], [false; 3]);
    }

    #[test]
    fn devout_victors_enslave_fewer_of_their_own_faith() {
        let enslaved = |theirs: u32| {
            let mut n = 0;
            for i in 0..60 {
                let (mut w, a, b) = neighbours(12);
                w.cfg.belief = true;
                w.belief_rng = rand::SeedableRng::seed_from_u64(i);
                w.bondage_rng = rand::SeedableRng::seed_from_u64(i);
                a.iter().for_each(|&id| (w.sim_mut(id).faith, w.sim_mut(id).norms[culture::FAITH]) = (1, 0.8));
                b.iter().for_each(|&id| w.sim_mut(id).faith = theirs);
                n += field_captives(&mut w, 0, 1, &b, a[0], &a, true);
            }
            n
        };
        let (own, others) = (enslaved(1), enslaved(2));
        assert!(own > 0 && (own as f32) < 0.7 * others as f32, "{own} against {others}");
    }

    #[test]
    fn freed_people_may_found_a_faith_that_is_told_after_the_rising() {
        let mut founded = 0;
        for i in 0..20 {
            let mut w = World::new(Config { belief: true, ..bare(1, 40) }, 6);
            alike(&mut w);
            w.bondage_rng = rand::SeedableRng::seed_from_u64(i);
            w.belief_rng = rand::SeedableRng::seed_from_u64(i);
            let m = w.tribes[0].members.clone();
            (3..21).for_each(|k| slave(&mut w, m[k], m[k % 3]));
            if !revolt(&mut w, 0, &m[3..21]) || w.stats.belief.liberation_faiths == 0 {
                continue;
            }
            founded += 1;
            let (new, faith) = (&w.tribes[1], w.faiths.last().unwrap());
            assert!(new.faith == faith.id && faith.tribe == new.id && faith.tenets[culture::HEREDITARY] == Some(0.05));
            assert!(new.members.iter().all(|&x| w.sim(x).faith == faith.id));
            let told: Vec<&str> = w.chronicle.iter().rev().take(2).map(|e| e.text.as_str()).collect();
            assert!(told[0].contains("nobody is born a slave") && told[1].contains("in a rising"), "{told:?}");
        }
        assert!(founded > 2, "{founded}");
    }

    #[test]
    fn what_a_slave_goes_for_has_no_top_while_the_rich_want_one_and_falls_when_nobody_does() {
        let (mut w, m) = world(8);
        (w.cfg.trade, w.cfg.guilds, w.cfg.free_prices) = (true, true, true);
        slave(&mut w, m[1], m[0]);
        let after = |w: &World, mut index: f32, months: u32| {
            for _ in 0..months {
                let (has, wants) = for_sale_among(w, m.iter().copied(), index);
                index = market::moved(index, has, wants, 1.0);
            }
            index
        };
        // Whoever holds one has nothing to eat; nobody else has the means.
        w.sim_mut(m[0]).store = 0.0;
        for &id in &m[2..] {
            w.sim_mut(id).store = 1.0;
        }
        assert_eq!(for_sale_among(&w, m.iter().copied(), 1.0), (1.0, 0.0));
        let nobody = after(&w, 1.0, 24);
        assert!(nobody < 0.6, "{nobody}");
        for &id in &m[2..] {
            w.sim_mut(id).store = 400.0;
            w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
        }
        w.month += 1;
        let sought = after(&w, 1.0, 200);
        assert!(sought > 2.5, "{sought}");
        // They stop where it is worth no more to them.
        assert!((after(&w, 1.0, 400) / sought - 1.0).abs() < 0.25 && for_sale_among(&w, m.iter().copied(), 1.5 * sought).1 == 0.0);
    }

    #[test]
    fn a_holder_does_not_take_on_what_a_debtor_owes_others() {
        let (mut w, m) = world(8);
        w.cfg.household_stores = true;
        let (holder, debtor, near, dead) = (m[0], m[1], m[2], m[3]);
        let home = w.tribe.id;
        for &id in &m[..4] {
            let s = w.sim_mut(id);
            (s.age, s.patron, s.partner, s.store, s.grain, s.debt, s.coin) = (300, None, None, 0.0, 0.0, 0.0, 0.0);
            s.tribe = home;
        }
        w.sim_mut(holder).store = 20.0;
        w.sim_mut(dead).alive = false;
        w.food_loans.insert(debtor, [(holder, 1.0), (near, 2.0), (dead, 0.5)].into());
        assert!(bind(&mut w, debtor, holder, Kind::Debt, 3.0));
        assert!(close(bond(&w, debtor).owed, 4.0), "the holder's own claim is worked off");
        assert!(w.food_loans.is_empty() && close(w.stats.defaulted, 2.5));
        // One who has something left pays with it before their goods are taken.
        w.sim_mut(near).bond = None;
        let slave = m[4];
        let s = w.sim_mut(slave);
        (s.age, s.patron, s.partner, s.store, s.grain, s.debt, s.coin) = (300, None, None, 1.5, 0.0, 0.0, 0.0);
        s.tribe = home;
        w.food_loans.insert(slave, [(near, 1.0)].into());
        assert!(bind(&mut w, slave, holder, Kind::Slave, 0.0));
        assert!(close(w.sim(near).store, 1.0) && close(w.sim(holder).store, 20.5) && close(w.stats.defaulted, 2.5));
    }

    #[test]
    fn buying_a_slave_counts_the_food_spent_on_the_price() {
        let (mut w, m) = world(8);
        w.cfg.provisioned_bondage = true;
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let (seller, slave, buyer) = (m[0], m[1], m[2]);
        let camp = w.sim(seller).camp;
        let home = w.tribe.id;
        for &id in &[seller, slave, buyer] {
            let s = w.sim_mut(id);
            (s.age, s.coin, s.patron, s.partner, s.camp, s.tribe) = (300, 0.0, None, None, camp, home);
        }
        w.sim_mut(seller).store = 0.0;
        w.sim_mut(slave).bond = Some(Bond { kind: Kind::Slave, holder: seller, since: 0, owed: 0.0 });
        w.sim_mut(buyer).grain = 3.0;
        let price = going_rate(&w, slave);
        let need = food::need(&w, buyer);
        w.sim_mut(buyer).store = (3.0 * need + price * 0.5).max(price + BUYER_KEEPS + 0.1);
        assert!(room_for(&w, buyer, 1));
        assert!(!room_after(&w, buyer, 1, price));
        assert!(!could_buy(&w, buyer, price));
        assert!(!sell(&mut w, slave, seller));
    }

    #[test]
    fn foragers_take_war_captives_in_free_while_farmers_and_off_mode_enslave() {
        let (mut w, a, b) = neighbours(4);
        w.cfg.stores_for_slaves = true;
        w.cfg.provisioned_bondage = true;
        let holder = a[0];
        w.sim_mut(holder).store = 0.0;
        assert!(!room_for(&w, holder, 1));
        assert!(carry_off(&mut w, 1, 0, b[0], holder));
        assert!(w.sim(b[0]).bond.is_none() && w.sim(b[0]).patron == Some(holder));
        assert_eq!((w.stats.bondage.taken_in, w.stats.bondage.enslaved_war), (1, 0));

        // A farming people with room enslaves as usual.
        for &id in &a {
            w.sim_mut(id).sources[crate::diet::CROPS] = 0.5;
        }
        w.sim_mut(holder).grain = 10.0;
        w.sim_mut(holder).store = 20.0;
        assert!(carry_off(&mut w, 1, 0, b[1], holder));
        assert!(is_slave(w.sim(b[1])));
        assert_eq!((w.stats.bondage.taken_in, w.stats.bondage.enslaved_war), (1, 1));

        // With stores_for_slaves off, even foragers fall back to capture.
        let (mut off, a2, b2) = neighbours(4);
        off.cfg.stores_for_slaves = false;
        off.cfg.provisioned_bondage = false;
        assert!(carry_off(&mut off, 1, 0, b2[0], a2[0]));
        assert!(is_slave(off.sim(b2[0])));
        assert_eq!((off.stats.bondage.taken_in, off.stats.bondage.enslaved_war), (0, 1));
    }
}
