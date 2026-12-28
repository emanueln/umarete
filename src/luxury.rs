//! Fine things that nobody needs: who makes them, who must have them, and how far they go.
//!
//! **Where they come from.** Amber washes up on some shores, the best furs come out of some
//! forests, incense and spices grow in a few dry or hilly places, and vines for good wine
//! on a few more. Which parcels those are is settled when the land is made. Whoever lives
//! there and knows how gathers and works them in their free time. **Jewelry** takes silver, or
//! copper for want of it, and where a people has neither to spare jewelers melt down their own
//! coin, if there is so much of it about that it buys little. **Glass** takes a kiln. Only as many are at it as a camp has use for, and nobody goes
//! on once it doesn't pay.
//!
//! **Who wants them.** Chiefs, nobles, masters of guilds and anyone with a full purse, the more so
//! the more ambitious they are. Those who hold that nobody is born above others, or keep
//! strictly to what is forbidden, care little for show. The devout burn more incense, and
//! those whose faith forbids drink buy no wine. Each pays out of their own purse, and no
//! more than they think such a thing is worth; a chief without coin gives food from a full store.
//!
//! **What it gets them.** They are looked up to for what they show. Wine is drunk and incense
//! burned, furs go bald and glass breaks, so they are soon back for more. Rings last, and go to an
//! heir, but for what is laid in the grave with the dead. Whoever comes down in the world sells them.
//!
//! **How far they go.** A ring weighs nothing next to what it fetches, so merchant houses
//! go further for such things than for any others, from where they are common to where they
//! are not. What they go for is up to the markets (see `market`).
//!
//! Rolls are on `World::luxury_rng`. `--no-luxuries` turns it all off.

use crate::banking::{self, Holder};
use crate::belief;
use crate::camp::NO_CAMP;
use crate::coin;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::guilds;
use crate::land::{NO_OWNER, Terrain};
use crate::market;
use crate::maths;
use crate::mining::{self, Deposit};
use crate::money;
use crate::ores;
use crate::nobility;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::trade;
use crate::worth;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Luxury {
    Jewelry,
    Amber,
    Furs,
    Incense,
    Spices,
    Wine,
    Glass,
}

pub const COUNT: usize = 7;
/// So much of each, by `Luxury`.
pub type Lots = [f32; COUNT];
const NONE: Lots = [0.0; COUNT];

/// What each is worth, in months of food, and the months of work in it.
const PRICE: Lots = [6.0, 4.5, 2.5, 4.0, 3.5, 2.0, 3.0];
const WORK: Lots = [1.5, 1.5, 0.9, 1.3, 1.2, 0.7, 1.1];
/// What a month of someone's time is worth to them, in months of food.
const TROUBLE: f32 = 1.0;
/// How many of each someone would have who cares for nothing else, and what is used up,
/// worn out or lost of it in a month.
const ROOM: Lots = [3.0, 2.0, 2.0, 3.0, 3.0, 4.0, 2.0];
const USED: Lots = [1.0 / 300.0, 1.0 / 240.0, 1.0 / 60.0, 1.0 / 8.0, 1.0 / 8.0, 1.0 / 4.0, 1.0 / 60.0];
/// Share of what doesn't last that is lost in a month while it waits for a buyer.
const LOST: f32 = 0.01;
/// What they weigh next to other goods of that worth, and how many steps further than for
/// anything else merchant houses go for them.
pub(crate) const LIGHT: f32 = 0.1;
pub(crate) const FURTHER: usize = 4;

/// Places there are for each on a map of the usual size, and the steps around the heart of one
/// that it is found in.
const PLACES: Lots = [0.0, 2.0, 3.0, 2.0, 2.0, 3.0, 0.0];
const USUAL_MAP: f32 = 324.0;
const AROUND: usize = 2;

/// Measures of silver in a ring or a brooch, of copper where there is no silver, and the wood it
/// takes to melt either, and glass, as shares of a parcel's woods in full leaf.
pub(crate) const SILVER: f32 = 0.1;
pub(crate) const COPPER: f32 = 0.5;
const FUEL: f32 = 0.03;
/// Coin that a jeweler doesn't melt down, and what one buys next to the usual from which they
/// would sooner have a ring.
const KEEPS_COIN: f32 = 1.0;
const PLENTIFUL: f32 = 0.7;
/// Silver that a people with jewelers likes to have for them, and how much more for each grown-up.
const FOR_JEWELS: [f32; 2] = [0.5, 0.01];

/// How good at a craft someone must be to make them, people in a camp for each one who does,
/// the share of their free time it takes, and how many they make before they have sold any.
const SKILLED: f32 = 0.3;
const HEADS: usize = 40;
const SHARE: f32 = 0.4;
pub(crate) const STOCK: f32 = 3.0;

/// How much a chief, a noble, a guild's master and a priest have to show, and the highest
/// rank; and coin with which someone cares half as much for show as can be.
const CHIEF: f32 = 1.0;
const NOBLE: f32 = 0.8;
const MASTER: f32 = 0.7;
const PRIEST: f32 = 0.4;
const RANKED: f32 = 0.5;
const RICH: f32 = 6.0;
/// How much less those care who hold everyone to be equal, and who are strict in their faith.
const EQUAL: f32 = 0.5;
const STRICT: f32 = 0.4;
/// Least care for show that anyone goes shopping with.
const CARES: f32 = 0.1;
/// Share of their coin that someone without ambition would spend on one, and how much more the most ambitious.
const SPENDS: f32 = 0.3;
const SPLURGES: f32 = 0.4;
/// Months of food for all who eat from their store that a buyer without coin keeps back.
const KEPT_BACK: f32 = 4.0;
/// How much someone is looked up to in a month for each month of food their fine things are worth.
const SPLENDOUR: f32 = 0.006;
/// Hunger from which people sell what they have, and the share of lasting things that is laid
/// in the grave among those who honour their dead most.
const PAWNS: f32 = 0.4;
const GRAVE: f32 = 0.5;

/// What a purchase comes to for people to talk about it, and months until they talk of the same people again.
const LAVISH: f32 = 12.0;
const TOLD_AGAIN: u32 = 240;

