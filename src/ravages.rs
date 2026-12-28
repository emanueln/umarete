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
    pub campaign_months: u64,
    pub campaign_hunger: u32,
    pub campaign_sickness: u32,
    pub siege_months: u64,
    pub siege_hunger: u32,
    pub siege_sickness: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Campaign,
    Siege,
    After,
    Peace,
}

impl Losses {
    fn expose(&mut self, phase: Phase, months: u64) {
        self.months += months;
        self.campaign_months += months * u64::from(phase == Phase::Campaign);
        self.siege_months += months * u64::from(phase == Phase::Siege);
    }

    pub(crate) fn rates(self) -> [f64; 3] {
        let aftermath = (self.months - self.siege_months - self.campaign_months).max(1) as f64;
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
    ",peace_months,peace_battle_deaths,peace_hunger_deaths,peace_sickness_deaths",
    ",attacker_campaign_months,attacker_campaign_hunger_deaths,attacker_campaign_sickness_deaths",
    ",defender_campaign_months,defender_campaign_hunger_deaths,defender_campaign_sickness_deaths"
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
        for n in &self.losses[..PEACE] {
            write!(out, ",{},{},{}", n.campaign_months, n.campaign_hunger, n.campaign_sickness)?;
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
    fever_fallen: BTreeMap<SimId, u32>,
    pub tally: Tally,
}

#[derive(Debug, PartialEq)]
struct War {
    sides: [u32; 2],
    participants: BTreeMap<u32, usize>,
    last: u32,
    siege: bool,
    was_siege: bool,
    blame: [Option<(SimId, u32)>; 2],
    tales: [BTreeMap<u32, Aftermath>; 2],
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
            [id, w.sides[0], w.sides[1], w.last, w.siege as u32, w.was_siege as u32, w.fever.map_or(u32::MAX, |k| k as u32), w.told as u32].into_iter().for_each(&mut mix);
            for (&tribe, &side) in &w.participants {
                [tribe, side as u32].into_iter().for_each(&mut mix);
            }
            for (blame, tales) in w.blame.iter().zip(&w.tales) {
                let (chief, since) = blame.unwrap_or((SimId::MAX, 0));
                [chief, since, tales.len() as u32].into_iter().for_each(&mut mix);
                for (&tribe, a) in tales {
                    [tribe, a.plots, a.battle, a.hunger, a.sickness, a.sickness_after_hunger, a.fever_deaths].into_iter().for_each(&mut mix);
                }
            }
        }
        let t = self.tally;
        [t.plots_wasted, t.sowings_disrupted, t.war_infections, t.camp_infections, t.refugee_infections, t.camp_fevers].into_iter().for_each(&mut mix);
        for v in [t.army_rations.to_bits(), t.foraged.to_bits(), t.short.to_bits()] {
            [v as u32, (v >> 32) as u32].into_iter().for_each(&mut mix);
        }
        for l in t.losses {
            let (months, siege, campaign) = (l.months, l.siege_months, l.campaign_months);
            [months as u32, (months >> 32) as u32, siege as u32, (siege >> 32) as u32, l.battle, l.hunger, l.sickness, l.siege_hunger, l.siege_sickness,
                campaign as u32, (campaign >> 32) as u32, l.campaign_hunger, l.campaign_sickness]
                .into_iter().for_each(&mut mix);
        }
    }

    pub(crate) fn opposed(&self, a: u32, b: u32, now: u32) -> bool {
        self.fronts.get(&a).into_iter().flatten().any(|n| {
            let war = &self.wars[n];
            (war.siege || war.last == now) && war.participants.get(&b).is_some_and(|&side| side != war.participants[&a])
        })
    }

