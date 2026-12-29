//! Violence between people: grudges, beatings, killings and blood feuds.
//!
//! Nobody is born violent. A grudge comes from something that happened: a theft
//! that went unpunished, an unjust sentence, a beating, the death of a relative.
//! Ambition and hunger make people act on one. Kinship, loyalty, fear of the
//! judge and doubt about winning hold them back, and time wears it down.
//!
//! What happens inside a tribe can be judged like any other crime (see
//! `crime::answer_for`). Where nobody can judge, or the judge is unfair, the
//! grudge stays, and the dead's kin may take revenge themselves. That can be
//! answered in turn, so two families fight until someone pays, a shared boss
//! steps in, they move out of each other's reach, or the memory fades. The weaker
//! family may move away on purpose: to another camp, or out of the tribe.

use crate::breakaway::Way;
use crate::avengers;
use crate::civic;
use crate::camp;
use crate::combat;
use crate::crime::{self, Verdict};
use crate::culture;
use crate::genes::Trait;
use crate::guards;
use crate::life;
use crate::politics;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Monthly chance that someone of middling ambition acts on the strongest
/// grudge, with nothing to hold them back and an even fight ahead.
const RATE: f32 = 0.06;
/// How much likelier people are to act over a relative's death than over
/// anything else.
const BLOOD: f32 = 2.5;
/// The same against a relative of the one they are after, who is out of reach.
const KINSMAN: f32 = 0.3;
/// Share of a grudge left after a month, and of one against somebody who now
/// lives out of reach. A child forgets nothing until grown.
const MEMORY: f32 = 0.985;
const OUT_OF_SIGHT: f32 = 0.95;
/// A grudge weaker than this is let go.
const LET_GO: f32 = 0.05;
/// Chance that the loser dies, when it was about blood and when it wasn't.
const TO_KILL: f64 = 0.4;
const TO_HURT: f64 = 0.06;
/// Chance that someone who came along on the losing side dies.
const ALLY_DEATH: f64 = 0.05;
/// What a relative's death weighs, by how they died: murdered, killed in a
/// fair fight for power, put to death, or killed by another tribe.
const MURDERED: f32 = 1.0;
const FAIR_FIGHT: f32 = 0.35;
const SENTENCED: f32 = 0.35;
const ABROAD: f32 = 0.5;
/// What being beaten weighs, and what is left of a grudge after a beating given.
pub(crate) const BEATEN: f32 = 0.4;
pub(crate) const VENTED: f32 = 0.3;
/// How much a killing across a border sours relations.
const SOURED: f32 = 0.05;
/// Monthly chance that a shared boss ends a feud in a tribe that holds
/// together fully, and that a generous family offers blood money.
const MEDIATION: f32 = 0.1;
const BLOOD_MONEY: f32 = 0.05;
/// Monthly chance that a family hopelessly outmatched in a feud, with nobody to
/// judge between the two, gets out of the other's way over the gravest grudge.
/// Once both sides have struck, twice that.
const GET_AWAY: f32 = 0.06;
/// How much a boss who could still settle it holds them back.
const HOPE: f32 = 0.5;
/// Fewest adults who can leave a tribe, or be left.
const MIN_BAND: usize = 4;

/// What a grudge is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Robbed, and the thief got away with it.
    Robbed,
    /// Robbed of animals, and the thief got away with it.
    Rustled,
    /// Punished for nothing, or denied justice.
    Judged,
    /// Beaten, in a quarrel or a fight for power.
    Beaten,
    /// They wouldn't pay this boss to be left alone.
    Refused(SimId),
    /// They killed this person.
    Killed(SimId),
    /// They tried to murder them.
    Attempt,
    /// They carried this person off, for a ransom or to be sold.
    Carried(SimId),
    /// They cheated at a game, or never paid what they lost.
    Cheated,
    /// They never paid what they owed, never did what they were paid for, or took
    /// everything over a debt.
    Unpaid,
    /// They asked too much for a loan, or took a field over one (see `interest`).
    Usury,
    /// They kept grain back while others starved (see `speculation`).
    Hoarded,
    /// Their husband or wife paid for another's company, or took up with someone.
    Betrayed,
    /// They took up with their husband or wife.
    Affair,
    /// They feasted so as to outshine them at home (see `patronage`).
    Eclipsed,
    /// They turned them off their land, or gave it away (see `latifundia`).
    Dispossessed,
    /// They took the command of a host from them (see `generals`).
    Dismissed,
    /// They were thought to have brought a death or a loss on them by witchcraft (see `witchcraft`).
    Bewitched,
    /// They sit at court where they wanted to (see `honors`).
    PassedOver,
    /// They put them out of office.
    PutOut,
    /// They wouldn't let them come home in triumph.
    NoTriumph,
}

