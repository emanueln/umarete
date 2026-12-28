//! Warbands: fighters who swear themselves to a captain.
//!
//! Patrons win followers with food and bosses with fear. A captain wins them
//! by being good at fighting: strong, practised, well armed, and known for it.
//! Someone in a warband may eat at anyone's table, but fights beside their
//! comrades. They drill together, hold together in battle, go raiding on their
//! own account, and share out what they take.
//!
//! None of that makes a captain chief. But a captain has armed people at their
//! back, and in every quarrel over the seat those people turn up: when it falls
//! empty, when the tribe settles who follows a dead chief, and when the captain
//! decides that whoever sits in it should not.

use crate::nomads;
use crate::camp;
use crate::combat;
use crate::crews;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::herds;
use crate::intertribal;
use crate::maths::pick;
use crate::nobility;
use crate::sim::{Sim, SimId, ages};
use crate::skills::FIGHTING;
use crate::social::{self, Factions};
use crate::specialists;
use crate::tech::Artifact;
use crate::tongue;
use crate::ventures;
use crate::world::{ChronicleKind, World, people, person};
use crate::hosts;
use rand::Rng;
use std::collections::HashMap;

/// Most people in a warband, its captain included.
pub const MAX_BAND: usize = 12;
/// How many it takes, the captain included, to fight as one, to go raiding, and
/// to be reckoned with at home.
pub const WAR_PARTY: usize = 3;
/// Warbands in a tribe at most: one, another for each so many adults, and no more than this.
const ADULTS_EACH: usize = 25;
const MOST_BANDS: usize = 4;
/// Fighters at one table that make a warband of their own.
const GUARD: usize = 2;
/// Share of a tribe's adults who would swear themselves to anyone.
const MOST_SWORN: f32 = 0.3;

/// Share of renown kept each month.
const GLORY_KEPT: f32 = 0.995;
/// What each point of glory adds to prowess, and the most that counts.
const GLORY_PROWESS: f32 = 0.04;
const GLORY_CAP: f32 = 25.0;
/// Glory at which someone is half as renowned as can be.
const GLORY_HALF: f32 = 10.0;
/// Glory for winning a battle, for having led it, for coming home beaten, and for winning a duel.
const WON: f32 = 2.0;
const LED: f32 = 3.0;
const SURVIVED: f32 = 0.5;
const DUEL: f32 = 1.0;
/// Share of what is left to learn about fighting that a battle teaches, won and lost.
const LEARNT_WINNING: f32 = 0.05;
const LEARNT_LOSING: f32 = 0.03;

/// How well a new warband holds together, what a month of drill or battle adds,
/// and what an idle or hungry one takes.
const COHESION_AT_FIRST: f32 = 0.3;
const DRILLED: f32 = 0.025;
const IDLE: f32 = 0.015;
/// The same for each battle won and lost, and for sharing out spoils.
const VICTORY: f32 = 0.12;
const DEFEAT: f32 = 0.08;
const RINGS: f32 = 0.05;
/// Below this a warband is falling apart, and the monthly chance each of its people leaves it.
const FALLING_APART: f32 = 0.15;
const DRIFT_OFF: f64 = 0.1;

/// How much stronger comrades are together at full cohesion, the cohesion from
/// which they also cover each other, and the share of their losses that leaves.
const FORMATION: f32 = 0.35;
const CLOSE_ORDER: f32 = 0.5;
const COVERED: f64 = 0.85;

/// How much readier the sworn are to train in their free time, and how much
/// faster they learn it together.
pub const DRILL_DRIVE: f32 = 0.35;
pub const DRILL_GAIN: f32 = 1.25;

/// Monthly chance that someone with everything it takes gathers a warband.
const FOUND: f32 = 0.05;
/// Prowess next to the tribe's average that it takes, and one of: ambition,
/// skill at fighting, or glory.
const STANDS_OUT: f32 = 1.15;
const AMBITIOUS: f32 = 40.0;
const PRACTISED: f32 = 0.25;
const RENOWNED: f32 = 3.0;
/// People asked to found a warband and to join one each month, and how likely
/// a middling one is to say yes.
const ASKED_AT_FIRST: usize = 6;
const ASKED: usize = 3;
const SWEAR_AT_FIRST: f32 = 0.35;
const SWEAR: f32 = 0.05;

/// Monthly chance that someone fit to take over a failing captain's warband tries.
const DUEL_FOR_IT: f64 = 0.1;
/// How much better a fighter, and how ambitious, they must be.
const OUTMATCHED: f32 = 1.2;
const PROUD: f32 = 55.0;
/// Share of their prime a captain has left when people start to doubt them, and
/// the ambition below which they always did.
const FRAIL: f32 = 0.75;
const TIMID: f32 = 30.0;

/// Chance that one of the sworn answers their captain, and what cohesion adds.
const ANSWER: f32 = 0.5;
const ANSWER_TOGETHER: f32 = 0.45;

/// Rank within reach of a captain, and what a big and famous warband adds.
const RANK: f32 = 0.35;
const RANK_FAMOUS: f32 = 0.2;

/// Monthly chance that a driven captain with good odds raids one neighbour,
/// and the odds at which they hold nothing back.
const RAID: f32 = 0.006;
const GOOD_ODDS: f32 = 1.5;
/// Raid drive added when no man in the warband has a wife.
const BACHELORS: f32 = 0.5;
/// Chance that others go along on a raid, and what a fierce custom and youth add.
const VOLUNTEER: f32 = 0.05;
const VOLUNTEER_FIERCE: f32 = 0.15;
/// Share of the food taken that a captain hands out.
const WARRIORS_SHARE: f32 = 0.5;

/// Monthly chance that a driven captain, evenly matched, goes for the chief's seat.
const COUP: f64 = 0.004;
/// How much readier they are when the chief leads no warband, when the tribe
/// pays tribute, and when their side is the stronger.
const CIVILIAN_CHIEF: f64 = 2.0;
const HUMILIATED: f64 = 1.5;
const STRONGER: f64 = 1.5;

/// Fighters sworn to a captain.
#[derive(Clone, Debug)]
pub struct Warband {
    pub captain: SimId,
    /// The captain among them.
    pub members: Vec<SimId>,
    pub founded: u32,
    pub ended: Option<u32>,
    pub peak: u16,
    /// Captains it has had.
    pub captains: u16,
    /// How well they hold together, 0 to 1.
    pub cohesion: f32,
    pub raids: u16,
    pub battles_won: u16,
    /// Food they have carried off.
    pub spoils: f32,
    /// Times one of them trained or fought since they were last looked at.
    pub drilled: u16,
}

/// What came of warbands, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub formed: u32,
    pub peak_size: u32,
    /// Warbands that outlived a captain, or got rid of one, and fights over who leads one.
    pub captain_successions: u32,
    pub internal_duels: u32,
    /// Raids led by a captain with their people, and food taken by warbands.
    pub warband_raids: u32,
    pub warband_spoils: f32,
    /// Times a captain became chief, and of those, by beating the one before.
    pub warband_chiefs: u32,
    pub warband_coups: u32,
    /// Months tribes spent under a chief who leads a warband, and under any.
    pub warchief_months: u32,
    pub chief_months: u32,
}

/// The warband someone is sworn to.
pub fn of(world: &World, id: SimId) -> Option<usize> {
    let b = world.sim(id).warband.filter(|_| world.cfg.warbands)? as usize;
    world.warbands[b].ended.is_none().then_some(b)
}

/// The warband someone is captain of.
pub fn led_by(world: &World, id: SimId) -> Option<usize> {
    of(world, id).filter(|&b| world.warbands[b].captain == id)
}

/// Whether two people are sworn to the same warband.
pub fn comrades(world: &World, a: SimId, b: SimId) -> bool {
    a != b && of(world, a).is_some_and(|x| of(world, b) == Some(x))
}

/// Whether someone belongs to a gang that a boss sends out.
pub(crate) fn in_gang(world: &World, id: SimId) -> bool {
    crews::of(world, id).is_some_and(|c| world.crews[c].run && world.crews[c].ended.is_none())
}

/// Whether someone could be sworn to a warband at all.
fn free_to_swear(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && !specialists::is_priest(s) && !in_gang(world, id)
}

/// Whether someone sworn could fight today.
pub(crate) fn fit(world: &World, id: SimId) -> bool {
    free_to_swear(world, id) && !world.sim(id).sits_out
}

/// Those of a warband who can fight today and live where their captain does,
/// the captain included. (Everyone's tribe is as of the start of the month.)
pub fn warriors(world: &World, b: usize) -> Vec<SimId> {
    warriors_of(world, b).collect()
}

/// The same, one by one.
pub fn warriors_of(world: &World, b: usize) -> impl Iterator<Item = SimId> + '_ {
    let band = &world.warbands[b];
    let home = world.sim(band.captain).tribe;
    band.members.iter().copied().filter(move |&m| world.sim(m).tribe == home && fit(world, m))
}

/// The warband someone leads, if it is enough of one to be reckoned with.
pub fn war_party(world: &World, captain: SimId) -> Option<usize> {
    led_by(world, captain).filter(|&b| warriors_of(world, b).count() >= WAR_PARTY)
}

/// Fighting ability as others see it: strength, skill and gear, and fame.
pub fn prowess(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    s.combat_power(world) * (1.0 + GLORY_PROWESS * s.glory.min(GLORY_CAP))
}

/// Glory as a 0..1 renown score.
pub fn renown(s: &Sim) -> f32 {
    s.glory / (s.glory + GLORY_HALF)
}

/// How much stronger someone fights for having comrades at their side. `side`
/// is everyone they fight beside, and `leader` whoever leads them if not in it.
pub fn formation_among(world: &World, id: SimId, side: &[SimId], leader: Option<SimId>) -> f32 {
    let Some(b) = of(world, id) else { return 1.0 };
    let beside = side.iter().copied().chain(leader.filter(|l| !side.contains(l))).filter(|&m| comrades(world, id, m)).count();
    if beside + 1 >= WAR_PARTY { 1.0 + FORMATION * world.warbands[b].cohesion } else { 1.0 }
}

pub fn formation_bonus(world: &World, id: SimId, side: &[SimId]) -> f32 {
    formation_among(world, id, side, None)
}

/// The same as anyone would reckon it beforehand, if their whole warband came.
pub fn expected_bonus(world: &World, s: &Sim) -> f32 {
    let Some(b) = of(world, s.id).filter(|_| fit(world, s.id)) else { return 1.0 };
    let band = &world.warbands[b];
    let beside = band.members.iter().filter(|&&m| m != s.id && fit(world, m) && world.sim(m).tribe == s.tribe).count();
    if beside + 1 >= WAR_PARTY { 1.0 + FORMATION * band.cohesion } else { 1.0 }
}

/// Share of the usual risk of dying in battle left to someone whose comrades cover them.
pub fn cover(world: &World, id: SimId, side: &[SimId]) -> f64 {
    let close = of(world, id).is_some_and(|b| world.warbands[b].cohesion >= CLOSE_ORDER);
    if close && formation_bonus(world, id, side) > 1.0 { COVERED } else { 1.0 }
}

