//! Bosses: heads of networks who live off other people's food.
//!
//! An ambitious, ungenerous head, or one with a grudge or hungry people, sends
//! followers out to rob someone outside their own network, or a camp of the
//! next tribe. The boss stays at home, keeps the food and pays the crew out of
//! it. Those tied to the victim may refuse, and warn them. The boss leans on
//! whoever judges their people, but a badly paid thief may give them away.
//!
//! A boss with a few such people at their back need not steal at all: they ask
//! others for a share of their food every month to be left alone. Those who
//! pay are looked after, and those who refuse are beaten.

use crate::camp;
use crate::crews::{self, Crew, Job};
use crate::crime;
use crate::culture;
use crate::genes::Trait;
use crate::guilds;
use crate::settled;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::vice;
use crate::violence::{self, Cause, Grudge};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

/// Followers a head needs within reach to send any out, and most in a gang.
const FOLLOWING: usize = 2;
pub(crate) const GANG: usize = 20;
/// Monthly chance that a head with every reason to orders a theft, and how
/// much readier one is whose people have done it before.
const ORDER: f32 = 0.2;
const HABIT: f32 = 2.0;
/// How bad a grudge, or how hungry their people, before someone with neither
/// greed nor a past as a thief would start a gang.
const RESENTFUL: f32 = 0.5;
const FAMISHED: f32 = 0.4;
/// The same against a camp of another tribe.
const ABROAD: f32 = 0.5;
/// Added to the chance of being seen when the victim has been warned.
const WARNED: f32 = 0.4;
/// How far a boss as strong as the judge gets their people off.
const LEAN: f32 = 0.6;
/// How much of someone's daring is left against a boss, or whoever pays one.
const DARE: f32 = 0.5;
/// Gang members it takes to ask for food, and monthly chance of asking.
pub(crate) const ENFORCERS: usize = 3;
const DEMAND: f32 = 0.4;
/// Share of a hoard paid each month, to a boss of middling generosity.
const DUES: f32 = 0.03;
/// Monthly chance that someone who pays thinks again.
const THINK_AGAIN: f64 = 0.05;
/// How often paying is felt as an insult, and how much.
const INSULT: f64 = 0.1;
const INSULTED: f32 = 0.06;
/// How much more someone just beaten is afraid.
const COWED: f32 = 0.3;
/// How a boss's people take it when someone who pays is robbed, and how a
/// victim takes it when they learn who sent the thieves.
const AFFRONT: f32 = 0.4;
const SENT: f32 = 0.5;
/// How much it sours relations when a tribe learns that a boss sent thieves.
const SENT_ABROAD: f32 = 0.1;
/// Less food than this in a hoard is not worth a boss's trouble.
const WORTHWHILE: f32 = 1.0;
/// Keepers of food a boss considers.
const MARKS: usize = 6;

/// What bosses got up to, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Thefts ordered at home and abroad, and the food they brought in.
    pub jobs: u32,
    pub abroad: u32,
    pub food: f32,
    pub caught_abroad: u32,
    /// Followers who wouldn't go, and those of them who warned the victim.
    pub refused: u32,
    pub warned: u32,
    /// Bosses given away by their own people, and convicted for it.
    pub named: u32,
    pub convicted: u32,
    /// Trials of their people a boss leaned on.
    pub leaned: u32,
    /// Demands for a share: made, given in to, and answered with a beating.
    pub demands: u32,
    pub gave_in: u32,
    pub beaten: u32,
    /// Food paid, and person-months of paying.
    pub dues: f32,
    pub paying: u32,
    /// Thefts from people who pay that a boss took personally.
    pub avenged: u32,
    /// Gangs that outlived a boss.
    pub inherited: u32,
}

/// The gang someone leads, if they send others out to steal.
pub(crate) fn gang_of(world: &World, boss: SimId) -> Option<usize> {
    crews::of(world, boss).filter(|&c| world.crews[c].run && world.crews[c].leader == boss)
}

/// The gangs led by any of these people.
pub(crate) fn gangs(world: &World, adults: &[SimId]) -> Vec<usize> {
    adults.iter().filter_map(|&id| gang_of(world, id)).collect()
}

/// The gang someone pays to be left alone.
pub(crate) fn paid_by(world: &World, id: SimId) -> Option<usize> {
    let c = world.sim(id).protector? as usize;
    (world.crews[c].ended.is_none()).then_some(c)
}

/// How much of a thief's daring is left against this victim: none for a gang
/// against its own boss and those who pay, and less for anyone else.
pub fn daring(world: &World, thief: SimId, victim: SimId) -> f32 {
    if !world.cfg.bosses {
        return 1.0;
    }
    match gang_of(world, victim).or_else(|| paid_by(world, victim)) {
        Some(c) if crews::of(world, thief) == Some(c) => 0.0,
        Some(_) => DARE,
        None => 1.0,
    }
}

/// Followers it takes: outcasts make do with fewer, and so does everyone where
/// gangs ask for no more (see `settled`).
fn following(world: &World) -> usize {
    if settled::on(world) && world.tribe.outcast.is_none() { settled::BEHIND } else { FOLLOWING }
}

/// Everyone below a head in the active tribe, among `adults`.
fn followers(world: &World, adults: &[SimId], head: SimId) -> Vec<SimId> {
    let below = |x: SimId| x != head && social::patrons_of(world, x).any(|p| p == head);
    adults.iter().copied().filter(|&x| world.sim(x).alive && below(x)).collect()
}

