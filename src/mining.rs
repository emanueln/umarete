//! What lies in the ground, and what it takes to get it out and use it.
//!
//! Copper, tin, iron and silver lie under a few hills and mountains, and salt
//! under some dry ones and along flat coasts. Whoever holds the land and knows
//! how to work what is there sends people to dig. Slaves go first, and convicts;
//! free people only for a wage, and only while the tribe is short of something.
//! Shafts get deeper and more dangerous, and one day there is nothing left but poor
//! ore, which people go on scraping out for what little it gives.
//!
//! Every metal weapon takes ore and charcoal, and so does every coin. The
//! charcoal comes from the woods around the forge, which are a tribe's nuts and
//! berries too. Salt keeps food from spoiling. Few peoples have everything they
//! need under their own feet: the rest comes by trade (see `trade`), as tribute,
//! or on the backs of raiders. What wears out is melted down again. Tin is under these hills only
//! where there is nothing beyond the sea; otherwise ships bring it (see `offmap`).
//!
//! None of it is there on a map of plain squares, or where nobody can light a
//! fire or no wood ever runs out: there metal takes work and food alone, as it
//! does with `--no-mining`. Everything here draws from `World::mining_rng`.

use crate::arms;
use crate::civic;
use crate::bondage::{self, Kind};
use crate::camp::{self, NO_CAMP};
use crate::copper;
use crate::guilds;
use crate::land::{Land, NO_OWNER, Terrain};
use crate::levant;
use crate::luxury;
use crate::market;
use crate::money;
use crate::offmap;
use crate::ores;
use crate::sim::{DeathCause, Sim, SimId};
use crate::steel;
use crate::tech::{self, Artifact, Knowledge, Tech};
use crate::tools;
use crate::wild;
use crate::worth;
use crate::world::{ChronicleKind, Tribe, World, people};
use rand::Rng;
use rand::seq::SliceRandom;

/// Something worth digging for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deposit {
    Copper,
    Tin,
    Iron,
    Silver,
    Salt,
}

impl Deposit {
    pub const COUNT: usize = 5;
    pub const ALL: [Deposit; Deposit::COUNT] = [Deposit::Copper, Deposit::Tin, Deposit::Iron, Deposit::Silver, Deposit::Salt];

    pub fn name(self) -> &'static str {
        match self {
            Deposit::Copper => "copper",
            Deposit::Tin => "tin",
            Deposit::Iron => "iron",
            Deposit::Silver => "silver",
            Deposit::Salt => "salt",
        }
    }

    /// Whether people who know `k` between them can work it.
    pub(crate) fn workable(self, k: Knowledge) -> bool {
        let knows = |t| tech::knows(k, t);
        match self {
            Deposit::Copper | Deposit::Tin => knows(Tech::Copperworking),
            Deposit::Silver => knows(Tech::Copperworking) || knows(Tech::Coinage),
            Deposit::Iron => knows(Tech::Ironworking),
            Deposit::Salt => knows(Tech::Saltmaking),
        }
    }
}

/// So much of each deposit, by `Deposit`.
pub type Ores = [f32; Deposit::COUNT];
pub const NO_ORE: Ores = [0.0; Deposit::COUNT];

/// A deposit in the ground, and the mine on it if anyone has opened one.
#[derive(Clone, Debug, PartialEq)]
pub struct Mine {
    pub cell: usize,
    pub kind: Deposit,
    /// What was in the ground at the start, and what is left.
    pub initial: f32,
    pub reserves: f32,
    /// The month people first worked it.
    pub opened: Option<u32>,
    /// Whether the best of it is gone, and there is nothing but poor ore left, if that
    /// is any use (see `lasts`).
    pub exhausted: bool,
    /// How deep the shafts go by now, in metres.
    pub depth: f32,
    /// Free people and bound ones who worked it this month, and what they got out.
    pub miners: u16,
    pub slaves: u16,
    pub last_yield: f32,
    /// Whether it takes shafts through rock, which fall in, or is a salt pan by the sea.
    pub rock: bool,
}

/// What came of it all, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Deposits there were of each kind; mines opened, worked last month, and worked out.
    pub placed: [u32; Deposit::COUNT],
    pub opened: [u32; Deposit::COUNT],
    pub active: u32,
    pub exhausted: u32,
    /// What was dug, sold to another tribe, and carried off by raiders and bandits.
    pub mined: Ores,
    pub traded: Ores,
    pub looted: Ores,
    /// Of what was dug, how much was poor ore, and what came back out of worn-out metal.
    pub poor: Ores,
    pub scrapped: Ores,
    /// Charcoal burned, in woods stripped bare, and the months parcels have lain stripped.
    pub charcoal_burned: f32,
    pub deforested_months: u32,
    /// Person-months down the mines, and deaths there: of the bound, and of the free.
    pub slave_months: f32,
    pub free_months: f32,
    pub bound_deaths: u32,
    pub free_deaths: u32,
    /// Collapses that killed several at once.
    pub collapses: u32,
    pub copper_weapons: u32,
    pub bronze_weapons: u32,
    pub iron_weapons: u32,
    pub steel_weapons: u32,
    pub silver_coins_minted: f32,
    pub copper_coins_minted: f32,
    /// Tribe-months with salt enough for all the food.
    pub salted_months: u32,
}

impl Tally {
    /// Weapons made of each of `steel::METALS`.
    pub fn weapons(&self) -> [u32; 4] {
        [self.copper_weapons, self.bronze_weapons, self.iron_weapons, self.steel_weapons]
    }
}

/// Parcels of the usual map, which the numbers of deposits below are for.
const USUAL_MAP: f32 = 324.0;
/// How many of each there are there, at least and at most.
const PLENTY: [(u32, u32); Deposit::COUNT] = [(10, 14), (3, 5), (12, 16), (3, 5), (6, 10)];
/// What each holds, at least and at most: a century or more of steady work.
const RESERVES: [(f32, f32); Deposit::COUNT] = [(400.0, 1400.0), (200.0, 800.0), (400.0, 1400.0), (35.0, 140.0), (3000.0, 9000.0)];
/// Steps within which all the tin there is lies, if there is room.
const TIN_COUNTRY: usize = 4;
/// How many deposits of copper and silver there are on an island like Cyprus (see `levant`), what each of copper holds,
/// and the fewest of those on a map of any size.
const COPPER_ISLE: [(u32, u32); 2] = [(24, 32), (2, 4)];
const GREAT_LODES: (f32, f32) = (800.0, 2400.0);
const FEWEST_LODES: usize = 3;
/// Steps from the heart of the mountains there within which most of it lies, and how much more of it someone digs in a month.
const COPPER_COUNTRY: usize = 4;
const RICH_LODES: f32 = 2.4;

/// What someone gets out in a month of nothing else.
const YIELD: Ores = [0.25, 0.15, 0.25, 0.04, 1.5];
/// Share of that where there is only poor ore left.
const POOR: f32 = 0.2;
/// Share of the metal in a weapon or a chariot that is left when it is worn out.
const SCRAP: f32 = 0.6;
/// Metres of shaft each such month adds.
const DEEPER: f32 = 0.03;
/// Steps from camp within which people go to work a mine, and the most at one.
pub(crate) const REACH: usize = 3;
pub(crate) const MOST_MINERS: usize = 6;
/// Share of a month that the bound are kept at it, and that free people give it.
pub const BOUND_TIME: f32 = 0.5;
pub(crate) const FREE_TIME: f32 = 0.25;
/// Share of a tribe's grown-ups who take a wage for it, and how many go of their
/// own accord where nobody can pay one.
const FREE_SHARE: f32 = 0.08;
const UNPAID: usize = 2;
/// Food a month of nothing but digging pays, and what a payer keeps back.
const WAGE: f32 = 1.4;
const KEPT_BACK: f32 = 2.0;
/// Food put by that makes a holder rich enough to spare hands for the mine.
const WEALTHY: f32 = 6.0;
/// How much more than the tribe wants free people dig, so as to have some to sell,
/// and the bound are made to.
const TO_SELL: f32 = 1.4;
const DRIVEN: f32 = 2.5;
/// Too hungry, and too old, to be any use down a mine.
const TOO_HUNGRY: f32 = 0.6;
const TOO_OLD: u32 = 50 * 12;

/// Chance that a month of nothing but digging near the surface kills someone, the
/// depth that doubles it, what is left of it where masons shore up the shafts, and
/// how much greater it is for the bound, who are sent where nobody else will go.
const COLLAPSE: f32 = 0.0006;
const DEEP: f32 = 20.0;
const SHORED_UP: f32 = 0.65;
const EXPENDABLE: f32 = 1.6;
/// Chance that a collapse that kills one also kills someone else on the crew.
const BURIED_TOO: f32 = 0.2;
/// Months that a spell down the mine weighs on someone who was made to go.
const REMEMBERED: u32 = 6;

/// Ore a weapon takes, and the wood for the charcoal, as shares of a parcel's
/// woods in full leaf.
const COPPER_FUEL: f32 = 0.03;
const CHARIOT_FUEL: f32 = 0.04;
const BRONZE_FUEL: f32 = 0.08;
const IRON_FUEL: f32 = 0.20;
/// The same for each measure of silver or copper struck into coins.
pub(crate) const SILVER_COIN_FUEL: f32 = 0.06;
pub(crate) const COPPER_COIN_FUEL: f32 = 0.02;
/// What charcoal burners leave standing, and how much more there is to burn in a
/// forest than on other ground.
const FLOOR: f32 = 0.15;
const FOREST_WOOD: f32 = 1.5;
/// Woods this thin after a burn count as stripped until they are back to this.
pub(crate) const STRIPPED: f32 = 0.3;
const GROWN_BACK: f32 = 0.5;

/// Salt that keeps one person's food for a month, and what is left of the usual
/// losses in store and on the road with it.
pub(crate) const SALT_NEED: f32 = 0.015;
pub const SALTED_SPOILAGE: f32 = 0.5;
pub const SALTED_ROAD: f32 = 0.65;

/// Coin struck from a measure of silver, and of copper.
pub const SILVER_COIN: f32 = 8.0;
pub const COPPER_COIN: f32 = 1.5;
/// Coin per head up to which copper is struck though there is silver.
const MODEST: f32 = 0.5;
/// Coin a chief has struck in a month, share of what others have to spare that
/// they have made into coin, and what they give the chief for it.
const CHIEFS_COIN: f32 = 4.0;
const MINT_SHARE: f32 = 0.1;
const SEIGNIORAGE: f32 = 0.5;
/// Share of the copper a tribe wants that is never struck into coin.
const SMITHS_SHARE: f32 = 0.4;

/// What a measure of each goes for, in months of food.
const PRICE: Ores = [1.2, 4.0, 1.0, 6.0, 2.5];
/// Share of what it wants that a tribe keeps before it sells any, and below which
/// it looks for more. It keeps more than that, or two peoples would sell each other
/// the same ore for ever. Less than the least is not worth carrying.
const KEEPS: f32 = 0.5;
const SHORT: f32 = 0.45;
const LEAST: f32 = 0.2;
/// Ore each raider carries off at most.
const RAIDER_CARRIES: f32 = 2.0;