/// What a battle leaves with those who came through it: experience and glory,
/// and for warbands, a closer bond or a looser one. The attackers' leader comes
/// first among them.
pub fn after_battle(world: &mut World, attackers: &[SimId], defenders: &[SimId], attackers_won: bool) {
    if !world.cfg.warbands {
        return;
    }
    for (side, won) in [(attackers, attackers_won), (defenders, !attackers_won)] {
        let mut bands: Vec<usize> = Vec::new();
        for &id in side {
            if !world.sim(id).alive {
                continue;
            }
            let led = won && (led_by(world, id).is_some() || attackers_won && attackers.first() == Some(&id));
            bands.extend(of(world, id));
            let s = world.sim_mut(id);
            s.battles = s.battles.saturating_add(1);
            let learnt = if won { LEARNT_WINNING } else { LEARNT_LOSING };
            s.skills[FIGHTING] = (s.skills[FIGHTING] + learnt * (1.0 - s.skills[FIGHTING])).min(1.0);
            s.glory += if led { LED } else if won { WON } else { SURVIVED };
        }
        bands.sort_unstable();
        for together in bands.chunk_by(|a, b| a == b).filter(|c| c.len() >= 2) {
            let band = &mut world.warbands[together[0]];
            band.cohesion = (band.cohesion + if won { VICTORY } else { -DEFEAT }).clamp(0.0, 1.0);
            band.battles_won += won as u16;
            band.drilled = band.drilled.saturating_add(together.len() as u16);
        }
    }
}

/// Someone won a fight over who leads.
pub fn won_duel(world: &mut World, id: SimId) {
    if world.cfg.warbands && world.sim(id).alive {
        world.sim_mut(id).glory += DUEL;
    }
}

/// Someone leaves their warband. Whether it goes on without them is settled in `upkeep`.
pub fn leave(world: &mut World, id: SimId) {
    if let Some(b) = world.sim_mut(id).warband.take() {
        world.warbands[b as usize].members.retain(|&m| m != id);
    }
}

/// A warband is no more.
fn disband(world: &mut World, b: usize) {
    for m in std::mem::take(&mut world.warbands[b].members) {
        world.sim_mut(m).warband = None;
    }
    world.warbands[b].ended = Some(world.month);
}

/// The warbands of a conquered people are broken up.
pub fn conquered(world: &mut World, members: &[SimId]) {
    for &id in members {
        if let Some(b) = led_by(world, id) {
            disband(world, b);
        }
        leave(world, id);
    }
}

/// Once a month, with every tribe in its place: warbands lose their dead, those
/// carried off or gone elsewhere, and find a new captain if they must. When a
/// tribe breaks up, those who went with the captain stay with them.
pub fn upkeep(world: &mut World) {
    if !world.cfg.warbands {
        return;
    }
    let mut home: HashMap<SimId, u32> = Default::default();
    for band in world.warbands.iter().filter(|b| b.ended.is_none()) {
        home.extend(band.members.iter().map(|&m| (m, u32::MAX)));
    }
    if home.is_empty() {
        return;
    }
    for t in world.tribes.iter().filter(|t| t.outcast.is_none()) {
        for m in &t.members {
            if let Some(h) = home.get_mut(m) {
                *h = t.id;
            }
        }
    }
    for b in 0..world.warbands.len() {
        if world.warbands[b].ended.is_some() {
            continue;
        }
        let old = world.warbands[b].captain;
        // Where each of them is now, for those who still count.
        let place = |id: SimId| home.get(&id).copied().filter(|&h| h != u32::MAX && free_to_swear(world, id));
        let left: Vec<(SimId, u32)> = world.warbands[b].members.iter().filter_map(|&m| place(m).map(|h| (m, h))).collect();
        let captain = left.iter().copied().find(|x| x.0 == old);
        // Without a captain, the warband is where most of them are.
        let many = |h: u32| left.iter().filter(|x| x.1 == h).count();
        let at = captain.map(|x| x.1).or_else(|| left.iter().map(|x| x.1).reduce(|x, y| if many(y) > many(x) { y } else { x }));
        let stay: Vec<SimId> = left.iter().filter(|x| Some(x.1) == at).map(|x| x.0).collect();
        for m in world.warbands[b].members.clone() {
            if !stay.contains(&m) {
                world.sim_mut(m).warband = None;
            }
        }
        world.warbands[b].members = stay;
        if world.warbands[b].members.len() < 2 {
            disband(world, b);
        } else if captain.is_none() {
            let best = |x: SimId, y: SimId| if prowess(world, y) > prowess(world, x) { y } else { x };
            let next = world.warbands[b].members.iter().copied().reduce(best).expect("two or more");
            follow(world, b, next);
            if world.warbands[b].peak >= WAR_PARTY as u16 {
                let tribe = at.expect("they are somewhere");
                let text = format!("{} took over the warband of {}", person(next), person(old));
                world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
            }
        }
    }
}

/// A warband has a new captain.
fn follow(world: &mut World, b: usize, captain: SimId) {
    world.warbands[b].captain = captain;
    world.warbands[b].captains += 1;
    world.stats.warbands.captain_successions += 1;
}

/// A month in the warbands of the active tribe: drill, quarrels, recruits, and new ones.
pub fn month(world: &mut World) {
    if !world.cfg.warbands {
        return;
    }
    for id in world.tribe.members.clone() {
        world.sim_mut(id).glory *= GLORY_KEPT;
    }
    if let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) {
        world.stats.warbands.chief_months += 1;
        world.stats.warbands.warchief_months += led_by(world, chief).is_some() as u32;
    }
    if world.tribe.outcast.is_some() {
        return;
    }
    let adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    if adults.is_empty() {
        return;
    }
    for &id in &adults {
        if let Some(employer) = world.sim(id).retainer_of {
            join_employer(world, employer, id);
        }
    }
    let usual = adults.iter().map(|&id| prowess(world, id)).sum::<f32>() / adults.len() as f32;
    for b in here(world, &adults) {
        drill(world, b);
        drift_off(world, b);
        contend(world, b);
        recruit(world, &adults, b, usual);
        let n = world.warbands[b].members.len();
        world.warbands[b].peak = world.warbands[b].peak.max(n as u16);
        world.stats.warbands.peak_size = world.stats.warbands.peak_size.max(n as u32);
    }
    found(world, &adults, usual);
}

/// The warbands whose captains are among `adults`.
fn here(world: &World, adults: &[SimId]) -> Vec<usize> {
    adults.iter().filter_map(|&id| led_by(world, id)).collect()
}

/// Those who train or fight together grow closer; the idle and the hungry apart.
fn drill(world: &mut World, b: usize) {
    let band = &world.warbands[b];
    let hunger = band.members.iter().map(|&m| world.sim(m).starvation).sum::<f32>() / band.members.len().max(1) as f32;
    let band = &mut world.warbands[b];
    let step = if band.drilled >= 2 && hunger <= 0.0 { DRILLED } else { -IDLE };
    band.cohesion = (band.cohesion + step).clamp(0.0, 1.0);
    band.drilled = 0;
}

fn drift_off(world: &mut World, b: usize) {
    if world.warbands[b].cohesion >= FALLING_APART {
        return;
    }
    for m in world.warbands[b].members.clone() {
        if m != world.warbands[b].captain && !crate::living::is(world, m) && world.warband_rng.gen_bool(DRIFT_OFF) {
            leave(world, m);
        }
    }
}

/// Someone who is clearly the better fighter may challenge a captain who is
/// past it, or whose people are falling apart, for command.
fn contend(world: &mut World, b: usize) {
    let captain = world.warbands[b].captain;
    let c = world.sim(captain);
    let doubted = world.warbands[b].cohesion < FALLING_APART || c.condition() < FRAIL || c.t(Trait::Ambition) < TIMID;
    if !doubted || !fit(world, captain) {
        return;
    }
    let least = OUTMATCHED * prowess(world, captain);
    let here = |m: SimId| world.tribe.members.contains(&m);
    let could = |&m: &SimId| m != captain && !crate::living::is(world, m) && fit(world, m) && here(m) && prowess(world, m) > least && world.sim(m).t(Trait::Ambition) >= PROUD;
    let rival = world.warbands[b].members.iter().copied().filter(could).reduce(|x, y| if prowess(world, y) > prowess(world, x) { y } else { x });
    let Some(rival) = rival.filter(|_| world.warband_rng.gen_bool(DUEL_FOR_IT)) else { return };
    world.stats.warbands.internal_duels += 1;
    let held = combat::duel(&world.sims[captain as usize], &world.sims[rival as usize], &mut world.warband_rng);
    let (winner, loser) = if held { (captain, rival) } else { (rival, captain) };
    won_duel(world, winner);
    if !held {
        follow(world, b, rival);
    }
    // The proud don't stay to serve under whoever beat them.
    let pride = world.sim(loser).t(Trait::Ambition) as f64 / 100.0;
    if world.warbands[b].members.len() > 2 && !crate::living::is(world, loser) && world.warband_rng.gen_bool(pride.clamp(0.0, 1.0)) {
        leave(world, loser);
    }
    if world.warbands[b].peak >= 4 {
        let (x, y) = (person(rival), person(captain));
        let text = if held { format!("{x} fought {y} for command of the warband and lost") } else { format!("{x} beat {y} and took command of the warband") };
        world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
    }
}

/// How drawn someone is to a captain, about 1 for middling people: by how well
/// the captain fights and what is told of them, how close their people are, and
/// how much the tribe thinks of war; the more so the better, the younger and
/// the less settled they are themselves.
fn drawn(world: &World, id: SimId, captain: SimId, cohesion: f32, usual: f32) -> f32 {
    let (s, c) = (world.sim(id), world.sim(captain));
    if s.grudges.iter().any(|g| g.against == captain) {
        return 0.0;
    }
    let fame = (prowess(world, captain) / usual.max(1.0)).clamp(0.5, 2.0) * (1.0 + renown(c));
    let promise = (0.5 + 0.5 * s.combat_power(world) / usual.max(1.0)).min(1.5) * culture::fights(s, world.tribe.customs[culture::DIVISION]);
    let unsettled = if s.age > ages::PEAK_END { 0.4 } else if s.partner.is_none() && s.children.is_empty() { 1.6 } else { 1.0 };
    let near = if camp::same(world, id, captain) { 1.0 } else { 0.25 };
    let tie = if specialists::is_fighter(s) && s.retainer_of == Some(captain) {
        4.0
    } else if s.patron == Some(captain) || social::close_kin(s, c) {
        2.0
    } else {
        1.0
    };
    let speech = tongue::drawn(world, s, c);
    speech * fame * (0.5 + cohesion) * (0.5 + world.tribe.customs[culture::FEROCITY]) * promise * unsettled * near * tie
}

/// Of those not yet sworn to anyone, the few most drawn to a captain, and how much.
fn likeliest(world: &World, adults: &[SimId], captain: SimId, cohesion: f32, usual: f32, n: usize) -> Vec<(SimId, f32)> {
    let chief = world.tribe.chief;
    let mut able: Vec<(SimId, f32)> = adults
        .iter()
        .copied()
        // A chief swears to nobody.
        .filter(|&id| id != captain && Some(id) != chief && of(world, id).is_none() && fit(world, id) && !crate::living::is(world, id))
        .map(|id| (id, drawn(world, id, captain, cohesion, usual)))
        .filter(|x| x.1 > 0.0)
        .collect();
    able.sort_by(|x, y| y.1.total_cmp(&x.1));
    able.truncate(n);
    able
}

