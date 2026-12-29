//! Stone walls and sieges.
//!
//! A town whose palisade is up and that has a mason can have **a wall of stone** round it.
//! It takes everybody years, and cracks where no mason sees to it. No raid gets
//! over it, and whoever comes to conquer the people behind it has to sit down in front of it.
//!
//! **A siege** is laid by a chief who marches on a people for its land, or on a rich town for
//! what is in it. The host camps round the walls. Nobody in there gets to the fields: they
//! live on what is in their stores, and by the sea on what boats bring, unless the others have
//! galleys to stop them. Outside they eat what they carry, and fever goes round on both sides.
//! Each month one of these may come of it:
//!
//! - those in the town, with whoever comes to help them, sally out against the camp;
//! - they put together **a ransom**, and the host takes it and goes;
//! - somebody with a grudge **opens a gate** at night;
//! - the host **storms** the walls, sooner with rams and towers (see `arms`);
//! - those inside are starved and **open their gates**, which goes easier on them than a storm;
//! - or the host has had enough and goes home.
//!
//! A town that is stormed is **sacked**: it is robbed twice over, houses burn, and the wall is
//! broken down. While it lasts, neither people starts another war and nobody comes to the town to trade.
//!
//! With `--no-sieges` no wall is of stone and every war is over in a day. Rolls are on
//! `World::sieges_rng`, and those of battles where they always were.

use crate::arms;
use crate::camp::{self, NO_CAMP};
use crate::civic;
use crate::crime;
use crate::food;
use crate::genes::Trait;
use crate::intertribal::{self, Storm};
use crate::letters;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::ships::{self, Hull};
use crate::sim::{DeathCause, SimId};
use crate::specialists;
use crate::tech::{self, Tech};
use crate::tribute;
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// What a wall of stone adds to the strongest of a town, next to a palisade (see `camp::fort`).
pub(crate) const STONE: f32 = 1.5;
/// Months of work it takes, the share of their free time people give to it, and what cracks each month
/// with no mason to see to it.
const WORK: f32 = 60.0;
const SHARE: f32 = 0.25;
const CRACKS: f32 = 0.003;

/// How strong a wall has to be to stop a host, and how many have to be behind it.
const HOLDS: f32 = 1.2;
const INSIDE: usize = 10;
/// Fewest who can shut a town in, and how they have to compare to those in it who would fight
/// in the open.
const HOST: usize = 10;
const MASTERY: f32 = 1.1;
/// What a wall is worth against those who have time, to whoever thinks of conquest.
const PATIENCE: f32 = 0.65;

/// Monthly chance that a chief goes after a rich town, if everything speaks for it, and what
/// there has to be in it for each of its people and for each of the host, in months of food.
const TEMPTED: f64 = 0.03;
const RICH: f32 = 0.6;
const WORTH: f32 = 1.5;
const FRIENDS: f32 = 0.1;

/// Share of a month's food that those inside can't get at, and what is left of that where
/// boats come in. What a month out there costs one of the host, in food.
const CUT_OFF: f32 = 0.55;
const BY_SEA: f32 = 0.4;
const KEEP: f32 = 0.15;
/// Monthly chance of dying of camp fever, outside and inside.
const FEVER: f64 = 0.004;
const CLOSE_AIR: f64 = 0.002;

/// Monthly chances: that they sally if they are the stronger, offer a ransom, that someone
/// with a grudge opens a gate, that the host storms with everything to hope for and without
/// engines, how much sooner with them, and that a starved town gives in.
const SALLY: f64 = 0.3;
const OFFER: f64 = 0.12;
const TRAITOR: f64 = 0.02;
const STORM: f64 = 0.05;
const WITH_ENGINES: f64 = 4.0;
const YIELD: f64 = 0.4;
/// Hunger inside, as a share of what kills, from which they think of giving in.
const STARVED: f32 = 0.2;
/// Share of what a town has that it gives to be rid of them, what each of the host has to
/// get out of it, and the chance that someone who came for the land takes it.
const RANSOM: f32 = 0.25;
const EACH: f32 = 0.8;
const BOUGHT_OFF: f64 = 0.35;
/// Months a host stays in any case, and the monthly chance that it leaves after that.
const LONG: u32 = 9;
const HOMESICK: f64 = 0.25;
/// Hunger in the host, as a share of what kills, from which it goes home, and the
/// share of it that has to be left.
const EMPTY_BAGS: f32 = 0.3;
const TOO_FEW: f32 = 0.5;
/// What is left of a wall that was stormed, and of one that was opened.
const BREACHED: f32 = 0.3;
const SLIGHTED: f32 = 0.7;