/// Whether there is anything in the ground in this world, and need of it.
pub fn on(world: &World) -> bool {
    let cfg = &world.cfg;
    cfg.mining && cfg.terrain && cfg.fire && cfg.depletion
}

/// Whether there is always some metal to be had in this world.
pub fn lasts(world: &World) -> bool {
    world.cfg.lasting_metal && on(world)
}

/// Whether there is anything to be got out of a mine.
pub(crate) fn gives(world: &World, m: &Mine) -> bool {
    !m.exhausted || lasts(world)
}

/// What someone gets out of a mine in a month of nothing else, by hand.
pub(crate) fn yields(world: &World, m: &Mine) -> f32 {
    let lodes = if m.kind == Deposit::Copper && like_cyprus(world) { RICH_LODES } else { 1.0 };
    YIELD[m.kind as usize] * steel::richness(world, m.kind) * lodes * if m.exhausted { POOR } else { 1.0 }
}

/// What a tribe has of each: on one pile, or in the purses of its people (see `ores`).
pub fn stock(world: &World, tribe: &Tribe) -> Ores {
    if ores::on(world) { ores::held(world, tribe) } else { tribe.resources }
}

/// A tribe by its place in `World::tribes`, or the active one.
fn tribe_at(world: &World, t: Option<usize>) -> &Tribe {
    t.map_or(&world.tribe, |t| &world.tribes[t])
}

fn tribe_at_mut(world: &mut World, t: Option<usize>) -> &mut Tribe {
    match t {
        Some(t) => &mut world.tribes[t],
        None => &mut world.tribe,
    }
}

// ---- The ground ----

/// Whether the hills are full of copper, as on Cyprus: on the island of the usual world, and at no real place yet (see `starts`).
pub(crate) fn like_cyprus(world: &World) -> bool {
    levant::on(world) && world.cfg.start.is_none()
}

/// Put ore and salt in the ground of a new world. Draws nothing without mining.
pub fn lay_down(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut mines = deposits(&world.land, like_cyprus(world), &mut world.mining_rng);
    // Where it is known what was dug, that is where it lies.
    for (kind, at) in Deposit::ALL.into_iter().filter_map(|k| Some((k, crate::starts::of(&world.cfg)?.ore(k)?))) {
        mines.retain(|m| m.kind != kind);
        for &cell in at {
            let rock = in_rock(&world.land, kind, cell);
            let reserves = world.mining_rng.gen_range(RESERVES[kind as usize].0..=RESERVES[kind as usize].1);
            mines.push(Mine { cell, kind, initial: reserves, reserves, opened: None, exhausted: false, depth: 0.0, miners: 0, slaves: 0, last_yield: 0.0, rock });
        }
    }
    // Where there are lands beyond the sea, tin comes from there and nowhere else.
    if offmap::able(&world.cfg) {
        mines.retain(|m| m.kind != Deposit::Tin);
    }
    for m in &mines {
        world.stats.mining.placed[m.kind as usize] += 1;
    }
    world.land.mines = mines;
}

/// Whether what lies here has to be hewn. Flat land by the sea has salt pans; everywhere else salt is in the rock.
fn in_rock(land: &Land, kind: Deposit, cell: usize) -> bool {
    kind != Deposit::Salt || !land.is_coastal(cell) || land.terrain[cell] == Terrain::Hills
}

/// Where everything lies. An island `like_cyprus` has far more copper than any other, most of it in and around the
/// mountains inland.
fn deposits(land: &Land, like_cyprus: bool, rng: &mut impl Rng) -> Vec<Mine> {
    let ground = |fits: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..land.len()).filter(|&c| !land.is_sea(c) && fits(c)).collect() };
    let high = ground(&|c| matches!(land.terrain[c], Terrain::Hills | Terrain::Mountain));
    let scale = land.len() as f32 / USUAL_MAP;
    let mut mines = Vec::new();
    for kind in Deposit::ALL {
        let k = kind as usize;
        let lodes = like_cyprus && kind == Deposit::Copper;
        let plenty = match kind {
            Deposit::Copper if like_cyprus => COPPER_ISLE[0],
            Deposit::Silver if like_cyprus => COPPER_ISLE[1],
            _ => PLENTY[k],
        };
        let n = ((rng.gen_range(plenty.0..=plenty.1) as f32 * scale).round() as usize).max(if lodes { FEWEST_LODES } else { 1 });
        let mut places = if kind == Deposit::Salt {
            ground(&|c| matches!(land.terrain[c], Terrain::Desert | Terrain::Hills) || land.is_coastal(c) && land.terrain[c] != Terrain::Mountain)
        } else {
            high.clone()
        };
        places.shuffle(rng);
        if let Some(&heart) = places.first().filter(|_| kind == Deposit::Tin) {
            // The nearest hills first, wherever the first of it is.
            places.sort_by_key(|&c| land.hex_distance(heart, c) > TIN_COUNTRY);
        }
        if lodes {
            let inland = |c: usize| !land.is_coastal(c);
            let heart = places.iter().copied().find(|&c| inland(c) && land.terrain[c] == Terrain::Mountain).or(places.iter().copied().find(|&c| inland(c)));
            places.sort_by_key(|&c| (!inland(c), heart.is_some_and(|h| land.hex_distance(h, c) > COPPER_COUNTRY)));
        }
        for &cell in places.iter().take(n) {
            let rock = in_rock(land, kind, cell);
            let holds = if lodes { GREAT_LODES } else { RESERVES[k] };
            let reserves = rng.gen_range(holds.0..=holds.1);
            mines.push(Mine { cell, kind, initial: reserves, reserves, opened: None, exhausted: false, depth: 0.0, miners: 0, slaves: 0, last_yield: 0.0, rock });
        }
    }
    mines
}

/// A new month: nobody is down a mine yet, and stripped woods may be back.
pub fn dawn(world: &mut World) {
    if !on(world) {
        return;
    }
    world.stats.mining.active = world.land.mines.iter().filter(|m| m.miners + m.slaves > 0).count() as u32;
    for m in &mut world.land.mines {
        (m.miners, m.slaves, m.last_yield) = (0, 0, 0.0);
    }
    let land = &mut *world.land;
    let Some(wild) = &land.wild else { return };
    for (stripped, stock) in land.stripped.iter_mut().zip(&wild.stock) {
        *stripped &= stock[wild::PLANTS] < GROWN_BACK;
        world.stats.mining.deforested_months += *stripped as u32;
    }
}