fn max_band(world: &World, captain: SimId) -> usize {
    if !hosts::on(world) {
        return MAX_BAND;
    }
    hosts::people(world, world.sim(captain).tribe).map_or(MAX_BAND, |tribe| MAX_BAND + hosts::band_growth(world, tribe))
}

/// A populous people with rolls can keep a few more bands under arms.
fn band_room(world: &World, adults: usize) -> f32 {
    let levy = hosts::mobilization(world, &world.tribe);
    (adults.saturating_sub(45) as f32 / 100.0).min(1.0) * (levy / 0.30).min(1.0)
}

/// How far from full a tribe is of people already sworn to someone, 1 to 0.
fn unsworn(world: &World, adults: &[SimId], most: f32) -> f32 {
    let sworn = adults.iter().filter(|&&id| of(world, id).is_some()).count() as f32;
    (1.0 - sworn / (most * adults.len() as f32)).max(0.0)
}

fn recruit(world: &mut World, adults: &[SimId], b: usize, usual: f32) {
    let (captain, cohesion) = (world.warbands[b].captain, world.warbands[b].cohesion);
    if crate::living::is(world, captain) { return; }
    let max = max_band(world, captain);
    let room = band_room(world, adults.len());
    let most = if room > 0.0 { MOST_SWORN + 0.08 * room } else { MOST_SWORN };
    for (id, pull) in likeliest(world, adults, captain, cohesion, usual, ASKED) {
        if world.warbands[b].members.len() >= max {
            return;
        }
        let chance = SWEAR * pull * unsworn(world, adults, most);
        if world.warband_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            swear(world, b, id);
        }
    }
}

fn swear(world: &mut World, b: usize, id: SimId) {
    let n = world.warbands[b].members.len() as f32;
    let band = &mut world.warbands[b];
    band.members.push(id);
    // Newcomers have yet to learn how the others fight.
    band.cohesion *= (n + 0.5) / (n + 1.0);
    world.sim_mut(id).warband = Some(b as u32);
}

/// A fighter who lives at a captain's table fights in the captain's warband, if
/// it has room, and leaves any other for it. Returns whether they do.
fn join_employer(world: &mut World, employer: SimId, id: SimId) -> bool {
    let Some(b) = led_by(world, employer) else { return false };
    if of(world, id) == Some(b) {
        return true;
    }
    let could = specialists::is_fighter(world.sim(id)) && fit(world, id) && led_by(world, id).is_none();
    if !could || world.warbands[b].members.len() >= max_band(world, employer) {
        return false;
    }
    leave(world, id);
    swear(world, b, id);
    true
}

/// Someone has just been hired to fight for `employer`: they join the warband
/// the employer leads, or with another such fighter become their guard.
pub(crate) fn enlist(world: &mut World, employer: SimId, id: SimId) {
    if world.cfg.warbands && !join_employer(world, employer, id) {
        form_guard(world, employer);
    }
}

/// Someone who keeps at least two fighters at their table but leads no warband
/// makes one of them. The tribe need not be the active one.
pub(crate) fn form_guard(world: &mut World, employer: SimId) -> Option<usize> {
    let leads_gang = world.sim(employer).crew.is_some_and(|c| world.crews[c as usize].leader == employer);
    if !world.cfg.warbands || !free_to_swear(world, employer) || leads_gang || of(world, employer).is_some() {
        return None;
    }
    let home = std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.members.contains(&employer))?;
    let tribe = home.id;
    let guards = |&id: &SimId| {
        let s = world.sim(id);
        id != employer && s.retainer_of == Some(employer) && specialists::is_fighter(s) && fit(world, id) && led_by(world, id).is_none()
    };
    let mut guards: Vec<SimId> = home.members.iter().copied().filter(guards).collect();
    if home.outcast.is_some() || guards.len() < GUARD {
        return None;
    }
    if hosts::on(world) {
        guards.truncate(max_band(world, employer) - 1);
    }
    for &g in &guards {
        leave(world, g);
    }
    let b = form(world, employer, &guards);
    let text = format!("{} made a warband of the {} fighters who guard them, among the {}", person(employer), guards.len(), people(tribe));
    world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    Some(b)
}

/// A new warband of `captain` and whoever swears themselves to them.
pub(crate) fn form(world: &mut World, captain: SimId, sworn: &[SimId]) -> usize {
    let b = world.warbands.len();
    let mut members = vec![captain];
    members.extend(sworn.iter().take(max_band(world, captain) - 1));
    for &m in &members {
        world.sim_mut(m).warband = Some(b as u32);
    }
    let n = members.len();
    world.warbands.push(Warband {
        captain,
        members,
        founded: world.month,
        ended: None,
        peak: n as u16,
        captains: 1,
        cohesion: COHESION_AT_FIRST,
        raids: 0,
        battles_won: 0,
        spoils: 0.0,
        drilled: 0,
    });
    world.stats.warbands.formed += 1;
    world.stats.warbands.peak_size = world.stats.warbands.peak_size.max(n as u32);
    b
}

/// The outstanding fighters of a tribe may gather a warband, if anyone will follow.
fn found(world: &mut World, adults: &[SimId], usual: f32) {
    let scope = band_room(world, adults.len());
    let most = if scope > 0.0 { MOST_SWORN + 0.08 * scope } else { MOST_SWORN };
    let room = (1 + adults.len() / ADULTS_EACH).min(MOST_BANDS + (2.0 * scope) as usize);
    let division = world.tribe.customs[culture::DIVISION];
    for &id in adults {
        if here(world, adults).len() >= room {
            return;
        }
        let s = world.sim(id);
        let driven = s.t(Trait::Ambition) >= AMBITIOUS || s.skills[FIGHTING] >= PRACTISED || s.glory >= RENOWNED;
        if of(world, id).is_some() || crate::living::is(world, id) || !fit(world, id) || !driven || culture::fights(s, division) <= 0.0 || prowess(world, id) < STANDS_OUT * usual {
            continue;
        }
        let chance = FOUND * (0.3 + 0.7 * s.t(Trait::Ambition) / 100.0) * (0.5 + world.tribe.customs[culture::FEROCITY]) * unsworn(world, adults, most) * nobility::commands(world, id);
        if !world.warband_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let mut sworn = Vec::new();
        for (x, pull) in likeliest(world, adults, id, COHESION_AT_FIRST, usual, ASKED_AT_FIRST) {
            if world.warband_rng.gen_bool((SWEAR_AT_FIRST * pull).clamp(0.0, 1.0) as f64) {
                sworn.push(x);
            }
        }
        if sworn.is_empty() {
            continue;
        }
        let tribe = world.tribe.id;
        let first = !world.warbands.iter().any(|b| world.sim(b.captain).tribe == tribe);
        form(world, id, &sworn);
        let others = if sworn.len() == 1 { "another".to_string() } else { format!("{} others", sworn.len()) };
        let text = if first {
            format!("{} gathered the first warband of the {}, with {others}", person(id), people(tribe))
        } else {
            format!("{} gathered a warband of the {}, with {others}", person(id), people(tribe))
        };
        world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 1 }, tribe, text);
    }
}

/// Someone of the active tribe asks around for people to swear themselves to them (see `living`): a new
/// warband, or more for the one they lead. Returns how many did.
pub(crate) fn call(world: &mut World, captain: SimId) -> Result<usize, String> {
    if !world.cfg.warbands {
        return Err("nobody has thought of such a thing here".into());
    }
    if !fit(world, captain) || of(world, captain).is_some() && led_by(world, captain).is_none() {
        return Err("you are not free to lead one".into());
    }
    let adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    let usual = adults.iter().map(|&id| prowess(world, id)).sum::<f32>() / adults.len().max(1) as f32;
    let band = led_by(world, captain);
    let room = max_band(world, captain) - band.map_or(1, |b| world.warbands[b].members.len()).min(max_band(world, captain));
    let cohesion = band.map_or(COHESION_AT_FIRST, |b| world.warbands[b].cohesion);
    let mut sworn = Vec::new();
    for (x, pull) in likeliest(world, &adults, captain, cohesion, usual, ASKED_AT_FIRST) {
        if sworn.len() < room && world.living_rng.gen_bool((SWEAR_AT_FIRST * pull).clamp(0.0, 1.0) as f64) {
            sworn.push(x);
        }
    }
    match band {
        Some(b) => sworn.iter().for_each(|&x| swear(world, b, x)),
        None if !sworn.is_empty() => {
            form(world, captain, &sworn);
            let tribe = world.tribe.id;
            world.chronicle(ChronicleKind::Leadership, 1, tribe, format!("{} gathered a warband of the {}, of {} in all", person(captain), people(tribe), sworn.len() + 1));
        }
        None => {}
    }
    Ok(sworn.len())
}

/// Whoever goes along when a captain of tribe `a` calls for a raid, the captain first.
pub(crate) fn raiders(world: &mut World, a: usize, captain: SimId) -> Vec<SimId> {
    let Some(b) = war_party(world, captain) else { return Vec::new() };
    let men = warriors(world, b);
    let mut party = vec![captain];
    party.extend(men.into_iter().filter(|&m| m != captain && world.tribes[a].members.contains(&m)));
    for (id, chance) in volunteers(world, a, captain) {
        if world.living_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            party.push(id);
        }
    }
    party
}

/// Rank within reach of someone for the warband they lead.
pub fn rank(world: &World, id: SimId) -> f32 {
    let Some(b) = war_party(world, id) else { return 0.0 };
    let big = (warriors(world, b).len() - WAR_PARTY) as f32 / (MAX_BAND - WAR_PARTY) as f32;
    RANK + RANK_FAMOUS * (0.5 * big + renown(world.sim(id))).min(1.0)
}

/// Chance that each of the sworn answers their captain.
fn answers(world: &World, b: usize) -> f32 {
    ANSWER + ANSWER_TOGETHER * world.warbands[b].cohesion
}

/// Whether someone would sooner stand by their captain than by the patron who feeds them.
pub(crate) fn captain_first(world: &World, id: SimId, b: usize) -> bool {
    let band = &world.warbands[b];
    let s = world.sim(id);
    let sworn = band.cohesion * (0.6 + 0.6 * renown(world.sim(band.captain))) * tongue::over_patron(world, s, band.captain);
    sworn > s.t(Trait::Loyalty) / 100.0 / (1.0 + s.grievance)
}

/// Whether someone lives at the table of anyone but their captain, for fighting.
fn fed_by(world: &World, id: SimId) -> Option<SimId> {
    let s = world.sim(id);
    s.retainer_of.filter(|_| specialists::is_fighter(s))
}

/// Strength a captain can expect from their warband beyond what `f.expected`
/// already counts, and beyond `kin` who might come anyway.
pub fn sworn_strength(world: &World, f: &Factions, i: usize, kin: &[SimId]) -> f32 {
    let captain = f.adults[i];
    let Some(b) = led_by(world, captain) else { return 0.0 };
    let (turnout, division) = (answers(world, b), world.tribe.customs[culture::DIVISION]);
    let brings = |&m: &SimId| {
        let p = f.pos_of(m).filter(|_| m != captain && !crate::living::is(world, m) && fit(world, m) && fed_by(world, m).is_none())?;
        let s = world.sim(m);
        let follows = if f.is_below(p, i) { f.comes(world, p, i) } else { 0.0 };
        let family = if kin.contains(&m) { social::kin_join_chance(world, s) } else { 0.0 };
        Some((turnout - follows.max(family)).max(0.0) * social::fighting_power(world, s, division) * expected_bonus(world, s))
    };
    world.warbands[b].members.iter().filter_map(brings).sum()
}

