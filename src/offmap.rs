//! What lies beyond the sea: distant realms, those who come from there, and those who go.
//!
//! The island is not all there is. Over the horizon lie a few **realms** that nobody here has
//! ever seen the whole of. All there is to them is what they have to sell, how near they are to
//! war or ruin (their `turmoil`), and how glad they have been of what they got here. War breaks
//! out there by itself now and then, and a sun that goes dim here is dim there too.
//!
//! A coast draws ships from afar once people work copper or know how to sail there.
//! **Ships** from there put in at the coast in the sailing months: at camps with many people and
//! a market, and sooner where the last one did well. They bring tin, which there is none
//! of on the island (see `mining`), and fine things, for food or coin, and buy cloth, grain and what is made here. When there
//! is war beyond the sea few come and what they have is dear. A merchant house with a ship can go
//! and see for itself, once it has heard of a place to go to.
//!
//! **Raiders** come by the same way: people whom their own world has no more room for. They know
//! from others who is rich and who is weak. A chief can fight them, pay them to go away, or give them a beach
//! to live on and have them fight for the island. Those who win and have nowhere to go back to
//! stay, with their own tongue, faith and ways. In an apocalyptic world a great disaster sets whole
//! peoples moving, and they come in waves; even in a usual world a rare wave may come, as great as the island
//! is crowded (see `sea_peoples`).
//!
//! **Corsairs** live off all this traffic: they lie in wait for merchantmen on the open sea, and for whatever sails
//! along the island's own coasts. The more there is to take and the less order there is over there, the more of them.
//!
//! And **some leave**. The hungry, the crowded, those who pay too much, pray otherwise or lost a
//! war or a feud, and live by the sea with boats, may sail away with their households and not come back.
//! Not all arrive. The children of those who do live on over there, and some day they may return: to
//! trade, to ask for a place to live, or to take it.
//!
//! Everyone comes and goes by water. With `--no-offmap` the island is alone in the world. Draws from
//! `World::offmap_rng`.

use crate::banking::{self, Holder};
use crate::ancestors;
use crate::belief;
use crate::bandits::Load;
use crate::camp::{self, NO_CAMP};
use crate::climate;
use crate::copper;
use crate::cloth;
use crate::crews;
use crate::culture::{self, Customs};
use crate::disasters::Kind;
use crate::eras;
use crate::farm;
use crate::genes::{Genome, Trait};
use crate::guilds;
use crate::herds;
use crate::intertribal;
use crate::land::NO_OWNER;
use crate::levant::{self, Cult};
use crate::luxury::{self, Luxury};
use crate::market;
use crate::marriage;
use crate::maths::pick;
use crate::mining::{self, Deposit};
use crate::missions;
use crate::money;
use crate::ores;
use crate::names::{FAMILY_COUNT, Language};
use crate::outcasts;
use crate::pantheon;
use crate::piracy::Robbed;
use crate::politics;
use crate::publicworks;
use crate::sea_peoples;
use crate::ships::{self, Hull};
use crate::sim::{DeathCause, Sex, SimId, ages};
use crate::specialists;
use crate::tech::{self, Knowledge, Tech};
use crate::tongue;
use crate::trade;
use crate::tribute;
use crate::warbands;
use crate::worth;
use crate::world::{ChronicleKind, Config, MAX_FOUNDING_TRIBES, Tribe, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

// ---- The realms ----

/// How many there are, and the old range of years for the first ships to find the island.
pub(crate) const REALMS: usize = 3;
const FOUND: (u32, u32) = (60, 160);
/// What each of them has to sell. Only the first has tin.
const WARES: [&[Luxury]; REALMS] = [&[Luxury::Amber, Luxury::Furs], &[Luxury::Incense, Luxury::Spices, Luxury::Glass], &[Luxury::Wine, Luxury::Jewelry]];
const TIN_REALM: usize = 0;
/// Monthly chance that war breaks out in one, how bad it gets, and what is left of it a month later.
const FLARES: f64 = 1.0 / (12.0 * 45.0);
const FLARES_DOOM: f64 = 1.0 / (12.0 * 20.0);
const FLARE: (f32, f32) = (0.5, 1.0);
const CALMS: f32 = 0.982;
const CALMS_DOOM: f32 = 0.99;
/// What a month without sun adds to it at its darkest, and what a great disaster here does,
/// which is felt as far away as that. In an apocalyptic world droughts shake them too.
const SUNLESS: f32 = 0.08;
const SUNLESS_DOOM: f32 = 0.14;
const SHAKEN: f32 = 0.3;
const SHAKEN_DOOM: f32 = 0.5;
const PARCHED_DOOM: f32 = 0.25;
/// Turmoil from which people here notice that the ships stay away.
const CUT_OFF: f32 = 0.5;

// ---- Ships from there ----

/// Monthly chance in season that one calls from a realm at peace, that nobody has been to
/// this coast from or that is as fond of it as can be.
const CALLS: (f64, f64) = (0.015, 0.12);
/// How much of what a realm thinks of the island is what its last ship did here, and the food or coin that
/// makes a voyage well worth it, and what a cargo to take home counts for next to that.
const WORD: f32 = 0.35;
const GOOD_VOYAGE: f32 = 12.0;
const HOMEWARD: f32 = 0.3;
/// Fewest people in a camp for anyone to stop there, and how much sooner they do at a market.
const PORT: usize = 8;
const MARKET: f32 = 3.0;
/// Measures of tin on board, most of each fine thing, and the coin or silver they came with.
const TIN: (f32, f32) = (8.0, 20.0);
const LOT: u32 = 3;
const PURSE: (f32, f32) = (1.0, 5.0);
/// The least they ask next to what things usually go for here, and how much more with war at home. They
/// try for what a thing goes for at the market first, and come down in so many steps.
pub(crate) const MARKUP: f32 = 1.3;
const DEARER: f32 = 2.0;
/// How much of a load of food is fit to sell once it is there, or what it saves them to eat it on the way.
pub(crate) const GETS_HOME: f32 = 0.7;
const HAGGLES: u32 = 3;
/// Most camps a ship puts in at on one voyage, what it has to have made to go home before, and how much a
/// camp a few parcels further along counts for next to the nearest.
const STOPS: usize = 4;
const CONTENT: f32 = 8.0;
const NEARER: f32 = 4.0;
/// How much likelier than an unknown port one is where the last ship did as well as can be, and
/// where it had nothing at all.
const LIKED: f32 = 4.0;
const SHUNNED: f32 = 0.25;
/// What is thought of a port nobody has been to, so that it counts for as much as any.
pub(crate) const NO_WORD: f32 = (1.0 - SHUNNED) / (LIKED - SHUNNED);
/// The tin that people who work copper take to see what it does, having never had any.
const A_LITTLE: f32 = 1.0;
/// Share of what their neighbours are short of that people on the coast buy to sell on.
const TO_SELL_ON: f32 = 0.7;
/// Years after somebody here first worked iron from which ships have coins on board.
const COINS_LATER: u32 = 100;
/// Share of their coin that the rich of a camp would put into tin.
const FOR_TIN: f32 = 0.5;
/// Most bolts and pieces of finery a ship takes home, and most grain it buys.
const BOLTS: usize = 4;
const GRAIN: f32 = 12.0;
/// Months before the chronicle tells of another ship.
const TOLD_AGAIN: u32 = 12 * 12;

// ---- Houses that go there ----

/// Monthly chance in season that a house with a ship sends it, the coin it takes, and how much
/// it brings home for each of coin.
const SAILS: f64 = 0.05;
const STAKE: (f32, f32) = (6.0, 40.0);
const RETURN: (f32, f32) = (1.3, 2.2);
/// Parcels of open sea there and back, the most on board, and share of what it made that its people have.
const OPEN_SEA: usize = 40;
const HANDS: usize = 6;
const DIVIDEND: f32 = 0.3;

// ---- Corsairs ----

/// How many there are at the least, what war over there and good trade add to that, how much more an apocalyptic
/// world does, and how fast it changes in a month.
const LURK: f32 = 0.05;
const LAWLESS: f32 = 0.6;
const PREY: f32 = 0.3;
const RUIN: f32 = 1.5;
const GATHER: f32 = 0.05;
/// Chance that they take a merchantman on its way here or a house's ship on the open sea, and that they come upon somebody off
/// the coast, when the sea is full of them.
const TAKE: f32 = 0.3;
const OFF_THE_COAST: f32 = 0.12;
/// Load that is well worth it, as food; men in a crew; what is left of the chance where there is a galley to send
/// along, and how much better those do in a fight.
const TREASURE: f32 = 12.0;
const CREW: f32 = 12.0;
const CONVOY: f32 = 0.35;
const RAMS: f32 = 2.0;
/// Share of a load they take, chance that each on board dies in the fight, most they carry off, and how feared the waters
/// are after.
const TAKEN: f32 = 0.8;
const SLAIN: f64 = 0.12;
const HELD: usize = 3;
const SHY: f32 = 0.3;
/// Whom they answer to, for those who ask by tribe id.
const NOBODY: u32 = u32::MAX;

// ---- Raiders ----

/// Monthly chance in season that a fleet comes, with the realms at peace and at their worst, and how much
/// likelier it is in an apocalyptic world.
const FLEETS: (f64, f64) = (1.0 / (12.0 * 150.0), 1.0 / (12.0 * 12.0));
const DOOM: f64 = 5.0;
/// Ships in one, by whether the world is an apocalyptic one, and fighters in each.
const SHIPS: [(u32, u32); 2] = [(1, 3), (3, 8)];
const FIGHTERS: usize = 11;
/// People on the coast for each ship after the first: with fewer there isn't enough to share out.
const TO_A_SHIP: [usize; 2] = [70, 35];
/// Fleets in a wave, the months over which they come, the years until there can be another,
/// the turmoil abroad that sets one off even without a disaster here (apocalyptic only), and
/// for usual worlds: the monthly chance of a rare wave (MTTH 800 years), the turmoil it sparks,
/// and the ships and coastal cap of fleets arriving in it.
const WAVE: (u32, u32) = (3, 6);
const WAVE_LASTS: (u32, u32) = (4, 60);
const WAVES_APART: u32 = 12 * 8;
const TURMOIL_WAVE: f32 = 0.85;
const RARE_WAVE: f64 = 1.0 / (12.0 * 800.0);
const WAVE_TURMOIL: f32 = 0.75;
const WAVE_SHIPS: (u32, u32) = (2, 5);
const WAVE_TO_A_SHIP: usize = 45;
/// How likely those who come are to have nothing to go back to, in quiet times and at the
/// worst, by whether the world is an apocalyptic one, and women and children for each fighter then.
const HOMELESS: [(f32, f32); 2] = [(0.2, 0.8), (0.45, 0.95)];
const FAMILIES: f32 = 0.7;
/// How likely the islanders have to think it that they lose before a chief who wants no fight pays,
/// and how much bolder ambition makes them.
const FEARS: f32 = 0.4;
const BOLD: f32 = 0.4;
/// Share of what a camp has that buys raiders off, the least and most that they take for each fighter
/// (in months of food's worth), how much bulky food a ship's hold carries home, and how much sooner
/// others come where someone has paid, for so many months.
const DANEGELD: f32 = 0.3;
const EACH: f32 = 0.5;
const MOST_EACH: f32 = 2.5;
const SOFT: f32 = 1.6;
const REMEMBERED: u32 = 12 * 25;
/// Ambition of a chief who would sooner have them as followers, if they have nowhere to go.
const TAKES_ON: f32 = 55.0;
/// How feared a coast is after a raid, and how people feel about those who settled there by force.
const FEARED: f32 = 0.5;
const HATED: f32 = 0.6;
/// Months of food for each that those who mean to stay have with them, and most parcels they hold at first.
const PROVISIONS: f32 = 5.0;
/// Grain each grown-up of them brings to sow and to eat till it is ripe, as months of food.
const SEED_CORN: f32 = 6.0;
const HOLDING: usize = 5;

// ---- Those who leave ----

/// Monthly chance in season that people sail away from a camp where things are as bad as can
/// be, how bad they have to be for someone to go, and the share of a camp that does at most.
const LEAVES: f64 = 1.0 / 90.0;
const FED_UP: f32 = 0.4;
const MOST_LEAVE: f32 = 0.3;
/// Fewest who go, and people in a boat and most boats, or in a ship with a sail.
const FEWEST: usize = 5;
const IN_A_BOAT: usize = 7;
const BOATS: usize = 3;
/// Months after a people has seen some leave before others do.
const AFTER: u32 = 12 * 4;
/// Chance that they are never heard of again, in a boat or under sail.
const LOST: [f64; 2] = [0.35, 0.15];
/// Years before their children's children think of the island, the yearly chance that they come after that,
/// how fast they grow over there, and how far their ways drift in a century.
const GENERATIONS: u32 = 50;
const COMES_BACK: f64 = 0.012;
/// How likely those who come in peace want no more than to trade, if all is well over there.
const TRADES: f64 = 0.65;
const GROW: f32 = 1.008;
const DRIFT: f32 = 0.35;
/// Most who come home at once, and people of whom enough is remembered to tell what their children are like.
const PARTY: usize = 30;
const KEPT: usize = 8;
/// Months that a landing can be seen on the map.
const SHOWN: u32 = 12;

/// Why people leave for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Famine,
    Crowding,
    Dues,
    Faith,
    Defeat,
    Feud,
    Exile,
    Fortune,
}

pub const WHYS: usize = 8;

impl Why {
    pub const ALL: [Why; WHYS] = [Why::Famine, Why::Crowding, Why::Dues, Why::Faith, Why::Defeat, Why::Feud, Why::Exile, Why::Fortune];

    pub fn name(self) -> &'static str {
        ["hunger", "crowding", "dues", "their faith", "defeat", "feuds", "exile", "fortune"][self as usize]
    }

    fn told(self) -> &'static str {
        match self {
            Why::Famine => "with nothing left to eat",
            Why::Crowding => "for want of land to live on",
            Why::Dues => "sooner than pay what was asked of them any longer",
            Why::Faith => "to pray as they liked",
            Why::Defeat => "sooner than live under those who had beaten them",
            Why::Feud => "to get away from those who wanted them dead",
            Why::Exile => "since nobody on the island would have them",
            Why::Fortune => "to seek fortune and wives beyond the sea",
        }
    }

    /// Whether they think of whoever stayed as people who wronged them.
    fn bitter(self) -> bool {
        !matches!(self, Why::Famine | Why::Crowding)
    }
}

/// A country beyond the sea.
#[derive(Clone, Debug)]
pub struct Realm {
    pub name: String,
    pub(crate) language: Language,
    pub(crate) customs: Customs,
    /// The cult of its people, where the island has the old cults (see `levant`), and their faith once somebody has
    /// brought it to the island (see `missions`).
    pub(crate) cult: Option<&'static Cult>,
    pub(crate) faith: Option<u32>,
    /// How near it is to war or ruin, and how glad its merchants are of the island, 0 to 1.
    pub turmoil: f32,
    pub drawn: f32,
    /// What its ships think of the camps they have put in at, 0 to 1, by parcel.
    pub(crate) ports: BTreeMap<usize, f32>,
    /// When a ship from there last called.
    pub called: Option<u32>,
    /// Share of working copies of the lactase gene among its people.
    pub(crate) lactase: f64,
    /// Whether people here know that it is cut off.
    missed: bool,
}

/// People who sailed away, and what became of them as far as anyone will ever know.
#[derive(Clone, Debug)]
pub struct Voyagers {
    /// The people they left, by tribe id.
    pub from: u32,
    pub month: u32,
    pub heads: u32,
    pub why: Why,
    pub lost: bool,
    /// When their descendants came back.
    pub returned: Option<u32>,
    language: Language,
    customs: Customs,
    faith: u32,
    /// All their gods with the share of each, where people have many (see `pantheon`).
    gods: Vec<(u32, f32)>,
    ancestry: [f32; MAX_FOUNDING_TRIBES],
    lactase: f64,
    genomes: Vec<Genome>,
    knows: Knowledge,
}

/// What came ashore somewhere, for those who look at the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landfall {
    Merchants,
    Raiders,
    Settlers,
    Leaving,
}

/// All that is known of the world beyond the sea.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub realms: Vec<Realm>,
    /// Which parcels of coast lie on the open sea.
    shore: Vec<bool>,
    /// The month ships find the island under the old rule.
    found: u32,
    /// Once ships have found a ready coast, word of the island is not lost.
    reached: bool,
    /// Months in which fleets of a wave come, and when the last wave began.
    coming: Vec<u32>,
    wave: Option<u32>,
    /// Peoples who paid raiders to go away, and when; and when some last left each.
    paid: BTreeMap<u32, u32>,
    /// How full the sea is of corsairs, 0 to 1, and those they have caught and not yet carried off.
    pub corsairs: f32,
    caught: Vec<SimId>,
    left: BTreeMap<u32, u32>,
    pub away: Vec<Voyagers>,
    /// Peoples who came from over the sea, by tribe id.
    pub strangers: Vec<u32>,
    pub landfalls: Vec<(u32, usize, Landfall)>,
    told: Option<u32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Ships that called, the camps they put in at, those that sold nothing anywhere, and months in which there was no
    /// tin to be had for the war.
    pub calls: u32,
    pub stops: u32,
    pub empty: u32,
    pub cut_off: u32,
    /// Tin and fine things they sold, what they had for them as food and coin, and what they paid
    /// for what they took home.
    pub tin: f64,
    pub fine: u32,
    pub food: f64,
    pub coin: f64,
    pub bought: f64,
    /// Voyages of merchant houses, those that ended badly, what they made, and the tin they brought.
    pub voyages: u32,
    pub wrecked: u32,
    pub robbed: u32,
    pub profit: f64,
    pub fetched: f64,
    /// Merchantmen that corsairs took on their way here, and the tin on board; ships and boats they came upon off the
    /// coast, and those they took; what was in them, and people they killed and carried off.
    pub waylaid: u32,
    pub tin_lost: f64,
    pub chased: u32,
    pub prizes: u32,
    pub plunder: f64,
    pub slain: u32,
    pub enslaved: u32,
    /// Fleets of raiders, the waves some came in, and everybody on board.
    pub fleets: u32,
    pub waves: u32,
    pub raiders: u32,
    /// What came of them: they won, were beaten, were paid to go, or were taken on; and those who found nobody.
    pub won: u32,
    pub beaten: u32,
    pub paid_off: u32,
    pub taken_on: u32,
    pub nobody: u32,
    /// Those of them who settled, islanders they killed and carried off, raiders who fell, and what they took.
    pub settled: u32,
    pub settlers: u32,
    pub killed: u32,
    pub captives: u32,
    pub fell: u32,
    pub loot: f64,
    /// Groups that left the island, their people by why, and groups that never arrived.
    pub parties: u32,
    pub gone: [u32; WHYS],
    pub lost: u32,
    /// Groups whose descendants came back, to trade, to live here, or to take what they could; and how many they were.
    pub back: [u32; 3],
    pub returned: u32,
}

/// Where things stand at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    calls: u32,
    tin: f32,
    voyages: u32,
    fleets: u32,
    prizes: u32,
    settlers: u32,
    gone: u32,
    back: u32,
    turmoil: f32,
    waves: u32,
    line: f32,
    ancestry: f32,
}

pub fn on(world: &World) -> bool {
    able(&world.cfg)
}

/// There has to be a sea, and people who live beside it.
pub(crate) fn able(cfg: &Config) -> bool {
    cfg.offmap && cfg.terrain && cfg.camps
}

/// A month beyond the sea, and of whoever comes over it. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    if world.offmap.shore.is_empty() {
        dawn(world);
    }
    let now = world.month;
    world.offmap.landfalls.retain(|l| now < l.0 + SHOWN);
    let reached = omens(world);
    carry_beyond(world);
    copper::month(world);
    if reached {
        lurk(world);
        for r in 0..REALMS {
            merchants(world, r);
        }
        houses(world);
        raiders(world);
    }
    emigrants(world);
    returns(world);
}

/// There are lands beyond the sea, each with a tongue of its own. In the eastern Mediterranean
/// they are lands of that age, by the names they had then (see `levant`).
fn dawn(world: &mut World) {
    world.offmap.shore = shore(world);
    // At a real place, those who live there may well have come from over the sea.
    let mut taken: Vec<usize> = if world.cfg.start.is_some() { Vec::new() } else { world.tribes.iter().map(|t| t.language.family).collect() };
    let (levant, tongues, lore) = (world.cfg.levant, world.cfg.spoken(), levant::lore(world));
    // The island's own tongue is spoken nowhere else.
    let lands = levant::lands(world);
    let spoken: Vec<usize> = (0..FAMILY_COUNT).filter(|&f| !levant || lands.iter().any(|l| l.1 == f)).collect();
    for r in 0..REALMS {
        // Tin comes from the east.
        let spoken: Vec<usize> = spoken.iter().copied().filter(|f| !levant || r != TIN_REALM || lore.tin_from.contains(f)).collect();
        let mut free: Vec<usize> = spoken.iter().copied().filter(|f| !taken.contains(f)).collect();
        if free.is_empty() {
            // Then at least no two of them alike.
            free = spoken.iter().copied().filter(|&f| world.offmap.realms.iter().all(|r| r.language.family != f)).collect();
        }
        let family = free[pick(&mut world.offmap_rng, free.len())];
        taken.push(family);
        let language = Language::of_family(tongues, family, &mut world.offmap_rng);
        let name = if levant { levant::land(world, family).to_string() } else { language.tribe_name(&mut world.offmap_rng) };
        let mut customs = std::array::from_fn(|_| world.offmap_rng.gen_range(0.0..=1.0));
        if levant {
            levant::lean(lore, &mut customs, family);
        }
        let cult = levant.then(|| levant::cult_over_there(world, family));
        let lactase = world.lactase_rng.gen_range(0.0..crate::genes::FOUNDING_LACTASE);
        world.offmap.realms.push(Realm { name, language, customs, cult, faith: None, turmoil: 0.0, drawn: 0.0, ports: BTreeMap::new(), called: None, lactase, missed: false });
    }
    let years = world.offmap_rng.gen_range(FOUND.0..=FOUND.1);
    world.offmap.found = world.month + 12 * years;
}

/// The parcels of coast that ships from afar can reach: those on the sea that goes on past the edge of
/// the map, or all of them if none does.
fn shore(world: &World) -> Vec<bool> {
    let land = &world.land;
    let (n, side) = (land.len(), land.side);
    let edge = |c: usize| c < side || c + side >= n || c.is_multiple_of(side) || c % side == side - 1;
    let mut open: Vec<bool> = (0..n).map(|c| edge(c) && land.is_sea(c)).collect();
    let mut reached: Vec<usize> = (0..n).filter(|&c| open[c]).collect();
    while let Some(c) = reached.pop() {
        for x in land.neighbours(c) {
            if land.is_sea(x) && !open[x] {
                open[x] = true;
                reached.push(x);
            }
        }
    }
    let shore: Vec<bool> = (0..n).map(|c| land.is_coastal(c) && land.neighbours(c).into_iter().any(|x| open[x])).collect();
    if shore.iter().any(|&s| s) { shore } else { (0..n).map(|c| land.is_coastal(c)).collect() }
}

/// Whether ships from afar can land on a parcel.
fn lands(world: &World, c: usize) -> bool {
    world.land.is_coastal(c) && world.offmap.shore.get(c).copied().unwrap_or(false)
}

/// Whether anyone of the tribe at `t` lives where they can.
pub(crate) fn has_harbour(world: &World, t: usize) -> bool {
    world.tribe_population(&world.tribes[t]).any(|s| s.alive && s.camp != NO_CAMP && lands(world, s.camp))
}

