//! What a faith asks of strangers, and what it asks of its own. A preacher
//! goes where someone can take them in. A quarrel starts with someone still
//! keeping the old faith, and lasts only if others will keep the new one.

use crate::belief::{self, NO_FAITH};
use crate::culture::{FAITH, HARSHNESS, HEREDITARY, HIERARCHY, RICH_FOOD, TABOO};
use crate::genes::Trait;
use crate::maths::pick;
use crate::sim::{DeathCause, Sim, SimId};
use crate::statecraft::Regime;
use crate::world::{ChronicleKind, World, people, person};
use crate::{farm, household, intertribal, letters, missions, pantheon, publicworks, specialists, statecraft, tech, temple_politics, trade, writing};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// A journey is a change of home. For these months the stranger still has
/// preaching to do and the ruler remembers under what terms they came.
const MISSION_MONTHS: u32 = 60;
/// Give a congregation time to take root before another preacher makes the same journey.
const SEND_AGAIN: u32 = 120;
const TRAVEL_COST: f32 = 16.0;
const LEAST_ZEAL: f32 = 0.64;
const ESTABLISHED: u32 = 25 * 12;
const LEAST_FLOCK: usize = 12;
const HARD_FEELINGS: f32 = 0.30;

#[derive(Clone, Debug, Default)]
pub struct State {
    born_abroad: BTreeSet<SimId>,
    preachers: BTreeMap<SimId, Mission>,
    sent: BTreeMap<(u32, u32, u32), u32>,
    expelled_to: BTreeMap<SimId, u32>,
    branches: BTreeMap<u32, Doctrine>,
    adopted: BTreeMap<u32, (SimId, u32)>,
    gifts: BTreeMap<(u32, u32), f32>,
    disputes: BTreeSet<(u32, usize, bool, u32, u32)>,
}

#[derive(Clone, Copy, Debug)]
struct Mission {
    home: u32,
    host: u32,
    faith: u32,
    came: u32,
    judge: Option<SimId>,
    answer: Answer,
    defied: bool,
    won: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Answer {
    Welcome,
    #[default]
    Tolerate,
    Forbid,
    Expel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub sent: u32,
    pub converted_abroad: u32,
    pub expelled: u32,
    pub martyred: u32,
    pub arisen: u32,
    pub rulers: u32,
    pub contested: u32,
    pub holy_wars: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.universal_faiths && world.cfg.belief
}

pub(crate) fn born_abroad(world: &mut World, id: SimId) {
    world.heresies.born_abroad.insert(id);
}

/// Whether someone already has a calling that a chief can forbid.
pub(crate) fn preaches(world: &World, id: SimId) -> bool {
    on(world) && world.heresies.preachers.contains_key(&id)
}

fn universal(world: &World, faith: u32) -> bool {
    belief::info(world, faith).is_some_and(|f| f.from.is_some() || f.jealous || f.scripture.is_some())
}

fn can_send(world: &World, t: usize, s: &Sim) -> bool {
    s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribes[t].chief != Some(s.id)
        && world.month >= s.settled_until && !world.heresies.born_abroad.contains(&s.id)
        && !preaches(world, s.id) && !missions::preaches(world, s.id)
        && s.norms[FAITH] >= LEAST_ZEAL && universal(world, s.faith)
}

/// Road and market traffic opens places farther than the next tribe over.
/// Having a boat at either end lets a stranger ask for passage, but there must
/// still be a route the boats can take.
fn passage(world: &World, a: usize, b: usize, from: usize, to: usize) -> Option<(f32, bool)> {
    if !world.in_touch(a, b) {
        return None;
    }
    let boats = !world.land.joined(&[from], &[to]);
    if boats && !(world.can_reach(a, b) && tech::has_boats(world, a) || world.can_reach(b, a) && tech::has_boats(world, b)) {
        return None;
    }
    trade::route(world, from, to, 2.0, boats).and_then(|(path, cost)| {
        let road = path.iter().filter(|&&c| world.land.road[c] >= crate::land::ROAD).count();
        (cost <= TRAVEL_COST).then_some((cost, 2 * road >= path.len()))
    })
}

fn sponsor(world: &World, b: usize, faith: u32) -> Option<SimId> {
    let main = intertribal::main_camp(world, b);
    let welcome = |s: &Sim| s.t(Trait::Generosity) + 35.0 * pantheon::share(s, faith) + 35.0 * (Some(s.camp) == main) as u32 as f32;
    world.tribe_population(&world.tribes[b])
        .filter(|s| s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribes[b].cells.contains(&s.camp))
        .max_by(|a, b| welcome(a).total_cmp(&welcome(b)).then(b.id.cmp(&a.id))).map(|s| s.id)
}

fn depart(world: &mut World, a: usize, b: usize, id: SimId, host: SimId, cost: f32) {
    let (home, host_tribe, faith, cell) = (world.tribes[a].id, world.tribes[b].id, world.sim(id).faith, world.sim(host).camp);
    let first = world.stats.heresies.sent == 0;
    let was_priest = specialists::is_priest(world.sim(id));
    let family = intertribal::household(world, a, id);
    farm::leave_behind(world, a, &family);
    intertribal::resettle_household(world, a, b, &family, host);
    let unborn: Vec<_> = family.iter().filter_map(|&id| world.sim(id).carrying).collect();
    for m in family.into_iter().chain(unborn) {
        let s = world.sim_mut(m);
        (s.camp, s.tribe) = (cell, host_tribe);
    }
    let s = world.sim_mut(id);
    s.starvation += 0.02 * cost;
    if was_priest {
        s.role = Some(specialists::Role::Priest);
    }
    world.heresies.preachers.insert(id, Mission { home, host: host_tribe, faith, came: world.month, judge: None, answer: Answer::Tolerate, defied: false, won: 0 });
    world.heresies.sent.insert((home, host_tribe, faith), world.month);
    world.stats.heresies.sent += 1;
    let text = format!("{} left the {} to preach {} among the {}", person(id), people(home), pantheon::told(world, faith), people(host_tribe));
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 1 }, home, text);
}

fn send(world: &mut World, a: usize, merchants: &BTreeSet<(u32, u32)>) {
    let home = &world.tribes[a];
    if home.outcast.is_some() || world.heresies.preachers.values().any(|m| m.home == home.id) {
        return;
    }
    let mut flocks = BTreeMap::<u32, u32>::new();
    for s in world.tribe_population(home).filter(|s| s.alive && s.is_adult()) {
        *flocks.entry(s.faith).or_default() += 1;
    }
    let ready: Vec<_> = world.tribe_population(home)
        .filter(|s| home.cells.contains(&s.camp) && can_send(world, a, s) && flocks[&s.faith] >= 4)
        .map(|s| s.id).collect();
    if ready.is_empty() {
        return;
    }
    let id = ready[pick(&mut world.heresies_rng, ready.len())];
    let s = world.sim(id);
    let (from, faith, chance) = (s.camp, s.faith, 0.3 * belief::calling(s));
    if !world.heresies_rng.gen_bool(chance as f64) {
        return;
    }
    let neighbours = world.neighbouring_tribes(&home.cells, home.id);
    let mut ventures = Vec::new();
    for (b, t) in world.tribes.iter().enumerate() {
        let key = (home.id, t.id, faith);
        let trades = merchants.contains(&(home.id.min(t.id), home.id.max(t.id)));
        let near = neighbours.contains(&t.id);
        if b == a || t.cells.is_empty() || t.faith == faith || world.relation(home.id, t.id) < -0.6
            || world.heresies.sent.contains_key(&key) || !trades && !near && world.land.gap(&[from], &t.cells) > TRAVEL_COST
        {
            continue;
        }
        if let Some(host) = sponsor(world, b, faith)
            && let Some((cost, road)) = passage(world, a, b, from, world.sim(host).camp)
            && (trades || near || road)
        {
            ventures.push((b, host, cost));
        }
    }
    if !ventures.is_empty() {
        let (b, host, cost) = ventures[pick(&mut world.heresies_rng, ventures.len())];
        depart(world, a, b, id, host, cost);
    }
}

