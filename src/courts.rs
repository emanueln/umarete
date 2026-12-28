//! Courts: the elders, the temple and the ruler's judges, who compete for cases, with appeals.
//!
//! Without courts a theft or a beating comes before the nearest boss above both sides, who
//! judges it as they see fit (see `crime`). With them, such a case may go before another bench:
//!
//! - **a lord**: that boss, as before, where it is not the ruler;
//! - **the elders**: the oldest head of a following in the accused's camp. They count for most
//!   where people think little of rank. They know everybody and go by what people are known for,
//!   stand by their own camp against another, and would sooner see a thing paid back than blood.
//!   They take no fee, and are looked up to for it;
//! - **the temple**: the most devout priest of the people's gods, where a temple stands, priests
//!   rule or the ruler is devout. Priests believe the devout over the lukewarm, are as hard as
//!   they are devout and harder still on blood, and whoever brings the case pays them for it;
//! - **the ruler**, or **the ruler's judges**: a ruler of a people big enough, with more cases than
//!   they care to hear, keeps and pays judges. Where the law is written down a judge must read,
//!   and a ruler takes those taught the law at a school first, and in time puts them in place of
//!   those who weren't. A judge taught the law goes by what can be shown and favours anyone
//!   less; any royal judge thinks twice before convicting the ruler's kin, and is hard on blood,
//!   which breaks the ruler's peace. Whoever brings the case pays the ruler a fee for it.
//!
//! **Who hears it.** Whoever brings the case, with some say for the accused, weighs the benches
//! by what each counts for among their people (rank, faith, a written law, judges who know it),
//! by how close each judge is to them and to the other side, by the fee, and by what has come of
//! the bench's judgements before: one that convicts the innocent or lets the guilty go, or is
//! overturned, is trusted less, and one that judges rightly more.
//!
//! **Appeals.** Whoever loses before a lord, the elders or the temple may take it up to the
//! ruler's bench (a judge, or the ruler in person), or from a lord or the elders to the temple
//! where there is no ruler to hear it, if they can pay for it and are somebody where rank counts.
//! Those who know they were wronged try it most. The higher bench hears it again, and its word
//! stands.
//!
//! Only thefts and violence that would come before a judge anyway go to court. Rolls are on
//! `World::courts_rng`. `--no-courts` turns it off.

use crate::academies;
use crate::belief;
use crate::crime;
use crate::culture;
use crate::genes::Trait;
use crate::pantheon;
use crate::publicworks;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::specialists;
use crate::statecraft::{self, Regime};
use crate::tech::{self, Tech};
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use rand::seq::SliceRandom;

// ---- Who sits ----

/// Age from which the head of a following counts as an elder, in months.
const ELDER: u32 = 40 * 12;
/// Devotion from which a ruler lets the priests judge where no temple stands.
const DEVOUT_RULER: f32 = 0.7;
/// Free grown people a ruler needs before keeping judges, grown people to each judge past the
/// first, cases a year a judge takes off the ruler's hands, and the most judges anyone keeps.
const COURT: usize = 40;
const PER_JUDGE: usize = 80;
const CASELOAD: f32 = 2.0;
const MOST_JUDGES: usize = 4;
/// What is kept each month of the count of cases the ruler's bench hears, so that it comes to about a year's worth.
const LOAD_KEPT: f32 = 11.0 / 12.0;
/// A judge's monthly pay, in months of food, and months unpaid before one goes home.
const PAY: f32 = 0.2;
const UNPAID: u32 = 6;
/// What a ruler looks for in a judge: someone taught the law at a school, who knows the written
/// law, who reads, and who is kin.
const TAUGHT: f32 = 2.0;
const KNOWS_LAW: f32 = 1.0;
const READS: f32 = 0.5;
const KIN: f32 = 0.5;

// ---- Who hears it ----

/// What each bench counts for among a people: a lord, whatever its customs; the ruler, as far as
/// rank counts and more under a written law; the elders, as far as it doesn't.
const LORD: f32 = 0.6;
const CROWN: f32 = 0.3;
const CROWN_RANK: f32 = 0.7;
const WRITTEN: f32 = 1.3;
const LETTERED_BENCH: f32 = 0.3;
const ELDERS: f32 = 0.2;
const ELDERS_EVEN: f32 = 0.8;
/// How much more the temple counts where a temple stands, and where priests rule.
const TEMPLE_STANDS: f32 = 1.3;
const PRIESTS_RULE: f32 = 1.5;
/// How much a judge's tie to one side draws that side to the bench, and puts the other off.
const TIE: f32 = 0.4;
/// How much more the one who brings the case has to say about where it goes.
const PLAINTIFF: f32 = 0.6;
/// What a hearing costs before the temple or the ruler, and how many of those someone has to have
/// to pay without minding; what is left of their wish to go there if they mind.
const FEE: f32 = 0.2;
const AFFORD: f32 = 4.0;
const DEAR: f32 = 0.3;
/// Prestige an elder earns for each case.
const HONOURED: f32 = 0.05;