/// Ships from afar have a coast worth seeking once someone there works copper or knows how to sail.
fn within_reach(world: &mut World) -> bool {
    if !world.cfg.coastal_readiness {
        return world.month >= world.offmap.found;
    }
    if world.offmap.reached {
        return true;
    }
    let crafts = tech::with(&[Tech::Copperworking, Tech::Sailing]);
    let found = world.population().any(|s| s.alive && s.knows & crafts != 0 && s.camp != NO_CAMP && lands(world, s.camp));
    world.offmap.reached = found;
    found
}

/// Who has most say in the greatest harbour of the tribe at `t`, and buys what the ships will take.
pub(crate) fn harbourmaster(world: &World, t: usize) -> Option<SimId> {
    let theirs = ports(world).into_iter().filter(|p| p.1 == t);
    let (.., members) = theirs.max_by_key(|p| p.2.len())?;
    trade::treasurer(world, &world.tribes[t], &members)
}

/// Whether ships put to sea this month.
fn sailing(world: &World, c: usize) -> bool {
    world.land.season(c, world.month) >= 1.0
}

/// The camps on the open coast, with the place of the people they belong to and everyone born who lives there.
fn ports(world: &World) -> Vec<(usize, usize, Vec<SimId>)> {
    let mut all: BTreeMap<(usize, usize), Vec<SimId>> = BTreeMap::new();
    for (t, tribe) in world.tribes.iter().enumerate() {
        for s in world.tribe_population(tribe).filter(|s| s.alive && s.camp != NO_CAMP && lands(world, s.camp)) {
            all.entry((s.camp, t)).or_default().push(s.id);
        }
    }
    all.into_iter().map(|((cell, t), who)| (cell, t, who)).collect()
}

/// One of some things, the likelier the more it weighs.
fn drawn(world: &mut World, weights: &[f32]) -> Option<usize> {
    let all: f32 = weights.iter().sum();
    if all <= 0.0 {
        return None;
    }
    let mut x = world.offmap_rng.gen_range(0.0..all);
    for (i, w) in weights.iter().enumerate() {
        if x < *w {
            return Some(i);
        }
        x -= w;
    }
    weights.iter().rposition(|w| *w > 0.0)
}

/// How bad things are in the worst of the realms.
fn worst(world: &World) -> f32 {
    world.offmap.realms.iter().map(|r| r.turmoil).fold(0.0, f32::max)
}

/// War, and disasters that are felt over there as well. Whole peoples may take ship if the island is within reach.
fn omens(world: &mut World) -> bool {
    let doom = world.cfg.apocalyptic;
    let dim = world.skies.winter.map_or(0.0, |w| w.1);
    let great = |k: Kind| matches!(k, Kind::Volcano | Kind::Tsunami);
    let struck = world.skies.events.iter().any(|e| e.month == world.month && great(e.kind));
    let parched = doom && world.skies.droughts.iter().any(|d| d.since == world.month);
    let shaken = if struck { if doom { SHAKEN_DOOM } else { SHAKEN } } else { 0.0 } + if parched { PARCHED_DOOM } else { 0.0 };
    let (flares, calms, sunless) = if doom { (FLARES_DOOM, CALMS_DOOM, SUNLESS_DOOM) } else { (FLARES, CALMS, SUNLESS) };
    for r in 0..REALMS {
        let flare = if world.offmap_rng.gen_bool(flares) { world.offmap_rng.gen_range(FLARE.0..=FLARE.1) } else { 0.0 };
        let realm = &mut world.offmap.realms[r];
        realm.turmoil = ((realm.turmoil * calms).max(flare) + sunless * dim + shaken).min(1.0);
    }
    let tin = &world.offmap.realms[TIN_REALM];
    let (turmoil, missed, known) = (tin.turmoil, tin.missed, tin.called.is_some());
    world.stats.offmap.cut_off += (known && turmoil >= CUT_OFF) as u32;
    if known && !missed && turmoil >= CUT_OFF {
        world.offmap.realms[TIN_REALM].missed = true;
        let name = world.offmap.realms[TIN_REALM].name.clone();
        let why = if dim > 0.0 { "The sun was dim there too" } else { "There was war beyond the sea" };
        // Nobody misses what they never had.
        let short = if world.stats.offmap.tin > 0.0 { ". Tin was hardly to be had" } else { "" };
        let someone = world.landed().next().map(|t| t.id);
        if let Some(tribe) = someone {
            world.chronicle(ChronicleKind::Discovery, 2, tribe, format!("{why}, and the ships of {} stayed away{short}", levant::the(world, &name)));
        }
    } else if missed && turmoil < CUT_OFF / 2.0 {
        world.offmap.realms[TIN_REALM].missed = false;
    }
    // Whole peoples take to the sea after a great disaster or peak turmoil in an apocalyptic world,
    // and rarely (MTTH 800 years) even in a usual one when upheaval strikes beyond the sea.
    let starts = world.skies.winter.is_some_and(|w| w.0 == world.month);
    let peaking = doom && worst(world) >= TURMOIL_WAVE;
    let quiet = world.offmap.wave.is_none_or(|w| world.month >= w + WAVES_APART);
    let reached = within_reach(world);
    let doom_wave = doom && quiet && reached && (struck || starts || parched || peaking);
    let rare_wave = !doom && quiet && reached && world.offmap_rng.gen_bool(RARE_WAVE);
    if doom_wave || rare_wave {
        world.offmap.wave = Some(world.month);
        world.stats.offmap.waves += 1;
        if rare_wave {
            for r in &mut world.offmap.realms {
                r.turmoil = r.turmoil.max(WAVE_TURMOIL);
            }
            world.sea_peoples.foothold = None;
        }
        let lasts = if sea_peoples::on(world) { sea_peoples::TOGETHER } else { WAVE_LASTS };
        for _ in 0..world.offmap_rng.gen_range(WAVE.0..=WAVE.1) {
            let at = world.month + world.offmap_rng.gen_range(lasts.0..=lasts.1);
            world.offmap.coming.push(at);
        }
        world.offmap.coming.sort_unstable();
        let tribe = world.landed().find(|t| t.cells.iter().any(|&c| world.land.is_coastal(c))).or_else(|| world.landed().next()).map(|t| t.id);
        if let Some(tribe) = tribe {
            world.chronicle(
                ChronicleKind::War,
                3,
                tribe,
                "Word reached the coast of peoples driven from their lands beyond the sea, taking to their ships with their families".into(),
            );
        }
    }
    reached
}

// ---- Trade ----

/// What a ship has on board, and what it can spend.
pub(crate) struct Hold {
    pub tin: f32,
    pub fine: [u32; luxury::COUNT],
    pub purse: f32,
    pub dear: f32,
    /// What they ask next to that of the people they lie with, 1 or a little less (see `missions`). What they are paid in is worth as much to them as ever.
    pub terms: f32,
    /// How much copper it could take home, and the food it has to give for that (see `copper`).
    pub room: f32,
    pub grain: f32,
    /// Remaining bulky cargo capacity across all ports of call (`Hull::Merchantman.hold()`).
    pub cargo_left: f32,
}

impl Hold {
    /// What they ask for their wares next to what those usually go for here.
    pub(crate) fn asks(&self) -> f32 {
        self.dear * self.terms
    }
}

/// What strangers ask for their wares next to what those usually go for here, with so much turmoil at home.
pub(crate) fn dear(turmoil: f32) -> f32 {
    MARKUP * (1.0 + DEARER * turmoil)
}

/// A ship from one of the realms may call.
fn merchants(world: &mut World, r: usize) {
    let (turmoil, fond) = (world.offmap.realms[r].turmoil, world.offmap.realms[r].drawn as f64);
    let calm = 1.0 - turmoil as f64;
    if !world.offmap_rng.gen_bool((CALLS.0 + (CALLS.1 - CALLS.0) * fond) * calm * calm) {
        return;
    }
    let Some((cell, t)) = port_of_call(world, r, &[]) else { return };
    let mut hold = lade(world, Some(r), turmoil);
    let name = world.offmap.realms[r].name.clone();
    // Not all of them get here.
    if world.offmap_rng.gen_bool((TAKE * world.offmap.corsairs) as f64) {
        let tally = &mut world.stats.offmap;
        (tally.waylaid, tally.tin_lost) = (tally.waylaid + 1, tally.tin_lost + hold.tin as f64);
        world.offmap.realms[r].drawn *= 1.0 - WORD;
        world.offmap.corsairs = (world.offmap.corsairs + GATHER).min(1.0);
        if tally_told(world) {
            let what = if hold.tin > 0.0 { "tin" } else { "fine things" };
            let text = format!("A ship of {} was on its way to the {} with {what} when corsairs took it on the open sea", levant::the(world, &name), people(world.tribes[t].id));
            world.chronicle(ChronicleKind::War, 1, world.tribes[t].id, text);
        }
        return;
    }
    // Where nobody buys they sail on along the coast.
    let (mut been, mut made, mut sold) = (vec![cell], 0.0, 0.0);
    let room = hold.room;
    let mut next = Some((cell, t));
    while let Some((cell, t)) = next {
        let first = world.stats.offmap.stops == 0;
        // Those who share a god ask less of each other, and like to come back.
        hold.terms = missions::terms(world, r, t);
        let (took, worth) = call(world, t, cell, &mut hold, &levant::the(world, &name), first);
        let worth = worth + missions::among_friends(world, r, t);
        (made, sold) = (made + worth, sold + took);
        let liked = world.offmap.realms[r].ports.entry(cell).or_insert(NO_WORD);
        *liked += WORD * ((worth / GOOD_VOYAGE).min(1.0) - *liked);
        next = if sold < CONTENT && been.len() < STOPS { port_of_call(world, r, &been) } else { None };
        been.extend(next.map(|n| n.0));
    }
    if hold.room < room {
        *world.copper.to.entry(r).or_default() += room - hold.room;
    }
    let tally = &mut world.stats.offmap;
    tally.calls += 1;
    tally.empty += (sold <= 0.0) as u32;
    let realm = &mut world.offmap.realms[r];
    realm.called = Some(world.month);
    realm.drawn += WORD * ((made / GOOD_VOYAGE).min(1.0) - realm.drawn);
    missions::ship(world, r, &been);
}

/// Where a ship from a realm puts in next, having `been` to some camps: one with many people or a market, that did well
/// by the last ship, and not far from where it lies.
fn port_of_call(world: &mut World, r: usize, been: &[usize]) -> Option<(usize, usize)> {
    let all = ports(world);
    let draw = |(cell, _, who): &(usize, usize, Vec<SimId>)| {
        if who.len() < PORT || !sailing(world, *cell) || been.contains(cell) {
            return 0.0;
        }
        let liked = world.offmap.realms[r].ports.get(cell).map_or(1.0, |&x| SHUNNED + (LIKED - SHUNNED) * x);
        let near = been.last().map_or(1.0, |&b| NEARER / (NEARER + camp::distance(world, b, *cell) as f32));
        who.len() as f32 * if trade::is_market(world, *cell) { MARKET } else { 1.0 } * (1.0 - world.land.risk[*cell]) * liked * near * crate::naval::draws(world, *cell)
    };
    let weights: Vec<f32> = all.iter().map(draw).collect();
    drawn(world, &weights).map(|i| (all[i].0, all[i].1))
}

/// Whether the chronicle should tell of another ship, which it does now and then.
fn tally_told(world: &mut World) -> bool {
    let tells = world.offmap.told.is_none_or(|m| world.month >= m + TOLD_AGAIN);
    if tells {
        world.offmap.told = Some(world.month);
    }
    tells
}

/// The fine things that a realm has to sell.
fn wares(world: &World, r: usize) -> &'static [Luxury] {
    match world.offmap.realms.get(r) {
        Some(realm) if world.cfg.levant => levant::lore(world).wares[realm.language.family],
        _ => WARES[r],
    }
}

/// What is on board of a ship from a realm, or from people who trade with all of them.
fn lade(world: &mut World, r: Option<usize>, turmoil: f32) -> Hold {
    let wares: [&[Luxury]; REALMS] = std::array::from_fn(|i| wares(world, i));
    let rng = &mut world.offmap_rng;
    let calm = 1.0 - turmoil;
    let tin = if r.is_none_or(|r| r == TIN_REALM) { rng.gen_range(TIN.0..=TIN.1) * calm } else { 0.0 };
    let mut fine = [0; luxury::COUNT];
    for &wares in wares.iter().enumerate().filter(|(i, _)| r.is_none_or(|r| r == *i)).map(|x| x.1) {
        for &kind in wares {
            fine[kind as usize] = rng.gen_range(1..=LOT);
        }
    }
    let purse = rng.gen_range(PURSE.0..=PURSE.1);
    let [room, more, grain] = copper::lade(world, calm);
    Hold { tin, fine, purse: purse + more, dear: dear(turmoil), terms: 1.0, room, grain, cargo_left: Hull::Merchantman.hold() }
}

/// Someone hands over food out of their store, or their grain.
fn give_food(world: &mut World, keeper: SimId, food: f32, grain: bool) {
    let s = world.sim_mut(keeper);
    let has = if grain { &mut s.grain } else { &mut s.store };
    *has = (*has - food).max(0.0);
}

