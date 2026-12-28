//! Herding: households keep goats and sheep, or cattle, for milk and meat.
//!
//! The first animals are caught wild and tamed; after that most herds start
//! from a few head given by someone who has them. A herd belongs to its
//! household and goes where it camps, grazing the land around. What it eats,
//! wild herds and gatherers don't get, so herding pays most where the land is
//! poor in food people can eat. Animals breed as long as there is pasture to
//! spare and starve when there isn't, as in a drought.
//!
//! Nobody is told to herd: a household weighs the milk and meat a month of
//! herding brings against what that month brings in foraging. It lives off the
//! milk and the yearly increase and, when hungry, the herd itself. Animals also
//! dung its fields, and sheep give wool to weave.
//!
//! Grass wears down where herds stay and takes a year or so to come back, and
//! poor ground dries out in the lean season while rich ground stays green.
//! Animals walk, so a camp can take any number along to better pasture. So can thieves and raiders, who drive them off.
//!
//! Horses come last, on `World::horses_rng`: they breed slowly and eat a lot, and
//! nobody keeps them who doesn't know how to ride. Those who do keep a few for
//! what they can do with them: fight from their backs or from a chariot (see
//! `mounts`), raid further afield, and carry more to market (see `trade`).

use crate::arms;
use crate::nomads;
use crate::better_farming;
use crate::bondage;
use crate::maths::Maths;
use crate::skills;
use crate::camp;
use crate::diet;
use crate::farm;
use crate::food;
use crate::genes::digests_milk;
use crate::land::{Land, Terrain};
use crate::marriage;
use crate::nobility;
use crate::patronage;
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::tech::{self, Artifact, Tech};
use crate::warbands;
use crate::wild;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

pub const SPECIES: usize = 3;
/// Kinds there are where nobody tames horses.
const WITHOUT_HORSES: usize = 2;
/// The kind that can draw a plow.
pub const CATTLE: usize = 1;
/// The kind to ride (see `mounts`).
pub const HORSES: usize = 2;
pub const NAMES: [&str; SPECIES] = ["goats and sheep", "cattle", "horses"];
/// Head of each kind a household keeps. Fractions stand for young animals.
pub type Herd = [f32; SPECIES];

/// What sets one kind of animal apart from another.
struct Kind {
    /// Food in one animal: months an adult could live on it.
    meat: f32,
    /// Food in the milk a herd gives each month, per animal in it, with all the
    /// pasture it could want: about half are females, and their young come first.
    milk: f32,
    /// Monthly growth of a herd with all the pasture it could want.
    growth: f32,
    /// Pasture one animal takes, next to a goat.
    feed: f32,
    /// How much good soil matters to its pasture: yield goes by fertility to this power.
    soil: f32,
    /// Share of an adult's month one animal takes to look after and milk.
    labour: f32,
    /// Share of each wild source lost where its herds graze all there is.
    crowds: [f32; wild::SOURCES],
    /// Wool in garments from an animal each month: early sheep had little, and goats less.
    wool: f32,
    /// Food an animal can carry when camp moves, on average over the herd.
    pack: f32,
    /// Animals caught to start a herd, or given to someone starting one.
    start: f32,
}

const KINDS: [Kind; SPECIES] = [
    Kind { meat: 0.5, milk: 0.016, growth: 0.03, feed: 1.0, soil: 0.3, labour: 0.007, crowds: [0.4, 0.1, 0.3], wool: 0.004, pack: 0.1, start: 8.0 },
    Kind { meat: 4.0, milk: 0.06, growth: 0.018, feed: 6.0, soil: 1.0, labour: 0.028, crowds: [0.8, 0.1, 0.1], wool: 0.0, pack: 1.0, start: 3.0 },
    Kind { meat: 3.5, milk: 0.03, growth: 0.016, feed: 7.0, soil: 0.7, labour: 0.032, crowds: [0.7, 0.1, 0.1], wool: 0.0, pack: 2.5, start: 2.0 },
];

/// Pasture, in goats, that must pass through animals penned on a plot at night to dung it well.
const DUNG: f32 = 20.0;
/// Share of stored wool lost each month to moths and rot.
const MOTHS: f32 = 0.02;

/// Food fresh milk has over the same milk made into cheese or yoghurt, which
/// loses its sugar. Milk is counted as cheese, which everyone can live on.
const FRESH: f32 = 0.4;
/// Age up to which every child digests milk; `Kind::milk` allows for that.
const WEANED: u32 = ages::BIRTH + 60;

/// Goats an average parcel's pasture could feed, per person its wild food feeds.
const PASTURE: f32 = 90.0;
/// Steps from camp that herds are taken to graze.
const GRAZE_REACH: usize = 1;
/// Steps further that herds are driven in a lean month (see `transhumance`).
const TRANSHUMANCE: usize = 1;
/// Monthly regrowth of worn grass, as a share of what is missing, and the share
/// of it worn off by herds that eat all there is.
const REGROWTH: f32 = 0.1;
const WEAR: f32 = 0.1;
/// Share of a herd lost each month for every herd's worth of pasture it is short of.
const STARVE: f32 = 0.1;
/// Share of an untended herd that strays or is killed by wolves each month.
const STRAY: f32 = 0.05;
/// How well a herd is looked after by people who inherited it without knowing how.
const UNSKILLED: f32 = 0.8;
/// Most of a month anyone spends herding, and herding and farming together.
const MAX_HERD_TIME: f32 = 0.5;
const MAX_AWAY: f32 = 0.9;
/// Herding must beat foraging by this much per hour of work to be worth starting.
const WORTHWHILE: f32 = 1.1;
/// Months over which a household eats up what it has beyond the herd it wants.
const CULL: f32 = 12.0;
/// Share of the pasture around a camp already eaten, above which a household there
/// starts no new herd of that kind (see `crowded_herds`).
const CROWDED: f32 = 0.7;
/// Food debt from which a household eats its breeding stock.
const EAT_STOCK: f32 = 1.0;
/// Share of the herd it wants that a household keeps to breed from, however hungry, so
/// long as it isn't starving; then it still keeps the few a herd starts with
/// (`--no-breeding-stock` lets the hungry eat it all).
const BREEDERS: f32 = 0.5;
/// Monthly chance that a household that could gain by it tries to catch and
/// tame wild animals where they are plentiful, and that it asks for some.
const TAME_RATE: f64 = 0.04;
const ASK_RATE: f64 = 0.08;
/// A herd this many times as large as one just started needs no adding to, and
/// has some to give away.
const SMALL: f32 = 4.0;
/// Share of a parent's herd that goes to a child setting up house, at most.
const PORTION: f32 = 0.25;
/// Monthly chance someone living with a herd picks up how it is kept.
const HERD_LEARN: f64 = 0.03;
/// Months over which a camp weighs the grass at one spot against another.
const AHEAD: u32 = 6;
/// Most animals someone drives off from their own people, next to a herd just started.
const DRIVEN: f32 = 0.5;
/// Meat on the animals one raider can drive home.
const DRIVE: f32 = 5.0;

/// How much more a horse is worth keeping to those who can ride it than the food
/// in it, and to nobles, whom people look up to for it.
const TO_RIDE: f32 = 2.2;
const TO_SHOW: f32 = 1.5;
/// Horses a household has a use for: those who ride, and nobles.
const STRING: f32 = 6.0;
const STABLE: f32 = 14.0;
/// Monthly chance that a household which could gain by it catches wild horses in
/// open country, or asks for some; and that someone who only knows other animals
/// sees how it's done while trying to.
const BREAK_IN: f64 = 0.006;
const ASK_HORSES: f64 = 0.06;
const FIRST_RIDER: f64 = 0.02;
/// How much sooner nobles do.
const NOBLE_ZEAL: f64 = 2.5;
/// How much of the lean season horses feel, who paw the snow off the grass, and how
/// likely one left alone is to stray, next to other animals: they keep together and
/// run from wolves.
const PAWS: f32 = 0.4;
const BOLTS: f32 = 0.2;
/// Monthly chance someone living with horses learns to ride.
const RIDE_LEARN: f64 = 0.04;
/// Share of a war party that has to be mounted for it to count as one of riders.
pub const RIDERS: f32 = 0.3;

pub fn has_any(herd: &Herd) -> bool {
    herd.iter().any(|&n| n > 0.0)
}

/// Food a herd would make if it were all slaughtered.
pub fn meat(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.meat).sum()
}

/// Food a herd can carry on the move.
pub fn packs(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.pack).sum()
}

/// Food in one animal of a kind.
pub(crate) fn meat_of(k: usize) -> f32 {
    KINDS[k].meat
}

/// Animals of a kind it takes to start a herd.
pub(crate) fn to_start(k: usize) -> f32 {
    KINDS[k].start
}

/// Plots a herd's dung keeps rich.
pub fn dungs(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.feed).sum::<f32>() / DUNG
}

/// What a parcel's fertility does for the pasture of each kind (see `land::Fertility`).
pub fn fertile(fertility: f32) -> [f32; SPECIES] {
    std::array::from_fn(|k| fertility.to_the(KINDS[k].soil))
}

/// How much richer than usual grass grows on ground that bears no crops at all, and in
/// proportion on ground that bears few: herders live on what farmers can't.
pub(crate) const MARGINAL: f32 = 1.5;

/// How much less work an animal asks on ground that bears no crops at all, and in
/// proportion on ground that bears few: on open hillside and scrub that nobody tills,
/// a herd grazes far and wide with nobody minding it at every turn.
pub(crate) const OPEN_RANGE: f32 = 2.0;

/// How many times fewer hours each animal asks of a household camped on a parcel
/// (see `OPEN_RANGE`).
pub(crate) fn open_range(world: &World, camp: usize) -> f32 {
    if !world.cfg.open_range || camp == camp::NO_CAMP || camp >= world.land.len() {
        return 1.0;
    }
    1.0 + OPEN_RANGE * (1.0 - world.land.fertility.tillage(camp)).max(0.0)
}

