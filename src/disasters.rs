//! Long droughts, floods, sunless years, earthquakes and wildfires.
//!
//! Weather by itself is good one year and poor the next (see `land`). What is here is
//! rare and large. A **drought** settles over several regions for 5 to 30 years, worse in
//! some of them than in others. Rivers run low as it lasts, so ditches help less and less
//! against it. A **volcanic winter** spoils the harvest everywhere for up to three years,
//! the first the worst. **Floods** come down rivers in wet years, **wildfires** cross dry
//! woods and grass, and **earthquakes** strike mostly in and near the hills.
//!
//! None of it decides what people do next. Hunger, empty stores and ruined walls do
//! that, by way of everything else there is. Only two things are added: a people that was
//! struck puts more by for a generation, and is quicker to listen to a prophet.

use crate::earthworks;
use crate::homes;
use crate::camp::NO_CAMP;
use crate::land::{Land, NO_OWNER, Terrain};
use crate::sim::{DeathCause, Sim, SimId};
use crate::world::{ChronicleKind, Tribe, World, people};
use rand::Rng;

/// Yearly chance that a long drought begins, how many years it lasts, how far it reaches,
/// next to the width of the map, and what share of what grows it takes in its middle in an
/// ordinary year of it.
const DROUGHTS: f64 = 0.005;
const LASTS: [u32; 2] = [5, 30];
const REACH: [f32; 2] = [0.22, 0.45];
const DEPTH: [f32; 2] = [0.35, 0.65];
/// How much worse or better one year of it is than another.
const YEARS: [f32; 2] = [0.55, 1.25];
/// What always grows, next to an average year.
const LEAST: f32 = 0.12;
/// How much of what rivers bring is gone after a year in which everything withers, and
/// the share of it that is still missing a year after the rains come back.
const RUNS_LOW: f32 = 0.22;
const STILL_LOW: f32 = 0.5;
/// How bad a drought must be where a people lives for it to be caught in it.
const CAUGHT: f32 = 0.2;
/// How many parcels away open land may lie, where it is less than half as bad, for them
/// to have somewhere to go.
const NEAR: usize = 4;

/// Yearly chance of a volcanic winter, what share of what grows it takes, and what is left
/// of that in each year of it.
const WINTERS: f64 = 0.002;
const DIMS: [f32; 2] = [0.35, 0.6];
const FADES: [f32; 3] = [1.0, 0.5, 0.25];

/// Monthly chance that a river floods a parcel in the wettest year, and that it floods the
/// next one along it.
const FLOODS: f64 = 0.004;
const DOWNRIVER: f64 = 0.6;
/// How good a year is before rivers rise, and the wettest.
const WET: f32 = 1.1;
const WETTEST: f32 = 1.8;
/// Under this strength a flood does fields good in the end: how much fresher the silt
/// makes their soil.
const MODERATE: f32 = 0.5;
const SILT: f32 = 0.25;

/// Monthly chance that a parcel of dry woods or grass catches fire in the driest year, and
/// that the fire takes the next one.
const FIRES: f64 = 0.0012;
const CATCHES: f32 = 0.55;
/// How poor a year is before anything burns, and the driest.
const DRY: f32 = 0.75;
const DRIEST: f32 = 0.3;
/// What a river leaves of the chance that fire crosses it, and next to grass, how well
/// woods burn.
const FIREBREAK: f32 = 0.3;
const WOODS: f32 = 1.4;

/// Monthly chance of an earthquake somewhere, and how far one is felt, in parcels: the
/// weakest, and how much further the strongest is.
const QUAKES: f64 = 1.0 / (12.0 * 110.0);
const FELT: [f32; 2] = [1.5, 4.5];
/// How much likelier the ground is to shake in mountains and hills than elsewhere.
const FAULTS: [f32; 2] = [12.0, 6.0];
/// Chance that someone under the ruins of a camp, a village and a town dies where it is
/// felt most, and that a miner does.
const BURIED: [f32; 3] = [0.002, 0.04, 0.12];
const MINERS: f32 = 0.3;

/// Share of what they remember that a people keeps from month to month: half of it is
/// gone after twenty years.
const REMEMBERS: f32 = 0.9971;
/// How much more a people that remembers the worst keeps for lean times, and how much
/// more it sows than it needs.
const PUTS_BY: f32 = 1.0;
const SOWS: f32 = 0.25;
/// Months of food kept back beyond the next harvest, on top of the usual.
const KEEPS_BACK: f32 = 2.0;
/// Months for which people wonder what they did wrong, and how much likelier it is that
/// someone tells them.
const SHAKEN: u32 = 24;
const PROPHETS: f32 = 3.0;
/// Months a disaster stays on the map.
const SHOWN: u32 = 12;

/// A kind of disaster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Drought,
    Winter,
    Flood,
    Fire,
    Quake,
}

pub const KINDS: usize = 5;

impl Kind {
    pub const ALL: [Kind; KINDS] = [Kind::Drought, Kind::Winter, Kind::Flood, Kind::Fire, Kind::Quake];

    pub fn name(self) -> &'static str {
        ["droughts", "sunless years", "floods", "wildfires", "earthquakes"][self as usize]
    }
}

/// A people that was caught in a drought, as it was when that began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caught {
    pub tribe: u32,
    pub heads: u32,
    /// Whether it had more put by for each than people had on average, and whether there
    /// was open land near where it was less than half as bad.
    pub stores: bool,
    pub elsewhere: bool,
}

/// A long drought.
#[derive(Clone, Debug, PartialEq)]
pub struct Drought {
    pub centre: usize,
    pub radius: f32,
    pub depth: f32,
    pub since: u32,
    pub until: u32,
    /// How bad this year of it is, next to an ordinary one.
    pub year: f32,
    pub caught: Vec<Caught>,
}

impl Drought {
    /// Share of what grows on a parcel that it takes this year.
    pub fn at(&self, land: &Land, c: usize) -> f32 {
        let far = land.gap(&[self.centre], &[c]) / self.radius;
        (self.depth * self.year * (1.0 - far * far)).clamp(0.0, 0.95)
    }
}