/// A foreign ship lies at a camp of the tribe at `t` for a few days. Returns what it sold for, and what its people think
/// the stop was worth.
fn call(world: &mut World, t: usize, cell: usize, hold: &mut Hold, whose: &str, first: bool) -> (f32, f32) {
    let id = world.tribes[t].id;
    let members: Vec<SimId> = world.tribe_population(&world.tribes[t]).filter(|s| s.alive && s.camp == cell).map(|s| s.id).collect();
    let coined = guilds::tribe_has_coinage(world, &world.tribes[t]);
    world.offmap.landfalls.push((world.month, cell, Landfall::Merchants));
    let (mut food, mut coin, mut bought) = (0.0, 0.0, 0.0);
    let no_tin_yet = world.stats.offmap.tin <= 0.0;

    // Tin goes to whoever works metal: what they are short of, or a little to see what it does.
    let knows = members.iter().filter(|&&m| world.sim(m).is_adult()).fold(0, |k, &m| k | world.sim(m).knows);
    let mut wants = short_of_tin(world, t);
    if mining::on(world) && wants <= 0.0 && tech::knows(knows, Tech::Copperworking) && mining::stock(world, &world.tribes[t])[Deposit::Tin as usize] < A_LITTLE / 2.0 {
        wants = A_LITTLE;
    }
    // Whoever has the harbour has the trade: they buy for those further inland as well.
    if mining::on(world) && trade::on(world) {
        let others: f32 = intertribal::neighbours_of(world, t).into_iter().map(|n| short_of_tin(world, n)).sum();
        wants += TO_SELL_ON * others;
    }
    // Clamping `hold.room` to remaining bulky capacity prevents overloading, though a nearly full
    // ship records correspondingly lower copper demand at later ports.
    let room_before = hold.room;
    let room_allowed = room_before.min(hold.cargo_left.max(0.0));
    hold.room = room_allowed;
    let (swapped, copper, gain) = copper::sell(world, t, cell, &members, hold, wants, whose);
    let copper_loaded = (room_allowed - hold.room).max(0.0);
    hold.room = (room_before - copper_loaded).max(0.0);
    hold.cargo_left = (hold.cargo_left - copper_loaded).max(0.0);
    wants -= swapped;
    // Food is no use to strangers but for what is left of it when they get home, and what it fetches there.
    let takes = if worth::on(world) { GETS_HOME * hold.dear / MARKUP } else { 1.0 };
    let each = mining::price(Deposit::Tin) * hold.asks();
    let rich = members.iter().copied().filter(|&m| coined && world.sim(m).is_adult() && !world.sim(m).is_bound(world.month)).max_by(|&a, &b| world.sim(a).coin.total_cmp(&world.sim(b).coin).then(b.cmp(&a)));
    let larder = trade::could_spare(world, t, &members);
    let coins = rich.map_or(0.0, |m| FOR_TIN * world.sim(m).coin);
    // They would sooner have silver by weight than anything, and copper. Whoever has most of that pays with it first.
    money::strangers_ask(world, cell);
    let mut by_weight = 0.0;
    let heavy = members.iter().copied().filter(|&m| world.sim(m).is_adult() && !world.sim(m).is_bound(world.month)).map(|m| (money::for_strangers(world, m), m)).filter(|x| x.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    let metal = heavy.map_or(0.0, |x| FOR_TIN * x.0);
    let max_food = hold.cargo_left.max(0.0);
    let tin = wants.min(hold.tin).min((metal + coins + larder.map_or(0.0, |l| l.1).min(max_food) * takes) / each);
    if tin >= 0.25 {
        if let Some((_, m)) = heavy {
            by_weight = money::to_strangers(world, m, metal.min(tin * each));
        }
        let paid = (tin * each - by_weight).min(coins);
        if let Some(m) = rich {
            banking::remove(world, Holder::Person(m), paid, None);
            world.sim_mut(m).coin -= paid;
        }
        let food_paid = ((tin * each - by_weight - paid).max(0.0) / takes).min(hold.cargo_left.max(0.0));
        if let Some((keeper, _, grain)) = larder {
            give_food(world, keeper, food_paid, grain);
        }
        hold.cargo_left = (hold.cargo_left - food_paid).max(0.0);
        (coin, food) = (paid, food_paid);
        if ores::on(world) {
            let gave = [heavy.map(|h| (h.1, by_weight)), rich.map(|m| (m, paid)), larder.map(|l| (l.0, food_paid * takes))];
            ores::tin_for(world, tin, &gave.into_iter().flatten().collect::<Vec<_>>());
        } else {
            world.tribes[t].resources[Deposit::Tin as usize] += tin;
        }
        hold.tin -= tin;
        world.stats.offmap.tin += tin as f64;
    }
    let tin = if tin >= 0.25 { tin } else { 0.0 } + swapped;

    // Fine things go to those who care for them, for what they go for here if anyone pays that, and else for less.
    let mut fine: Vec<Luxury> = Vec::new();
    let goods = trade::going(world, cell).goods;
    for step in 0..HAGGLES {
        let down = step as f32 / (HAGGLES - 1) as f32;
        let asks = Luxury::ALL.map(|k| {
            let rate = market::rate(world, cell, market::fine(k)).max(hold.asks());
            rate + (hold.asks() - rate) * down
        });
        for _ in 0..LOT {
            let larder = trade::could_spare(world, t, &members);
            let buyers = luxury::buys_at(world, &world.tribes[t], &members, cell, coined, larder.map(|l| (l.0, l.1.min(hold.cargo_left.max(0.0)) * takes)), asks);
            for kind in Luxury::ALL {
                let k = kind as usize;
                let Some(buyer) = buyers[k].filter(|_| hold.fine[k] > 0) else { continue };
                let each = luxury::price(kind) * asks[k];
                let larder = trade::could_spare(world, t, &members).filter(|l| l.0 == buyer && l.1.min(hold.cargo_left.max(0.0)) * takes >= each);
                if money::for_strangers(world, buyer) >= each * goods {
                    by_weight += money::to_strangers(world, buyer, each * goods);
                } else if coined && luxury::affords(world, buyer, each * goods, 0.0) {
                    banking::remove(world, Holder::Person(buyer), each * goods, None);
                    world.sim_mut(buyer).coin -= each * goods;
                    coin += each * goods;
                } else if let Some((_, _, grain)) = larder {
                    let food_paid = (each / takes).min(hold.cargo_left.max(0.0));
                    give_food(world, buyer, food_paid, grain);
                    food += food_paid;
                    hold.cargo_left = (hold.cargo_left - food_paid).max(0.0);
                } else {
                    continue;
                }
                hold.fine[k] -= 1;
                world.treasures.chests.entry(buyer).or_default().own[k] += 1.0;
                world.stats.offmap.fine += 1;
                if !fine.contains(&kind) {
                    fine.push(kind);
                }
            }
        }
    }

    // What they got for it, and what they came with, buys a cargo to go home with.
    let mut purse = hold.purse + coin + by_weight;
    let sellers = luxury::sells(world, &members);
    // With free prices they pay what a thing goes for here, up to what it is worth to them at home, if whoever has it lets it go for that.
    let offer = |world: &World, seller: SimId, ware: usize, usual: f32| {
        let rate = market::rate(world, cell, ware);
        let sells = rate <= 1.0 + HOMEWARD && market::would_sell(world, seller, ware, rate);
        if worth::on(world) { sells.then_some(usual * rate * goods) } else { Some(usual) }
    };
    let mut at_home = 0.0;
    for kind in Luxury::ALL {
        let usual = luxury::price(kind);
        let Some((seller, each)) = sellers[kind as usize].and_then(|s| Some((s, offer(world, s, market::fine(kind), usual)?))) else { continue };
        if each <= purse {
            at_home += (1.0 + HOMEWARD) * usual - each;
            world.treasures.chests.get_mut(&seller).expect("has some to sell").stock[kind as usize] -= 1.0;
            pay(world, t, seller, each, coined);
            (purse, bought) = (purse - each, bought + each);
        }
    }
    for _ in 0..BOLTS {
        for (dyed, seller) in cloth::sells(world, &members).into_iter().enumerate() {
            let usual = cloth::price(dyed == 1);
            let Some((seller, each)) = seller.and_then(|s| Some((s, offer(world, s, market::cloth_of(dyed == 1), usual)?))) else { continue };
            if each <= purse && hold.cargo_left >= 0.5 {
                at_home += (1.0 + HOMEWARD) * usual - each;
                cloth::sold(world, seller, None, dyed == 1);
                pay(world, t, seller, each, coined);
                (purse, bought) = (purse - each, bought + each);
                hold.cargo_left -= 0.5;
            }
        }
    }
    if let Some((keeper, spare, grain)) = trade::could_spare(world, t, &members) {
        let each = trade::going(world, cell).grain;
        let spare = if worth::on(world) { spare.min(worth::table(world, keeper).sells(worth::going(world, keeper).0)) } else { spare };
        let n = (0.5 * spare).min(GRAIN).min(purse / each.max(worth::least(world, 0.1))).min(hold.cargo_left.max(0.0));
        if n >= 1.0 {
            give_food(world, keeper, n, grain);
            pay(world, t, keeper, n * each, coined);
            (purse, bought) = (purse - n * each, bought + n * each);
            at_home += HOMEWARD * n * each;
            hold.cargo_left -= n;
        }
    }
    hold.purse = purse;

    let tally = &mut world.stats.offmap;
    tally.stops += 1;
    (tally.food, tally.coin, tally.bought) = (tally.food + food as f64, tally.coin + coin as f64, tally.bought + bought as f64);
    // What went for copper was sold as well, and that is what they came for.
    let took = food + coin + by_weight + copper;
    let thinks = took + gain + if worth::on(world) { at_home } else { HOMEWARD * bought };
    let first_tin = tin >= 0.25 && no_tin_yet;
    if !(first || first_tin || world.offmap.told.is_none_or(|m| world.month >= m + TOLD_AGAIN)) {
        return (took, thinks);
    }
    // Nobody makes much of a ship that sailed on.
    if !first && took + bought <= 0.0 {
        return (0.0, 0.0);
    }
    world.offmap.told = Some(world.month);
    let mut brought: Vec<&str> = if tin >= 0.25 { vec!["tin"] } else { Vec::new() };
    brought.extend(fine.iter().map(|k| k.name()));
    let sold = match brought.split_last() {
        None if copper > 0.0 => "filled its hold with copper".to_string(),
        None if bought > 0.0 => "found nobody to buy what it had, and filled its hold with what is made here".to_string(),
        None => "found nobody who could pay for what it had".to_string(),
        Some((last, [])) => format!("sold them {last}"),
        Some((last, more)) => format!("sold them {} and {last}", more.join(", ")),
    };
    let tail = match (first, first_tin) {
        (true, _) => ". Nobody had known that there was anyone beyond the sea",
        (_, true) => ", the first tin that ever came over the sea",
        _ => "",
    };
    let text = format!("A ship of {whose} came in from the open sea to the {}, and {sold}{tail}", people(id));
    world.chronicle(ChronicleKind::Discovery, if first || first_tin { 3 } else { 1 }, id, text);
    (took, thinks)
}

/// How much tin the people of the tribe at `t` would buy.
fn short_of_tin(world: &World, t: usize) -> f32 {
    if ores::on(world) { ores::lacking(world, world.tribes[t].id, Deposit::Tin) } else { mining::dealings(world, t).1[Deposit::Tin as usize] }
}

/// Whether they strike coins where the ships come from. They are no further along there than people here: nobody does
/// before there is iron, nor for some time after, unless somebody here has thought of it already.
fn coins_abroad(world: &World) -> bool {
    let since = |t: Tech| world.stats.first_invented[t as usize].as_ref().map(|x| world.month / 12 - x.0);
    !eras::before_iron(world, 0) || since(Tech::Coinage).is_some() || since(Tech::Ironworking).is_some_and(|years| years >= COINS_LATER)
}

/// Strangers pay someone for what they had: in coin where people know what it is, and in silver by weight, or oil and
/// dried fish, where they don't, or while there are no coins anywhere.
pub(crate) fn pay(world: &mut World, t: usize, to: SimId, sum: f32, coined: bool) {
    let coined = if money::on(world) { coins_abroad(world) && money::takes_coin(world, to) } else { coined };
    if coined {
        banking::foreign(world, Holder::Person(to), sum);
        world.sim_mut(to).coin += sum;
        world.stats.guilds.coin_traded += sum;
    } else if mining::on(world) && money::on(world) {
        money::paid_silver(world, to, sum);
        world.sim_mut(to).prestige += 0.1 * sum;
    } else if mining::on(world) {
        world.tribes[t].resources[Deposit::Silver as usize] += sum / mining::price(Deposit::Silver);
        world.sim_mut(to).prestige += 0.1 * sum;
    } else {
        crate::household::put(world, to, sum);
    }
}

/// Merchant houses with a ship of their own go where the strangers come from.
fn houses(world: &mut World) {
    for house in guilds::houses(world) {
        let g = &world.guilds[house as usize];
        let (master, tribe, coffer) = (g.master, g.tribe, g.coffer);
        if coffer < 2.0 * STAKE.0 || !world.sim(master).alive {
            continue;
        }
        let Some(t) = world.tribe_index(tribe) else { continue };
        let theirs = |s: &ships::Ship| s.floats() && s.hull == Hull::Merchantman && s.tribe == tribe && (s.house == Some(house) || s.house.is_none()) && lands(world, s.home);
        let Some(ship) = world.ships.iter().position(theirs) else { continue };
        if !sailing(world, world.ships[ship].home) || crate::naval::blockaded(world, world.ships[ship].home) || !world.offmap_rng.gen_bool(SAILS) {
            continue;
        }
        // They only know of those who have been here.
        let known: Vec<usize> = (0..REALMS).filter(|&r| world.offmap.realms[r].called.is_some()).collect();
        // The one that is said to be quietest.
        if let Some(&r) = known.iter().min_by(|&&a, &&b| world.offmap.realms[a].turmoil.total_cmp(&world.offmap.realms[b].turmoil)) {
            venture(world, house, t, ship, r);
        }
    }
}

/// A house sends a ship to a realm.
fn venture(world: &mut World, house: u32, t: usize, ship: usize, r: usize) {
    let (home, id) = (world.ships[ship].home, world.tribes[t].id);
    let turmoil = world.offmap.realms[r].turmoil;
    let here = |world: &World, m: SimId| world.sim(m).alive && world.sim(m).is_adult() && world.tribes[t].members.contains(&m);
    let master = world.guilds[house as usize].master;
    let mut crew: Vec<SimId> = world.guilds[house as usize].members.iter().copied().filter(|&m| m != master && here(world, m)).take(HANDS).collect();
    if crew.is_empty() && here(world, master) {
        crew.push(master);
    }
    if crew.is_empty() {
        return;
    }
    let stake = (0.5 * world.guilds[house as usize].coffer).min(STAKE.1);
    let mut marks = banking::take(world, Holder::House(house as usize), stake, None);
    world.guilds[house as usize].coffer -= stake;
    // They load copper and what grain there is to spare up to the merchantman's hold; the rest is coin.
    let camp: Vec<SimId> = world.tribe_population(&world.tribes[t]).filter(|s| s.alive && s.camp == home).map(|s| s.id).collect();
    let [copper, cost, fetches] = copper::load(world, t, home, &camp, stake, turmoil, &mut marks);
    let hold_left = (crate::naval::hold_at(world, home, Hull::Merchantman) - copper).max(0.0);
    if let Some((keeper, spare, grain)) = trade::could_spare(world, t, &camp) {
        let each = trade::going(world, home).grain.max(worth::least(world, 0.1));
        let n = (0.5 * spare).min(0.5 * stake / each).min(hold_left);
        give_food(world, keeper, n, grain);
        banking::put(world, Holder::Person(keeper), marks.share(n * each / (stake - cost).max(f32::MIN_POSITIVE)));
        world.sim_mut(keeper).coin += n * each;
    }
    world.stats.offmap.voyages += 1;
    let name = world.offmap.realms[r].name.clone();
    let first = world.stats.offmap.voyages == 1;
    let sea = world.land.neighbours(home).into_iter().find(|&x| world.land.is_sea(x)).unwrap_or(home);
    if ships::voyage(world, ship, &[sea; OPEN_SEA], &crew, stake).is_some() {
        banking::discard(world, marks);
        world.stats.offmap.wrecked += 1;
        world.stats.copper.lost += copper as f64;
        let text = format!("The ship that the house of {} sent beyond the sea to {} never came back", person(master), levant::the(world, &name));
        world.chronicle(ChronicleKind::Tribe, 2, id, text);
        return;
    }
    if world.offmap_rng.gen_bool((TAKE * world.offmap.corsairs) as f64) {
        banking::discard(world, marks);
        world.stats.offmap.robbed += 1;
        world.stats.offmap.plunder += stake as f64;
        world.stats.copper.lost += copper as f64;
        fight_at_sea(world, &crew, true);
        let text = format!("Corsairs on the open sea took all that the house of {} was sending to {}", person(master), levant::the(world, &name));
        world.chronicle(ChronicleKind::War, 1, id, text);
        return;
    }
    let mut left = (stake - cost) * world.offmap_rng.gen_range(RETURN.0..=RETURN.1) * (1.0 - 0.5 * turmoil) + fetches;
    if copper > 0.0 {
        *world.copper.to.entry(r).or_default() += copper;
    }
    let made = left - stake;
    // Tin for their own people if those are short of it, and fine things for the master to sell.
    let short = if r == TIN_REALM { short_of_tin(world, t) } else { 0.0 };
    let tin = short.min(0.4 * left / mining::price(Deposit::Tin));
    if ores::on(world) {
        ores::tin_for(world, tin, &[(master, 1.0)]);
    } else {
        world.tribes[t].resources[Deposit::Tin as usize] += tin;
    }
    left -= tin * mining::price(Deposit::Tin);
    if luxury::on(world) {
        let wares = wares(world, r);
        let kind = wares[pick(&mut world.offmap_rng, wares.len())];
        let n = (0.3 * left / luxury::price(kind)).floor().min(LOT as f32);
        world.treasures.chests.entry(master).or_default().stock[kind as usize] += n;
        left -= n * luxury::price(kind);
    }
    banking::discard(world, marks);
    banking::foreign(world, Holder::House(house as usize), left);
    world.guilds[house as usize].coffer += left;
    guilds::reckon(world, house, made, if made > 0.0 { DIVIDEND } else { 0.0 });
    let tally = &mut world.stats.offmap;
    (tally.profit, tally.fetched) = (tally.profit + made as f64, tally.fetched + tin as f64);
    let realm = &mut world.offmap.realms[r];
    realm.drawn += WORD * (1.0 - realm.drawn);
    let tail = if first { format!(", the first of {} to go there and back", crate::starts::ground(world)) } else { String::new() };
    let text = format!("A ship of the house of {} came home from {} beyond the sea{tail}", person(master), levant::the(world, &name));
    world.chronicle(ChronicleKind::Discovery, if first { 3 } else { 1 }, id, text);
    missions::been_there(world, r, &crew);
}

// ---- Corsairs ----

/// They go where there is something to take and nobody to stop them.
fn lurk(world: &mut World) {
    let trade = world.offmap.realms.iter().map(|r| r.drawn).sum::<f32>() / REALMS as f32;
    let many = (LURK + LAWLESS * worst(world) + PREY * trade) * if world.cfg.apocalyptic { RUIN } else { 1.0 };
    world.offmap.corsairs += GATHER * (many.min(1.0) - world.offmap.corsairs);
}

/// A load goes along the coast, in `ship` or in a boat, and none of the island's own pirates has touched it (see `piracy`).
/// Corsairs from beyond the sea may. What they take is gone for good.
pub(crate) fn corsairs(world: &mut World, sea: &[usize], sender: u32, party: &[SimId], ship: Option<usize>, load: Load, convoy: bool) -> Option<Robbed> {
    if !on(world) || world.offmap.corsairs <= 0.0 {
        return None;
    }
    // Coastal traffic can sail before this month's foreign ships have had their turn.
    if world.cfg.coastal_readiness && !within_reach(world) {
        return None;
    }
    let worth = load.food + load.goods + load.coin + money::cart(world);
    let chance = OFF_THE_COAST * world.offmap.corsairs * (0.3 + 0.7 * (worth / TREASURE).min(1.0)) * if convoy { CONVOY } else { 1.0 };
    if !world.offmap_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return None;
    }
    let at = sea[pick(&mut world.offmap_rng, sea.len())];
    world.stats.offmap.chased += 1;
    world.land.alarm(at, SHY);
    let ours = party.len() as f32 * if convoy { RAMS } else { 1.0 };
    let won = world.offmap_rng.gen_bool((CREW / (CREW + ours)) as f64);
    let held = fight_at_sea(world, party, won);
    if !won {
        return None;
    }
    let hull = ship.map(|s| world.ships.remove(s).hull);
    let tally = &mut world.stats.offmap;
    let first = tally.prizes == 0;
    tally.prizes += 1;
    tally.plunder += (TAKEN * worth) as f64;
    let what = hull.map_or("boat", |h| h.name());
    let with = match held {
        0 => String::new(),
        1 => ", and one of those on board with it".to_string(),
        n => format!(", and {n} of those on board with it"),
    };
    let tail = if first { ". Nobody could say where they had come from" } else { "" };
    let text = format!("Corsairs from beyond the sea took a {what} of the {}{with}{tail}", people(sender));
    world.chronicle(ChronicleKind::War, if first { 2 } else { 1 }, sender, text);
    money::sinks(world, TAKEN);
    Some(Robbed { kept: 1.0 - TAKEN, coin_kept: 1.0 - TAKEN, looted: TAKEN * load.food, by: NOBODY })
}

/// Corsairs board a ship, and if they win they keep some of those on it. Returns how many.
fn fight_at_sea(world: &mut World, party: &[SimId], won: bool) -> usize {
    let mut held = 0;
    for &p in party.iter().filter(|&&p| world.sim(p).alive).copied().collect::<Vec<_>>().iter() {
        if world.offmap_rng.gen_bool(if won { SLAIN } else { SLAIN / 3.0 }) {
            let mark = world.chronicle.len();
            world.kill_by(p, DeathCause::Raid, None, Some("by corsairs at sea".to_string()));
            for e in &mut world.chronicle[mark..] {
                e.rank = e.rank.min(1);
            }
            world.stats.offmap.slain += 1;
        } else if won && held < HELD && !world.offmap.caught.contains(&p) && world.offmap_rng.gen_bool(0.5) {
            world.offmap.caught.push(p);
            held += 1;
        }
    }
    held
}

/// Those whom corsairs caught are taken to markets beyond the sea, and nobody here sees them again.
fn carry_beyond(world: &mut World) {
    for p in std::mem::take(&mut world.offmap.caught) {
        let Some(t) = world.tribes.iter().position(|t| t.members.contains(&p) && t.chief != Some(p)).filter(|_| world.sim(p).alive) else { continue };
        world.stats.offmap.enslaved += 1;
        let b = leave(world, t, &[p]);
        depart(world, b);
    }
}

/// Some of the tribe at `t` go down to the sea for the last time, the first of them leading. What they can't take stays with
/// those they leave. Returns the place of the band they are, till they are gone (see `depart`).
fn leave(world: &mut World, t: usize, group: &[SimId]) -> usize {
    farm::leave_behind(world, t, group);
    for &m in group {
        herds::leave_behind(world, t, m);
        // Whoever counted on them has to look elsewhere.
        let next = world.sim(m).patron.filter(|p| !group.contains(p));
        for f in world.tribes[t].members.clone() {
            if world.sim(f).patron == Some(m) && !group.contains(&f) {
                world.sim_mut(f).patron = next.filter(|&n| n != f);
            }
        }
    }
    let b = outcasts::new_band(world, t);
    intertribal::move_household(world, t, b, group, group[0]);
    b
}

/// Some go home over the sea on a ship that lies here.
pub(crate) fn take_away(world: &mut World, t: usize, who: &[SimId]) {
    let b = leave(world, t, who);
    depart(world, b);
}

/// Whether corsairs have caught someone and not yet carried them off.
pub(crate) fn caught(world: &World, id: SimId) -> bool {
    world.offmap.caught.contains(&id)
}

// ---- Those who come over the sea ----

/// People on their way here: how they speak, live and pray, and whose children they are.
struct Folk {
    /// As the chronicle calls them.
    called: String,
    language: Language,
    customs: Customs,
    faith: Option<u32>,
    gods: Vec<(u32, f32)>,
    /// The cult they bring with them, where nobody on the island had it first (see `levant`).
    cult: Option<&'static Cult>,
    ancestry: [f32; MAX_FOUNDING_TRIBES],
    lactase: f64,
    genomes: Vec<Genome>,
    knows: Knowledge,
    /// The people their forebears left, by tribe id, or the realm they come from.
    parent: Option<u32>,
    realm: Option<usize>,
}

/// The people of the island who are best armed, on average.
fn best_armed(world: &World) -> Vec<SimId> {
    let fit = |t: &Tribe| -> Vec<SimId> { world.tribe_population(t).filter(|s| s.alive && s.is_adult() && specialists::goes_to_war(s)).map(|s| s.id).collect() };
    let arms = |who: &[SimId]| who.iter().map(|&id| tech::combat_bonus(world, world.sim(id).knows, &world.sim(id).goods)).sum::<f32>() / who.len().max(1) as f32;
    let mut best: (f32, Vec<SimId>) = (0.0, Vec::new());
    for t in world.landed() {
        let who = fit(t);
        let good = arms(&who);
        if good > best.0 {
            best = (good, who);
        }
    }
    best.1
}

/// So many fighters, and as many others as come along, stand on the beach. They are a tribe of their own from here on,
/// without land or a name that anyone here knows, and the last in `World::tribes`. The first of the fighters leads them.
fn come_ashore(world: &mut World, folk: &Folk, fighters: usize, others: usize, cell: usize) -> (usize, Vec<SimId>) {
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    // They have what the best armed here have: the same smiths' work goes round the whole sea.
    let models = best_armed(world);
    let mut tribe = Tribe::new(id, world.cfg.election);
    tribe.sharing = crate::household::custom(world);
    (tribe.language, tribe.customs, tribe.mean_ancestry) = (folk.language.clone(), folk.customs, folk.ancestry);
    tongue::remember(world, &folk.language);
    // They are named in their own tongue.
    std::mem::swap(&mut *world.tribe, &mut tribe);
    let mut party: Vec<SimId> = Vec::new();
    let mut women: Vec<SimId> = Vec::new();
    for i in 0..fighters + others {
        let mate = women.last().copied().filter(|_| i >= fighters && (i - fighters) % 2 == 1);
        // Every other one of those who don't fight is a child of the last woman.
        let child = mate.map(|m| (m, party[(women.len() - 1) % party.len()]));
        let new = |world: &mut World| match folk.genomes.len() {
            0 => Genome::founder(&mut world.offmap_rng),
            n => {
                let (a, b) = (pick(&mut world.offmap_rng, n), pick(&mut world.offmap_rng, n));
                Genome::inherit(&folk.genomes[a], &folk.genomes[b], world.cfg.mutation_rate, &mut world.offmap_rng)
            }
        };
        let genome = match child {
            Some((m, f)) => Genome::inherit(&world.sims[m as usize].genome, &world.sims[f as usize].genome, world.cfg.mutation_rate, &mut world.offmap_rng),
            None => new(world),
        };
        let age = if child.is_some() { world.offmap_rng.gen_range(24..ages::ADULT - 24) } else { ages::ADULT + world.offmap_rng.gen_range(12..180) };
        let sim = world.add_sim(genome, child.map(|c| c.0), child.map(|c| c.1), age);
        if crate::heresies::on(world) {
            crate::heresies::born_abroad(world, sim);
        }
        if let Some((m, f)) = child {
            world.sim_mut(m).children.push(sim);
            world.sim_mut(f).children.push(sim);
        } else {
            let sex = if i < fighters { Sex::Male } else { Sex::Female };
            let alleles = std::array::from_fn(|_| world.lactase_rng.gen_bool(folk.lactase));
            world.sim_mut(sim).lactase = alleles;
            if world.sim(sim).sex != sex {
                let name = folk.language.person_name(sex == Sex::Female, &mut world.offmap_rng);
                let random_ambition = world.cfg.random_ambition;
                let s = world.sim_mut(sim);
                let ambition = s.traits[Trait::Ambition];
                (s.sex, s.name, s.traits) = (sex, name, s.genome.phenotype());
                s.traits.express_sex(sex == Sex::Female);
                if random_ambition {
                    s.traits.set_ambition(ambition);
                }
            }
        }
        let model = if models.is_empty() { None } else { Some(models[pick(&mut world.offmap_rng, models.len())]) };
        let (mut knows, goods, skills) = model.map_or((0, Default::default(), world.sim(sim).skills), |m| (world.sim(m).knows, world.sim(m).goods, world.sim(m).skills));
        knows |= folk.knows | tech::with(&[Tech::Boats]);
        if ships::on(world) {
            knows |= tech::with(&[Tech::Sailing]);
        }
        let s = world.sim_mut(sim);
        (s.camp, s.ancestry, s.starvation, s.tribe) = (cell, folk.ancestry, -0.5, id);
        if child.is_none() {
            (s.knows, s.goods, s.skills) = (knows, goods, skills);
        }
        world.tribe.members.push(sim);
        if i < fighters {
            party.push(sim);
        } else if child.is_none() {
            women.push(sim);
        }
    }
    let head = party[0];
    for (&w, &m) in women.iter().zip(&party) {
        marriage::marry(world, m, w);
    }
    for &m in party.iter().chain(&women).filter(|&&m| m != head) {
        world.sim_mut(m).patron = Some(head);
    }
    std::mem::swap(&mut *world.tribe, &mut tribe);
    let all = tribe.members.clone();
    // Nobody has worked out what they are made for, so they are like people anywhere.
    climate::found(world, &all, cell);
    crate::physique::found(world, &all);
    crate::digestion::found(world, &all);
    crate::imitation::found(world, &all);
    crate::affairs::found(world, &all);
    world.sim_mut(head).store = PROVISIONS * all.len() as f32;
    // Whoever leaves for good, and knows how, takes seed along.
    if others > 0 {
        for &m in party.iter().chain(&women) {
            if tech::knows(world.sim(m).knows, Tech::Cultivation) {
                farm::add_grain(world.sim_mut(m), SEED_CORN, farm::FOUNDING_SEED);
            }
        }
    }
    world.tribes.push(tribe);
    (world.tribes.len() - 1, party)
}

/// People sail away, or away again, and nobody on the island sees them any more. The tribe at `t` has nobody left and is gone
/// from `World::tribes`. They aren't dead, but as far as everyone here is concerned they might be.
fn depart(world: &mut World, t: usize) {
    if crate::ravages::on(world) {
        crate::ravages::departing(world, t);
    }
    let id = world.tribes[t].id;
    let now = world.month;
    for m in world.tribes[t].members.clone() {
        warbands::leave(world, m);
        guilds::leave(world, m);
        crews::leave(world, m);
        world.treasures.chests.remove(&m);
        ores::gone(world, m);
        banking::departing(world, m);
        banking::remove(world, Holder::Person(m), world.sim(m).coin, Some(1.0));
        let s = world.sim_mut(m);
        (s.grudges, s.gift_partners, s.immune, s.homes, s.herd) = Default::default();
        (s.store, s.grain, s.coin, s.sick) = (0.0, 0.0, 0.0, None);
        if s.alive {
            (s.alive, s.death, s.died) = (false, Some(DeathCause::Departed), now);
        }
    }
    world.tribes.remove(t);
    world.relations.retain(|&(a, b), _| a != id && b != id);
}

/// A coin's worth next to the usual at `cell` (or its market), defaulting to 1. The food it buys is
/// `coin / grain`, so this matches food counted at usual worth.
fn coin_worth(world: &World, cell: usize) -> f32 {
    let p = world.prices.get(&cell).or_else(|| world.market_of.get(&cell).and_then(|m| world.prices.get(m)));
    p.map_or(1.0, |p| p.coin).max(worth::NEVER_ZERO)
}

/// What a camp has that raiders would want, reckoned in months of food.
fn riches(world: &World, who: &[SimId]) -> f32 {
    let coin_value = who.first().map_or(1.0, |&m| coin_worth(world, world.sim(m).camp));
    who.iter().map(|&m| {
        let s = world.sim(m);
        s.store.max(0.0) + s.grain.max(0.0) + s.coin.max(0.0) * coin_value + money::for_strangers(world, m)
    }).sum()
}

fn power(world: &World, who: &[SimId]) -> f32 {
    who.iter().map(|&m| world.sim(m).combat_power(world)).sum()
}

/// Who of the tribe at `b` stands on the beach at one of its camps when raiders land, coming from its other camps if they are near.
fn turn_out(world: &mut World, b: usize, cell: usize) -> Vec<SimId> {
    let (turnout, division) = (0.3 + 0.5 * world.tribes[b].cohesion, world.tribes[b].customs[culture::DIVISION]);
    let mut out = Vec::new();
    for id in world.tribes[b].members.clone() {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || !specialists::goes_to_war(s) {
            continue;
        }
        let steps = if s.camp == NO_CAMP { 0 } else { camp::distance(world, cell, s.camp) };
        let comes = (turnout * culture::fights(s, division) / (1.0 + steps as f32)).clamp(0.0, 1.0);
        if specialists::is_fighter(s) && steps <= 2 || world.offmap_rng.gen_bool(comes as f64) {
            out.push(id);
        }
    }
    out
}

/// How strong a camp looks from the sea.
fn guard(world: &World, b: usize, who: &[SimId]) -> f32 {
    let division = world.tribes[b].customs[culture::DIVISION];
    let turnout = 0.3 + 0.5 * world.tribes[b].cohesion;
    let cell = world.sim(who[0]).camp;
    let fit = who.iter().map(|&m| world.sim(m)).filter(|s| s.is_adult() && specialists::goes_to_war(s));
    fit.map(|s| s.combat_power(world) * turnout * culture::fights(s, division)).sum::<f32>() * (1.0 + camp::fort(world, cell))
}