/// How good each kind of ground is for the pasture of each kind of animal: grass
/// on the plains and in the hills, meadows in the mountains, and in the desert
/// scrub that goats live on and cattle don't.
pub fn grazing_on(terrain: Terrain) -> [f32; SPECIES] {
    match terrain {
        Terrain::Plains => [1.2, 1.2, 1.4],
        Terrain::Hills => [1.2, 1.2, 1.1],
        Terrain::Mountain => [1.1, 1.1, 0.4],
        Terrain::Desert => [1.3, 0.5, 0.6],
        Terrain::Forest => [1.0, 1.0, 0.6],
        Terrain::Sea => [0.0; SPECIES],
    }
}

/// Pasture for a kind of animal on a parcel in an average month of this year's
/// weather, as worn as it is: cleared land gives none.
fn pasture(land: &Land, c: usize, k: usize) -> f32 {
    let open = 1.0 - land.plots[c] as f32 * land.wild_per_plot() / land.parcel_capacity;
    PASTURE * land.parcel_capacity * land.fertility.pasture(c, k) * land.weather[c] * land.grass[c] * open.max(0.0)
}

/// The parcels a herd grazes from a camp: not those sacred to its owners.
fn range(land: &Land, tribe: &Tribe, camp: usize, camps: bool) -> Vec<usize> {
    range_by(land, tribe, camp, camps, 0)
}

/// The same, so many steps further out.
fn range_by(land: &Land, tribe: &Tribe, camp: usize, camps: bool, further: usize) -> Vec<usize> {
    let open = tribe.cells.iter().copied().filter(|c| !tribe.groves.contains(c));
    let reach = GRAZE_REACH + nomads::wander(tribe) + further;
    let mut cells: Vec<usize> = open.filter(|&c| !camps || camp == camp::NO_CAMP || land.distance(camp, c) <= reach).collect();
    if reach > GRAZE_REACH && camps && camp != camp::NO_CAMP {
        // And whatever nobody holds.
        cells.extend((0..land.len()).filter(|&c| land.is_free(c) && land.distance(camp, c) <= reach));
    }
    cells
}

/// Work out afresh how much of each parcel's pasture herds take, and what that
/// costs the grass and wild food there.
pub fn survey(world: &mut World) {
    if !world.cfg.husbandry {
        return;
    }
    world.land.grazed.fill(0.0);
    world.land.crowded_out.fill([0.0; wild::SOURCES]);
    for tribe in &world.tribes {
        let mut by_camp: std::collections::BTreeMap<usize, Herd> = Default::default();
        for &id in &tribe.members {
            let s = &world.sims[id as usize];
            if s.alive && has_any(&s.herd) {
                let sum = by_camp.entry(s.camp).or_default();
                (0..SPECIES).for_each(|k| sum[k] += s.herd[k]);
            }
        }
        for (camp, herd) in by_camp {
            let cells = range(&world.land, tribe, camp, world.cfg.camps);
            for (k, kind) in KINDS.iter().enumerate() {
                let supply: f32 = cells.iter().map(|&c| pasture(&world.land, c, k)).sum();
                if herd[k] <= 0.0 || supply <= 0.0 {
                    continue;
                }
                // Herds spread out to where the grass is, so all of it is eaten alike.
                let share = herd[k] * kind.feed / supply;
                for &c in &cells {
                    world.land.grazed[c] += share;
                    let lost = &mut world.land.crowded_out[c];
                    (0..wild::SOURCES).for_each(|s| lost[s] = (lost[s] + share * kind.crowds[s]).min(0.9));
                }
            }
        }
    }
    for c in 0..world.land.len() {
        let g = world.land.grass[c];
        let worn = WEAR * world.land.grazed[c].min(1.0) * g;
        world.land.grass[c] = (g + REGROWTH * (1.0 - g) - worn).clamp(0.0, 1.0);
    }
}

/// The animals of everyone in a camp.
pub fn kept_by(world: &World, members: &[SimId]) -> Herd {
    std::array::from_fn(|k| members.iter().map(|&id| world.sim(id).herd[k]).sum())
}

/// What a kind of a camp's animals takes of the pasture around it, as a share.
fn taken(world: &World, herd: &Herd, camp: usize, k: usize) -> (Vec<usize>, f32) {
    let cells = range(&world.land, &world.tribe, camp, world.cfg.camps);
    let share = share(&world.land, herd, &cells, k);
    (cells, share)
}

/// What a kind of animal takes of the pasture on some parcels, as a share.
fn share(land: &Land, herd: &Herd, cells: &[usize], k: usize) -> f32 {
    let supply: f32 = cells.iter().map(|&c| pasture(land, c, k)).sum();
    if supply > 0.0 { herd[k] * KINDS[k].feed / supply } else { 0.0 }
}

/// The parcels a camp's herd grazes, and the share of their pasture it takes in all.
pub fn grazing(world: &World, herd: &Herd, camp: usize) -> (Vec<usize>, f32) {
    if !has_any(herd) {
        return (Vec::new(), 0.0);
    }
    let cells = range(&world.land, &world.tribe, camp, world.cfg.camps);
    let share = (0..SPECIES).filter(|&j| herd[j] > 0.0).map(|j| share(&world.land, herd, &cells, j)).sum();
    (cells, share)
}

/// What a camp's herds have to go by when it weighs one parcel against another.
pub(crate) struct Grazing<'a> {
    herd: &'a Herd,
    /// Where they do their own grazing now, and the share of the pasture they take there.
    own: (Vec<usize>, f32),
    /// The grass on each parcel over the months ahead, once anyone has looked.
    ahead: std::cell::RefCell<Vec<Option<f32>>>,
}

impl<'a> Grazing<'a> {
    pub(crate) fn from(world: &World, herd: &'a Herd, camp: usize) -> Self {
        Grazing { herd, own: grazing(world, herd, camp), ahead: Default::default() }
    }

    /// Food they would bring in a month, over the months ahead, if the camp moved to
    /// another parcel, less what it would lose in animals short of pasture.
    pub(crate) fn prospect(&self, world: &World, there: usize) -> f32 {
        self.forecast(world, there, false)
    }

    /// Count the grass on the parcel a new camp would claim, just once even for nomads.
    pub(crate) fn forecast(&self, world: &World, there: usize, claim: bool) -> f32 {
        let (herd, own, land) = (self.herd, &self.own, &world.land);
        let mut food = 0.0;
        if !has_any(herd) {
            return food;
        }
        let mut ahead = self.ahead.borrow_mut();
        ahead.resize(land.len(), None);
        let mut cells = range(land, &world.tribe, there, world.cfg.camps);
        if claim && !cells.contains(&there) {
            cells.push(there);
        }
        let grown: [f32; SPECIES] = std::array::from_fn(|k| if herd[k] > 0.0 { cells.iter().map(|&c| pasture(land, c, k)).sum() } else { 0.0 });
        let taken: f32 = (0..SPECIES).filter(|&k| grown[k] > 0.0).map(|k| herd[k] * KINDS[k].feed / grown[k]).sum();
        for k in (0..SPECIES).filter(|&k| herd[k] > 0.0) {
            let (mut eaten, mut supply) = (0.0, 0.0);
            for &c in &cells {
                let grass = pasture(land, c, k);
                // Their own grazing goes with them; that of others stays.
                let mine = if own.0.contains(&c) { own.1 } else { 0.0 };
                supply += grass * *ahead[c].get_or_insert_with(|| (0..AHEAD).map(|m| land.grass_season(c, world.month + m)).sum::<f32>()) / AHEAD as f32;
                eaten += (land.grazed[c] - mine).max(0.0) * grass;
            }
            let brought = taken * grown[k];
            let pressure = if supply > 0.0 { (eaten + brought) / supply } else { 10.0 };
            food += herd[k] * (growth(k, pressure) * KINDS[k].meat + milk(k, pressure));
        }
        food
    }
}

/// A camp has moved: its herds graze around the new spot from now on.
pub fn move_along(world: &mut World, herd: &Herd, from: usize, to: usize) {
    for k in (0..SPECIES).filter(|&k| herd[k] > 0.0) {
        let (left, reached) = (taken(world, herd, from, k), taken(world, herd, to, k));
        for c in left.0 {
            world.land.grazed[c] = (world.land.grazed[c] - left.1).max(0.0);
        }
        for c in reached.0 {
            world.land.grazed[c] += reached.1;
        }
    }
}

/// Milk an animal gives in a month at this pressure on its pasture: the first
/// thing to go when it eats too little.
fn milk(k: usize, pressure: f32) -> f32 {
    KINDS[k].milk * (1.0 - pressure).max(0.0)
}

/// Food an animal brings in a month, in milk and in the increase of the herd.
fn yields(k: usize, pressure: f32) -> f32 {
    growth(k, pressure).max(0.0) * KINDS[k].meat + milk(k, pressure)
}

/// People the milk and increase of the herds on a parcel feed, in an average month.
pub fn feeds(land: &Land, c: usize) -> f32 {
    // Close enough for either kind: next to its pasture, each brings in much the same.
    let eaten = land.grazed[c].min(1.0);
    if eaten <= 0.0 {
        return 0.0;
    }
    let goats = eaten * pasture(land, c, 0);
    goats * yields(0, eaten) / food::FOOD_PER_CAPACITY
}

/// How much of the pasture around someone's camp is eaten, by any herds, in an
/// average month.
fn pressure(world: &World, camp: usize, k: usize) -> f32 {
    world.kept.pasture(world, (camp, k, false), || pressure_with(world, camp, k, 0, |_| 1.0))
}