impl Luxury {
    pub const ALL: [Luxury; COUNT] = [Luxury::Jewelry, Luxury::Amber, Luxury::Furs, Luxury::Incense, Luxury::Spices, Luxury::Wine, Luxury::Glass];

    pub fn name(self) -> &'static str {
        match self {
            Luxury::Jewelry => "jewelry",
            Luxury::Amber => "amber",
            Luxury::Furs => "furs",
            Luxury::Incense => "incense",
            Luxury::Spices => "spices",
            Luxury::Wine => "fine wine",
            Luxury::Glass => "glass",
        }
    }

    /// What it is when it isn't what it should be.
    pub(crate) fn bad(self) -> &'static str {
        match self {
            Luxury::Jewelry => "gilded lead sold as silver",
            Luxury::Amber => "resin passed off as amber",
            Luxury::Furs => "moth-eaten furs",
            Luxury::Incense => "incense that was mostly sawdust",
            Luxury::Spices => "spices full of dust",
            Luxury::Wine => "watered wine",
            Luxury::Glass => "cracked glass",
        }
    }

    /// What someone has to know to make it.
    fn craft(self, world: &World) -> Tech {
        match self {
            Luxury::Jewelry => Tech::Copperworking,
            Luxury::Amber => Tech::Cordage,
            Luxury::Furs => Tech::Clothing,
            Luxury::Incense => Tech::Fire,
            Luxury::Spices => Tech::Herbalism,
            Luxury::Wine => Tech::Pottery,
            Luxury::Glass if crate::civic::on(world) => Tech::Kilns,
            Luxury::Glass => Tech::Pottery,
        }
    }

    /// Whether it is only to be had in some places.
    fn local(self) -> bool {
        PLACES[self as usize] > 0.0
    }

    /// Whether it is kept for a lifetime, and can be sold on or left to someone.
    fn lasts(self) -> bool {
        USED[self as usize] < 0.05
    }

    /// How it was first made.
    fn first(self) -> &'static str {
        match self {
            Luxury::Jewelry => "hammered bright metal into rings and brooches",
            Luxury::Amber => "polished amber from the beach into beads",
            Luxury::Furs => "dressed furs too fine to work in",
            Luxury::Incense => "gathered sweet resin to burn",
            Luxury::Spices => "dried spices to sell",
            Luxury::Wine => "pressed a wine worth carrying abroad",
            Luxury::Glass => "drew a cup of glass out of the kiln",
        }
    }
}

/// What someone has of these: to sell, and for themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chest {
    pub stock: Lots,
    pub own: Lots,
}

/// All there is to know of fine things in a world.
#[derive(Clone, Debug, Default)]
pub struct Treasures {
    /// Which of them are to be had on each parcel, by bit.
    pub country: Vec<u8>,
    pub chests: BTreeMap<SimId, Chest>,
    /// Who in the active tribe makes what this month.
    makers: BTreeMap<SimId, Luxury>,
    /// Which of them each tribe has made, and when it was last told what someone there paid.
    known: BTreeSet<(u32, usize)>,
    told: BTreeMap<u32, u32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub made: [f64; COUNT],
    /// How many were sold at home, to another camp, and by merchant houses.
    pub sold: [[f64; COUNT]; 3],
    /// Coin and food paid for them, and what houses got for theirs beyond what they paid.
    pub coin: f64,
    pub food: f64,
    pub margin: f64,
    /// Times that someone bought some: a chief, a noble, a guild's master, anyone else.
    pub buyers: [u32; 4],
    /// Journeys of merchant houses with nothing else, and those that went further than they would otherwise.
    pub caravans: u32,
    pub far: u32,
    /// Silver and copper worked, coin melted down, and things laid in graves.
    pub silver: f64,
    pub copper: f64,
    pub melted: f64,
    pub buried: f64,
}

/// Where things stand at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    pub made: f32,
    pub sold: f32,
    pub coin: f32,
    /// People who have any for themselves, and what those are worth.
    pub holders: u32,
    pub worth: f32,
}

pub fn on(world: &World) -> bool {
    world.cfg.luxuries && trade::on(world)
}

pub(crate) fn price(kind: Luxury) -> f32 {
    PRICE[kind as usize]
}

// ---- The land ----

/// Settle where each is to be found in a new world.
pub(crate) fn lay_down(world: &mut World) {
    if !on(world) || !world.cfg.terrain {
        return;
    }
    let land = &world.land;
    let mut country = vec![0u8; land.len()];
    let scale = land.len() as f32 / USUAL_MAP;
    for kind in Luxury::ALL.into_iter().filter(|k| k.local()) {
        let suits = |c: usize| match kind {
            Luxury::Amber => land.is_coastal(c),
            Luxury::Furs => land.terrain[c] == Terrain::Forest,
            Luxury::Incense => land.terrain[c] == Terrain::Desert,
            Luxury::Spices => land.terrain[c] == Terrain::Hills,
            _ => matches!(land.terrain[c], Terrain::Plains | Terrain::Hills),
        };
        let ground: Vec<usize> = (0..land.len()).filter(|&c| !land.is_sea(c) && suits(c)).collect();
        if ground.is_empty() {
            continue;
        }
        for _ in 0..((PLACES[kind as usize] * scale).round() as usize).max(1) {
            let heart = ground[maths::pick(&mut world.luxury_rng, ground.len())];
            for &c in ground.iter().filter(|&&c| land.hex_distance(heart, c) <= AROUND) {
                country[c] |= 1 << kind as u8;
            }
        }
    }
    world.treasures.country = country;
}

/// Whether people of the active tribe who camp somewhere can gather one of them there.
fn at_hand(world: &World, camp: usize, kind: Luxury) -> bool {
    let country = &world.treasures.country;
    let ours = |c: usize| world.land.owner[c] == world.tribe.id || world.land.owner[c] == NO_OWNER;
    camp < country.len() && std::iter::once(camp).chain(world.land.neighbours(camp)).any(|c| country[c] >> kind as u8 & 1 != 0 && ours(c))
}

// ---- Who makes them ----

