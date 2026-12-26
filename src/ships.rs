//! Ships: from boats that hop from beach to beach to hulls that cross the open sea.
//!
//! Anybody by the water works out **boats** sooner or later. They cross a strait of two
//! parcels, and carry what the people in them could have carried. With a cloth to catch
//! the wind (see `cloth`) and a people that has come as far as copper it takes **sails**:
//! further out, faster, and with several times the load. And with bronze to work planks,
//! shipwrights build real **ships**: broad merchantmen for grain, ore and wine, which
//! merchant houses pay for, and galleys full of rowers, which chiefs do.
//!
//! Unlike boats, which are a matter of knowing how, these are things. They lie where people
//! camp by the sea, take timber, cloth and months of work, rot, and now and then go down
//! with whoever is in them. What they give is a shorter way with room for more: a camp with one
//! trades with every coast it can reach as if it were next door, settles beaches that
//! others can't, and with a galley raids them.
//!
//! What galleys do to the ships of others is in `piracy`.
//!
//! Draws from `World::ships_rng`, and nothing else.

use crate::banking::{self, Holder};
use crate::camp;
use crate::cloth;
use crate::guilds::GuildKind;
use crate::land::{Land, NO_OWNER, Outfit};
use crate::mining;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::genes::Trait;
use crate::sim::{DeathCause, SimId};
use crate::skills;
use crate::tech::{self, Tech};
use crate::world::{ChronicleKind, Config, World, people};
use rand::Rng;

/// Kinds of hull, from the least to the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hull {
    Sail,
    Merchantman,
    Galley,
}

pub const HULLS: usize = 3;

/// What a hull takes and what it can do.
struct Design {
    /// Months of work, bolts for the sail, and timber in parcels of woods.
    work: f32,
    bolts: f32,
    timber: f32,
    /// Most parcels of sea it crosses from coast to coast.
    range: u8,
    /// How much more goes in it than its people could carry, the most bulky cargo (in months of
    /// food-equivalent weight) its hold takes, and how many kinds of things a house takes along
    /// next to a journey on foot.
    load: f32,
    hold: f32,
    wares: usize,
    /// Years it lasts, and how it stands up to a storm next to a boat with a sail.
    years: f32,
    risk: f32,
}

const DESIGNS: [Design; HULLS] = [
    Design { work: 1.5, bolts: 1.0, timber: 0.1, range: 5, load: 3.0, hold: 30.0, wares: 1, years: 12.0, risk: 1.0 },
    Design { work: 8.0, bolts: 3.0, timber: 0.4, range: FURTHEST, load: 8.0, hold: 100.0, wares: 2, years: 25.0, risk: 0.5 },
    Design { work: 10.0, bolts: 2.0, timber: 0.5, range: FURTHEST, load: 1.0, hold: 22.0, wares: 1, years: 20.0, risk: 0.7 },
];

/// Parcels of sea that the best of them cross.
const FURTHEST: u8 = 12;
/// What a parcel of sea is to a ship, next to a step on foot.
pub(crate) const BEFORE_THE_WIND: f32 = 0.5;
/// Share of a load that is lost to each parcel of sea, next to a step on land.
pub(crate) const DRY_HOLD: f32 = 0.3;

/// Sailors in a camp before anyone lays a keel, monthly chance that they do, and the share of
/// their free time they give it.
const CREW: usize = 2;
const LAID: f64 = 0.15;
const SHARE: f32 = 0.4;
/// Sailors to each boat with a sail, and the most in one place.
const TO_A_SAIL: usize = 6;
const MOST_SAILS: usize = 3;
/// Coin in a house's coffer that pays for a merchantman, and what it costs them.
const HOUSE_HAS: f32 = 10.0;
const HOUSE_PAYS: f32 = 5.0;
/// People to each galley, and to a merchantman that belongs to no house.
const TO_A_GALLEY: usize = 60;
const TO_A_MERCHANTMAN: usize = 80;
/// Ambition of a chief who wants galleys without having an enemy, and how bad things
/// have to be with one.
const PROUD: f32 = 60.0;
const ENEMY: f32 = -0.2;
/// How much sooner a ship rots that nobody looks after.
const LEFT: f32 = 5.0;

