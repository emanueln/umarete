//! Barter between camps, and the roads and markets that come of it.
//!
//! A camp with more food than it needs wants tools, garments and weapons, and
//! one with good craftsmen or wool wants food. Someone walks over with the
//! goods and comes back with the price: there is no money, only food and what
//! it is worth. Every journey treads its path a little deeper, a trodden path
//! is an easier one, and where the paths meet people come to barter.
//!
//! Gifts to the hungry, tribute and slaves sold abroad travel the same way.
//! Whatever is carried can be waylaid (see `bandits`). Travellers go round a
//! stretch where others were robbed, take someone strong along, or stay at home.

use crate::bandits;
use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::farm;
use crate::food;
use crate::land::{self, Land, NO_OWNER, Terrain};
use crate::marriage;
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::specialists;
use crate::tech::{self, Artifact, Tech};
use crate::urban::{self, Tier};
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people};
use crate::writing;
use rand::Rng;
use rand::seq::SliceRandom;
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, BinaryHeap};

/// Monthly chance that a camp with something to barter sends someone, and that a
/// hungry one or a market does.
const TRADE_RATE: f64 = 0.4;
const EAGER_RATE: f64 = 0.8;
/// Steps people go to barter, and how many more where someone can write: letters
/// and tallies vouch for strangers.
const REACH: usize = 4;
const WRITTEN_REACH: usize = 2;
/// Tribes this hostile don't barter, and those this friendly do without anyone
/// to introduce them.
const HOSTILE: f32 = -0.2;
const FRIENDLY: f32 = 0.1;
/// How much more people like to deal at a market, with friends, and with those
/// they pay tribute to or get it from; and how much less for each step.
const MARKET_DRAW: f32 = 0.3;
const FRIEND_DRAW: f32 = 0.3;
const TRIBUTE_DRAW: f32 = 0.25;
const FAR: f32 = 0.1;
/// Wear from which a camp on a road is a market, village or not.
pub const MARKET_ROAD: f32 = 0.25;
/// Records from which a tribe counts as one that writes.
const RECORDS: f32 = 0.25;
/// Months of food that networks keep back for themselves.
const KEPT_BACK: f32 = 2.0;
/// Less food than this to spare is not worth a journey.
const LEAST: f32 = 1.0;
/// Food a porter carries, how much more with a cart, and most porters on a journey.
const LOAD: f32 = 2.0;
const CARTED: f32 = 1.5;
const MOST_PORTERS: usize = 4;
/// Share of the food lost for each step, and how much of that a full road saves.
const TRANSIT_LOSS: f32 = 0.05;
const ROAD_SAVES: f32 = 0.5;
/// What a craftsman puts into something made to barter, and how good they must be.
const MAKING: f32 = 0.3;
const SKILLED: f32 = 0.3;
/// Food debt beyond which nobody has the strength to make anything or to travel.
const TOO_HUNGRY: f32 = 1.0;
/// Wool sold at a time, and what is kept for the household; and what it is worth.
const WOOL: f32 = 2.0;
const WOOL_PRICE: f32 = 0.6;
/// Food each traveller spends for every step there and back.
const EFFORT: f32 = 0.01;
/// Wear each traveller leaves on a parcel.
const WEAR: f32 = 0.012;
/// How much each deal warms relations, up to a point.
const WARMTH: f32 = 0.01;
const WARM_ENOUGH: f32 = 0.5;
/// How far travellers go out of their way to avoid danger, next to the length of a step.
const CAUTION: f32 = 6.0;
/// How much a fully trodden path shortens a step.
const EASIER: f32 = 1.5;
/// What it takes to cross each kind of ground, next to a step over the plains.
/// Boats cross the sea.
const HILLY: f32 = 1.2;
const DRY: f32 = 1.6;
const STEEP: f32 = 1.8;
const BY_SEA: f32 = 1.2;
/// The same along a river, whatever the ground, on its banks and in boats, and
/// over a bridge; and what wading a river adds to a step.
const BY_RIVER: f32 = 0.65;
const DOWNSTREAM: f32 = 0.55;
const BY_BRIDGE: f32 = 0.85;
const FORD: f32 = 0.45;
/// Share of the usual losses on the way along a river, and with a river to wade.
const RIVER_LOSS: f32 = 0.75;
const FORD_LOSS: f32 = 1.25;
/// Monthly chance that people who could build a bridge get round to it, how much
/// likelier with a mason, how many they need, and what each spends on it.
const BRIDGE_RATE: f64 = 0.06;
const MASONS_BRIDGE: f64 = 1.5;
const BRIDGE_CREW: usize = 3;
const BRIDGE_FOOD: f32 = 0.2;
/// Steps from which they come, and wear below which nobody uses a bridge.
const BRIDGE_REACH: usize = 2;
const UNUSED: f32 = 0.05;
/// Monthly chance that a bridge nobody looks after falls.
const BRIDGE_FALLS: f64 = 1.0 / 60.0;
/// Danger from which people want company, and what is left of it with fighters
/// along, and with a few more of their own.
const UNEASY: f32 = 0.1;
const ESCORTED: f32 = 0.4;
const TOGETHER: f32 = 0.7;
const MOST_ESCORTS: usize = 4;
/// Food each escort gets.
const ESCORT_FEE: f32 = 0.1;
/// Share of a load that people reckon to lose if they are waylaid.
const FEARED_LOSS: f32 = 0.6;
/// What each side reckons to gain by a deal, as a share of its worth.
const GAIN: f32 = 0.15;

/// What came of trade, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Journeys to barter, and with gifts, tribute or the price of a slave.
    pub trips: u32,
    pub shipments: u32,
    /// Food paid, things and wool it bought, and food lost on the way (not to bandits).
    pub food_traded: f32,
    pub goods_traded: u32,
    pub wool_traded: f32,
    pub food_lost: f32,
    /// Deals between tribes, and at a market.
    pub abroad: u32,
    pub at_market: u32,
    /// Parcels with a track or better, and with a road, at the end; and the most
    /// roads and markets there have been at once.
    pub tracks_active: u32,
    pub roads_active: u32,
    pub roads_peak: u32,
    pub markets_peak: u32,
    /// Journeys that went the long way round for fear of robbers, that were
    /// called off, and that took someone along for safety.
    pub detours: u32,
    pub halted: u32,
    pub escorted: u32,
    /// People who caught an epidemic from someone they met over a journey.
    pub disease_carried: u32,
}

/// What a journey carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    Barter,
    Gift,
    Tribute,
    Slaves,
}

impl Cargo {
    pub fn name(self) -> &'static str {
        match self {
            Cargo::Barter => "barter",
            Cargo::Gift => "gifts",
            Cargo::Tribute => "tribute",
            Cargo::Slaves => "slaves",
        }
    }
}

/// A camp where others come to barter this month.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Market {
    pub cell: usize,
    /// The tribe with most people there.
    pub tribe: u32,
    pub people: usize,
    /// Deals made there this month, and the food that changed hands.
    pub deals: u32,
    pub food: f32,
}

/// One step between two adjacent parcels that someone carried something over this month.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteSegment {
    pub from: usize,
    pub to: usize,
    pub cargo: Cargo,
    /// The tribe that sent the first of them.
    pub tribe: u32,
    pub trips: u32,
    /// What they carried in all, as food.
    pub value: f32,
}

/// How a journey went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    /// Whether anyone set out at all.
    pub went: bool,
    /// Share of the load left after escorts, tolls and robbers. What spoils on
    /// the way comes on top.
    pub kept: f32,
    /// Food that bandits took.
    pub looted: f32,
    /// The bandits who beat them, if any did, by tribe id.
    pub robbed_by: Option<u32>,
}

impl Passage {
    const SAFE: Passage = Passage { went: true, kept: 1.0, looted: 0.0, robbed_by: None };
    const HALTED: Passage = Passage { went: false, kept: 0.0, looted: 0.0, robbed_by: None };
}

/// Whether there is any trade: people have to live somewhere to have it.
pub fn on(world: &World) -> bool {
    world.cfg.trade && world.cfg.camps
}

/// A new month: roads grow over a little, and last month's journeys are over.
pub fn dawn(world: &mut World) {
    if !on(world) {
        return;
    }
    world.land.overgrow();
    world.markets.clear();
    world.recent_routes.clear();
    world.trade_contacts.clear();
    bandits::forget(world);
}

// ---- Roads ----

/// A parcel reached so far, the easiest to reach first.
#[derive(PartialEq)]
struct Reached {
    cost: f32,
    cell: usize,
}

impl Eq for Reached {}

impl PartialOrd for Reached {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Reached {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cost.total_cmp(&other.cost).then(self.cell.cmp(&other.cell))
    }
}