/// What a host is after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// The people and all its land.
    Land,
    /// What is in the town.
    Spoils,
}

/// A town that is shut in.
#[derive(Clone, Debug, PartialEq)]
pub struct Siege {
    /// Tribe ids, and the parcel of the town.
    pub by: u32,
    pub on: u32,
    pub cell: usize,
    pub leader: SimId,
    pub party: Vec<SimId>,
    /// How many they were to begin with.
    pub strong: usize,
    pub since: u32,
    pub aim: Aim,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Walls of stone finished, and the work in them.
    pub walls: u32,
    pub work: f64,
    /// Sieges laid, those for the spoils, and the months all of them went on.
    pub laid: u32,
    pub for_spoils: u32,
    pub months: u32,
    /// How they ended: stormed, betrayed, starved out, bought off, broken by those inside, given up.
    pub stormed: u32,
    pub betrayed: u32,
    pub starved: u32,
    pub ransomed: u32,
    pub broken: u32,
    pub given_up: u32,
    /// Storms and sallies that were beaten back.
    pub held: u32,
    pub sallies_lost: u32,
    /// What was paid in ransom, eaten out of the stores inside, and who died of fever on both sides.
    pub ransom: f64,
    pub eaten: f64,
    pub fever: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.sieges && world.cfg.war_prep && world.cfg.camps
}

// ---- The wall ----

/// What stone adds to the wall at a camp, if there are the people to man it.
pub(crate) fn stone(world: &World, cell: usize) -> f32 {
    let built = world.land.wall[cell];
    if built > 0.0 && urban::tier(world, cell) == Tier::Town { STONE * built } else { 0.0 }
}

/// Someone in a town of the active tribe gives part of their free time to its wall, once
/// it has a palisade and a mason to say how. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if !on(world) || free <= 0.0 || world.tribe.outcast.is_some() {
        return 0.0;
    }
    let s = world.sim(id);
    let cell = s.camp;
    if cell == NO_CAMP || s.role.is_some() || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE || world.land.wall[cell] >= 1.0 {
        return 0.0;
    }
    if urban::tier(world, cell) != Tier::Town || world.land.fort[cell] < 1.0 || !tech::tribe_masters(world, Tech::Masonry) {
        return 0.0;
    }
    let (has, whole) = (world.land.wall[cell], WORK / tech::mason_pace(world, id));
    let left = (1.0 - has) * whole;
    let time = (SHARE * free).min((TRAIN_RESERVE - world.sim(id).starvation) / TRAIN_FOOD).min(left);
    world.land.wall[cell] = if time >= left { 1.0 } else { has + time / whole };
    civic::pay(world, id, TRAIN_FOOD * time);
    world.stats.sieges.work += time as f64;
    if world.land.wall[cell] >= 1.0 {
        world.stats.sieges.walls += 1;
        let first = world.stats.sieges.walls == 1;
        let tail = if first { ", the first anywhere" } else { "" };
        let id = world.tribe.id;
        world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, id, format!("The {} finished a wall of stone round their town{tail}", people(id)));
    }
    time
}

/// Whether the active tribe's town on a parcel has a palisade, a mason and no whole wall of stone yet.
pub(crate) fn wants_wall(world: &World, cell: usize) -> bool {
    on(world) && world.land.wall[cell] < 1.0 && urban::tier(world, cell) == Tier::Town && world.land.fort[cell] >= 1.0 && tech::tribe_masters(world, Tech::Masonry)
}

/// Months of work the wall of stone on a parcel still wants.
pub(crate) fn wall_left(world: &World, cell: usize) -> f32 {
    (1.0 - world.land.wall[cell]).max(0.0) * WORK
}

/// So much of a month's work by someone called up by the ruler goes into the wall of the active
/// tribe's town on a parcel (see `corvee`). Returns whether that made it whole, or nothing if
/// there was nothing to do.
pub(crate) fn labour(world: &mut World, cell: usize, by: SimId, time: f32) -> Option<bool> {
    if !wants_wall(world, cell) {
        return None;
    }
    let (has, whole) = (world.land.wall[cell], WORK / tech::mason_pace(world, by));
    world.land.wall[cell] = (has + time / whole).min(1.0);
    world.stats.sieges.work += time as f64;
    if world.land.wall[cell] >= 1.0 {
        world.stats.sieges.walls += 1;
        let first = world.stats.sieges.walls == 1;
        let tail = if first { ", the first anywhere" } else { "" };
        let id = world.tribe.id;
        world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, id, format!("The {} finished a wall of stone round their town, built by men their ruler called from the fields{tail}", people(id)));
        return Some(true);
    }
    Some(false)
}