/// Something that struck lately, for the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub kind: Kind,
    pub month: u32,
    pub cells: Vec<u32>,
    pub strength: f32,
}

/// What hangs over the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skies {
    pub droughts: Vec<Drought>,
    /// The year the sun went dim in, and how much of what grows that took.
    pub winter: Option<(u32, f32)>,
    pub events: Vec<Event>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times each kind struck, by `Kind`, those in which it struck people, and how many
    /// it killed there and then.
    pub struck: [u32; KINDS],
    pub on_people: [u32; KINDS],
    pub dead: [u32; KINDS],
    /// Years that droughts lasted.
    pub dry_years: u32,
    /// Food in stores, plots of standing crops and animals lost, and bridges.
    pub food: f64,
    pub plots: f64,
    pub animals: f64,
    pub bridges: u32,
    /// Peoples caught in a drought, by whether they had more put by than most and
    /// whether they had anywhere to go, those of them still there at its end, and the sum of their
    /// numbers then next to before.
    pub caught: [[u32; 2]; 2],
    pub lasted: [[u32; 2]; 2],
    pub left: [[f64; 2]; 2],
    /// Prophets who were heard after a disaster.
    pub prophets: u32,
}

/// Harm done on one parcel: shares lost of what is there, and each person's chance of
/// dying.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Blow {
    cell: usize,
    crops: f32,
    stores: f32,
    /// Whether water gets into pits.
    wet: bool,
    herds: f32,
    death: f32,
    /// How much of what is wrong with the soil it puts right.
    silt: f32,
}

/// What one people lost to a disaster.
#[derive(Clone, Copy, Debug, Default)]
struct Loss {
    tribe: u32,
    dead: u32,
    /// Those who live where it struck, and the plots under crops there and all told.
    there: u32,
    plots: f32,
    sown: f32,
    /// Food lost.
    food: f32,
}

/// Something between two bounds, by an even draw.
fn between(world: &mut World, [least, most]: [f32; 2]) -> f32 {
    world.disasters_rng.gen_range(least..=most)
}

/// How much more than usual the active tribe keeps for lean times.
pub(crate) fn caution(world: &World) -> f32 {
    if world.cfg.disasters { 1.0 + PUTS_BY * world.tribe.memory } else { 1.0 }
}

/// How much more than usual it sows.
pub(crate) fn sows(world: &World) -> f32 {
    if world.cfg.disasters { 1.0 + SOWS * world.tribe.memory } else { 1.0 }
}

/// Months of grain it keeps back beyond the usual.
pub(crate) fn keeps_back(world: &World) -> u32 {
    if world.cfg.disasters { (KEEPS_BACK * world.tribe.memory).round() as u32 } else { 0 }
}

/// How much likelier the active tribe is to hear a prophet out, if it was struck lately.
pub(crate) fn shaken(world: &World) -> Option<f32> {
    (world.cfg.disasters && world.month < world.tribe.shaken_until).then_some(PROPHETS)
}

/// Share of the harm a dry year does that ditches can't keep from the fields on a parcel,
/// next to all that they keep off in an ordinary dry year.
pub(crate) fn unwatered(land: &Land, c: usize) -> f32 {
    // They are no help against the cold.
    if land.dim > 0.0 { 1.0 } else { land.river_low[c] }
}

/// This year's weather is in. Droughts and sunless years are laid over it.
pub(crate) fn new_year(world: &mut World) {
    if !world.cfg.disasters {
        return;
    }
    let month = world.month;
    let (over, on): (Vec<Drought>, Vec<Drought>) = std::mem::take(&mut world.skies.droughts).into_iter().partition(|d| d.until <= month);
    world.skies.droughts = on;
    for d in over {
        rains_return(world, d);
    }
    if world.disasters_rng.gen_bool(DROUGHTS) {
        let dry: Vec<usize> = (0..world.land.len()).filter(|&c| !world.land.is_sea(c)).collect();
        if !dry.is_empty() {
            let centre = dry[world.disasters_rng.gen_range(0..dry.len() as u64) as usize];
            let years = world.disasters_rng.gen_range(LASTS[0]..=LASTS[1]);
            let (reach, depth) = (between(world, REACH), between(world, DEPTH));
            begin(world, centre, reach * world.land.side as f32, depth, years);
        }
    }
    if world.skies.winter.is_none_or(|(since, _)| month >= since + 12 * FADES.len() as u32) {
        world.skies.winter = None;
        if world.disasters_rng.gen_bool(WINTERS) {
            let strength = between(world, DIMS);
            erupt(world, strength);
        }
    }
    for i in 0..world.skies.droughts.len() {
        world.skies.droughts[i].year = between(world, YEARS);
        world.stats.disasters.dry_years += 1;
    }
    wither(world);
    remember_hunger(world);
}

/// A drought begins.
fn begin(world: &mut World, centre: usize, radius: f32, depth: f32, years: u32) {
    let month = world.month;
    let mut d = Drought { centre, radius: radius.max(1.0), depth, since: month, until: month + 12 * years, year: 1.0, caught: Vec::new() };
    d.caught = caught(world, &d);
    world.stats.disasters.struck[Kind::Drought as usize] += 1;
    if !d.caught.is_empty() {
        world.stats.disasters.on_people[Kind::Drought as usize] += 1;
        let ids: Vec<u32> = d.caught.iter().map(|c| c.tribe).collect();
        world.chronicle(ChronicleKind::Sickness, 2, ids[0], format!("The rains failed over the land of {}", those(&ids)));
    }
    world.skies.droughts.push(d);
}

/// The sun goes dim.
fn erupt(world: &mut World, strength: f32) {
    world.skies.winter = Some((world.month, strength));
    let tally = &mut world.stats.disasters;
    tally.struck[Kind::Winter as usize] += 1;
    let Some(most) = world.tribes.iter().filter(|t| !t.members.is_empty() && t.outcast.is_none()).max_by_key(|t| (t.members.len(), std::cmp::Reverse(t.id))) else { return };
    let id = most.id;
    tally.on_people[Kind::Winter as usize] += 1;
    world.chronicle(ChronicleKind::Sickness, 3, id, "The sun went dim behind a haze, and there was no summer anywhere".into());
}

