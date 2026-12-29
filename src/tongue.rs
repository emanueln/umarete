//! Tongues: what people speak, and what follows when those who speak
//! differently live under one chief.
//!
//! Everyone has a mother tongue, one of the families in `names`, from their
//! parents. A tribe has a language of its own, and most of its people speak it,
//! but those it conquers, captures and takes in bring theirs along. Year by year
//! some of them give it up: the young, those married into the tribe and those
//! who hold its faith soonest; those who live among their own kind, who believe
//! otherwise or who are held in bondage last. Their children may grow up with
//! either, and are named in the one they speak.
//!
//! Until then they are a people within a people. They resent a foreign chief,
//! above all a harsh one who holds another faith, and follow, marry and swear
//! themselves to their own kind sooner. Where enough of them are aggrieved they
//! leave together, and a captain among them with armed people behind them may
//! rise and fight for it. Any band that parts from a tribe speaks what most of
//! its grown people do, so a conquered people's language can come back
//! generations after its last tribe fell (see `World::dialects`). And where a
//! foreign chief's people come to outnumber the rest, the tribe goes over to
//! theirs instead.

use crate::breakaway::Way;
use crate::letters;
use crate::belief::{self, NO_FAITH};
use crate::camp;
use crate::culture;
use crate::genes::Trait;
use crate::marriage;
use crate::names::Language;
use crate::pantheon;
use crate::politics;
use crate::sim::{Sim, SimId};
use crate::social::{self, Factions};
use crate::specialists;
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Chance that a child of parents who speak differently takes after the one who
/// speaks as the tribe does, and that a concubine's takes after its father.
const TRIBES_SIDE: f64 = 0.7;
const OWNERS_SIDE: f64 = 0.75;
/// Chance that a child of foreign speech grows up with the tribe's instead: what
/// it is for a lone household, how fast it falls with their share of the tribe,
/// and how far; and for a bound mother, and a household of the tribe's faith.
const RAISED: f32 = 0.25;
const RAISED_ENCLAVE: f32 = 2.5;
const RAISED_BOUND: f32 = 0.3;
const RAISED_FAITHFUL: f32 = 1.4;

/// Monthly chance that someone takes up their tribe's tongue, and what makes it
/// likelier or less so.
const BASE: f32 = 0.0025;
const YOUNG: u32 = 25 * 12;
const YOUTH: f32 = 2.0;
const SAME_FAITH: f32 = 1.8;
const OTHER_FAITH: f32 = 0.45;
const ENCLAVE: f32 = 2.0;
const MOST_SHELTER: f32 = 0.8;
const TIES: f32 = 1.6;
const SPOUSE_KEEPS: f32 = 0.5;
const KEPT_APART: f32 = 0.4;
const PERSECUTED: f32 = 0.5;
/// Grown people a network needs to be an enclave of its own.
const NEIGHBOURHOOD: u32 = 4;
/// Free grown people a tribe needs to go over to its chief's tongue, and the
/// share of them who must speak it.
const SHIFT_LEAST: usize = 15;
const SHIFT_SHARE: f32 = 0.65;

/// Monthly grievance under a foreign chief, and what faith and marriage do to it.
const FRICTION: f32 = 0.03;
const FRICTION_FAITH: f32 = 1.6;
const FRICTION_EASED: f32 = 0.5;
/// How much sooner people follow a patron who speaks as they do.
const OWN_KIND: f32 = 1.35;
/// How often people who speak differently pass each other over for marriage.
const ENDOGAMY: f32 = 0.25;
/// What speech does to who people would like to see lead, and to how they take a claim.
const LIKED: f32 = 0.25;
const FOREIGN_CLAIM: f32 = 0.2;
const OWN_CLAIM: f32 = 0.1;
/// How much it draws people to a captain or puts them off, how much more they put
/// a captain of their own before a foreign patron, and how much keener a captain
/// is to bring down a foreign chief, and one of another faith besides.
const DRAWN: f32 = 1.4;
const PUT_OFF: f32 = 0.55;
const OVER_PATRON: f32 = 1.5;
const DEFIANT: f32 = 1.4;
const DEFIANT_FAITH: f32 = 1.3;

/// Grievance at which the head of a foreign network thinks of leaving, at which
/// others of their speech go along, and at which a captain thinks of rising.
const SEPARATIST: f32 = 0.85;
const WILLING: f32 = 0.5;
const RISES: f32 = 0.6;
/// Steps between camps at which people still know who is who.
const EARSHOT: usize = 1;
/// How harsh a tribe must be for a captain who follows its chief to rise anyway.
const HARSH: f32 = 0.6;
/// Monthly chance that such a captain does, before what drives and scares them.
const RISING: f64 = 0.02;
const RISING_FAITH: f64 = 1.5;
/// How relations stand after a war of independence.
const ENEMIES: f32 = 0.6;
/// Share of foreign speakers at which a tribe counts as mixed.
const MIXED: f32 = 0.1;

/// Counts over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// People who took up their tribe's tongue, and children of foreign speech
    /// who grew up with it.
    pub assimilated: u32,
    pub raised_in_majority: u32,
    /// Peoples who left over their speech, by themselves or after a rising; and
    /// risings, and those that were won.
    pub ethnic_splits: u32,
    pub uprisings: u32,
    pub uprisings_won: u32,
    /// Tribes that went over to their chief's tongue, and new ones that took up
    /// another than the tribe they came from.
    pub language_shifts: u32,
    pub revivals: u32,
}

// ---- What people speak ----

/// What the active tribe is ruled in: its chief's tongue, or without one its own.
pub fn ruler_tongue(world: &World) -> u8 {
    let chief = world.tribe.chief.map(|c| world.sim(c)).filter(|c| c.alive);
    chief.map_or(world.tribe.language.family as u8, |c| c.tongue)
}

/// How far someone shares the gods of a tribe, or nothing if there is no saying.
fn shares_gods(world: &World, s: &Sim, t: &Tribe) -> Option<f32> {
    (world.cfg.belief && s.faith != NO_FAITH && t.faith != NO_FAITH).then(|| pantheon::among(s, t))
}

/// The same between two people.
fn share_gods(world: &World, a: &Sim, b: &Sim) -> Option<f32> {
    (world.cfg.belief && a.faith != NO_FAITH && b.faith != NO_FAITH).then(|| pantheon::common(world, a, b))
}

/// What a shared faith does and what a different one does, or something in between as far as gods are shared.
fn by_faith(shared: Option<f32>, same: f32, other: f32) -> f32 {
    match shared {
        None => 1.0,
        Some(1.0) => same,
        Some(shared) => other + (same - other) * shared,
    }
}

/// How many living adults among `members` speak each tongue.
fn speakers(world: &World, members: &[SimId]) -> Vec<u32> {
    let mut out = vec![0; world.dialects.len()];
    for s in members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()) {
        out[s.tongue as usize] += 1;
    }
    out
}

/// What most living adults among `members` speak. Between several, `fallback` if
/// it is one of them, or else the first.
pub fn majority_tongue(world: &World, members: &[SimId], fallback: usize) -> usize {
    let n = speakers(world, members);
    let most = n.iter().copied().max().unwrap_or(0);
    if n[fallback] == most { fallback } else { n.iter().position(|&x| x == most).unwrap_or(fallback) }
}

/// Keep how a people spoke, for when someone takes it up again.
pub fn remember(world: &mut World, language: &Language) {
    world.dialects[language.family] = Some(language.clone());
}