/// Whether it pays to make one at what they go for.
fn pays(world: &World, camp: usize, kind: Luxury) -> bool {
    let metal = if kind == Luxury::Jewelry { SILVER * mining::price(Deposit::Silver) } else { 0.0 };
    market::rate(world, camp, market::fine(kind)) * price(kind) >= TROUBLE * WORK[kind as usize] + metal
}

/// Whether someone knows how, and is free to.
fn could_make(world: &World, s: &Sim, kind: Luxury) -> bool {
    // Vines take someone who knows how to make things grow, besides a jar to keep it in.
    tech::knows(s.knows, kind.craft(world)) && (kind != Luxury::Wine || tech::knows(s.knows, Tech::Cultivation))
}

/// Settle who in each camp of the active tribe makes what this month: the best hands, on what pays best first.
fn set_to_work(world: &mut World) {
    let mut camps: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for &id in &world.tribe.members {
        let s = world.sim(id);
        let free = s.alive && s.is_adult() && !s.is_bound(world.month) && s.camp != NO_CAMP && s.starvation < TRAIN_RESERVE;
        if free && world.tribe.chief != Some(id) && (!world.cfg.skills || s.skills[skills::CRAFTING] >= SKILLED) {
            camps.entry(s.camp).or_default().push(id);
        }
    }
    let mut makers = BTreeMap::new();
    for (camp, mut hands) in camps {
        let n = 1 + hands.len() / HEADS;
        hands.sort_by(|&a, &b| world.sim(b).skills[skills::CRAFTING].total_cmp(&world.sim(a).skills[skills::CRAFTING]).then(a.cmp(&b)));
        let gain = |k: Luxury| market::rate(world, camp, market::fine(k)) * price(k) / WORK[k as usize];
        let mut kinds: Vec<Luxury> = Luxury::ALL.into_iter().filter(|&k| pays(world, camp, k) && (!k.local() || at_hand(world, camp, k))).collect();
        kinds.sort_by(|&a, &b| gain(b).total_cmp(&gain(a)));
        for kind in kinds {
            let mut left = n;
            hands.retain(|&id| {
                let takes = left > 0 && could_make(world, world.sim(id), kind);
                if takes {
                    makers.insert(id, kind);
                    left -= 1;
                }
                !takes
            });
        }
    }
    world.treasures.makers = makers;
}

/// Someone gives part of their free time to making something fine. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    let Some(&kind) = world.treasures.makers.get(&id).filter(|_| free > 0.0) else { return 0.0 };
    let (s, k) = (world.sim(id), kind as usize);
    let stock = world.treasures.chests.get(&id).map_or(0.0, |c| c.stock[k]);
    let pace = skills::effect(s, skills::CRAFTING) * guilds::pace(world, id) / WORK[k];
    let time = (SHARE * free).min((STOCK - stock) / pace).min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD);
    if time <= 0.0 || guilds::on_strike(world, id) {
        return 0.0;
    }
    let made = materials(world, id, kind, time * pace);
    if made <= 0.0 {
        return 0.0;
    }
    let time = made / pace;
    world.holdings_mut(id).starvation += TRAIN_FOOD * time;
    let stock = &mut world.treasures.chests.entry(id).or_default().stock[k];
    *stock += made;
    let done = *stock >= 1.0;
    world.stats.luxury.made[k] += made as f64;
    let tribe = world.tribe.id;
    if done && world.treasures.known.insert((tribe, k)) {
        let first = !world.treasures.known.iter().any(|x| x.1 == k && x.0 != tribe);
        // Every people remembers its first jeweler.
        if first || kind == Luxury::Jewelry {
            let how = if first { ", the first anyone ever saw" } else { "" };
            world.chronicle(ChronicleKind::Discovery, 1 + first as u8, tribe, format!("{} of the {} {}{how}", person(id), people(tribe), kind.first()));
        }
    }
    time
}

/// Take what goes into so many of a kind. Returns how many there is enough for.
fn materials(world: &mut World, id: SimId, kind: Luxury, wanted: f32) -> f32 {
    let camp = world.sim(id).camp;
    if !mining::on(world) || !matches!(kind, Luxury::Jewelry | Luxury::Glass) {
        return wanted;
    }
    if kind == Luxury::Glass {
        return if mining::fire_up(world, camp, FUEL * wanted) { wanted } else { 0.0 };
    }
    let own = money::own_silver(world, id, SILVER * wanted);
    if own > 0.0 {
        world.stats.luxury.silver += own as f64;
        return own / SILVER;
    }
    for (metal, each) in [(Deposit::Silver, SILVER), (Deposit::Copper, COPPER)] {
        let own = metal == Deposit::Copper && ores::on(world);
        let used = if own { ores::melt(world, id, metal, each * wanted, FUEL / each) } else { mining::draw(world, camp, metal, each * wanted, FUEL / each) };
        if used > 0.0 {
            *if metal == Deposit::Silver { &mut world.stats.luxury.silver } else { &mut world.stats.luxury.copper } += used as f64;
            return used / each;
        }
    }
    // Nobody melts down coins that buy about as much as they usually do.
    if coin::dear(world) && trade::going(world, camp).coin > PLENTIFUL {
        return 0.0;
    }
    let each = SILVER * mining::SILVER_COIN;
    let coin = (each * wanted).min(world.sim(id).coin - KEEPS_COIN);
    if coin <= 0.0 || !guilds::reckons_in_coin(world, id) || !mining::fire_up(world, camp, FUEL * coin / each) {
        return 0.0;
    }
    banking::remove(world, Holder::Person(id), coin, None);
    world.holdings_mut(id).coin -= coin;
    world.stats.luxury.melted += coin as f64;
    coin / each
}

/// Whether someone makes jewelry this month.
pub(crate) fn makes_jewelry(world: &World, id: SimId) -> bool {
    world.treasures.makers.get(&id) == Some(&Luxury::Jewelry)
}

/// A jeweler makes someone a ring of their own silver.
pub(crate) fn ring(world: &mut World, id: SimId, jeweler: SimId) {
    let k = Luxury::Jewelry as usize;
    world.holdings_mut(jeweler).starvation += TRAIN_FOOD * WORK[k];
    world.treasures.chests.entry(id).or_default().own[k] += 1.0;
    world.stats.luxury.made[k] += 1.0;
    world.stats.luxury.silver += SILVER as f64;
}

