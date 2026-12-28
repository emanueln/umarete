//! Adventuring bachelors: unmarried, ambitious men who strike out for land, a seat, or the sea.
//!
//! Polygyny, royal harems, and slave concubinage concentrate wives among high-standing men.
//! Locked-out bachelors already join warbands and raid more eagerly; here, an ambitious non-chief
//! captain backed mostly by unmarried, childless comrades can march (or sail) out with a host of
//! fellow bachelors to settle open ground, seize a border parcel from a weaker neighbour, or take
//! their seat outright (and their captive women as wives). Beaten remnants may scatter into the
//! wild as outcasts.
//!
//! On the coast, poor marriage prospects also feed `offmap::itch` as a motive (`Why::Fortune`) to
//! put to sea over the horizon, where descendants may later return as raiders or settlers.
//!
//! `--no-adventurers` turns all of this off (zero draws from `World::adventurers_rng`, zero royal
//! extra wives, zero `Why::Fortune` weight).

use crate::ancestors;
use crate::belief;
use crate::bondage;
use crate::camp::{self, NO_CAMP};
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::granary;
use crate::herds;
use crate::intertribal;
use crate::levies;
use crate::outcasts;
use crate::pantheon;
use crate::politics;
use crate::ships;
use crate::sieges;
use crate::sim::{SimId, ages};
use crate::specialists;
use crate::statecraft;
use crate::tech;
use crate::tongue;
use crate::tribute;
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Months before the same people launch another adventurer expedition.
const COOLDOWN: u32 = 12 * 4;
/// Minimum living adults in the origin tribe before a bachelor host leaves.
const MIN_ORIGIN_ADULTS: usize = 14;
/// Minimum adults left behind in the origin tribe after volunteers depart.
const MIN_LEFT: usize = 8;
/// Host size bounds (leader included).
const MIN_HOST: usize = 4;
const MAX_HOST: usize = 18;
/// Minimum leader ambition to launch an expedition.
const CAPTAIN_AMBITION: f32 = 55.0;
/// Base monthly launch rate before ambition, band bonus, squeeze, pool size, ferocity, and levy season.
const BASE_RATE: f32 = 0.015;
/// Extra wives allowed to a sitting king in a polygynous kingdom (`polygyny >= 0.25`).
const ROYAL_EXTRA_WIVES: usize = 2;
/// Highest relation at which a neighbour is still attacked (skip close allies).
const MAX_RELATION: f32 = 0.35;
/// Odds thresholds for conquering a seat outright vs carving off a border parcel.
const CONQUEST_ODDS: f32 = 0.90;
const PARCEL_ODDS: f32 = 0.85;
/// Mounted strength bonus when enough of the host rides.
const RIDERS_EDGE: f32 = 0.3;
/// Chance that beaten adventurers scatter into the wild as outcasts rather than straggling home.
const SCATTER_CHANCE: f64 = 0.55;
/// Relation shifts on settling, parcel seizure, and failed attacks.
const SETTLE_WARMTH: f32 = 0.15;
const PARCEL_HOSTILITY: f32 = -0.6;
const FAIL_HOSTILITY: f32 = -0.25;

pub fn on(world: &World) -> bool {
    world.cfg.adventurers
}

/// Per-origin-tribe cooldown state.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub(crate) last: BTreeMap<u32, u32>,
}

/// Cumulative outcomes over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub expeditions: u32,
    pub settled: u32,
    pub parcel_won: u32,
    pub conquered: u32,
    pub failed: u32,
    pub scattered: u32,
    pub sailed: u32,
    pub sailors: u32,
}

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub bands: u32,
    pub realms: u32,
    pub conquests: u32,
    pub sailed: u32,
}

pub(crate) const CSV_HEAD: &str = ",adventurer_bands,adventurer_realms,adventurer_conquests,bachelors_sailed";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{}", self.bands, self.realms, self.conquests, self.sailed)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.adventurers;
    Year {
        bands: t.expeditions,
        realms: t.settled + t.parcel_won + t.conquered,
        conquests: t.conquered,
        sailed: t.sailors,
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.adventurers;
    format!(
        "Adventurers: {} expeditions set out ({} settled open land, {} seized a parcel, {} conquered a seat, {} failed with {} scattered into the wild); {} bachelor parties ({} people) sailed for fortune",
        t.expeditions, t.settled, t.parcel_won, t.conquered, t.failed, t.scattered, t.sailed, t.sailors
    )
}

/// Extra wives a sitting king in a polygynous kingdom may take beyond ordinary standing.
pub(crate) fn royal_wives(world: &World, id: SimId) -> usize {
    if !on(world) || !world.cfg.statecraft {
        return 0;
    }
    let t = world.tribe_around(id);
    if t.chief == Some(id) && t.state.regime == statecraft::Regime::Kingship && t.customs[culture::POLYGYNY] >= 0.25 {
        ROYAL_EXTRA_WIVES
    } else {
        0
    }
}

/// Pure read-only measure (0..1) of how sharply polygyny, concubinage, and sex balance
/// squeeze unmarried free men in tribe `t`.
pub(crate) fn marriage_squeeze(world: &World, t: usize) -> f32 {
    let (mut men, mut single_men, mut women, mut single_women, mut extra_wives, mut concubines) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    for &id in &world.tribes[t].members {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() {
            continue;
        }
        if s.concubine_of.is_some() {
            concubines += 1;
        }
        if s.bond.is_some() || s.is_bound(world.month) {
            continue;
        }
        if s.is_female() {
            women += 1;
            if s.partner.is_none() && s.concubine_of.is_none() {
                single_women += 1;
            }
        } else {
            men += 1;
            extra_wives += s.wives.len() as u32;
            if s.partner.is_none() {
                single_men += 1;
            }
        }
    }
    let shortage = ((single_men as f32 - single_women as f32).max(0.0) / single_men.max(1) as f32).clamp(0.0, 1.0);
    let harem = (2.5 * (extra_wives + concubines) as f32 / women.max(1) as f32).clamp(0.0, 1.0);
    let locked_out = (single_men as f32 / men.max(1) as f32).clamp(0.0, 1.0);
    (shortage + 0.6 * harem + 0.5 * locked_out).clamp(0.0, 1.0)
}