/// The mother tongue of someone new in the active tribe. Founders speak as their
/// tribe does.
pub fn inherited(world: &mut World, mother: Option<SimId>, father: Option<SimId>) -> u8 {
    let ours = world.tribe.language.family as u8;
    let of = |id: SimId| world.sim(id).tongue;
    let tongue = match (mother, father) {
        (None, None) => return ours,
        (Some(p), None) | (None, Some(p)) => of(p),
        (Some(m), Some(f)) if of(m) == of(f) => of(m),
        (Some(m), Some(f)) => {
            let (hers, his) = (of(m), of(f));
            let (first, second, chance) = if world.sim(m).concubine_of == Some(f) {
                (his, hers, OWNERS_SIDE)
            } else if hers == ours {
                (hers, his, TRIBES_SIDE)
            } else if his == ours {
                (his, hers, TRIBES_SIDE)
            } else {
                (hers, his, 0.5)
            };
            if world.tongue_rng.gen_bool(chance) { first } else { second }
        }
    };
    if tongue == ours {
        return ours;
    }
    let n = speakers(world, &world.tribe.members);
    let share = n[tongue as usize] as f32 / n.iter().sum::<u32>().max(1) as f32;
    let mut chance = RAISED * (1.0 - (RAISED_ENCLAVE * share).min(MOST_SHELTER));
    if mother.is_some_and(|m| world.sim(m).is_bound(world.month)) {
        chance *= RAISED_BOUND;
    }
    if mother.or(father).and_then(|p| shares_gods(world, world.sim(p), &world.tribe)).is_some_and(|shared| shared >= 0.5) {
        chance *= RAISED_FAITHFUL;
    }
    if world.tongue_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        world.stats.tongues.raised_in_majority += 1;
        return ours;
    }
    tongue
}

/// The language of a band of `members` that parts from people who speak `parent`:
/// a little apart from theirs, or if most of the band speak something else, that.
pub fn daughter(world: &mut World, parent: &Language, members: &[SimId]) -> Language {
    if !world.cfg.tongues {
        return parent.drift(&mut world.rng);
    }
    let most = majority_tongue(world, members, parent.family);
    if most == parent.family {
        return parent.drift_with(0.0, &mut world.rng);
    }
    world.stats.tongues.revivals += 1;
    take_up(world, most)
}

/// A family's language as people who take it up now would speak it.
fn take_up(world: &mut World, family: usize) -> Language {
    world.dialect(family).drift_with(0.0, &mut world.tongue_rng)
}

/// A new tribe speaks another tongue (`speaks`) than those it came from (`spoken`).
pub fn tell_revival(world: &mut World, tribe: u32, speaks: usize, from: u32, spoken: usize) {
    if !world.cfg.tongues || speaks == spoken {
        return;
    }
    let text = format!("The {} speak {}, the tongue of their forebears, and no longer that of the {}", people(tribe), world.tongue_name(speaks), people(from));
    world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
}

// ---- Giving a tongue up ----

/// A month among people who speak otherwise: some of the active tribe take up its
/// tongue, or it takes up its chief's.
pub fn month(world: &mut World) {
    if !world.cfg.tongues || world.tribe.outcast.is_some() {
        return;
    }
    shift(world);
    let target = world.tribe.language.family as u8;
    let foreign = |&id: &SimId| {
        let s = world.sim(id);
        // Those who lead or preach in a tongue keep it.
        s.alive && s.is_born() && s.tongue != target && world.tribe.chief != Some(id) && !specialists::is_priest(s)
    };
    let minority: Vec<SimId> = world.tribe.members.iter().copied().filter(foreign).collect();
    if minority.is_empty() {
        return;
    }
    let company = Company::of(world);
    let chances: Vec<f32> = minority.iter().map(|&id| yielding(world, &company, id)).collect();
    for (id, chance) in minority.into_iter().zip(chances) {
        if world.tongue_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            world.sim_mut(id).tongue = target;
            world.stats.tongues.assimilated += 1;
        }
    }
}

/// Who speaks what in the active tribe, and in each network of it.
struct Company {
    tribe: Vec<u32>,
    networks: BTreeMap<SimId, Vec<u32>>,
}

impl Company {
    fn of(world: &World) -> Company {
        let mut networks: BTreeMap<SimId, Vec<u32>> = BTreeMap::new();
        for s in world.tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()) {
            networks.entry(social::leader_of(world, s.id)).or_insert_with(|| vec![0; world.dialects.len()])[s.tongue as usize] += 1;
        }
        Company { tribe: speakers(world, &world.tribe.members), networks }
    }

    /// Share of the grown people around someone who speak as they do: in the
    /// tribe, or in their own network if it is large enough and that is more.
    fn share(&self, world: &World, s: &Sim) -> f32 {
        let part = |n: &Vec<u32>| n[s.tongue as usize] as f32 / n.iter().sum::<u32>().max(1) as f32;
        // Children live among their mother's people.
        let home = if s.is_adult() { s.id } else { s.mother.filter(|&m| world.sim(m).alive).unwrap_or(s.id) };
        let network = self.networks.get(&social::leader_of(world, home)).filter(|n| n.iter().sum::<u32>() >= NEIGHBOURHOOD);
        part(&self.tribe).max(network.map_or(0.0, part))
    }
}

/// Monthly chance that someone in the active tribe takes up its tongue.
fn yielding(world: &World, company: &Company, id: SimId) -> f32 {
    let s = world.sim(id);
    let target = world.tribe.language.family as u8;
    let mut chance = BASE * (1.25 - s.t(Trait::Tradition) / 150.0) * letters::reads_own(world, s);
    if s.age < YOUNG {
        chance *= YOUTH;
    }
    chance *= by_faith(shares_gods(world, s, &world.tribe), SAME_FAITH, OTHER_FAITH);
    chance *= 1.0 - (ENCLAVE * company.share(world, s)).min(MOST_SHELTER);
    let spouses: Vec<u8> = marriage::spouses(s).into_iter().chain(s.concubine_of).map(|p| world.sim(p)).filter(|p| p.alive).map(|p| p.tongue).collect();
    if spouses.contains(&target) || s.patron.is_some_and(|p| world.sim(p).tongue == target) {
        chance *= TIES;
    }
    if spouses.contains(&s.tongue) {
        chance *= SPOUSE_KEEPS;
    }
    if s.is_bound(world.month) {
        chance *= KEPT_APART;
    }
    if s.faith != NO_FAITH && belief::persecutor(world).is_some_and(|(ruler, faith, _)| faith != s.faith && pantheon::minds(world, world.sim(ruler), s) >= 0.5) {
        chance *= PERSECUTED;
    }
    chance
}

/// The active tribe goes over to its chief's tongue, if most of its free people
/// speak that already.
fn shift(world: &mut World) {
    let Some(tongue) = world.tribe.chief.map(|c| world.sim(c)).filter(|c| c.alive).map(|c| c.tongue) else { return };
    if tongue as usize == world.tribe.language.family {
        return;
    }
    let free: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| !world.sim(id).is_bound(world.month)).collect();
    let n = speakers(world, &free);
    let all = n.iter().sum::<u32>();
    if (all as usize) < SHIFT_LEAST || (n[tongue as usize] as f32) < SHIFT_SHARE * all as f32 {
        return;
    }
    let old = world.tribe.language.clone();
    remember(world, &old);
    world.tribe.language = take_up(world, tongue as usize);
    world.stats.tongues.language_shifts += 1;
    let tribe = world.tribe.id;
    let text = format!("The {} came to speak the {} tongue", people(tribe), world.tribe.language.name());
    world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
}

// ---- Living with those who speak otherwise ----