fn still_preaching(world: &World, id: SimId, m: Mission) -> bool {
    let s = world.sim(id);
    s.alive && !s.is_bound(world.month) && s.faith == pantheon::now(world, m.faith)
        && world.month < m.came + MISSION_MONTHS
}

fn retire(world: &mut World, id: SimId) {
    world.heresies.preachers.remove(&id);
    let s = world.sim(id);
    if specialists::is_priest(s) && s.retainer_of.is_none() {
        specialists::release(world, id);
    }
}

pub(crate) fn month(world: &mut World) {
    let ended: Vec<_> = world.heresies.preachers.iter().filter_map(|(&id, &m)| {
        let hosted = world.tribe_index(m.host).is_some_and(|t| world.tribes[t].members.contains(&id));
        (!hosted || !still_preaching(world, id, m)).then_some(id)
    }).collect();
    for id in ended {
        retire(world, id);
    }
    if !world.month.is_multiple_of(12) || world.month < ESTABLISHED {
        return;
    }
    world.heresies.sent.retain(|_, since| world.month < *since + SEND_AGAIN);
    let merchants = world.trade_contacts.iter().filter_map(|&(a, b)| {
        let (a, b) = (world.sim(a), world.sim(b));
        (a.alive && b.alive && a.tribe != b.tribe).then_some((a.tribe.min(b.tribe), a.tribe.max(b.tribe)))
    }).collect();
    for a in 0..world.tribes.len() {
        send(world, a, &merchants);
    }
}

fn response(world: &World, chief: SimId, m: Mission, followers: usize, grown: usize) -> Answer {
    let s = world.sim(chief);
    if s.faith == m.faith {
        return Answer::Welcome;
    }
    let mercy = 0.5 * s.t(Trait::Generosity) / 100.0 + 0.5 * (1.0 - world.tribe.customs[HARSHNESS]);
    let orthodoxy = s.norms[FAITH] * (0.45 + 0.55 * s.t(Trait::Tradition) / 100.0);
    let threat = 0.22 + 1.8 * followers as f32 / grown.max(1) as f32
        + if pantheon::jealous(world, s.faith) || rival(world, s.faith, m.faith) { 0.25 } else { 0.0 };
    let fear = orthodoxy + threat - 0.65 * mercy - 0.35 * world.relation(m.home, m.host);
    if fear >= 1.05 { Answer::Expel } else if fear >= 0.61 { Answer::Forbid }
    else if fear < 0.05 { Answer::Welcome } else { Answer::Tolerate }
}

fn following(world: &World, faith: u32) -> Vec<SimId> {
    world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && s.faith == faith).map(|s| s.id).collect()
}

/// Those with little stored or who go hungry may hear something in a faith
/// their better-fed neighbours pass by. The book can speak across tongues.
fn hears(world: &World, s: &Sim, preacher: SimId, faith: u32, taught: u32) -> f32 {
    let hearth = world.sim(household::owner(world, s.id));
    let poor = 1.0 / (1.0 + (hearth.store + hearth.grain).max(0.0) / 3.0);
    let hungry = s.starvation.clamp(0.0, 1.0);
    let bound = s.is_bound(world.month) as u32 as f32;
    let outcast = world.tribe.outcast.is_some() || s.patron.is_none() && s.beaten_until > world.month;
    let reads = letters::on(world) && writing::literate(s) && belief::info(world, faith).is_some_and(|f| f.scripture.is_some());
    let words = if !world.cfg.tongues || s.tongue == world.sim(preacher).tongue || reads { 1.0 } else { (0.35 + taught as f32 * 0.02).min(0.9) };
    (0.3 + 0.5 * poor + 0.55 * hungry + 0.6 * bound + 0.4 * outcast as u32 as f32 + 0.65 * reads as u32 as f32)
        * words * belief::pliant(s) * belief::resonance(world, s, faith)
}

fn hearers(world: &World, preacher: SimId, m: Mission) -> Vec<(SimId, f32)> {
    let cell = world.sim(preacher).camp;
    world.tribe_population(&world.tribe)
        .filter(|s| s.alive && s.is_adult() && s.camp == cell && !crate::living::is(world, s.id) && s.faith != m.faith && world.tribe.chief != Some(s.id) && !specialists::is_priest(s) && !preaches(world, s.id))
        .map(|s| (s.id, hears(world, s, preacher, m.faith, world.month - m.came))).collect()
}

fn hear(world: &mut World, preacher: SimId, m: Mission) {
    let all = hearers(world, preacher, m);
    if all.is_empty() {
        return;
    }
    let mut lot = world.heresies_rng.gen_range(0.0..all.iter().map(|x| x.1).sum::<f32>());
    let listener = all.iter().find(|&&(_, weight)| {
        lot -= weight;
        lot <= 0.0
    }).unwrap_or(&all[all.len() - 1]);
    let (id, draws) = *listener;
    let welcome = match m.answer { Answer::Welcome => 1.25, Answer::Tolerate => 1.0, _ => 0.6 };
    let zeal = world.sim(preacher).norms[FAITH];
    if !world.heresies_rng.gen_bool((0.40 * draws * welcome * zeal * letters::held_fast(world, world.sim(id))).min(1.0) as f64) {
        return;
    }
    pantheon::follow(world, id, m.faith);
    world.stats.belief.spread_abroad += 1;
    world.stats.heresies.converted_abroad += 1;
    let won = &mut world.heresies.preachers.get_mut(&preacher).expect("preaching here").won;
    *won += 1;
    if *won == 1 || *won == 5 {
        let readers = if *won == 1 { format!("{} was the first", person(id)) } else { "Five people had come".into() };
        let text = format!("{readers} among the {} to keep {} after hearing {}", people(m.host), pantheon::told(world, m.faith), person(preacher));
        world.chronicle(ChronicleKind::Tribe, 2, m.host, text);
    }
}

fn driven_out(world: &mut World, id: SimId, m: Mission, chief: SimId, killed: bool) {
    retire(world, id);
    world.stats.belief.persecutions += 1;
    pantheon::leaned_on(world, chief, id);
    if killed {
        world.stats.heresies.martyred += 1;
        world.kill_by(id, DeathCause::Punishment, Some(chief), Some(format!("for preaching {} after being told to be silent", pantheon::told(world, m.faith))));
    } else {
        world.stats.heresies.expelled += 1;
        world.heresies.expelled_to.insert(id, m.home);
        if !world.exiles.iter().any(|x| x.0 == id) {
            world.exiles.push((id, m.host));
        }
    }
    world.shift_relation(m.home, m.host, if killed { -HARD_FEELINGS } else { -0.12 });
    let mut kept = 0;
    for f in following(world, m.faith).into_iter().filter(|&f| f != id && f != chief) {
        let zeal = world.sim(f).norms[FAITH];
        if world.heresies_rng.gen_bool(zeal.clamp(0.0, 1.0) as f64) {
            let s = world.sim_mut(f);
            s.norms[FAITH] = (zeal + if killed { 0.18 } else { 0.08 }).min(1.0);
            s.grievance += 0.2 * zeal;
            kept += 1;
        }
    }
    let preacher = person(id);
    let action = if killed { format!("put {preacher} to death") } else { format!("drove {preacher} out") };
    let held = if kept > 0 { format!(". {kept} who had listened swore to hold to the faith all the more") } else { String::new() };
    let text = format!("{} {action} for preaching {} among the {}{held}", person(chief), pantheon::told(world, m.faith), people(m.host));
    world.chronicle(ChronicleKind::Leadership, 3, m.host, text);
}