// ---- How they judge ----

/// What the elders' knowing someone's name adds to the case against them, and how far they stand
/// by their own camp.
const NAME: f32 = 0.3;
const OWN_CAMP: f32 = 0.2;
/// How far priests believe the devout over the lukewarm.
const DEVOUT_WORD: f32 = 0.3;
/// What is left of a trained judge's leeway to favour anyone, how little a case on suspicion
/// alone weighs with them, and how far a royal judge of full loyalty spares the ruler's kin.
const TRAINED: f32 = 0.5;
const SHOWN: f32 = 0.5;
const RULERS_KIN: f32 = 0.5;
/// How much milder the elders are than custom, how much harder a priest is for devotion over the
/// middling, and what blood adds before priests, and before the ruler's bench.
const ELDERS_MILD: f32 = 0.1;
const TEMPLE_HARSH: f32 = 0.2;
const BLOOD: f32 = 0.1;
const KINGS_PEACE: f32 = 0.05;

// ---- Appeals ----

/// What an appeal costs, how many of those someone must have, and the chance that someone who
/// knows they were wronged takes it up, and someone who knows they weren't.
const APPEAL_FEE: f32 = 1.0;
const APPEAL_MEANS: f32 = 2.0;
const APPEALS: f32 = 0.5;
const BRAZEN: f32 = 0.15;

// ---- Standing ----

/// What a bench gains for judging rightly and loses for judging wrongly, for being upheld and for
/// being overturned; how far it is from its usual standing after a month, and its bounds.
const RIGHT: f32 = 0.01;
const WRONG: f32 = 0.03;
const UPHELD: f32 = 0.02;
const OVERTURNED: f32 = 0.08;
const SETTLES: f32 = 0.99;
const LEAST: f32 = 0.2;
const MOST: f32 = 2.0;

/// Who hears a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bench {
    Lord,
    Elders,
    Temple,
    Crown,
}

impl Bench {
    pub const ALL: [Bench; 4] = [Bench::Lord, Bench::Elders, Bench::Temple, Bench::Crown];

    pub fn name(self) -> &'static str {
        match self {
            Bench::Lord => "a lord",
            Bench::Elders => "the elders",
            Bench::Temple => "the temple",
            Bench::Crown => "the ruler's bench",
        }
    }
}

/// Who sits in judgement among a people, and what each bench counts for.
#[derive(Clone, Debug, PartialEq)]
pub struct Court {
    /// The ruler's judges, and since when, the longest serving first.
    pub judges: Vec<(SimId, u32)>,
    /// The elder of each camp this month, by parcel.
    elders: Vec<(usize, SimId)>,
    /// The priest who sits for the temple this month, if it hears cases.
    priest: Option<SimId>,
    /// Whether the people goes by a written law, and how many judges the ruler wants.
    law: bool,
    seats: usize,
    /// Cases the ruler's bench heard, as many a year as of late.
    load: f32,
    /// Months the judges have gone unpaid.
    unpaid: u32,
    /// Whether the people ever had judges.
    kept: bool,
    /// What each bench's judgements have earned it, around 1.
    pub standing: [f32; 4],
}

impl Default for Court {
    fn default() -> Self {
        Court { judges: Vec::new(), elders: Vec::new(), priest: None, law: false, seats: 0, load: 0.0, unpaid: 0, kept: false, standing: [1.0; 4] }
    }
}

/// Someone sitting in judgement on a case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seat {
    pub bench: Bench,
    pub judge: SimId,
    /// A royal judge taught the law, or who knows it where it is written down.
    pub trained: bool,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Cases heard first by each bench, and of them those judged rightly: the guilty convicted, the innocent let go.
    pub heard: [u32; 4],
    pub right: [u32; 4],
    /// Cases before the ruler's bench heard by a judge, and by one who goes by the law.
    pub by_judges: u32,
    pub by_trained: u32,
    /// Appeals by the convicted and by those who lost their case, those that went to the temple, and those overturned.
    pub appeals: u32,
    pub appeals_lost: u32,
    pub to_temple: u32,
    pub overturned: u32,
    pub fees: f32,
    /// Judges made, of them taught at a school, let go, and who died, left or took the seat; their pay, and months it was owed.
    pub appointed: u32,
    pub appointed_taught: u32,
    pub dismissed: u32,
    pub left: u32,
    pub pay: f32,
    pub unpaid: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.courts
}

fn free(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && s.bond.is_none() && s.tribe == world.tribe.id
}

fn devotion(s: &Sim) -> f32 {
    s.norms[culture::FAITH].clamp(0.0, 1.0)
}

/// Whether someone is one of the judges of the ruler of `tribe`.
pub(crate) fn sits(world: &World, tribe: u32, id: SimId) -> bool {
    world.courts.get(&tribe).is_some_and(|c| c.judges.iter().any(|j| j.0 == id))
}