/// Chance of a wreck for each parcel of sea, how much worse in winter, what is
/// salvaged, and how likely each on board is to drown.
const STORM: f32 = 0.0012;
const WINTER: f32 = 2.5;
const SALVAGED: f32 = 0.3;
const DROWNS: f64 = 0.35;

/// What people think of a beach over the sea, next to one they can walk to, like in `land`.
const OVERSEAS: f32 = 0.8;

impl Hull {
    pub const ALL: [Hull; HULLS] = [Hull::Sail, Hull::Merchantman, Hull::Galley];

    fn design(self) -> &'static Design {
        &DESIGNS[self as usize]
    }

    pub fn name(self) -> &'static str {
        ["sailing boat", "merchantman", "galley"][self as usize]
    }

    pub(crate) fn range(self) -> u8 {
        self.design().range
    }

    pub(crate) fn load(self) -> f32 {
        self.design().load
    }

    pub(crate) fn hold(self) -> f32 {
        self.design().hold
    }

    pub(crate) fn wares(self) -> usize {
        self.design().wares
    }

    fn craft(self) -> Tech {
        if self == Hull::Sail { Tech::Sailing } else { Tech::Shipbuilding }
    }
}

/// A ship, or what there is of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    pub hull: Hull,
    /// Whose it is, by tribe id, and the merchant house that paid for it, by its place in
    /// `World::guilds`.
    pub tribe: u32,
    pub house: Option<u32>,
    /// The parcel of coast it lies at.
    pub home: usize,
    /// Months of work done on it. It floats once that is all.
    pub built: f32,
}

impl Ship {
    pub fn floats(&self) -> bool {
        self.built >= self.hull.design().work
    }
}

/// What came of them, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Built, by hull.
    pub built: [u32; HULLS],
    /// Voyages with goods, by hull, and what they carried, as food.
    pub voyages: [u32; HULLS],
    pub carried: f64,
    pub wrecks: u32,
    pub drowned: u32,
    /// Raids that only a galley made possible, and parcels settled that only a sail did.
    pub raids: u32,
    pub settled: u32,
}

pub(crate) fn on(world: &World) -> bool {
    able(&world.cfg)
}

/// There has to be a sea, and cloth for the sails.
pub(crate) fn able(cfg: &Config) -> bool {
    cfg.ships && cfg.terrain && cfg.camps && cloth::able(cfg)
}

// ---- The sea ----

/// The coasts that each parcel of coast looks out on over the open sea, nearest by, in order
/// of parcel, and how many parcels of sea lie between. Never changes.
pub(crate) fn lanes(land: &Land) -> Vec<Vec<(usize, u8)>> {
    let from = |start: usize| {
        let mut found: Vec<(usize, u8)> = Vec::new();
        if !land.is_coastal(start) {
            return found;
        }
        let mut seen = vec![false; land.len()];
        seen[start] = true;
        let mut reached = vec![start];
        for sea in 0..=FURTHEST {
            let mut next = Vec::new();
            for &c in &reached {
                for n in land.neighbours(c) {
                    // Next door on foot may be as near over the sea.
                    if seen[n] || sea == 0 && !land.is_sea(n) {
                        continue;
                    }
                    seen[n] = true;
                    if land.is_sea(n) {
                        next.push(n);
                    } else {
                        found.push((n, sea));
                    }
                }
            }
            reached = next;
        }
        found.sort_unstable();
        found
    };
    (0..land.len()).map(from).collect()
}