/// The same with this month's grass.
fn pressure_now(world: &World, camp: usize, k: usize) -> f32 {
    let swing = if k == HORSES { PAWS } else { 1.0 };
    let season = |c: usize| 1.0 + (world.land.grass_season(c, world.month) - 1.0) * swing;
    world.kept.pasture(world, (camp, k, true), || {
        let home = pressure_with(world, camp, k, 0, season);
        // In a lean month herders drive their animals on to wherever there is more grass: up to the
        // meadows in summer, down to the valleys in winter.
        if world.cfg.transhumance && home > 1.0 { home.min(pressure_with(world, camp, k, TRANSHUMANCE, season)) } else { home }
    })
}

fn pressure_with(world: &World, camp: usize, k: usize, further: usize, season: impl Fn(usize) -> f32) -> f32 {
    let land = &world.land;
    let (mut eaten, mut supply) = (0.0, 0.0);
    for c in range_by(land, &world.tribe, camp, world.cfg.camps, further) {
        let grass = pasture(land, c, k);
        supply += grass * season(c);
        eaten += land.grazed[c] * grass;
    }
    if supply > 0.0 { eaten / supply } else { 10.0 }
}

/// Monthly change of a herd as a share of it, at this pressure on its pasture.
fn growth(k: usize, pressure: f32) -> f32 {
    if pressure <= 1.0 { KINDS[k].growth * (1.0 - pressure) } else { -(STARVE * (pressure - 1.0)).min(0.5) }
}

/// What a month of herding brings, next to a month of foraging: above 1, it pays.
fn payoff(world: &World, adults: &[SimId], k: usize, pressure: f32) -> f32 {
    Keepers::of(world, adults).payoff(k, pressure)
}

/// What a household makes of any animals it keeps, whichever they are.
struct Keepers {
    drinkers: f32,
    /// Milk that sours is lost to those who can't make cheese.
    lost: f32,
    skill: f32,
    foraging: f32,
    next_to_foraging: f32,
    to_ride: f32,
    /// How much less work each animal asks where they camp (see `open_range`).
    open: f32,
}

impl Keepers {
    fn of(world: &World, adults: &[SimId]) -> Self {
        let family: Vec<SimId> = adults.iter().copied().chain(farm::young(world, adults[0])).collect();
        let drinkers = drinkers(world, &family);
        Keepers {
            drinkers,
            lost: 1.0 - better_farming::sours(world, adults, drinkers),
            skill: skills::prospects(world, adults, skills::HERDING),
            foraging: adults.iter().map(|&a| world.sim(a).brought).sum::<f32>() / adults.len() as f32,
            next_to_foraging: diet::next_to_foraging(world, adults, diet::HERDS),
            to_ride: to_ride(world, adults),
            open: open_range(world, world.sim(adults[0]).camp),
        }
    }

    /// What an animal yields them, who count on the milk they can drink fresh.
    fn yields(&self, k: usize, pressure: f32) -> f32 {
        (yields(k, pressure) + (FRESH * self.drinkers - self.lost) * milk(k, pressure)) * self.skill
    }

    /// What a month of herding brings them, next to a month of foraging.
    fn payoff(&self, k: usize, pressure: f32) -> f32 {
        let worth = self.yields(k, pressure) * self.open / KINDS[k].labour / self.foraging.max(0.05) * self.next_to_foraging;
        if k == HORSES { worth * self.to_ride } else { worth }
    }
}

/// Share of a household's food that goes to people past weaning who can drink
/// milk fresh.
fn drinkers(world: &World, family: &[SimId]) -> f32 {
    if !world.cfg.lactase {
        return 0.0;
    }
    let (mut all, mut can) = (0.0, 0.0);
    for &id in family {
        let (s, need) = (world.sim(id), food::need(world, id));
        all += need;
        if s.age >= WEANED && digests_milk(s.lactase) {
            can += need;
        }
    }
    can / f32::max(all, 1e-6)
}

/// Whether someone, or a parent they live with, or their spouse keeps animals.
pub fn lives_with_herd(world: &World, s: &Sim) -> bool {
    let keeps = |id: SimId| world.sim(id).alive && has_any(&world.sim(id).herd);
    let parents = [s.mother, s.father].into_iter().flatten().filter(|_| !s.is_adult());
    has_any(&s.herd) || s.partner.is_some_and(keeps) || parents.into_iter().any(keeps)
}

fn knows_how(world: &World, adults: &[SimId]) -> bool {
    adults.iter().any(|&a| tech::knows(world.sim(a).knows, Tech::Husbandry))
}

/// What decides how many animals a household would like to have.
struct Wishes {
    keepers: Keepers,
    hands: f32,
    need: f32,
    noble: bool,
    /// Horses they keep for show or to sell (see `patronage`).
    stable: f32,
    /// Whether they keep fewer of those where the grass is short (see `crowded_herds`).
    crowded: bool,
}

impl Wishes {
    fn of(world: &World, adults: &[SimId]) -> Self {
        // Those the household holds herd too, and eat of it.
        let workers = bondage::workers(world, adults[0]);
        Wishes {
            keepers: Keepers::of(world, adults),
            hands: adults.iter().chain(&workers).map(|&a| world.sim(a).labour * (1.0 - world.sim(a).service)).sum(),
            need: farm::yearly_need(world, adults) + farm::yearly_keep(world, adults[0]),
            noble: adults.iter().any(|&a| nobility::noble(world, a)),
            stable: patronage::stable_room(world, adults),
            crowded: world.cfg.crowded_herds,
        }
    }

    /// Animals of a kind they would like to have: as many as they can tend, or as it
    /// takes to live off them, fewer the less it pays.
    fn herd(&self, k: usize, pressure: f32) -> f32 {
        let tended = self.hands * MAX_HERD_TIME * self.keepers.open / KINDS[k].labour;
        let fed = self.need / 12.0 / self.keepers.yields(k, 0.5);
        let keen = (2.0 * self.keepers.payoff(k, pressure) - 1.0).clamp(0.0, 1.0);
        if k == HORSES {
            // They are no larder: a few to ride will do.
            let stable = self.stable.min(tended);
            // Even for show, no more than the grass will feed.
            let stable = if self.crowded && pressure > 1.0 { stable / pressure } else { stable };
            return (tended.min(if self.noble { STABLE } else { STRING }) * keen).max(stable);
        }
        tended.min(fed) * keen
    }
}

/// How much more than for their meat and milk a household keeps horses for.
fn to_ride(world: &World, adults: &[SimId]) -> f32 {
    if !adults.iter().any(|&a| rides(world.sim(a))) {
        1.0
    } else if adults.iter().any(|&a| nobility::noble(world, a)) {
        TO_RIDE * TO_SHOW
    } else {
        TO_RIDE
    }
}

/// Whether someone knows how to ride.
fn rides(s: &Sim) -> bool {
    tech::knows(s.knows, Tech::Horsemanship)
}

/// A month of herding in the active tribe: herds breed or starve, and
/// households without one may start. Runs after the farm work and before the
/// food stage, so time with the herd is time not spent foraging.
pub fn herd_stage(world: &mut World) {
    if !world.cfg.husbandry {
        return;
    }
    let members = world.tribe.members.clone();
    let mut keepers = Vec::new();
    for &id in &members {
        world.holdings_mut(id).herding = 0.0;
        if world.sim(id).alive && has_any(&world.sim(id).herd) {
            keepers.push(id);
        }
    }
    let known = members.iter().any(|&id| world.sim(id).alive && tech::knows(world.sim(id).knows, Tech::Husbandry));
    if !known && keepers.is_empty() {
        return;
    }
    for &id in &members {
        let Some(adults) = farm::household(world, id) else { continue };
        // A wife's animals join her husband's.
        for &p in &adults[1..] {
            let herd = std::mem::take(&mut world.holdings_mut(p).herd);
            let wool = std::mem::take(&mut world.holdings_mut(p).wool);
            join(world.sim_mut(id), &herd);
            world.holdings_mut(id).wool += wool;
        }
        if has_any(&world.sim(id).herd) {
            tend(world, &adults);
        }
        if !crate::living::is(world, id) && (0..WITHOUT_HORSES).all(|k| world.sim(id).herd[k] < SMALL * KINDS[k].start) {
            start(world, &adults, &keepers);
        }
        if world.cfg.horses && world.sim(id).herd[HORSES] < KINDS[HORSES].start {
            start_horses(world, &adults, &keepers);
        }
    }
    // Nobody looks after the animals of someone held captive.
    for id in keepers {
        if world.sim(id).is_bound(world.month) {
            world.holdings_mut(id).herd.iter_mut().for_each(|n| *n *= 1.0 - STRAY);
        }
    }
}

pub(crate) fn join(s: &mut Sim, herd: &Herd) {
    (0..SPECIES).for_each(|k| s.herd[k] += herd[k]);
}

/// Time a herd asks for, in adult months, of a household camped where each animal asks
/// `open` times fewer hours than usual.
fn asks(herd: &Herd, open: f32) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.labour).sum::<f32>() / open
}

/// How well a household looks after its herd in the time it gives it, 1 for
/// well by people of usual experience.
fn care(world: &World, adults: &[SimId]) -> f32 {
    let hours: Vec<(SimId, f32)> = bondage::with_workers(world, adults).iter().map(|&a| (a, world.sim(a).spare_time() * world.sim(a).herding)).collect();
    let given: f32 = hours.iter().map(|h| h.1).sum();
    let skill = if knows_how(world, adults) { 1.0 } else { UNSKILLED } * skills::together(world, &hours, skills::HERDING);
    let head = world.sim(adults[0]);
    (given / asks(&head.herd, open_range(world, head.camp)).max(1e-6)).min(1.0) * skill
}