/// How much sooner than usual people of the active tribe work something out for
/// having it at hand (see `tech::work_out_metals`).
pub(crate) fn use_for(world: &World, t: Tech) -> f64 {
    let tribe = &world.tribe;
    let has = if ores::on(world) { ores::had(world, tribe.id) } else { tribe.resources };
    let near = |kind: Deposit| {
        let there = || world.land.mines.iter().filter(move |m| m.kind == kind && gives(world, m));
        if has[kind as usize] > 0.0 || there().any(|m| world.land.owner[m.cell] == tribe.id) {
            Near::Ours
        } else if there().any(|m| tribe.cells.iter().any(|&c| world.land.hex_distance(c, m.cell) <= 2)) {
            Near::NextDoor
        } else {
            Near::Nowhere
        }
    };
    let known = known(world, tribe);
    match t {
        // Green stones by the hearth are what first makes anyone wonder how hot
        // it can get, and nobody smelts anything before they have mastered fire.
        Tech::Fire => match near(Deposit::Copper) {
            Near::Ours => 12.0,
            Near::NextDoor => 5.0,
            Near::Nowhere => 1.0,
        },
        // Those who tend smelting fires and salt their meat soon hang some in the smoke,
        // and know by then what a slow, close fire does to it, or to a crucible.
        Tech::Smoking if tech::knows(known, Tech::Copperworking) || tech::knows(known, Tech::Saltmaking) => 15.0,
        Tech::Copperworking => match near(Deposit::Copper) {
            Near::Ours => 90.0,
            Near::NextDoor => 35.0,
            Near::Nowhere => 1.0,
        },
        Tech::Saltmaking => match near(Deposit::Salt) {
            Near::Ours => 60.0,
            Near::NextDoor => 20.0,
            Near::Nowhere => 1.0,
        },
        // It takes someone who has melted copper to think of melting tin with it.
        Tech::BronzeWeapon if tech::knows(known, Tech::Copperworking) => {
            let copper = if near(Deposit::Copper) == Near::Ours { 450.0 } else { 45.0 };
            copper * if near(Deposit::Tin) == Near::Nowhere { 1.0 } else { 2.5 }
        }
        // On top of its chance as one of the advanced techniques.
        Tech::Ironworking if near(Deposit::Iron) == Near::Ours => 120.0,
        Tech::Steelworking => steel::use_for(world, near(Deposit::Iron) == Near::Ours),
        _ => 0.0,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Near {
    Ours,
    NextDoor,
    Nowhere,
}

/// How much sooner the active tribe thinks of coins for the metal it has: silver
/// is what they are for, and copper will do.
pub(crate) fn coin_metal(world: &World) -> f64 {
    // Whoever weighs it out again and again thinks of it, whatever lies in the chief's store.
    if on(world) && money::on(world) {
        return money::weighing(world);
    }
    let has = |kind: Deposit| world.tribe.resources[kind as usize] > 0.0;
    match () {
        _ if !on(world) => 1.0,
        _ if has(Deposit::Silver) => 3.0,
        _ if has(Deposit::Copper) => 2.0,
        _ => 1.0,
    }
}

// ---- Charcoal ----

/// Where people of a tribe who camp somewhere cut wood: around the camp, on their
/// own land or nobody's. Forest first, and the fullest of it.
fn woods(world: &World, tribe: &Tribe, camp: usize) -> Vec<usize> {
    let Some(wild) = &world.land.wild else { return Vec::new() };
    let mut cells: Vec<usize> = if camp >= world.land.len() {
        tribe.cells.clone()
    } else {
        std::iter::once(camp).chain(world.land.neighbours(camp)).collect()
    };
    let ours = |c: usize| world.land.owner[c] == tribe.id || world.land.owner[c] == NO_OWNER || c == camp;
    cells.retain(|&c| !world.land.is_sea(c) && ours(c) && wild.stock[c][wild::PLANTS] > FLOOR && !tribe.groves.contains(&c));
    let forest = |c: usize| world.land.terrain[c] == Terrain::Forest;
    cells.sort_by(|&a, &b| forest(b).cmp(&forest(a)).then(wild.stock[b][wild::PLANTS].total_cmp(&wild.stock[a][wild::PLANTS])).then(a.cmp(&b)));
    cells
}

/// Charcoal to be had from a share of a parcel's woods.
fn density(world: &World, c: usize) -> f32 {
    if world.land.terrain[c] == Terrain::Forest { FOREST_WOOD } else { 1.0 }
}

/// How much charcoal people of a tribe could burn around a camp.
fn fuel(world: &World, t: Option<usize>, camp: usize) -> f32 {
    let Some(wild) = &world.land.wild else { return 0.0 };
    woods(world, tribe_at(world, t), camp).into_iter().map(|c| (wild.stock[c][wild::PLANTS] - FLOOR) * density(world, c)).sum()
}

/// They cut and burn it.
fn burn(world: &mut World, t: Option<usize>, camp: usize, charcoal: f32) {
    world.stats.mining.charcoal_burned += cut(world, t, camp, charcoal);
}

/// They cut as much of it as there is. Returns how much that was.
fn cut(world: &mut World, t: Option<usize>, camp: usize, wood: f32) -> f32 {
    let mut left = wood;
    for c in woods(world, tribe_at(world, t), camp) {
        if left <= 0.0 {
            break;
        }
        let dense = density(world, c);
        let Some(wild) = &mut world.land.wild else { break };
        let stock = &mut wild.stock[c][wild::PLANTS];
        let cut = (left / dense).min(*stock - FLOOR);
        *stock -= cut;
        left -= cut * dense;
        if *stock <= STRIPPED {
            world.land.stripped[c] = true;
        }
    }
    wood - left.max(0.0)
}

/// People of tribe `t` fell timber around a camp, as much as is asked for in parcels of
/// woods, if there is that much. Where no wood runs out there always is.
pub(crate) fn fell(world: &mut World, t: usize, camp: usize, timber: f32) -> bool {
    if world.land.wild.is_none() {
        return true;
    }
    if fuel(world, Some(t), camp) < timber {
        return false;
    }
    cut(world, Some(t), camp, timber);
    true
}

// ---- The forge ----

/// The ore and the charcoal a weapon takes.
pub(crate) fn recipe(world: &World, artifact: Artifact) -> (Ores, f32) {
    match artifact {
        _ if steel::is_bloomery(world, artifact) => ([0.0, 0.0, steel::IRON_NEEDED, 0.0, 0.0], steel::BLOOMERY_FUEL),
        Artifact::SteelWeapon => ([0.0, 0.0, steel::IRON_NEEDED, 0.0, 0.0], steel::STEEL_FUEL),
        Artifact::CopperWeapon => ([1.0, 0.0, 0.0, 0.0, 0.0], COPPER_FUEL),
        Artifact::BronzeWeapon => ([0.8, 0.25, 0.0, 0.0, 0.0], BRONZE_FUEL),
        Artifact::IronWeapon => ([0.0, 0.0, 1.0, 0.0, 0.0], IRON_FUEL),
        // As much as goes into two blades, or a good one and a half.
        Artifact::BronzeArmor => ([1.6, 0.5, 0.0, 0.0, 0.0], 2.0 * BRONZE_FUEL),
        Artifact::Mail => ([0.0, 0.0, 0.8, 0.0, 0.0], steel::BLOOMERY_FUEL),
        // Hubs, nails and the bits of the horses.
        Artifact::Chariot => ([0.6, 0.0, 0.0, 0.0, 0.0], CHARIOT_FUEL),
        _ => tools::tier(artifact).map_or((NO_ORE, 0.0), |t| (t.ore, t.fuel)),
    }
}

/// The copper that goes into a tool.
pub(crate) fn for_a_tool(world: &World) -> f32 {
    recipe(world, Artifact::CopperTools).0[Deposit::Copper as usize]
}

/// Whether a tribe (the active one if `None`) has the ore for all of these things,
/// and the wood by a camp to smelt it. Always so for what isn't metal, and where
/// there is no mining.
pub fn can_forge(world: &World, t: Option<usize>, camp: usize, things: &[Artifact]) -> bool {
    can_commit(world, t, camp, things, &NO_ORE)
}

/// Whether the active tribe could make something with so much copper that someone brings along.
pub(crate) fn could_forge_with(world: &World, camp: usize, thing: Artifact, copper: f32) -> bool {
    on(world) && copper >= recipe(world, thing).0[Deposit::Copper as usize] && can_commit(world, None, camp, &[thing], &[-copper, 0.0, 0.0, 0.0, 0.0])
}

/// Whether a tribe has the ore for `things` on top of `sold` lots being shipped
/// in the same deal, plus the wood by a camp to smelt the forged items.
pub(crate) fn can_commit(world: &World, t: Option<usize>, camp: usize, things: &[Artifact], sold: &Ores) -> bool {
    if !things.iter().all(|&a| arms::can_work(world, t, a)) {
        return false;
    }
    if !on(world) || (things.iter().all(|a| !a.takes_ore()) && *sold == NO_ORE) {
        return true;
    }
    let (mut ore, mut charcoal) = (*sold, 0.0);
    for &a in things {
        let (each, fuel) = recipe(world, a);
        for (sum, x) in ore.iter_mut().zip(each) {
            *sum += x;
        }
        charcoal += fuel;
    }
    charcoal *= civic::draught(tribe_at(world, t));
    // Whose the metal is, and who pays for it, is for `ores` to say.
    if ores::on(world) {
        return charcoal <= 0.0 || fuel(world, t, camp) >= charcoal;
    }
    let stock = &tribe_at(world, t).resources;
    let k = Deposit::Copper as usize;
    if ore[k] > 0.0 && ore[k] > smiths_have(world, tribe_at(world, t), k) + 1e-5 {
        return false;
    }
    ore.iter().zip(stock).all(|(&need, &have)| need <= have + 1e-5) && (charcoal <= 0.0 || fuel(world, t, camp) >= charcoal)
}

/// The ore for something is smelted, over charcoal from around a camp. Whoever
/// asks for it has made sure that they can (see `can_forge`).
pub fn smelt(world: &mut World, t: Option<usize>, camp: usize, artifact: Artifact) {
    if !on(world) || !artifact.takes_ore() {
        return;
    }
    let (ore, charcoal) = recipe(world, artifact);
    let charcoal = charcoal * civic::draught(tribe_at(world, t));
    for (have, need) in tribe_at_mut(world, t).resources.iter_mut().zip(ore) {
        *have = (*have - need).max(0.0);
    }
    burn(world, t, camp, charcoal);
}

/// Someone of the active tribe burns charcoal for something fine, if there is the wood for it (see `luxury`).
pub(crate) fn fire_up(world: &mut World, camp: usize, charcoal: f32) -> bool {
    let there = fuel(world, None, camp) >= charcoal;
    if there {
        burn(world, None, camp, charcoal);
    }
    there
}

/// They melt as much of a metal for it as the active tribe has, but for the copper its smiths want.
/// Returns how much that was.
pub(crate) fn draw(world: &mut World, camp: usize, kind: Deposit, amount: f32, charcoal: f32) -> f32 {
    let k = kind as usize;
    let kept = if kind == Deposit::Copper { SMITHS_SHARE * enough(world, &world.tribe, known(world, &world.tribe))[k] + copper::aside(world, world.tribe.id) } else { 0.0 };
    let metal = amount.min(world.tribe.resources[k] - kept);
    if metal <= 1e-3 || !fire_up(world, camp, metal * charcoal) {
        return 0.0;
    }
    world.tribe.resources[k] -= metal;
    metal
}

/// Someone of the active tribe has worn a thing out. What is left of the metal is theirs, or goes
/// to the smiths again. (Tools take only what is missing as it is: see `tools`.)
pub(crate) fn scrap(world: &mut World, holder: SimId, artifact: Artifact) {
    if !lasts(world) || artifact.is_tool() {
        return;
    }
    let own = ores::on(world);
    for (k, ore) in recipe(world, artifact).0.into_iter().enumerate() {
        if own {
            ores::scrap(world, holder, k, SCRAP * ore);
        } else {
            world.tribe.resources[k] += SCRAP * ore;
        }
        world.stats.mining.scrapped[k] += SCRAP * ore;
    }
}

/// Where the tribe at `t` smelts copper to sell: by its copper mines, the deepest first, and by `camp`.
fn furnaces(world: &World, t: usize, camp: usize) -> Vec<usize> {
    let id = world.tribes[t].id;
    let mut works: Vec<&Mine> = world.land.mines.iter().filter(|m| m.kind == Deposit::Copper && m.opened.is_some() && world.land.owner[m.cell] == id).collect();
    works.sort_by(|a, b| b.depth.total_cmp(&a.depth).then(a.cell.cmp(&b.cell)));
    let mut at: Vec<usize> = works.into_iter().map(|m| m.cell).collect();
    if !at.contains(&camp) {
        at.push(camp);
    }
    at
}

/// How many measures of copper the tribe at `t` has the wood to smelt.
pub(crate) fn could_smelt(world: &World, t: usize, camp: usize) -> f32 {
    let cells: std::collections::BTreeSet<usize> = furnaces(world, t, camp).into_iter().flat_map(|c| woods(world, &world.tribes[t], c)).collect();
    let Some(wild) = &world.land.wild else { return 0.0 };
    let there: f32 = cells.into_iter().map(|c| (wild.stock[c][wild::PLANTS] - FLOOR) * density(world, c)).sum();
    there / (COPPER_FUEL * civic::draught(&world.tribes[t]))
}

/// The tribe at `t` smelts so much copper for others to take away. Returns the charcoal that took.
pub(crate) fn smelt_copper(world: &mut World, t: usize, camp: usize, amount: f32) -> f32 {
    let all = amount * COPPER_FUEL * civic::draught(&world.tribes[t]);
    let mut left = all;
    for c in furnaces(world, t, camp) {
        if left > 0.0 {
            left -= cut(world, Some(t), c, left);
        }
    }
    let burned = all - left.max(0.0);
    world.stats.mining.charcoal_burned += burned;
    burned
}

/// A weapon is finished.
pub fn forged(world: &mut World, artifact: Artifact) {
    let on = on(world);
    steel::forged(world, artifact);
    let t = &mut world.stats.mining;
    match artifact {
        _ if !on => {}
        Artifact::CopperWeapon => t.copper_weapons += 1,
        Artifact::BronzeWeapon => t.bronze_weapons += 1,
        Artifact::IronWeapon => t.iron_weapons += 1,
        Artifact::SteelWeapon => t.steel_weapons += 1,
        _ => {}
    }
}

// ---- What a tribe wants ----

/// Everything the grown-ups of a tribe know between them.
pub(crate) fn known(world: &World, tribe: &Tribe) -> Knowledge {
    world.tribe_population(tribe).filter(|s| s.alive && s.is_adult()).fold(0, |k, s| k | s.knows)
}

/// How much of each a tribe would like to have by it.
fn enough(world: &World, tribe: &Tribe, known: Knowledge) -> Ores {
    let (mut born, mut adults) = (0.0, 0.0);
    for s in world.tribe_population(tribe).filter(|s| s.alive) {
        born += 1.0;
        adults += s.is_adult() as u32 as f32;
    }
    let knows = |t| tech::knows(known, t);
    let wants = |uses: bool, amount: f32| if uses { amount } else { 0.0 };
    let mut enough = [
        wants(knows(Tech::Copperworking) || knows(Tech::BronzeWeapon), 3.0 + 0.2 * adults),
        wants(knows(Tech::BronzeWeapon), 1.0 + 0.06 * adults),
        wants(knows(Tech::Ironworking), 3.0 + 0.2 * adults),
        wants(knows(Tech::Coinage), 2.0 + 0.05 * adults),
        12.0 * SALT_NEED * born,
    ];
    for (sum, more) in enough.iter_mut().zip(tools::ore_wanted(world, known, adults)) {
        *sum += more;
    }
    if luxury::on(world) {
        enough[Deposit::Silver as usize] += luxury::silver_wanted(world, known, adults);
    }
    enough
}

/// What a tribe has of a kind of ore for its own people to use, without the copper that is put by for ships.
fn smiths_have(world: &World, tribe: &Tribe, k: usize) -> f32 {
    tribe.resources[k] - if k == Deposit::Copper as usize { copper::aside(world, tribe.id) } else { 0.0 }
}

/// What a tribe has to sell of each, and what it would buy.
pub(crate) fn dealings(world: &World, t: usize) -> (Ores, Ores) {
    if !on(world) {
        return (NO_ORE, NO_ORE);
    }
    let tribe = &world.tribes[t];
    let enough = enough(world, tribe, known(world, tribe));
    let (mut spare, mut short) = (NO_ORE, NO_ORE);
    for k in 0..Deposit::COUNT {
        let have = smiths_have(world, tribe, k);
        if have < SHORT * enough[k] {
            short[k] = enough[k] - have;
        } else if have - KEEPS * enough[k] >= LEAST {
            spare[k] = have - KEEPS * enough[k];
        }
    }
    // What ships from beyond the sea would take goes to no neighbour, and what is missing of it comes from them.
    let (k, open) = (Deposit::Copper as usize, copper::open(world, tribe.id));
    if open > 0.0 {
        let own = spare[k].min(open);
        spare[k] -= own;
        short[k] += open - own;
    }
    (spare, short)
}

/// The copper that the smiths of the tribe at `t` could do without, not counting what is put by for ships. Less than
/// nothing if they are short of it themselves.
pub(crate) fn spare_copper(world: &World, t: usize) -> f32 {
    let (tribe, k) = (&world.tribes[t], Deposit::Copper as usize);
    smiths_have(world, tribe, k) - KEEPS * enough(world, tribe, known(world, tribe))[k]
}

pub(crate) fn price(kind: Deposit) -> f32 {
    PRICE[kind as usize]
}

/// Something sold leaves tribe `from`, and comes to tribe `to` or to the band that
/// robbed them on the way.
pub(crate) fn ship(world: &mut World, kind: Deposit, amount: f32, (from, to): (usize, usize), robber: Option<u32>) {
    let k = kind as usize;
    let amount = amount.min(world.tribes[from].resources[k]);
    world.tribes[from].resources[k] -= amount;
    match robber {
        Some(band) => {
            world.stats.mining.looted[k] += amount;
            if let Some(b) = world.tribe_index(band) {
                world.tribes[b].resources[k] += amount;
            }
        }
        None => {
            world.stats.mining.traded[k] += amount;
            world.tribes[to].resources[k] += amount;
            if kind == Deposit::Copper {
                copper::passed_on(world, from, to, amount);
            }
        }
    }
}

/// What the salt of tribe `t` leaves of its usual losses on the road, or that of whoever's food it is.
pub(crate) fn road_loss(world: &World, t: usize, whose: Option<SimId>) -> f32 {
    if world.tribes[t].salted || ores::on(world) && whose.is_some_and(|who| world.sim(who).purse.salted) { SALTED_ROAD } else { 1.0 }
}

// ---- Spoils ----

/// Raiders of tribe `to` carry off a share of what tribe `from` has put by, as
/// much as they can.
pub(crate) fn loot(world: &mut World, (from, to): (usize, usize), raiders: usize, share: f32) {
    let all: f32 = world.tribes[from].resources.iter().sum();
    if all <= 0.0 {
        return;
    }
    let share = share.min(raiders as f32 * RAIDER_CARRIES / all);
    for k in 0..Deposit::COUNT {
        let taken = world.tribes[from].resources[k] * share;
        world.tribes[from].resources[k] -= taken;
        world.tribes[to].resources[k] += taken;
        world.stats.mining.looted[k] += taken;
    }
}

/// Tribe `to` has everything that tribe `from` had: as spoils, or because it
/// brought it along.
pub(crate) fn take_all(world: &mut World, from: usize, to: usize, spoils: bool) {
    let had = std::mem::replace(&mut world.tribes[from].resources, NO_ORE);
    for (k, x) in had.into_iter().enumerate() {
        world.tribes[to].resources[k] += x;
        if spoils {
            world.stats.mining.looted[k] += x;
        }
    }
}

/// Those who leave to found a tribe take their part along, by how many they are.
pub(crate) fn share_out(world: &mut World, parent: Option<usize>, tribe: &mut Tribe) {
    let Some(p) = parent else { return };
    let (going, staying) = (world.tribe_population(tribe).count() as f32, world.tribe_population(&world.tribes[p]).count() as f32);
    let part = going / (going + staying).max(1.0);
    for (left, taken) in world.tribes[p].resources.iter_mut().zip(&mut tribe.resources) {
        *taken = *left * part;
        *left -= *taken;
    }
}

/// Tributary `b` sends overlord `l` a share of what it has put by. What bandits
/// took of it on the way is theirs.
pub(crate) fn pay_tribute(world: &mut World, (b, l): (usize, usize), share: f32, kept: f32, robbed_by: Option<u32>) {
    let share = share.clamp(0.0, 1.0);
    if ores::on(world) {
        return ores::pay_tribute(world, (b, l), share, kept, robbed_by);
    }
    let robber = robbed_by.and_then(|id| world.tribe_index(id));
    for k in 0..Deposit::COUNT {
        let sent = world.tribes[b].resources[k] * share;
        world.tribes[b].resources[k] -= sent;
        world.tribes[l].resources[k] += sent * kept;
        if let Some(r) = robber {
            world.tribes[r].resources[k] += sent * (1.0 - kept);
            world.stats.mining.looted[k] += sent * (1.0 - kept);
        }
    }
}

// ---- The month ----

/// The active tribe salts its food, and goes to work in its mines.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    if ores::on(world) {
        world.tribe.salted = false;
        return ores::month(world);
    }
    salt(world);
    for id in world.tribe.members.clone() {
        world.sim_mut(id).mining = 0.0;
    }
    // Outcasts hold no land to dig in.
    if world.tribe.outcast.is_none() {
        dig(world);
    }
}