/// Whether someone was taught the law at a school.
fn taught(world: &World, id: SimId) -> bool {
    academies::jurist(world, id)
}

/// Whether a judge goes by the law: was taught it, or knows it where it is written down.
fn trained(world: &World, court: &Court, id: SimId) -> bool {
    taught(world, id) || crate::honors::holder(world, world.sim(id).tribe, crate::honors::Post::Judge) == Some(id) || court.law && tech::knows(world.sim(id).knows, Tech::WrittenLaw)
}

// ---- A people's month ----

/// Once a month in the active tribe, before anyone is judged: who sits for the elders and the
/// temple, and the ruler's judges, who are paid, let go or taken on.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let id = world.tribe.id;
    if world.month.is_multiple_of(12) {
        let active = world.tribe.id;
        let tribes: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
        world.courts.retain(|t, _| *t == active || tribes.contains(t));
    }
    let mut court = world.courts.remove(&id).unwrap_or_default();
    let members = world.tribe.members.clone();
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive && world.tribe.members.contains(&c));
    let grown: Vec<SimId> = members.iter().copied().filter(|&m| free(world, m)).collect();
    // The oldest head of a following in each camp.
    let mut elders: Vec<(usize, SimId)> = Vec::new();
    for &m in &grown {
        let s = world.sim(m);
        if s.age < ELDER || s.patron.is_some() || Some(m) == chief {
            continue;
        }
        match elders.iter_mut().find(|e| e.0 == s.camp) {
            Some(e) => {
                if s.age > world.sim(e.1).age || s.age == world.sim(e.1).age && m < e.1 {
                    e.1 = m;
                }
            }
            None => elders.push((s.camp, m)),
        }
    }
    elders.sort_unstable();
    court.elders = elders;
    court.priest = priest(world, &grown, chief);
    court.law = world.tribe.arts.law.is_some();
    court.standing.iter_mut().for_each(|s| *s = 1.0 + (*s - 1.0) * SETTLES);
    court.load *= LOAD_KEPT;
    // The ruler's judges.
    let before = court.judges.len();
    court.judges.retain(|&(j, _)| free(world, j) && Some(j) != chief);
    world.stats.courts.left += (before - court.judges.len()) as u32;
    court.seats = match chief {
        Some(_) if grown.len() >= COURT => {
            // One more judge once there are half a caseload more than they can take, one fewer only
            // once hardly a case comes for the last of them.
            let n = court.judges.len() as f32;
            let wanted = if court.load >= CASELOAD * (n + 0.5) { n + 1.0 } else if n > 0.0 && court.load < CASELOAD * (n - 0.9) { n - 1.0 } else { n };
            (wanted as usize).min((grown.len() / PER_JUDGE).max(1)).min(MOST_JUDGES)
        }
        _ => 0,
    };
    if let Some(chief) = chief {
        pay(world, &mut court, chief);
        appoint(world, &mut court, chief, &grown);
    } else if !court.judges.is_empty() {
        // They serve the seat, and wait for whoever comes to it, unpaid.
        unpaid(world, &mut court);
    }
    world.courts.insert(id, court);
}

/// The priest who sits for the temple, if it judges at all: where a temple stands, priests rule or
/// the ruler is devout. The most devout of them.
fn priest(world: &World, grown: &[SimId], chief: Option<SimId>) -> Option<SimId> {
    let t = &world.tribe;
    if !world.cfg.belief || t.faith == belief::NO_FAITH {
        return None;
    }
    let stands = world.public_works.all.iter().any(|w| w.kind == publicworks::Kind::Temple && w.tribe == t.id && w.done.is_some() && pantheon::theirs(t, w.faith));
    let rule = statecraft::on(world) && t.state.regime == Regime::Temple;
    let devout = chief.is_some_and(|c| devotion(world.sim(c)) >= DEVOUT_RULER);
    if !(stands || rule || devout) {
        return None;
    }
    let serves = |&&m: &&SimId| { let s = world.sim(m); specialists::is_priest(s) && pantheon::theirs(t, s.faith) };
    grown.iter().filter(serves).copied().max_by(|&a, &b| devotion(world.sim(a)).total_cmp(&devotion(world.sim(b))).then(b.cmp(&a)))
}

/// The ruler pays the judges, who go home one by one when the pay stops.
fn pay(world: &mut World, court: &mut Court, chief: SimId) {
    if court.judges.is_empty() {
        court.unpaid = 0;
        return;
    }
    let owed = PAY * court.judges.len() as f32;
    if crime::means(world, chief) < owed {
        unpaid(world, court);
        return;
    }
    court.unpaid = 0;
    for &(j, _) in &court.judges.clone() {
        world.stats.courts.pay += crime::pay_at_home(world, chief, j, PAY);
    }
}