/// What a month under a chief who speaks another tongue adds to someone's grievance.
pub fn foreign_rule(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    if !world.cfg.tongues || world.tribe.outcast.is_some() || s.tongue == ruler_tongue(world) {
        return 0.0;
    }
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    let mut f = FRICTION * (0.5 + world.tribe.customs[culture::HARSHNESS]);
    let shared = chief.map_or_else(|| shares_gods(world, s, &world.tribe), |c| share_gods(world, s, world.sim(c)));
    f *= by_faith(shared, FRICTION_EASED, FRICTION_FAITH);
    if chief.is_some_and(|c| allied(world, id, c)) {
        f *= FRICTION_EASED;
    }
    f
}

/// Whether a marriage ties someone, or whoever leads them, to the chief.
fn allied(world: &World, id: SimId, chief: SimId) -> bool {
    let (theirs, ours) = (social::leader_of(world, id), social::leader_of(world, chief));
    let wed = |x: SimId| marriage::married(world.sim(x), chief) || marriage::married(world.sim(chief), x);
    wed(id) || wed(theirs) || social::allies_of(world, ours).contains(&theirs)
}

/// How much better a patron looks to someone for speaking as they do.
pub fn own_kind(world: &World, id: SimId, patron: SimId) -> f32 {
    if world.cfg.tongues && world.sim(id).tongue == world.sim(patron).tongue { OWN_KIND } else { 1.0 }
}

/// Whether two people would still marry for all that they speak differently.
pub fn would_wed(world: &mut World, a: SimId, b: SimId) -> bool {
    let (x, y) = (world.sim(a), world.sim(b));
    if !world.cfg.tongues || x.tongue == y.tongue {
        return true;
    }
    let tradition = (x.t(Trait::Tradition) + y.t(Trait::Tradition)) / 200.0;
    !world.tongue_rng.gen_bool((ENDOGAMY * (0.5 + tradition)).clamp(0.0, 1.0) as f64)
}

/// How much more, or less, `v` would like `c` to lead for how they speak.
pub fn sympathy(world: &World, v: &Sim, c: &Sim) -> f32 {
    match (world.cfg.tongues, v.tongue == c.tongue) {
        (false, _) => 0.0,
        (_, true) => LIKED,
        (_, false) => -LIKED,
    }
}

/// How much more, or less, a head resists a claimant to the seat for how they speak.
pub fn resistance(world: &World, claimant: &Sim, head: &Sim) -> f32 {
    match (world.cfg.tongues, claimant.tongue == head.tongue) {
        (false, _) => 0.0,
        (_, true) => -OWN_CLAIM,
        (_, false) => FOREIGN_CLAIM,
    }
}

/// How much their speech draws someone to a captain.
pub fn drawn(world: &World, s: &Sim, captain: &Sim) -> f32 {
    match (world.cfg.tongues, s.tongue == captain.tongue) {
        (false, _) => 1.0,
        (_, true) => DRAWN,
        (_, false) => PUT_OFF,
    }
}

/// How much more someone puts their captain before their patron, if only the
/// captain speaks as they do.
pub fn over_patron(world: &World, s: &Sim, captain: SimId) -> f32 {
    let foreign = s.patron.is_some_and(|p| world.sim(p).tongue != s.tongue);
    if world.cfg.tongues && foreign && world.sim(captain).tongue == s.tongue { OVER_PATRON } else { 1.0 }
}

/// How much keener a captain is to bring down a chief who speaks another tongue.
pub fn defiance(world: &World, captain: &Sim, chief: &Sim) -> f32 {
    if !world.cfg.tongues || captain.tongue == chief.tongue {
        1.0
    } else if share_gods(world, captain, chief).is_some_and(|shared| shared < 0.5) {
        DEFIANT * DEFIANT_FAITH
    } else {
        DEFIANT
    }
}

// ---- Breaking away ----

/// Whether someone in the active tribe could turn their back on its chief: not if
/// they are bound, married to the chief or one of the chief's hired fighters.
fn free_to_go(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let chief = world.tribe.chief;
    let tied = |c: SimId| marriage::married(s, c) || marriage::married(world.sim(c), id) || specialists::is_fighter(s) && s.retainer_of == Some(c);
    s.alive && !crate::living::is(world, id) && !s.is_bound(world.month) && chief != Some(id) && !chief.is_some_and(tied)
}

/// Whether most of those who would leave with `leaders`, the first of whom leads
/// them, speak as that one does. Otherwise it is no matter of speech.
fn of_one_tongue(world: &World, f: &Factions, leaders: &[usize]) -> bool {
    let leaving = social::leaving(world, f, leaders);
    majority_tongue(world, &leaving, world.tribe.language.family) == world.sim(f.adults[leaders[0]]).tongue as usize
}

/// Aggrieved people who speak as `i` does and would go along with them: heads of
/// their own networks, and those who follow someone who speaks otherwise.
fn willing(world: &World, f: &Factions, i: usize) -> Vec<usize> {
    let tongue = world.sim(f.adults[i]).tongue;
    let foreign_patron = |j: usize| f.patron[j] == social::NONE || world.sim(f.adults[f.patron[j] as usize]).tongue != tongue;
    let would = |&j: &usize| {
        let s = world.sim(f.adults[j]);
        j != i && s.tongue == tongue && s.grievance >= WILLING && foreign_patron(j) && free_to_go(world, s.id)
    };
    outermost(f, i, (0..f.len()).filter(would).collect())
}

/// Of those who go with `i`, the ones nobody else brings along.
fn outermost(f: &Factions, i: usize, going: Vec<usize>) -> Vec<usize> {
    going.iter().copied().filter(|&j| !f.is_below(j, i) && !going.iter().any(|&k| f.is_below(j, k))).collect()
}

/// If network head `r` is aggrieved enough at foreign rule to think of leaving,
/// those who would go with them, as long as most of them all speak as `r` does.
pub fn separatists(world: &World, f: &Factions, r: usize) -> Option<Vec<usize>> {
    let s = world.sim(f.adults[r]);
    let set_on_it = world.cfg.tongues && world.tribe.outcast.is_none() && s.grievance >= SEPARATIST && s.tongue != ruler_tongue(world) && free_to_go(world, s.id);
    let mut others = set_on_it.then(|| willing(world, f, r))?;
    if world.cfg.known_leaders {
        // Nobody leaves home behind someone they have hardly heard of, or who has fewer behind them than they have.
        let own = f.following(r).len();
        others.retain(|&j| camp::apart(world, s.id, f.adults[j]) <= EARSHOT && f.following(j).len() <= own);
    }
    of_one_tongue(world, f, &[&[r], &others[..]].concat()).then_some(others)
}

/// The captain's sworn of the same speech who would sooner have a tribe of their
/// own, and others of it who are aggrieved.
fn rebels(world: &World, f: &Factions, i: usize, b: usize) -> Vec<usize> {
    let captain = world.sim(f.adults[i]);
    let mut going: Vec<usize> = willing(world, f, i);
    for m in warbands::warriors(world, b) {
        let s = world.sim(m);
        let Some(j) = f.pos_of(m).filter(|j| *j != i && !going.contains(j)) else { continue };
        if s.tongue == captain.tongue && free_to_go(world, m) && (s.grievance >= WILLING || warbands::captain_first(world, m, b)) {
            going.push(j);
        }
    }
    outermost(f, i, going)
}