/// Silver that people who know so much would have for their jewelers.
pub(crate) fn silver_wanted(world: &World, known: tech::Knowledge, adults: f32) -> f32 {
    if on(world) && tech::knows(known, Tech::Copperworking) { FOR_JEWELS[0] + FOR_JEWELS[1] * adults } else { 0.0 }
}

// ---- Who wants them ----

/// How much someone cares for show, from 0 to about 1.6, among people whose chief is `chief`.
fn taste(world: &World, chief: Option<SimId>, s: &Sim) -> f32 {
    if !s.alive || !s.is_adult() || s.is_bound(world.month) || s.starvation > PAWNS {
        return 0.0;
    }
    let seat = match station(world, chief, s) {
        0 => CHIEF,
        1 => NOBLE,
        2 => MASTER,
        _ if specialists::is_priest(s) => PRIEST,
        _ => 0.0,
    };
    let standing = seat.max(s.coin / (s.coin + RICH)).max(RANKED * s.rank);
    let equal = if world.cfg.hierarchy { EQUAL * (1.0 - s.norms[culture::HIERARCHY]) } else { 0.0 };
    let strict = if world.cfg.belief { STRICT * s.norms[culture::TABOO] } else { 0.0 };
    standing * (0.4 + 1.2 * s.t(Trait::Ambition) / 100.0) * (1.0 - equal - strict).max(0.0)
}

/// Whether someone is a chief (0), a noble (1), the master of a guild (2) or none of them (3).
fn station(world: &World, chief: Option<SimId>, s: &Sim) -> usize {
    let master = || s.guild.and_then(|g| world.guilds.get(g as usize)).is_some_and(|g| g.ended.is_none() && g.master == s.id);
    match () {
        _ if chief == Some(s.id) => 0,
        _ if nobility::noble(world, s.id) => 1,
        _ if master() => 2,
        _ => 3,
    }
}

fn own(world: &World, id: SimId) -> Lots {
    world.treasures.chests.get(&id).map_or(NONE, |c| c.own)
}

/// How many of a kind someone who cares this much would have.
fn room(s: &Sim, taste: f32, sober: f32, kind: Luxury) -> f32 {
    let also = match kind {
        Luxury::Incense => 0.5 + s.norms[culture::FAITH],
        Luxury::Wine => (1.0 - 2.0 * sober).max(0.0),
        _ => 1.0,
    };
    ROOM[kind as usize] * taste * also
}

/// Whether they would have another.
fn wants(world: &World, s: &Sim, taste: f32, sober: f32, kind: Luxury) -> bool {
    taste >= CARES && own(world, s.id)[kind as usize] + 0.5 <= room(s, taste, sober, kind)
}

/// Whether someone who is offered one for something they have would take it.
pub(crate) fn would_have(world: &World, tribe: &Tribe, id: SimId, kind: Luxury) -> bool {
    let s = world.sim(id);
    on(world) && wants(world, s, taste(world, tribe.chief, s), belief::sober(world, tribe), kind)
}

/// The coin someone would part with for fine things in a month, on top of what they have `spent`.
fn allows(s: &Sim, spent: f32) -> f32 {
    ((SPENDS + SPLURGES * s.t(Trait::Ambition) / 100.0) * s.coin - spent).max(0.0)
}

/// Whether someone would give so much coin.
pub(crate) fn affords(world: &World, id: SimId, coin: f32, spent: f32) -> bool {
    coin <= allows(world.sim(id), spent)
}

/// What one goes for on a parcel in coin.
fn in_coin(world: &World, camp: usize, kind: Luxury) -> f32 {
    price(kind) * market::rate(world, camp, market::fine(kind)) * trade::going(world, camp).goods
}

// ---- A month at home ----

/// A month in the active tribe: things are used up, whoever has come down in the world parts
/// with theirs, the best hands are set to work, and those who have some sell to the great of their camp.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let (members, chief) = (world.tribe.members.clone(), world.tribe.chief);
    let sober = belief::sober(world, &world.tribe);
    for &id in &members {
        let Some(mut chest) = world.treasures.chests.get(&id).copied() else { continue };
        let s = world.sim(id);
        if !s.alive {
            continue;
        }
        // The hungry care for nothing but food.
        let (cares, hungry) = (taste(world, chief, s), s.starvation > PAWNS);
        let mut shown = 0.0;
        for kind in Luxury::ALL {
            let k = kind as usize;
            chest.stock[k] *= if kind.lasts() { 1.0 } else { 1.0 - LOST };
            chest.own[k] *= 1.0 - USED[k];
            let fits = room(s, cares, sober, kind);
            if chest.own[k] >= 0.9 && (hungry || kind.lasts() && chest.own[k] - 0.9 >= fits) {
                // Worn or not, it sells as one.
                chest.own[k] = (chest.own[k] - 1.0).max(0.0);
                chest.stock[k] += 1.0;
            }
            shown += chest.own[k].min(ROOM[k]) * PRICE[k];
        }
        world.holdings_mut(id).prestige += SPLENDOUR * shown;
        if chest.stock.iter().chain(&chest.own).all(|&x| x < 0.01) {
            world.treasures.chests.remove(&id);
        } else {
            world.treasures.chests.insert(id, chest);
        }
    }
    set_to_work(world);
    sell_at_home(world, &members, chief, sober);
}