/// Another month the judges go unpaid.
fn unpaid(world: &mut World, court: &mut Court) {
    court.unpaid += 1;
    world.stats.courts.unpaid += 1;
    if court.unpaid >= UNPAID {
        court.judges.pop();
        world.stats.courts.dismissed += 1;
        court.unpaid = 0;
    }
}

/// How fit someone is to judge for the ruler, or nothing if they can't: where the law is
/// written, they must read it.
fn fitness(world: &World, court: &Court, chief: SimId, id: SimId) -> Option<f32> {
    let s = world.sim(id);
    let reads = writing::literate(s);
    if court.law && !reads {
        return None;
    }
    let mut fit = s.t(Trait::Intelligence) / 100.0 + 0.5 * s.t(Trait::Loyalty) / 100.0;
    if taught(world, id) {
        fit += TAUGHT;
    }
    if court.law && tech::knows(s.knows, Tech::WrittenLaw) {
        fit += KNOWS_LAW;
    }
    if reads {
        fit += READS;
    }
    if social::close_kin(world.sim(chief), s) {
        fit += KIN * social::kin_bias(world.sim(chief));
    }
    Some(fit)
}

/// The ruler lets judges go when there are too many, takes on more when there are too few and they
/// can pay them, and once a year puts someone taught the law in place of one who wasn't.
fn appoint(world: &mut World, court: &mut Court, chief: SimId, grown: &[SimId]) {
    if court.judges.len() > court.seats {
        court.judges.pop();
        world.stats.courts.dismissed += 1;
        return;
    }
    let swap = court.law && world.month.is_multiple_of(12) && court.judges.iter().any(|&(j, _)| !taught(world, j));
    if court.judges.len() == court.seats && !swap {
        return;
    }
    if crime::means(world, chief) < PAY * (court.judges.len() + 1) as f32 * UNPAID as f32 {
        return;
    }
    let candidate = grown.iter().copied()
        .filter(|&m| m != chief && !court.judges.iter().any(|j| j.0 == m))
        .filter_map(|m| fitness(world, court, chief, m).map(|f| (f, m)))
        .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    let Some((_, who)) = candidate else { return };
    if court.judges.len() == court.seats {
        // Only someone taught the law takes an untaught judge's place, the one who has served least.
        if !taught(world, who) {
            return;
        }
        let Some(i) = court.judges.iter().rposition(|&(j, _)| !taught(world, j)) else { return };
        court.judges.remove(i);
        world.stats.courts.dismissed += 1;
    }
    court.judges.push((who, world.month));
    let schooled = taught(world, who);
    let t = &mut world.stats.courts;
    t.appointed += 1;
    t.appointed_taught += schooled as u32;
    if !court.kept {
        court.kept = true;
        let schooled = if schooled { ", who had been taught the law at a school" } else { "" };
        let text = format!("{} set {} to judge for the {}{schooled}", person(chief), person(who), people(world.tribe.id));
        world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
    }
}

/// Whether the people of `tribe` goes by a written law and its ruler wants more judges taught
/// the law than it has: what makes a master of the law open a school there (see `academies`).
pub(crate) fn wants_jurists(world: &World, tribe: u32) -> bool {
    if !on(world) {
        return false;
    }
    let Some(court) = world.courts.get(&tribe).filter(|c| c.law && c.seats > 0) else { return false };
    court.judges.iter().filter(|&&(j, _)| taught(world, j)).count() < court.seats
}

// ---- Who hears it ----

/// Whether someone is close to a judge: kin, or the judge's own client.
fn close(world: &World, judge: SimId, id: SimId) -> bool {
    social::close_kin(world.sim(judge), world.sim(id)) || world.sim(id).patron == Some(judge)
}

/// What a bench counts for among the active tribe, by its customs, rule and law.
fn reach(world: &World, court: &Court, bench: Bench) -> f32 {
    let t = &world.tribe;
    let rank = t.customs[culture::HIERARCHY].clamp(0.0, 1.0);
    match bench {
        Bench::Lord => LORD,
        Bench::Crown => {
            let lettered = court.judges.iter().filter(|&&(j, _)| trained(world, court, j)).count() as f32 / court.judges.len().max(1) as f32;
            (CROWN + CROWN_RANK * rank) * if court.law { WRITTEN } else { 1.0 } + LETTERED_BENCH * lettered
        }
        Bench::Elders => ELDERS + ELDERS_EVEN * (1.0 - rank),
        Bench::Temple => {
            let rule = statecraft::on(world) && t.state.regime == Regime::Temple;
            let stands = world.public_works.all.iter().any(|w| w.kind == publicworks::Kind::Temple && w.tribe == t.id && w.done.is_some());
            t.customs[culture::FAITH].clamp(0.0, 1.0) * if stands { TEMPLE_STANDS } else { 1.0 } * if rule { PRIESTS_RULE } else { 1.0 }
        }
    }
}

