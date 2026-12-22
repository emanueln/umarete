//! Surplus, rank, and people who live by something other than finding food.
//!
//! Only a tribe that has had enough put by for a while lives under a chief who
//! can ask for tribute. When its stores run down it falls apart into networks
//! with a head each, until it does better.
//!
//! Whoever holds power or wealth for long gains rank, which fades slowly and
//! passes in part to their children. It helps men marry and draws followers.
//! The hungry resent those above them for being so much better off.
//!
//! Chiefs, and heads of networks much richer than most, take people on: smiths,
//! who make things all month, and fighters, who train and always turn out. They
//! find no food of their own and live on what they are paid from the store, so
//! when it runs down they go back to foraging.

use crate::camp;
use crate::culture;
use crate::food;
use crate::politics::{self, Policy};
use crate::rest;
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::social;
use crate::tech::{self, Artifact};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Months of food put by per person, averaged over a year, from which a tribe
/// comes to live under a chief, and below which it no longer does.
pub const CHIEFDOM_FORM: f32 = 2.0;
pub const CHIEFDOM_LAPSE: f32 = 1.4;
/// Weight of the latest month in that average.
const SURPLUS_WEIGHT: f32 = 1.0 / 12.0;

/// Share of the way to the rank they can hope for that people go each month
/// they hold on to power or wealth, and the share of rank beyond that which
/// fades each month.
const RANK_GAIN: f32 = 1.0 / 60.0;
const RANK_FADE: f32 = 1.0 / 240.0;
/// The rank that wealth alone can bring; power brings all of it.
const WEALTHY_RANK: f32 = 0.6;
/// Share of the higher parent's rank that a child is born with.
pub const INHERITED_RANK: f32 = 0.7;
/// Months of food per person from which a network can feed someone who finds
/// none, and how many times what most people have makes it wealthy.
const WELL_OFF: f32 = 2.0;
const WEALTHY: f32 = 1.5;
/// What the highest rank adds to a man's standing, in prestige, and to how
/// good a patron someone seems.
const RANK_STANDING: f32 = 10.0;
const RANK_APPEAL: f32 = 0.25;

/// Monthly grievance of someone starving, or who had a month's food taken from
/// them, for each step by which the one above is better off: all the food, or
/// all the rank. Grievance builds up to ten times this.
const UNFAIR: f32 = 0.1;
/// Food per person at which a store looks half as big as can be next to an empty one.
const PLENTY: f32 = 5.0;

/// Food an employer has per person they keep when they take another on, and
/// below which they let one go.
pub const HIRE_RESERVE: f32 = 6.0;
/// What a head who gets no tribute needs before that: about a year's pay.
const HEADS_RESERVE: f32 = 12.0;
pub const DISMISS_RESERVE: f32 = 2.5;
/// Least a specialist is paid a month: what an adult eats, and the upkeep of
/// their training or tools.
pub const WAGE: f32 = 1.15;
/// Monthly chance that someone who could take a specialist on does.
const HIRE_RATE: f64 = 0.25;
/// Most people a chief and any other head take on, and adults in a tribe for
/// each of its specialists.
const CHIEFS_RETAINERS: usize = 5;
const HEADS_RETAINERS: usize = 1;
const ADULTS_EACH: usize = 8;
/// Share of a month in service from which nothing is left for foraging.
pub const ALL_MONTH: f32 = 0.99;
/// Light jobs a smith does in a month, besides heavy work in what time is left.
pub const SMITH_JOBS: u8 = 3;
/// Share of their time in which even a smith with no orders keeps their hand in.
const PRACTICE: f32 = 0.25;

/// What someone does for a living instead of finding food.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Smith,
    Fighter,
}

/// What came of all this, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub chiefdoms_formed: u32,
    pub chiefdoms_lapsed: u32,
    pub smiths_hired: u32,
    pub fighters_hired: u32,
    /// Specialists let go because the food ran out, and for any other reason.
    pub shock_collapses: u32,
    pub let_go: u32,
    /// Food paid to specialists.
    pub wages: f32,
    /// Light and heavy goods made by smiths.
    pub light_made: u32,
    pub heavy_made: u32,
}

/// Whether the active tribe puts enough by to live under a chief.
pub fn chiefdom_active(world: &World) -> bool {
    !world.cfg.specialists || world.tribe.chiefdom
}

/// See how much food the active tribe has put by, and whether it still lives
/// under a chief.
pub fn update_chiefdom(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let held: Vec<f32> = world.tribe_population(&world.tribe).filter(|s| s.alive).map(|s| s.store + s.grain).collect();
    if held.is_empty() {
        world.tribe.chiefdom = false;
        return;
    }
    let now = held.iter().sum::<f32>() / held.len() as f32;
    let first = world.month == 0;
    let tribe = &mut world.tribe;
    tribe.surplus = if first { now } else { tribe.surplus + (now - tribe.surplus) * SURPLUS_WEIGHT };
    let (id, surplus) = (tribe.id, tribe.surplus);
    // Outcasts have no land to hold a chiefdom on.
    let wild = tribe.outcast.is_some();
    if !tribe.chiefdom && !wild && surplus >= CHIEFDOM_FORM {
        tribe.chiefdom = true;
        world.stats.specialists.chiefdoms_formed += 1;
        let text = format!("The {} had enough put by to live under a chief", people(id));
        world.chronicle(ChronicleKind::Leadership, 1, id, text);
    } else if tribe.chiefdom && (wild || surplus < CHIEFDOM_LAPSE) {
        tribe.chiefdom = false;
        tribe.seat_heir = None;
        world.stats.specialists.chiefdoms_lapsed += 1;
        let chief = world.tribe.chief;
        politics::end_reign(world);
        // Whoever leads next takes over from nobody.
        world.tribe.last_chief = None;
        world.tribe.policy = Policy::Merit;
        world.tribe.concession_until = 0;
        for m in world.tribe.members.clone() {
            // What they were born with.
            (world.sim_mut(m).pays, world.sim_mut(m).taken) = (1.0, 0.0);
        }
        let (rank, text) = match chief {
            _ if wild => (1, format!("Out in the wild, the {} lived under no chief", people(id))),
            Some(c) => (2, format!("With little left in store, the {} no longer followed their chief, {}", people(id), person(c))),
            None => (1, format!("The {} had too little left in store to live under a chief", people(id))),
        };
        world.chronicle(ChronicleKind::Leadership, rank, id, text);
    }
}

/// Whoever keeps the store someone eats from: the furthest up their patrons who
/// camps with them. Also works for tribes other than the active one.
fn keeper(world: &World, id: SimId) -> SimId {
    social::patrons_of(world, id).take_while(|&p| p != id && world.sim(p).alive && camp::same(world, id, p)).last().unwrap_or(id)
}