/// What a step onto this ground takes, or nothing if people can't go there.
fn footing(terrain: Terrain, boats: bool) -> Option<f32> {
    match terrain {
        Terrain::Plains | Terrain::Forest => Some(1.0),
        Terrain::Hills => Some(HILLY),
        Terrain::Desert => Some(DRY),
        Terrain::Mountain => Some(STEEP),
        Terrain::Sea => boats.then_some(BY_SEA),
    }
}

/// What the step from a parcel to the next takes, or nothing if people can't go
/// there: along a river they go faster, a bridge is as good as a road, and
/// without one they have to wade.
fn stride(land: &Land, from: usize, to: usize, boats: bool) -> Option<f32> {
    let ground = footing(land.terrain[to], boats)?;
    let worn = 1.0 + EASIER * land.road[to].min(land::MOST_ROAD);
    Some(match way(land, from, to) {
        Way::Dry => ground / worn,
        Way::Bridge => ground.min(BY_BRIDGE) / worn,
        Way::Bank => ground.min(if boats { DOWNSTREAM } else { BY_RIVER }) / worn,
        Way::Ford => ground / worn + FORD,
    })
}

/// What a river has to do with a step between two adjacent parcels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Nothing.
    Dry,
    /// It runs alongside.
    Bank,
    /// It is in the way, and there is a bridge or none.
    Bridge,
    Ford,
}

fn way(land: &Land, from: usize, to: usize) -> Way {
    if !land.has_river(from) || !land.has_river(to) {
        Way::Dry
    } else if !land.crosses_river(from, to) {
        Way::Bank
    } else if land.has_bridge(from, to) {
        Way::Bridge
    } else {
        Way::Ford
    }
}

/// The easiest way from one parcel to another, both included, and what it costs:
/// about 1 a step, less on a road, and more where people have been robbed or the
/// ground is hard to cross. Only those with `boats` cross the sea.
pub fn route(world: &World, from: usize, to: usize, risk_weight: f32, boats: bool) -> Option<(Vec<usize>, f32)> {
    let land = &world.land;
    let n = land.len();
    if from >= n || to >= n {
        return None;
    }
    // Each state is a parcel and how many parcels of sea in a row led to it:
    // boats cross no more than `CROSSING` at a time.
    const RUNS: usize = land::CROSSING as usize + 1;
    let start = from * RUNS;
    let mut best = vec![f32::INFINITY; n * RUNS];
    let mut back = vec![usize::MAX; n * RUNS];
    let mut open = BinaryHeap::new();
    best[start] = 0.0;
    open.push(Reverse(Reached { cost: 0.0, cell: start }));
    while let Some(Reverse(Reached { cost, cell: state })) = open.pop() {
        let (cell, run) = (state / RUNS, state % RUNS);
        if cell == to {
            let (mut path, mut at) = (vec![to], state);
            while at != start {
                at = back[at];
                path.push(at / RUNS);
            }
            path.reverse();
            return Some((path, cost));
        }
        if cost > best[state] {
            continue;
        }
        for next in land.neighbours(cell) {
            let Some(step) = stride(land, cell, next, boats) else { continue };
            let run = if land.is_sea(next) { run + 1 } else { 0 };
            if run >= RUNS {
                continue;
            }
            let there = cost + step + risk_weight * land.risk[next];
            let ahead = next * RUNS + run;
            if there < best[ahead] {
                (best[ahead], back[ahead]) = (there, state);
                open.push(Reverse(Reached { cost: there, cell: ahead }));
            }
        }
    }
    None
}

/// How likely people think they are to be waylaid on a path, 0 to 1.
fn danger(world: &World, path: &[usize]) -> f32 {
    1.0 - path.iter().map(|&c| 1.0 - FEARED_LOSS * world.land.risk[c]).product::<f32>()
}

/// Share of a load of food that gets lost or goes off along a path.
fn transit_loss(world: &World, path: &[usize], wheel: bool, pottery: bool) -> f32 {
    let steps = path.windows(2).map(|step| {
        let river = match way(&world.land, step[0], step[1]) {
            Way::Bank => RIVER_LOSS,
            Way::Ford => FORD_LOSS,
            Way::Dry | Way::Bridge => 1.0,
        };
        TRANSIT_LOSS * (1.0 - ROAD_SAVES * world.land.road[step[1]].min(1.0)) * river
    });
    let carts = if wheel { tech::CART_LOSS } else { 1.0 };
    let pots = if pottery { 1.0 - tech::POTTERY_SAVES } else { 1.0 };
    (steps.sum::<f32>() * carts * pots).min(0.9)
}

// ---- Journeys ----

/// Whether someone could leave home for a while and carry something.
fn fit(world: &World, s: &Sim) -> bool {
    s.alive && s.is_adult() && !s.sits_out && s.bond.is_none() && !s.is_bound(world.month) && s.starvation < TOO_HUNGRY && world.month >= s.beaten_until
}

/// Whether someone has been on the road this month.
fn travelled(world: &World, id: SimId) -> bool {
    world.trade_contacts.iter().any(|c| c.0 == id)
}

/// Those who carry some food from a camp of tribe `t`: `first`, if they can, and
/// the strongest of the others who haven't been on the road this month. The chief
/// has better things to do.
pub(crate) fn porters(world: &World, t: usize, camp: usize, food: f32, first: Option<SimId>) -> Vec<SimId> {
    let tribe = &world.tribes[t];
    let can = |&id: &SimId| {
        let s = world.sim(id);
        s.camp == camp && fit(world, s) && tribe.chief != Some(id) && !travelled(world, id)
    };
    let mut who: Vec<SimId> = tribe.members.iter().copied().filter(can).collect();
    let power = |id: SimId| world.sim(id).combat_power();
    who.sort_by(|&x, &y| (first == Some(y)).cmp(&(first == Some(x))).then(power(y).total_cmp(&power(x))).then(x.cmp(&y)));
    who.truncate(((food / LOAD).ceil() as usize).clamp(1, MOST_PORTERS));
    who
}

/// Fighters by trade, and the sworn, who could go along from a camp or next to it.
fn escorts(world: &World, t: usize, camp: usize, party: &[SimId], wanted: usize) -> Vec<SimId> {
    let can = |&id: &SimId| {
        let s = world.sim(id);
        let armed = specialists::is_fighter(s) || warbands::of(world, id).is_some();
        armed && s.camp != NO_CAMP && camp::distance(world, s.camp, camp) <= 1 && fit(world, s) && !party.contains(&id) && world.tribes[t].chief != Some(id)
    };
    let mut who: Vec<SimId> = world.tribes[t].members.iter().copied().filter(can).collect();
    who.sort_by(|&x, &y| world.sim(y).combat_power().total_cmp(&world.sim(x).combat_power()).then(x.cmp(&y)));
    who.truncate(wanted);
    who
}

/// People from the same camp who come along so that nobody goes alone.
fn company(world: &World, t: usize, camp: usize, party: &[SimId], wanted: usize) -> Vec<SimId> {
    let mut who = porters(world, t, camp, LOAD * MOST_PORTERS as f32, None);
    who.retain(|id| !party.contains(id));
    who.truncate(wanted);
    who
}

/// Something carried from a camp of one tribe to a camp of another.
struct Trip<'a> {
    /// The places of both tribes in `World::tribes`.
    tribes: (usize, usize),
    camps: (usize, usize),
    party: &'a [SimId],
    /// The food in the load, and what else is in it, as food.
    food: f32,
    goods: f32,
    /// Loss from which it isn't worth going. None for those who have no choice.
    gain: Option<f32>,
    cargo: Cargo,
}

/// How a trip would go: the way, how dangerous it is, and who comes along.
struct Plan {
    path: Vec<usize>,
    escorts: Vec<SimId>,
    fee: f32,
    goes: bool,
}

/// Whether there is sea in the way that people of tribe `a` have no boats to cross.
fn cut_off(world: &World, a: usize, from: usize, to: usize) -> bool {
    world.land.distance(from, to) >= land::UNREACHABLE && (!tech::has_boats(world, a) || world.land.boat_distance(from, to) >= land::UNREACHABLE)
}

/// Work out the safest way for a trip, and whether to go at all.
fn plan(world: &World, trip: &Trip) -> Option<Plan> {
    let (from, to) = trip.camps;
    if from == to || trip.party.is_empty() {
        return None;
    }
    let (path, _) = route(world, from, to, CAUTION, tech::has_boats(world, trip.tribes.0))?;
    let mut danger = danger(world, &path);
    let (mut along, mut fee) = (Vec::new(), 0.0);
    if danger > UNEASY {
        let wanted = ((danger * MOST_ESCORTS as f32).ceil() as usize).clamp(1, MOST_ESCORTS);
        along = escorts(world, trip.tribes.0, from, trip.party, wanted);
        fee = (ESCORT_FEE * along.len() as f32).min(0.25 * trip.food);
        if !along.is_empty() {
            danger *= ESCORTED;
        } else {
            along = company(world, trip.tribes.0, from, trip.party, wanted);
            danger *= if along.is_empty() { 1.0 } else { TOGETHER };
        }
    }
    let risked = danger * FEARED_LOSS * (trip.food + trip.goods) + fee;
    let goes = trip.gain.is_none_or(|gain| risked <= gain);
    Some(Plan { path, escorts: along, fee, goes })
}