/// Those with something fine to sell find whoever in their own camp cares most for it and can pay.
fn sell_at_home(world: &mut World, members: &[SimId], chief: Option<SimId>, sober: f32) {
    let sells = |world: &World, id: SimId| world.sim(id).alive && !world.sim(id).is_bound(world.month) && world.treasures.chests.get(&id).is_some_and(|c| c.stock.iter().any(|&x| x >= 1.0));
    let sellers: Vec<SimId> = members.iter().copied().filter(|&id| sells(world, id)).collect();
    if sellers.is_empty() {
        return;
    }
    let mut buyers: Vec<(f32, SimId)> = Vec::new();
    for &id in members {
        let cares = taste(world, chief, world.sim(id));
        // Not everybody goes looking every month.
        if cares >= CARES && world.luxury_rng.gen_bool((0.3 + 0.5 * world.sim(id).t(Trait::Ambition).clamp(0.0, 100.0) / 100.0) as f64) {
            buyers.push((cares, id));
        }
    }
    buyers.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let coined = guilds::tribe_has_coinage(world, &world.tribe);
    for seller in sellers {
        let camp = world.sim(seller).camp;
        for kind in Luxury::ALL {
            let k = kind as usize;
            if world.treasures.chests[&seller].stock[k] < 1.0 {
                continue;
            }
            let (coin, rate) = (in_coin(world, camp, kind), market::rate(world, camp, market::fine(kind)));
            let food = price(kind) * rate;
            let buys = |&&(cares, id): &&(f32, SimId)| {
                let s = world.sim(id);
                s.camp == camp
                    && wants(world, s, cares, sober, kind)
                    && (id == seller || (!market::on(world) || market::would_buy(world, id, guilds::purse_or_coin(world, id), rate)) && (has_for(world, id, coin, coined) || spares(world, id, food)))
            };
            let Some(&(_, buyer)) = buyers.iter().find(buys) else { continue };
            let (mut food, mut in_coin) = (food, has_for(world, buyer, coin, coined));
            if worth::on(world) && buyer != seller {
                if !market::would_sell(world, seller, market::fine(kind), rate) {
                    continue;
                }
                let table = worth::table(world, seller);
                // Someone who has plenty to eat wants more of it than someone who hasn't, and the hungry sooner have it than coin.
                let grain = worth::going(world, seller).0;
                let gives = food * (market::gives(world, buyer, world.sim(buyer).store) / rate).max(1.0);
                let asks = table.asks(food).map(|f| f.max(food / grain)).filter(|&f| spares(world, buyer, f) && worth::table(world, buyer).misses(f) <= gives);
                in_coin &= asks.is_none() || !worth::wants_food(world, &table, seller);
                // It is for the seller to say whether what they have will do.
                in_coin &= !money::on(world) || money::could_pay(world, buyer, seller, coin * worth::going(world, seller).1) >= 0.999 * coin * worth::going(world, seller).1;
                if in_coin {
                    worth::paid(world, &table, 0.0, coin);
                } else if let Some(asks) = asks {
                    food = asks;
                    worth::paid(world, &table, food, 0.0);
                } else {
                    worth::turned_down(world);
                    continue;
                }
            }
            if buyer == seller {
                hand(world, seller, buyer, kind, 1.0);
                continue;
            }
            worth::went_for(world, market::fine(kind), rate);
            // One such thing a month is enough for anyone.
            buyers.retain(|b| b.1 != buyer);
            let paid = if in_coin {
                let paid = guilds::settle(world, buyer, seller, coin);
                world.stats.luxury.coin += money::in_coins(world, paid) as f64;
                paid
            } else {
                world.holdings_mut(buyer).store -= food;
                crate::household::put(world, seller, food);
                world.stats.luxury.food += food as f64;
                food
            };
            hand(world, seller, buyer, kind, 1.0);
            guilds::dues(world, seller, paid);
            world.stats.luxury.sold[0][k] += 1.0;
            note(world, chief, buyer);
        }
    }
}

/// Whether someone would give so much coin, or as much of whatever else people take where they pay with that.
fn has_for(world: &World, id: SimId, coin: f32, coined: bool) -> bool {
    if money::on(world) { coin <= (SPENDS + SPLURGES * world.sim(id).t(Trait::Ambition) / 100.0) * money::means(world, id) } else { coined && affords(world, id, coin, 0.0) }
}

/// Whether someone could give so much food for something they don't need.
fn spares(world: &World, id: SimId, food: f32) -> bool {
    let store = world.sim(id).store;
    store >= food && store - KEPT_BACK * writing::need_of_all(world, id) >= food
}

fn note(world: &mut World, chief: Option<SimId>, buyer: SimId) {
    let who = station(world, chief, world.sim(buyer));
    world.stats.luxury.buyers[who] += 1;
}

/// So many change hands, as far as the seller has them.
fn hand(world: &mut World, from: SimId, to: SimId, kind: Luxury, n: f32) {
    let Some(chest) = world.treasures.chests.get_mut(&from) else { return };
    let n = n.min(chest.stock[kind as usize]);
    chest.stock[kind as usize] -= n;
    world.treasures.chests.entry(to).or_default().own[kind as usize] += n;
}

// ---- Trade ----

/// Who among some people has any to sell.
pub(crate) fn sells(world: &World, members: &[SimId]) -> [Option<SimId>; COUNT] {
    let mut has = [None; COUNT];
    if !on(world) || world.treasures.chests.is_empty() {
        return has;
    }
    for &id in members {
        let Some(chest) = world.treasures.chests.get(&id).filter(|_| world.sim(id).alive && !world.sim(id).is_bound(world.month)) else { continue };
        for (k, best) in has.iter_mut().enumerate() {
            let more = |x: SimId| chest.stock[k] > world.treasures.chests[&x].stock[k];
            if chest.stock[k] >= 1.0 && best.is_none_or(more) {
                *best = Some(id);
            }
        }
    }
    has
}

/// Who among some people of one tribe cares most for each and could pay: out of their own purse if
/// anyone reckons in coin, or with the `food` its keeper has to spare.
pub(crate) fn buys(world: &World, tribe: &Tribe, members: &[SimId], camp: usize, coined: bool, food: Option<(SimId, f32)>) -> [Option<SimId>; COUNT] {
    if !on(world) {
        return [None; COUNT];
    }
    buys_at(world, tribe, members, camp, coined, food, Luxury::ALL.map(|k| market::rate(world, camp, market::fine(k))))
}