/// Look after a household's herd for a month: it takes time, and the animals
/// breed or starve by how much pasture is left this season.
fn tend(world: &mut World, adults: &[SimId]) {
    let head = adults[0];
    let herd = world.sim(head).herd;
    // Those the household holds are sent out with the animals first.
    let workers = bondage::workers(world, head);
    let mut asked = asks(&herd, open_range(world, world.sim(head).camp));
    let held: f32 = workers.iter().map(|&a| world.sim(a).home_time()).sum();
    let sent = (asked / held.max(0.01)).min(MAX_HERD_TIME);
    for &a in &workers {
        let s = world.sim_mut(a);
        s.herding = sent.min(MAX_AWAY - s.farming - s.mining).max(0.0) * (1.0 - s.service);
        asked -= s.herding * s.spare_time();
    }
    let hands: f32 = adults.iter().map(|&a| world.sim(a).home_time()).sum();
    let farming = adults.iter().map(|&a| world.sim(a).farming).fold(0.0, f32::max);
    let time = (asked.max(0.0) / hands.max(0.01)).min(MAX_HERD_TIME).min(MAX_AWAY - farming);
    let shares = skills::shares(world, adults, skills::HERDING);
    for (&a, share) in adults.iter().zip(shares) {
        let s = world.sim_mut(a);
        s.herding = (time * share).min(MAX_HERD_TIME).min(MAX_AWAY - s.farming - s.mining).max(0.0) * (1.0 - s.service);
    }
    let care = care(world, adults);
    let camp = world.sim(head).camp;
    let mut starved = 0.0;
    for k in 0..SPECIES {
        if herd[k] <= 0.0 {
            continue;
        }
        let change = growth(k, pressure_now(world, camp, k));
        world.stats.starved_animals[k] += (herd[k] * -change).max(0.0) as f64;
        starved += (herd[k] * -change).max(0.0);
        let strays = if k == HORSES { STRAY * BOLTS } else { STRAY };
        let left = herd[k] * (1.0 + change - strays * (1.0 - care).max(0.0));
        // A last animal alone is no herd.
        world.holdings_mut(head).herd[k] = if left < 1.0 { 0.0 } else { left };
    }
    crate::witchcraft::herd_lost(world, head, starved / herd.iter().sum::<f32>().max(1.0));
    let shorn = care * world.sim(head).herd.iter().zip(&KINDS).map(|(n, k)| n * k.wool).sum::<f32>();
    let s = world.sim_mut(head);
    s.wool = s.wool * (1.0 - MOTHS) + shorn;
    world.stats.wool += shorn as f64;
    learn_by_doing(world, adults);
    bondage::learn(world, &workers, knows_how(world, adults), Tech::Husbandry, HERD_LEARN);
}

/// Spouses and children old enough to help pick up how a herd is kept.
fn learn_by_doing(world: &mut World, adults: &[SimId]) {
    if !knows_how(world, adults) {
        return;
    }
    let children: Vec<SimId> = farm::young(world, adults[0]).filter(|&c| world.sim(c).age >= ages::FORAGING).collect();
    for id in adults.iter().copied().chain(children) {
        if tech::can_learn(world.sim(id).knows, Tech::Husbandry) && world.herd_rng.gen_bool(HERD_LEARN) {
            world.learn(id, tech::with(&[Tech::Husbandry]));
            world.stats.field_learned += 1;
        }
        let mounts = world.cfg.horses && world.sim(adults[0]).herd[HORSES] >= 1.0 && adults.iter().any(|&a| rides(world.sim(a)));
        if mounts && tech::can_learn(world.sim(id).knows, Tech::Horsemanship) && world.horses_rng.gen_bool(RIDE_LEARN) {
            world.learn(id, tech::with(&[Tech::Horsemanship]));
            world.stats.field_learned += 1;
        }
    }
}

/// A household with few animals or none that would gain by more asks a relative, a
/// friend or someone near for a few, or catches some from the wild.
fn start(world: &mut World, adults: &[SimId], keepers: &[SimId]) {
    let head = adults[0];
    let camp = world.sim(head).camp;
    let knows = knows_how(world, adults);
    if !knows && keepers.is_empty() {
        return;
    }
    let pays = prospects(world, adults);
    if !pays.iter().any(|&p| p > WORTHWHILE) {
        return;
    }
    if world.herd_rng.gen_bool(ASK_RATE)
        && let Some(&giver) = keepers.choose(&mut world.herd_rng)
    {
        ask(world, head, giver, knows, &pays);
        return;
    }
    if knows && world.herd_rng.gen_bool(chance(world, camp)) {
        tame(world, head, pays);
    }
}

pub(crate) fn can_tame(world: &World, adults: &[SimId]) -> Option<f64> {
    let s = world.sim(adults[0]);
    (knows_how(world, adults) && (0..WITHOUT_HORSES).all(|k| s.herd[k] < SMALL * KINDS[k].start)
        && prospects(world, adults).iter().any(|&p| p > WORTHWHILE)).then(|| chance(world, s.camp))
}

fn prospects(world: &World, adults: &[SimId]) -> [f32; SPECIES] {
    let camp = world.sim(adults[0]).camp;
    // Horses are another matter (see `start_horses`).
    let household = Keepers::of(world, adults);
    std::array::from_fn(|k| {
        if k == HORSES {
            return 0.0;
        }
        let pressure = pressure(world, camp, k);
        // Nobody starts a herd where the grass is mostly eaten already.
        if world.cfg.crowded_herds && pressure > CROWDED { 0.0 } else { household.payoff(k, pressure) }
    })
}

fn chance(world: &World, camp: usize) -> f64 {
    let near = range(&world.land, &world.tribe, camp, world.cfg.camps);
    let game = match &world.land.wild {
        Some(w) => near.iter().map(|&c| w.stock[c][wild::BIG]).sum::<f32>() / near.len().max(1) as f32,
        None => 1.0,
    };
    (TAME_RATE * game as f64 * nomads::plenty(world, &near)).min(1.0)
}

pub(crate) fn catch(world: &mut World, adults: &[SimId]) {
    tame(world, adults[0], prospects(world, adults));
}

fn tame(world: &mut World, head: SimId, pays: [f32; SPECIES]) {
    // Whichever come their way, sooner those that do better here.
    let k = if world.herd_rng.gen_bool((pays[0] / (pays[0] + pays[1])) as f64) { 0 } else { 1 };
    world.holdings_mut(head).herd[k] += KINDS[k].start;
    world.stats.herds_tamed += 1;
    if world.stats.first_herd.is_none() {
        world.stats.first_herd = Some((world.month / 12, world.tribe.name.clone()));
        let tribe = world.tribe.id;
        let text = format!("{} of the {} tamed the first {} anyone ever kept", person(head), people(tribe), NAMES[k]);
        world.chronicle(ChronicleKind::Discovery, 3, tribe, text);
    }
}

/// Share of the ground around someone's camp where wild horses run: plains and hills.
fn horse_country(world: &World, camp: usize) -> f32 {
    let near = range(&world.land, &world.tribe, camp, world.cfg.camps);
    let open = near.iter().filter(|&&c| matches!(world.land.terrain[c], Terrain::Plains | Terrain::Hills)).count();
    open as f32 / near.len().max(1) as f32
}

/// How much likelier people of the active tribe are to work out how to ride, for
/// living in open country; and whether any of them keep horses already.
pub(crate) fn use_for_horses(world: &World, id: SimId) -> f32 {
    horse_country(world, world.sim(id).camp)
}

/// A household that knows its way around animals gets hold of horses: a pair or so
/// from a relative or friend, or caught wild where the country is open. The first
/// to try may have to find out for themselves how it's done.
fn start_horses(world: &mut World, adults: &[SimId], keepers: &[SimId]) {
    let head = adults[0];
    if !knows_how(world, adults) {
        return;
    }
    let camp = world.sim(head).camp;
    let rider = adults.iter().any(|&a| rides(world.sim(a)));
    let zeal = if adults.iter().any(|&a| nobility::noble(world, a)) { NOBLE_ZEAL } else { 1.0 };
    let pressure = pressure(world, camp, HORSES);
    if rider && payoff(world, adults, HORSES, pressure) <= WORTHWHILE {
        return;
    }
    if world.cfg.crowded_herds && pressure > CROWDED {
        return;
    }
    let spare = |world: &World, g: SimId| world.sim(g).herd[HORSES] >= 2.0 * KINDS[HORSES].start + 1.0 && !farm::same_household(world, g, head) && camp::within_reach(world, head, g);
    let givers: Vec<SimId> = keepers.iter().copied().filter(|&g| world.sim(g).alive && spare(world, g)).collect();
    if !givers.is_empty() && world.horses_rng.gen_bool((ASK_HORSES * zeal).min(1.0)) {
        let giver = givers[crate::maths::pick(&mut world.horses_rng, givers.len())];
        if !world.horses_rng.gen_bool(social::generosity_chance(world.sim(giver), world.sim(head)).clamp(0.0, 1.0)) {
            return;
        }
        if !rider {
            if !rides(world.sim(giver)) {
                return;
            }
            world.learn(head, tech::with(&[Tech::Horsemanship]));
            world.stats.field_learned += 1;
        }
        let n = KINDS[HORSES].start;
        let g = world.sim_mut(giver);
        g.herd[HORSES] -= n;
        g.prestige += n * KINDS[HORSES].meat;
        world.holdings_mut(head).herd[HORSES] += n;
        world.stats.herds_given += 1;
        return;
    }
    let country = horse_country(world, camp) as f64;
    if country <= 0.0 || !world.horses_rng.gen_bool((BREAK_IN * country * zeal).min(1.0)) {
        return;
    }
    if !rider {
        if !world.horses_rng.gen_bool(FIRST_RIDER) {
            return;
        }
        let Some(&learner) = adults.iter().find(|&&a| tech::can_learn(world.sim(a).knows, Tech::Horsemanship)) else { return };
        tech::invent(world, learner, Tech::Horsemanship);
    }
    world.holdings_mut(head).herd[HORSES] += KINDS[HORSES].start;
    world.stats.nobility.horses_tamed += KINDS[HORSES].start as u32;
    world.stats.herds_tamed += 1;
    if world.stats.nobility.first_horses.is_none() {
        world.stats.nobility.first_horses = Some(world.month);
        let tribe = world.tribe.id;
        let text = format!("{} of the {} tamed the first horses anyone ever kept", person(head), people(tribe));
        world.chronicle(ChronicleKind::Discovery, 3, tribe, text);
    }
}