/// Whether someone would take a load of such worth over there at all, as things are.
pub(crate) fn dares(world: &World, a: usize, b: usize, from: usize, to: usize, value: f32) -> bool {
    if from == NO_CAMP || to == NO_CAMP {
        return true;
    }
    if cut_off(world, a, from, to) {
        return false;
    }
    let party = porters(world, a, from, value, None);
    let trip = Trip { tribes: (a, b), camps: (from, to), party: &party, food: value, goods: 0.0, gain: Some(GAIN * value), cargo: Cargo::Slaves };
    plan(world, &trip).is_none_or(|p| p.goes)
}

/// People set out. The load they come through with is the caller's to hand over;
/// what bandits take of its food is theirs already, so the caller must take the
/// whole load from whoever sent it.
fn travel(world: &mut World, trip: &Trip) -> (Passage, Vec<usize>) {
    let (from, to) = trip.camps;
    if from == NO_CAMP || to == NO_CAMP {
        return (Passage::SAFE, Vec::new());
    }
    if cut_off(world, trip.tribes.0, from, to) {
        world.stats.trade.halted += 1;
        return (Passage::HALTED, vec![from]);
    }
    let Some(plan) = plan(world, trip) else { return (Passage::SAFE, vec![from]) };
    if !plan.goes {
        world.stats.trade.halted += 1;
        return (Passage::HALTED, plan.path);
    }
    let path = plan.path;
    // Would they have gone another way with nothing to fear?
    if world.land.risk.iter().any(|&r| r > 0.0) && route(world, from, to, 0.0, tech::has_boats(world, trip.tribes.0)).is_some_and(|(p, _)| p.len() < path.len()) {
        world.stats.trade.detours += 1;
    }
    let mut party = trip.party.to_vec();
    if !plan.escorts.is_empty() {
        world.stats.trade.escorted += 1;
        for &id in &plan.escorts {
            let s = world.sim_mut(id);
            s.starvation = (s.starvation - plan.fee / plan.escorts.len() as f32).max(-1.0);
        }
        party.extend(&plan.escorts);
    }
    let steps = path.len() - 1;
    for &id in &party {
        world.sim_mut(id).starvation += EFFORT * steps as f32;
    }
    for &c in &path {
        world.land.tread(c, WEAR * party.len() as f32);
    }
    world.stats.terrain.sea_crossings += path.iter().any(|&c| world.land.is_sea(c)) as u32;
    let (a, b) = (world.tribes[trip.tribes.0].id, world.tribes[trip.tribes.1].id);
    note_route(world, &path, trip.cargo, a, trip.food + trip.goods);
    if trip.cargo != Cargo::Barter {
        world.stats.trade.shipments += 1;
    }
    let after_fee = if trip.food > 0.0 { 1.0 - plan.fee / trip.food } else { 1.0 };
    let met = bandits::waylay(world, &path, (a, b), &party, trip.food * after_fee, trip.goods);
    (Passage { went: true, kept: after_fee * met.kept, looted: met.looted, robbed_by: met.robbed_by }, path)
}

fn note_route(world: &mut World, path: &[usize], cargo: Cargo, tribe: u32, value: f32) {
    for step in path.windows(2) {
        let (from, to) = (step[0], step[1]);
        let same = |s: &&mut RouteSegment| s.cargo == cargo && ((s.from, s.to) == (from, to) || (s.from, s.to) == (to, from));
        if let Some(s) = world.recent_routes.iter_mut().find(same) {
            s.trips += 1;
            s.value += value;
        } else {
            world.recent_routes.push(RouteSegment { from, to, cargo, tribe, trips: 1, value });
        }
    }
}

/// Porters of tribe `a` take food to a camp of tribe `b` over the land: they wear
/// the way down, hire escorts if it is dangerous, and may be waylaid. Tribute
/// and the price of a slave always go; a gift may stay at home. Both tribes go by
/// their places in `World::tribes`, and nobody changes tribe on the way.
///
/// Whatever bandits took is theirs already: the caller takes all of `food_value`
/// from the sender, and gives `kept` of it to whoever it was for.
#[allow(clippy::too_many_arguments)]
pub fn escort_shipment(world: &mut World, a: usize, b: usize, from: usize, to: usize, porters: &[SimId], food_value: f32, cargo: Cargo) -> Passage {
    let gain = matches!(cargo, Cargo::Gift | Cargo::Barter).then_some(GAIN * food_value);
    travel(world, &Trip { tribes: (a, b), camps: (from, to), party: porters, food: food_value, goods: 0.0, gain, cargo }).0
}

/// Carriers sat down with someone at the other end.
pub(crate) fn meet(world: &mut World, carriers: &[SimId], host: SimId) {
    for &c in carriers {
        if c != host && world.sim(c).alive && world.sim(host).alive {
            world.trade_contacts.push((c, host));
        }
    }
}

// ---- Barter ----

/// What something is worth, in months of food.
pub fn price(artifact: Artifact) -> f32 {
    match artifact {
        Artifact::Woollens => 1.2,
        a => 1.0 + 0.6 * a.work_cost() + a.food_cost(),
    }
}

/// Food someone could part with, and whether it is grain.
#[derive(Clone, Copy, Debug)]
struct Larder {
    keeper: SimId,
    spare: f32,
    grain: bool,
}

/// Who has something to sell: one they have no use for, or one they would make.
#[derive(Clone, Copy, Debug)]
struct Source {
    owner: SimId,
    made: bool,
}

/// What a camp has to offer this month, and what it lacks.
#[derive(Clone, Debug)]
struct Stall {
    tribe: usize,
    cell: usize,
    members: Vec<SimId>,
    /// Mean food debt of its people, 0 to 1.
    hunger: f32,
    larder: Option<Larder>,
    goods: [Option<Source>; Artifact::COUNT],
    wants: [Option<SimId>; Artifact::COUNT],
    wool: Option<SimId>,
    wants_wool: Option<SimId>,
    market: bool,
    wheel: bool,
    pottery: bool,
    writes: bool,
    boats: bool,
    /// Tribes where someone here has a gift partner.
    partners: Vec<u32>,
}

/// Who keeps the food someone lives on in their camp: the head of their network there.
pub(crate) fn keeper(world: &World, id: SimId) -> SimId {
    let mut top = id;
    // Nobody follows anyone who follows them, but it costs nothing to be sure.
    for _ in 0..64 {
        let s = world.sim(top);
        match s.patron.filter(|&p| world.sim(p).alive && world.sim(p).camp == s.camp && world.sim(p).tribe == s.tribe) {
            Some(p) => top = p,
            None => break,
        }
    }
    top
}

fn larder(world: &World, cells: &[usize], members: &[SimId]) -> Option<Larder> {
    let months = farm::months_to_harvest(world, cells) as f32;
    let mut best: Option<Larder> = None;
    // Whose food each of them lives on, worked out once anyone has any.
    let mut keepers: Vec<SimId> = Vec::new();
    for &keeper in members {
        let s = world.sim(keeper);
        if !s.is_adult() || s.is_bound(world.month) || s.store.max(s.grain) < LEAST {
            continue;
        }
        let needs = |who: &mut dyn Iterator<Item = SimId>| who.map(|id| food::need(world, id)).sum::<f32>();
        let grain = if s.grain >= LEAST { s.grain - months * needs(&mut farm::table(world, keeper).into_iter()) - farm::seed_for(s) } else { 0.0 };
        if s.store >= LEAST && keepers.is_empty() {
            keepers = members.iter().map(|&id| self::keeper(world, id)).collect();
        }
        let mut below = members.iter().zip(&keepers).filter(|x| *x.1 == keeper).map(|x| *x.0);
        let store = if s.store >= LEAST { s.store - KEPT_BACK * needs(&mut below) } else { 0.0 };
        let spare = grain.max(store);
        if spare >= LEAST && best.is_none_or(|b| spare > b.spare) {
            best = Some(Larder { keeper, spare, grain: grain > store });
        }
    }
    best
}