#[derive(Clone, Copy, Debug)]
pub struct Grudge {
    pub against: SimId,
    /// 0 to 1.
    pub weight: f32,
    pub cause: Cause,
    /// The feud it is part of, and which side bears it.
    pub feud: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeudEnd {
    /// A boss both sides answer to made them stop.
    Settled(SimId),
    /// One side paid for the lives it took.
    Paid,
    /// They ended up out of each other's reach.
    Apart,
    /// Nobody was left who cared, or nobody was left to hate.
    Faded,
}

/// Two families at each other's throats. Side 0 took the first revenge.
#[derive(Clone, Debug)]
pub struct Feud {
    pub started: u32,
    pub ended: Option<(u32, FeudEnd)>,
    /// Who took the first revenge, and on whom.
    pub sides: [SimId; 2],
    pub tribes: [u32; 2],
    /// Whose death it began with, if anyone's.
    pub over: Option<SimId>,
    /// Lives each side has lost, that first one included.
    pub deaths: [u32; 2],
    /// Attacks each side has made. It takes two sides to make a feud.
    pub blows: [u32; 2],
    /// Whether the tribe it began in had no chief.
    pub chiefless: bool,
    /// Everyone killed in it.
    pub dead: Vec<SimId>,
    /// Those of each side who fell going for the other.
    pub fell: [u32; 2],
    /// Whether a family has already moved camp over it.
    moved: bool,
    apart: bool,
}

impl Feud {
    pub fn answered(&self) -> bool {
        self.blows[0] > 0 && self.blows[1] > 0
    }
}

/// Someone holds something against someone else. A second offence adds to it.
pub fn resent(world: &mut World, who: SimId, against: SimId, weight: f32, cause: Cause) {
    let feud = world.feud_now;
    if !world.cfg.crime || who == against || !world.sim(who).alive || !world.sim(against).alive || weight < LET_GO {
        return;
    }
    let weight = weight * (1.0 - if social::close_kin(world.sim(who), world.sim(against)) { social::kin_bias(world.sim(who)) } else { 0.0 });
    // In a feud, whoever is hurt is on the other side from whoever struck.
    let feud = feud.map(|(f, striker)| (f, 1 - striker));
    let grudges = &mut world.holdings_mut(who).grudges;
    if let Some(g) = grudges.iter_mut().find(|g| g.against == against) {
        if weight >= g.weight || matches!(cause, Cause::Killed(_)) {
            g.cause = cause;
        }
        g.weight = (g.weight.max(weight) + 0.5 * g.weight.min(weight)).min(1.0);
        g.feud = feud.or(g.feud);
    } else if weight >= LET_GO {
        grudges.push(Grudge { against, weight, cause, feud });
    }
}

/// The dead's close kin, children included, hold it against whoever killed them,
/// as far as they care for kin.
pub fn mourn(world: &mut World, dead: SimId, killer: SimId, cause: DeathCause) {
    let weight = match cause {
        // Those killed as witches were innocent in the eyes of their own kin (see `witchcraft`).
        DeathCause::Violence | DeathCause::Murder | DeathCause::Witch => MURDERED,
        DeathCause::Challenge => FAIR_FIGHT,
        DeathCause::Punishment => SENTENCED,
        _ => ABROAD,
    };
    // `kin_of` leaves out the children who are still too young to act.
    let mut mourners = social::kin_of(world, dead);
    mourners.extend(world.sim(dead).children.iter().copied().filter(|&c| world.sim(c).is_born() && !world.sim(c).is_adult()));
    for k in mourners {
        let care = weight * social::kin_bias(world.sim(k));
        resent(world, k, killer, care, Cause::Killed(dead));
    }
}

/// Those with a grudge against someone in the active tribe may act on it.
pub fn violence_stage(world: &mut World) {
    if !world.cfg.crime {
        return;
    }
    let mut adults: Vec<SimId> =
        world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    adults.sort_unstable();
    world.stats.chief_months[world.tribe.chief.is_some() as usize] += adults.len() as u64;
    let band = crime::harshness_band(world);
    let mut watch = guards::Watch::default();
    for &id in &adults {
        if crate::living::is(world, id) {
            continue;
        }
        let Some((target, grudge, pull)) = quarry(world, id, &adults) else { continue };
        let hunger = world.sim(id).starvation.clamp(0.0, 1.0);
        let fear = if crime::judge(world, id, target).is_some() {
            (crime::seen_chance(world) + 0.3) * world.tribe.customs[culture::HARSHNESS]
        } else {
            0.0
        };
        let chance = pull * (1.0 + hunger) * (1.0 - crime::bond(world, id, target)) * (1.0 - fear).max(0.0) * watch.dares_openly(world, id, target);
        if !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        watch = guards::Watch::default();
        let before = world.stats.deaths[DeathCause::Violence as usize];
        if !strike(world, id, target, grudge, &adults, &adults, true) {
            continue;
        }
        world.stats.attacks_at_home[band] += 1;
        world.stats.killings[band] += world.stats.deaths[DeathCause::Violence as usize] - before;
    }
    make_peace(world, &adults);
    get_away(world, &adults);
}

/// After every tribe has had its month: revenge across borders, and time
/// wearing grudges down.
pub fn blood_stage(world: &mut World) {
    if !world.cfg.crime {
        return;
    }
    for t in 0..world.tribes.len() {
        let bearers: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&id| !world.sim(id).grudges.is_empty()).collect();
        for id in bearers {
            // The strongest grudge against someone who lives in another tribe.
            let s = world.sim(id);
            if !s.alive || !s.is_adult() || s.sits_out || s.is_bound(world.month) || crate::living::is(world, id) {
                continue;
            }
            let foe = |g: &&Grudge| {
                let f = world.sim(g.against);
                f.alive && f.is_adult() && !f.sits_out && camp::within_reach(world, id, g.against) && !world.tribes[t].members.contains(&g.against)
            };
            let Some(&grudge) = s.grudges.iter().filter(foe).max_by(|a, b| a.weight.total_cmp(&b.weight)) else { continue };
            let target = grudge.against;
            let Some(b) = world.tribes.iter().position(|x| x.members.contains(&target)) else { continue };
            let chance = urge(world, id, target, grudge.weight * blood(&grudge)) * (1.0 - crime::bond(world, id, target)) * guards::dares_abroad(world, id, target);
            if !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                continue;
            }
            let before = world.stats.deaths[DeathCause::Violence as usize];
            let (ours, theirs) = (grown(world, t), grown(world, b));
            if !strike(world, id, target, grudge, &ours, &theirs, false) {
                continue;
            }
            abroad(world, t, b, before);
        }
    }
    for t in 0..world.tribes.len() {
        if world.tribes[t].members.iter().any(|&id| !world.sim(id).alive) {
            world.activate(t);
            life::handle_deaths(world);
            world.activate(t);
        }
    }
    fade(world);
}

fn abroad(world: &mut World, t: usize, b: usize, before: u32) {
    world.stats.attacks_abroad += 1;
    let killed = world.stats.deaths[DeathCause::Violence as usize] - before;
    world.stats.killings_abroad += killed;
    if killed > 0 {
        let (x, y) = (world.tribes[t].id, world.tribes[b].id);
        world.shift_relation(x, y, -SOURED);
    }
}

/// A quarrel in plain sight in another people's camp. As in blood_stage,
/// neither tribe is active and neither chief sits in judgment.
pub(crate) fn quarrel(world: &mut World, id: SimId, x: SimId, outcome: Option<Outcome>) {
    let t = world.tribe_index(world.sim(id).tribe).unwrap();
    let b = world.tribe_index(world.sim(x).tribe).unwrap();
    let before = world.stats.deaths[DeathCause::Violence as usize];
    let grudge = Grudge { against: x, weight: BEATEN, cause: Cause::Beaten, feud: None };
    resolve(world, id, x, grudge, (&[], &[]), false, outcome);
    if !world.sim(x).alive { mourn(world, x, id, DeathCause::Violence); }
    abroad(world, t, b, before);
}

