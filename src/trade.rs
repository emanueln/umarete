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
//!
//! Once a people has coins (see `guilds`), buyers pay with those too, and what
//! things go for depends on the market: food is dear where people starve, and
//! tools where nobody makes them. Merchant houses live off the difference.

use crate::banking::{self, Holder, Marks};
use crate::bondage;
use crate::market;
use crate::coin;
use crate::copper;
use crate::pricefix;
use crate::publicworks;
use crate::reputation;
use crate::speculation;
use crate::statecraft;
use crate::piracy;
use crate::sieges;
use crate::arms;
use crate::letters;
use crate::civic;
use crate::ships::{self, Hull};
use crate::cloth;
use crate::luxury::{self, Luxury};
use crate::nomads;
use crate::pantheon;
use crate::bandits;
use crate::brewing;
use crate::camp::{self, NO_CAMP};
use crate::crime;
use crate::farm;
use crate::food;
use crate::herds;
use crate::guilds;
use crate::land::{self, Land, NO_OWNER, Terrain};
use crate::marriage;
use crate::mining::{self, Deposit, Ores};
use crate::money;
use crate::ores;
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::specialists;
use crate::steel;
use crate::tech::{self, Artifact, Tech};
use crate::tolls;
use crate::tools;
use crate::urban::{self, Tier};
use crate::ventures;
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people};
use crate::worth::{self, Away, Seat};
use crate::writing;
use rand::Rng;
use rand::seq::SliceRandom;
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BinaryHeap};

/// Monthly chance that a camp with something to barter sends someone, and that a
/// hungry one or a market does.
const TRADE_RATE: f64 = 0.4;
const EAGER_RATE: f64 = 0.8;
/// Steps people go to barter, and how many more where someone can write: letters
/// and tallies vouch for strangers.
const REACH: usize = 4;
const WRITTEN_REACH: usize = 2;
/// And further with horses to carry for them, over land.
const MOUNTED_REACH: usize = 2;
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
/// How much more a party carries with pack horses.
const PACK_HORSES: f32 = 1.35;
const CARTED: f32 = 1.5;
const MOST_PORTERS: usize = 4;
/// Share of the food lost for each step, and how much of that a full road saves.
pub(crate) const TRANSIT_LOSS: f32 = 0.05;
const ROAD_SAVES: f32 = 0.5;
/// What a craftsman puts into something made to barter, and how good they must be.
const MAKING: f32 = 0.3;
const SKILLED: f32 = 0.3;
/// Food debt beyond which nobody has the strength to make anything or to travel.
const TOO_HUNGRY: f32 = 1.0;
/// Wool sold at a time, and what is kept for the household; and what it is worth.
pub(crate) const WOOL: f32 = 2.0;
pub(crate) const WOOL_PRICE: f32 = 0.6;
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
/// How much of last month's prices this month's keep.
const STICKY: f32 = 0.7;
/// How much dearer food is where everyone starves, and cheaper where there is a
/// month of it to spare for each; how much dearer goods are for each kind that is
/// wanted and not to be had, and cheaper for each the other way round; and how
/// much more a slave goes for where there is plenty to feed one.
const FAMINE_PRICE: f32 = 2.0;
const GLUT: f32 = 0.4;
const SCARCE: f32 = 0.15;
const IDLE_STOCK: f32 = 0.08;
const HANDS_WANTED: f32 = 0.5;
/// Hunger in a camp from which sellers would rather have food than coin.
const WOULD_EAT: f32 = 0.05;
/// Coin below which nobody goes shopping with it.
pub(crate) const SMALL_CHANGE: f32 = 0.5;

/// Monthly chance that a merchant house sends someone out when there is money in it.
const CARAVAN: f64 = 0.6;
/// What a house must reckon to gain by a journey, share of what it has that it
/// puts into one, and the most different things it takes along.
const LEAST_PROFIT: f32 = 0.2;
const STAKE: f32 = 0.7;
const MOST_WARES: usize = 4;
/// Guards a house hires for a journey, and the coin each gets.
const GUARDS: usize = 2;
const GUARDS_PAY: f32 = 0.1;
/// Share of its profits that a house hands out to its members.
const DIVIDEND: f32 = 0.3;
/// Most that a lot of ore or salt is worth, in food, and the share of what the
/// buyers have that goes on one.
const LOT: f32 = 4.0;
const LOT_SHARE: f32 = 0.5;
/// What a merchant house pays for ore and salt where it is dug, and asks where it
/// is wanted, next to the usual price.
const BULLION_ASKED: f32 = 0.8;
const BULLION_PAID: f32 = 1.3;
/// Food each person at a market would buy, besides what the hungry lack.
const LARDER_FILL: f32 = 0.5;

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
    /// What a merchant house bought in one place to sell in another.
    Merchandise,
}