/// Parcels of sea on the way from one coast to another, if there is a way.
pub(crate) fn sea_between(world: &World, from: usize, to: usize) -> Option<u8> {
    let lanes = world.lanes.get(from)?;
    lanes.binary_search_by_key(&to, |l| l.0).ok().map(|i| lanes[i].1)
}

/// The best ship that people of the tribe at `t` have for a journey between two camps, and how much
/// sea lies on the way: one that lies at either end, and is their own house's if it is
/// a house's.
pub(crate) fn at_hand(world: &World, t: usize, from: usize, to: usize, house: Option<u32>) -> Option<(usize, Hull, u8)> {
    if world.ships.is_empty() || from == to {
        return None;
    }
    let sea = sea_between(world, from, to)?;
    let tribe = world.tribes[t].id;
    let does = |s: &Ship| s.tribe == tribe && s.hull != Hull::Galley && (s.home == from || s.home == to) && s.floats() && sea <= s.hull.range() && (s.house.is_none() || s.house == house);
    let ships = world.ships.iter().enumerate().filter(|(_, s)| does(s));
    ships.max_by_key(|&(i, s)| (s.hull, std::cmp::Reverse(i))).map(|(i, s)| (i, s.hull, sea))
}

/// A voyage is made. Returns what is left of the load if the ship went down, after whoever drowned.
pub(crate) fn voyage(world: &mut World, ship: usize, path: &[usize], party: &[SimId], load: f32) -> Option<f32> {
    let Ship { hull, tribe, home, .. } = world.ships[ship];
    world.stats.ships.voyages[hull as usize] += 1;
    world.stats.ships.carried += load as f64;
    let sea = path.iter().filter(|&&c| world.land.is_sea(c)).count();
    let winter = if world.land.season(home, world.month) < 1.0 { WINTER } else { 1.0 };
    // Less where it puts out from a harbour or comes into one (see `naval`).
    let each = STORM * winter * hull.design().risk;
    let shelter = crate::naval::shelter(world, home, path.last().copied());
    crate::naval::weathered(world, each, shelter, sea);
    let risk = 1.0 - (1.0 - each * shelter).powi(sea as i32);
    if !world.ships_rng.gen_bool(risk.clamp(0.0, 1.0) as f64) {
        crate::roles::landed(world, party, true);
        return None;
    }
    world.ships.remove(ship);
    world.stats.ships.wrecks += 1;
    let mut drowned = Vec::new();
    for &id in party {
        if world.sim(id).alive && world.ships_rng.gen_bool(DROWNS) {
            drowned.push(world.sim(id).name.clone());
            world.kill(id, DeathCause::Drowned);
        }
    }
    world.stats.ships.drowned += drowned.len() as u32;
    crate::roles::landed(world, party, false);
    if hull != Hull::Sail || drowned.len() >= 2 {
        let lost = match drowned.len() {
            0 => "with nobody lost".to_string(),
            1 => format!("and {} drowned", drowned[0]),
            n => format!("and {} drowned with {} more", drowned[0], n - 1),
        };
        world.chronicle(ChronicleKind::Tribe, 1, tribe, format!("A {} of the {} went down in a storm, {lost}", hull.name(), people(tribe)));
    }
    Some(SALVAGED)
}

// ---- Building ----

/// How much sooner than by the usual chance someone would work a technique out: only by
/// the sea, and with something to do it with.
pub(crate) fn use_for(world: &World, id: SimId, t: Tech) -> f64 {
    let s = world.sim(id);
    if s.camp >= world.land.len() || !world.land.is_coastal(s.camp) {
        return 0.0;
    }
    match t {
        Tech::Sailing => 6.0,
        // Those who have been out in one know what is wrong with it. Planks take the
        // tools of a smith.
        Tech::Shipbuilding if world.ships.iter().any(|x| x.tribe == world.tribe.id && x.floats()) && has_smith(world) => 6.0,
        _ => 0.0,
    }
}