pub(crate) fn waylaid(world: &mut World, foe: SimId, visitor: SimId) -> bool {
    let weight = world.sim(foe).grudges.iter().filter(|g| g.against == visitor).map(|g| g.weight).fold(1.0, f32::max);
    let chance = urge(world, foe, visitor, weight) * guards::dares_abroad(world, foe, visitor);
    if !world.living_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) { return false; }
    quarrel(world, foe, visitor, None);
    true
}

fn grown(world: &World, t: usize) -> Vec<SimId> {
    world.tribes[t].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect()
}

/// Whom someone would go for in their own tribe: the one they resent most, or
/// if that person killed a relative and is out of reach, a relative of theirs.
fn quarry(world: &World, id: SimId, adults: &[SimId]) -> Option<(SimId, Grudge, f32)> {
    let s = world.sim(id);
    if s.grudges.is_empty() || !s.alive || s.sits_out || s.is_bound(world.month) {
        return None;
    }
    let open = |x: SimId| {
        let f = world.sim(x);
        x != id && f.alive && !f.sits_out && adults.binary_search(&x).is_ok() && camp::within_reach(world, id, x)
    };
    let mut best: Option<(SimId, Grudge, f32)> = None;
    for &g in &s.grudges {
        let (target, weight) = if open(g.against) {
            (g.against, g.weight * blood(&g))
        } else if matches!(g.cause, Cause::Killed(_)) && world.sim(g.against).alive {
            let kin = social::kin_of(world, g.against).into_iter().find(|&k| open(k) && !social::close_kin(s, world.sim(k)));
            let Some(k) = kin else { continue };
            (k, g.weight * blood(&g) * KINSMAN)
        } else {
            continue;
        };
        let pull = urge(world, id, target, weight);
        if best.as_ref().is_none_or(|b| pull > b.2) {
            best = Some((target, g, pull));
        }
    }
    best
}

/// Whether a grudge is about blood, or part of a feud.
pub(crate) fn over_blood(g: &Grudge) -> bool {
    matches!(g.cause, Cause::Killed(_)) || g.feud.is_some()
}

fn blood(g: &Grudge) -> f32 {
    if matches!(g.cause, Cause::Killed(_)) { BLOOD } else { 1.0 }
}

/// Monthly chance someone acts on a grudge, before what holds them back.
fn urge(world: &World, id: SimId, target: SimId, weight: f32) -> f32 {
    let (s, f) = (world.sim(id), world.sim(target));
    let (own, other) = (s.combat_power(world), f.combat_power(world));
    let nerve = 2.0 * own / (own + other).max(1.0);
    RATE * weight * (0.5 + s.t(Trait::Ambition) / 100.0) * nerve
}

/// Who comes along: close kin, and clients out of loyalty. Anyone related to
/// both sides stays out of it.
fn side(world: &mut World, leader: SimId, foe: SimId, from: &[SimId]) -> Vec<SimId> {
    let mut joined = Vec::new();
    let solidarity = social::solidarity_in(world.own_people(leader));
    for &x in from {
        let (s, l) = (world.sim(x), world.sim(leader));
        if x == leader || x == foe || crate::living::is(world, x) || !s.alive || s.sits_out || social::close_kin(s, world.sim(foe)) {
            continue;
        }
        let kin = social::close_kin(s, l);
        let client = s.patron == Some(leader) && !s.is_bound(world.month);
        if !(kin || client) || !camp::within_reach(world, leader, x) {
            continue;
        }
        let chance = if kin { social::kin_join_chance_at(s, solidarity) } else { 0.5 * s.t(Trait::Loyalty) / 100.0 * solidarity };
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            joined.push(x);
        }
    }
    joined
}

/// What those who came along add to someone's roll, as far as the custom of their people lets them fight.
fn backing(world: &World, leader: SimId, side: &[SimId]) -> f32 {
    let division = world.own_people(leader).customs[culture::DIVISION];
    side.iter().map(|&a| social::fighting_power(world, world.sim(a), division)).sum::<f32>() / politics::POWER_PER_ROLL_BONUS
}

/// Someone goes for another: alone, or once too many have died of that, with their kin
/// if there are enough of them (see `avengers`). Whether anybody went.
fn strike(world: &mut World, id: SimId, target: SimId, grudge: Grudge, ours: &[SimId], theirs: &[SimId], home: bool) -> bool {
    if avengers::thinks_again(world, id, target, &grudge) {
        return avengers::call(world, id, target, grudge, ours, theirs, home);
    }
    attack(world, id, target, grudge, ours, theirs, home);
    true
}

/// One person goes for another. Over blood, both bring their people and mean
/// to kill; over anything else it is one against one.
pub(crate) fn attack(world: &mut World, id: SimId, target: SimId, grudge: Grudge, ours: &[SimId], theirs: &[SimId], home: bool) {
    resolve(world, id, target, grudge, (ours, theirs), home, None);
}

/// A challenge has already settled who held the ground. A victor who yields
/// no quarter settles the other question too.
pub(crate) struct Outcome {
    pub held: bool,
    pub killed: Option<bool>,
}