/// Raiders may come.
fn raiders(world: &mut World) {
    let turmoil = worst(world);
    let due = world.offmap.coming.iter().filter(|&&m| m <= world.month).count();
    let season = (0..world.land.len()).find(|&c| lands(world, c)).is_some_and(|c| sailing(world, c));
    if !season {
        return;
    }
    let doom = if world.cfg.apocalyptic { DOOM } else { 1.0 };
    let chance = (FLEETS.0 + (FLEETS.1 - FLEETS.0) * (turmoil * turmoil) as f64) * doom;
    let one = world.offmap_rng.gen_bool(chance.min(1.0)) as usize;
    world.offmap.coming.drain(..due);
    for i in 0..due + one {
        let from_wave = i < due;
        // Those in the worst trouble are the likeliest to come.
        let weights: Vec<f32> = world.offmap.realms.iter().map(|r| 0.1 + r.turmoil).collect();
        let Some(r) = drawn(world, &weights) else { return };
        let realm = &world.offmap.realms[r];
        let (turmoil, mut customs, cult, lactase) = (realm.turmoil, realm.customs, realm.cult, realm.lactase);
        // It isn't the gentlest who go raiding.
        customs[culture::FEROCITY] = 0.5 + 0.5 * customs[culture::FEROCITY];
        let folk = Folk {
            called: levant::the(world, &realm.name),
            language: realm.language.drift_with(0.0, &mut world.offmap_rng),
            customs,
            faith: None,
            gods: Vec::new(),
            cult,
            ancestry: [0.0; MAX_FOUNDING_TRIBES],
            lactase,
            genomes: Vec::new(),
            knows: 0,
            parent: None,
            realm: Some(r),
        };
        let (homeless_lo, homeless_hi) = HOMELESS[(world.cfg.apocalyptic || from_wave) as usize];
        let homeless = homeless_lo + (homeless_hi - homeless_lo) * turmoil;
        let stay = world.offmap_rng.gen_bool(homeless as f64);
        let (least, most) = if world.cfg.apocalyptic { SHIPS[1] } else if from_wave { WAVE_SHIPS } else { SHIPS[0] };
        let per_ship = if world.cfg.apocalyptic { TO_A_SHIP[1] } else if from_wave { WAVE_TO_A_SHIP } else { TO_A_SHIP[0] };
        let there: usize = ports(world).iter().map(|p| p.2.len()).sum();
        let ships = (world.offmap_rng.gen_range(least..=most) as usize).min(1 + there / per_ship);
        if from_wave && sea_peoples::on(world) {
            let ships = ships.max(sea_peoples::ships(world, there, FIGHTERS));
            land(world, folk, ships, stay, true);
        } else {
            land(world, folk, ships, stay, false);
        }
    }
}

/// Where a fleet lands: where there is much to be had and few to defend it, as others have told them. Those with kin
/// ashore, the tribe at `kin`, look near them, and leave them and whoever took them in alone.
fn prey(world: &mut World, realm: Option<usize>, kin: Option<usize>) -> Option<(usize, usize)> {
    let mut all: Vec<_> = ports(world).into_iter().filter(|(_, t, who)| who.len() >= PORT && world.tribes[*t].outcast.is_none()).collect();
    if let Some(k) = kin {
        let lord = world.tribes[k].pays_to.map(|b| b.to);
        all.retain(|&(_, t, _)| t != k && Some(world.tribes[t].id) != lord);
    }
    let far = |c: usize| kin.and_then(|k| world.tribes[k].cells.iter().map(|&x| camp::distance(world, x, c)).min()).unwrap_or(0);
    let lure = |(c, t, who): &(usize, usize, Vec<SimId>)| {
        let soft = world.offmap.paid.get(&world.tribes[*t].id).is_some_and(|&m| world.month < m + REMEMBERED);
        (1.0 + riches(world, who)) / (1.0 + guard(world, *t, who) / 100.0) * if soft { SOFT } else { 1.0 } * missions::lure(world, realm, *t) / (1.0 + far(*c) as f32)
    };
    let weights: Vec<f32> = all.iter().map(lure).collect();
    drawn(world, &weights).map(|i| (all[i].0, all[i].1))
}

/// A fleet of raiders comes in from the open sea.
fn fleet(world: &mut World, folk: Folk, ships: usize, stay: bool) {
    land(world, folk, ships, stay, false);
}

/// A fleet comes in, on its own or as part of a great `wave` (see `sea_peoples`).
fn land(world: &mut World, folk: Folk, ships: usize, stay: bool, wave: bool) {
    let kin = if wave { sea_peoples::foothold(world) } else { None };
    // Nobody goes home from where their own people have found a place.
    let stay = stay || kin.is_some();
    let fighters = ships * FIGHTERS;
    let others = if stay { (FAMILIES * fighters as f32) as usize } else { 0 };
    world.stats.offmap.fleets += 1;
    world.stats.offmap.raiders += (fighters + others) as u32;
    let sails = match ships {
        1 => "A ship".to_string(),
        n => format!("{n} ships"),
    };
    let Some((cell, b)) = prey(world, folk.realm, kin.map(|k| k.0)) else {
        world.stats.offmap.nobody += 1;
        return;
    };
    if wave {
        let t = &mut world.stats.sea_peoples;
        (t.fleets, t.people, t.largest) = (t.fleets + 1, t.people + (fighters + others) as u32, t.largest.max(fighters as u32));
    }
    let (theirs, foe) = (world.tribes[b].id, world.next_tribe_id);
    let (a, party) = come_ashore(world, &folk, fighters, others, cell);
    missions::raiders(world, folk.realm, a, b);
    let who: Vec<SimId> = world.tribe_population(&world.tribes[b]).filter(|s| s.alive && s.camp == cell).map(|s| s.id).collect();
    let (ours, against) = (power(world, &party), guard(world, b, &who));
    let odds = ours / (ours + against).max(1.0);
    world.land.alarm(cell, FEARED);
    world.offmap.landfalls.push((world.month, cell, Landfall::Raiders));
    let chief = world.tribes[b].chief.filter(|&c| world.sim(c).alive);
    let came = format!("{sails} of {}, {} strong, landed among the {}", folk.called, fighters + others, people(theirs));

    if let Some(chief) = chief {
        let ambition = world.sim(chief).t(Trait::Ambition);
        let afraid = odds > FEARS + BOLD * ambition / 100.0;
        // Those who have nowhere to go fight for whoever gives them a home.
        if stay && kin.is_none() && ambition >= TAKES_ON && odds > FEARS && world.cfg.tributaries && settle(world, a, Some(b), cell, &folk, (false, false)) {
            if wave {
                world.sea_peoples.foothold = Some(foe);
            }
            let a = world.tribe_index(foe).expect("just settled");
            world.tribes[a].pays_to = Some(tribute::Bond { to: theirs, since: world.month, paid: 0.0 });
            world.shift_relation(theirs, foe, 0.4);
            world.stats.offmap.taken_on += 1;
            let text = format!("{came}. {} gave them a stretch of coast to live on, and they swore to fight for the {} and be known as the {}", person(chief), people(theirs), people(foe));
            world.chronicle(ChronicleKind::War, 3, theirs, text);
            return;
        }
        if afraid && !stay && riches(world, &who) * DANEGELD >= EACH * fighters as f32 {
            let paid = buy_off(world, &who, ships, fighters);
            world.offmap.paid.insert(theirs, world.month);
            world.stats.offmap.paid_off += 1;
            missions::paid_for_it(world, folk.realm, theirs);
            depart(world, a);
            let what = tell_danegeld(paid, world.coins(paid.coin));
            let text = format!("{came}. {} paid them {what} to go away again", person(chief));
            world.chronicle(ChronicleKind::War, 3, theirs, text);
            return;
        }
    }

    // Everything chronicled from here on is folded into the landing.
    let mark = world.chronicle.len();
    let (friends, works) = missions::friends_ashore(world, folk.realm, b, cell);
    let mut defenders = turn_out(world, b, cell);
    defenders.retain(|d| !friends.contains(d));
    let helpers = tribute::defenders(world, foe, b, Some(cell));
    defenders.extend(helpers.iter().flat_map(|x| &x.fighters));
    let ferocity = (folk.customs[culture::FEROCITY], world.tribes[b].customs[culture::FEROCITY]);
    let ground = (camp::fort(world, cell) * works, world.land.high_ground(cell), Some(cell));
    let war = crate::ravages::campaign(world, a, b, party[0]);
    // Kin who are ashore already come to help.
    let mut host = party.clone();
    if let Some((k, _)) = kin {
        host.extend(turn_out(world, k, cell));
    }
    let beside = if host.len() > party.len() {
        world.stats.sea_peoples.helped += 1;
        format!(", with the {} at their side", people(world.tribes[kin.expect("they came").0].id))
    } else {
        String::new()
    };
    let won = intertribal::battle(world, &host, &defenders, ferocity, (1.0, 1.0), ground, ("fighting raiders from the sea", war.map(crate::ravages::Battle::March)));
    tribute::served(world, theirs, &helpers);
    let fell = |world: &World, who: &[SimId]| who.iter().filter(|&&m| {
        let s = world.sim(m);
        !s.alive && (!crate::ravages::on(world) || matches!(s.death, Some(DeathCause::Raid | DeathCause::Massacre)))
    }).count() as u32;
    let (dead, lost) = (fell(world, &defenders), fell(world, &host));
    world.stats.offmap.killed += dead;
    world.stats.offmap.fell += lost;
    let head = party.iter().copied().find(|&m| world.sim(m).alive).filter(|_| won);
    crate::ravages::resolved(world, war, head.is_some());
    let Some(head) = head else {
        world.stats.offmap.beaten += 1;
        world.stats.sea_peoples.beaten += wave as u32;
        let left = kin.map_or(0, |(k, host)| join(world, a, k, host));
        depart(world, a);
        let text = match kin {
            Some((k, _)) if left > 0 => format!("{came}{beside}, and were beaten back. {left} of them got away to the {}", people(world.tribes[k].id)),
            _ => format!("{came}{beside}, and were beaten back into the sea"),
        };
        world.chronicle_battle(mark, ChronicleKind::War, 3, theirs, text, None);
        return;
    };
    world.stats.offmap.won += 1;
    world.stats.sea_peoples.won += wave as u32;
    missions::paid_for_it(world, folk.realm, theirs);
    let hold = ships as f32 * Hull::Galley.hold();
    let taken_before = world.stats.captives;
    let (_, food_taken) = intertribal::plunder_capped(world, a, b, Some(cell), head, &party, Some(hold));
    let (_, chest_food, chest_coin) = publicworks::sacked_with(world, a, b, cell, &party, Some((hold - food_taken).max(0.0)));
    let food_loot = food_taken + chest_food;
    let taken = world.stats.captives - taken_before;
    let coin_rate = trade::going(world, cell).grain.max(worth::least(world, 0.1));
    world.stats.offmap.loot += (food_loot + chest_coin / coin_rate) as f64;
    world.stats.offmap.captives += taken;
    // Ships on the beach are worth having, too.
    world.ships.retain(|s| s.home != cell || s.tribe != theirs);
    let loot_text = if world.coins(chest_coin) >= 0.5 {
        format!("{food_loot:.0} months of food, {pieces:.0} coin", pieces = world.coins(chest_coin))
    } else {
        format!("{food_loot:.0} months of food")
    };
    let sacked = format!("{came}{beside}, and robbed them of {loot_text} and {taken} captive{}", if taken == 1 { "" } else { "s" });
    let text = if let Some((k, host)) = kin {
        // They are one people with their kin, who hold the town from now on.
        join(world, a, k, host);
        depart(world, a);
        world.offmap.landfalls.push((world.month, cell, Landfall::Settlers));
        take_town(world, k, b, cell, head, &party);
        format!("{sacked}. The {} have held the place since", people(world.tribes[k].id))
    } else if stay && settle(world, a, Some(b), cell, &folk, (true, wave)) {
        world.offmap.landfalls.push((world.month, cell, Landfall::Settlers));
        if wave {
            world.sea_peoples.foothold = Some(foe);
        }
        format!("{sacked}. They never left again, and are the {}", people(foe))
    } else {
        let a = world.tribe_index(foe).expect("still on the beach");
        depart(world, a);
        format!("{sacked}, and sailed away with them")
    };
    world.chronicle_battle(mark, ChronicleKind::War, 3, theirs, text, None);
}

/// Whoever is left of those who came with the tribe at `a` goes to live with the tribe at `k`, their kin, where `host`
/// takes them in. How many.
fn join(world: &mut World, a: usize, k: usize, host: SimId) -> u32 {
    let home = world.sim(host).camp;
    let faith = world.tribes[k].faith;
    // Their dead come along to be buried.
    let all = world.tribes[a].members.clone();
    let left = all.iter().filter(|&&m| world.sim(m).alive).count() as u32;
    let id = world.tribes[k].id;
    for &m in &all {
        let s = world.sim_mut(m);
        (s.camp, s.tribe) = (home, id);
        if world.cfg.belief && faith != belief::NO_FAITH && world.sim(m).faith == belief::NO_FAITH && world.sim(m).bond.is_none() {
            pantheon::follow(world, m, faith);
        }
    }
    intertribal::move_in(world, a, k, host);
    world.stats.sea_peoples.joined += left;
    world.stats.offmap.settlers += left;
    left
}

/// The people of a town who stay when it is taken, by household: all but the ruler, those who fight for a living and
/// those who go with them.
fn townsfolk(world: &World, b: usize, cells: &[usize]) -> Vec<Vec<SimId>> {
    let chief = world.tribes[b].chief;
    let mut seen: std::collections::BTreeSet<SimId> = std::collections::BTreeSet::new();
    let mut all = Vec::new();
    for &id in &world.tribes[b].members {
        let s = world.sim(id);
        let leaves = |s: &crate::sim::Sim| Some(s.id) == chief || specialists::is_fighter(s);
        if seen.contains(&id) || !s.alive || !s.is_adult() || s.bond.is_some() || !cells.contains(&s.camp) || leaves(s) {
            continue;
        }
        let home = intertribal::household(world, b, id);
        if home.iter().any(|&m| seen.contains(&m) || leaves(world.sim(m)) || !cells.contains(&world.sim(m).camp)) {
            continue;
        }
        seen.extend(&home);
        all.push(home);
    }
    all
}

/// Townspeople come under the tribe at `a`, whose leader is `lord`, in the houses they live in.
fn subject(world: &mut World, a: usize, b: usize, homes: &[Vec<SimId>], lord: SimId) {
    for home in homes {
        // Somebody may have died or gone since.
        let home: Vec<SimId> = home.iter().copied().filter(|m| world.sim(*m).alive && world.tribes[b].members.contains(m)).collect();
        if home.is_empty() {
            continue;
        }
        // The people they hold go with them, and still answer to them.
        let held: Vec<(SimId, SimId)> = world.tribes[b].members.iter().filter_map(|&m| {
            let x = world.sim(m);
            x.bond.filter(|x| home.contains(&x.holder)).filter(|_| x.alive && !home.contains(&m)).map(|x| (m, x.holder))
        }).collect();
        for &(m, holder) in &held {
            intertribal::move_sim(world, b, a, m);
            crate::social::change_patron(world, m, Some(holder));
        }
        intertribal::move_household(world, b, a, &home, lord);
        for &m in &home {
            let grown = world.sim(m).is_adult();
            let s = world.sim_mut(m);
            s.grievance = if grown { sea_peoples::TAKEN } else { s.grievance };
        }
        world.stats.sea_peoples.townsfolk += (home.len() + held.len()) as u32;
    }
    world.stats.sea_peoples.towns += 1;
}

/// The tribe at `k` takes the town at `cell` from the tribe at `b` for good, and all there is of them if that was all
/// they had.
fn take_town(world: &mut World, k: usize, b: usize, cell: usize, head: SimId, party: &[SimId]) {
    let (id, theirs) = (world.tribes[k].id, world.tribes[b].id);
    if world.land.owner[cell] != theirs {
        return;
    }
    intertribal::record_loss(world, k, b);
    if world.tribes[b].cells.len() < 2 {
        overrun(world, k, b, head, party);
        return;
    }
    let homes = townsfolk(world, b, &[cell]);
    world.tribes[b].cells.retain(|&c| c != cell);
    world.land.owner[cell] = id;
    world.tribes[k].cells.push(cell);
    ancestors::taken(world, k, b, cell);
    belief::taken(world, k, b, cell);
    let lord = world.tribes[k].chief.filter(|&c| world.sim(c).alive).unwrap_or(head);
    // What is in the town's granary stays with those who stay, once the others are gone.
    flee(world, b, &[cell], &homes);
    subject(world, k, b, &homes, lord);
    world.shift_relation(theirs, id, -HATED);
}

/// The town was all that the tribe at `b` had: whoever the tribe at `a` spares of them is one people with it now.
fn overrun(world: &mut World, a: usize, b: usize, head: SimId, party: &[SimId]) {
    let (id, theirs) = (world.tribes[a].id, world.tribes[b].id);
    let before: Vec<SimId> = world.tribes[b].members.clone();
    world.stats.conquests += 1;
    tribute::inherit(world, theirs, id);
    let customs = intertribal::war_customs(world, a, b);
    intertribal::absorb(world, a, b, head, party, &customs);
    outcasts::settle(world, a);
    let spared = before.iter().filter(|&&m| world.sim(m).alive).count() as u32;
    let t = &mut world.stats.sea_peoples;
    (t.towns, t.townsfolk) = (t.towns + 1, t.townsfolk + spared);
}

/// Those of the tribe at `b` who still live on parcels it has lost go to live with the rest of their people, but for
/// the households that `stay`.
fn flee(world: &mut World, b: usize, lost: &[usize], stay: &[Vec<SimId>]) {
    let stay: std::collections::BTreeSet<SimId> = stay.iter().flatten().copied().collect();
    let left = &world.tribes[b].cells;
    let next = left.iter().copied().max_by(|&x, &y| world.land.worth(x).total_cmp(&world.land.worth(y)).then(y.cmp(&x)));
    if let Some(next) = next {
        for m in world.tribes[b].members.clone() {
            // Those who are held stay with whoever holds them.
            let holder = world.sim(m).bond.map(|b| b.holder);
            if lost.contains(&world.sim(m).camp) && !stay.contains(&m) && !holder.is_some_and(|h| stay.contains(&h)) {
                world.sim_mut(m).camp = next;
            }
        }
    }
}

/// What a camp paid to buy raiders off, keeping coin separate from food-equivalent values.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Danegeld {
    coin: f32,
    valuables: f32,
    food: f32,
    #[cfg(test)]
    worth: f32,
}

/// A plain account of what was handed over to buy raiders off.
fn tell_danegeld(paid: Danegeld, pieces: f64) -> String {
    let mut parts = Vec::new();
    if pieces >= 0.5 {
        parts.push(format!("{:.0} coin", pieces));
    }
    if paid.valuables >= 0.5 {
        parts.push(format!("silver and copper worth {:.0} months of food", paid.valuables));
    }
    if paid.food >= 0.5 {
        parts.push(format!("{:.0} months of food", paid.food));
    }
    if parts.is_empty() {
        return if paid.coin > 0.0 {
            format!("{:.1} coin", pieces)
        } else if paid.valuables > 0.0 {
            format!("silver and copper worth {:.1} months of food", paid.valuables)
        } else {
            format!("{:.1} months of food", paid.food)
        };
    }
    match parts.as_slice() {
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [head @ .., last] => format!("{}, and {last}", head.join(", ")),
        [] => unreachable!(),
    }
}

/// A camp buys raiders off, capped by what the fleet asks for (`MOST_EACH` per fighter) and by
/// what its hulls can carry in bulky food (`Hull::Galley.hold()`). Coin and silver/copper by weight go
/// first; food only makes up what is left.
fn buy_off(world: &mut World, who: &[SimId], ships: usize, fighters: usize) -> Danegeld {
    let Some(&first) = who.first() else { return Danegeld::default() };
    let coin_value = coin_worth(world, world.sim(first).camp);
    let demand = (riches(world, who) * DANEGELD).min(MOST_EACH * fighters as f32);
    let mut remaining = demand;
    let mut paid = Danegeld::default();

    // Coin takes no room in a hold and is valued at what a coin buys here.
    let total_coin: f32 = who.iter().map(|&m| world.sim(m).coin.max(0.0)).sum();
    if total_coin > 0.0 && remaining > 0.0 {
        let want_coin = total_coin.min(remaining / coin_value);
        let frac = (want_coin / total_coin).min(1.0);
        let mut left_coin = want_coin;
        for &m in who {
            if left_coin <= 0.0 {
                break;
            }
            let s = world.sim_mut(m);
            let has = s.coin.max(0.0);
            let give = (has * frac).min(left_coin).min(has);
            s.coin -= give;
            banking::remove(world, Holder::Person(m), give, None);
            paid.coin += give;
            left_coin -= give;
        }
        remaining = (remaining - paid.coin * coin_value).max(0.0);
        if remaining < 1e-3 {
            remaining = 0.0;
        }
    }

    // Silver and copper by weight go next, from those holding the most.
    if money::on(world) && remaining >= 1e-3 {
        let mut holders: Vec<(f32, SimId)> = who.iter().copied().map(|m| (money::for_strangers(world, m), m)).filter(|&(v, _)| v > 0.0).collect();
        holders.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, m) in holders {
            if remaining < 1e-3 {
                remaining = 0.0;
                break;
            }
            let got = money::to_strangers(world, m, remaining);
            paid.valuables += got;
            remaining = (remaining - got).max(0.0);
        }
    }

    // Bulky food only fills whatever demand and hold room are left.
    let food_target = if remaining < 1e-3 { 0.0 } else { remaining.min(ships as f32 * Hull::Galley.hold()) };
    let total_food: f32 = who.iter().map(|&m| { let s = world.sim(m); s.store.max(0.0) + s.grain.max(0.0) }).sum();
    if total_food > 0.0 && food_target > 0.0 {
        let frac = (food_target / total_food).min(1.0);
        for &m in who {
            let s = world.sim_mut(m);
            let store_give = s.store.max(0.0) * frac;
            s.store -= store_give;
            let grain_give = s.grain.max(0.0) * frac;
            s.grain -= grain_give;
            paid.food += store_give + grain_give;
        }
    }

    #[cfg(test)]
    {
        paid.worth = paid.coin * coin_value + paid.valuables + paid.food;
    }
    paid
}