/// Whether someone could have something they made ready to barter this month.
fn makes(world: &World, s: &Sim, artifact: Artifact) -> bool {
    if !tech::knows(s.knows, artifact.tech()) {
        return false;
    }
    let able = if artifact.is_heavy() {
        // It takes a smith months, and food for materials: one comes off the anvil now and then.
        let months = artifact.work_cost().ceil() as u32;
        world.cfg.war_prep && specialists::is_smith(s) && (world.month + s.id).is_multiple_of(months) && world.sim(keeper(world, s.id)).store >= artifact.food_cost()
    } else {
        !world.cfg.skills || s.skills[skills::CRAFTING] >= SKILLED || specialists::is_smith(s)
    };
    able && s.starvation < TOO_HUNGRY - MAKING && !travelled(world, s.id) && (artifact != Artifact::Woollens || s.wool >= 1.0)
}

/// Whether someone has a use for something they lack.
fn wants(s: &Sim, artifact: Artifact) -> bool {
    match artifact {
        Artifact::Clothing => tech::lacks(&s.goods, artifact),
        Artifact::Woollens => !tech::has(&s.goods, artifact),
        _ => s.is_adult() && tech::lacks(&s.goods, artifact) && tech::can_use(s.knows, artifact) && (!artifact.is_heavy() || specialists::goes_to_war(s)),
    }
}

/// See what a camp has and wants.
fn stall(world: &World, tribe: usize, cell: usize, mut members: Vec<SimId>) -> Stall {
    members.retain(|&id| world.sim(id).alive);
    let people = || members.iter().map(|&id| world.sim(id));
    let larder = larder(world, &world.tribes[tribe].cells, &members);
    let payer = larder.map(|l| l.keeper);
    let mut goods: [Option<Source>; Artifact::COUNT] = [None; Artifact::COUNT];
    let mut wanted: [Option<SimId>; Artifact::COUNT] = [None; Artifact::COUNT];
    // Nobody makes two things in a month if someone else can.
    let mut busy: Vec<SimId> = Vec::new();
    let traders: Vec<&Sim> = people().filter(|s| s.is_adult() && !s.is_bound(world.month)).collect();
    for a in Artifact::ALL {
        let k = a as usize;
        let traders = || traders.iter().copied();
        let extra = traders().find(|s| s.goods[k] >= 2).map(|s| Source { owner: s.id, made: false });
        goods[k] = extra.or_else(|| {
            let mut makers = traders().filter(|s| makes(world, s, a));
            let first = makers.next()?;
            let free = std::iter::once(first).chain(makers).find(|s| !busy.contains(&s.id)).unwrap_or(first);
            busy.push(free.id);
            Some(Source { owner: free.id, made: true })
        });
        // Whoever pays comes first.
        wanted[k] = payer.filter(|&p| wants(world.sim(p), a)).or_else(|| people().find(|s| payer.is_some() && s.bond.is_none() && wants(s, a)).map(|s| s.id));
    }
    let mut partners: Vec<u32> = people().flat_map(|s| &s.gift_partners).map(|g| world.sim(g.partner)).filter(|p| p.alive).map(|p| p.tribe).collect();
    partners.sort_unstable();
    partners.dedup();
    let weaves = |s: &&Sim| s.is_adult() && !s.is_bound(world.month) && tech::knows(s.knows, Tech::Husbandry) && s.wool < 1.0 && !tech::has(&s.goods, Artifact::Woollens);
    Stall {
        hunger: people().map(|s| s.starvation.clamp(0.0, 1.0)).sum::<f32>() / members.len().max(1) as f32,
        wool: people().filter(|s| !s.is_bound(world.month)).find(|s| s.wool >= 2.0 * WOOL).map(|s| s.id),
        wants_wool: people().find(weaves).map(|s| s.id),
        market: is_market(world, cell),
        wheel: tech::any_masters(world, &members, Tech::Wheel),
        pottery: tech::any_masters(world, &members, Tech::Pottery),
        writes: world.cfg.writing && (world.tribes[tribe].records >= RECORDS || people().any(|s| s.is_adult() && writing::literate(s))),
        boats: tech::has_boats(world, tribe),
        larder,
        goods,
        wants: wanted,
        partners,
        tribe,
        cell,
        members,
    }
}

/// Whether a camp on a parcel is somewhere people come to barter.
fn is_market(world: &World, cell: usize) -> bool {
    urban::tier(world, cell) >= Tier::Village || world.land.road[cell] >= MARKET_ROAD
}

/// Camps of a tribe where people come to barter. `World::markets` is empty until
/// the month's barter, so this looks at the places themselves.
pub(crate) fn markets_of(world: &World, tribe: &Tribe) -> usize {
    if !on(world) || tribe.outcast.is_some() {
        return 0;
    }
    let camps: BTreeSet<usize> = tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.camp != NO_CAMP).map(|s| s.camp).collect();
    camps.into_iter().filter(|&c| is_market(world, c)).count()
}

/// Whether tribes are overlord and tributary.
pub(crate) fn bound_by_tribute(world: &World, a: u32, b: u32) -> bool {
    let pays = |x: u32, y: u32| world.tribes.iter().find(|t| t.id == x).and_then(|t| t.pays_to).is_some_and(|bond| bond.to == y);
    world.cfg.tributaries && (pays(a, b) || pays(b, a))
}

/// How gladly people of one camp go to another to barter, or 0 if they don't.
fn affinity(world: &World, from: &Stall, to: &Stall) -> f32 {
    let walk = camp::distance(world, from.cell, to.cell);
    let steps = if from.boats { walk.min(world.land.hex_distance(from.cell, to.cell)) } else { walk };
    if from.cell == to.cell || steps > REACH + if from.writes { WRITTEN_REACH } else { 0 } {
        return 0.0;
    }
    let near = 1.0 / (1.0 + FAR * steps as f32);
    let market = if to.market { MARKET_DRAW } else { 0.0 };
    if from.tribe == to.tribe {
        return near * (1.0 + market);
    }
    let (a, b) = (world.tribes[from.tribe].id, world.tribes[to.tribe].id);
    let relation = world.relation(a, b);
    let tribute = bound_by_tribute(world, a, b);
    if relation < HOSTILE && !(tribute && relation > 2.5 * HOSTILE) {
        return 0.0;
    }
    let introduced = from.partners.contains(&b) || relation >= FRIENDLY || tribute;
    if !introduced && !from.writes && !(to.market && relation >= 0.0) {
        return 0.0;
    }
    near * (1.0 + market + FRIEND_DRAW * relation.max(0.0) + if tribute { TRIBUTE_DRAW } else { 0.0 })
}

/// Most food the buyers would pay the sellers, for everything they could use.
fn worth(sells: &Stall, buys: &Stall) -> f32 {
    let Some(larder) = buys.larder else { return 0.0 };
    let goods: f32 = Artifact::ALL.iter().filter(|&&a| sells.goods[a as usize].is_some() && buys.wants[a as usize].is_some()).map(|&a| price(a)).sum();
    let wool = if sells.wool.is_some() && buys.wants_wool.is_some() { WOOL * WOOL_PRICE } else { 0.0 };
    let most = larder.spare.min(goods + wool);
    if most < LEAST { 0.0 } else { most * (1.0 + sells.hunger) }
}

/// A month of barter between all camps. Every tribe is in its place, and nobody
/// changes tribe.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let camps: Vec<_> = camp::all_camps(world).into_iter().filter(|&(t, cell, _)| cell != NO_CAMP && world.tribes[t].outcast.is_none()).collect();
    find_markets(world, &camps);
    let mut stalls: Vec<Stall> = camps.into_iter().map(|(t, cell, members)| stall(world, t, cell, members)).collect();
    let mut order: Vec<usize> = (0..stalls.len()).collect();
    order.shuffle(&mut world.trade_rng);
    for i in order {
        let eager = stalls[i].market || stalls[i].hunger > 0.1;
        for _ in 0..1 + stalls[i].market as usize {
            let mut best: Option<(usize, bool, f32)> = None;
            for j in 0..stalls.len() {
                let (selling, buying) = (worth(&stalls[i], &stalls[j]), worth(&stalls[j], &stalls[i]));
                if j == i || selling.max(buying) <= 0.0 {
                    continue;
                }
                let pull = selling.max(buying) * affinity(world, &stalls[i], &stalls[j]);
                if pull > best.map_or(0.0, |b| b.2) {
                    best = Some((j, selling >= buying, pull));
                }
            }
            let Some((j, sells, _)) = best else { break };
            if !world.trade_rng.gen_bool(if eager { EAGER_RATE } else { TRADE_RATE }) || !deal(world, &stalls[i], &stalls[j], sells) {
                break;
            }
            for k in [i, j] {
                let old = &mut stalls[k];
                let (tribe, cell, members) = (old.tribe, old.cell, std::mem::take(&mut old.members));
                stalls[k] = stall(world, tribe, cell, members);
            }
        }
    }
    bridges(world);
    let count = |least: f32| world.land.road.iter().filter(|&&r| r >= least).count() as u32;
    let (tracks, roads) = (count(land::TRACK), count(land::ROAD));
    let t = &mut world.stats.trade;
    (t.tracks_active, t.roads_active) = (tracks, roads);
    t.roads_peak = t.roads_peak.max(roads);
}