impl Cargo {
    pub fn name(self) -> &'static str {
        match self {
            Cargo::Barter => "barter",
            Cargo::Gift => "gifts",
            Cargo::Tribute => "tribute",
            Cargo::Slaves => "slaves",
            Cargo::Merchandise => "merchandise",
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
    /// The best ship that went this way, if any did (see `ships`).
    pub hull: Option<Hull>,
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
    /// Share of the coin left. Nothing eats it on the way.
    pub coin_kept: f32,
}

impl Passage {
    const SAFE: Passage = Passage { went: true, kept: 1.0, looted: 0.0, robbed_by: None, coin_kept: 1.0 };
    const HALTED: Passage = Passage { went: false, kept: 0.0, looted: 0.0, robbed_by: None, coin_kept: 1.0 };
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
fn stride(land: &Land, from: usize, to: usize, boats: bool, hull: Option<Hull>) -> Option<f32> {
    let ground = match hull {
        Some(_) if land.is_sea(to) => ships::BEFORE_THE_WIND,
        _ => footing(land.terrain[to], boats)?,
    };
    let worn = 1.0 + EASIER * land.road[to].min(land::MOST_ROAD) + civic::PAVED * land.paved[to];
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
    route_by(world, from, to, risk_weight, boats, None)
}

/// The same for people who go by ship, if there is a hull for them.
fn route_by(world: &World, from: usize, to: usize, risk_weight: f32, boats: bool, hull: Option<Hull>) -> Option<(Vec<usize>, f32)> {
    let land = &world.land;
    let n = land.len();
    if from >= n || to >= n {
        return None;
    }
    // Each state is a parcel and how many parcels of sea in a row led to it:
    // boats cross no more than `CROSSING` at a time, and ships what they can.
    let runs = hull.map_or(land::CROSSING, Hull::range) as usize + 1;
    let start = from * runs;
    let mut best = vec![f32::INFINITY; n * runs];
    let mut back = vec![usize::MAX; n * runs];
    let mut open = BinaryHeap::new();
    best[start] = 0.0;
    open.push(Reverse(Reached { cost: 0.0, cell: start }));
    while let Some(Reverse(Reached { cost, cell: state })) = open.pop() {
        let (cell, run) = (state / runs, state % runs);
        if cell == to {
            let (mut path, mut at) = (vec![to], state);
            while at != start {
                at = back[at];
                path.push(at / runs);
            }
            path.reverse();
            return Some((path, cost));
        }
        if cost > best[state] {
            continue;
        }
        for next in land.neighbours(cell) {
            let Some(step) = stride(land, cell, next, boats, hull) else { continue };
            let run = if land.is_sea(next) { run + 1 } else { 0 };
            if run >= runs {
                continue;
            }
            let there = cost + step + risk_weight * land.risk[next];
            let ahead = next * runs + run;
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
fn transit_loss(world: &World, path: &[usize], wheel: bool, pottery: bool, hull: Option<Hull>) -> f32 {
    let steps = path.windows(2).map(|step| {
        let river = match way(&world.land, step[0], step[1]) {
            _ if hull.is_some() && world.land.is_sea(step[1]) => ships::DRY_HOLD,
            Way::Bank => RIVER_LOSS,
            Way::Ford => FORD_LOSS,
            Way::Dry | Way::Bridge => 1.0,
        };
        TRANSIT_LOSS * (1.0 - ROAD_SAVES * world.land.road[step[1]].min(1.0)) * civic::smooth(world.land.paved[step[1]]) * river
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
    strongest(world, tribe.members.iter().copied().filter(can), first, ((food / LOAD).ceil() as usize).clamp(1, MOST_PORTERS))
}

/// The same, for a company `grown` times as big as usual.
fn grown_porters(world: &World, t: usize, camp: usize, food: f32, first: Option<SimId>, grown: f32) -> Vec<SimId> {
    if grown <= 1.0 {
        return porters(world, t, camp, food, first);
    }
    let tribe = &world.tribes[t];
    let can = |&id: &SimId| {
        let s = world.sim(id);
        s.camp == camp && fit(world, s) && tribe.chief != Some(id) && !travelled(world, id)
    };
    let most = (MOST_PORTERS as f32 * grown) as usize;
    strongest(world, tribe.members.iter().copied().filter(can), first, ((food / LOAD).ceil() as usize).clamp(1, most))
}

/// The `n` strongest of some people, after `first` if they are among them.
fn strongest(world: &World, people: impl Iterator<Item = SimId>, first: Option<SimId>, n: usize) -> Vec<SimId> {
    let mut who: Vec<(bool, f32, SimId)> = people.map(|id| (first == Some(id), world.sim(id).combat_power(world), id)).collect();
    who.sort_unstable_by(|x, y| y.0.cmp(&x.0).then(y.1.total_cmp(&x.1)).then(x.2.cmp(&y.2)));
    who.truncate(n);
    who.into_iter().map(|x| x.2).collect()
}

/// Fighters by trade, and the sworn, who could go along from a camp or next to it.
fn escorts(world: &World, t: usize, camp: usize, party: &[SimId], wanted: usize) -> Vec<SimId> {
    let can = |&id: &SimId| {
        let s = world.sim(id);
        let armed = specialists::is_fighter(s) || warbands::of(world, id).is_some();
        armed && s.camp != NO_CAMP && camp::distance(world, s.camp, camp) <= 1 && fit(world, s) && !party.contains(&id) && world.tribes[t].chief != Some(id)
    };
    strongest(world, world.tribes[t].members.iter().copied().filter(can), None, wanted)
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
    /// The coin they carry, which weighs nothing.
    coin: f32,
    /// The merchant house they travel for, by its place in `World::guilds`.
    house: Option<u32>,
    /// Loss from which it isn't worth going. None for those who have no choice.
    gain: Option<f32>,
    cargo: Cargo,
    /// True when `goods` is weightless fine luxury value rather than bulky cargo.
    fine: bool,
}

/// How a trip would go: the way, how dangerous it is, and who comes along.
struct Plan {
    path: Vec<usize>,
    escorts: Vec<SimId>,
    fee: f32,
    goes: bool,
    coin_risk: f32,
    /// The ship they go in, by its place in `World::ships`, and its hull.
    ship: Option<(usize, Hull)>,
}

/// Whether there is sea in the way that people of tribe `a` have no boats to cross.
fn cut_off(world: &World, a: usize, from: usize, to: usize, house: Option<u32>) -> bool {
    world.land.distance(from, to) >= land::UNREACHABLE && ships::at_hand(world, a, from, to, house).is_none() && (!tech::has_boats(world, a) || world.land.boat_distance(from, to) >= land::UNREACHABLE)
}

/// Work out the safest way for a trip, and whether to go at all.
fn plan(world: &World, trip: &Trip, paying: &[usize]) -> Option<Plan> {
    let (from, to) = trip.camps;
    if from == to || trip.party.is_empty() {
        return None;
    }
    let ship = ships::at_hand(world, trip.tribes.0, from, to, trip.house);
    let (path, _) = route_by(world, from, to, CAUTION, tech::has_boats(world, trip.tribes.0), ship.map(|s| s.1))?;
    // Where it is shorter to walk after all, they do.
    let ship = ship.filter(|_| path.iter().any(|&c| world.land.is_sea(c)));
    // A house does not fear the bands it has paid, or is about to.
    let mut danger = match trip.house {
        Some(house) => {
            let tribe = world.tribes[trip.tribes.0].id;
            let feared: Vec<usize> = path.iter().copied().filter(|&c| !bandits::safe_at(world, c, house, tribe, paying)).collect();
            danger(world, &feared)
        }
        None => danger(world, &path),
    };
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
    let toll = if trip.gain.is_some() { tolls::expected(world, &path, world.tribes[trip.tribes.0].id, trip.cargo) } else { 0.0 };
    let coin_risk = danger * FEARED_LOSS + toll;
    let risked = coin_risk * (trip.food + trip.goods + trip.coin + money::cart(world)) + fee;
    let goes = trip.gain.is_none_or(|gain| risked <= gain);
    Some(Plan { path, escorts: along, fee, goes, coin_risk, ship: ship.map(|s| (s.0, s.1)) })
}

/// Whether someone would take a load of such worth over there at all, as things are.
pub(crate) fn dares(world: &World, a: usize, b: usize, from: usize, to: usize, value: f32) -> bool {
    if from == NO_CAMP || to == NO_CAMP {
        return true;
    }
    if cut_off(world, a, from, to, None) {
        return false;
    }
    let party = porters(world, a, from, value, None);
    let trip = Trip { tribes: (a, b), camps: (from, to), party: &party, food: value, goods: 0.0, coin: 0.0, house: None, gain: Some(GAIN * value), cargo: Cargo::Slaves, fine: false };
    plan(world, &trip, &[]).is_none_or(|p| p.goes)
}

/// People set out. The load they come through with is the caller's to hand over;
/// what bandits take of its food is theirs already, so the caller must take the
/// whole load from whoever sent it.
fn travel(world: &mut World, trip: &Trip) -> (Passage, Vec<usize>) {
    let (from, to) = trip.camps;
    if from == NO_CAMP || to == NO_CAMP {
        return (Passage::SAFE, Vec::new());
    }
    if cut_off(world, trip.tribes.0, from, to, trip.house) {
        world.stats.trade.halted += 1;
        return (Passage::HALTED, vec![from]);
    }
    let Some(plan) = plan(world, trip, &[]) else { return (Passage::SAFE, vec![from]) };
    if !plan.goes {
        world.stats.trade.halted += 1;
        return (Passage::HALTED, plan.path);
    }
    let (path, hull) = (plan.path, plan.ship.map(|s| s.1));
    // Would they have gone another way with nothing to fear?
    if world.land.risk.iter().any(|&r| r > 0.0) && route_by(world, from, to, 0.0, tech::has_boats(world, trip.tribes.0), hull).is_some_and(|(p, _)| p.len() < path.len()) {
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
        world.holdings_mut(id).starvation += EFFORT * steps as f32;
    }
    for &c in &path {
        world.land.tread(c, WEAR * party.len() as f32);
    }
    world.stats.terrain.sea_crossings += path.iter().any(|&c| world.land.is_sea(c)) as u32;
    let (a, b) = (world.tribes[trip.tribes.0].id, world.tribes[trip.tribes.1].id);
    note_route(world, &path, trip.cargo, a, trip.food + trip.goods + trip.coin + money::cart(world), hull);
    if trip.cargo != Cargo::Barter {
        world.stats.trade.shipments += 1;
    }
    let after_fee = if trip.food > 0.0 { 1.0 - plan.fee / trip.food } else { 1.0 };
    if let Some((ship, _)) = plan.ship
        && let Some(saved) = ships::voyage(world, ship, &path, &party, trip.food + trip.goods + money::cart(world))
    {
        money::sinks(world, 1.0 - saved);
        banking::road_sunk(world, 1.0 - saved);
        return (Passage { went: true, kept: after_fee * saved, looted: 0.0, robbed_by: None, coin_kept: saved }, path);
    }
    let load = bandits::Load { food: trip.food * after_fee, goods: trip.goods, coin: trip.coin, house: trip.house, fine: trip.fine };
    if let Some(r) = piracy::pass(world, &path, (a, b), &party, plan.ship.map(|s| s.0), load) {
        return (Passage { went: true, kept: after_fee * r.kept, looted: r.looted, robbed_by: Some(r.by), coin_kept: r.coin_kept }, path);
    }
    let (left, coin_left) = tolls::pass(world, &path, a, &party, load, trip.cargo);
    let load = bandits::Load { food: load.food * left, coin: load.coin * coin_left, ..load };
    let met = bandits::waylay(world, &path, (a, b), &party, load);
    (Passage { went: true, kept: after_fee * left * met.kept, looted: met.looted, robbed_by: met.robbed_by, coin_kept: coin_left * met.coin_kept }, path)
}

fn note_route(world: &mut World, path: &[usize], cargo: Cargo, tribe: u32, value: f32, hull: Option<Hull>) {
    for step in path.windows(2) {
        let (from, to) = (step[0], step[1]);
        let same = |s: &&mut RouteSegment| s.cargo == cargo && ((s.from, s.to) == (from, to) || (s.from, s.to) == (to, from));
        if let Some(s) = world.recent_routes.iter_mut().find(same) {
            s.trips += 1;
            s.value += value;
            s.hull = s.hull.max(hull);
        } else {
            world.recent_routes.push(RouteSegment { from, to, cargo, tribe, trips: 1, value, hull });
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
    escort_payment(world, (a, b), (from, to), porters, (food_value, 0.0), cargo)
}

/// The same with some of it in coin. What bandits took of that is theirs too.
pub(crate) fn escort_payment(world: &mut World, tribes: (usize, usize), camps: (usize, usize), porters: &[SimId], (food, coin): (f32, f32), cargo: Cargo) -> Passage {
    let gain = matches!(cargo, Cargo::Gift | Cargo::Barter).then_some(GAIN * (food + coin));
    travel(world, &Trip { tribes, camps, party: porters, food, goods: 0.0, coin, house: None, gain, cargo, fine: false }).0
}

/// Carriers sat down with someone at the other end.
pub(crate) fn meet(world: &mut World, carriers: &[SimId], host: SimId) {
    for &c in carriers {
        if c != host && world.sim(c).alive && world.sim(host).alive {
            world.trade_contacts.push((c, host));
        }
    }
    letters::on_the_road(world, carriers, host);
    pantheon::on_the_road(world, carriers, host);
}

// ---- Barter ----

/// What something is worth, in months of food.
pub fn price(world: &World, artifact: Artifact) -> f32 {
    match artifact {
        Artifact::Woollens => 1.2,
        a => 1.0 + 0.6 * a.work_cost(world) + a.food_cost(world),
    }
}

/// What things go for at a market, next to what they usually do: 1 is the usual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prices {
    pub grain: f32,
    pub goods: f32,
    pub slave: f32,
    /// How much more or less a coin buys there: the scarcer coins are, the more.
    pub coin: f32,
}

impl Prices {
    pub const USUAL: Prices = Prices { grain: 1.0, goods: 1.0, slave: 1.0, coin: 1.0 };
}

impl Default for Prices {
    fn default() -> Self {
        Prices::USUAL
    }
}

/// Prices this month at every market, from who is hungry there, what is put by,
/// and what people want that nobody has, and the other way round. They follow
/// last month's: nobody asks twice as much overnight.
fn set_prices(world: &mut World, stalls: &[Stall]) {
    if !guilds::on(world) {
        return;
    }
    let mut prices = BTreeMap::new();
    for m in &world.markets {
        let there = stalls.iter().filter(|s| s.cell == m.cell).flat_map(|s| &s.members);
        let coin = coin::worth(world, there.copied());
        let (mut people, mut hungry, mut spare, mut lacking, mut idle) = (0.0, 0.0, 0.0, 0.0f32, 0.0f32);
        for s in stalls.iter().filter(|s| s.cell == m.cell) {
            people += s.members.len() as f32;
            hungry += s.hunger * s.members.len() as f32;
            spare += s.larder.map_or(0.0, |l| l.spare);
            for (offer, want) in s.goods.iter().zip(&s.wants) {
                lacking += (want.is_some() && offer.is_none()) as u32 as f32;
                idle += (offer.is_some() && want.is_none()) as u32 as f32;
            }
        }
        let old = world.prices.get(&m.cell).copied().unwrap_or_default();
        if worth::on(world) {
            // What people have and want makes the price, whatever it comes to.
            let seats = stalls.iter().filter(|s| s.cell == m.cell).flat_map(|s| &s.seats);
            // Whoever has more than anyone here would pay for takes it somewhere else.
            let grain = worth::settles(seats, old.coin, &away_from(world, stalls, m.cell)).unwrap_or(old.grain).max(worth::NEVER_ZERO);
            let (has, wants) = bondage::for_sale_among(world, stalls.iter().filter(|s| s.cell == m.cell).flat_map(|s| &s.members).copied(), old.slave);
            let target = Prices {
                grain,
                goods: if market::on(world) { 1.0 } else { (1.0 + SCARCE * lacking) / (1.0 + IDLE_STOCK * idle) },
                slave: market::moved(old.slave, has, wants, 1.0).max(worth::NEVER_ZERO),
                coin: coin::worth_there(world, stalls.iter().filter(|s| s.cell == m.cell).flat_map(|s| &s.members).copied()).unwrap_or(old.coin),
            };
            let step = |old: f32, new: f32| STICKY * old + (1.0 - STICKY) * new;
            prices.insert(m.cell, Prices { grain: step(old.grain, target.grain), goods: step(old.goods, target.goods), slave: target.slave, coin: step(old.coin, target.coin) });
            continue;
        }
        let people = people.max(1.0);
        let (hunger, plenty) = (hungry / people, (spare / people).min(1.0));
        let target = Prices {
            grain: (1.0 + FAMINE_PRICE * hunger - GLUT * plenty).clamp(0.6, 2.5),
            goods: if market::on(world) { 1.0 } else { (1.0 + SCARCE * lacking - IDLE_STOCK * idle).clamp(0.7, 2.0) },
            slave: (1.0 + HANDS_WANTED * plenty - FAMINE_PRICE * hunger).clamp(0.7, 1.8),
            coin,
        };
        let step = |old: f32, new: f32| STICKY * old + (1.0 - STICKY) * new;
        let now = Prices { grain: step(old.grain, target.grain), goods: step(old.goods, target.goods), slave: step(old.slave, target.slave), coin: if coin::dear(world) { step(old.coin, target.coin) } else { 1.0 } };
        prices.insert(m.cell, now);
    }
    world.prices = prices;
}

/// Those at other markets whom people at this one are on terms with, and could carry food to.
fn away_from<'a>(world: &World, stalls: &'a [Stall], cell: usize) -> Vec<Away<'a>> {
    let mut away = Vec::new();
    for n in world.markets.iter().filter(|n| n.cell != cell) {
        let steps = camp::distance(world, cell, n.cell);
        if steps > speculation::GOES {
            continue;
        }
        let there: Vec<&Stall> = stalls.iter().filter(|s| s.cell == n.cell).collect();
        let deals = |a: &&Stall| there.iter().any(|b| affinity(world, a, b, None) > 0.0);
        let load = |a: &Stall| LOAD * a.haul() * a.seats.iter().map(|s| s.hands).sum::<f32>().min(MOST_PORTERS as f32);
        let carry: f32 = stalls.iter().filter(|s| s.cell == cell).filter(deals).map(load).sum();
        if carry > 0.0 {
            let coin = world.prices.get(&n.cell).copied().unwrap_or_default().coin;
            let keeps = (1.0 - speculation::ON_THE_WAY * steps as f32) / speculation::WORTH_IT;
            away.push(Away { seats: there.iter().flat_map(|s| &s.seats).collect(), coin, keeps, carry });
        }
    }
    away
}

/// What things go for between two camps, where the second is the place they meet:
/// the usual unless one of them reckons in coin.
fn quote(world: &World, from: &Stall, to: &Stall) -> Prices {
    if worth::on(world) {
        // Away from any market they go by what a month of food is worth to the two of them.
        let mut p = if world.prices.contains_key(&to.cell) { going(world, to.cell) } else { Prices { grain: (from.food_worth * to.food_worth).sqrt(), ..Prices::USUAL } };
        p.grain = if from.coined || to.coined || money::on(world) { pricefix::legal(world, to.cell, p.grain) } else { p.grain }.max(worth::NEVER_ZERO);
        return p;
    }
    if from.coined || to.coined {
        let mut p = going(world, to.cell);
        p.grain = pricefix::legal(world, to.cell, p.grain);
        p
    } else {
        Prices::USUAL
    }
}

/// What things go for at a place in coin, which is less where coins are scarce. Slaves go by
/// what they can do.
pub(crate) fn going(world: &World, cell: usize) -> Prices {
    let p = world.prices.get(&cell).copied().unwrap_or_default();
    Prices { grain: p.grain / p.coin, goods: p.goods / p.coin, ..p }
}

/// Food someone could part with, and whether it is grain.
#[derive(Clone, Copy, Debug)]
struct Larder {
    keeper: SimId,
    spare: f32,
    grain: bool,
    /// Whether it is on the hoof (see `nomads`).
    herd: bool,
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
    /// Who has beer to sell, and who would buy it.
    beer: Option<SimId>,
    wants_beer: Option<SimId>,
    /// Who has a bolt of cloth to sell, plain and dyed, and who would have one.
    cloth: [Option<SimId>; 2],
    wants_cloth: [Option<SimId>; 2],
    /// Who has fine things to sell, by `Luxury`, and who would pay for one.
    luxury: [Option<SimId>; luxury::COUNT],
    wants_luxury: [Option<SimId>; luxury::COUNT],
    /// Animals nomads have to sell, of what kind and how many, and who would keep some of each kind.
    beasts: Option<(SimId, usize, f32)>,
    wants_beasts: [Option<SimId>; herds::SPECIES],
    /// Ore and salt the tribe has to sell, what it keeps back, who here sells it, and what it is short of.
    ores: Ores,
    ore_kept: Ores,
    /// Who sells each kind, and how much of it there is in all.
    ore_sellers: [Option<SimId>; Deposit::COUNT],
    ore_all: Ores,
    ore_wants: Ores,
    market: bool,
    wheel: bool,
    /// Whether anyone here has a horse to carry for them.
    horses: bool,
    pottery: bool,
    writes: bool,
    boats: bool,
    /// Whether the tribe knows coins, and who has most of them here, and how many.
    coined: bool,
    purse: Option<(SimId, f32)>,
    /// Tribes where someone here has a gift partner.
    partners: Vec<u32>,
    /// Kinds of things they would have but for what they cost, and would make but for what they
    /// fetch (see `market`).
    too_dear: u32,
    not_worth_it: u32,
    /// Whose food each of them lives on, and what a further month of it is worth to them on the whole (see `worth`).
    seats: Vec<Seat>,
    food_worth: f32,
    /// How many times the usual they would give for a thing.
    offers: f32,
    /// What they could pay with besides food where anything will do that others take, and what it is worth to them in coin (see `money`).
    chest: Vec<money::Stock>,
    chest_worth: f32,
}

impl Stall {
    /// Which kinds of things there are to buy here, and which its people would buy.
    fn offers(&self) -> [bool; market::WARES] {
        let mut has = [false; market::WARES];
        for a in Artifact::ALL {
            has[market::thing(a)] = self.goods[a as usize].is_some();
        }
        has[market::WOOL] = self.wool.is_some();
        has[market::BEER] = self.beer.is_some();
        for dyed in [false, true] {
            has[market::cloth_of(dyed)] = self.cloth[dyed as usize].is_some();
        }
        if let Some((_, k, _)) = self.beasts {
            has[market::beasts(k)] = true;
        }
        for kind in Deposit::ALL {
            has[market::ore(kind)] = self.ore_sellers[kind as usize].is_some() && self.ores[kind as usize] > 0.05;
        }
        for kind in Luxury::ALL {
            has[market::fine(kind)] = self.luxury[kind as usize].is_some();
        }
        has
    }

    fn asks(&self) -> [bool; market::WARES] {
        let mut wants = [false; market::WARES];
        for a in Artifact::ALL {
            wants[market::thing(a)] = self.wants[a as usize].is_some();
        }
        wants[market::WOOL] = self.wants_wool.is_some();
        wants[market::BEER] = self.wants_beer.is_some();
        for dyed in [false, true] {
            wants[market::cloth_of(dyed)] = self.wants_cloth[dyed as usize].is_some();
        }
        for k in 0..herds::SPECIES {
            wants[market::beasts(k)] = self.wants_beasts[k].is_some();
        }
        for kind in Deposit::ALL {
            wants[market::ore(kind)] = self.ore_wants[kind as usize] > 0.05;
        }
        for kind in Luxury::ALL {
            wants[market::fine(kind)] = self.wants_luxury[kind as usize].is_some();
        }
        wants
    }

    /// How much more each of its people gets along on the road, with carts and horses.
    fn haul(&self) -> f32 {
        let carts = if self.wheel { CARTED } else { 1.0 };
        if self.horses { carts * PACK_HORSES } else { carts }
    }
}

/// Who keeps the food someone lives on in their camp.
pub(crate) fn keeper(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores {
        return crate::household::hearth(world, id);
    }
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
    // Nobody can spare more than they have, so those with most are asked first, and the
    // rest only for as long as one of them might come out ahead.
    let has = |s: &Sim| s.store.max(s.grain);
    let could = |s: &Sim| s.is_adult() && !s.is_bound(world.month) && has(s) >= LEAST;
    let mut all: Vec<(f32, usize)> = members.iter().enumerate().map(|(i, &id)| (i, world.sim(id))).filter(|x| could(x.1)).map(|(i, s)| (has(s), i)).collect();
    all.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut months: Option<f32> = None;
    let mut best: Option<(usize, Larder)> = None;
    // Whose food each of them lives on, worked out once anyone has any.
    let mut keepers: Vec<SimId> = Vec::new();
    for (most, i) in all {
        if best.is_some_and(|b| most < b.1.spare) {
            break;
        }
        let keeper = members[i];
        let s = world.sim(keeper);
        let needs = |who: &mut dyn Iterator<Item = SimId>| who.map(|id| food::need(world, id)).sum::<f32>();
        let grain = if s.grain >= LEAST {
            let months = *months.get_or_insert_with(|| farm::months_to_harvest(world, cells) as f32);
            s.grain - months * needs(&mut farm::table(world, keeper).into_iter()) - farm::seed_for(s)
        } else {
            0.0
        };
        if s.store >= LEAST && keepers.is_empty() {
            keepers = members.iter().map(|&id| self::keeper(world, id)).collect();
        }
        let mut below = members.iter().zip(&keepers).filter(|x| *x.1 == keeper).map(|x| *x.0);
        let store = if s.store >= LEAST { s.store - KEPT_BACK * needs(&mut below) } else { 0.0 };
        let spare = grain.max(store);
        // The first of equals.
        if spare >= LEAST && best.is_none_or(|(at, b)| spare > b.spare || spare == b.spare && i < at) {
            best = Some((i, Larder { keeper, spare, grain: grain > store, herd: false }));
        }
    }
    best.map(|b| b.1)
}

/// Who among some people of tribe `t` could part with most food they have in store, how much, and whether it is grain.
pub(crate) fn could_spare(world: &World, t: usize, members: &[SimId]) -> Option<(SimId, f32, bool)> {
    larder(world, &world.tribes[t].cells, members).map(|l| (l.keeper, l.spare, l.grain))
}

/// Whether someone could have something they made ready to barter this month.
fn makes(world: &World, s: &Sim, artifact: Artifact) -> bool {
    if !tech::knows(s.knows, cloth::craft(world, artifact)) || artifact.is_tool() && !tools::on(world) {
        return false;
    }
    let able = if artifact.is_heavy() {
        // It takes a smith months, and food for materials: one comes off the anvil now and then.
        let months = artifact.work_cost(world).ceil() as u32;
        (world.cfg.war_prep || tools::on(world) && artifact.is_tool()) && specialists::is_smith(s) && (world.month + s.id).is_multiple_of(months) && world.sim(keeper(world, s.id)).store >= artifact.food_cost(world)
    } else {
        !world.cfg.skills || s.skills[skills::CRAFTING] >= SKILLED || specialists::is_smith(s)
    };
    able && s.starvation < TOO_HUNGRY - MAKING && !travelled(world, s.id) && (artifact != Artifact::Woollens || s.wool >= 1.0)
}

/// Whether anyone anywhere knows that there is such a thing.
fn heard_of(world: &World, artifact: Artifact) -> bool {
    match artifact {
        // Nobody has heard of it where metal takes no ore.
        Artifact::CopperWeapon => mining::on(world),
        Artifact::SteelWeapon | Artifact::SteelTools => steel::heard_of(world),
        Artifact::CompositeBow | Artifact::BronzeArmor | Artifact::Mail => arms::heard_of(world, artifact),
        _ => true,
    }
}

/// Whether someone has a use for something they lack.
fn wants(world: &World, s: &Sim, artifact: Artifact) -> bool {
    match artifact {
        a if !heard_of(world, a) => false,
        Artifact::Chariot if herds::stable(world, s.id).is_none() || !arms::drives(world, s.id) => false,
        a if a.is_tool() => s.is_adult() && tools::wanted(world, s, a),
        Artifact::Clothing => tech::lacks(world, &s.goods, artifact),
        Artifact::Woollens => !tech::has(&s.goods, artifact),
        _ => s.is_adult() && tech::lacks(world, &s.goods, artifact) && tech::can_use(s.knows, artifact) && (!artifact.is_heavy() || specialists::goes_to_war(s)),
    }
}

/// What there is to know of someone at a glance, for whoever goes through a camp for every
/// thing there is.
struct Glance {
    /// The things they have, and those they have more than one of, by bit.
    has: u32,
    more: u32,
    knows: tech::Knowledge,
    adult: bool,
    /// Whether they can sell anything, make anything for sale, or ask for anything.
    trades: bool,
    makes: bool,
    asks: bool,
}

impl Glance {
    fn at(world: &World, s: &Sim) -> Self {
        let (mut has, mut more) = (0, 0);
        for (k, &n) in s.goods.iter().enumerate() {
            has |= ((n >= 1) as u32) << k;
            more |= ((n >= 2) as u32) << k;
        }
        let trades = s.is_adult() && !s.is_bound(world.month);
        let skilled = !world.cfg.skills || s.skills[skills::CRAFTING] >= SKILLED || specialists::is_smith(s);
        Glance { has, more, knows: s.knows, adult: s.is_adult(), trades, makes: trades && skilled, asks: s.bond.is_none() }
    }

    /// Whether they might want something, which `wants` settles.
    fn might_want(&self, artifact: Artifact, does: u32) -> bool {
        let garment = matches!(artifact, Artifact::Clothing | Artifact::Woollens);
        self.asks && self.has & does == 0 && (garment || self.adult && tech::can_use(self.knows, artifact))
    }
}

/// Those of some people who have coin to spend.
pub(crate) fn moneyed<'a>(world: &'a World, members: &'a [SimId]) -> impl Iterator<Item = &'a Sim> + 'a {
    // Where coins are scarce even a few of them are worth taking to market.
    let least = SMALL_CHANGE / members.first().map_or(1.0, |&m| going(world, world.sim(m).camp).coin);
    members.iter().map(|&id| world.sim(id)).filter(move |s| s.coin >= least && s.alive && s.is_adult() && !s.is_bound(world.month))
}

/// Who has most coin among some people, and how much, leaving out those of a guild.
fn fattest(world: &World, members: &[SimId], but: Option<u32>) -> Option<(SimId, f32)> {
    moneyed(world, members).filter(|s| but.is_none() || s.guild != but).max_by(|x, y| x.coin.total_cmp(&y.coin).then(y.id.cmp(&x.id))).map(|s| (s.id, s.coin))
}

/// Who sells what is the tribe's from a camp: the chief, or whoever has most say where the chief isn't.
pub(crate) fn treasurer(world: &World, tribe: &Tribe, members: &[SimId]) -> Option<SimId> {
    let free = || members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult() && !s.is_bound(world.month));
    free().find(|s| Some(s.id) == tribe.chief).or_else(|| free().max_by(|a, b| a.rank.total_cmp(&b.rank).then(b.id.cmp(&a.id)))).map(|s| s.id)
}

/// See what a camp has and wants.
fn stall(world: &World, tribe: usize, cell: usize, mut members: Vec<SimId>) -> Stall {
    members.retain(|&id| world.sim(id).alive && !crate::living::is(world, id));
    let people = || members.iter().map(|&id| world.sim(id));
    let larder = larder(world, &world.tribes[tribe].cells, &members).or_else(|| nomads::purse(world, &world.tribes[tribe], &members).map(|(keeper, spare)| Larder { keeper, spare, grain: false, herd: true }));
    let coined = if money::on(world) { money::takes_coin_here(world, &members) } else { world.kept.tribe(world, tribe, |x| &mut x.coinage, || guilds::tribe_has_coinage(world, &world.tribes[tribe])) };
    let purse = if guilds::on(world) { fattest(world, &members, None) } else { None };
    // Whoever sees to the tribe's metal and salt sells it, or where that is somebody's whoever can spare most of a kind.
    let theirs = ores::on(world).then(|| ores::offers(world, world.tribes[tribe].id, cell, &members));
    let (mut ores, mut ore_wants) = theirs.map_or_else(|| mining::dealings(world, tribe), |o| (o.ores, o.wants));
    let ore_kept = std::array::from_fn(|k| (theirs.map_or(world.tribes[tribe].resources[k], |o| o.sellers[k].map_or(0.0, |s| ores::holds(world.sim(s), k))) - ores[k]).max(0.0));
    let treasurer = if theirs.is_some() || ores == mining::NO_ORE { None } else { treasurer(world, &world.tribes[tribe], &members) };
    let ore_sellers = theirs.map_or([treasurer; Deposit::COUNT], |o| o.sellers);
    let chest = if money::on(world) { money::chest(world, &members, treasurer.map(|t| (t, &ores))) } else { Vec::new() };
    let chest_worth = money::chest_worth(world, &chest);
    // Whoever has most of what isn't food speaks for the rest.
    let richest = chest.iter().max_by(|a, b| a.worth().total_cmp(&b.worth()).then(b.who.cmp(&a.who))).map(|s| s.who);
    // How much more than the usual those who pay would give, by what the richest of them has.
    let offers = if worth::on(world) {
        let [food, coin] = [larder.map(|l| (l.keeper, l.spare)), purse.filter(|_| coined)].map(|has| has.map_or(0.0, |(who, means)| market::gives(world, who, means)));
        food.max(coin).max(richest.map_or(0.0, |who| market::gives(world, who, chest_worth)))
    } else {
        0.0
    };
    let purse = if coin::first(world) { purse.map(|(who, _)| (who, moneyed(world, &members).map(|s| s.coin).sum())) } else { purse };
    // Those with neither food nor coin have to do without.
    let payer = larder.map(|l| l.keeper).or(purse.map(|p| p.0)).or(richest);
    let mut goods: [Option<Source>; Artifact::COUNT] = [None; Artifact::COUNT];
    let mut wanted: [Option<SimId>; Artifact::COUNT] = [None; Artifact::COUNT];
    // Nobody makes two things in a month if someone else can.
    let mut busy: Vec<SimId> = Vec::new();
    let seen: Vec<Glance> = people().map(|s| Glance::at(world, s)).collect();
    let everyone = || members.iter().copied().zip(&seen);
    let craftspeople = seen.iter().filter(|g| g.makes).fold(0, |all, g| all | g.knows);
    let plenty = seen.iter().filter(|g| g.trades).fold(0, |all, g| all | g.more);
    let real = market::on(world);
    let rates = market::rates(world, cell);
    let means = larder.map_or(0.0, |l| l.spare) + if money::on(world) { chest_worth } else if coined { purse.map_or(0.0, |p| p.1) } else { 0.0 };
    let free = worth::on(world);
    let can_pay = |ware: usize| !free || market::usual(world, ware) * rates[ware] <= means;
    let gives = |ware: usize| !real || payer.is_some_and(|p| if free { can_pay(ware) && rates[ware] <= offers } else { market::would_buy(world, p, means, rates[ware]) });
    let grain = worth::grain_at(world, cell);
    // Nobody sells what they would sooner keep, for what it goes for.
    let sells = |ware: usize| move |&owner: &SimId| !real || !free || market::would_sell(world, owner, ware, rates[ware]);
    let (mut too_dear, mut not_worth_it) = (0, 0);
    // What pays best is made first.
    for a in market::by_worth(world, cell) {
        let k = a as usize;
        let extra = if plenty >> k & 1 == 0 { None } else { everyone().find(|(id, g)| g.trades && g.more >> k & 1 != 0 && sells(k)(id)) };
        goods[k] = extra.map(|(owner, _)| Source { owner, made: false }).or_else(|| {
            let craft = cloth::craft(world, a);
            if !tech::knows(craftspeople, craft) {
                return None;
            }
            if real && !market::pays(world, cell, a, rates[k], grain) {
                not_worth_it += 1;
                return None;
            }
            if !mining::can_forge(world, Some(tribe), cell, &[a]) {
                return None;
            }
            let mut makers = everyone().filter(|(id, g)| g.makes && tech::knows(g.knows, craft) && makes(world, world.sim(*id), a) && ores::stocked(world, *id, a)).map(|x| x.0);
            let first = makers.next()?;
            let owner = std::iter::once(first).chain(makers).find(|id| !busy.contains(id)).unwrap_or(first);
            busy.push(owner);
            Some(Source { owner, made: true })
        });
        let Some(payer) = payer.filter(|_| heard_of(world, a)) else { continue };
        let gives = gives(k);
        // Whoever pays comes first.
        wanted[k] = if wants(world, world.sim(payer), a) {
            Some(payer)
        } else {
            let does = tech::instead(world, a);
            everyone().find(|(id, g)| g.might_want(a, does) && wants(world, world.sim(*id), a)).map(|x| x.0)
        };
        if !gives && wanted[k].take().is_some() {
            too_dear += 1;
        }
    }
    let mut partners: Vec<u32> = people().flat_map(|s| &s.gift_partners).map(|g| world.sim(g.partner)).filter(|p| p.alive).map(|p| p.tribe).collect();
    partners.sort_unstable();
    partners.dedup();
    let weaves = |s: &&Sim| s.is_adult() && !s.is_bound(world.month) && tech::knows(s.knows, cloth::craft(world, Artifact::Woollens)) && s.wool < 1.0 && !tech::has(&s.goods, Artifact::Woollens);
    let grown = seen.iter().filter(|g| g.adult).fold(0, |all, g| all | g.knows);
    let mastered = |t: Tech| world.cfg.advanced_tech && tech::knows(grown, t);
    if real && free {
        for kind in Deposit::ALL {
            let (k, ware) = (kind as usize, market::ore(kind));
            if ore_sellers[k].is_some_and(|t| !sells(ware)(&t)) {
                ores[k] = 0.0;
            }
            // What ships would pay for copper is as good as wanting it for oneself.
            if !gives(ware) && !(kind == Deposit::Copper && copper::pays(world, world.tribes[tribe].id, mining::price(kind) * rates[ware])) {
                ore_wants[k] = 0.0;
            }
        }
    }
    let seats = if free { worth::seats(world, &members) } else { Vec::new() };
    Stall {
        food_worth: worth::mean(&seats),
        offers,
        chest,
        chest_worth,
        seats,
        ores,
        ore_kept,
        ore_sellers,
        ore_all: theirs.map_or(mining::NO_ORE, |o| o.all),
        ore_wants,
        hunger: people().map(|s| s.starvation.clamp(0.0, 1.0)).sum::<f32>() / members.len().max(1) as f32,
        wool: people().filter(|s| !s.is_bound(world.month)).find(|s| s.wool >= 2.0 * WOOL).map(|s| s.id).filter(sells(market::WOOL)),
        wants_wool: people().find(weaves).map(|s| s.id).filter(|_| gives(market::WOOL)),
        beer: brewing::sells(world, &members).filter(sells(market::BEER)),
        wants_beer: brewing::buys(world, &members).filter(|_| gives(market::BEER)),
        cloth: {
            let [plain, dyed] = cloth::sells(world, &members);
            [plain.filter(sells(market::cloth_of(false))), dyed.filter(sells(market::cloth_of(true)))]
        },
        luxury: {
            let has = luxury::sells(world, &members);
            Luxury::ALL.map(|k| has[k as usize].filter(sells(market::fine(k))))
        },
        wants_luxury: luxury::buys(world, &world.tribes[tribe], &members, cell, coined, larder.filter(|l| !l.herd && !l.grain).map(|l| (l.keeper, l.spare))),
        wants_cloth: {
            let [plain, dyed] = cloth::buys(world, world.tribes[tribe].chief, &members);
            [plain.filter(|_| gives(market::cloth_of(false))), dyed.filter(|_| gives(market::cloth_of(true)))]
        },
        beasts: nomads::sells(world, &world.tribes[tribe], &members).filter(|b| sells(market::beasts(b.1))(&b.0)),
        // Worked out only where there is anyone to sell them.
        wants_beasts: std::array::from_fn(|k| payer.filter(|&p| world.tribes.iter().any(|t| t.nomads) && nomads::would_keep(world, p, k) && gives(market::beasts(k)))),
        too_dear,
        not_worth_it,
        market: is_market(world, cell),
        wheel: mastered(Tech::Wheel),
        horses: herds::kept_by(world, &members)[herds::HORSES] >= 1.0,
        pottery: mastered(Tech::Pottery),
        writes: world.cfg.writing && (world.tribes[tribe].records >= RECORDS || people().any(|s| s.is_adult() && writing::literate(s))),
        boats: tech::has_boats(world, tribe),
        coined,
        purse,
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
pub(crate) fn is_market(world: &World, cell: usize) -> bool {
    urban::tier(world, cell) >= Tier::Village || world.land.road[cell] >= MARKET_ROAD
}

/// Camps of a tribe where people come to barter. `World::markets` is empty until
/// the month's barter, so this looks at the places themselves.
pub(crate) fn markets_of(world: &World, tribe: &Tribe) -> usize {
    if !on(world) || tribe.outcast.is_some() {
        return 0;
    }
    let count = || {
        let mut camps: Vec<usize> = Vec::new();
        for s in tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.camp != NO_CAMP) {
            if !camps.contains(&s.camp) {
                camps.push(s.camp);
            }
        }
        camps.into_iter().filter(|&c| is_market(world, c)).count()
    };
    if std::ptr::eq(tribe, &*world.tribe) { world.kept.ours(world, |x| &mut x.markets, count) } else { count() }
}

/// Whether tribes are overlord and tributary.
pub(crate) fn bound_by_tribute(world: &World, a: u32, b: u32) -> bool {
    let pays = |x: u32, y: u32| world.tribes.iter().find(|t| t.id == x).and_then(|t| t.pays_to).is_some_and(|bond| bond.to == y);
    world.cfg.tributaries && (pays(a, b) || pays(b, a))
}

/// How gladly people of one camp go to another to barter, or 0 if they don't.
fn affinity(world: &World, from: &Stall, to: &Stall, house: Option<u32>) -> f32 {
    affinity_within(world, from, to, house, 0)
}

/// The same for those who would go so many steps `further`.
fn affinity_within(world: &World, from: &Stall, to: &Stall, house: Option<u32>, further: usize) -> f32 {
    let ship = ships::at_hand(world, from.tribe, from.cell, to.cell, house);
    let walk = camp::distance(world, from.cell, to.cell);
    let steps = if from.boats { walk.min(world.land.hex_distance(from.cell, to.cell)) } else { walk };
    let reach = REACH + further + if from.writes { WRITTEN_REACH } else { 0 } + publicworks::further(world, to.cell);
    // Horses go no further over water than anyone.
    let ridden = from.horses && walk <= reach + MOUNTED_REACH;
    if from.cell == to.cell || steps > reach && !ridden && ship.is_none() {
        return 0.0;
    }
    let steps = ship.map_or(steps as f32, |(_, _, sea)| (ships::BEFORE_THE_WIND * sea as f32).min(steps as f32));
    let near = 1.0 / (1.0 + FAR * steps);
    let market = if to.market { MARKET_DRAW + publicworks::draw(world, to.cell) } else { 0.0 };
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

/// Food and coin a camp could pay another with.
fn means(sells: &Stall, buys: &Stall) -> (f32, f32) {
    if !buys.chest.is_empty() {
        return (buys.larder.map_or(0.0, |l| l.spare), buys.chest_worth);
    }
    let coin = if sells.coined || buys.coined { buys.purse.map_or(0.0, |p| p.1) } else { 0.0 };
    (buys.larder.map_or(0.0, |l| l.spare), coin)
}

/// Most the buyers would pay the sellers, for everything they could use, at the
/// prices they go by.
fn worth(world: &World, sells: &Stall, buys: &Stall, prices: Prices, at: usize) -> f32 {
    let (food, coin) = means(sells, buys);
    if food <= 0.0 && coin <= 0.0 {
        return 0.0;
    }
    let ore: f32 = bullion(world, sells, buys, food + coin, 0).iter().map(|x| x.fetches(world, at)).sum();
    let theirs = world.tribes[buys.tribe].id;
    let goods: f32 = Artifact::ALL.iter().filter(|&&a| buys.wants[a as usize].is_some() && sells.goods[a as usize].is_some_and(|s| !reputation::shunned(world, theirs, s.owner, None))).map(|&a| price(world, a) * market::rate(world, at, market::thing(a))).sum();
    let wool = if sells.wool.is_some() && buys.wants_wool.is_some() { WOOL * WOOL_PRICE * market::rate(world, at, market::WOOL) } else { 0.0 };
    let beer = if sells.beer.is_some() && buys.wants_beer.is_some() { brewing::LOT * brewing::PRICE * market::rate(world, at, market::BEER) } else { 0.0 };
    let cloth: f32 = drapery(sells, buys).map(|x| x.fetches(world, at)).sum();
    let beasts = sells.beasts.filter(|b| buys.wants_beasts[b.1].is_some()).map_or(0.0, |(_, k, n)| nomads::price(k, n) * market::rate(world, at, market::beasts(k)));
    let common = goods + wool + ore + beer + cloth + beasts;
    let fine = finery(world, sells, buys).map(|x| x.fetches(world, at)).fold(0.0, |all, x| all + x);
    // Food is worth no more to the sellers than it would be to have.
    let each = if worth::on(world) { prices.grain.min(sells.food_worth / prices.coin.max(worth::NEVER_ZERO)) } else { prices.grain };
    let most = (food * each + coin).min((common + fine) * prices.goods);
    if most < LEAST { 0.0 } else { most * (1.0 + sells.hunger) }
}

/// Bolts of cloth that one camp would sell another, dyed ones first.
fn drapery(sells: &Stall, buys: &Stall) -> impl Iterator<Item = Item> {
    let (has, wants) = (sells.cloth, buys.wants_cloth);
    [true, false].into_iter().filter_map(move |dyed| Some(Item::Cloth(has[dyed as usize]?, wants[dyed as usize]?, dyed)))
}

/// Fine things that one camp would sell another, one of each.
fn finery<'a>(world: &World, sells: &'a Stall, buys: &'a Stall) -> impl Iterator<Item = Item> + 'a {
    let on = luxury::on(world);
    Luxury::ALL.into_iter().filter(move |_| on).filter_map(|k| Some(Item::Fine(sells.luxury[k as usize]?, buys.wants_luxury[k as usize]?, k, 1.0)))
}

/// Lots of ore and salt that one tribe would sell another, the scarcest first,
/// each worth so much and no more than the buyers could part with. `buyer` pays for it.
fn bullion(world: &World, sells: &Stall, buys: &Stall, means: f32, buyer: SimId) -> Vec<Item> {
    let own = ores::on(world);
    if sells.tribe == buys.tribe && !own {
        return Vec::new();
    }
    let mut lots: Vec<Item> = Vec::new();
    for kind in Deposit::ALL {
        let k = kind as usize;
        let Some(seller) = sells.ore_sellers[k] else { continue };
        // Others of the tribe may have sold some already; never dip below what is kept back.
        let has = if own { ores::holds(world.sim(seller), k) } else { world.tribes[sells.tribe].resources[k] };
        let spare = sells.ores[k].min((has - sells.ore_kept[k]).max(0.0));
        let price = mining::price(kind) * market::rate(world, buys.cell, market::ore(kind));
        let amount = spare.min(buys.ore_wants[k]).min(LOT.min(LOT_SHARE * means) / price);
        if amount > 0.05 {
            lots.push(Item::Ore { kind, amount, tribes: (sells.tribe, buys.tribe), seller, buyer });
        }
    }
    lots
}

/// A month of barter between all camps. Every tribe is in its place, and nobody
/// changes tribe.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let camps: Vec<_> = camp::all_camps(world).into_iter().filter(|&(t, cell, _)| cell != NO_CAMP && world.tribes[t].outcast.is_none() && !sieges::shut(world, cell)).collect();
    find_markets(world, &camps);
    market::find_areas(world, &camps.iter().map(|c| c.1).collect::<Vec<_>>());
    worth::turn(world);
    let mut stalls: Vec<Stall> = camps.into_iter().map(|(t, cell, members)| stall(world, t, cell, members)).collect();
    set_prices(world, &stalls);
    if market::on(world) {
        let seen: Vec<_> = stalls.iter().map(|s| (s.cell, s.offers(), s.asks())).collect();
        market::move_prices(world, &seen);
        world.stats.market.too_dear += stalls.iter().map(|s| s.too_dear).sum::<u32>();
        world.stats.market.not_worth_it += stalls.iter().map(|s| s.not_worth_it).sum::<u32>();
    }
    if ores::on(world) {
        let seen: Vec<_> = stalls.iter().map(|s| (s.cell, s.ore_wants, s.ore_all)).collect();
        ores::hear(world, &seen);
    }
    let mut order: Vec<usize> = (0..stalls.len()).collect();
    order.shuffle(&mut world.trade_rng);
    for i in order {
        let eager = stalls[i].market || stalls[i].hunger > 0.1;
        for _ in 0..1 + stalls[i].market as usize {
            let mut best: Option<(usize, bool, f32)> = None;
            for j in (0..stalls.len()).filter(|&j| j != i) {
                // Most camps are too far off, or no friends.
                let drawn = affinity(world, &stalls[i], &stalls[j], None);
                if drawn <= 0.0 {
                    continue;
                }
                let prices = quote(world, &stalls[i], &stalls[j]);
                let (selling, buying) = (worth(world, &stalls[i], &stalls[j], prices, stalls[j].cell), worth(world, &stalls[j], &stalls[i], prices, stalls[j].cell));
                if selling.max(buying) <= 0.0 {
                    continue;
                }
                let pull = selling.max(buying) * drawn;
                if pull > best.map_or(0.0, |b| b.2) {
                    best = Some((j, selling >= buying, pull));
                }
            }
            let Some((j, sells, _)) = best else { break };
            if !world.trade_rng.gen_bool((if eager { EAGER_RATE } else { TRADE_RATE } * civic::fair_measure(world, stalls[i].tribe, stalls[j].tribe) * statecraft::commerce(world, stalls[i].tribe, stalls[j].tribe)).min(1.0)) || !deal(world, &stalls[i], &stalls[j], sells) {
                break;
            }
            restock(world, &mut stalls, [i, j]);
        }
    }
    ventures(world, &mut stalls);
    bridges(world);
    let count = |least: f32| world.land.road.iter().filter(|&&r| r >= least).count() as u32;
    let (tracks, roads) = (count(land::TRACK), count(land::ROAD));
    let t = &mut world.stats.trade;
    (t.tracks_active, t.roads_active) = (tracks, roads);
    t.roads_peak = t.roads_peak.max(roads);
}

/// Two camps have dealt with each other, and have other things to offer now.
fn restock(world: &World, stalls: &mut [Stall], which: [usize; 2]) {
    for k in which {
        let old = &mut stalls[k];
        let (tribe, cell, members) = (old.tribe, old.cell, std::mem::take(&mut old.members));
        stalls[k] = stall(world, tribe, cell, members);
    }
}

// ---- Merchants ----

/// What a merchant house would carry from one camp to another.
#[derive(Clone, Debug)]
enum Wares {
    Grain { larder: Larder, food: f32 },
    Goods(Vec<Item>),
    /// Fine things alone, and whether they are going further for them than for anything else.
    Fine { items: Vec<Item>, far: bool },
}

/// A journey a merchant house could make: what it would buy, where, who would
/// buy it from the house, and at what prices.
#[derive(Clone, Debug)]
struct Venture {
    /// The places of both camps among the stalls. One of them is the house's own.
    from: usize,
    to: usize,
    wares: Wares,
    buyer: SimId,
    /// What the house pays for it all.
    cost: f32,
    /// What it stands to gain if all goes well.
    profit: f32,
}

/// The best thing a house at camp `home` could buy in one place to sell in another.
fn best_venture(world: &World, stalls: &[Stall], house: u32, home: usize, backing: &ventures::Subscription) -> Option<Venture> {
    let mut best: Option<Venture> = None;
    let own = STAKE * world.guilds[house as usize].coffer;
    if own < SMALL_CHANGE {
        return None;
    }
    // Backers' coin buys more, and pays for a bigger company to carry it.
    let (budget, grown) = (own + backing.extra(), backing.grown());
    // For what weighs next to nothing they go further.
    let further = if luxury::on(world) { luxury::FURTHER } else { 0 };
    let near = |j: usize| j != home && affinity_within(world, &stalls[home], &stalls[j], Some(house), further) > 0.0;
    for away in (0..stalls.len()).filter(|&j| near(j)) {
        let far = further > 0 && affinity(world, &stalls[home], &stalls[away], Some(house)) <= 0.0;
        let ship = ships::at_hand(world, stalls[home].tribe, stalls[home].cell, stalls[away].cell, Some(house));
        let (hold, wares) = ship.map_or((1.0, 1), |s| (crate::naval::load(world, s.0), s.1.wares()));
        for (from, to) in [(home, away), (away, home)] {
            let (sells, buys) = (&stalls[from], &stalls[to]);
            if reputation::shunned(world, world.tribes[buys.tribe].id, world.guilds[house as usize].master, Some(house)) {
                continue;
            }
            if let Some(v) = fine_venture(world, stalls, house, (from, to), to == away, far, budget).filter(|v| best.as_ref().is_none_or(|b| v.profit > b.profit)) {
                best = Some(v);
            }
            if far {
                continue;
            }
            // Nobody sells to their own house.
            let Some((buyer, purse)) = buyer_at(world, buys, house) else { continue };
            let credit = if to == away { guilds::credit(world, house, buyer) } else { 0.0 };
            let (here, there) = (going(world, sells.cell), going_for(world, buys, house));
            let steps = ship.map_or(camp::distance(world, sells.cell, buys.cell) as f32, |s| ships::DRY_HOLD * s.2 as f32);
            let lost = (TRANSIT_LOSS * steps).min(0.5);
            let least = LEAST_PROFIT * civic::margin(world, sells.tribe, buys.tribe) / going(world, stalls[home].cell).coin;
            let mut consider = |wares: Wares, buyer: SimId, cost: f32, price: f32| {
                let profit = price - cost;
                if cost > 0.0 && profit >= least && best.as_ref().is_none_or(|b| profit > b.profit) {
                    best = Some(Venture { from, to, wares, buyer, cost, profit });
                }
            };
            // A house has nothing but coin to buy with.
            let takes = |id: SimId| !money::on(world) || money::takes_coin(world, id);
            if let Some(larder) = sells.larder.filter(|l| !l.herd && takes(l.keeper)) {
                let wanted = buys.members.len() as f32 * (LARDER_FILL + buys.hunger);
                let carried = LOAD * MOST_PORTERS as f32 * stalls[home].haul() * hold * grown;
                let carried = ship.map_or(carried, |s| carried.min(crate::naval::hold(world, s.0)));
                let (buy_p, sell_p) = pricefix::caravan_prices(world, house, sells.cell, buys.cell, here.grain, there.grain);
                let (buyer, wanted, purse, spare) = if worth::on(world) {
                    // Nobody sells what is worth more to them, or buys what is worth less.
                    let short = |s: &Sim| worth::table(world, s.id).buys(sell_p * there.coin).min(s.coin / sell_p);
                    let best = moneyed(world, &buys.members).filter(|s| s.guild != Some(house)).map(|s| (short(s), s)).max_by(|x, y| x.0.total_cmp(&y.0).then(y.1.id.cmp(&x.1.id)));
                    let (buyer, purse) = best.map_or((buyer, purse), |(_, s)| (s.id, s.coin));
                    (buyer, worth::table(world, buyer).buys(sell_p * there.coin), purse, larder.spare.min(worth::table(world, larder.keeper).sells(buy_p * here.coin)))
                } else {
                    (buyer, wanted, purse, larder.spare)
                };
                let credit = if worth::on(world) && to == away { guilds::credit(world, house, buyer) } else { credit };
                let food = spare.min(budget / buy_p).min(carried).min(wanted).min((purse + credit) / sell_p);
                consider(Wares::Grain { larder, food }, buyer, food * buy_p, food * (1.0 - lost) * sell_p);
            }
            let (mut cost, mut price, mut makers, mut forged, mut sold) = (0.0, 0.0, Vec::new(), Vec::new(), mining::NO_ORE);
            let mut items: Vec<Item> = Vec::new();
            let things = Artifact::ALL.iter().filter_map(|&a| Some(Item::Thing(a, sells.goods[a as usize]?, buys.wants[a as usize]?)));
            let beer = sells.beer.zip(buys.wants_beer).map(|(owner, who)| Item::Beer(owner, who));
            for item in things.chain(beer).chain(drapery(sells, buys)).chain(bullion(world, sells, buys, budget.min(purse + credit), buyer)).filter(|i| takes(i.seller())) {
                let (asked, paid) = (item.asked(world, sells.cell) * here.goods, item.paid(world, buys.cell) * there.goods);
                let made = item.made();
                if items.len() < ((MOST_WARES * wares) as f32 * grown) as usize
                    && cost + asked <= budget
                    && price + paid <= purse + credit
                    && !(made.is_some() && makers.contains(&item.seller()))
                    && enough_ore(world, sells, &mut forged, &mut sold, item)
                {
                    items.push(item);
                    makers.extend(made.map(|_| item.seller()));
                    (cost, price) = (cost + asked, price + paid);
                }
            }
            consider(Wares::Goods(items), buyer, cost, price);
        }
    }
    best
}

/// What a house would make by taking fine things and nothing else from one camp to another, for
/// whoever there would give it most for them.
fn fine_venture(world: &World, stalls: &[Stall], house: u32, (from, to): (usize, usize), lends: bool, far: bool, budget: f32) -> Option<Venture> {
    let (sells, buys) = (&stalls[from], &stalls[to]);
    if !luxury::on(world) || sells.luxury == [None; luxury::COUNT] {
        return None;
    }
    let (here, there) = (going(world, sells.cell).goods, going_for(world, buys, house).goods);
    let mut patrons: Vec<SimId> = buys.wants_luxury.iter().flatten().copied().filter(|&id| world.sim(id).guild != Some(house)).collect();
    patrons.sort_unstable();
    patrons.dedup();
    let mut best: Option<Venture> = None;
    for buyer in patrons {
        let purse = luxury::purse(world, buyer) + if lends { guilds::credit(world, house, buyer) } else { 0.0 };
        let (mut cost, mut price, mut items) = (0.0, 0.0, Vec::new());
        for kind in Luxury::ALL {
            let Some(seller) = sells.luxury[kind as usize].filter(|&id| !money::on(world) || money::takes_coin(world, id)) else { continue };
            let one = Item::Fine(seller, buyer, kind, 1.0);
            let (asked, paid) = (one.asked(world, sells.cell) * here, one.paid(world, buys.cell) * there);
            // Only what brings something in.
            let n = luxury::lot(world, &world.tribes[buys.tribe], seller, buyer, kind, ((budget - cost) / asked).min((purse - price) / paid));
            if paid > asked && n >= 1.0 {
                items.push(Item::Fine(seller, buyer, kind, n));
                (cost, price) = (cost + n * asked, price + n * paid);
            }
        }
        let profit = price - cost;
        let least = LEAST_PROFIT * civic::margin(world, sells.tribe, buys.tribe) / going(world, world.guilds[house as usize].cell).coin;
        if cost > 0.0 && profit >= least && best.as_ref().is_none_or(|b| profit > b.profit) {
            best = Some(Venture { from, to, wares: Wares::Fine { items, far }, buyer, cost, profit });
        }
    }
    best
}

/// Whether the sellers have the metal to make or ship `item` on top of all that is
/// already committed to `forged` weapons and `sold` ore lots in this deal.
fn enough_ore(world: &World, sells: &Stall, forged: &mut Vec<Artifact>, sold: &mut Ores, item: Item) -> bool {
    match item {
        Item::Ore { kind, amount, .. } => {
            let k = kind as usize;
            sold[k] += amount;
            let can = mining::can_commit(world, Some(sells.tribe), sells.cell, forged, sold) && ores::enough(world, &sells.ore_sellers, forged, sold);
            if !can {
                sold[k] -= amount;
            }
            can
        }
        _ => {
            let Some(a) = item.made().filter(|a| a.takes_ore()) else { return true };
            forged.push(a);
            // Whoever makes it may have sold their metal or worked it since it was first thought of.
            let can = ores::stocked(world, item.seller(), a) && mining::can_commit(world, Some(sells.tribe), sells.cell, forged, sold) && ores::enough(world, &sells.ore_sellers, forged, sold);
            if !can {
                forged.pop();
            }
            can
        }
    }
}

/// Whoever at a camp would buy from a house: the one with most coin who isn't in
/// it, or failing that whoever has the camp's food, who could owe it.
fn buyer_at(world: &World, stall: &Stall, house: u32) -> Option<(SimId, f32)> {
    let outside = |id: SimId| world.sim(id).guild != Some(house);
    fattest(world, &stall.members, Some(house)).or_else(|| stall.larder.map(|l| l.keeper).filter(|&k| outside(k)).map(|k| (k, world.sim(k).coin)))
}

/// Merchant houses send caravans to buy where things are cheap and sell where
/// they are dear, there and back in a month. They pay and ask what things go
/// for: all they live off is the difference, less what the road takes.
fn ventures(world: &mut World, stalls: &mut [Stall]) {
    for house in guilds::houses(world) {
        let (tribe, cell) = (world.guilds[house as usize].tribe, world.guilds[house as usize].cell);
        let at = |s: &Stall| s.cell == cell && world.tribes[s.tribe].id == tribe;
        let Some(home) = stalls.iter().position(at) else { continue };
        if !world.guild_rng.gen_bool(CARAVAN) {
            continue;
        }
        let own = STAKE * world.guilds[house as usize].coffer;
        let t = stalls[home].tribe;
        let backing = ventures::subscribe(world, house, t, cell, if own < SMALL_CHANGE { 0.0 } else { own });
        let Some(venture) = best_venture(world, stalls, house, home, &backing) else { continue };
        let grain = if let Wares::Grain { food, .. } = venture.wares { food } else { 0.0 };
        let stakes = ventures::pay_in(world, house, &backing, venture.cost, grain);
        if caravan(world, stalls, house, home, &venture, &stakes, backing.grown()) {
            restock(world, stalls, [venture.from, venture.to]);
        } else {
            ventures::refund(world, house, &stakes);
        }
    }
}

/// A house's people make the journey. Returns whether anyone set out.
fn caravan(world: &mut World, stalls: &[Stall], house: u32, home: usize, v: &Venture, stakes: &ventures::Stakes, grown: f32) -> bool {
    let away = if v.from == home { v.to } else { v.from };
    let (base, far) = (&stalls[home], &stalls[away]);
    let g = house as usize;
    let load = match v.wares {
        Wares::Grain { food, .. } => food,
        Wares::Goods(_) => v.cost,
        Wares::Fine { .. } => luxury::LIGHT * v.cost,
    };
    let mut party = grown_porters(world, base.tribe, base.cell, load, Some(world.guilds[g].master), grown);
    if party.is_empty() {
        return false;
    }
    let tribe = world.tribes[base.tribe].id;
    let worth_it = Some(v.profit.max(GAIN * v.cost));
    // Whoever is paid to stop them had better be paid by them, before they go.
    let hull = ships::at_hand(world, base.tribe, base.cell, far.cell, Some(house)).map(|s| s.1);
    let path = route_by(world, base.cell, far.cell, CAUTION, base.boats, hull).map(|r| r.0).unwrap_or_default();
    let tolls = bandits::house_tolls(world, house, tribe, &path);
    let mut spare = world.guilds[g].coffer - tolls.iter().map(|t| t.1).sum::<f32>();
    if spare < v.cost {
        return false;
    }
    let mut guards = escorts(world, base.tribe, base.cell, &party, GUARDS);
    guards.retain(|_| {
        let hired = spare >= GUARDS_PAY + v.cost;
        spare -= if hired { GUARDS_PAY } else { 0.0 };
        hired
    });
    party.extend(&guards);
    // Nothing is spent on a journey that they would not set out on.
    let (food, goods, coin) = match &v.wares {
        _ if v.from != home => (0.0, 0.0, v.cost),
        Wares::Grain { food, .. } => (*food, 0.0, 0.0),
        Wares::Goods(_) | Wares::Fine { .. } => (0.0, v.cost, 0.0),
    };
    let fine = matches!(v.wares, Wares::Fine { .. });
    let out = Trip { tribes: (base.tribe, far.tribe), camps: (base.cell, far.cell), party: &party, food, goods, coin, house: Some(house), gain: worth_it, cargo: Cargo::Merchandise, fine };
    let paying: Vec<usize> = tolls.iter().map(|t| t.0).collect();
    if cut_off(world, base.tribe, base.cell, far.cell, Some(house)) {
        world.stats.trade.halted += 1;
        return false;
    }
    let predicted = plan(world, &out, &paying);
    let bill = if banking::on(world) && v.from != home {
        predicted.as_ref().and_then(|p| banking::offer(world, g, out.camps, v.cost, spare, p.coin_risk))
            .filter(|bill| {
                let with_bill = Trip { coin: out.coin - bill.amount, gain: worth_it.map(|n| n - bill.fee), ..out };
                plan(world, &with_bill, &paying).is_some_and(|p| p.goes)
            })
    } else {
        None
    };
    if bill.is_none() && predicted.is_some_and(|p| !p.goes) {
        world.stats.trade.halted += 1;
        return false;
    }
    let before = guilds::wealth(world, house);
    bandits::buy_house_passage(world, house, tribe, &path);
    for &id in &guards {
        banking::move_marks(world, Holder::House(g), Holder::Person(id), GUARDS_PAY, None);
        world.guilds[g].coffer -= GUARDS_PAY;
        world.holdings_mut(id).coin += GUARDS_PAY;
        world.stats.guilds.coin_traded += GUARDS_PAY;
        world.stats.guilds.guards_hired += 1;
    }
    let trip = |food: f32, goods: f32, coin: f32, there: bool, gain: Option<f32>| Trip {
        // They are the same people both ways, with their own boats and safe conduct.
        tribes: (base.tribe, far.tribe),
        camps: if there { (base.cell, far.cell) } else { (far.cell, base.cell) },
        party: &party,
        food,
        goods,
        coin,
        house: Some(house),
        gain,
        cargo: Cargo::Merchandise,
        fine,
    };
    if v.from == home {
        // Buy here, sell there, and bring back the money.
        let load = match &v.wares {
            Wares::Grain { food, .. } => trip(*food, 0.0, 0.0, true, worth_it),
            Wares::Goods(_) | Wares::Fine { .. } => trip(0.0, v.cost, 0.0, true, worth_it),
        };
        let reserved = banking::on(world) && matches!(v.wares, Wares::Grain { .. });
        let (passage, path, mut marks) = outbound_purchase(world, &load, g, v.cost, reserved);
        if !passage.went {
            return false;
        }
        let lost = transit_loss(world, &path, base.wheel, base.pottery, hull) * mining::road_loss(world, base.tribe, Some(world.guilds[g].master));
        let due = buy_and_deliver(world, stalls, house, v, (1.0, &mut marks), &passage, lost);
        let (paid, marks) = guilds::charge(world, house, v.buyer, due);
        reputation::sold(world, (world.guilds[g].master, Some(house), base.tribe), (v.buyer, far.tribe), due, turns_out(world, &v.wares));
        if banking::on(world) {
            world.banking.road = marks;
        }
        let (back, _) = travel(world, &trip(0.0, 0.0, paid, false, None));
        let left = std::mem::take(&mut world.banking.road);
        banking::put(world, Holder::House(g), left);
        world.guilds[g].coffer += paid * back.coin_kept;
    } else {
        // Take money there, buy, and sell at home.
        let draft = bill.and_then(|bill| banking::issue(world, bill));
        let (covered, fee) = bill.filter(|_| draft.is_some()).map_or((0.0, 0.0), |bill| (bill.amount, bill.fee));
        let physical = v.cost - covered;
        if banking::on(world) {
            world.banking.road = banking::take(world, Holder::House(g), physical, None);
            world.banking.road_robbed = [0.0; 2];
            world.guilds[g].coffer -= physical;
        }
        let (passage, path) = travel(world, &trip(0.0, 0.0, physical, true, worth_it.map(|n| n - fee)));
        let mut marks = std::mem::take(&mut world.banking.road);
        if !passage.went {
            if banking::on(world) {
                banking::put(world, Holder::House(g), marks);
                world.guilds[g].coffer += physical;
            }
            if let Some(id) = draft {
                banking::cancel(world, id);
            }
            return false;
        }
        // Robbed on the way there, they buy what they still can.
        let left = if banking::on(world) {
            let robbed = world.banking.road_robbed;
            let drawn = draft.map_or(0.0, |id| banking::redeem(world, id, far.cell, robbed));
            marks.add(banking::pick_coins(world, Holder::House(g), None, drawn));
            world.guilds[g].coffer -= drawn;
            if draft.is_some() { (physical * passage.coin_kept + drawn) / v.cost } else { passage.coin_kept }
        } else {
            world.guilds[g].coffer -= v.cost;
            passage.coin_kept
        };
        let load = match &v.wares {
            Wares::Grain { food, .. } => trip(food * left, 0.0, 0.0, false, None),
            Wares::Goods(_) | Wares::Fine { .. } => trip(0.0, v.cost * left, 0.0, false, None),
        };
        let (back, _) = travel(world, &load);
        let lost = transit_loss(world, &path, base.wheel, base.pottery, hull) * mining::road_loss(world, base.tribe, Some(world.guilds[g].master));
        let due = buy_and_deliver(world, stalls, house, v, (left, &mut marks), &back, lost);
        let (paid, marks) = guilds::charge(world, house, v.buyer, due);
        banking::put(world, Holder::House(g), marks);
        reputation::sold(world, (world.guilds[g].master, Some(house), base.tribe), (v.buyer, base.tribe), due, turns_out(world, &v.wares));
        world.guilds[g].coffer += paid;
    }
    reputation::talk(world, base.tribe, far.tribe);
    meet(world, &party, if v.from == home { v.buyer } else { far.larder.map_or(v.buyer, |l| l.keeper) });
    if let Some(m) = world.markets.iter_mut().find(|m| m.cell == far.cell) {
        m.deals += 1;
        m.food += if let Wares::Grain { food, .. } = v.wares { food } else { 0.0 };
    }
    let (a, b) = (tribe, world.tribes[far.tribe].id);
    if a != b && world.relation(a, b) < WARM_ENOUGH {
        world.shift_relation(a, b, WARMTH);
    }
    world.stats.nobility.caravans += base.horses as u32;
    if let Wares::Fine { far, .. } = v.wares {
        world.stats.luxury.caravans += 1;
        world.stats.luxury.far += far as u32;
    }
    let profit = guilds::wealth(world, house) - before;
    reputation::came_home(world, house, profit);
    let profit = ventures::settle(world, house, stakes, profit);
    guilds::reckon(world, house, profit, DIVIDEND);
    true
}

/// Set the grain money aside before road tolls can draw on the house's chest.
fn outbound_purchase(world: &mut World, trip: &Trip, g: usize, cost: f32, reserved: bool) -> (Passage, Vec<usize>, Marks) {
    let holder = Holder::House(g);
    let mut marks = Marks::default();
    if reserved {
        marks = banking::take(world, holder, cost, None);
        world.guilds[g].coffer -= cost;
    }
    let (passage, path) = travel(world, trip);
    if passage.went && !reserved {
        marks = banking::take(world, holder, cost, None);
        world.guilds[g].coffer -= cost;
    } else if !passage.went && reserved {
        banking::put(world, holder, std::mem::take(&mut marks));
        world.guilds[g].coffer += cost;
    }
    (passage, path, marks)
}

/// What a house gets for things at a camp, for the name it has there.
fn going_for(world: &World, stall: &Stall, house: u32) -> Prices {
    let (p, by) = (going(world, stall.cell), reputation::terms(world, world.tribes[stall.tribe].id, house));
    Prices { grain: p.grain * by, goods: p.goods * by, ..p }
}

/// What a caravan carries, if it turns out to be bad.
fn turns_out(world: &World, wares: &Wares) -> &'static str {
    match wares {
        Wares::Grain { .. } => "short measure of grain",
        Wares::Goods(items) | Wares::Fine { items, .. } => items.iter().copied().max_by(|x, y| x.price(world).total_cmp(&y.price(world))).map_or("bad wares", Item::bad),
    }
}

/// A house pays for its wares with whatever share `left` of the money it has
/// still got, and they come to whoever wants them. Returns what is due for them.
fn buy_and_deliver(world: &mut World, stalls: &[Stall], house: u32, v: &Venture, (left, marks): (f32, &mut Marks), passage: &Passage, lost: f32) -> f32 {
    let (seller, buyer) = (&stalls[v.from], &stalls[v.to]);
    let (here, there) = (going(world, seller.cell), going_for(world, buyer, house));
    match &v.wares {
        Wares::Grain { larder, food } => {
            let budget = v.cost * left;
            let food = if banking::on(world) {
                let buy_p = pricefix::caravan_buy_price(world, seller.cell, here.grain, there.grain);
                (food * left).min(marks.counts(world, larder.keeper, budget) / buy_p)
            } else {
                food * left
            };
            let arrived = food * passage.kept * (1.0 - lost);
            let (buy_p, sell_p, arrived) = pricefix::caravan_grain(world, house, seller.cell, buyer.cell, larder.keeper, food, arrived, here.grain, there.grain);
            take_from(world, *larder, food);
            let coin = if banking::on(world) {
                let (_, coin, paid) = marks.spend_at(world, larder.keeper, budget, food * buy_p);
                banking::put(world, Holder::Person(larder.keeper), paid);
                banking::put(world, Holder::House(house as usize), std::mem::take(marks));
                world.guilds[house as usize].coffer += budget - coin;
                coin
            } else {
                food * buy_p
            };
            world.holdings_mut(larder.keeper).coin += coin;
            world.stats.guilds.coin_traded += food * buy_p;
            world.stats.trade.food_lost += food * passage.kept * lost;
            feed(world, v.buyer, &buyer.members, arrived);
            arrived * sell_p
        }
        Wares::Goods(items) | Wares::Fine { items, .. } => {
            let (mut money, mut due) = (v.cost * left, 0.0);
            for &item in items {
                let asked = item.asked(world, seller.cell) * here.goods;
                let has = if banking::on(world) { marks.counts(world, item.seller(), money) } else { money };
                if asked > has + 1e-3 {
                    continue;
                }
                // Nobody pays for what can't be made any more.
                if let Some(a) = item.made() {
                    if !ores::stocked(world, item.seller(), a) {
                        continue;
                    }
                    ores::sets_to_work(world, item.seller(), a);
                }
                let asked = if banking::on(world) {
                    let (_, coin, paid) = marks.spend_at(world, item.seller(), money, asked);
                    banking::put(world, Holder::Person(item.seller()), paid);
                    coin
                } else {
                    asked.min(money)
                };
                money -= asked;
                world.holdings_mut(item.seller()).coin += asked;
                world.stats.guilds.coin_traded += asked;
                guilds::dues(world, item.seller(), asked);
                if hand_over(world, seller, item, passage) {
                    let paid = item.paid(world, buyer.cell) * there.goods;
                    due += paid;
                    if let Item::Fine(_, who, kind, n) = item {
                        luxury::delivered(world, (seller.tribe, buyer.tribe), who, kind, n, (0.0, paid), Some((house, asked)));
                    }
                }
            }
            // What they couldn't spend comes home with them.
            banking::put(world, Holder::House(house as usize), std::mem::take(marks));
            world.guilds[house as usize].coffer += money;
            due
        }
    }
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
    let pace = tools::together(world, &crew, |t| t.builds) as f64;
    if crew.len() < BRIDGE_CREW || !world.trade_rng.gen_bool(BRIDGE_RATE * pace * if mason { MASONS_BRIDGE } else { 1.0 }) {
        return;
    }
    crew.sort_by(|&x, &y| world.sim(x).starvation.total_cmp(&world.sim(y).starvation).then(x.cmp(&y)));
    for &id in &crew[..BRIDGE_CREW] {
        world.holdings_mut(id).starvation += BRIDGE_FOOD;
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
    Beer(SimId, SimId),
    /// A bolt of cloth, dyed or not.
    Cloth(SimId, SimId, bool),
    /// So many animals of a kind.
    Beasts(SimId, SimId, usize, f32),
    /// So many fine things of a kind. Whoever they are for pays for them.
    Fine(SimId, SimId, Luxury, f32),
    /// Ore or salt that one tribe sells another, whoever sees to it.
    Ore { kind: Deposit, amount: f32, tribes: (usize, usize), seller: SimId, buyer: SimId },
}

impl Item {
    /// Which of the things that have a price it is (see `market`).
    fn ware(self) -> usize {
        match self {
            Item::Thing(a, ..) => market::thing(a),
            Item::Wool(..) => market::WOOL,
            Item::Beer(..) => market::BEER,
            Item::Cloth(.., dyed) => market::cloth_of(dyed),
            Item::Beasts(_, _, k, _) => market::beasts(k),
            Item::Ore { kind, .. } => market::ore(kind),
            Item::Fine(_, _, kind, _) => market::fine(kind),
        }
    }

    /// What it goes for on a parcel, but for what a coin is worth there.
    fn fetches(self, world: &World, cell: usize) -> f32 {
        self.price(world) * market::rate(world, cell, self.ware())
    }

    /// What it usually goes for.
    fn price(self, world: &World) -> f32 {
        match self {
            Item::Thing(a, ..) => price(world, a),
            Item::Wool(..) => WOOL * WOOL_PRICE,
            Item::Beer(..) => brewing::LOT * brewing::PRICE,
            Item::Cloth(.., dyed) => cloth::price(dyed),
            Item::Beasts(_, _, k, n) => nomads::price(k, n),
            Item::Ore { kind, amount, .. } => amount * mining::price(kind),
            Item::Fine(_, _, kind, n) => n * luxury::price(kind),
        }
    }

    /// How much of what porters can carry it takes up. Animals walk.
    fn weight(self, world: &World) -> f32 {
        match self {
            Item::Beasts(..) => 0.0,
            Item::Cloth(..) => cloth::LIGHT * self.price(world),
            Item::Fine(..) => luxury::LIGHT * self.price(world),
            _ => self.price(world),
        }
    }

    /// Whether it is what merchants live off: cheap where it comes from, dear elsewhere.
    fn in_bulk(self) -> bool {
        matches!(self, Item::Ore { .. } | Item::Beer(..) | Item::Cloth(..) | Item::Fine(..))
    }

    /// What a merchant house pays for it on a parcel, and what it gets.
    fn asked(self, world: &World, cell: usize) -> f32 {
        self.fetches(world, cell) * if self.in_bulk() && !market::on(world) { BULLION_ASKED } else { 1.0 }
    }

    fn paid(self, world: &World, cell: usize) -> f32 {
        self.fetches(world, cell) * if self.in_bulk() && !market::on(world) { BULLION_PAID } else { 1.0 }
    }

    /// The thing someone has to make first, if they do.
    fn made(self) -> Option<Artifact> {
        match self {
            Item::Thing(a, Source { made: true, .. }, _) => Some(a),
            _ => None,
        }
    }

    /// What it is when it isn't what it should be.
    fn bad(self) -> &'static str {
        use Artifact::*;
        match self {
            Item::Thing(CopperWeapon | CopperTools, ..) => "blades of bad copper",
            Item::Thing(BronzeWeapon | BronzeTools | BronzeArmor, ..) => "bronze with too little tin in it",
            Item::Thing(IronWeapon | IronTools | SteelWeapon | SteelTools | Mail, ..) => "brittle iron",
            Item::Thing(Clothing | Woollens, ..) => "clothes that came apart",
            Item::Thing(Shield | Armor, ..) => "armor that broke at the first blow",
            Item::Thing(..) => "shoddy gear",
            Item::Wool(..) => "wool full of burrs and dirt",
            Item::Beer(..) => "sour beer",
            Item::Cloth(..) => "thin cloth",
            Item::Beasts(..) => "sick animals",
            Item::Fine(_, _, kind, _) => kind.bad(),
            Item::Ore { kind: Deposit::Copper, .. } => "bad copper",
            Item::Ore { kind: Deposit::Tin, .. } => "bad tin",
            Item::Ore { kind: Deposit::Iron, .. } => "bad iron",
            Item::Ore { kind: Deposit::Silver, .. } => "silver mixed with lead",
            Item::Ore { kind: Deposit::Salt, .. } => "salt mixed with sand",
        }
    }

    fn seller(self) -> SimId {
        match self {
            Item::Thing(_, source, _) => source.owner,
            Item::Wool(owner, _) | Item::Beer(owner, _) | Item::Cloth(owner, ..) | Item::Beasts(owner, ..) | Item::Fine(owner, ..) => owner,
            Item::Ore { seller, .. } => seller,
        }
    }
}

/// Packing the chest before debiting private purses can round away the last
/// bit of coin. A payment that is short by more than that cannot go ahead.
fn private_coin(balance: f32, promised: f32) -> Option<f32> {
    const ROUNDING: f32 = 1e-4;
    let available = balance.max(0.0);
    let short = promised - available;
    debug_assert!(short <= ROUNDING, "promised {promised} coin from a purse with {balance}");
    (short <= ROUNDING).then_some(promised.min(available))
}

/// People of camp `from` walk to camp `to` to sell what they have for food or coin,
/// or to buy with theirs. The hungry take food as long as there is any, and others
/// coin. Returns whether anyone went.
fn deal(world: &mut World, from: &Stall, to: &Stall, sells: bool) -> bool {
    let (seller, buyer) = if sells { (from, to) } else { (to, from) };
    let prices = quote(world, from, to);
    let (spare, purse) = means(seller, buyer);
    let Some(payer) = buyer.larder.map(|l| l.keeper).or(buyer.purse.map(|p| p.0)).or(buyer.chest.first().map(|s| s.who)) else { return false };
    let first = if sells { seller.goods.iter().flatten().next().map(|s| s.owner).or(seller.wool).or(seller.cloth[1]).or(seller.cloth[0]).or(seller.ore_sellers.iter().flatten().next().copied()).or(seller.beasts.map(|b| b.0)).or(seller.luxury.iter().flatten().next().copied()) } else { Some(payer) };
    let party = porters(world, from.tribe, from.cell, worth(world, seller, buyer, prices, to.cell).min(spare + purse), first);
    if party.is_empty() {
        return false;
    }
    // The dearest first, as far as the food and the porters go.
    let mut items: Vec<Item> = Artifact::ALL.iter().filter_map(|&a| Some(Item::Thing(a, seller.goods[a as usize]?, buyer.wants[a as usize]?))).collect();
    items.extend(seller.wool.zip(buyer.wants_wool).map(|(owner, who)| Item::Wool(owner, who)));
    items.extend(seller.beer.zip(buyer.wants_beer).map(|(owner, who)| Item::Beer(owner, who)));
    items.extend(drapery(seller, buyer));
    items.extend(finery(world, seller, buyer));
    items.extend(seller.beasts.and_then(|(owner, k, n)| buyer.wants_beasts[k].map(|who| Item::Beasts(owner, who, k, n))));
    items.extend(bullion(world, seller, buyer, spare + purse, payer));
    let theirs = world.tribes[buyer.tribe].id;
    items.retain(|i| !reputation::shunned(world, theirs, i.seller(), None));
    items.sort_by(|x, y| y.fetches(world, to.cell).total_cmp(&x.fetches(world, to.cell)));
    let ship = ships::at_hand(world, from.tribe, from.cell, to.cell, None);
    let hold = ship.map_or(1.0, |s| crate::naval::load(world, s.0));
    let carried = LOAD * party.len() as f32 * from.haul() * hold;
    let carried = ship.map_or(carried, |s| carried.min(crate::naval::hold(world, s.0)));
    let (mut food, mut coin, mut goods, mut makers, mut forged, mut sold) = (0.0, 0.0, 0.0, Vec::new(), Vec::new(), mining::NO_ORE);
    let (theirs, own) = if coin::first(world) { (coin::WANTS_FOOD, coin::WANTS_FOOD) } else { (WOULD_EAT, 0.0) };
    let eats = |seller_hunger: f32, s: &Sim| seller_hunger > theirs || s.starvation > own;
    // The food and the coin that each of them goes for.
    let mut paid: Vec<(f32, f32)> = Vec::new();
    // Food that each store has been promised so far, and what came to nothing for want of anybody who needs more.
    let free = worth::on(world);
    let (mut promised, mut turned_down): (BTreeMap<SimId, f32>, u32) = (BTreeMap::new(), 0);
    let theirs_to_eat = buyer.larder.filter(|l| free && !l.herd).map(|l| worth::table(world, l.keeper));
    // What people give for fine things out of their own purses, and what of the camp's coin is spoken for by that.
    let (mut own_coin, mut spoken_for): (Vec<(SimId, usize, f32)>, f32) = (Vec::new(), 0.0);
    // What there is besides food where people take whatever they think others will, what of it goes for each thing, and what each seller was promised.
    let paid_in_kind = money::on(world);
    let there = money::still_there(world, &buyer.chest);
    let (mut chest, mut given) = (there.clone(), Vec::new());
    let mut had: BTreeMap<SimId, [f32; money::KINDS]> = BTreeMap::new();
    let (mut heavy, mut in_kind) = (0.0f32, 0.0f32);
    items.retain(|item| {
        let made = item.made();
        let mut gives: Vec<money::Give> = Vec::new();
        let value = item.fetches(world, to.cell) * prices.goods;
        let used_hold = if ship.is_some() { heavy } else { 0.0 };
        let (most_food, most_coin) = (spare.min(carried) - food - used_hold, purse - spoken_for - coin);
        let from_own = match *item {
            Item::Fine(_, who, ..) => {
                let spent = own_coin.iter().filter(|x| x.0 == who).fold(0.0, |all, x| all + x.2);
                // If they are left with too little to go shopping, that is out of the camp's purse as well.
                let pays = if paid_in_kind && banking::on(world) {
                    gives = money::own_payment(world, &chest, who, item.seller(), value * prices.coin);
                    let nominal = gives.iter().map(|g| g.n).sum::<f32>();
                    let pays = !gives.is_empty() && luxury::affords(world, who, nominal, spent)
                        && world.sim(who).coin >= nominal + 2.0 * SMALL_CHANGE;
                    if !pays {
                        gives.clear();
                    }
                    pays
                } else {
                    let has = if paid_in_kind {
                        money::coin_of(&mut chest, who).map_or(0.0, |n| *n)
                    } else if banking::on(world) {
                        (world.sim(who).coin - spent).min(most_coin)
                    } else {
                        most_coin
                    };
                    purse > 0.0 && value + 2.0 * SMALL_CHANGE <= has && luxury::affords(world, who, value, spent) && (!paid_in_kind || money::takes_coin(world, item.seller()))
                };
                if !pays && buyer.larder.is_none_or(|l| l.keeper != who) {
                    return false;
                }
                Some(if pays { value } else { 0.0 })
            }
            _ => None,
        };
        let (mut keeper, mut agreed) = (0, None);
        if free {
            keeper = self::keeper(world, item.seller());
            let table = worth::table(world, keeper).with(promised.get(&keeper).copied().unwrap_or(0.0));
            let most_food = most_food.max(0.0);
            let mut coins = from_own.unwrap_or(most_coin.max(0.0));
            // They want it more than what it goes for, or they wouldn't be here.
            let keen = (buyer.offers / market::rate(world, to.cell, item.ware())).max(1.0);
            agreed = if paid_in_kind && from_own.is_none() {
                worth::split_by(&table, value, most_food, prices.grain, prices.coin, |rest| {
                    let had = had.get(&item.seller()).copied().unwrap_or([0.0; money::KINDS]);
                    gives = money::from_chest(world, &chest, item.seller(), rest * prices.coin, keen, &had, Some(item.ware()), carried - food - heavy);
                    coins = gives.iter().map(|g| g.counts).sum::<f32>() / prices.coin;
                    coins
                })
            } else {
                worth::split(&table, value, most_food, coins, prices.grain, prices.coin)
            };
            agreed = agreed.map(|x| if from_own.is_some_and(|own| own > 0.0) { (0.0, value) } else { x });
            // Nor do the buyers part with more than it is worth to them.
            agreed = agreed.filter(|&(f, c)| {
                let misses = theirs_to_eat.map_or(f, |t| t.with(-food).misses(f));
                // What isn't food costs them what it is worth to them, whatever it counts for.
                let c = if gives.is_empty() { c } else { gives.iter().map(|g| g.cost).sum::<f32>() / prices.coin };
                misses + c * prices.coin <= value * prices.coin * keen
            });
            if agreed.is_none() {
                turned_down += ((value - value.min(coins)) / prices.grain <= most_food) as u32;
                return false;
            }
        }
        let in_coin = if let Some((_, coin)) = agreed {
            coin
        } else if let Some(own) = from_own {
            own
        } else if purse <= 0.0 {
            0.0
        } else if eats(seller.hunger, world.sim(item.seller())) {
            (value - most_food.max(0.0) * prices.grain).max(0.0)
        } else {
            value.min(most_coin)
        };
        let in_food = agreed.map_or((value - in_coin) / prices.grain, |x| x.0);
        if banking::on(world) && paid_in_kind && !free && from_own.is_none() && in_coin > 0.0 {
            gives = money::from_chest(world, &chest, item.seller(), in_coin * prices.coin, 1.0, &[0.0; money::KINDS], Some(item.ware()), carried - food - heavy);
            if gives.iter().map(|g| g.counts).sum::<f32>() < in_coin * prices.coin * 0.9999 {
                return false;
            }
        }
        // Nobody makes more than one thing in a month.
        let new_heavy = gives.iter().map(|g| g.weighs).sum::<f32>();
        let fits_hold = ship.is_none() || food + in_food + heavy + new_heavy <= carried;
        let can = food + in_food <= spare.min(carried) && fits_hold && (paid_in_kind || in_coin <= most_coin) && goods + item.weight(world) <= carried && !(made.is_some() && makers.contains(&item.seller()))
            && enough_ore(world, seller, &mut forged, &mut sold, *item);
        if can {
            food += in_food;
            match *item {
                Item::Fine(_, who, ..) if in_coin > 0.0 && gives.is_empty() => {
                    if let Some(has) = money::coin_of(&mut chest, who).filter(|_| paid_in_kind) {
                        *has -= in_coin;
                    }
                    own_coin.push((who, paid.len(), in_coin));
                    spoken_for += in_coin + 2.0 * SMALL_CHANGE;
                }
                _ if paid_in_kind => {}
                _ => coin += in_coin,
            }
            for g in &gives {
                chest[g.stock].n -= g.n;
                heavy += g.weighs;
                had.entry(item.seller()).or_insert([0.0; money::KINDS])[g.kind as usize] += g.n;
                if g.kind == money::Kind::Coin {
                    coin += g.n;
                } else {
                    in_kind += g.counts;
                }
            }
            given.push(gives);
            goods += item.weight(world);
            paid.push((in_food, in_coin));
            if free {
                *promised.entry(keeper).or_default() += in_food;
            }
            if made.is_some() {
                makers.push(item.seller());
            }
        }
        can
    });
    world.stats.worth.turned_down += turned_down;
    if items.is_empty() {
        return false;
    }
    let hull = ships::at_hand(world, from.tribe, from.cell, to.cell, None).map(|s| s.1);
    // What isn't there yet is made before they go.
    let metal: Vec<(SimId, Ores)> = items.iter().filter_map(|i| Some((i.seller(), i.made()?))).map(|(id, a)| (id, ores::sets_to_work(world, id, a))).collect();
    // What they promised besides food leaves with them, so that nobody can pay a toll with it as well.
    given.resize(items.len(), Vec::new());
    #[cfg(test)]
    let before = money::audit::all(world);
    let (packed, marks) = money::pack(world, &there, &mut given);
    let banked = banking::on(world);
    let mut own_marks = Vec::new();
    let mut reserved = 0;
    if paid_in_kind {
        let checked = crate::hosts::on(world);
        for (who, item, sum) in &mut own_coin {
            let purse = &mut world.holdings_mut(*who).coin;
            if checked && *sum > *purse {
                let Some(payment) = private_coin(*purse, *sum) else { break };
                *sum = payment;
                paid[*item].1 = payment;
            }
            if banked {
                let marked = banking::take(world, Holder::Person(*who), *sum, None);
                world.banking.road.add(marked.clone());
                own_marks.push((*who, *sum, marked));
            }
            world.holdings_mut(*who).coin -= *sum;
            reserved += 1;
        }
    }
    if banked && !paid_in_kind && coin > 0.0 && reserved == own_coin.len() {
        let payers: Vec<_> = if coin::first(world) {
            moneyed(world, &buyer.members).map(|s| (s.id, s.coin)).collect()
        } else {
            buyer.purse.into_iter().collect()
        };
        let all: f32 = payers.iter().map(|p| p.1).sum();
        let mut left = coin.min(all);
        let mut balance = all;
        for (who, has) in payers {
            let sum = (has * left / balance.max(f32::MIN_POSITIVE)).min(has).min(left);
            let marked = banking::take(world, Holder::Person(who), sum, None);
            world.banking.road.add(marked.clone());
            world.holdings_mut(who).coin -= sum;
            own_marks.push((who, sum, marked));
            left -= sum;
            balance -= has;
        }
    }
    let all_coin = own_coin.iter().fold(coin, |all, x| all + x.2);
    let trip = Trip { tribes: (from.tribe, to.tribe), camps: (from.cell, to.cell), party: &party, food, goods, coin: all_coin, house: None, gain: Some(GAIN * 2.0 * (food + all_coin + in_kind)), cargo: Cargo::Barter, fine: false };
    let ((passage, path), left) = if paid_in_kind && reserved != own_coin.len() {
        ((Passage::HALTED, Vec::new()), packed)
    } else {
        money::with_cart(world, packed, |world| travel(world, &trip))
    };
    if !passage.went {
        if banked {
            for (who, sum, marked) in own_marks {
                banking::put(world, Holder::Person(who), marked);
                world.holdings_mut(who).coin += sum;
            }
            world.banking.road = Marks::default();
        } else if paid_in_kind {
            own_coin.iter().take(reserved).for_each(|&(who, _, sum)| world.holdings_mut(who).coin += sum);
        }
        money::unpack(world, &there, &given, marks);
        metal.into_iter().for_each(|(id, of)| ores::thinks_better(world, id, of));
        return false;
    }
    let lost = transit_loss(world, &path, from.wheel, from.pottery, hull) * mining::road_loss(world, from.tribe, buyer.larder.map(|l| l.keeper));
    if let Some(larder) = buyer.larder {
        take_from(world, larder, food);
    }
    for &(who, _, sum) in &own_coin {
        if !banked {
            world.holdings_mut(who).coin -= if paid_in_kind { 0.0 } else { sum };
        }
        world.stats.guilds.coin_traded += sum;
    }
    // Whoever sold something may have fallen on the way. Then those at home have it.
    let home = |world: &World, id: SimId| if world.sim(id).alive { id } else { seller.members.iter().copied().find(|&m| world.sim(m).alive).unwrap_or(id) };
    let mut direct = Marks::default();
    for (_, _, mut marked) in own_marks {
        direct.add(marked.share(passage.coin_kept));
    }
    world.banking.road = Marks::default();
    let mut direct_coin = if banking::on(world) { (all_coin - packed[money::Kind::Coin as usize]) * passage.coin_kept } else { 0.0 };
    let mut counted = Vec::new();
    if paid_in_kind {
        let to: Vec<SimId> = items.iter().map(|i| home(world, i.seller())).collect();
        counted = money::unload(world, &there, &given, &to, (packed, left), passage.coin_kept, marks);
        #[cfg(test)]
        money::audit::road(world, before);
    } else if banking::on(world) {
        world.stats.guilds.coin_traded += coin;
    } else if coin > 0.0 && coin::first(world) {
        coin::chip_in(world, &buyer.members, coin);
    } else if let Some((rich, _)) = buyer.purse.filter(|_| coin > 0.0) {
        world.holdings_mut(rich).coin -= coin;
        world.stats.guilds.coin_traded += coin;
    }
    for (i, (item, &(in_food, in_coin))) in items.iter().zip(&paid).enumerate() {
        let gives = &given[i];
        worth::went_for(world, item.ware(), market::rate(world, to.cell, item.ware()));
        let came = hand_over(world, seller, *item, &passage);
        let (share, coin) = (in_food * passage.kept * (1.0 - lost), if gives.is_empty() { in_coin * passage.coin_kept } else { counted[i] / prices.coin });
        // What of it was in coin.
        let coins = if gives.is_empty() { coin } else { gives.iter().filter(|g| g.kind == money::Kind::Coin).map(|g| g.counts).sum::<f32>() * passage.coin_kept / prices.coin };
        if let Item::Ore { kind, amount, .. } = *item
            && came
            && ores::on(world)
        {
            // It is theirs who gave something for it, robbed on the way or not.
            let mut gave: Vec<(SimId, f32)> = gives.iter().map(|g| (there[g.stock].who, g.counts / prices.coin)).collect();
            gave.push((payer, in_food * prices.grain));
            ores::split(world, payer, kind, amount, &gave);
        }
        worth::note(world, item.seller(), share, coins, coin - coins);
        feed(world, item.seller(), &seller.members, share);
        if gives.is_empty() {
            let to = if paid_in_kind { home(world, item.seller()) } else { item.seller() };
            banking::put(world, Holder::Person(to), direct.share(coin / direct_coin.max(f32::MIN_POSITIVE)));
            direct_coin -= coin;
            world.holdings_mut(to).coin += coin;
        }
        if matches!(item, Item::Thing(..) | Item::Cloth(..) | Item::Fine(..)) {
            guilds::dues(world, item.seller(), share + coin);
        }
        if came {
            if let Item::Fine(_, who, kind, n) = *item {
                luxury::delivered(world, (seller.tribe, buyer.tribe), who, kind, n, (in_food, in_coin), None);
            }
            reputation::sold(world, (item.seller(), None, seller.tribe), (payer, buyer.tribe), share + coin, item.bad());
        }
    }
    let abroad = from.tribe != to.tribe;
    let t = &mut world.stats.trade;
    t.trips += 1;
    t.food_traded += food;
    world.stats.nobility.caravans += from.horses as u32;
    let t = &mut world.stats.trade;
    t.food_lost += food * passage.kept * lost;
    t.abroad += abroad as u32;
    if let Some(m) = world.markets.iter_mut().find(|m| m.cell == to.cell) {
        m.deals += 1;
        m.food += food;
        t.at_market += 1;
    }
    let host = if sells { payer } else { items[0].seller() };
    meet(world, &party, host);
    // They sit down with others there too.
    for &carrier in &party {
        if let Some(&other) = to.members.choose(&mut world.trade_rng) {
            meet(world, &[carrier], other);
        }
    }
    if abroad {
        reputation::talk(world, from.tribe, to.tribe);
        let (a, b) = (world.tribes[from.tribe].id, world.tribes[to.tribe].id);
        if world.relation(a, b) < WARM_ENOUGH {
            world.shift_relation(a, b, WARMTH);
        }
    }
    true
}

/// Food leaves a larder.
fn take_from(world: &mut World, larder: Larder, food: f32) {
    if larder.herd {
        nomads::pay(world, larder.keeper, food);
        return;
    }
    let keeper = world.sim_mut(larder.keeper);
    if larder.grain {
        keeper.grain -= food;
        crate::living::spent_food(world, larder.keeper, 0.0, food, "went in trade");
    } else {
        keeper.store -= food;
        crate::living::spent_food(world, larder.keeper, food, 0.0, "went in trade");
    }
}

pub(crate) fn received(world: &mut World, recipient: SimId, artifact: Artifact) {
    let g = &mut world.holdings_mut(recipient).goods[artifact as usize];
    *g = g.saturating_add(1);
    world.stats.trade.goods_traded += 1;
}

/// Something sold changes hands, or falls to whoever robbed them. If it had to be made, the
/// metal is in it already (see `ores::sets_to_work`). Returns whether it got where it was going.
fn hand_over(world: &mut World, from: &Stall, item: Item, passage: &Passage) -> bool {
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
                let cost = artifact.food_cost(world);
                let k = world.sim_mut(keeper);
                k.store = (k.store - cost).max(0.0);
                world.stats.goods_built += 1;
                mining::smelt(world, Some(from.tribe), from.cell, artifact);
                mining::forged(world, artifact);
                tools::forged(world, source.owner, artifact);
            }
            tools::sold(world, artifact);
            if let Some(band) = robber {
                bandits::take_goods(world, band, artifact);
            } else {
                received(world, recipient, artifact);
            }
        }
        Item::Wool(owner, recipient) => {
            world.holdings_mut(owner).wool -= WOOL;
            // Robbers have no use for it, and leave it in the ditch.
            if robber.is_none() {
                world.holdings_mut(recipient).wool += WOOL;
                world.stats.trade.wool_traded += WOOL;
            }
        }
        Item::Beer(owner, recipient) => {
            let s = world.sim_mut(owner);
            s.beer = (s.beer - brewing::LOT).max(0.0);
            // Robbers drink it on the spot.
            if robber.is_none() {
                world.holdings_mut(recipient).beer += brewing::LOT;
                world.stats.brewing.sold += brewing::LOT;
            }
        }
        Item::Cloth(owner, recipient, dyed) => cloth::sold(world, owner, robber.is_none().then_some(recipient), dyed),
        // Robbers drive them off.
        Item::Beasts(owner, recipient, k, n) => nomads::sold(world, owner, robber.is_none().then_some(recipient), k, n),
        Item::Ore { kind, amount, seller, buyer, .. } if ores::on(world) => ores::ship(world, kind, amount, (seller, buyer), robber),
        Item::Ore { kind, amount, tribes, .. } => mining::ship(world, kind, amount, tribes, robber),
        // Robbers know what a ring is worth.
        Item::Fine(owner, recipient, kind, n) => luxury::sold(world, owner, recipient, kind, n, robber),
    }
    robber.is_none()
}

/// Food someone earned: they eat, then their household, and the rest goes into
/// the store they live from. If they are gone, their camp has it.
pub(crate) fn feed(world: &mut World, id: SimId, camp: &[SimId], food: f32) {
    let Some(id) = std::iter::once(id).chain(camp.iter().copied()).find(|&m| world.sim(m).alive && world.sim(m).is_adult()) else { return };
    let mut left = crime::eat_one(world, id, food);
    let family: Vec<SimId> = marriage::spouses(world.sim(id)).into_iter().chain(farm::young(world, id)).filter(|&f| world.sim(f).alive).collect();
    for f in family {
        left = crime::eat_one(world, f, left);
    }
    let keeper = keeper(world, id);
    world.holdings_mut(keeper).store += left;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disease;
    use crate::exchange::Gift;
    use crate::genes::Trait;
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

    fn merchant_route() -> (World, Vec<SimId>, Vec<SimId>, u32, Vec<Stall>) {
        let (mut w, a, b) = world();
        w.cfg.banking = true;
        w.cfg.guilds = true;
        w.cfg.trade = true;
        for &id in a.iter().chain(&b) {
            w.sim_mut(id).knows = tech::with(&[Tech::Coinage, Tech::Writing, Tech::Weights]);
            w.sim_mut(id).store = 15.0;
        }
        w.activate(0);
        let house = guilds::form(&mut w, guilds::GuildKind::Merchant, a[0], &[a[1]]) as u32;
        w.activate(0);
        w.land.road[THERE] = 1.0;
        let stalls = vec![stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, b.clone())];
        (w, a, b, house, stalls)
    }