pub(crate) fn exile_home(world: &mut World, id: SimId) -> Option<u32> {
    world.heresies.expelled_to.remove(&id)
}

pub(crate) fn return_home(world: &World, from: usize, home: u32, id: SimId) -> Option<(usize, SimId)> {
    let b = world.tribe_index(home)?;
    let host = sponsor(world, b, world.sim(id).faith)?;
    passage(world, from, b, world.sim(id).camp, world.sim(host).camp)?;
    Some((b, host))
}

/// Chief and preacher see one another before the usual persecution of subjects.
fn before_the_chief(world: &mut World, id: SimId, mut m: Mission) {
    let chief = world.tribe.chief.filter(|&c| c != id && world.sim(c).alive);
    let due = chief != m.judge || (world.month - m.came).is_multiple_of(3);
    if let Some(c) = chief {
        if due {
            let grown = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult()).count();
            let answer = response(world, c, m, following(world, m.faith).len().saturating_sub(1), grown);
            if answer == Answer::Expel {
                driven_out(world, id, m, c, false);
                return;
            }
            if answer == Answer::Forbid && (m.judge != chief || m.answer != answer) {
                let text = format!("{} told {} to leave off preaching among the {}", person(c), person(id), people(m.host));
                world.chronicle(ChronicleKind::Leadership, 1, m.host, text);
            }
            if chief != m.judge || answer != Answer::Forbid {
                m.defied = false;
            }
            (m.judge, m.answer) = (chief, answer);
        }
        let devotion = world.sim(c).norms[FAITH];
        let harshness = world.tribe.customs[HARSHNESS];
        if m.defied && world.sim(c).faith != NO_FAITH && world.sim(c).faith != m.faith
            && world.tribe.outcast.is_none() && devotion >= 0.38 && harshness >= 0.33
            && world.heresies_rng.gen_bool((0.40 * harshness * devotion) as f64)
        {
            driven_out(world, id, m, c, true);
            return;
        }
    } else {
        (m.judge, m.answer, m.defied) = (None, Answer::Tolerate, false);
    }
    if m.answer == Answer::Forbid {
        let s = world.sim(id);
        let devotion = s.norms[FAITH];
        let resolve = devotion * (0.12 + 0.9 * (devotion - LEAST_ZEAL).max(0.0))
            * (0.5 + 0.5 * s.t(Trait::Tradition) / 100.0);
        if !world.heresies_rng.gen_bool(resolve as f64) {
            world.heresies.preachers.insert(id, m);
            return;
        }
        m.defied = true;
    }
    world.heresies.preachers.insert(id, m);
    hear(world, id, m);
}

// ---- Those who keep the old faith differently ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doctrine {
    Plain,
    Equal,
    Free,
    Strict,
    /// A people's own way of keeping a faith that it kept long apart (see `speciation`).
    Regional,
}

impl Doctrine {
    const ALL: [Self; 4] = [Self::Plain, Self::Equal, Self::Free, Self::Strict];

    fn teaching(self) -> (usize, f32) {
        match self {
            Self::Plain => (RICH_FOOD, 0.04),
            Self::Equal => (HIERARCHY, 0.04),
            Self::Free => (HEREDITARY, 0.0),
            Self::Strict => (TABOO, 0.96),
            Self::Regional => unreachable!("nobody preaches a regional church"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Plain => "the Plain Table",
            Self::Equal => "the Common Bench",
            Self::Free => "the Freeborn",
            Self::Strict => "the Unbroken Rule",
            Self::Regional => "the Rite",
        }
    }

    fn cause(self) -> &'static str {
        match self {
            Self::Plain => "the riches kept by those who taught restraint",
            Self::Equal => "the high seats kept for those of good birth",
            Self::Free => "the bondage of children at birth",
            Self::Strict => "how loosely the old taboos were kept",
            Self::Regional => unreachable!("nobody preaches a regional church"),
        }
    }
}

/// A branch that is a people's own way of keeping its faith, a rival to the
/// faith it came from wherever the two meet.
pub(crate) fn regional(world: &mut World, faith: u32) {
    if on(world) {
        world.heresies.branches.insert(faith, Doctrine::Regional);
    }
}

pub(crate) fn name(world: &World, faith: u32) -> Option<String> {
    if !on(world) {
        return None;
    }
    let doctrine = world.heresies.branches.get(&faith)?;
    let origin = belief::info(world, faith)?.tribe;
    let people = world.lineage.iter().find(|l| l.id == origin).map_or("outcasts", |l| l.name.as_str());
    Some(format!("{} of the {people}", doctrine.name()))
}

pub(crate) fn told(world: &World, faith: u32) -> Option<String> {
    if !on(world) {
        return None;
    }
    let doctrine = world.heresies.branches.get(&faith)?;
    Some(format!("{} of the {}", doctrine.name(), people(belief::info(world, faith)?.tribe)))
}

/// Both branches may be old enough that neither remembers the first breach.
pub(crate) fn rival(world: &World, a: u32, b: u32) -> bool {
    if !on(world) || a == b || a == NO_FAITH || b == NO_FAITH {
        return false;
    }
    root(world, a) == root(world, b)
}

fn root(world: &World, mut faith: u32) -> u32 {
    let mut seen = Vec::new();
    while world.heresies.branches.contains_key(&faith) {
        seen.push(faith);
        let Some(parent) = belief::info(world, faith).and_then(|f| f.from) else { break };
        let parent = pantheon::now(world, parent);
        if let Some(pos) = seen.iter().position(|&id| id == parent) {
            return seen[pos..].iter().copied().min().unwrap_or(faith);
        }
        faith = parent;
    }
    faith
}

/// A ruler who took a side can put it at the head as long as they hold the seat.
pub(crate) fn at_the_head(world: &World) -> Option<u32> {
    if !on(world) {
        return None;
    }
    let &(chief, faith) = world.heresies.adopted.get(&world.tribe.id)?;
    (world.tribe.chief == Some(chief) && world.sim(chief).alive && world.sim(chief).faith == faith).then_some(faith)
}

/// Gifts and tithes that have come in lately, measured in food where they were given.
pub(crate) fn given(world: &mut World, tribe: u32, faith: u32, food: f32) {
    *world.heresies.gifts.entry((tribe, faith)).or_default() += food;
}

fn strain(world: &World, parent: u32, flock: usize, written: bool) -> f32 {
    let temple = statecraft::on(world) && world.tribe.state.regime == Regime::Temple;
    let wealth = temple_wealth(world, parent);
    let gifts = world.heresies.gifts.get(&(world.tribe.id, parent)).copied().unwrap_or(0.0);
    let dues = if temple { statecraft::dues(world) - 1.0 } else { 0.0 };
    let rich = (wealth + gifts) / (3.0 * flock as f32);
    let gini = specialists::tribe_gini(world, &world.tribe.members);
    let wider = world.tribes.iter().any(|t| t.faith == parent || pantheon::held(t, parent) >= pantheon::THEIRS);
    (rich.min(1.0) + 1.6 * (gini - 0.35).max(0.0) + 2.0 * dues
        + 0.2 * written as u32 as f32 + 0.15 * wider as u32 as f32).min(2.0)
}

fn temple_wealth(world: &World, faith: u32) -> f32 {
    let chest: f32 = world.public_works.all.iter()
        .filter(|w| w.kind == publicworks::Kind::Temple && w.tribe == world.tribe.id && w.faith == faith)
        .map(|w| publicworks::worth(world, w)).sum();
    let privileged = world.tribe_population(&world.tribe)
        .filter(|s| s.faith == faith && temple_politics::exempt(world, s.id))
        .map(|s| 1.0 + s.store.max(0.0)).sum::<f32>();
    chest + privileged
}