/// Overseas emigration itch for an unmarried, childless man feeling the local marriage squeeze.
pub(crate) fn bachelor_itch(world: &World, t: usize, id: SimId, squeeze: f32) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let s = world.sim(id);
    if s.is_female() || s.partner.is_some() || !s.children.is_empty() || s.age < ages::ADULT + 24 {
        return 0.0;
    }
    let waited = ((s.age.saturating_sub(ages::ADULT)) as f32 / (12.0 * 6.0)).clamp(0.25, 1.0);
    let standing = world.tribes[t].standing.get(&id).copied().unwrap_or(0.5);
    let low_prospects = (1.15 - 0.65 * standing).clamp(0.3, 1.15);
    let landless = if s.fields.is_empty() { 1.2 } else { 0.7 };
    let base = 0.2 + 0.8 * squeeze;
    (0.75 * base * waited * low_prospects * landless).clamp(0.0, 1.0)
}

fn is_bachelor(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    !crate::living::is(world, id)
        && s.alive
        && s.is_adult()
        && !s.is_female()
        && s.partner.is_none()
        && s.children.is_empty()
        && s.bond.is_none()
        && !s.is_bound(world.month)
        && !s.sits_out
        && specialists::goes_to_war(s)
}

#[derive(Clone)]
enum Aim {
    Settle(Vec<usize>),
    Conquest(usize),
    Parcel(usize, usize),
}

/// Once a month (between tribes' months, after `warlord_stage`), an ambitious bachelor may
/// gather fellow unmarried, childless men to settle open land, seize a parcel, or conquer a
/// weaker neighbour's seat. Warband captains and sworn comrades lead and join more readily.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for a in 0..world.tribes.len() {
        let a_id = world.tribes[a].id;
        if world.tribes[a].outcast.is_some()
            || world.tribes[a].members.is_empty()
            || world.tribes[a].civil_war.is_some()
            || sieges::busy(world, a_id)
            || world.adventurers.last.get(&a_id).is_some_and(|&m| world.month < m + COOLDOWN)
        {
            continue;
        }
        let adults: Vec<SimId> = world.tribes[a].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
        if adults.len() < MIN_ORIGIN_ADULTS {
            continue;
        }
        let chief = world.tribes[a].chief;
        let bachelors: Vec<SimId> = adults
            .iter()
            .copied()
            .filter(|&id| {
                let s = world.sim(id);
                chief != Some(id) && is_bachelor(world, id) && !specialists::is_priest(s) && s.role != Some(specialists::Role::Scribe)
            })
            .collect();
        if bachelors.len() < MIN_HOST {
            continue;
        }
        let leader = bachelors
            .iter()
            .copied()
            .filter(|&id| world.sim(id).t(Trait::Ambition) >= CAPTAIN_AMBITION)
            .max_by(|&x, &y| {
                let score = |id: SimId| {
                    let s = world.sim(id);
                    let band = if warbands::led_by(world, id).is_some() { 2.5 } else if warbands::of(world, id).is_some() { 1.4 } else { 1.0 };
                    warbands::prowess(world, id) * (s.t(Trait::Ambition) / 100.0) * (1.0 + warbands::renown(s)) * band
                };
                score(x).total_cmp(&score(y)).then(y.cmp(&x))
            });
        let Some(leader) = leader else { continue };
        let ambition = world.sim(leader).t(Trait::Ambition);
        let squeeze = marriage_squeeze(world, a);
        let ferocity = world.tribes[a].customs[culture::FEROCITY];
        let drive = ((ambition - 45.0) / 55.0).clamp(0.0, 1.0);
        let band_bonus = if warbands::led_by(world, leader).is_some() { 1.5 } else if warbands::of(world, leader).is_some() { 1.2 } else { 0.8 };
        let pressure = 0.2 + 1.8 * squeeze;
        let pool = (bachelors.len() as f32 / 8.0).clamp(0.5, 2.0);
        let chance = (BASE_RATE * drive * band_bonus * pressure * pool * (0.5 + ferocity) * levies::season(world, a) as f32).clamp(0.0, 1.0);
        if !world.adventurers_rng.gen_bool(chance as f64) {
            continue;
        }
        let party = assemble_host(world, &adults, leader, &bachelors, squeeze);
        if party.len() < MIN_HOST {
            continue;
        }
        let Some(aim) = choose_aim(world, a, leader, &party, ferocity, ambition) else { continue };
        world.adventurers.last.insert(a_id, world.month);
        world.stats.adventurers.expeditions += 1;
        launch(world, a, leader, party, aim);
    }
}