// ---- Bridges ----

/// Tribes with land by a river build bridges where many pass, and old ones that
/// nobody uses or looks after fall. Draws nothing where there are no rivers.
fn bridges(world: &mut World) {
    if !world.cfg.terrain {
        return;
    }
    let edges = |marks: &[u8], land: &Land| -> Vec<(usize, usize)> {
        let near = (0..land.len()).filter(|&c| marks[c] != 0).flat_map(|c| land.neighbours(c).into_iter().map(move |n| (c, n)));
        near.filter(|&(a, b)| a < b && land.side_between(a, b).is_some_and(|i| marks[a] & 1 << i != 0)).collect()
    };
    for (a, b) in edges(&world.land.bridge_edge, &world.land) {
        let land = &world.land;
        if [a, b].iter().any(|&c| land.owner[c] != NO_OWNER || land.road[c] >= UNUSED) {
            continue;
        }
        // Stone lasts, where any people around still know how to set it.
        let around = |t: &crate::world::Tribe| [a, b].iter().any(|&c| land.neighbours(c).iter().any(|&n| land.owner[n] == t.id));
        let kept = world.tribes.iter().any(|t| around(t) && tech::any_masters(world, &t.members, Tech::Masonry));
        if world.trade_rng.gen_bool(BRIDGE_FALLS * if kept { tech::MASON_DECAY as f64 } else { 1.0 }) {
            world.land.set_bridge_edge(a, b, false);
        }
    }
    let rivers = edges(&world.land.river_edge, &world.land);
    if rivers.is_empty() {
        return;
    }
    for t in 0..world.tribes.len() {
        if let Some((a, b)) = crossing_wanted(world, t, &rivers) {
            build_bridge(world, t, a, b);
        }
    }
}

/// Those of tribe `t` who could work on a bridge between two parcels this month.
fn bridge_crew(world: &World, t: usize, a: usize, b: usize) -> Vec<SimId> {
    let near = |s: &Sim| s.camp == NO_CAMP || [a, b].iter().any(|&c| camp::distance(world, s.camp, c) <= BRIDGE_REACH);
    let can = |&id: &SimId| {
        let s = world.sim(id);
        fit(world, s) && s.starvation <= 0.0 && near(s)
    };
    world.tribes[t].members.iter().copied().filter(can).collect()
}

/// Where tribe `t` would build a bridge: on the busiest crossing by its land that
/// has none, nor another a stone's throw off, and that it can raise a crew for.
fn crossing_wanted(world: &World, t: usize, rivers: &[(usize, usize)]) -> Option<(usize, usize)> {
    let (land, tribe) = (&world.land, &world.tribes[t]);
    if tribe.outcast.is_some() || tribe.cells.is_empty() {
        return None;
    }
    // One with a track on both banks before one with a road along the river.
    let busy = |&(a, b): &(usize, usize)| (land.road[a].min(land.road[b]), land.road[a].max(land.road[b]));
    rivers
        .iter()
        .copied()
        .filter(|&(a, b)| land.owner[a] == tribe.id || land.owner[b] == tribe.id)
        .filter(|&(a, b)| land.bridge_edge[a] == 0 && land.bridge_edge[b] == 0 && busy(&(a, b)).1 >= land::TRACK)
        .filter(|&(a, b)| bridge_crew(world, t, a, b).len() >= BRIDGE_CREW)
        .max_by(|x, y| busy(x).partial_cmp(&busy(y)).unwrap_or(Ordering::Equal).then(y.cmp(x)))
}

/// People of tribe `t` who live near a crossing may build a bridge there: of
/// timber if any of the tribe can build a palisade, of stone if any is a mason.
fn build_bridge(world: &mut World, t: usize, a: usize, b: usize) {
    let members = &world.tribes[t].members;
    let mason = tech::any_masters(world, members, Tech::Masonry);
    if !mason && !members.iter().map(|&id| world.sim(id)).any(|s| s.alive && s.is_adult() && tech::knows(s.knows, Tech::Fortification)) {
        return;
    }
    let mut crew = bridge_crew(world, t, a, b);
    if crew.len() < BRIDGE_CREW || !world.trade_rng.gen_bool(BRIDGE_RATE * if mason { MASONS_BRIDGE } else { 1.0 }) {
        return;
    }
    crew.sort_by(|&x, &y| world.sim(x).starvation.total_cmp(&world.sim(y).starvation).then(x.cmp(&y)));
    for &id in &crew[..BRIDGE_CREW] {
        world.sim_mut(id).starvation += BRIDGE_FOOD;
    }
    world.land.set_bridge_edge(a, b, true);
    world.stats.terrain.bridges_built += 1;
    let first = world.stats.terrain.bridges_built == 1;
    let tribe = world.tribes[t].id;
    let tail = if first { ", the first anywhere" } else { "" };
    world.chronicle(ChronicleKind::Tribe, if first { 2 } else { 1 }, tribe, format!("The {} built a bridge across the river{tail}", people(tribe)));
}

fn find_markets(world: &mut World, camps: &[(usize, usize, Vec<SimId>)]) {
    let mut markets: Vec<Market> = Vec::new();
    for (t, cell, members) in camps {
        if !is_market(world, *cell) {
            continue;
        }
        let here = Market { cell: *cell, tribe: world.tribes[*t].id, people: members.len(), deals: 0, food: 0.0 };
        match markets.iter_mut().find(|m| m.cell == *cell) {
            Some(m) if m.people >= here.people => {}
            Some(m) => *m = here,
            None => markets.push(here),
        }
    }
    markets.sort_by_key(|m| m.cell);
    world.stats.trade.markets_peak = world.stats.trade.markets_peak.max(markets.len() as u32);
    world.markets = markets;
}

/// Something agreed on: what, from whom, for whom, and the price.
#[derive(Clone, Copy, Debug)]
enum Item {
    Thing(Artifact, Source, SimId),
    Wool(SimId, SimId),
}

impl Item {
    fn price(self) -> f32 {
        match self {
            Item::Thing(a, ..) => price(a),
            Item::Wool(..) => WOOL * WOOL_PRICE,
        }
    }

    fn seller(self) -> SimId {
        match self {
            Item::Thing(_, source, _) => source.owner,
            Item::Wool(owner, _) => owner,
        }
    }
}

/// People of camp `from` walk to camp `to` to sell what they have for food, or to
/// buy with theirs. Returns whether anyone went.
fn deal(world: &mut World, from: &Stall, to: &Stall, sells: bool) -> bool {
    let (seller, buyer) = if sells { (from, to) } else { (to, from) };
    let Some(larder) = buyer.larder else { return false };
    let first = if sells { seller.goods.iter().flatten().next().map(|s| s.owner).or(seller.wool) } else { Some(larder.keeper) };
    let party = porters(world, from.tribe, from.cell, worth(seller, buyer).min(larder.spare), first);
    if party.is_empty() {
        return false;
    }
    // The dearest first, as far as the food and the porters go.
    let mut items: Vec<Item> = Artifact::ALL.iter().filter_map(|&a| Some(Item::Thing(a, seller.goods[a as usize]?, buyer.wants[a as usize]?))).collect();
    items.extend(seller.wool.zip(buyer.wants_wool).map(|(owner, who)| Item::Wool(owner, who)));
    items.sort_by(|x, y| y.price().total_cmp(&x.price()));
    let carried = LOAD * party.len() as f32 * if from.wheel { CARTED } else { 1.0 };
    let (mut food, mut makers) = (0.0, Vec::new());
    items.retain(|item| {
        let made = matches!(item, Item::Thing(_, Source { made: true, .. }, _));
        // Nobody makes more than one thing in a month.
        let can = food + item.price() <= larder.spare.min(carried) && !(made && makers.contains(&item.seller()));
        if can {
            food += item.price();
            if made {
                makers.push(item.seller());
            }
        }
        can
    });
    if items.is_empty() {
        return false;
    }
    let trip = Trip { tribes: (from.tribe, to.tribe), camps: (from.cell, to.cell), party: &party, food, goods: food, gain: Some(GAIN * 2.0 * food), cargo: Cargo::Barter };
    let (passage, path) = travel(world, &trip);
    if !passage.went {
        return false;
    }
    let lost = transit_loss(world, &path, from.wheel, from.pottery);
    let payer = world.sim_mut(larder.keeper);
    if larder.grain {
        payer.grain -= food;
    } else {
        payer.store -= food;
    }
    for item in &items {
        hand_over(world, *item, &passage);
        let share = item.price() * passage.kept * (1.0 - lost);
        feed(world, item.seller(), &seller.members, share);
    }
    let abroad = from.tribe != to.tribe;
    let t = &mut world.stats.trade;
    t.trips += 1;
    t.food_traded += food;
    t.food_lost += food * passage.kept * lost;
    t.abroad += abroad as u32;
    if let Some(m) = world.markets.iter_mut().find(|m| m.cell == to.cell) {
        m.deals += 1;
        m.food += food;
        t.at_market += 1;
    }
    let host = if sells { larder.keeper } else { items[0].seller() };
    meet(world, &party, host);
    // They sit down with others there too.
    for &carrier in &party {
        if let Some(&other) = to.members.choose(&mut world.trade_rng) {
            meet(world, &[carrier], other);
        }
    }
    if abroad {
        let (a, b) = (world.tribes[from.tribe].id, world.tribes[to.tribe].id);
        if world.relation(a, b) < WARM_ENOUGH {
            world.shift_relation(a, b, WARMTH);
        }
    }
    true
}

