//! Harbours and lighthouses, fleets that meet at sea, and harbours shut by a besieger's galleys.
//!
//! **A harbour** is begun by somebody in a coastal village or town who has ships lying there and food
//! to spare: the master of a merchant house for its merchantmen, a chief for the boats and galleys of
//! the people. Nobody builds one for the good of the coast. It takes a mason to say how and many
//! months of work, which the patron pays for out of a **chest** of food, and whoever has time in
//! the town works on it for a wage. In a town with a harbour the same sort of patron may raise
//! **a lighthouse** over it. Ships that put out from a harbour or come into one go down in fewer
//! storms, the more so with a light; quays let a ship take on more; and ships from beyond the sea
//! are drawn to a port that has them. Stone that no mason sees to cracks.
//!
//! **Fleets meet** when the chief of a people with galleys has a reason to send them against those of
//! another: an old enmity, pirates who took their ships, or a people that has taken to the sea. A
//! chief goes when the rowers they can put out look a match for the others, the bolder the less. Hulls
//! are rammed and sunk, some are towed home, and many drown. Those who were beaten keep away for some
//! years after.
//!
//! **A blockade** comes of a siege of a walled town on the coast: where the host has galleys that can
//! row to its harbour, nothing comes in by boat, and ships from beyond the sea do not put in. Those
//! inside break it if they have galleys of their own and beat the others at sea; otherwise they pay,
//! sally or starve as in any siege (see `sieges`).
//!
//! With `--no-naval-war` there are none of these, and any galley of a besieger shuts a harbour as
//! before. Draws from `World::naval_rng`, and nothing else.

use crate::camp;
use crate::genes::Trait;
use crate::guilds::GuildKind;
use crate::land::NO_OWNER;
use crate::letters;
use crate::patronage;
use crate::piracy;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sieges;
use crate::ships::{self, Hull};
use crate::sim::{DeathCause, SimId};
use crate::specialists;
use crate::tech::{self, Tech};
use crate::tribute;
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Months of work each takes, before a mason's pace: a harbour, and a lighthouse.
const WORK: [f32; 2] = [48.0, 36.0];
/// Food for a month's work, share of their free time people give to it, and hunger from which they can't.
const WAGE: f32 = 0.5;
const SHARE: f32 = 0.3;
const TOO_WEAK: f32 = 0.5;
/// What cracks each month with no mason among those who hold it, and below what it is no use.
const CRACKS: f32 = 0.002;
const HALF: f32 = 0.5;

/// Food to spare it takes to begin one, the monthly chance with every reason to, and what a patron's
/// ships at the place count for, by hull.
const MEANS: f32 = 6.0;
const BEGINS: f32 = 0.04;
const STAKE: [f32; ships::HULLS] = [0.5, 2.0, 1.5];
/// Stake from which a patron has every reason to.
const ALL_IN: f32 = 3.0;
/// Share of what they can spare that a patron puts in the chest each month, and the most.
const PUTS_IN: f32 = 0.2;
const MOST: f32 = 8.0;
/// Monthly chance that someone else with ships there takes up a work, months after which it is given up
/// with nothing in the chest, and prestige for each month of food given and for having finished one.
const TAKES_UP: f64 = 0.1;
const PATIENCE: u32 = 60;
const HONOURED: f32 = 0.1;
const NAMED: f32 = 4.0;

/// Share of the danger of a storm that is gone where a voyage begins or ends at a harbour, and by a light.
const HAVEN: f32 = 0.4;
const LIGHT: f32 = 0.4;
/// How much more goes in a ship that is loaded at a quay.
const QUAY: f32 = 0.5;
/// How much more ships from beyond the sea are drawn to a harbour, and to a light.
const DRAW: f32 = 0.8;
const LIT: f32 = 0.4;

/// Rowers to a galley, and the fewest that put out in one.
const ROWERS: usize = 12;
const FEWEST: usize = 4;
/// Monthly chance that a chief sends the galleys out with every reason to, how far things have to be gone
/// with the others, and how well they may still stand.
const MEET: f64 = 0.08;
const ENEMY: f32 = -0.2;
const FRIENDS: f32 = 0.25;
/// Months that people remember pirates who took their ships, and what each merchantman of theirs
/// adds to their wish to keep the sea.
const GRUDGE: u32 = 36;
const TRADE: f32 = 0.1;
/// What a chief wants to see of their rowers against the others, as bold as can be and as careful.
const BOLD: f32 = 0.75;
const CAREFUL: f32 = 1.25;
/// Years that those beaten at sea keep out of the way of whoever beat them, and how much less they want to fight them.
const HELD: u32 = 10;
const COWED: f64 = 0.25;
/// Chance that a beaten galley is sunk, and that one that is not is taken; that a winning one is sunk;
/// that those on a sunk galley drown; and that each falls in the fight, losing and winning.
const SUNK: f64 = 0.35;
const TAKEN: f64 = 0.3;
const SUNK_WON: f64 = 0.08;
const DROWNS: f64 = 0.35;
const FALLS: [f64; 2] = [0.1, 0.03];
/// Monthly chance that those in a town with galleys of their own row out against a blockade, and how
/// their rowers have to compare.
const BREAK_OUT: f64 = 0.3;
const MATCH: f32 = 0.6;

/// What is being built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Harbour,
    Lighthouse,
}