/// Salt goes into the food if there is enough for everyone's.
fn salt(world: &mut World) {
    let need = SALT_NEED * world.tribe_population(&world.tribe).filter(|s| s.alive).count() as f32;
    let have = &mut world.tribe.resources[Deposit::Salt as usize];
    let salted = need > 0.0 && *have >= need;
    if salted {
        *have -= need;
        world.stats.mining.salted_months += 1;
    }
    world.tribe.salted = salted;
}

/// Whether someone is fit to be sent down a mine, whoever they are.
pub(crate) fn fit(world: &World, s: &Sim) -> bool {
    s.alive
        && s.is_adult()
        && s.age < TOO_OLD
        && !s.sits_out
        && s.role.is_none()
        && s.carrying.is_none()
        && s.concubine_of.is_none()
        && s.starvation < TOO_HUNGRY
        && world.month >= s.beaten_until
        && world.month >= s.ill_until
}

/// The bound whom the chief or anyone rich could send, slaves and convicts first.
fn driven(world: &World) -> Vec<SimId> {
    let month = world.month;
    let sends = |holder: SimId| world.sim(holder).alive && (world.tribe.chief == Some(holder) || world.sim(holder).store >= WEALTHY);
    let bound = world.tribe.members.iter().copied().filter(|&id| {
        let s = world.sim(id);
        s.is_bound(month) && fit(world, s) && s.bond.is_some_and(|b| sends(b.holder)) && !crate::servants::indoors(world, id)
    });
    let mut bound: Vec<SimId> = bound.collect();
    bound.sort_by_key(|&id| (world.sim(id).bond.is_some_and(|b| b.kind == Kind::Debt), id));
    bound
}

/// Free people who would go for a wage, the poorest first.
fn hired(world: &World) -> Vec<SimId> {
    let member = |id: &SimId| {
        let s = world.sim(*id);
        fit(world, s) && !s.is_bound(world.month) && !s.tinkering && world.tribe.chief != Some(*id) && s.store < WEALTHY
    };
    let mut free: Vec<SimId> = world.tribe.members.iter().copied().filter(member).collect();
    let has = |id: SimId| world.sim(id).store + world.sim(id).grain + world.sim(id).coin;
    free.sort_by(|&a, &b| has(a).total_cmp(&has(b)).then(a.cmp(&b)));
    free
}

/// Whoever pays free miners: the chief, or failing that whoever has most.
fn paymaster(world: &World) -> Option<SimId> {
    let pays = |&id: &SimId| can_pay(world, id);
    let richest = || world.tribe.members.iter().copied().filter(pays).max_by(|&a, &b| world.sim(a).store.total_cmp(&world.sim(b).store).then(b.cmp(&a)));
    world.tribe.chief.filter(pays).or_else(richest)
}

fn can_pay(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && s.store >= KEPT_BACK + WAGE * FREE_TIME
}