/// Stone that no mason sees to cracks. Every tribe has had its month.
fn weather(world: &mut World) {
    if world.land.wall.iter().all(|&w| w <= 0.0) {
        return;
    }
    let masons: Vec<u32> = world.tribes.iter().filter(|t| tech::any_masters(world, &t.members, Tech::Masonry)).map(|t| t.id).collect();
    let land = &mut world.land;
    for c in 0..land.len() {
        if land.wall[c] > 0.0 && !masons.contains(&land.owner[c]) {
            land.wall[c] = (land.wall[c] - CRACKS).max(0.0);
        }
    }
}

// ---- Laying a siege ----

/// Whether a people is at a siege, on one side or the other.
pub(crate) fn busy(world: &World, tribe: u32) -> bool {
    world.sieges.iter().any(|s| s.by == tribe || s.on == tribe)
}

/// Whether nobody gets into a camp to trade.
pub(crate) fn shut(world: &World, cell: usize) -> bool {
    world.sieges.iter().any(|s| s.cell == cell)
}

fn inside(world: &World, t: usize, cell: usize) -> Vec<SimId> {
    world.tribes[t].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_born() && world.sim(id).camp == cell).collect()
}

/// The town of tribe `t` that an enemy has to sit down in front of, if its people have one.
fn stronghold(world: &World, t: usize) -> Option<usize> {
    if !on(world) || world.tribes[t].outcast.is_some() {
        return None;
    }
    intertribal::main_camp(world, t).filter(|&c| camp::fort(world, c) >= HOLDS && inside(world, t, c).len() >= INSIDE)
}

/// What the walls of tribe `b` are worth to those who can wait, when they think of conquest.
pub(crate) fn patience(world: &World, b: usize) -> f32 {
    if stronghold(world, b).is_some() { PATIENCE } else { 1.0 }
}

/// Tribe `a` marches on tribe `b` for all its land. Where there are walls it sits down before
/// them, and there is no battle yet. Returns whether that is so.
pub(crate) fn sits_down(world: &mut World, a: usize, b: usize, leader: SimId, party: &[SimId]) -> bool {
    let Some(cell) = stronghold(world, b) else { return false };
    if party.len() < HOST || busy(world, world.tribes[a].id) || busy(world, world.tribes[b].id) {
        return false;
    }
    lay(world, a, b, cell, leader, party, Aim::Land);
    true
}

fn lay(world: &mut World, a: usize, b: usize, cell: usize, leader: SimId, party: &[SimId], aim: Aim) {
    let (by, on) = (world.tribes[a].id, world.tribes[b].id);
    world.stats.sieges.laid += 1;
    world.stats.sieges.for_spoils += (aim == Aim::Spoils) as u32;
    let sworn = letters::breach(world, a, b);
    world.shift_relation(by, on, -0.3);
    let what = match aim {
        Aim::Land => "",
        Aim::Spoils => " for what there was in it",
    };
    let first = if world.stats.sieges.laid == 1 { ", the first siege there ever was" } else { "" };
    let text = format!("{} and {} others of the {} laid siege to the town of the {}{what}{first}{sworn}", person(leader), party.len().saturating_sub(1), people(by), people(on));
    world.chronicle(ChronicleKind::War, 2, by, text);
    if crate::ravages::on(world) {
        crate::ravages::begin(world, a, b, leader, true);
        crate::ravages::provision(world, (a, b), leader, party, Some(cell), 0.10, false);
        crate::ravages::march_contact(world, (a, b), party, &[], Some(cell));
    }
    world.sieges.push(Siege { by, on, cell, leader, party: party.to_vec(), strong: party.len(), since: world.month, aim });
}

/// Months of food that someone has where others could get at it.
fn worth(world: &World, inside: &[SimId]) -> f32 {
    inside.iter().map(|&id| crime::wealth(world, id)).sum()
}

/// Whether a people the size of tribe `a` that comes for all the land of `b` would sit down before its walls, and knows
/// to reckon with that. Then it has to fear only those who come out against its camp.
pub(crate) fn would_sit(world: &World, a: usize, b: usize) -> bool {
    world.cfg.siege_sense && world.tribes[a].members.len() >= 2 * HOST && stronghold(world, b).is_some()
}

/// What a people can put in the field, with no walls to help it.
pub(crate) fn open(world: &World, t: usize) -> f32 {
    intertribal::band(world, t, intertribal::defence(world, t))
}

fn power(world: &World, party: &[SimId]) -> f32 {
    party.iter().map(|&id| world.sim(id).combat_power(world)).sum()
}