    fn grain_venture(from: usize, to: usize, seller: SimId, buyer: SimId, food: f32, cost: f32, profit: f32) -> Venture {
        let larder = Larder { keeper: seller, spare: 15.0, grain: false, herd: false };
        Venture { from, to, wares: Wares::Grain { larder, food }, buyer, cost, profit }
    }

    #[test]
    fn a_bill_makes_a_risky_purchase_journey_worth_taking() {
        let (mut w, a, b, house, stalls) = merchant_route();
        w.activate(1);
        let partner = guilds::form(&mut w, guilds::GuildKind::Scribal, b[0], &[b[1]]);
        w.activate(1);
        w.guilds[house as usize].coffer = 20.0;
        w.guilds[partner].coffer = 6.0;
        w.land.risk.fill(0.4);
        w.prices.insert(HERE, Prices { grain: 2.0, ..Prices::USUAL });
        w.sim_mut(a[2]).coin = 20.0;
        let v = grain_venture(1, 0, b[2], a[2], 6.0, 6.0, 1.0);
        let stakes = ventures::Stakes::default();

        let learned = w.sim(b[0]).knows;
        w.sim_mut(b[0]).knows = tech::with(&[Tech::Coinage]);
        assert!(!caravan(&mut w, &stalls, house, 0, &v, &stakes, 1.0));
        assert_eq!(w.stats.trade.halted, 1);
        w.sim_mut(b[0]).knows = learned;
        assert!(caravan(&mut w, &stalls, house, 0, &v, &stakes, 1.0));
        let tally = banking::year(&w);
        assert_eq!((tally.issued, tally.redeemed, tally.defaulted), (1, 1, 0));
        assert!(w.sim(b[2]).coin > 5.99 && w.sim(a[2]).coin < 20.0);
    }