/// The same from ranks drawn up beforehand.
fn below(world: &World, ranks: &social::Ranks, head: SimId) -> Vec<SimId> {
    ranks.under(head).iter().map(|x| x.0).filter(|&x| x != head && world.sim(x).alive).collect()
}

/// Fighting strength of someone and everyone below them.
fn might(world: &World, adults: &[SimId], head: SimId) -> f32 {
    let division = world.tribe.customs[culture::DIVISION];
    followers(world, adults, head).into_iter().chain([head]).map(|m| social::fighting_power(world, world.sim(m), division)).sum()
}

fn grown(world: &World, members: &[SimId]) -> Vec<SimId> {
    members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect()
}

/// What is left of the chance of a conviction once the accused's boss has had
/// a word with the judge.
pub fn lean(world: &mut World, judge: SimId, accused: SimId) -> f32 {
    if !world.cfg.bosses {
        return 1.0;
    }
    let Some(c) = crews::of(world, accused).filter(|&c| world.crews[c].run) else { return 1.0 };
    let boss = world.crews[c].leader;
    if crate::living::is(world, boss) || boss == judge || boss == accused || !world.sim(boss).alive || !world.tribe.members.contains(&boss) {
        return 1.0;
    }
    let adults = grown(world, &world.tribe.members);
    world.stats.bosses.leaned += 1;
    1.0 - LEAN * (might(world, &adults, boss) / might(world, &adults, judge).max(1.0)).min(1.0)
}

/// Someone who pays was robbed, and the blame fell on `thief`: the boss's
/// strongest follower means to settle it.
pub fn avenge(world: &mut World, victim: SimId, thief: SimId) {
    let Some(c) = world.cfg.bosses.then(|| paid_by(world, victim)).flatten() else { return };
    if crews::of(world, thief) == Some(c) {
        return;
    }
    if let Some(man) = enforcer(world, c, thief) {
        world.stats.bosses.avenged += 1;
        violence::resent(world, man, thief, AFFRONT, Cause::Robbed);
    }
}

/// The strongest of a gang who can get at someone, the boss last of all.
pub(crate) fn enforcer(world: &World, c: usize, target: SimId) -> Option<SimId> {
    let boss = world.crews[c].leader;
    let fit = |&x: &SimId| {
        let s = world.sim(x);
        !crate::living::is(world, x) && s.alive && !s.sits_out && !s.is_bound(world.month) && x != target && camp::within_reach(world, x, target) && !social::close_kin(s, world.sim(target))
    };
    let men = world.crews[c].members.iter().copied().filter(fit);
    men.max_by(|&a, &b| {
        let power = |x: SimId| world.sim(x).combat_power(world);
        (a != boss).cmp(&(b != boss)).then(power(a).total_cmp(&power(b))).then(b.cmp(&a))
    })
}

/// Whether a head who runs no gang could start one for something other than theft,
/// and who would be in it: a few followers near them, the readiest first.
pub(crate) fn could_gather(world: &World, adults: &[SimId], boss: SimId) -> Vec<SimId> {
    let men = could_lead(world, adults, boss);
    if men.is_empty() || would_found(world, boss, &men) { men } else { Vec::new() }
}

/// The same for someone who only wants to be looked after, whatever they are like.
pub(crate) fn could_lead(world: &World, adults: &[SimId], boss: SimId) -> Vec<SimId> {
    if crate::living::is(world, boss) || !world.cfg.bosses || !world.cfg.crews || gang_of(world, boss).is_some() || !can_order(world, boss) || world.tribe.outcast.is_some() {
        return Vec::new();
    }
    let mut men = followers(world, adults, boss);
    men.retain(|&m| {
        let s = world.sim(m);
        !crate::living::is(world, m) && camp::within_reach(world, boss, m) && !s.sits_out && !s.is_bound(world.month) && crews::of(world, m).is_none() && warbands::of(world, m).is_none()
    });
    if men.len() < following(world) || !settled::hideout(world, adults, boss) {
        return Vec::new();
    }
    let readiness = |x: SimId| crews::readiness(world, x) + 0.3 * world.sim(x).t(Trait::Loyalty) / 100.0;
    men.sort_by(|&a, &b| readiness(b).total_cmp(&readiness(a)).then(a.cmp(&b)));
    men.truncate(crews::MOST / 2);
    men
}

/// These are a gang from now on, for a living that isn't theft.
pub(crate) fn gather(world: &mut World, boss: SimId, men: &[SimId], why: &str) -> usize {
    let month = world.month;
    let c = crews::of(world, boss).unwrap_or_else(|| {
        world.crews.push(Crew { leader: boss, members: vec![boss], founded: month, jobs: 0, takings: 0.0, peak: 1, ended: None, run: false, dues: 0.0, bosses: 1, last: None });
        world.sim_mut(boss).crew = Some(world.crews.len() as u32 - 1);
        world.crews.len() - 1
    });
    world.crews[c].run = true;
    for &id in men.iter().filter(|&&id| id != boss) {
        world.sim_mut(id).crew = Some(c as u32);
        world.crews[c].members.push(id);
    }
    world.crews[c].peak = world.crews[c].peak.max(world.crews[c].members.len());
    busy(world, c);
    world.chronicle(ChronicleKind::Blood, 1, world.sim(boss).tribe, format!("{} gathered a gang {why}", person(boss)));
    c
}