/// Whether anyone in the active tribe works bronze, where that is something to know.
fn has_smith(world: &World) -> bool {
    !world.cfg.war_prep || tech::tribe_masters(world, Tech::BronzeWeapon)
}

/// A month of the world's ships: they rot, change hands, and new keels are laid. All
/// tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let camps = camp::all_camps(world);
    let camps: Vec<(usize, usize, Vec<SimId>)> = camps.into_iter().filter(|c| c.1 < world.land.len() && world.land.is_coastal(c.1)).collect();
    upkeep(world, &camps);
    for (t, cell, members) in &camps {
        if world.tribes[*t].outcast.is_none() {
            lay_keel(world, *t, *cell, members);
        }
    }
}

fn upkeep(world: &mut World, camps: &[(usize, usize, Vec<SimId>)]) {
    let mut ships = std::mem::take(&mut world.ships);
    ships.retain_mut(|s| {
        if s.house.is_some_and(|h| world.guilds[h as usize].ended.is_some()) {
            s.house = None;
        }
        let at = |tribe: u32| camps.iter().any(|c| c.1 == s.home && world.tribes[c.0].id == tribe);
        let mut left = !at(s.tribe);
        if left {
            // Whoever is still there of their people takes it along to where they camp now.
            let theirs = camps.iter().filter(|c| world.tribes[c.0].id == s.tribe);
            let near = theirs.filter_map(|c| Some((sea_between(world, s.home, c.1)?, c.1))).min();
            if let Some((_, cell)) = near.filter(|n| s.floats() && n.0 <= s.hull.range()) {
                (s.home, left) = (cell, false);
            } else if let Some(c) = camps.iter().find(|c| c.1 == s.home) {
                // Others find it on the beach.
                (s.tribe, s.house, left) = (world.tribes[c.0].id, None, false);
            }
        }
        let rots = if left { LEFT } else { 1.0 } / (12.0 * s.hull.design().years);
        !world.ships_rng.gen_bool(rots as f64)
    });
    world.ships = ships;
}

/// Whether the chief of a people wants a galley: for what they are after, or against whom.
fn wants_galley(world: &World, t: usize) -> bool {
    let tribe = &world.tribes[t];
    let Some(chief) = tribe.chief.filter(|_| world.cfg.war_prep) else { return false };
    world.sim(chief).t(Trait::Ambition) >= PROUD || world.tribes.iter().any(|o| o.id != tribe.id && o.outcast.is_none() && world.relation(tribe.id, o.id) <= ENEMY)
}