/// A chief who likes the look of a rich town next door may go and get it.
fn tempted(world: &mut World) {
    for a in 0..world.tribes.len() {
        let t = &world.tribes[a];
        let id = t.id;
        let fit = |c: &SimId| world.sim(*c).alive && specialists::goes_to_war(world.sim(*c)) && world.sim(*c).camp != NO_CAMP;
        let Some(leader) = t.chief.filter(|c| t.outcast.is_none() && t.members.len() >= 2 * HOST && fit(c)) else { continue };
        let drive = ((world.sim(leader).t(Trait::Ambition) - 40.0) / 60.0).clamp(0.0, 1.0) as f64;
        if drive <= 0.0 || busy(world, id) {
            continue;
        }
        let mut best: Option<(usize, usize, f64)> = None;
        for b in intertribal::neighbours_of(world, a) {
            let them = world.tribes[b].id;
            let relation = world.relation(id, them);
            if relation > FRIENDS || busy(world, them) {
                continue;
            }
            let Some(cell) = stronghold(world, b) else { continue };
            let peace = tribute::peace(world, id, them) * letters::peace(world, id, them);
            let there = inside(world, b, cell);
            let each = worth(world, &there) / there.len() as f32;
            let odds = open(world, a) / (MASTERY * (open(world, b) + tribute::help(world, id, b))).max(1.0);
            if peace <= 0.0 || each < RICH || odds < 1.0 {
                continue;
            }
            let pull = TEMPTED * drive * peace * (each / 2.0).min(1.5) as f64 * (0.4 + (-relation).max(0.0)) as f64 * (odds - 0.5).min(1.5) as f64;
            if best.is_none_or(|x| pull > x.2) {
                best = Some((b, cell, pull));
            }
        }
        let Some((b, cell, pull)) = best else { continue };
        let pull = if crate::ravages::on(world) {
            pull * crate::ravages::war_weariness(world, id, starved(world, &t.members), 0.0)
        } else {
            pull
        };
        if !world.sieges_rng.gen_bool(pull.clamp(0.0, 1.0)) {
            continue;
        }
        let mut party = intertribal::host(world, a, leader);
        let there = inside(world, b, cell);
        if party.len() < HOST || worth(world, &there) < WORTH * party.len() as f32 {
            continue;
        }
        crate::living::fall_out(world, a, &mut party);
        lay(world, a, b, cell, leader, &party, Aim::Spoils);
    }
}

// ---- How it goes ----

/// A month of every siege, and new ones for the spoils. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    weather(world);
    for siege in std::mem::take(&mut world.sieges) {
        let war = if crate::ravages::on(world) { crate::ravages::siege_war(world, &siege) } else { None };
        if let Some(siege) = go_on(world, siege, war) {
            world.sieges.push(siege);
        } else if let Some(war) = war {
            crate::ravages::end_siege(world, war);
        }
    }
    tempted(world);
}

/// What those inside live on for a month, and those outside.
fn hunger(world: &mut World, there: &[SimId], b: usize, cell: usize, galleys: bool, party: &[SimId]) {
    let supplied = world.cfg.terrain && world.land.is_coastal(cell) && tech::has_boats(world, b) && !galleys;
    let cut = CUT_OFF * if supplied { BY_SEA } else { 1.0 };
    let chief = world.tribes[b].chief.filter(|c| there.contains(c));
    let mut eaten = 0.0;
    for &id in there {
        let mut short = cut * food::need(world, id);
        let hearth = if crate::ravages::on(world) { crate::household::owner(world, id) } else { id };
        for from in [Some(hearth), chief].into_iter().flatten() {
            let s = world.sim_mut(from);
            for hoard in [&mut s.store, &mut s.grain] {
                let part = hoard.max(0.0).min(short);
                *hoard -= part;
                short -= part;
                eaten += part as f64;
            }
        }
        world.sim_mut(id).starvation += short;
    }
    world.stats.sieges.eaten += eaten;
    if crate::ravages::on(world) {
        return;
    }
    for &id in party {
        world.sim_mut(id).starvation += KEEP;
    }
    for (who, risk) in [(party, FEVER), (there, CLOSE_AIR)] {
        for &id in who {
            if world.sieges_rng.gen_bool(risk) {
                world.stats.sieges.fever += 1;
                world.kill(id, DeathCause::Sickness);
            }
        }
    }
}

/// How close people are to starving, 0 to 1.
fn starved(world: &World, who: &[SimId]) -> f32 {
    let living: Vec<_> = who.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).collect();
    living.iter().map(|s| (s.starvation / s.starvation_limit()).clamp(0.0, 1.0)).sum::<f32>() / living.len().max(1) as f32
}