/// How far someone trusts a bench to do right by them against `other`.
fn trust(world: &World, seat: &Seat, id: SimId, other: SimId) -> f32 {
    let s = world.sim(id);
    let base = match seat.bench {
        Bench::Lord => 0.5,
        Bench::Crown => 0.3 + 0.4 * s.t(Trait::Loyalty) / 100.0,
        Bench::Elders => 0.3 + if s.camp == world.sim(seat.judge).camp { 0.4 } else { 0.0 },
        Bench::Temple => devotion(s),
    };
    let tie = |x: SimId| if close(world, seat.judge, x) { TIE } else { 0.0 };
    (base + tie(id) - tie(other)).clamp(0.05, 1.0)
}

fn options(world: &World, lord: SimId, accused: SimId, victim: SimId) -> Option<Vec<(Seat, f32)>> {
    if !on(world) || world.between_months() {
        return None;
    }
    let tribe = world.tribe.id;
    if world.sim(accused).tribe != tribe || world.sim(victim).tribe != tribe {
        return None;
    }
    let court = world.courts.get(&tribe)?;
    let options = benches(world, court, lord, accused, victim);
    let weigh = |s: &Seat| {
        let fee = matches!(s.bench, Bench::Temple | Bench::Crown) && crime::means(world, victim) < AFFORD * FEE;
        let trust = PLAINTIFF * trust(world, s, victim, accused) + (1.0 - PLAINTIFF) * trust(world, s, accused, victim);
        reach(world, court, s.bench) * court.standing[s.bench as usize] * trust * if fee { DEAR } else { 1.0 }
    };
    let weighed: Vec<(Seat, f32)> = options.into_iter().map(|s| { let w = weigh(&s); (s, w) }).collect();
    Some(weighed)
}

pub(crate) fn likely(world: &World, lord: SimId, accused: SimId, victim: SimId) -> Option<Seat> {
    options(world, lord, accused, victim)?.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// A case that `lord` would judge, of `accused` by `victim`, goes before one bench or another. The
/// one who brings it pays the fee.
pub(crate) fn seat(world: &mut World, lord: SimId, accused: SimId, victim: SimId) -> Option<Seat> {
    let tribe = world.tribe.id;
    let weighed = options(world, lord, accused, victim)?;
    let seat = match weighed.len() {
        0 => return None,
        1 => weighed[0].0,
        _ => weighed.choose_weighted(&mut world.courts_rng, |x| x.1).map_or(weighed[0].0, |x| x.0),
    };
    let t = &mut world.stats.courts;
    t.heard[seat.bench as usize] += 1;
    match seat.bench {
        Bench::Crown => {
            if Some(seat.judge) != world.tribe.chief {
                t.by_judges += 1;
                t.by_trained += seat.trained as u32;
            }
            world.courts.get_mut(&tribe).expect("court").load += 1.0;
            if let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) {
                world.stats.courts.fees += crime::pay_at_home(world, victim, chief, FEE);
            }
        }
        Bench::Temple => world.stats.courts.fees += crime::pay_at_home(world, victim, seat.judge, FEE),
        Bench::Elders => world.sim_mut(seat.judge).prestige += HONOURED,
        Bench::Lord => {}
    }
    Some(seat)
}

/// The benches that could hear a case `lord` would judge.
fn benches(world: &World, court: &Court, lord: SimId, accused: SimId, victim: SimId) -> Vec<Seat> {
    let party = |x: SimId| x == accused || x == victim;
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    let mut seats = Vec::new();
    if Some(lord) == chief {
        seats.push(crown(world, court, accused, victim).unwrap_or(Seat { bench: Bench::Crown, judge: lord, trained: false }));
    } else {
        seats.push(Seat { bench: Bench::Lord, judge: lord, trained: false });
        seats.extend(crown(world, court, accused, victim).filter(|s| s.judge != lord));
    }
    let camp = world.sim(accused).camp;
    if let Some(&(_, elder)) = court.elders.iter().find(|e| e.0 == camp)
        && world.sim(elder).alive && !party(elder) && elder != lord && Some(elder) != chief
    {
        seats.push(Seat { bench: Bench::Elders, judge: elder, trained: false });
    }
    if let Some(priest) = court.priest.filter(|&p| world.sim(p).alive && !party(p) && p != lord) {
        seats.push(Seat { bench: Bench::Temple, judge: priest, trained: false });
    }
    seats
}

/// The royal judge who hears a case: one with no tie to either side if there is one, the longest
/// serving first.
fn crown(world: &World, court: &Court, accused: SimId, victim: SimId) -> Option<Seat> {
    let sits = |j: SimId| world.sim(j).alive && j != accused && j != victim;
    let unbound = |j: SimId| !close(world, j, accused) && !close(world, j, victim);
    let judges = court.judges.iter().map(|j| j.0).filter(|&j| sits(j));
    let judge = judges.clone().find(|&j| unbound(j)).or_else(|| judges.clone().next())?;
    Some(Seat { bench: Bench::Crown, judge, trained: trained(world, court, judge) })
}