/// People who camp by the sea may start on a ship, if they have what it takes: one at a time.
fn lay_keel(world: &mut World, t: usize, cell: usize, members: &[SimId]) {
    let tribe = world.tribes[t].id;
    let adults = || members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult());
    let sailors = adults().filter(|s| !s.is_bound(world.month) && tech::knows(s.knows, Tech::Sailing)).count();
    if sailors < CREW || world.ships.iter().any(|s| s.tribe == tribe && s.home == cell && !s.floats()) {
        return;
    }
    let ours = |hull: Hull| world.ships.iter().filter(move |s| s.tribe == tribe && s.hull == hull);
    let wrights = adults().any(|s| tech::knows(s.knows, Tech::Shipbuilding));
    let size = world.tribes[t].members.len();
    let house = world.guilds.iter().position(|g| {
        g.kind == GuildKind::Merchant && g.ended.is_none() && (g.tribe, g.cell) == (tribe, cell) && g.coffer >= HOUSE_HAS
    });
    let house = house.map(|h| h as u32).filter(|&h| !world.ships.iter().any(|s| s.house == Some(h)));
    let seat = world.tribes[t].chief.is_some_and(|c| world.sim(c).camp == cell);
    let sails = ours(Hull::Sail).filter(|s| s.home == cell).count();
    // Everyone has to live before the chief goes to war.
    let (hull, house) = if sails == 0 {
        (Hull::Sail, None)
    } else if wrights && house.is_some() {
        (Hull::Merchantman, house)
    } else if wrights && ours(Hull::Merchantman).filter(|s| s.house.is_none()).count() < size / TO_A_MERCHANTMAN {
        (Hull::Merchantman, None)
    } else if wrights && seat && wants_galley(world, t) && ours(Hull::Galley).count() < (size / TO_A_GALLEY).max(1) {
        (Hull::Galley, None)
    } else if sails < (sailors / TO_A_SAIL).clamp(1, MOST_SAILS) {
        (Hull::Sail, None)
    } else {
        return;
    };
    let design = hull.design();
    let cloth: f32 = members.iter().map(|&id| world.sim(id).cloth[0]).sum();
    if cloth < design.bolts || !world.ships_rng.gen_bool(LAID) || !mining::fell(world, t, cell, design.timber) {
        return;
    }
    let mut left = design.bolts;
    for &id in members {
        let bolts = &mut world.sim_mut(id).cloth[0];
        let taken = bolts.min(left);
        (*bolts, left) = (*bolts - taken, left - taken);
    }
    if let Some(h) = house {
        // The house pays those who build it.
        let mut marks = banking::take(world, Holder::House(h as usize), HOUSE_PAYS, None);
        world.guilds[h as usize].coffer -= HOUSE_PAYS;
        let mut left = HOUSE_PAYS;
        let hands: Vec<SimId> = members.iter().copied().filter(|&id| builds(world, id, hull)).collect();
        for &id in &hands {
            banking::put(world, Holder::Person(id), marks.share((HOUSE_PAYS / hands.len() as f32) / left));
            left -= HOUSE_PAYS / hands.len() as f32;
            world.sim_mut(id).coin += HOUSE_PAYS / hands.len() as f32;
        }
    }
    world.ships.push(Ship { hull, tribe, house, home: cell, built: 0.0 });
}

/// Whether someone has a hand in building such a ship: whoever sails, once there is anyone
/// who knows how.
fn builds(world: &World, id: SimId, hull: Hull) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && (tech::knows(s.knows, Tech::Sailing) || tech::knows(s.knows, hull.craft()))
}

/// Someone of the active tribe gives part of their free time to the ship that is on the
/// stocks where they camp. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if world.ships.is_empty() || free <= 0.0 {
        return 0.0;
    }
    let (s, tribe) = (world.sim(id), world.tribe.id);
    let Some(k) = world.ships.iter().position(|x| x.home == s.camp && x.tribe == tribe && !x.floats()) else { return 0.0 };
    let ship = world.ships[k];
    if !builds(world, id, ship.hull) || s.starvation > TRAIN_RESERVE {
        return 0.0;
    }
    let pace = skills::effect(s, skills::CRAFTING);
    let to_do = (ship.hull.design().work - ship.built) / pace;
    let time = (SHARE * free).min(to_do).min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD);
    if time <= 0.0 {
        return 0.0;
    }
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    let work = ship.hull.design().work;
    // No plank short for a rounding error.
    let built = ship.built + time * pace;
    world.ships[k].built = if built >= work - 1e-4 { work } else { built };
    if world.ships[k].floats() {
        launch(world, ship.hull, tribe);
    }
    time
}

fn launch(world: &mut World, hull: Hull, tribe: u32) {
    let built = &mut world.stats.ships.built[hull as usize];
    *built += 1;
    if *built > 1 {
        return;
    }
    let of = people(tribe);
    let text = match hull {
        Hull::Sail => format!("The {of} set a sail on a boat, the first anywhere to go before the wind"),
        Hull::Merchantman => format!("The {of} launched a merchantman, the first ship built of planks to carry goods over the open sea"),
        Hull::Galley => format!("The {of} launched the first war galley"),
    };
    world.chronicle(ChronicleKind::Discovery, 2, tribe, text);
}