fn dispute(world: &World, s: &Sim, old: &belief::FaithInfo, open: &[usize]) -> Option<(Doctrine, f32)> {
    let views = belief::wants(world, s);
    Doctrine::ALL.into_iter().filter_map(|d| {
        let (k, proposed) = d.teaching();
        if !open.contains(&k) {
            return None;
        }
        let stood = old.tenets[k].unwrap_or(world.tribe.customs[k]);
        let difference = (stood - proposed).abs();
        let agrees = (views[k] - stood).abs() - (views[k] - proposed).abs();
        let sore = s.grievance.clamp(0.0, 1.0);
        let weighs = difference * (agrees + 0.25 * sore);
        (difference >= 0.25 && weighs > 0.06).then_some((d, weighs))
    }).max_by(|a, b| a.1.total_cmp(&b.1))
}

fn break_away(world: &mut World, prophet: SimId, parent: u32, doctrine: Doctrine, flock: &[SimId]) {
    let old = belief::info(world, parent).expect("faith of the flock");
    let (k, stance) = doctrine.teaching();
    let mut tenets = old.tenets;
    tenets[k] = Some(stance);
    let existing = world.heresies.branches.iter().find_map(|(&id, &d)| {
        (d == doctrine && belief::info(world, id).is_some_and(|f| f.merged.is_none() && f.from.is_some_and(|p| pantheon::now(world, p) == parent))).then_some(id)
    });
    let new = existing.unwrap_or_else(|| {
        let new = belief::doctrinal_branch(world, parent, tenets);
        world.heresies.branches.insert(new, doctrine);
        world.stats.heresies.arisen += 1;
        new
    });
    let tribe = world.tribe.id;
    let over = if world.faiths[new as usize - 1].scripture.is_none() { letters::schism(world, prophet, parent, new) } else { "" };
    pantheon::follow(world, prophet, new);
    let mut sided = 0;
    for &id in flock {
        let s = world.sim(id);
        if id == prophet || crate::living::is(world, id) || world.tribe.chief == Some(id) || specialists::is_priest(s) || preaches(world, id) || missions::preaches(world, id) {
            continue;
        }
        let view = belief::wants(world, s)[k];
        let affinity = (view - world.faiths[parent as usize - 1].tenets[k].unwrap_or(world.tribe.customs[k])).abs() - (view - stance).abs();
        let ties = s.patron == Some(prophet) || crate::social::close_kin(s, world.sim(prophet));
        let chance = (0.09 + 0.35 * affinity + 0.21 * ties as u32 as f32) * (0.5 + 0.5 * s.norms[FAITH]);
        if world.heresies_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            pantheon::follow(world, id, new);
            sided += 1;
        }
    }
    pantheon::broke(world, new);
    if existing.is_none() || sided >= 2 {
        let who = match sided {
            0 => person(prophet),
            1 => format!("{} and one other", person(prophet)),
            n => format!("{} and {n} others", person(prophet)),
        };
        let text = format!("{who} among the {} broke with {}{over}, speaking against {}. They took up {}",
            people(tribe), pantheon::told(world, parent), doctrine.cause(), pantheon::told(world, new));
        world.chronicle(ChronicleKind::Tribe, 3, tribe, text);
    }
}

fn split(world: &mut World) {
    let parent = world.tribe.faith;
    let Some(old) = belief::info(world, parent).filter(|f| world.month >= f.founded + ESTABLISHED) else { return };
    let written = letters::on(world) && old.scripture.is_some();
    let flock = following(world, parent);
    if flock.len() < LEAST_FLOCK {
        return;
    }
    let burden = strain(world, parent, flock.len(), written);
    if burden < 0.28 {
        return;
    }
    let open = belief::open_customs(world);
    let candidate = flock.iter().copied().filter_map(|id| {
        let s = world.sim(id);
        if crate::living::is(world, id) || s.norms[FAITH] < belief::DEVOUT || s.is_bound(world.month) || world.tribe.chief == Some(id)
            || preaches(world, id) || missions::preaches(world, id)
        {
            return None;
        }
        let (d, sore) = dispute(world, s, old, &open)?;
        let heard = belief::calling(s) + if specialists::is_priest(s) || written && writing::literate(s) { 0.35 } else { 0.0 };
        Some((id, d, sore * heard))
    }).max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)));
    if let Some((prophet, doctrine, sore)) = candidate
        && world.heresies_rng.gen_bool((0.26 * burden * sore).min(1.0) as f64)
    {
        break_away(world, prophet, parent, doctrine, &flock);
    }
}

fn temples(world: &World, faith: u32) -> impl Iterator<Item = (usize, usize)> + '_ {
    world.public_works.all.iter().enumerate().filter(move |(_, w)| {
        w.tribe == world.tribe.id && w.kind == publicworks::Kind::Temple && w.done.is_some() && w.state > 0.0 && w.faith == faith
    }).map(|(i, w)| (i, w.cell))
}

fn draw_to(world: &World, s: &Sim, faith: u32) -> f32 {
    let views = belief::wants(world, s);
    let Some(f) = belief::info(world, faith) else { return 0.0 };
    let (sum, count) = f.tenets.iter().enumerate().fold((0.0, 0), |(sum, n), (k, t)| {
        if let Some(t) = t { (sum + (views[k] - t).abs(), n + 1) } else { (sum, n) }
    });
    1.0 - sum / count.max(1) as f32
}

/// Monuments with people of both branches at their foot become disputed.
/// Royal patronage can take a site over if the new faith has enough hands
/// there, and the priest of the old rites will not give it up lightly.
fn sites(world: &mut World, chief: Option<SimId>, old: u32, new: u32) -> u32 {
    let old_priest = belief::priest_of(world, &world.tribe, old);
    let new_priest = belief::priest_of(world, &world.tribe, new);
    let old_sites: Vec<_> = world.tribe.cells.iter().copied()
        .filter(|&c| world.land.monument[c].is_some_and(|m| m.raised && m.faith == old)).collect();
    let old_temples: Vec<_> = temples(world, old).collect();
    let patronage = |faith| chief.filter(|&c| world.sim(c).faith == faith)
        .map_or(0.0, |c| 0.45 + world.sim(c).norms[FAITH]);
    let mut claim = BTreeMap::new();
    for c in old_sites.iter().copied().chain(old_temples.iter().map(|&(_, c)| c)) {
        claim.entry(c).or_insert_with(|| {
            let (mut theirs, mut ours) = (patronage(old), patronage(new));
            let (mut keepers, mut claimants) = (0, 0);
            for s in world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && s.camp == c) {
                if s.faith == old {
                    keepers += 1;
                    theirs += s.norms[FAITH] * if old_priest == Some(s.id) { 3.0 } else { 1.0 };
                } else if s.faith == new {
                    claimants += 1;
                    ours += s.norms[FAITH] * if new_priest == Some(s.id) { 3.0 } else { 1.0 };
                }
            }
            (claimants > 0 && ours > theirs && ours >= 1.0, claimants > 0 && keepers > 0)
        });
    }
    let mut taken = 0;
    let (tribe, low, high) = (world.tribe.id, old.min(new), old.max(new));
    let mut record = |cell, temple, disputed| {
        if disputed && world.heresies.disputes.insert((tribe, cell, temple, low, high)) {
            world.stats.heresies.contested += 1;
        }
    };
    for c in old_sites {
        let (ours, disputed) = claim[&c];
        record(c, false, disputed);
        if ours && let Some(m) = &mut world.land.monument[c] {
            m.faith = new;
            taken += 1;
        }
    }
    for (i, c) in old_temples {
        let (ours, disputed) = claim[&c];
        record(c, true, disputed);
        if ours {
            world.public_works.all[i].faith = new;
            taken += 1;
        }
    }
    taken
}