fn over(world: &mut World, s: &Siege, rank: u8, tribe: u32, text: String) -> Option<Siege> {
    let months = world.month - s.since;
    let after = match months {
        0 | 1 => " after a month".to_string(),
        n => format!(" after {n} months"),
    };
    world.chronicle(ChronicleKind::War, rank, tribe, text + &after);
    None
}

fn go_on(world: &mut World, mut s: Siege, war: Option<u32>) -> Option<Siege> {
    let (Some(a), Some(b)) = (world.tribe_index(s.by), world.tribe_index(s.on)) else {
        world.stats.sieges.given_up += 1;
        return None;
    };
    world.stats.sieges.months += 1;
    let there = inside(world, b, s.cell);
    let ours: std::collections::BTreeSet<SimId> = world.tribes[a].members.iter().copied().collect();
    s.party.retain(|&id| ours.contains(&id) && world.sim(id).alive && !world.sim(id).is_bound(world.month));
    let (host, town) = (people(s.by), people(s.on));
    if !s.party.contains(&s.leader) {
        world.stats.sieges.given_up += 1;
        return over(world, &s, 2, s.by, format!("With {} gone, the {host} went home from the walls of the {town}", person(s.leader)));
    }
    if there.len() < INSIDE / 2 {
        world.stats.sieges.given_up += 1;
        return None;
    }
    // Those lost trying to break the blockade have no share of the food.
    let mut there = there;
    let galleys = if crate::naval::on(world) {
        let shut = crate::naval::closes(world, a, b, s.cell);
        s.party.retain(|&id| world.sim(id).alive);
        there.retain(|&id| world.sim(id).alive);
        shut
    } else {
        ships::of(world, Some(world.tribes[a].id))[Hull::Galley as usize] > 0
    };
    hunger(world, &there, b, s.cell, galleys, &s.party);
    if let Some(war) = war {
        crate::ravages::besieged(world, war, a, b, &s, &there);
    }
    s.party.retain(|&id| world.sim(id).alive);
    let there: Vec<SimId> = there.into_iter().filter(|&id| world.sim(id).alive).collect();
    if !world.sim(s.leader).alive || there.is_empty() {
        world.stats.sieges.given_up += 1;
        let chief = world.sim(s.leader);
        let leader = person(s.leader);
        let empty = chief.alive && (war.is_some() || world.cfg.one_reach);
        let why = if empty {
            "With nobody left inside".to_string()
        } else if world.cfg.one_reach && chief.death == Some(DeathCause::Raid) {
            format!("{leader} fell in battle")
        } else if world.cfg.one_reach && chief.death == Some(DeathCause::Drowned) {
            format!("{leader} drowned")
        } else if let Some(war) = war {
            let sickness = match crate::ravages::fever_from(world, s.leader) {
                Some(origin) if origin == war => "of the camp fever",
                Some(_) => "of a fever from another siege",
                None => "of a sickness",
            };
            format!("{leader} died {sickness}")
        } else {
            format!("{leader} died of the camp fever")
        };
        let join = if empty { "," } else { ", and" };
        return over(world, &s, 2, s.by, format!("{why}{join} the {host} went home from the walls of the {town}"));
    }
    let (months, hungry) = (world.month - s.since, starved(world, &there));

    // Out against the camp.
    let (without, within) = (power(world, &s.party), open(world, b) + tribute::help(world, s.by, b));
    if within > without && world.sieges_rng.gen_bool((SALLY * (within / without.max(1.0) - 0.5).min(1.5) as f64).clamp(0.0, 1.0)) {
        if intertribal::sally(world, a, b, s.cell, &s.party, war) {
            if let Some(war) = war {
                crate::ravages::defeated(world, war, a);
            }
            world.stats.sieges.broken += 1;
            return None;
        }
        world.stats.sieges.sallies_lost += 1;
        s.party.retain(|&id| world.sim(id).alive);
        if !s.party.contains(&s.leader) {
            if let Some(war) = war {
                crate::ravages::defeated(world, war, a);
            }
            world.stats.sieges.given_up += 1;
            return over(world, &s, 2, s.by, format!("With {} gone, the {host} went home from the walls of the {town}", person(s.leader)));
        }
    }

    // Food and coin to go away.
    if months >= 1 && world.sieges_rng.gen_bool((OFFER * (1.0 + 3.0 * hungry as f64)).min(1.0)) {
        let sum = RANSOM * worth(world, &there);
        let (takes, each) = if crate::ravages::on(world) {
            let ready = crate::ravages::for_peace(world, s.leader, starved(world, &s.party).max(0.5 * hungry));
            let chance = (BOUGHT_OFF + 0.55 * ready as f64).min(1.0);
            (s.aim == Aim::Spoils || world.sieges_rng.gen_bool(chance), EACH * (1.0 - 0.50 * ready))
        } else {
            (s.aim == Aim::Spoils || world.sieges_rng.gen_bool(BOUGHT_OFF), EACH)
        };
        if takes && sum >= each * s.party.len() as f32 {
            let paid = ransom(world, &s, &there);
            world.stats.sieges.ransomed += 1;
            world.stats.sieges.ransom += paid as f64;
            let spoke = world.tribes[b].chief.map_or(format!("The {town}"), |c| format!("{} of the {town}", person(c)));
            return over(world, &s, 2, s.on, format!("{spoke} paid {} of the {host} {paid:.0} months of food and coin to lift the siege", person(s.leader)));
        }
    }

    // A gate that is open in the morning.
    let sore = |id: &SimId| world.sim(*id).is_adult() && Some(*id) != world.tribes[b].chief && (world.sim(*id).grievance > 0.3 || world.sim(*id).is_bound(world.month));
    let traitor = there.iter().copied().filter(sore).max_by(|&x, &y| world.sim(x).grievance.total_cmp(&world.sim(y).grievance).then(y.cmp(&x)));
    // Or one the besiegers had paid long before (see `spies`).
    let spy = crate::spies::inside_the_walls(world, s.by, &there).filter(|_| crate::spies::opens(world, hungry));
    let opened = spy.or_else(|| traitor.filter(|_| world.sieges_rng.gen_bool(TRAITOR * (1.0 + 2.0 * hungry as f64))));
    let engines = arms::walls_against(world, a, s.party.len());
    let odds = without / (intertribal::defence(world, b) * intertribal::walls_left(world, b, engines)).max(1.0);
    let chance = STORM * if engines < 1.0 { WITH_ENGINES } else { 1.0 } * (odds.clamp(0.0, 1.5) as f64).powi(2);
    if opened.is_some() || world.sieges_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        let storm = Storm { cell: s.cell, open: opened, war };
        if intertribal::storm(world, a, b, s.leader, s.party.clone(), storm, s.aim == Aim::Land) {
            *(if opened.is_some() { &mut world.stats.sieges.betrayed } else { &mut world.stats.sieges.stormed }) += 1;
            world.land.wall[s.cell] *= BREACHED;
            world.land.fort[s.cell] *= BREACHED;
            return None;
        }
        world.stats.sieges.held += 1;
        s.party.retain(|&id| world.sim(id).alive);
        if !s.party.contains(&s.leader) {
            if let Some(war) = war {
                crate::ravages::defeated(world, war, a);
            }
            world.stats.sieges.given_up += 1;
            return None;
        }
    }

    // Nothing left to eat.
    if hungry >= STARVED && world.sieges_rng.gen_bool(YIELD) {
        world.stats.sieges.starved += 1;
        if let Some(war) = war {
            crate::ravages::defeated(world, war, b);
        }
        intertribal::surrender(world, a, b, s.leader, &s.party, s.cell, s.aim == Aim::Land, months);
        world.land.wall[s.cell] *= SLIGHTED;
        return None;
    }

    let left = s.party.len() as f32 / s.strong as f32;
    let tired = starved(world, &s.party) >= EMPTY_BAGS || left < TOO_FEW;
    let for_home = if crate::ravages::on(world) && !tired && months >= 2 {
        let ready = crate::ravages::for_peace(world, s.leader, starved(world, &s.party));
        ready > 0.08 && world.ravages_rng.gen_bool((0.45 * ready) as f64)
    } else {
        false
    };
    if tired || for_home || months >= LONG && world.sieges_rng.gen_bool(HOMESICK) {
        world.stats.sieges.given_up += 1;
        let why = if for_home { " before their food gave out" } else if tired { " with little to eat and many dead" } else { "" };
        return over(world, &s, 2, s.by, format!("{} of the {host} gave up the siege of the {town} and went home{why}", person(s.leader)));
    }
    Some(s)
}