    #[test]
    fn outbound_grain_tolls_leave_the_house_purchase_money_in_escrow() {
        let (mut w, a, b, house, stalls) = merchant_route();
        w.cfg.tolls = true;
        w.cfg.coin_first = true;
        w.cfg.crime = false;
        w.tribes[1].chiefdom = true;
        w.tribes[1].chief = Some(b[0]);
        w.sim_mut(b[0]).traits.set(Trait::Generosity, 0.0);
        let purse = Holder::House(house as usize);
        let marks = banking::tests::marked_purse(&mut w, a[0], a[2], 2.0, 0);
        banking::put(&mut w, purse, marks);
        w.guilds[house as usize].coffer = 6.0;
        w.prices.insert(THERE, Prices { grain: 2.0, ..Prices::USUAL });
        // The buyer pays on credit, so their payment cannot hide a negative chest.
        let v = grain_venture(0, 1, a[2], b[2], 6.0, 6.0, 4.0);
        assert!(caravan(&mut w, &stalls, house, 0, &v, &ventures::Stakes::default(), 1.0));
        assert!(w.stats.tolls.paid > 0);
        assert!(w.sim(a[2]).coin > 5.5);
        assert_eq!(banking::bad_coin(&w, Holder::Person(a[2])).next().unwrap().1, 2.0);
        assert!(w.guilds[house as usize].coffer >= 0.0);
    }