// ---- How they judge ----

/// What is left of how far the judge on a seat can favour someone.
pub(crate) fn partial(seat: &Seat) -> f32 {
    if seat.trained { TRAINED } else { 1.0 }
}

/// The chance of a conviction, `p`, as the bench on `seat` sees it, with this much to show.
pub(crate) fn sway(world: &World, seat: &Seat, accused: SimId, victim: SimId, evidence: f32, p: f32) -> f32 {
    let (a, v, j) = (world.sim(accused), world.sim(victim), world.sim(seat.judge));
    let p = match seat.bench {
        Bench::Lord => p,
        Bench::Elders => {
            let p = p + (1.0 - p) * NAME * a.infamy.clamp(0.0, 1.0);
            match (a.camp == j.camp, v.camp == j.camp) {
                (true, false) => p * (1.0 - OWN_CAMP),
                (false, true) => p + (1.0 - p) * OWN_CAMP,
                _ => p,
            }
        }
        Bench::Temple => {
            let d = devotion(v) - devotion(a);
            if d >= 0.0 { p + (1.0 - p) * DEVOUT_WORD * d } else { p * (1.0 + DEVOUT_WORD * d) }
        }
        Bench::Crown => {
            let p = if seat.trained { p * (SHOWN + (1.0 - SHOWN) * evidence.clamp(0.0, 1.0)) } else { p };
            match world.tribe.chief {
                Some(c) if c != seat.judge && social::close_kin(world.sim(c), a) => p * (1.0 - RULERS_KIN * j.t(Trait::Loyalty) / 100.0 * partial(seat)),
                _ => p,
            }
        }
    };
    p.clamp(0.0, 1.0)
}

/// How much harder or milder than custom the bench on `seat` sentences, for blood or not.
pub(crate) fn harsh(world: &World, seat: &Seat, blood: bool) -> f32 {
    match seat.bench {
        Bench::Lord => 0.0,
        Bench::Elders => -ELDERS_MILD,
        Bench::Temple => TEMPLE_HARSH * (devotion(world.sim(seat.judge)) - 0.5) + if blood { BLOOD } else { 0.0 },
        Bench::Crown => if blood { KINGS_PEACE } else { 0.0 },
    }
}

/// The ruler's judge who would hear a charge of witchcraft among the active tribe, where the law is written down
/// and the ruler keeps judges: the one who has sat longest (see `witchcraft`).
pub(crate) fn judge_of_law(world: &World) -> Option<SimId> {
    let court = world.courts.get(&world.tribe.id).filter(|c| on(world) && c.law)?;
    court.judges.iter().map(|&(j, _)| j).find(|&j| free(world, j))
}

/// Whether a convict is the ruler's to send away from the people, rather than only out of a following.
pub(crate) fn royal(seat: &Seat) -> bool {
    seat.bench == Bench::Crown
}

// ---- Appeals ----

/// Whoever lost before the bench on `lower` may take it higher. Returns who hears it then, once
/// the appeal is paid for.
pub(crate) fn appeal(world: &mut World, lower: &Seat, accused: SimId, culprit: SimId, victim: SimId, guilty: bool) -> Option<Seat> {
    let court = world.courts.get(&world.tribe.id)?;
    let higher = match lower.bench {
        Bench::Crown => None,
        _ => crown(world, court, accused, victim).filter(|s| s.judge != lower.judge).or_else(|| {
            let chief = world.tribe.chief.filter(|&c| world.sim(c).alive && c != accused && c != victim && c != lower.judge);
            chief.map(|c| Seat { bench: Bench::Crown, judge: c, trained: false })
        }),
    }.or_else(|| {
        let up = matches!(lower.bench, Bench::Lord | Bench::Elders);
        court.priest.filter(|&p| up && world.sim(p).alive && p != accused && p != victim && p != lower.judge).map(|p| Seat { bench: Bench::Temple, judge: p, trained: false })
    })?;
    let who = if guilty { accused } else { victim };
    if !free(world, who) || crime::means(world, who) < APPEAL_MEANS * APPEAL_FEE {
        return None;
    }
    let s = world.sim(who);
    // Where rank counts, only those who are somebody are heard.
    let heard = 1.0 - world.tribe.customs[culture::HIERARCHY].clamp(0.0, 1.0) * (1.0 - s.rank.clamp(0.0, 1.0));
    let wronged = if guilty { accused != culprit } else { accused == culprit };
    let chance = APPEALS * if wronged { 1.0 } else { BRAZEN } * (0.5 + s.t(Trait::Ambition) / 200.0) * heard;
    if !world.courts_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return None;
    }
    let payee = if higher.bench == Bench::Crown { world.tribe.chief.unwrap_or(higher.judge) } else { higher.judge };
    world.stats.courts.fees += crime::pay_at_home(world, who, payee, APPEAL_FEE);
    let t = &mut world.stats.courts;
    if guilty { t.appeals += 1 } else { t.appeals_lost += 1 }
    t.to_temple += (higher.bench == Bench::Temple) as u32;
    if higher.bench == Bench::Crown {
        world.courts.get_mut(&world.tribe.id).expect("court").load += 1.0;
    }
    Some(higher)
}