/// Strength a captain can expect to draw away from the side of `foe`.
pub fn drawn_away(world: &World, f: &Factions, i: usize, foe: usize) -> f32 {
    let Some(b) = led_by(world, f.adults[i]) else { return 0.0 };
    let division = world.tribe.customs[culture::DIVISION];
    let lost = |&m: &SimId| {
        let p = f.pos_of(m).filter(|&p| p != i && !crate::living::is(world, m) && fit(world, m) && fed_by(world, m).is_none() && f.is_below(p, foe) && !f.is_below(p, i))?;
        let s = world.sim(m);
        captain_first(world, m, b).then(|| answers(world, b) * f.comes(world, p, foe) * social::fighting_power(world, s, division) * expected_bonus(world, s))
    };
    world.warbands[b].members.iter().filter_map(lost).sum()
}

/// A captain calls on their warband in a quarrel. Whoever comes joins `ours`,
/// and leaves `theirs` if they were there for a patron they care less about.
/// `foes` lead the other side: those who follow one of them come only if they
/// put their captain first, and those who live at one's table never do.
pub fn rally(world: &mut World, f: &Factions, i: usize, ours: &mut Vec<SimId>, theirs: &mut Vec<SimId>, foes: &[SimId]) {
    rally_with(world, f, i, ours, theirs, foes, None)
}

pub(crate) fn rally_with(world: &mut World, f: &Factions, i: usize, ours: &mut Vec<SimId>, theirs: &mut Vec<SimId>, foes: &[SimId], trial: Option<&mut rand_chacha::ChaCha8Rng>) {
    let mut trial = trial;
    let captain = f.adults[i];
    let Some(b) = led_by(world, captain) else { return };
    let chance = answers(world, b).clamp(0.0, 1.0) as f64;
    for m in world.warbands[b].members.clone() {
        let Some(p) = f.pos_of(m).filter(|_| m != captain && !crate::living::is(world, m) && fit(world, m) && !ours.contains(&m) && !foes.contains(&m)) else { continue };
        let torn = theirs.contains(&m) || foes.iter().filter_map(|&x| f.pos_of(x)).any(|x| f.is_below(p, x));
        let kept = fed_by(world, m).is_some_and(|e| foes.contains(&e) || e != captain && theirs.contains(&m));
        if kept || torn && !captain_first(world, m, b) {
            continue;
        }
        if trial.as_deref_mut().unwrap_or(&mut world.warband_rng).gen_bool(chance) {
            theirs.retain(|&x| x != m);
            ours.push(m);
        }
    }
}

/// How far a side's strength cows those thinking of standing against it, 0 to 1.
pub fn intimidation(own: f32, other: f32) -> f32 {
    ((own / other.max(1.0) - 1.0) / 2.0).clamp(0.0, 1.0)
}

/// Monthly chance that captain `i` goes for the seat of chief `chief`, given
/// what each side could expect to bring.
pub fn coup_chance(world: &World, i: SimId, chief: SimId, own: f32, opposition: f32) -> f64 {
    let Some(b) = war_party(world, i) else { return 0.0 };
    let (s, c) = (world.sim(i), world.sim(chief));
    let confidence = (own / opposition.max(1.0)).clamp(0.0, 2.0) as f64;
    let mut drive = (0.2 + 0.8 * s.t(Trait::Ambition) / 100.0) * (0.5 + world.warbands[b].cohesion) * (1.0 + s.grievance);
    if social::patrons_of(world, i).any(|p| p == chief) {
        drive *= 1.0 - 0.5 * s.t(Trait::Loyalty) / 100.0;
    }
    if social::close_kin(s, c) {
        drive *= 1.0 - social::kin_bias(s);
    }
    drive *= tongue::defiance(world, s, c) * nobility::quiet(world, &world.tribe);
    let mut chance = COUP * drive as f64 * confidence * confidence;
    if led_by(world, chief).is_none() {
        chance *= CIVILIAN_CHIEF;
    }
    if world.tribe.pays_to.is_some() {
        chance *= HUMILIATED;
    }
    if own > opposition {
        chance *= STRONGER;
    }
    chance.clamp(0.0, 1.0)
}

/// Captains go raiding on their own account. A chief who leads a warband takes
/// it along when the tribe goes to war instead (see `intertribal`).
pub fn raid_stage(world: &mut World) {
    if !world.cfg.warbands {
        return;
    }
    for b in 0..world.warbands.len() {
        let captain = world.warbands[b].captain;
        if world.warbands[b].ended.is_some() || !fit(world, captain) || crate::living::is(world, captain) {
            continue;
        }
        let Some(a) = world.tribe_index(world.sim(captain).tribe) else { continue };
        let tribe = &world.tribes[a];
        if tribe.chief == Some(captain) || tribe.outcast.is_some() || !tribe.members.contains(&captain) {
            continue;
        }
        // While a siege lasts, neither people starts another war.
        if world.cfg.siege_truce && crate::sieges::busy(world, tribe.id) {
            continue;
        }
        let men: Vec<SimId> = warriors(world, b).into_iter().filter(|m| world.tribes[a].members.contains(m)).collect();
        if men.len() < WAR_PARTY {
            continue;
        }
        let others = volunteers(world, a, captain);
        // Whoever has paid for it makes the captain readier to go, and others to follow.
        let heads = men.len() + 2;
        let pledge = ventures::pledge(world, a, captain, heads);
        let eager = pledge.eagerness(world, a, heads);
        let mut options: Vec<(usize, f32)> = Vec::new();
        for (t, chance) in raid_options(world, a, b, &men, &others) {
            let chance = chance * eager * crate::levies::season(world, a) as f32;
            if world.warband_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                options.push((t, chance));
            }
        }
        if options.is_empty() {
            continue;
        }
        let target = options[pick(&mut world.warband_rng, options.len())].0;
        // The captain leads, then the sworn, then whoever else comes.
        let mut party = vec![captain];
        party.extend(men.into_iter().filter(|&m| m != captain));
        for (id, chance) in others {
            if world.warband_rng.gen_bool((chance * eager).clamp(0.0, 1.0) as f64) {
                party.push(id);
            }
        }
        ventures::raid(world, a, target, captain, party, pledge);
    }
}

/// People of tribe `a` who might go along with a captain, and how likely each is to.
fn volunteers(world: &World, a: usize, captain: SimId) -> Vec<(SimId, f32)> {
    let customs = &world.tribes[a].customs;
    let mut out = Vec::new();
    for &id in &world.tribes[a].members {
        let s = world.sim(id);
        if id == captain || crate::living::is(world, id) || comrades(world, id, captain) || world.tribes[a].chief == Some(id) || !fit(world, id) || !camp::same(world, id, captain) {
            continue;
        }
        let young = if s.age < ages::PEAK_END && s.partner.is_none() { 2.0 } else { 1.0 };
        let keen = VOLUNTEER + VOLUNTEER_FIERCE * customs[culture::FEROCITY];
        let duty = if s.patron == Some(captain) { s.t(Trait::Loyalty) / 100.0 } else { 0.0 };
        let chance = (keen * young).max(duty) * culture::fights(s, customs[culture::DIVISION]);
        if chance > 0.0 {
            out.push((id, chance.min(1.0)));
        }
    }
    out
}

/// How much more of a fight riders reckon to put up, on the ground they would choose.
const RIDERS_EDGE: f32 = 0.3;

/// Chance that a captain raids each neighbour this month.
fn raid_options(world: &World, a: usize, b: usize, men: &[SimId], others: &[(SimId, f32)]) -> Vec<(usize, f32)> {
    let band = &world.warbands[b];
    let c = world.sim(band.captain);
    let mean = |f: &dyn Fn(&Sim) -> f32| men.iter().map(|&m| f(world.sim(m))).sum::<f32>() / men.len() as f32;
    let hunger = mean(&|s| s.starvation.max(0.0));
    let single = mean(&|s| (!s.is_female() && s.partner.is_none()) as u8 as f32);
    let power = |id: SimId| world.sim(id).combat_power(world);
    let strength = men.iter().map(|&m| power(m) * formation_bonus(world, m, men)).sum::<f32>() + others.iter().map(|&(id, p)| p * power(id)).sum::<f32>();
    let riding = herds::riding(world, men);
    let strength = strength * (1.0 + RIDERS_EDGE * riding);
    let ferocity = world.tribes[a].customs[culture::FEROCITY];
    let drive = (0.35 * c.t(Trait::Ambition) / 100.0 + 0.35 * ferocity + 0.3 * band.cohesion) * (0.7 + 0.6 * renown(c));
    let driven = nomads::driven(world, &world.tribes[a]);
    intertribal::raid_prospects(world, a, riding >= herds::RIDERS)
        .into_iter()
        .map(|p| {
            let odds = (strength / p.guard.max(1.0) / GOOD_ODDS).min(1.0);
            let motive = 0.3 + hunger + 0.5 * p.wealth + (-p.relation).max(0.0) + BACHELORS * single;
            (p.tribe, RAID * drive * driven * motive * odds * odds * (1.0 - p.relation.max(0.0)) * p.will)
        })
        .collect()
}

/// A captain shares out what the warband took: half of the food, which is in
/// `keeper`'s store and the captain's own granary, goes to the sworn who were
/// there. They eat their fill, and the rest goes home with them.
pub(crate) fn give_rings(world: &mut World, captain: SimId, keeper: SimId, party: &[SimId], food: f32, grain: f32) {
    let Some(b) = led_by(world, captain) else { return };
    let sworn: Vec<SimId> = party.iter().copied().filter(|&m| world.sim(m).alive && comrades(world, m, captain)).collect();
    if sworn.is_empty() || food + grain <= 0.0 {
        return;
    }
    let n = sworn.len() as f32;
    let (food_each, grain_each) = (WARRIORS_SHARE * food / n, WARRIORS_SHARE * grain / n);
    let seed = world.sim(captain).seed;
    world.sim_mut(captain).grain -= grain_each * n;
    world.sim_mut(keeper).store -= food_each * n;
    for &m in &sworn {
        let s = world.sim_mut(m);
        let eaten = food_each.min((s.starvation + 1.0).max(0.0));
        s.starvation -= eaten;
        farm::add_grain(s, grain_each, seed);
        let theirs = crate::household::across_camps(world, m);
        world.sim_mut(theirs).store += food_each - eaten;
    }
    let band = &mut world.warbands[b];
    band.spoils += food + grain;
    band.cohesion = (band.cohesion + RINGS).min(1.0);
    world.stats.warbands.warband_spoils += food + grain;
}