fn assemble_host(world: &mut World, adults: &[SimId], leader: SimId, bachelors: &[SimId], squeeze: f32) -> Vec<SimId> {
    let room = adults.len().saturating_sub(MIN_LEFT).min(MAX_HOST);
    if room < MIN_HOST {
        return Vec::new();
    }
    let mut party = vec![leader];
    let band = warbands::of(world, leader);
    if let Some(b) = band {
        let comrades: Vec<SimId> = bachelors.iter().copied().filter(|&id| id != leader && warbands::of(world, id) == Some(b)).collect();
        for m in comrades {
            if party.len() >= room {
                break;
            }
            if world.adventurers_rng.gen_bool(0.85) {
                party.push(m);
            }
        }
    }
    let fame = warbands::renown(world.sim(leader));
    let mut volunteers: Vec<(f32, SimId)> = bachelors
        .iter()
        .copied()
        .filter(|id| !party.contains(id))
        .map(|id| {
            let s = world.sim(id);
            let near = if camp::same(world, id, leader) { 1.3 } else { 0.85 };
            let score = (0.4 + 0.6 * s.t(Trait::Ambition) / 100.0) * (0.6 + squeeze) * near * (0.8 + 0.4 * fame);
            (score, id)
        })
        .collect();
    volunteers.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
    for (score, id) in volunteers {
        if party.len() >= room {
            break;
        }
        let chance = (0.45 + 0.45 * score).clamp(0.0, 0.95) as f64;
        if world.adventurers_rng.gen_bool(chance) {
            party.push(id);
        }
    }
    party
}

fn host_power(world: &World, party: &[SimId]) -> f32 {
    let base: f32 = party.iter().map(|&id| world.sim(id).combat_power(world) * warbands::formation_bonus(world, id, party)).sum();
    let riding = herds::riding(world, party);
    if riding >= herds::RIDERS { base * (1.0 + RIDERS_EDGE * riding) } else { base }
}

fn choose_aim(world: &World, a: usize, captain: SimId, party: &[SimId], ferocity: f32, ambition: f32) -> Option<Aim> {
    let a_id = world.tribes[a].id;
    let power = host_power(world, party);
    let (boats, home) = (tech::has_boats(world, a), intertribal::muster_ground(world, a));
    let mut targets = intertribal::neighbours_of(world, a);
    if world.cfg.horses && herds::riding(world, party) >= herds::RIDERS {
        targets.extend(intertribal::ridden_to(world, a, &targets));
    }
    if boats {
        targets.extend(intertribal::rowed_to(world, a, &targets));
    }
    targets.sort_unstable();
    targets.dedup();
    let mut best_conquest: Option<(f32, usize)> = None;
    let mut best_parcel: Option<(f32, usize, usize)> = None;
    for t in targets {
        let t_id = world.tribes[t].id;
        if t == a
            || world.tribes[t].outcast.is_some()
            || world.tribes[t].members.is_empty()
            || world.tribes[t].cells.is_empty()
            || world.relation(a_id, t_id) > MAX_RELATION
            || sieges::busy(world, t_id)
            || tribute::peace(world, a_id, t_id) == 0.0
            || crate::letters::peace(world, a_id, t_id) < 1.0
            || crate::statecraft::allied(world, a_id, t_id)
        {
            continue;
        }
        let help = tribute::help(world, a_id, t);
        let guard = intertribal::defence(world, t) * intertribal::river_line(world, a, intertribal::main_camp(world, t)) + help;
        let conquest_odds = power / guard.max(1.0);
        if conquest_odds >= CONQUEST_ODDS
            && (boats || !intertribal::over_sea(world, captain, &home, t, intertribal::Attack::Conquest))
            && best_conquest.is_none_or(|(o, _)| conquest_odds > o)
        {
            best_conquest = Some((conquest_odds, t));
        } else if world.tribes[t].cells.len() >= 2 {
            let mut best_cell: Option<(f32, usize)> = None;
            let ours = &world.tribes[a].cells;
            for &cell in &world.tribes[t].cells {
                let border = world.land.neighbours(cell).iter().any(|n| ours.contains(n));
                let by_sea = boats && ships::by_galley(world, a, cell);
                if !border && !by_sea {
                    continue;
                }
                if !boats && intertribal::over_sea(world, captain, &home, t, intertribal::Attack::Land(cell)) {
                    continue;
                }
                let pguard = intertribal::local_defence(world, a, t, cell) + help;
                let odds = power / pguard.max(1.0);
                if odds >= PARCEL_ODDS && best_cell.is_none_or(|(o, _)| odds > o) {
                    best_cell = Some((odds, cell));
                }
            }
            if let Some((odds, cell)) = best_cell
                && best_parcel.is_none_or(|(o, _, _)| odds > o)
            {
                best_parcel = Some((odds, t, cell));
            }
        }
    }
    if let Some((_, t)) = best_conquest {
        return Some(Aim::Conquest(t));
    }
    if let Some((_, t, cell)) = best_parcel
        && (ferocity >= 0.35 || ambition >= 70.0)
    {
        return Some(Aim::Parcel(t, cell));
    }
    let open = world.land.open_land_near(&world.tribes[a].cells, 2, tech::outfit(world, &world.tribes[a]));
    if !open.is_empty() {
        return Some(Aim::Settle(open));
    }
    best_parcel.map(|(_, t, cell)| Aim::Parcel(t, cell))
}