/// Those who came over the sea with the tribe at `a` take land by the beach at `cell`: that of the tribe at `b`, if any, by force
/// or as a gift, and whatever is open. They are a people from here on. If they are to `keep` a town, those who live there
/// stay under them. Returns whether there was any for them.
fn settle(world: &mut World, a: usize, b: Option<usize>, cell: usize, folk: &Folk, (force, keep): (bool, bool)) -> bool {
    let id = world.tribes[a].id;
    let host = b.map(|b| world.tribes[b].id);
    let heads = world.tribe_population(&world.tribes[a]).filter(|s| s.alive).count();
    // Whoever lives here keeps at least one parcel, and what they live on if they had a say in it.
    let most = b.map_or(0, |b| {
        let n = world.tribes[b].cells.len();
        // Those who keep a town may have all there is.
        if keep { (n / 2).max(1) } else if force { n / 2 } else { n / 3 }
    });
    let main = b.and_then(|b| intertribal::main_camp(world, b));
    let mut cells: Vec<usize> = Vec::new();
    let mut taken = 0;
    let mut around = vec![cell];
    let mut i = 0;
    while i < around.len() && cells.len() < HOLDING && world.land.capacity_of(&cells) < heads as f32 {
        let c = around[i];
        i += 1;
        let owner = world.land.owner[c];
        let gives = Some(owner) == host && taken < most && (force || Some(c) != main);
        let first = cells.is_empty();
        if !world.land.is_sea(c) && (owner == NO_OWNER || gives) && (!first || lands(world, c)) {
            taken += (owner != NO_OWNER) as usize;
            cells.push(c);
        }
        // They stay by the sea, or near those who do.
        if i <= 1 || cells.contains(&c) || cells.is_empty() && i < 20 {
            let next: Vec<usize> = world.land.neighbours(c).into_iter().filter(|x| !world.land.is_sea(*x) && !around.contains(x)).collect();
            around.extend(next);
        }
    }
    let Some(&home) = cells.first() else { return false };
    for &c in &cells {
        if let Some(b) = b.filter(|_| world.land.owner[c] != NO_OWNER) {
            world.tribes[b].cells.retain(|&x| x != c);
            world.land.owner[c] = id;
            world.tribes[a].cells.push(c);
            ancestors::taken(world, a, b, c);
            belief::taken(world, a, b, c);
        } else {
            world.land.owner[c] = id;
            world.tribes[a].cells.push(c);
        }
    }
    // Those who lived there go to live with the rest of their people.
    if let Some(b) = b {
        if !keep {
            flee(world, b, &cells, &[]);
        }
        if force {
            world.shift_relation(world.tribes[b].id, id, -HATED);
        }
    }
    for m in world.tribes[a].members.clone() {
        let s = world.sim_mut(m);
        (s.camp, s.tribe) = (home, id);
    }
    if world.cfg.belief {
        let customs = folk.customs;
        // Children of those who left the island may still pray like them.
        let gods = pantheon::brought(world, &folk.gods);
        let old = gods.first().map(|g| g.0).or(folk.faith.filter(|&f| f != belief::NO_FAITH).map(|f| pantheon::now(world, f)));
        // People of a realm hold to its god, and children of islanders may.
        let theirs = folk.realm.and_then(|r| missions::god_of(world, r));
        let faith = match theirs.or_else(|| old.filter(|_| world.offmap_rng.gen_bool(0.5))) {
            Some(f) => f,
            // Where a realm has several gods, theirs is one of them, and no other faith of it is begun beside this one.
            None if folk.realm.is_some() && crate::roles::on(world) && levant::on(world) => missions::bring_one(world, folk.realm.unwrap(), id, folk.cult),
            None => {
                let new = belief::found(world, id, customs, old);
                levant::take_cult(world, new, folk.language.family, &customs, folk.cult, None);
                pantheon::begins(world, new, pantheon::Origin::Old, id);
                new
            }
        };
        world.tribes[a].faith = faith;
        for m in world.tribes[a].members.clone() {
            if world.sim(m).bond.is_none() {
                pantheon::bring_up(world, m, &gods);
                pantheon::follow(world, m, faith);
            }
        }
        world.tribes[a].gods = pantheon::gods_among(world, &world.tribes[a].members);
        crate::roles::settled(world, a, folk.realm);
    }
    let name = world.name_tribe(&folk.language);
    world.tribes[a].name = name;
    world.tribes[a].territory = world.land.capacity_of(&cells);
    world.arrive(a, folk.parent);
    // The landing itself is told of by whoever saw it.
    world.chronicle.pop();
    if let Some(head) = outcasts::grown(world, a).into_iter().find(|&m| world.sim(m).patron.is_none() && world.sim(m).bond.is_none()) {
        world.activate(a);
        politics::install_chief(world, head);
        world.activate(a);
    }
    if let Some(b) = b.filter(|_| keep) {
        if world.tribes[b].cells.is_empty() {
            let party: Vec<SimId> = outcasts::grown(world, a);
            if let Some(&head) = party.first() {
                overrun(world, a, b, world.tribes[a].chief.unwrap_or(head), &party);
            }
        } else if let Some(lord) = world.tribes[a].chief {
            let homes = townsfolk(world, b, &cells);
            flee(world, b, &cells, &homes);
            if !homes.is_empty() {
                subject(world, a, b, &homes, lord);
            }
        } else {
            flee(world, b, &cells, &[]);
        }
    }
    if ships::on(world) {
        ships::beach(world, id, home, Hull::Sail);
    }
    world.offmap.strangers.push(id);
    world.stats.offmap.settled += 1;
    world.stats.offmap.settlers += heads as u32;
    true
}

// ---- Those who leave ----

/// How much someone of the tribe at `t` would like to be somewhere else, and what for most.
fn itch(world: &World, t: usize, id: SimId, crowded: f32, beaten: bool, squeeze: f32) -> (f32, Why) {
    let (s, tribe) = (world.sim(id), &world.tribes[t]);
    let feud = s.grudges.iter().filter(|g| g.feud.is_some()).map(|g| g.weight).fold(0.0, f32::max);
    let dues = (s.taken + s.patron_taken).max(0.0);
    let apart = if world.cfg.belief && tribe.outcast.is_none() { 1.0 - pantheon::among(s, tribe) } else { 0.0 };
    let all = [
        (s.starvation.clamp(0.0, 1.0), Why::Famine),
        (0.8 * (crowded - 1.0).clamp(0.0, 1.0), Why::Crowding),
        (1.5 * dues, Why::Dues),
        // Those who only share some of their gods with those around them have less of a reason.
        (if apart >= 0.5 { s.grievance * apart } else { 0.0 }, Why::Faith),
        (if beaten { 0.3 + 0.5 * s.grievance } else { 0.0 }, Why::Defeat),
        (0.6 * feud, Why::Feud),
        (if tribe.outcast.is_some() { 0.6 } else { 0.0 }, Why::Exile),
        (if crate::adventurers::on(world) { crate::adventurers::bachelor_itch(world, t, id, squeeze) } else { 0.0 }, Why::Fortune),
    ];
    let most = all.into_iter().fold((0.0, Why::Famine), |a, b| if b.0 > a.0 { b } else { a });
    // It takes someone who wants more from life.
    (most.0 * (0.6 + 0.8 * s.t(Trait::Ambition) / 100.0), most.1)
}

/// People who have had enough put to sea from camps on the coast.
fn emigrants(world: &mut World) {
    let camps: Vec<(usize, u32, Vec<SimId>)> = ports(world).into_iter().map(|(cell, t, who)| (cell, world.tribes[t].id, who)).collect();
    for (cell, id, who) in camps {
        // A band that went last leaves nothing behind.
        let Some(t) = world.tribe_index(id) else { continue };
        if !sailing(world, cell) || world.offmap.left.get(&world.known_tribe(id)).is_some_and(|&m| world.month < m + AFTER) || who.len() < FEWEST || !tech::has_boats(world, t) {
            continue;
        }
        let tribe = &world.tribes[t];
        let crowded = if tribe.outcast.is_some() { 0.0 } else { tribe.members.len() as f32 / world.land.capacity_of(&tribe.cells).max(1.0) };
        let beaten = tribe.pays_to.is_some_and(|b| world.month < b.since + 24);
        let squeeze = if crate::adventurers::on(world) { crate::adventurers::marriage_squeeze(world, t) } else { 0.0 };
        let free = |m: SimId| {
            let s = world.sim(m);
            s.is_adult() && s.bond.is_none() && !s.is_bound(world.month) && tribe.chief != Some(m) && s.role.is_none()
        };
        let mut fed_up: Vec<(f32, Why, SimId)> = who.iter().copied().filter(|&m| free(m)).map(|m| (itch(world, t, m, crowded, beaten, squeeze), m)).map(|((x, why), m)| (x, why, m)).filter(|x| x.0 >= FED_UP).collect();
        if fed_up.is_empty() {
            continue;
        }
        fed_up.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
        let misery = fed_up.iter().map(|x| x.0.min(1.0)).sum::<f32>() / who.len() as f32;
        if !world.offmap_rng.gen_bool((LEAVES * (3.0 * misery).min(1.0) as f64).clamp(0.0, 1.0)) {
            continue;
        }
        set_sail(world, t, cell, &who, &fed_up);
    }
}

/// Those who want it most leave the tribe at `t` for good, with their households.
fn set_sail(world: &mut World, t: usize, cell: usize, who: &[SimId], fed_up: &[(f32, Why, SimId)]) {
    let id = world.tribes[t].id;
    let wild = world.tribes[t].outcast.is_some();
    let sail = world.ships.iter().position(|s| s.home == cell && s.tribe == id && s.floats() && s.house.is_none() && s.hull != Hull::Galley);
    let room = if sail.is_some() { IN_A_BOAT * (BOATS + 1) } else { IN_A_BOAT * BOATS };
    // Nobody leaves an empty camp behind, but outcasts have none to leave.
    let most = if wild { room } else { room.min((MOST_LEAVE * who.len() as f32) as usize) };
    let mut group: Vec<SimId> = Vec::new();
    let mut whys = [0u32; WHYS];
    for &(_, why, m) in fed_up {
        if group.contains(&m) {
            continue;
        }
        let house: Vec<SimId> = intertribal::household(world, t, m).into_iter().filter(|x| !group.contains(x) && world.sim(*x).alive).collect();
        if group.len() + house.len() > most {
            continue;
        }
        whys[why as usize] += house.len() as u32;
        group.extend(house);
    }
    if group.len() < FEWEST {
        return;
    }
    let why = Why::ALL.into_iter().max_by_key(|&w| (whys[w as usize], std::cmp::Reverse(w))).expect("there are some");
    let from = world.known_tribe(id);
    let head = group[0];
    let genomes = group.iter().take(KEPT).map(|&m| world.sim(m).genome.clone()).collect();
    let knows = group.iter().filter(|&&m| world.sim(m).is_adult()).fold(!0, |k, &m| k & world.sim(m).knows);
    let mut ancestry = [0.0; MAX_FOUNDING_TRIBES];
    for &m in &group {
        for (sum, x) in ancestry.iter_mut().zip(world.sim(m).ancestry) {
            *sum += x / group.len() as f32;
        }
    }
    let lactase = group.iter().flat_map(|&m| world.sim(m).lactase).filter(|&b| b).count() as f64 / (2 * group.len()).max(1) as f64;
    let wants: Vec<Customs> = group.iter().map(|&m| world.sim(m)).filter(|s| s.is_adult()).map(|s| {
        let mut p = culture::preference(s, None);
        crate::unfree::hereditary(world, s, &mut p);
        p
    }).collect();
    let customs = std::array::from_fn(|k| wants.iter().map(|w| w[k]).sum::<f32>() / wants.len().max(1) as f32);
    let lost = world.offmap_rng.gen_bool(LOST[sail.is_some() as usize]);
    let gone = Voyagers { from, month: world.month, heads: group.len() as u32, why, lost, returned: None, language: world.tribes[t].language.clone(), customs, faith: world.sim(head).faith, gods: pantheon::gods_among(world, &group), ancestry, lactase, genomes, knows };
    if let Some(s) = sail {
        world.ships.remove(s);
    }

    let b = leave(world, t, &group);
    depart(world, b);
    if wild && world.tribes[t].members.is_empty() {
        depart(world, t);
    }

    world.offmap.left.insert(from, world.month);
    world.offmap.landfalls.push((world.month, cell, Landfall::Leaving));
    let tally = &mut world.stats.offmap;
    let first = tally.parties == 0;
    tally.parties += 1;
    tally.gone[why as usize] += gone.heads;
    tally.lost += lost as u32;
    let fortune = whys[Why::Fortune as usize];
    if fortune > 0 {
        world.stats.adventurers.sailors += fortune;
    }
    if why == Why::Fortune {
        world.stats.adventurers.sailed += 1;
    }
    let whose = if wild { format!("outcasts, once of the {},", people(from)) } else { format!("of the {}", people(from)) };
    let tail = if first { ". Nobody had ever done that before" } else { "" };
    let text = format!("{} and {} more {whose} put to sea {}, and went over the horizon{tail}", person(head), gone.heads - 1, why.told().replace("the island", crate::starts::ground(world)));
    world.offmap.away.push(gone);
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, from, text);
}

/// The children's children of those who left may come to see the island.
fn returns(world: &mut World) {
    for i in 0..world.offmap.away.len() {
        let v = &world.offmap.away[i];
        if v.lost || v.returned.is_some() || world.month < v.month + 12 * GENERATIONS || !world.offmap_rng.gen_bool(COMES_BACK / 12.0) {
            continue;
        }
        let v = world.offmap.away[i].clone();
        world.offmap.away[i].returned = Some(world.month);
        come_back(world, &v);
    }
}

fn come_back(world: &mut World, v: &Voyagers) {
    let years = (world.month - v.month) / 12;
    let turmoil = worst(world);
    // The worse things are over there, and the less love was lost, the likelier they come with spears.
    let hard = (0.15 + 0.6 * turmoil + if v.why.bitter() { 0.2 } else { 0.0 }) as f64;
    let (roll, trades) = (world.offmap_rng.gen_bool(hard.min(1.0)), world.offmap_rng.gen_bool(TRADES * (1.0 - turmoil as f64)));
    let kind = if roll { 2 } else { !trades as usize };
    let mut customs = v.customs;
    let far = DRIFT * (years as f32 / 100.0).sqrt();
    for c in &mut customs {
        *c = (*c + world.offmap_rng.gen_range(-far..=far)).clamp(0.0, 1.0);
    }
    if kind == 2 {
        customs[culture::FEROCITY] = 0.5 + 0.5 * customs[culture::FEROCITY];
    }
    let mut gods = v.gods.clone();
    if kind > 0 {
        missions::lived_there(world, years, v.from, &mut gods);
    }
    let folk = Folk {
        called: format!("the children of those who left the {} {years} years before", people(v.from)),
        language: v.language.drift_with(0.0, &mut world.offmap_rng),
        customs,
        faith: Some(v.faith),
        gods,
        cult: None,
        ancestry: v.ancestry,
        lactase: v.lactase,
        genomes: v.genomes.clone(),
        knows: v.knows,
        parent: world.root_of(v.from).map(|_| v.from),
        realm: None,
    };
    let there = (v.heads as f32 * GROW.powi(years as i32)) as usize;
    let party = (there / 2).clamp(FEWEST, PARTY);
    // Where their own people live, or anyone who comes of them.
    let kin = |world: &World, t: usize| {
        let id = world.tribes[t].id;
        id == v.from || world.root_of(id).is_some() && world.root_of(id) == world.root_of(v.from)
    };
    let all = ports(world);
    let near = |world: &World| {
        let of = |f: &dyn Fn(usize) -> bool| all.iter().filter(|p| p.2.len() >= PORT && world.tribes[p.1].outcast.is_none() && f(p.1)).max_by_key(|p| (p.2.len(), std::cmp::Reverse(p.0))).map(|p| (p.0, p.1));
        of(&|t| world.tribes[t].id == v.from).or_else(|| of(&|t| kin(world, t))).or_else(|| of(&|_| true))
    };
    let port = near(world);
    match (kind, port) {
        (2, _) => {
            tell_return(world, 2, party.max(FIGHTERS));
            fleet(world, folk, party.div_ceil(FIGHTERS), turmoil > CUT_OFF || v.why.bitter());
        }
        (0, Some((cell, t))) => {
            tell_return(world, 0, IN_A_BOAT);
            let mut hold = lade(world, None, turmoil);
            let id = world.tribes[t].id;
            // Nobody else's ship is told of in the same words.
            world.offmap.told = Some(world.month);
            let (sold, _) = call(world, t, cell, &mut hold, &folk.called, false);
            let tally = &mut world.stats.offmap;
            (tally.calls, tally.empty) = (tally.calls + 1, tally.empty + (sold <= 0.0) as u32);
            let text = format!("A ship came in from the open sea to the {}. On board were {}, come to trade, and they could still make themselves understood", people(id), folk.called);
            world.chronicle(ChronicleKind::Discovery, 3, id, text);
        }
        (_, port) => home_again(world, folk, party, port, v),
    }
}

fn tell_return(world: &mut World, kind: usize, heads: usize) {
    world.stats.offmap.back[kind] += 1;
    world.stats.offmap.returned += heads as u32;
}

/// They ask for somewhere to live: on open land if there is any, with those they come of if there isn't.
fn home_again(world: &mut World, folk: Folk, party: usize, port: Option<(usize, usize)>, v: &Voyagers) {
    let open = |c: &usize| lands(world, *c) && world.land.owner[*c] == NO_OWNER;
    let near = |c: usize| port.map_or(0, |p| world.land.distance(p.0, c));
    let beach = (0..world.land.len()).filter(open).min_by_key(|&c| (near(c), c));
    let Some(cell) = beach.or(port.map(|p| p.0)) else { return };
    tell_return(world, 1, party);
    world.offmap.landfalls.push((world.month, cell, Landfall::Settlers));
    let men = party.div_ceil(3);
    let foe = world.next_tribe_id;
    let (a, _) = come_ashore(world, &folk, men, party - men, cell);
    let told = format!("{party} people came in from the open sea: {}", folk.called);
    if beach.is_some() && settle(world, a, None, cell, &folk, (false, false)) {
        let text = format!("{told}. They settled on an empty stretch of coast, and are the {}", people(foe));
        world.chronicle(ChronicleKind::Tribe, 3, foe, text);
        return;
    }
    let sponsor = port.and_then(|p| outcasts::head(world, p.1));
    let (Some((at, t)), Some(sponsor)) = (port, sponsor) else {
        depart(world, a);
        return;
    };
    let id = world.tribes[t].id;
    let gods = pantheon::brought(world, &folk.gods);
    for m in world.tribes[a].members.clone() {
        let faith = gods.first().map_or_else(|| pantheon::now(world, v.faith), |g| g.0);
        pantheon::bring_up(world, m, &gods);
        pantheon::follow(world, m, faith);
        let s = world.sim_mut(m);
        (s.camp, s.tribe) = (at, id);
    }
    intertribal::move_in(world, a, t, sponsor);
    world.tribes.remove(a);
    world.relations.retain(|&(x, y), _| x != foe && y != foe);
    world.chronicle(ChronicleKind::Tribe, 3, id, format!("{told}. The {} took them in", people(id)));
}

// ---- For those who look on ----

/// How it stands at the end of a year, and what came of it so far.
pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.offmap;
    let turmoil = world.offmap.realms.iter().map(|r| r.turmoil).sum::<f32>() / world.offmap.realms.len().max(1) as f32;
    let (line, ancestry) = world.overseas_share();
    Year { calls: t.calls, tin: (t.tin + t.fetched) as f32, voyages: t.voyages, fleets: t.fleets, prizes: t.prizes + t.waylaid + t.robbed, settlers: t.settlers, gone: t.gone.iter().sum(), back: t.back.iter().sum(), turmoil, waves: t.waves, line, ancestry }
}

/// The CSV's columns, and a row of them.
pub(crate) const CSV_HEAD: &str = ",foreign_ships,overseas_tin,overseas_voyages,sea_raiders,corsair_prizes,sea_settlers,sailed_away,came_back,turmoil_abroad,sea_waves,overseas_line,overseas_ancestry";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{:.1},{},{},{},{},{},{},{:.2},{},{:.3},{:.3}", self.calls, self.tin, self.voyages, self.fleets, self.prizes, self.settlers, self.gone, self.back, self.turmoil, self.waves, self.line, self.ancestry)
    }
}