/// Something sold changes hands, or falls to whoever robbed them.
fn hand_over(world: &mut World, item: Item, passage: &Passage) {
    let robber = passage.robbed_by.filter(|_| world.trade_rng.gen_bool((1.0 - passage.kept).clamp(0.0, 1.0) as f64));
    match item {
        Item::Thing(artifact, source, recipient) => {
            let k = artifact as usize;
            let s = world.sim_mut(source.owner);
            if !source.made {
                s.goods[k] -= 1;
            } else {
                s.starvation += MAKING;
                s.made = s.made.saturating_add(1);
                if artifact == Artifact::Woollens {
                    s.wool -= 1.0;
                }
                let keeper = keeper(world, source.owner);
                let k = world.sim_mut(keeper);
                k.store = (k.store - artifact.food_cost()).max(0.0);
                world.stats.goods_built += 1;
            }
            if let Some(band) = robber {
                bandits::take_goods(world, band, artifact);
            } else {
                let g = &mut world.sim_mut(recipient).goods[k];
                *g = g.saturating_add(1);
                world.stats.trade.goods_traded += 1;
            }
        }
        Item::Wool(owner, recipient) => {
            world.sim_mut(owner).wool -= WOOL;
            // Robbers have no use for it, and leave it in the ditch.
            if robber.is_none() {
                world.sim_mut(recipient).wool += WOOL;
                world.stats.trade.wool_traded += WOOL;
            }
        }
    }
}