fn found_realm(world: &mut World, a: usize, group: &[SimId], cells: &[usize], camp_override: Option<usize>, leader: SimId) -> usize {
    let a_id = world.tribes[a].id;
    let c_id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let src = &world.tribes[a];
    let mut tribe = Tribe::new(c_id, src.election);
    tribe.language = src.language.clone();
    tribe.customs = src.customs;
    tribe.policy = src.policy;
    tribe.sharing = src.sharing;
    tribe.pantheon = src.pantheon.clone();
    tribe.calendar = src.calendar.clone();
    tribe.era = src.era;
    tribe.reached = src.reached;
    tribe.reached_at = src.reached_at;
    tribe.gates = src.gates;
    tribe.surplus = src.surplus;
    tribe.memory = src.memory;
    tribe.shaken_until = src.shaken_until;
    tribe.nomads = src.nomads;
    tribe.mean_ancestry = src.mean_ancestry;
    tribe.mean_kin_preference = src.mean_kin_preference;
    world.tribes.push(tribe);
    let c = world.tribes.len() - 1;

    leave_grain_and_fields(world, a, group);
    intertribal::move_household(world, a, c, group, leader);
    for &cell in cells {
        world.land.owner[cell] = c_id;
        world.tribes[c].cells.push(cell);
    }
    let camp_cell = camp_override.or_else(|| {
        cells.iter().copied().max_by(|&x, &y| world.land.fertility.arable(x).total_cmp(&world.land.fertility.arable(y)).then(y.cmp(&x)))
    });
    if world.cfg.camps
        && let Some(at) = camp_cell
    {
        granary::follow(world, c, group, at);
        for &m in group {
            world.sim_mut(m).camp = at;
        }
    }
    for &m in group {
        world.sim_mut(m).tribe = c_id;
    }
    if world.cfg.belief {
        world.tribes[c].faith = belief::tribe_faith(world, &world.tribes[c]);
        world.tribes[c].gods = pantheon::gods_among(world, &world.tribes[c].members);
    }
    let spoken = world.tribes[a].language.clone();
    let members = world.tribes[c].members.clone();
    let lang = tongue::daughter(world, &spoken, &members);
    world.tribes[c].name = world.name_tribe(&lang);
    world.tribes[c].language = lang;
    world.tribes[c].territory = world.land.capacity_of(&world.tribes[c].cells);
    world.arrive(c, Some(a_id));
    world.chronicle.pop();
    if world.sim(leader).alive && world.tribes[c].members.contains(&leader) {
        let before_chief = world.chronicle.len();
        world.activate(c);
        politics::install_chief(world, leader);
        world.activate(c);
        // Fold chief installation into the founding/conquest event rather than doubling it.
        world.chronicle.truncate(before_chief);
    }
    c
}

fn launch(world: &mut World, a: usize, captain: SimId, party: Vec<SimId>, aim: Aim) {
    let a_id = world.tribes[a].id;
    match aim {
        Aim::Settle(cells) => {
            let n = party.len().saturating_sub(1);
            let over = !world.land.joined(&world.tribes[a].cells, &cells);
            let c = found_realm(world, a, &party, &cells, None, captain);
            let c_id = world.tribes[c].id;
            world.stats.terrain.sea_crossings += over as u32;
            world.shift_relation(a_id, c_id, SETTLE_WARMTH);
            world.stats.adventurers.settled += 1;
            let text = format!("{} and {n} unmarried men of the {} struck out into open land and founded the {}", person(captain), people(a_id), people(c_id));
            world.chronicle(ChronicleKind::Tribe, 2, c_id, text);
        }
        Aim::Conquest(b) => fight(world, a, b, captain, party, None),
        Aim::Parcel(b, cell) => fight(world, a, b, captain, party, Some(cell)),
    }
}

/// Wrap `farm::leave_behind` so surplus grain from heirless bachelors is not dropped silently.
fn leave_grain_and_fields(world: &mut World, a: usize, group: &[SimId]) {
    let grain_before: f32 = world.tribes[a].members.iter().filter(|&&id| world.sim(id).alive).map(|&id| world.sim(id).grain).sum();
    let (seed_sum, seed_n) = group.iter().filter(|&&id| world.sim(id).grain > 0.0).fold((0.0f32, 0u32), |(s, n), &id| (s + world.sim(id).seed, n + 1));
    let seed = if seed_n > 0 { seed_sum / seed_n as f32 } else { 0.0 };
    farm::leave_behind(world, a, group);
    let grain_after: f32 = world.tribes[a].members.iter().filter(|&&id| world.sim(id).alive).map(|&id| world.sim(id).grain).sum();
    let dropped = (grain_before - grain_after).max(0.0);
    if dropped <= 1e-4 {
        return;
    }
    let stays = |&id: &SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && s.bond.is_none() && !group.contains(&id)
    };
    let keeper = world.tribes[a].chief.filter(|c| stays(c)).or_else(|| world.tribes[a].members.iter().copied().find(stays));
    if let Some(keeper) = keeper {
        farm::add_grain(world.sim_mut(keeper), dropped, seed);
    } else {
        world.stats.left_behind += f64::from(dropped);
    }
}

/// Pick a passable parcel beside `at` that holds no living enemy camp (unowned preferred).
fn safe_scatter_cell(world: &World, b: usize, at: usize) -> Option<usize> {
    let enemy_camp = |c: usize| world.tribes[b].members.iter().any(|&m| world.sim(m).alive && world.sim(m).camp == c);
    let mut options: Vec<usize> = world.land.neighbours(at).into_iter().filter(|&c| !world.land.is_sea(c) && !enemy_camp(c)).collect();
    options.sort_by_key(|&c| (world.land.owner[c] != crate::land::NO_OWNER, c));
    options.into_iter().next()
}