/// A line for the report, or nothing where the island is alone.
pub(crate) fn summary(worlds: &[World]) -> Option<String> {
    let all: Vec<&World> = worlds.iter().filter(|w| on(w)).collect();
    if all.is_empty() {
        return None;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| all.iter().map(|w| f(&w.stats.offmap)).sum::<f64>();
    let n = |f: &dyn Fn(&Tally) -> u32| sum(&|t| f(t) as f64);
    let whys: Vec<String> = Why::ALL.into_iter().map(|w| (w, n(&|t| t.gone[w as usize]))).filter(|x| x.1 > 0.0).map(|(w, n)| format!("{n:.0} for {}", w.name())).collect();
    let whys = if whys.is_empty() { String::new() } else { format!(" ({})", whys.join(", ")) };
    let living: usize = all.iter().map(|w| w.tribes.iter().filter(|t| w.offmap.strangers.contains(&t.id)).map(|t| w.tribe_population(t).count()).sum::<usize>()).sum();
    let some = |n: f64, one: &str, many: &str| format!("{n:.0} {}", if n == 1.0 { one } else { many });
    let waves = n(&|t| t.waves);
    let waves = if waves > 0.0 { format!(", some of them in {}", some(waves, "great wave", "great waves")) } else { String::new() };
    Some(format!(
        "Beyond the sea: {:.0} foreign ships, {:.0} of which sold nothing, called at {:.0} camps with {:.0} tin and {:.0} fine things for {:.0} food and {:.0} coin, and paid {:.0} for what they took home; tin was cut off for {:.0} months. Houses made {:.0} voyages there, {:.0} of them wrecked and {:.0} robbed, for a profit of {:.0} coin and {:.0} tin. \
         Corsairs took {:.0} foreign ships on the way with {:.0} tin on board, came upon {:.0} loads off the coast and took {:.0}, robbed {:.0} in all, killed {:.0} and carried off {:.0}. \
         {} of raiders came with {:.0} people{waves}: {:.0} won, {:.0} were beaten, {:.0} paid to go, {:.0} given land to fight for the island and {:.0} found nobody. They killed {:.0}, lost {:.0}, took {:.0} captives and {:.0} food. {} of {:.0} settled, and {living} live among them now. \
         {} of {:.0} people sailed away{whys}, {:.0} of them never to arrive; the descendants of {:.0} came to trade, of {:.0} to live here and of {:.0} to raid",
        n(&|t| t.calls), n(&|t| t.empty), n(&|t| t.stops), sum(&|t| t.tin), n(&|t| t.fine), sum(&|t| t.food), crate::coin::reported(worlds, sum(&|t| t.coin)), sum(&|t| t.bought), n(&|t| t.cut_off),
        n(&|t| t.voyages), n(&|t| t.wrecked), n(&|t| t.robbed), crate::coin::reported(worlds, sum(&|t| t.profit)), sum(&|t| t.fetched),
        n(&|t| t.waylaid), sum(&|t| t.tin_lost), n(&|t| t.chased), n(&|t| t.prizes), sum(&|t| t.plunder), n(&|t| t.slain), n(&|t| t.enslaved),
        some(n(&|t| t.fleets), "fleet", "fleets"), n(&|t| t.raiders), n(&|t| t.won), n(&|t| t.beaten), n(&|t| t.paid_off), n(&|t| t.taken_on), n(&|t| t.nobody),
        n(&|t| t.killed), n(&|t| t.fell), n(&|t| t.captives), sum(&|t| t.loot), some(n(&|t| t.settled), "people", "peoples"), n(&|t| t.settlers),
        some(n(&|t| t.parties), "party", "parties"), n(&|t| t.gone.iter().sum()), n(&|t| t.lost), n(&|t| t.back[0]), n(&|t| t.back[1]), n(&|t| t.back[2])
    ))
}

/// For the live view: the realms as `[name, wares, turmoil %, month of the last ship or null]`, with the copper that
/// went there where they come for that, and what came
/// ashore or put to sea in the last year as `[parcel, kind]`; and nothing at all where the island is alone.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) {
        return String::new();
    }
    let realms: Vec<String> = world.offmap.realms.iter().enumerate().map(|(r, realm)| {
        let mut wares: Vec<&str> = if r == TIN_REALM { vec!["tin"] } else { Vec::new() };
        wares.extend(self::wares(world, r).iter().map(|k| k.name()));
        let called = realm.called.map_or("null".to_string(), |m| m.to_string());
        // The page puts no "the" before the name of a land of that age.
        let bare = if world.cfg.levant { ",1" } else { "" };
        format!("[\"{}\",\"{}\",{:.0},{called}{bare}{}]", realm.name, wares.join(", "), 100.0 * realm.turmoil, copper::shown(world, r))
    }).collect();
    let seen: Vec<String> = world.offmap.landfalls.iter().map(|&(_, c, kind)| format!("[{c},{}]", kind as u8)).collect();
    format!(",\"beyond\":[{}],\"landfalls\":[{}]", realms.join(","), seen.join(","))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ships::tests::{HERE, THERE, moor};
    use rand::SeedableRng;

    /// Two tribes of a dozen on either side of a sea that goes on past the edge of the map (see `ships`), with
    /// ore to work and a taste for fine things. The first knows how to sail. Their chiefs are neither bold nor meek.
    fn world(seed: u64) -> World {
        let mut w = ships::tests::world();
        w.cfg = Config { offmap: true, mining: true, fire: true, depletion: true, luxuries: true, piracy: true, bondage: true, tributaries: true, belief: true, outcasts: true, ..w.cfg };
        w.offmap_rng = SeedableRng::seed_from_u64(seed);
        w.rng = SeedableRng::seed_from_u64(seed);
        dawn(&mut w);
        w.offmap.found = 0;
        for t in 0..2 {
            let head = w.tribes[t].members[0];
            w.sim_mut(head).traits.set(Trait::Ambition, 50.0);
            w.tribes[t].chief = Some(head);
        }
        w
    }

    /// There are realms beyond the sea of a world, at peace, and their ships know the way.
    pub(crate) fn open_the_sea(w: &mut World) {
        dawn(w);
        w.offmap.found = 0;
    }

    /// A ship lies at a camp of the tribe at `t`, and it isn't the first.
    pub(crate) fn lies_at(w: &mut World, t: usize, cell: usize, hold: &mut Hold) {
        call(w, t, cell, hold, "the Far", false);
    }

    /// A month in which ships may come from any of them.
    pub(crate) fn ships_call(w: &mut World) {
        for r in 0..REALMS {
            merchants(w, r);
        }
    }

    fn stone_coast(seed: u64) -> World {
        let mut w = world(seed);
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).knows = 0;
        }
        w
    }

    #[test]
    fn foreign_ships_pass_by_stone_age_camps_until_the_coast_can_trade() {
        let mut w = stone_coast(7);
        w.cfg.coastal_readiness = true;
        w.cfg.apocalyptic = true;
        // A darkening sky would send whole peoples to the coast if they knew the way.
        w.offmap.corsairs = 1.0;
        let mut rng = w.offmap_rng.clone();
        assert!(corsairs(&mut w, &[HERE + 1], 0, &[], None, Load::default(), false).is_none());
        assert_eq!(w.offmap_rng.clone().r#gen::<u64>(), rng.r#gen::<u64>());
        w.offmap.corsairs = 0.0;
        for m in 0..120 {
            w.month = m;
            w.skies.winter = (m == 0).then_some((0, 0.5));
            month(&mut w);
        }
        assert_eq!(w.stats.offmap, Tally::default());
        assert_eq!(w.offmap.corsairs, 0.0);
        assert!(w.offmap.coming.is_empty());

        let smith = w.tribes[0].members[0];
        w.sim_mut(smith).knows = tech::with(&[Tech::Copperworking]);
        w.offmap.found = 12 * FOUND.1;
        for m in 120..360 {
            w.month = m;
            w.skies.winter = (m == 120).then_some((120, 0.5));
            month(&mut w);
        }
        assert!(w.stats.offmap.calls > 0);
        assert!(w.stats.offmap.waves > 0 && w.stats.offmap.fleets > 0);
        assert!(w.offmap.corsairs > 0.0);
    }

    #[test]
    fn sailors_on_the_open_coast_draw_ships_even_without_copper() {
        let mut w = world(7);
        w.cfg.coastal_readiness = true;
        w.offmap.found = 12 * FOUND.1;
        let coastal: Vec<_> = w.tribes[0].members.iter().map(|&id| (id, w.sim(id).camp)).collect();
        for &(id, _) in &coastal {
            w.sim_mut(id).camp = HERE - 1;
        }
        assert!(!within_reach(&mut w), "inland sailors are not yet within reach");
        for &(id, camp) in &coastal {
            w.sim_mut(id).camp = camp;
        }
        assert!(within_reach(&mut w), "coastal sailors bring foreign ships");
        for &(id, _) in &coastal {
            w.kill(id, crate::sim::DeathCause::OldAge);
        }
        assert!(within_reach(&mut w), "discovery stays latched after losing qualifying residents");
    }

    #[test]
    fn without_coastal_readiness_the_old_clock_and_rolls_apply() {
        let mut w = stone_coast(7);
        let mut old = stone_coast(7);
        w.offmap.found = 1;
        old.offmap.found = 1;
        for m in 0..120 {
            w.month = m;
            old.month = m;
            month(&mut w);

            omens(&mut old);
            carry_beyond(&mut old);
            copper::month(&mut old);
            if m >= old.offmap.found {
                lurk(&mut old);
                ships_call(&mut old);
                houses(&mut old);
                raiders(&mut old);
            }
            emigrants(&mut old);
            returns(&mut old);
            assert_eq!(w.offmap_rng.clone().r#gen::<u64>(), old.offmap_rng.clone().r#gen::<u64>());
            assert_eq!(w.stats.offmap, old.stats.offmap);
            if m == 0 {
                assert_eq!(w.offmap.corsairs, 0.0);
            }
        }
        assert!(w.stats.offmap.calls > 0 && w.offmap.corsairs > 0.0);
    }

    #[test]
    fn departing_raiders_count_once_and_leave_no_record_of_hunger() {
        use crate::ravages;

        let mut w = Box::new(world(7));
        w.cfg.war_ravages = true;
        let folk = sea_peoples(&mut w);
        let (a, party) = come_ashore(&mut w, &folk, 8, 2, HERE);
        let raid = ravages::Battle::March(ravages::begin(&mut w, a, 0, party[0], false));
        raid.register(&mut w, &party, &[]);
        let id = party[1];
        w.sim_mut(id).starvation = 1.0;
        ravages::hunger(&mut w);
        w.sim_mut(id).starvation = 0.0;
        assert!(ravages::vulnerability(&w, id) > 1.0);
        let arrived = w.tribe_population(&w.tribes[a]).filter(|s| s.alive && s.is_born()).count() as u64;
        w.kill_in_battle(party[0], "at the landing".into(), Some(raid.casualty(true)));
        let tribe = w.tribes[a].id;

        depart(&mut w, a);
        ravages::month(&mut w);
        assert!(w.tribe_index(tribe).is_none());
        assert_eq!(w.sim(id).death, Some(DeathCause::Departed));
        assert_eq!(ravages::vulnerability(&w, id), 1.0);
        let attack = w.ravages.tally.losses[0];
        assert_eq!(attack.battle, 1);
        assert_eq!(attack.campaign_months, arrived);
        assert_eq!(attack.months, arrived);
    }

    /// Raiders of a realm land somewhere, in so many ships. Returns whether they won, if it came to a fight.
    pub(crate) fn raid(w: &mut World, realm: usize, ships: usize, stay: bool) -> Option<bool> {
        let folk = Folk { realm: Some(realm), ..sea_peoples(w) };
        let (won, beaten) = (w.stats.offmap.won, w.stats.offmap.beaten);
        fleet(w, folk, ships, stay);
        (w.stats.offmap.won + w.stats.offmap.beaten > won + beaten).then_some(w.stats.offmap.won > won)
    }

    /// Where raiders of a realm would land.
    pub(crate) fn would_land(w: &mut World, realm: usize) -> usize {
        prey(w, Some(realm), None).expect("someone lives by the sea").0
    }

    /// A house of the first tribe sends a ship to a realm and it comes home, manned by three of them.
    pub(crate) fn there_and_back(w: &mut World, realm: usize) {
        w.cfg.guilds = true;
        moor(w, 0, HERE, Hull::Merchantman);
        let m = w.tribes[0].members.clone();
        let house = guilds::form(w, guilds::GuildKind::Merchant, m[1], &m[2..5]) as u32;
        w.guilds[house as usize].coffer = 40.0;
        venture(w, house, 0, 0, realm);
    }

    /// Children of some who left the first tribe a hundred years ago come back with the gods they had, for good or to rob it.
    pub(crate) fn children_return(w: &mut World, god: u32) {
        let (from, language, customs, genome) = (w.tribes[0].id, w.tribes[0].language.clone(), w.tribes[0].customs, w.sims[0].genome.clone());
        let lactase = w.sims[0].lactase.iter().filter(|&&b| b).count() as f64 / 2.0;
        let v = Voyagers { from, month: 0, heads: 20, why: Why::Exile, lost: false, returned: None, language, customs, faith: god, gods: vec![(god, 1.0)], ancestry: [0.0; MAX_FOUNDING_TRIBES], lactase, genomes: vec![genome], knows: 0 };
        w.month = 12 * 100;
        come_back(w, &v);
    }

    fn heads(w: &World, t: usize) -> usize {
        w.tribe_population(&w.tribes[t]).filter(|s| s.alive).count()
    }

    fn feed(w: &mut World, t: usize, store: f32) {
        let head = w.tribes[t].members[0];
        w.sim_mut(head).store = store;
    }

    fn sea_peoples(w: &mut World) -> Folk {
        let language = w.offmap.realms[0].language.clone();
        let lactase = w.offmap.realms[0].lactase;
        Folk { called: "strangers".into(), language, customs: [0.8; culture::COUNT], faith: None, gods: Vec::new(), cult: None, ancestry: [0.0; MAX_FOUNDING_TRIBES], lactase, genomes: Vec::new(), knows: 0, parent: None, realm: None }
    }

    /// Everyone is where they should be: in one tribe if they live, and tribes hold what the land says they do.
    fn sound(w: &World) {
        let mut seen = std::collections::BTreeSet::new();
        for t in w.tribes.iter() {
            assert!(t.members.iter().all(|m| seen.insert(*m)));
            assert!(t.cells.iter().all(|&c| t.outcast.is_some() || w.land.owner[c] == t.id));
        }
        assert!(w.sims.iter().all(|s| !s.alive || seen.contains(&s.id)), "someone alive is nowhere");
        assert!((0..w.land.len()).all(|c| w.land.owner[c] == NO_OWNER || w.tribe_index(w.land.owner[c]).is_some_and(|t| w.tribes[t].cells.contains(&c))));
    }

    #[test]
    fn the_lands_of_that_age_are_distinct_and_speak_their_own_tongues() {
        for seed in 0..40 {
            let mut w = World::new(Config { grid: 6, founding_tribes: 4, ..Config::default() }, seed);
            dawn(&mut w);
            let island: Vec<usize> = w.tribes.iter().map(|t| t.language.family).collect();
            let mut tongues: Vec<usize> = w.offmap.realms.iter().map(|r| r.language.family).collect();
            assert!(levant::TIN_FROM.contains(&tongues[TIN_REALM]), "tin comes from the east");
            for (r, realm) in w.offmap.realms.iter().enumerate() {
                assert_eq!(wares(&w, r), levant::WARES[realm.language.family]);
                assert!(levant::LANDS.contains(&(realm.name.as_str(), realm.language.family)), "{}", realm.name);
                let heard = levant::TIN_FROM.iter().all(|f| island.contains(f));
                assert!(!island.contains(&realm.language.family) || r == TIN_REALM && heard, "a tongue not yet heard on the island");
                assert!(levant::CULTS[realm.language.family].iter().any(|c| Some(c) == realm.cult));
                assert_eq!(levant::the(&w, &realm.name), realm.name);
            }
            tongues.sort_unstable();
            tongues.dedup();
            assert_eq!(tongues.len(), REALMS);
        }
    }

    #[test]
    fn ships_from_afar_only_reach_the_coast_of_the_open_sea() {
        let w = world(1);
        assert!(lands(&w, HERE) && lands(&w, THERE));
        assert!((0..w.land.len()).all(|c| !lands(&w, c) || w.land.is_coastal(c)));
        assert!(!lands(&w, HERE - 1), "inland");
        assert_eq!(ports(&w).iter().map(|p| (p.0, p.1, p.2.len())).collect::<Vec<_>>(), [(HERE, 0, 12), (THERE, 1, 12)]);
    }

    #[test]
    fn there_is_no_tin_on_the_island_but_ships_bring_it_to_whoever_works_metal() {
        let mut w = world(2);
        let sn = Deposit::Tin as usize;
        feed(&mut w, 0, 200.0);
        let hold = || Hold { tin: 12.0, fine: [0; luxury::COUNT], purse: 0.0, dear: MARKUP, terms: 1.0, room: 0.0, grain: 0.0, cargo_left: Hull::Merchantman.hold() };
        let (sold, _) = call(&mut w, 0, HERE, &mut hold(), "the Far", true);
        assert_eq!((w.tribes[0].resources[sn], sold), (0.0, 0.0), "nobody has any use for it");
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).knows |= tech::with(&[Tech::Copperworking]);
        }
        call(&mut w, 0, HERE, &mut hold(), "the Far", false);
        assert_eq!(w.tribes[0].resources[sn], A_LITTLE, "to see what it does");
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).knows |= tech::with(&[Tech::BronzeWeapon]);
        }
        w.tribes[0].resources[sn] = 0.0;
        let before = w.sim(w.tribes[0].members[0]).store;
        call(&mut w, 0, HERE, &mut hold(), "the Far", false);
        let got = w.tribes[0].resources[sn];
        assert!(got > A_LITTLE, "{got}");
        let paid = before - w.sim(w.tribes[0].members[0]).store;
        assert!((paid - got * mining::price(Deposit::Tin) * MARKUP).abs() < 0.01, "{paid} for {got}");
        // With war at home they ask three times as much, and have less of it.
        assert_eq!(lade(&mut w, Some(TIN_REALM), 1.0).tin, 0.0);
        assert!(lade(&mut w, Some(TIN_REALM), 0.9).dear > 2.5 * lade(&mut w, Some(TIN_REALM), 0.0).dear);
        assert_eq!(lade(&mut w, Some(1), 0.0).tin, 0.0, "the others have none");
    }

    #[test]
    fn whoever_has_the_harbour_buys_for_those_inland_as_well() {
        let bought = |thirsty: bool| {
            let mut w = world(3);
            w.cfg.trade = true;
            feed(&mut w, 0, 400.0);
            // The second people live next door, away from the sea.
            let old = std::mem::replace(&mut w.tribes[1].cells, vec![HERE - 1]);
            w.land.owner[old[0]] = NO_OWNER;
            w.land.owner[HERE - 1] = w.tribes[1].id;
            let smiths = if thirsty { [0, 1].as_slice() } else { &[0] };
            for &t in smiths {
                for id in w.tribes[t].members.clone() {
                    w.sim_mut(id).knows |= tech::with(&[Tech::Copperworking, Tech::BronzeWeapon]);
                }
            }
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).camp = HERE - 1;
            }
            call(&mut w, 0, HERE, &mut Hold { tin: 20.0, fine: [0; luxury::COUNT], purse: 0.0, dear: MARKUP, terms: 1.0, room: 0.0, grain: 0.0, cargo_left: Hull::Merchantman.hold() }, "the Far", false);
            w.tribes[0].resources[Deposit::Tin as usize]
        };
        let (own, both) = (bought(false), bought(true));
        assert!(both > 1.5 * own && own > 0.0, "{own} {both}");
    }

    #[test]
    fn fine_things_come_over_the_sea_for_the_rich() {
        let mut w = world(4);
        let chief = w.tribes[0].members[0];
        feed(&mut w, 0, 400.0);
        let mut hold = lade(&mut w, None, 0.0);
        call(&mut w, 0, HERE, &mut hold, "the Far", true);
        assert!(w.stats.offmap.fine > 0 && w.stats.offmap.food > 0.0);
        assert!(w.treasures.chests[&chief].own.iter().sum::<f32>() >= 1.0);
        assert!(w.chronicle.last().unwrap().text.contains("Nobody had known that there was anyone beyond the sea"));
    }

    #[test]
    fn strangers_have_no_coins_before_there_are_any_over_there() {
        let paid = |eras: bool, month: u32, iron: Option<u32>| {
            let mut w = world(4);
            w.cfg = Config { trade: true, guilds: true, real_prices: true, free_prices: true, emergent_money: true, advanced_tech: true, tech_eras: eras, ..w.cfg };
            let to = w.tribes[0].members[1];
            money::tests::expects(&mut w, to, money::Kind::Coin, 1.0);
            w.month = month;
            w.stats.first_invented[Tech::Ironworking as usize] = iron.map(|year| (year, String::new(), String::new()));
            pay(&mut w, 0, to, 6.0, true);
            (w.sim(to).coin, money::holds(w.sim(to), money::Kind::Silver))
        };
        let (silver, coin) = ((0.0, 1.0), (6.0, 0.0));
        assert_eq!(paid(true, 12 * 300, None), silver, "nobody works iron yet");
        assert_eq!(paid(true, 12 * (200 + COINS_LATER) - 1, Some(200)), silver, "nor has for long");
        assert_eq!(paid(true, 12 * (200 + COINS_LATER), Some(200)), coin);
        assert_eq!(paid(false, 0, None), coin, "as ever where there are no ages");
    }

    #[test]
    fn ships_come_down_in_price_before_they_sail_on() {
        let paid = |rate: f32| {
            let mut w = world(4);
            (w.cfg.trade, w.cfg.real_prices) = (true, true);
            feed(&mut w, 0, 4000.0);
            let mut rates = [1.0; market::WARES];
            rates[market::fine(Luxury::Wine)] = rate;
            w.rates.insert(HERE, rates);
            w.market_of.insert(HERE, HERE);
            let mut hold = Hold { tin: 0.0, fine: [0; luxury::COUNT], purse: 0.0, dear: MARKUP, terms: 1.0, room: 0.0, grain: 0.0, cargo_left: Hull::Merchantman.hold() };
            hold.fine[Luxury::Wine as usize] = 1;
            let (sold, _) = call(&mut w, 0, HERE, &mut hold, "the Far", false);
            assert_eq!(hold.fine[Luxury::Wine as usize], 0, "at {rate}");
            sold / luxury::price(Luxury::Wine)
        };
        let (dear, cheap) = (paid(4.0), paid(0.5));
        assert!((cheap - MARKUP).abs() < 0.01, "never for less than it is worth to them: {cheap}");
        assert!(dear > MARKUP && dear < 4.0, "too dear for the chief at first: {dear}");
    }

    #[test]
    fn ships_pay_what_fine_things_go_for_here_if_it_is_worth_it_to_them_and_to_the_seller() {
        let got = |rate: f32, free: bool| {
            let mut w = world(4);
            (w.cfg.trade, w.cfg.real_prices, w.cfg.free_prices) = (true, true, free);
            let seller = w.tribes[0].members[1];
            for id in w.tribes[0].members.clone() {
                (w.sim_mut(id).store, w.sim_mut(id).coin) = (0.0, 0.0);
            }
            w.sim_mut(seller).store = 3.0;
            w.treasures.chests.entry(seller).or_default().stock[Luxury::Wine as usize] = 1.0;
            let mut rates = [1.0; market::WARES];
            rates[market::fine(Luxury::Wine)] = rate;
            w.rates.insert(HERE, rates);
            w.market_of.insert(HERE, HERE);
            let mut hold = Hold { tin: 0.0, fine: [0; luxury::COUNT], purse: 50.0, dear: MARKUP, terms: 1.0, room: 0.0, grain: 0.0, cargo_left: Hull::Merchantman.hold() };
            call(&mut w, 0, HERE, &mut hold, "the Far", false);
            ((50.0 - hold.purse) / luxury::price(Luxury::Wine), w.treasures.chests[&seller].stock[Luxury::Wine as usize])
        };
        assert_eq!((got(2.0, false), got(0.1, false)), ((1.0, 0.0), (1.0, 0.0)), "it was always the same");
        let (usual, good) = (got(1.0, true), got(1.2, true));
        assert!(usual.1 == 0.0 && good.1 == 0.0 && (good.0 / usual.0 - 1.2).abs() < 1e-3, "{usual:?} {good:?}");
        assert_eq!((got(2.0, true), got(0.1, true)), ((0.0, 1.0), (0.0, 1.0)), "too dear for them, and too cheap for whoever has it");
    }

    #[test]
    fn a_ship_sails_on_from_those_who_buy_nothing_and_remembers_them() {
        let mut w = world(6);
        feed(&mut w, 0, 5000.0);
        feed(&mut w, 1, 0.0);
        for m in 0..12 * 40 {
            w.month = m;
            merchants(&mut w, 1);
            let head = w.tribes[0].members[0];
            w.treasures.chests.remove(&head);
        }
        let (tally, liked) = (&w.stats.offmap, &w.offmap.realms[1].ports);
        assert!(tally.calls > 10 && tally.stops > tally.calls, "{} {}", tally.calls, tally.stops);
        assert!(liked[&HERE] > 2.0 * liked[&THERE], "{liked:?}");
        assert!(tally.empty * 5 < tally.calls, "{} of {}", tally.empty, tally.calls);
    }

    #[test]
    fn war_beyond_the_sea_keeps_ships_and_tin_away() {
        let run = |turmoil: f32| {
            let mut w = world(5);
            feed(&mut w, 0, 5000.0);
            for m in 0..12 * 60 {
                w.month = m;
                for r in 0..REALMS {
                    w.offmap.realms[r].turmoil = turmoil;
                    merchants(&mut w, r);
                }
            }
            w.stats.offmap.calls
        };
        let (calm, war) = (run(0.0), run(0.8));
        assert!(calm > 15 && war * 4 < calm, "{calm} {war}");
        // A year without sun here is one there as well.
        for sold in [0.0, 5.0] {
            let mut w = world(5);
            for r in &mut w.offmap.realms {
                r.called = Some(0);
            }
            w.stats.offmap.tin = sold;
            w.skies.winter = Some((0, 0.9));
            for _ in 0..12 {
                omens(&mut w);
            }
            assert!(worst(&w) > CUT_OFF && w.stats.offmap.cut_off > 0);
            assert!(w.chronicle.iter().any(|e| e.text.contains("stayed away")));
            // Only those who ever had tin miss it.
            assert_eq!(w.chronicle.iter().any(|e| e.text.contains("Tin was hardly to be had")), sold > 0.0);
        }
    }

    #[test]
    fn a_house_with_a_ship_brings_home_more_than_it_took() {
        let (mut home, mut lost) = (0, 0);
        for seed in 0..30 {
            let mut w = world(seed);
            w.cfg.guilds = true;
            moor(&mut w, 0, HERE, Hull::Merchantman);
            let m = w.tribes[0].members.clone();
            let house = guilds::form(&mut w, guilds::GuildKind::Merchant, m[1], &m[2..5]) as u32;
            w.guilds[house as usize].coffer = 40.0;
            w.ships_rng = SeedableRng::seed_from_u64(seed);
            w.offmap.corsairs = 0.5;
            venture(&mut w, house, 0, 0, 1);
            let has = guilds::wealth(&w, house) + w.treasures.chests.get(&m[1]).map_or(0.0, |c| Luxury::ALL.iter().map(|&k| c.stock[k as usize] * luxury::price(k)).sum::<f32>());
            let t = &w.stats.offmap;
            assert_eq!(t.voyages, 1);
            if t.wrecked + t.robbed > 0 {
                assert_eq!(has, 20.0, "what they left at home");
                lost += 1;
            } else {
                assert!(has > 22.0 && t.profit > 0.0, "{has}");
                home += 1;
            }
        }
        assert!(home > 15 && lost > 0, "{home} {lost}");
    }

    #[test]
    fn corsairs_rob_ships_off_the_coast_and_carry_people_off() {
        let (mut prizes, mut enslaved) = (0, 0);
        for seed in 0..40 {
            let mut w = world(seed);
            w.offmap.corsairs = 1.0;
            moor(&mut w, 0, HERE, Hull::Sail);
            let party = w.tribes[0].members[1..5].to_vec();
            let load = Load { food: 20.0, goods: 0.0, coin: 5.0, house: None, fine: false };
            let robbed = std::iter::repeat_with(|| corsairs(&mut w, &[HERE + 1, HERE + 2], 0, &party, Some(0), load, false)).take(400).flatten().next();
            if let Some(r) = robbed {
                assert!(r.by == NOBODY && (r.kept - 0.2).abs() < 1e-6 && w.ships.is_empty());
                prizes += 1;
            }
            carry_beyond(&mut w);
            enslaved += w.stats.offmap.enslaved;
            assert!(w.offmap.caught.is_empty());
            sound(&w);
        }
        assert!(prizes > 25 && enslaved > 20, "{prizes} {enslaved}");
        // There are more of them where there is no order, and more still at the end of the world.
        let many = |turmoil: f32, apocalyptic: bool| {
            let mut w = world(1);
            w.cfg.apocalyptic = apocalyptic;
            for _ in 0..120 {
                w.offmap.realms[1].turmoil = turmoil;
                lurk(&mut w);
            }
            w.offmap.corsairs
        };
        assert!(many(0.0, false) < many(0.5, false) && many(0.5, false) < many(0.5, true));
    }

    #[test]
    fn raiders_rob_a_weak_town_and_go_home_again() {
        let (mut won, mut beaten) = (0, 0);
        for seed in 0..20 {
            let mut w = world(seed);
            // Chiefs who would sooner fight than pay.
            for t in 0..2 {
                w.tribes[t].chief = None;
                feed(&mut w, t, 60.0);
            }
            let folk = sea_peoples(&mut w);
            let before = w.tribes.len();
            fleet(&mut w, folk, 2, false);
            let t = &w.stats.offmap;
            assert_eq!((t.fleets, t.raiders, w.tribes.len(), t.won + t.beaten), (1, 22, before, 1));
            assert!(t.won == 0 || t.loot > 0.0);
            assert!(heads(&w, 0) + heads(&w, 1) >= 10, "somebody always gets away");
            (won, beaten) = (won + t.won, beaten + t.beaten);
            sound(&w);
        }
        assert!(won > 0 && won + beaten == 20, "{won} {beaten}");
    }

    #[test]
    fn a_frightened_chief_pays_raiders_and_is_remembered_for_it() {
        let mut w = world(7);
        for t in 0..2 {
            feed(&mut w, t, 300.0);
            let chief = w.tribes[t].members[0];
            w.sim_mut(chief).traits.set(Trait::Ambition, 1.0);
        }
        let folk = sea_peoples(&mut w);
        fleet(&mut w, folk, 5, false);
        assert_eq!((w.stats.offmap.paid_off, w.stats.offmap.killed, w.offmap.paid.len()), (1, 0, 1));
        sound(&w);
    }

    #[test]
    fn danegeld_is_capped_by_fleet_demand_and_ship_hold() {
        let mut w = world(77);
        for t in 0..2 {
            feed(&mut w, t, 3000.0);
            let chief = w.tribes[t].members[0];
            w.sim_mut(chief).traits.set(Trait::Ambition, 1.0);
        }
        let before: f32 = (0..2).flat_map(|t| w.tribes[t].members.clone()).map(|m| { let s = w.sim(m); s.store + s.grain }).sum();
        let folk = sea_peoples(&mut w);
        fleet(&mut w, folk, 2, false);
        assert_eq!(w.stats.offmap.paid_off, 1);
        let after: f32 = (0..2).flat_map(|t| w.tribes[t].members.clone()).map(|m| { let s = w.sim(m); s.store + s.grain }).sum();
        let lost = before - after;
        assert!(lost <= 2.0 * Hull::Galley.hold() + 1e-2, "2 ships cannot carry more than their hold: {lost}");
        assert!(lost >= EACH * (2 * FIGHTERS) as f32 - 1e-2, "paid enough to buy them off: {lost}");
        let line = w.chronicle.last().expect("chronicle entry").text.as_str();
        assert!(line.contains("44 months of food to go away again"), "{line}");
        sound(&w);
    }

    #[test]
    fn danegeld_pays_coin_first_at_local_worth_and_conserves_wealth() {
        let mut w = world(19);
        let who = w.tribes[0].members.clone();
        let cell = w.sim(who[0]).camp;
        w.prices.insert(cell, trade::Prices { coin: 2.0, ..trade::Prices::USUAL });
        for &m in &who {
            let s = w.sim_mut(m);
            s.store = 200.0;
            s.grain = 50.0;
            s.coin = 1.0;
        }
        let coin_before: f32 = who.iter().map(|&m| w.sim(m).coin).sum();
        let food_before: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        // 2 ships / 22 fighters: demand cap = 55.0, coin worth = 12 * 2.0 = 24.0, food top-up = 31.0.
        let paid = buy_off(&mut w, &who, 2, 22);
        let coin_after: f32 = who.iter().map(|&m| w.sim(m).coin).sum();
        let food_after: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        assert!((paid.coin - coin_before).abs() < 1e-4, "all coin paid first: {paid:?}");
        assert!((paid.food - 31.0).abs() < 1e-3, "food tops up remaining demand: {paid:?}");
        assert!((paid.worth - 55.0).abs() < 1e-3, "total worth hits demand cap: {paid:?}");
        assert!(((coin_before - coin_after) - paid.coin).abs() < 1e-4, "coin conserved");
        assert!(((food_before - food_after) - paid.food).abs() < 1e-3, "food conserved");
        assert_eq!(tell_danegeld(paid, paid.coin.into()), "12 coin and 31 months of food");
        assert!((riches(&w, &who) - (food_after + coin_after * 2.0)).abs() < 1e-3);
    }

    #[test]
    fn danegeld_in_coin_only_takes_no_food_and_reports_coin() {
        let mut w = world(23);
        let who = w.tribes[0].members.clone();
        let cell = w.sim(who[0]).camp;
        w.prices.insert(cell, trade::Prices { coin: 3.0, ..trade::Prices::USUAL });
        for &m in &who {
            let s = w.sim_mut(m);
            s.store = 500.0;
            s.coin = 5.0;
        }
        let food_before: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        let coin_before: f32 = who.iter().map(|&m| w.sim(m).coin).sum();
        // Demand cap = 55.0 food-worth; at 3.0 food/coin that is 55/3 coin, zero food.
        let paid = buy_off(&mut w, &who, 2, 22);
        let food_after: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        let coin_after: f32 = who.iter().map(|&m| w.sim(m).coin).sum();
        assert!((paid.coin - 55.0 / 3.0).abs() < 1e-3, "{paid:?}");
        assert_eq!(paid.food, 0.0, "no bulky food taken when coin covers the demand");
        assert!((food_before - food_after).abs() < 1e-4, "food untouched");
        assert!(((coin_before - coin_after) - paid.coin).abs() < 1e-4, "coin conserved");
        let text = tell_danegeld(paid, paid.coin.into());
        assert!(text.contains("coin") && !text.contains("months of food"), "{text}");
    }

    #[test]
    fn fleet_sack_caps_food_at_galley_hold_and_separates_coin() {
        let mut w = world(108);
        w.cfg.public_works = true;
        let (cell, b_members) = (w.tribes[0].cells[0], w.tribes[0].members.clone());
        let b_id = w.tribes[0].id;
        // Leave room in the hold after stores + hoard so the temple chest also receives its share.
        for &m in &b_members {
            let s = w.sim_mut(m);
            s.store = 0.0;
            s.grain = 0.0;
            s.coin = 0.0;
        }
        w.sim_mut(b_members[0]).store = 20.0;
        w.tribes[0].chief = None;
        w.hoards.push(crate::speculation::Hoard {
            owner: crate::speculation::Owner::Person(b_members[0]),
            cell,
            tribe: b_id,
            food: 20.0,
            paid: 10.0,
            made: 0.0,
            hunch: 0.0,
            windfall: 0.0,
            told: 0,
        });
        let temple = publicworks::temple(&mut w, 1, cell, b_members[0]);
        w.public_works.all[temple].tribe = b_id;
        w.public_works.all[temple].food = 3000.0;
        w.public_works.all[temple].coin = 40.0;

        let total_food = |w: &World| -> f32 {
            let personal: f32 = b_members.iter().map(|&m| { let s = w.sim(m); s.store + s.grain }).sum();
            let hoarded: f32 = w.hoards.iter().map(|h| h.food).sum();
            let chests: f32 = w.public_works.all.iter().map(|x| x.food).sum();
            let granaries: f32 = w.tribes[0].granaries.values().map(|g| g.food).sum();
            personal + hoarded + chests + granaries
        };
        let food_before = total_food(&w);
        let chest_before = w.public_works.all[temple].food;
        let coin_before = w.public_works.all[temple].coin;

        let folk = sea_peoples(&mut w);
        fleet(&mut w, folk, 2, false);
        assert_eq!(w.stats.offmap.won, 1);

        let hold = 2.0 * Hull::Galley.hold();
        let food_lost = food_before - total_food(&w);
        let chest_lost = chest_before - w.public_works.all[temple].food;
        let coin_lost = coin_before - w.public_works.all[temple].coin;
        let coin_rate = trade::going(&w, cell).grain.max(worth::least(&w, 0.1));
        let expected_offmap = food_lost + coin_lost / coin_rate;
        assert!(food_lost <= hold + 1e-3, "total food lost exceeds 2-ship hold: {food_lost}");
        assert!(chest_lost > 0.0 && chest_lost < 3000.0, "temple chest gets leftover share only: {chest_lost}");
        assert!(coin_lost > 0.0, "coin is still looted from temple chest");
        assert!((w.stats.offmap.loot - expected_offmap as f64).abs() < 1e-2, "stats.offmap.loot must include hoard + store + chest food + coin worth: {} vs {expected_offmap}", w.stats.offmap.loot);
        let line = w.chronicle.last().expect("chronicle entry").text.as_str();
        assert!(line.contains("coin") && line.contains("months of food"), "{line}");
        assert!(!line.contains("3000") && !line.contains("2400"), "food reported must obey hold cap: {line}");
    }

    #[test]
    fn merchantman_cargo_left_caps_across_stops() {
        let mut w = world(41);
        let cell = w.tribes[0].cells[0];
        let members = w.tribes[0].members.clone();
        for &m in &members {
            w.sim_mut(m).store = 200.0;
            w.sim_mut(m).cloth = [0.0, 0.0];
        }
        // Tin paid in food with `takes != 1.0` (`dear != MARKUP` and `free_prices` enabled).
        w.cfg.free_prices = true;
        let store_before: f32 = members.iter().map(|&m| w.sim(m).store).sum();
        let mut hold = Hold {
            tin: 10.0,
            fine: [0; luxury::COUNT],
            purse: 50.0,
            dear: MARKUP * 1.5,
            terms: 1.0,
            room: 0.0,
            grain: 0.0,
            cargo_left: 5.0,
        };
        call(&mut w, 0, cell, &mut hold, "the Far", false);
        let store_after: f32 = members.iter().map(|&m| w.sim(m).store).sum();
        let deducted = store_before - store_after;
        assert!((5.0 - hold.cargo_left - deducted).abs() < 1e-3, "cargo_left must fall by exact food deducted: left={}, deducted={deducted}", hold.cargo_left);
        assert!(hold.cargo_left >= 0.0 && hold.cargo_left <= 5.0);

        // Bolts take 0.5 weight each.
        w.cfg.cloth = true;
        w.sim_mut(members[0]).cloth = [4.0, 0.0];
        let mut bolt_hold = Hold {
            tin: 0.0,
            fine: [0; luxury::COUNT],
            purse: 100.0,
            dear: MARKUP,
            terms: 1.0,
            room: 0.0,
            grain: 0.0,
            cargo_left: 1.0,
        };
        call(&mut w, 0, cell, &mut bolt_hold, "the Far", false);
        let bolts_left = w.sim(members[0]).cloth[0];
        assert!(bolts_left >= 2.0 - 1e-4, "cargo_left 1.0 fits at most 2 bolts (0.5 each), left={bolts_left}");
        assert!(bolt_hold.cargo_left >= 0.0 && bolt_hold.cargo_left <= 1.0);

        // Empty hold takes no further bulky food.
        let before_empty: f32 = members.iter().map(|&m| w.sim(m).store).sum();
        hold.cargo_left = 0.0;
        call(&mut w, 0, cell, &mut hold, "the Far", false);
        let after_empty: f32 = members.iter().map(|&m| w.sim(m).store).sum();
        assert!((before_empty - after_empty).abs() < 1e-4, "full hold takes no more bulky food");
    }

    #[test]
    fn venture_caps_grain_and_copper_at_merchantman_hold() {
        let mut w = world(53);
        let cell = w.tribes[0].cells[0];
        let members = w.tribes[0].members.clone();
        w.cfg.guilds = true;
        w.cfg.mining = true;
        w.cfg.free_prices = true;
        for &m in &members {
            let s = w.sim_mut(m);
            s.store = 500.0;
            s.coin = 50.0;
            s.camp = cell;
            s.knows |= tech::with(&[Tech::Sailing, Tech::Shipbuilding, Tech::Copperworking]);
        }
        let g = w.guilds.len() as u32;
        w.guilds.push(guilds::Guild {
            kind: guilds::GuildKind::Merchant,
            master: members[0],
            members: members.clone(),
            tribe: w.tribes[0].id,
            cell,
            coffer: 400.0,
            larder: 0.0,
            founded: 0,
            ended: None,
            peak: members.len() as u16,
            masters: 1,
            deals: 0,
            profit: 0.0,
            strike_until: 0,
            loans: Vec::new(),
            ring: false,
        });
        let ship = w.ships.len();
        ships::tests::moor(&mut w, 0, cell, Hull::Merchantman);
        w.ships[ship].house = Some(g);
        let food_before: f32 = members.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        venture(&mut w, g, 0, ship, 0);
        let food_after: f32 = members.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        let grain_loaded = food_before - food_after;
        let copper_loaded: f32 = w.copper.to.values().sum();
        assert!(grain_loaded + copper_loaded <= Hull::Merchantman.hold() + 1e-3, "grain {grain_loaded} + copper {copper_loaded} exceeds hold");
    }

    #[test]
    fn danegeld_pays_portable_silver_before_food() {
        let mut w = world(29);
        w.cfg = Config { trade: true, guilds: true, real_prices: true, free_prices: true, emergent_money: true, ..w.cfg };
        let who = w.tribes[0].members.clone();
        let silver_price = mining::price(Deposit::Silver);
        let mut silver_before = 0.0f32;
        for (i, &m) in who.iter().enumerate() {
            let s = w.sim_mut(m);
            s.store = 500.0;
            if i == 0 {
                s.purse.ore[Deposit::Silver as usize] = 4.0;
                silver_before += 4.0;
            }
        }
        let food_before: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        let paid = buy_off(&mut w, &who, 2, 22);
        let silver_after: f32 = who.iter().map(|&m| w.sim(m).purse.ore[Deposit::Silver as usize]).sum();
        let food_after: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        let silver_taken = silver_before - silver_after;
        assert!(silver_taken > 0.0 && (paid.valuables - silver_taken * silver_price).abs() < 1e-3, "{paid:?}");
        assert!(((food_before - food_after) - paid.food).abs() < 1e-3, "food conserved");
        assert!((paid.food + paid.valuables - 55.0).abs() < 1e-2, "{paid:?}");
        let text = tell_danegeld(paid, paid.coin.into());
        assert!(text.contains("silver and copper worth ") && text.contains(" months of food"), "{text}");
    }

    #[test]
    fn danegeld_ignores_float_residue_after_coin_covers_demand() {
        let mut w = world(31);
        w.cfg = Config { trade: true, guilds: true, real_prices: true, free_prices: true, emergent_money: true, ..w.cfg };
        let who = w.tribes[0].members.clone();
        let cell = w.sim(who[0]).camp;
        // Non-binary coin worth so `want_coin * coin_value` can leave tiny float residue.
        w.prices.insert(cell, trade::Prices { coin: 0.7, ..trade::Prices::USUAL });
        for (i, &m) in who.iter().enumerate() {
            let s = w.sim_mut(m);
            s.store = 500.0;
            s.coin = 10.0;
            if i == 0 {
                s.purse.ore[Deposit::Silver as usize] = 4.0;
            }
        }
        let silver_before: f32 = who.iter().map(|&m| w.sim(m).purse.ore[Deposit::Silver as usize]).sum();
        let food_before: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        let paid = buy_off(&mut w, &who, 2, 22);
        let silver_after: f32 = who.iter().map(|&m| w.sim(m).purse.ore[Deposit::Silver as usize]).sum();
        let food_after: f32 = who.iter().map(|&m| w.sim(m).store + w.sim(m).grain).sum();
        assert_eq!(paid.valuables, 0.0, "no speck of silver taken: {paid:?}");
        assert_eq!(silver_after, silver_before, "silver untouched");
        assert_eq!(paid.food, 0.0, "no speck of food taken: {paid:?}");
        assert_eq!(food_after, food_before, "food untouched");
    }

    #[test]
    fn those_with_nowhere_to_go_take_land_and_are_a_people_of_their_own() {
        let mut settled = 0;
        for seed in 0..20 {
            let mut w = world(seed);
            for t in 0..2 {
                w.tribes[t].chief = None;
                feed(&mut w, t, 60.0);
            }
            let folk = sea_peoples(&mut w);
            fleet(&mut w, folk, 3, true);
            sound(&w);
            let Some(&id) = w.offmap.strangers.first() else { continue };
            settled += 1;
            let t = w.tribe_index(id).expect("here");
            let tribe = &w.tribes[t];
            assert!(!tribe.cells.is_empty() && tribe.chief.is_some() && w.root_of(id) == Some(id as usize));
            assert!(tribe.faith != w.tribes[0].faith && tribe.language.family != w.tribes[0].language.family);
            assert!(w.tribes[..2].iter().all(|t| !t.cells.is_empty()), "nobody loses all they have");
            assert!(w.chronicle.iter().any(|e| e.text.contains("They never left again")));
            // The shares of the founders' lines leave them out.
            assert_eq!(w.founder_shares().len(), 2);
        }
        assert!(settled > 10, "{settled}");
    }

    #[test]
    fn settlers_of_a_realm_bring_each_of_its_gods_once() {
        for priests in [false, true] {
            let mut shared = 0;
            for seed in 0..20 {
                let mut w = world(seed);
                w.cfg = Config { many_gods: true, pantheons: true, levant: true, foreign_priests: priests, ..w.cfg };
                w.offmap.realms.clear();
                dawn(&mut w);
                let n = w.faiths.len();
                let mut first = Vec::new();
                for _ in 0..2 {
                    let open = (0..w.land.len()).find(|&c| lands(&w, c) && w.land.owner[c] == NO_OWNER).expect("an empty coast");
                    let folk = Folk { realm: Some(0), cult: w.offmap.realms[0].cult, ..sea_peoples(&mut w) };
                    let (a, _) = come_ashore(&mut w, &folk, 4, 8, open);
                    assert!(settle(&mut w, a, None, open, &folk, (false, false)));
                    first.push(w.tribes[a].faith);
                }
                // Theirs is a god of the realm, the same one for those who come after, and none is begun twice.
                assert_eq!(first[0], first[1]);
                assert_eq!(w.faiths[first[0] as usize - 1].land, Some(0));
                let gods: Vec<&str> = w.faiths[n..].iter().filter_map(|f| levant::god(&w, f.id)).collect();
                assert_eq!(gods.len(), gods.iter().collect::<std::collections::BTreeSet<_>>().len(), "{gods:?}");
                assert!(w.faiths[n..].iter().all(|f| f.land == Some(0)));
                shared += (gods.len() > 1) as u32;
            }
            assert!(shared > 10, "{shared}");
        }
    }

    #[test]
    fn settlers_find_their_feet_in_a_world_that_farms() {
        let mut lived = Vec::new();
        for seed in 0..4 {
            let mut w = World::new(Config { grid: 8, across_km: 40.0, founding_tribes: 2, farming_tribes: 2, disease: false, coastal_readiness: false, proportional_punishment: false, dead_at_rest: false, age_cap: false, even_odds: false, procedure: false, ..Config::default() }, seed);
            for _ in 0..12 * 30 {
                w.step();
            }
            let folk = sea_peoples(&mut w);
            w.offmap.found = u32::MAX;
            fleet(&mut w, folk, 2, true);
            let Some(&id) = w.offmap.strangers.first() else { continue };
            let n = heads(&w, w.tribe_index(id).unwrap());
            for _ in 0..12 * 5 {
                w.step();
            }
            lived.push(w.tribe_index(id).map_or(0.0, |t| heads(&w, t) as f32 / n as f32));
        }
        assert!(lived.len() >= 2 && lived.iter().sum::<f32>() / lived.len() as f32 > 0.6, "{lived:?}");
    }

    #[test]
    fn a_bold_chief_gives_them_a_coast_to_guard() {
        let mut w = world(9);
        for t in 0..2 {
            let chief = w.tribes[t].members[0];
            w.sim_mut(chief).traits.set(Trait::Ambition, 80.0);
        }
        let folk = sea_peoples(&mut w);
        fleet(&mut w, folk, 3, true);
        assert_eq!((w.stats.offmap.taken_on, w.stats.offmap.killed), (1, 0));
        let id = w.offmap.strangers[0];
        let lord = w.tribes[w.tribe_index(id).unwrap()].pays_to.expect("sworn").to;
        assert!(w.relation(id, lord) > 0.3);
        sound(&w);
    }

    #[test]
    fn the_end_of_the_world_brings_whole_peoples_over_the_sea() {
        let fleets = |apocalyptic: bool| {
            let mut n = (0, 0);
            for seed in 0..6 {
                let mut w = world(seed);
                w.cfg.apocalyptic = apocalyptic;
                for m in 0..12 * 60 {
                    w.month = m;
                    w.skies.winter = (m % 240 < 24).then_some((m - m % 240, 0.6));
                    omens(&mut w);
                    // Only how many come, not what comes of it.
                    w.tribes[0].members.truncate(1);
                    w.tribes[1].members.truncate(1);
                    raiders(&mut w);
                }
                n = (n.0 + w.stats.offmap.fleets, n.1 + w.stats.offmap.waves);
            }
            n
        };
        let (usual, doom) = (fleets(false), fleets(true));
        assert!(usual.1 <= 2 && doom.1 >= 12 && doom.1 > usual.1 && doom.0 > 3 * usual.0.max(1), "{usual:?} {doom:?}");
    }

    #[test]
    fn apocalyptic_turmoil_hits_harder_and_lingers_longer() {
        let drought = |since| crate::disasters::Drought { centre: 0, radius: 1.0, depth: 0.5, since, until: since + 12, year: 1.0, caught: Vec::new() };
        let mut usual = world(3);
        let mut doom = world(3);
        doom.cfg.apocalyptic = true;
        // Start from zero turmoil with a real drought in skies.droughts and a dim sky.
        for r in 0..REALMS {
            usual.offmap.realms[r].turmoil = 0.0;
            doom.offmap.realms[r].turmoil = 0.0;
        }
        let mut usual_rng = usual.offmap_rng.clone();
        let mut doom_rng = doom.offmap_rng.clone();
        let usual_flare = if usual_rng.gen_bool(FLARES) { usual_rng.gen_range(FLARE.0..=FLARE.1) } else { 0.0 };
        let doom_flare = if doom_rng.gen_bool(FLARES_DOOM) { doom_rng.gen_range(FLARE.0..=FLARE.1) } else { 0.0 };
        usual.skies.droughts.push(drought(0));
        doom.skies.droughts.push(drought(0));
        usual.skies.winter = Some((0, 0.5));
        doom.skies.winter = Some((0, 0.5));
        omens(&mut usual);
        omens(&mut doom);
        let expected_usual = (usual_flare + SUNLESS * 0.5).min(1.0);
        let expected_doom = (doom_flare + SUNLESS_DOOM * 0.5 + PARCHED_DOOM).min(1.0);
        assert!((usual.offmap.realms[0].turmoil - expected_usual).abs() < 1e-6);
        assert!((doom.offmap.realms[0].turmoil - expected_doom).abs() < 1e-6);
        // Verify a drought alone shakes apocalyptic realms and leaves normal worlds alone.
        let quiet_seed = (0..100).find(|&s| {
            let mut r1 = world(s).offmap_rng;
            let mut r2 = r1.clone();
            let f1 = (0..REALMS).any(|_| r1.gen_bool(FLARES));
            let f2 = (0..REALMS).any(|_| r2.gen_bool(FLARES_DOOM));
            !f1 && !f2
        }).expect("a seed with no flares in month 0");
        let mut calm_usual = world(quiet_seed);
        let mut calm_doom = world(quiet_seed);
        calm_doom.cfg.apocalyptic = true;
        for r in 0..REALMS {
            calm_usual.offmap.realms[r].turmoil = 0.0;
            calm_doom.offmap.realms[r].turmoil = 0.0;
        }
        calm_usual.skies.droughts.push(drought(0));
        calm_doom.skies.droughts.push(drought(0));
        omens(&mut calm_usual);
        omens(&mut calm_doom);
        assert_eq!(calm_usual.offmap.realms[0].turmoil, 0.0);
        assert!((calm_doom.offmap.realms[0].turmoil - PARCHED_DOOM).abs() < 1e-6);
        // Normal world turmoil calms faster than apocalyptic turmoil (deterministic flare-free seed).
        calm_usual = world(quiet_seed);
        calm_doom = world(quiet_seed);
        calm_doom.cfg.apocalyptic = true;
        calm_usual.offmap.realms[0].turmoil = 0.8;
        calm_doom.offmap.realms[0].turmoil = 0.8;
        omens(&mut calm_usual);
        omens(&mut calm_doom);
        assert!((calm_usual.offmap.realms[0].turmoil - 0.8 * CALMS).abs() < 1e-6);
        assert!((calm_doom.offmap.realms[0].turmoil - 0.8 * CALMS_DOOM).abs() < 1e-6);
        assert!(calm_doom.offmap.realms[0].turmoil > calm_usual.offmap.realms[0].turmoil);
        // Verify RNG draws in normal mode match the FLARES loop plus one RARE_WAVE roll once past `found`.
        let mut rng_check = world(3).offmap_rng;
        for _ in 0..REALMS {
            if rng_check.gen_bool(FLARES) {
                let _ = rng_check.gen_range(FLARE.0..=FLARE.1);
            }
        }
        let _ = rng_check.gen_bool(RARE_WAVE);
        assert!(usual.offmap_rng == rng_check);
    }

    #[test]
    fn apocalyptic_waves_fleets_and_homeless_share_scale_up() {
        let drought = |since| crate::disasters::Drought { centre: 0, radius: 1.0, depth: 0.5, since, until: since + 12, year: 1.0, caught: Vec::new() };
        // Real drought in skies.droughts starts an apocalyptic wave, respecting cooldown.
        let mut w = world(11);
        w.cfg.apocalyptic = true;
        w.offmap.found = 0;
        w.skies.droughts.push(drought(0));
        omens(&mut w);
        assert_eq!(w.stats.offmap.waves, 1);
        let first_count = w.offmap.coming.len() as u32;
        assert!((WAVE.0..=WAVE.1).contains(&first_count), "{first_count}");
        // Another drought before WAVES_APART does not trigger a new wave.
        w.month = WAVES_APART - 1;
        w.skies.droughts.push(drought(w.month));
        omens(&mut w);
        assert_eq!(w.stats.offmap.waves, 1);
        // At WAVES_APART it does.
        w.month = WAVES_APART;
        w.skies.droughts.push(drought(w.month));
        omens(&mut w);
        assert_eq!(w.stats.offmap.waves, 2);

        // Peak turmoil abroad also triggers a wave in apocalyptic mode after found and cooldown.
        let mut peaked = world(12);
        peaked.cfg.apocalyptic = true;
        peaked.offmap.found = 10;
        peaked.offmap.realms[0].turmoil = 0.95;
        peaked.month = 5;
        omens(&mut peaked);
        assert_eq!(peaked.stats.offmap.waves, 0, "before found");
        peaked.offmap.realms[0].turmoil = 0.95;
        peaked.month = 10;
        omens(&mut peaked);
        assert_eq!(peaked.stats.offmap.waves, 1, "at peak turmoil after found");

        // Normal world ignores eruptions, droughts, and peak turmoil for deterministic waves.
        let mut norm = world(11);
        let mut norm_calm = world(11);
        norm.offmap.found = 0;
        norm_calm.offmap.found = 0;
        norm.offmap.realms[0].turmoil = 0.99;
        norm_calm.offmap.realms[0].turmoil = 0.0;
        norm.skies.droughts.push(drought(0));
        norm.skies.events.push(crate::disasters::Event { month: 0, kind: Kind::Volcano, cells: Vec::new(), strength: 1.0 });
        omens(&mut norm);
        omens(&mut norm_calm);
        assert_eq!(norm.stats.offmap.waves, norm_calm.stats.offmap.waves);
        assert_eq!(norm.offmap.coming, norm_calm.offmap.coming);

        // Apocalyptic raiders arrive with larger fleets (above the old 5-ship cap) and more settlers.
        let sample = |apocalyptic: bool| {
            let mut max_raiders = 0u32;
            let mut settlers = 0u32;
            let mut fleets = 0u32;
            for seed in 0..40 {
                let mut w = world(seed);
                w.cfg.apocalyptic = apocalyptic;
                // Crowd the coast so the coastal ship cap allows full fleet sizes.
                let base_id = w.tribes[0].members[1];
                let g = w.sim(base_id).genome.clone();
                let tid = w.tribes[0].id;
                for _ in 0..250 {
                    let id = w.add_sim(g.clone(), None, None, 300);
                    (w.sim_mut(id).camp, w.sim_mut(id).tribe) = (HERE, tid);
                    w.tribes[0].members.push(id);
                }
                for realm in w.offmap.realms.iter_mut().take(REALMS) {
                    realm.turmoil = 0.95;
                }
                w.offmap.coming.push(0);
                // Force a sailing month.
                w.month = (0..12).find(|&m| {
                    (0..w.land.len()).find(|&c| lands(&w, c)).is_some_and(|c| w.land.season(c, m) >= 1.0)
                }).expect("sailing month");
                w.offmap.coming[0] = w.month;
                raiders(&mut w);
                fleets += w.stats.offmap.fleets;
                settlers += w.stats.offmap.settled;
                max_raiders = max_raiders.max(w.stats.offmap.raiders);
            }
            (fleets, max_raiders, settlers)
        };
        let (norm_s, doom_s) = (sample(false), sample(true));
        // Wave fleets in normal worlds reach up to 5 ships * 11 * 1.7 ≈ 93; apocalyptic reaches up to 8 ships * 11 * 1.7 ≈ 149.
        assert!(doom_s.0 >= 40 && norm_s.0 >= 40, "{norm_s:?} {doom_s:?}");
        assert!(doom_s.1 > norm_s.1 && doom_s.1 > 5 * FIGHTERS as u32, "{norm_s:?} {doom_s:?}");
    }

    #[test]
    fn the_hungry_sail_away_and_their_children_come_back() {
        let mut kinds = [0; 3];
        for seed in 0..30 {
            let mut w = world(seed);
            for id in w.tribes[0].members.clone() {
                w.sim_mut(id).starvation = 0.9;
                w.sim_mut(id).goods[tech::Artifact::Nets as usize] = 1;
            }
            let (from, n) = (w.tribes[0].id, heads(&w, 0));
            let who: Vec<SimId> = w.tribes[0].members.clone();
            let fed_up: Vec<_> = who[1..].iter().map(|&m| (1.0, Why::Famine, m)).collect();
            // More of a crowd, so that enough of them can go.
            let more: Vec<SimId> = (0..12).map(|_| {
                let g = w.sim(who[1]).genome.clone();
                let id = w.add_sim(g, None, None, 300);
                (w.sim_mut(id).camp, w.sim_mut(id).tribe) = (HERE, from);
                w.tribes[0].members.push(id);
                id
            }).collect();
            let all: Vec<SimId> = who.iter().chain(&more).copied().collect();
            set_sail(&mut w, 0, HERE, &all, &fed_up);
            sound(&w);
            let v = w.offmap.away[0].clone();
            assert_eq!((v.from, v.why, v.heads as usize), (from, Why::Famine, n + 12 - heads(&w, 0)));
            assert!(v.heads as usize >= FEWEST && w.stats.deaths.iter().sum::<u32>() == 0, "nobody died of it");
            assert!(w.sims.iter().filter(|s| s.death == Some(DeathCause::Departed)).count() == v.heads as usize);
            assert!(w.chronicle.last().unwrap().text.contains("over the horizon"));
            // Two lifetimes later.
            w.offmap.away[0].lost = false;
            w.month = 12 * GENERATIONS - 1;
            returns(&mut w);
            assert!(w.offmap.away[0].returned.is_none(), "too soon");
            while w.offmap.away[0].returned.is_none() {
                w.month += 1;
                returns(&mut w);
            }
            sound(&w);
            assert_eq!(w.stats.offmap.back.iter().sum::<u32>(), 1);
            for (sum, n) in kinds.iter_mut().zip(w.stats.offmap.back) {
                *sum += n;
            }
            for id in &w.offmap.strangers {
                assert_eq!(w.root_of(*id), w.root_of(from), "they are of the same line");
            }
        }
        assert!(kinds.iter().all(|&n| n > 0), "{kinds:?}");
    }

    #[test]
    fn nothing_comes_or_goes_with_it_off() {
        let cfg = Config { grid: 8, years: 5, offmap: false, ..Config::default() };
        let mut w = World::new(cfg, 11);
        let rng = w.offmap_rng.clone();
        w.run();
        assert!(w.offmap_rng == rng && w.offmap.realms.is_empty() && w.stats.offmap == Tally::default());
        assert!(shown(&w).is_empty() && summary(std::slice::from_ref(&w)).is_none());
        assert!(w.land.mines.iter().any(|m| m.kind == Deposit::Tin), "and there is tin in the hills");
        let on = World::new(Config { offmap: true, ..w.cfg.clone() }, 11);
        assert!(on.land.mines.iter().all(|m| m.kind != Deposit::Tin));
        assert!(!Config::bare().offmap && Config::default().offmap);
    }

    #[test]
    fn come_ashore_sex_flip_preserves_random_ambition() {
        let mut w = world(5);
        w.cfg.random_ambition = true;
        let open = (0..w.land.len()).find(|&c| lands(&w, c) && w.land.owner[c] == NO_OWNER).unwrap_or(0);
        let folk = sea_peoples(&mut w);
        let before = w.sims.len();
        let mut expected_rng = w.ambition_rng.clone();
        let (_, _) = come_ashore(&mut w, &folk, 12, 12, open);
        let mut differed_from_genome = 0;
        for s in &w.sims[before..] {
            let drawn = crate::genes::draw_ambition(&mut expected_rng);
            assert_eq!(s.t(Trait::Ambition), drawn, "sex flip must preserve drawn ambition");
            if (s.t(Trait::Ambition) - s.genome.phenotype()[Trait::Ambition]).abs() > 1e-3 {
                differed_from_genome += 1;
            }
        }
        assert!(differed_from_genome > 0);
    }

    #[test]
    fn overseas_arrivals_carry_lactase_and_returning_exiles_keep_theirs() {
        let mut w = world(7);
        w.offmap.realms[0].lactase = 1.0;
        let open = (0..w.land.len()).find(|&c| lands(&w, c) && w.land.owner[c] == NO_OWNER).unwrap_or(0);
        let folk = sea_peoples(&mut w);
        let before = w.sims.len();
        come_ashore(&mut w, &folk, 4, 8, open);
        let arrived = &w.sims[before..];
        assert!(arrived.iter().any(|s| s.mother.is_some()), "families include children");
        assert!(arrived.iter().all(|s| s.lactase == [true, true]), "adults and children inherit realm lactase");

        // Returning exiles preserve the lactase frequency of the party that sailed away.
        let mut ex = world(9);
        for &m in &ex.tribes[0].members.clone() {
            ex.sim_mut(m).lactase = [true, true];
            ex.sim_mut(m).starvation = 0.9;
            ex.sim_mut(m).goods[tech::Artifact::Nets as usize] = 1;
        }
        let from = ex.tribes[0].id;
        let g = ex.sim(ex.tribes[0].members[0]).genome.clone();
        for _ in 0..12 {
            let id = ex.add_sim(g.clone(), None, None, 300);
            let s = ex.sim_mut(id);
            (s.camp, s.tribe, s.lactase, s.starvation) = (HERE, from, [true, true], 0.9);
            s.goods[tech::Artifact::Nets as usize] = 1;
            ex.tribes[0].members.push(id);
        }
        let all: Vec<SimId> = ex.tribes[0].members.clone();
        let fed_up: Vec<_> = all[1..].iter().map(|&m| (1.0, Why::Famine, m)).collect();
        set_sail(&mut ex, 0, HERE, &all, &fed_up);
        let v = ex.offmap.away.first().expect("party left").clone();
        assert!((v.lactase - 1.0).abs() < 1e-12);
        let before = ex.sims.len();
        let folk = Folk { lactase: v.lactase, ..sea_peoples(&mut ex) };
        home_again(&mut ex, folk, 12, None, &v);
        assert!(ex.sims[before..].iter().all(|s| s.lactase == [true, true]));
    }

    #[test]
    fn rare_sea_peoples_waves_occur_at_roughly_800_year_mtth_in_normal_worlds() {
        let mut total = 0u32;
        let mut zero_seeds = 0u32;
        let mut checked_effect = false;
        for seed in 0..16 {
            let mut w = world(seed);
            w.offmap.found = 0;
            let before = w.stats.offmap.waves;
            for m in 0..12 * 1000 {
                w.month = m;
                let prev = w.stats.offmap.waves;
                omens(&mut w);
                if w.stats.offmap.waves > prev && !checked_effect {
                    assert!(w.offmap.realms.iter().all(|r| r.turmoil >= WAVE_TURMOIL));
                    assert!((WAVE.0..=WAVE.1).contains(&(w.offmap.coming.len() as u32)));
                    assert!(w.chronicle.iter().any(|e| e.text.contains("taking to their ships with their families")));
                    checked_effect = true;
                }
            }
            let waves = w.stats.offmap.waves - before;
            if waves == 0 {
                zero_seeds += 1;
            }
            total += waves;
        }
        assert!(checked_effect, "at least one rare wave fired");
        assert!(zero_seeds > 0, "not every 1000-year game should see a rare wave");
        assert!((8..=36).contains(&total), "expected ~20 waves across 16,000 years, got {total}");

        // Wave fleets outside apocalyptic mode use WAVE_SHIPS and the elevated homeless share.
        let mut wave_max = 0u32;
        let mut wave_settled = 0u32;
        let mut wave_fleets = 0u32;
        let mut quiet_max = 0u32;
        for seed in 0..40 {
            for is_wave in [false, true] {
                let mut w = world(seed);
                let base_id = w.tribes[0].members[1];
                let g = w.sim(base_id).genome.clone();
                let tid = w.tribes[0].id;
                for _ in 0..250 {
                    let id = w.add_sim(g.clone(), None, None, 300);
                    (w.sim_mut(id).camp, w.sim_mut(id).tribe) = (HERE, tid);
                    w.tribes[0].members.push(id);
                }
                for realm in &mut w.offmap.realms {
                    realm.turmoil = 0.0;
                }
                w.month = (0..12).find(|&m| (0..w.land.len()).find(|&c| lands(&w, c)).is_some_and(|c| w.land.season(c, m) >= 1.0)).expect("sailing month");
                if is_wave {
                    w.offmap.coming.push(w.month);
                }
                raiders(&mut w);
                if is_wave {
                    wave_fleets += w.stats.offmap.fleets;
                    wave_settled += w.stats.offmap.settled;
                    wave_max = wave_max.max(w.stats.offmap.raiders);
                } else {
                    quiet_max = quiet_max.max(w.stats.offmap.raiders);
                }
            }
        }
        assert!(wave_fleets >= 40 && wave_max > 3 * FIGHTERS as u32 && wave_max >= quiet_max, "{wave_fleets} {wave_max} {quiet_max}");
        assert!(wave_settled >= 10, "displaced wave fleets often settle: {wave_settled}/{wave_fleets}");

        let w = world(1);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }

    /// A world for great waves: `more` grown-ups like the founders live in the town of the first tribe.
    fn crowded(seed: u64, more: usize) -> World {
        let mut w = world(seed);
        w.cfg.sea_peoples = true;
        w.sea_peoples_rng = SeedableRng::seed_from_u64(seed);
        for t in 0..2 {
            w.tribes[t].chief = None;
            feed(&mut w, t, 60.0);
        }
        let g = w.sim(w.tribes[0].members[1]).genome.clone();
        let tid = w.tribes[0].id;
        for _ in 0..more {
            let id = w.add_sim(g.clone(), None, None, 300);
            (w.sim_mut(id).camp, w.sim_mut(id).tribe) = (HERE, tid);
            w.tribes[0].members.push(id);
        }
        w
    }

    #[test]
    fn a_great_wave_is_as_great_as_the_coast_it_comes_to() {
        let largest = |on: bool, more: usize| {
            let mut most = 0;
            for seed in 0..6 {
                let mut w = crowded(seed, more);
                w.cfg.sea_peoples = on;
                w.month = (0..12).find(|&m| (0..w.land.len()).find(|&c| lands(&w, c)).is_some_and(|c| w.land.season(c, m) >= 1.0)).expect("sailing month");
                w.offmap.coming.push(w.month);
                let before = w.sims.len();
                raiders(&mut w);
                most = most.max(w.sims.len() - before);
                sound(&w);
                assert_eq!(on, w.sea_peoples_rng.get_word_pos() > 0);
                assert_eq!(on, w.stats.sea_peoples != sea_peoples::Tally::default());
            }
            most
        };
        assert!(largest(true, 1500) > largest(false, 1500));
        assert_eq!(largest(true, 0), largest(false, 0), "no more come to an empty coast");
    }

    #[test]
    fn those_of_a_great_wave_keep_the_town_and_their_kin_come_to_them() {
        let (mut first, mut later, mut helped, mut joined) = (0, 0, 0, 0);
        for seed in 0..20 {
            let mut w = crowded(seed, 20);
            // Some of them live a step along the coast.
            let next = w.land.neighbours(HERE).into_iter().find(|&c| lands(&w, c) && w.land.owner[c] == NO_OWNER).expect("more coast");
            (w.land.owner[next], _) = (w.tribes[0].id, w.tribes[0].cells.push(next));
            for &m in w.tribes[0].members.clone().iter().step_by(2) {
                w.sim_mut(m).camp = next;
            }
            let folk = sea_peoples(&mut w);
            land(&mut w, folk, 5, true, true);
            sound(&w);
            let Some((k, _)) = sea_peoples::foothold(&w) else { continue };
            let (id, t) = (w.tribes[k].id, w.stats.sea_peoples.clone());
            assert_eq!((t.fleets, t.won, t.towns), (1, 1, (t.townsfolk > 0) as u32));
            first += t.townsfolk;
            // What was put by in the town stays there.
            assert!(w.tribes.iter().filter(|t| t.id != id).all(|t| !t.granaries.contains_key(&HERE)));
            let folk = sea_peoples(&mut w);
            let peoples = w.offmap.strangers.len();
            land(&mut w, folk, 5, false, true);
            sound(&w);
            assert_eq!(w.offmap.strangers.len(), peoples, "they are no people of their own");
            assert_eq!(sea_peoples::foothold(&w).map(|f| w.tribes[f.0].id), Some(id));
            let t = &w.stats.sea_peoples;
            assert_eq!(t.won + t.beaten, t.fleets);
            (later, helped, joined) = (later + t.towns, helped + t.helped, joined + t.joined);
        }
        assert!(first > 0 && later > 0 && helped > 0 && joined > 0, "{first} {later} {helped} {joined}");
    }

    #[test]
    fn bachelor_squeeze_gives_fortune_itch_overseas_and_zero_when_off() {
        let mut w = world(1);
        let who = w.tribes[0].members.clone();
        for (i, &id) in who.iter().enumerate() {
            let s = w.sim_mut(id);
            s.age = ages::ADULT + 12 * 10;
            s.sex = if i < 9 { Sex::Male } else { Sex::Female };
            s.partner = None;
            s.wives.clear();
            s.children.clear();
            s.starvation = 0.0;
            s.grievance = 0.0;
            s.traits.set(Trait::Ambition, 80.0);
            s.camp = HERE;
        }
        // Two married men leave only one free woman for seven bachelors.
        marriage::marry(&mut w, who[0], who[9]);
        marriage::marry(&mut w, who[1], who[10]);

        // Add more bachelors so `MOST_LEAVE` allows at least `FEWEST` (5) to put to sea.
        let tid = w.tribes[0].id;
        let g = w.sim(who[2]).genome.clone();
        let more: Vec<SimId> = (0..12).map(|_| {
            let id = w.add_sim(g.clone(), None, None, ages::ADULT + 12 * 10);
            let s = w.sim_mut(id);
            (s.sex, s.partner, s.starvation, s.grievance, s.camp, s.tribe) = (Sex::Male, None, 0.0, 0.0, HERE, tid);
            s.wives.clear();
            s.children.clear();
            s.traits.set(Trait::Ambition, 80.0);
            w.tribes[0].members.push(id);
            id
        }).collect();
        let all: Vec<SimId> = who.iter().chain(&more).copied().collect();

        w.cfg.adventurers = false;
        let (off_score, off_why) = itch(&w, 0, who[2], 0.5, false, 1.0);
        assert_eq!((off_score, off_why), (0.0, Why::Famine));

        w.cfg.adventurers = true;
        let squeeze = crate::adventurers::marriage_squeeze(&w, 0);
        let (score, why) = itch(&w, 0, who[2], 0.5, false, squeeze);
        assert_eq!(why, Why::Fortune);
        assert!(score >= FED_UP, "{score}");
        let fed_up: Vec<_> = who[2..9].iter().chain(&more).map(|&m| (score, Why::Fortune, m)).collect();
        set_sail(&mut w, 0, HERE, &all, &fed_up);
        assert_eq!(w.stats.adventurers.sailed, 1);
        assert_eq!(w.stats.adventurers.sailors, w.offmap.away[0].heads);
    }
}