fn crown(world: &mut World, chief: SimId, faith: u32) {
    let (old, tribe) = (world.sim(chief).faith, world.tribe.id);
    temple_politics::new_faith(world, chief, old);
    pantheon::follow(world, chief, faith);
    world.tribe.faith = faith;
    pantheon::count(world);
    world.heresies.adopted.insert(tribe, (chief, faith));
    world.stats.heresies.rulers += 1;
    let text = format!("{} put {} at the head of the {} in place of {}", person(chief), pantheon::told(world, faith), people(tribe), pantheon::told(world, old));
    world.chronicle(ChronicleKind::Leadership, 3, tribe, text);
}

fn services(world: &World, faith: u32) -> f32 {
    publicworks::gathers(world, world.tribe.id, faith)
        + if belief::priest_of(world, &world.tribe, faith).is_some() { 0.15 } else { 0.0 }
}

fn compete(world: &mut World) {
    let mut sides = BTreeMap::<u32, u32>::new();
    for s in world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult()) {
        *sides.entry(s.faith).or_default() += 1;
    }
    let grown = sides.values().sum::<u32>().max(1) as f32;
    sides.retain(|&f, _| f != NO_FAITH);
    let mut rivals = BTreeMap::<u32, Vec<u32>>::new();
    for &a in sides.keys() {
        for &b in sides.range((std::ops::Bound::Excluded(a), std::ops::Bound::Unbounded)).map(|(f, _)| f) {
            if rival(world, a, b) {
                rivals.entry(a).or_default().push(b);
                rivals.entry(b).or_default().push(a);
            }
        }
    }
    if rivals.is_empty() {
        return;
    }
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    if world.month.is_multiple_of(12) {
        if let Some(c) = chief {
            let s = world.sim(c);
            let keeps = s.norms[FAITH] * s.t(Trait::Tradition) / 100.0;
            let ambition = s.t(Trait::Ambition) / 100.0;
            let chance = |f| {
                let share = sides[&f] as f32 / grown;
                let convinced = draw_to(world, s, f) - draw_to(world, s, s.faith);
                (share * (0.9 + ambition) + convinced + services(world, f) - 0.25 * keeps).clamp(0.0, 1.0) * 0.35
            };
            let choice = rivals.keys().copied().filter(|&f| f != s.faith && sides[&f] >= 3)
                .map(|f| (f, chance(f))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
            if let Some((faith, chance)) = choice
                && !crate::living::is(world, c) && world.heresies_rng.gen_bool(chance as f64)
            {
                crown(world, c, faith);
            }
        }
        for (&old, challengers) in &rivals {
            for &new in challengers {
                let taken = sites(world, chief, old, new);
                if taken > 0 {
                    let text = format!("Worshippers of {} among the {} took over {taken} holy places where {} had been kept",
                        pantheon::told(world, new), people(world.tribe.id), pantheon::told(world, old));
                    world.chronicle(ChronicleKind::Tribe, 2, world.tribe.id, text);
                }
            }
        }
    }
    let can_hear: Vec<_> = world.tribe_population(&world.tribe)
        .filter(|s| s.alive && s.is_adult() && chief != Some(s.id) && !crate::living::is(world, s.id) && rivals.contains_key(&s.faith)
            && !specialists::is_priest(s) && !preaches(world, s.id) && !missions::preaches(world, s.id))
        .map(|s| s.id).collect();
    if can_hear.is_empty() {
        return;
    }
    let id = can_hear[pick(&mut world.heresies_rng, can_hear.len())];
    let s = world.sim(id);
    let ruler = belief::persecutor(world).map(|(_, faith, _)| faith);
    let choice = rivals[&s.faith].iter().copied().map(|other| {
        let support = sides[&other] as f32 / grown;
        let doctrine = draw_to(world, s, other) - draw_to(world, s, s.faith);
        let wary = if ruler.is_some_and(|f| f != other) { 0.5 } else { 1.0 };
        let chance = (0.34 * support + doctrine + services(world, other)).max(0.0) * belief::pliant(s) * wary;
        (other, chance.min(1.0))
    }).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    if let Some((other, chance)) = choice
        && world.heresies_rng.gen_bool(chance as f64)
    {
        pantheon::follow(world, id, other);
        world.stats.belief.conversions += 1;
    }
}

pub(crate) fn before_persecution(world: &mut World) {
    let host = world.tribe.id;
    let arrived: Vec<_> = world.heresies.preachers.iter().filter(|&(_, m)| m.host == host).map(|(&id, &m)| (id, m)).collect();
    for (id, m) in arrived {
        if world.tribe.members.contains(&id) && still_preaching(world, id, m) {
            before_the_chief(world, id, m);
        } else {
            retire(world, id);
        }
    }
    if world.tribe.outcast.is_some() {
        return;
    }
    if world.month.is_multiple_of(12) {
        split(world);
    }
    if !world.heresies.branches.is_empty() {
        compete(world);
    }
}

/// A grievance has to be held by people close enough to know about it.
pub(crate) fn between_peoples(world: &mut World) {
    if !world.month.is_multiple_of(12) {
        return;
    }
    world.heresies.gifts.retain(|_, food| {
        *food *= 0.5;
        *food > 0.05
    });
    world.heresies.adopted.retain(|&tribe, &mut (chief, faith)| {
        world.tribes.iter().any(|t| t.id == tribe && t.chief == Some(chief))
            && world.sims[chief as usize].alive && world.sims[chief as usize].faith == faith
    });
    if world.heresies.branches.is_empty() {
        return;
    }
    let mut kin = Vec::new();
    for (a, t) in world.tribes.iter().enumerate().filter(|(_, t)| t.outcast.is_none()) {
        for (b, o) in world.tribes.iter().enumerate().skip(a + 1).filter(|(_, o)| o.outcast.is_none()) {
            if rival(world, t.faith, o.faith) && world.in_touch(a, b) && world.land.gap(&t.cells, &o.cells) <= 4.0 {
                let zeal = (t.customs[FAITH] + o.customs[FAITH]) / 2.0;
                kin.push((t.id, o.id, zeal));
            }
        }
    }
    for (a, b, zeal) in kin {
        world.shift_relation(a, b, -0.06 * zeal);
    }
}

pub(crate) fn renamed(world: &mut World, old: u32, new: u32) {
    for m in world.heresies.preachers.values_mut().filter(|m| m.faith == old) {
        m.faith = new;
    }
    for (_, faith) in world.heresies.adopted.values_mut().filter(|(_, f)| *f == old) {
        *faith = new;
    }
    for ((tribe, faith), food) in std::mem::take(&mut world.heresies.gifts) {
        given(world, tribe, if faith == old { new } else { faith }, food);
    }
    let rename = |faith| if faith == old { new } else { faith };
    for ((home, host, faith), since) in std::mem::take(&mut world.heresies.sent) {
        let kept = world.heresies.sent.entry((home, host, rename(faith))).or_insert(since);
        *kept = (*kept).max(since);
    }
    world.heresies.disputes = std::mem::take(&mut world.heresies.disputes).into_iter()
        .filter_map(|(tribe, cell, temple, a, b)| {
            let (a, b) = (rename(a), rename(b));
            (a != b).then_some((tribe, cell, temple, a.min(b), a.max(b)))
        }).collect();
}

pub(crate) fn war(world: &mut World, a: usize, b: usize) -> Option<String> {
    let (ours, theirs) = (&world.tribes[a], &world.tribes[b]);
    if !rival(world, ours.faith, theirs.faith) {
        return None;
    }
    world.stats.heresies.holy_wars += 1;
    Some(format!(". The {} called it a holy war over the old faith, for {} against {}", people(ours.id), pantheon::told(world, ours.faith), pantheon::told(world, theirs.faith)))
}