pub(crate) fn resolve(world: &mut World, id: SimId, target: SimId, grudge: Grudge, (ours, theirs): (&[SimId], &[SimId]), home: bool, outcome: Option<Outcome>) {
    // A quarrel in a tavern or a debt to collect cannot make this choice for them either.
    if world.is_stepping() && crate::living::is(world, id) {
        return;
    }
    let vengeance = over_blood(&grudge);
    world.holdings_mut(id).attacks += 1;
    let current = vengeance.then(|| take_up(world, id, target, grudge));
    let (with, against) = if vengeance { (side(world, id, target, ours), side(world, target, id, theirs)) } else { (vec![], vec![]) };
    let (own, other) = (backing(world, id, &with), backing(world, target, &against) + guards::stands(world, target, id));
    let held = outcome.as_ref().map_or_else(|| combat::duel_with_backing(&world.sims[target as usize], other, &world.sims[id as usize], own, &mut world.rng), |o| o.held);
    let (winner, loser, beaten) = if held { (target, id, with) } else { (id, target, against) };
    let killed = outcome.and_then(|o| o.killed).unwrap_or_else(|| world.rng.gen_bool(if vengeance { TO_KILL } else { TO_HURT } * crate::lifetimes::mortal(world)));
    // From here on, grudges belong to the feud: against whichever side won.
    world.feud_now = current.map(|(f, s)| (f, if held { 1 - s } else { s }));
    let mark = world.chronicle.len();
    if killed {
        let why = if held { ", who had come for them".to_string() } else { reason(world, id, target, grudge) };
        if held {
            guards::fell(world, loser, guards::End::Attacking);
        }
        kill(world, loser, winner, vengeance || held, why);
    } else {
        world.holdings_mut(loser).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
        if !held {
            resent(world, loser, winner, BEATEN, Cause::Beaten);
        }
    }
    // Those who came for blood and never went home.
    let came = current.filter(|_| held);
    if let Some(side) = came.filter(|_| killed) {
        avengers::fell(world, side, winner);
        world.stats.avengers.fell_alone += 1;
    }
    for ally in beaten {
        if world.rng.gen_bool(ALLY_DEATH * crate::lifetimes::mortal(world)) {
            guards::fell(world, ally, if held { guards::End::Attacking } else { guards::End::Clash });
            kill(world, ally, winner, true, format!(", who had stood by {}", person(loser)));
            if let Some(side) = came {
                avengers::fell(world, side, winner);
                world.stats.avengers.fell_alone += 1;
            }
        }
    }
    world.feud_now = None;
    if !held {
        let g = world.holdings_mut(id).grudges.iter_mut().find(|g| g.against == grudge.against);
        if let Some(g) = g {
            g.weight *= if killed { 0.0 } else { VENTED };
        }
        if home {
            aftermath(world, ours, id, target, vengeance, mark);
        }
    }
    if vengeance && world.chronicle.len() > mark {
        for e in &mut world.chronicle[mark..] {
            (e.kind, e.rank, e.feud) = (ChronicleKind::Feud, 2, current.map(|c| c.0));
        }
    }
}

/// The attack is judged, if anyone can. Whom the dead's kin blame depends on
/// what came out.
pub(crate) fn aftermath(world: &mut World, adults: &[SimId], id: SimId, target: SimId, open: bool, mark: usize) {
    let killed = !world.sim(target).alive;
    let found = killed && !open && guards::rules(world, target) && guards::finds_out(world, target, id, &[], false);
    let (blamed, verdict) = crime::answer_for(world, adults, id, target, open || found);
    let Some(blamed) = blamed else {
        world.stats.unsolved += 1;
        if let Some(e) = world.chronicle.get_mut(mark) {
            e.text += ". Nobody ever learned who did it";
        }
        return;
    };
    if killed && !open {
        mourn(world, target, blamed, DeathCause::Violence);
        if let Some(e) = world.chronicle.get_mut(mark) {
            e.rank = 2;
            if blamed != id {
                e.text += &format!(". The blame fell on {}", person(blamed));
            }
        }
    }
    if let Some(v) = verdict { v.then(world, move |world, v| {
        if v != Verdict::Convicted { return; }
        let mut wronged = social::kin_of(world, target);
        wronged.push(target);
        for k in wronged {
            crime::satisfied(world, k, blamed);
        }
    }); }
}

/// Kill someone in a quarrel. If it isn't `known` who did it, the kin have
/// nobody to blame yet. The chronicle knows better.
pub(crate) fn kill(world: &mut World, id: SimId, killer: SimId, known: bool, why: String) {
    if !world.sim(id).alive {
        return;
    }
    if let Some((f, s)) = world.feud_now {
        world.feuds[f].deaths[1 - s] += 1;
        world.feuds[f].dead.push(id);
    }
    world.kill_by(id, DeathCause::Violence, known.then_some(killer), None);
    // Done in secret it is murder, and the chronicle names who did it.
    if !known {
        crate::epithets::slain(world, id, DeathCause::Murder, killer);
    }
    if let Some(e) = world.chronicle.last_mut() {
        e.text = format!("{} killed {}{why}", person(killer), person(id));
    }
}

/// Why someone was killed, as the end of the sentence "X killed Y".
fn reason(world: &World, id: SimId, target: SimId, grudge: Grudge) -> String {
    match grudge.cause {
        Cause::Robbed => " over a theft that went unpunished".to_string(),
        Cause::Rustled => " over stolen animals".to_string(),
        Cause::Judged => " over an injustice".to_string(),
        Cause::Eclipsed => " over who stood first".to_string(),
        Cause::Dispossessed => " over land that was theirs".to_string(),
        Cause::Dismissed => " for taking their command from them".to_string(),
        Cause::Bewitched => ", whom they blamed for a curse".to_string(),
        Cause::PassedOver => " over a place at court".to_string(),
        Cause::PutOut => " for putting them out of office".to_string(),
        Cause::NoTriumph => " over a triumph they were refused".to_string(),
        Cause::Beaten => " in return for a beating".to_string(),
        Cause::Attempt => ", who had tried to murder them".to_string(),
        Cause::Carried(who) => format!(" for carrying off {}", person(who)),
        Cause::Cheated => " over a game".to_string(),
        Cause::Unpaid => " over a debt".to_string(),
        Cause::Usury => " over what they had asked for a loan".to_string(),
        Cause::Hoarded => ", who had kept back grain while others starved".to_string(),
        Cause::Betrayed | Cause::Affair => " out of jealousy".to_string(),
        Cause::Refused(boss) => format!(", who would not pay {}", person(boss)),
        Cause::Killed(dead) => {
            let kin = relation(world, id, dead).map_or_else(String::new, |r| format!("{r} "));
            let whose = if grudge.against == target { String::new() } else { format!(", whom {} had killed", person(grudge.against)) };
            format!(" to avenge {kin}{}{whose}", person(dead))
        }
    }
}

/// What someone was to someone: "his mother".
pub(crate) fn relation(world: &World, who: SimId, other: SimId) -> Option<String> {
    let (w, o) = (world.sim(who), world.sim(other));
    let pick = |f: &'static str, m: &'static str| if o.is_female() { f } else { m };
    let what = if w.mother == Some(other) || w.father == Some(other) {
        pick("mother", "father")
    } else if o.mother == Some(who) || o.father == Some(who) {
        pick("daughter", "son")
    } else if w.mother.is_some() && w.mother == o.mother {
        pick("sister", "brother")
    } else if w.partner == Some(other) || o.partner == Some(who) || w.wives.contains(&other) {
        pick("wife", "husband")
    } else {
        return None;
    };
    Some(format!("{} {what}", if w.is_female() { "her" } else { "his" }))
}