/// A harbour and its light, or what is begun of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub cell: usize,
    /// How much of each stands, 0 to 1.
    pub harbour: f32,
    pub light: f32,
    /// What is on the stocks, and food for the wages.
    pub work: Option<Work>,
    pub chest: f32,
    /// Who had it begun, who pays for it now, and when anybody last gave.
    pub by: SimId,
    patron: Option<SimId>,
    gift: u32,
}

/// Why fleets met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Rivals,
    Pirates,
    SeaPeople,
    Blockade,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub ports: Vec<Port>,
    /// Harbours shut by a blockade, with the month they last were.
    pub closed: BTreeMap<usize, u32>,
    /// Peoples, by id, whose ships pirates of another took, and when.
    wronged: BTreeMap<(u32, u32), u32>,
    /// Who beat whom at sea, until when the others keep away.
    held: BTreeMap<(u32, u32), u32>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Harbours and lighthouses begun and finished, months of work, and food given and paid for it.
    pub begun: [u32; 2],
    pub finished: [u32; 2],
    pub work: f64,
    pub given: f64,
    /// Voyages that put out from or into a harbour or by a light, and the wrecks that spared, as odds.
    pub sheltered: u32,
    pub spared: f64,
    /// Battles at sea, those against pirates or a people at sea, galleys sunk and taken, and the dead.
    pub battles: u32,
    pub hunts: u32,
    pub sunk: u32,
    pub prizes: u32,
    pub dead: u32,
    /// Harbours shut by a besieger, the months they were, and blockades broken by those inside.
    pub blockades: u32,
    pub blockade_months: u32,
    pub broken: u32,
}

/// How things stand at the end of a year, for the CSV.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub harbours: u32,
    pub lights: u32,
    pub battles: u32,
    pub blockades: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.naval_war && ships::on(world)
}

fn standing(x: f32) -> f32 {
    if x >= HALF { x } else { 0.0 }
}

fn port(world: &World, cell: usize) -> Option<&Port> {
    world.naval.ports.iter().find(|p| p.cell == cell)
}

// ---- What a harbour does ----

/// What is left of the danger of a storm on a voyage from `home` to `end`, for harbours and lights at either.
pub(crate) fn shelter(world: &World, home: usize, end: Option<usize>) -> f32 {
    if !on(world) || world.naval.ports.is_empty() {
        return 1.0;
    }
    let mut left = 1.0;
    for cell in [Some(home), end.filter(|&e| e != home)].into_iter().flatten() {
        if let Some(p) = port(world, cell) {
            left *= (1.0 - HAVEN * standing(p.harbour)) * (1.0 - LIGHT * standing(p.light));
        }
    }
    left
}

/// A voyage over `sea` parcels with a danger of `each` for each went in shelter: count what that spared.
pub(crate) fn weathered(world: &mut World, each: f32, shelter: f32, sea: usize) {
    if shelter >= 1.0 {
        return;
    }
    let risk = |e: f32| 1.0 - (1.0 - e).powi(sea as i32);
    let t = &mut world.stats.naval;
    t.sheltered += 1;
    t.spared += (risk(each) - risk(each * shelter)) as f64;
}

/// How much more a ship takes on at a parcel than on a beach.
fn quay(world: &World, cell: usize) -> f32 {
    port(world, cell).map_or(1.0, |p| 1.0 + QUAY * standing(p.harbour))
}

/// How much more a ship carries than its people could, loaded where it lies.
pub(crate) fn load(world: &World, ship: usize) -> f32 {
    let s = &world.ships[ship];
    if !on(world) { s.hull.load() } else { s.hull.load() * quay(world, s.home) }
}

/// The most bulky cargo a ship takes, loaded where it lies.
pub(crate) fn hold(world: &World, ship: usize) -> f32 {
    let s = &world.ships[ship];
    hold_at(world, s.home, s.hull)
}

/// The most bulky cargo a hull takes, loaded at a parcel.
pub(crate) fn hold_at(world: &World, cell: usize, hull: Hull) -> f32 {
    if !on(world) { hull.hold() } else { hull.hold() * quay(world, cell) }
}

/// How much more ships from beyond the sea are drawn to a parcel: not at all while it is shut.
pub(crate) fn draws(world: &World, cell: usize) -> f32 {
    if !on(world) {
        return 1.0;
    }
    if blockaded(world, cell) {
        return 0.0;
    }
    port(world, cell).map_or(1.0, |p| 1.0 + DRAW * standing(p.harbour) + LIT * standing(p.light))
}

/// Whether a besieger's galleys shut the harbour of a parcel now.
pub(crate) fn blockaded(world: &World, cell: usize) -> bool {
    on(world) && world.naval.closed.get(&cell).is_some_and(|&m| m + 1 >= world.month) && sieges::shut(world, cell)
}

// ---- Building ----

/// How much someone has riding on a harbour at a parcel: the ships there of their house, or, for a chief,
/// those of their people that are no house's.
fn stake(world: &World, t: usize, cell: usize, id: SimId) -> f32 {
    let tribe = world.tribes[t].id;
    let chief = world.tribes[t].chief == Some(id);
    let house = world.guilds.iter().position(|g| g.kind == GuildKind::Merchant && g.ended.is_none() && g.master == id && g.tribe == tribe).map(|h| h as u32);
    let theirs = |s: &&ships::Ship| s.home == cell && s.tribe == tribe && s.floats() && if s.house.is_some() { s.house == house } else { chief };
    world.ships.iter().filter(theirs).map(|s| STAKE[s.hull as usize]).sum()
}