/// A gang has something to live on this month, so it stays together.
pub(crate) fn busy(world: &mut World, c: usize) {
    for m in world.crews[c].members.clone() {
        world.sim_mut(m).last_job = world.month;
    }
}

/// How badly a head wants to send people out to steal, 0 to 1 a month.
fn will(world: &World, boss: SimId, men: &[SimId]) -> f32 {
    let habit = if gang_of(world, boss).is_some() { HABIT } else { 1.0 };
    ORDER * habit * (crime::greed(world.sim(boss)) + 0.3 * hungry(world, men) + 0.2 * sorest(world, boss))
}

/// How hungry people are on average, 0 to 1.
fn hungry(world: &World, men: &[SimId]) -> f32 {
    men.iter().map(|&m| world.sim(m).starvation.clamp(0.0, 1.0)).sum::<f32>() / men.len().max(1) as f32
}

/// Someone's worst grudge.
fn sorest(world: &World, id: SimId) -> f32 {
    world.sim(id).grudges.iter().map(|g| g.weight).fold(0.0, f32::max)
}

/// Whether a head who runs no gang is the kind to start one: greedy, a thief
/// already, bitter, the keeper of a gaming house (see `vice`), or with hungry people to feed. Chiefs, priests and scribes
/// live by their office, though a boss who comes to one keeps the gang.
fn would_found(world: &World, boss: SimId, men: &[SimId]) -> bool {
    let s = world.sim(boss);
    // The active tribe is not among the others.
    let chief = world.tribes.iter().chain([&*world.tribe]).any(|t| t.chief == Some(boss));
    if chief || specialists::is_priest(s) || specialists::is_scribe(s) {
        return false;
    }
    vice::keeps(world, boss, vice::Trade::Gaming).is_some() || crime::greed(s) > 0.0 || s.thefts > 0 || sorest(world, boss) >= RESENTFUL || hungry(world, men) >= FAMISHED
}

/// Whether someone is in a position to send others out: not laid up, and not
/// one of somebody else's crew.
pub(crate) fn can_order(world: &World, boss: SimId) -> bool {
    let s = world.sim(boss);
    // The captain of a warband has other things to do.
    s.alive && !s.sits_out && warbands::led_by(world, boss).is_none() && crews::of(world, boss).is_none_or(|c| world.crews[c].leader == boss)
}

/// How much food someone keeps, in a store or a granary.
pub(crate) fn hoard(world: &World, id: SimId) -> f32 {
    world.sim(id).store.max(world.sim(id).grain)
}

/// How much a boss would like to rob each of these: the most food, and those
/// they resent, but not their own.
fn choose_mark(world: &mut World, boss: SimId, marks: &[SimId]) -> Option<SimId> {
    let known = social::sample(marks, MARKS, &mut world.rng);
    let pull = |v: SimId| {
        let sore: f32 = world.sim(boss).grudges.iter().filter(|g| g.against == v).map(|g| g.weight).sum();
        hoard(world, v) * (1.0 - crime::bond(world, boss, v)) * (1.0 + 2.0 * sore)
    };
    known.into_iter().max_by(|&a, &b| pull(a).total_cmp(&pull(b)).then(b.cmp(&a)))
}

/// Who does as the boss says, and whether one who wouldn't warned the victim.
fn send(world: &mut World, boss: SimId, men: &[SimId], victim: SimId) -> (Vec<SimId>, bool) {
    let (mut party, mut warned) = (Vec::new(), false);
    let gang = gang_of(world, boss);
    let mut asked: Vec<SimId> = men.to_vec();
    asked.shuffle(&mut world.rng);
    // Those who have done it before go first.
    asked.sort_by_key(|&x| gang.is_none() || crews::of(world, x) != gang);
    for x in asked {
        if party.len() >= crews::MOST {
            break;
        }
        let s = world.sim(x);
        let other = crews::of(world, x).filter(|&c| Some(c) != gang);
        if x == victim || crate::living::is(world, x) || s.sits_out || s.is_bound(world.month) || other.is_some_and(|c| world.crews[c].run) {
            continue;
        }
        let tie = crime::bond(world, x, victim);
        let used_to_it = if gang.is_some() && crews::of(world, x) == gang { 0.3 } else { 0.0 };
        let obeys = (0.6 * s.t(Trait::Loyalty) / 100.0 + crews::readiness(world, x) + used_to_it) * (1.0 - tie) / (1.0 + s.grievance);
        if world.rng.gen_bool(obeys.clamp(0.0, 1.0) as f64) {
            party.push(x);
            continue;
        }
        world.stats.bosses.refused += 1;
        if tie > 0.3 && world.rng.gen_bool(0.5 * tie.min(1.0) as f64) {
            warned = true;
        }
    }
    (party, warned)
}