/// Strike a blow in the feud a grudge belongs to, or begin one. Returns the
/// feud and the striker's side.
pub(crate) fn take_up(world: &mut World, id: SimId, target: SimId, grudge: Grudge) -> (usize, usize) {
    world.stats.vengeance += 1;
    if let Some((f, s)) = grudge.feud.filter(|&(f, _)| world.feuds[f].ended.is_none()) {
        let first = !world.feuds[f].answered();
        world.feuds[f].blows[s] += 1;
        if first && world.feuds[f].answered() {
            let [a, b] = world.feuds[f].sides;
            let tribe = world.feuds[f].tribes[0];
            world.chronicle(ChronicleKind::Feud, 2, tribe, format!("The kin of {} struck back at those of {}: it was a feud now", person(b), person(a)));
            world.chronicle.last_mut().expect("just added").feud = Some(f);
        }
        return (f, s);
    }
    let home = |id: SimId| world.tribe_of_sim(id).unwrap_or(world.tribe.id);
    let over = if let Cause::Killed(d) = grudge.cause { Some(d) } else { None };
    world.feuds.push(Feud {
        started: world.month,
        ended: None,
        sides: [id, target],
        tribes: [home(id), home(target)],
        over,
        deaths: [over.is_some() as u32, 0],
        blows: [1, 0],
        chiefless: world.tribe.chief.is_none() && world.tribe.id != u32::MAX,
        dead: over.into_iter().collect(),
        fell: [0, 0],
        moved: false,
        apart: false,
    });
    let f = world.feuds.len() - 1;
    // Everyone who mourns the same death is on the same side.
    if let Some(dead) = over {
        let kin = social::kin_of(world, dead);
        for k in kin.into_iter().chain([id]) {
            for g in world.holdings_mut(k).grudges.iter_mut().filter(|g| g.cause == Cause::Killed(dead)) {
                g.feud = g.feud.or(Some((f, 0)));
            }
        }
    }
    (f, 0)
}

/// Feuds inside the active tribe may be settled: by a boss both sides answer
/// to, or by the side that has taken more lives paying for them.
fn make_peace(world: &mut World, adults: &[SimId]) {
    let mut tried: Vec<usize> = Vec::new();
    for &id in adults {
        for g in world.sim(id).grudges.clone() {
            let Some((f, s)) = g.feud.filter(|&(f, _)| world.feuds[f].ended.is_none() && !tried.contains(&f)) else { continue };
            if !world.sim(id).alive || !world.sim(g.against).alive || adults.binary_search(&g.against).is_err() {
                continue;
            }
            tried.push(f);
            let boss = crime::judge(world, id, g.against).filter(|&b| b != id && b != g.against);
            if let Some(boss) = boss
                && world.rng.gen_bool((MEDIATION * world.tribe.cohesion * civic::summoned(world)).clamp(0.0, 1.0) as f64)
            {
                world.holdings_mut(boss).prestige += 1.0;
                end(world, f, FeudEnd::Settled(boss));
                continue;
            }
            // Side `s` has lost more than it took, so the others owe it.
            let deaths = world.feuds[f].deaths;
            let owed = deaths[s].saturating_sub(deaths[1 - s]) as f32 * crime::BLOOD_PRICE;
            let (payer, payee) = (crate::household::larder(world, g.against), crate::household::larder(world, id));
            if owed <= 0.0 || payer == payee || world.sim(payer).store < owed {
                continue;
            }
            let willing = BLOOD_MONEY * world.sim(g.against).t(Trait::Generosity) / 100.0 * 2.0 * civic::wergild(world);
            if world.rng.gen_bool(willing.clamp(0.0, 1.0) as f64) {
                pay_blood(world, f, g.against, (payer, payee), owed);
            }
        }
    }
}

/// Whoever feeds someone pays for the lives they and theirs took, and that is the end of it.
pub(crate) fn pay_blood(world: &mut World, f: usize, guilty: SimId, (payer, payee): (SimId, SimId), sum: f32) {
    world.holdings_mut(payer).store -= sum;
    world.holdings_mut(payee).store += sum;
    world.holdings_mut(guilty).debt += if world.cfg.household_stores || payer == guilty { 0.0 } else { sum };
    world.stats.civic.settled += world.tribe.arts.law.is_some() as u32;
    end(world, f, FeudEnd::Paid);
}

/// Those who would go with someone: close kin and their own clients, with
/// spouses, but nobody tied to the family they are up against.
fn family(world: &World, id: SimId, foe: SimId, adults: &[SimId]) -> Vec<SimId> {
    let bound_to_foe = |x: SimId| x == foe || social::close_kin(world.sim(x), world.sim(foe));
    let mut all = vec![id];
    for &x in adults {
        let s = world.sim(x);
        if x != id && s.alive && !bound_to_foe(x) && (s.patron == Some(id) || social::close_kin(s, world.sim(id))) {
            all.push(x);
        }
    }
    let mut i = 0;
    while i < all.len() {
        for p in crate::marriage::spouses(world.sim(all[i])) {
            if world.sim(p).alive && adults.binary_search(&p).is_ok() && !bound_to_foe(p) && !all.contains(&p) {
                all.push(p);
            }
        }
        i += 1;
    }
    all
}

/// The weaker family in a feud may get out of the other's way: to a camp out
/// of reach, or if there is none, or that didn't help, out of the tribe.
fn get_away(world: &mut World, adults: &[SimId]) {
    let mut tried: Vec<usize> = Vec::new();
    for &id in adults {
        for g in world.sim(id).grudges.clone() {
            let Some((f, _)) = g.feud.filter(|&(f, _)| world.feuds[f].ended.is_none() && !tried.contains(&f)) else { continue };
            let foe = g.against;
            if !world.sim(id).alive || !world.sim(foe).alive || adults.binary_search(&foe).is_err() || !camp::within_reach(world, id, foe) {
                continue;
            }
            tried.push(f);
            let (ours, theirs) = (family(world, id, foe, adults), family(world, foe, id, adults));
            let division = world.tribe.customs[culture::DIVISION];
            let power = |x: &[SimId]| x.iter().map(|&a| social::fighting_power(world, world.sim(a), division)).sum::<f32>();
            let (own, other) = (power(&ours), power(&theirs));
            let (weaker, from, party) = if own <= other { (id, foe, ours) } else { (foe, id, theirs) };
            // Nobody drives out the chief's own family.
            if world.tribe.chief.is_some_and(|c| party.contains(&c)) {
                continue;
            }
            let odds = own.max(other) / (own + other).max(1.0);
            let hope = if crime::judge(world, id, foe).or(crime::judge(world, foe, id)).is_some() { HOPE } else { 1.0 };
            let danger = if world.feuds[f].answered() { 2.0 } else { 1.0 };
            if !world.rng.gen_bool((GET_AWAY * g.weight * odds * hope * danger).clamp(0.0, 1.0) as f64) {
                continue;
            }
            if !world.feuds[f].moved && camp::flee(world, &party, from) {
                world.feuds[f].moved = true;
                world.stats.feud_moves += 1;
                tell(world, f, 1, format!("{} moved camp with their family, out of reach of the kin of {}", person(weaker), person(from)));
            } else if leave(world, weaker, from, &party) {
                world.stats.feud_splits += 1;
                tell(world, f, 2, format!("{} led their family out of the {}, away from the kin of {}", person(weaker), people(world.tribe.id), person(from)));
                // Who is left has changed; the rest can wait a month.
                return;
            }
        }
    }
}