/// The active tribe works what it has in reach, starting with what it is shortest of.
fn dig(world: &mut World) {
    let tribe = world.tribe.id;
    let ours: Vec<usize> = (0..world.land.mines.len()).filter(|&m| gives(world, &world.land.mines[m]) && world.land.owner[world.land.mines[m].cell] == tribe).collect();
    if ours.is_empty() {
        return;
    }
    let known = known(world, &world.tribe);
    let mut want = enough(world, &world.tribe, known);
    let adults = world.tribe.members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult()).count();
    for w in &mut want {
        // What they have no use for themselves, others may.
        *w = (TO_SELL * *w).max(2.0 + 0.02 * adults as f32);
    }
    let mut ours: Vec<usize> = ours.into_iter().filter(|&m| world.land.mines[m].kind.workable(known)).collect();
    let supplied = |world: &World, m: usize| {
        let k = world.land.mines[m].kind as usize;
        smiths_have(world, &world.tribe, k) / want[k]
    };
    // How much copper is to be had for ships, or for neighbours who sell to them, on top of all that.
    let abroad = |world: &World| {
        let k = Deposit::Copper as usize;
        let over = (smiths_have(world, &world.tribe, k) - want[k]).max(0.0);
        copper::open(world, tribe) + (copper::heard(world, tribe) - over).max(0.0)
    };
    let for_ships = |world: &World, m: usize| world.land.mines[m].kind == Deposit::Copper && abroad(world) > 0.0;
    ours.sort_by(|&a, &b| supplied(world, a).total_cmp(&supplied(world, b)).then(a.cmp(&b)));
    ours.retain(|&m| supplied(world, m) < DRIVEN || for_ships(world, m));
    if ours.is_empty() {
        return;
    }
    let (mut bound, mut free) = (driven(world), hired(world));
    let mut jobs = (FREE_SHARE * adults as f32).ceil() as usize;
    let mut unpaid = UNPAID;
    // As many again go for what strangers pay, if the chief hires them.
    let mut hands_abroad = jobs;
    let masons = tech::tribe_masters(world, Tech::Masonry);
    for m in ours {
        let Mine { cell, kind, .. } = world.land.mines[m];
        let k = kind as usize;
        let yields = yields(world, &world.land.mines[m]);
        let near = |world: &World, id: SimId| world.sim(id).camp == NO_CAMP || camp::distance(world, world.sim(id).camp, cell) <= REACH;
        // How many more it takes to have so many times what they want.
        let hands = |world: &World, times: f32, time: f32| {
            let short = times * want[k] - smiths_have(world, &world.tribe, k);
            ((short / (yields * time)).ceil().max(0.0) as usize).min(MOST_MINERS)
        };
        let wanted = hands(world, DRIVEN, BOUND_TIME);
        let crew = pick(world, &mut bound, wanted, near);
        let slaves = crew.len();
        let mut crew: Vec<(SimId, bool)> = crew.into_iter().map(|id| (id, true)).collect();
        let done = slaves as f32 * BOUND_TIME * yields;
        let short = want[k] - smiths_have(world, &world.tribe, k) - done;
        if short > 0.0 {
            let most = ((short / (yields * FREE_TIME)).ceil() as usize).min(MOST_MINERS - slaves.min(MOST_MINERS)).min(jobs);
            for id in pick(world, &mut free, most, near) {
                match paymaster(world).filter(|&p| p != id) {
                    Some(payer) => pay(world, payer, id),
                    None if unpaid > 0 => unpaid -= 1,
                    None => break,
                }
                jobs -= 1;
                crew.push((id, false));
            }
        }
        // What strangers want is the chief's to sell. The bound dig it for nothing, and free people for a wage, as long as
        // what a ship pays is more than that.
        let ours = crew.len();
        if for_ships(world, m) {
            let hands = |world: &World, dug: f32, time: f32| (((abroad(world) - dug) / (yields * time)).ceil().max(0.0) as usize).min(MOST_MINERS);
            let wanted = hands(world, 0.0, BOUND_TIME);
            crew.extend(pick(world, &mut bound, wanted, near).into_iter().map(|id| (id, true)));
            let sent = crew.len() - ours;
            if copper::pays(world, tribe, WAGE / yields) {
                let most = hands(world, sent as f32 * BOUND_TIME * yields, FREE_TIME).min(MOST_MINERS - sent).min(hands_abroad);
                for id in pick(world, &mut free, most, near) {
                    let Some(chief) = world.tribe.chief.filter(|&c| c != id && can_pay(world, c)) else { break };
                    pay(world, chief, id);
                    hands_abroad -= 1;
                    crew.push((id, false));
                }
            }
        }
        if !crew.is_empty() {
            let time = |crew: &[(SimId, bool)]| crew.iter().map(|c| if c.1 { BOUND_TIME } else { FREE_TIME }).sum::<f32>();
            // What is for neighbours lies with all the rest.
            let kept = if copper::open(world, tribe) > 0.0 { time(&crew[ours..]) / time(&crew) } else { 0.0 };
            let dug = work(world, m, &crew, masons);
            world.tribe.resources[kind as usize] += dug;
            if kept > 0.0 {
                copper::put_by(world, tribe, kept * world.land.mines[m].last_yield);
            }
        }
    }
}

/// Take the first few of some people who live near enough.
fn pick(world: &World, from: &mut Vec<SimId>, most: usize, near: impl Fn(&World, SimId) -> bool) -> Vec<SimId> {
    let mut taken = Vec::new();
    from.retain(|&id| {
        let goes = taken.len() < most && near(world, id);
        if goes {
            taken.push(id);
        }
        !goes
    });
    taken
}

/// A free miner's wage, in food and coin.
fn pay(world: &mut World, payer: SimId, id: SimId) {
    let wage = WAGE * FREE_TIME;
    let (eaten, coin) = guilds::wage(world, payer, id, wage, world.sim(payer).store);
    world.sim_mut(payer).store -= wage - coin;
    let s = world.sim_mut(id);
    s.starvation = (s.starvation - eaten).max(-1.0);
}

/// A crew spends its month at a mine. Each is free or bound. Returns what they got out.
pub(crate) fn work(world: &mut World, m: usize, crew: &[(SimId, bool)], masons: bool) -> f32 {
    let (month, tribe) = (world.month, world.tribe.id);
    let Mine { kind, rock, .. } = world.land.mines[m];
    let k = kind as usize;
    if world.land.mines[m].opened.is_none() {
        world.land.mines[m].opened = Some(month);
        let first = world.stats.mining.opened[k] == 0;
        world.stats.mining.opened[k] += 1;
        let text = if rock { format!("The {} opened {} {} mine", people(tribe), if kind == Deposit::Iron { "an" } else { "a" }, kind.name()) } else { format!("The {} began working the salt pans", people(tribe)) };
        world.chronicle(ChronicleKind::Discovery, 1 + first as u8, tribe, text);
    }
    // With good picks an hour in the rock is worth more. A salt pan takes a rake.
    let (mut hours, mut worth) = (0.0, 0.0);
    for &(id, bound) in crew {
        let time = if bound { BOUND_TIME } else { FREE_TIME };
        worth += time * if rock { tools::at_hand(world, id).picks } else { 1.0 };
        let s = world.sim_mut(id);
        s.mining = time;
        hours += time;
        if bound {
            s.mined_until = month + REMEMBERED;
            bondage::work_off(world, id, bondage::WORKED_OFF * time);
            world.stats.bondage.forced_work += time;
            world.stats.mining.slave_months += time;
        } else {
            world.stats.mining.free_months += time;
        }
    }
    let yields = yields(world, &world.land.mines[m]);
    let mine = &mut world.land.mines[m];
    // Of poor ore there is no end, and it takes no deeper shafts.
    let poor = mine.exhausted;
    let left = if poor { f32::INFINITY } else { mine.reserves };
    let (dug, by_hand) = ((worth * yields).min(left), (hours * yields).min(left));
    if !poor {
        mine.reserves -= dug;
    }
    mine.last_yield = dug;
    mine.depth += if rock && !poor { hours * DEEPER } else { 0.0 };
    mine.slaves = crew.iter().filter(|c| c.1).count() as u16;
    mine.miners = crew.len() as u16 - mine.slaves;
    let empty = !poor && mine.reserves <= 0.0;
    mine.exhausted |= empty;
    world.stats.mining.mined[k] += dug;
    world.stats.mining.poor[k] += if poor { dug } else { 0.0 };
    world.stats.tools.ore += (dug - by_hand) as f64;
    if rock {
        collapse(world, m, crew, masons);
    }
    if empty {
        world.stats.mining.exhausted += 1;
        let text = if rock { format!("The {} mine of the {} ran dry", kind.name(), people(tribe)) } else { format!("The salt pans of the {} gave out", people(tribe)) };
        world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
    }
    dug
}

/// Chance that a month's work at a mine kills someone.
pub(crate) fn danger(mine: &Mine, bound: bool, masons: bool) -> f32 {
    if !mine.rock {
        return 0.0;
    }
    let time = if bound { BOUND_TIME * EXPENDABLE } else { FREE_TIME };
    COLLAPSE * time * (1.0 + mine.depth / DEEP) * if masons { SHORED_UP } else { 1.0 }
}

/// The roof may come down on some of a crew.
fn collapse(world: &mut World, m: usize, crew: &[(SimId, bool)], masons: bool) {
    let mut dead: Vec<(SimId, bool)> = Vec::new();
    for &(id, bound) in crew {
        let risk = danger(&world.land.mines[m], bound, masons);
        if world.mining_rng.gen_bool(risk.min(1.0) as f64) {
            dead.push((id, bound));
        }
    }
    if dead.is_empty() {
        return;
    }
    for &(id, bound) in crew {
        let risk = BURIED_TOO * if bound { EXPENDABLE } else { 1.0 };
        if !dead.contains(&(id, bound)) && world.mining_rng.gen_bool(risk as f64) {
            dead.push((id, bound));
        }
    }
    for &(id, bound) in &dead {
        world.kill(id, DeathCause::MineAccident);
        let t = &mut world.stats.mining;
        *if bound { &mut t.bound_deaths } else { &mut t.free_deaths } += 1;
    }
    if dead.len() > 1 {
        world.stats.mining.collapses += 1;
        let (tribe, kind) = (world.tribe.id, world.land.mines[m].kind);
        let held = dead.iter().filter(|d| d.1).count();
        let who = if held == dead.len() { format!("{held}, all of them bound") } else if held > 0 { format!("{}, {held} of them bound", dead.len()) } else { dead.len().to_string() };
        let text = format!("The {} mine of the {} fell in and killed {who}", kind.name(), people(tribe));
        world.chronicle(ChronicleKind::Blood, 2, tribe, text);
        world.chronicle.last_mut().expect("just added").fallen = dead.iter().map(|d| d.0).collect();
    }
}

/// Whether someone bound has lately been made to work down a mine.
pub fn sent_down(world: &World, s: &Sim) -> bool {
    s.bond.is_some() && world.month < s.mined_until
}

// ---- Coins ----