/// The boss and those they sent are a gang from now on.
pub(crate) fn enlist(world: &mut World, boss: SimId, party: &[SimId], food: f32) -> usize {
    let month = world.month;
    let c = crews::of(world, boss).unwrap_or_else(|| {
        world.crews.push(Crew { leader: boss, members: vec![boss], founded: month, jobs: 0, takings: 0.0, peak: 1, ended: None, run: false, dues: 0.0, bosses: 1, last: None });
        world.sim_mut(boss).crew = Some(world.crews.len() as u32 - 1);
        world.crews.len() - 1
    });
    if !world.crews[c].run {
        world.crews[c].run = true;
        // The sworn may steal with friends, but don't follow them into a gang.
        for m in world.crews[c].members.clone() {
            if m != boss && warbands::of(world, m).is_some() {
                crews::leave(world, m);
            }
        }
        let (tribe, text) = (world.sim(boss).tribe, format!("{} began sending people out to steal", person(boss)));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
    world.sim_mut(boss).last_job = month;
    for &id in party {
        world.sim_mut(id).last_job = month;
        world.sim_mut(id).thefts += 1;
        // The sworn may lend a hand, but their company is their warband.
        if crews::of(world, id) != Some(c) && world.crews[c].members.len() < GANG && warbands::of(world, id).is_none() {
            crews::leave(world, id);
            world.sim_mut(id).crew = Some(c as u32);
            world.crews[c].members.push(id);
        }
    }
    let crew = &mut world.crews[c];
    crew.jobs += 1;
    crew.takings += food;
    crew.peak = crew.peak.max(crew.members.len());
    c
}

/// The boss pays their people a share of the food, larger the more generous
/// they are, and puts the rest in their network's store. The well paid forget
/// their complaints, and the badly paid gather more.
fn pay(world: &mut World, boss: SimId, men: &[SimId], food: f32) {
    let generous = world.sim(boss).t(Trait::Generosity) / 100.0;
    let each = food * (0.2 + 0.6 * generous) / men.len().max(1) as f32;
    let mut left = food;
    for &m in men {
        let s = world.sim_mut(m);
        // They eat their fill, and put on what reserves they can.
        let eaten = each.min((s.starvation + 1.0).max(0.0));
        s.starvation -= eaten;
        left -= eaten;
        s.grievance = (0.8 * s.grievance + 0.2 * (0.5 - generous)).max(0.0);
    }
    let keeper = crate::household::anytime(world, boss);
    world.sim_mut(keeper).store += left;
}

/// Whether a thief who was caught says who sent them.
fn gives_away(world: &mut World, caught: SimId, boss: SimId, harsh: f32) -> bool {
    let s = world.sim(caught);
    let loyal = if social::close_kin(s, world.sim(boss)) { 1.0 } else { s.t(Trait::Loyalty) / 100.0 };
    let chance = (0.3 + 0.5 * harsh) * (1.0 - (0.4 + 0.6 * loyal) / (1.0 + s.grievance));
    let named = s.alive && caught != boss && world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64);
    if named {
        world.stats.bosses.named += 1;
        crews::leave(world, caught);
        violence::resent(world, boss, caught, crews::BETRAYED, Cause::Judged);
    }
    named
}

/// A month's orders in the active tribe: thefts, and food asked for.
pub fn orders(world: &mut World, adults: &[SimId], members: &[SimId]) {
    if !world.cfg.bosses {
        return;
    }
    let mut heads: Vec<SimId> = adults.iter().filter_map(|&id| world.sim(id).patron).collect();
    heads.sort_unstable();
    heads.dedup();
    // Who follows whom and who has any food to take, until somebody goes through with something.
    let mut known: Option<(social::Ranks, Vec<SimId>)> = None;
    let look = |world: &World| {
        let stocked = adults.iter().copied().filter(|&v| world.sim(v).alive && hoard(world, v) >= WORTHWHILE);
        (social::Ranks::new(world, adults.iter().copied()), stocked.collect())
    };
    for boss in heads {
        if members.binary_search(&boss).is_err() || !can_order(world, boss) || crate::living::is(world, boss) {
            continue;
        }
        let (ranks, stocked) = known.get_or_insert_with(|| look(world));
        let below = below(world, ranks, boss);
        let men: Vec<SimId> = below.iter().copied().filter(|&m| camp::within_reach(world, boss, m)).collect();
        let gang = gang_of(world, boss);
        if men.len() < following(world) || gang.is_none() && !would_found(world, boss, &men) || world.tribe.outcast.is_none() && !settled::hideout(world, adults, boss) {
            continue;
        }
        // Everyone who keeps food, outside the boss's own network, and doesn't pay.
        let marks: Vec<SimId> = stocked
            .iter()
            .copied()
            .filter(|&v| v != boss && camp::within_reach(world, boss, v))
            .filter(|&v| !below.contains(&v) && !social::close_kin(world.sim(boss), world.sim(v)))
            .filter(|&v| gang.is_none() || (paid_by(world, v) != gang && crews::of(world, v) != gang))
            .collect();
        // The boss runs less of a risk than a thief does.
        let fear = 0.5 * crime::seen_chance(world) * world.tribe.customs[culture::HARSHNESS];
        let chance = will(world, boss, &men) * (1.0 - fear);
        if !marks.is_empty()
            && world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64)
            && let Some(victim) = choose_mark(world, boss, &marks)
        {
            // Robbing someone under another boss's protection takes nerve.
            if world.rng.gen_bool(daring(world, boss, victim) as f64) {
                rob(world, adults, boss, &men, victim);
                known = None;
            }
        }
        if let Some(c) = gang_of(world, boss)
            && demand(world, adults, c, &marks)
        {
            known = None;
        }
    }
    collect(world, adults);
}