/// How bad all droughts together are on a parcel this year.
pub fn dryness(world: &World, c: usize) -> f32 {
    1.0 - world.skies.droughts.iter().map(|d| 1.0 - d.at(&world.land, c)).product::<f32>()
}

/// Lay droughts and a dim sun over this year's weather.
fn wither(world: &mut World) {
    let month = world.month;
    let dim = world.skies.winter.map_or(0.0, |(since, strength)| FADES.get(((month - since) / 12) as usize).map_or(0.0, |f| f * strength));
    world.land.dim = dim;
    for c in 0..world.land.len() {
        let dry = dryness(world, c);
        let land = &mut world.land;
        land.river_low[c] = if dry > 0.0 { (land.river_low[c] + RUNS_LOW * dry / DEPTH[1]).min(1.0) } else { land.river_low[c] * STILL_LOW };
        let left = (1.0 - dry) * (1.0 - dim);
        if left < 1.0 {
            land.weather[c] = (land.weather[c] * left).max(LEAST.min(land.weather[c]));
        }
    }
}

/// How bad a drought is across a people's land.
fn across(land: &Land, d: &Drought, cells: &[usize]) -> f32 {
    cells.iter().map(|&c| d.at(land, c)).sum::<f32>() / cells.len().max(1) as f32
}

/// The peoples a drought finds in its way, the largest first.
fn caught(world: &World, d: &Drought) -> Vec<Caught> {
    let land = &world.land;
    let put_by = |s: &Sim| s.store.max(0.0) + s.grain;
    let usual = world.population().map(put_by).sum::<f32>() / world.population().count().max(1) as f32;
    let mut all: Vec<Caught> = world
        .tribes
        .iter()
        .filter(|t| t.outcast.is_none() && !t.members.is_empty() && across(land, d, &t.cells) >= CAUGHT)
        .map(|t| {
            let (mut heads, mut food) = (0u32, 0.0f32);
            for s in t.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_born()) {
                heads += 1;
                food += put_by(s);
            }
            let bad = across(land, d, &t.cells);
            let better = |c: usize| !land.is_sea(c) && land.owner[c] == NO_OWNER && d.at(land, c) < bad / 2.0;
            let elsewhere = (0..land.len()).any(|c| better(c) && t.cells.iter().any(|&x| land.distance(x, c) <= NEAR));
            Caught { tribe: t.id, heads, stores: food > usual * heads as f32, elsewhere }
        })
        .filter(|c| c.heads > 0)
        .collect();
    all.sort_by_key(|c| (std::cmp::Reverse(c.heads), c.tribe));
    all
}

/// The end of a drought: who is still there?
fn rains_return(world: &mut World, d: Drought) {
    let mut there: Vec<u32> = Vec::new();
    for c in &d.caught {
        let now = world.tribes.iter().find(|t| t.id == c.tribe).map_or(0, |t| t.members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_born()).count());
        let (i, j) = (c.stores as usize, c.elsewhere as usize);
        let tally = &mut world.stats.disasters;
        tally.caught[i][j] += 1;
        tally.lasted[i][j] += (now > 0) as u32;
        tally.left[i][j] += now as f64 / c.heads as f64;
        if now > 0 {
            there.push(c.tribe);
        }
    }
    let Some(first) = d.caught.first() else { return };
    let years = (d.until - d.since) / 12;
    let gone = d.caught.len() - there.len();
    let tail = match (gone, there.len()) {
        (0, _) => String::new(),
        (_, 0) => ". None of the peoples it had found there were left".into(),
        (n, _) => format!(". {n} of the {} peoples it had found there {} gone", d.caught.len(), if n == 1 { "was" } else { "were" }),
    };
    let named = if there.is_empty() { first.tribe } else { there[0] };
    let whose = if there.is_empty() { d.caught.iter().map(|c| c.tribe).collect() } else { there };
    let rank = if years >= 10 { 3 } else { 2 };
    world.chronicle(ChronicleKind::Sickness, rank, named, format!("After {years} years of drought it rained again over the land of {}{tail}", those(&whose)));
}

/// A few peoples by name.
fn those(tribes: &[u32]) -> String {
    let mut names: Vec<String> = tribes.iter().take(3).map(|&t| format!("the {}", people(t))).collect();
    if tribes.len() > 3 {
        names.push("others".into());
    }
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// Everyone who lives through a bad year of it remembers.
fn remember_hunger(world: &mut World) {
    let hit: Vec<f32> = world
        .tribes
        .iter()
        .map(|t| {
            let dry = t.cells.iter().map(|&c| dryness(world, c)).sum::<f32>() / t.cells.len().max(1) as f32;
            1.0 - (1.0 - dry) * (1.0 - world.land.dim)
        })
        .collect();
    for (t, hit) in hit.into_iter().enumerate() {
        if hit >= CAUGHT {
            struck(world, t, 1.6 * hit);
        }
    }
}

/// A people was struck this hard, 0 to 1.
fn struck(world: &mut World, t: usize, hard: f32) {
    let until = world.month + SHAKEN;
    let t = &mut world.tribes[t];
    t.memory = t.memory.max(hard.min(1.0));
    t.shaken_until = until;
}

/// A month of floods, fires and earthquakes, everywhere.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.disasters {
        return;
    }
    let month = world.month;
    world.skies.events.retain(|e| month - e.month < SHOWN);
    for t in &mut world.tribes {
        t.memory *= REMEMBERS;
    }
    for c in 0..world.land.len() {
        let wet = ((world.land.weather[c] - WET) / (WETTEST - WET)).clamp(0.0, 1.0);
        if wet > 0.0 && world.land.has_river(c) && world.disasters_rng.gen_bool(FLOODS * wet as f64) {
            let strength = (0.2 + 0.4 * wet + between(world, [0.0, 0.4])).min(1.0);
            flood(world, c, strength);
        }
        let burns = burns(&world.land, c);
        if burns > 0.0 && world.disasters_rng.gen_bool(FIRES * burns.min(1.0) as f64) {
            wildfire(world, c);
        }
    }
    if world.disasters_rng.gen_bool(QUAKES) {
        // Weak ones are many, strong ones few.
        let luck = between(world, [0.0, 1.0]);
        if let Some(centre) = fault(world) {
            quake(world, centre, 0.25 + 0.75 * luck * luck);
        }
    }
}