/// Food per person in each network of the active tribe with more than one
/// member, by whoever keeps its store, and what most people in the tribe have.
fn networks(world: &World) -> (BTreeMap<SimId, f32>, f32) {
    let mut networks: BTreeMap<SimId, (f32, u32)> = Default::default();
    let mut keepers = Vec::new();
    for s in world.tribe_population(&world.tribe).filter(|s| s.alive) {
        let head = if s.is_adult() { s.id } else { s.mother.into_iter().chain(s.father).find(|&p| world.sim(p).alive).unwrap_or(s.id) };
        let keeper = keeper(world, head);
        let network = networks.entry(keeper).or_default();
        network.0 += s.store + s.grain;
        network.1 += 1;
        keepers.push(keeper);
    }
    let each = |(food, n): (f32, u32)| food / n as f32;
    let mut held: Vec<f32> = keepers.iter().map(|k| each(networks[k])).collect();
    held.sort_unstable_by(f32::total_cmp);
    let usual = held.get(held.len() / 2).copied().unwrap_or(0.0);
    (networks.into_iter().filter(|x| x.1.1 > 1).map(|(k, x)| (k, each(x))).collect(), usual)
}

/// Heads of networks with much more food per person than most in the tribe have.
fn wealthy(world: &World) -> Vec<SimId> {
    let (networks, usual) = networks(world);
    let least = (WEALTHY * usual).max(WELL_OFF);
    networks.into_iter().filter(|&(k, each)| each >= least && world.sim(k).is_adult()).map(|x| x.0).collect()
}

/// Rank grows with power and wealth, a little every month, and fades to what
/// is left within reach without them.
pub fn update_strata(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let rich = wealthy(world);
    let chief = world.tribe.chief.filter(|_| world.tribe.chiefdom);
    for id in world.tribe.members.clone() {
        let within_reach = if chief == Some(id) { 1.0 } else if rich.contains(&id) { WEALTHY_RANK } else { 0.0 };
        let s = world.sim_mut(id);
        if s.rank < within_reach {
            s.rank += RANK_GAIN * (within_reach - s.rank);
        } else if s.is_adult() {
            // A child has nothing to lose it by yet.
            s.rank -= RANK_FADE * (s.rank - within_reach);
        }
    }
}

/// What a child of these two is born with.
pub fn birth_rank(world: &World, mother: SimId, father: SimId) -> f32 {
    if !world.cfg.specialists {
        return 0.0;
    }
    (INHERITED_RANK * world.sim(mother).rank.max(world.sim(father).rank)).clamp(0.0, 1.0)
}

/// What rank adds to a man's standing among men.
pub fn standing(s: &Sim) -> f32 {
    RANK_STANDING * s.rank
}

/// How much better a patron rank makes someone seem.
pub fn appeal(s: &Sim) -> f32 {
    1.0 + RANK_APPEAL * s.rank
}

/// How unequal some amounts are: 0 if all are alike, towards 1 if one has everything.
pub fn gini(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let (n, all) = (sorted.len() as f32, sorted.iter().sum::<f32>());
    if all <= 0.0 {
        return 0.0;
    }
    let weighted: f32 = sorted.iter().enumerate().map(|(i, x)| (i + 1) as f32 * x).sum();
    (2.0 * weighted / (n * all) - (n + 1.0) / n).clamp(0.0, 1.0)
}

/// How unequally food is held among the adults in `members`. A network's store
/// counts as held by all its adults, the more by those of higher rank, and
/// grain by the household.
pub fn tribe_gini(world: &World, members: &[SimId]) -> f32 {
    let adults: Vec<&Sim> = members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).collect();
    let keepers: Vec<SimId> = adults.iter().map(|s| keeper(world, s.id)).collect();
    let mut networks: BTreeMap<SimId, (f32, f32)> = Default::default();
    for (s, &k) in adults.iter().zip(&keepers) {
        let network = networks.entry(k).or_default();
        network.0 += s.store;
        network.1 += 1.0 + s.rank;
    }
    let held: Vec<f32> = adults
        .iter()
        .zip(&keepers)
        .map(|(s, k)| {
            let head = s.partner.filter(|&p| s.is_female() && world.sim(p).alive).map_or(*s, |p| world.sim(p));
            let wives = crate::marriage::spouses(head).into_iter().map(|w| world.sim(w)).filter(|w| w.alive);
            let (grain, n) = wives.fold((head.grain, 1.0), |(grain, n), w| (grain + w.grain, n + 1.0));
            let (store, shares) = networks[k];
            store * (1.0 + s.rank) / shares + grain / n
        })
        .collect();
    gini(&held)
}

/// Food per person in every network of the active tribe, by whoever keeps its
/// store. Empty without specialists, where nobody compares.
pub fn held(world: &World) -> BTreeMap<SimId, f32> {
    if world.cfg.specialists { networks(world).0 } else { BTreeMap::new() }
}

/// What a hungry head, or one whose food is taken, holds against whoever is
/// above them for having so much more. A store counts by how many live off it
/// (`held`), and someone who keeps none has only what is their own.
pub fn resentment(world: &World, held: &BTreeMap<SimId, f32>, id: SimId, above: Option<SimId>, hunger: f32) -> f32 {
    let Some(above) = above.filter(|&a| world.cfg.specialists && a != id) else { return 0.0 };
    let (s, a) = (world.sim(id), world.sim(above));
    let extracted = if s.patron == Some(above) { s.patron_taken } else { s.taken };
    let has = |s: &Sim| held.get(&s.id).copied().unwrap_or(s.store + s.grain);
    let (ours, theirs) = (has(s), has(a));
    let gap = ((theirs - ours) / (theirs + ours + PLENTY)).max(0.0) + (a.rank - s.rank).max(0.0);
    UNFAIR * (hunger + extracted) * gap
}

/// Whether someone lives by fighting, and so always turns out if they can.
pub fn is_fighter(s: &Sim) -> bool {
    s.role == Some(Role::Fighter)
}

pub fn is_smith(s: &Sim) -> bool {
    s.role == Some(Role::Smith)
}

/// Time a specialist has this month for their own work, after small jobs.
pub fn trade_time(s: &Sim) -> f32 {
    s.service * s.spare_time() * (1.0 - tech::TINKER_TIME * s.jobs as f32)
}

/// Time a smith spent getting better at their craft this month: at small jobs
/// and heavy work, or failing those, keeping their hand in.
pub fn practice(s: &Sim) -> f32 {
    if !is_smith(s) {
        return 0.0;
    }
    let time = s.service * s.spare_time();
    (time * tech::TINKER_TIME * s.jobs as f32 + s.crafted).max(PRACTICE * time)
}

/// Whether a smith makes things for someone: their employer, those who follow
/// them, and everyone if they work for the chief.
pub fn serves(world: &World, smith: SimId, payer: SimId) -> bool {
    world.sim(smith).retainer_of.is_some_and(|employer| {
        employer == payer || world.tribe.chief == Some(employer) || social::patrons_of(world, payer).any(|p| p == employer)
    })
}