pub(crate) fn rob(world: &mut World, adults: &[SimId], boss: SimId, men: &[SimId], victim: SimId) {
    let (party, warned) = send(world, boss, men, victim);
    if party.len() < 2 {
        return;
    }
    world.stats.bosses.jobs += 1;
    if warned {
        world.stats.bosses.warned += 1;
        violence::resent(world, victim, boss, SENT / 2.0, Cause::Robbed);
    }
    let (tribe, from, at) = (world.tribe.id, world.sim(boss).camp, world.sim(victim).camp);
    let (job, food) = crime::rob_on_orders(world, &party, victim, if warned { WARNED } else { 0.0 });
    let c = enlist(world, boss, &party, food);
    world.crews[c].last = Some(Job { month: world.month, from, at, food, caught: false });
    world.stats.bosses.food += food;
    pay(world, boss, &party, food);
    if food >= crews::FAMOUS {
        let text = format!("{} had {} people rob {} of {food:.0} months of food", person(boss), party.len(), person(victim));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
    }
    crime::answer_for_job(world, adults, &job, &party, Some((c, boss)));
}

pub(crate) fn caught(world: &mut World, c: usize, boss: SimId, caught: SimId, victim: SimId, job: &crime::Offence) {
    let tribe = world.tribe.id;
    if let Some(last) = &mut world.crews[c].last {
        last.caught = true;
    }
    let harsh = world.tribe.customs[culture::HARSHNESS];
    if world.sim(boss).alive && gives_away(world, caught, boss, harsh) {
        let text = format!("{}, caught stealing, said {} had sent them", person(caught), person(boss));
        world.chronicle(ChronicleKind::Blood, 1, tribe, text);
        if world.sim(victim).alive {
            violence::resent(world, victim, boss, SENT, Cause::Robbed);
            crime::charge(world, job, boss).then(world, |world, v| world.stats.bosses.convicted += (v == crime::Verdict::Convicted) as u32);
        }
    }
}

/// A gang asks someone for a share of their food every month, and beats them
/// up if they refuse. Returns whether it came to that.
fn demand(world: &mut World, adults: &[SimId], c: usize, marks: &[SimId]) -> bool {
    let boss = world.crews[c].leader;
    if world.crews[c].members.len() < ENFORCERS || !world.sim(boss).alive {
        return false;
    }
    let chance = DEMAND * (1.0 - world.sim(boss).t(Trait::Generosity) / 100.0);
    // Nobody already paying someone else is asked, nor another boss.
    let free: Vec<SimId> =
        marks.iter().copied().filter(|&v| world.sim(v).alive && world.sim(v).protector.is_none() && gang_of(world, v).is_none() && world.tribe.chief != Some(v)).collect();
    if free.is_empty() || !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let Some(victim) = choose_mark(world, boss, &free) else { return false };
    press(world, adults, c, victim)
}

/// A gang asks this person for a share. Returns whether it came to blows.
pub(crate) fn press(world: &mut World, adults: &[SimId], c: usize, victim: SimId) -> bool {
    let boss = world.crews[c].leader;
    world.stats.bosses.demands += 1;
    if world.rng.gen_bool(fear_of(world, adults, boss, victim) as f64) {
        world.stats.bosses.gave_in += 1;
        world.sim_mut(victim).protector = Some(c as u32);
        let text = format!("{} began paying {} to be left alone", person(victim), person(boss));
        world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
        return false;
    }
    if let Some(man) = enforcer(world, c, victim).filter(|&m| m != boss) {
        world.stats.bosses.beaten += 1;
        world.sim_mut(man).last_job = world.month;
        let grudge = Grudge { against: victim, weight: AFFRONT, cause: Cause::Refused(boss), feud: None };
        violence::attack(world, man, victim, grudge, adults, adults, true);
        violence::resent(world, victim, boss, SENT / 2.0, Cause::Beaten);
        return true;
    }
    false
}

/// How likely someone is to give in: the stronger the boss's people are next to
/// those who would stand by the victim, and the less proud the victim is.
pub(crate) fn fear_of(world: &World, adults: &[SimId], boss: SimId, victim: SimId) -> f32 {
    let (own, other) = (might(world, adults, boss), crime::following_strength(world, victim));
    let s = world.sim(victim);
    let cowed = if s.beaten_until > world.month { COWED } else { 0.0 };
    (own / (own + other).max(1.0) * (1.0 - 0.5 * s.t(Trait::Ambition) / 100.0) + cowed).clamp(0.0, 1.0) * guilds::exposed(world, victim)
}