fn fight(world: &mut World, a: usize, b: usize, captain: SimId, party: Vec<SimId>, parcel: Option<usize>) {
    let a_id = world.tribes[a].id;
    let b_id = world.tribes[b].id;
    let attack = parcel.map_or(intertribal::Attack::Conquest, intertribal::Attack::Land);
    let over = intertribal::over_sea(world, captain, &intertribal::muster_ground(world, a), b, attack);
    let customs = intertribal::war_customs(world, a, b);
    let their_ferocity = intertribal::war_customs(world, b, a)[culture::FEROCITY];
    let zeal = (belief::zeal(world, a, b), belief::zeal(world, b, a));
    let battlefield = parcel.or_else(|| intertribal::main_camp(world, b));
    let hold = match parcel {
        Some(at) => ancestors::hold(world, &world.tribes[b], at),
        None => intertribal::hold_of_camps(world, b),
    };
    let turnout = intertribal::defence_turnout(world, &world.tribes[b], |turnout| (turnout * ancestors::stand(hold)).min(1.0)) as f64;
    let division = world.tribes[b].customs[culture::DIVISION];
    let adults: Vec<SimId> = world.tribes[b]
        .members
        .iter()
        .copied()
        .filter(|&id| world.sim(id).alive && world.sim(id).is_adult() && specialists::goes_to_war(world.sim(id)))
        .collect();
    let mut defenders: Vec<SimId> = adults
        .into_iter()
        .filter(|&id| {
            let steps = match (parcel, world.sim(id).camp) {
                (Some(at), from) if from != NO_CAMP => camp::distance(world, at, from),
                _ => 0,
            };
            let chance = (turnout * culture::fights(world.sim(id), division) as f64 / (1.0 + steps as f64)).clamp(0.0, 1.0);
            specialists::is_fighter(world.sim(id)) || world.adventurers_rng.gen_bool(chance)
        })
        .collect();
    let helpers = tribute::defenders_against(world, a_id, b, battlefield, &party);
    defenders.extend(helpers.iter().flat_map(|x| &x.fighters));
    let def_fort = match parcel {
        Some(cell) if world.cfg.camps => camp::fort(world, cell),
        _ => intertribal::tribe_fort(world, b),
    };
    let ground = battlefield.map_or(1.0, |c| world.land.high_ground(c)) * intertribal::river_line(world, a, battlefield);
    world.stats.terrain.sea_crossings += over as u32;
    let broke = crate::letters::breach(world, a, b) + &crate::statecraft::breach(world, a, b);
    let host_len = party.len();
    let mark = world.chronicle.len();
    let war = crate::ravages::campaign(world, a, b, captain);
    let won = intertribal::battle(world, &party, &defenders, (customs[culture::FEROCITY], their_ferocity), zeal, (def_fort, ground, battlefield), ("in battle", war.map(crate::ravages::Battle::March)));
    tribute::served(world, b_id, &helpers);

    let survivors: Vec<SimId> = party.into_iter().filter(|&id| world.sim(id).alive && world.tribes[a].members.contains(&id)).collect();
    let victor = if survivors.contains(&captain) {
        Some(captain)
    } else {
        survivors.iter().copied().max_by(|&x, &y| warbands::prowess(world, x).total_cmp(&warbands::prowess(world, y)).then(y.cmp(&x)))
    };

    if won && let Some(victor) = victor {
        match parcel {
            None if !world.tribes[b].cells.is_empty() => {
                crate::ravages::resolved(world, war, true);
                let target_camp = intertribal::main_camp(world, b).unwrap_or(world.tribes[b].cells[0]);
                let c = found_realm(world, a, &survivors, &[], Some(target_camp), victor);
                let c_id = world.tribes[c].id;
                intertribal::record_loss(world, c, b);
                tribute::inherit(world, b_id, c_id);
                intertribal::absorb(world, c, b, victor, &survivors, &customs);
                world.tribes[c].territory = world.land.capacity_of(&world.tribes[c].cells);
                world.stats.adventurers.conquered += 1;
                world.stats.conquests += 1;
                let text = format!("{} led a band of {host_len} unmarried men out of the {}, beat the {} in battle and took their seat as the {}{broke}", person(victor), people(a_id), people(b_id), people(c_id));
                world.chronicle_battle(mark, ChronicleKind::War, 3, c_id, text, None);
                return;
            }
            Some(cell) if world.land.owner[cell] == b_id && world.tribes[b].cells.len() >= 2 => {
                crate::ravages::resolved(world, war, true);
                world.tribes[b].cells.retain(|&c| c != cell);
                let c = found_realm(world, a, &survivors, &[cell], Some(cell), victor);
                let c_id = world.tribes[c].id;
                intertribal::record_loss(world, c, b);
                ancestors::taken(world, c, b, cell);
                belief::taken(world, c, b, cell);
                if world.cfg.household_stores && !world.tribes[b].members.iter().any(|&m| world.sim(m).alive && world.sim(m).camp == cell) {
                    granary::hand_over(world, b, c, |gc| gc == cell);
                    if let Some(g) = world.tribes[c].granaries.get_mut(&cell) {
                        g.keeper = victor;
                    }
                }
                world.shift_relation(c_id, b_id, PARCEL_HOSTILITY);
                if world.cfg.bondage {
                    bondage::field_captives(world, c, b, &defenders, victor, &survivors, true);
                }
                world.stats.adventurers.parcel_won += 1;
                let text = format!("{} led a band of {host_len} unmarried men out of the {}, seized land from the {} and founded the {}{broke}", person(victor), people(a_id), people(b_id), people(c_id));
                world.chronicle_battle(mark, ChronicleKind::War, 2, c_id, text, None);
                return;
            }
            _ => {}
        }
    }

    crate::ravages::resolved(world, war, false);
    world.stats.adventurers.failed += 1;
    if parcel.is_none() {
        world.stats.conquests_failed += 1;
    }
    world.shift_relation(a_id, b_id, FAIL_HOSTILITY);
    if won && victor.is_none() {
        let text = format!("{} led a band of {host_len} unmarried men out of the {} against the {}; they carried the field, but none lived to claim it{broke}", person(captain), people(a_id), people(b_id));
        world.chronicle_battle(mark, ChronicleKind::War, 2, a_id, text, None);
        return;
    }
    if world.cfg.outcasts && !survivors.is_empty() && world.adventurers_rng.gen_bool(SCATTER_CHANCE) {
        let leader = victor.unwrap_or(survivors[0]);
        let sb = outcasts::new_band(world, a);
        let sb_id = world.tribes[sb].id;
        if let Some(o) = world.tribes[sb].outcast.as_mut() {
            o.judge = None;
        }
        leave_grain_and_fields(world, a, &survivors);
        intertribal::move_household(world, a, sb, &survivors, leader);
        for &m in &survivors {
            world.sim_mut(m).tribe = sb_id;
        }
        if world.cfg.camps
            && let Some(at) = battlefield.and_then(|c| safe_scatter_cell(world, b, c))
        {
            granary::follow(world, sb, &survivors, at);
            for &m in &survivors {
                world.sim_mut(m).camp = at;
            }
        }
        world.shift_relation(sb_id, b_id, -0.5);
        world.stats.adventurers.scattered += 1;
        let text = format!("{} led an adventurer band of the {} against the {}, was beaten, and the survivors scattered into the wild{broke}", person(captain), people(a_id), people(b_id));
        world.chronicle_battle(mark, ChronicleKind::War, 2, a_id, text, None);
    } else {
        let text = format!("{} led an adventurer band of the {} against the {} and was beaten back{broke}", person(captain), people(a_id), people(b_id));
        world.chronicle_battle(mark, ChronicleKind::War, 2, a_id, text, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bondage::{Bond, Kind};
    use crate::land::NO_OWNER;
    use crate::sim::Sex;
    use crate::world::{Config, Ending};
    use rand::SeedableRng;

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
        for t in w.tribes.iter().chain(std::iter::once(&*w.tribe)) {
            food += t.granaries.values().map(|g| f64::from(g.food)).sum::<f64>();
        }
        for a in w.abandoned_granaries.values() {
            food += f64::from(a.food);
        }
        (food, coin)
    }

    fn setup_two(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config {
            grid: 8,
            capacity: 200.0,
            founding_tribes: 2,
            starting_population: 20,
            adventurers: true,
            warbands: true,
            camps: true,
            household_stores: true,
            outcasts: true,
            ..Config::flat()
        };
        let mut w = World::new(cfg, seed);
        w.adventurers_rng = SeedableRng::seed_from_u64(seed);
        w.rng = SeedableRng::seed_from_u64(seed);
        w.land.owner.fill(NO_OWNER);
        let (a_id, b_id) = (w.tribes[0].id, w.tribes[1].id);
        w.tribes[0].cells = vec![0, 1];
        w.tribes[1].cells = vec![2, 3];
        for c in [0, 1] {
            w.land.owner[c] = a_id;
        }
        for c in [2, 3] {
            w.land.owner[c] = b_id;
        }
        let a_m = w.tribes[0].members.clone();
        let b_m = w.tribes[1].members.clone();
        for (i, &id) in a_m.iter().enumerate() {
            let s = w.sim_mut(id);
            s.age = ages::ADULT + 60;
            s.sex = if i < 16 { Sex::Male } else { Sex::Female };
            s.partner = None;
            s.wives.clear();
            s.children.clear();
            s.camp = 0;
            s.store = 5.0;
            s.coin = 2.0;
            s.traits.set(Trait::Ambition, 80.0);
            s.traits.set(Trait::Strength, 85.0);
        }
        for (i, &id) in b_m.iter().enumerate() {
            let s = w.sim_mut(id);
            s.age = ages::ADULT + 60;
            s.sex = if i < 10 { Sex::Male } else { Sex::Female };
            s.partner = None;
            s.wives.clear();
            s.children.clear();
            s.camp = 2;
            s.store = 6.0;
            s.coin = 3.0;
            s.traits.set(Trait::Strength, 10.0);
            s.traits.set(Trait::Dexterity, 10.0);
            s.traits.set(Trait::Constitution, 10.0);
        }
        w.tribes[0].chief = Some(a_m[0]);
        w.tribes[1].chief = Some(b_m[0]);
        (w, a_m, b_m)
    }

    #[test]
    fn whoever_is_played_does_not_set_out_with_the_bachelors() {
        let (mut w, a, _) = setup_two(1);
        assert!(is_bachelor(&w, a[1]));
        crate::living::act(&mut w, crate::god::Act::Live(Some(a[1]))).unwrap();
        assert!(!is_bachelor(&w, a[1]));
    }

    #[test]
    fn marriage_squeeze_rises_with_polygyny_and_concubines() {
        let (mut w, a, _) = setup_two(1);
        // 10 men, 10 women, 7 married couples -> 3 single men and 3 single women (well below 1.0).
        for (i, &id) in a.iter().enumerate() {
            w.sim_mut(id).sex = if i < 10 { Sex::Male } else { Sex::Female };
        }
        for k in 0..7 {
            crate::marriage::marry(&mut w, a[k], a[10 + k]);
        }
        let low = marriage_squeeze(&w, 0);
        // Move two wives onto a[0] and add a concubine so squeeze rises cleanly without clamping.
        crate::marriage::unpair(&mut w, a[1], a[11]);
        crate::marriage::marry(&mut w, a[0], a[11]);
        crate::marriage::unpair(&mut w, a[2], a[12]);
        crate::marriage::marry(&mut w, a[0], a[12]);
        let poly = marriage_squeeze(&w, 0);
        assert!(poly > low && poly < 1.0, "{low} -> {poly}");
        w.sim_mut(a[17]).concubine_of = Some(a[0]);
        w.sim_mut(a[17]).bond = Some(Bond { holder: a[0], kind: Kind::Slave, since: 0, owed: 0.0 });
        let with_concubine = marriage_squeeze(&w, 0);
        assert!(with_concubine > poly, "{poly} -> {with_concubine}");
    }

    #[test]
    fn month_launches_bachelor_expedition_end_to_end() {
        let mut launched = false;
        for seed in 0..80 {
            let (mut w, a, b) = setup_two(seed);
            w.tribes[0].customs[culture::FEROCITY] = 1.0;
            for &id in &a {
                w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
            }
            for &id in &b {
                w.sim_mut(id).traits.set(Trait::Ambition, 30.0);
            }
            month(&mut w);
            if w.stats.adventurers.expeditions == 1 {
                launched = true;
                assert!(w.adventurers.last.contains_key(&w.tribes[0].id));
                break;
            }
        }
        assert!(launched, "squeezed tribe with ambitious bachelors should launch an expedition");
    }

    #[test]
    fn royal_wives_only_boosts_sitting_kings_in_polygynous_realms_when_on() {
        let (mut w, a, _) = setup_two(2);
        w.cfg.statecraft = true;
        w.tribes[0].customs[culture::POLYGYNY] = 0.6;
        w.tribes[0].state.regime = statecraft::Regime::Chiefs;
        assert_eq!(royal_wives(&w, a[0]), 0, "chiefs do not get extra royal wives");
        w.tribes[0].state.regime = statecraft::Regime::Kingship;
        assert_eq!(royal_wives(&w, a[0]), ROYAL_EXTRA_WIVES);
        assert_eq!(royal_wives(&w, a[1]), 0, "only the sitting king");
        w.tribes[0].customs[culture::POLYGYNY] = 0.1;
        assert_eq!(royal_wives(&w, a[0]), 0, "monogamous kingdoms do not");
        w.tribes[0].customs[culture::POLYGYNY] = 0.6;
        w.cfg.adventurers = false;
        assert_eq!(royal_wives(&w, a[0]), 0, "switched off");
    }

    #[test]
    fn bachelor_warband_settles_open_land_and_conserves_wealth() {
        let (mut w, a, _) = setup_two(3);
        let party = a[1..8].to_vec();
        for &id in &party {
            w.sim_mut(id).grain = 15.0;
        }
        let before = wealth(&w);
        launch(&mut w, 0, a[1], party, Aim::Settle(vec![8, 9]));
        assert_eq!(w.stats.adventurers.settled, 1);
        assert_eq!(w.tribes.len(), 3);
        let new_id = w.tribes[2].id;
        assert_eq!(w.tribes[2].chief, Some(a[1]));
        assert_eq!(w.land.owner[8], new_id);
        assert_eq!(w.land.owner[9], new_id);
        assert!(w.lineage.iter().any(|b| b.id == new_id && b.parent == Some(w.tribes[0].id)));
        let after = wealth(&w);
        assert!((after.0 - before.0).abs() < 1e-3 && (after.1 - before.1).abs() < 1e-3, "{before:?} -> {after:?}");
    }

    #[test]
    fn bachelor_warband_conquers_weak_neighbor_seat_and_conserves_wealth() {
        let mut conquered = false;
        for seed in 0..20 {
            let (mut w, a, b) = setup_two(seed);
            for k in [culture::SPARE_MEN, culture::SPARE_WOMEN, culture::SPARE_CHILDREN] {
                w.tribes[0].customs[k] = 1.0;
            }
            // Keep defenders' food in the camp granary so battle deaths of heirless bachelors
            // don't vanish via `household::inherit` under `Config::flat()`.
            for &id in &b {
                w.sim_mut(id).store = 0.0;
            }
            w.tribes[1].granaries.insert(2, granary::Granary { keeper: b[0], food: 25.0, by_need: true });
            let before = wealth(&w);
            let b_id = w.tribes[1].id;
            launch(&mut w, 0, a[1], a[1..10].to_vec(), Aim::Conquest(1));
            if w.stats.adventurers.conquered == 1 {
                let c_id = w.tribes[2].id;
                assert_eq!(w.stats.conquests, 1);
                assert!(w.lineage.iter().any(|br| br.id == b_id && br.ended.is_some_and(|(_, e)| matches!(e, Ending::Conquered(by) if by == c_id))));
                assert!(w.tribes[2].cells.contains(&2) && w.tribes[2].cells.contains(&3));
                assert_eq!(w.land.owner[2], c_id);
                assert_eq!(w.tribes[2].granaries[&2].food, 25.0);
                let after = wealth(&w);
                assert!((after.0 - before.0).abs() < 1e-2 && (after.1 - before.1).abs() < 1e-2, "{before:?} -> {after:?}");
                conquered = true;
                break;
            }
        }
        assert!(conquered, "strong bachelor host should conquer weak neighbor");
    }

    #[test]
    fn bachelor_warband_seizes_border_parcel_from_neighbor() {
        let mut seized = false;
        for seed in 0..20 {
            let (mut w, a, _) = setup_two(seed);
            let b_id = w.tribes[1].id;
            let before = wealth(&w);
            launch(&mut w, 0, a[1], a[1..10].to_vec(), Aim::Parcel(1, 2));
            if w.stats.adventurers.parcel_won == 1 {
                let c_id = w.tribes[2].id;
                assert_eq!(w.land.owner[2], c_id);
                assert_eq!(w.land.owner[3], b_id);
                assert!(w.tribes[1].cells == vec![3]);
                assert!(w.relation(c_id, b_id) < 0.0);
                let after = wealth(&w);
                assert!((after.0 - before.0).abs() < 1e-2 && (after.1 - before.1).abs() < 1e-2, "{before:?} -> {after:?}");
                seized = true;
                break;
            }
        }
        assert!(seized, "strong bachelor host should seize border parcel");
    }

    #[test]
    fn beaten_adventurers_can_scatter_into_outcasts() {
        let mut scattered = false;
        for seed in 0..40 {
            let (mut w, a, b) = setup_two(seed);
            for &id in &a[1..8] {
                w.sim_mut(id).traits.set(Trait::Strength, 5.0);
                w.sim_mut(id).grain = 15.0;
            }
            for &id in &b {
                w.sim_mut(id).traits.set(Trait::Strength, 95.0);
                w.sim_mut(id).traits.set(Trait::Dexterity, 95.0);
                w.sim_mut(id).traits.set(Trait::Constitution, 95.0);
            }
            let before = wealth(&w);
            fight(&mut w, 0, 1, a[1], a[1..8].to_vec(), Some(2));
            if w.stats.adventurers.scattered == 1 {
                let band = w.tribes.iter().find(|t| t.outcast.is_some()).expect("outcast band");
                assert_eq!(band.outcast.unwrap().judge, None);
                assert!(band.members.iter().all(|&m| w.sim(m).camp != 2), "must not scatter into enemy camp");
                let after = wealth(&w);
                assert!((after.0 - before.0).abs() < 1e-2 && (after.1 - before.1).abs() < 1e-2, "{before:?} -> {after:?}");
                scattered = true;
                break;
            }
        }
        assert!(scattered, "beaten adventurers should scatter into outcasts");
    }

    #[test]
    fn choose_aim_skips_tributary_overlord_and_treaty_partner() {
        let (mut w, a, _) = setup_two(9);
        let (a_id, b_id) = (w.tribes[0].id, w.tribes[1].id);
        let party = a[1..10].to_vec();
        assert!(matches!(choose_aim(&w, 0, a[1], &party, 0.8, 80.0), Some(Aim::Conquest(1) | Aim::Parcel(1, _))));

        w.tribes[1].pays_to = Some(tribute::Bond { to: a_id, since: 0, paid: 0.0 });
        assert!(!matches!(choose_aim(&w, 0, a[1], &party, 0.8, 80.0), Some(Aim::Conquest(1) | Aim::Parcel(1, _))));
        w.tribes[1].pays_to = None;

        w.tribes[0].pays_to = Some(tribute::Bond { to: b_id, since: 0, paid: 0.0 });
        assert!(!matches!(choose_aim(&w, 0, a[1], &party, 0.8, 80.0), Some(Aim::Conquest(1) | Aim::Parcel(1, _))));
        w.tribes[0].pays_to = None;

        w.treaties.push(crate::letters::Treaty { between: [a_id, b_id], since: 0, sworn_by: [a[0], a[0]], outlived: false });
        assert!(!matches!(choose_aim(&w, 0, a[1], &party, 0.8, 80.0), Some(Aim::Conquest(1) | Aim::Parcel(1, _))));
    }

    #[test]
    fn royal_wives_works_through_mating_stage_and_stops_when_off() {
        let run = |on: bool| {
            let (mut w, a, _) = setup_two(11);
            w.cfg.adventurers = on;
            w.cfg.statecraft = true;
            w.tribes[0].customs[culture::POLYGYNY] = 1.0;
            w.tribes[0].state.regime = statecraft::Regime::Kingship;
            let king = a[0];
            // King starts with 4 wives (the ordinary ceiling at full standing).
            for (i, &id) in a[1..=6].iter().enumerate() {
                let s = w.sim_mut(id);
                s.sex = Sex::Female;
                s.partner = None;
                s.traits.set(Trait::Attractiveness, 90.0);
                s.traits.set(Trait::Libido, 100.0);
                if i < 4 {
                    crate::marriage::marry(&mut w, king, id);
                }
            }
            for &id in &a[7..] {
                w.sim_mut(id).sex = Sex::Male;
                w.sim_mut(id).traits.set(Trait::Libido, 0.0);
                w.sim_mut(id).traits.set(Trait::Attractiveness, 100.0);
            }
            let s = w.sim_mut(king);
            s.traits.set(Trait::Libido, 100.0);
            s.traits.set(Trait::Ambition, 100.0);
            s.traits.set(Trait::Attractiveness, 90.0);
            s.starvation = 0.0;
            w.activate(0);
            w.tribe.standing.insert(king, 1.0);
            for _ in 0..100 {
                crate::life::mating_stage(&mut w);
            }
            w.activate(0);
            crate::marriage::wife_count(w.sim(king))
        };
        assert!(run(true) > 4, "polygynous king takes extra wives when adventurers is on");
        assert_eq!(run(false), 4, "stopped at ordinary ceiling when off");
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _, _) = setup_two(1);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }

    #[test]
    fn no_adventurers_draws_zero_from_adventurers_rng() {
        let cfg = Config {
            years: 3,
            grid: 6,
            capacity: 75.0,
            founding_tribes: 2,
            starting_population: 20,
            adventurers: false,
            offmap: true,
            statecraft: true,
            warbands: true,
            terrain: true,
            camps: true,
            ..Config::flat()
        };
        let mut w = World::new(cfg, 7);
        let start = w.adventurers_rng.clone();
        w.run();
        assert!(w.adventurers_rng == start);
        assert_eq!(w.stats.adventurers, Tally::default());
    }
}