/// Someone goes back to finding their own food.
pub fn release(world: &mut World, id: SimId) {
    let s = world.sim_mut(id);
    (s.role, s.service, s.retainer_of, s.jobs) = (None, 0.0, None, 0);
}

fn reserve(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    s.store + s.grain
}

/// Someone who could feed others in the active tribe: free, and with a living of
/// their own. `members` is sorted.
fn can_employ(world: &World, members: &[SimId], id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && s.role.is_none() && members.binary_search(&id).is_ok()
}

/// Those who feed specialists look at what they have left, and let go of some or
/// take on another. Runs before the month's work is shared out.
pub fn manage_retainers(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let mut members = world.tribe.members.clone();
    members.sort_unstable();
    let mut kept: BTreeMap<SimId, Vec<SimId>> = Default::default();
    for &id in &members {
        let s = world.sim(id);
        let (Some(_), Some(employer)) = (s.role, s.retainer_of) else { continue };
        if s.alive && !s.is_bound(world.month) && world.tribe.chief != Some(id) && can_employ(world, &members, employer) {
            kept.entry(employer).or_default().push(id);
        } else {
            release(world, id);
            world.stats.specialists.let_go += 1;
        }
    }
    for (&employer, retainers) in &mut kept {
        // The least use goes first, and fighters before a smith.
        retainers.sort_by(|&a, &b| {
            let use_of = |id: SimId| (is_smith(world.sim(id)), world.sim(id).combat_power());
            let (a, b) = (use_of(a), use_of(b));
            b.0.cmp(&a.0).then(b.1.total_cmp(&a.1))
        });
        while !retainers.is_empty() && reserve(world, employer) < DISMISS_RESERVE * retainers.len() as f32 {
            release(world, retainers.pop().expect("not empty"));
            world.stats.specialists.shock_collapses += 1;
        }
    }
    hire(world, &members, &kept);
}

/// The chief and the heads of wealthy networks each take on at most one more.
fn hire(world: &mut World, members: &[SimId], kept: &BTreeMap<SimId, Vec<SimId>>) {
    let adults = members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult()).count();
    let mut room = (adults / ADULTS_EACH).saturating_sub(kept.values().map(Vec::len).sum());
    let chief = world.tribe.chief.filter(|_| world.tribe.chiefdom);
    let provides = |c: &SimId| networks(world).0.get(c).is_some_and(|&each| each >= WELL_OFF);
    let mut employers: Vec<SimId> = chief.into_iter().filter(provides).collect();
    employers.extend(wealthy(world).into_iter().filter(|&id| Some(id) != chief));
    for employer in employers {
        let has = kept.get(&employer).map_or(&[][..], |r| &r[..]);
        let (most, each) = if chief == Some(employer) { (CHIEFS_RETAINERS, HIRE_RESERVE) } else { (HEADS_RETAINERS, HEADS_RESERVE) };
        if room == 0
            || has.len() >= most
            || !can_employ(world, members, employer)
            || reserve(world, employer) < each * (has.len() + 1) as f32
            || !world.specialist_rng.gen_bool(HIRE_RATE)
        {
            continue;
        }
        let smith = if has.iter().any(|&r| is_smith(world.sim(r))) { None } else { best_smith(world, members, employer) };
        let chosen = smith.map(|id| (id, Role::Smith)).or_else(|| best_fighter(world, members, employer).map(|id| (id, Role::Fighter)));
        let Some((id, role)) = chosen else { continue };
        take_on(world, employer, id, role);
        room -= 1;
    }
}

/// Those of `able` who are not going hungry, or all if everyone is: someone
/// starving is slow to be of any use.
fn fed_first(world: &World, able: Vec<SimId>) -> Vec<SimId> {
    let fed: Vec<SimId> = able.iter().copied().filter(|&id| world.sim(id).starvation <= 0.0).collect();
    if fed.is_empty() { able } else { fed }
}

/// Someone starts to live by a craft or by arms, at another's table.
pub fn take_on(world: &mut World, employer: SimId, id: SimId, role: Role) {
    let s = world.sim_mut(id);
    (s.role, s.service, s.retainer_of) = (Some(role), 1.0, Some(employer));
    // Fields and herds are left to their household from the first day.
    (s.farming, s.herding, s.crafted) = (0.0, 0.0, 0.0);
    // Things begun for themselves are left lying.
    s.project = s.project.filter(|p| p.payer.is_some());
    match role {
        Role::Smith => world.stats.specialists.smiths_hired += 1,
        Role::Fighter => world.stats.specialists.fighters_hired += 1,
    }
}

/// Whether someone could give up finding food to work for `employer`.
fn eligible(world: &World, members: &[SimId], employer: SimId, id: SimId) -> bool {
    let s = world.sim(id);
    let leads_gang = s.crew.is_some_and(|c| world.crews[c as usize].leader == id);
    // Nobody leaves small children without anyone to find them food.
    let alone = s.partner.is_none_or(|p| !world.sim(p).alive);
    let needed = || alone && s.children.iter().map(|&c| world.sim(c)).any(|c| c.alive && c.is_born() && !c.is_adult());
    id != employer
        && s.alive
        && s.is_adult()
        && !s.sits_out
        && s.role.is_none()
        && s.retainer_of.is_none()
        && !s.is_bound(world.month)
        && world.tribe.chief != Some(id)
        && !leads_gang
        && camp::same(world, employer, id)
        && !needed()
        && !members.iter().any(|&m| world.sim(m).retainer_of == Some(id))
}

/// The best hand at crafts who knows how to make something.
fn best_smith(world: &World, members: &[SimId], employer: SimId) -> Option<SimId> {
    let makes = |id: SimId| Artifact::ALL.into_iter().any(|a| tech::knows(world.sim(id).knows, a.tech()));
    let able = members.iter().copied().filter(|&id| eligible(world, members, employer, id) && makes(id)).collect();
    skills::best(world, fed_first(world, able).into_iter(), skills::CRAFTING)
}

/// The strongest whom custom lets fight.
fn best_fighter(world: &World, members: &[SimId], employer: SimId) -> Option<SimId> {
    let division = world.tribe.customs[culture::DIVISION];
    let power = |id: SimId| social::fighting_power(world.sim(id), division);
    let able = members
        .iter()
        .copied()
        .filter(|&id| eligible(world, members, employer, id))
        // Work begun for others is finished first.
        .filter(|&id| world.sim(id).project.is_none_or(|p| p.payer.is_none()) && power(id) > 0.0)
        .collect();
    fed_first(world, able).into_iter().reduce(|a, b| if power(b) > power(a) { b } else { a })
}

/// What someone is paid a month: more if they are big enough to need it.
pub fn wage(world: &World, id: SimId) -> f32 {
    WAGE.max(food::need(world, id) + rest::TRAIN_FOOD)
}

/// Food someone owes their specialists each month.
pub fn wage_bill(world: &World, head: SimId) -> f32 {
    let theirs = world.tribe.members.iter().filter(|&&id| world.sim(id).retainer_of == Some(head) && world.sim(id).alive);
    theirs.map(|&id| wage(world, id)).sum()
}