/// The same where they go for `rates` times the usual.
pub(crate) fn buys_at(world: &World, tribe: &Tribe, members: &[SimId], camp: usize, coined: bool, food: Option<(SimId, f32)>, rates: [f32; COUNT]) -> [Option<SimId>; COUNT] {
    let mut who: [Option<(f32, SimId)>; COUNT] = [None; COUNT];
    if !on(world) {
        return [None; COUNT];
    }
    let sober = belief::sober(world, tribe);
    let goods = trade::going(world, camp).goods;
    let asked = Luxury::ALL.map(|k| (rates[k as usize], price(k) * rates[k as usize] * goods));
    for &id in members {
        let s = world.sim(id);
        let gives = food.filter(|f| f.0 == id).map_or(0.0, |f| f.1);
        let cares = if s.coin > 0.0 && coined || gives > 0.0 { taste(world, tribe.chief, s) } else { 0.0 };
        if cares < CARES {
            continue;
        }
        for kind in Luxury::ALL {
            let (rate, coin) = asked[kind as usize];
            let pays = coined && affords(world, id, coin, 0.0) || gives >= rate * price(kind);
            let best = &mut who[kind as usize];
            if pays && best.is_none_or(|b| cares > b.0) && wants(world, s, cares, sober, kind) && (!market::on(world) || market::would_buy(world, id, s.coin + gives, rate)) {
                *best = Some((cares, id));
            }
        }
    }
    who.map(|w| w.map(|w| w.1))
}

/// How many of a kind a house could sell someone at `each`, buying at `cost`, from whoever has them to sell.
pub(crate) fn lot(world: &World, tribe: &Tribe, seller: SimId, buyer: SimId, kind: Luxury, most: f32) -> f32 {
    let (s, k) = (world.sim(buyer), kind as usize);
    let fits = room(s, taste(world, tribe.chief, s), belief::sober(world, tribe), kind) - own(world, buyer)[k] + 0.5;
    let has = world.treasures.chests.get(&seller).map_or(0.0, |c| c.stock[k]);
    fits.min(has).min(most).floor().max(0.0)
}

/// The coin someone would let a merchant have for such things.
pub(crate) fn purse(world: &World, id: SimId) -> f32 {
    allows(world.sim(id), 0.0)
}

/// Some leave whoever had them, for whoever wants them or for a robber's own chest.
pub(crate) fn sold(world: &mut World, from: SimId, to: SimId, kind: Luxury, n: f32, robbers: Option<u32>) {
    let Some(band) = robbers else { return hand(world, from, to, kind, n) };
    let taker = world.tribe_index(band).and_then(|t| {
        let t = &world.tribes[t];
        t.chief.into_iter().chain(t.members.iter().copied()).find(|&id| world.sim(id).alive && world.sim(id).is_adult())
    });
    match taker {
        Some(taker) => hand(world, from, taker, kind, n),
        None => {
            if let Some(chest) = world.treasures.chests.get_mut(&from) {
                chest.stock[kind as usize] = (chest.stock[kind as usize] - n).max(0.0);
            }
        }
    }
}

/// Some got to whoever wanted them in another camp, for so much food and coin. If a merchant house
/// brought them, that and what it had paid for them.
pub(crate) fn delivered(world: &mut World, (from, to): (usize, usize), buyer: SimId, kind: Luxury, n: f32, (food, coin): (f32, f32), by: Option<(u32, f32)>) {
    let t = &mut world.stats.luxury;
    t.sold[1 + by.is_some() as usize][kind as usize] += n as f64;
    (t.food, t.coin) = (t.food + food as f64, t.coin + coin as f64);
    t.margin += by.map_or(0.0, |b| (coin - b.1) as f64);
    let (theirs, chief) = (world.tribes[to].id, world.tribes[to].chief);
    note(world, chief, buyer);
    let month = world.month;
    if food + coin < LAVISH || world.treasures.told.get(&theirs).is_some_and(|&at| month < at + TOLD_AGAIN) {
        return;
    }
    world.treasures.told.insert(theirs, month);
    let who = if chief == Some(buyer) { format!("{}, chief of the {},", person(buyer), people(theirs)) } else { format!("{} of the {}", person(buyer), people(theirs)) };
    let whose = if from == to { "their own people".into() } else { format!("the {}", people(world.tribes[from].id)) };
    let paid = if coin >= food { format!("{pieces:.0} coin", pieces = world.coins(coin)) } else { format!("{food:.0} months of food") };
    let text = match by {
        Some((house, _)) => format!("{who} paid the house of {} {paid} for {} from {whose}", person(world.guilds[house as usize].master), kind.name()),
        None => format!("{who} paid {whose} {paid} for {}", kind.name()),
    };
    world.chronicle(ChronicleKind::Tribe, 1, theirs, text);
}

// ---- What the dead leave ----

/// What someone had goes to their heir, but for what is laid in the grave with them.
pub(crate) fn inherit(world: &mut World, dead: SimId) {
    let Some(mut chest) = world.treasures.chests.remove(&dead) else { return };
    let staying = world.tribe.members.clone();
    let heir = farm::heir(world, dead, &staying);
    let grave = if heir.is_none() { 1.0 } else if world.cfg.ancestors { GRAVE * world.tribe.customs[culture::ANCESTORS] } else { 0.0 };
    for kind in Luxury::ALL {
        let buried = grave * chest.own[kind as usize];
        chest.own[kind as usize] -= buried;
        world.stats.luxury.buried += if kind.lasts() { buried as f64 } else { 0.0 };
    }
    let Some(heir) = heir else { return };
    let theirs = world.treasures.chests.entry(heir).or_default();
    for k in 0..COUNT {
        theirs.stock[k] += chest.stock[k];
        theirs.own[k] += chest.own[k];
    }
}

// ---- What there is ----

/// How many of some people have fine things, what those are worth, and which there are most of, by worth.
pub fn of<'a>(world: &World, all: impl Iterator<Item = &'a Sim>) -> (u32, f32, Vec<Luxury>) {
    let (mut holders, mut sums) = (0, NONE);
    for s in all.filter(|s| s.alive) {
        let Some(chest) = world.treasures.chests.get(&s.id) else { continue };
        holders += chest.own.iter().any(|&x| x >= 0.5) as u32;
        for (k, sum) in sums.iter_mut().enumerate() {
            *sum += chest.own[k] * PRICE[k];
        }
    }
    let mut most: Vec<Luxury> = Luxury::ALL.into_iter().filter(|&k| sums[k as usize] >= 0.5 * price(k)).collect();
    most.sort_by(|&a, &b| sums[b as usize].total_cmp(&sums[a as usize]));
    (holders, sums.iter().sum(), most)
}