/// Someone asks a herder for animals to start with, and to be shown how if
/// they don't know. The herder agrees as they are generous, if they can spare any.
fn ask(world: &mut World, head: SimId, giver: SimId, knows: bool, pays: &[f32; SPECIES]) {
    let spare = |k: usize| world.sim(giver).herd[k] >= SMALL * KINDS[k].start && pays[k] > WORTHWHILE;
    let Some(k) = (0..SPECIES).filter(|&k| spare(k)).max_by(|&a, &b| pays[a].total_cmp(&pays[b])) else { return };
    if !world.sim(giver).alive || farm::same_household(world, giver, head) || !camp::within_reach(world, head, giver) {
        return;
    }
    if !knows {
        let ready = tech::can_learn(world.sim(head).knows, Tech::Husbandry) && tech::knows(world.sim(giver).knows, Tech::Husbandry);
        if !ready || !tech::show(world, giver, head, Tech::Husbandry) {
            return;
        }
    }
    let chance = social::generosity_chance(world.sim(giver), world.sim(head));
    if world.herd_rng.gen_bool(chance) {
        let n = KINDS[k].start;
        let g = world.sim_mut(giver);
        g.herd[k] -= n;
        g.prestige += n * KINDS[k].meat;
        world.holdings_mut(head).herd[k] += n;
        world.stats.herds_given += 1;
    }
}

/// This month's milk and meat from each member's own herd. In ordinary times the
/// meat is the increase of a herd as large as they want, and little of a smaller one. A
/// hungry household slaughters what it needs, sooner from a large herd than from
/// a small one, and keeps enough to breed from unless it is starving. The food joins what they gathered, so it is shared,
/// taxed and stored by the same rules.
pub fn produce(world: &mut World, members: &[SimId]) -> Vec<f32> {
    members
        .iter()
        .map(|&id| {
            let herd = world.sim(id).herd;
            if !world.sim(id).alive {
                return 0.0;
            }
            if !has_any(&herd) {
                // Cheese keeps longer than the animals did.
                let (need, hungry) = (food::need(world, id), world.sim(id).starvation > 0.0);
                return better_farming::cheese(world, id, &[id], 0.0, 1.0, need, hungry);
            }
            let mut adults = marriage::spouses(world.sim(id));
            adults.insert(0, id);
            adults.retain(|&a| world.sim(a).alive && (a == id || world.sim(a).bond.is_none()));
            let mut family: Vec<SimId> = adults.iter().copied().chain(farm::young(world, id)).collect();
            family.extend(bondage::dependents(world, id).into_iter().filter(|h| !family.contains(h)).collect::<Vec<_>>());
            let hunger = family.iter().map(|&a| world.sim(a).starvation).fold(f32::MIN, f32::max);
            let mut lacking: f32 = family.iter().map(|&a| food::need(world, a)).sum();
            // Fresh milk doesn't keep: the household drinks what it can and makes
            // cheese of the rest.
            let drinkers = drinkers(world, &family);
            let mut thirst = lacking;
            let camp = world.sim(id).camp;
            let season = world.kept.season(world);
            let mut wishes = None;
            let care = care(world, &adults);
            let mut got = 0.0;
            for (k, kind) in KINDS.iter().enumerate() {
                let n = herd[k];
                if n <= 0.0 {
                    continue;
                }
                let pressure = pressure(world, camp, k);
                // Most of it comes when the grass does.
                let milk = n * milk(k, pressure_now(world, camp, k)) * season * care;
                let milk = better_farming::curdled(world, &adults, drinkers, milk);
                let drunk = milk.min(thirst);
                thirst -= drunk;
                let fresh = FRESH * drinkers * drunk;
                world.stats.fresh_milk += fresh as f64;
                let milk = better_farming::cheese(world, id, &adults, milk + fresh, season, lacking, hunger > 0.0);
                lacking = (lacking - milk).max(0.0);
                got += milk;
                world.stats.milk[k] += milk as f64;
                // Nothing that decides it changes with what they milk and slaughter.
                let wished = wishes.get_or_insert_with(|| Wishes::of(world, &adults)).herd(k, pressure);
                // They cull down to what the grass feeds, not to a last few: on overgrazed ground
                // fewer than they have, and while grass is left over, only a share of the increase.
                let wanted = if world.cfg.crowded_herds && pressure > 0.0 { wished.max(n / pressure) } else { wished };
                let increase = n * growth(k, pressure).max(0.0) * (n / wanted.max(1.0)).min(1.0);
                let regular = increase + (n - wanted).max(0.0) / CULL;
                let kept = match (world.cfg.breeding_stock, hunger > EAT_STOCK) {
                    (false, true) => 0.0,
                    (false, false) => kind.start,
                    (true, true) => kind.start.min(n),
                    (true, false) => (BREEDERS * wished).max(kind.start).min(n),
                };
                // A herd still growing is spared as long as they can stand it.
                let bears = EAT_STOCK * (1.0 - n / wished.max(1.0)).max(0.0);
                let hungry = if hunger > bears { lacking / kind.meat } else { 0.0 };
                if crate::living::is(world, id) { continue; }
                let killed = regular.max(hungry).min((n - kept).max(0.0));
                lacking = (lacking - killed * kind.meat).max(0.0);
                world.holdings_mut(id).herd[k] = n - killed;
                got += killed * kind.meat;
                world.stats.slaughtered[k] += killed as f64;
                world.stats.meat[k] += (killed * kind.meat) as f64;
            }
            got
        })
        .collect()
}

/// Whoever holds the animals of someone's household.
pub fn keeper(world: &World, id: SimId) -> Option<SimId> {
    std::iter::once(id).chain(marriage::spouses(world.sim(id))).find(|&p| world.sim(p).alive && has_any(&world.sim(p).herd))
}

/// The animal a hungry thief would get most from, how many they would need
/// to still this hunger, and the food in it that they need.
pub fn prey(herd: &Herd, hunger: f32) -> Option<(usize, f32, f32)> {
    let options = (0..SPECIES).filter(|&k| herd[k] >= 1.0).map(|k| {
        let n = (hunger / KINDS[k].meat).ceil().min(herd[k].floor());
        (k, n, hunger.min(n * KINDS[k].meat))
    });
    options.max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)))
}

/// How many of each kind someone would drive off to add to a herd of their
/// own: a few, if they know how to keep them and want more than they have.
pub fn covets(world: &World, id: SimId) -> Herd {
    if !world.cfg.husbandry || !tech::knows(world.sim(id).knows, Tech::Husbandry) {
        return [0.0; SPECIES];
    }
    let Some(adults) = farm::household(world, id) else { return [0.0; SPECIES] };
    let wishes = Wishes::of(world, &adults);
    let (own, camp) = (keeper(world, id).map_or([0.0; SPECIES], |k| world.sim(k).herd), world.sim(id).camp);
    std::array::from_fn(|k| {
        if k == HORSES && !(world.cfg.horses && rides(world.sim(id))) {
            return 0.0;
        }
        let n = (DRIVEN * KINDS[k].start).ceil();
        let small = own[k] < SMALL * KINDS[k].start;
        if small && wishes.herd(k, pressure(world, camp, k)) >= own[k] + n { n } else { 0.0 }
    })
}

/// Someone drives off animals: to join the thief's own, or to be eaten.
/// Returns the meat on them.
pub fn drive_off(world: &mut World, from: SimId, k: usize, n: f32, to: Option<SimId>) -> f32 {
    let left = world.sim(from).herd[k] - n;
    world.holdings_mut(from).herd[k] = if left < 1.0 { 0.0 } else { left };
    if let Some(to) = to {
        world.holdings_mut(to).herd[k] += n;
    }
    n * KINDS[k].meat
}

/// Give back stolen animals from a household's own, and what is still owed in food.
pub fn give_back(world: &mut World, from: SimId, to: SimId, k: usize, n: f32) -> f32 {
    let back = keeper(world, from).map_or(0.0, |keeper| {
        let back = n.min(world.sim(keeper).herd[k]);
        drive_off(world, keeper, k, back, Some(to));
        back
    });
    (n - back) * KINDS[k].meat
}

/// Raiders drive off up to this share of a beaten camp's animals, as many as
/// they can handle. The leader and those who know how to keep animals share them.
pub fn plunder(world: &mut World, victims: &[SimId], party: &[SimId], leader: SimId, share: f32) -> Herd {
    let herd = kept_by(world, victims);
    let raiders: Vec<SimId> = party.iter().copied().filter(|&id| world.sim(id).alive).collect();
    let worth = meat(&herd) * share;
    if worth <= 0.0 || raiders.is_empty() {
        return [0.0; SPECIES];
    }
    let part = share * (raiders.len() as f32 * DRIVE / worth).min(1.0);
    for &id in victims {
        for n in world.holdings_mut(id).herd.iter_mut() {
            let left = *n * (1.0 - part);
            *n = if left < 1.0 { 0.0 } else { left };
        }
    }
    let keeps = |id: SimId| tech::knows(world.sim(id).knows, Tech::Husbandry) || has_any(&world.sim(id).herd);
    let takers: Vec<SimId> = std::iter::once(leader).chain(raiders.into_iter().filter(|&id| id != leader && keeps(id))).collect();
    let driven: Herd = herd.map(|n| n * part);
    for k in 0..SPECIES {
        // Not so many ways that nobody gets enough to breed from.
        let ways = ((driven[k] / KINDS[k].start) as usize).clamp(1, takers.len());
        for &id in &takers[..ways] {
            world.holdings_mut(id).herd[k] += driven[k] / ways as f32;
        }
        world.stats.animals_raided[k] += driven[k] as f64;
    }
    world.holdings_mut(leader).prestige += meat(&driven) * 0.25;
    world.stats.herd_raids += 1;
    driven
}