/// Specialists get their month's food from their employer's store, or failing
/// that from their grain. Returns what each of `members` was paid.
pub fn pay_retainers(world: &mut World, members: &[SimId]) -> Vec<f32> {
    let mut paid = vec![0.0; members.len()];
    if !world.cfg.specialists {
        return paid;
    }
    for (&id, paid) in members.iter().zip(&mut paid) {
        let (s, month) = (world.sim(id), world.month);
        let Some(employer) = s.retainer_of.filter(|&e| s.role.is_some() && !s.is_bound(month) && world.sim(e).alive && world.sim(e).tribe == s.tribe) else {
            continue;
        };
        let wage = wage(world, id);
        let e = world.sim_mut(employer);
        let from_store = wage.min(e.store);
        let from_grain = (wage - from_store).min(e.grain);
        e.store -= from_store;
        e.grain -= from_grain;
        *paid = from_store + from_grain;
        world.stats.specialists.wages += *paid;
    }
    paid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genes::Trait;
    use crate::network;
    use crate::politics::ElectionMethod;
    use crate::social::Factions;
    use crate::tech::Tech;
    use crate::world::Config;

    /// Everything on but specialists. Later additions belong here switched off.
    fn before() -> Config {
        Config {
            capacity: 675.0,
            grid: 12,
            founding_tribes: 4,
            starting_population: 20,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            crime: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            depletion: true,
            camps: true,
            restraint: true,
            war_prep: true,
            fire: true,
            husbandry: true,
            nutrition: true,
            disease: true,
            lactase: true,
            skills: true,
            soil: true,
            ancestors: true,
            breakups: true,
            joining: true,
            outcasts: true,
            crews: true,
            bosses: true,
            crackdowns: true,
            turf: true,
            tributaries: true,
            specialists: false,
        }
    }

    /// Fed adults of one tribe, everyone their own head.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 300.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: n,
            challenges: false,
            crime: false,
            spoilage: 0.0,
            camps: false,
            nutrition: false,
            disease: false,
            ancestors: false,
            breakups: false,
            specialists: true,
            ..before()
        };
        let mut w = World::new(cfg, 6);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.tribe.customs[culture::DIVISION] = 0.0;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.starvation, s.age, s.foraged) = (-1.0, 300, 3.0);
            for t in [Trait::Generosity, Trait::Ambition, Trait::Loyalty] {
                s.traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    fn follow(w: &mut World, clients: &[SimId], patron: SimId) {
        for &c in clients {
            w.sim_mut(c).patron = Some(patron);
        }
    }

    /// Everyone eats as much as most people do.
    fn average_build(w: &mut World, m: &[SimId]) {
        for &id in m {
            for t in [Trait::Strength, Trait::Constitution] {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
    }

    fn stock(w: &mut World, each: f32) {
        for id in w.tribe.members.clone() {
            w.sim_mut(id).store = each;
        }
    }

    #[test]
    fn without_a_surplus_nobody_becomes_chief_or_takes_tribute() {
        let (mut w, m) = world(12);
        follow(&mut w, &m[1..5], m[0]);
        for month in 0..36 {
            w.month = month;
            stock(&mut w, 0.9 * CHIEFDOM_FORM);
            politics::politics_stage(&mut w);
            assert!(!w.tribe.chiefdom && w.tribe.chief.is_none());
            food::food_stage(&mut w);
        }
        // Not even someone who already called themselves chief could collect any.
        w.tribe.chief = Some(m[0]);
        stock(&mut w, 0.0);
        food::food_stage(&mut w);
        assert_eq!((w.stats.tribute_asked, w.stats.tribute_paid, w.stats.claims), (0.0, 0.0, 0));
        assert_eq!(w.stats.chiefless_months, 36);
        w.tribe.chief = None;
        assert!(!politics::seat_winner(&mut w, m[0]), "nor can a fight put anyone in a seat there isn't");
        w.cfg.specialists = false;
        assert!(politics::seat_winner(&mut w, m[0]));
    }

    #[test]
    fn a_lasting_surplus_makes_a_chiefdom_and_want_ends_it() {
        let (mut w, m) = world(12);
        w.month = 1;
        follow(&mut w, &m[1..6], m[0]);
        let mut waited = 0;
        while w.tribe.chief.is_none() {
            stock(&mut w, 2.0 * CHIEFDOM_FORM);
            politics::politics_stage(&mut w);
            w.month += 1;
            waited += 1;
            assert!(waited < 120, "somebody leads in the end");
        }
        assert!(waited > 6, "one good month is not enough: {waited}");
        assert!(w.tribe.chiefdom && w.stats.specialists.chiefdoms_formed == 1);
        food::food_stage(&mut w);
        assert!(w.stats.tribute_paid > 0.0);

        // Between the two thresholds nothing changes.
        let between = (CHIEFDOM_FORM + CHIEFDOM_LAPSE) / 2.0;
        w.tribe.surplus = between;
        stock(&mut w, between);
        politics::politics_stage(&mut w);
        assert!(w.tribe.chief.is_some());

        for _ in 0..12 {
            stock(&mut w, 0.0);
            politics::politics_stage(&mut w);
            w.month += 1;
        }
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none() && w.tribe.policy == Policy::Merit);
        assert_eq!(w.stats.specialists.chiefdoms_lapsed, 1);
        assert_eq!(w.stats.reigns.len(), 1);
        assert!(w.reigns.iter().all(|r| r.3.is_some()));
        assert!(m.iter().all(|&id| w.sim(id).taken == 0.0));
        assert!(m[1..6].iter().any(|&id| w.sim(id).patron.is_some()), "the networks are still there");
        let paid = w.stats.tribute_paid;
        food::food_stage(&mut w);
        assert_eq!(w.stats.tribute_paid, paid);
    }

    #[test]
    fn specialists_live_off_their_employer_until_the_food_runs_out() {
        let (mut w, m) = world(12);
        let (employer, smith, fighter) = (m[0], m[1], m[2]);
        // One who pools nothing and takes nothing back.
        w.cfg.forced_policy = Some(Policy::Merit);
        average_build(&mut w, &m);
        w.sim_mut(employer).store = 40.0;
        take_on(&mut w, employer, smith, Role::Smith);
        take_on(&mut w, employer, fighter, Role::Fighter);
        for _ in 0..12 {
            manage_retainers(&mut w);
            food::food_stage(&mut w);
            w.month += 1;
        }
        for id in [smith, fighter] {
            let s = w.sim(id);
            assert_eq!((s.working_month(), s.foraged), (0.0, 3.0), "they find no food, and remember what they used to");
            assert!(s.starvation <= 0.0, "but go without none: {}", s.starvation);
        }
        assert!((w.stats.specialists.wages - 24.0 * WAGE).abs() < 1e-3);
        assert_eq!(wage_bill(&w, employer), 2.0 * WAGE);

        w.sim_mut(employer).store = 0.0;
        w.sim_mut(employer).grain = 0.0;
        manage_retainers(&mut w);
        assert_eq!(w.stats.specialists.shock_collapses, 2);
        for id in [smith, fighter] {
            let s = w.sim(id);
            assert_eq!((s.role, s.service, s.retainer_of), (None, 0.0, None));
            assert!(s.working_month() > 0.0);
        }
        food::food_stage(&mut w);
        for id in [smith, fighter] {
            assert!(w.sim(id).foraged.is_finite() && w.sim(id).foraged > 0.0 && w.sim(id).foraged != 3.0, "back to foraging");
        }
    }

    #[test]
    fn specialists_in_a_network_are_fed_once() {
        for policy in [Policy::Equal, Policy::Need, Policy::KinFirst, Policy::Merit] {
            let (mut w, m) = world(8);
            average_build(&mut w, &m);
            w.cfg.forced_policy = Some(policy);
            follow(&mut w, &m[1..5], m[0]);
            // The land gives nothing, so that the only food there is comes from the store.
            (w.cfg.depletion, w.tribe.territory) = (false, 0.0);
            for id in [m[1], m[2]] {
                w.sim_mut(id).starvation = 0.0;
            }
            w.sim_mut(m[0]).store = 100.0;
            take_on(&mut w, m[0], m[1], Role::Smith);
            food::food_stage(&mut w);
            let (smith, other) = (w.sim(m[1]), w.sim(m[2]));
            assert!((w.stats.specialists.wages - WAGE).abs() < 1e-6);
            assert_eq!(smith.debt, 0.0, "{policy:?}: they owe nothing for what they were paid");
            if policy == Policy::Merit {
                assert!(smith.ate <= WAGE + 1e-6 && other.debt > 0.0, "{} {}", smith.ate, other.debt);
                assert!((w.stats.lent - m[2..5].iter().map(|&id| w.sim(id).debt).sum::<f32>()).abs() < 1e-5);
            } else {
                // Both came in as hungry, so they need as much to get over it.
                assert!((smith.ate - other.ate).abs() < 1e-4, "{policy:?}: {} {}", smith.ate, other.ate);
                assert!(smith.starvation < -0.8, "but for what training took");
            }
        }
    }

    #[test]
    fn a_large_fighter_is_paid_enough_to_train_without_going_hungry() {
        let (mut w, m) = world(6);
        w.cfg.forced_policy = Some(Policy::Merit);
        for t in [Trait::Strength, Trait::Constitution] {
            w.sim_mut(m[1]).traits.set(t, 100.0);
        }
        assert!(food::need(&w, m[1]) > WAGE);
        w.sim_mut(m[0]).store = 100.0;
        w.sim_mut(m[1]).starvation = 0.0;
        take_on(&mut w, m[0], m[1], Role::Fighter);
        assert_eq!(wage_bill(&w, m[0]), wage(&w, m[1]));
        for _ in 0..24 {
            food::food_stage(&mut w);
            assert!(w.sim(m[1]).starvation <= 1e-4, "{}", w.sim(m[1]).starvation);
        }
        assert!(w.sim(m[1]).skills[skills::FIGHTING] > 0.8);
    }

    #[test]
    fn a_farmer_taken_on_leaves_the_fields_at_once() {
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).farming, w.sim_mut(m[1]).herding) = (0.4, 0.3);
        take_on(&mut w, m[0], m[1], Role::Smith);
        let s = w.sim(m[1]);
        assert_eq!((s.away(), s.working_month()), (1.0, 0.0));
        assert!(s.effort(0.0) >= 0.0);
    }

    #[test]
    fn nobody_starving_is_taken_on_if_others_are_to_be_had() {
        let (mut w, m) = world(8);
        for &id in &m[1..] {
            (w.sim_mut(id).knows, w.sim_mut(id).starvation) = (tech::with(&[Tech::GrindingStone]), 0.5);
        }
        w.sim_mut(m[1]).skills[skills::CRAFTING] = 1.0;
        assert_eq!(best_smith(&w, &m, m[0]), Some(m[1]), "if everyone is");
        w.sim_mut(m[3]).starvation = 0.0;
        assert_eq!(best_smith(&w, &m, m[0]), Some(m[3]));
        assert_eq!(best_fighter(&w, &m, m[0]), Some(m[3]));
    }

    #[test]
    fn outcasts_and_the_dead_live_under_no_chief() {
        let (mut w, m) = world(12);
        follow(&mut w, &m[1..], m[0]);
        let outcast = Some(crate::outcasts::Outcast { from: 99, judge: None });
        w.tribe.outcast = outcast;
        for month in 0..24 {
            w.month = month;
            stock(&mut w, 5.0 * CHIEFDOM_FORM);
            update_chiefdom(&mut w);
            assert!(!w.tribe.chiefdom);
        }
        // Once they settle they may, and driven out again they may not.
        w.tribe.outcast = None;
        update_chiefdom(&mut w);
        assert!(w.tribe.chiefdom);
        w.tribe.chief = Some(m[0]);
        w.tribe.outcast = outcast;
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none());

        // Neither counts in the yearly figures, nor does a people that is gone.
        let snapshot = |outcast, dead: bool| {
            let mut w = World::new(Config { specialists: true, ..before() }, 3);
            let last = w.tribes.len() - 1;
            for t in &mut w.tribes {
                (t.chiefdom, t.surplus) = (true, 3.0);
            }
            (w.tribes[last].outcast, w.tribes[last].surplus) = (outcast, 50.0);
            if dead {
                w.tribes[last].members.clear();
            }
            for _ in 0..12 {
                w.month += 1;
            }
            w.record_year();
            let y = w.stats.yearly.last().expect("a year").clone();
            (y.chiefdoms as usize, last, y.surplus_max, y.surplus_mean)
        };
        let (n, others, max, _) = snapshot(None, false);
        assert_eq!((n, max), (others + 1, 50.0));
        for (outcast, dead) in [(outcast, false), (None, true)] {
            let (n, others, max, mean) = snapshot(outcast, dead);
            assert_eq!((n, max), (others, 3.0));
            assert!((mean - 3.0).abs() < 1e-5);
        }

        w.tribe.outcast = None;
        w.tribe.chiefdom = true;
        w.tribe.members.clear();
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom);
    }

    #[test]
    fn a_fallen_chiefs_rank_fades_to_what_wealth_brings_and_the_seat_is_forgotten() {
        let (mut w, m) = world(24);
        average_build(&mut w, &m);
        follow(&mut w, &m[1..4], m[0]);
        (w.tribe.chief, w.tribe.last_chief) = (Some(m[0]), Some(m[0]));
        (w.tribe.chiefdom, w.tribe.surplus) = (true, 0.0);
        w.reigns.push((w.tribe.id, m[0], 0, None));
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none() && w.tribe.last_chief.is_none());

        w.sim_mut(m[0]).store = 60.0;
        w.sim_mut(m[0]).rank = 0.9;
        let mut last = 0.9;
        for _ in 0..240 {
            update_strata(&mut w);
            let rank = w.sim(m[0]).rank;
            assert!(rank < last && rank > WEALTHY_RANK && last - rank < 0.01, "{last} {rank}");
            last = rank;
        }
        assert!(last < 0.75, "{last}");

        // The next chief takes the seat from nobody, but is not the first.
        w.tribe.chiefdom = true;
        follow(&mut w, &m[5..9], m[4]);
        assert!(politics::seat_winner(&mut w, m[4]));
        let text = &w.chronicle.last().expect("news").text;
        assert!(!text.contains(" from ") && !text.contains(" after ") && !text.contains("first"), "{text}");
    }

    #[test]
    fn a_leaders_fighters_count_once_in_a_fight_for_land() {
        use crate::intertribal::{band, defence, together};
        let (mut w, m) = world(12);
        w.cfg.ancestors = false;
        w.tribe.cohesion = 0.5;
        follow(&mut w, &m[1..4], m[0]);
        follow(&mut w, &m[4..5], m[1]);
        let strength = |w: &mut World| {
            w.activate(0);
            let own = band(w, 0, defence(w, 0));
            w.activate(0);
            let f = Factions::build(w);
            let i = f.pos_of(m[0]).expect("an adult");
            let (sum, naive) = (together(w, &f, i, own), f.expected[i] + own);
            f.release(w);
            (own, sum, naive)
        };
        let (own, sum, naive) = strength(&mut w);
        assert_eq!(sum.to_bits(), naive.to_bits(), "without fighters nothing is different");
        // One fed by the leader, and one by a follower who may not come.
        let power = |w: &World, id: SimId| w.sim(id).combat_power();
        take_on(&mut w, m[0], m[8], Role::Fighter);
        let (with_one, sum_one, naive_one) = strength(&mut w);
        let p = power(&w, m[8]);
        assert!((naive_one - sum_one - p).abs() < 1e-3, "{naive_one} {sum_one} {p}");
        let turnout = 1.0 - (with_one - own) / p;
        assert!((sum_one - sum - p * (1.0 - turnout)).abs() < 1e-3, "they add only their certainty to the band");
        take_on(&mut w, m[1], m[9], Role::Fighter);
        let (_, sum_two, naive_two) = strength(&mut w);
        let led = naive_two - sum_two - p;
        assert!(led > 0.0 && led < power(&w, m[9]), "{led}");
    }

    #[test]
    fn fighters_do_not_come_for_the_graves() {
        use crate::intertribal::{band, defence};
        let (mut w, m) = world(8);
        w.cfg.ancestors = true;
        w.tribe.customs[culture::ANCESTORS] = 1.0;
        for &id in &m {
            w.sim_mut(id).camp = w.tribe.cells[0];
        }
        take_on(&mut w, m[0], m[1], Role::Fighter);
        let mut own = |dead: f32| {
            let (tribe, cell) = (w.tribe.id, w.tribe.cells[0]);
            w.land.roots[cell] = vec![crate::ancestors::Roots { tribe, dead }];
            w.activate(0);
            let (home, away) = (defence(&w, 0), band(&w, 0, defence(&w, 0)));
            w.activate(0);
            (home, away)
        };
        let (bare, rooted) = (own(0.0), own(60.0));
        assert!(rooted.0 > 1.1 * bare.0);
        assert!((rooted.1 - bare.1).abs() < 1e-3, "{} {}", rooted.1, bare.1);
    }

    #[test]
    fn grain_pays_when_the_store_cannot_and_one_retainer_goes_before_two() {
        let (mut w, m) = world(8);
        average_build(&mut w, &m);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain) = (0.5, 10.0);
        take_on(&mut w, m[0], m[1], Role::Fighter);
        let paid = pay_retainers(&mut w, &m);
        assert!((paid[1] - WAGE).abs() < 1e-6 && paid[2] == 0.0);
        assert!(w.sim(m[0]).store == 0.0 && (w.sim(m[0]).grain - (10.5 - WAGE)).abs() < 1e-5);
        take_on(&mut w, m[0], m[2], Role::Smith);
        w.sim_mut(m[0]).grain = 1.5 * DISMISS_RESERVE;
        manage_retainers(&mut w);
        assert!(is_smith(w.sim(m[2])) && w.sim(m[1]).role.is_none());
        // And the last goes with their employer.
        w.sim_mut(m[0]).alive = false;
        manage_retainers(&mut w);
        assert!(w.sim(m[2]).role.is_none());
        assert_eq!((w.stats.specialists.shock_collapses, w.stats.specialists.let_go), (1, 1));
    }

    #[test]
    fn a_rich_chief_takes_on_a_smith_and_then_fighters() {
        let (mut w, m) = world(30);
        follow(&mut w, &m[1..], m[0]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
        w.sim_mut(m[4]).knows = tech::with(&[Tech::GrindingStone]);
        w.sim_mut(m[4]).skills[skills::CRAFTING] = 0.9;
        w.sim_mut(m[5]).knows = tech::with(&[Tech::GrindingStone]);
        w.sim_mut(m[6]).skills[skills::CRAFTING] = 1.0;
        w.sim_mut(m[0]).store = 0.9 * HIRE_RESERVE;
        for _ in 0..50 {
            manage_retainers(&mut w);
        }
        assert_eq!(wage_bill(&w, m[0]), 0.0, "not on so little");
        w.sim_mut(m[0]).store = 500.0;
        for _ in 0..100 {
            manage_retainers(&mut w);
        }
        assert!(is_smith(w.sim(m[4])), "the best of those who know a craft");
        let fighters: Vec<SimId> = m.iter().copied().filter(|&id| is_fighter(w.sim(id))).collect();
        assert_eq!(fighters.len(), 30 / ADULTS_EACH - 1);
        let weakest = fighters.iter().map(|&id| w.sim(id).combat_power()).fold(f32::MAX, f32::min);
        let others = m[1..].iter().filter(|&&id| w.sim(id).role.is_none()).map(|&id| w.sim(id).combat_power()).fold(0.0, f32::max);
        assert!(weakest > others, "fighters are the strongest: {weakest} {others}");
    }

    #[test]
    fn specialists_leave_fields_and_herds_to_their_household() {
        let (mut w, m) = world(6);
        let s = w.sim_mut(m[1]);
        (s.farming, s.herding) = (0.0, 0.0);
        assert_eq!(s.home_time(), s.spare_time());
        take_on(&mut w, m[0], m[1], Role::Fighter);
        assert_eq!(w.sim(m[1]).home_time(), 0.0);
        assert_eq!(skills::shares(&w, &m[1..3], skills::FARMING).len(), 2);
        assert!(skills::shares(&w, &m[1..3], skills::FARMING).iter().all(|x| x.is_finite()));
        assert!(skills::shares(&w, &m[1..2], skills::FARMING).iter().all(|x| x.is_finite()), "even alone");
    }

    #[test]
    fn inequality_is_measured_between_nothing_and_everything() {
        assert_eq!(gini(&[]), 0.0);
        assert_eq!(gini(&[0.0; 4]), 0.0);
        assert!(gini(&[2.0; 5]).abs() < 1e-6);
        assert!((gini(&[0.0, 0.0, 0.0, 8.0]) - 0.75).abs() < 1e-6);
        assert!((gini(&[3.0, 1.0]) - gini(&[1.0, 3.0])).abs() < 1e-6);
        assert!((gini(&[1.0, 3.0]) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn long_power_and_wealth_bring_rank_and_children_are_born_to_it() {
        let (mut w, m) = world(24);
        follow(&mut w, &m[1..4], m[0]);
        follow(&mut w, &m[5..8], m[4]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
        for &id in &m {
            w.sim_mut(id).store = 1.0;
        }
        let equal = tribe_gini(&w, &m);
        (w.sim_mut(m[0]).store, w.sim_mut(m[4]).store) = (60.0, 60.0);
        let at_first = tribe_gini(&w, &m);
        for _ in 0..240 {
            update_strata(&mut w);
        }
        let (chief, rich) = (w.sim(m[0]).rank, w.sim(m[4]).rank);
        assert!(chief > 0.9 && rich > 0.5 && rich < chief, "{chief} {rich}");
        assert_eq!(w.sim(m[9]).rank, 0.0);
        let later = tribe_gini(&w, &m);
        assert!(at_first > equal + 0.1 && later > at_first, "{equal} {at_first} {later}");

        assert!((birth_rank(&w, m[9], m[0]) - INHERITED_RANK * chief).abs() < 1e-6);
        assert_eq!(birth_rank(&w, m[0], m[4]), birth_rank(&w, m[4], m[0]), "through either parent");
        assert!(standing(w.sim(m[0])) > standing(w.sim(m[4])) && appeal(w.sim(m[0])) > 1.0);
        // It outlasts the seat, but not for ever.
        (w.tribe.chief, w.tribe.chiefdom) = (None, false);
        w.sim_mut(m[0]).store = 0.0;
        for _ in 0..12 {
            update_strata(&mut w);
        }
        let after = w.sim(m[0]).rank;
        assert!(after < chief && after > 0.9 * chief);
        w.cfg.specialists = false;
        assert_eq!(birth_rank(&w, m[9], m[0]), 0.0);
    }

    #[test]
    fn babies_get_their_rank_when_conceived() {
        let (mut w, m) = world(20);
        let woman = m.iter().copied().find(|&id| w.sim(id).is_female()).expect("a woman");
        let man = m.iter().copied().find(|&id| !w.sim(id).is_female()).expect("a man");
        crate::marriage::marry(&mut w, man, woman);
        w.sim_mut(man).rank = 0.8;
        for _ in 0..500 {
            crate::life::reproduction_stage(&mut w);
        }
        let baby = w.sim(woman).carrying.expect("with time");
        assert!((w.sim(baby).rank - INHERITED_RANK * 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_smith_makes_several_things_a_month_and_gets_better_at_it() {
        let (mut w, m) = world(8);
        let (employer, smith) = (m[0], m[1]);
        follow(&mut w, &m[2..], employer);
        let craft = tech::with(&[Tech::GrindingStone]);
        for &id in &m {
            w.sim_mut(id).knows = craft;
        }
        w.sim_mut(employer).store = 50.0;
        take_on(&mut w, employer, smith, Role::Smith);
        // Nobody else is in a state to make anything.
        for &id in &m[2..] {
            w.sim_mut(id).starvation = 0.5;
        }
        w.sim_mut(employer).starvation = 0.5;
        w.sim_mut(smith).starvation = 0.0;
        let skill = w.sim(smith).skills[skills::CRAFTING];
        tech::tech_stage(&mut w);
        assert_eq!((w.sim(smith).jobs, w.stats.specialists.light_made), (SMITH_JOBS, SMITH_JOBS as u32));
        assert_eq!(w.sim(smith).starvation, 0.0, "they are paid by the month, not by the piece");
        assert!((trade_time(w.sim(smith)) - w.sim(smith).spare_time() * (1.0 - 3.0 * tech::TINKER_TIME)).abs() < 1e-6);
        skills::month(&mut w, &m, &vec![0.5; m.len()]);
        assert!(w.sim(smith).skills[skills::CRAFTING] > skill);
        // Everyone gets one in the end, and then there is nothing left to do.
        for _ in 0..12 {
            tech::tech_stage(&mut w);
        }
        assert!(m.iter().filter(|&&id| tech::has(&w.sim(id).goods, Artifact::GrindingStone)).count() >= 7);
    }

    #[test]
    fn a_smith_learns_by_what_they_make() {
        let (mut w, m) = world(6);
        take_on(&mut w, m[0], m[1], Role::Smith);
        let mut s = w.sim(m[1]).clone();
        let time = s.spare_time();
        let mut learnt = |jobs, crafted| {
            (s.jobs, s.crafted) = (jobs, crafted);
            practice(&s)
        };
        assert_eq!(learnt(0, 0.0), PRACTICE * time);
        assert!((learnt(3, 0.0) - 0.75 * time).abs() < 1e-6);
        assert!((learnt(3, 0.25 * time) - time).abs() < 1e-6);
        release(&mut w, m[1]);
        assert_eq!(practice(w.sim(m[1])), 0.0);

        // What goes into heavy work is noted.
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Shield]);
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Shield]);
        w.sim_mut(m[0]).store = 50.0;
        take_on(&mut w, m[0], m[1], Role::Smith);
        w.sim_mut(m[1]).starvation = 0.0;
        rest::spend_free_time(&mut w, &m, &[1.0; 6]);
        assert!(w.sim(m[1]).crafted > 0.0 && practice(w.sim(m[1])) >= w.sim(m[1]).crafted);
    }

    /// Months until the head gets a shield from someone, working all month or in spare time.
    fn months_to_a_shield(role: Option<Role>) -> u32 {
        let (mut w, m) = world(6);
        let (head, maker) = (m[0], m[1]);
        w.sim_mut(maker).patron = Some(head);
        w.sim_mut(maker).goods[Artifact::Shield as usize] = 1;
        for id in [head, maker] {
            w.sim_mut(id).knows = tech::with(&[Tech::Shield]);
        }
        w.sim_mut(head).store = 50.0;
        if let Some(role) = role {
            take_on(&mut w, head, maker, role);
            // They need not lack for one of their own.
            w.sim_mut(maker).goods[Artifact::Shield as usize] = 0;
        }
        for month in 1..400 {
            for &id in &m {
                w.sim_mut(id).starvation = if id == maker && role.is_some() { 0.0 } else { -1.0 };
            }
            rest::spend_free_time(&mut w, &m, &[1.0, 0.7, 1.0, 1.0, 1.0, 1.0]);
            if tech::has(&w.sim(head).goods, Artifact::Shield) {
                return month;
            }
        }
        400
    }

    #[test]
    fn a_smith_makes_heavy_gear_sooner_than_someone_in_their_spare_time() {
        let (smith, other) = (months_to_a_shield(Some(Role::Smith)), months_to_a_shield(None));
        assert!(smith <= 3 && 2 * smith < other && other < 400, "{smith} {other}");
        assert_eq!(months_to_a_shield(Some(Role::Fighter)), 400, "fighters make nothing");
    }

    #[test]
    fn a_chiefs_smith_serves_everyone_and_a_heads_only_their_own() {
        let (mut w, m) = world(6);
        follow(&mut w, &m[2..3], m[0]);
        take_on(&mut w, m[0], m[1], Role::Smith);
        assert!(serves(&w, m[1], m[0]) && serves(&w, m[1], m[2]) && !serves(&w, m[1], m[3]));
        w.tribe.chief = Some(m[0]);
        assert!(serves(&w, m[1], m[3]));
    }

    #[test]
    fn fighters_train_all_month_and_always_come() {
        let (mut w, m) = world(8);
        let (employer, fighter, rival) = (m[0], m[1], m[2]);
        // The fighter follows someone else, and would hardly come for anyone's sake.
        follow(&mut w, &[fighter, m[3]], rival);
        for id in [fighter, m[3]] {
            w.sim_mut(id).traits.set(Trait::Loyalty, 0.0);
        }
        take_on(&mut w, employer, fighter, Role::Fighter);
        let before = w.sim(fighter).combat_power();
        // Others work all month, as they do without restraint.
        for _ in 0..24 {
            w.sim_mut(fighter).starvation = 0.0;
            rest::spend_free_time(&mut w, &m, &vec![1.0; m.len()]);
        }
        assert!(w.sim(fighter).skills[skills::FIGHTING] > 0.8 && w.sim(fighter).combat_power() > 1.3 * before);
        assert_eq!(w.sim(m[3]).skills[skills::FIGHTING], 0.0);

        let f = Factions::build(&mut w);
        let at = |id: SimId| f.pos_of(id).expect("an adult");
        assert!(f.fights_for(at(fighter), at(employer)));
        let alone = social::fighting_power(w.sim(employer), 0.0);
        assert!((f.expected[at(employer)] - alone - w.sim(fighter).combat_power()).abs() < 1e-3);
        for _ in 0..50 {
            assert_eq!(f.rally(&mut w, at(employer), &[]), [fighter]);
            assert!(!f.rally(&mut w, at(rival), &[]).contains(&fighter), "not even for their patron");
        }
        w.sim_mut(fighter).sits_out = true;
        assert!(f.rally(&mut w, at(employer), &[]).is_empty(), "unless they cannot fight");
        f.release(&mut w);
    }

    #[test]
    fn a_tribes_fighters_count_in_full_when_it_is_attacked() {
        let (mut w, m) = world(8);
        w.tribe.cohesion = 0.0;
        w.activate(0);
        let before = crate::intertribal::defence(&w, 0);
        let s = w.sim_mut(m[1]);
        (s.role, s.service, s.retainer_of) = (Some(Role::Fighter), 1.0, Some(m[0]));
        assert!(crate::intertribal::defence(&w, 0) > before);
    }

    #[test]
    fn the_hungry_resent_whoever_has_more_and_takes_more() {
        let (mut w, m) = world(6);
        follow(&mut w, &m[1..3], m[0]);
        let (rich, poor) = (m[0], m[1]);
        assert_eq!(resentment(&w, &held(&w), poor, Some(rich), 1.0), 0.0, "all alike");
        w.sim_mut(rich).store = 30.0;
        let gap = resentment(&w, &held(&w), poor, Some(rich), 1.0);
        assert!(gap > 0.0);
        assert_eq!(resentment(&w, &held(&w), poor, Some(rich), 0.0), 0.0, "the fed don't mind");
        w.sim_mut(poor).patron_taken = 0.5;
        assert!(resentment(&w, &held(&w), poor, Some(rich), 0.0) > 0.0, "unless they pay for it");
        w.sim_mut(rich).rank = 1.0;
        assert!(resentment(&w, &held(&w), poor, Some(rich), 1.0) > 2.0 * gap);

        let grievance = |w: &mut World| {
            w.sim_mut(poor).grievance = 0.0;
            let f = Factions::build(w);
            let networks = network::networks(w, &f);
            network::update_grievance(w, &f, &networks);
            f.release(w);
            w.sim(poor).grievance
        };
        let with = grievance(&mut w);
        w.cfg.specialists = false;
        assert!(with > grievance(&mut w));
    }

    #[test]
    fn patrons_dues_are_remembered() {
        let (mut w, m) = world(6);
        w.cfg.forced_policy = Some(Policy::Merit);
        follow(&mut w, &m[1..2], m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 100.0);
        w.tribe.territory = 100.0;
        food::food_stage(&mut w);
        assert!(w.sim(m[1]).patron_taken > 0.0);
        assert_eq!(w.sim(m[2]).patron_taken, 0.0);
    }

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there were specialists.
        for (seed, was) in [(7, 0x8cf6_b076), (11, 0x3543_d7dc)] {
            let mut w = World::new(Config { years: 40, ..before() }, seed);
            let mut fresh = w.specialist_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert_eq!(w.specialist_rng.gen_range(0..u64::MAX), fresh.gen_range(0..u64::MAX), "no draws");
            assert!(w.sims.iter().all(|s| s.rank == 0.0 && s.patron_taken == 0.0 && s.role.is_none() && s.service == 0.0 && s.jobs == 0));
            assert!(w.tribes.iter().all(|t| !t.chiefdom && t.surplus == 0.0));
        }
    }

    #[test]
    fn chiefdoms_and_specialists_come_and_go_in_a_whole_world() {
        let mut w = World::new(Config { years: 60, specialists: true, ..before() }, 2);
        for _ in 0..12 * w.cfg.years {
            w.step();
            assert!(w.landed().all(|t| t.chiefdom || t.chief.is_none()), "no chief without a surplus");
            for s in w.population() {
                assert!(s.foraged.is_finite() && s.starvation.is_finite() && s.store >= -1e-3 && s.grain >= -1e-3);
                assert_eq!(s.role.is_some(), s.retainer_of.is_some());
            }
        }
        let t = &w.stats.specialists;
        assert!(t.chiefdoms_formed > 0 && t.chiefdoms_lapsed > 0, "{t:?}");
        assert!(t.smiths_hired + t.fighters_hired > 0 && t.shock_collapses > 0 && t.wages > 0.0, "{t:?}");
        let y = w.stats.yearly.iter();
        assert!(y.clone().any(|y| y.chiefdoms > 0) && y.clone().any(|y| y.fighters + y.smiths > 0) && y.clone().all(|y| (0.0..=1.0).contains(&y.gini)));
    }
}