pub fn now(world: &World) -> Stock {
    if !on(world) {
        return Stock::default();
    }
    let t = &world.stats.luxury;
    let (holders, worth, _) = of(world, world.population());
    Stock { made: t.made.iter().sum::<f64>() as f32, sold: t.sold.iter().flatten().sum::<f64>() as f32, coin: t.coin as f32, holders, worth }
}

/// Which of them are to be had on some parcels.
pub fn found_on(world: &World, cells: impl Iterator<Item = usize>) -> Vec<Luxury> {
    let all = cells.filter_map(|c| world.treasures.country.get(c)).fold(0, |all, x| all | x);
    Luxury::ALL.into_iter().filter(|&k| all >> k as u8 & 1 != 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    const HERE: usize = 9;

    /// Six people of one camp who know coins, with nothing to their names; nobody is anybody.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, starting_population: 6, camps: true, trade: true, guilds: true, luxuries: true, ..Config::flat() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.chief = None;
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.starvation, s.camp, s.rank) = (None, None, 300, -1.0, HERE, 0.0);
            (s.children, s.fields, s.knows, s.grain, s.store, s.coin) = (Vec::new(), Vec::new(), tech::with(&[Tech::Coinage]), 0.0, 0.0, 0.0);
            s.skills[skills::CRAFTING] = 0.5;
            s.traits.set(Trait::Ambition, 50.0);
            (s.norms[culture::HIERARCHY], s.norms[culture::TABOO], s.norms[culture::FAITH]) = (1.0, 0.0, 0.5);
        }
        (w, m)
    }

    fn stock(w: &mut World, id: SimId, kind: Luxury, n: f32) {
        w.treasures.chests.entry(id).or_default().stock[kind as usize] = n;
    }

    fn months(w: &mut World, n: u32) {
        for _ in 0..n {
            month(w);
            w.month += 1;
        }
    }

    #[test]
    fn switched_off_there_are_none_and_nothing_is_drawn() {
        let cfg = Config { luxuries: false, ..Config::default() };
        let mut w = World::new(cfg, 3);
        let before = w.luxury_rng.clone();
        for _ in 0..24 {
            w.step_month();
        }
        assert!(w.treasures.country.is_empty() && w.treasures.chests.is_empty() && w.luxury_rng == before);
        assert_eq!((now(&w), &w.stats.luxury), (Stock::default(), &Tally::default()));
    }

    #[test]
    fn each_is_found_where_it_could_be_and_not_everywhere() {
        let w = World::new(Config::default(), 3);
        let land = &w.land;
        let has = |c: usize, k: Luxury| w.treasures.country[c] >> k as u8 & 1 != 0;
        for c in 0..land.len() {
            assert!(!land.is_sea(c) || w.treasures.country[c] == 0);
            assert!(!has(c, Luxury::Furs) || land.terrain[c] == Terrain::Forest);
            assert!(!has(c, Luxury::Incense) || land.terrain[c] == Terrain::Desert);
            assert!(!has(c, Luxury::Amber) || land.is_coastal(c));
            assert!(!has(c, Luxury::Jewelry) && !has(c, Luxury::Glass));
        }
        let n = |k: Luxury| (0..land.len()).filter(|&c| has(c, k)).count();
        assert!(n(Luxury::Furs) > 0 && n(Luxury::Furs) < (0..land.len()).filter(|&c| land.terrain[c] == Terrain::Forest).count());
    }

    #[test]
    fn the_rich_and_the_ambitious_want_them_and_the_strict_and_the_equal_do_not() {
        let (mut w, m) = world();
        let cares = |w: &World| taste(w, w.tribe.chief, w.sim(m[0]));
        assert_eq!(cares(&w), 0.0, "nobody without means or standing");
        w.sim_mut(m[0]).coin = 6.0;
        let rich = cares(&w);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        let vain = cares(&w);
        w.tribe.chief = Some(m[0]);
        assert!(rich > 0.0 && vain > rich && cares(&w) > vain);
        w.cfg.hierarchy = true;
        w.sim_mut(m[0]).norms[culture::HIERARCHY] = 0.0;
        let equal = cares(&w);
        w.sim_mut(m[0]).norms[culture::TABOO] = 1.0;
        assert!(equal < 0.6 * vain / rich && cares(&w) < 0.3 * equal);
    }

    #[test]
    fn a_chief_pays_the_jeweler_in_coin_and_is_looked_up_to_until_it_is_gone() {
        let (mut w, m) = world();
        stock(&mut w, m[1], Luxury::Jewelry, 2.0);
        stock(&mut w, m[1], Luxury::Wine, 2.0);
        months(&mut w, 12);
        assert!(w.stats.luxury.buyers == [0; 4], "nobody here has anything to show");
        stock(&mut w, m[1], Luxury::Jewelry, 1.0);
        w.sim_mut(m[0]).coin = 40.0;
        w.tribe.chief = Some(m[0]);
        months(&mut w, 12);
        let own = own(&w, m[0]);
        assert!(own[Luxury::Jewelry as usize] > 0.9 && w.stats.luxury.buyers[0] >= 1);
        let (rich, sold) = (w.sim(m[0]), w.sim(m[1]));
        assert!(sold.coin >= PRICE[Luxury::Jewelry as usize] && (rich.coin + sold.coin - 40.0).abs() < 1e-3);
        assert!(rich.prestige > 0.0 && sold.prestige == 0.0);
        // Wine is drunk long before a ring is worn out.
        w.treasures.chests.insert(m[0], Chest { own: [1.0; COUNT], ..Chest::default() });
        w.treasures.chests.remove(&m[1]);
        months(&mut w, 12);
        let left = self::own(&w, m[0]);
        assert!(left[Luxury::Wine as usize] < 0.05 && left[Luxury::Jewelry as usize] > 0.9);
    }

    #[test]
    fn whoever_goes_hungry_sells_what_they_have() {
        let (mut w, m) = world();
        w.treasures.chests.insert(m[2], Chest { own: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ..Chest::default() });
        w.tribe.chief = Some(m[2]);
        months(&mut w, 1);
        assert!(own(&w, m[2])[0] > 0.9);
        w.sim_mut(m[2]).starvation = 0.8;
        months(&mut w, 1);
        assert!(own(&w, m[2])[0] == 0.0 && sells(&w, &m)[0] == Some(m[2]));
    }

    #[test]
    fn silver_goes_into_rings_and_plentiful_coin_where_there_is_none() {
        let (mut w, m) = world();
        w.cfg.dear_coin = false;
        w.cfg.terrain = false;
        // Where metal takes no ore neither do rings.
        assert_eq!(materials(&mut w, m[0], Luxury::Jewelry, 1.0), 1.0);
        let mut w = World::new(Config { luxuries: true, starting_population: 10, ..Config::default().plain() }, 3);
        w.activate(0);
        let id = w.tribe.members.iter().copied().find(|&x| w.sim(x).is_adult()).expect("a grown-up");
        let camp = w.tribe.cells[0];
        (w.sim_mut(id).camp, w.sim_mut(id).knows) = (camp, tech::with(&[Tech::Copperworking, Tech::Coinage]));
        let silver = Deposit::Silver as usize;
        w.tribe.resources[silver] = 0.15;
        assert!((materials(&mut w, id, Luxury::Jewelry, 1.0) - 1.0).abs() < 1e-4 && (w.tribe.resources[silver] - 0.05).abs() < 1e-4);
        w.tribe.resources = mining::NO_ORE;
        assert_eq!(materials(&mut w, id, Luxury::Jewelry, 1.0), 0.0, "nothing to make it of");
        w.sim_mut(id).coin = 5.0;
        assert!((materials(&mut w, id, Luxury::Jewelry, 1.0) - 1.0).abs() < 1e-4);
        assert!((w.sim(id).coin - (5.0 - SILVER * mining::SILVER_COIN)).abs() < 1e-4);
        w.cfg.dear_coin = true;
        assert_eq!(materials(&mut w, id, Luxury::Jewelry, 1.0), 0.0, "coins buy too much to melt them");
    }

    #[test]
    fn an_heir_gets_them_but_for_what_is_laid_in_the_grave() {
        let (mut w, m) = world();
        w.cfg.ancestors = true;
        w.tribe.customs[culture::ANCESTORS] = 1.0;
        w.sim_mut(m[0]).children = vec![m[1]];
        w.sim_mut(m[0]).alive = false;
        w.treasures.chests.insert(m[0], Chest { stock: [1.0; COUNT], own: [2.0; COUNT] });
        inherit(&mut w, m[0]);
        let theirs = w.treasures.chests[&m[1]];
        assert_eq!((theirs.stock, theirs.own), ([1.0; COUNT], [2.0 * (1.0 - GRAVE); COUNT]));
        assert!(!w.treasures.chests.contains_key(&m[0]) && w.stats.luxury.buried > 0.0);
    }

    #[test]
    fn a_whole_world_makes_sells_and_wears_them() {
        let cfg = Config { grid: 6, capacity: 75.0, across_km: 32.0, founding_tribes: 2, farming_tribes: 2, luxuries: true, ..Config::default().plain() };
        let mut w = World::new(cfg, 3);
        while w.month < 12 * 120 && !w.is_extinct() && w.stats.luxury.sold[1].iter().sum::<f64>() < 3.0 {
            w.step();
        }
        let t = &w.stats.luxury;
        assert!(t.made.iter().sum::<f64>() > 0.0 && t.sold[1].iter().sum::<f64>() >= 3.0, "{t:?}");
        assert!(w.treasures.chests.values().all(|c| c.stock.iter().chain(&c.own).all(|&x| x >= 0.0)));
        assert!(w.population().all(|s| s.coin >= 0.0 && s.store >= -1e-3));
    }

    #[test]
    fn those_who_live_where_vines_grow_and_know_how_make_wine_and_glass_takes_a_kiln() {
        let (mut w, m) = world();
        w.land.owner.fill(NO_OWNER);
        let knows = |w: &mut World, id: SimId, t: &[Tech]| w.sim_mut(id).knows = tech::with(t);
        knows(&mut w, m[0], &[Tech::Pottery]);
        knows(&mut w, m[1], &[Tech::Pottery, Tech::Cultivation]);
        set_to_work(&mut w);
        assert_eq!(w.treasures.makers.values().copied().collect::<Vec<_>>(), [Luxury::Glass], "no vines, and one pair of hands is enough");
        w.treasures.country = vec![0; w.land.len()];
        w.treasures.country[HERE] = 1 << Luxury::Wine as u8;
        set_to_work(&mut w);
        let made: Vec<_> = [m[0], m[1]].map(|id| w.treasures.makers.get(&id).copied()).into();
        assert_eq!(made, [Some(Luxury::Glass), Some(Luxury::Wine)]);
        assert!(build(&mut w, m[1], 1.0) > 0.0 && w.treasures.chests[&m[1]].stock[Luxury::Wine as usize] > 0.0);
        assert_eq!(build(&mut w, m[2], 1.0), 0.0);
        w.cfg.civic = true;
        assert_eq!(Luxury::Glass.craft(&w), Tech::Kilns);
    }

    #[test]
    fn whoever_starves_has_food_for_a_fine_thing_and_others_coin() {
        for (hunger, in_food) in [(1.0, true), (-1.0, false)] {
            let (mut w, m) = world();
            w.cfg.free_prices = true;
            stock(&mut w, m[0], Luxury::ALL[0], 1.0);
            (w.sim_mut(m[0]).starvation, w.sim_mut(m[0]).store) = (hunger, if hunger > 0.0 { 0.0 } else { 12.0 });
            (w.sim_mut(m[1]).store, w.sim_mut(m[1]).coin, w.sim_mut(m[1]).rank) = (60.0, 60.0, 5.0);
            w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
            sell_at_home(&mut w, &m, Some(m[1]), 0.0);
            assert_eq!((w.stats.luxury.food > 0.0, w.stats.luxury.coin > 0.0), (in_food, !in_food), "{hunger}");
        }
    }
}