/// Rolls the verdict of an appeal.
pub(crate) fn rehear(world: &mut World, p: f32) -> bool {
    world.courts_rng.gen_bool(p.clamp(0.0, 1.0) as f64)
}

/// The higher bench has heard an appeal from the lower, and upheld it or not.
pub(crate) fn appealed(world: &mut World, lower: &Seat, higher: &Seat, upheld: bool, (accused, murder): (SimId, bool), guilty: bool) {
    let tribe = world.tribe.id;
    if let Some(c) = world.courts.get_mut(&tribe) {
        let s = &mut c.standing[lower.bench as usize];
        *s = if upheld { *s + UPHELD } else { *s - OVERTURNED }.clamp(LEAST, MOST);
    }
    if upheld {
        return;
    }
    world.stats.courts.overturned += 1;
    if murder && !guilty {
        let text = format!(
            "{} took it up to {}, and {} let them off the murder {} had found them guilty of",
            person(accused), higher.bench.name(), person(higher.judge), person(lower.judge)
        );
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
}

/// What a bench earns among the people for a judgement, right or wrong.
pub(crate) fn judged(world: &mut World, seat: &Seat, right: bool) {
    world.stats.courts.right[seat.bench as usize] += right as u32;
    if let Some(c) = world.courts.get_mut(&world.tribe.id) {
        let s = &mut c.standing[seat.bench as usize];
        *s = if right { *s + RIGHT } else { *s - WRONG }.clamp(LEAST, MOST);
    }
}

// ---- Telling of it ----

fn pct(a: u32, b: u32) -> f32 {
    100.0 * a as f32 / b.max(1) as f32
}

fn serving(world: &World) -> (u32, u32) {
    let judges = world.courts.values().flat_map(|c| c.judges.iter().map(|j| j.0));
    judges.fold((0, 0), |(n, t), j| (n + 1, t + taught(world, j) as u32))
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.courts;
    let [lord, elders, temple, crown] = t.heard;
    let right: Vec<String> = Bench::ALL.iter().map(|&b| format!("{:.0}%", pct(t.right[b as usize], t.heard[b as usize]))).collect();
    let (now, taught) = serving(world);
    format!(
        "Courts: {} cases came before {lord} lords, {elders} elders, {temple} priests and {crown} rulers or their judges ({} by a judge, {} by one who goes by the law), who judged rightly in {} of them; {} appeals by the convicted and {} by those who lost their case, {} of them to the temple, and {} overturned; {:.0} food in fees; {} judges made, {} of them taught the law at a school, {} let go and {} who died, left or took the seat; {} serving now, {} of them taught the law; {:.0} food paid them, {} months unpaid",
        lord + elders + temple + crown, t.by_judges, t.by_trained, right.join(", "), t.appeals, t.appeals_lost, t.to_temple, t.overturned, t.fees,
        t.appointed, t.appointed_taught, t.dismissed, t.left, now, taught, t.pay, t.unpaid
    )
}

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub heard: [u32; 4],
    pub appeals: u32,
    pub overturned: u32,
    pub judges: u32,
    pub taught: u32,
}