fn tell(world: &mut World, f: usize, rank: u8, text: String) {
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Feud, rank, tribe, text);
    world.chronicle.last_mut().expect("just added").feud = Some(f);
}

/// A family leaves to found a tribe of its own, if it is large enough and
/// leaves enough behind.
fn leave(world: &mut World, head: SimId, foe: SimId, party: &[SimId]) -> bool {
    let f = social::Factions::build(world);
    let leaders: Vec<usize> = std::iter::once(head).chain(party.iter().copied().filter(|&x| x != head)).filter_map(|x| f.pos_of(x)).collect();
    // Followings of followings come along; not if that brings the enemy too.
    let with_foe = f.pos_of(foe).is_none_or(|x| leaders.iter().any(|&l| l == x || f.is_below(x, l)));
    let (going, staying) = social::split_adult_counts(world, &f, &leaders);
    let goes = !with_foe && going >= MIN_BAND && staying >= MIN_BAND && crate::realms::would_leave(world, &f, &leaders) && crate::breakaway::way_out(world, &f, &leaders) == Way::Open;
    if goes {
        social::split(world, &f, &leaders);
    }
    f.release(world);
    goes
}

/// Whether two groups have an open feud between them.
pub fn at_feud(world: &World, a: &[SimId], b: &[SimId]) -> bool {
    let bears = |x: &[SimId], y: &[SimId]| {
        x.iter().any(|&id| world.sim(id).grudges.iter().any(|g| g.feud.is_some_and(|(f, _)| world.feuds[f].ended.is_none()) && y.contains(&g.against)))
    };
    bears(a, b) || bears(b, a)
}

/// Everyone alive in a tribe, those founding one this month included.
fn everyone(world: &World) -> Vec<SimId> {
    let tribes = world.tribes.iter().chain(&world.new_tribes);
    tribes.flat_map(|t| &t.members).chain(&world.tribe.members).copied().collect()
}

/// A feud is over, and with it every grudge that was part of it.
pub(crate) fn end(world: &mut World, f: usize, how: FeudEnd) {
    for id in everyone(world) {
        world.holdings_mut(id).grudges.retain(|g| g.feud.is_none_or(|(x, _)| x != f));
    }
    let feud = &mut world.feuds[f];
    feud.ended = Some((world.month, how));
    if !feud.answered() {
        return;
    }
    let ([a, b], tribe) = (feud.sides.map(person), feud.tribes[0]);
    let text = match how {
        FeudEnd::Settled(boss) => format!("{} made the kin of {a} and {b} end their feud", person(boss)),
        FeudEnd::Paid => format!("Blood money ended the feud between the kin of {a} and {b}"),
        FeudEnd::Apart => format!("The kin of {a} and {b} had moved apart, and their feud died out"),
        FeudEnd::Faded => format!("The feud between the kin of {a} and {b} was let rest"),
    };
    world.chronicle(ChronicleKind::Feud, 2, tribe, text);
    world.chronicle.last_mut().expect("just added").feud = Some(f);
}