// ---- On horseback ----

/// How someone goes into a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Foot,
    Horse,
    Chariot,
    /// Trained to charge together (see `arms`).
    Cavalry,
}

/// Whose horses someone could ride: their own household's, their parents', their
/// captain's, or those of the noble they follow.
pub fn stable(world: &World, id: SimId) -> Option<SimId> {
    if !world.cfg.horses {
        return None;
    }
    let s = world.sim(id);
    let has = |k: &SimId| world.sim(*k).alive && world.sim(*k).tribe == s.tribe && world.sim(*k).herd[HORSES] >= 1.0;
    let family = std::iter::once(id).chain(marriage::spouses(s)).chain(s.father).chain(s.mother);
    let captain = warbands::of(world, id).map(|b| world.warbands[b].captain);
    let lord = s.patron.filter(|&p| nobility::noble(world, p));
    family.chain(captain).chain(lord).find(has)
}

/// How each of one side goes into a fight: as many ride as know how and there are
/// horses for, and those of them who have a chariot drive it.
pub fn mounts(world: &World, side: &[SimId]) -> Vec<Mount> {
    if !world.cfg.horses {
        return vec![Mount::Foot; side.len()];
    }
    let mut left: std::collections::BTreeMap<SimId, f32> = Default::default();
    side.iter()
        .map(|&id| {
            let s = world.sim(id);
            if !s.is_adult() || !rides(s) {
                return Mount::Foot;
            }
            let family = std::iter::once(id).chain(marriage::spouses(s)).chain(s.father).chain(s.mother);
            let captain = warbands::of(world, id).map(|b| world.warbands[b].captain);
            let lord = s.patron.filter(|&p| nobility::noble(world, p));
            let owner = family.chain(captain).chain(lord).find(|&k| {
                let o = world.sim(k);
                o.alive && o.tribe == s.tribe && left.get(&k).copied().unwrap_or(o.herd[HORSES]) >= 1.0
            });
            let Some(owner) = owner else { return Mount::Foot };
            let horses = left.entry(owner).or_insert(world.sim(owner).herd[HORSES]);
            *horses -= 1.0;
            arms::mounted(world, id, if tech::has(&s.goods, Artifact::Chariot) { Mount::Chariot } else { Mount::Horse })
        })
        .collect()
}

/// How much harder someone fights for what they ride, by the ground.
pub fn charge(mount: Mount, ground: Terrain) -> f32 {
    use Terrain::*;
    match (mount, ground) {
        (Mount::Horse, Plains | Desert) => 1.35,
        (Mount::Horse, Hills) => 1.20,
        (Mount::Chariot, Plains | Desert) => 1.65,
        (Mount::Chariot, Hills) => 1.25,
        (Mount::Cavalry, Plains | Desert) => 1.75,
        (Mount::Cavalry, Hills) => 1.50,
        (Mount::Cavalry, _) => 1.05,
        // There is no driving between trees.
        (Mount::Chariot, _) => 0.90,
        _ => 1.0,
    }
}

/// The ground a fight is on: open, if nobody knows where.
pub fn ground(world: &World, at: Option<usize>) -> Terrain {
    at.and_then(|c| world.land.terrain.get(c).copied()).unwrap_or(Terrain::Plains)
}

/// Share of a party that rides or drives.
pub fn riding(world: &World, side: &[SimId]) -> f32 {
    if !world.cfg.horses || side.is_empty() {
        return 0.0;
    }
    mounts(world, side).iter().filter(|&&m| m != Mount::Foot).count() as f32 / side.len() as f32
}

/// Animals in words, if there are any to speak of.
pub fn count(herd: &Herd) -> Option<String> {
    let kinds: Vec<String> = (0..SPECIES).filter(|&k| herd[k] >= 1.0).map(|k| format!("{:.0} {}", herd[k], NAMES[k])).collect();
    (!kinds.is_empty()).then(|| kinds.join(" and "))
}

/// Someone come of age gets a share of a parent's herd, if it is large enough
/// to divide.
pub fn set_up_house(world: &mut World, id: SimId) {
    let s = world.sim(id);
    for parent in [s.mother, s.father].into_iter().flatten() {
        if !world.sim(parent).alive || !world.tribe.members.contains(&parent) {
            continue;
        }
        let keeper = std::iter::once(parent)
            .chain(marriage::spouses(world.sim(parent)))
            .find(|&p| p != id && world.sim(p).alive && has_any(&world.sim(p).herd));
        let Some(keeper) = keeper else { continue };
        let share: Herd = std::array::from_fn(|k| {
            let n = world.sim(keeper).herd[k] * PORTION;
            if n >= KINDS[k].start { n } else { 0.0 }
        });
        (0..SPECIES).for_each(|k| world.holdings_mut(keeper).herd[k] -= share[k]);
        join(world.sim_mut(id), &share);
        return;
    }
}

/// A dead herder's animals go to whoever would take over their fields; with
/// nobody to take them they run wild.
pub fn inherit(world: &mut World, dead: SimId) {
    let herd = std::mem::take(&mut world.holdings_mut(dead).herd);
    if !has_any(&herd) {
        return;
    }
    let wool = std::mem::take(&mut world.holdings_mut(dead).wool);
    if let Some(heir) = farm::heir(world, dead, &world.tribe.members) {
        world.stats.herds_inherited += 1;
        world.holdings_mut(heir).wool += wool;
        join(world.sim_mut(heir), &herd);
    }
}