pub(crate) const CSV_HEAD: &str = ",court_lords,court_elders,court_temple,court_crown,court_appeals,court_overturned,royal_judges,royal_judges_taught";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [a, b, c, d] = self.heard;
        format!(",{a},{b},{c},{d},{},{},{},{}", self.appeals, self.overturned, self.judges, self.taught)
    }
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.courts;
    let (judges, taught) = serving(world);
    Year { heard: t.heard, appeals: t.appeals + t.appeals_lost, overturned: t.overturned, judges, taught }
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&t, c) in &world.courts {
        [t, c.judges.len() as u32, c.unpaid, c.load.to_bits(), c.seats as u32].into_iter().for_each(&mut mix);
        c.judges.iter().for_each(|&(j, since)| { mix(j); mix(since) });
        c.standing.iter().for_each(|s| mix(s.to_bits()));
    }
    let draws = world.courts_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crime::Deed;
    use crate::world::Config;

    /// Grown people of middling traits, all in one camp and each their own head.
    fn world(people: u32) -> (World, Vec<SimId>) {
        let cfg = Config { courts: true, crime: true, capacity: 300.0, starting_population: people, spoilage: 0.0, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
            let s = w.sim_mut(id);
            (s.age, s.camp, s.patron) = (30 * 12, 0, None);
        }
        (w, m)
    }

    fn seat(bench: Bench, judge: SimId, trained: bool) -> Seat {
        Seat { bench, judge, trained }
    }

    #[test]
    fn the_oldest_head_in_a_camp_is_its_elder() {
        let (mut w, m) = world(6);
        w.sim_mut(m[3]).age = 60 * 12;
        let s = w.sim_mut(m[4]);
        (s.age, s.patron) = (70 * 12, Some(m[0]));
        w.sim_mut(m[5]).camp = 1;
        tribe_month(&mut w);
        let court = &w.courts[&w.tribe.id];
        assert_eq!(court.elders, vec![(0, m[3])], "a client is nobody's elder, and the young are none");
        assert!(court.judges.is_empty() && court.priest.is_none());
    }

    #[test]
    fn a_busy_ruler_under_written_law_takes_a_judge_who_reads_it() {
        let (mut w, m) = world(60);
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).coin = 100.0;
        w.tribe.arts.law = Some(crate::civic::Law { since: 0, by: m[0], harsh: 0.5 });
        let reader = tech::with(&[Tech::Writing]);
        w.sim_mut(m[7]).knows |= reader;
        w.sim_mut(m[9]).knows |= reader | tech::with(&[Tech::WrittenLaw]);
        w.sim_mut(m[11]).traits.set(Trait::Intelligence, 100.0);
        w.courts.insert(w.tribe.id, Court { load: 30.0, ..Court::default() });
        tribe_month(&mut w);
        let court = &w.courts[&w.tribe.id];
        assert_eq!(court.seats, 1);
        assert_eq!(court.judges.iter().map(|j| j.0).collect::<Vec<_>>(), vec![m[9]], "the one who knows the law, not the cleverest who can't read");
        assert!(wants_jurists(&w, w.tribe.id), "nobody taught at a school sits yet");
        w.cfg.courts = false;
        assert!(!wants_jurists(&w, w.tribe.id));
    }

    #[test]
    fn a_ruler_without_cases_keeps_no_judges() {
        let (mut w, m) = world(60);
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).coin = 100.0;
        tribe_month(&mut w);
        assert!(w.courts[&w.tribe.id].judges.is_empty());
    }

    #[test]
    fn each_bench_leans_its_own_way() {
        let (mut w, m) = world(6);
        let p = 0.5;
        w.sim_mut(m[3]).camp = 1;
        let elders = seat(Bench::Elders, m[0], false);
        assert!(sway(&w, &elders, m[1], m[3], 0.9, p) < p, "the elders stand by their own camp");
        assert!(sway(&w, &elders, m[3], m[1], 0.9, p) > p);
        w.sim_mut(m[2]).norms[culture::FAITH] = 1.0;
        w.sim_mut(m[1]).norms[culture::FAITH] = 0.0;
        let temple = seat(Bench::Temple, m[0], false);
        assert!(sway(&w, &temple, m[1], m[2], 0.9, p) > p, "priests believe the devout");
        assert!(sway(&w, &temple, m[2], m[1], 0.9, p) < p);
        let schooled = seat(Bench::Crown, m[0], true);
        assert!(sway(&w, &schooled, m[1], m[2], 0.3, p) < sway(&w, &seat(Bench::Crown, m[0], false), m[1], m[2], 0.3, p), "a trained judge wants more than suspicion");
        assert_eq!(sway(&w, &seat(Bench::Lord, m[0], false), m[1], m[2], 0.3, p), p);
        assert!(harsh(&w, &elders, false) < 0.0 && harsh(&w, &seat(Bench::Crown, m[0], false), true) > 0.0);
    }

    #[test]
    fn the_wrongly_convicted_appeal_to_the_rulers_judges() {
        let (mut w, m) = world(8);
        w.tribe.chief = Some(m[0]);
        w.tribe.customs[culture::HIERARCHY] = 0.0;
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        for &x in &m[2..] {
            w.sim_mut(x).patron = Some(m[1]);
        }
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.courts.insert(w.tribe.id, Court { judges: vec![(m[5], 0)], ..Court::default() });
        for _ in 0..300 {
            let s = w.sim_mut(m[2]);
            (s.coin, s.infamy) = (50.0, 0.0);
            w.sim_mut(m[3]).coin = 50.0;
            crime::suspected(&mut w, m[4], m[2], m[3], Deed::Food(0.1));
        }
        let t = w.stats.courts;
        assert_eq!(t.heard[Bench::Elders as usize] + t.heard[Bench::Temple as usize], 0);
        assert!(t.heard[Bench::Lord as usize] > 0 && t.by_judges > 0, "{t:?}");
        assert!(t.appeals > 0 && t.overturned > 0, "{t:?}");
    }

    #[test]
    fn without_courts_nothing_is_drawn() {
        let (mut w, m) = world(8);
        w.cfg.courts = false;
        tribe_month(&mut w);
        assert!(w.courts.is_empty());
        assert!(super::seat(&mut w, m[1], m[2], m[3]).is_none());
        assert_eq!(w.courts_rng.get_word_pos(), 0);
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = world(4);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