/// A captain with a warband at their back may rise against a foreign chief, not
/// to take the seat but to lead their own people out from under it. The first who
/// dares does. Returns whether anyone's place changed.
pub fn independence_stage(world: &mut World, f: &Factions) -> bool {
    if !world.cfg.tongues || !world.cfg.warbands || world.tribe.outcast.is_some() || world.tribe.cells.len() < 2 {
        return false;
    }
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive).and_then(|c| f.pos_of(c)) else { return false };
    let (ruler, harsh) = (world.sim(f.adults[chief]), world.tribe.customs[culture::HARSHNESS]);
    let (tongue, ruler) = (ruler.tongue, ruler.id);
    for i in 0..f.len() {
        let s = world.sim(f.adults[i]);
        if s.tongue == tongue || !free_to_go(world, s.id) {
            continue;
        }
        let Some(b) = warbands::war_party(world, s.id) else { continue };
        if !(camp::same(world, s.id, f.adults[chief]) || camp::gathered(world)) {
            continue;
        }
        let unbeliever = share_gods(world, s, world.sim(ruler)).is_some_and(|shared| shared < 0.5);
        let chafes = s.patron == Some(f.adults[chief]) && (unbeliever || harsh >= HARSH);
        if s.grievance < RISES && !chafes {
            continue;
        }
        let going = rebels(world, f, i, b);
        let leaders: Vec<usize> = std::iter::once(i).chain(going.iter().copied()).collect();
        let (leave, stay) = social::split_adult_counts(world, f, &leaders);
        if leave < politics::MIN_SPLIT_ADULTS || stay < politics::MIN_SPLIT_ADULTS || !of_one_tongue(world, f, &leaders) {
            continue;
        }
        let (own, opposition) = politics::captains_odds(world, f, i, chief);
        let confidence = (own / opposition.max(1.0)).clamp(0.0, 2.0) as f64;
        let drive = (0.5 + s.grievance.min(2.0) as f64) * (0.5 + harsh as f64) * if unbeliever { RISING_FAITH } else { 1.0 };
        if world.tongue_rng.gen_bool((RISING * drive * confidence).clamp(0.0, 1.0)) && crate::realms::would_leave(world, f, &leaders) {
            match crate::breakaway::way_out(world, f, &leaders) {
                Way::Open => {}
                Way::Barred => return false,
                Way::War => return true,
            }
            let going: Vec<SimId> = going.into_iter().map(|j| f.adults[j]).collect();
            world.stats.pantheon.risings += unbeliever as u32;
            rise(world, f.adults[i], f.adults[chief], &going);
            return true;
        }
    }
    false
}

/// `captain` leads `going` and everyone who follows them against the chief, and if
/// they win, away. Returns whether they did.
fn rise(world: &mut World, captain: SimId, chief: SimId, going: &[SimId]) -> bool {
    world.stats.tongues.uprisings += 1;
    let mut before = Vec::new();
    let place = |world: &World, id: SimId| Place { id, patron: world.sim(id).patron, store: world.sim(id).store };
    let own = place(world, captain);
    social::change_patron(world, captain, None);
    for &id in going {
        if !social::would_cycle(world, id, captain) {
            before.push(place(world, id));
            social::change_patron(world, id, Some(captain));
        }
    }
    // Last, as one of the others may have been the captain's patron.
    before.push(own);
    // Who follows whom has changed since the month began.
    let f = Factions::build(world);
    let (i, boss) = (f.pos_of(captain).expect("a grown captain"), f.pos_of(chief).expect("a grown chief"));
    let (parent, tongue) = (world.tribe.id, world.sim(captain).tongue as usize);
    let what = if tongue == world.tribe.language.family {
        format!("a rising against the foreign chief of the {}", people(parent))
    } else {
        let family = world.tongue_name(tongue);
        format!("{} {family} uprising against the {}", if family.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" }, people(parent))
    };
    let mark = world.chronicle.len();
    let won = politics::contest(world, &f, boss, i).won;
    if won {
        if crate::crowns::sooner_stay(world, &f, &[i]) {
            let text = format!("{} led {what}, and won", person(captain));
            world.chronicle_battle(mark, ChronicleKind::War, 3, parent, text, None);
            world.stats.tongues.uprisings_won += 1;
            f.release(world);
            return true;
        }
        let new = world.next_tribe_id;
        let text = format!("{} led {what} and founded the {}", person(captain), people(new));
        world.chronicle_battle(mark, ChronicleKind::War, 3, new, text, None);
        social::split(world, &f, &[i]);
        world.shift_relation(parent, new, -ENEMIES);
        world.stats.tongues.uprisings_won += 1;
        world.stats.tongues.ethnic_splits += 1;
    } else {
        let end = beaten(world, captain, chief, &before);
        let text = format!("{} led {what} and {end}", person(captain));
        world.chronicle_battle(mark, ChronicleKind::War, 2, parent, text, None);
    }
    f.release(world);
    won
}

/// Whom a rebel followed before the rising, and what they had put by.
struct Place {
    id: SimId,
    patron: Option<SimId>,
    store: f32,
}

/// Rebels who live go back to whom they followed before, or if they no longer can,
/// to the chief. Heads of their own networks are that again, with what they brought.
fn stand_down(world: &mut World, captain: SimId, chief: SimId, before: &[Place]) {
    for p in before {
        if !world.sim(p.id).alive {
            continue;
        }
        let could = |x: SimId| {
            let s = world.sim(x);
            s.alive && !s.is_bound(world.month) && world.tribe.members.contains(&x) && !social::would_cycle(world, p.id, x)
        };
        let patron = p.patron.and_then(|old| [old, chief].into_iter().find(|&x| could(x)));
        social::change_patron(world, p.id, patron);
        if !world.cfg.household_stores && p.patron.is_none() && p.id != captain {
            let back = p.store.min(world.sim(captain).store);
            world.sim_mut(captain).store -= back;
            world.sim_mut(p.id).store += back;
        }
    }
}

/// What becomes of a captain who rose and lost: a chief may let them stay, but not
/// keep those who rose with them.
fn beaten(world: &mut World, captain: SimId, chief: SimId, before: &[Place]) -> &'static str {
    if !world.sim(captain).alive {
        return "was killed";
    }
    if world.tongue_rng.gen_bool(politics::forgiveness_chance(world, chief, captain).clamp(0.0, 1.0)) {
        politics::forgive_challenger(world, captain);
        stand_down(world, captain, chief, before);
        return "lost, but was forgiven";
    }
    if !world.exiles.iter().any(|x| x.0 == captain) {
        world.exiles.push((captain, world.tribe.id));
    }
    "lost, and was driven out"
}