/// Where the ground gives: mostly in the mountains and hills.
fn fault(world: &mut World) -> Option<usize> {
    let lies = |t: &Terrain| match t {
        Terrain::Sea => 0.0,
        Terrain::Mountain => FAULTS[0],
        Terrain::Hills => FAULTS[1],
        _ => 1.0,
    };
    let weights: Vec<f32> = world.land.terrain.iter().map(lies).collect();
    let mut at = world.disasters_rng.gen_range(0.0..1.0f32) * weights.iter().sum::<f32>();
    weights.iter().position(|w| {
        at -= w;
        at < 0.0
    })
}

/// How well a parcel burns this year: 0 where it doesn't, about 1 for grass in the driest.
fn burns(land: &Land, c: usize) -> f32 {
    let fuel = match land.terrain[c] {
        Terrain::Forest => WOODS,
        Terrain::Plains => 1.0,
        _ => return 0.0,
    };
    // Nothing is left to burn where it has burned lately.
    if land.burned[c] > 0 { 0.0 } else { fuel * ((DRY - land.weather[c]) / (DRY - DRIEST)).clamp(0.0, 1.0) }
}

/// Parcels next to each other that something spreads to from the first, by its chance of
/// getting from one to the next.
fn spread(world: &mut World, from: usize, chance: impl Fn(&Land, usize, usize) -> f64) -> Vec<usize> {
    let (mut hit, mut i) = (vec![from], 0);
    while let Some(&c) = hit.get(i) {
        i += 1;
        for n in world.land.neighbours(c) {
            let p = chance(&world.land, c, n).clamp(0.0, 1.0);
            if p > 0.0 && !hit.contains(&n) && world.disasters_rng.gen_bool(p) {
                hit.push(n);
            }
        }
    }
    hit
}

/// A river rises over a parcel, this high from 0 to 1, and over others along it.
fn flood(world: &mut World, from: usize, strength: f32) {
    let cells = spread(world, from, |land, _, n| {
        // Water only gets where there is a river to bring it.
        let wet = ((land.weather[n] - 0.9) / (WETTEST - 0.9)).clamp(0.0, 1.0) as f64;
        if land.has_river(n) { DOWNRIVER * strength as f64 * wet.sqrt() } else { 0.0 }
    });
    let silt = if strength < MODERATE { SILT } else { 0.0 };
    let blows: Vec<Blow> = cells
        .iter()
        .map(|&cell| Blow { cell, crops: 0.9 * strength, stores: 0.5 * strength * strength, wet: true, herds: 0.25 * strength, death: 0.05 * strength * strength * strength, silt })
        .collect();
    for &c in &cells {
        world.land.mill[c] *= 1.0 - 0.6 * strength;
        world.land.fort[c] *= 1.0 - 0.2 * strength;
        world.land.filth[c] *= 1.0 - 0.5 * strength;
    }
    bridges_fall(world, &cells, |_| 0.7 * strength);
    let losses = strike(world, Kind::Flood, &blows);
    tell(world, Kind::Flood, &losses, strength);
    note(world, Kind::Flood, cells, strength);
}

/// Dry woods or grass catch fire, and it spreads with the drought.
fn wildfire(world: &mut World, from: usize) {
    let cells = spread(world, from, |land, c, n| {
        let river = if land.crosses_river(c, n) { FIREBREAK } else { 1.0 };
        (CATCHES * burns(land, n) * river) as f64
    });
    let mut blows = Vec::new();
    for &cell in &cells {
        crate::wild::apply_burn(&mut world.land, cell);
        world.land.fort[cell] = (world.land.fort[cell] - 0.5).max(0.0);
        blows.push(Blow { cell, crops: 0.8, stores: 0.25, wet: false, herds: 0.1, death: 0.01, silt: 0.0 });
    }
    let losses = strike(world, Kind::Fire, &blows);
    let strength = (cells.len() as f32 / 12.0).min(1.0);
    tell(world, Kind::Fire, &losses, strength);
    note(world, Kind::Fire, cells, strength);
}

/// The ground shakes, this hard from 0 to 1, most where it starts.
fn quake(world: &mut World, centre: usize, strength: f32) {
    let reach = FELT[0] + FELT[1] * strength;
    let felt = |land: &Land, c: usize| strength * (1.0 - land.gap(&[centre], &[c]) / reach).max(0.0);
    let cells: Vec<usize> = (0..world.land.len()).filter(|&c| !world.land.is_sea(c) && felt(&world.land, c) > 0.05).collect();
    let hard: Vec<f32> = cells.iter().map(|&c| felt(&world.land, c)).collect();
    let mut blows = Vec::new();
    for (&cell, &f) in cells.iter().zip(&hard) {
        let land = &mut world.land;
        land.fort[cell] *= 1.0 - 0.8 * f;
        land.wall[cell] *= 1.0 - 0.6 * f;
        land.sanitation[cell] *= 1.0 - 0.7 * f;
        land.mill[cell] *= 1.0 - 0.7 * f;
        earthworks::struck(land, cell, 0.3 * f, 0.6 * f);
        if let Some(m) = &mut land.monument[cell] {
            m.progress *= 1.0 - 0.7 * f;
        }
        // Shafts have to be dug all over again.
        for m in land.mines.iter_mut().filter(|m| m.cell == cell && m.rock) {
            m.depth *= 1.0 - 0.6 * f;
        }
        let tier = land.tier[cell];
        let built = [0.05, 0.2, 0.3][tier as usize];
        blows.push(Blow { cell, crops: 0.0, stores: built * f, wet: false, herds: 0.0, death: BURIED[tier as usize] * f, silt: 0.0 });
    }
    bridges_fall(world, &cells, |c| 0.8 * cells.iter().position(|&x| x == c).map_or(0.0, |i| hard[i]));
    let mut losses = strike(world, Kind::Quake, &blows);
    buried_in_mines(world, &blows, strength, &mut losses);
    tell(world, Kind::Quake, &losses, strength);
    note(world, Kind::Quake, cells, strength);
}