/// The sworn who fought have first pick of what was stripped from the beaten:
/// whatever each has none of. Returns what is left for everyone.
pub(crate) fn first_pick(world: &mut World, captain: SimId, party: &[SimId], goods: Vec<(Artifact, u8)>) -> Vec<(Artifact, u8)> {
    if led_by(world, captain).is_none() {
        return goods;
    }
    let sworn: Vec<SimId> = party.iter().copied().filter(|&m| world.sim(m).alive && (m == captain || comrades(world, m, captain))).collect();
    let mut left = Vec::new();
    for (artifact, mut n) in goods {
        while n > 0
            && let Some(&m) = sworn.iter().find(|&&m| world.sim(m).goods[artifact as usize] == 0)
        {
            world.sim_mut(m).goods[artifact as usize] += 1;
            n -= 1;
        }
        if n > 0 {
            left.push((artifact, n));
        }
    }
    left
}

/// Whether a party is a captain with enough of their people to be a warband at war.
pub(crate) fn marches(world: &World, captain: SimId, party: &[SimId]) -> Option<usize> {
    let b = led_by(world, captain)?;
    (party.iter().filter(|&&m| comrades(world, m, captain)).count() + 1 >= WAR_PARTY).then_some(b)
}

/// Warbands, the people in them, and tribes whose chief leads one.
pub fn count(world: &World) -> (u32, u32, u32) {
    let going = || world.warbands.iter().filter(|b| b.ended.is_none());
    let sworn = going().flat_map(|b| &b.members).filter(|&&m| world.sim(m).alive).count();
    let warchiefs = world.landed().filter(|t| t.chief.is_some_and(|c| world.sim(c).alive && led_by(world, c).is_some())).count();
    (going().count() as u32, sworn as u32, warchiefs as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses;
    use crate::heirs;
    use crate::politics::{self, ElectionMethod};
    use crate::rest;
    use crate::specialists::Role;
    use crate::world::{Config, Tribe};

    /// Little but warbands, so that nothing else gets in the way.
    fn bare(n: u32) -> Config {
        Config {
            capacity: 300.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: n,
            years: 0,
            challenges: true,
            crime: false,
            spoilage: 0.0,
            depletion: false,
            camps: false,
            restraint: false,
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
            ..Config::flat()
        }
    }

    /// Fed, single, unrelated adults, all alike, everyone their own head.
    fn alike(cfg: Config, seed: u64) -> (World, Vec<SimId>) {
        let mut w = World::new(cfg, seed);
        let m = w.tribes[0].members.clone();
        w.tribes[0].customs[culture::DIVISION] = 0.0;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.starvation, s.foraged) = (None, None, 300, -1.0, 3.0);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
            s.traits.set(Trait::Ambition, 30.0);
        }
        (w, m)
    }

    /// The only tribe, which is the active one.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let (mut w, m) = alike(bare(n), 6);
        w.activate(0);
        (w, m)
    }

    /// Two tribes who live next to each other, each half of the people. Neither is active.
    fn neighbours(n: u32) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, m) = alike(bare(n), 6);
        let half = m.len() / 2;
        let mut other = Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(half);
        other.customs = w.tribes[0].customs;
        let home = w.tribes[0].cells[0];
        w.tribes[0].cells = vec![home];
        for c in 0..w.land.len() {
            w.land.owner[c] = (c != home) as u32;
            if c != home {
                other.cells.push(c);
            }
        }
        for &id in &other.members {
            w.sim_mut(id).tribe = 1;
        }
        w.tribes.push(other);
        (w, m[..half].to_vec(), m[half..].to_vec())
    }

    fn follow_all(w: &mut World, clients: &[SimId], patron: SimId) {
        for &c in clients {
            w.sim_mut(c).patron = Some(patron);
        }
    }

    fn build(w: &mut World, id: SimId, to: f32) {
        for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
            w.sim_mut(id).traits.set(t, to);
        }
    }

    fn told(w: &World, what: &str) -> bool {
        w.chronicle.iter().any(|e| e.text.contains(what))
    }

    // ---- Formation, membership and upkeep ----

    #[test]
    fn whoever_is_played_does_not_join_a_captains_private_quarrel() {
        let (mut w, m) = rivals();
        crate::living::play_here(&mut w, m[1]);
        let f = Factions::build(&mut w);
        let i = f.pos_of(m[0]).unwrap();
        let before = sworn_strength(&w, &f, i, &[]);
        for _ in 0..20 {
            let mut ours = vec![];
            rally(&mut w, &f, i, &mut ours, &mut vec![], &[]);
            assert!(!ours.contains(&m[1]));
        }
        leave(&mut w, m[1]);
        assert_eq!(sworn_strength(&w, &f, i, &[]), before);
        f.release(&mut w);
    }

    #[test]
    fn whoever_is_played_does_not_recruit_between_calls() {
        let (mut w, m) = world(20);
        build(&mut w, m[0], 100.0);
        w.sim_mut(m[0]).glory = 20.0;
        form(&mut w, m[0], &m[1..3]);
        w.warbands[0].cohesion = 1.0;
        crate::living::play_here(&mut w, m[0]);
        for _ in 0..100 { recruit(&mut w, &m, 0, 100.0); }
        assert_eq!(w.warbands[0].members.len(), 3);
    }

    #[test]
    fn whoever_is_played_can_stay_after_losing_command() {
        let (mut w, m) = world(8);
        form(&mut w, m[0], &m[1..5]);
        build(&mut w, m[0], 20.0);
        build(&mut w, m[1], 100.0);
        for &id in &m[..2] { w.sim_mut(id).traits.set(Trait::Ambition, 100.0); }
        w.warbands[0].cohesion = 0.0;
        crate::living::play_here(&mut w, m[0]);
        for _ in 0..200 {
            if w.stats.warbands.internal_duels == 0 { contend(&mut w, 0); }
        }
        assert_eq!(w.warbands[0].captain, m[1]);
        assert_eq!(of(&w, m[0]), Some(0));
    }

    #[test]
    fn whoever_is_played_neither_leaves_nor_challenges_the_captain() {
        let (mut w, m) = world(8);
        form(&mut w, m[0], &m[1..5]);
        build(&mut w, m[0], 20.0);
        build(&mut w, m[1], 100.0);
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        w.warbands[0].cohesion = 0.0;
        crate::living::play_here(&mut w, m[1]);
        for _ in 0..200 { contend(&mut w, 0); }
        assert_eq!(w.stats.warbands.internal_duels, 0);
        for _ in 0..200 { drift_off(&mut w, 0); }
        assert_eq!(w.warbands[0].members, [m[0], m[1]]);
    }

    #[test]
    fn the_outstanding_gather_warbands_and_the_ordinary_do_not() {
        let (mut w, m) = world(40);
        for month in 0..120 {
            w.month = month;
            super::month(&mut w);
        }
        assert!(w.warbands.is_empty(), "nobody stands out");
        // Two do, but only one of them has the ambition.
        build(&mut w, m[3], 90.0);
        build(&mut w, m[4], 90.0);
        w.sim_mut(m[3]).traits.set(Trait::Ambition, 90.0);
        while w.warbands.is_empty() {
            w.month += 1;
            super::month(&mut w);
            assert!(w.month < 1000, "somebody will follow them");
        }
        let band = &w.warbands[0];
        assert!(band.captain == m[3] && band.members.len() >= 2 && band.members[0] == m[3]);
        assert!(band.members.iter().all(|&id| of(&w, id) == Some(0)));
        assert_eq!((w.stats.warbands.formed, led_by(&w, m[3])), (1, Some(0)));
        assert!(told(&w, "gathered the first warband of the"));
    }

    #[test]
    fn prowess_is_strength_practice_arms_and_fame() {
        let (mut w, m) = world(6);
        build(&mut w, m[1], 80.0);
        w.sim_mut(m[2]).skills[FIGHTING] = 0.8;
        w.sim_mut(m[3]).goods[Artifact::SpearThrower as usize] = 1;
        w.sim_mut(m[3]).knows = crate::tech::with(&[Artifact::SpearThrower.tech()]);
        w.sim_mut(m[4]).glory = 10.0;
        let plain = prowess(&w, m[0]);
        for &id in &m[1..5] {
            assert!(prowess(&w, id) > 1.05 * plain, "{id}: {} {plain}", prowess(&w, id));
        }
        w.sim_mut(m[5]).glory = GLORY_CAP;
        let most = prowess(&w, m[5]);
        w.sim_mut(m[5]).glory = 100.0 * GLORY_CAP;
        assert_eq!(prowess(&w, m[5]), most, "fame alone only goes so far");
        assert!(renown(w.sim(m[5])) < 1.0 && renown(w.sim(m[4])) == 0.5);
    }

    #[test]
    fn a_warband_grows_until_it_is_full_or_enough_are_sworn() {
        let grown = |n: u32| {
            let (mut w, m) = world(n);
            build(&mut w, m[0], 100.0);
            w.sim_mut(m[0]).glory = 20.0;
            form(&mut w, m[0], &m[1..3]);
            let everyone: Vec<SimId> = w.tribe.members.clone();
            for _ in 0..600 {
                w.warbands[0].cohesion = 1.0;
                recruit(&mut w, &everyone, 0, 100.0);
            }
            (w.warbands[0].members.len(), everyone.len())
        };
        assert_eq!(grown(100).0, MAX_BAND);
        let (sworn, adults) = grown(20);
        assert!(sworn > 3 && sworn as f32 <= MOST_SWORN * adults as f32 + 1.0, "{sworn} of {adults}");
        let (mut w, m) = world(30);
        form(&mut w, m[0], &m[1..]);
        assert_eq!(w.warbands[0].members.len(), MAX_BAND, "nor does it start out larger");
    }

    #[test]
    fn a_tribe_has_room_for_only_so_many_warbands() {
        let (mut w, m) = world(60);
        for &id in &m[..12] {
            build(&mut w, id, 100.0);
            w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
        }
        for month in 0..240 {
            w.month = month;
            super::month(&mut w);
            let going = w.warbands.iter().filter(|b| b.ended.is_none()).count();
            assert!(going <= 1 + m.len() / ADULTS_EACH);
        }
        assert!(w.warbands.len() > 1);
    }

    #[test]
    fn a_dead_captain_is_followed_by_the_best_of_the_sworn() {
        let (mut w, m) = world(8);
        form(&mut w, m[0], &m[1..4]);
        build(&mut w, m[2], 80.0);
        build(&mut w, m[5], 100.0);
        w.sim_mut(m[0]).alive = false;
        w.activate(0);
        upkeep(&mut w);
        let band = &w.warbands[0];
        assert_eq!((band.captain, band.captains, band.members.clone()), (m[2], 2, vec![m[1], m[2], m[3]]));
        assert_eq!((w.sim(m[0]).warband, w.stats.warbands.captain_successions), (None, 1));
        assert!(told(&w, "took over the warband of"));
        // One left is no warband.
        w.sim_mut(m[2]).alive = false;
        w.sim_mut(m[3]).alive = false;
        upkeep(&mut w);
        assert_eq!(w.warbands[0].ended, Some(w.month));
        assert!(m.iter().all(|&id| of(&w, id).is_none() && w.sim(id).warband.is_none()));
        assert_eq!(w.warbands[0].captain, m[2], "it is remembered for its last captain");
    }

    #[test]
    fn captives_priests_and_gang_members_are_not_sworn() {
        let (mut w, m) = world(10);
        form(&mut w, m[0], &m[1..5]);
        w.sim_mut(m[1]).bound_until = w.month + 60;
        w.sim_mut(m[2]).role = Some(Role::Priest);
        assert_eq!(warriors(&w, 0), [m[0], m[3], m[4]]);
        w.activate(0);
        upkeep(&mut w);
        assert_eq!(w.warbands[0].members, [m[0], m[3], m[4]]);
        // Carried off, someone is out of it at once, captain or not.
        leave(&mut w, m[0]);
        assert_eq!((w.warbands[0].members.len(), led_by(&w, m[0])), (2, None));
        upkeep(&mut w);
        assert!([m[3], m[4]].contains(&w.warbands[0].captain));
        // The people of a conquered tribe swear to nobody.
        conquered(&mut w, &m);
        assert!(w.warbands[0].ended.is_some() && m.iter().all(|&id| w.sim(id).warband.is_none()));
    }

    #[test]
    fn a_gang_and_a_warband_do_not_share_members() {
        let mut cfg = bare(12);
        (cfg.crime, cfg.crews, cfg.bosses) = (true, true, true);
        let (mut w, m) = alike(cfg, 6);
        w.activate(0);
        form(&mut w, m[0], &m[1..3]);
        let gang = bosses::enlist(&mut w, m[5], &[m[5], m[1], m[6], m[7]], 1.0);
        w.crews[gang].run = true;
        assert_eq!(crews::of(&w, m[1]), None, "the sworn lend a hand but don't join");
        assert!(in_gang(&w, m[6]) && !free_to_swear(&w, m[6]) && free_to_swear(&w, m[8]));
        let able = likeliest(&w, &m, m[0], 0.5, 100.0, 100);
        assert!(able.iter().all(|x| ![m[0], m[1], m[2], m[5], m[6], m[7]].contains(&x.0)) && able.len() == m.len() - 6);
    }

    #[test]
    fn a_job_or_a_new_boss_draws_none_of_the_sworn_into_a_gang() {
        let mut cfg = bare(12);
        (cfg.crime, cfg.crews, cfg.bosses) = (true, true, true);
        let (mut w, m) = alike(cfg, 6);
        w.activate(0);
        form(&mut w, m[0], &m[1..5]);
        // They may steal with friends, but not once a boss gives the orders.
        crews::bond_by_job(&mut w, &[m[5], m[1], m[6]], 1.0);
        assert!(crews::mates(&w, m[5], m[1]) && !in_gang(&w, m[1]));
        let gang = bosses::enlist(&mut w, m[5], &[m[6]], 1.0);
        assert_eq!((crews::of(&w, m[1]), w.crews[gang].members.clone()), (None, vec![m[5], m[6]]));
        crews::bond_by_job(&mut w, &[m[6], m[2], m[7]], 1.0);
        assert_eq!((crews::of(&w, m[2]), w.crews[gang].members.clone()), (None, vec![m[5], m[6], m[7]]));
        assert_eq!(warriors(&w, 0).len(), 5);
        // One of the sworn who turns boss keeps their gang, and is out of the warband.
        let gang = bosses::enlist(&mut w, m[3], &[m[8]], 1.0);
        assert_eq!(w.crews[gang].members, [m[3], m[8]]);
        w.activate(0);
        upkeep(&mut w);
        assert_eq!((of(&w, m[3]), w.warbands[0].members.len()), (None, 4));
    }

    #[test]
    fn those_who_leave_with_their_captain_stay_together() {
        let (mut w, a, b) = neighbours(20);
        form(&mut w, a[0], &a[1..6]);
        // The captain and two others have gone off with the other tribe.
        for &id in &[a[0], a[1], a[2]] {
            w.tribes[0].members.retain(|&x| x != id);
            w.tribes[1].members.push(id);
            w.sim_mut(id).tribe = 1;
        }
        upkeep(&mut w);
        assert_eq!((w.warbands[0].captain, w.warbands[0].members.clone()), (a[0], a[..3].to_vec()));
        assert!(a[3..].iter().all(|&id| w.sim(id).warband.is_none()));
        // Without their captain, a warband is where most of them are.
        form(&mut w, b[0], &b[1..5]);
        w.sim_mut(b[0]).alive = false;
        w.tribes[1].members.retain(|&x| x != b[4]);
        w.tribes[0].members.push(b[4]);
        upkeep(&mut w);
        assert_eq!(w.warbands[1].members, b[1..4]);
    }

    #[test]
    fn a_failing_captain_is_challenged_from_within() {
        let duels = |ambition: f32, together: f32| {
            let (mut w, m) = world(8);
            form(&mut w, m[0], &m[1..5]);
            build(&mut w, m[0], 20.0);
            build(&mut w, m[1], 100.0);
            w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, ambition);
            w.warbands[0].cohesion = together;
            for _ in 0..200 {
                if w.stats.warbands.internal_duels == 0 {
                    contend(&mut w, 0);
                }
            }
            let taken = w.warbands[0].captain == m[1];
            assert_eq!(taken, w.warbands[0].captains == 2);
            assert_eq!(told(&w, "command of the warband"), w.stats.warbands.internal_duels > 0);
            (w.stats.warbands.internal_duels, taken)
        };
        assert_eq!(duels(60.0, 0.8), (0, false), "nobody doubts them");
        assert_eq!(duels(10.0, 0.8), (1, true), "a timid one");
        assert_eq!(duels(60.0, 0.05), (1, true), "or one whose people are falling apart");
    }

    // ---- Drill, formation and battle ----

    #[test]
    fn the_sworn_drill_together() {
        let trained = |sworn: usize| {
            let mut cfg = bare(6);
            cfg.war_prep = true;
            let (mut w, m) = alike(cfg, 6);
            w.activate(0);
            w.tribe.customs[culture::FEROCITY] = 0.2;
            if sworn > 0 {
                form(&mut w, m[0], &m[1..sworn]);
            }
            let mut cohesion = Vec::new();
            for _ in 0..6 {
                for &id in &m {
                    w.sim_mut(id).starvation = -1.0;
                }
                rest::spend_free_time(&mut w, &m, &vec![0.4; m.len()]);
                for b in 0..w.warbands.len() {
                    drill(&mut w, b);
                    cohesion.push(w.warbands[b].cohesion);
                }
            }
            assert!(cohesion.is_sorted(), "they grow closer: {cohesion:?}");
            (w.sim(m[0]).skills[FIGHTING], w.sim(m[5]).skills[FIGHTING], w.sim(m[0]).starvation)
        };
        let (alone, together) = (trained(0), trained(3));
        assert!(together.0 > 1.5 * alone.0 && alone.0 > 0.0, "{together:?} {alone:?}");
        assert_eq!(together.1, alone.1, "it does nothing for the others");
        assert!(together.2 > alone.2 && together.2 <= 0.0, "it costs food, but nobody goes hungry for it: {together:?}");
    }

    #[test]
    fn the_idle_and_the_hungry_drift_apart() {
        let (mut w, m) = world(8);
        form(&mut w, m[0], &m[1..5]);
        w.warbands[0].drilled = 4;
        drill(&mut w, 0);
        assert!((w.warbands[0].cohesion - COHESION_AT_FIRST - DRILLED).abs() < 1e-6);
        for &id in &m {
            w.sim_mut(id).starvation = 1.0;
        }
        w.warbands[0].drilled = 4;
        drill(&mut w, 0);
        assert!((w.warbands[0].cohesion - COHESION_AT_FIRST - DRILLED + IDLE).abs() < 1e-6, "hungry");
        for _ in 0..200 {
            drill(&mut w, 0);
            drift_off(&mut w, 0);
        }
        assert_eq!((w.warbands[0].cohesion, w.warbands[0].members.clone()), (0.0, vec![m[0]]));
    }

    #[test]
    fn comrades_fight_better_side_by_side() {
        let (mut w, m) = world(10);
        form(&mut w, m[0], &m[1..4]);
        w.warbands[0].cohesion = 0.6;
        assert_eq!(formation_bonus(&w, m[1], &m[..2]), 1.0, "two are no formation");
        assert!((formation_bonus(&w, m[1], &m[..3]) - (1.0 + 0.6 * FORMATION)).abs() < 1e-6);
        assert_eq!(formation_bonus(&w, m[5], &m), 1.0, "strangers gain nothing");
        assert_eq!((cover(&w, m[1], &m), cover(&w, m[5], &m)), (COVERED, 1.0));
        w.warbands[0].cohesion = 0.4;
        assert_eq!(cover(&w, m[1], &m), 1.0, "a loose one covers nobody");
        w.cfg.warbands = false;
        assert_eq!(formation_bonus(&w, m[1], &m), 1.0);
    }

    #[test]
    fn a_warband_wins_more_battles_and_loses_fewer_people() {
        let fought = |sworn: bool| {
            let (mut won, mut fell) = (0, 0);
            for i in 0..600 {
                let (mut w, a, b) = neighbours(16);
                w.rng = rand::SeedableRng::seed_from_u64(i);
                if sworn {
                    form(&mut w, a[0], &a[1..]);
                    w.warbands[0].cohesion = 1.0;
                }
                won += intertribal::battle(&mut w, &a, &b, (0.5, 0.5), (1.0, 1.0), (0.0, 1.0, None), ("a test", None)) as u32;
                fell += a.iter().filter(|&&id| !w.sim(id).alive).count();
            }
            (won, fell)
        };
        let (loose, sworn) = (fought(false), fought(true));
        assert!(sworn.0 > loose.0 + 50, "won {} against {}", sworn.0, loose.0);
        assert!((sworn.1 as f32) < 0.9 * loose.1 as f32, "lost {} against {}", sworn.1, loose.1);
    }

    #[test]
    fn battle_leaves_experience_and_glory() {
        let (mut w, m) = world(10);
        form(&mut w, m[0], &m[1..4]);
        let (ours, theirs) = (&m[..5], &m[5..]);
        after_battle(&mut w, ours, theirs, true);
        assert_eq!((w.sim(m[0]).glory, w.sim(m[1]).glory, w.sim(m[4]).glory, w.sim(m[5]).glory), (LED, WON, WON, SURVIVED));
        assert!(m.iter().all(|&id| w.sim(id).battles == 1));
        assert!(w.sim(m[1]).skills[FIGHTING] > w.sim(m[5]).skills[FIGHTING] && w.sim(m[5]).skills[FIGHTING] > 0.0);
        assert!((w.warbands[0].cohesion - COHESION_AT_FIRST - VICTORY).abs() < 1e-6 && w.warbands[0].battles_won == 1);
        w.sim_mut(m[1]).alive = false;
        after_battle(&mut w, theirs, ours, true);
        assert_eq!((w.sim(m[1]).battles, w.sim(m[2]).battles, w.warbands[0].battles_won), (1, 2, 1), "the dead learn nothing");
        assert!((w.warbands[0].cohesion - COHESION_AT_FIRST - VICTORY + DEFEAT).abs() < 1e-6);
        // Fame fades.
        let before = w.sim(m[0]).glory;
        month(&mut w);
        assert_eq!(w.sim(m[0]).glory, before * GLORY_KEPT);
        w.cfg.warbands = false;
        after_battle(&mut w, ours, theirs, true);
        assert_eq!(w.sim(m[0]).battles, 2);
    }

    // ---- Raids and spoils ----

    #[test]
    fn captains_raid_on_their_own_account() {
        let raids = |setup: &dyn Fn(&mut World, &[SimId])| {
            let (mut w, a, b) = neighbours(40);
            for &id in &a[..8] {
                build(&mut w, id, 100.0);
            }
            for &id in &b {
                build(&mut w, id, 10.0);
                w.sim_mut(id).store = 10.0;
            }
            w.sim_mut(a[0]).traits.set(Trait::Ambition, 100.0);
            w.tribes[0].customs[culture::FEROCITY] = 1.0;
            form(&mut w, a[0], &a[1..8]);
            w.warbands[0].cohesion = 1.0;
            setup(&mut w, &a);
            for _ in 0..3000 {
                if w.stats.warbands.warband_raids == 0 {
                    raid_stage(&mut w);
                }
            }
            (w, a)
        };
        let (w, a) = raids(&|_, _| ());
        assert_eq!((w.stats.warbands.warband_raids, w.stats.raids, w.warbands[0].raids), (1, 1, 1));
        assert!(a[..8].iter().all(|&id| !w.sim(id).alive || w.sim(id).battles > 0), "all of them went");
        assert!(w.relation(0, 1) < 0.0);
        let (w, a) = raids(&|w, a| {
            use crate::{living::{self, Deed::RefuseMarch}, god::Act::*};
            living::act(w, Live(Some(a[1]))).unwrap();
            living::act(w, Do(RefuseMarch)).unwrap();
        });
        assert_eq!(w.stats.raids, 1);
        assert_eq!(w.sim(a[1]).battles, 0);
        assert!(of(&w, a[1]).is_none());
        let (w, _) = raids(&|w, a| {
            (w.cfg.belief, w.cfg.omens) = (true, true);
            let (id, customs) = (w.tribes[0].id, w.tribes[0].customs);
            let god = crate::belief::found(w, id, customs, None);
            w.tribes[0].faith = god;
            let s = w.sim_mut(a[0]);
            s.faith = god;
            s.norms[culture::FAITH] = 1.0;
        });
        let t = &w.stats.omens;
        assert!(t.asked[0] > 0 && w.stats.attacks + t.heeded[0] >= t.asked[0], "a captain asks the gods first: {t:?}");
        assert_eq!(w.stats.warbands.warband_raids, 1);
        let quiet = |setup: &dyn Fn(&mut World, &[SimId])| raids(setup).0.stats.warbands.warband_raids == 0;
        assert!(quiet(&|w, a| w.tribes[0].chief = Some(a[0])), "a chief leads the tribe to war, not a warband");
        assert!(quiet(&|w, a| a[2..8].iter().for_each(|&id| leave(w, id))), "two are not enough");
        assert!(quiet(&|w, a| w.sim_mut(a[0]).sits_out = true), "nor do they go without their captain");
        assert!(quiet(&|w, _| _ = w.relations.insert((0, 1), 1.0)), "friends are left alone");
        assert!(quiet(&|w, _| w.cfg.warbands = false));
        let besieged = |truce: bool| {
            move |w: &mut World, a: &[SimId]| {
                w.cfg.siege_truce = truce;
                let (by, on, cell) = (w.tribes[0].id, w.tribes[1].id, w.tribes[1].cells[0]);
                w.sieges.push(crate::sieges::Siege { by, on, cell, leader: a[9], party: Vec::new(), strong: 1, since: w.month, aim: crate::sieges::Aim::Spoils });
            }
        };
        assert!(quiet(&besieged(true)), "nobody starts another war while a siege lasts");
        assert!(!quiet(&besieged(false)));
    }

    #[test]
    fn a_captain_shares_out_half_the_food_among_the_sworn() {
        let (mut w, m) = world(8);
        form(&mut w, m[0], &m[1..5]);
        w.sim_mut(m[1]).starvation = 2.0;
        w.sim_mut(m[4]).alive = false;
        // Everything brought back is with the captain; m5 came along but isn't sworn.
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain) = (12.0, 6.0);
        give_rings(&mut w, m[0], m[0], &m[..6], 12.0, 6.0);
        assert!((w.sim(m[0]).store - 6.0).abs() < 1e-4 && (w.sim(m[0]).grain - 3.0).abs() < 1e-4);
        assert!((w.sim(m[1]).starvation - 0.0).abs() < 1e-4 && w.sim(m[1]).store.abs() < 1e-4, "the hungry eat first");
        assert!((w.sim(m[2]).store - 2.0).abs() < 1e-4 && (w.sim(m[2]).grain - 1.0).abs() < 1e-4);
        assert_eq!((w.sim(m[4]).store, w.sim(m[5]).store, w.sim(m[6]).store), (0.0, 0.0, 0.0), "neither the dead nor outsiders");
        assert_eq!((w.warbands[0].spoils, w.stats.warbands.warband_spoils), (18.0, 18.0));
        assert!(w.warbands[0].cohesion > COHESION_AT_FIRST);
    }

    #[test]
    fn the_sworn_have_first_pick_of_the_arms() {
        let (mut w, m) = world(8);
        form(&mut w, m[0], &m[1..3]);
        w.sim_mut(m[1]).goods[Artifact::SpearThrower as usize] = 1;
        let left = first_pick(&mut w, m[0], &m[..6], vec![(Artifact::SpearThrower, 3), (Artifact::Bow, 1)]);
        assert!(left == [(Artifact::SpearThrower, 1)], "{} kinds left", left.len());
        let has = |id: SimId, a: Artifact| w.sim(id).goods[a as usize];
        assert_eq!((has(m[0], Artifact::SpearThrower), has(m[1], Artifact::SpearThrower), has(m[2], Artifact::SpearThrower)), (1, 1, 1));
        assert_eq!((has(m[0], Artifact::Bow), has(m[4], Artifact::SpearThrower)), (1, 0));
        let left = first_pick(&mut w, m[5], &m[..6], vec![(Artifact::Bow, 2)]);
        assert!(left == [(Artifact::Bow, 2)], "others have no such claim");
    }

    // ---- The chief's seat ----

    /// A captain with nobody at their table, six sworn to them, and a patron
    /// who feeds three people and may be chief. The captain means business.
    fn rivals() -> (World, Vec<SimId>) {
        let (mut w, m) = world(16);
        follow_all(&mut w, &m[8..11], m[7]);
        for &id in &m[..7] {
            build(&mut w, id, 90.0);
        }
        for &id in &m[7..] {
            build(&mut w, id, 20.0);
        }
        form(&mut w, m[0], &m[1..7]);
        w.warbands[0].cohesion = 1.0;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 90.0);
        (w, m)
    }

    #[test]
    fn a_captain_without_clients_claims_an_empty_seat() {
        let took = |sworn: bool| {
            (0..40).any(|seed| {
                let (mut w, m) = rivals();
                w.rng = rand::SeedableRng::seed_from_u64(seed);
                if !sworn {
                    disband(&mut w, 0);
                }
                politics::politics_stage(&mut w);
                assert!(w.stats.claims == 1 && w.sim(m[0]).alive);
                if w.tribe.chief == Some(m[0]) {
                    assert_eq!(w.stats.warbands.warband_chiefs, 1);
                    assert_eq!(w.stats.warbands.warband_coups, 0, "there was nobody to drive out");
                    assert!(told(&w, ", leading a warband, took the chief's seat of the "));
                }
                w.tribe.chief == Some(m[0])
            })
        };
        assert!(took(true));
        assert!(!took(false), "nobody listens to someone with nobody behind them");
    }

    #[test]
    fn the_sworn_carry_their_captain_to_the_succession() {
        let won = |sworn: bool| {
            let mut cfg = bare(24);
            cfg.breakups = true;
            let (mut w, m) = alike(cfg, 42);
            w.activate(0);
            // The heir has the dead chief's network. The captain has none, but
            // most of the heir's grown people would rather fight for them.
            follow_all(&mut w, &m[1..12], m[0]);
            if sworn {
                w.sim_mut(m[12]).glory = 20.0;
                form(&mut w, m[12], &m[1..11]);
                w.warbands[0].cohesion = 1.0;
            }
            let f = Factions::build(&mut w);
            let winner = heirs::succeed(&mut w, &f, m[0]);
            f.release(&mut w);
            (winner == m[12], winner == m[0])
        };
        assert_eq!(won(false), (false, true));
        assert_eq!(won(true), (true, false));
    }

    #[test]
    fn captains_bring_down_civilian_chiefs() {
        let (mut taken, mut held) = (0, 0);
        for seed in 0..30 {
            let (mut w, m) = rivals();
            w.warband_rng = rand::SeedableRng::seed_from_u64(seed);
            w.tribe.chief = Some(m[7]);
            // Even one who eats at the chief's table.
            w.sim_mut(m[0]).patron = (seed % 2 == 0).then_some(m[7]);
            for month in 0..240 {
                w.month = month;
                if w.tribe.chief != Some(m[7]) || !w.sim(m[7]).alive || !w.sim(m[0]).alive {
                    break;
                }
                politics::politics_stage(&mut w);
            }
            if w.tribe.chief == Some(m[0]) {
                taken += 1;
                assert_eq!((w.stats.warbands.warband_coups, w.stats.warbands.warband_chiefs), (1, 1));
                assert!(told(&w, ", leading a warband, took the chief's seat of the "));
            } else {
                held += 1;
            }
        }
        assert!(taken > 2 * held, "taken {taken}, held {held}");
    }

    #[test]
    fn a_captain_who_cannot_fight_tries_nothing() {
        let tries = |laid_up: bool| {
            let mut tried = 0;
            for seed in 0..30 {
                let (mut w, m) = rivals();
                w.warband_rng = rand::SeedableRng::seed_from_u64(seed);
                w.sim_mut(m[0]).sits_out = laid_up;
                assert!(war_party(&w, m[0]).is_some(), "the others are enough of a warband either way");
                for month in 0..120 {
                    (w.month, w.tribe.chief) = (month, Some(m[7]));
                    if w.stats.challenges == 0 {
                        politics::politics_stage(&mut w);
                    }
                }
                tried += w.stats.challenges;
            }
            tried
        };
        assert!(tries(false) > 10);
        assert_eq!(tries(true), 0);
    }

    #[test]
    fn one_of_the_sworn_who_becomes_chief_leaves_the_warband() {
        let (mut w, m) = world(10);
        form(&mut w, m[0], &m[1..5]);
        follow_all(&mut w, &m[6..8], m[1]);
        w.tribe.chief = Some(m[9]);
        assert!(politics::seat_winner(&mut w, m[1]));
        assert_eq!((of(&w, m[1]), w.warbands[0].members.clone()), (None, vec![m[0], m[2], m[3], m[4]]));
        // A captain keeps theirs.
        assert!(politics::seat_winner(&mut w, m[0]));
        assert_eq!((led_by(&w, m[0]), w.warbands[0].members.len()), (Some(0), 4));
    }

    #[test]
    fn nobody_fights_twice_or_on_both_sides_in_a_contest() {
        let (mut rebelled, mut most) = (0, 0);
        for seed in 0..60 {
            let (mut w, m) = world(8);
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            // m2 follows the chief as m1 does, but lives at the table of m1.
            follow_all(&mut w, &m[1..3], m[0]);
            (w.sim_mut(m[2]).role, w.sim_mut(m[2]).retainer_of) = (Some(Role::Fighter), Some(m[1]));
            w.sim_mut(m[2]).traits.set(Trait::Loyalty, 100.0);
            let f = Factions::build(&mut w);
            let result = politics::contest(&mut w, &f, f.pos_of(m[0]).unwrap(), f.pos_of(m[1]).unwrap());
            rebelled += result.rebels.len();
            most = most.max(result.allies);
            f.release(&mut w);
        }
        assert!(rebelled > 10, "{rebelled}");
        assert_eq!(most, 1, "m2 is all there is");
        // Two who follow the same patron fight: neither is the other's ally.
        for seed in 0..60 {
            let (mut w, m) = world(8);
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            follow_all(&mut w, &m[1..3], m[0]);
            w.sim_mut(m[1]).traits.set(Trait::Loyalty, 100.0);
            let f = Factions::build(&mut w);
            let result = politics::contest(&mut w, &f, f.pos_of(m[1]).unwrap(), f.pos_of(m[2]).unwrap());
            assert!(result.rebels.is_empty() && result.allies == 0);
            f.release(&mut w);
        }
    }

    #[test]
    fn a_chief_with_a_warband_is_harder_to_shift() {
        let (mut w, m) = rivals();
        w.tribe.chief = Some(m[7]);
        let even = |w: &World| coup_chance(w, m[0], m[7], 100.0, 100.0);
        let civilian = even(&w);
        w.tribe.pays_to = Some(crate::tribute::Bond { to: 5, since: 0, paid: 0.0 });
        assert!((even(&w) / civilian - HUMILIATED).abs() < 1e-6, "the tribe resents a chief who pays tribute");
        w.tribe.pays_to = None;
        form(&mut w, m[7], &m[8..11]);
        assert!((civilian / even(&w) - CIVILIAN_CHIEF).abs() < 1e-6);
        assert!(coup_chance(&w, m[0], m[7], 150.0, 100.0) > 2.0 * even(&w));
        for &id in &m[2..7] {
            leave(&mut w, id);
        }
        assert_eq!(even(&w), 0.0, "one companion makes nobody a danger");
    }

    #[test]
    fn the_sworn_answer_their_captain_once_each() {
        let (mut w, m) = rivals();
        // m1 lives at the chief's table for pay, m2 merely follows them, m3 is loyal to a fault.
        w.sim_mut(m[1]).role = Some(Role::Fighter);
        w.sim_mut(m[1]).retainer_of = Some(m[7]);
        follow_all(&mut w, &m[1..4], m[7]);
        w.sim_mut(m[2]).traits.set(Trait::Loyalty, 10.0);
        w.sim_mut(m[3]).traits.set(Trait::Loyalty, 100.0);
        let f = Factions::build(&mut w);
        let at = f.pos_of(m[0]).unwrap();
        let mut came = [0; 7];
        for _ in 0..200 {
            let (mut ours, mut theirs) = (vec![m[4]], vec![m[1], m[2], m[3], m[8]]);
            rally(&mut w, &f, at, &mut ours, &mut theirs, &[m[7]]);
            assert!(ours.iter().all(|x| !theirs.contains(x)) && theirs.contains(&m[8]));
            for i in 1..7 {
                let times = ours.iter().filter(|&&x| x == m[i]).count();
                assert!(times <= 1);
                came[i] += times;
            }
        }
        assert_eq!((came[1], came[3], came[4]), (0, 0, 200), "{came:?}");
        assert!(came[2] > 150 && came[5] > 150, "{came:?}");
        f.release(&mut w);
    }

    // ---- Retainers ----

    #[test]
    fn hired_fighters_join_their_employers_warband_or_make_one() {
        let (mut w, m) = world(30);
        // A captain's fighter is sworn at once, and leaves any other warband.
        let ours = form(&mut w, m[0], &m[1..3]);
        let other = form(&mut w, m[5], &m[6..9]);
        specialists::take_on(&mut w, m[0], m[6], Role::Fighter);
        assert_eq!(of(&w, m[6]), Some(ours));
        assert!(w.warbands[ours].members.contains(&m[6]) && !w.warbands[other].members.contains(&m[6]));
        specialists::take_on(&mut w, m[0], m[9], Role::Smith);
        assert_eq!(of(&w, m[9]), None, "smiths don't fight");
        // Someone with one fighter has no warband; with two they do.
        specialists::take_on(&mut w, m[10], m[11], Role::Fighter);
        assert!(of(&w, m[10]).is_none() && of(&w, m[11]).is_none());
        specialists::take_on(&mut w, m[10], m[7], Role::Fighter);
        let guard = led_by(&w, m[10]).expect("a guard");
        assert_eq!(w.warbands[guard].members.len(), 3);
        assert!(comrades(&w, m[11], m[7]) && war_party(&w, m[10]) == Some(guard));
        // Not where they are sworn to someone else, are bound, or lead thieves.
        specialists::take_on(&mut w, m[8], m[12], Role::Fighter);
        specialists::take_on(&mut w, m[8], m[13], Role::Fighter);
        assert_eq!((of(&w, m[8]), of(&w, m[12])), (Some(other), None));
        w.sim_mut(m[14]).bound_until = 100;
        w.crews.push(crews::Crew { leader: m[17], members: vec![m[17]], founded: 0, jobs: 0, takings: 0.0, peak: 1, ended: None, run: false, dues: 0.0, bosses: 0, last: None });
        w.sim_mut(m[17]).crew = Some(0);
        for (boss, hired) in [(m[14], &m[15..17]), (m[17], &m[18..20])] {
            hired.iter().for_each(|&h| specialists::take_on(&mut w, boss, h, Role::Fighter));
            assert!(of(&w, boss).is_none() && hired.iter().all(|&h| of(&w, h).is_none()));
        }
        // A full warband takes nobody, and takes them once there is room.
        let sworn: Vec<SimId> = m[20..].iter().copied().take(MAX_BAND - w.warbands[ours].members.len()).collect();
        sworn.iter().for_each(|&x| swear(&mut w, ours, x));
        let late = m[29];
        assert!(of(&w, late).is_none());
        specialists::take_on(&mut w, m[0], late, Role::Fighter);
        assert!(of(&w, late).is_none() && w.warbands[ours].members.len() == MAX_BAND);
        leave(&mut w, sworn[0]);
        month(&mut w);
        assert_eq!(of(&w, late), Some(ours));
        // None of it without warbands.
        let (mut w, m) = world(10);
        w.cfg.warbands = false;
        m[1..4].iter().for_each(|&h| specialists::take_on(&mut w, m[0], h, Role::Fighter));
        assert!(w.warbands.is_empty() && w.sims.iter().all(|s| s.warband.is_none()));
    }

    #[test]
    fn a_captain_hires_their_own_companions() {
        let hired = |sworn: bool| {
            let mut cfg = bare(30);
            cfg.specialists = true;
            let (mut w, m) = alike(cfg, 6);
            w.activate(0);
            follow_all(&mut w, &m[1..], m[0]);
            (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
            w.sim_mut(m[0]).store = 500.0;
            build(&mut w, m[9], 100.0);
            if sworn {
                form(&mut w, m[0], &m[3..5]);
            }
            for _ in 0..200 {
                specialists::manage_retainers(&mut w);
                if m.iter().any(|&id| specialists::is_fighter(w.sim(id))) {
                    break;
                }
            }
            (m.iter().position(|&id| specialists::is_fighter(w.sim(id))).unwrap(), w, m)
        };
        assert_eq!(hired(false).0, 9, "others take the strongest");
        let (first, mut w, m) = hired(true);
        assert!(first == 3 || first == 4);
        // With nothing left to eat they lose their place, but not their comrades.
        w.sim_mut(m[0]).store = 0.0;
        specialists::manage_retainers(&mut w);
        assert!(w.sim(m[first]).role.is_none() && comrades(&w, m[first], m[0]));
        assert!(!w.seeking_work.iter().any(|x| x.1 == m[first]), "nor go looking elsewhere");
    }

    #[test]
    fn a_warband_raises_its_captains_rank() {
        let (mut w, m) = world(20);
        assert_eq!(rank(&w, m[0]), 0.0);
        form(&mut w, m[0], &m[1..3]);
        assert!((rank(&w, m[0]) - RANK).abs() < 1e-6 && rank(&w, m[1]) == 0.0);
        w.sim_mut(m[0]).glory = 1000.0;
        assert!((rank(&w, m[0]) - RANK - RANK_FAMOUS).abs() < 0.01);
        leave(&mut w, m[2]);
        assert_eq!(rank(&w, m[0]), 0.0);
    }

    // ---- Whole worlds ----

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there were warbands (at 4378958, with intelligence
        // in the place of food skill).
        // Taken again when faiths came to be reformed from within; without belief they had not changed.
        // Again when intelligence came to count toward breakthroughs.
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(11, 0, 0x0000_43a1), (5, 4, 0x02df_330c)] {
            let mut w = World::new(Config { years: 40, farming_tribes, warbands: false, bondage: false, castes: false, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
            let fresh = w.warband_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert!(w.warband_rng == fresh, "no draws");
            assert!(w.warbands.is_empty() && w.sims.iter().all(|s| s.warband.is_none() && s.glory == 0.0 && s.battles == 0));
            assert!(w.stats.yearly.iter().all(|y| (y.warbands, y.warband_warriors, y.warchiefs) == (0, 0, 0)));
        }
    }

    #[test]
    fn warbands_rise_in_a_whole_world_and_keep_their_books() {
        let mut w = World::new(Config { years: 60, farming_tribes: 4, ..Config::flat() }, 2);
        w.run();
        let t = &w.stats.warbands;
        assert!(t.formed > 0 && t.warband_raids > 0 && t.warband_chiefs > 0 && t.warband_spoils > 0.0, "{t:?}");
        assert!(t.warchief_months > 0 && t.warchief_months < t.chief_months && t.peak_size <= MAX_BAND as u32, "{t:?}");
        assert!(w.stats.yearly.iter().any(|y| y.warbands > 0 && y.warband_warriors >= 2 * y.warbands && y.warchiefs > 0));
        assert!(w.tribes.iter().any(|t| !t.members.is_empty()));
        for (b, band) in w.warbands.iter().enumerate() {
            if band.ended.is_some() {
                assert!(band.members.is_empty());
                continue;
            }
            assert!((2..=MAX_BAND).contains(&band.members.len()) && band.members.contains(&band.captain));
            assert!((0.0..=1.0).contains(&band.cohesion));
            let home = w.landed().find(|t| t.members.contains(&band.captain)).expect("captains live somewhere");
            // Whoever fell on the road this month is struck off with the next.
            for m in band.members.iter().filter(|&&m| w.sim(m).alive) {
                assert!(home.members.contains(m) && free_to_swear(&w, *m) && w.sim(*m).warband == Some(b as u32));
            }
        }
        for s in w.sims.iter().filter(|s| s.warband.is_some()) {
            assert!(w.warbands[s.warband.unwrap() as usize].members.contains(&s.id));
        }
        // And the same world comes out the same again.
        let mut again = World::new(Config { years: 60, farming_tribes: 4, ..Config::flat() }, 2);
        again.run();
        assert_eq!(again.fingerprint(), w.fingerprint());
    }
}