/// Food someone earned: they eat, then their household, and the rest goes into
/// the store they live from. If they are gone, their camp has it.
fn feed(world: &mut World, id: SimId, camp: &[SimId], food: f32) {
    let Some(id) = std::iter::once(id).chain(camp.iter().copied()).find(|&m| world.sim(m).alive && world.sim(m).is_adult()) else { return };
    let mut left = crime::eat_one(world, id, food);
    let family: Vec<SimId> = marriage::spouses(world.sim(id)).into_iter().chain(farm::young(world, id)).filter(|&f| world.sim(f).alive).collect();
    for f in family {
        left = crime::eat_one(world, f, left);
    }
    let keeper = keeper(world, id);
    world.sim_mut(keeper).store += left;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disease;
    use crate::exchange::Gift;
    use crate::sim::ages;
    use crate::specialists::Role;
    use crate::tribute::Bond;
    use crate::world::Config;

    /// Where the two tribes live, on a map of 8 by 8: four steps apart.
    const HERE: usize = 0;
    const THERE: usize = 4;

    /// Two tribes of six adults, each in one camp, with nothing to their names
    /// and nothing they know how to make.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 6, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.land.owner.fill(NO_OWNER);
        for (t, cell) in [(0, HERE), (1, THERE)] {
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = w.tribes[t].id;
            for id in w.tribes[t].members.clone() {
                let tribe = w.tribes[t].id;
                let s = w.sim_mut(id);
                (s.age, s.partner, s.camp, s.tribe) = (ages::ADULT + 100, None, cell, tribe);
                (s.store, s.grain, s.starvation, s.knows, s.role) = (0.0, 0.0, 0.0, 0, None);
                (s.goods, s.gift_partners) = ([0; Artifact::COUNT], Vec::new());
            }
            w.tribes[t].chief = None;
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, a, b)
    }

    /// The second tribe has food to spare and wants a tool the first has two of.
    fn barter() -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = world();
        w.sim_mut(a[0]).goods[Artifact::Bow as usize] = 2;
        w.sim_mut(a[0]).starvation = 0.4;
        w.sim_mut(b[0]).store = 20.0;
        w.sim_mut(b[0]).knows = tech::with(&[Tech::Bow]);
        let partner = Gift { partner: b[0], balance: 0.0 };
        w.sim_mut(a[0]).gift_partners.push(partner);
        let partner = Gift { partner: a[0], balance: 0.0 };
        w.sim_mut(b[0]).gift_partners.push(partner);
        (w, a, b)
    }

    /// Months of barter until something changes hands, or as many as there are.
    fn until_traded(w: &mut World, months: u32) {
        for _ in 0..months {
            dawn(w);
            month(w);
            if w.stats.trade.trips > 0 {
                break;
            }
        }
    }

    #[test]
    fn a_road_draws_travellers_and_danger_sends_them_round() {
        let (mut w, ..) = world();
        let direct = route(&w, HERE, THERE, CAUTION, false).unwrap();
        assert_eq!(direct.0, [0, 1, 2, 3, 4]);
        assert!((direct.1 - 4.0).abs() < 1e-5);
        // A road along the next row is worth two more steps.
        w.land.road[8..13].fill(1.5);
        assert_eq!(route(&w, HERE, THERE, CAUTION, false).unwrap().0, [0, 8, 9, 10, 11, 12, 4]);
        // Robbers on it are not.
        w.land.risk[10] = 0.8;
        let (round, _) = route(&w, HERE, THERE, CAUTION, false).unwrap();
        assert!(!round.contains(&10), "{round:?}");
        assert!(route(&w, HERE, THERE, 0.0, false).unwrap().0.contains(&10), "the fearless go straight");
        assert_eq!(route(&w, HERE, HERE, CAUTION, false), Some((vec![HERE], 0.0)));
        assert_eq!(route(&w, HERE, 64, CAUTION, false), None);
    }

    #[test]
    fn journeys_make_roads_and_roads_grow_over() {
        let (mut w, a, _) = world();
        for _ in 0..30 {
            escort_shipment(&mut w, 0, 1, HERE, THERE, &a[..2], 2.0, Cargo::Tribute);
        }
        assert!((0..5).all(|c| w.land.road[c] >= land::ROAD), "{:?}", &w.land.road[..5]);
        assert_eq!(w.land.road[8], 0.0, "nobody went that way");
        assert_eq!(w.recent_routes.len(), 4);
        assert!(w.recent_routes.iter().all(|s| s.trips == 30 && s.cargo == Cargo::Tribute));
        assert_eq!(w.stats.trade.shipments, 30);
        let was = w.land.road[2];
        dawn(&mut w);
        assert!((w.land.road[2] - 0.98 * was).abs() < 1e-5);
        assert!(w.recent_routes.is_empty());
        for _ in 0..360 {
            w.land.overgrow();
        }
        assert!(w.land.road.iter().all(|&r| r == 0.0));
    }

    #[test]
    fn a_hungry_camp_gets_food_for_what_it_has_to_spare() {
        let (mut w, a, b) = barter();
        until_traded(&mut w, 40);
        let t = &w.stats.trade;
        assert_eq!((t.trips, t.goods_traded, t.abroad), (1, 1, 1));
        assert_eq!(t.food_traded, price(Artifact::Bow));
        assert_eq!(w.sim(b[0]).store, 20.0 - price(Artifact::Bow));
        assert!(b.iter().any(|&id| w.sim(id).goods[Artifact::Bow as usize] == 1));
        assert_eq!(w.sim(a[0]).goods[Artifact::Bow as usize], 1, "they keep one");
        // The seller ate, and what was left went into the store.
        let got = 0.4 - w.sim(a[0]).starvation + w.sim(a[0]).store;
        let due = price(Artifact::Bow) - w.stats.trade.food_lost;
        assert!((got - due).abs() < 0.1, "{got} of {due}");
        assert!(w.stats.trade.food_lost > 0.0);
        assert!(w.relation(w.tribes[0].id, w.tribes[1].id) > 0.0);
        assert!(w.trade_contacts.iter().any(|&(x, y)| a.contains(&x) != a.contains(&y)));
        assert!(w.land.road[2] > 0.0);
    }

    #[test]
    fn strangers_need_an_introduction_or_letters_and_enemies_do_not_barter() {
        let trades = |set: &dyn Fn(&mut World)| {
            let (mut w, a, b) = barter();
            for id in [a[0], b[0]] {
                w.sim_mut(id).gift_partners.clear();
            }
            set(&mut w);
            until_traded(&mut w, 40);
            w.stats.trade.trips > 0
        };
        let ids = |w: &World| (w.tribes[0].id, w.tribes[1].id);
        assert!(!trades(&|_| ()), "strangers");
        assert!(trades(&|w| w.tribes[0].records = 1.0), "those who write");
        assert!(!trades(&|w| {
            w.tribes[0].records = 1.0;
            w.cfg.writing = false;
        }));
        let relate = |w: &mut World, by: f32| {
            let (x, y) = ids(w);
            w.shift_relation(x, y, by);
        };
        assert!(trades(&|w| relate(w, 0.3)), "friends");
        assert!(!trades(&|w| {
            w.tribes[0].records = 1.0;
            relate(w, -0.3);
        }));
        // An overlord's people come and go even if they aren't loved.
        assert!(trades(&|w| {
            relate(w, -0.3);
            let to = w.tribes[0].id;
            w.tribes[1].pays_to = Some(Bond { to, since: 0, paid: 0.0 });
        }));
    }

    #[test]
    fn letters_take_people_further() {
        let reaches = |cell: usize, writes: bool| {
            let (mut w, _, b) = barter();
            for id in b {
                w.sim_mut(id).camp = cell;
            }
            let mut stalls = [stall(&w, 0, HERE, w.tribes[0].members.clone()), stall(&w, 1, cell, w.tribes[1].members.clone())];
            stalls[0].writes = writes;
            affinity(&w, &stalls[0], &stalls[1]) > 0.0
        };
        assert!(reaches(4, false) && !reaches(5, false));
        assert!(reaches(6, true) && !reaches(7, true));
    }

    #[test]
    fn carts_and_pots_and_roads_bring_more_through() {
        let (mut w, ..) = world();
        let path = [0, 1, 2, 3, 4];
        let bare = transit_loss(&w, &path, false, false);
        assert!((bare - 4.0 * TRANSIT_LOSS).abs() < 1e-6);
        assert!((transit_loss(&w, &path, true, false) - 0.5 * bare).abs() < 1e-6);
        assert!((transit_loss(&w, &path, false, true) - 0.7 * bare).abs() < 1e-6);
        w.land.road.fill(1.2);
        assert!((transit_loss(&w, &path, false, false) - 0.5 * bare).abs() < 1e-6);
    }

    #[test]
    fn carts_carry_more() {
        let sold = |wheel: bool| {
            let (mut w, a, b) = barter();
            // Only one of them can go, and there is more to sell than they can carry.
            for &id in &a[1..] {
                w.sim_mut(id).starvation = 2.0;
            }
            for k in [Artifact::SpearThrower, Artifact::Bow, Artifact::Nets] {
                w.sim_mut(a[0]).goods[k as usize] = 2;
                w.sim_mut(b[0]).knows |= tech::with(&[k.tech()]);
            }
            let (mut from, to) = (stall(&w, 0, HERE, a), stall(&w, 1, THERE, b));
            from.wheel = wheel;
            assert!(deal(&mut w, &from, &to, true));
            w.stats.trade.goods_traded
        };
        assert_eq!((sold(false), sold(true)), (2, 3));
    }

    #[test]
    fn smiths_forge_for_others_and_the_unskilled_make_nothing_to_sell() {
        let (mut w, a, _) = world();
        let smith = a[0];
        w.sim_mut(smith).knows = tech::with(&[Tech::BronzeWeapon, Tech::Bow]);
        w.sim_mut(smith).skills[skills::CRAFTING] = 0.0;
        assert!(!makes(&w, w.sim(smith), Artifact::Bow));
        w.sim_mut(smith).skills[skills::CRAFTING] = 0.9;
        assert!(makes(&w, w.sim(smith), Artifact::Bow));
        let forges = |w: &mut World| {
            (0..12).filter(|&m| {
                w.month = m;
                makes(w, w.sim(smith), Artifact::BronzeWeapon)
            }).count()
        };
        assert_eq!(forges(&mut w), 0, "not a smith");
        w.sim_mut(smith).role = Some(Role::Smith);
        assert_eq!(forges(&mut w), 0, "nothing to pay for metal with");
        w.sim_mut(smith).store = 5.0;
        assert_eq!(forges(&mut w), 3, "one takes four months");
    }

    #[test]
    fn markets_come_with_villages_and_with_roads() {
        let (mut w, a, _) = barter();
        w.cfg.urbanisation = false;
        let camps = camp::all_camps(&w);
        find_markets(&mut w, &camps);
        assert!(w.markets.is_empty());
        w.land.road[THERE] = 1.0;
        find_markets(&mut w, &camps);
        let (from, mut to) = (stall(&w, 0, HERE, a), stall(&w, 1, THERE, w.tribes[1].members.clone()));
        assert!(deal(&mut w, &from, &to, true));
        let [market] = w.markets[..] else { panic!("{:?}", w.markets) };
        assert_eq!((market.cell, market.tribe, market.people, market.deals), (THERE, w.tribes[1].id, 6, 1));
        assert_eq!(w.stats.trade.at_market, 1);
        // Everyone would rather go there.
        let draw = affinity(&w, &from, &to);
        to.market = false;
        assert!(draw > affinity(&w, &from, &to));
    }

    #[test]
    fn wool_goes_where_people_weave() {
        let (mut w, a, b) = barter();
        w.sim_mut(a[0]).goods = [0; Artifact::COUNT];
        w.sim_mut(a[0]).wool = 5.0;
        w.sim_mut(b[1]).knows = tech::with(&[Tech::Husbandry]);
        until_traded(&mut w, 60);
        assert_eq!((w.sim(a[0]).wool, w.sim(b[1]).wool), (5.0 - WOOL, WOOL));
        assert_eq!(w.stats.trade.wool_traded, WOOL);
    }

    #[test]
    fn many_crafts_and_wool_change_hands_between_tribes() {
        use Artifact::{Bow, BronzeWeapon, Clothing, IronWeapon, Shield, Woollens};
        const CRAFTS: [Artifact; 5] = [Clothing, Bow, Shield, BronzeWeapon, IronWeapon];
        let (mut w, a, b) = barter();
        w.sim_mut(a[0]).goods = [0; Artifact::COUNT];
        w.sim_mut(a[0]).wool = 5.0;
        for (&seller, k) in a[1..].iter().zip(CRAFTS) {
            w.sim_mut(seller).goods[k as usize] = 3;
        }
        let known = CRAFTS.iter().fold(tech::with(&[Tech::Husbandry]), |acc, &k| acc | tech::with(&[k.tech()]));
        for &buyer in &b {
            let s = w.sim_mut(buyer);
            (s.store, s.knows) = (20.0, known);
        }
        for _ in 0..200 {
            dawn(&mut w);
            month(&mut w);
        }
        for k in CRAFTS {
            assert!(b.iter().any(|&id| w.sim(id).goods[k as usize] > 0), "{k:?} never crossed: {:?}", w.stats.trade);
        }
        let t = &w.stats.trade;
        assert!(t.wool_traded >= WOOL && b.iter().any(|&id| w.sim(id).wool > 0.0 || tech::has(&w.sim(id).goods, Woollens)), "{t:?}");
        assert!(t.abroad > 0 && t.goods_traded >= CRAFTS.len() as u32, "{t:?}");
    }

    #[test]
    fn sickness_travels_with_carriers() {
        let carried = |trade: bool| {
            let (mut w, a, b) = world();
            w.cfg.trade = trade;
            w.strains.push(disease::Strain { deadly: 0.0, catching: 1.0 });
            for _ in 0..12 {
                w.sim_mut(a[0]).sick = Some(0);
                w.trade_contacts = vec![(a[0], b[0])];
                disease::disease_stage(&mut w);
            }
            (w.stats.trade.disease_carried, w.sim(b[0]).immune.contains(&0) || w.sim(b[0]).sick == Some(0))
        };
        assert_eq!(carried(true), (1, true));
        assert_eq!(carried(false).0, 0);
    }

    #[test]
    fn the_frightened_take_company_go_round_or_stay_at_home() {
        let (mut w, a, _) = world();
        let go = |w: &mut World, cargo| escort_shipment(w, 0, 1, HERE, THERE, &a[..1], 4.0, cargo);
        let calm = go(&mut w, Cargo::Gift);
        assert_eq!((calm.went, calm.kept), (true, 1.0));
        assert_eq!((w.stats.trade.escorted, w.stats.trade.detours, w.stats.trade.halted), (0, 0, 0));
        // Danger halfway: they go round.
        w.land.risk[2] = 0.6;
        assert!(go(&mut w, Cargo::Gift).went);
        assert_eq!((w.stats.trade.detours, w.stats.trade.halted), (1, 0));
        // Everywhere: a fighter goes along, for some food.
        w.land.risk.fill(0.1);
        w.sim_mut(a[3]).role = Some(Role::Fighter);
        w.sim_mut(a[3]).starvation = 0.5;
        let guarded = go(&mut w, Cargo::Gift);
        assert!(guarded.went && guarded.kept < 1.0, "{guarded:?}");
        assert_eq!(w.stats.trade.escorted, 1);
        assert!(w.sim(a[3]).starvation < 0.5 - 0.5 * ESCORT_FEE);
        // Too much of it, and gifts stay at home, but tribute is owed.
        w.land.risk.fill(1.0);
        assert_eq!(go(&mut w, Cargo::Gift), Passage::HALTED);
        assert_eq!(w.stats.trade.halted, 1);
        assert!(!dares(&w, 0, 1, HERE, THERE, 4.0));
        assert!(go(&mut w, Cargo::Tribute).went);
    }

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there was trade (at f6ea5f8).
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(3, 0, 0x135f_996e), (8, 4, 0x0a2c_9036)] {
            let mut w = World::new(Config { years: 40, farming_tribes, trade: false, bandits: false, ..Config::flat() }, seed);
            let fresh = w.trade_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert!(w.trade_rng == fresh, "no draws");
            assert!(w.land.road.iter().chain(&w.land.risk).all(|&x| x == 0.0));
            assert!(w.markets.is_empty() && w.recent_routes.is_empty() && w.recent_ambushes.is_empty());
            assert_eq!(w.stats.trade, Tally::default());
            assert_eq!(w.stats.bandits, bandits::Tally::default());
            assert!(w.tribes.iter().all(|t| t.hideout.is_none()));
        }
        // Without trade there is nobody to rob, whatever else is said.
        let end = |bandits| {
            let mut w = World::new(Config { years: 15, farming_tribes: 4, trade: false, bandits, ..Config::flat() }, 5);
            w.run();
            w.fingerprint()
        };
        assert_eq!(end(true), end(false));
    }

    #[test]
    fn a_whole_world_trades_and_comes_out_the_same_again() {
        let run = || {
            let mut w = World::new(Config { years: 60, farming_tribes: 4, ..Config::flat() }, 5);
            w.run();
            w
        };
        let w = run();
        let t = &w.stats.trade;
        assert!(t.trips > 100 && t.food_traded >= t.trips as f32 && t.markets_peak > 0 && t.tracks_active > 0, "{t:?}");
        assert!(t.shipments > 0, "{t:?}");
        let again = run();
        assert_eq!((w.fingerprint(), t, &w.stats.bandits), (again.fingerprint(), &again.stats.trade, &again.stats.bandits));
        assert!(w.sims.iter().all(|s| s.store >= -1e-3 && s.grain >= -1e-3 && s.wool >= 0.0), "nobody spends what they don't have");
    }

    #[test]
    fn goods_cross_a_strait_only_in_boats() {
        let after = |boats: bool| {
            let (mut w, a, b) = barter();
            crate::terrain::tests::lay(&mut w, crate::terrain::tests::strait());
            for (t, cell) in [(0, HERE), (1, THERE)] {
                w.land.owner[cell] = w.tribes[t].id;
            }
            if boats {
                for id in a.into_iter().chain(b) {
                    w.sim_mut(id).knows |= tech::with(&[Tech::Boats]);
                }
            }
            until_traded(&mut w, 60);
            (w.stats.trade.trips > 0, w.stats.terrain.sea_crossings > 0)
        };
        assert_eq!(after(false), (false, false));
        assert_eq!(after(true), (true, true));
    }

    /// The world of `world`, on a plain where a river runs between the first two
    /// rows of parcels.
    fn riverside() -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = world();
        crate::terrain::tests::lay(&mut w, vec![Terrain::Plains; 64]);
        for x in 0..8 {
            for n in w.land.neighbours(x) {
                if n >= 8 {
                    w.land.set_river_edge(x, n);
                }
            }
        }
        for (t, cell) in [(0, HERE), (1, THERE)] {
            w.land.owner[cell] = w.tribes[t].id;
        }
        (w, a, b)
    }

    #[test]
    fn a_bridge_goes_where_there_is_a_crew_to_build_it() {
        let (w, ..) = riverside();
        let mut w = w;
        let rivers: Vec<(usize, usize)> = [1, 6].iter().map(|&c| (c, w.land.neighbours(c).into_iter().find(|&n| n >= 8).unwrap())).collect();
        // The busier crossing is out of reach of their one camp.
        for (&(a, b), wear) in rivers.iter().zip([1.0, 3.0]) {
            w.land.owner[a] = w.tribes[0].id;
            (w.land.road[a], w.land.road[b]) = (wear, wear);
        }
        assert_eq!(crossing_wanted(&w, 0, &rivers), Some(rivers[0]));
    }

    #[test]
    fn rivers_carry_travellers_along_and_hold_up_those_who_cross() {
        let (mut w, ..) = riverside();
        let cost = |w: &World, from, to, boats| route(w, from, to, 0.0, boats).unwrap().1;
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} for {b}");
        // Along the bank, over the plain further off, and over the river.
        near(cost(&w, 0, 4, false), 4.0 * 0.65);
        near(cost(&w, 0, 4, true), 4.0 * 0.55);
        near(cost(&w, 32, 36, false), 4.0);
        near(cost(&w, 0, 8, false), 1.45);
        w.land.set_bridge_edge(0, 8, true);
        near(cost(&w, 0, 8, false), 0.85);
        // They go out of their way for a bridge.
        w.land.set_bridge_edge(0, 8, false);
        w.land.set_bridge_edge(1, 8, true);
        assert_eq!(route(&w, 0, 8, 0.0, false).unwrap().0, [0, 8]);
        w.land.road[1] = 1.0;
        assert_eq!(route(&w, 0, 8, 0.0, false).unwrap().0, [0, 1, 8]);
        w.land.road[1] = 0.0;

        let lost = |w: &World, path: &[usize]| transit_loss(w, path, false, false);
        let plain = lost(&w, &[32, 33]);
        near(plain, TRANSIT_LOSS);
        near(lost(&w, &[0, 1]), 0.75 * plain);
        near(lost(&w, &[0, 8]), 1.25 * plain);
        near(lost(&w, &[1, 8]), plain);
    }

    #[test]
    fn people_build_bridges_where_many_pass_if_they_know_how() {
        let built = |tech: Option<Tech>, road: f32, terrain: bool| {
            let (mut w, a, _) = riverside();
            w.land.road[HERE] = road;
            if let Some(t) = tech {
                w.sim_mut(a[0]).knows |= tech::with(&[t]);
            }
            w.cfg.terrain = terrain;
            for _ in 0..200 {
                a.iter().for_each(|&id| w.sim_mut(id).starvation = 0.0);
                bridges(&mut w);
            }
            w
        };
        for t in [Tech::Fortification, Tech::Masonry] {
            let w = built(Some(t), 0.5, true);
            assert_eq!((w.stats.terrain.bridges_built, w.land.bridge_edge[HERE].count_ones()), (1, 1), "one is enough");
            let over = w.land.neighbours(HERE).into_iter().find(|&n| w.land.has_bridge(HERE, n)).unwrap();
            assert!(w.land.has_bridge(over, HERE) && w.land.crosses_river(HERE, over));
            let told: Vec<&str> = w.chronicle.iter().map(|e| &e.text[..]).filter(|t| t.contains("bridge")).collect();
            assert_eq!(told, ["The {t0} built a bridge across the river, the first anywhere"]);
        }
        for w in [built(None, 0.5, true), built(Some(Tech::Fortification), 0.1, true), built(Some(Tech::Masonry), 0.5, false)] {
            assert!(w.land.bridge_edge.iter().all(|&e| e == 0) && w.stats.terrain.bridges_built == 0);
        }
    }

    #[test]
    fn bridges_that_nobody_needs_fall() {
        let stands = |owned: bool, road: f32, mason: bool| {
            let mut months = 0;
            for seed in 0..60 {
                let (mut w, a, _) = riverside();
                w.trade_rng = rand::SeedableRng::seed_from_u64(seed);
                // On the far bank from land of theirs, or on it.
                let (x, y) = if owned { (HERE, 8) } else { (1, 9) };
                w.land.set_bridge_edge(x, y, true);
                w.land.road[x] = road;
                if mason {
                    w.sim_mut(a[0]).knows |= tech::with(&[Tech::Masonry]);
                }
                months += (0..600).take_while(|_| {
                    bridges(&mut w);
                    w.land.has_bridge(x, y)
                }).count();
            }
            months as f32 / 60.0
        };
        assert_eq!((stands(true, 0.0, false), stands(false, 0.1, false)), (600.0, 600.0));
        let (timber, stone) = (stands(false, 0.0, false), stands(false, 0.0, true));
        assert!((35.0..90.0).contains(&timber) && stone > 1.4 * timber, "{timber} {stone}");
    }
}