    fn exposure(&self, front: Option<(u32, usize)>, now: u32) -> (usize, Phase) {
        let Some((n, side)) = front else { return (PEACE, Phase::Peace) };
        let war = &self.wars[&n];
        let phase = if war.siege || war.last == now && war.was_siege {
            Phase::Siege
        } else if war.last == now {
            Phase::Campaign
        } else {
            Phase::After
        };
        (side, phase)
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
        let side = self.wars[&serial].participants[&tribe];
        Some((serial, side))
    }
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.war_ravages
}

/// The places in a battle follow the campaign, even when the town sallies.
#[derive(Clone, Copy)]
pub(crate) enum Battle {
    March(u32),
    Sally(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct CampaignSide(u32, usize);

impl Battle {
    /// A casualty carries its campaign into the death record. The context lives only
    /// as long as this fight, even if another fight begins or this one unwinds.
    pub(crate) fn casualty(self, attacking: bool) -> CampaignSide {
        match self {
            Self::March(n) => CampaignSide(n, usize::from(!attacking)),
            Self::Sally(n) => CampaignSide(n, usize::from(attacking)),
        }
    }

    pub(crate) fn register(self, world: &mut World, attackers: &[SimId], defenders: &[SimId]) {
        for (attacking, party) in [(true, attackers), (false, defenders)] {
            let CampaignSide(serial, side) = self.casualty(attacking);
            for &id in party {
                let tribe = world.tribe_of_sim(id).unwrap_or(world.sim(id).tribe);
                let state = &mut world.ravages;
                if let std::collections::btree_map::Entry::Vacant(entry) = state.wars.get_mut(&serial).unwrap().participants.entry(tribe) {
                    entry.insert(side);
                    state.fronts.entry(tribe).or_default().push(serial);
                }
            }
        }
    }
}

pub(crate) fn campaign(world: &mut World, a: usize, b: usize, leader: SimId) -> Option<u32> {
    on(world).then(|| begin(world, a, b, leader, false))
}

pub(crate) fn begin(world: &mut World, a: usize, b: usize, leader: SimId, siege: bool) -> u32 {
    let (a, b) = (&world.tribes[a], &world.tribes[b]);
    let ids = [a.id, b.id];
    let blame = [a.chief.filter(|&id| id == leader).map(|id| (id, a.chief_since)), None];
    let state = &mut world.ravages;
    let serial = state.next_war;
    state.next_war += 1;
    state.wars.insert(serial, War {
        sides: ids, participants: BTreeMap::from([(ids[0], ATTACKERS), (ids[1], DEFENDERS)]),
        last: world.month, siege, was_siege: siege, blame, tales: Default::default(), fever: None, told: false,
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

/// A campaign's aim has been won or lost. A battle can end before this is known.
pub(crate) fn resolved(world: &mut World, war: Option<u32>, won: bool) {
    if let Some(war) = war
        && let Some(loser) = world.tribe_index(world.ravages.wars[&war].sides[usize::from(won)])
    {
        defeated(world, war, loser);
    }
}

/// Overseas visitors can sail before the month's census. Their dead were already counted.
pub(crate) fn departing(world: &mut World, t: usize) {
    let tribe = &world.tribes[t];
    let state = &mut world.ravages;
    for id in &tribe.members {
        state.lean.remove(id);
    }
    if let Some(front) = state.recent(tribe.id, world.month) {
        let (role, phase) = state.exposure(Some(front), world.month);
        let living = tribe.members.iter().filter(|&&id| {
            let s = &world.sims[id as usize];
            s.alive && s.is_born()
        }).count();
        state.tally.losses[role].expose(phase, living as u64);
    }
}

pub(crate) fn dawn(world: &mut World) {
    let state = &mut world.ravages;
    state.fever_fallen.clear();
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
    world.ravages.wars.get_mut(&war).unwrap().tales[DEFENDERS].entry(their_id).or_default().plots += plots;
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
    crate::living::spent_food(world, id, store, grain, "was taken in war");
    store + grain
}

/// Take only a little off any parcel, from ripe crops and nearby stores.
fn forage(world: &mut World, (own, enemy): (u32, u32), cell: usize, need: f32, size: usize, stores: bool) -> f32 {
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
        if stores && world.sim(id).camp == cell && left > 0.0 {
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

fn march_route(world: &World, a: usize, leader: SimId, target: Option<usize>) -> Option<Vec<usize>> {
    let home = Some(world.sim(leader).camp).filter(|&c| c != camp::NO_CAMP)
        .or_else(|| intertribal::main_camp(world, a)).or_else(|| world.tribes[a].cells.first().copied());
    let (from, to) = home.zip(target)?;
    trade::route(world, from, to, 0.0, tech::has_boats(world, a)).map(|(path, _)| path)
}

/// A short march still costs something. Riders can get there on less,
/// and a host staying at the walls for the month needs more than a raiding party.
pub(crate) fn provision(world: &mut World, (a, b): (usize, usize), leader: SimId, party: &[SimId], target: Option<usize>, load: f32, at_walls: bool) {
    let route = if at_walls { None } else { march_route(world, a, leader, target) };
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
    let outside = target.filter(|_| at_walls).into_iter()
        .flat_map(|town| std::iter::once(town).chain(world.land.neighbours(town)));
    let parcels: Vec<_> = crossed.chain(outside).collect();
    for cell in parcels {
        if left <= 0.0 {
            break;
        }
        let stores = !(at_walls && target == Some(cell) || sieges::shut(world, cell) || world.land.wall[cell] > 0.0);
        let taken = forage(world, (own, enemy), cell, left, owing.len(), stores);
        found += taken;
        left -= taken;
    }
    if left > 0.0 {
        world.ravages.tally.short += f64::from(left);
        for (id, short) in owing {
            world.sim_mut(id).starvation += short * (left / need);
        }
    }
    world.ravages.tally.army_rations += f64::from(drawn + from_leader + found);
    world.ravages.tally.foraged += f64::from(found);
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

pub(crate) fn battle_contact(world: &mut World, battle: Battle, party: &[SimId], defenders: &[SimId], at: Option<usize>) {
    if !world.cfg.disease {
        return;
    }
    if let Battle::March(war) = battle {
        let war = &world.ravages.wars[&war];
        let [a, b] = war.sides.map(|id| world.tribe_index(id));
        if !war.was_siege && let (Some(a), Some(b)) = (a, b) {
            march_contact(world, (a, b), party, defenders, at);
            return;
        }
    }
    meet(world, party, defenders, 0.40, Contact::War);
}

fn meet(world: &mut World, a: &[SimId], b: &[SimId], closeness: f32, contact: Contact) {
    let who: Vec<_> = a.iter().chain(b).copied().collect::<BTreeSet<_>>().into_iter().collect();
    let strains = carried(world, &who);
    expose(world, &strains, &who, None, closeness, contact);
}

/// The sick stay behind at muster, but the marchers have shared their camps.
/// Carriers can also meet fresh hosts on the road and at the camp they attack.
pub(crate) fn march_contact(world: &mut World, (a, b): (usize, usize), party: &[SimId], defenders: &[SimId], at: Option<usize>) {
    if !world.cfg.disease || !world.outbreaks.iter().any(|o| o.end.is_none()) {
        return;
    }
    let Some(&leader) = party.first() else { return };
    if !world.cfg.camps {
        tribe_contact(world, b, party, defenders);
        return;
    }
    let mut road = march_route(world, a, leader, at).into_iter().flatten().skip(1).collect::<Vec<_>>();
    if let Some(cell) = at.filter(|cell| !road.contains(cell)) {
        road.push(cell);
    }
    let muster: BTreeSet<_> = party.iter().chain(defenders).map(|&id| world.sim(id).camp)
        .filter(|&cell| cell != camp::NO_CAMP).collect();
    let away = away(world);
    // Those already at the walls are absent from their home camps.
    let mut camps = BTreeMap::<usize, Vec<SimId>>::new();
    for t in world.tribes.iter() {
        for &id in &t.members {
            let s = world.sim(id);
            if s.alive && s.is_born() && (road.contains(&s.camp) || muster.contains(&s.camp)) && !away.contains(&id) {
                camps.entry(s.camp).or_default().push(id);
            }
        }
    }
    for cell in muster {
        let Some(hosts) = camps.get(&cell) else { continue };
        let strains = carried(world, hosts);
        let from: Vec<_> = party.iter().chain(defenders).copied().filter(|&id| world.sim(id).camp == cell).collect();
        expose(world, &strains, &from, None, 0.35, Contact::War);
    }
    for cell in road {
        if let Some(hosts) = camps.get(&cell) {
            meet_on_the_way(world, party, hosts);
        }
    }
    meet(world, party, defenders, 0.40, Contact::War);
}

/// With no camp parcels, marchers still share their own people's hearths and
/// come among the people they attack.
fn tribe_contact(world: &mut World, b: usize, party: &[SimId], defenders: &[SimId]) {
    let mut musters = BTreeMap::<u32, Vec<SimId>>::new();
    for &id in party.iter().chain(defenders) {
        let tribe = world.tribe_of_sim(id).unwrap_or(world.sim(id).tribe);
        musters.entry(tribe).or_default().push(id);
    }
    for (tribe, fighters) in musters {
        if let Some(t) = world.tribe_index(tribe) {
            let strains = carried(world, &world.tribes[t].members);
            expose(world, &strains, &fighters, Some(tribe), 0.35, Contact::War);
        }
    }
    let hosts = world.tribes[b].members.clone();
    meet_on_the_way(world, party, &hosts);
    meet(world, party, defenders, 0.40, Contact::War);
}

fn meet_on_the_way(world: &mut World, party: &[SimId], hosts: &[SimId]) {
    let passing = carried(world, party);
    let local = carried(world, hosts);
    expose(world, &local, party, None, 0.25, Contact::War);
    expose(world, &passing, hosts, None, 0.25, Contact::War);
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
            disease::begin(world, first, world.sim(first).tribe, k, disease::Source::Siege(war));
        }
    }
    meet(world, &s.party, inside, 0.55, Contact::Camp);
}

/// Count deaths at the time they happened, including deaths before the census.
pub(crate) fn died(world: &mut World, id: SimId, cause: DeathCause, battle: Option<CampaignSide>) {
    world.ravages.lean.remove(&id);
    let s = world.sim(id);
    if !s.is_born() {
        return;
    }
    let tribe = world.tribe_of_sim(id).unwrap_or(s.tribe);
    let state = &mut world.ravages;
    let battlefield = battle.map(|CampaignSide(n, side)| (n, side));
    let front = battlefield.or_else(|| state.recent(tribe, world.month));
    let (role, phase) = state.exposure(front, world.month);
    let losses = &mut state.tally.losses[role];
    losses.expose(phase, 1);
    let story = front.map(|(n, role)| state.wars.get_mut(&n).unwrap().tales[role].entry(tribe).or_default());
    match cause {
        DeathCause::Raid if battlefield.is_some() => {
            losses.battle += 1;
            story.unwrap().battle += 1;
        }
        DeathCause::Starvation | DeathCause::ChildhoodStarvation | DeathCause::PoorFood => {
            match phase {
                Phase::Siege => losses.siege_hunger += 1,
                Phase::Campaign => losses.campaign_hunger += 1,
                Phase::After | Phase::Peace => losses.hunger += 1,
            }
            if let Some(story) = story.filter(|_| phase == Phase::After) {
                story.hunger += 1;
            }
        }
        DeathCause::Sickness | DeathCause::Epidemic => {
            match phase {
                Phase::Siege => losses.siege_sickness += 1,
                Phase::Campaign => losses.campaign_sickness += 1,
                Phase::After | Phase::Peace => losses.sickness += 1,
            }
            if let Some(story) = story.filter(|_| phase == Phase::After) {
                story.sickness += 1;
                story.sickness_after_hunger += u32::from(story.hunger > 0);
            }
        }
        _ => {}
    }
}

pub(crate) fn fever_death(world: &mut World, id: SimId, origin: u32) {
    world.stats.sieges.fever += 1;
    let tribe = world.tribe_of_sim(id).unwrap_or(world.sim(id).tribe);
    let state = &mut world.ravages;
    state.fever_fallen.insert(id, origin);
    // The outbreak can outlast the war or spread to a people who took no part.
    // Only deaths already in this aftermath's story belong in its fever clause.
    if let Some((n, side)) = state.recent(tribe, world.month)
        && n == origin && state.exposure(Some((n, side)), world.month).1 == Phase::After
        && let Some(story) = state.wars.get_mut(&n).unwrap().tales[side].get_mut(&tribe)
        && story.hunger > 0
    {
        story.fever_deaths += 1;
    }
}

pub(crate) fn fever_from(world: &World, id: SimId) -> Option<u32> {
    world.ravages.fever_fallen.get(&id).copied()
}

/// The chiefs still sitting in their seats hear what the hungry think of
/// the wars they began or lost. A household speaks with one voice here.
pub(crate) fn month(world: &mut World) {
    let mut sore = BTreeMap::<SimId, f32>::new();
    for t in world.tribes.iter() {
        let front = world.ravages.recent(t.id, world.month);
        let (role, phase) = world.ravages.exposure(front, world.month);
        let chief = t.chief.filter(|&id| world.sim(id).alive).map(|id| (id, t.chief_since));
        let blamed = front.is_some_and(|(n, side)| {
            let war = &world.ravages.wars[&n];
            phase == Phase::After && chief.is_some() && war.blame[side] == chief
        });
        let mut living = 0;
        for &id in &t.members {
            let s = world.sim(id);
            if !s.alive || !s.is_born() {
                continue;
            }
            living += 1;
            let ill = world.month < s.ill_until;
            if blamed && (s.starvation > 0.1 || ill) {
                let head = household::hearth(world, id);
                if Some(head) != t.chief && world.sim(head).is_adult() {
                    let hurt = s.starvation.clamp(0.0, 1.0) + if ill { 0.35 } else { 0.0 };
                    let grievance = sore.entry(head).or_default();
                    *grievance = grievance.max(hurt);
                }
            }
        }
        let losses = &mut world.ravages.tally.losses[role];
        losses.expose(phase, living);
    }
    for (head, hurt) in sore {
        world.sim_mut(head).grievance += 0.012 * hurt;
    }
    tell(world);
}

fn tell(world: &mut World) {
    let mut news = Vec::new();
    for w in world.ravages.wars.values_mut().filter(|w| !w.siege && !w.told) {
        let stories = w.tales.iter().enumerate().flat_map(|(side, tales)| {
            let principal = w.sides[side];
            tales.get_key_value(&principal).into_iter()
                .chain(tales.iter().filter(move |&(&tribe, _)| tribe != principal))
                .map(move |(&tribe, tale)| (side, tribe, tale))
        });
        for (side, us, a) in stories {
            if a.battle == 0 || a.hunger < 2 || a.sickness_after_hunger < 2 {
                continue;
            }
            w.told = true;
            let foe = w.sides[1 - side];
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
        farm::Field { cell, kind: Crop::Grain, plots: 2, sown, growth: 1.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None }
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
    fn people_seeking_shelter_can_pass_on_strains() {
        let mut w = world(2);
        let a = w.tribes[0].members.clone();
        let b = w.tribes[1].members.clone();
        let camp = w.tribes[1].cells[0];
        for &id in &b {
            w.sim_mut(id).camp = camp;
        }
        w.strains.push(disease::Strain { catching: 1.0, deadly: 0.0 });
        for &id in &a[..8] {
            disease::infect(&mut w, id, 0, 0);
        }
        intertribal::move_household(&mut w, 0, 1, &a[..1], b[0]);
        assert_eq!(w.ravages.tally.refugee_infections, 0, "ordinary transfers do not count");
        intertribal::resettle_household(&mut w, 0, 1, &a[1..8], b[0]);
        assert!(b.iter().any(|&id| w.sim(id).sick == Some(0)));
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
        assert_eq!(w.outbreaks[0].source, disease::Source::Siege(war));
        assert_eq!(w.outbreaks[0].tribes, BTreeSet::from([by, on]));
        assert!(w.ravages.tally.camp_infections >= 2);
    }

    #[test]
    fn only_campaign_battle_casualties_count_even_when_allies_fight() {
        let mut w = world(3);
        let (a, b, c) = (w.tribes[0].members.clone(), w.tribes[1].members.clone(), w.tribes[2].members.clone());
        let war = begin(&mut w, 0, 1, a[0], false);
        w.kill_by(c[0], DeathCause::Raid, None, Some("caught poaching".into()));
        w.kill_by(b[0], DeathCause::Raid, None, Some("in a burglary".into()));
        let battle = Battle::March(war);
        battle.register(&mut w, &a[1..2], &[b[1], c[1]]);
        w.kill_in_battle(a[1], "in battle".into(), Some(battle.casualty(true)));
        w.kill_in_battle(b[1], "in battle".into(), Some(battle.casualty(false)));
        w.kill_in_battle(c[1], "in battle".into(), Some(battle.casualty(false)));
        w.month += 1;
        w.kill(c[2], DeathCause::Starvation);
        let [attack, defence, peace] = w.ravages.tally.losses;
        assert_eq!([attack.battle, defence.battle, peace.battle], [1, 2, 0]);
        assert_eq!(defence.hunger, 1, "the allied tribe is in the same aftermath window");
    }

    #[test]
    fn a_campaign_story_names_the_allies_who_suffered_the_losses() {
        let mut w = world(3);
        let (a, b, c) = (w.tribes[0].members.clone(), w.tribes[1].members.clone(), w.tribes[2].members.clone());
        let (attacker, defender, ally) = (w.tribes[0].id, w.tribes[1].id, w.tribes[2].id);
        let war = begin(&mut w, 0, 1, a[0], false);
        let battle = Battle::March(war);
        battle.register(&mut w, &a[..1], &[b[0], c[0], c[1]]);
        for &id in &c[..2] {
            w.kill_in_battle(id, "with their allies".into(), Some(battle.casualty(false)));
        }
        w.month += 1;
        for &id in &c[2..4] {
            w.kill(id, DeathCause::Starvation);
        }
        for &id in &c[4..6] {
            w.kill(id, DeathCause::Epidemic);
        }
        month(&mut w);
        let tale = w.chronicle.iter().find(|e| e.text.starts_with("The war with")).unwrap();
        assert_eq!(tale.tribe, ally);
        assert!(tale.text.starts_with(&format!("The war with the {} cost the {} 2 in battle", people(attacker), people(ally))));
        assert!(!tale.text.contains(&people(defender)));
    }

    #[test]
    fn the_fever_follows_its_outbreak_even_into_another_war() {
        let mut w = world(3);
        let a = w.tribes[0].members.clone();
        let b = w.tribes[1].members.clone();
        let a_id = w.tribes[0].id;
        let b_id = w.tribes[1].id;
        let siege = begin(&mut w, 0, 1, a[0], true);
        w.ravages.wars.get_mut(&siege).unwrap().fever = Some(0);
        w.strains.push(disease::Strain { deadly: 0.8, catching: 0.25 });
        disease::begin(&mut w, b[0], b_id, 0, disease::Source::Siege(siege));
        end_siege(&mut w, siege);

        w.month += 1;
        let later = begin(&mut w, 1, 2, b[1], false);
        assert_eq!(w.ravages.recent(b_id, w.month).unwrap().0, later);
        let before = w.stats.sieges.fever;
        for &id in &b[1..10] {
            assert!(disease::infect(&mut w, id, b_id, 0));
            if !w.sim(id).alive {
                assert_eq!(fever_from(&w, id), Some(siege));
            }
        }
        assert!(w.stats.sieges.fever > before);
        assert_eq!(w.stats.sieges.fever, w.outbreaks[0].deaths);
        assert!(w.ravages.wars[&later].tales.iter().flat_map(|t| t.values()).all(|t| t.fever_deaths == 0));

        // The same strain can return from an animal after this outbreak has ended.
        w.outbreaks[0].end = Some(w.month);
        let before = w.stats.sieges.fever;
        for &id in &a[..10] {
            disease::begin(&mut w, id, a_id, 0, disease::Source::Herds);
            assert_eq!(fever_from(&w, id), None);
        }
        assert!(w.outbreaks[1].deaths > 0);
        assert_eq!(w.stats.sieges.fever, before);
    }

    #[test]
    fn aftermath_has_exactly_twenty_four_person_months_per_survivor() {
        for siege in [false, true] {
            let mut w = world(2);
            let a = w.tribes[0].members.clone();
            let war = begin(&mut w, 0, 1, a[0], siege);
            if siege {
                month(&mut w);
                w.month += 1;
                end_siege(&mut w, war);
            }
            let end = w.month;
            for now in end..=end + AFTER + 1 {
                w.month = now;
                dawn(&mut w);
                month(&mut w);
            }
            let living = a.iter().filter(|&&id| w.sim(id).is_born()).count() as u64;
            let [attack, _, peace] = w.ravages.tally.losses;
            assert_eq!(attack.campaign_months, u64::from(!siege) * living);
            assert_eq!(attack.siege_months, 2 * u64::from(siege) * living);
            assert_eq!(attack.months - attack.siege_months - attack.campaign_months, 24 * living);
            assert_eq!(peace.months, w.population().filter(|s| s.is_born()).count() as u64);
            assert!(w.ravages.wars.is_empty());
        }
    }

    #[test]
    fn besiegers_cut_crops_outside_but_cannot_reach_stores_behind_walls() {
        let mut w = world(2);
        let leader = w.tribes[0].members[0];
        let resident = w.tribes[1].members[0];
        let cell = w.tribes[1].cells[0];
        w.land.wall[cell] = 1.0;
        let s = w.sim_mut(resident);
        s.camp = cell;
        s.store = 2.0;
        s.grain = 3.0;
        let s = w.sim_mut(leader);
        s.store = 0.0;
        s.grain = 0.0;
        provision(&mut w, (0, 1), leader, &[leader], Some(cell), 0.18, true);
        assert_eq!((w.sim(resident).store, w.sim(resident).grain), (2.0, 3.0));
        assert!(w.sim(leader).starvation > 0.0);
        w.sim_mut(resident).fields = vec![field(cell, Some(Crop::Grain.grows()))];
        provision(&mut w, (0, 1), leader, &[leader], Some(cell), 0.18, true);
        assert_eq!((w.sim(resident).store, w.sim(resident).grain), (2.0, 3.0));
        assert!(w.ravages.tally.foraged > 0.0);
    }

    #[test]
    fn the_living_blame_the_chief_who_began_it_until_the_seat_changes_hands() {
        let mut w = world(2);
        let (chief, head) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        w.tribes[0].chief = Some(chief);
        let s = w.sim_mut(head);
        s.age = ages::ADULT;
        s.starvation = 0.0;
        s.ill_until = 3;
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
        let (mut a, mut b) = (Box::new(World::new(cfg.clone(), 11)), Box::new(World::new(cfg, 11)));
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