/// Food someone has to spare.
fn spare(world: &World, id: SimId) -> f32 {
    patronage::spare_at_home(world, id).0
}

/// Who at a parcel would pay for a harbour there, the most to gain first.
fn patrons(world: &World, t: usize, cell: usize, there: &[SimId]) -> Vec<(SimId, f32)> {
    let mut all: Vec<(SimId, f32)> = there.iter().copied().filter(|&id| patronage::free(world, id) && spare(world, id) >= MEANS).map(|id| (id, stake(world, t, cell, id))).filter(|x| x.1 > 0.0).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// What a camp would build next, if anything.
fn wanted(world: &World, cell: usize) -> Option<Work> {
    let tier = urban::tier(world, cell);
    let p = port(world, cell);
    if tier < Tier::Village || p.is_some_and(|p| p.work.is_some()) {
        return None;
    }
    let (harbour, light) = p.map_or((0.0, 0.0), |p| (p.harbour, p.light));
    if harbour < HALF {
        Some(Work::Harbour)
    } else if tier == Tier::Town && light < HALF {
        Some(Work::Lighthouse)
    } else {
        None
    }
}

/// Somebody with ships in a coastal village or town has a harbour or a light begun.
fn begin(world: &mut World, t: usize, cell: usize, there: &[SimId]) {
    let Some(work) = wanted(world, cell) else { return };
    if world.land.owner[cell] != world.tribes[t].id || !tech::any_masters(world, &world.tribes[t].members, Tech::Masonry) {
        return;
    }
    for (id, stake) in patrons(world, t, cell, there) {
        let drive = (stake / ALL_IN).min(1.0) * (0.5 + world.sim(id).t(Trait::Ambition) / 200.0);
        if !world.naval_rng.gen_bool((BEGINS * drive).clamp(0.0, 1.0) as f64) {
            continue;
        }
        let month = world.month;
        match world.naval.ports.iter_mut().find(|p| p.cell == cell) {
            Some(p) => (p.work, p.by, p.patron, p.gift) = (Some(work), id, Some(id), month),
            None => world.naval.ports.push(Port { cell, harbour: 0.0, light: 0.0, work: Some(work), chest: 0.0, by: id, patron: Some(id), gift: month }),
        }
        world.stats.naval.begun[work as usize] += 1;
        return;
    }
}

/// Whoever pays for a work puts food in its chest, or somebody else with ships there takes it up.
fn fund(world: &mut World, i: usize, t: usize, there: &[SimId]) {
    let p = &world.naval.ports[i];
    let (cell, chest, gift) = (p.cell, p.chest, p.gift);
    let Some(work) = p.work else { return };
    let state = if work == Work::Harbour { p.harbour } else { p.light };
    let fits = |world: &World, id: SimId| there.contains(&id) && patronage::free(world, id) && stake(world, t, cell, id) > 0.0;
    let mut patron = p.patron.filter(|&id| fits(world, id));
    if patron.is_none() {
        let all = patrons(world, t, cell, there);
        if !all.is_empty() && world.naval_rng.gen_bool(TAKES_UP) {
            patron = Some(all[0].0);
        }
        world.naval.ports[i].patron = patron;
    }
    let Some(id) = patron else {
        // Nobody counts on it any more.
        if chest < WAGE && world.month >= gift + PATIENCE {
            world.naval.ports[i].work = None;
        }
        return;
    };
    let need = (1.0 - state) * WORK[work as usize] * WAGE - chest;
    let has = spare(world, id);
    let sum = need.min(PUTS_IN * has).min(MOST);
    if need < 0.25 || has < 1.0 || sum < 0.1 {
        return;
    }
    world.sim_mut(id).store -= sum;
    world.sim_mut(id).prestige += HONOURED * sum;
    let month = world.month;
    let p = &mut world.naval.ports[i];
    (p.chest, p.gift) = (p.chest + sum, month);
    world.stats.naval.given += sum as f64;
}

/// Someone in a coastal town of the active tribe works on its harbour or light for a wage. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if world.naval.ports.is_empty() || free <= 0.0 || !on(world) || world.tribe.outcast.is_some() {
        return 0.0;
    }
    let s = world.sim(id);
    let cell = s.camp;
    if cell >= world.land.len() || !s.is_adult() || s.role.is_some() || s.is_bound(world.month) || s.starvation > TOO_WEAK || world.land.owner[cell] != world.tribe.id {
        return 0.0;
    }
    let Some(i) = world.naval.ports.iter().position(|p| p.cell == cell && p.work.is_some() && p.chest > 0.05) else { return 0.0 };
    let p = &world.naval.ports[i];
    let Some(work) = p.work else { return 0.0 };
    let state = if work == Work::Harbour { p.harbour } else { p.light };
    let whole = WORK[work as usize] / tech::mason_pace(world, id);
    let left = (1.0 - state) * whole;
    let time = (SHARE * free).min(left).min(p.chest / WAGE);
    if time <= 0.0 {
        return 0.0;
    }
    let wage = (WAGE * time).min(p.chest);
    let done = time >= left;
    let p = &mut world.naval.ports[i];
    p.chest -= wage;
    let now = if done { 1.0 } else { state + time / whole };
    if work == Work::Harbour { p.harbour = now } else { p.light = now }
    let s = world.sim_mut(id);
    s.store += wage;
    s.starvation += TRAIN_FOOD * time;
    // The hungry eat it on the spot.
    if s.starvation > TRAIN_RESERVE {
        let eats = (s.starvation - TRAIN_RESERVE).min(wage).min(s.store.max(0.0));
        (s.starvation, s.store) = (s.starvation - eats, s.store - eats);
    }
    world.stats.naval.work += time as f64;
    if done {
        finished(world, i, work);
    }
    time
}