pub(crate) const CSV_HEAD: &str = ",island_missionaries,mission_converts_abroad,mission_expelled,mission_martyred,doctrinal_heresies,sectarian_rulers,sectarian_sites_contested,sectarian_holy_wars";

impl Tally {
    fn counts(self) -> [u32; 8] {
        [self.sent, self.converted_abroad, self.expelled, self.martyred, self.arisen, self.rulers, self.contested, self.holy_wars]
    }

    pub(crate) fn csv(self) -> String {
        let [sent, converts, expelled, martyred, arisen, rulers, contested, wars] = self.counts();
        format!(",{sent},{converts},{expelled},{martyred},{arisen},{rulers},{contested},{wars}")
    }
}

pub(crate) fn line(world: &World) -> String {
    let [sent, converts, expelled, martyred, arisen, rulers, contested, wars] = world.stats.heresies.counts();
    format!("Heresies & missions: {sent} island preachers, {converts} converts abroad, {expelled} expelled and {martyred} martyred; {arisen} rival branches, {rulers} rulers converted, {contested} holy places disputed and {wars} sectarian holy wars")
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let state = &world.heresies;
    if !state.born_abroad.is_empty() {
        mix(state.born_abroad.len() as u32);
        state.born_abroad.iter().copied().for_each(&mut mix);
    }
    if !state.gifts.is_empty() {
        mix(state.gifts.len() as u32);
        for (&(tribe, faith), &food) in &state.gifts {
            [tribe, faith, food.to_bits()].into_iter().for_each(&mut mix);
        }
    }
    // Empty faiths and missions leave no mark.
    if world.stats.heresies != Tally::default() {
        world.stats.heresies.counts().into_iter().for_each(&mut mix);
        for (&id, m) in &state.preachers {
            [id, m.home, m.host, m.faith, m.came, m.judge.unwrap_or(u32::MAX), m.answer as u32, m.defied as u32, m.won].into_iter().for_each(&mut mix);
        }
        for (&id, &d) in &state.branches {
            let f = &world.faiths[id as usize - 1];
            [id, d as u32, f.tribe, f.from.unwrap_or(0), f.founded].into_iter().for_each(&mut mix);
        }
        for (&tribe, &(chief, faith)) in &state.adopted {
            [tribe, chief, faith].into_iter().for_each(&mut mix);
        }
        for &(tribe, cell, temple, a, b) in &state.disputes {
            [tribe, cell as u32, temple as u32, a, b].into_iter().for_each(&mut mix);
        }
        for (&(home, host, faith), &since) in &state.sent {
            [home, host, faith, since].into_iter().for_each(&mut mix);
        }
        for s in world.population().filter(|s| state.branches.contains_key(&s.faith)) {
            [s.id, s.faith, s.norms[FAITH].to_bits()].into_iter().for_each(&mut mix);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief::Monument;
    use crate::world::Config;

    fn two_peoples() -> World {
        let cfg = Config { grid: 8, starting_population: 16, founding_tribes: 2, belief: true, universal_faiths: true, ..Config::bare() };
        let mut w = World::new(cfg, 42);
        w.month = ESTABLISHED;
        for t in 0..2 {
            let (faith, tribe, cell) = (w.tribes[t].faith, w.tribes[t].id, w.tribes[t].cells[0]);
            w.tribes[t].chief = None;
            w.tribes[t].customs[FAITH] = 0.8;
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.age, s.tribe, s.camp, s.faith, s.tongue, s.knows) = (400, tribe, cell, faith, t as u8, 0);
                (s.store, s.grain, s.starvation, s.norms[FAITH]) = (4.0, 0.0, -0.5, 0.45);
            }
        }
        w
    }

    fn scripture(w: &mut World) -> u32 {
        (w.cfg.letters, w.cfg.writing) = (true, true);
        let faith = w.tribes[0].faith;
        w.faiths[faith as usize - 1].scripture = Some(24);
        faith
    }

    fn arriving(w: &mut World) -> (SimId, u32) {
        let faith = scripture(w);
        let preacher = w.tribes[0].members[0];
        let host = w.tribes[1].members[0];
        w.sim_mut(preacher).norms[FAITH] = 0.85;
        depart(w, 0, 1, preacher, host, 1.0);
        w.activate(1);
        (preacher, faith)
    }

    #[test]
    fn an_island_preacher_needs_a_passage_and_goes_to_live_across_the_strait() {
        let mut w = two_peoples();
        scripture(&mut w);
        crate::terrain::tests::lay(&mut w, crate::terrain::tests::strait());
        for (t, cell) in [(0, 2), (1, 4)] {
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = w.tribes[t].id;
            for id in w.tribes[t].members.clone() {
                w.sim_mut(id).camp = cell;
            }
        }
        let preacher = w.tribes[0].members[0];
        w.sim_mut(preacher).norms[FAITH] = 0.95;
        let links = BTreeSet::from([(w.tribes[0].id, w.tribes[1].id)]);
        assert!(!w.in_touch(0, 1));
        for _ in 0..64 {
            send(&mut w, 0, &links);
        }
        assert_eq!(w.stats.heresies.sent, 0);
        for id in w.tribes[1].members.clone() {
            w.sim_mut(id).knows = tech::with(&[tech::Tech::Boats]);
        }
        assert!(!w.can_reach(0, 1) && w.in_touch(0, 1));
        assert!(passage(&w, 0, 1, 2, 4).is_some());
        born_abroad(&mut w, preacher);
        assert!(!can_send(&w, 0, w.sim(preacher)));
        w.heresies.born_abroad.remove(&preacher);
        for _ in 0..64 {
            send(&mut w, 0, &links);
        }
        assert_eq!(w.stats.heresies.sent, 1);
        assert!(!w.tribes[0].members.contains(&preacher) && w.tribes[1].members.contains(&preacher));
        assert_eq!(w.sim(preacher).camp, 4);
        assert_ne!(w.sim(preacher).tongue, w.sim(w.tribes[1].members[0]).tongue);
        assert!(w.chronicle.iter().any(|e| e.text.contains("left the") && e.text.contains("to preach")));
    }

    #[test]
    fn the_poor_bound_and_readers_hear_and_join_a_foreign_minority() {
        let mut w = two_peoples();
        w.cfg.tongues = true;
        let (preacher, faith) = arriving(&mut w);
        let listeners = w.tribe.members.clone();
        let (poor, bound, literate, comfortable) = (listeners[0], listeners[1], listeners[2], listeners[3]);
        for &id in &listeners[..4] {
            let s = w.sim_mut(id);
            (s.patron, s.store, s.norms) = (None, 15.0, [0.5; crate::culture::COUNT]);
            s.traits.set(Trait::Tradition, 50.0);
        }
        w.sim_mut(poor).store = 0.0;
        w.sim_mut(poor).starvation = 0.9;
        w.sim_mut(bound).bound_until = w.month + MISSION_MONTHS;
        w.sim_mut(literate).knows = tech::with(&[tech::Tech::Writing]);
        for id in [poor, bound, literate] {
            assert!(hears(&w, w.sim(id), preacher, faith, 0) > hears(&w, w.sim(comfortable), preacher, faith, 0));
        }
        let outsiders: BTreeSet<_> = listeners[4..].iter().copied().filter(|&id| id != preacher).collect();
        for id in outsiders {
            w.sim_mut(id).camp = crate::camp::NO_CAMP;
        }
        for _ in 0..256 {
            let m = w.heresies.preachers[&preacher];
            hear(&mut w, preacher, m);
        }
        assert!([poor, bound, literate].into_iter().all(|id| w.sim(id).faith == faith));
        assert_eq!(w.stats.heresies.converted_abroad, 4);
        assert_ne!(w.tribe.faith, faith);
    }

    fn received_by_a_chief() -> (World, SimId, u32, SimId, SimId) {
        let mut w = two_peoples();
        let (preacher, faith) = arriving(&mut w);
        let (chief, follower) = (w.tribe.members[0], w.tribe.members[1]);
        w.tribe.chief = Some(chief);
        w.tribe.customs[HARSHNESS] = 0.6;
        let s = w.sim_mut(chief);
        s.traits.set(Trait::Tradition, 100.0);
        s.traits.set(Trait::Generosity, 30.0);
        s.norms[FAITH] = 0.4;
        (w, preacher, faith, chief, follower)
    }

    #[test]
    fn rulers_give_terms_and_the_devout_remember_the_preacher() {
        let (mut w, preacher, faith, chief, follower) = received_by_a_chief();
        belief::persecution_stage(&mut w);
        assert_eq!(w.heresies.preachers[&preacher].answer, Answer::Tolerate);
        w.sim_mut(chief).faith = faith;
        w.month += 3;
        belief::persecution_stage(&mut w);
        assert_eq!(w.heresies.preachers[&preacher].answer, Answer::Welcome);
        w.sim_mut(chief).faith = w.tribe.faith;
        w.sim_mut(chief).norms[FAITH] = 0.66;
        w.sim_mut(preacher).norms[FAITH] = 1.0;
        for id in w.tribe.members.clone().into_iter().filter(|&id| id != preacher && id != chief && id != follower) {
            w.sim_mut(id).camp = crate::camp::NO_CAMP;
        }
        w.sim_mut(follower).faith = faith;
        w.sim_mut(follower).norms[FAITH] = 1.0;
        w.month += 3;
        belief::persecution_stage(&mut w);
        assert_eq!(w.heresies.preachers[&preacher].answer, Answer::Forbid);
        assert!(w.chronicle.iter().any(|e| e.text.contains("leave off preaching")));
        let mission = w.heresies.preachers[&preacher];
        for _ in 0..MISSION_MONTHS - 7 {
            w.month += 1;
            belief::persecution_stage(&mut w);
            if !preaches(&w, preacher) {
                break;
            }
        }
        assert_eq!(w.stats.heresies.martyred, 1);
        assert_eq!(w.sim(preacher).death, Some(DeathCause::Punishment));
        assert!(w.sim(follower).grievance > 0.0);
        assert!(w.relation(mission.home, mission.host) < -0.2);
    }

    #[test]
    fn a_chief_expels_a_preacher_with_a_growing_congregation() {
        let (mut w, preacher, faith, chief, _) = received_by_a_chief();
        w.sim_mut(chief).norms[FAITH] = 0.65;
        for id in w.tribe.members.clone().into_iter().filter(|&id| id != chief && id != preacher).take(6) {
            w.sim_mut(id).faith = faith;
        }
        w.sim_mut(preacher).role = Some(specialists::Role::Priest);
        belief::persecution_stage(&mut w);
        assert_eq!(w.stats.heresies.expelled, 1);
        assert!(w.exiles.contains(&(preacher, w.tribe.id)) && w.sim(preacher).alive);
        assert!(!preaches(&w, preacher) && !specialists::is_priest(w.sim(preacher)));
    }

    #[test]
    fn a_preacher_who_parts_ways_is_out_of_the_old_chiefs_reach() {
        let (mut w, preacher, _, chief, _) = received_by_a_chief();
        w.tribe.customs[HARSHNESS] = 1.0;
        w.sim_mut(chief).norms[FAITH] = 1.0;
        w.sim_mut(chief).traits.set(Trait::Generosity, 0.0);
        let mut breakaway = crate::world::Tribe::new(10, w.cfg.election);
        breakaway.members = vec![preacher];
        crate::social::part(&mut w, breakaway, &[preacher].into_iter().collect());
        assert_eq!(w.sim(preacher).tribe, w.tribe.id);
        assert!(!w.tribe.members.contains(&preacher));
        let before = w.heresies_rng.clone();
        belief::persecution_stage(&mut w);
        assert_eq!(w.heresies_rng, before);
        assert!(w.sim(preacher).alive && !preaches(&w, preacher));
        assert!(w.exiles.is_empty());
        assert_eq!(w.stats.heresies.converted_abroad, 0);
    }

    #[test]
    fn a_retainer_who_takes_up_preaching_loses_the_unattached_role_when_it_ends() {
        for lost_host in [false, true] {
            let mut w = two_peoples();
            let (priest, keeper) = (w.tribes[0].members[0], w.tribes[0].members[1]);
            let s = w.sim_mut(priest);
            (s.role, s.service, s.retainer_of) = (Some(specialists::Role::Priest), 1.0, Some(keeper));
            arriving(&mut w);
            assert!(specialists::is_priest(w.sim(priest)) && w.sim(priest).retainer_of.is_none());
            w.activate(1);
            if lost_host {
                w.tribes.remove(1);
            } else {
                w.month += MISSION_MONTHS;
            }
            month(&mut w);
            assert!(w.sim(priest).alive && !preaches(&w, priest));
            let s = w.sim(priest);
            assert_eq!((s.role, s.service, s.retainer_of), (None, 0.0, None));
        }
    }

    fn temple_state() -> (World, u32, usize, SimId, SimId) {
        let mut w = two_peoples();
        let faith = scripture(&mut w);
        (w.cfg.statecraft, w.cfg.temple_politics, w.cfg.public_works, w.cfg.nutrition, w.cfg.specialists) = (true, true, true, true, true);
        w.activate(0);
        let (chief, reader, cell) = (w.tribe.members[0], w.tribe.members[1], w.tribe.cells[0]);
        w.tribe.chief = Some(chief);
        w.tribe.state.regime = Regime::Temple;
        w.faiths[faith as usize - 1].tenets[RICH_FOOD] = Some(0.95);
        let i = publicworks::temple(&mut w, faith, cell, chief);
        w.public_works.all[i].food = 150.0;
        let s = w.sim_mut(reader);
        (s.knows, s.norms[FAITH], s.grievance) = (tech::with(&[tech::Tech::Writing]), 0.95, 1.0);
        s.norms[RICH_FOOD] = 0.0;
        (w, faith, cell, chief, reader)
    }

    #[test]
    fn wealth_and_scripture_give_a_reader_a_reason_to_break_away() {
        let (mut w, faith, _, _, reader) = temple_state();
        let tribe = w.tribe.id;
        given(&mut w, tribe, faith, 80.0);
        assert!(strain(&w, faith, 16, true) >= 1.0);
        for _ in 0..128 {
            if w.stats.heresies.arisen > 0 {
                break;
            }
            split(&mut w);
        }
        let branch = w.sim(reader).faith;
        assert_eq!(w.stats.heresies.arisen, 1);
        assert!(rival(&w, branch, faith));
        let branched = belief::info(&w, branch).unwrap();
        let old = belief::info(&w, faith).unwrap();
        assert_eq!(branched.from, Some(faith));
        assert_eq!(branched.scripture, Some(w.month));
        assert_ne!(branched.tenets, old.tenets);
        assert!(name(&w, branch).is_some());
        assert!(w.chronicle.iter().any(|e| e.text.contains("broke with") && e.text.contains("scripture")));
    }

    #[test]
    fn an_unrelated_ruler_can_take_sides_and_both_congregations_can_reclaim_sites() {
        let (mut w, old, cell, chief, reader) = temple_state();
        let flock = following(&w, old);
        break_away(&mut w, reader, old, Doctrine::Plain, &flock);
        let branch = w.sim(reader).faith;
        let unrelated = w.tribes[1].faith;
        w.sim_mut(chief).faith = unrelated;
        w.sim_mut(chief).traits.set(Trait::Tradition, 0.0);
        w.sim_mut(chief).traits.set(Trait::Ambition, 100.0);
        for &id in &flock[1..] {
            let s = w.sim_mut(id);
            s.faith = if id == flock[15] { old } else { branch };
            s.norms[FAITH] = 0.8;
        }
        w.land.monument[cell] = Some(Monument { faith: old, progress: 1.0, raised: true });
        let empty = w.land.neighbours(cell)[0];
        let empty_temple = publicworks::temple(&mut w, old, empty, chief);
        // The branches contest their sites while the chief keeps a third faith.
        belief::persecution_stage(&mut w);
        assert_eq!(w.stats.heresies.contested, 2);
        assert_eq!(w.land.monument[cell].unwrap().faith, branch);
        assert_eq!(w.public_works.all[0].faith, branch);
        assert_eq!(w.sim(chief).faith, unrelated);
        for _ in 0..24 {
            w.month += 12;
            belief::persecution_stage(&mut w);
            if w.stats.heresies.rulers > 0 {
                break;
            }
        }
        assert_eq!(w.stats.heresies.rulers, 1);
        assert_eq!(w.sim(chief).faith, branch);
        belief::tribe_month(&mut w);
        assert_eq!(w.tribe.faith, branch);
        assert_eq!(w.public_works.all[empty_temple].faith, old);
        assert_eq!(w.stats.heresies.contested, 2);

        // The old worshippers can win back the sites while the chief holds to the branch.
        for &id in &flock[2..] {
            let s = w.sim_mut(id);
            (s.faith, s.camp) = (old, cell);
        }
        w.month += 12;
        belief::persecution_stage(&mut w);
        assert_eq!(w.sim(chief).faith, branch);
        assert_eq!(w.land.monument[cell].unwrap().faith, old);
        assert_eq!(w.public_works.all[0].faith, old);
        assert_eq!(w.stats.heresies.contested, 2);
    }

    #[test]
    fn neighbours_of_rival_branches_grow_cold_and_march_in_a_holy_war() {
        let (mut w, old, _, _, reader) = temple_state();
        let flock = following(&w, old);
        break_away(&mut w, reader, old, Doctrine::Plain, &flock);
        let branch = w.sim(reader).faith;
        w.activate(0);
        w.land.parcel_capacity = 800.0;
        for (t, cell, faith) in [(0, 0, branch), (1, 1, old)] {
            let tribe = w.tribes[t].id;
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = tribe;
            w.tribes[t].faith = faith;
            w.tribes[t].customs[FAITH] = 1.0;
            // They still have worship in common.
            w.tribes[t].gods = vec![(old, 1.0)];
            let chief = w.tribes[t].members[0];
            w.tribes[t].chief = Some(chief);
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.camp, s.faith, s.sits_out) = (cell, faith, false);
                s.traits.set(Trait::Ambition, 0.0);
                s.patron = Some(chief).filter(|&c| c != id);
            }
            let members = w.tribes[t].members.clone();
            for &[one, other] in members.as_chunks::<2>().0 {
                w.sim_mut(one).partner = Some(other);
                w.sim_mut(other).partner = Some(one);
            }
        }
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        assert_eq!(w.relation(a, b), 0.0);
        assert!(pantheon::between(&w, &w.tribes[0], &w.tribes[1]) > 0.5);
        w.cfg.universal_faiths = false;
        belief::month(&mut w);
        assert!(w.relation(a, b) > 0.0);
        w.cfg.universal_faiths = true;
        for _ in 0..48 {
            w.month += 1;
            between_peoples(&mut w);
            intertribal::intertribal_stage(&mut w);
            belief::month(&mut w);
        }
        assert!(w.relation(a, b) < -0.12);
        assert!(belief::zealous(&w, 0, 1));
        for id in w.tribes[0].members.clone() {
            let s = w.sim_mut(id);
            s.traits.set(Trait::Ambition, 100.0);
            s.starvation = 0.8;
        }
        for _ in 0..120 {
            w.month += 1;
            between_peoples(&mut w);
            intertribal::intertribal_stage(&mut w);
            belief::month(&mut w);
            if w.stats.heresies.holy_wars > 0 {
                break;
            }
        }
        assert!(w.stats.heresies.holy_wars > 0);
        assert!(w.chronicle.iter().any(|e| e.kind == ChronicleKind::War && e.text.contains("holy war over the old faith")));
    }

    #[test]
    fn crosswise_merges_skip_new_rivals_and_root_handles_cycles() {
        let mut w = two_peoples();
        w.cfg.many_gods = true;
        w.month = 12;
        let (p1, p2) = (w.tribes[0].faith, w.tribes[1].faith);
        let tenets = w.faiths[p1 as usize - 1].tenets;
        let b1 = belief::doctrinal_branch(&mut w, p1, tenets);
        let b2 = belief::doctrinal_branch(&mut w, p2, tenets);
        let b3 = belief::doctrinal_branch(&mut w, b1, tenets);
        for b in [b1, b2, b3] {
            w.heresies.branches.insert(b, Doctrine::Plain);
        }

        // Part A: if a cycle already exists, root returns the smallest id in it.
        w.faiths[p1 as usize - 1].merged = Some((b2, w.month));
        w.faiths[p2 as usize - 1].merged = Some((b1, w.month));
        let canon = b1.min(b2);
        assert_eq!(root(&w, b1), canon);
        assert_eq!(root(&w, b2), canon);
        assert_eq!(root(&w, b3), canon);
        assert!(rival(&w, b1, b2));
        assert!(rival(&w, b3, b2));

        // Part B: in one annual merge batch, once (p1, b2) merges p1 into b2,
        // p2 and b1 become rivals so (p2, b1) must not merge into a cycle.
        w.faiths[p1 as usize - 1].merged = None;
        w.faiths[p2 as usize - 1].merged = None;
        let all: Vec<SimId> = w.tribes[0].members.iter().chain(&w.tribes[1].members).copied().collect();
        let assign = [p1, b2, b2, p2, b1, b1, b3];
        for (i, &id) in all.iter().enumerate() {
            w.sim_mut(id).faith = assign[i % assign.len()];
        }
        // Make sure b2 outweighs p1 and b1 outweighs p2.
        assert!(all.len() >= 7);
        w.pantheon.alike.insert((p1.min(b2), p1.max(b2)), 1.5);
        w.pantheon.alike.insert((p2.min(b1), p2.max(b1)), 1.4);
        pantheon::month(&mut w);
        assert_eq!(w.faiths[p1 as usize - 1].merged, Some((b2, w.month)));
        assert_eq!(w.faiths[p2 as usize - 1].merged, None);
        assert_eq!(w.faiths[b1 as usize - 1].merged, None);
        assert!(rival(&w, p2, b1));
    }

    #[test]
    fn switched_off_has_no_draws_or_fingerprint_or_csv_fields() {
        assert!(!Config::bare().universal_faiths && !Config::default().plain().universal_faiths);
        let mut a = two_peoples();
        a.cfg.universal_faiths = false;
        let before = a.heresies_rng.clone();
        let mut b = two_peoples();
        b.cfg.universal_faiths = false;
        b.stats.heresies.sent = 10;
        b.heresies.born_abroad.insert(a.tribes[0].members[0]);
        for _ in 0..24 {
            a.step_month();
            b.step_month();
        }
        a.record_year();
        b.record_year();
        assert_eq!(a.heresies_rng, before);
        assert_eq!(b.heresies_rng, before);
        assert_eq!(a.stats.heresies, Tally::default());
        assert_eq!(a.fingerprint(), b.fingerprint());
        let mut csv = Vec::new();
        crate::report::write_csv(&[a, b], &mut csv).unwrap();
        assert!(!String::from_utf8(csv).unwrap().contains("island_missionaries"));
    }
}