// ---- Settling and raiding ----

/// Coasts nobody holds that people of the tribe at `t` can sail to are open to them too. Puts the best
/// of them first in `frontier` if there is nothing better.
pub(crate) fn landings(world: &World, t: usize, outfit: Outfit, frontier: &mut Vec<usize>) {
    if world.ships.is_empty() {
        return;
    }
    let land = &world.land;
    let ours = world.ships.iter().filter(|s| s.tribe == world.tribes[t].id && s.hull != Hull::Galley && s.floats());
    let coasts = ours.flat_map(|s| world.lanes[s.home].iter().filter(|l| l.1 <= s.hull.range()).map(|l| l.0));
    let best = coasts.filter(|&c| land.owner[c] == NO_OWNER && !frontier.contains(&c)).map(|c| (OVERSEAS * land.appeal(c, outfit), c));
    let Some((appeal, cell)) = best.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))) else { return };
    if frontier.first().is_none_or(|&f| appeal > land.appeal(f, outfit)) {
        frontier.insert(0, cell);
    }
}

/// Whether a parcel is one that people of the tribe at `t` have a sail or a ship to thank for: beyond
/// where anyone walks or paddles.
pub(crate) fn note_landing(world: &mut World, t: usize, cell: usize) {
    if on(world) {
        let near = |&c: &usize| world.land.neighbours(c).contains(&cell) || world.land.sea_links[c].iter().any(|l| l.0 == cell);
        world.stats.ships.settled += !world.tribes[t].cells.iter().any(near) as u32;
    }
}

/// How many floating galleys of tribe `a` can reach `target` (on a coast within range, or a step inland).
pub(crate) fn galleys_for(world: &World, a: usize, target: usize) -> usize {
    let tribe = world.tribes[a].id;
    let land = &world.land;
    let reaches = |home: usize| {
        let ok = |c: usize| sea_between(world, home, c).is_some_and(|d| d <= Hull::Galley.range());
        ok(target) || land.neighbours(target).into_iter().any(ok)
    };
    world.ships.iter().filter(|s| s.hull == Hull::Galley && s.tribe == tribe && s.floats() && reaches(s.home)).count()
}

/// Whether people of tribe `a` can only get at a camp in a galley of theirs, and can: it is on a
/// coast they reach, or a step inland.
pub(crate) fn by_galley(world: &World, a: usize, camp: usize) -> bool {
    galleys_for(world, a, camp) > 0
}

/// Those who came from beyond the sea have a ship they came in, and keep it.
pub(crate) fn beach(world: &mut World, tribe: u32, home: usize, hull: Hull) {
    world.ships.push(Ship { hull, tribe, house: None, home, built: hull.design().work });
}

/// How many float, by hull.
pub fn of_all(world: &World) -> [u32; HULLS] {
    of(world, None)
}