/// Everyone inside gives a share of what they have, and the leader hands half of it round.
/// Returns what it came to.
fn ransom(world: &mut World, s: &Siege, there: &[SimId]) -> f32 {
    let mut paid = 0.0;
    for &id in there {
        let part = RANSOM * crime::wealth(world, id);
        if part > 0.0 {
            paid += crime::pay(world, id, s.leader, part);
        }
    }
    let share = (0.5 * paid).min(world.sim(s.leader).store.max(0.0)) / s.party.len() as f32;
    for &id in s.party.iter().filter(|&&id| id != s.leader) {
        world.sim_mut(s.leader).store -= share;
        let p = world.sim_mut(id);
        p.starvation = (p.starvation - share).max(-1.0);
    }
    world.sim_mut(s.leader).prestige += 0.25 * paid;
    paid
}

/// How things stand, for reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    /// Towns with a wall of stone, and those shut in.
    pub walls: u32,
    pub sieges: u32,
}

pub fn of_all(world: &World) -> Stock {
    Stock { walls: world.land.wall.iter().filter(|&&w| w >= 0.5).count() as u32, sieges: world.sieges.len() as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    const TOWN: usize = 4;

    /// Two tribes (see `guilds`), the second in a town with walls, and the first under an ambitious chief
    /// who is as strong as the rest of it put together.
    fn world(seed: u64) -> (World, SimId, Vec<SimId>) {
        let (mut w, a, b) = crate::guilds::tests::world(40);
        w.cfg = Config { sieges: true, war_prep: true, castes: true, ..w.cfg };
        w.sieges_rng = rand::SeedableRng::seed_from_u64(seed);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        w.month = 100;
        w.land.tier[TOWN] = Tier::Town;
        (w.land.fort[TOWN], w.land.wall[TOWN]) = (2.0, 1.0);
        (w.tribes[0].chief, w.tribes[1].chief) = (Some(a[0]), Some(b[0]));
        w.sim_mut(a[0]).traits.set(Trait::Ambition, 100.0);
        for &id in &b {
            w.sim_mut(id).store = 4.0;
        }
        (w, a[0], b)
    }

    #[test]
    fn a_town_with_a_mason_puts_stone_round_its_palisade() {
        let (mut w, _, b) = world(1);
        w.land.wall[TOWN] = 0.0;
        assert_eq!(camp::fort(&w, TOWN), 2.0);
        w.activate(1);
        assert_eq!(build(&mut w, b[3], 1.0), 0.0, "nobody knows how");
        w.sim_mut(b[1]).knows = tech::with(&[Tech::Masonry]);
        w.land.fort[TOWN] = 0.5;
        assert_eq!(build(&mut w, b[3], 1.0), 0.0, "a palisade comes first");
        w.land.fort[TOWN] = 2.0;
        while w.land.wall[TOWN] < 1.0 {
            for &id in &b {
                build(&mut w, id, 1.0);
                w.sim_mut(id).starvation = -0.8;
            }
        }
        w.activate(1);
        assert!(w.stats.sieges.walls == 1 && w.stats.sieges.work > 10.0);
        assert_eq!(camp::fort(&w, TOWN), 2.0 + STONE);
        assert!(w.chronicle.last().unwrap().text.contains("a wall of stone round their town, the first anywhere"));
        // It is nothing without the people of a town to man it, and cracks without a mason.
        w.land.tier[TOWN] = Tier::Village;
        assert!(camp::fort(&w, TOWN) < 2.0);
        w.sim_mut(b[1]).knows = 0;
        weather(&mut w);
        assert!((w.land.wall[TOWN] - (1.0 - CRACKS)).abs() < 1e-6);
    }

    #[test]
    fn whoever_comes_for_a_walled_people_sits_down_before_the_town() {
        let (mut w, chief, _) = world(1);
        let host = intertribal::host(&mut w, 0, chief);
        assert!(sits_down(&mut w, 0, 1, chief, &host));
        assert_eq!((w.sieges.len(), w.sieges[0].cell, w.sieges[0].aim), (1, TOWN, Aim::Land));
        assert!(busy(&w, w.tribes[0].id) && busy(&w, w.tribes[1].id) && shut(&w, TOWN) && !shut(&w, 3));
        assert!(!sits_down(&mut w, 0, 1, chief, &host), "they are there already");
        // Without walls, or the switch, it comes to a battle at once.
        for (fort, wall, on) in [(0.5, 0.0, true), (2.0, 1.0, false)] {
            let (mut w, chief, _) = world(1);
            (w.land.fort[TOWN], w.land.wall[TOWN], w.cfg.sieges) = (fort, wall, on);
            let host = intertribal::host(&mut w, 0, chief);
            assert!(!sits_down(&mut w, 0, 1, chief, &host) && w.sieges.is_empty());
            assert_eq!(patience(&w, 1), 1.0);
        }
    }

    #[test]
    fn whoever_can_wait_reckons_with_those_who_come_out_and_not_with_the_walls() {
        let odds = |sense: bool, wall: f32| {
            let (mut w, chief, _) = world(1);
            w.cfg.siege_sense = sense;
            for (t, c) in [(0, TOWN - 1), (1, TOWN)] {
                w.tribes[t].cells = vec![c];
                w.land.owner[c] = w.tribes[t].id;
            }
            (w.land.fort[TOWN], w.land.wall[TOWN]) = (if wall > 0.0 { 2.0 } else { 0.0 }, wall);
            assert_eq!(would_sit(&w, 0, 1), sense && wall > 0.0);
            intertribal::estimate(&w, 0, 1, chief, crate::world::Aim::Conquest, 0.0).unwrap().2
        };
        assert!(odds(true, 1.0) > 1.2 * odds(false, 1.0), "{} {}", odds(true, 1.0), odds(false, 1.0));
        assert_eq!(odds(true, 0.0), odds(false, 0.0), "without walls it comes to a battle");
    }

    #[test]
    fn every_siege_ends_one_way_or_another() {
        let mut all = Tally::default();
        for seed in 0..150 {
            let (mut w, chief, b) = world(seed);
            for &id in &b[..20] {
                w.sim_mut(id).grievance = 0.5;
            }
            let host = intertribal::host(&mut w, 0, chief);
            let aim = if seed % 2 == 0 { Aim::Land } else { Aim::Spoils };
            // Half of them have nothing to live on in there.
            for &id in b.iter().filter(|_| seed % 4 < 2) {
                (w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.1, 0.5);
            }
            // And some have giants at their walls.
            for &id in host.iter().filter(|_| seed % 3 == 0) {
                for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution] {
                    w.sim_mut(id).traits.set(t, 100.0);
                }
            }
            lay(&mut w, 0, 1, TOWN, chief, &host, aim);
            let mut months = 0;
            while !w.sieges.is_empty() {
                w.month += 1;
                months += 1;
                for siege in std::mem::take(&mut w.sieges) {
                    let left = go_on(&mut w, siege, None);
                    w.sieges.extend(left);
                }
                assert!(months < 200);
            }
            let t = &w.stats.sieges;
            assert_eq!(t.stormed + t.betrayed + t.starved + t.ransomed + t.broken + t.given_up, 1, "{t:?}");
            for (sum, n) in [(&mut all.stormed, t.stormed), (&mut all.betrayed, t.betrayed), (&mut all.starved, t.starved), (&mut all.ransomed, t.ransomed), (&mut all.given_up, t.given_up)] {
                *sum += n;
            }
            if t.stormed + t.betrayed > 0 {
                assert!(w.land.wall[TOWN] <= BREACHED + 1e-6, "sacked");
            }
        }
        assert!(all.stormed > 3 && all.betrayed > 3 && all.starved > 3 && all.ransomed > 3 && all.given_up > 3, "{all:?}");
    }

    #[test]
    fn those_inside_live_on_what_they_have() {
        let (mut w, chief, b) = world(3);
        let host = intertribal::host(&mut w, 0, chief);
        let before = worth(&w, &b);
        hunger(&mut w, &b, 1, TOWN, false, &host);
        assert!(worth(&w, &b) < before && b.iter().all(|&id| w.sim(id).starvation == 0.0), "there was enough");
        assert!(host.iter().all(|&id| w.sim(id).starvation >= KEEP));
        for &id in &b {
            w.sim_mut(id).store = 0.0;
        }
        hunger(&mut w, &b, 1, TOWN, false, &host);
        assert!(b.iter().all(|&id| w.sim(id).starvation > 0.3));
        assert!(starved(&w, &b) > 0.0);
    }

    #[test]
    fn a_rich_town_tempts_an_ambitious_neighbour_but_not_a_poor_one_or_a_friend() {
        let laid = |rich: f32, relation: f32, on: bool| {
            let mut laid = 0;
            for seed in 0..40 {
                let (mut w, _, b) = world(seed);
                (w.tribes[0].cells, w.cfg.sieges) = (vec![0, 1, 2, 3], on);
                for c in 0..4 {
                    w.land.owner[c] = w.tribes[0].id;
                }
                for &id in &b {
                    w.sim_mut(id).store = rich;
                    // They are no match for them in the open.
                    w.sim_mut(id).traits.set(Trait::Strength, 5.0);
                    w.sim_mut(id).traits.set(Trait::Constitution, 5.0);
                }
                let (x, y) = (w.tribes[0].id, w.tribes[1].id);
                w.shift_relation(x, y, relation);
                for _ in 0..24 {
                    if w.sieges.is_empty() && on {
                        tempted(&mut w);
                    }
                }
                laid += w.sieges.len();
            }
            laid
        };
        assert!(laid(5.0, -0.5, true) > 5);
        assert_eq!((laid(0.2, -0.5, true), laid(5.0, 0.5, true), laid(5.0, -0.5, false)), (0, 0, 0));
    }
}