/// Those who pay hand over their share, unless they are free of the boss.
fn collect(world: &mut World, adults: &[SimId]) {
    let mut takings: std::collections::BTreeMap<usize, f32> = Default::default();
    for &v in adults.iter().filter(|&&v| world.sim(v).alive && world.sim(v).protector.is_some()).collect::<Vec<_>>() {
        let boss = paid_by(world, v).filter(|&c| world.crews[c].members.len() >= ENFORCERS).map(|c| (c, world.crews[c].leader));
        let holds = boss.filter(|&(c, b)| {
            let below = social::patrons_of(world, v).any(|p| p == b);
            world.sim(b).alive && world.tribe.members.contains(&b) && camp::within_reach(world, v, b) && !below && crews::of(world, v) != Some(c)
        });
        let Some((c, boss)) = holds else {
            world.sim_mut(v).protector = None;
            continue;
        };
        if world.rng.gen_bool(THINK_AGAIN) && !world.rng.gen_bool(fear_of(world, adults, boss, v) as f64) {
            world.sim_mut(v).protector = None;
            continue;
        }
        let share = DUES * (1.5 - world.sim(boss).t(Trait::Generosity) / 100.0);
        let s = world.sim_mut(v);
        let from = if s.grain > s.store { &mut s.grain } else { &mut s.store };
        let paid = *from * share;
        *from -= paid;
        *takings.entry(c).or_default() += paid;
        world.stats.bosses.paying += 1;
        world.stats.bosses.dues += paid;
        if world.rng.gen_bool(INSULT) {
            violence::resent(world, v, boss, INSULTED, Cause::Robbed);
        }
    }
    for (c, food) in takings {
        world.crews[c].dues += food;
        let boss = world.crews[c].leader;
        let men: Vec<SimId> = world.crews[c].members.iter().copied().filter(|&m| m != boss && world.sim(m).alive && world.tribe.members.contains(&m)).collect();
        // It takes people at their back to be paid, so they stay together.
        for &m in men.iter().chain([&boss]) {
            world.sim_mut(m).last_job = world.month;
        }
        pay(world, boss, &men, food);
    }
}

/// Orders to rob the camps of other tribes, after every tribe has had its month.
pub fn month(world: &mut World) {
    if !world.cfg.bosses {
        return;
    }
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() {
            continue;
        }
        let adults = grown(world, &world.tribes[t].members);
        let mut heads: Vec<SimId> = adults.iter().filter_map(|&id| world.sim(id).patron).collect();
        heads.sort_unstable();
        heads.dedup();
        let mut ranks: Option<social::Ranks> = None;
        for boss in heads {
            if world.sim(boss).camp == camp::NO_CAMP || !can_order(world, boss) || !adults.contains(&boss) || crate::living::is(world, boss) {
                continue;
            }
            let ranks_now = ranks.get_or_insert_with(|| social::Ranks::new(world, adults.iter().copied()));
            let men: Vec<SimId> = below(world, ranks_now, boss).into_iter().filter(|&m| camp::within_reach(world, boss, m)).collect();
            if men.len() < following(world) || gang_of(world, boss).is_none() && !would_found(world, boss, &men) || !settled::hideout(world, &adults, boss) {
                continue;
            }
            let chance = ABROAD * will(world, boss, &men);
            if !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                continue;
            }
            rob_abroad(world, t, boss, &men);
            ranks = None;
        }
    }
}

fn rob_abroad(world: &mut World, t: usize, boss: SimId, men: &[SimId]) {
    let (us, at) = (world.tribes[t].id, world.sim(boss).camp);
    let mut marks: Vec<SimId> = Vec::new();
    for o in (0..world.tribes.len()).filter(|&o| o != t && world.tribes[o].outcast.is_none()) {
        // Friends of the tribe are left alone, the better the friends.
        let friends = world.relation(us, world.tribes[o].id).clamp(0.0, 1.0);
        if world.rng.gen_bool(friends as f64) {
            continue;
        }
        let near = |v: SimId| world.sim(v).camp != camp::NO_CAMP && camp::distance(world, at, world.sim(v).camp) <= crews::PROWL_REACH;
        let kin = |v: SimId| social::close_kin(world.sim(boss), world.sim(v));
        marks.extend(grown(world, &world.tribes[o].members).into_iter().filter(|&v| hoard(world, v) >= WORTHWHILE && near(v) && !kin(v)));
    }
    let Some(victim) = choose_mark(world, boss, &marks) else { return };
    let (party, warned) = send(world, boss, men, victim);
    let Some(o) = world.tribes.iter().position(|x| x.members.contains(&victim)) else { return };
    if party.len() < 2 {
        return;
    }
    let them = world.tribes[o].id;
    let there = world.sim(victim).camp;
    let job = Job { month: world.month, from: at, at: there, food: 0.0, caught: false };
    world.stats.bosses.abroad += 1;
    world.stats.bosses.warned += warned as u32;
    match crews::break_in(world, us, o, &party, victim, if warned { WARNED } else { 0.0 }) {
        Ok(food) => {
            let c = enlist(world, boss, &party, food);
            world.crews[c].last = Some(Job { food, ..job });
            world.stats.bosses.food += food;
            pay(world, boss, &party, food);
            if food >= crews::FAMOUS {
                let text = format!("{} of the {} had {} people rob {} of {food:.0} months of food", person(boss), people(us), party.len(), person(victim));
                world.chronicle(ChronicleKind::Blood, 1, them, text);
            }
        }
        Err(caught) => {
            let c = enlist(world, boss, &party, 0.0);
            world.crews[c].last = Some(Job { caught: true, ..job });
            world.stats.bosses.caught_abroad += 1;
            let harsh = world.tribes[o].customs[culture::HARSHNESS];
            if gives_away(world, caught, boss, harsh) {
                world.shift_relation(us, them, -SENT_ABROAD);
                violence::resent(world, victim, boss, SENT, Cause::Robbed);
                let text = format!("{}, caught stealing from the {}, said {} had sent them", person(caught), people(them), person(boss));
                world.chronicle(ChronicleKind::Blood, 1, us, text);
            }
        }
    }
}