/// Someone carried off leaves their animals to whoever would inherit them.
pub fn leave_behind(world: &mut World, t: usize, id: SimId) {
    let herd = std::mem::take(&mut world.holdings_mut(id).herd);
    if !has_any(&herd) {
        return;
    }
    if let Some(heir) = farm::heir(world, id, &world.tribes[t].members).filter(|&h| h != id) {
        join(world.sim_mut(heir), &herd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// A tribe of four single adults who know how to keep animals.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: 4, farming: false, depletion: true, fire: false, husbandry: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            s.knows = tech::with(&[Tech::Cordage, Tech::SpearThrower, Tech::Husbandry]);
            (s.foraged, s.brought) = (1.0, 1.0);
        }
        (w, m)
    }

    /// Refresh the pasture taken, with the active tribe's herds counted in.
    fn graze(w: &mut World) {
        w.activate(0);
        survey(w);
        w.activate(0);
    }

    /// Goats that would eat all the pasture the tribe has.
    fn all_pasture(w: &World) -> f32 {
        w.tribe.cells.iter().map(|&c| pasture(&w.land, c, 0)).sum()
    }

    /// Goats left after some years, eating only the regular share.
    fn after(w: &mut World, id: SimId, years: u32) -> f32 {
        for _ in 0..12 * years {
            graze(w);
            herd_stage(w);
            w.sim_mut(id).starvation = -1.0;
            produce(w, &[id]);
            w.month += 1;
        }
        w.sim(id).herd[0]
    }

    #[test]
    fn on_poor_ground_a_herd_asks_less_work_and_a_month_with_it_pays_more() {
        use crate::land::{Land, Terrain};
        use rand::SeedableRng;
        let (mut w, m) = world();
        w.cfg.camps = true;
        let ground = (0..16).map(|c| if c < 8 { Terrain::Plains } else { Terrain::Mountain }).collect();
        *w.land = Land::on(4, 160.0, ground, &mut rand_chacha::ChaCha8Rng::seed_from_u64(1));
        w.land.fertility.fill(1.0);
        let house = farm::household(&w, m[0]).unwrap();
        let wants = |w: &mut World, camp: usize| {
            house.iter().for_each(|&id| w.sim_mut(id).camp = camp);
            (open_range(w, camp), payoff(w, &house, 0, 0.5))
        };
        for on in [false, true] {
            w.cfg.open_range = on;
            let ((flat, plains), (steep, mountain)) = (wants(&mut w, 0), wants(&mut w, 12));
            assert_eq!(flat, 1.0, "plains bear crops well");
            if on {
                assert!(steep > 2.0 && mountain > plains, "{steep} {plains} {mountain}");
            } else {
                assert!(steep == 1.0 && mountain == plains);
            }
        }
    }

    #[test]
    fn a_herd_grows_while_feeding_its_household_and_starves_without_pasture() {
        let (mut w, m) = world();
        // Nobody else starts a herd of their own.
        m[1..].iter().for_each(|&id| w.sim_mut(id).knows = 0);
        w.sim_mut(m[0]).herd[0] = 20.0;
        let left = after(&mut w, m[0], 10);
        assert!(left > 30.0, "{left}");
        assert!(w.stats.meat[0] > 1.0 && w.stats.starved_animals[0] == 0.0);

        let (mut w, m) = world();
        let most = all_pasture(&w);
        w.sim_mut(m[0]).herd[0] = 3.0 * most;
        graze(&mut w);
        herd_stage(&mut w);
        assert!(w.sim(m[0]).herd[0] < 2.9 * most && w.stats.starved_animals[0] > 0.0);
    }

    #[test]
    fn horses_breed_slower_than_goats_and_only_on_open_ground() {
        let kept = |terrain: Terrain| {
            let (mut w, m) = world();
            w.cfg.horses = true;
            w.land.terrain.fill(terrain);
            // Nobody else starts a herd of their own.
            m[1..].iter().for_each(|&id| w.sim_mut(id).knows = 0);
            w.sim_mut(m[0]).knows |= tech::with(&[Tech::Horsemanship]);
            w.sim_mut(m[0]).herd[HORSES] = 3.0;
            after(&mut w, m[0], 10);
            (w.sim(m[0]).herd[HORSES], w.stats.nobility.horses_tamed)
        };
        let (left, tamed) = kept(Terrain::Plains);
        assert!(left >= 5.0 && tamed == 0, "{left}, {tamed} caught");
        assert!(kept(Terrain::Mountain).0 < left);
        assert!(KINDS[HORSES].growth < KINDS[0].growth);
        let grass = |t: Terrain| grazing_on(t)[HORSES];
        assert_eq!([Terrain::Plains, Terrain::Hills, Terrain::Forest, Terrain::Desert].map(grass), [1.4, 1.1, 0.6, 0.6]);
    }

    #[test]
    fn wild_horses_are_caught_in_open_country_once_someone_works_out_how() {
        let caught = |horses: bool, terrain: Terrain| {
            let (mut w, m) = world();
            w.cfg.horses = horses;
            w.land.terrain.fill(terrain);
            w.sim_mut(m[0]).knows |= tech::with(&[Tech::Horsemanship]);
            let fresh = w.horses_rng.clone();
            for _ in 0..12 * 60 {
                graze(&mut w);
                herd_stage(&mut w);
                w.month += 1;
            }
            assert!(horses || w.horses_rng == fresh);
            w.stats.nobility.horses_tamed
        };
        assert!(caught(true, Terrain::Plains) > 0);
        assert_eq!((caught(true, Terrain::Forest), caught(false, Terrain::Plains)), (0, 0));
    }

    #[test]
    fn as_many_ride_as_know_how_and_have_a_horse() {
        let (mut w, m) = world();
        w.cfg.horses = true;
        let [rider, wife, client, other] = m[..] else { panic!("four of them") };
        for &id in &m {
            (w.sim_mut(id).partner, w.sim_mut(id).patron, w.sim_mut(id).age) = (None, None, 400);
            w.sim_mut(id).knows |= tech::with(&[Tech::Horsemanship]);
        }
        (w.sim_mut(rider).partner, w.sim_mut(wife).partner) = (Some(wife), Some(rider));
        w.sim_mut(client).patron = Some(rider);
        w.sim_mut(rider).herd[HORSES] = 2.0;
        assert_eq!(mounts(&w, &m), [Mount::Horse, Mount::Horse, Mount::Foot, Mount::Foot], "the household's own");
        assert_eq!(riding(&w, &m), 0.5);
        w.sim_mut(rider).goods[Artifact::Chariot as usize] = 1;
        w.sim_mut(wife).knows = 0;
        assert_eq!(mounts(&w, &m)[..2], [Mount::Chariot, Mount::Foot]);
        // A noble's followers ride the noble's horses.
        w.cfg.hierarchy = true;
        w.activate(0);
        crate::nobility::found(&mut w, rider);
        assert_eq!(mounts(&w, &[rider, client, other]), [Mount::Chariot, Mount::Horse, Mount::Foot]);
        w.cfg.horses = false;
        assert!(mounts(&w, &m).iter().all(|&x| x == Mount::Foot));
    }

    #[test]
    fn a_drought_kills_animals_that_the_land_could_feed_before() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd[0] = 0.6 * all_pasture(&w);
        graze(&mut w);
        let usual = growth(0, pressure(&w, camp::NO_CAMP, 0));
        w.land.weather.fill(0.4);
        graze(&mut w);
        let dry = growth(0, pressure(&w, camp::NO_CAMP, 0));
        assert!(usual > 0.0 && dry < 0.0, "{usual} {dry}");
    }

    #[test]
    fn herding_pays_only_where_foraging_is_poor_and_pasture_is_left() {
        let (mut w, m) = world();
        assert!(payoff(&w, &m[..1], 0, 0.3) > WORTHWHILE);
        assert!(payoff(&w, &m[..1], 0, 0.9) < 1.0, "overgrazed");
        w.sim_mut(m[0]).brought = 4.0;
        assert!(payoff(&w, &m[..1], 0, 0.3) < 1.0, "rich foraging");
        // Nobody starts a herd that wouldn't pay.
        for &id in &m {
            w.sim_mut(id).brought = 6.0;
        }
        for _ in 0..500 {
            herd_stage(&mut w);
        }
        assert_eq!(w.stats.herds_tamed, 0);
        for &id in &m {
            w.sim_mut(id).brought = 1.0;
        }
        for _ in 0..500 {
            herd_stage(&mut w);
        }
        assert!(w.stats.herds_tamed > 0 && w.stats.first_herd.is_some());
    }

    #[test]
    fn grazing_takes_from_wild_food_and_herding_from_foraging_time() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd[0] = 0.5 * all_pasture(&w);
        graze(&mut w);
        let (c, free) = (w.tribe.cells[0], w.sim(m[0]).working_month());
        assert!((w.land.grazed[c] - 0.5).abs() < 1e-3 && w.land.uncrowded(c, wild::BIG) < 1.0);
        assert!(feeds(&w.land, c) > 0.0);
        for _ in 0..240 {
            wild::regrow(&mut w.land);
        }
        assert!(w.land.wild.as_ref().unwrap().stock[c][wild::BIG] < 0.9);
        herd_stage(&mut w);
        assert!(w.sim(m[0]).herding > 0.0 && w.sim(m[0]).working_month() < free);
        assert_eq!(w.sim(m[1]).herding, 0.0);
    }

    #[test]
    fn the_hungry_spare_a_small_herd_until_they_starve() {
        let (mut w, m) = world();
        let start = KINDS[0].start;
        let mut killed = |n: f32, debt: f32| {
            w.sim_mut(m[0]).herd[0] = n;
            w.sim_mut(m[0]).starvation = debt;
            let got = produce(&mut w, &m)[0];
            assert!((got - (n - w.sim(m[0]).herd[0]) * KINDS[0].meat).abs() < 1e-3);
            n - w.sim(m[0]).herd[0]
        };
        assert!(killed(2.0 * start, 0.2) < 0.5, "bears it");
        assert!(killed(1000.0, 0.2) > 1.0, "plenty to spare");
        assert_eq!(killed(start, 0.99), 0.0, "breeding stock is kept");
        assert!(killed(start, 1.5) > 1.0, "starving");
    }

    #[test]
    fn with_breeding_stock_the_hungry_keep_what_their_herd_breeds_from() {
        let (mut w, m) = world();
        w.cfg.breeding_stock = true;
        let start = KINDS[0].start;
        let left = |w: &mut World, n: f32, debt: f32| {
            w.sim_mut(m[0]).herd[0] = n;
            w.sim_mut(m[0]).starvation = debt;
            produce(w, &m);
            w.sim(m[0]).herd[0]
        };
        assert_eq!(left(&mut w, start, 1.5), start, "starving, they still keep the few a herd starts with");
        assert!(left(&mut w, 3.0 * start, 1.5) >= start);
        let house = farm::household(&w, m[0]).unwrap();
        let wanted = Wishes::of(&w, &house).herd(0, pressure(&w, w.sim(m[0]).camp, 0));
        let keep = (BREEDERS * wanted).max(start);
        assert!(left(&mut w, keep, 0.99) >= keep - 1e-3, "hungry, they eat none of the breeding stock");
        w.cfg.breeding_stock = false;
        assert!(left(&mut w, start, 1.5) < start, "without it, the starving eat their herd");
    }

    #[test]
    fn a_tended_herd_gives_milk_while_there_is_pasture() {
        let (mut w, m) = world();
        let most = all_pasture(&w);
        let mut milked = |n: f32, tended: bool| {
            let before = w.stats.milk[0];
            for &id in &m {
                (w.sim_mut(id).herd, w.sim_mut(id).herding, w.sim_mut(id).starvation) = ([0.0; SPECIES], 0.0, -1.0);
            }
            w.sim_mut(m[0]).herd[0] = n;
            graze(&mut w);
            if tended {
                herd_stage(&mut w);
            }
            let got = produce(&mut w, &m)[0];
            assert!(got >= (w.stats.milk[0] - before) as f32 - 1e-3, "it is part of what they bring home");
            (w.stats.milk[0] - before) as f32 / n
        };
        let good = milked(20.0, true);
        assert!(good > 0.5 * KINDS[0].milk, "{good}");
        assert_eq!(milked(20.0, false), 0.0, "nobody milks them");
        assert!(milked(1.5 * most, true) == 0.0, "no pasture, no milk");
    }

    #[test]
    fn those_who_can_drink_milk_get_more_out_of_a_herd() {
        let (mut w, m) = world();
        w.cfg.lactase = true;
        let mut got = |copies: [bool; 2], n: f32| {
            for &id in &m {
                (w.sim_mut(id).herd, w.sim_mut(id).herding, w.sim_mut(id).starvation) = ([0.0; SPECIES], 0.0, -1.0);
            }
            w.sim_mut(m[0]).lactase = copies;
            w.sim_mut(m[0]).herd[0] = n;
            graze(&mut w);
            herd_stage(&mut w);
            let before = (w.stats.milk[0], w.stats.fresh_milk);
            let pays = payoff(&w, &m[..1], 0, 0.3);
            produce(&mut w, &m);
            (w.stats.milk[0] - before.0, w.stats.fresh_milk - before.1, pays)
        };
        let (cheese, one, two) = (got([false; 2], 20.0), got([true, false], 20.0), got([true; 2], 20.0));
        assert_eq!(cheese.1, 0.0);
        assert!((one.0 / cheese.0 - 1.4).abs() < 0.01, "{one:?} {cheese:?}");
        assert!((one.0 / two.0 - 1.0).abs() < 0.01, "one copy is enough");
        assert!(one.2 > cheese.2, "herding pays them more");
        w.cfg.lactase = false;
        w.sim_mut(m[0]).lactase = [true; 2];
        assert_eq!(drinkers(&w, &m), 0.0);
    }

    #[test]
    fn children_get_one_copy_of_the_lactase_gene_from_each_parent() {
        let (mut w, m) = world();
        let genome = w.sim(m[0]).genome.clone();
        w.sim_mut(m[0]).lactase = [true; 2];
        w.sim_mut(m[1]).lactase = [false; 2];
        let mut child = |a, b| {
            let c = w.add_sim(genome.clone(), Some(a), Some(b), 0);
            w.tribe.members.push(c);
            c
        };
        let c = child(m[0], m[1]);
        let grandchildren: Vec<_> = (0..400).map(|_| child(c, m[1])).collect();
        assert_eq!(w.sim(c).lactase, [true, false]);
        let share = crate::genes::carriers(grandchildren.iter().map(|&g| w.sim(g)));
        assert!((share - 0.5).abs() < 0.1, "{share}");
    }

    #[test]
    fn herds_pass_to_heirs_children_and_those_left_behind() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).children = vec![m[1]];
        w.sim_mut(m[1]).mother = Some(m[0]);
        w.sim_mut(m[0]).herd = [100.0, 0.0, 0.0];
        set_up_house(&mut w, m[1]);
        assert_eq!((w.sim(m[0]).herd[0], w.sim(m[1]).herd[0]), (75.0, 25.0));
        w.kill(m[0], crate::sim::DeathCause::OldAge);
        inherit(&mut w, m[0]);
        assert_eq!((w.sim(m[0]).herd[0], w.sim(m[1]).herd[0]), (0.0, 100.0));
        w.sim_mut(m[1]).children = vec![m[2]];
        w.activate(0);
        leave_behind(&mut w, 0, m[1]);
        assert_eq!((w.sim(m[1]).herd[0], w.sim(m[2]).herd[0]), (0.0, 100.0));
    }

    #[test]
    fn herds_do_better_on_pasture_nobody_else_grazes() {
        let (mut w, m) = world();
        w.cfg.camps = true;
        w.tribe.cells = (0..16).collect();
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        w.land.grazed.fill(0.0);
        w.sim_mut(m[0]).herd = [100.0, 0.0, 0.0];
        let herd = kept_by(&w, &m);
        // Its own grazing around camp 0 is no reason to leave...
        let (_, own) = taken(&w, &herd, 0, 0);
        for c in taken(&w, &herd, 0, 0).0 {
            w.land.grazed[c] = own;
        }
        let from = |w: &World, to: usize| Grazing::from(w, &herd, 0).prospect(w, to);
        let stay = from(&w, 0);
        let alone = herd[0] * yields(0, own);
        assert!((stay / alone - 1.0).abs() < 0.03, "{stay} {alone}");
        // ...but that of others is.
        w.land.grazed[0] += 3.0;
        assert!(from(&w, 0) < 0.5 * stay && from(&w, 15) > 0.9 * stay);
        let before = w.land.grazed[15];
        move_along(&mut w, &herd, 0, 15);
        assert!(w.land.grazed[15] > before && (w.land.grazed[0] - 3.0).abs() < 1e-4);
    }

    #[test]
    fn grazed_grass_wears_down_and_comes_back() {
        let (mut w, m) = world();
        let c = w.tribe.cells[0];
        let months = |w: &mut World, n: usize| {
            (0..n).for_each(|_| graze(w));
            w.land.grass[c]
        };
        w.sim_mut(m[0]).herd[0] = 0.4 * all_pasture(&w);
        let before = pressure(&w, camp::NO_CAMP, 0);
        let worn = months(&mut w, 24);
        assert!((0.4..0.8).contains(&worn), "{worn}");
        assert!(pressure(&w, camp::NO_CAMP, 0) > before + 0.4, "worn ground feeds fewer");
        w.sim_mut(m[0]).herd[0] = 0.0;
        assert!(months(&mut w, 24) > 0.9, "left alone, it recovers");
    }

    #[test]
    fn rich_ground_stays_green_when_poor_ground_dries_out() {
        let (mut w, _) = world();
        w.land.fertility.set(0, 0.6);
        w.land.fertility.set(1, 1.4);
        let year = |c: usize| (0..12).map(|m| w.land.grass_season(c, m)).collect::<Vec<_>>();
        let (poor, rich) = (year(0), year(1));
        let least = |x: &[f32]| x.iter().copied().fold(f32::MAX, f32::min);
        assert!(least(&poor) < 0.3 && least(&rich) > 0.6);
        assert!((poor.iter().sum::<f32>() - 12.0).abs() < 1e-3, "it is as much over the year");
    }

    #[test]
    fn raiders_drive_off_what_they_can_handle_and_share_it_with_other_herders() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd = [1000.0, 0.0, 0.0];
        w.sim_mut(m[2]).knows = 0;
        let driven = plunder(&mut w, &m[..1], &m[1..], m[1], 0.5);
        assert!((meat(&driven) - 3.0 * DRIVE).abs() < 1e-3);
        assert!((w.sim(m[0]).herd[0] + driven[0] - 1000.0).abs() < 1e-2);
        assert_eq!(w.sim(m[2]).herd[0], 0.0, "doesn't know how to keep them");
        assert!((w.sim(m[1]).herd[0] + w.sim(m[3]).herd[0] - driven[0]).abs() < 1e-3 && w.sim(m[3]).herd[0] > 0.0);
        // Never more than their share of a small herd.
        w.sim_mut(m[0]).herd = [20.0, 0.0, 0.0];
        assert!((plunder(&mut w, &m[..1], &m[1..], m[1], 0.5)[0] - 10.0).abs() < 1e-3);
    }

    #[test]
    fn someone_killed_this_month_slaughters_nothing() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd = [50.0, 0.0, 0.0];
        w.kill(m[0], crate::sim::DeathCause::OldAge);
        assert_eq!(produce(&mut w, &m), vec![0.0; 4]);
    }

    #[test]
    fn a_run_is_the_same_with_and_without_herding_until_someone_invents_it() {
        let run = |husbandry: bool| {
            let (w, _) = world();
            let cfg = Config { husbandry, starting_population: 20, capacity: 200.0, ..w.cfg.clone() };
            let mut w = World::new(cfg, 7);
            let mut seen = Vec::new();
            while w.stats.inventions[Tech::Husbandry as usize] == 0 && w.month < 1200 {
                seen.push((w.population().count(), w.stats.foraged));
                w.step_month();
            }
            seen
        };
        let (with, without) = (run(true), run(false));
        assert!(with.len() > 12);
        assert_eq!(with[..], without[..with.len()]);
    }

    #[test]
    fn sheep_give_wool_and_cattle_do_not() {
        let shorn = |herd: Herd| {
            let (mut w, m) = world();
            w.sim_mut(m[0]).herd = herd;
            (0..12).for_each(|_| tend(&mut w, &[m[0]]));
            w.sim(m[0]).wool
        };
        assert!((1.0..2.0).contains(&shorn([30.0, 0.0, 0.0])), "{}", shorn([30.0, 0.0, 0.0]));
        assert_eq!(shorn([0.0, 5.0, 0.0]), 0.0);
    }

    #[test]
    fn plenty_of_grass_does_not_keep_the_hungry_from_a_herd_bigger_than_they_wish_for() {
        let (mut w, m) = world();
        (w.cfg.crowded_herds, w.cfg.breeding_stock) = (true, true);
        let house = farm::household(&w, m[0]).unwrap();
        w.sim_mut(m[0]).herd[0] = 1.0;
        graze(&mut w);
        let p = pressure(&w, w.sim(m[0]).camp, 0);
        let wished = Wishes::of(&w, &house).herd(0, p);
        let n = 1.5 * wished.max(KINDS[0].start);
        assert!(p > 0.0 && BREEDERS * n / p > n, "the grass would feed twice as many: {p}");
        w.sim_mut(m[0]).herd[0] = n;
        w.sim_mut(m[0]).starvation = 0.99;
        produce(&mut w, &m);
        assert!(w.sim(m[0]).herd[0] < n - 1.0, "{} of {n}", w.sim(m[0]).herd[0]);
    }

    #[test]
    fn on_overgrazed_ground_a_herd_is_culled_to_what_the_grass_feeds() {
        for on in [false, true] {
            let (mut w, m) = world();
            w.cfg.crowded_herds = on;
            m[1..].iter().for_each(|&id| w.sim_mut(id).knows = 0);
            let n = 3.0 * all_pasture(&w);
            w.sim_mut(m[0]).herd[0] = n;
            graze(&mut w);
            let p = pressure(&w, w.sim(m[0]).camp, 0);
            assert!(p > 2.0, "{p}");
            w.sim_mut(m[0]).starvation = -1.0;
            produce(&mut w, &[m[0]]);
            let left = w.sim(m[0]).herd[0];
            // Without, they cull toward a last few; with, toward what the grass feeds.
            let toward = if on { n / p } else { 0.0 };
            let expected = n - (n - toward) / CULL;
            assert!((left - expected).abs() < 0.01 * n, "{on}: {left} against {expected}");
        }
    }

    #[test]
    fn nobody_starts_a_herd_where_the_grass_is_mostly_eaten() {
        for on in [false, true] {
            let (mut w, m) = world();
            w.cfg.crowded_herds = on;
            // A neighbour's goats eat most of the pasture.
            w.sim_mut(m[1]).herd[0] = 0.8 * all_pasture(&w) / KINDS[0].feed;
            graze(&mut w);
            let camp = w.sim(m[0]).camp;
            let p = pressure(&w, camp, 0);
            assert!(p > CROWDED && p < 1.0, "{p}");
            w.sim_mut(m[0]).brought = 0.3;
            assert!(payoff(&w, &[m[0]], 0, p) > WORTHWHILE);
            let fresh = w.herd_rng.clone();
            for _ in 0..600 {
                start(&mut w, &[m[0]], &[m[1]]);
            }
            assert_eq!(w.sim(m[0]).herd[0] + w.sim(m[0]).herd[CATTLE] > 0.0, !on);
            assert_eq!(w.herd_rng == fresh, on);
        }
    }
}