fn finished(world: &mut World, i: usize, work: Work) {
    let p = &mut world.naval.ports[i];
    p.work = None;
    let (cell, by, patron) = (p.cell, p.by, p.patron);
    let count = &mut world.stats.naval.finished[work as usize];
    *count += 1;
    let first = *count == 1;
    let whose = patron.filter(|&p| world.sim(p).alive).unwrap_or(by);
    let tribe = world.land.owner[cell];
    if world.sim(whose).alive {
        world.sim_mut(whose).prestige += NAMED;
    }
    let what = match work {
        Work::Harbour => "had a harbour built, with a mole of stone and quays",
        Work::Lighthouse => "raised a lighthouse over their harbour, with a fire kept in it at night",
    };
    let tail = if first { ", the first anywhere" } else { "" };
    let who = if world.sim(whose).alive { format!("{} of the {}", person(whose), people(tribe)) } else { format!("The {}", people(tribe)) };
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 1 }, tribe, format!("{who} {what}{tail}"));
}

/// Stone that no mason sees to cracks, and nothing is left of what nobody holds any more.
fn weather(world: &mut World) {
    let masons: Vec<u32> = world.tribes.iter().filter(|t| tech::any_masters(world, &t.members, Tech::Masonry)).map(|t| t.id).collect();
    let owner = world.land.owner.clone();
    world.naval.ports.retain_mut(|p| {
        if owner[p.cell] == NO_OWNER || !masons.contains(&owner[p.cell]) {
            p.harbour = (p.harbour - CRACKS).max(0.0);
            p.light = (p.light - CRACKS).max(0.0);
        }
        p.work.is_some() || p.harbour > 0.0 || p.light > 0.0 || p.chest > 0.0
    });
}

// ---- At sea ----

/// Pirates of `pirate` took a ship of `victim`, both by tribe id.
pub(crate) fn robbed(world: &mut World, victim: u32, pirate: u32) {
    if on(world) {
        world.naval.wronged.insert((victim, pirate), world.month);
    }
}

fn galleys(world: &World, tribe: u32) -> impl Iterator<Item = (usize, &ships::Ship)> {
    world.ships.iter().enumerate().filter(move |(_, s)| s.hull == Hull::Galley && s.tribe == tribe && s.floats())
}

fn reaches(world: &World, home: usize, at: usize) -> bool {
    home == at || ships::sea_between(world, home, at).is_some_and(|d| d <= Hull::Galley.range())
}