/// The chief of the active tribe, and those with more than they need, have coins
/// struck from what silver there is. Copper has to do where there is none, or
/// where there is little coin about.
pub(crate) fn mint(world: &mut World, adults: &[SimId], most: f32, spare: impl Fn(&World, SimId) -> f32) {
    if ores::on(world) {
        return ores::mint(world, adults, most);
    }
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    let heads = world.tribe_population(&world.tribe).count().max(1) as f32;
    let mut about: f32 = adults.iter().map(|&id| world.sim(id).coin).sum();
    // Smiths have the first claim on some of the copper.
    let kept = SMITHS_SHARE * enough(world, &world.tribe, known(world, &world.tribe))[Deposit::Copper as usize] + copper::aside(world, world.tribe.id);
    for &id in adults {
        let s = world.sim(id);
        if s.coin >= most || s.starvation > 0.0 || s.is_bound(world.month) {
            continue;
        }
        let ruler = chief == Some(id);
        if ruler && money::on(world) && !money::would_strike(world, id, false) {
            continue;
        }
        let afford = if ruler { CHIEFS_COIN } else { MINT_SHARE * spare(world, id) / SEIGNIORAGE };
        let mut sum = afford.min(most - s.coin);
        for (kind, worth, fuel) in [(Deposit::Silver, SILVER_COIN, SILVER_COIN_FUEL), (Deposit::Copper, COPPER_COIN, COPPER_COIN_FUEL)] {
            let k = kind as usize;
            let mut have = world.tribe.resources[k];
            // Nobody strikes coins that buy less than the metal in them.
            let camp = world.sim(id).camp;
            if worth::on(world) && worth * worth::going(world, id).1 < price(kind) * market::rate(world, camp, market::ore(kind)) {
                continue;
            }
            if kind == Deposit::Copper {
                if world.tribe.resources[Deposit::Silver as usize] > 0.0 && about >= MODEST * heads {
                    continue;
                }
                have -= kept;
            }
            let metal = (sum / worth).min(have);
            let camp = world.sim(id).camp;
            if metal <= 0.01 || self::fuel(world, None, camp) < metal * fuel {
                continue;
            }
            let alloy = if crate::banking::on(world) && ruler && kind == Deposit::Silver {
                let copper = (world.tribe.resources[Deposit::Copper as usize] - kept).max(0.0);
                let fuel_left = self::fuel(world, None, camp) - metal * fuel;
                crate::banking::alloys(world, id, metal, copper.min(fuel_left / COPPER_COIN_FUEL))
            } else {
                0.0
            };
            let coin = if alloy > 0.0 { (metal + alloy) * worth } else { metal * worth };
            burn(world, None, camp, metal * fuel);
            world.tribe.resources[k] -= metal;
            if alloy > 0.0 {
                burn(world, None, camp, alloy * COPPER_COIN_FUEL);
                world.tribe.resources[Deposit::Copper as usize] -= alloy;
                ores::used(world, Deposit::Copper, alloy);
            }
            if crate::banking::on(world) && kind == Deposit::Silver {
                crate::banking::struck(world, id, chief.unwrap_or(id), metal, alloy, 0.0);
            }
            world.sim_mut(id).coin += coin;
            if !ruler {
                world.sim_mut(id).store -= SEIGNIORAGE * coin;
                if let Some(chief) = chief {
                    crate::household::put(world, chief, SEIGNIORAGE * coin);
                }
            }
            (sum, about) = (sum - coin, about + coin);
            world.stats.guilds.coin_minted += coin;
            let t = &mut world.stats.mining;
            *if kind == Deposit::Silver { &mut t.silver_coins_minted } else { &mut t.copper_coins_minted } += coin;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::UNREACHABLE;
    use crate::{farm, intertribal, politics, rest, trade, tribute};
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const CU: usize = Deposit::Copper as usize;
    const SN: usize = Deposit::Tin as usize;
    const FE: usize = Deposit::Iron as usize;
    const AG: usize = Deposit::Silver as usize;
    const SALT: usize = Deposit::Salt as usize;

    /// Where the two tribes of `world` camp, three steps apart on an open plain
    /// with woods next to the first.
    const HERE: usize = 27;
    const THERE: usize = 30;
    const WOODS: usize = 26;

    /// Two tribes of fed grown-ups who know nothing yet and hold a few parcels
    /// each. There is nothing in the ground but what a test puts there, and iron is
    /// as good as it ever gets (see `steel`).
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 24, steel: false, levant: false, emergent_money: false, ..Config::default() };
        let mut w = World::new(cfg, 42);
        let mut terrain = vec![Terrain::Plains; 64];
        terrain[WOODS] = Terrain::Forest;
        *w.land = Land::on(8, 600.0, terrain, &mut ChaCha8Rng::seed_from_u64(1));
        w.land.stock_wild(&mut ChaCha8Rng::seed_from_u64(2));
        for (t, camp) in [(0, HERE), (1, THERE)] {
            let id = w.tribes[t].id;
            w.tribes[t].cells = vec![camp];
            w.tribes[t].groves.clear();
            w.land.owner[camp] = id;
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.age, s.partner, s.patron, s.camp, s.tribe) = (300, None, None, camp, id);
                (s.store, s.grain, s.starvation, s.knows, s.carrying) = (0.0, 0.0, -1.0, 0, None);
            }
            w.tribes[t].chief = Some(w.tribes[t].members[0]);
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        (w, a, b)
    }

    fn mine(kind: Deposit, rock: bool) -> Mine {
        Mine { cell: HERE, kind, initial: 500.0, reserves: 500.0, opened: None, exhausted: false, depth: 0.0, miners: 0, slaves: 0, last_yield: 0.0, rock }
    }

    fn teach(w: &mut World, ids: &[SimId], techs: &[Tech]) {
        for &id in ids {
            w.sim_mut(id).knows |= tech::with(techs);
        }
    }

    fn plants(w: &World, c: usize) -> f32 {
        w.land.wild.as_ref().unwrap().stock[c][wild::PLANTS]
    }

    fn clear_woods(w: &mut World, left: f32) {
        w.land.wild.as_mut().unwrap().stock.iter_mut().for_each(|s| s[wild::PLANTS] = left);
    }

    /// Everyone in the second half of tribe `ids` belongs to the first of them.
    fn enslave(w: &mut World, ids: &[SimId], n: usize, kind: Kind) -> Vec<SimId> {
        let bound = ids[ids.len() - n..].to_vec();
        for &id in &bound {
            assert!(bondage::bind(w, id, ids[0], kind, 3.0));
        }
        bound
    }

    // ---- Without it ----

    #[test]
    fn switched_off_nothing_changes() {
        // From before there was anything in the ground, foraging and farming.
        for (farming_tribes, was) in [(0, 0x454b908b), (4, 0xd15df4bc)] {
            let cfg = Config { years: 40, farming_tribes, mining: false, horses: false, hierarchy: false, ..Config::default().lawful() };
            let untouched = World::new(cfg.clone(), 5).mining_rng;
            let mut w = World::new(cfg, 5);
            w.run();
            assert_eq!(w.fingerprint(), was, "{farming_tribes} farming tribes");
            assert!(w.mining_rng == untouched, "nobody drew from it");
            assert!(w.land.mines.is_empty() && w.stats.mining == Tally::default());
            assert!(w.tribes.iter().all(|t| t.resources == NO_ORE && !t.salted));
            assert!(w.sims.iter().all(|s| s.mining == 0.0 && s.mined_until == 0));
            assert_eq!(w.stats.deaths[DeathCause::MineAccident as usize], 0);
            assert_eq!([Tech::Copperworking, Tech::Saltmaking].map(|t| w.stats.inventions[t as usize]), [0, 0]);
        }
    }

    #[test]
    fn on_plain_squares_there_is_nothing_in_the_ground() {
        let run = |cfg: Config| {
            let mut w = World::new(Config { years: 20, farming_tribes: 4, ..cfg }, 3);
            let untouched = w.mining_rng.clone();
            w.run();
            assert!(!on(&w) && w.mining_rng == untouched && w.land.mines.is_empty());
            w.fingerprint()
        };
        let flat = Config { terrain: false, grid: 12, ..Config::default() };
        assert_eq!(run(flat.clone()), run(Config { mining: false, ..flat }));
        // Nor where nothing burns, or no wood runs out.
        run(Config { fire: false, ..Config::default() });
        run(Config { depletion: false, ..Config::default() });
    }

    // ---- The ground ----

    #[test]
    fn deposits_lie_where_they_should() {
        for seed in 0..12 {
            // With nothing beyond the sea, tin has to come from here.
            let cfg = Config { offmap: false, levant: false, ..Config::default() };
            let w = World::new(cfg.clone(), seed);
            let of = |kind: Deposit| w.land.mines.iter().filter(|m| m.kind == kind).collect::<Vec<_>>();
            for kind in Deposit::ALL {
                let (few, many) = PLENTY[kind as usize];
                let n = of(kind).len() as u32;
                assert!((few..=many).contains(&n), "seed {seed}: {n} of {}", kind.name());
                assert_eq!(w.stats.mining.placed[kind as usize], n);
            }
            for m in &w.land.mines {
                let ground = w.land.terrain[m.cell];
                let high = matches!(ground, Terrain::Hills | Terrain::Mountain);
                assert!(m.reserves > 0.0 && m.opened.is_none() && !m.exhausted);
                match m.kind {
                    Deposit::Salt if m.rock => assert!(matches!(ground, Terrain::Hills | Terrain::Desert)),
                    Deposit::Salt => assert!(w.land.is_coastal(m.cell) && !high),
                    _ => assert!(high && m.rock),
                }
            }
            let tin = of(Deposit::Tin);
            let far = tin.iter().filter(|m| w.land.hex_distance(tin[0].cell, m.cell) > 2 * TIN_COUNTRY).count();
            assert_eq!(far, 0, "seed {seed}: all the tin is in one place");
            assert_eq!(w.land.mines, World::new(cfg, seed).land.mines);
            // With ships from afar there is none, and everything else is where it was.
            let rest: Vec<Mine> = w.land.mines.iter().filter(|m| m.kind != Deposit::Tin).cloned().collect();
            assert_eq!(World::new(Config { levant: false, ..Config::default() }, seed).land.mines, rest);
        }
        // A small map, or one without a single hill, does as well as it can.
        for grid in [4, 7] {
            World::new(Config { grid, years: 1, ..Config::default() }, 1).run();
        }
        assert!(deposits(&Land::on(6, 300.0, vec![Terrain::Plains; 36], &mut ChaCha8Rng::seed_from_u64(1)), false, &mut ChaCha8Rng::seed_from_u64(1)).is_empty());
    }

    // ---- The forge ----

    /// What a smith with plenty of free time has made after some months.
    fn makes(w: &mut World, a: &[SimId], smith: SimId) -> [u8; 3] {
        w.activate(0);
        for _ in 0..8 {
            w.sim_mut(smith).starvation = -1.0;
            rest::spend_free_time(w, a, &vec![0.1; a.len()]);
        }
        w.activate(0);
        [Artifact::CopperWeapon, Artifact::BronzeWeapon, Artifact::IronWeapon].map(|x| w.sim(smith).goods[x as usize])
    }

    #[test]
    fn no_metal_weapon_without_ore_and_wood() {
        let forge = |techs: &[Tech], ore: Ores, wood: f32| {
            let (mut w, a, _) = world();
            teach(&mut w, &a[1..2], techs);
            w.tribes[0].resources = ore;
            clear_woods(&mut w, wood);
            let made = makes(&mut w, &a, a[1]);
            assert!(w.tribes[0].resources.iter().all(|&x| x >= 0.0));
            (made, w.tribes[0].resources, w.stats.mining)
        };
        let (copper, bronze) = ([1.5, 0.0, 0.0, 0.0, 0.0], [1.0, 0.3, 0.0, 0.0, 0.0]);
        let (made, left, tally) = forge(&[Tech::Copperworking], copper, 1.0);
        assert_eq!((made, left[CU], tally.copper_weapons), ([1, 0, 0], 0.5, 1));
        assert!(tally.charcoal_burned > 0.0);
        for (ore, wood) in [(NO_ORE, 1.0), ([0.9, 9.0, 9.0, 9.0, 9.0], 1.0), (copper, FLOOR)] {
            let (made, left, tally) = forge(&[Tech::Copperworking], ore, wood);
            assert_eq!((made, left, tally.charcoal_burned), ([0; 3], ore, 0.0));
        }
        let (made, left, _) = forge(&[Tech::BronzeWeapon], bronze, 1.0);
        assert_eq!(made, [0, 1, 0]);
        assert!((left[CU] - 0.2).abs() < 1e-5 && (left[SN] - 0.05).abs() < 1e-5);
        assert_eq!(forge(&[Tech::BronzeWeapon], [5.0, 0.2, 0.0, 0.0, 0.0], 1.0).0, [0; 3], "copper alone makes no bronze");
        assert_eq!(forge(&[Tech::Ironworking], [0.0, 0.0, 1.0, 0.0, 0.0], 1.0).0, [0, 0, 1]);
        assert_eq!(forge(&[Tech::Ironworking], [9.0, 9.0, 0.5, 9.0, 9.0], 1.0).0, [0; 3]);
        // Whoever knows both makes the better one if there is the ore for it.
        let both = [Tech::Copperworking, Tech::BronzeWeapon];
        assert_eq!(forge(&both, [4.0, 1.0, 0.0, 0.0, 0.0], 1.0).0, [0, 1, 0]);
        assert_eq!(forge(&both, [4.0, 0.0, 0.0, 0.0, 0.0], 1.0).0, [1, 0, 0], "no tin, so copper has to do");
    }

    #[test]
    fn patrons_order_no_weapon_that_there_is_no_ore_for() {
        let ordered = |ore: Ores| {
            let (mut w, a, _) = world();
            teach(&mut w, &a[1..2], &[Tech::Copperworking]);
            w.sim_mut(a[0]).store = 50.0;
            w.sim_mut(a[1]).patron = Some(a[0]);
            w.sim_mut(a[1]).goods[Artifact::CopperWeapon as usize] = 1;
            w.tribes[0].resources = ore;
            w.activate(0);
            for _ in 0..80 {
                w.sim_mut(a[1]).starvation = -1.0;
                rest::spend_free_time(&mut w, &a, &vec![0.1; a.len()]);
            }
            w.activate(0);
            (w.sim(a[0]).goods[Artifact::CopperWeapon as usize], w.tribes[0].resources[CU])
        };
        assert_eq!(ordered([1.0, 0.0, 0.0, 0.0, 0.0]), (1, 0.0));
        assert_eq!(ordered([0.9, 0.0, 0.0, 0.0, 0.0]), (0, 0.9));
    }

    #[test]
    fn smelting_thins_the_woods_and_stops_before_they_are_gone() {
        let (mut w, _, _) = world();
        w.tribes[0].resources = [0.0, 0.0, 1e6, 0.0, 0.0];
        smelt(&mut w, Some(0), HERE, Artifact::IronWeapon);
        assert!((plants(&w, WOODS) - (1.0 - IRON_FUEL / FOREST_WOOD)).abs() < 1e-5, "the forest first");
        assert_eq!(plants(&w, HERE), 1.0);
        let mut made = 1;
        while can_forge(&w, Some(0), HERE, &[Artifact::IronWeapon]) {
            smelt(&mut w, Some(0), HERE, Artifact::IronWeapon);
            made += 1;
            assert!(made < 1000);
        }
        let around: Vec<usize> = w.land.neighbours(HERE).into_iter().chain([HERE]).collect();
        assert!(around.iter().all(|&c| plants(&w, c) >= FLOOR - 1e-5));
        assert!(!can_forge(&w, Some(0), HERE, &[Artifact::IronWeapon]) && can_forge(&w, Some(0), HERE, &[Artifact::Shield]));
        assert!((w.stats.mining.charcoal_burned - made as f32 * IRON_FUEL).abs() < 0.01);
        assert_eq!(plants(&w, 0), 1.0, "nobody walks that far for wood");
        // It takes a while to grow back, and then they can go on.
        assert!(w.land.stripped[WOODS]);
        dawn(&mut w);
        assert!(w.stats.mining.deforested_months > 0);
        let mut months = 0;
        while !can_forge(&w, Some(0), HERE, &[Artifact::IronWeapon]) || w.land.stripped[WOODS] {
            wild::regrow(&mut w.land);
            dawn(&mut w);
            months += 1;
            assert!(months < 240);
        }
        assert!(months > 1);
        // Someone else's land is not theirs to clear.
        clear_woods(&mut w, FLOOR);
        w.land.wild.as_mut().unwrap().stock[WOODS][wild::PLANTS] = 1.0;
        assert!(can_forge(&w, Some(0), HERE, &[Artifact::IronWeapon]));
        w.land.owner[WOODS] = w.tribes[1].id;
        assert!(!can_forge(&w, Some(0), HERE, &[Artifact::IronWeapon]));
    }

    // ---- Coins ----

    #[test]
    fn silver_makes_good_coin_copper_small_change_and_nothing_none() {
        let mint = |ore: Ores, wood: f32| {
            let (mut w, a, _) = world();
            teach(&mut w, &a, &[Tech::Coinage]);
            clear_woods(&mut w, wood);
            w.sim_mut(a[1]).store = 200.0;
            w.tribes[0].resources = ore;
            w.activate(0);
            guilds::month(&mut w);
            w.activate(0);
            let coin: f32 = a.iter().map(|&id| w.sim(id).coin).sum();
            let t = &w.stats.mining;
            assert!((coin - w.stats.guilds.coin_minted).abs() < 1e-3 && (coin - t.silver_coins_minted - t.copper_coins_minted).abs() < 1e-3);
            let food: f32 = a.iter().map(|&id| w.sim(id).store).sum();
            assert!((food - 200.0).abs() < 1e-2, "nobody turns food into coin");
            (t.silver_coins_minted, t.copper_coins_minted, w.tribes[0].resources)
        };
        let ore = |kind: usize| std::array::from_fn(|k| if k == kind { 1.0 } else { 0.0 });
        let (silver, copper, left) = mint(ore(AG), 1.0);
        assert!((silver - 8.0).abs() < 1e-3 && copper == 0.0 && left[AG].abs() < 1e-5, "{silver} {copper}");
        let (silver, copper, _) = mint(ore(CU), 1.0);
        assert!(silver == 0.0 && (copper - 1.5).abs() < 1e-3, "{silver} {copper}");
        assert_eq!(mint(NO_ORE, 1.0), (0.0, 0.0, NO_ORE), "however much food they have");
        assert_eq!(mint(ore(AG), FLOOR), (0.0, 0.0, ore(AG)), "nor without charcoal");
        assert_eq!(mint([0.0, 5.0, 5.0, 0.0, 5.0], 1.0).0, 0.0, "nobody takes iron for money");
    }

    #[test]
    fn those_who_have_silver_think_of_coins_first() {
        let (mut w, _, _) = world();
        let mut likely = |ore: Ores| {
            w.tribe.resources = ore;
            coin_metal(&w)
        };
        let (none, copper, silver) = (likely(NO_ORE), likely([1.0, 0.0, 0.0, 0.0, 0.0]), likely([0.0, 0.0, 0.0, 1.0, 0.0]));
        assert!(silver > copper && copper > none && none == 1.0);
    }

    // ---- Salt ----

    #[test]
    fn salt_halves_what_spoils_and_saves_food_on_the_road() {
        let spoiled = |salt: f32| {
            let (mut w, a, _) = world();
            w.cfg.forced_policy = Some(politics::Policy::Equal);
            w.tribes[0].resources[SALT] = salt;
            w.activate(0);
            month(&mut w);
            // Grain in a pit, which nobody has to eat from.
            let keeps = farm::grain_spoilage(&w, &a[..1]);
            (keeps, w.tribe.resources[SALT], w.stats.mining.salted_months, w)
        };
        let need = SALT_NEED * 24.0;
        let (dry, left, months, mut with) = spoiled(1.0);
        assert!((left - (1.0 - need)).abs() < 1e-5 && months == 1);
        let (damp, left, months, mut without) = spoiled(0.5 * need);
        assert_eq!((left, months), (0.5 * need, 0), "too little to do any good");
        assert!((dry - 0.5 * damp).abs() < 1e-6 && damp > 0.0);
        // What everyone eats from keeps as well.
        let store = |w: &mut World| {
            for id in w.tribe.members.clone() {
                w.sim_mut(id).store = 50.0;
            }
            crate::food::food_stage(w);
            w.tribe.members.iter().map(|&id| w.sim(id).store).sum::<f32>()
        };
        assert!(store(&mut with) > store(&mut without) + 5.0);
        with.activate(0);
        without.activate(0);
        assert_eq!((road_loss(&with, 0, None), road_loss(&without, 0, None)), (SALTED_ROAD, 1.0));
    }

    // ---- Down the mine ----

    #[test]
    fn the_bound_go_first_and_free_people_for_a_wage() {
        let (mut w, a, _) = world();
        teach(&mut w, &a, &[Tech::Copperworking]);
        w.land.mines = vec![mine(Deposit::Silver, true), mine(Deposit::Iron, true)];
        w.sim_mut(a[0]).store = 100.0;
        w.sim_mut(a[0]).grain = 3.0;
        let bound = enslave(&mut w, &a, 4, Kind::Slave);
        w.activate(0);
        month(&mut w);
        assert!(bound.iter().all(|&id| w.sim(id).mining == BOUND_TIME && sent_down(&w, w.sim(id))));
        let free: Vec<SimId> = a[..20].iter().copied().filter(|&id| w.sim(id).mining > 0.0).collect();
        assert!(!free.is_empty() && !free.contains(&a[0]), "the chief doesn't dig");
        assert!(free.iter().all(|&id| w.sim(id).mining == FREE_TIME && !sent_down(&w, w.sim(id))));
        assert!(w.sim(a[0]).store < 100.0);
        let m = &w.land.mines[0];
        assert_eq!((m.slaves, m.miners, m.opened), (4, free.len() as u16, Some(0)));
        assert!((w.tribe.resources[AG] - m.last_yield).abs() < 1e-6 && (m.reserves + m.last_yield - 500.0).abs() < 1e-3 && m.depth > 0.0);
        assert_eq!(w.land.mines[1].opened, None, "nobody here can smelt iron");
        assert_eq!((w.stats.mining.slave_months, w.stats.bondage.forced_work), (2.0, 2.0));
        let told = |w: &World, what: &str| w.chronicle.iter().filter(|e| e.text.contains(what)).count();
        assert_eq!(told(&w, "opened a silver mine"), 1);
        month(&mut w);
        assert_eq!(told(&w, "opened a silver mine"), 1, "only once");
        // It gives them less time for anything else, and is over when they stop.
        assert!(w.sim(bound[0]).home_time() < 0.6 && w.sim(bound[0]).away() >= BOUND_TIME);
        w.land.mines[0].reserves = 0.01;
        month(&mut w);
        assert!(w.land.mines[0].exhausted && w.stats.mining.exhausted == 1 && told(&w, "ran dry") == 1);
        w.cfg.lasting_metal = false;
        month(&mut w);
        assert!(a.iter().all(|&id| w.sim(id).mining == 0.0));
        // Unless they make do with the poor ore: a fifth as much, no deeper, for ever.
        w.cfg.lasting_metal = true;
        let depth = w.land.mines[0].depth;
        for _ in 0..3 {
            w.tribe.resources = NO_ORE;
            month(&mut w);
            let m = &w.land.mines[0];
            let hours = m.slaves as f32 * BOUND_TIME + m.miners as f32 * FREE_TIME;
            assert!(hours > 0.0 && (m.last_yield - POOR * YIELD[m.kind as usize] * hours).abs() < 1e-5, "{m:?}");
            assert!(m.exhausted && m.depth == depth);
        }
        assert!(w.stats.mining.exhausted == 1 && told(&w, "ran dry") == 1 && w.stats.mining.poor[w.land.mines[0].kind as usize] > 0.0);
    }

    #[test]
    fn worn_out_weapons_are_melted_down_but_tools_are_not() {
        let left = |lasting_metal: bool, a: Artifact| {
            let (mut w, ..) = world();
            w.cfg.lasting_metal = lasting_metal;
            w.tribe.resources = NO_ORE;
            scrap(&mut w, 0, a);
            assert_eq!(w.tribe.resources, w.stats.mining.scrapped);
            w.tribe.resources
        };
        assert_eq!(left(true, Artifact::BronzeWeapon), [0.8 * SCRAP, 0.25 * SCRAP, 0.0, 0.0, 0.0]);
        assert_eq!(left(true, Artifact::Chariot)[0], 0.6 * SCRAP);
        for (lasting, a) in [(false, Artifact::BronzeWeapon), (true, Artifact::IronTools), (true, Artifact::Bow)] {
            assert_eq!(left(lasting, a), NO_ORE);
        }
    }

    #[test]
    fn convicts_dig_before_debtors_and_work_off_what_they_owe() {
        let (mut w, a, _) = world();
        teach(&mut w, &a, &[Tech::Saltmaking]);
        w.land.mines = vec![mine(Deposit::Salt, false)];
        let debtors = enslave(&mut w, &a, 1, Kind::Debt);
        let convicts = enslave(&mut w, &a[..23], 1, Kind::Penal);
        w.activate(0);
        assert_eq!(driven(&w), [convicts[0], debtors[0]]);
        let owed = w.sim(convicts[0]).bond.unwrap().owed;
        month(&mut w);
        assert!(w.sim(convicts[0]).bond.unwrap().owed < owed);
        assert!(w.chronicle.iter().any(|e| e.text.contains("began working the salt pans")));
    }

    #[test]
    fn mines_fall_in_and_masons_and_freedom_make_it_less_likely() {
        let deaths = |rock: bool, slaves: bool, masons: bool| {
            let (mut w, a, _) = world();
            let mut shaft = mine(Deposit::Silver, rock);
            shaft.depth = 60.0;
            w.land.mines = vec![shaft];
            w.activate(0);
            let crew: Vec<(SimId, bool)> = a[1..7].iter().map(|&id| (id, slaves)).collect();
            for _ in 0..4000 {
                collapse(&mut w, 0, &crew, masons);
                crew.iter().for_each(|c| w.sim_mut(c.0).alive = true);
            }
            let t = &w.stats.mining;
            assert_eq!(w.stats.deaths[DeathCause::MineAccident as usize], t.bound_deaths + t.free_deaths);
            assert_eq!(if slaves { t.free_deaths } else { t.bound_deaths }, 0);
            assert_eq!(t.collapses as usize, w.chronicle.iter().filter(|e| e.text.contains("fell in and killed") && e.fallen.len() > 1).count());
            t.bound_deaths + t.free_deaths
        };
        let (bound, shored, free) = (deaths(true, true, false), deaths(true, true, true), deaths(true, false, false));
        assert!(bound > 50 && shored < bound && free < bound, "{bound} {shored} {free}");
        assert_eq!(deaths(false, true, false), 0, "a salt pan has no roof");
        let deep = Mine { depth: 40.0, ..mine(Deposit::Tin, true) };
        assert!((danger(&deep, true, true) / danger(&deep, true, false) - SHORED_UP).abs() < 1e-5);
        assert!(danger(&deep, true, false) > 2.9 * danger(&mine(Deposit::Tin, true), true, false));
    }

    #[test]
    fn the_mine_drives_the_bound_to_run_and_to_rise() {
        let (mut w, a, _) = world();
        w.sim_mut(a[0]).grain = 60.0;
        let bound = enslave(&mut w, &a, 6, Kind::Slave);
        let urge = |w: &World| bondage::urge_to_run(w, 0, bound[0]);
        let rising = |w: &World| bondage::revolt_chance(w, 0).expect("there are enough of them").0;
        let before = (urge(&w), rising(&w));
        bound.iter().for_each(|&id| w.sim_mut(id).mined_until = REMEMBERED);
        let after = (urge(&w), rising(&w));
        assert!(after.0 > 1.5 * before.0 && after.1 > 1.5 * before.1, "{before:?} {after:?}");
        w.month = REMEMBERED;
        assert_eq!((urge(&w), rising(&w)), before, "it wears off");
    }

    // ---- Abroad ----

    /// Months of barter between the two tribes of `world`, who are on good terms.
    fn barter(ore: Ores, techs: &[Tech]) -> World {
        let (mut w, a, b) = world();
        // Nobody eats in these months, and with free prices whoever sells would soon have food enough.
        w.cfg.free_prices = false;
        w.tribes[0].resources = ore;
        teach(&mut w, &b, techs);
        w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.8);
        assert!(w.land.distance(HERE, THERE) < UNREACHABLE);
        a.iter().for_each(|&id| w.sim_mut(id).starvation = 0.0);
        for _ in 0..30 {
            w.sim_mut(b[0]).store = 100.0;
            trade::dawn(&mut w);
            trade::month(&mut w);
        }
        for k in 0..Deposit::COUNT {
            let all = w.tribes[0].resources[k] + w.tribes[1].resources[k];
            assert!((all - ore[k]).abs() < 1e-3 && w.tribes[0].resources[k] >= 0.0, "none of it is lost");
        }
        w
    }

    #[test]
    fn ore_and_salt_go_to_those_who_have_none() {
        let ore = [0.0, 6.0, 0.0, 6.0, 20.0];
        let w = barter(ore, &[Tech::BronzeWeapon, Tech::Coinage]);
        let got = w.tribes[1].resources;
        assert!(got[SN] > 0.5 && got[AG] > 0.5 && got[SALT] > 0.5, "{got:?}");
        assert_eq!(w.stats.mining.traded[SN], got[SN]);
        let paid: f32 = w.tribes[0].members.iter().map(|&id| w.sim(id).store + (0.0 - w.sim(id).starvation).max(0.0)).sum();
        assert!(paid > 1.0, "and they pay for it: {paid}");
        assert!(w.stats.trade.trips > 0 && w.land.road[HERE] > 0.0, "somebody walked");
        // Nobody buys tin who can make nothing of it.
        assert_eq!(barter(ore, &[]).tribes[1].resources[SN], 0.0);
    }

    #[test]
    fn what_robbers_get_on_the_way_is_theirs() {
        let (mut w, _, _) = world();
        w.tribes[0].resources = [0.0, 4.0, 0.0, 0.0, 0.0];
        ship(&mut w, Deposit::Tin, 3.0, (0, 1), None);
        let band = w.tribes[1].id;
        ship(&mut w, Deposit::Tin, 3.0, (0, 1), Some(band));
        assert_eq!((w.tribes[0].resources[SN], w.tribes[1].resources[SN]), (0.0, 4.0), "no more than there is");
        assert_eq!((w.stats.mining.traded[SN], w.stats.mining.looted[SN]), (3.0, 1.0));
    }

    #[test]
    fn raiders_overlords_and_founders_take_their_part() {
        let (mut w, a, _) = world();
        let had = [10.0, 0.0, 10.0, 0.0, 20.0];
        let total = |w: &World| -> f32 { w.tribes.iter().flat_map(|t| t.resources).sum() };
        w.tribes[1].resources = had;
        intertribal::plunder(&mut w, 0, 1, None, a[1], &a[1..7]);
        let got = w.tribes[0].resources;
        assert!(got[CU] > 0.5 && got[SALT] > got[CU] && total(&w) == 40.0, "{got:?}");
        assert_eq!(w.stats.mining.looted, got);
        assert!(got.iter().sum::<f32>() <= 6.0 * RAIDER_CARRIES + 1e-3, "as much as they can carry");

        w.tribes[0].resources = NO_ORE;
        w.tribes[1].resources = had;
        tribute::pay(&mut w, 1, 0);
        assert!(w.tribes[0].resources[FE] > 0.0 && w.tribes[1].resources[FE] < 10.0);
        assert!((total(&w) - 40.0).abs() < 1e-3);

        let mut band = Tribe::new(99, w.cfg.election);
        band.members = w.tribes[1].members.split_off(18);
        w.tribes[1].resources = had;
        share_out(&mut w, Some(1), &mut band);
        assert!(band.resources[SALT] > 0.0 && (band.resources[SALT] + w.tribes[1].resources[SALT] - 20.0).abs() < 1e-4);

        w.tribes[0].resources = NO_ORE;
        take_all(&mut w, 1, 0, true);
        assert_eq!(w.tribes[1].resources, NO_ORE);
        assert!(w.tribes[0].resources[SALT] > 0.0);
    }

    // ---- Whole worlds ----

    #[test]
    fn a_whole_world_digs_smelts_and_trades() {
        let run = || {
            let mut w = World::new(Config { years: 90, farming_tribes: 4, tech_eras: false, homes: false, own_metal: false, lifetimes: false, manors: false, provisioned_bondage: false, coastal_readiness: false, satraps: false, generals: false, honors: false, ..Config::default() }, 1);
            while w.month < 90 * 12 && !w.is_extinct() {
                w.step_month();
                for t in &w.tribes {
                    assert!(t.resources.iter().all(|&x| x >= 0.0 && x.is_finite()), "{:?}", t.resources);
                }
                // Nobody is away more than a whole month, at any point in the run.
                for s in w.population() {
                    assert!(s.away() <= 1.0 + 1e-4 && s.home_time() >= 0.0, "month {}: {:?} away {}", w.month, s.role, s.away());
                }
            }
            // Coin may end a hair below nothing from rounding, never more.
            for s in w.population() {
                assert!(s.coin >= -1e-4, "coin {}", s.coin);
            }
            w
        };
        let (w, again) = crate::twice(run);
        let t = &w.stats.mining;
        assert!(t.copper_weapons > 0 && t.salted_months > 0 && t.charcoal_burned > 0.0, "{t:?}");
        assert!(t.opened[CU] > 0 && t.mined[CU] + t.scrapped[CU] >= t.copper_weapons as f32 && t.slave_months + t.free_months > 0.0, "{t:?}");
        assert!((w.stats.guilds.coin_minted - t.silver_coins_minted - t.copper_coins_minted).abs() < 0.05 * w.stats.guilds.coin_minted.max(1.0));
        for m in &w.land.mines {
            assert!(m.reserves >= 0.0 && m.exhausted == (m.reserves <= 0.0));
        }
        assert_eq!((w.fingerprint(), t), (again.fingerprint(), &again.stats.mining));
    }
}