/// Grudges wear off, sooner against someone who is out of reach, and die with
/// whoever they were against. A feud nobody carries on any more is over.
fn fade(world: &mut World) {
    let mut alive = vec![(false, true); world.feuds.len()];
    for id in everyone(world) {
        if world.sim(id).grudges.is_empty() {
            continue;
        }
        let mut grudges = std::mem::take(&mut world.holdings_mut(id).grudges);
        let grown = world.sim(id).is_adult();
        grudges.retain_mut(|g| {
            let near = camp::within_reach(world, id, g.against);
            if grown {
                g.weight *= if near { MEMORY } else { OUT_OF_SIGHT };
            }
            let keep = g.weight >= LET_GO && world.sim(g.against).alive;
            if let (true, Some((f, _))) = (keep, g.feud) {
                alive[f] = (true, alive[f].1 && !near);
            }
            keep
        });
        world.holdings_mut(id).grudges = grudges;
    }
    for (f, (carried, apart)) in alive.into_iter().enumerate() {
        if world.feuds[f].ended.is_some() {
            continue;
        }
        if carried {
            world.feuds[f].apart = apart;
        } else {
            let how = if world.feuds[f].apart { FeudEnd::Apart } else { FeudEnd::Faded };
            end(world, f, how);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::sim::Sim;
    use crate::world::Config;

    /// Unrelated, content adults with middling traits, each their own head.
    fn world_of(people: u32, seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { capacity: 300.0, starting_population: people, crime: true, spoilage: 0.0, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    fn holding(w: &mut World, who: SimId, against: SimId, cause: Cause) -> Grudge {
        resent(w, who, against, 1.0, cause);
        *w.sim(who).grudges.iter().find(|g| g.against == against).expect("a grudge")
    }

    /// Attack over and over in fresh worlds until `done` is satisfied.
    fn until(cause: impl Fn(&[SimId]) -> Cause, setup: impl Fn(&mut World, &[SimId]), done: impl Fn(&World, &[SimId]) -> bool) -> (World, Vec<SimId>) {
        for seed in 0..500 {
            let (mut w, m) = world_of(8, seed);
            setup(&mut w, &m);
            let g = holding(&mut w, m[0], m[1], cause(&m));
            attack(&mut w, m[0], m[1], g, &m, &m, true);
            if done(&w, &m) {
                return (w, m);
            }
        }
        panic!("never happened");
    }

    fn share(world: &mut World, m: &[SimId], change: impl Fn(&mut Sim)) -> f32 {
        change(world.sim_mut(m[0]));
        let (target, _, pull) = quarry(world, m[0], m).expect("someone to go for");
        pull * (1.0 - crime::bond(world, m[0], target))
    }

    #[test]
    fn whoever_is_played_does_not_join_a_patrons_quarrel() {
        let (mut w, m) = world_of(4, 1);
        w.sim_mut(m[1]).patron = Some(m[0]);
        crate::living::play_here(&mut w, m[1]);
        for _ in 0..100 { assert!(side(&mut w, m[0], m[2], &m).is_empty()); }
    }

    #[test]
    fn ambition_drives_violence_and_loyalty_kinship_and_weakness_hold_it_back() {
        let (mut w, m) = world_of(4, 1);
        assert!(quarry(&w, m[0], &m).is_none(), "nobody attacks without a reason");
        holding(&mut w, m[0], m[1], Cause::Robbed);
        let usual = share(&mut w, &m, |_| {});
        assert!(share(&mut w, &m, |s| s.traits.set(Trait::Ambition, 100.0)) > usual);
        assert!(share(&mut w, &m, |s| (s.traits.set(Trait::Ambition, 50.0), s.traits.set(Trait::Strength, 5.0)).0) < usual);
        assert!(share(&mut w, &m, |s| (s.traits.set(Trait::Strength, 50.0), s.patron = Some(m[1])).0) < usual);
        w.sim_mut(m[0]).sits_out = true;
        assert!(quarry(&w, m[0], &m).is_none(), "nor with a newborn");
        w.sim_mut(m[0]).sits_out = false;
        w.sim_mut(m[1]).sits_out = true;
        assert!(quarry(&w, m[0], &m).is_none(), "nor someone with a newborn");
        // Kin bear weaker grudges.
        w.sim_mut(m[3]).mother = Some(m[2]);
        assert!(holding(&mut w, m[3], m[2], Cause::Robbed).weight < 1.0);
    }

    #[test]
    fn a_harsh_judge_deters() {
        let attacks = |harshness: f32| {
            let mut n = 0;
            for seed in 0..300 {
                let (mut w, m) = world_of(6, seed);
                w.tribe.chief = Some(m[5]);
                w.tribe.customs[culture::HARSHNESS] = harshness;
                holding(&mut w, m[0], m[1], Cause::Robbed);
                for _ in 0..6 {
                    violence_stage(&mut w);
                }
                n += w.stats.attacks_at_home.iter().sum::<u32>();
            }
            n
        };
        let (mild, harsh) = (attacks(0.0), attacks(1.0));
        assert!(harsh * 2 < mild, "{harsh} against {mild}");
    }

    #[test]
    fn the_dead_are_mourned_by_kin_and_their_children_remember() {
        let (mut w, m) = world_of(5, 1);
        w.sim_mut(m[2]).mother = Some(m[1]);
        w.sim_mut(m[1]).children = vec![m[2], m[3]];
        w.sim_mut(m[3]).age = 60;
        w.kill_by(m[1], DeathCause::Violence, Some(m[0]), None);
        for k in [m[2], m[3]] {
            assert!(matches!(w.sim(k).grudges[..], [Grudge { against, cause: Cause::Killed(d), .. }] if against == m[0] && d == m[1]));
        }
        assert!(w.sim(m[4]).grudges.is_empty());
        // Time wears a grown child's grudge down, not a small one's.
        w.activate(0);
        fade(&mut w);
        assert!(w.sim(m[2]).grudges[0].weight < w.sim(m[3]).grudges[0].weight);
        // It dies with the one it was against.
        w.kill(m[0], DeathCause::OldAge);
        fade(&mut w);
        assert!(w.sim(m[2]).grudges.is_empty() && w.sim(m[3]).grudges.is_empty());
    }

    #[test]
    fn a_murder_is_judged_and_blamed_on_someone() {
        let (w, m) = until(|_| Cause::Robbed, |w, m| w.tribe.chief = Some(m[5]), |w, m| !w.sim(m[1]).alive);
        assert_eq!(w.sim(m[1]).death, Some(DeathCause::Violence));
        assert!(w.stats.accusations == 1 && w.stats.judged_by_chief == 1);
        assert!(w.feuds.is_empty(), "a quarrel is not a feud");
        assert!(w.chronicle.iter().any(|e| e.text.contains(&person(m[0])) && e.text.contains(&person(m[1]))));
    }

    #[test]
    fn revenge_for_blood_begins_a_feud_that_can_be_answered_and_kin_join_in() {
        let setup = |w: &mut World, m: &[SimId]| {
            // m[2] is the target's child, m[3] the avenger's, and both would stand by them.
            w.sim_mut(m[2]).mother = Some(m[1]);
            w.sim_mut(m[1]).children = vec![m[2]];
            w.sim_mut(m[3]).mother = Some(m[0]);
            w.sim_mut(m[0]).children = vec![m[3]];
            for &k in &m[2..4] {
                w.sim_mut(k).traits.set(Trait::Loyalty, 100.0);
                w.sim_mut(k).traits.set(Trait::KinPreference, 100.0);
            }
            w.sim_mut(m[4]).alive = false;
        };
        let (mut w, m) = until(|m| Cause::Killed(m[4]), setup, |w, m| !w.sim(m[1]).alive && w.sim(m[2]).alive && w.sim(m[0]).alive);
        assert_eq!(w.feuds.len(), 1);
        assert!(!w.feuds[0].answered());
        assert_eq!(w.feuds[0].deaths, [1, 1]);
        assert_eq!(w.stats.without_judge, 1, "nobody could judge it");
        let g = w.sim(m[2]).grudges[0];
        assert_eq!((g.against, g.feud), (m[0], Some((0, 1))));
        assert_eq!(side(&mut w, m[0], m[1], &m), vec![m[3]], "kin join, strangers don't");
        // The child strikes back.
        attack(&mut w, m[2], m[0], g, &m, &m, true);
        assert_eq!(w.feuds.len(), 1, "it is the same feud");
        assert!(w.feuds[0].answered());
    }

    #[test]
    fn a_shared_boss_blood_money_and_forgetting_end_feuds() {
        // m[0] avenged m[4] on m[1], whose kin m[2] is now after m[0].
        let feud = || {
            let (mut w, m) = world_of(8, 2);
            let g = holding(&mut w, m[0], m[1], Cause::Killed(m[4]));
            take_up(&mut w, m[0], m[1], g);
            w.feuds[0].blows = [1, 1];
            w.feuds[0].deaths = [0, 1];
            w.sim_mut(m[0]).grudges.clear();
            w.feud_now = Some((0, 0));
            resent(&mut w, m[2], m[0], 1.0, Cause::Killed(m[1]));
            w.feud_now = None;
            (w, m)
        };
        let (mut w, m) = feud();
        w.tribe.chief = Some(m[6]);
        w.tribe.cohesion = 1.0;
        while w.feuds[0].ended.is_none() {
            make_peace(&mut w, &m);
        }
        assert_eq!(w.feuds[0].ended.unwrap().1, FeudEnd::Settled(m[6]));
        assert!(w.sim(m[2]).grudges.is_empty());

        let (mut w, m) = feud();
        w.sim_mut(m[0]).store = 2.0 * crime::BLOOD_PRICE;
        while w.feuds[0].ended.is_none() {
            make_peace(&mut w, &m);
        }
        assert_eq!(w.feuds[0].ended.unwrap().1, FeudEnd::Paid);
        assert_eq!(w.sim(m[2]).store, crime::BLOOD_PRICE);

        let (mut w, m) = feud();
        w.activate(0);
        let mut months = 0;
        while w.feuds[0].ended.is_none() {
            fade(&mut w);
            months += 1;
        }
        assert_eq!(w.feuds[0].ended.unwrap().1, FeudEnd::Faded);
        assert!((36..360).contains(&months) && w.sim(m[2]).grudges.is_empty());
    }

    #[test]
    fn those_who_go_abroad_for_revenge_go_by_the_ways_of_their_own_people() {
        for belonging in [true, false] {
            let (mut w, m) = world_of(8, 3);
            w.cfg.belonging = belonging;
            // Nobody there turns out for anyone, and women don't fight.
            (w.tribe.cohesion, w.tribe.customs[culture::DIVISION]) = (-0.5, 1.0);
            w.sim_mut(m[2]).patron = Some(m[0]);
            w.sim_mut(m[2]).traits.set(Trait::Loyalty, 100.0);
            w.sim_mut(m[3]).sex = crate::sim::Sex::Female;
            let turns_out = |w: &mut World| (0..50).any(|_| !side(w, m[0], m[1], &m).is_empty());
            assert!(!turns_out(&mut w) && backing(&w, m[0], &m[3..4]) == 0.0);
            w.activate(0);
            assert_eq!((turns_out(&mut w), backing(&w, m[0], &m[3..4]) > 0.0), (!belonging, !belonging));
        }
    }

    #[test]
    fn revenge_crosses_borders() {
        let (mut w, m) = world_of(8, 3);
        w.activate(0);
        let mut other = crate::world::Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(4);
        w.tribes.push(other);
        w.sim_mut(m[5]).alive = false;
        w.tribes[1].members.retain(|&x| x != m[5]);
        while w.stats.killings_abroad == 0 {
            w.feuds.iter_mut().for_each(|f| f.ended = None);
            if !w.sim(m[0]).alive {
                break;
            }
            holding(&mut w, m[0], m[4], Cause::Killed(m[5]));
            blood_stage(&mut w);
        }
        assert!(w.stats.attacks_abroad > 0 && w.relation(0, 1) < 0.0);
        assert_eq!(w.feuds[0].tribes, [0, 1]);
        assert!(w.tribes.iter().flat_map(|t| &t.members).all(|&id| w.sim(id).alive), "the dead are buried");
    }

    /// Two families at feud in one camp of a large tribe: the first six, whom
    /// `m[0]` heads, against the next eight and `m[6]`. The rest stand by.
    fn two_families(camps: bool) -> (World, Vec<SimId>) {
        let (mut w, m) = world_of(24, 4);
        w.cfg.camps = camps;
        w.tribe.cells = (0..16).collect();
        for &id in &m {
            w.sim_mut(id).camp = 0;
        }
        for &id in &m[1..6] {
            w.sim_mut(id).patron = Some(m[0]);
        }
        for &id in &m[7..14] {
            w.sim_mut(id).patron = Some(m[6]);
        }
        let g = holding(&mut w, m[0], m[6], Cause::Killed(m[23]));
        take_up(&mut w, m[0], m[6], g);
        w.sim_mut(m[0]).grudges[0].feud = Some((0, 0));
        (w, m)
    }

    #[test]
    fn the_weaker_family_in_a_feud_moves_camp_then_leaves_the_tribe() {
        let (mut w, m) = two_families(true);
        while w.stats.feud_moves == 0 {
            get_away(&mut w, &m);
            assert!(w.new_tribes.is_empty(), "another camp comes first");
        }
        assert!(m[..6].iter().all(|&id| w.sim(id).camp == w.sim(m[0]).camp), "together");
        assert!(m[6..].iter().all(|&id| w.sim(id).camp == 0), "the stronger stay, and so do bystanders");
        assert!(!camp::within_reach(&w, m[0], m[6]));
        for _ in 0..500 {
            get_away(&mut w, &m);
        }
        assert!(w.new_tribes.is_empty(), "out of reach is far enough");
        // Thrown together again, they go for good.
        for &id in &m[..6] {
            w.sim_mut(id).camp = 0;
        }
        while w.new_tribes.is_empty() {
            get_away(&mut w, &m);
        }
        assert_eq!(w.stats.feud_splits, 1);
        assert!(m[..6].iter().all(|id| w.new_tribes[0].members.contains(id)));
        assert!(!w.new_tribes[0].members.contains(&m[6]));
        // The band on its way still counts: the feud isn't over yet.
        w.activate(0);
        fade(&mut w);
        assert!(w.feuds[0].ended.is_none());
    }

    #[test]
    fn a_family_leaves_at_once_without_camps_but_the_chiefs_never_does() {
        let (mut w, m) = two_families(false);
        w.tribe.chief = Some(m[0]);
        for _ in 0..500 {
            get_away(&mut w, &m);
        }
        assert!(w.new_tribes.is_empty());
        w.tribe.chief = None;
        while w.new_tribes.is_empty() {
            get_away(&mut w, &m);
        }
        assert_eq!((w.stats.feud_moves, w.stats.feud_splits), (0, 1));
    }
}