/// The same for one tribe, by id, if one is given.
pub fn of(world: &World, tribe: Option<u32>) -> [u32; HULLS] {
    let mut n = [0; HULLS];
    for s in world.ships.iter().filter(|s| s.floats() && tribe.is_none_or(|t| t == s.tribe)) {
        n[s.hull as usize] += 1;
    }
    n
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::land::Terrain;
    use crate::terrain::tests::lay;
    use crate::trade;

    pub(crate) const HERE: usize = 17;
    pub(crate) const THERE: usize = 21;

    /// Two tribes of a dozen grown-ups on either side of three parcels of sea, too much for a boat.
    /// The first knows how to sail one.
    pub(crate) fn world() -> World {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 12, advanced_tech: true, camps: true, trade: true, cloth: true, ships: true, war_prep: true, ..Config::bare() };
        let mut w = World::new(cfg, 42);
        lay(&mut w, (0..64).map(|c| if (2..=4).contains(&(c % 8)) { Terrain::Sea } else { Terrain::Plains }).collect());
        w.lanes = lanes(&w.land);
        for (t, cell) in [(0, HERE), (1, THERE)] {
            w.tribes[t].cells = vec![cell];
            w.tribes[t].chief = None;
            w.land.owner[cell] = w.tribes[t].id;
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.age, s.camp, s.knows, s.starvation, s.store) = (400, cell, 0, -1.0, 0.0);
                if t == 0 {
                    s.knows = tech::with(&[Tech::Boats, Tech::Weaving, Tech::Sailing]);
                }
            }
        }
        w
    }

    fn ship(w: &mut World, hull: Hull) {
        moor(w, 0, HERE, hull);
    }

    /// Tribe `t` has such a ship at a parcel, ready to sail.
    pub(crate) fn moor(w: &mut World, t: usize, home: usize, hull: Hull) {
        let ship = Ship { hull, tribe: w.tribes[t].id, house: None, home, built: hull.design().work };
        w.ships.push(ship);
    }

    #[test]
    fn lanes_run_both_ways_and_over_no_more_sea_than_there_is() {
        let w = world();
        assert_eq!((sea_between(&w, HERE, THERE), sea_between(&w, THERE, HERE)), (Some(3), Some(3)));
        assert_eq!(sea_between(&w, HERE, THERE + 1), None, "not on the coast");
        for (c, out) in w.lanes.iter().enumerate() {
            assert!(out.is_empty() || w.land.is_coastal(c));
            assert!(out.iter().all(|&(n, sea)| sea_between(&w, n, c) == Some(sea) && (1..=FURTHEST).contains(&sea)));
        }
    }

    #[test]
    fn it_takes_sailors_cloth_and_time_to_build_one() {
        let mut w = world();
        for _ in 0..60 {
            month(&mut w);
        }
        assert!(w.ships.is_empty(), "nothing to make a sail of");
        let m = w.tribes[0].members.clone();
        w.sim_mut(m[0]).cloth[0] = 1.5;
        while w.ships.is_empty() {
            month(&mut w);
        }
        assert!(w.ships.len() == 1 && w.ships[0].hull == Hull::Sail && !w.ships[0].floats());
        assert_eq!((w.sim(m[0]).cloth[0], of_all(&w)), (0.5, [0; HULLS]));
        w.activate(0);
        assert_eq!([Tech::Sailing, Tech::Shipbuilding].map(|t| use_for(&w, m[0], t)), [6.0, 0.0], "with nothing afloat yet");
        w.ships[0].built = DESIGNS[0].work;
        assert_eq!(use_for(&w, m[0], Tech::Shipbuilding), 0.0, "nor anyone to forge an adze");
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::BronzeWeapon]);
        assert_eq!(use_for(&w, m[0], Tech::Shipbuilding), 6.0);
        w.ships[0].built = 0.0;
        w.activate(0);
        assert!(at_hand(&w, 0, HERE, THERE, None).is_none());
        w.activate(0);
        while !w.ships[0].floats() {
            for &id in &m {
                w.sim_mut(id).starvation = -1.0;
                build(&mut w, id, 0.5);
            }
        }
        w.activate(0);
        assert_eq!((w.stats.ships.built, of(&w, Some(w.tribes[0].id))), ([1, 0, 0], [1, 0, 0]));
        assert!(matches!(at_hand(&w, 0, HERE, THERE, None), Some((0, Hull::Sail, 3))));
        assert!(at_hand(&w, 0, THERE, HERE, None).is_some() && at_hand(&w, 1, THERE, HERE, None).is_none());
        // Nobody camps there any more, and those who come find it on the beach.
        let heir = w.tribes[1].id;
        for id in m {
            w.sim_mut(id).camp = HERE - 1;
        }
        for id in w.tribes[1].members.clone() {
            w.sim_mut(id).camp = HERE;
        }
        month(&mut w);
        assert!(w.ships.iter().all(|s| s.tribe == heir));
    }

    #[test]
    fn goods_cross_the_open_sea_only_under_sail() {
        let crossed = |hull: Option<Hull>| {
            let mut w = world();
            if let Some(h) = hull {
                ship(&mut w, h);
            }
            let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
            let (a_id, b_id) = (w.tribes[0].id, w.tribes[1].id);
            w.sim_mut(b[0]).store = 40.0;
            w.shift_relation(a_id, b_id, 0.9);
            for _ in 0..40 {
                w.sim_mut(a[0]).cloth = [1.0, 0.0];
                w.trade_contacts.clear();
                trade::month(&mut w);
            }
            (w.stats.cloth.traded[0] > 0, w.stats.ships.voyages)
        };
        assert_eq!(crossed(None), (false, [0; HULLS]));
        assert_eq!(crossed(Some(Hull::Galley)), (false, [0; HULLS]), "there is no room in one");
        let (sold, voyages) = crossed(Some(Hull::Sail));
        assert!(sold && voyages[0] > 0);
    }

    #[test]
    fn a_storm_takes_the_ship_most_of_the_load_and_some_of_the_crew() {
        let mut w = world();
        let party = w.tribes[0].members.clone();
        let path = [HERE, 18, 19, 20, THERE];
        while w.stats.ships.wrecks < 3 {
            if w.ships.is_empty() {
                ship(&mut w, Hull::Merchantman);
            }
            let left = voyage(&mut w, 0, &path, &party, 10.0);
            assert_eq!(left, w.ships.is_empty().then_some(SALVAGED));
        }
        let t = &w.stats.ships;
        assert!(t.voyages[1] > 100 && t.drowned > 0 && t.carried > 1000.0, "{t:?}");
        assert_eq!(t.drowned, w.stats.deaths[DeathCause::Drowned as usize]);
    }

    #[test]
    fn a_galley_brings_far_coasts_within_reach_of_raiders_and_a_sail_of_settlers() {
        let mut w = world();
        assert!(!by_galley(&w, 0, THERE));
        ship(&mut w, Hull::Galley);
        assert!(by_galley(&w, 0, THERE) && by_galley(&w, 0, THERE + 1), "a step inland");
        assert!(!by_galley(&w, 0, THERE + 2) && !by_galley(&w, 1, HERE));
        let outfit = tech::outfit(&w, &w.tribes[0]);
        let mut open = Vec::new();
        landings(&w, 0, outfit, &mut open);
        assert!(open.is_empty(), "nobody moves house in one");
        ship(&mut w, Hull::Sail);
        landings(&w, 0, outfit, &mut open);
        assert!(open.len() == 1 && w.land.owner[open[0]] == NO_OWNER && sea_between(&w, HERE, open[0]).is_some());
        note_landing(&mut w, 0, THERE - 8);
        note_landing(&mut w, 0, HERE + 8);
        assert_eq!(w.stats.ships.settled, 1);
    }

    #[test]
    fn a_whole_world_takes_to_the_sea() {
        let cfg = Config { founding_tribes: 4, farming_tribes: 4, cloth: true, ships: true, ..Config::default().plain() };
        // Now and then nobody on a coast has anybody to sail to.
        let sails = |seed: u64| {
            let mut w = World::new(cfg.clone(), seed);
            // It takes some centuries for anyone to work it out by themselves.
            for s in &mut w.sims {
                s.knows |= tech::with(&[Tech::Boats, Tech::Clothing, Tech::Cordage, Tech::Weaving, Tech::Sailing]);
            }
            while w.month < 12 * 60 && !w.is_extinct() && w.stats.ships.voyages[0] == 0 {
                w.step();
            }
            assert!(w.stats.ships.built[0] > 0, "{seed}: {:?} by year {}", w.stats.ships, w.month / 12);
            w.stats.ships.voyages[0] > 0
        };
        assert!((4..7).filter(|&s| sails(s)).count() >= 2);
    }
}