/// Those who were down a mine where the ground shook.
fn buried_in_mines(world: &mut World, blows: &[Blow], strength: f32, losses: &mut Vec<Loss>) {
    for i in 0..world.land.mines.len() {
        let m = &world.land.mines[i];
        let (cell, crew) = (m.cell, (m.miners + m.slaves) as usize);
        if !m.rock || crew == 0 || !blows.iter().any(|b| b.cell == cell) {
            continue;
        }
        // Whoever holds the ground sent them down: grown-ups who live nearest to it.
        let owner = world.land.owner[cell];
        let Some(t) = world.tribes.iter().find(|t| t.id == owner) else { continue };
        let mut near: Vec<(usize, SimId)> = t
            .members
            .iter()
            .map(|&id| world.sim(id))
            .filter(|s| s.alive && s.is_adult() && !s.sits_out)
            .map(|s| (home(t, s).map_or(usize::MAX, |c| world.land.distance(c, cell)), s.id))
            .collect();
        near.sort_unstable();
        for (_, id) in near.into_iter().take(crew) {
            if world.disasters_rng.gen_bool((MINERS * strength).min(1.0) as f64) {
                world.kill(id, DeathCause::Disaster);
                world.stats.disasters.dead[Kind::Quake as usize] += 1;
                match losses.iter_mut().find(|l| l.tribe == owner) {
                    Some(l) => l.dead += 1,
                    None => losses.push(Loss { tribe: owner, dead: 1, there: 1, ..Loss::default() }),
                }
            }
        }
    }
}

/// Bridges at the sides of these parcels may fall, each with the chance at the worse end.
fn bridges_fall(world: &mut World, cells: &[usize], chance: impl Fn(usize) -> f32) {
    for &c in cells {
        for n in world.land.neighbours(c) {
            // Each only once.
            if !world.land.has_bridge(c, n) || cells.contains(&n) && n < c {
                continue;
            }
            let p = chance(c).max(chance(n)).clamp(0.0, 1.0);
            if world.disasters_rng.gen_bool(p as f64) {
                world.land.set_bridge_edge(c, n, false);
                world.stats.disasters.bridges += 1;
            }
        }
    }
}

/// Where someone lives.
fn home(tribe: &Tribe, s: &Sim) -> Option<usize> {
    if s.camp != NO_CAMP { Some(s.camp) } else { tribe.cells.first().copied() }
}

/// People, food, crops and animals where a disaster strikes. Returns what each people
/// lost, those hit worst first.
fn strike(world: &mut World, kind: Kind, blows: &[Blow]) -> Vec<Loss> {
    let mut on: Vec<Option<Blow>> = vec![None; world.land.len()];
    for b in blows {
        on[b.cell] = Some(*b);
        if b.wet {
            earthworks::struck(&mut world.land, b.cell, b.crops, 0.2 * b.crops);
        }
        if b.silt > 0.0 {
            world.land.resting.change(b.cell, |old| old.iter_mut().for_each(|o| o.soil += b.silt * (1.0 - o.soil)));
        }
    }
    let mut losses: Vec<Loss> = Vec::new();
    for t in 0..world.tribes.len() {
        let mut loss = Loss { tribe: world.tribes[t].id, ..Loss::default() };
        let mut dead: Vec<SimId> = Vec::new();
        for i in 0..world.tribes[t].members.len() {
            let id = world.tribes[t].members[i];
            let s = world.sim(id);
            if !s.alive || !s.is_born() {
                continue;
            }
            let here = home(&world.tribes[t], s).and_then(|c| on[c]);
            let s = &mut world.sims[id as usize];
            for f in &mut s.fields {
                loss.sown += if f.sown.is_some() { f.plots as f32 } else { 0.0 };
                let Some(b) = on[f.cell] else { continue };
                if f.sown.is_some() {
                    loss.plots += b.crops * f.plots as f32;
                    f.density *= 1.0 - b.crops;
                }
                if let Some(soil) = &mut f.soil {
                    *soil += b.silt * (1.0 - *soil);
                }
            }
            for p in &mut s.pits {
                if on[p.cell as usize].is_some_and(|b| b.wet) {
                    let b = on[p.cell as usize].expect("just seen");
                    loss.food += b.crops * p.left;
                    (p.left, p.size) = (p.left * (1.0 - b.crops), p.size * (1.0 - b.crops));
                }
            }
            for b in blows {
                homes::struck(s, b.cell, b.stores);
            }
            let Some(b) = here else { continue };
            loss.there += 1;
            loss.food += b.stores * (s.store.max(0.0) + s.grain);
            s.grain *= 1.0 - b.stores;
            s.pots *= 1.0 - b.stores;
            if s.store > 0.0 {
                s.store *= 1.0 - b.stores;
            }
            for h in &mut s.herd {
                world.stats.disasters.animals += (*h * b.herds) as f64;
                *h *= 1.0 - b.herds;
            }
            if world.disasters_rng.gen_bool(b.death as f64) {
                dead.push(id);
            }
        }
        loss.dead = dead.len() as u32;
        for id in dead {
            world.kill(id, DeathCause::Disaster);
        }
        let heads = world.tribes[t].members.len().max(1) as f32;
        let hard = (loss.plots / loss.sown.max(6.0)).max(3.0 * loss.dead as f32 / heads).max(loss.food / heads / 4.0);
        if hard > 0.1 {
            struck(world, t, hard);
        }
        let tally = &mut world.stats.disasters;
        tally.dead[kind as usize] += loss.dead;
        tally.food += loss.food as f64;
        tally.plots += loss.plots as f64;
        if loss.there > 0 || loss.plots > 0.0 {
            losses.push(loss);
        }
    }
    losses.sort_by(|a, b| b.dead.cmp(&a.dead).then(b.plots.total_cmp(&a.plots)).then(b.there.cmp(&a.there)).then(a.tribe.cmp(&b.tribe)));
    let tally = &mut world.stats.disasters;
    tally.struck[kind as usize] += 1;
    tally.on_people[kind as usize] += !losses.is_empty() as u32;
    losses
}