/// Who takes over a gang: whoever most of it answers to by now, or else the boldest.
pub fn heir(world: &World, members: &[SimId]) -> Option<SimId> {
    let backing = |id: SimId| members.iter().filter(|&&m| m != id && social::patrons_of(world, m).any(|p| p == id)).count();
    let bold = |id: SimId| world.sim(id).t(Trait::Ambition) + 20.0 * social::renown(world.sim(id));
    members.iter().copied().max_by(|&a, &b| backing(a).cmp(&backing(b)).then(bold(a).total_cmp(&bold(b))).then(b.cmp(&a)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::urban::Tier;
    use crate::world::Config;

    /// A tribe of `n` unrelated adults in one camp. The first is a grasping
    /// boss, the next four are their loyal followers, the last keeps food.
    pub(crate) fn world(n: u32, seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.starvation, s.patron, s.store) = (ages::ADULT + 100, None, 0, 0.0, None, 0.0);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        w.activate(0);
        w.tribe.chief = None;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        for &x in &m[1..5] {
            w.sim_mut(x).patron = Some(m[0]);
            w.sim_mut(x).traits.set(Trait::Loyalty, 100.0);
        }
        w.sim_mut(m[n as usize - 1]).store = 20.0;
        (w, m)
    }

    #[test]
    fn whoever_is_played_does_not_threaten_a_debtor_or_a_judge() {
        let (mut w, m) = world(8, 1);
        let c = enlist(&mut w, m[0], &m[1..5], 0.0);
        let man = enforcer(&w, c, m[6]).unwrap();
        crate::living::play_here(&mut w, man);
        assert_ne!(enforcer(&w, c, m[6]), Some(man));
        crate::living::play_here(&mut w, m[0]);
        assert_eq!(lean(&mut w, m[6], m[1]), 1.0);
    }

    #[test]
    fn whoever_is_played_neither_gathers_a_gang_nor_joins_one() {
        let (mut w, m) = world(10, 1);
        let men = could_lead(&w, &m, m[0]);
        crate::living::play_here(&mut w, men[0]);
        assert!(!could_lead(&w, &m, m[0]).contains(&men[0]));
        crate::living::play_here(&mut w, m[0]);
        assert!(could_lead(&w, &m, m[0]).is_empty());
    }

    #[test]
    fn what_is_robbed_abroad_goes_to_whoever_feeds_the_boss() {
        let (mut w, m) = world(8, 1);
        w.sim_mut(m[0]).patron = Some(m[6]);
        // As it is once every tribe has had its month.
        w.activate(0);
        pay(&mut w, m[0], &m[1..5], 20.0);
        assert!(w.sim(m[6]).store > 10.0 && w.sim(m[0]).store == 0.0);
    }

    #[test]
    fn a_grasping_boss_sends_people_to_rob_outsiders_and_keeps_most_of_it() {
        let mut robbed = 0;
        for seed in 0..60 {
            let (mut w, m) = world(8, seed);
            let men = m[1..5].to_vec();
            rob(&mut w, &m, m[0], &men, m[7]);
            if w.stats.bosses.jobs == 0 {
                continue;
            }
            robbed += 1;
            let c = gang_of(&w, m[0]).expect("a gang");
            assert!(w.crews[c].run && w.crews[c].takings >= 4.0);
            assert_eq!(w.sim(m[0]).thefts, 0, "the boss stays at home");
            assert!(w.stats.bosses.food > 0.0);
        }
        assert!(robbed > 20, "{robbed} of 60");
    }

    #[test]
    fn a_gang_needs_a_busy_place_with_stores_and_more_than_two_behind_it() {
        let gathers = |tier: Tier, stocked: usize, followers: usize| {
            let (mut w, m) = world(8, 1);
            w.cfg.settled_trades = true;
            (w.land.tier[0], w.land.road[0]) = (tier, 1.0);
            for &x in &m[8 - stocked..] {
                w.sim_mut(x).grain = 20.0;
            }
            for &x in &m[1 + followers..5] {
                w.sim_mut(x).patron = None;
            }
            !could_lead(&w, &m, m[0]).is_empty()
        };
        assert!(gathers(Tier::Village, 3, 4));
        assert!(!gathers(Tier::Camp, 3, 4), "nowhere to hide");
        assert!(!gathers(Tier::Village, 1, 4), "little worth taking");
        assert!(!gathers(Tier::Village, 3, 2), "a pair and their chief");
    }

    #[test]
    fn only_the_grasping_or_driven_start_gangs_and_no_sitting_chief() {
        let (mut w, m) = world(8, 1);
        let men = m[1..5].to_vec();
        assert!(would_found(&w, m[0], &men), "greed");
        // The same person in office is not the kind, in the active tribe or out of it.
        w.tribe.chief = Some(m[0]);
        assert!(!would_found(&w, m[0], &men));
        w.activate(0);
        assert!(!would_found(&w, m[0], &men));
        w.activate(0);
        w.tribe.chief = None;
        w.sim_mut(m[0]).role = Some(specialists::Role::Scribe);
        assert!(!would_found(&w, m[0], &men));
        w.sim_mut(m[0]).role = None;
        // Someone ordinary needs a reason.
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 50.0);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 50.0);
        assert!(!would_found(&w, m[0], &men));
        w.sim_mut(m[0]).thefts = 1;
        assert!(would_found(&w, m[0], &men), "a thief already");
        w.sim_mut(m[0]).thefts = 0;
        for &x in &men {
            w.sim_mut(x).starvation = FAMISHED;
        }
        assert!(would_found(&w, m[0], &men), "hungry people");
        for &x in &men {
            w.sim_mut(x).starvation = 0.0;
        }
        violence::resent(&mut w, m[0], m[7], 0.6, Cause::Robbed);
        assert!(would_found(&w, m[0], &men), "a grudge");
    }

    #[test]
    fn an_ordinary_chief_starts_no_gang_but_a_boss_who_becomes_chief_keeps_theirs() {
        let months = |ordinary: bool, gang: bool| {
            let (mut w, m) = world(8, 3);
            if ordinary {
                w.sim_mut(m[0]).traits.set(Trait::Ambition, 50.0);
                w.sim_mut(m[0]).traits.set(Trait::Generosity, 50.0);
            }
            if gang {
                enlist(&mut w, m[0], &m[1..5], 0.0);
            }
            w.tribe.chief = Some(m[0]);
            for _ in 0..200 {
                w.sim_mut(m[7]).store = 20.0;
                // They bear no grudges and never go hungry.
                for &x in &m {
                    w.sim_mut(x).grudges.clear();
                    w.sim_mut(x).starvation = 0.0;
                }
                orders(&mut w, &m, &m);
            }
            (gang_of(&w, m[0]).is_some(), w.stats.bosses.jobs)
        };
        assert_eq!(months(true, false), (false, 0));
        assert_eq!(months(false, false), (false, 0), "nor does a greedy one");
        let (kept, jobs) = months(false, true);
        assert!(kept && jobs > 0, "{jobs} jobs");
    }

    #[test]
    fn the_generous_share_and_the_stingy_make_enemies() {
        let (mut w, m) = world(8, 1);
        for (generous, kept, sore) in [(0.0, 8.0, true), (100.0, 6.0, false)] {
            w.sim_mut(m[0]).traits.set(Trait::Generosity, generous);
            w.sim_mut(m[0]).store = 0.0;
            for &x in &m[1..3] {
                (w.sim_mut(x).starvation, w.sim_mut(x).grievance) = (0.0, 0.0);
            }
            pay(&mut w, m[0], &m[1..3], if generous > 0.0 { 8.0 } else { 10.0 });
            assert_eq!(w.sim(m[0]).store, kept);
            assert_eq!(w.sim(m[1]).starvation, -1.0);
            assert_eq!(w.sim(m[1]).grievance > 0.0, sore);
        }
    }

    #[test]
    fn whoever_is_afraid_pays_and_is_left_alone() {
        let (mut gave_in, mut beaten) = (0, 0);
        for seed in 0..80 {
            let (mut w, m) = world(8, seed);
            let c = enlist(&mut w, m[0], &m[1..5], 0.0);
            demand(&mut w, &m, c, &[m[7]]);
            beaten += w.stats.bosses.beaten;
            if w.sim(m[7]).protector != Some(c as u32) {
                continue;
            }
            gave_in += 1;
            assert_eq!(daring(&w, m[1], m[7]), 0.0, "the gang keeps its word");
            assert_eq!(daring(&w, m[6], m[7]), DARE, "others think twice");
            assert_eq!(daring(&w, m[7], m[6]), 1.0);
            avenge(&mut w, m[7], m[6]);
            assert!(m[1..5].iter().any(|&x| w.sim(x).grudges.iter().any(|g| g.against == m[6])));
            w.month += 5;
            let before = w.sim(m[7]).store;
            collect(&mut w, &m);
            if w.sim(m[7]).protector.is_some() {
                assert!(w.sim(m[7]).store < before && w.crews[c].dues > 0.0);
                assert_eq!(w.sim(m[1]).last_job, w.month, "a living keeps them together");
            }
            // Without a gang there is nobody to fear.
            w.crews[c].ended = Some(w.month);
            collect(&mut w, &m);
            assert_eq!(w.sim(m[7]).protector, None);
        }
        assert!(gave_in > 5 && beaten > 2, "{gave_in} gave in, {beaten} beaten");
    }

    #[test]
    fn a_boss_leans_on_judges_and_a_follower_takes_over() {
        let (mut w, m) = world(8, 1);
        let c = enlist(&mut w, m[0], &m[1..5], 0.0);
        assert!((lean(&mut w, m[6], m[1]) - (1.0 - LEAN)).abs() < 1e-6, "a weak judge");
        assert_eq!(lean(&mut w, m[6], m[7]), 1.0, "an outsider has nobody");
        w.sim_mut(m[2]).patron = Some(m[1]);
        assert_eq!(heir(&w, &w.crews[c].members[1..]), Some(m[1]), "whom others answer to");
        assert!(!followers(&w, &m, m[1]).contains(&m[0]));
    }

    #[test]
    fn the_faithless_say_who_sent_them() {
        let told = |loyalty: f32, sore: f32| {
            let mut n = 0;
            for seed in 0..60 {
                let (mut w, m) = world(8, seed);
                enlist(&mut w, m[0], &m[1..5], 0.0);
                w.sim_mut(m[1]).traits.set(Trait::Loyalty, loyalty);
                w.sim_mut(m[1]).grievance = sore;
                n += gives_away(&mut w, m[1], m[0], 1.0) as u32;
            }
            n
        };
        assert_eq!(told(100.0, 0.0), 0);
        assert!(told(0.0, 0.0) > 15 && told(100.0, 1.0) > 10);
    }
}