    #[test]
    fn halted_outbound_grain_travel_refunds_coins_and_their_marks() {
        let (mut w, a, _, house, _) = merchant_route();
        let g = house as usize;
        let purse = Holder::House(g);
        let marks = banking::tests::marked_purse(&mut w, a[0], a[2], 3.0, 0);
        banking::put(&mut w, purse, marks);
        w.guilds[g].coffer = 4.0;
        w.land.risk.fill(1.0);
        let trip = Trip { tribes: (0, 1), camps: (HERE, THERE), party: &a[..1], food: 6.0, goods: 0.0, coin: 0.0,
            house: Some(house), gain: Some(0.0), cargo: Cargo::Merchandise, fine: false };
        let (passage, _, marks) = outbound_purchase(&mut w, &trip, g, 4.0, true);
        assert!(!passage.went);
        assert_eq!(marks, Marks::default());
        assert_eq!(w.guilds[g].coffer, 4.0);
        assert_eq!(banking::bad_coin(&w, purse).next().unwrap().1, 3.0);
    }

    #[test]
    fn caravans_size_capped_grain_purchases_at_the_agreed_price_and_refuse_bad_stamps() {
        let (mut w, a, b, house, stalls) = merchant_route();
        w.cfg.price_fixing = true;
        w.prices.insert(THERE, Prices { grain: 2.0, ..Prices::USUAL });
        w.prices.insert(HERE, Prices { grain: 0.5, ..Prices::USUAL });
        w.price_caps.insert(w.sim(b[2]).tribe, pricefix::tests::decree());
        let mut marks = banking::tests::marked_purse(&mut w, a[0], b[2], 1.0, 7);
        let v = grain_venture(1, 0, b[2], a[2], 5.0, 4.0, 0.0);
        buy_and_deliver(&mut w, &stalls, house, &v, (1.0, &mut marks), &Passage::SAFE, 0.0);
        assert_eq!(w.sim(b[2]).store, 12.0);
        assert_eq!(w.sim(b[2]).coin, 3.0);
        assert_eq!(w.guilds[house as usize].coffer, 1.0);
        assert_eq!(banking::bad_coin(&w, Holder::House(house as usize)).next().unwrap().1, 1.0);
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
    fn a_bow_costs_what_bows_go_for_at_the_market_there() {
        let paid = |rate: f32| {
            let (mut w, _, b) = barter();
            w.cfg.real_prices = true;
            let mut rates = [1.0; market::WARES];
            rates[market::thing(Artifact::Bow)] = rate;
            w.rates.insert(THERE, rates);
            w.market_of.insert(THERE, THERE);
            let camps = [w.tribes[0].members.clone(), w.tribes[1].members.clone()];
            let [x, y] = camps;
            let stalls = [stall(&w, 0, HERE, x), stall(&w, 1, THERE, y)];
            let done = deal(&mut w, &stalls[0], &stalls[1], true);
            (done, 20.0 - w.sim(b[0]).store)
        };
        let (usual, dear) = (paid(1.0), paid(1.5));
        assert!(usual.0 && dear.0 && (dear.1 / usual.1 - 1.5).abs() < 1e-3, "{usual:?} {dear:?}");
        assert!(!paid(3.9).0, "nobody has one at any price");
    }

    #[test]
    fn whoever_has_food_enough_wants_more_of_it_for_a_bow_and_a_decree_still_holds() {
        // What a bow goes for, by what its owner has in store.
        let paid = |store: f32| {
            let (mut w, a, b) = barter();
            (w.cfg.free_prices, w.cfg.guilds) = (true, true);
            w.sim_mut(a[0]).store = store;
            w.sim_mut(a[0]).starvation = if store > 0.0 { 0.0 } else { 0.4 };
            let food = |w: &World| a.iter().chain(&b).map(|&id| w.sim(id).store + w.sim(id).grain - w.sim(id).starvation).sum::<f32>();
            let had = food(&w);
            let stalls = [stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, b.clone())];
            let done = deal(&mut w, &stalls[0], &stalls[1], true);
            let bows = |of: &[SimId]| of.iter().map(|&id| w.sim(id).goods[Artifact::Bow as usize]).sum::<u8>();
            assert_eq!((bows(&a), bows(&b)), if done { (1, 1) } else { (2, 0) });
            assert!(food(&w) <= had + 1e-3 && food(&w) > had - 1.0, "but for what they ate on the way");
            (done, 20.0 - w.sim(b[0]).store, w.stats.worth.turned_down)
        };
        let (hungry, some, full) = (paid(0.0), paid(4.0), paid(200.0));
        assert!(hungry.0 && some.0 && some.1 > hungry.1, "{hungry:?} {some:?}");
        assert_eq!((full.0, full.2 > 0), (false, true));

        let (mut w, a, b) = barter();
        (w.cfg.free_prices, w.cfg.guilds, w.cfg.price_fixing) = (true, true, true);
        w.land.road[THERE] = 1.0;
        for &id in &b {
            (w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.0, 3.0);
        }
        w.sim_mut(b[1]).coin = 50.0;
        w.sim_mut(b[2]).store = 1.0;
        w.markets = vec![Market { cell: THERE, tribe: w.tribes[1].id, people: 6, deals: 0, food: 0.0 }];
        let mut stalls = [stall(&w, 0, HERE, a), stall(&w, 1, THERE, b.clone())];
        (0..40).for_each(|_| set_prices(&mut w, &stalls));
        stalls[1].coined = true;
        let free = quote(&w, &stalls[0], &stalls[1]).grain;
        let old = (1.0 + FAMINE_PRICE).min(2.5);
        assert!(free > old, "it goes above where it used to stop: {free} {old}");
        w.price_caps.insert(w.tribes[1].id, pricefix::Decree { by: b[0], cap: 1.2, ..pricefix::tests::decree() });
        assert_eq!(quote(&w, &stalls[0], &stalls[1]).grain, 1.2);
        // With nothing but barter between them it takes something else that is taken in payment.
        stalls[1].coined = false;
        assert_eq!(quote(&w, &stalls[0], &stalls[1]).grain, free);
        (w.cfg.emergent_money, w.cfg.mining) = (true, true);
        assert_eq!(quote(&w, &stalls[0], &stalls[1]).grain, 1.2);
    }