/// Put it in the annals, if anyone was there to tell.
fn tell(world: &mut World, kind: Kind, losses: &[Loss], strength: f32) {
    let dead: u32 = losses.iter().map(|l| l.dead).sum();
    let plots: f32 = losses.iter().map(|l| l.plots).sum();
    let Some(worst) = losses.first() else { return };
    let ids: Vec<u32> = losses.iter().map(|l| l.tribe).collect();
    let whose = those(&ids);
    let what = match kind {
        Kind::Flood if strength < MODERATE => format!("The river spilled over the land of {whose} and left good soil behind"),
        Kind::Flood => format!("The river rose and swept over the land of {whose}"),
        Kind::Fire => format!("Wildfire crossed the land of {whose}"),
        _ if strength < MODERATE => format!("The ground shook under {whose}"),
        _ => format!("A great earthquake struck {whose}"),
    };
    let mut lost = Vec::new();
    if dead > 0 {
        lost.push(format!("killed {dead}"));
    }
    if plots >= 6.0 {
        lost.push(format!("took the crops of {plots:.0} plots"));
    }
    let tail = if lost.is_empty() { String::new() } else { format!(". It {}", lost.join(" and ")) };
    let rank = if dead >= 8 { 3 } else if dead >= 2 || plots >= 30.0 || strength >= 0.75 && kind == Kind::Quake { 2 } else { 1 };
    world.chronicle(ChronicleKind::Sickness, rank, worst.tribe, format!("{what}{tail}"));
}

/// Remember where something struck, for the map.
fn note(world: &mut World, kind: Kind, cells: Vec<usize>, strength: f32) {
    let month = world.month;
    world.skies.events.push(Event { kind, month, cells: cells.into_iter().map(|c| c as u32).collect(), strength });
}

