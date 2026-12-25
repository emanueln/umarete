//! What an army eats, what it leaves in the fields, and what it brings home.

use std::collections::{BTreeMap, BTreeSet};

use rand::Rng;

use crate::genes::Trait;
use crate::maths::Maths;
use crate::sim::{DeathCause, SimId};
use crate::world::{ChronicleKind, World, people};
use crate::{camp, culture, disease, diet, farm, food, herds, household, intertribal, sieges, tech, trade, urban};

const AFTER: u32 = 24;
const ATTACKERS: usize = 0;
const DEFENDERS: usize = 1;
const PEACE: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Losses {
    pub months: u64,
    pub battle: u32,
    pub hunger: u32,
    pub sickness: u32,
    pub siege_months: u64,
    pub siege_hunger: u32,
    pub siege_sickness: u32,
}

impl Losses {
    pub(crate) fn rates(self) -> [f64; 3] {
        let aftermath = (self.months - self.siege_months).max(1) as f64;
        [12_000.0 * self.battle as f64 / self.months.max(1) as f64,
         12_000.0 * self.hunger as f64 / aftermath,
         12_000.0 * self.sickness as f64 / aftermath]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub plots_wasted: u32,
    pub sowings_disrupted: u32,
    pub army_rations: f64,
    pub foraged: f64,
    pub short: f64,
    pub war_infections: u32,
    pub camp_infections: u32,
    pub refugee_infections: u32,
    pub camp_fevers: u32,
    pub(crate) losses: [Losses; 3],
}

pub(crate) const CSV_HEAD: &str = concat!(
    ",war_plots_wasted,war_sowings_disrupted,army_rations,army_foraged,army_rations_short",
    ",war_infections,camp_infections,refugee_infections,camp_fevers",
    ",attacker_months,attacker_battle_deaths,attacker_postwar_hunger_deaths,attacker_postwar_sickness_deaths,attacker_siege_months,attacker_siege_hunger_deaths,attacker_siege_sickness_deaths",
    ",defender_months,defender_battle_deaths,defender_postwar_hunger_deaths,defender_postwar_sickness_deaths,defender_siege_months,defender_siege_hunger_deaths,defender_siege_sickness_deaths",
    ",peace_months,peace_battle_deaths,peace_hunger_deaths,peace_sickness_deaths"
);

impl Tally {
    pub(crate) fn csv(self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        write!(out, ",{},{},{:.3},{:.3},{:.3},{},{},{},{}",
            self.plots_wasted, self.sowings_disrupted, self.army_rations, self.foraged, self.short,
            self.war_infections, self.camp_infections, self.refugee_infections, self.camp_fevers)?;
        for (role, n) in self.losses.into_iter().enumerate() {
            write!(out, ",{},{},{},{}", n.months, n.battle, n.hunger, n.sickness)?;
            if role != PEACE {
                write!(out, ",{},{},{}", n.siege_months, n.siege_hunger, n.siege_sickness)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct State {
    lean: BTreeMap<SimId, u8>,
    harried: BTreeMap<usize, u32>,
    /// A people can have a new war before the last one is over.
    fronts: BTreeMap<u32, Vec<u32>>,
    wars: BTreeMap<u32, War>,
    next_war: u32,
    pub(crate) battle_war: Option<u32>,
    pub tally: Tally,
}

#[derive(Debug, PartialEq)]
struct War {
    sides: [u32; 2],
    last: u32,
    siege: bool,
    blame: [Option<(SimId, u32)>; 2],
    tales: [Aftermath; 2],
    fever: Option<usize>,
    told: bool,
}

#[derive(Debug, Default, PartialEq)]
struct Aftermath {
    plots: u32,
    battle: u32,
    hunger: u32,
    sickness: u32,
    sickness_after_hunger: u32,
    fever_deaths: u32,
}

impl State {
    pub(crate) fn fingerprint(&self, mut mix: impl FnMut(u32)) {
        mix(self.next_war);
        for (&id, &months) in &self.lean {
            [id, months as u32].into_iter().for_each(&mut mix);
        }
        for (&cell, &until) in &self.harried {
            [cell as u32, until].into_iter().for_each(&mut mix);
        }
        for (&id, w) in &self.wars {
            [id, w.sides[0], w.sides[1], w.last, w.siege as u32, w.fever.map_or(u32::MAX, |k| k as u32), w.told as u32].into_iter().for_each(&mut mix);
            for (blame, a) in w.blame.iter().zip(&w.tales) {
                let (chief, since) = blame.unwrap_or((SimId::MAX, 0));
                [chief, since, a.plots, a.battle, a.hunger, a.sickness, a.sickness_after_hunger, a.fever_deaths].into_iter().for_each(&mut mix);
            }
        }
        let t = self.tally;
        [t.plots_wasted, t.sowings_disrupted, t.war_infections, t.camp_infections, t.refugee_infections, t.camp_fevers].into_iter().for_each(&mut mix);
        for v in [t.army_rations.to_bits(), t.foraged.to_bits(), t.short.to_bits()] {
            [v as u32, (v >> 32) as u32].into_iter().for_each(&mut mix);
        }
        for l in t.losses {
            let (months, siege) = (l.months, l.siege_months);
            [months as u32, (months >> 32) as u32, siege as u32, (siege >> 32) as u32, l.battle, l.hunger, l.sickness, l.siege_hunger, l.siege_sickness]
                .into_iter().for_each(&mut mix);
        }
    }

    /// Count one person in one place, in their most recent campaign if several overlap.
    fn recent(&self, tribe: u32, now: u32) -> Option<(u32, usize)> {
        let serial = self.fronts.get(&tribe)?.iter().copied().filter(|n| {
            let w = &self.wars[n];
            w.siege || now - w.last <= AFTER
        }).max_by_key(|n| {
            let w = &self.wars[n];
            (w.siege, w.last, *n)
        })?;
        let side = usize::from(self.wars[&serial].sides[DEFENDERS] == tribe);
        Some((serial, side))
    }
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.war_ravages
}

pub(crate) fn begin(world: &mut World, a: usize, b: usize, leader: SimId, siege: bool) -> u32 {
    let (a, b) = (&world.tribes[a], &world.tribes[b]);
    let ids = [a.id, b.id];
    let blame = [a.chief.filter(|&id| id == leader).map(|id| (id, a.chief_since)), None];
    let state = &mut world.ravages;
    let serial = state.next_war;
    state.next_war += 1;
    state.wars.insert(serial, War {
        sides: ids, last: world.month, siege, blame, tales: Default::default(), fever: None, told: false,
    });
    for id in ids {
        state.fronts.entry(id).or_default().push(serial);
    }
    serial
}

pub(crate) fn siege_war(world: &mut World, siege: &sieges::Siege) -> Option<u32> {
    let state = &world.ravages;
    if let Some(n) = state.fronts.get(&siege.by).into_iter().flatten().copied().find(|n| {
        let w = &state.wars[n];
        w.siege && w.sides == [siege.by, siege.on]
    }) {
        return Some(n);
    }
    let (a, b) = (world.tribe_index(siege.by)?, world.tribe_index(siege.on)?);
    Some(begin(world, a, b, siege.leader, true))
}

pub(crate) fn end_siege(world: &mut World, war: u32) {
    let w = world.ravages.wars.get_mut(&war).expect("a siege has a war");
    w.last = world.month;
    w.siege = false;
}

pub(crate) fn defeated(world: &mut World, war: u32, tribe: usize) {
    let t = &world.tribes[tribe];
    let w = world.ravages.wars.get_mut(&war).expect("the war was recorded");
    let side = usize::from(w.sides[DEFENDERS] == t.id);
    w.blame[side] = t.chief.map(|id| (id, t.chief_since));
}

pub(crate) fn dawn(world: &mut World) {
    let state = &mut world.ravages;
    let now = world.month;
    state.harried.retain(|_, until| now <= *until);
    state.wars.retain(|_, w| w.siege || now - w.last <= AFTER);
    state.fronts.retain(|_, wars| {
        wars.retain(|n| state.wars.contains_key(n));
        !wars.is_empty()
    });
}

pub(crate) fn harried(world: &World, cell: usize) -> bool {
    world.ravages.harried.get(&cell).is_some_and(|&until| world.month <= until) || sieges::shut(world, cell)
}

/// Taking a place to keep it makes more sense if one can still reap it.
pub(crate) fn waste(world: &mut World, war: u32, b: usize, cell: usize, ferocity: f32, keeps: bool, siege: bool) -> u32 {
    let w = &world.ravages.wars[&war];
    let their_id = world.tribes[b].id;
    if world.land.owner[cell] != their_id {
        return 0;
    }
    let bitter = (-world.relation(w.sides[ATTACKERS], their_id)).clamp(0.0, 1.0);
    let spite = (0.65 * ferocity + 0.35 * bitter).clamp(0.0, 1.0);
    let retain = if keeps { 0.35 + 0.55 * spite } else { 1.0 };
    if !siege && !world.ravages_rng.gen_bool((0.15 + 0.65 * spite) as f64 * retain as f64) {
        return 0;
    }
    // War follows the fields into next month's work. This month's work is already done.
    world.ravages.harried.insert(cell, world.month + 1);
    if siege && !world.ravages_rng.gen_bool((0.10 + 0.55 * spite) as f64 * retain as f64) {
        return 0;
    }
    let burn = (0.10 + 0.40 * spite) * retain * if siege { 0.55 } else { 1.0 };
    let mut plots = 0;
    for id in world.tribes[b].members.clone() {
        if !world.sim(id).fields.iter().any(|f| f.cell == cell && f.sown.is_some() && f.density > 0.05) {
            continue;
        }
        for f in &mut world.sim_mut(id).fields {
            if f.cell == cell && f.sown.is_some() && f.density > 0.05 {
                f.density *= 1.0 - burn;
                plots += f.plots;
            }
        }
    }
    world.ravages.tally.plots_wasted += plots;
    world.ravages.wars.get_mut(&war).unwrap().tales[DEFENDERS].plots += plots;
    plots
}

fn take_food(world: &mut World, id: SimId, need: f32) -> f32 {
    if need <= 0.0 || !world.sim(id).alive {
        return 0.0;
    }
    let s = world.sim_mut(id);
    let store = s.store.max(0.0).min(need);
    let grain = s.grain.max(0.0).min(need - store);
    s.store -= store;
    s.grain -= grain;
    store + grain
}

/// Take only a little off any parcel, from ripe crops and nearby stores.
fn forage(world: &mut World, (own, enemy): (u32, u32), cell: usize, need: f32, size: usize) -> f32 {
    let owner = world.land.owner[cell];
    let Some(t) = world.tribe_index(owner) else { return 0.0 };
    let cap = need.min(size as f32 * 0.035);
    let mut left = cap;
    for id in world.tribes[t].members.clone() {
        if left <= 0.0 {
            break;
        }
        if !world.sim(id).alive || !world.sim(id).is_born() {
            continue;
        }
        left -= farm::campaign_cut(world, id, cell, left);
        if world.sim(id).camp == cell && left > 0.0 {
            let room = 0.05 * (world.sim(id).store.max(0.0) + world.sim(id).grain.max(0.0));
            left -= take_food(world, id, left.min(room));
        }
    }
    let taken = cap - left;
    if taken > 0.0 && owner != own && owner != enemy && world.relation(own, owner) >= 0.0 {
        world.shift_relation(own, owner, -0.02 * taken / cap);
    }
    taken
}

/// A short march still costs something. Riders can get there on less,
/// and a host staying at the walls for the month needs more than a raiding party.
pub(crate) fn provision(world: &mut World, (a, b): (usize, usize), leader: SimId, party: &[SimId], target: Option<usize>, load: f32, at_walls: bool) {
    let home = Some(world.sim(leader).camp).filter(|&c| c != camp::NO_CAMP)
        .or_else(|| intertribal::main_camp(world, a)).or_else(|| world.tribes[a].cells.first().copied());
    let route = if at_walls { None } else {
        home.zip(target).and_then(|(from, to)| trade::route(world, from, to, 0.0, tech::has_boats(world, a))).map(|(path, _)| path)
    };
    let way = route.as_ref().map_or(0, |p| p.len().saturating_sub(1));
    let riders = if at_walls { 0.0 } else { herds::riding(world, party) };
    let effort = if at_walls { load } else { load + (0.021 - 0.007 * riders) * way.min(12) as f32 };
    let own = world.tribes[a].id;
    let enemy = world.tribes[b].id;
    let living: BTreeSet<SimId> = party.iter().copied().filter(|&id| world.sim(id).alive).collect();
    let leader_store = household::owner(world, leader);
    let mut owing = Vec::with_capacity(living.len());
    let mut drawn = 0.0;
    for id in living {
        let need = food::need(world, id) * effort;
        let own = take_food(world, id, need);
        let hearth = household::owner(world, id);
        let took = if hearth == id { own } else { own + take_food(world, hearth, need - own) };
        drawn += took;
        owing.push((id, need - took));
    }
    let need: f32 = owing.iter().map(|&(_, short)| short).sum();
    let from_leader = take_food(world, leader_store, need);
    let mut left = need - from_leader;
    let mut found = 0.0;
    let crossed = route.as_deref().into_iter().flat_map(|p| p.iter().skip(1).take(p.len().saturating_sub(2))).copied();
    let outside = target.into_iter().filter(|_| at_walls);
    for cell in crossed.chain(outside) {
        if left <= 0.0 {
            break;
        }
        let taken = forage(world, (own, enemy), cell, left, owing.len());
        found += taken;
        left -= taken;
    }
    if left > 0.0 {
        for (id, short) in owing {
            world.sim_mut(id).starvation += short * (left / need);
        }
    }
    world.ravages.tally.army_rations += f64::from(drawn + from_leader + found);
    world.ravages.tally.foraged += f64::from(found);
    world.ravages.tally.short += f64::from(left);
}

/// Hungry people may still risk a raid for food. They are less ready to go
/// for land, especially if they have yet to recover from the last war.
pub(crate) fn war_weariness(world: &World, tribe: u32, hunger: f32, desperation: f32) -> f64 {
    let weary = world.ravages.recent(tribe, world.month).map_or(0.0, |(n, _)| {
        1.0 - (world.month - world.ravages.wars[&n].last) as f32 / AFTER as f32
    });
    (1.0 - (0.45 * hunger.clamp(0.0, 1.0) + 0.25 * weary) * (1.0 - desperation.clamp(0.0, 1.0))) as f64
}

/// A generous leader with hungry people is readier to take what is offered.
pub(crate) fn for_peace(world: &World, leader: SimId, hunger: f32) -> f32 {
    (world.sim(leader).t(Trait::Generosity) / 100.0) * hunger.clamp(0.0, 1.0)
}

pub(crate) fn hunger(world: &mut World) {
    for id in world.tribes.iter().flat_map(|t| t.members.iter().copied()) {
        let s = &world.sims[id as usize];
        if !s.alive || !s.is_born() {
            continue;
        }
        let lean = &mut world.ravages.lean;
        if s.starvation > 0.1 {
            let months = lean.entry(id).or_default();
            *months = months.saturating_add(1).min(12);
        } else if let Some(n) = lean.get_mut(&id) {
            *n -= 1;
            if *n == 0 {
                lean.remove(&id);
            }
        }
    }
}

/// What a hungry body has lost recently, over several months, or from poor food.
pub(crate) fn vulnerability(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let lean = world.ravages.lean.get(&id).copied().unwrap_or(0) as f32;
    let poor = if world.cfg.nutrition { (1.0 - diet::nourished(s.diet)).clamp(0.0, 1.0) } else { 0.0 };
    1.0 + 0.30 * s.starvation.clamp(0.0, 1.0) + 0.04 * lean + 0.18 * poor
}

pub(crate) fn slow_recovery(world: &mut World, id: SimId) -> bool {
    let weak = vulnerability(world, id) - 1.0;
    weak > 0.0 && world.ravages_rng.gen_bool((0.6 * weak) as f64)
}

#[derive(Clone, Copy)]
enum Contact {
    War,
    Camp,
    Refugees,
}

fn carried(world: &World, who: &[SimId]) -> BTreeMap<usize, usize> {
    let mut strains = BTreeMap::new();
    for &id in who {
        let s = world.sim(id);
        if s.alive && let Some(k) = s.sick {
            *strains.entry(k as usize).or_default() += 1;
        }
    }
    strains
}

/// People who met this month had only the sickness that was there when they came.
fn expose(world: &mut World, strains: &BTreeMap<usize, usize>, who: &[SimId], tribe: Option<u32>, closeness: f32, contact: Contact) {
    if strains.is_empty() {
        return;
    }
    for &id in who {
        let s = world.sim(id);
        if !s.alive || !s.is_born() || s.sick.is_some() {
            continue;
        }
        let tribe = tribe.unwrap_or(s.tribe);
        for (&k, &n) in strains {
            if world.sim(id).immune.contains(&(k as u16)) {
                continue;
            }
            let each = (closeness * world.strains[k].catching * vulnerability(world, id)).min(1.0);
            let chance = 1.0 - (1.0 - each).to_the(n as f32);
            if world.ravages_rng.gen_bool(chance as f64) && disease::infect(world, id, tribe, k) {
                match contact {
                    Contact::War => world.ravages.tally.war_infections += 1,
                    Contact::Camp => world.ravages.tally.camp_infections += 1,
                    Contact::Refugees => world.ravages.tally.refugee_infections += 1,
                }
                break;
            }
        }
    }
}

pub(crate) fn fought(world: &mut World, a: &[SimId], b: &[SimId]) {
    if world.cfg.disease {
        let who: Vec<_> = a.iter().chain(b).copied().collect::<BTreeSet<_>>().into_iter().collect();
        let strains = carried(world, &who);
        expose(world, &strains, &who, None, 0.40, Contact::War);
    }
}

pub(crate) fn arrived(world: &mut World, from: &[SimId], to: usize, sponsor: SimId) {
    if !world.cfg.disease {
        return;
    }
    let strains = carried(world, from);
    if strains.is_empty() {
        return;
    }
    let camp = world.sim(sponsor).camp;
    let hosts: Vec<_> = world.tribes[to].members.iter().copied().filter(|id| world.sim(*id).camp == camp && !from.contains(id)).collect();
    expose(world, &strains, &hosts, Some(world.tribes[to].id), 0.35, Contact::Refugees);
}

/// People away at a siege eat and catch things at the walls, not at their hearths.
pub(crate) fn away(world: &World) -> BTreeSet<SimId> {
    world.sieges.iter().flat_map(|s| s.party.iter().copied()).collect()
}

pub(crate) fn besieged(world: &mut World, war: u32, a: usize, b: usize, s: &sieges::Siege, inside: &[SimId]) {
    world.ravages.wars.get_mut(&war).unwrap().last = world.month;
    provision(world, (a, b), s.leader, &s.party, Some(s.cell), 0.18, true);
    let ferocity = intertribal::war_customs(world, a, b)[culture::FEROCITY];
    waste(world, war, b, s.cell, ferocity, s.aim == sieges::Aim::Land, true);

    let crowd = (s.party.len() + inside.len()) as f32;
    world.land.filth[s.cell] += 0.35 * s.party.len() as f32 * urban::rinsed(world, s.cell);
    if !world.cfg.disease {
        return;
    }
    if world.month - s.since >= 2 && world.ravages.wars[&war].fever.is_none() && world.strains.len() <= u16::MAX as usize {
        let hungry = s.party.iter().chain(inside).filter(|&&id| world.sim(id).starvation > 0.1).count() as f32 / crowd.max(1.0);
        let foul = disease::foulness(world.land.filth[s.cell]);
        let chance = 0.22 * (crowd / 100.0).min(1.0) * foul * (0.20 + hungry);
        let hosts: Vec<_> = s.party.iter().chain(inside).copied().filter(|&id| world.sim(id).alive && world.sim(id).sick.is_none()).collect();
        if !hosts.is_empty() && world.ravages_rng.gen_bool(chance as f64) {
            let k = world.strains.len();
            let first = hosts[crate::maths::pick(&mut world.ravages_rng, hosts.len())];
            let deadly = world.ravages_rng.gen_range(0.015..0.045);
            let catching = world.ravages_rng.gen_range(0.14..0.27);
            world.strains.push(disease::Strain { deadly, catching });
            world.ravages.wars.get_mut(&war).unwrap().fever = Some(k);
            world.ravages.tally.camp_fevers += 1;
            world.ravages.tally.camp_infections += 1;
            disease::begin(world, first, world.sim(first).tribe, k, false);
        }
    }
    let who: Vec<_> = s.party.iter().chain(inside).copied().collect();
    let strains = carried(world, &who);
    expose(world, &strains, &who, None, 0.55, Contact::Camp);
}

/// Count deaths at the time they happened, including deaths before the census.
pub(crate) fn died(world: &mut World, id: SimId, cause: DeathCause) {
    world.ravages.lean.remove(&id);
    let s = world.sim(id);
    if !s.is_born() {
        return;
    }
    let tribe = world.tribe_of_sim(id).unwrap_or(s.tribe);
    let state = &mut world.ravages;
    let battlefield = if matches!(cause, DeathCause::Raid | DeathCause::Massacre) {
        state.battle_war.and_then(|n| state.wars[&n].sides.iter().position(|&t| t == tribe).map(|side| (n, side)))
    } else {
        None
    };
    let front = battlefield.or_else(|| state.recent(tribe, world.month));
    let (role, siege) = front.map_or((PEACE, false), |(n, role)| (role, state.wars[&n].siege));
    let losses = &mut state.tally.losses[role];
    losses.months += 1;
    losses.siege_months += u64::from(siege);
    let story = front.map(|(n, role)| &mut state.wars.get_mut(&n).unwrap().tales[role]);
    match cause {
        DeathCause::Raid | DeathCause::Massacre => {
            losses.battle += 1;
            if let Some(story) = story.filter(|_| battlefield.is_some()) {
                story.battle += 1;
            }
        }
        DeathCause::Starvation | DeathCause::ChildhoodStarvation | DeathCause::PoorFood => {
            if siege { losses.siege_hunger += 1; } else { losses.hunger += 1; }
            if let Some(story) = story.filter(|_| !siege) {
                story.hunger += 1;
            }
        }
        DeathCause::Sickness | DeathCause::Epidemic => {
            if siege { losses.siege_sickness += 1; } else { losses.sickness += 1; }
            if let Some(story) = story.filter(|_| !siege) {
                story.sickness += 1;
                story.sickness_after_hunger += u32::from(story.hunger > 0);
            }
        }
        _ => {}
    }
}

pub(crate) fn fever_death(world: &mut World, tribe: u32, strain: usize) {
    if let Some((n, side)) = world.ravages.recent(tribe, world.month)
        && let Some(w) = world.ravages.wars.get_mut(&n)
        && w.fever == Some(strain)
    {
        world.stats.sieges.fever += 1;
        if !w.siege && w.tales[side].hunger > 0 {
            w.tales[side].fever_deaths += 1;
        }
    }
}

/// The chiefs still sitting in their seats hear what the hungry think of
/// the wars they began or lost. A household speaks with one voice here.
pub(crate) fn month(world: &mut World) {
    let mut sore = BTreeMap::<SimId, f32>::new();
    for t in world.tribes.iter() {
        let front = world.ravages.recent(t.id, world.month);
        let (role, siege) = front.map_or((PEACE, false), |(n, role)| (role, world.ravages.wars[&n].siege));
        let chief = t.chief.filter(|&id| world.sim(id).alive).map(|id| (id, t.chief_since));
        let blamed = front.is_some_and(|(n, side)| {
            let war = &world.ravages.wars[&n];
            !war.siege && chief.is_some() && war.blame[side] == chief
        });
        let mut living = 0;
        for &id in &t.members {
            let s = world.sim(id);
            if !s.alive || !s.is_born() {
                continue;
            }
            living += 1;
            if blamed && (s.starvation > 0.1 || s.sick.is_some()) {
                let head = household::hearth(world, id);
                if Some(head) != t.chief && world.sim(head).is_adult() {
                    let hurt = s.starvation.clamp(0.0, 1.0) + if s.sick.is_some() { 0.35 } else { 0.0 };
                    let grievance = sore.entry(head).or_default();
                    *grievance = grievance.max(hurt);
                }
            }
        }
        let losses = &mut world.ravages.tally.losses[role];
        losses.months += living;
        if siege {
            losses.siege_months += living;
        }
    }
    for (head, hurt) in sore {
        world.sim_mut(head).grievance += 0.012 * hurt;
    }
    tell(world);
}

fn tell(world: &mut World) {
    let mut news = Vec::new();
    for w in world.ravages.wars.values_mut().filter(|w| !w.siege && !w.told) {
        for (side, a) in w.tales.iter().enumerate() {
            if a.battle == 0 || a.hunger < 2 || a.sickness_after_hunger < 2 {
                continue;
            }
            w.told = true;
            let (us, foe) = (w.sides[side], w.sides[1 - side]);
            let (battle, hunger, sick) = (a.battle, a.hunger, a.sickness_after_hunger);
            let fields = if a.plots > 0 { ", and enemies laid their fields waste" } else { "" };
            let fever = if a.fever_deaths > 0 { ", among them some struck by the fever from the siege" } else { "" };
            let text = format!("The war with the {} cost the {} {battle} in battle{fields}. Hunger took {hunger} more afterwards, and sickness took {sick}{fever}", people(foe), people(us));
            news.push((us, text));
            break;
        }
    }
    for (tribe, text) in news {
        world.chronicle(ChronicleKind::War, 2, tribe, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crops::Crop;
    use crate::sim::ages;
    use crate::world::Config;

    fn world(tribes: u32) -> World {
        World::new(Config { war_ravages: true, disease: true, camps: true, grid: 6, founding_tribes: tribes, ..Config::bare() }, 11)
    }

    fn field(cell: usize, sown: Option<u32>) -> farm::Field {
        farm::Field { cell, kind: Crop::Grain, plots: 2, sown, growth: 1.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0 }
    }

    #[test]
    fn wasted_fields_cannot_be_sown_until_the_enemy_has_gone() {
        let mut w = world(2);
        let leader = w.tribes[0].members[0];
        let farmer = w.tribes[1].members[0];
        let (cell, clear) = (w.tribes[1].cells[0], w.tribes[0].cells[0]);
        w.shift_relation(w.tribes[0].id, w.tribes[1].id, -1.0);
        w.sim_mut(farmer).fields = vec![field(cell, Some(4)), field(clear, None)];
        w.sim_mut(farmer).grain = 5.0;
        let war = begin(&mut w, 0, 1, leader, true);
        for _ in 0..16 {
            if waste(&mut w, war, 1, cell, 1.0, false, true) > 0 {
                break;
            }
        }
        assert_eq!(w.ravages.tally.plots_wasted, 2);
        assert!(w.sim(farmer).fields[0].density < 1.0);
        assert_eq!(w.sim(farmer).fields[1].density, 1.0);

        end_siege(&mut w, war);
        w.sim_mut(farmer).fields[0].sown = None;
        w.month += 1;
        assert!(farm::sow(&mut w, &[farmer]), "the other parcel can still be sown");
        assert_eq!(w.ravages.tally.sowings_disrupted, 2);
        assert_eq!(w.sim(farmer).fields[0].sown, None);
        assert_eq!(w.sim(farmer).fields[1].sown, Some(0));
        let grain = w.sim(farmer).grain;
        assert!(!farm::sow(&mut w, &[farmer]));
        assert_eq!(w.sim(farmer).grain, grain);
        w.month += 1;
        dawn(&mut w);
        assert!(farm::sow(&mut w, &[farmer]));
        assert_eq!(w.sim(farmer).fields[0].sown, Some(0));
    }

    #[test]
    fn an_army_eats_from_its_hearths_leader_and_the_land_it_crosses() {
        let mut w = world(3);
        w.cfg.household_stores = true;
        let party = w.tribes[0].members[..3].to_vec();
        let (leader, marcher, hearth) = (party[0], party[1], party[2]);
        let neutral = w.tribes[2].members[0];
        let (own, neighbour) = (w.tribes[0].id, w.tribes[2].id);
        let path = trade::route(&w, 0, 5, 0.0, false).unwrap().0;
        let crossed = path[1];
        assert_ne!(crossed, 5);
        w.land.owner[crossed] = neighbour;
        for &id in &party {
            let s = w.sim_mut(id);
            s.camp = 0;
            s.store = 0.0;
            s.grain = 0.0;
            s.starvation = 0.0;
        }
        let s = w.sim_mut(neutral);
        s.camp = crossed;
        s.store = 0.3;
        s.grain = 0.0;
        w.sim_mut(marcher).age = ages::BIRTH + 10;
        w.sim_mut(marcher).father = Some(hearth);
        w.sim_mut(hearth).store = 0.02;
        w.sim_mut(leader).store = 0.04;
        assert_eq!(household::hearth(&w, marcher), hearth);
        let relation = w.relation(own, neighbour);
        let expected = 0.06 + 0.015;
        provision(&mut w, (0, 1), leader, &[leader, marcher], Some(5), 0.20, false);
        let t = w.ravages.tally;
        assert!((t.army_rations - expected).abs() < 1e-6);
        assert!((t.foraged - 0.015).abs() < 1e-6);
        assert!((w.sim(neutral).store - 0.285).abs() < 1e-6);
        assert_eq!(w.sim(hearth).store, 0.0);
        assert_eq!(w.sim(leader).store, 0.0);
        assert!(w.relation(own, neighbour) < relation);
        assert!((f64::from(w.sim(leader).starvation + w.sim(marcher).starvation) - t.short).abs() < 1e-6);
    }

    #[test]
    fn ripe_food_is_taken_out_of_the_harvest() {
        let mut w = world(2);
        let id = w.tribes[1].members[0];
        w.sim_mut(id).fields = vec![field(0, Some(Crop::Grain.grows())), field(0, Some(2))];
        let before = farm::ripe_field(&w, id).unwrap().2;
        assert!((farm::campaign_cut(&mut w, id, 0, 0.10) - 0.10).abs() < 1e-6);
        assert!((farm::ripe_field(&w, id).unwrap().2 - (before - 0.10)).abs() < 1e-6);
        assert_eq!(w.sim(id).fields[1].growth, 1.0);
    }

    #[test]
    fn lean_people_catch_more_and_sometimes_take_a_month_longer_to_recover() {
        let mut w = world(1);
        w.cfg.nutrition = true;
        let (well, lean) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        w.sim_mut(well).starvation = 0.0;
        w.sim_mut(well).diet = 1.0;
        w.sim_mut(lean).starvation = 0.8;
        w.sim_mut(lean).diet = 0.2;
        let first = vulnerability(&w, lean);
        for _ in 0..6 {
            hunger(&mut w);
        }
        assert!(vulnerability(&w, lean) > first);
        assert!(vulnerability(&w, lean) > vulnerability(&w, well));

        let mut stayed_ill = 0;
        for _ in 0..64 {
            (w.sim_mut(well).ill_until, w.sim_mut(lean).ill_until) = (0, 0);
            disease::fall_ill(&mut w, well, 0.0, DeathCause::Sickness);
            disease::fall_ill(&mut w, lean, 0.0, DeathCause::Sickness);
            assert_eq!(w.sim(well).ill_until, w.month + 2);
            stayed_ill += u32::from(w.sim(lean).ill_until == w.month + 3);
        }
        assert!(stayed_ill > 0 && stayed_ill < 64);
        w.sim_mut(lean).starvation = 0.0;
        for _ in 0..6 {
            hunger(&mut w);
        }
        assert!(!w.ravages.lean.contains_key(&lean));
    }

    #[test]
    fn soldiers_and_arriving_households_pass_on_strains() {
        let mut w = world(2);
        let a = w.tribes[0].members.clone();
        let b = w.tribes[1].members.clone();
        let camp = w.tribes[1].cells[0];
        for &id in &b {
            w.sim_mut(id).camp = camp;
        }
        w.strains.push(disease::Strain { catching: 1.0, deadly: 0.0 });
        w.strains.push(disease::Strain { catching: 1.0, deadly: 0.0 });
        for &id in &a[..8] {
            w.sim_mut(id).sick = Some(0);
        }
        fought(&mut w, &a, &b[..10]);
        assert!(a[8..].iter().any(|&id| w.sim(id).sick == Some(0)));
        assert!(b[..10].iter().any(|&id| w.sim(id).sick == Some(0)));
        assert!(w.ravages.tally.war_infections > 0);

        for &id in &a[..8] {
            w.sim_mut(id).sick = Some(1);
        }
        intertribal::move_household(&mut w, 0, 1, &a[..8], b[10]);
        assert!(b[10..].iter().any(|&id| w.sim(id).sick == Some(1)));
        assert!(w.ravages.tally.refugee_infections > 0);
    }

    #[test]
    fn a_crowded_hungry_siege_breeds_an_outbreak_that_crosses_the_walls() {
        let mut w = world(2);
        let (by, on) = (w.tribes[0].id, w.tribes[1].id);
        let cell = w.tribes[1].cells[0];
        let party = w.tribes[0].members.clone();
        let inside = w.tribes[1].members.clone();
        for &id in party.iter().chain(&inside) {
            w.sim_mut(id).starvation = 0.9;
        }
        let leader = party[0];
        let war = begin(&mut w, 0, 1, leader, true);
        let siege = sieges::Siege { by, on, cell, leader, strong: party.len(), party, since: w.month, aim: sieges::Aim::Spoils };
        for now in 1..=60 {
            w.month = now;
            besieged(&mut w, war, 0, 1, &siege, &inside);
            if now == 1 {
                assert!(w.strains.is_empty());
            }
            if w.outbreaks.first().is_some_and(|o| o.tribes.len() == 2) {
                break;
            }
        }
        assert!(w.land.filth[cell] > 0.0);
        assert_eq!(w.ravages.tally.camp_fevers, 1);
        assert_eq!(w.outbreaks.len(), 1);
        assert_eq!(w.outbreaks[0].tribes, BTreeSet::from([by, on]));
        assert!(w.ravages.tally.camp_infections >= 2);
    }

    #[test]
    fn aftermath_tallies_two_years_on_both_sides_and_tells_one_story() {
        let mut w = world(3);
        let (a, b, c) = (w.tribes[0].members.clone(), w.tribes[1].members.clone(), w.tribes[2].members.clone());
        let war = begin(&mut w, 0, 1, a[0], false);
        w.ravages.wars.get_mut(&war).unwrap().tales[0].plots = 2;
        w.ravages.battle_war = Some(war);
        w.kill(a[0], DeathCause::Raid);
        w.kill(b[0], DeathCause::Massacre);
        w.ravages.battle_war = None;
        w.month += 2;
        for side in [&a, &b] {
            w.kill(side[1], DeathCause::Starvation);
            w.kill(side[2], DeathCause::PoorFood);
            w.kill(side[3], DeathCause::Epidemic);
            w.kill(side[4], DeathCause::Sickness);
        }
        w.kill(c[0], DeathCause::ChildhoodStarvation);
        w.kill(c[1], DeathCause::Sickness);
        month(&mut w);
        w.month = AFTER;
        w.kill(b[5], DeathCause::ChildhoodStarvation);
        month(&mut w);
        w.month += 1;
        dawn(&mut w);
        w.kill(a[5], DeathCause::Starvation);
        w.kill(b[6], DeathCause::Epidemic);

        let [a, b, peace] = w.ravages.tally.losses;
        assert_eq!((a.battle, a.hunger, a.sickness), (1, 2, 2));
        assert_eq!((b.battle, b.hunger, b.sickness), (1, 3, 2));
        assert_eq!((peace.battle, peace.hunger, peace.sickness), (0, 2, 2));
        assert!(a.months > 0 && b.months > 0 && peace.months > 0);
        assert!(w.ravages.wars.is_empty());
        let stories: Vec<_> = w.chronicle.iter().filter(|e| e.text.starts_with("The war with")).collect();
        assert_eq!(stories.len(), 1);
        assert!(stories[0].text.contains("laid their fields waste"));
        assert!(stories[0].text.contains("Hunger took 2 more afterwards, and sickness took 2"));
    }

    #[test]
    fn the_living_blame_the_chief_who_began_it_until_the_seat_changes_hands() {
        let mut w = world(2);
        let (chief, head) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        w.tribes[0].chief = Some(chief);
        let s = w.sim_mut(head);
        s.age = ages::ADULT;
        s.starvation = 1.0;
        s.partner = None;
        let was = s.grievance;
        begin(&mut w, 0, 1, chief, false);
        w.month += 1;
        month(&mut w);
        assert!(w.sim(head).grievance > was);
        let afterwards = w.sim(head).grievance;
        w.month += 1;
        w.tribes[0].chief_since = w.month;
        month(&mut w);
        assert_eq!(w.sim(head).grievance, afterwards);
    }

    #[test]
    fn off_draws_nothing_and_keeps_no_ravages_state() {
        assert!(!Config::default().plain().war_ravages && !Config::bare().war_ravages);
        let cfg = Config { war_ravages: false, grid: 4, founding_tribes: 2, ..Config::default() };
        let (mut a, mut b) = (World::new(cfg.clone(), 11), World::new(cfg, 11));
        let _ = b.ravages_rng.gen_bool(0.5);
        let (before_a, before_b) = (a.ravages_rng.clone(), b.ravages_rng.clone());
        for _ in 0..36 {
            a.step();
            b.step();
        }
        assert_eq!(a.ravages_rng, before_a);
        assert_eq!(b.ravages_rng, before_b);
        assert_eq!(a.ravages, State::default());
        assert_eq!(b.ravages, State::default());
        assert_eq!(a.fingerprint(), b.fingerprint());
    }
}