    #[test]
    fn a_bolt_of_cloth_dresses_whoever_goes_in_skins_and_a_dyed_one_the_chief() {
        let (mut w, a, b) = world();
        (w.cfg.cloth, w.cfg.advanced_tech) = (true, true);
        w.sim_mut(a[1]).cloth = [1.0, 1.0];
        w.tribes[1].chief = Some(b[2]);
        w.sim_mut(b[0]).store = 30.0;
        for &id in &b[1..] {
            w.sim_mut(id).goods[Artifact::Woollens as usize] = 1;
        }
        let stalls = [stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, b.clone())];
        let lots: Vec<Item> = drapery(&stalls[0], &stalls[1]).collect();
        assert!(matches!(lots[..], [Item::Cloth(_, first, true), Item::Cloth(_, second, false)] if (first, second) == (b[2], b[0])), "{lots:?}");
        assert!(lots.iter().all(|x| x.weight(&w) < x.price(&w) && x.asked(&w, HERE) < x.paid(&w, HERE)), "it is what merchants live off");
        assert!(deal(&mut w, &stalls[0], &stalls[1], true));
        assert!(w.sim(b[2]).finery == 1.0 && tech::has(&w.sim(b[0]).goods, Artifact::Woollens));
        assert_eq!((w.sim(a[1]).cloth, w.stats.cloth.traded), ([0.0; 2], [1, 1]));
    }

    #[test]
    fn beer_goes_to_a_chief_with_nobody_to_brew_it() {
        let (mut w, a, b) = world();
        w.cfg.brewing = true;
        w.sim_mut(a[1]).beer = 1.5;
        assert_eq!((brewing::sells(&w, &a), brewing::buys(&w, &b)), (Some(a[1]), None), "nobody has heard of it");
        w.stats.inventions[Tech::Brewing as usize] = 1;
        w.tribes[1].chief = Some(b[2]);
        w.sim_mut(b[0]).store = 30.0;
        let stalls = [stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, b.clone())];
        assert!(deal(&mut w, &stalls[0], &stalls[1], true));
        assert_eq!((w.sim(a[1]).beer, w.sim(b[2]).beer, w.stats.brewing.sold), (0.5, brewing::LOT, brewing::LOT));
        assert!(w.sim(b[0]).store < 30.0 - brewing::LOT, "it is worth more than the grain");
        w.cfg.brewing = false;
        assert_eq!((brewing::sells(&w, &a), brewing::buys(&w, &b)), (None, None));
    }

    #[test]
    fn pack_horses_carry_more_and_go_further() {
        let (mut w, a, b) = world();
        let stalls = |w: &World| (stall(w, 0, HERE, a.clone()), stall(w, 1, HERE + 6, b.clone()));
        let (from, to) = stalls(&w);
        assert!(!from.horses && from.haul() == 1.0);
        w.relations.insert((w.tribes[0].id, w.tribes[1].id), 0.8);
        let on_foot = affinity(&w, &from, &to, None);
        w.sim_mut(a[0]).herd[herds::HORSES] = 1.0;
        let (from, to) = stalls(&w);
        assert!((from.haul() - 1.35).abs() < 1e-6 && !to.horses);
        assert_eq!(on_foot, 0.0, "too far to walk");
        assert_eq!(camp::distance(&w, HERE, HERE + 6), REACH + MOUNTED_REACH);
        assert!(affinity(&w, &from, &to, None) > 0.0);
        assert_eq!(affinity(&w, &to, &from, None), 0.0, "for those who have horses");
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
        assert_eq!(t.food_traded, price(&w, Artifact::Bow));
        assert_eq!(w.sim(b[0]).store, 20.0 - price(&w, Artifact::Bow));
        assert!(b.iter().any(|&id| w.sim(id).goods[Artifact::Bow as usize] == 1));
        assert_eq!(w.sim(a[0]).goods[Artifact::Bow as usize], 1, "they keep one");
        // The seller ate, and what was left went into the store.
        let got = 0.4 - w.sim(a[0]).starvation + w.sim(a[0]).store;
        let due = price(&w, Artifact::Bow) - w.stats.trade.food_lost;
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
            affinity(&w, &stalls[0], &stalls[1], None) > 0.0
        };
        assert!(reaches(4, false) && !reaches(5, false));
        assert!(reaches(6, true) && !reaches(7, true));
    }

    #[test]
    fn carts_and_pots_and_roads_bring_more_through() {
        let (mut w, ..) = world();
        let path = [0, 1, 2, 3, 4];
        let bare = transit_loss(&w, &path, false, false, None);
        assert!((bare - 4.0 * TRANSIT_LOSS).abs() < 1e-6);
        assert!((transit_loss(&w, &path, true, false, None) - 0.5 * bare).abs() < 1e-6);
        assert!((transit_loss(&w, &path, false, true, None) - 0.7 * bare).abs() < 1e-6);
        w.land.road.fill(1.2);
        assert!((transit_loss(&w, &path, false, false, None) - 0.5 * bare).abs() < 1e-6);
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

    /// Metal that is owned, on top of what a world has.
    fn owned_metal(w: &mut World) {
        w.cfg = Config { mining: true, terrain: true, fire: true, depletion: true, own_metal: true, emergent_money: true, free_prices: true, guilds: true, trade: true, ..w.cfg };
        assert!(ores::on(w));
    }

    /// The first of the first tribe has a blade to make for the first of the second, and so much copper.
    fn blade_for_sale(copper: f32) -> (World, Vec<SimId>, Stall, Stall) {
        let (mut w, a, b) = barter();
        owned_metal(&mut w);
        w.sim_mut(a[0]).purse.ore[Deposit::Copper as usize] = copper;
        w.sim_mut(b[0]).store = 60.0;
        let (mut from, mut to) = (stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, b.clone()));
        (from.goods, to.wants) = ([None; Artifact::COUNT], [None; Artifact::COUNT]);
        let k = Artifact::CopperWeapon as usize;
        (from.goods[k], to.wants[k]) = (Some(Source { owner: a[0], made: true }), Some(b[0]));
        (w, a, from, to)
    }

    #[test]
    fn a_thing_sold_on_the_road_is_made_of_its_maker_s_metal_once() {
        let (cu, blade) = (Deposit::Copper as usize, Artifact::CopperWeapon);
        let (mut w, a, from, to) = blade_for_sale(3.0);
        let need = mining::recipe(&w, blade).0[cu];
        assert!(deal(&mut w, &from, &to, true));
        assert!((w.sim(a[0]).purse.ore[cu] - (3.0 - need)).abs() < 1e-5 && (w.stats.ores.used[cu] - need as f64).abs() < 1e-5);
        assert_eq!(w.stats.trade.goods_traded, 1);

        // Nobody dares to set out, and nothing is made.
        let (mut w, a, from, to) = blade_for_sale(3.0);
        w.land.risk.fill(1.0);
        assert!(!deal(&mut w, &from, &to, true));
        assert_eq!(w.stats.trade.halted, 1);
        assert!(w.sim(a[0]).purse.ore[cu] == 3.0 && w.stats.ores.used[cu] == 0.0);

        // The metal has gone since the thing was thought of.
        let (mut w, a, from, to) = blade_for_sale(3.0);
        w.sim_mut(a[0]).purse.ore[cu] = 0.5 * need;
        assert!(!deal(&mut w, &from, &to, true));
        assert!(w.sim(a[0]).purse.ore[cu] == 0.5 * need && w.stats.ores.used[cu] == 0.0 && w.stats.goods_built == 0);
    }

    #[test]
    fn a_house_pays_nothing_for_what_can_no_longer_be_made() {
        let cu = Deposit::Copper as usize;
        let sold = |copper: f32| {
            let (mut w, a, stalls, buyer) = rings();
            owned_metal(&mut w);
            w.sim_mut(a[0]).purse.ore[cu] = copper;
            let blade = Item::Thing(Artifact::CopperWeapon, Source { owner: a[0], made: true }, buyer);
            let v = Venture { from: 0, to: 1, wares: Wares::Goods(vec![blade]), buyer, cost: 100.0, profit: 1.0 };
            let (coin, coffer) = (w.sim(a[0]).coin, w.guilds[0].coffer);
            let due = buy_and_deliver(&mut w, &stalls, 0, &v, (1.0, &mut Marks::default()), &Passage::SAFE, 0.0);
            (due, w.sim(a[0]).coin - coin, w.guilds[0].coffer - coffer, w.stats.ores.used[cu], w.sim(a[0]).purse.ore[cu])
        };
        let (due, paid, home, used, left) = sold(3.0);
        assert!(due > 0.0 && paid > 0.0 && (paid + home - 100.0).abs() < 1e-3 && used > 0.0 && (used + left as f64 - 3.0).abs() < 1e-5);
        assert_eq!(sold(0.1), (0.0, 0.0, 100.0, 0.0, 0.1));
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
        let draw = affinity(&w, &from, &to, None);
        to.market = false;
        assert!(draw > affinity(&w, &from, &to, None));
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
        for (seed, farming_tribes, was) in [(3, 0, 0x135f_996e), (8, 4, 0x9c6e_02ed)] {
            let mut w = World::new(Config { years: 40, farming_tribes, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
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

        let lost = |w: &World, path: &[usize]| transit_loss(w, path, false, false, None);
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

    /// A merchant house of the first tribe with grain to sell to the second, and
    /// bandits by the road between them.
    fn house_and_band() -> (World, Vec<SimId>, usize, Vec<Stall>, Venture) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 12, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.land.owner.fill(NO_OWNER);
        for (t, cell) in [(0, HERE), (1, THERE)] {
            w.tribes[t].cells = vec![cell];
            w.land.owner[cell] = w.tribes[t].id;
            for id in w.tribes[t].members.clone() {
                let tribe = w.tribes[t].id;
                let s = w.sim_mut(id);
                (s.age, s.partner, s.patron, s.camp, s.tribe) = (ages::ADULT + 100, None, None, cell, tribe);
                (s.store, s.grain, s.starvation, s.knows, s.role) = (0.0, 0.0, 0.0, tech::with(&[Tech::Coinage]), None);
            }
            w.tribes[t].chief = None;
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        let lair = crate::outcasts::new_band(&mut w, 1);
        for &id in &b[4..10] {
            crate::intertribal::move_household(&mut w, 1, lair, &[id], b[4]);
            let tribe = w.tribes[lair].id;
            let s = w.sim_mut(id);
            (s.patron, s.tribe, s.camp) = ((id != b[4]).then_some(b[4]), tribe, 2);
        }
        w.tribes[lair].hideout = Some(crate::bandits::Hideout { cell: 2, ..Default::default() });
        for &id in &a[..3] {
            w.sim_mut(id).guild = Some(0);
        }
        w.guilds.push(guilds::Guild {
            kind: guilds::GuildKind::Merchant,
            master: a[0],
            members: a[..3].to_vec(),
            tribe: w.tribes[0].id,
            cell: HERE,
            coffer: 10.0,
            larder: 0.0,
            founded: 0,
            ended: None,
            peak: 3,
            masters: 1,
            deals: 0,
            profit: 0.0,
            strike_until: 0,
            loans: Vec::new(),
            ring: false,
        });
        (w.sim_mut(a[3]).store, w.sim_mut(b[0]).coin) = (80.0, 50.0);
        let far = b.iter().copied().filter(|&id| !b[4..10].contains(&id)).collect();
        let stalls = vec![stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, far)];
        let larder = Larder { keeper: a[3], spare: 40.0, grain: false, herd: false };
        let venture = Venture { from: 0, to: 1, wares: Wares::Grain { larder, food: 6.0 }, buyer: b[0], cost: 6.0, profit: 1.0 };
        (w, a, lair, stalls, venture)
    }

    #[test]
    fn a_caravan_is_its_own_tribes_people_on_the_way_home_too() {
        let (mut w, a, lair, stalls, venture) = house_and_band();
        let until = (w.tribes[0].id, u32::MAX);
        w.tribes[lair].hideout.as_mut().unwrap().safe_tribes.push(until);
        for _ in 0..40 {
            (w.sim_mut(a[3]).store, w.sim_mut(venture.buyer).coin) = (80.0, 50.0);
            for id in w.tribes[0].members.clone() {
                w.sim_mut(id).starvation = 0.0;
            }
            w.trade_contacts.clear();
            w.guilds[0].coffer = 10.0;
            assert!(caravan(&mut w, &stalls, 0, 0, &venture, &Default::default(), 1.0));
        }
        assert_eq!((w.stats.bandits.ambushes, w.stats.bandits.tolls_paid, w.stats.guilds.house_passages), (0, 0, 0));
    }

    #[test]
    fn a_houses_profit_counts_what_it_paid_to_pass() {
        let (mut w, _, _, stalls, venture) = house_and_band();
        assert!(caravan(&mut w, &stalls, 0, 0, &venture, &Default::default(), 1.0));
        assert_eq!(w.stats.guilds.house_passages, 1);
        let (profit, after) = (w.guilds[0].profit, guilds::wealth(&w, 0));
        let dividend = (DIVIDEND * profit).max(0.0);
        assert!((after - (10.0 + profit - dividend)).abs() < 1e-3, "{after} {profit}");
    }

    #[test]
    fn a_house_pays_nothing_for_a_journey_it_will_not_make() {
        let (mut w, _, _, stalls, venture) = house_and_band();
        // Danger that no band there answers for.
        w.land.risk.fill(1.0);
        assert!(!caravan(&mut w, &stalls, 0, 0, &venture, &Default::default(), 1.0));
        assert_eq!((w.stats.guilds.house_passages, w.guilds[0].coffer), (0, 10.0));
        // With only the band's own stretch to fear, it pays and goes.
        w.land.risk.fill(0.0);
        w.land.risk[2] = 1.0;
        assert!(caravan(&mut w, &stalls, 0, 0, &venture, &Default::default(), 1.0));
        assert_eq!(w.stats.guilds.house_passages, 1);
    }

    /// The same with two rings to sell at home and someone abroad who wants to be seen with them.
    fn rings() -> (World, Vec<SimId>, Vec<Stall>, SimId) {
        let (mut w, a, lair, stalls, venture) = house_and_band();
        let until = (w.tribes[0].id, u32::MAX);
        w.tribes[lair].hideout.as_mut().unwrap().safe_tribes.push(until);
        w.cfg.luxuries = true;
        w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.3);
        w.sim_mut(a[3]).store = 0.0;
        w.treasures.chests.entry(a[4]).or_default().stock[Luxury::Jewelry as usize] = 2.0;
        let far = stalls[1].members.clone();
        w.tribes[1].chief = Some(venture.buyer);
        let s = w.sim_mut(venture.buyer);
        s.traits.set(crate::genes::Trait::Ambition, 80.0);
        s.norms = [0.0; crate::culture::COUNT];
        s.norms[crate::culture::HIERARCHY] = 1.0;
        let stalls = vec![stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, far)];
        (w, a, stalls, venture.buyer)
    }

    fn all_coin(w: &World) -> f32 {
        w.sims.iter().map(|s| s.coin).sum::<f32>() + w.guilds[0].coffer
    }

    #[test]
    fn a_house_takes_rings_to_whoever_wants_to_be_seen_with_them() {
        let (mut w, a, stalls, buyer) = rings();
        assert_eq!((stalls[0].luxury[0], stalls[1].wants_luxury[0]), (Some(a[4]), Some(buyer)));
        let v = best_venture(&w, &stalls, 0, 0, &Default::default()).expect("a venture");
        let Wares::Fine { items, far: false } = &v.wares else { panic!("{v:?}") };
        assert!(matches!(items[..], [Item::Fine(_, _, Luxury::Jewelry, 1.0)]), "all that seven coin will buy: {items:?}");
        let before = all_coin(&w);
        assert!(caravan(&mut w, &stalls, 0, 0, &v, &Default::default(), 1.0));
        let t = &w.stats.luxury;
        assert!(t.sold[2][0] == 1.0 && t.caravans == 1 && t.margin > 0.0 && w.guilds[0].profit > 0.0);
        assert!(w.sim(a[4]).coin > 0.0 && w.treasures.chests[&buyer].own[0] == 1.0 && w.treasures.chests[&a[4]].stock[0] == 1.0);
        assert!((all_coin(&w) - before).abs() < 1e-3, "{before} {}", all_coin(&w));
    }

    #[test]
    fn whoever_wants_a_ring_pays_for_it_out_of_their_own_purse() {
        let (mut w, a, stalls, buyer) = rings();
        let neighbour = *stalls[1].members.iter().find(|&&m| m != buyer).expect("a neighbour");
        w.cfg.coin_first = true;
        w.sim_mut(neighbour).coin = 20.0;
        let stalls = [stall(&w, 0, HERE, a.clone()), stall(&w, 1, THERE, stalls[1].members.clone())];
        let before = all_coin(&w);
        assert!(deal(&mut w, &stalls[0], &stalls[1], true));
        assert!(w.stats.luxury.sold[1][0] == 1.0 && w.treasures.chests[&buyer].own[0] == 1.0);
        assert!(w.sim(buyer).coin < 50.0 && w.sim(neighbour).coin == 20.0 && (all_coin(&w) - before).abs() < 1e-3);
    }

    #[test]
    fn private_coin_can_only_round_down_by_the_last_bit() {
        assert_eq!(private_coin(4.0, 3.5), Some(3.5));
        assert_eq!(private_coin(4.0 - 1e-6, 4.0), Some(4.0 - 1e-6));
        if cfg!(debug_assertions) {
            assert!(std::panic::catch_unwind(|| private_coin(3.0, 4.0)).is_err());
        } else {
            assert_eq!(private_coin(3.0, 4.0), None);
        }
    }

    #[test]
    fn a_private_purchase_conserves_coin_even_if_the_trip_is_cancelled() {
        for cancelled in [false, true] {
            let (mut w, a, old_stalls, buyer) = rings();
            (w.cfg.war_scale, w.cfg.emergent_money, w.cfg.free_prices, w.cfg.coin_first) = (true, true, true, true);
            let tribes = [w.tribes[0].id, w.tribes[1].id];
            for tribe in tribes {
                money::tests::pays_in(&mut w, tribe, money::Kind::Coin);
            }
            let people: Vec<_> = w.tribes[..2].iter().flat_map(|t| t.members.iter().copied()).collect();
            for id in people {
                money::tests::expects(&mut w, id, money::Kind::Coin, 1.0);
            }
            assert!(money::on(&w));
            w.land.risk.fill(if cancelled { 1.0 } else { 0.0 });
            let stalls = [stall(&w, 0, HERE, a), stall(&w, 1, THERE, old_stalls[1].members.clone())];
            let before = all_coin(&w);
            let purse = w.sim(buyer).coin;
            assert_eq!(deal(&mut w, &stalls[0], &stalls[1], true), !cancelled);
            assert!((all_coin(&w) - before).abs() < 1e-4);
            if cancelled {
                assert_eq!(w.stats.trade.halted, 1, "they reserved the coin before deciding to stay");
                assert_eq!(w.sim(buyer).coin, purse);
            } else {
                assert!(w.sim(buyer).coin < purse);
                assert_eq!(w.treasures.chests[&buyer].own[Luxury::Jewelry as usize], 1.0);
            }
        }
    }

    #[test]
    fn houses_go_further_for_what_weighs_nothing() {
        let (w, _, stalls, _) = rings();
        let mut away = stalls[1].clone();
        (away.cell, away.market) = (REACH + 2, true);
        let mut from = stalls[0].clone();
        from.writes = false;
        let far = |further: usize| affinity_within(&w, &from, &away, Some(0), further) > 0.0;
        assert!(!far(0) && far(luxury::FURTHER));
    }

    #[test]
    fn ship_carried_bulk_load_is_capped_at_hull_hold() {
        let mut w = ships::tests::world();
        w.cfg.guilds = true;
        let (here, there) = (ships::tests::HERE, ships::tests::THERE);
        ships::tests::moor(&mut w, 0, here, ships::Hull::Sail);
        let a = w.tribes[0].members.clone();
        let b = w.tribes[1].members.clone();
        w.tribes[0].cells = vec![here];
        w.tribes[1].cells = vec![there];
        w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.9);
        let h = w.guilds.len() as u32;
        w.guilds.push(guilds::Guild {
            kind: guilds::GuildKind::Merchant,
            master: a[0],
            members: a.clone(),
            tribe: w.tribes[0].id,
            cell: here,
            coffer: 500.0,
            larder: 0.0,
            founded: 0,
            ended: None,
            peak: a.len() as u16,
            masters: 1,
            deals: 0,
            profit: 0.0,
            strike_until: 0,
            loans: Vec::new(),
            ring: false,
        });
        for &m in &a {
            let s = w.sim_mut(m);
            s.store = 500.0;
            s.guild = Some(h);
        }
        for &m in &b {
            let s = w.sim_mut(m);
            s.coin = 500.0;
            s.store = 0.0;
            s.starvation = 1.0;
        }
        w.prices.insert(here, Prices { grain: 0.5, ..Prices::USUAL });
        w.prices.insert(there, Prices { grain: 2.0, ..Prices::USUAL });
        let mut s0 = stall(&w, 0, here, a.clone());
        s0.larder = Some(Larder { keeper: a[0], spare: 200.0, grain: false, herd: false });
        // Wheel + horses push uncapped Sail capacity well past 30.0.
        s0.wheel = true;
        s0.horses = true;
        assert!((s0.haul() - CARTED * PACK_HORSES).abs() < 1e-4, "wheel + horses haul: {}", s0.haul());
        let mut s1 = stall(&w, 1, there, b);
        s1.hunger = 5.0;
        let stalls = [s0, s1];
        let v = best_venture(&w, &stalls, h, 0, &Default::default()).expect("grain venture by sail");
        match v.wares {
            Wares::Grain { food, .. } => {
                let hold = ships::Hull::Sail.hold();
                assert!((food - hold).abs() < 1e-3, "sail hold cap should bind at {hold}, got {food}");
            }
            _ => panic!("expected grain venture"),
        }
    }
}