/// How bad drought and a dim sun are this year over all land, disasters so far, those
/// they killed there and then, and how well the living remember one.
pub fn of_all(world: &World) -> (f32, u32, u32, f32) {
    let land = &world.land;
    let dry: Vec<f32> = if world.cfg.disasters { (0..land.len()).filter(|&c| !land.is_sea(c)).map(|c| 1.0 - (1.0 - dryness(world, c)) * (1.0 - land.dim)).collect() } else { Vec::new() };
    let t = &world.stats.disasters;
    let heads: usize = world.tribes.iter().map(|t| t.members.len()).sum();
    let remembered = world.tribes.iter().map(|t| t.memory * t.members.len() as f32).sum::<f32>() / heads.max(1) as f32;
    (dry.iter().sum::<f32>() / dry.len().max(1) as f32, t.struck.iter().sum(), t.dead.iter().sum(), remembered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief::Monument;
    use crate::farm;
    use crate::mining::{Deposit, Mine};
    use crate::tech::{self, Tech};
    use crate::urban::Tier;
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const SIDE: usize = 12;
    const HERE: usize = 5 * SIDE + 5;

    /// One tribe that camps on parcel `HERE` of a wide plain. A river runs along the
    /// east of the column it is in.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { disasters: true, soil: true, grid: SIDE, ..Config::bare() }, seed);
        *w.land = Land::on(SIDE, 1000.0, vec![Terrain::Plains; SIDE * SIDE], &mut ChaCha8Rng::seed_from_u64(1));
        w.land.stock_wild(&mut ChaCha8Rng::seed_from_u64(2));
        w.land.weather.fill(1.0);
        for r in 0..SIDE {
            w.land.set_river_edge(r * SIDE + 5, r * SIDE + 6);
        }
        let id = w.tribes[0].id;
        w.tribes[0].cells = vec![HERE];
        w.land.owner[HERE] = id;
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.camp, s.store, s.grain) = (HERE, 4.0, 6.0);
            s.fields = vec![farm::Field { cell: HERE, plots: 2, sown: Some(3), growth: 0.4, seed: 0.9, density: 1.0, manure: 0.0, soil: Some(0.5), titled: false, fallow: 0, kind: Default::default() }];
        }
        (w, m)
    }

    /// The next year, in ordinary weather.
    fn a_year(w: &mut World) {
        w.month += 12;
        w.land.weather.fill(1.0);
        new_year(w);
    }

    #[test]
    fn a_drought_lasts_for_years_over_several_regions_and_spares_the_rest() {
        let (mut w, _) = world(1);
        begin(&mut w, HERE, 5.0, 0.6, 12);
        assert_eq!(w.skies.droughts[0].caught.len(), 1);
        let far = (0..w.land.len()).max_by(|&a, &b| w.land.gap(&[HERE], &[a]).total_cmp(&w.land.gap(&[HERE], &[b]))).unwrap();
        let near = HERE + 3;
        let mut years = Vec::new();
        for year in 1..=12 {
            w.land.weather.fill(1.0);
            w.skies.droughts.truncate(1);
            w.skies.winter = None;
            new_year(&mut w);
            assert!(w.skies.droughts.iter().any(|d| d.centre == HERE), "still there in year {year}");
            years.push(w.land.weather[HERE]);
            assert!(w.land.weather[HERE] < 0.75 && w.land.weather[HERE] < w.land.weather[near] && w.land.weather[near] < 0.95, "{:?}", w.land.weather);
            let others = w.skies.droughts.len() > 1 || w.skies.winter.is_some();
            assert!(others || w.land.weather[far] == 1.0);
            w.month += 12;
        }
        let (least, most) = (years.iter().copied().fold(1.0, f32::min), years.iter().copied().fold(0.0, f32::max));
        assert!(most - least > 0.15, "some years are worse than others: {years:?}");
        a_year(&mut w);
        assert!(w.skies.droughts.iter().all(|d| d.centre != HERE));
        let t = &w.stats.disasters;
        assert_eq!(t.caught.iter().flatten().sum::<u32>(), 1);
        assert_eq!(t.lasted, t.caught);
        assert!(w.chronicle.iter().any(|e| e.text.starts_with("The rains failed")));
        assert!(w.chronicle.iter().any(|e| e.rank == 3 && e.text.starts_with("After 12 years of drought")));
        assert!(w.tribes[0].memory > 0.7, "and it is remembered");
    }

    #[test]
    fn a_people_with_food_put_by_comes_through_a_drought_better() {
        // The same peoples in the same six years of drought, everywhere, with this much
        // put by for each when it begins.
        let left = |months: f32| {
            (0..48)
                .map(|seed| {
                    let mut w = World::new(Config { disasters: true, depletion: true, capacity: 60.0, ..Config::bare() }, seed);
                    (0..24).for_each(|_| w.step_month());
                    for id in w.tribes[0].members.clone() {
                        w.sim_mut(id).store = months;
                    }
                    w.cfg.spoilage = 0.01;
                    begin(&mut w, 5, 50.0, 0.6, 6);
                    (0..72).for_each(|_| w.step_month());
                    w.population().count()
                })
                .sum::<usize>()
        };
        let (with, without) = (left(12.0), left(0.0));
        assert!(with as f32 > 1.05 * without as f32, "{with} and {without}");
    }

    #[test]
    fn a_people_with_somewhere_to_go_comes_through_a_drought_better() {
        // The same peoples in the same ten years of drought, with open land beyond it or
        // with all of that in other hands.
        let left = |open: bool| {
            (0..48)
                .map(|seed| {
                    let mut w = World::new(Config { disasters: true, depletion: true, capacity: 600.0, grid: 14, ..Config::bare() }, seed);
                    (0..12).for_each(|_| w.step_month());
                    let cells = w.tribes[0].cells.clone();
                    let home = *cells.iter().min_by(|&&a, &&b| w.land.gap(&[a], &cells).total_cmp(&w.land.gap(&[b], &cells))).unwrap();
                    if !open {
                        for o in w.land.owner.iter_mut().filter(|o| **o == NO_OWNER) {
                            *o = 999;
                        }
                    }
                    begin(&mut w, home, 4.5, 0.65, 10);
                    assert_eq!(w.skies.droughts.last().unwrap().caught[0].elsewhere, open);
                    (0..120).for_each(|_| w.step_month());
                    w.population().count()
                })
                .sum::<usize>()
        };
        let (open, shut) = (left(true), left(false));
        assert!(open as f32 > 1.2 * shut as f32, "{open} and {shut}");
    }

    #[test]
    fn ditches_help_less_the_longer_a_drought_lasts() {
        let (mut w, m) = world(1);
        w.cfg.advanced_tech = true;
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Cultivation, Tech::Irrigation]);
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Cultivation]);
        begin(&mut w, HERE, 5.0, 0.6, 20);
        // How much more someone with ditches brings in than someone without.
        let edge = |w: &World| {
            let on = |id: SimId| farm::crop_yield_for(w, &[id])(&w.land, HERE, 0.5);
            on(m[0]) / on(m[1])
        };
        let mut last = edge(&w);
        let first = last;
        for _ in 0..8 {
            a_year(&mut w);
            let now = edge(&w);
            assert!(now <= last && now > 1.0, "{last} to {now}");
            last = now;
        }
        assert!(first > 1.6 && last < 0.75 * first, "{first} to {last}");
        // The rivers fill again.
        w.skies = Skies::default();
        for _ in 0..4 {
            w.land.river_low.iter_mut().for_each(|r| *r *= STILL_LOW);
        }
        assert!(edge(&w) > 0.9 * first);
        w.land.dim = 0.5;
        assert!(edge(&w) < 0.7 * first, "water doesn't bring back the sun");
    }

    #[test]
    fn a_sunless_year_is_felt_everywhere_and_passes() {
        let (mut w, _) = world(1);
        erupt(&mut w, 0.5);
        let mut seen = Vec::new();
        for _ in 0..4 {
            w.skies.droughts.clear();
            w.land.weather.fill(1.0);
            wither(&mut w);
            assert!(w.land.weather.iter().all(|&x| x == w.land.weather[0]));
            seen.push(w.land.weather[0]);
            w.month += 12;
        }
        assert_eq!(seen, [0.5, 0.75, 0.875, 1.0]);
    }

    #[test]
    fn floods_keep_to_the_river_and_small_ones_leave_good_soil() {
        let field = |w: &World, id: SimId| w.sim(id).fields[0];
        let mut spread = 0;
        for seed in 0..20 {
            let (mut w, m) = world(seed);
            w.land.weather.fill(1.7);
            w.land.set_bridge_edge(HERE, HERE + 1, true);
            (w.land.mill[HERE], w.sim_mut(m[0]).herd[1]) = (1.0, 10.0);
            flood(&mut w, HERE, 1.0);
            let e = &w.skies.events[0];
            assert!(e.cells.iter().all(|&c| w.land.has_river(c as usize)));
            spread += e.cells.len();
            assert!(field(&w, m[0]).density < 0.2 && field(&w, m[0]).soil == Some(0.5));
            assert!(w.sim(m[0]).grain < 4.0 && w.sim(m[0]).herd[1] < 8.0 && w.land.mill[HERE] < 0.5);
            assert!(w.tribes[0].memory > 0.5);
        }
        assert!(spread > 40, "it runs along the river: {spread}");
        let (mut w, m) = world(1);
        flood(&mut w, HERE, 0.3);
        assert!(field(&w, m[0]).density > 0.7 && field(&w, m[0]).soil > Some(0.6));
        assert!(w.chronicle.last().unwrap().text.contains("left good soil"));
        // They come in wet years, and only where there is a river.
        let floods = |weather: f32| {
            let (mut w, _) = world(3);
            w.land.weather.fill(weather);
            (0..600).for_each(|_| {
                w.month += 1;
                month(&mut w);
                assert!(w.skies.events.iter().filter(|e| e.kind == Kind::Flood).flat_map(|e| &e.cells).all(|&c| w.land.has_river(c as usize)));
            });
            w.stats.disasters.struck[Kind::Flood as usize]
        };
        assert_eq!(floods(1.0), 0);
        assert!(floods(1.7) > 10);
    }

    #[test]
    fn fire_crosses_dry_grass_and_not_wet_ground_or_what_has_burned() {
        let (mut w, _) = world(1);
        assert_eq!(burns(&w.land, HERE), 0.0);
        w.land.weather.fill(0.35);
        assert!(burns(&w.land, HERE) > 0.8);
        w.land.terrain[HERE + 1] = Terrain::Hills;
        w.land.terrain[HERE + 2] = Terrain::Forest;
        assert!(burns(&w.land, HERE + 1) == 0.0 && burns(&w.land, HERE + 2) > burns(&w.land, HERE));
        let reached = |weather: f32| {
            (0..20)
                .map(|seed| {
                    let (mut w, m) = world(seed);
                    w.land.weather.fill(weather);
                    w.land.fort[HERE] = 1.0;
                    wildfire(&mut w, HERE);
                    assert!(w.land.fort[HERE] == 0.5 && w.land.burned[HERE] > 0 && burns(&w.land, HERE) == 0.0);
                    assert!(w.sim(m[0]).fields[0].density < 0.3);
                    w.skies.events[0].cells.len()
                })
                .sum::<usize>()
        };
        let (dry, wet) = (reached(0.35), reached(0.7));
        assert!(dry > 3 * wet, "{dry} and {wet}");
    }

    #[test]
    fn the_ground_shakes_in_the_hills_and_towns_fall_harder_than_camps() {
        let (mut w, _) = world(1);
        // A row of hills and one of mountains, a sixth of the land.
        for c in 0..SIDE {
            (w.land.terrain[c], w.land.terrain[SIDE + c]) = (Terrain::Hills, Terrain::Mountain);
        }
        let high = (0..500).filter(|_| fault(&mut w).unwrap() < 2 * SIDE).count();
        assert!(high > 280, "{high}");
        let shaken = |tier: Tier| {
            (0..30)
                .map(|seed| {
                    let (mut w, _) = world(seed);
                    (w.land.tier[HERE], w.land.fort[HERE], w.land.sanitation[HERE]) = (tier, 2.0, 1.0);
                    w.land.monument[HERE] = Some(Monument { faith: 1, progress: 1.0, raised: true });
                    w.land.mines = vec![Mine { cell: HERE, kind: Deposit::Copper, initial: 9.0, reserves: 9.0, opened: Some(0), exhausted: false, depth: 10.0, miners: 0, slaves: 0, last_yield: 0.0, rock: true }];
                    quake(&mut w, HERE, 1.0);
                    let far = HERE + 6;
                    assert!(w.land.fort[HERE] < 0.5 && w.land.sanitation[HERE] < 0.4 && w.land.mines[0].depth < 5.0);
                    assert!(w.land.monument[HERE].unwrap().progress < 0.5 && !w.skies.events[0].cells.contains(&(far as u32)));
                    w.stats.deaths[DeathCause::Disaster as usize]
                })
                .sum::<u32>()
        };
        let (camp, town) = (shaken(Tier::Camp), shaken(Tier::Town));
        assert!(town > 40 && camp < town / 10, "{camp} and {town}");
    }

    #[test]
    fn those_who_were_down_a_mine_are_buried() {
        let (mut w, m) = world(1);
        m.iter().for_each(|&id| w.sim_mut(id).age = 300);
        w.land.mines = vec![Mine { cell: HERE, kind: Deposit::Copper, initial: 9.0, reserves: 9.0, opened: Some(0), exhausted: false, depth: 10.0, miners: 12, slaves: 0, last_yield: 0.0, rock: true }];
        quake(&mut w, HERE, 1.0);
        assert!((1..12).contains(&w.stats.deaths[DeathCause::Disaster as usize]));
    }

    #[test]
    fn a_people_that_was_struck_keeps_more_for_a_generation() {
        let (mut w, _) = world(1);
        struck(&mut w, 0, 1.0);
        w.activate(0);
        assert!(caution(&w) == 2.0 && sows(&w) > 1.2 && keeps_back(&w) == 2 && shaken(&w).is_some());
        w.activate(0);
        w.land.weather.fill(1.0);
        for _ in 0..240 {
            w.month += 1;
            month(&mut w);
        }
        assert!((0.4..0.6).contains(&w.tribes[0].memory), "{}", w.tribes[0].memory);
        w.activate(0);
        assert!(caution(&w) > 1.4 && shaken(&w).is_none());
        w.cfg.disasters = false;
        assert_eq!((caution(&w), sows(&w), keeps_back(&w)), (1.0, 1.0, 0));
    }

    #[test]
    fn great_ones_are_rare_and_none_come_when_switched_off() {
        let (mut w, _) = world(100);
        let strikes = |w: &mut World, years: u32| {
            for _ in 0..12 * years {
                if w.month.is_multiple_of(12) {
                    w.land.weather.fill(1.0);
                    new_year(w);
                }
                month(w);
                w.month += 1;
            }
            w.stats.disasters.struck
        };
        let [droughts, winters, _, _, quakes] = strikes(&mut w, 6000);
        assert!((18..45).contains(&droughts) && (5..22).contains(&winters) && (30..85).contains(&quakes), "{:?}", w.stats.disasters);
        let (mut w, _) = world(5);
        w.cfg.disasters = false;
        assert_eq!(strikes(&mut w, 200), [0; KINDS]);
        assert!(w.land.weather.iter().all(|&x| x == 1.0) && w.chronicle.iter().all(|e| !e.text.contains("drought")));
    }
}