/// The galleys of the tribe at `t` that can row to `at`, each with the best fighters where it lies.
fn fleet(world: &World, t: usize, at: usize) -> Vec<(usize, Vec<SimId>)> {
    let tribe = &world.tribes[t];
    let mut aboard: BTreeSet<SimId> = BTreeSet::new();
    let mut out = Vec::new();
    for (i, s) in galleys(world, tribe.id).filter(|(_, s)| reaches(world, s.home, at)) {
        let fit = |x: &&crate::sim::Sim| x.alive && x.is_adult() && x.camp == s.home && specialists::goes_to_war(x) && !x.is_bound(world.month) && !aboard.contains(&x.id);
        let mut all: Vec<(f32, SimId)> = world.tribe_population(tribe).filter(fit).map(|x| (x.combat_power(world), x.id)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let crew: Vec<SimId> = all.into_iter().take(ROWERS).map(|x| x.1).collect();
        if crew.len() >= FEWEST {
            aboard.extend(crew.iter().copied());
            out.push((i, crew));
        }
    }
    out
}

fn power(world: &World, fleet: &[(usize, Vec<SimId>)]) -> f32 {
    fleet.iter().flat_map(|f| &f.1).map(|&id| world.sim(id).combat_power(world)).sum()
}

/// The galleys of the tribe at `a` go out against those of the tribe at `b` off `at`. Returns whether
/// they won, if anybody came out to fight.
fn fight(world: &mut World, a: usize, b: usize, at: usize, why: Why) -> Option<bool> {
    let (ours, theirs) = (fleet(world, a, at), fleet(world, b, at));
    if ours.is_empty() || theirs.is_empty() {
        return None;
    }
    let (ia, ib) = (world.tribes[a].id, world.tribes[b].id);
    let (pa, pb) = (power(world, &ours), power(world, &theirs));
    let won = world.naval_rng.gen_bool((pa / (pa + pb).max(1.0)).clamp(0.0, 1.0) as f64);
    let (winner, loser) = if won { (ia, ib) } else { (ib, ia) };
    let home = if won { world.ships[ours[0].0].home } else { world.ships[theirs[0].0].home };
    let (captains, mark) = ([ours[0].1[0], theirs[0].1[0]], world.chronicle.len());
    let (mut sunk, mut prizes, mut dead) = (Vec::new(), Vec::new(), 0);
    for (side, side_won) in [(&ours, won), (&theirs, !won)] {
        let foe = if side_won == won { captains[1] } else { captains[0] };
        for (ship, crew) in side.iter() {
            let down = world.naval_rng.gen_bool(if side_won { SUNK_WON } else { SUNK });
            if !down && !side_won && world.naval_rng.gen_bool(TAKEN) {
                prizes.push(*ship);
            }
            for &p in crew {
                if !world.sim(p).alive {
                    continue;
                }
                if down && world.naval_rng.gen_bool(DROWNS) {
                    world.kill(p, DeathCause::Drowned);
                    dead += 1;
                } else if world.naval_rng.gen_bool(FALLS[side_won as usize]) {
                    world.kill_by(p, DeathCause::Raid, Some(foe), Some("in a fight at sea".to_string()));
                    dead += 1;
                }
            }
            if down {
                sunk.push(*ship);
            }
        }
    }
    for e in &mut world.chronicle[mark..] {
        e.rank = e.rank.min(1);
    }
    for &s in &prizes {
        let s = &mut world.ships[s];
        (s.tribe, s.house, s.home) = (winner, None, home);
    }
    sunk.sort_unstable();
    for &s in sunk.iter().rev() {
        world.ships.remove(s);
    }
    world.shift_relation(ia, ib, -0.15);
    if let Some(c) = world.tribes[if won { a } else { b }].chief.filter(|&c| world.sim(c).alive) {
        world.sim_mut(c).prestige += 1.5;
    }
    world.naval.held.insert((winner, loser), world.month + 12 * HELD);
    let t = &mut world.stats.naval;
    t.battles += 1;
    t.hunts += matches!(why, Why::Pirates | Why::SeaPeople) as u32;
    t.sunk += sunk.len() as u32;
    t.prizes += prizes.len() as u32;
    t.dead += dead;
    let first = t.battles == 1;
    let (n, m) = (ours.len(), theirs.len());
    let galleys = |k: usize| if k == 1 { "a galley".to_string() } else { format!("{k} galleys") };
    let reason = match why {
        Why::Rivals => String::new(),
        Why::Pirates => format!(", after the pirates of the {} had taken their ships", people(ib)),
        Why::SeaPeople => format!(", to be rid of the {} who had taken to the sea", people(ib)),
        Why::Blockade => format!(" to break the blockade of their harbour by the {}", people(ib)),
    };
    let how = match (sunk.len(), prizes.len()) {
        (0, 0) => "neither side lost a hull".to_string(),
        (s, 0) => format!("{s} went down"),
        (0, p) => format!("{p} were towed away by the {}", people(winner)),
        (s, p) => format!("{s} went down and {p} were towed away by the {}", people(winner)),
    };
    let tail = if first { ", the first battle at sea" } else { "" };
    let text = format!("{} of the {} came out against {} of the {}{reason}; the {} had the better of it, {how}, and {dead} were lost{tail}", galleys(n), people(ia), galleys(m), people(ib), people(winner));
    world.chronicle(ChronicleKind::War, if first { 3 } else { 2 }, ia, text);
    Some(won)
}

/// Chiefs with a reason to send their galleys against another people's do, if they think they can win.
fn battles(world: &mut World) {
    if !world.cfg.war_prep {
        return;
    }
    let month = world.month;
    for a in 0..world.tribes.len() {
        let tribe = &world.tribes[a];
        let ia = tribe.id;
        let Some(chief) = tribe.chief.filter(|&c| tribe.outcast.is_none() && world.sim(c).alive) else { continue };
        let homes: Vec<usize> = galleys(world, ia).map(|(_, s)| s.home).collect();
        if homes.is_empty() || world.land.season(homes[0], month) < 1.0 {
            continue;
        }
        let bold = (world.sim(chief).t(Trait::Ambition) / 100.0).clamp(0.1, 1.0);
        let traders = world.ships.iter().filter(|s| s.tribe == ia && s.hull == Hull::Merchantman && s.floats()).count() as f32;
        let mut best: Option<(usize, usize, f64, Why)> = None;
        for b in 0..world.tribes.len() {
            let other = &world.tribes[b];
            let ib = other.id;
            if b == a || other.outcast.is_some() {
                continue;
            }
            let Some(at) = galleys(world, ib).map(|(_, s)| s.home).find(|&h| homes.iter().any(|&o| reaches(world, o, h))) else { continue };
            let relation = world.relation(ia, ib);
            let wronged = world.naval.wronged.get(&(ia, ib)).is_some_and(|&m| month < m + GRUDGE);
            let adrift = piracy::adrift(world, other);
            if relation > FRIENDS || relation > ENEMY && !wronged && !adrift || tribute::peace(world, ia, ib) * letters::peace(world, ia, ib) < 1.0 {
                continue;
            }
            let hostility = 2.0 * (ENEMY - relation).max(0.0);
            let motive = (hostility + wronged as u8 as f32 + adrift as u8 as f32 + TRADE * traders).min(2.0);
            let cowed = world.naval.held.get(&(ib, ia)).is_some_and(|&m| month < m);
            let pull = MEET * bold as f64 * motive as f64 * if cowed { COWED } else { 1.0 };
            let why = if adrift { Why::SeaPeople } else if wronged { Why::Pirates } else { Why::Rivals };
            if best.is_none_or(|x| pull > x.2) {
                best = Some((b, at, pull, why));
            }
        }
        let Some((b, at, pull, why)) = best else { continue };
        if !world.naval_rng.gen_bool(pull.clamp(0.0, 1.0)) {
            continue;
        }
        let (ours, theirs) = (power(world, &fleet(world, a, at)), power(world, &fleet(world, b, at)));
        if ours <= 0.0 || theirs > 0.0 && ours < theirs * (CAREFUL - (CAREFUL - BOLD) * bold) {
            continue;
        }
        fight(world, a, b, at, why);
    }
}

/// The host of the tribe at `a` sits before a town of the tribe at `b` at `cell`: whether its galleys shut the
/// harbour this month. Those inside may row out against them.
pub(crate) fn closes(world: &mut World, a: usize, b: usize, cell: usize) -> bool {
    // Last month's blockade ends here unless the galleys keep it up.
    let last = world.naval.closed.remove(&cell);
    // The galleys that keep it shut are those that could fight there.
    let can_fight = |world: &World, t: usize| {
        if world.cfg.one_reach { !fleet(world, t, cell).is_empty() } else { ships::galleys_for(world, t, cell) > 0 }
    };
    if !world.land.is_coastal(cell) || !can_fight(world, a) {
        return false;
    }
    if can_fight(world, b) && world.cfg.war_prep && world.naval_rng.gen_bool(BREAK_OUT) {
        let (ours, theirs) = (power(world, &fleet(world, b, cell)), power(world, &fleet(world, a, cell)));
        if ours > 0.0 && ours >= MATCH * theirs && fight(world, b, a, cell, Why::Blockade) == Some(true) {
            world.stats.naval.broken += 1;
            return false;
        }
        if !can_fight(world, a) {
            return false;
        }
    }
    let month = world.month;
    let new = last.is_none_or(|m| m + 1 < month);
    world.naval.closed.insert(cell, month);
    let t = &mut world.stats.naval;
    t.blockade_months += 1;
    if new {
        t.blockades += 1;
        let first = t.blockades == 1;
        let (by, on) = (world.tribes[a].id, world.tribes[b].id);
        let tail = if first { ", the first blockade there ever was" } else { "" };
        world.chronicle(ChronicleKind::War, if first { 3 } else { 2 }, by, format!("The galleys of the {} closed the harbour of the {}: no boat came in with grain, and no ship from afar put in{tail}", people(by), people(on)));
    }
    true
}

/// A month of harbours, and of fleets. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    world.naval.wronged.retain(|_, m| month < *m + GRUDGE);
    world.naval.held.retain(|_, m| month < *m);
    world.naval.closed.retain(|_, m| *m + 1 >= month);
    weather(world);
    if urban::on(world) && world.cfg.advanced_tech {
        let camps: Vec<(usize, usize, Vec<SimId>)> = camp::all_camps(world).into_iter().filter(|c| c.1 < world.land.len() && world.land.is_coastal(c.1)).collect();
        for (t, cell, there) in &camps {
            if world.tribes[*t].outcast.is_some() {
                continue;
            }
            match world.naval.ports.iter().position(|p| p.cell == *cell && p.work.is_some()) {
                Some(i) => fund(world, i, *t, there),
                None => begin(world, *t, *cell, there),
            }
        }
    }
    battles(world);
}