/// Share of the people of tribes with land who speak another tongue than their
/// tribe, and how many of those tribes are mixed.
pub fn count(world: &World) -> (f32, u32) {
    if !world.cfg.tongues {
        return (0.0, 0);
    }
    let (mut all, mut foreign, mut mixed) = (0u32, 0u32, 0u32);
    for t in world.landed() {
        let (mut n, mut others) = (0u32, 0u32);
        for s in world.tribe_population(t).filter(|s| s.alive) {
            n += 1;
            others += (s.tongue as usize != t.language.family) as u32;
        }
        mixed += (others > 0 && others as f32 >= MIXED * n as f32) as u32;
        (all, foreign) = (all + n, foreign + others);
    }
    (foreign as f32 / all.max(1) as f32, mixed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::{self, FAMILY_COUNT};
    use crate::genes::Genome;
    use crate::intertribal;
    use crate::network;
    use crate::sim::ages;
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const IRANIAN: usize = 5;
    const BASQUE: usize = 7;
    const GREEK: usize = 8;

    /// Little but tongues, so that nothing else gets in the way.
    fn bare(tribes: u32, n: u32) -> Config {
        Config {
            grid: 6,
            founding_tribes: tribes,
            starting_population: n,
            years: 0,
            crime: false,
            depletion: false,
            camps: false,
            restraint: false,
            husbandry: false,
            nutrition: false,
            disease: false,
            skills: false,
            ancestors: false,
            breakups: false,
            levant: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            writing: false,
            urbanisation: false,
            advanced_tech: false,
            bondage: false,
            castes: false,
            ..Config::flat()
        }
    }

    /// Basque speakers of one faith, all grown, single and middling, the first of
    /// them chief. Their tribe is the active one.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let mut w = World::new(bare(1, n), 42);
        alike(&mut w, 0, BASQUE);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.tribe.chief = Some(m[0]);
        (w, m)
    }

    fn alike(w: &mut World, t: usize, family: usize) {
        w.tribes[t].language = Language::of_family(false, family, &mut ChaCha8Rng::seed_from_u64(family as u64));
        w.tribes[t].faith = 1;
        for id in w.tribes[t].members.clone() {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.tongue, s.faith, s.grievance) = (ages::ADULT + 200, None, family as u8, 1, 0.0);
            s.norms = Default::default();
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        w.tribes[t].customs = Default::default();
    }

    fn speak(w: &mut World, ids: &[SimId], tongue: usize) {
        ids.iter().for_each(|&id| w.sim_mut(id).tongue = tongue as u8);
    }

    // ---- Birth ----

    /// Share of 1,000 children of two people who speak each tongue.
    fn children(w: &mut World, mother: SimId, father: SimId) -> [f32; FAMILY_COUNT] {
        let genome = Genome::founder(&mut w.rng);
        let mut out = [0.0; FAMILY_COUNT];
        for _ in 0..1000 {
            let c = w.add_sim(genome.clone(), Some(mother), Some(father), 0);
            out[w.sim(c).tongue as usize] += 0.001;
        }
        out
    }

    #[test]
    fn whoever_is_played_does_not_lead_a_rising() {
        let (mut w, _, them, _) = empire(true);
        crate::living::play_here(&mut w, them[0]);
        assert!(!months(&mut w));
    }

    #[test]
    fn founders_speak_as_their_tribe_and_children_as_their_parents() {
        let w = World::new(bare(4, 10), 3);
        for t in &w.tribes {
            assert!(t.members.iter().all(|&id| w.sim(id).tongue as usize == t.language.family));
            assert!(w.dialects[t.language.family].is_some());
        }
        let (mut w, m) = world(20);
        let before = w.tongue_rng.clone();
        assert_eq!(children(&mut w, m[1], m[2])[BASQUE].round(), 1.0);
        assert!(w.tongue_rng == before, "nothing to settle");
        // Both Greek: most children are, more so where many are.
        speak(&mut w, &m[1..3], GREEK);
        let few = children(&mut w, m[1], m[2]);
        speak(&mut w, &m[1..10], GREEK);
        let many = children(&mut w, m[1], m[2]);
        assert!((few[GREEK] + few[BASQUE] - 1.0).abs() < 0.01);
        assert!(few[GREEK] > 0.6 && many[GREEK] > few[GREEK] + 0.1, "{few:?} {many:?}");
        assert!(w.stats.tongues.raised_in_majority > 100);
        // A bound mother is kept apart; one who holds another faith too.
        speak(&mut w, &m[3..10], BASQUE);
        w.sim_mut(m[1]).bound_until = 99;
        assert!(children(&mut w, m[1], m[2])[GREEK] > few[GREEK] + 0.1);
        w.sim_mut(m[1]).bound_until = 0;
        w.sim_mut(m[1]).faith = 2;
        assert!(children(&mut w, m[1], m[2])[GREEK] > few[GREEK] + 0.03);
    }

    #[test]
    fn mixed_children_lean_to_the_tribe_and_a_concubines_to_her_owner() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[1..2], GREEK);
        let by_her = children(&mut w, m[1], m[2])[GREEK];
        assert!((0.12..0.32).contains(&by_her), "{by_her}");
        // Her owner is the foreigner: without the tie few would speak as he does.
        speak(&mut w, &m[1..2], BASQUE);
        speak(&mut w, &m[2..3], GREEK);
        let wed = children(&mut w, m[1], m[2])[GREEK];
        w.sim_mut(m[1]).concubine_of = Some(m[2]);
        let kept = children(&mut w, m[1], m[2])[GREEK];
        assert!(kept > wed + 0.2, "{kept} against {wed}");
    }

    #[test]
    fn a_minority_child_is_named_in_its_own_tongue() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[1..12], GREEK);
        let genome = Genome::founder(&mut w.rng);
        let greek = w.dialect(GREEK);
        assert_eq!(greek.family, GREEK);
        let mut named = 0;
        for _ in 0..50 {
            let mut replay = w.tongue_rng.clone();
            let c = w.add_sim(genome.clone(), Some(m[1]), Some(m[2]), 0);
            if w.sim(c).tongue as usize == GREEK {
                replay.gen_bool(0.5);
                assert_eq!(w.sim(c).name, greek.person_name(w.sim(c).is_female(), &mut replay));
                named += 1;
            }
        }
        assert!(named > 25);
    }

    // ---- Giving a tongue up ----

    #[test]
    fn faith_and_company_decide_who_takes_up_the_tribes_tongue() {
        let (mut w, m) = world(40);
        speak(&mut w, &m[1..2], GREEK);
        let chance = |w: &World| yielding(w, &Company::of(w), m[1]);
        let alone = chance(&w);
        assert!(alone > 0.0);
        w.sim_mut(m[1]).faith = 2;
        assert!((chance(&w) / alone - OTHER_FAITH / SAME_FAITH).abs() < 1e-3);
        // A harsh and devout chief only hardens them.
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        w.sim_mut(m[0]).norms[culture::FAITH] = 1.0;
        assert!((chance(&w) / alone - PERSECUTED * OTHER_FAITH / SAME_FAITH).abs() < 1e-3);
        w.sim_mut(m[1]).faith = 1;
        w.sim_mut(m[1]).bound_until = 99;
        assert!((chance(&w) / alone - KEPT_APART).abs() < 1e-3);
        w.sim_mut(m[1]).bound_until = 0;
        w.sim_mut(m[1]).age = YOUNG - 1;
        assert!((chance(&w) / alone - YOUTH).abs() < 1e-3);
        w.sim_mut(m[1]).age = YOUNG;
        w.sim_mut(m[1]).patron = Some(m[0]);
        assert!((chance(&w) / alone - TIES).abs() < 1e-3);
        w.sim_mut(m[1]).patron = None;
        // Among their own: a few neighbours, then a fifth of the tribe and more.
        speak(&mut w, &m[2..6], GREEK);
        let few = chance(&w);
        (2..6).for_each(|k| w.sim_mut(m[k]).patron = Some(m[1]));
        let close = chance(&w);
        assert!(few < alone && close < few, "{alone} {few} {close}");
        w.sim_mut(m[1]).partner = Some(m[2]);
        assert!((chance(&w) / close - SPOUSE_KEEPS).abs() < 1e-3);
    }

    #[test]
    fn a_minority_fades_over_generations_but_its_chief_and_the_wild_keep_theirs() {
        let left = |faith: u32, outcast: bool| {
            let (mut w, m) = world(60);
            speak(&mut w, &m[..20], GREEK);
            m[..20].iter().for_each(|&id| w.sim_mut(id).faith = faith);
            if outcast {
                w.tribe.outcast = Some(crate::outcasts::Outcast { from: 0, judge: None });
            }
            (0..20 * 12).for_each(|_| month(&mut w));
            assert_eq!(w.sim(m[0]).tongue as usize, GREEK, "the chief's own");
            let left = m.iter().filter(|&&id| w.sim(id).tongue as usize == GREEK).count();
            assert_eq!(w.stats.tongues.assimilated as usize, 20 - left);
            left
        };
        let (same, other) = (left(1, false), left(2, false));
        assert!(same < 18 && same < other && other > 12, "{same} {other}");
        assert_eq!(left(1, true), 20);
    }

    #[test]
    fn a_tribe_goes_over_to_its_chiefs_tongue_once_most_speak_it() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[..12], GREEK);
        shift(&mut w);
        assert_eq!(w.tribe.language.family, BASQUE, "12 of 20 are too few");
        speak(&mut w, &m[12..14], GREEK);
        w.tribe.chief = Some(m[19]);
        shift(&mut w);
        assert_eq!(w.tribe.language.family, BASQUE, "not under a Basque chief");
        w.tribe.chief = Some(m[0]);
        shift(&mut w);
        assert_eq!((w.tribe.language.family, w.stats.tongues.language_shifts), (GREEK, 1));
        assert!(w.dialects[BASQUE].is_some());
        assert!(w.chronicle.last().unwrap().text.ends_with("came to speak the Greek tongue"));
    }

    // ---- Foreign rule ----

    #[test]
    fn foreign_rule_chafes_most_under_harsh_chiefs_of_another_faith() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[1..2], GREEK);
        assert_eq!(foreign_rule(&w, m[2]), 0.0);
        let shared = foreign_rule(&w, m[1]);
        w.sim_mut(m[1]).faith = 2;
        let apart = foreign_rule(&w, m[1]);
        assert!((shared / apart - FRICTION_EASED / FRICTION_FAITH).abs() < 1e-4);
        w.cfg.belief = false;
        let plain = foreign_rule(&w, m[1]);
        assert!((shared / plain - 0.5).abs() < 1e-4 && (apart / plain - 1.6).abs() < 1e-4);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        assert!((foreign_rule(&w, m[1]) / plain - 3.0).abs() < 1e-4);
        w.tribe.alliances = vec![(m[0], m[1])];
        assert!((foreign_rule(&w, m[1]) / plain - 1.5).abs() < 1e-4, "a marriage between them helps");
        // It ends up in their grievance, whoever they follow.
        let aggrieved = |w: &mut World, tongues: bool| {
            w.cfg.tongues = tongues;
            m.iter().for_each(|&id| w.sim_mut(id).grievance = 0.0);
            w.sim_mut(m[1]).patron = Some(m[0]);
            let f = Factions::build(w);
            let networks = network::networks(w, &f);
            network::update_grievance(w, &f, &networks);
            f.release(w);
            w.sim(m[1]).grievance
        };
        let (with, without) = (aggrieved(&mut w, true), aggrieved(&mut w, false));
        // (The alliance lapsed when one of them came to follow the other.)
        assert!((with - without - 3.0 * plain).abs() < 1e-4, "{with} {without}");
    }

    #[test]
    fn people_keep_to_their_own_kind() {
        let (mut w, m) = world(20);
        let before = w.tongue_rng.clone();
        assert!(would_wed(&mut w, m[1], m[2]) && w.tongue_rng == before);
        speak(&mut w, &m[1..2], GREEK);
        let refused = (0..1000).filter(|_| !would_wed(&mut w, m[1], m[2])).count();
        assert!((190..310).contains(&refused), "{refused}");
        let (us, them) = (w.sim(m[2]), w.sim(m[1]));
        assert_eq!((own_kind(&w, m[2], m[3]), own_kind(&w, m[2], m[1])), (OWN_KIND, 1.0));
        assert!(sympathy(&w, us, us) > 0.0 && sympathy(&w, us, them) < 0.0);
        assert!(resistance(&w, us, us) < 0.0 && resistance(&w, them, us) > 0.0);
        assert!(drawn(&w, us, us) > 1.0 && drawn(&w, them, us) < 1.0);
        assert!(defiance(&w, them, us) > defiance(&w, us, us));
        w.cfg.tongues = false;
        let before = w.tongue_rng.clone();
        assert!((0..100).all(|_| would_wed(&mut w, m[1], m[2])) && w.tongue_rng == before);
    }

    // ---- Breaking away ----

    #[test]
    fn a_band_speaks_what_most_of_it_does() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[..4], GREEK);
        speak(&mut w, &m[4..8], IRANIAN);
        assert_eq!(majority_tongue(&w, &m[..8], GREEK), GREEK);
        assert_eq!(majority_tongue(&w, &m[..8], BASQUE), IRANIAN, "the first of two as common");
        assert_eq!(majority_tongue(&w, &[], BASQUE), BASQUE);
        let parent = w.tribe.language.clone();
        assert_eq!(daughter(&mut w, &parent, &m[3..8]).family, IRANIAN);
        assert_eq!(daughter(&mut w, &parent, &m[7..]).family, BASQUE);
        assert_eq!(w.stats.tongues.revivals, 1);
    }

    #[test]
    fn between_turns_a_dialect_is_not_the_placeholders() {
        let mut w = World::new(bare(1, 4), 1);
        let norse = Language::of_family(false, 0, &mut ChaCha8Rng::seed_from_u64(9));
        remember(&mut w, &norse);
        assert_eq!(format!("{:?}", w.dialect(0)), format!("{norse:?}"));
    }

    #[test]
    fn speech_never_jumps_to_another_family_by_itself() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        for family in 0..FAMILY_COUNT {
            let mut lang = Language::of_family(false, family, &mut rng);
            for _ in 0..500 {
                lang = lang.drift_with(0.0, &mut rng);
                assert_eq!(lang.family, family);
            }
        }
    }

    #[test]
    fn nobody_leaves_home_behind_a_stranger_or_a_lesser_head() {
        // A caller with this many clients, another head with that many, and the camps they live in.
        let goes = |known: bool, (own, theirs): (usize, usize), camps: (usize, usize)| {
            let (mut w, m) = world(30);
            (w.cfg.known_leaders, w.cfg.camps) = (known, true);
            speak(&mut w, &m[10..], GREEK);
            (1..10).for_each(|k| w.sim_mut(m[k]).patron = Some(m[0]));
            (11..11 + own).for_each(|k| w.sim_mut(m[k]).patron = Some(m[10]));
            (21..21 + theirs).for_each(|k| w.sim_mut(m[k]).patron = Some(m[20]));
            for (k, camp) in [(10, camps.0), (20, camps.1)] {
                w.sim_mut(m[k]).camp = camp;
                w.sim_mut(m[k]).grievance = 0.9;
            }
            let f = Factions::build(&mut w);
            let found = separatists(&w, &f, f.pos_of(m[10]).unwrap()).is_some_and(|o| o.contains(&f.pos_of(m[20]).unwrap()));
            f.release(&mut w);
            found
        };
        let far = world(30).0.land.len() - 1;
        assert!(goes(true, (4, 4), (0, 0)) && goes(true, (4, 2), (0, 1)));
        assert!(!goes(true, (2, 4), (0, 0)) && !goes(true, (4, 2), (0, far)));
        assert!(goes(false, (2, 4), (0, far)));
    }

    #[test]
    fn aggrieved_networks_of_one_tongue_leave_together() {
        let (mut w, m) = world(30);
        speak(&mut w, &m[20..], GREEK);
        // Two Greek networks, one of them under the chief, and a content third.
        for (head, theirs) in [(20, 21..24), (24, 25..27), (27, 28..30)] {
            theirs.for_each(|k| w.sim_mut(m[k]).patron = Some(m[head]));
        }
        w.sim_mut(m[24]).patron = Some(m[0]);
        (1..20).for_each(|k| w.sim_mut(m[k]).patron = Some(m[0]));
        (w.sim_mut(m[20]).grievance, w.sim_mut(m[24]).grievance) = (0.9, 0.6);
        let f = Factions::build(&mut w);
        assert_eq!(separatists(&w, &f, f.pos_of(m[20]).unwrap()), Some(vec![f.pos_of(m[24]).unwrap()]));
        assert_eq!(separatists(&w, &f, f.pos_of(m[27]).unwrap()), None, "not aggrieved");
        f.release(&mut w);
        for _ in 0..2000 {
            // A tenth of it fades before anyone acts on it.
            (w.sim_mut(m[20]).grievance, w.sim_mut(m[24]).grievance) = (1.0, 0.7);
            politics::politics_stage(&mut w);
            if !w.new_tribes.is_empty() {
                break;
            }
        }
        let new = w.new_tribes.first().expect("they leave in the end");
        assert_eq!(new.language.family, GREEK);
        assert!(new.members.contains(&m[20]) && !new.members.contains(&m[0]));
        assert!(w.stats.tongues.ethnic_splits + w.stats.tongues.revivals >= 2);
    }

    /// Basques who conquered a Greek tribe, one of whose people has gathered a
    /// warband since; `strong` enough to beat them, or not. Returns the world with
    /// the empire active, its people, the Greeks, and how the Greeks spoke.
    fn empire(strong: bool) -> (World, Vec<SimId>, Vec<SimId>, Language) {
        let mut w = World::new(bare(2, 24), 5);
        alike(&mut w, 0, BASQUE);
        alike(&mut w, 1, GREEK);
        let (us, them) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.tribes[0].chief = Some(us[0]);
        let greek = w.tribes[1].language.clone();
        let mut customs = w.tribes[0].customs;
        for k in [culture::SPARE_MEN, culture::SPARE_WOMEN, culture::SPARE_CHILDREN] {
            customs[k] = 1.0;
        }
        intertribal::absorb(&mut w, 0, 1, us[0], &us[..5], &customs);
        let them: Vec<SimId> = them.into_iter().filter(|&id| w.sim(id).alive && w.sim(id).partner.is_none()).collect();
        assert!(them.len() > 10 && w.tribes[1].members.is_empty());
        for &id in us.iter().chain(&them) {
            let foreign = them.contains(&id);
            let power = if foreign == strong { 95.0 } else { 5.0 };
            let s = w.sim_mut(id);
            (s.patron, s.grievance, s.sits_out, s.tribe) = (None, if foreign { 1.5 } else { 0.0 }, false, 0);
            for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                s.traits.set(t, power);
            }
            s.traits.set(Trait::Loyalty, 90.0);
        }
        w.sim_mut(them[0]).patron = Some(us[0]);
        w.activate(0);
        w.tribe.customs[culture::HARSHNESS] = 0.9;
        warbands::form(&mut w, them[0], &them[1..5]);
        (w, us, them, greek)
    }

    /// Let months go by until someone rises.
    fn wait(w: &mut World) {
        for _ in 0..3000 {
            let f = Factions::build(w);
            let rose = independence_stage(w, &f);
            f.release(w);
            if rose {
                return;
            }
        }
        panic!("nobody rose");
    }

    #[test]
    fn conquered_greeks_win_their_freedom_and_their_language_back() {
        let (mut w, us, them, greek) = empire(true);
        wait(&mut w);
        let t = w.stats.tongues.clone();
        assert_eq!((t.uprisings, t.uprisings_won, t.ethnic_splits, t.revivals), (1, 1, 1, 1));
        w.activate(0);
        let free = w.new_tribes.pop().expect("a tribe of their own");
        let new = free.id;
        let told = w.chronicle.iter().rfind(|e| e.kind == ChronicleKind::War).unwrap();
        assert_eq!((told.rank, told.text.as_str()), (3, format!("{} led a Greek uprising against the {} and founded the {}", person(them[0]), people(0), people(new)).as_str()));
        w.settle(free);
        let free = w.tribes.iter().find(|t| t.id == new).unwrap();
        assert_eq!(free.language.family, GREEK);
        // Their forebears' own, but for a sound or two.
        let sounds = |l: &Language| format!("{l:?}").split(',').map(str::to_string).collect::<Vec<_>>();
        let (old, now) = (sounds(&greek), sounds(&free.language));
        assert!(old.iter().zip(&now).filter(|(a, b)| a != b).count() <= 3, "{old:?} {now:?}");
        assert!(free.members.contains(&them[0]) && !free.members.contains(&us[0]) && !free.cells.is_empty());
        // Spouses come along, whatever they speak.
        let greek = |id: SimId| w.sim(id).tongue as usize == GREEK;
        assert!(free.members.iter().all(|&id| greek(id) || marriage::spouses(w.sim(id)).into_iter().any(greek)));
        assert!((w.relation(0, new) + ENEMIES).abs() < 1e-6, "and no love lost");
        assert!(w.chronicle.last().unwrap().text.contains("speak Greek, the tongue of their forebears"));
        assert!(w.sim(them[0]).patron.is_none());
    }

    #[test]
    fn those_who_rise_and_lose_are_killed_forgiven_or_driven_out() {
        let mut ends = [0; 3];
        for seed in 0..40 {
            let (mut w, us, them, _) = empire(false);
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            w.tongue_rng = ChaCha8Rng::seed_from_u64(seed);
            wait(&mut w);
            if w.stats.tongues.uprisings_won > 0 {
                continue;
            }
            assert!(w.new_tribes.is_empty() && w.tribe.chief == Some(us[0]));
            let told = w.chronicle.last().unwrap();
            assert_eq!(told.rank, 2);
            let end = ["was killed", "was forgiven", "was driven out"].iter().position(|e| told.text.ends_with(e)).expect("one of these");
            assert_eq!(!w.sim(them[0]).alive, end == 0);
            assert_eq!(w.exiles.iter().any(|x| x.0 == them[0]), end == 2);
            ends[end] += 1;
        }
        assert!(ends.iter().all(|&n| n > 0) && ends.iter().sum::<i32>() > 30, "{ends:?}");
    }

    /// Whether anyone rises in 500 tries.
    fn months(w: &mut World) -> bool {
        let f = Factions::build(w);
        let rose = (0..500).any(|_| independence_stage(w, &f));
        f.release(w);
        rose
    }

    /// Whom `r` would take along if they left over their speech.
    fn others(w: &mut World, r: SimId) -> Option<Vec<SimId>> {
        let f = Factions::build(w);
        let others = separatists(w, &f, f.pos_of(r).unwrap()).map(|o| o.into_iter().map(|j| f.adults[j]).collect());
        f.release(w);
        others
    }

    #[test]
    fn a_leader_whose_people_speak_as_the_tribe_does_leads_no_ethnic_split() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[10..13], GREEK);
        (11..18).for_each(|k| w.sim_mut(m[k]).patron = Some(m[10]));
        w.sim_mut(m[10]).grievance = 0.9;
        assert_eq!(others(&mut w, m[10]), None, "3 of 8 speak Greek");
        speak(&mut w, &m[13..15], GREEK);
        assert_eq!(others(&mut w, m[10]), Some(vec![]), "5 of 8");
        // Nor an uprising, however strong.
        let (mut w, us, them, _) = empire(true);
        speak(&mut w, &them[8..], BASQUE);
        us[5..].iter().for_each(|&id| w.sim_mut(id).patron = Some(them[0]));
        assert!(us[5..].iter().filter(|&&id| w.sim(id).alive).count() > 8);
        assert!(!months(&mut w));
        speak(&mut w, &us[5..], GREEK);
        assert!(months(&mut w), "once they all speak it");
    }

    #[test]
    fn outcasts_do_not_part_over_their_speech() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[10..16], GREEK);
        (11..16).for_each(|k| w.sim_mut(m[k]).patron = Some(m[10]));
        w.sim_mut(m[10]).grievance = 0.9;
        assert!(others(&mut w, m[10]).is_some());
        w.tribe.outcast = Some(crate::outcasts::Outcast { from: 0, judge: None });
        assert_eq!(others(&mut w, m[10]), None);
    }

    #[test]
    fn a_network_leaves_alone_if_too_few_would_stay_without_its_kind() {
        let (mut w, m) = world(30);
        w.cfg.challenges = false;
        speak(&mut w, &m[3..], GREEK);
        // All but three would go: the head's own, and the chief's aggrieved clients.
        let reset = |w: &mut World| {
            for (k, &id) in m.iter().enumerate().skip(1) {
                let s = w.sim_mut(id);
                s.patron = if k == 3 { None } else { Some(if (4..8).contains(&k) { m[3] } else { m[0] }) };
                s.grievance = if k == 3 { 1.5 } else if k < 8 { 0.0 } else { 0.7 };
            }
        };
        reset(&mut w);
        assert_eq!(others(&mut w, m[3]).map(|o| o.len()), Some(22));
        for _ in 0..3000 {
            reset(&mut w);
            politics::politics_stage(&mut w);
            if !w.new_tribes.is_empty() {
                break;
            }
        }
        let new = w.new_tribes.first().expect("they leave in the end");
        assert_eq!(new.members, m[3..8], "only their own network");
        assert_eq!(w.stats.tongues.ethnic_splits, 0);
    }

    #[test]
    fn a_captain_out_of_the_chiefs_reach_does_not_rise() {
        let (mut w, us, them, _) = empire(true);
        w.cfg.camps = true;
        w.month = (0..12).find(|&k| { w.month = k; !camp::gathered(&w) }).expect("a lean month");
        let (here, there) = (w.tribe.cells[0], w.tribe.cells[1]);
        us.iter().for_each(|&id| w.sim_mut(id).camp = here);
        them.iter().for_each(|&id| w.sim_mut(id).camp = there);
        assert!(!months(&mut w), "camped apart");
        w.sim_mut(them[0]).camp = here;
        assert!(months(&mut w), "camped with the chief");
    }

    #[test]
    fn the_chiefs_hired_fighters_stay_with_the_chief() {
        let (mut w, m) = world(20);
        speak(&mut w, &m[10..17], GREEK);
        (11..16).for_each(|k| w.sim_mut(m[k]).patron = Some(m[10]));
        w.sim_mut(m[10]).grievance = 0.9;
        w.sim_mut(m[16]).grievance = 0.9;
        assert!(free_to_go(&w, m[16]));
        assert_eq!(others(&mut w, m[10]), Some(vec![m[16]]));
        let s = w.sim_mut(m[16]);
        (s.role, s.retainer_of) = (Some(specialists::Role::Fighter), Some(m[0]));
        assert!(!free_to_go(&w, m[16]));
        assert_eq!(others(&mut w, m[10]), Some(vec![]));
        w.sim_mut(m[16]).retainer_of = Some(m[1]);
        assert!(free_to_go(&w, m[16]), "someone else's may go");
    }

    #[test]
    fn a_forgiven_captain_keeps_none_who_rose_with_them() {
        let (mut w, m) = world(20);
        w.sim_mut(m[5]).patron = Some(m[0]);
        w.sim_mut(m[7]).patron = Some(m[8]);
        w.sim_mut(m[9]).patron = Some(m[10]);
        (w.sim_mut(m[5]).store, w.sim_mut(m[6]).store) = (0.0, 4.0);
        let before: Vec<Place> = [6, 7, 9, 5].map(|k| Place { id: m[k], patron: w.sim(m[k]).patron, store: w.sim(m[k]).store }).into();
        social::change_patron(&mut w, m[5], None);
        [6, 7, 9].iter().for_each(|&k| social::change_patron(&mut w, m[k], Some(m[5])));
        assert_eq!((w.sim(m[5]).store, w.sim(m[6]).store), (4.0, 0.0));
        w.sim_mut(m[10]).alive = false;
        stand_down(&mut w, m[5], m[0], &before);
        let patron = |k: usize| w.sim(m[k]).patron;
        assert_eq!([patron(5), patron(6), patron(7), patron(9)], [Some(m[0]), None, Some(m[8]), Some(m[0])]);
        assert_eq!(w.sim(m[6]).store, 4.0);
    }

    #[test]
    fn a_people_that_dies_out_leaves_its_speech_behind() {
        let mut w = World::new(bare(2, 10), 5);
        alike(&mut w, 0, BASQUE);
        alike(&mut w, 1, GREEK);
        let greek = w.tribes[1].language.clone();
        w.dialects[GREEK] = None;
        for id in w.tribes[1].members.clone() {
            w.sim_mut(id).alive = false;
        }
        w.step();
        assert_eq!(w.tribes.len(), 1);
        assert_eq!(format!("{:?}", w.dialects[GREEK]), format!("{:?}", Some(greek)));
    }

    #[test]
    fn nobody_rises_against_their_own_or_without_cause() {
        let (mut w, us, ..) = empire(true);
        w.sim_mut(us[0]).tongue = GREEK as u8;
        assert!(!months(&mut w), "a chief who speaks as they do");
        // Where the chief is the foreigner, it is told as a rising against them.
        let (mut w, ..) = empire(true);
        w.tribe.language = w.dialect(GREEK);
        wait(&mut w);
        assert!(w.chronicle.iter().any(|e| e.text.contains("led a rising against the foreign chief of the") && e.text.contains("and founded the")));
        let (mut w, _, them, _) = empire(true);
        w.tribe.customs[culture::HARSHNESS] = 0.1;
        w.sim_mut(them[0]).grievance = 0.0;
        assert!(!months(&mut w), "a mild chief of their own faith");
        let (mut w, ..) = empire(true);
        w.tribe.cells.truncate(1);
        assert!(!months(&mut w), "no land to part with");
    }

    // ---- Whole worlds ----

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there were tongues (at 6e68dce).
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(3, 0, 0xc4c4_dd60), (8, 4, 0x8a3a_061d)] {
            let mut w = World::new(Config { years: 40, farming_tribes, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
            let fresh = w.tongue_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert!(w.tongue_rng == fresh, "no draws");
            assert!(w.sims.iter().all(|s| s.tongue == 0));
            assert_eq!(w.stats.tongues, Tally::default());
            assert!(w.stats.yearly.iter().all(|y| (y.minority_share, y.mixed_tribes, y.assimilated, y.ethnic_splits) == (0.0, 0, 0, 0)));
        }
    }

    #[test]
    fn minorities_live_on_in_a_whole_world_and_it_comes_out_the_same_again() {
        let run = || {
            let mut w = World::new(Config { years: 60, farming_tribes: 4, ..Config::flat() }, 5);
            w.run();
            w
        };
        let w = run();
        let t = &w.stats.tongues;
        assert!(t.assimilated > 0 && t.raised_in_majority > 0 && t.ethnic_splits >= t.uprisings_won && t.uprisings >= t.uprisings_won, "{t:?}");
        assert!(w.stats.yearly.iter().any(|y| y.minority_share > 0.02 && y.minority_share < 0.8 && y.mixed_tribes > 0));
        assert!(!w.is_extinct());
        // Whatever is spoken now came with the founders.
        let brought: Vec<&str> = w.founders.iter().map(|f| f.family).collect();
        assert!(w.population().all(|s| brought.contains(&names::family_name_of(w.cfg.levant, s.tongue as usize))));
        assert!(w.tribes.iter().all(|t| brought.contains(&t.language.family_name())));
        assert_eq!(run().fingerprint(), w.fingerprint());
    }
}