// ---- Reports ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let ports = &world.naval.ports;
    Year {
        harbours: ports.iter().filter(|p| p.harbour >= HALF).count() as u32,
        lights: ports.iter().filter(|p| p.light >= HALF).count() as u32,
        battles: world.stats.naval.battles,
        blockades: world.naval.closed.keys().filter(|&&c| blockaded(world, c)).count() as u32,
    }
}

pub(crate) const CSV_HEAD: &str = ",harbours,lighthouses,sea_battles,blockaded_harbours";

impl Year {
    pub(crate) fn csv(self) -> String {
        format!(",{},{},{},{}", self.harbours, self.lights, self.battles, self.blockades)
    }
}

pub(crate) fn summary(worlds: &[World]) -> Option<String> {
    if !worlds.iter().any(on) {
        return None;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| worlds.iter().filter(|w| on(w)).map(|w| f(&w.stats.naval)).sum::<f64>();
    let now = |f: &dyn Fn(&Year) -> u32| worlds.iter().map(|w| f(&year(w))).sum::<u32>();
    Some(format!(
        "Harbours and fleets: {} harbours and {} lighthouses stand, of {:.0} and {:.0} finished ({:.0} and {:.0} begun), with {:.0} months of work and {:.0} of food given; {:.0} voyages put out from or into one, sparing {:.1} wrecks. {:.0} battles at sea ({:.0} against pirates or peoples at sea), {:.0} galleys sunk and {:.0} taken, {:.0} dead. {:.0} harbours were shut by a besieger's galleys for {:.0} months in all, and {:.0} blockades were broken",
        now(&|y| y.harbours),
        now(&|y| y.lights),
        sum(&|t| t.finished[0] as f64),
        sum(&|t| t.finished[1] as f64),
        sum(&|t| t.begun[0] as f64),
        sum(&|t| t.begun[1] as f64),
        sum(&|t| t.work),
        sum(&|t| t.given),
        sum(&|t| t.sheltered as f64),
        sum(&|t| t.spared),
        sum(&|t| t.battles as f64),
        sum(&|t| t.hunts as f64),
        sum(&|t| t.sunk as f64),
        sum(&|t| t.prizes as f64),
        sum(&|t| t.dead as f64),
        sum(&|t| t.blockades as f64),
        sum(&|t| t.blockade_months as f64),
        sum(&|t| t.broken as f64),
    ))
}

/// Harbours for the live view, as `[parcel, % of the harbour standing, % of the light, whether shut]`.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.naval.ports.is_empty() {
        return String::new();
    }
    let each: Vec<String> = world.naval.ports.iter().map(|p| format!("[{},{:.0},{:.0},{}]", p.cell, 100.0 * p.harbour, 100.0 * p.light, blockaded(world, p.cell) as u8)).collect();
    format!(",\"harbours\":[{}]", each.join(","))
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for p in &world.naval.ports {
        for v in [p.cell as u32, p.harbour.to_bits(), p.light.to_bits(), p.chest.to_bits(), p.work.map_or(0, |w| 1 + w as u32)] {
            mix(v);
        }
    }
    for (&c, &m) in &world.naval.closed {
        mix(c as u32);
        mix(m);
    }
    mix(world.stats.naval.battles);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ships::tests::{HERE, THERE, moor};
    use crate::world::Config;

    /// The two peoples on either side of a strait (see `ships`), with naval war, ships, masons and towns.
    fn world(seed: u64) -> World {
        let mut w = ships::tests::world();
        w.cfg = Config { naval_war: true, urbanisation: true, piracy: true, ..w.cfg };
        w.naval_rng = rand::SeedableRng::seed_from_u64(seed);
        for t in 0..2 {
            let chief = w.tribes[t].members[0];
            w.tribes[t].chief = Some(chief);
            for id in w.tribes[t].members.clone() {
                w.sim_mut(id).knows |= tech::with(&[Tech::Masonry]);
            }
        }
        w.land.tier[HERE] = Tier::Town;
        w
    }

    #[test]
    fn a_chief_with_ships_and_food_to_spare_has_a_harbour_built_and_a_light() {
        let mut w = world(1);
        let chief = w.tribes[0].chief.unwrap();
        for _ in 0..200 {
            month(&mut w);
        }
        assert!(w.naval.ports.is_empty(), "no ships to build it for");
        moor(&mut w, 0, HERE, Hull::Merchantman);
        for _ in 0..200 {
            month(&mut w);
        }
        assert!(w.naval.ports.is_empty(), "nothing to spare");
        w.sim_mut(chief).store = 60.0;
        while w.naval.ports.is_empty() {
            month(&mut w);
        }
        assert_eq!(w.naval.ports[0].work, Some(Work::Harbour));
        let members = w.tribes[0].members.clone();
        let mut months = 0;
        while w.stats.naval.finished[1] == 0 {
            month(&mut w);
            w.sim_mut(chief).store = w.sim(chief).store.max(40.0);
            w.activate(0);
            for &id in &members {
                w.sim_mut(id).starvation = -0.8;
                build(&mut w, id, 1.0);
            }
            w.activate(0);
            months += 1;
            assert!(months < 2000, "{:?}", w.naval.ports);
        }
        let p = &w.naval.ports[0];
        assert!(p.harbour >= 1.0 && p.light >= 1.0 && w.stats.naval.finished == [1, 1] && w.stats.naval.given > 30.0);
        assert!(w.chronicle.iter().any(|e| e.text.contains("had a harbour built")));
        // Ships put out safer, carry more and draw strangers.
        assert!((shelter(&w, HERE, Some(THERE)) - 0.36).abs() < 1e-4 && shelter(&w, THERE, None) == 1.0);
        assert!((load(&w, 0) - 1.5 * Hull::Merchantman.load()).abs() < 1e-4 && (hold(&w, 0) - 1.5 * Hull::Merchantman.hold()).abs() < 1e-3);
        assert!((draws(&w, HERE) - 2.2).abs() < 1e-4 && draws(&w, THERE) == 1.0);
        w.cfg.naval_war = false;
        assert_eq!((shelter(&w, HERE, None), load(&w, 0), hold(&w, 0), draws(&w, HERE)), (1.0, Hull::Merchantman.load(), Hull::Merchantman.hold(), 1.0));
        // Without masons it cracks.
        w.cfg.naval_war = true;
        for id in members {
            w.sim_mut(id).knows &= !tech::with(&[Tech::Masonry]);
        }
        weather(&mut w);
        assert!(w.naval.ports[0].harbour < 1.0);
    }

    #[test]
    fn a_sheltered_voyage_goes_down_less_often() {
        let wrecks = |harbour: f32| {
            let mut w = world(3);
            w.naval.ports.push(Port { cell: HERE, harbour, light: harbour, work: None, chest: 0.0, by: w.tribes[0].members[0], patron: None, gift: 0 });
            let path = [HERE, 18, 19, 20, THERE];
            for _ in 0..6000 {
                if w.ships.is_empty() {
                    moor(&mut w, 0, HERE, Hull::Merchantman);
                }
                ships::voyage(&mut w, 0, &path, &[], 1.0);
            }
            (w.stats.ships.wrecks, w.stats.naval.sheltered, w.stats.naval.spared)
        };
        let (open, none, _) = wrecks(0.0);
        let (safe, sheltered, spared) = wrecks(1.0);
        assert!(none == 0 && sheltered > 5000 && spared > 1.0, "{sheltered} {spared}");
        assert!(safe * 2 < open, "{open} {safe}");
    }

    #[test]
    fn rival_fleets_meet_and_the_beaten_keep_away() {
        let (mut met, mut sunk, mut cowed) = (0, 0, 0);
        for seed in 0..80 {
            let mut w = world(seed);
            w.month = 5;
            let (a, b) = (w.tribes[0].id, w.tribes[1].id);
            w.shift_relation(a, b, -0.8);
            w.sim_mut(w.tribes[0].chief.unwrap()).traits.set(Trait::Ambition, 100.0);
            moor(&mut w, 0, HERE, Hull::Galley);
            moor(&mut w, 1, THERE, Hull::Galley);
            for _ in 0..24 {
                battles(&mut w);
                w.month += 1;
            }
            met += w.stats.naval.battles;
            sunk += w.stats.naval.sunk + w.stats.naval.prizes;
            cowed += w.naval.held.len();
            assert!(w.stats.naval.dead <= 24);
        }
        assert!(met > 20 && sunk > 5 && cowed > 10, "{met} {sunk} {cowed}");
        // Friends, or peoples without galleys, never meet.
        let mut w = world(1);
        moor(&mut w, 0, HERE, Hull::Galley);
        moor(&mut w, 1, THERE, Hull::Galley);
        for _ in 0..100 {
            battles(&mut w);
            w.month += 1;
        }
        assert_eq!(w.stats.naval.battles, 0);
    }

    #[test]
    fn pirates_who_took_their_ships_are_hunted() {
        let mut w = world(2);
        moor(&mut w, 0, HERE, Hull::Galley);
        moor(&mut w, 1, THERE, Hull::Galley);
        w.sim_mut(w.tribes[0].chief.unwrap()).traits.set(Trait::Ambition, 100.0);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        robbed(&mut w, a, b);
        while w.stats.naval.battles == 0 {
            battles(&mut w);
            w.month += 1;
            assert!(w.month < 600);
        }
        assert_eq!(w.stats.naval.hunts, 1);
        assert!(w.chronicle.iter().any(|e| e.text.contains("after the pirates of the")));
    }

    #[test]
    fn only_galleys_that_can_row_to_a_town_shut_it() {
        // A galley over the water can row just as far as a parcel next to the town, but not to the town.
        let range = Hull::Galley.range();
        let lane = |w: &mut World, a: usize, b: usize, sea: u8| {
            for (x, y) in [(a, b), (b, a)] {
                let lanes = &mut w.lanes[x];
                match lanes.binary_search_by_key(&y, |l| l.0) {
                    Ok(i) => lanes[i].1 = sea,
                    Err(i) => lanes.insert(i, (y, sea)),
                }
            }
        };
        for one in [false, true] {
            let mut w = world(1);
            w.cfg.one_reach = one;
            let next = w.land.neighbours(HERE).into_iter().find(|&c| !w.land.is_sea(c)).unwrap();
            lane(&mut w, THERE, HERE, range + 1);
            lane(&mut w, THERE, next, range);
            moor(&mut w, 1, THERE, Hull::Galley);
            assert_eq!(closes(&mut w, 1, 0, HERE), !one);
        }
    }

    #[test]
    fn a_galley_left_without_rowers_lifts_the_blockade() {
        let mut w = world(4);
        w.cfg.one_reach = true;
        moor(&mut w, 1, THERE, Hull::Galley);
        assert!(closes(&mut w, 1, 0, HERE));
        for id in w.tribes[1].members.clone() {
            w.sim_mut(id).camp = HERE;
        }
        assert!(!closes(&mut w, 1, 0, HERE));
        assert!(!w.naval.closed.contains_key(&HERE));
    }

    #[test]
    fn galleys_shut_a_harbour_until_those_inside_beat_them() {
        let mut w = world(4);
        assert!(!closes(&mut w, 1, 0, HERE), "no galleys");
        moor(&mut w, 1, THERE, Hull::Galley);
        w.cfg.sieges = true;
        let ids = (w.tribes[1].id, w.tribes[0].id);
        let leader = w.tribes[1].members[0];
        w.sieges.push(sieges::Siege { by: ids.0, on: ids.1, cell: HERE, leader, party: vec![leader], strong: 1, since: 0, aim: sieges::Aim::Land });
        assert!(closes(&mut w, 1, 0, HERE) && blockaded(&w, HERE) && draws(&w, HERE) == 0.0);
        assert!(w.chronicle.last().unwrap().text.contains("closed the harbour"));
        assert!(closes(&mut w, 1, 0, HERE) && w.stats.naval.blockades == 1 && w.stats.naval.blockade_months == 2);
        w.month += 1;
        w.ships.clear();
        assert!(!closes(&mut w, 1, 0, HERE));
        assert!(!blockaded(&w, HERE) && draws(&w, HERE) == 1.0);
        moor(&mut w, 1, THERE, Hull::Galley);
        assert!(closes(&mut w, 1, 0, HERE));
        w.month += 3;
        assert!(!blockaded(&w, HERE), "only while they are there");
        // Those inside with galleys of their own may row out against them.
        let mut broken = 0;
        for seed in 0..60 {
            let mut w = world(seed);
            moor(&mut w, 1, THERE, Hull::Galley);
            for _ in 0..3 {
                moor(&mut w, 0, HERE, Hull::Galley);
            }
            for _ in 0..6 {
                let shut = closes(&mut w, 1, 0, HERE);
                assert_eq!(w.naval.closed.contains_key(&HERE), shut);
            }
            broken += w.stats.naval.broken;
        }
        assert!(broken > 5, "{broken}");
    }
}
