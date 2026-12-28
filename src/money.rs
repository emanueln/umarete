//! What people take for what they sell because others will take it from them in turn.
//!
//! **Barter** fails when whoever has what someone needs wants nothing that they have. But some things are easier to
//! get rid of again than others: many have a use for them, they keep, and a purse holds a good deal of them. Whoever has noticed
//! takes some of such a thing though they have no use for it themselves. That is one more person who takes it, and so it is easier still
//! to pass on. Where that ends up differs from place to place: with salt, sheep or silver by weight, with several of
//! them, or with none.
//!
//! **What people have to pay with** is what they own: animals, wool and cloth as they always did, and now salt, copper and silver
//! in a purse of their own, besides what is their tribe's. They come by those from whoever sells what the tribe can spare, from strangers'
//! ships, and by being paid in them. Salt in a purse is used up by those whose food would spoil without it, metal goes to the
//! smiths when they are short of it, and cloth ends up on someone's back.
//!
//! **What people expect** of each thing is their own: which share of what it goes for they think they would get for it. They go by what
//! became of what they offered themselves, by what they see others at their camp take and refuse, by what their chief takes, and by
//! what those they live with and look up to think. The young start from what their parents think and from how many around
//! them have a use for the thing. Without news they drift back to that, very slowly.
//!
//! **What a thing counts for** to whoever is offered it is what it is worth to them to use, as far as they have a use for
//! it, or what they expect to get for it, if that is more: less what the moths, the damp and an empty meadow take until then, what it takes
//! to carry, and their doubts about whether it is any good. For less than a twentieth of what it goes for they don't want it at all. Whoever pays gives
//! first what they would miss least, and nobody pays with half a goat.
//!
//! **Coin** is one of these things. To know how to strike it doesn't make anybody take it. It needs no
//! weighing and nobody has to look for lead in it, and it is worth no less than its metal to whoever takes that.
//!
//! Which thing is a people's money, if any, is only ever for the report to say. Nobody here knows. No rolls are made. `--no-emergent-money`
//! leaves things as they were, with nothing but food until someone knows coinage, and coin for everyone from then on.

use crate::banking::{self, Holder, Marks, Stamp};
use crate::camp::NO_CAMP;
use crate::cloth;
use crate::coin;
use crate::farm;
use crate::genes::Trait;
use crate::guilds;
use crate::herds;
use crate::luxury::{self, Luxury};
use crate::market;
use crate::marriage;
use crate::mining::{self, Deposit, NO_ORE, Ores};
use crate::nomads;
use crate::ores;
use crate::reputation;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::tech::{self, Artifact, Tech};
use crate::tools;
use crate::trade;
use crate::world::{ChronicleKind, Tribe, World, people};
use crate::worth::{self, Table};
use crate::writing;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// Something that people can own and hand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Salt,
    Copper,
    Silver,
    Cloth,
    Wool,
    Goats,
    Cattle,
    Coin,
    /// Only where all metal is somebody's (see `ores`).
    Tin,
    Iron,
}

pub const KINDS: usize = 10;
/// Those of them with columns in the CSV: tin and iron have theirs elsewhere.
const IN_CSV: usize = 8;

/// How much of each of them, by weight for salt and metal and by the piece for animals and bolts.
pub(crate) type Lots = [f32; KINDS];

/// Months that someone thinks they will have a thing before they pass it on, and share of its worth that goes into carrying
/// something as heavy as food for as long.
const WAIT: f32 = 6.0;
const CARRY: f32 = trade::TRANSIT_LOSS;
/// Share of salt that the damp gets each month, and of the animals of someone who doesn't know how to keep them.
const DAMP: f32 = 0.005;
const NEGLECT: f32 = 0.05;
/// How much less people would give for something they can't be sure of, of a stranger, and of someone whose people has true weights.
const DOUBTS: Lots = [0.04, 0.08, 0.12, 0.04, 0.04, 0.05, 0.05, 0.0, 0.08, 0.08];
const STRANGERS: f32 = 1.5;
const TRUE_WEIGHTS: f32 = 0.5;
/// How much it weighs with people that they may be left sitting on a thing, and how much less with the most ambitious.
const WARY: f32 = 0.5;
const DARING: f32 = 0.5;
/// Share of what it goes for below which a thing isn't worth carrying home, and from which others say that it was taken.
const TRIFLE: f32 = 0.05;
const TAKES: f32 = 0.5;
/// How much more than a thing is worth to them someone gives to be done with it, and how many times that if they need their food.
const HAGGLES: f32 = 1.1;
const PRESSED: f32 = 3.0;
/// Months of food's worth below which nobody gets out the scales.
const PINCH: f32 = 0.02;

/// How far someone's own experience, a month of what they see around them, what their chief takes and those near to them move what they
/// expect, how many deals it takes to be sure of what one sees, and how fast it all fades.
const LIVED: f32 = 0.5;
const SEEN: f32 = 0.05;
const SURE: f32 = 3.0;
const FROM_ABOVE: f32 = 0.05;
const NEAR: f32 = 0.02;
const FADES: f32 = 0.002;
/// How much of what the young expect comes from their parents.
const BROUGHT_UP: f32 = 0.7;

/// Food in store from which people put some by in other things, months of everyone's needs they keep, and share of the rest that
/// they part with in a month: the same as for coin.
const SAVES_FROM: f32 = 6.0;
const RESERVE: f32 = 5.0;
const PART: f32 = 0.1;
/// Months that salt is bought for, and herds from which nobody wants any more animals, in herds one can start with.
const SALT_FOR: f32 = 12.0;
const HERD: f32 = 3.0;
/// Months of food on the hoof that a household without a herd has a use for.
const SLAUGHTER: f32 = 2.0;

/// Metal weighed out in a year for each grown head with which people think of coins half as soon as they ever would for it,
/// and how much sooner that is at the most. What was weighed out is forgotten in a few years.
const WEIGHED: f32 = 0.05;
const SOONER: f64 = 5.0;
const KEEPS_IN_MIND: f32 = 0.8;

/// Years that the report looks back on, payments it takes to say anything, and shares from which a thing is what a people pays in,
/// and down to which it stays so.
const YEARS: usize = 10;
const ENOUGH: f32 = 20.0;
const MOSTLY: f32 = 0.5;
const STILL: f32 = 0.4;
/// Years in a row that it has to look like that before anyone would say that their ways have changed.
const SETTLED: u32 = 5;
/// Purses that the live view shows for each people.
const SHOWN: usize = 6;

impl Kind {
    pub const ALL: [Kind; KINDS] = [Kind::Salt, Kind::Copper, Kind::Silver, Kind::Cloth, Kind::Wool, Kind::Goats, Kind::Cattle, Kind::Coin, Kind::Tin, Kind::Iron];
    const WEIGHED: [Kind; Deposit::COUNT] = [Kind::Salt, Kind::Copper, Kind::Silver, Kind::Tin, Kind::Iron];

    pub fn name(self) -> &'static str {
        ["salt", "copper", "silver", "cloth", "wool and flax", "goats and sheep", "cattle", "coin", "tin", "iron"][self as usize]
    }

    /// The place in a purse of what is weighed, and what it is in the ground.
    fn ore(self) -> Option<(usize, Deposit)> {
        let ore = match self {
            Kind::Salt => Deposit::Salt,
            Kind::Copper => Deposit::Copper,
            Kind::Silver => Deposit::Silver,
            Kind::Tin => Deposit::Tin,
            Kind::Iron => Deposit::Iron,
            _ => return None,
        };
        Some((ore as usize, ore))
    }

    pub(crate) fn of(ore: Deposit) -> Kind {
        [Kind::Copper, Kind::Tin, Kind::Iron, Kind::Silver, Kind::Salt][ore as usize]
    }

    fn animal(self) -> Option<usize> {
        match self {
            Kind::Goats => Some(0),
            Kind::Cattle => Some(herds::CATTLE),
            _ => None,
        }
    }

    /// Whether it only comes in whole pieces.
    fn whole(self) -> bool {
        matches!(self, Kind::Cloth | Kind::Goats | Kind::Cattle)
    }

    /// Which of the things that have a price it is (see `market`).
    fn ware(self) -> Option<usize> {
        match self {
            Kind::Cloth => Some(market::cloth_of(false)),
            Kind::Wool => Some(market::WOOL),
            Kind::Coin => None,
            _ => self.ore().map(|o| market::ore(o.1)).or(self.animal().map(market::beasts)),
        }
    }

    /// What one of it usually goes for.
    fn price(self) -> f32 {
        match self {
            Kind::Cloth => cloth::price(false),
            Kind::Wool => trade::WOOL_PRICE,
            Kind::Coin => 1.0,
            _ => self.ore().map_or_else(|| nomads::price(self.animal().unwrap_or(0), 1.0), |o| mining::price(o.1)),
        }
    }

    /// What it weighs next to food of the same worth. Animals walk.
    fn weighs(self) -> f32 {
        match self {
            Kind::Cloth => cloth::LIGHT,
            Kind::Wool => 1.0,
            Kind::Goats | Kind::Cattle => 0.0,
            Kind::Coin => 1.0 / mining::SILVER_COIN,
            _ => 1.0 / self.price(),
        }
    }
}

/// What someone was paid in that isn't their tribe's, and what they expect of each thing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Purse {
    /// Measures of salt and metal, by `Deposit`.
    pub ore: Ores,
    /// How readily they think that others take each thing, from not at all to always, once they have thought about it.
    hopes: Lots,
    formed: bool,
    /// Whether what they eat was salted this month with salt of their own.
    pub(crate) salted: bool,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// What was taken in payment, in months of food's worth, by those with a use for it and by those who meant to pass it on: before
    /// their people knew coins, and after.
    pub taken: [[[f64; 2]; KINDS]; 2],
    pub payments: u32,
    /// Offers that nobody took.
    pub refused: [u32; KINDS],
    /// Offers that came to nothing as they would have had to give too much for too little.
    pub lowered: u32,
    /// Food put into each thing by those who had plenty, by the worth of what they got.
    pub saved: Lots,
    /// Salt from purses that food was kept with, metal that went to the smiths and cloth that was worn, what the damp got, and
    /// what was lost on the road or buried, by worth.
    pub used: [f64; KINDS],
    pub spoiled: f64,
    pub lost: f64,
    pub looted: f64,
    /// Metal by weight that ships took away with them.
    pub overseas: f64,
    /// What lies in purses beyond what people have a use for themselves, by worth and the months it lay there.
    pub kept: [f64; KINDS],
    /// Times a people came to pay mostly in each thing, and stopped.
    pub came: [u32; KINDS],
    pub went: u32,
}

/// Where things stand at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    /// Worth taken so far of each thing, and of all of that by those who had no use for it.
    taken: Lots,
    passing: f32,
    refused: u32,
    saved: f32,
    /// How many peoples pay in each thing.
    pays_in: [u32; KINDS],
}

/// What some people did with each thing: how readily they took it, added up, and how often they were asked to.
type News = [(f32, f32); KINDS];

/// What there is to know of a tribe for a month: ore its smiths are short of, what could be sold, whether anyone knows coins, and whether a smith
/// of theirs works copper.
#[derive(Clone, Copy, Debug, Default)]
struct Look {
    short: Ores,
    spare: Ores,
    coins: bool,
    smiths: bool,
}

/// What a people was paid in, for those who look on. Nothing in the world goes by it but how soon someone thinks of coins, and that only by metal.
#[derive(Clone, Debug, Default)]
struct Book {
    /// By year, the latest last: worth taken by those with a use for a thing and by others, and how many payments.
    years: Vec<([[f32; 2]; KINDS], f32)>,
    pays: Option<(Kind, u32)>,
    /// What it looks as if they pay in instead, and for how many years running.
    turning: (Option<Kind>, u32),
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// What was refused since anyone last thought about it, or would only have been taken for much less, by who offered it, whoever they
    /// last asked, and how readily that one would have taken it.
    refused: RefCell<BTreeMap<(SimId, Kind), (SimId, f32)>>,
    /// Who last said no to someone, for each thing they still have: to hear it from the same neighbor again is no news.
    said_no: BTreeMap<(SimId, Kind), SimId>,
    /// What everyone got for what they offered since they last thought about it, added up, and how often.
    lived: BTreeMap<SimId, News>,
    /// What was seen this month at each camp, what was seen there last month, which is what people talk about, and what chiefs took, by their tribe.
    news: BTreeMap<usize, News>,
    talk: BTreeMap<usize, News>,
    chiefs: BTreeMap<u32, News>,
    /// Share of the grown people of each camp with a use for each thing, by how much use.
    wanted: BTreeMap<usize, Lots>,
    looks: BTreeMap<u32, Look>,
    /// Who makes jewelry at each camp.
    jewelers: BTreeMap<usize, SimId>,
    books: BTreeMap<u32, Book>,
    /// Metal weighed out by each people for each grown head, in a year or so.
    weighed: BTreeMap<u32, f32>,
    /// Whether only coin will do for what is being paid just now, as it goes with coin and nothing else (see `vice`).
    only_coin: bool,
    /// What people make of each thing this month.
    views: RefCell<Views>,
    /// What was handed over when something was last paid for, and what share of what was last agreed on is to be in coin.
    handed: Lots,
    in_coin: Cell<f32>,
    /// What people who are on a road just now have with them besides food and coin.
    cart: Lots,
    /// Whether every payment is checked for things that came from nowhere or went there, and how many were.
    #[cfg(test)]
    audits: Option<u32>,
}

pub fn on(world: &World) -> bool {
    world.cfg.emergent_money && worth::on(world) && guilds::on(world)
}

// ---- What someone has ----

/// How much of a thing someone has.
pub(crate) fn holds(s: &Sim, kind: Kind) -> f32 {
    match kind {
        Kind::Cloth => s.cloth[0],
        Kind::Wool => s.wool,
        Kind::Coin => s.coin,
        _ => kind.ore().map_or_else(|| s.herd[kind.animal().unwrap_or(0)], |o| s.purse.ore[o.0]).max(0.0),
    }
}

/// So much of a thing comes to someone, or leaves them.
fn add(s: &mut Sim, kind: Kind, n: f32) {
    let has = match kind {
        Kind::Cloth => &mut s.cloth[0],
        Kind::Wool => &mut s.wool,
        Kind::Coin => &mut s.coin,
        _ => match kind.ore() {
            Some(o) => &mut s.purse.ore[o.0],
            None => &mut s.herd[kind.animal().unwrap_or(0)],
        },
    };
    *has = (*has + n).max(0.0);
}

/// So much of a thing leaves someone, if they have it. Returns how much that was.
fn part_with(s: &mut Sim, kind: Kind, n: f32) -> f32 {
    let n = n.min(holds(s, kind)).max(0.0);
    add(s, kind, -n);
    n
}

/// A share of so much of a thing. Nobody cuts up a goat for it.
fn part(kind: Kind, n: f32, share: f32) -> f32 {
    if kind.whole() { (n * share).round().min(n) } else { n * share }
}

/// How much of it they could hand over: whole pieces, and never so that part of an animal is left behind.
fn could_give(s: &Sim, kind: Kind) -> f32 {
    let has = holds(s, kind);
    match kind {
        Kind::Goats | Kind::Cattle if has.fract() > 1e-3 => (has - 1.0).max(0.0).floor(),
        k if k.whole() => (has + 1e-3).floor(),
        _ => has,
    }
}

/// What one of a thing goes for where someone lives, in months of food as they are usually worth.
pub(crate) fn going(world: &World, id: SimId, kind: Kind) -> f32 {
    match kind.ware() {
        Some(ware) => (kind.price() * market::rate(world, world.sim(id).camp, ware)).max(worth::NEVER_ZERO),
        None => worth::going(world, id).1,
    }
}

/// What a people mostly pays in, if any one thing, as those who look on would say.
pub(crate) fn paying_in(world: &World, tribe: u32) -> Option<Kind> {
    if !on(world) {
        return None;
    }
    world.money.books.get(&tribe).and_then(|b| b.pays).map(|(kind, _)| kind)
}

// ---- What it is worth to them ----

fn look(world: &World, tribe: u32) -> Look {
    world.money.looks.get(&tribe).copied().unwrap_or_default()
}

/// Who would make someone a ring: a jeweler at their camp, or else one of their people at another.
fn jeweler(world: &World, s: &Sim) -> Option<SimId> {
    let jewelers = &world.money.jewelers;
    jewelers.get(&s.camp).or_else(|| jewelers.values().find(|&&j| world.sim(j).tribe == s.tribe)).copied()
}

/// Whether anyone in a tribe knew coins as of the start of the month.
pub(crate) fn knows_coins(world: &World, tribe: u32) -> bool {
    look(world, tribe).coins
}

/// Those someone dresses who have no garment of cloth.
fn bare(world: &World, id: SimId) -> f32 {
    farm::family(world, id).iter().filter(|&&f| world.sim(f).is_born() && !tech::has(&world.sim(f).goods, Artifact::Woollens)).count() as f32
}

/// How much of a thing someone has a use for in all, and which share of what it goes for that is worth to them.
pub(crate) fn uses(world: &World, id: SimId, kind: Kind) -> (f32, f32) {
    const NONE: (f32, f32) = (0.0, 0.0);
    if let Some(uses) = kind.ore().and_then(|o| ores::uses(world, id, o.1)) {
        return uses;
    }
    let s = world.sim(id);
    let tribe = worth::home(world, id);
    match kind {
        Kind::Salt => {
            // The chief buys it for everyone.
            let short = look(world, tribe.id).short[Deposit::Salt as usize];
            if short > 0.0 && tribe.chief == Some(id) {
                return (short, 1.0);
            }
            if tribe.salted || !mining::on(world) || trade::keeper(world, id) != id {
                return NONE;
            }
            // It keeps half of what would spoil.
            let need = mining::SALT_NEED * worth::mouths(world, id);
            let saves = (1.0 - mining::SALTED_SPOILAGE) * worth::rots(world, id) / if s.purse.salted && ores::on(world) { mining::SALTED_SPOILAGE } else { 1.0 } * worth::table(world, id).further().min(1.0);
            (SALT_FOR * need, (saves / (need * going(world, id, kind))).min(1.0))
        }
        Kind::Copper | Kind::Silver => {
            let deposit = if kind == Kind::Copper { Deposit::Copper } else { Deposit::Silver };
            let short = look(world, tribe.id).short[deposit as usize];
            if short > 0.0 && (specialists::is_smith(s) || tribe.chief == Some(id)) {
                return (short, 1.0);
            }
            if kind == Kind::Silver {
                // Jewelers have a use for it, and so does whoever could have a ring made of it by one of their people.
                if world.money.jewelers.get(&s.camp) == Some(&id) {
                    return (luxury::SILVER * luxury::STOCK, 1.0);
                }
                let ring = jeweler(world, s).is_some() && luxury::would_have(world, tribe, id, Luxury::Jewelry);
                return if ring { (luxury::SILVER, 1.0) } else { NONE };
            }
            // Whoever works with tools and has none of metal brings a smith the copper for them, where the people have none to spare.
            let lacks = short > 0.0 && look(world, tribe.id).smiths && tools::wanted(world, s, Artifact::CopperTools);
            if lacks { (mining::for_a_tool(world), 1.0) } else { NONE }
        }
        Kind::Cloth if !cloth::on(world) => NONE,
        Kind::Cloth => (bare(world, id), 1.0),
        Kind::Wool => {
            if !tech::knows(s.knows, cloth::craft(world, Artifact::Woollens)) {
                return NONE;
            }
            let bare = bare(world, id);
            // The others spin as much as they still have the shelves for.
            if bare > 0.0 { (bare, 1.0) } else if cloth::on(world) { ((cloth::STOCK - s.cloth[0]).max(0.0), market::TO_SPIN) } else { NONE }
        }
        Kind::Goats | Kind::Cattle => {
            let k = kind.animal().unwrap_or(0);
            if world.cfg.husbandry && tech::knows(s.knows, Tech::Husbandry) && s.herd[k] < HERD * herds::to_start(k) {
                return (HERD * herds::to_start(k), 1.0);
            }
            // They can always eat it.
            let table = worth::house(world, id);
            let mut one = [0.0; herds::SPECIES];
            one[k] = 1.0;
            let meat = herds::meat(&one);
            ((SLAUGHTER * table.need() / meat).floor(), (table.gains(meat) / going(world, id, kind)).clamp(0.0, 1.0))
        }
        Kind::Coin | Kind::Tin | Kind::Iron => NONE,
    }
}

/// Share of a thing that is gone by the time they pass it on.
fn wastes(world: &World, id: SimId, kind: Kind) -> f32 {
    let s = world.sim(id);
    let each = match kind {
        Kind::Salt => DAMP,
        Kind::Cloth | Kind::Wool => cloth::MOTHS,
        Kind::Goats | Kind::Cattle if !tech::knows(s.knows, Tech::Husbandry) => NEGLECT,
        // Those who know how to keep animals have to find the grass and the time.
        Kind::Goats | Kind::Cattle => 0.2 * NEGLECT,
        _ => 0.0,
    };
    WAIT * each
}

/// How readily someone thinks that others take a thing.
fn hope(world: &World, id: SimId, kind: Kind) -> f32 {
    let s = world.sim(id);
    if s.purse.formed { s.purse.hopes[kind as usize] } else { world.money.wanted.get(&s.camp).map_or(0.0, |w| w[kind as usize]) }
}

/// Share of what a thing goes for that someone expects to have had for it in the end.
pub(crate) fn passes(world: &World, id: SimId, kind: Kind) -> f32 {
    let wary = WARY * (1.0 - DARING * (world.sim(id).t(Trait::Ambition) / 100.0).clamp(0.0, 1.0));
    let hope = hope(world, id, kind);
    let own = (hope - wary * hope * (1.0 - hope) - wastes(world, id, kind) - CARRY * kind.weighs()).clamp(0.0, 1.0);
    if kind != Kind::Coin {
        return own;
    }
    // Whoever takes silver by weight takes it in this shape as well.
    let metal = [Kind::Silver, Kind::Copper].map(|m| passes(world, id, m) * going(world, id, m)).into_iter().zip([mining::SILVER_COIN, mining::COPPER_COIN]).map(|(m, coins)| m / coins);
    own.max(metal.fold(0.0, f32::max) / going(world, id, Kind::Coin)).min(1.0)
}

/// What someone makes of a thing in a month, whether they have it or are offered it.
#[derive(Clone, Copy, Debug)]
struct View {
    /// How much of it they have a use for, and which share of what it goes for that is worth to them.
    room: f32,
    share: f32,
    /// What one of it goes for where they live, and the share of that they expect to have had for it in the end.
    each: f32,
    pass: f32,
    /// What that comes to for whoever has it already.
    fetches: f32,
}

/// By whose place in `at`, so that it takes no searching.
#[derive(Clone, Debug, Default)]
struct Views {
    at: Vec<u32>,
    all: Vec<(SimId, [Option<View>; KINDS])>,
}

impl Views {
    const NOBODY: u32 = u32::MAX;

    fn of(&mut self, id: SimId) -> &mut [Option<View>; KINDS] {
        let i = id as usize;
        if i >= self.at.len() {
            self.at.resize(i + 1, Self::NOBODY);
        }
        if self.at[i] == Self::NOBODY {
            self.at[i] = self.all.len() as u32;
            self.all.push((id, [None; KINDS]));
        }
        &mut self.all[self.at[i] as usize].1
    }

    fn clear(&mut self) {
        for (id, _) in self.all.drain(..) {
            self.at[id as usize] = Self::NOBODY;
        }
    }
}

/// People make up their minds about each thing once a month, as they are asked about the same few again and again.
fn view(world: &World, id: SimId, kind: Kind) -> View {
    if let Some(seen) = world.money.views.borrow_mut().of(id)[kind as usize] {
        return seen;
    }
    let ((room, share), pass) = (uses(world, id, kind), passes(world, id, kind));
    let view = View { room, share, each: going(world, id, kind), pass, fetches: (pass - doubts(world, id, id, kind)).max(0.0) };
    world.money.views.borrow_mut().of(id)[kind as usize] = Some(view);
    view
}

/// How readily someone takes a thing that counts for such a share of what it goes for, but for what they have against whoever offers it. For half
/// of that or more they take it, and that is all that others see: what it costs them to keep and to carry is their own affair.
fn readily(share: f32) -> f32 {
    (share / TAKES).min(1.0)
}

/// What someone takes off for their doubts about what another gives them.
fn doubts(world: &World, to: SimId, from: SimId, kind: Kind) -> f32 {
    let home = worth::home(world, to);
    suspect(world, home, from) * unsure(home, kind)
}

/// How sure people can be of each thing, and how much less of what someone gives them who is a stranger, or has no good name with them.
fn unsure(home: &Tribe, kind: Kind) -> f32 {
    DOUBTS[kind as usize] * if kind.ore().is_some() && home.arts.weights { TRUE_WEIGHTS } else { 1.0 }
}

fn suspect(world: &World, home: &Tribe, from: SimId) -> f32 {
    let strange = if world.sim(from).tribe == home.id { 1.0 } else { STRANGERS };
    strange * (1.0 - reputation::name(world, home.id, from)).clamp(0.0, 2.0)
}

/// Whether someone takes coin for what it goes for, or near enough.
pub(crate) fn takes_coin(world: &World, id: SimId) -> bool {
    view(world, id, Kind::Coin).pass >= TAKES
}

/// The same for a whole camp, by what most of them would say.
pub(crate) fn takes_coin_here(world: &World, members: &[SimId]) -> bool {
    let (mut grown, mut take) = (0, 0);
    for &id in members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult()) {
        (grown, take) = (grown + 1, take + takes_coin(world, id) as u32);
    }
    2 * take > grown
}

/// Whether someone would sooner have a coin than the month of food that goes into it, and thinks that anybody takes it.
pub(crate) fn would_strike(world: &World, id: SimId, for_food: bool) -> bool {
    let counts = passes(world, id, Kind::Coin);
    counts >= TRIFLE && (!for_food || worth::table(world, id).further() < worth::going(world, id).1 * counts)
}

// ---- What changes hands ----

/// Something that could be paid with: whose it is, or their tribe's which they see to, how much there is, and what one of it is worth to whoever has it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stock {
    pub who: SimId,
    pub kind: Kind,
    pub n: f32,
    cost: f32,
    tribal: bool,
    stamp: Option<Stamp>,
}

impl Stock {
    pub(crate) fn worth(&self) -> f32 {
        self.n * self.cost
    }
}

/// So much out of a stock, what it counts for to whoever gets it, in months of food as usually worth, and whether they have a use for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Give {
    pub stock: usize,
    pub kind: Kind,
    pub n: f32,
    pub counts: f32,
    /// What it goes for, what it is worth to whoever gives it, and what it weighs.
    goes_for: f32,
    pub cost: f32,
    pub weighs: f32,
    for_use: bool,
    /// How readily they take it, for all to see.
    took: f32,
}

/// What someone has to pay with: first what they have no use for.
fn stocks(world: &World, id: SimId) -> Vec<Stock> {
    let mut all = Vec::new();
    stocks_into(world, id, &mut all);
    all
}

/// The same, put after `all`.
fn stocks_into(world: &World, id: SimId, all: &mut Vec<Stock>) {
    let s = world.sim(id);
    for kind in Kind::ALL {
        let mut n = could_give(s, kind);
        if n <= 1e-3 || world.money.only_coin && kind != Kind::Coin {
            continue;
        }
        let View { room, share: worth, each, fetches, .. } = view(world, id, kind);
        let passes = fetches.max(worth::NEVER_ZERO);
        if banking::on(world) && kind == Kind::Coin {
            for (stamp, amount) in banking::bad_coin(world, Holder::Person(id)) {
                let part = n.min(amount);
                if part > 0.0 {
                    // A light coin costs less to part with, even where it still passes by tale.
                    all.push(Stock { who: id, kind, n: part, cost: 0.4 * each * passes, tribal: false, stamp: Some(stamp) });
                    n -= part;
                }
            }
        }
        let kept = if kind.whole() { room.ceil() } else { room }.min(n);
        for (n, worth) in [(n - kept, passes), (kept, passes.max(worth))] {
            if n > 1e-3 {
                all.push(Stock { who: id, kind, n, cost: each * worth, tribal: false, stamp: None });
            }
        }
    }
}

/// How many times what a thing is worth to them someone would give of it rather than part with food for the same, or go without what they are after.
fn pressed(world: &World, from: SimId, to: SimId) -> f32 {
    let s = world.sim(from);
    if s.store.max(0.0) + s.grain < worth::table(world, from).need() {
        return PRESSED;
    }
    let counts = worth::house(world, to).further().min(worth::going(world, to).0).max(worth::NEVER_ZERO);
    (worth::table(world, from).further() / counts).clamp(HAGGLES, PRESSED)
}

/// What of some stocks would be given to someone for something worth so much, by people who give up to `most` times what it costs them: first what costs
/// those who have it least for what it counts for. `had` is what they were promised already. Also what they won't have, or only for much less than
/// it goes for, and how readily.
fn plan(world: &World, all: &[Stock], to: SimId, value: f32, most: f32, had: &Lots) -> (Vec<Give>, Vec<(SimId, Kind, f32)>) {
    let mut gives: Vec<Give> = Vec::new();
    let mut refused: Vec<(SimId, Kind, f32, f32)> = Vec::new();
    if value <= 1e-4 || all.is_empty() {
        return (gives, Vec::new());
    }
    // For each stock what one of it counts for, first as far as they have a use for it.
    let mut known: [Option<(f32, f32, f32)>; KINDS] = [None; KINDS];
    let mut room = [0.0f32; KINDS];
    let mut lots: Vec<(f32, usize, bool, f32)> = Vec::new();
    let home = worth::home(world, to);
    // The things of one person lie together.
    let mut whose: Option<(SimId, f32)> = None;
    for (i, s) in all.iter().enumerate().filter(|(_, s)| s.n > 0.0) {
        let k = s.kind as usize;
        let (goes_for, use_share, pass) = *known[k].get_or_insert_with(|| {
            let v = view(world, to, s.kind);
            room[k] = (v.room - holds(world.sim(to), s.kind) - had[k]).max(0.0);
            (v.each, v.share, v.pass)
        });
        let goes_for = if let Some(stamp) = s.stamp { goes_for * banking::rate(world, to, stamp) } else { goes_for };
        if s.kind.whole() {
            room[k] = room[k].ceil();
        }
        let suspect = match whose {
            Some((who, x)) if who == s.who => x,
            _ => suspect(world, home, s.who),
        };
        whose = Some((s.who, suspect));
        let doubt = suspect * unsure(home, s.kind);
        let (used, passed) = ((use_share - doubt).max(0.0), (pass - doubt).max(0.0));
        let wants = room[k] > 1e-3;
        let best = if wants { used.max(passed) } else { passed };
        // It is one thing if they won't have it, and another if whoever has it would sooner keep it than let it go for that.
        if best < TRIFLE || s.cost > most * best * goes_for {
            let took = if best < TRIFLE { 0.0 } else { readily(if wants { use_share.max(pass) } else { pass }) };
            if took < 1.0 && !refused.iter().any(|x| x.0 == s.who && x.1 == s.kind) {
                refused.push((s.who, s.kind, took, s.cost / goes_for));
            }
            continue;
        }
        if wants && used > passed {
            lots.push((s.cost / (used * goes_for), i, true, used * goes_for));
        }
        if passed >= TRIFLE && s.cost <= most * passed * goes_for {
            lots.push((s.cost / (passed * goes_for), i, false, passed * goes_for));
        }
    }
    lots.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)));
    let mut left: Vec<f32> = all.iter().map(|s| s.n).collect();
    let mut rest = value;
    let give = |i: usize, for_use: bool, n: f32, counts: f32| {
        let s = &all[i];
        let (each, use_share, pass) = known[s.kind as usize].unwrap_or_default();
        let goes_for = n * each;
        Give { stock: i, kind: s.kind, n, counts, goes_for, cost: n * s.cost, weighs: goes_for * s.kind.weighs(), for_use, took: readily(if for_use { use_share } else { pass }) }
    };
    for &(_, i, for_use, each) in &lots {
        let s = &all[i];
        let k = s.kind as usize;
        let n = (rest / each).min(left[i]).min(if for_use { room[k] } else { f32::MAX });
        let n = if s.kind.whole() { (n + 1e-3).floor() } else { n };
        if n <= 0.0 || s.kind.ore().is_some() && n * each < PINCH.min(value) {
            continue;
        }
        let counts = (n * each).min(rest);
        (left[i], rest) = (left[i] - n, rest - counts);
        room[k] -= if for_use { n } else { 0.0 };
        gives.push(give(i, for_use, n, counts));
        if rest <= 1e-4 * value {
            break;
        }
    }
    // A whole goat for what is worth a little less, if they don't mind.
    if rest > 1e-4 * value && let Some(&(_, i, for_use, each)) = lots.iter().find(|l| all[l.1].kind.whole() && left[l.1] >= 1.0 && l.3 > rest && all[l.1].cost <= most * rest && (!l.2 || room[all[l.1].kind as usize] >= 1.0)) {
        debug_assert!(each >= rest);
        gives.push(give(i, for_use, 1.0, rest));
        rest = 0.0;
    }
    // They only came out with it if they would sooner have parted with that than with what was taken.
    let dearest = if rest > 1e-4 * value { f32::MAX } else { gives.iter().map(|g| g.cost / g.goes_for).fold(0.0, f32::max) };
    (gives, refused.into_iter().filter(|r| r.3 < dearest).map(|(who, kind, took, _)| (who, kind, took)).collect())
}

fn sum(gives: &[Give]) -> f32 {
    gives.iter().map(|g| g.counts).sum()
}

/// What someone would hand another besides food for a sum in months of food as usually worth, and what they turn up their nose at.
fn between(world: &World, from: SimId, to: SimId, value: f32) -> (Vec<Stock>, Vec<Give>) {
    let all = if from == to || value <= 1e-4 { Vec::new() } else { stocks(world, from) };
    if all.is_empty() {
        note_coin(world, &[]);
        return (all, Vec::new());
    }
    let (gives, refused) = plan(world, &all, to, value, pressed(world, from, to), &[0.0; KINDS]);
    note_refused(world, to, refused);
    note_coin(world, &gives);
    (all, gives)
}

/// Others hear of it when they next think about such things.
fn note_refused(world: &World, to: SimId, refused: Vec<(SimId, Kind, f32)>) {
    let mut noted = world.money.refused.borrow_mut();
    refused.into_iter().for_each(|(who, kind, took)| _ = noted.insert((who, kind), (to, took)));
}

/// Of what was agreed on, which share is in coin.
fn note_coin(world: &World, gives: &[Give]) {
    let coin: f32 = gives.iter().filter(|g| g.kind == Kind::Coin).map(|g| g.counts).sum();
    world.money.in_coin.set(if coin > 0.0 { coin / sum(gives) } else { 0.0 });
}

/// The part in coin of a sum that was just agreed on, in coin or whatever else was taken for it.
pub(crate) fn to_be_coin(world: &World, sum: f32) -> f32 {
    if on(world) { sum * world.money.in_coin.get() } else { sum }
}

/// The part of a sum that was just settled for which coins changed hands: all of it, where people pay with nothing else.
pub(crate) fn in_coins(world: &World, sum: f32) -> f32 {
    if on(world) || banking::on(world) { world.money.handed[Kind::Coin as usize] } else { sum }
}

/// The face amount paid when the market deals in coin alone.
pub(crate) fn handed_coin(world: &mut World, coin: f32) {
    world.money.handed[Kind::Coin as usize] = coin;
}

/// What someone could give another for something worth so much, in months of food as usually worth. It is what `settle` hands over right after.
pub(crate) fn could_pay(world: &World, from: SimId, to: SimId, value: f32) -> f32 {
    sum(&between(world, from, to, value).1)
}

/// The same, only wondered about: nothing was offered, so nothing is noted of it.
pub(crate) fn would_pay(world: &World, from: SimId, to: SimId, value: f32) -> f32 {
    if from == to || value <= 1e-4 {
        return 0.0;
    }
    let all = stocks(world, from);
    if all.is_empty() {
        return 0.0;
    }
    sum(&plan(world, &all, to, value, pressed(world, from, to), &[0.0; KINDS]).0)
}

/// Someone pays another a sum in coin or whatever else the other takes, as far as that goes. Returns how much of it that settled, in coin.
pub(crate) fn settle(world: &mut World, from: SimId, to: SimId, coins: f32) -> f32 {
    let each = worth::going(world, to).1;
    let (all, gives) = between(world, from, to, coins * each);
    #[cfg(test)]
    let before = audit::all(world);
    world.money.handed = [0.0; KINDS];
    for stock in all.iter().filter(|s| s.stamp.is_some()) {
        let stamp = stock.stamp.expect("marked stock");
        if banking::rate(world, to, stamp) <= 0.0 {
            banking::assayed(world, to, stamp, 0.0);
        }
    }
    for g in &gives {
        let stock = &all[g.stock];
        let n = sets_out(world, stock, g.n);
        let marks = pick_coins(world, stock, n);
        world.money.handed[g.kind as usize] += n;
        banking::put(world, Holder::Person(to), marks);
        arrives(world, stock, g, to, n);
    }
    #[cfg(test)]
    audit::home(world, before);
    sum(&gives) / each
}

/// What someone would give a neighbour for something, if the neighbour thought as they do of what they have. In coin.
pub(crate) fn means(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let each = |kind: Kind| {
        let n = could_give(s, kind);
        if n <= 1e-3 || world.money.only_coin && kind != Kind::Coin {
            return 0.0;
        }
        let view = view(world, id, kind);
        if view.fetches < TRIFLE { 0.0 } else { n * view.fetches * view.each }
    };
    let all: f32 = Kind::ALL.into_iter().map(each).sum();
    if all > 0.0 { all / worth::going(world, id).1 } else { 0.0 }
}

/// So much of a stock is taken out of a purse, or of what is the tribe's. Returns how much there was.
fn sets_out(world: &mut World, from: &Stock, n: f32) -> f32 {
    if !from.tribal {
        return part_with(world.holdings_mut(from.who), from.kind, n);
    }
    let (tribe, k) = (world.sim(from.who).tribe, from.kind.ore().map_or(0, |o| o.1 as usize));
    let Some(t) = tribe_mut(world, tribe) else { return 0.0 };
    let n = n.min(t.resources[k]).max(0.0);
    t.resources[k] -= n;
    n
}

/// It never went anywhere, and goes back to where it was.
fn comes_back(world: &mut World, from: &Stock, n: f32) {
    let (tribe, k) = (world.sim(from.who).tribe, from.kind.ore().map_or(0, |o| o.1 as usize));
    match tribe_mut(world, tribe).filter(|_| from.tribal) {
        Some(t) => t.resources[k] += n,
        None => add(world.holdings_mut(from.who), from.kind, n),
    }
}

/// So much of what someone gave for something has come to whoever it was for. Everyone around takes note of it.
fn arrives(world: &mut World, from: &Stock, g: &Give, to: SimId, came: f32) {
    add(world.holdings_mut(to), g.kind, came);
    if g.kind == Kind::Coin {
        if came > 0.0 && let Some(stamp) = from.stamp {
            let rate = banking::rate(world, to, stamp);
            banking::spent(world, stamp, came);
            banking::assayed(world, to, stamp, rate);
        }
        world.stats.guilds.coin_traded += came;
    }
    // That it was taken is theirs to know who paid with it, and for all to see.
    world.money.said_no.remove(&(from.who, g.kind));
    learns(world, from.who, g.kind, g.took);
    seen_at(world, world.sim(from.who).camp, g.kind, g.took);
    if world.sim(to).camp != world.sim(from.who).camp {
        seen_at(world, world.sim(to).camp, g.kind, g.took);
    }
    let tribe = world.sim(to).tribe;
    if worth::home(world, to).chief == Some(to) {
        let news = &mut world.money.chiefs.entry(tribe).or_default()[g.kind as usize];
        *news = (news.0 + g.took, news.1 + 1.0);
    }
    let after = look(world, tribe).coins as usize;
    world.stats.money.taken[after][g.kind as usize][!g.for_use as usize] += g.counts as f64;
    world.stats.money.payments += 1;
    let (year, count) = this_year(&mut world.money, tribe);
    year[g.kind as usize][!g.for_use as usize] += g.counts;
    *count += 1.0;
    if matches!(g.kind, Kind::Copper | Kind::Silver) {
        *world.money.weighed.entry(tribe).or_default() += g.counts / grown(world, tribe);
    }
}

// ---- On the road ----

/// What a camp has promised for things leaves with those who fetch them. Returns how much of each there is, coin besides.
fn pick_coins(world: &mut World, stock: &Stock, sum: f32) -> Marks {
    if banking::on(world) && stock.kind == Kind::Coin {
        banking::pick_coins(world, Holder::Person(stock.who), stock.stamp, sum)
    } else {
        Marks::default()
    }
}

pub(crate) fn pack(world: &mut World, chest: &[Stock], given: &mut [Vec<Give>]) -> (Lots, Vec<Marks>) {
    let mut marks = Vec::new();
    let mut load = [0.0; KINDS];
    for g in given.iter_mut().flatten() {
        let n = sets_out(world, &chest[g.stock], g.n);
        if banking::on(world) && g.kind == Kind::Coin {
            let coins = pick_coins(world, &chest[g.stock], n);
            world.banking.road.add(coins.clone());
            marks.push(coins);
        }
        // There is as much as there was when they came to terms, but for the last grain of salt.
        debug_assert!((n - g.n).abs() <= 1e-3 * g.n.max(1.0), "{:?}: {n} of {}", g.kind, g.n);
        g.n = n;
        load[g.kind as usize] += n;
    }
    (load, marks)
}

/// Nobody went after all.
pub(crate) fn unpack(world: &mut World, chest: &[Stock], given: &[Vec<Give>], marks: Vec<Marks>) {
    let mut marks = marks.into_iter();
    for g in given.iter().flatten() {
        if g.kind == Kind::Coin && let Some(marked) = marks.next() {
            banking::put(world, Holder::Person(chest[g.stock].who), marked);
        }
        comes_back(world, &chest[g.stock], g.n);
    }
}

/// People are on a road with so much besides food and coin. Returns what came of it, and what is left of that: whoever took some on the way has it.
pub(crate) fn with_cart<T>(world: &mut World, load: Lots, goes: impl FnOnce(&mut World) -> T) -> (T, Lots) {
    let before = std::mem::replace(&mut world.money.cart, load);
    let done = goes(world);
    (done, std::mem::replace(&mut world.money.cart, before))
}

/// What those on a road have with them besides food and coin is worth, in months of food.
pub(crate) fn cart(world: &World) -> f32 {
    if on(world) { Kind::ALL.into_iter().filter(|&k| k != Kind::Coin).map(|k| world.money.cart[k as usize] * k.price()).sum() } else { 0.0 }
}

/// Someone has a share of all that, or of what they would take if they are `choosy`. Returns what it is worth.
pub(crate) fn lift(world: &mut World, share: f32, to: SimId, choosy: bool) -> f32 {
    let mut worth = 0.0;
    if !on(world) || !world.sim(to).alive {
        return worth;
    }
    for kind in Kind::ALL.into_iter().filter(|&k| k != Kind::Coin) {
        let n = part(kind, world.money.cart[kind as usize], share);
        if n <= 0.0 || choosy && view(world, to, kind).pass.max(view(world, to, kind).share) < TRIFLE {
            continue;
        }
        world.money.cart[kind as usize] -= n;
        add(world.holdings_mut(to), kind, n);
        worth += n * kind.price();
    }
    world.stats.money.looted += worth as f64;
    worth
}

/// A share of it is gone for good.
pub(crate) fn sinks(world: &mut World, share: f32) {
    if !on(world) {
        return;
    }
    for kind in Kind::ALL {
        let n = part(kind, world.money.cart[kind as usize], share);
        world.money.cart[kind as usize] -= n;
        world.stats.money.lost += (n * kind.price()) as f64;
        if let Some(o) = kind.ore() {
            ores::lost(world, o.1, n);
        }
    }
}

/// What is left of it goes to everyone who was promised some, `coins` being the share of the coin that is. Whole pieces go to the first of them.
/// Returns what that counts for, for each of them.
pub(crate) fn unload(world: &mut World, chest: &[Stock], given: &[Vec<Give>], to: &[SimId], (sent, left): (Lots, Lots), coins: f32, marks: Vec<Marks>) -> Vec<f32> {
    let mut marks = marks.into_iter();
    let mut rest = left;
    let share = |g: &Give, rest: &mut Lots| {
        let k = g.kind as usize;
        let came = match g.kind {
            Kind::Coin => g.n * coins,
            kind if kind.whole() => g.n.min(rest[k]),
            _ => g.n * (left[k] / sent[k].max(worth::NEVER_ZERO)).min(1.0),
        };
        rest[k] -= came;
        came
    };
    let mut counts = Vec::with_capacity(given.len());
    for (gives, &to) in given.iter().zip(to) {
        let mut all = 0.0;
        for g in gives {
            let came = share(g, &mut rest);
            if g.kind == Kind::Coin && let Some(mut marked) = marks.next() {
                banking::put(world, Holder::Person(to), marked.share(coins));
            }
            arrives(world, &chest[g.stock], g, to, came);
            all += if g.n > 0.0 { g.counts * came / g.n } else { 0.0 };
        }
        counts.push(all);
    }
    counts
}

/// Someone sets out for home with what they were just paid in besides food and coin, and has what is left of it when they get there.
pub(crate) fn carried_home<T>(world: &mut World, id: SimId, goes: impl FnOnce(&mut World) -> T) -> T {
    if !on(world) {
        return goes(world);
    }
    let mut load = world.money.handed;
    load[Kind::Coin as usize] = 0.0;
    for kind in Kind::ALL {
        load[kind as usize] = part_with(world.holdings_mut(id), kind, load[kind as usize]);
    }
    let (done, left) = with_cart(world, load, goes);
    for kind in Kind::ALL {
        add(world.holdings_mut(id), kind, left[kind as usize]);
    }
    done
}

/// Strangers from beyond the sea take silver before anything else, and copper after it, by weight. Someone gives them up to so many months of
/// food's worth, and everyone who stands around on the beach sees it. Returns what they gave.
pub(crate) fn to_strangers(world: &mut World, from: SimId, sum: f32) -> f32 {
    let mut paid = 0.0;
    if !on(world) {
        return paid;
    }
    for kind in [Kind::Silver, Kind::Copper] {
        let n = part_with(world.holdings_mut(from), kind, (sum - paid).max(0.0) / kind.price());
        if n > 0.0 {
            paid += n * kind.price();
            world.stats.money.overseas += (n * kind.price()) as f64;
            if let Some(o) = kind.ore() {
                ores::used(world, o.1, n);
            }
            learns(world, from, kind, 1.0);
        }
    }
    paid
}

/// How much someone could give them.
pub(crate) fn for_strangers(world: &World, id: SimId) -> f32 {
    if on(world) { [Kind::Silver, Kind::Copper].map(|k| holds(world.sim(id), k) * k.price()).iter().sum() } else { 0.0 }
}

/// They ask for silver wherever they land, and those who are there hear it.
pub(crate) fn strangers_ask(world: &mut World, camp: usize) {
    if on(world) && mining::on(world) {
        seen_at(world, camp, Kind::Silver, 1.0);
    }
}

fn tribe_mut(world: &mut World, id: u32) -> Option<&mut Tribe> {
    if world.tribe.id == id {
        return Some(&mut world.tribe);
    }
    let t = world.tribe_index(id)?;
    Some(&mut world.tribes[t])
}

fn grown(world: &World, tribe: u32) -> f32 {
    let t = if world.tribe.id == tribe { Some(&*world.tribe) } else { world.tribe_index(tribe).map(|t| &world.tribes[t]) };
    t.map_or(1.0, |t| t.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult()).count().max(1) as f32)
}

fn this_year(money: &mut State, tribe: u32) -> &mut ([[f32; 2]; KINDS], f32) {
    let book = money.books.entry(tribe).or_default();
    if book.years.is_empty() {
        book.years.push(Default::default());
    }
    book.years.last_mut().expect("just added")
}

/// Something is paid for that only ever goes with food or coin.
pub(crate) fn in_coin_only<T>(world: &mut World, pays: impl FnOnce(&mut World) -> T) -> T {
    let before = std::mem::replace(&mut world.money.only_coin, true);
    let done = pays(world);
    world.money.only_coin = before;
    done
}

// ---- Between camps ----

/// What the people of a camp could pay others with, and what of their tribe's ore whoever sees to it would part with.
pub(crate) fn chest(world: &World, members: &[SimId], ores: Option<(SimId, &Ores)>) -> Vec<Stock> {
    let mut all: Vec<Stock> = Vec::new();
    for &id in members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month)) {
        stocks_into(world, id, &mut all);
    }
    let Some((who, ores)) = ores else { return all };
    for kind in [Kind::Salt, Kind::Copper, Kind::Silver] {
        let n = kind.ore().map_or(0.0, |o| ores[o.1 as usize]);
        if n > 0.05 {
            all.push(Stock { who, kind, n, cost: market::TO_SMELT * going(world, who, kind), tribal: true, stamp: None });
        }
    }
    all
}

/// What all of that is worth to those who have it, in coin. Nobody sees what others will say to it before they are there.
pub(crate) fn chest_worth(world: &World, all: &[Stock]) -> f32 {
    all.first().map_or(0.0, |s| all.iter().map(Stock::worth).sum::<f32>() / worth::going(world, s.who).1)
}

/// What a camp would hand someone from another for something worth so much, but none of `but`, the thing itself.
/// They would give up to `most` times what all that costs them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn from_chest(world: &World, all: &[Stock], to: SimId, value: f32, most: f32, had: &Lots, but: Option<usize>, carry: f32) -> Vec<Give> {
    let without: Vec<Stock> = all.iter().map(|s| if but.is_some() && s.kind.ware() == but { Stock { n: 0.0, ..*s } } else { *s }).collect();
    let (mut gives, refused) = plan(world, &without, to, value, most, had);
    note_refused(world, to, refused.into_iter().filter(|r| all.iter().any(|s| s.who == r.0 && s.kind == r.1 && s.n > 0.05)).collect());
    let mut left = carry;
    gives.retain(|g| {
        left -= g.weighs;
        left >= 0.0 && g.n > 0.0
    });
    gives
}

/// What is still there of a camp's chest: some of it may have gone for something else since they last looked.
pub(crate) fn still_there(world: &World, all: &[Stock]) -> Vec<Stock> {
    let mut left: BTreeMap<(SimId, Kind, bool), f32> = BTreeMap::new();
    let there = |s: &Stock| {
        if let Some(stamp) = s.stamp {
            let n = if world.sim(s.who).alive {
                banking::bad_coin(world, Holder::Person(s.who)).find(|&(mark, _)| mark == stamp).map_or(0.0, |(_, coins)| coins).min(s.n)
            } else { 0.0 };
            *left.entry((s.who, s.kind, s.tribal)).or_insert_with(|| could_give(world.sim(s.who), s.kind)) -= n;
            return Stock { n, ..*s };
        }
        let has = left.entry((s.who, s.kind, s.tribal)).or_insert_with(|| match s.kind.ore().filter(|_| s.tribal) {
            Some(ore) => worth::home(world, s.who).resources[ore.1 as usize],
            None if world.sim(s.who).alive => could_give(world.sim(s.who), s.kind),
            None => 0.0,
        });
        let n = s.n.min(*has).max(0.0);
        *has -= n;
        Stock { n, ..*s }
    };
    all.iter().map(there).collect()
}

/// What a buyer can tender from their own purse for one of the fine wares.
pub(crate) fn own_payment(world: &World, chest: &[Stock], who: SimId, to: SimId, value: f32) -> Vec<Give> {
    let own: Vec<_> = chest.iter().map(|s| Stock { n: if s.who == who && s.kind == Kind::Coin { s.n } else { 0.0 }, ..*s }).collect();
    let (gives, _) = plan(world, &own, to, value, pressed(world, who, to), &[0.0; KINDS]);
    if sum(&gives) >= value * 0.9999 { gives } else { Vec::new() }
}

/// The coin that someone has in a camp's chest.
pub(crate) fn coin_of(all: &mut [Stock], who: SimId) -> Option<&mut f32> {
    all.iter_mut().find(|s| s.who == who && s.kind == Kind::Coin).map(|s| &mut s.n)
}

// ---- What people make of it ----

/// Someone offered a thing, and it was taken as readily as this.
fn learns(world: &mut World, id: SimId, kind: Kind, took: f32) {
    let lived = &mut world.money.lived.entry(id).or_default()[kind as usize];
    *lived = (lived.0 + took, lived.1 + 1.0);
}

fn seen_at(world: &mut World, camp: usize, kind: Kind, took: f32) {
    if camp != NO_CAMP {
        let news = &mut world.money.news.entry(camp).or_default()[kind as usize];
        *news = (news.0 + took, news.1 + 1.0);
    }
}

/// Someone who never thought about it goes by their parents, and by who has a use for things around them.
fn form(world: &mut World, id: SimId) {
    let s = world.sim(id);
    if s.purse.formed {
        return;
    }
    let around = world.money.wanted.get(&s.camp).copied().unwrap_or_default();
    let parents: Vec<Lots> = s.mother.into_iter().chain(s.father).map(|p| &world.sim(p).purse).filter(|p| p.formed).map(|p| p.hopes).collect();
    let hopes = std::array::from_fn(|k| {
        let theirs = parents.iter().map(|p| p[k]).sum::<f32>() / parents.len().max(1) as f32;
        if parents.is_empty() { around[k] } else { BROUGHT_UP * theirs + (1.0 - BROUGHT_UP) * around[k] }
    });
    let purse = &mut world.holdings_mut(id).purse;
    (purse.hopes, purse.formed) = (hopes, true);
}

/// Everyone at a camp sees who there has a use for what.
fn look_around(world: &mut World, adults: &[SimId], yearly: bool) {
    let (mut camps, mut kept): (BTreeMap<usize, (Lots, f32)>, _) = (BTreeMap::new(), [0.0; KINDS]);
    for &id in adults.iter().filter(|&&id| world.sim(id).camp != NO_CAMP) {
        let mut idle = [0.0; KINDS];
        let of = Kind::ALL.map(|kind| {
            let (room, share) = uses(world, id, kind);
            idle[kind as usize] = (holds(world.sim(id), kind) - room).max(0.0) * kind.price();
            if room > 0.0 { share } else { 0.0 }
        });
        // They look around once a year.
        kept.iter_mut().zip(idle).for_each(|(k, n)| *k += 12.0 * n as f64);
        let at = camps.entry(world.sim(id).camp).or_default();
        (0..KINDS).for_each(|k| at.0[k] += of[k]);
        at.1 += 1.0;
    }
    for (camp, (mut wanted, n)) in camps {
        wanted.iter_mut().for_each(|w| *w /= n);
        wanted[Kind::Coin as usize] = mining::price(Deposit::Silver) / mining::SILVER_COIN * wanted[Kind::Silver as usize].max(wanted[Kind::Copper as usize]);
        world.money.wanted.insert(camp, wanted);
    }
    if yearly {
        world.stats.money.kept.iter_mut().zip(kept).for_each(|(k, n)| *k += n);
    }
}

/// What was refused since last time gets around as well.
fn hear(world: &mut World) {
    let refused = world.money.refused.take();
    for ((from, kind), (to, took)) in refused {
        world.stats.money.refused[kind as usize] += (took <= 0.0) as u32;
        world.stats.money.lowered += (took > 0.0) as u32;
        // They knew that already.
        if world.money.said_no.insert((from, kind), to) == Some(to) {
            continue;
        }
        learns(world, from, kind, took);
        seen_at(world, world.sim(to).camp, kind, took);
        if world.sim(to).camp != world.sim(from).camp {
            seen_at(world, world.sim(from).camp, kind, took);
        }
    }
}

fn think(world: &mut World, adults: &[SimId]) {
    let chiefs = world.money.chiefs.remove(&world.tribe.id).unwrap_or_default();
    let mut changed: Vec<(SimId, Lots)> = Vec::with_capacity(adults.len());
    for &id in adults {
        form(world, id);
        let s = world.sim(id);
        let (news, around) = (world.money.talk.get(&s.camp), world.money.wanted.get(&s.camp));
        let lived = world.money.lived.get(&id);
        let near: Vec<&Purse> = s.partner.into_iter().chain(s.patron).map(|p| world.sim(p)).filter(|p| p.alive && p.purse.formed).map(|p| &p.purse).collect();
        let hopes = std::array::from_fn(|k| {
            let mut hope = s.purse.hopes[k];
            let mut hears = |(sum, n): (f32, f32), by: f32| {
                if n > 0.0 {
                    hope += by * n / (n + SURE) * (sum / n - hope);
                }
            };
            hears(news.map_or((0.0, 0.0), |n| n[k]), SEEN);
            hears(lived.map_or((0.0, 0.0), |n| n[k]), LIVED);
            hears(chiefs[k], FROM_ABOVE);
            for p in &near {
                hope += NEAR * (p.hopes[k] - hope);
            }
            hope + FADES * (around.map_or(0.0, |w| w[k]) - hope)
        });
        changed.push((id, hopes));
    }
    for &id in adults {
        world.money.lived.remove(&id);
    }
    // Nothing that is kept from month to month goes by what people hope for.
    world.money.views.get_mut().clear();
    let sims = world.sims.quietly();
    changed.into_iter().for_each(|(id, hopes)| sims[id as usize].purse.hopes = hopes);
}

// ---- A month ----

/// What there is to know of every tribe, before anyone goes to market. All of them are in their places.
pub(crate) fn dawn(world: &mut World) {
    if !on(world) {
        return;
    }
    world.money.looks = (0..world.tribes.len())
        .map(|t| {
            // Where every bit of it is somebody's there is no stock to see to.
            let (spare, short) = if ores::on(world) { (NO_ORE, NO_ORE) } else { mining::dealings(world, t) };
            let tribe = &world.tribes[t];
            let smiths = !ores::on(world) && world.tribe_population(tribe).any(|s| s.alive && s.retainer_of.is_some() && specialists::is_smith(s) && tech::knows(s.knows, Tech::Copperworking));
            (tribe.id, Look { short, spare, coins: guilds::tribe_has_coinage(world, tribe), smiths })
        })
        .collect();
    hear(world);
    world.money.views.get_mut().clear();
    // What was seen anywhere in the last month is what people talk about in this one.
    world.money.talk = std::mem::take(&mut world.money.news);
}

/// Nobody remembers places where no one lives, nor what was between those who are dead.
pub(crate) fn dusk(world: &mut World) {
    if on(world) {
        let camps: std::collections::BTreeSet<usize> = world.population().map(|s| s.camp).collect();
        world.money.wanted.retain(|c, _| camps.contains(c));
        let mut lived = std::mem::take(&mut world.money.lived);
        lived.retain(|&x, _| world.sim(x).alive);
        world.money.lived = lived;
        let mut said_no = std::mem::take(&mut world.money.said_no);
        said_no.retain(|x, _| holds(world.sim(x.0), x.1) > 0.0 && world.sim(x.0).alive);
        world.money.said_no = said_no;
    }
}

/// A month in the active tribe: what lies in purses is used or goes damp, those with plenty put some of it by, and all of them think
/// about what they saw.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    let yearly = (world.month + world.tribe.id).is_multiple_of(12);
    if yearly || adults.iter().any(|&id| world.sim(id).camp != NO_CAMP && !world.money.wanted.contains_key(&world.sim(id).camp)) {
        look_around(world, &adults, yearly);
    }
    let mut jewelers = std::mem::take(&mut world.money.jewelers);
    jewelers.retain(|_, j| world.sim(*j).tribe != world.tribe.id);
    jewelers.extend(adults.iter().filter(|&&id| luxury::makes_jewelry(world, id)).map(|&id| (world.sim(id).camp, id)));
    world.money.jewelers = jewelers;
    think(world, &adults);
    use_up(world, &adults);
    rings(world, &adults);
    if ores::on(world) { ores::exchange(world, &adults) } else { to_the_stock(world, &adults) }
    save(world, &adults);
    if world.month % 12 == 11 {
        reckon(world);
    }
}

/// Salt goes on what would spoil and cloth on whoever has none, unless they can do better with it.
fn use_up(world: &mut World, adults: &[SimId]) {
    let salted = world.tribe.salted;
    for &id in adults {
        if world.sim(id).purse.salted {
            world.holdings_mut(id).purse.salted = false;
        }
        let salt = holds(world.sim(id), Kind::Salt);
        if salt > 0.0 {
            let need = mining::SALT_NEED * worth::mouths(world, id);
            let (room, share) = if salted { (0.0, 0.0) } else { uses(world, id, Kind::Salt) };
            if room > 0.0 && salt >= need && share >= passes(world, id, Kind::Salt) {
                add(world.holdings_mut(id), Kind::Salt, -need);
                world.holdings_mut(id).purse.salted = true;
                world.stats.money.used[Kind::Salt as usize] += (need * Kind::Salt.price()) as f64;
                world.stats.ores.salted += 1;
                ores::used(world, Deposit::Salt, need);
            }
            let damp = DAMP * holds(world.sim(id), Kind::Salt);
            add(world.holdings_mut(id), Kind::Salt, -damp);
            world.stats.money.spoiled += (damp * Kind::Salt.price()) as f64;
            ores::lost(world, Deposit::Salt, damp);
        }
        if world.sim(id).cloth[0] >= 1.0 {
            let lacks = |&f: &SimId| world.sim(f).is_born() && !tech::has(&world.sim(f).goods, Artifact::Woollens);
            if let Some(who) = farm::family(world, id).into_iter().find(lacks) {
                add(world.holdings_mut(id), Kind::Cloth, -1.0);
                world.holdings_mut(who).goods[Artifact::Woollens as usize] += 1;
                world.stats.money.used[Kind::Cloth as usize] += Kind::Cloth.price() as f64;
            }
        }
    }
}

/// Whoever would have a ring and has the silver for it takes that to a jeweler, and pays for the work.
fn rings(world: &mut World, adults: &[SimId]) {
    for &id in adults {
        let s = world.sim(id);
        if holds(s, Kind::Silver) < luxury::SILVER || luxury::makes_jewelry(world, id) || !luxury::would_have(world, &world.tribe, id, Luxury::Jewelry) {
            continue;
        }
        let Some(jeweler) = jeweler(world, s) else { continue };
        let fee = (luxury::price(Luxury::Jewelry) * market::rate(world, s.camp, market::fine(Luxury::Jewelry)) - luxury::SILVER * going(world, id, Kind::Silver)).max(0.0);
        let table = worth::table(world, id);
        if !world.sim(jeweler).alive || table.own() < fee + SAVES_FROM * table.need() || passes(world, id, Kind::Silver) >= 1.0 {
            continue;
        }
        // The silver for the ring is on the table before they pay for the work, so that they can't pay with that.
        part_with(world.holdings_mut(id), Kind::Silver, luxury::SILVER);
        if worth::pay(world, id, jeweler, fee).is_none() {
            add(world.holdings_mut(id), Kind::Silver, luxury::SILVER);
            continue;
        }
        luxury::ring(world, id, jeweler);
        world.stats.money.used[Kind::Silver as usize] += (luxury::SILVER * Kind::Silver.price()) as f64;
        ores::used(world, Deposit::Silver, luxury::SILVER);
    }
}

/// Whoever sees to a tribe's stock buys the salt and metal it is short of from those who have some.
fn to_the_stock(world: &mut World, adults: &[SimId]) {
    let tribe = world.tribe.id;
    let short = look(world, tribe).short;
    for kind in [Kind::Salt, Kind::Copper, Kind::Silver] {
        let Some((_, deposit)) = kind.ore() else { continue };
        let mut lacks = short[deposit as usize];
        if lacks <= 0.05 || !adults.iter().any(|&id| holds(world.sim(id), kind) > 0.05) {
            continue;
        }
        let Some(buyer) = trade::treasurer(world, &world.tribe, adults) else { return };
        for &id in adults {
            let has = holds(world.sim(id), kind);
            if has <= 0.05 || lacks <= 0.05 {
                continue;
            }
            let each = going(world, id, kind);
            let n = has.min(lacks).min(PART * worth::table(world, buyer).own().max(0.0) / each);
            // A chief's own goes to it for nothing.
            let n = if id == buyer { has.min(lacks) } else { n };
            if n <= 0.05 || id != buyer && worth::pay(world, buyer, id, n * each).is_none() {
                continue;
            }
            add(world.holdings_mut(id), kind, -n);
            world.tribe.resources[deposit as usize] += n;
            world.stats.money.used[kind as usize] += (n * kind.price()) as f64;
            lacks -= n;
        }
        if let Some(look) = world.money.looks.get_mut(&tribe) {
            look.short[deposit as usize] = lacks.max(0.0);
        }
    }
}

/// Those with more food than is worth keeping put some of it into whatever they think they will get most for.
fn save(world: &mut World, adults: &[SimId]) {
    let spare = |world: &World, id: SimId| {
        let s = world.sim(id);
        if s.store < SAVES_FROM || s.starvation > 0.0 || s.is_bound(world.month) || s.camp == NO_CAMP { 0.0 } else { PART * (s.store - RESERVE * writing::need_of_all(world, id)).max(0.0) }
    };
    let savers: Vec<SimId> = adults.iter().copied().filter(|&id| spare(world, id) > PINCH && worth::table(world, id).further() < 1.0).collect();
    if savers.is_empty() {
        return;
    }
    let mut ores = look(world, world.tribe.id).spare;
    let mut chests: BTreeMap<usize, Vec<Stock>> = BTreeMap::new();
    // The tables of those whom anyone asked for something, what food goes for there, and what a further month of it is worth to them if that is less.
    let mut tables: BTreeMap<SimId, (Table, f32, f32)> = BTreeMap::new();
    for id in savers {
        let camp = world.sim(id).camp;
        let chest = chests.entry(camp).or_insert_with(|| {
            let here: Vec<SimId> = adults.iter().copied().filter(|&m| world.sim(m).camp == camp).collect();
            let treasurer = trade::treasurer(world, &world.tribe, &here).filter(|_| !ores::on(world));
            self::chest(world, &here, treasurer.map(|t| (t, &ores))).into_iter().filter(|s| s.kind != Kind::Coin).collect()
        });
        let (budget, mine) = (spare(world, id), worth::table(world, id));
        // What is the tribe's is there once, whichever camp they buy it at.
        for s in chest.iter_mut().filter(|s| s.tribal) {
            s.n = s.n.min(s.kind.ore().map_or(0.0, |o| ores[o.1 as usize].min(world.tribe.resources[o.1 as usize])));
        }
        // They ask for whatever they hope to have most for in the end first.
        let mut kinds: Vec<(f32, f32, Kind)> = Kind::ALL.into_iter().filter(|&k| k != Kind::Coin).map(|k| (view(world, id, k), k)).map(|(v, k)| (v.pass, v.each, k)).filter(|x| x.0 >= TRIFLE).collect();
        kinds.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
        let best = kinds.into_iter().find_map(|(hope, each, kind)| {
            chest.iter().enumerate().filter(|(_, s)| s.kind == kind && s.who != id && s.n > 0.0 && s.cost <= each).find_map(|(i, s)| {
                let (theirs, grain, counts) = *tables.entry(s.who).or_insert_with(|| {
                    let (theirs, grain) = (worth::house(world, s.who), worth::going(world, s.who).0);
                    (theirs, grain, theirs.further().min(grain))
                });
                let n = (budget * counts / each).min(s.n);
                let n = if kind.whole() { (n + 1e-3).floor() } else { n };
                if n * each < PINCH {
                    return None;
                }
                let food = theirs.asks(n * each)?.max(n * each / grain);
                (food <= 2.0 * budget && mine.misses(food) < n * each * hope).then_some((i, n, food))
            })
        });
        let Some((i, n, food)) = best else { continue };
        let s = chest[i];
        chest[i].n -= n;
        tables.entry(s.who).and_modify(|x| {
            x.0 = x.0.with(food);
            x.2 = x.0.further().min(x.1);
        });
        if s.tribal {
            ores[s.kind.ore().map_or(0, |o| o.1 as usize)] -= n;
        }
        let n = sets_out(world, &s, n);
        add(world.holdings_mut(id), s.kind, n);
        world.holdings_mut(id).store -= food;
        crate::living::spent_food(world, id, food, 0.0, "was traded for savings");
        let keeper = trade::keeper(world, s.who);
        world.holdings_mut(keeper).store += food;
        world.stats.money.saved[s.kind as usize] += n * going(world, id, s.kind);
        learns(world, s.who, s.kind, 1.0);
        seen_at(world, camp, s.kind, 1.0);
    }
    if let Some(look) = world.money.looks.get_mut(&world.tribe.id) {
        look.spare = ores;
    }
}

/// Copper that someone brings a smith of their people for a tool, where there isn't enough of it: how much they have.
pub(crate) fn brings_copper(world: &World, id: SimId) -> f32 {
    if on(world) { holds(world.sim(id), Kind::Copper) } else { 0.0 }
}

/// They put so much of it with the rest.
pub(crate) fn puts_in_copper(world: &mut World, id: SimId, n: f32) {
    let n = part_with(world.holdings_mut(id), Kind::Copper, n);
    world.tribe.resources[Deposit::Copper as usize] += n;
    world.stats.money.used[Kind::Copper as usize] += (n * Kind::Copper.price()) as f64;
}

// ---- Coinage ----

/// How much sooner than without it the active tribe thinks of coins for weighing out metal again and again.
pub(crate) fn weighing(world: &World) -> f64 {
    let much = world.money.weighed.get(&world.tribe.id).copied().unwrap_or(0.0);
    1.0 + SOONER * (much / (much + WEIGHED)) as f64
}

/// A jeweler takes so much silver at most out of their own purse. Returns how much they had.
pub(crate) fn own_silver(world: &mut World, id: SimId, most: f32) -> f32 {
    let silver = if on(world) { holds(world.sim(id), Kind::Silver).min(most) } else { 0.0 };
    if silver > 0.0 {
        add(world.holdings_mut(id), Kind::Silver, -silver);
        world.stats.money.used[Kind::Silver as usize] += (silver * Kind::Silver.price()) as f64;
        ores::used(world, Deposit::Silver, silver);
    }
    silver
}

/// What strangers pay someone in silver by weight is their own.
pub(crate) fn paid_silver(world: &mut World, to: SimId, worth: f32) {
    add(world.holdings_mut(to), Kind::Silver, worth / Kind::Silver.price());
    ores::brought(world, Deposit::Silver, worth / Kind::Silver.price());
}

// ---- What is left, and what is taken ----

/// What is in someone's purse besides coin goes to those who have their coin, or into the ground with the last of a people.
pub(crate) fn inherit(world: &mut World, dead: SimId, heir: Option<SimId>) {
    let ore = std::mem::take(&mut world.holdings_mut(dead).purse.ore);
    if ore == NO_ORE {
        return;
    }
    let lives = |&x: &SimId| x != dead && world.sim(x).alive;
    let mut kin = if coin::estates(world) { coin::next_of_kin(world, dead) } else { marriage::mates(world.sim(dead)).chain(world.sim(dead).children.iter().copied()).filter(lives).collect() };
    kin.sort_unstable();
    kin.dedup();
    if kin.is_empty() {
        kin.extend(heir.filter(lives).or(world.tribe.chief.filter(lives)).or_else(|| world.tribe.members.iter().copied().find(lives)));
    }
    if kin.is_empty() {
        world.stats.money.lost += worth_of(&ore, 1.0);
        Deposit::ALL.into_iter().for_each(|d| ores::lost(world, d, ore[d as usize]));
        return;
    }
    let of = kin.len() as f32;
    // Their heir has half, if there are others.
    let heir = heir.filter(|h| kin.contains(h) && kin.len() > 1);
    for id in kin {
        let part = match heir {
            Some(h) if h == id => 0.5,
            Some(_) => 0.5 / (of - 1.0),
            None => 1.0 / of,
        };
        world.holdings_mut(id).purse.ore.iter_mut().zip(ore).for_each(|(has, n)| *has += part * n);
    }
}

/// So much of what is in someone's purse besides coin is taken from them.
pub(crate) fn take(world: &mut World, from: SimId, share: f32, to: SimId) {
    let ore = world.sim(from).purse.ore;
    if ore == NO_ORE || from == to {
        return;
    }
    world.holdings_mut(from).purse.ore = ore.map(|n| n * (1.0 - share));
    world.holdings_mut(to).purse.ore.iter_mut().zip(ore).for_each(|(has, n)| *has += share * n);
    world.stats.money.looted += worth_of(&ore, share);
}

/// What a share of some salt and metal usually goes for.
fn worth_of(ore: &Ores, share: f32) -> f64 {
    Kind::WEIGHED.into_iter().map(|k| (share * ore[k.ore().map_or(0, |o| o.0)] * k.price()) as f64).sum()
}

// ---- For those who look on ----

/// What each thing makes up of what a people was paid in lately, and how much of it was taken to be passed on. Nothing if there was too little of it.
fn shares(book: &Book) -> Option<[(f32, f32); KINDS]> {
    let of = |k: usize, u: usize| book.years.iter().map(|y| y.0[k][u]).sum::<f32>();
    let all: f32 = (0..KINDS).map(|k| of(k, 0) + of(k, 1)).sum();
    let payments: f32 = book.years.iter().map(|y| y.1).sum();
    (payments >= ENOUGH && all > 0.0).then(|| std::array::from_fn(|k| ((of(k, 0) + of(k, 1)) / all, of(k, 1) / (of(k, 0) + of(k, 1)).max(worth::NEVER_ZERO))))
}

/// At the end of a year someone looks at what the active tribe pays in.
fn reckon(world: &mut World) {
    let (tribe, month) = (world.tribe.id, world.month);
    if let Some(w) = world.money.weighed.get_mut(&tribe) {
        *w *= KEEPS_IN_MIND;
    }
    this_year(&mut world.money, tribe);
    let Some(book) = world.money.books.get_mut(&tribe) else { return };
    let before = book.pays;
    let now = shares(book).and_then(|s| {
        let least = |k: Kind| if before.is_some_and(|b| b.0 == k) { STILL } else { MOSTLY };
        let mostly = |k: &Kind| s[*k as usize].0 > least(*k) && s[*k as usize].1 > least(*k);
        Kind::ALL.into_iter().filter(mostly).max_by(|a, b| s[*a as usize].0.total_cmp(&s[*b as usize].0))
    });
    book.years.push(Default::default());
    if book.years.len() > YEARS {
        book.years.remove(0);
    }
    if now == before.map(|b| b.0) {
        book.turning = (None, 0);
        return;
    }
    let years = if book.turning.0 == now { book.turning.1 + 1 } else { 1 };
    book.turning = (now, years);
    if years < SETTLED {
        return;
    }
    book.turning = (None, 0);
    book.pays = now.map(|k| (k, month));
    let first = now.is_some_and(|k| world.stats.money.came[k as usize] == 0);
    let who = people(tribe);
    let text = match (before.map(|b| b.0), now) {
        (None, Some(Kind::Coin)) => format!("Most of what the {who} pay each other is in coin now, and few ask what it weighs"),
        (None, Some(k)) => format!("The {who} came to pay each other in {}, and most who take it only mean to pass it on", k.name()),
        (Some(old), Some(k)) => format!("The {who} no longer pay in {} but in {}", old.name(), k.name()),
        (Some(old), None) => format!("The {who} stopped paying in {}, and take whatever they have a use for", old.name()),
        (None, None) => return,
    };
    match now {
        Some(k) => world.stats.money.came[k as usize] += 1,
        None => world.stats.money.went += 1,
    }
    world.chronicle(ChronicleKind::Discovery, 1 + first as u8, tribe, text);
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.money;
    let mut pays_in = [0; KINDS];
    for (k, _) in world.tribes.iter().filter_map(|t| world.money.books.get(&t.id)?.pays) {
        pays_in[k as usize] += 1;
    }
    let of = |k: usize, u: usize| t.taken[0][k][u] + t.taken[1][k][u];
    Year {
        taken: std::array::from_fn(|k| (of(k, 0) + of(k, 1)) as f32),
        passing: (0..KINDS).map(|k| of(k, 1)).sum::<f64>() as f32,
        refused: t.refused.iter().sum(),
        saved: t.saved.iter().sum(),
        pays_in,
    }
}

pub(crate) const CSV_HEAD: &str = ",taken_salt,taken_copper,taken_silver,taken_cloth,taken_wool,taken_goats,taken_cattle,taken_coin,taken_to_pass_on,offers_refused,saved_in_goods,pay_in_salt,pay_in_copper,pay_in_silver,pay_in_cloth,pay_in_wool,pay_in_goats,pay_in_cattle,pay_in_coin";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let taken: String = self.taken[..IN_CSV].iter().map(|x| format!(",{x:.1}")).collect();
        let pays: String = self.pays_in[..IN_CSV].iter().map(|x| format!(",{x}")).collect();
        format!("{taken},{:.1},{},{:.1}{pays}", self.passing, self.refused, self.saved)
    }
}

/// The report's words on it.
pub(crate) fn print(worlds: &[World]) {
    let all: Vec<&World> = worlds.iter().filter(|w| on(w)).collect();
    if all.is_empty() {
        return;
    }
    let sum = |f: &dyn Fn(&Tally) -> f64| all.iter().map(|w| f(&w.stats.money)).sum::<f64>();
    // What makes up more than one part in a hundred, the most first.
    let parts = |of: Lots| {
        let whole: f32 = of.iter().sum();
        let mut some: Vec<(f32, Kind)> = Kind::ALL.into_iter().map(|k| (100.0 * of[k as usize] / whole.max(worth::NEVER_ZERO), k)).filter(|x| x.0 >= 1.0).collect();
        some.sort_by(|a, b| b.0.total_cmp(&a.0));
        if some.is_empty() { "nothing".to_string() } else { some.iter().map(|(p, k)| format!("{p:.0}% {}", k.name())).collect::<Vec<_>>().join(", ") }
    };
    for (after, when) in ["Before they knew coins", "Once they did"].into_iter().enumerate() {
        let of = |k: usize, u: usize| sum(&|t| t.taken[after][k][u]);
        let both: Lots = std::array::from_fn(|k| (of(k, 0) + of(k, 1)) as f32);
        let whole: f32 = both.iter().sum();
        let passing: Lots = std::array::from_fn(|k| of(k, 1) as f32);
        let lead = if after == 0 { "Paid in other things than food: " } else { "  " };
        println!("{lead}{when}, {whole:.0} months of food's worth: {}. {:.0}% of it was taken to be passed on: {}", parts(both), 100.0 * passing.iter().sum::<f32>() / whole.max(worth::NEVER_ZERO), parts(passing));
    }
    let refused: Lots = std::array::from_fn(|k| sum(&|t| t.refused[k] as f64) as f32);
    let saved: Lots = std::array::from_fn(|k| sum(&|t| t.saved[k] as f64) as f32);
    println!(
        "  {:.0} payments, and {:.0} offers refused ({}). Food was put into {:.0} months' worth of other things ({}). Used up: {:.0} of salt, {:.0} of metal and {:.0} of cloth; {:.0} went damp, {:.0} was robbed and {:.0} lost",
        sum(&|t| t.payments as f64),
        refused.iter().sum::<f32>(),
        parts(refused),
        saved.iter().sum::<f32>(),
        parts(saved),
        sum(&|t| t.used[Kind::Salt as usize]),
        sum(&|t| t.used[Kind::Copper as usize] + t.used[Kind::Silver as usize]),
        sum(&|t| t.used[Kind::Cloth as usize]),
        sum(&|t| t.spoiled),
        sum(&|t| t.looted),
        sum(&|t| t.lost)
    );
    let stays: Vec<String> = [Kind::Salt, Kind::Copper, Kind::Silver, Kind::Coin]
        .into_iter()
        .filter_map(|k| {
            let taken = sum(&|t| t.taken[0][k as usize][1] + t.taken[1][k as usize][1]);
            (taken >= ENOUGH as f64).then(|| format!("{} {:.0}", k.name(), sum(&|t| t.kept[k as usize]) / taken))
        })
        .collect();
    if !stays.is_empty() {
        println!("  Months that people had it before they passed it on: {}. {:.0} offers came to nothing as it would have gone for too little, and ships took {:.0} months' worth of metal by weight", stays.join(", "), sum(&|t| t.lowered as f64), sum(&|t| t.overseas));
    }
    let (mut lines, mut others): (Vec<String>, u32) = (Vec::new(), 0);
    for w in &all {
        for t in w.tribes.iter().filter(|t| t.outcast.is_none()) {
            let Some((book, s)) = w.money.books.get(&t.id).and_then(|b| Some((b, shares(b)?))) else { continue };
            match book.pays {
                Some((k, since)) => lines.push(format!("the {} in {} since year {} ({})", t.name, k.name(), since / 12, parts(s.map(|x| x.0)))),
                None => others += 1,
            }
        }
    }
    let now = match (lines.is_empty(), others) {
        (true, 0) => "too few of them paid each other in anything but food to tell".to_string(),
        (true, 1) => "the one people there is pays in whatever there is to hand".to_string(),
        (true, n) => format!("{n} peoples pay in whatever there is to hand"),
        (false, 0) => lines.join("; "),
        (false, n) => format!("{}; and {n} {} in whatever there is to hand", lines.join("; "), if n == 1 { "people" } else { "peoples" }),
    };
    let came: Lots = std::array::from_fn(|k| sum(&|t| t.came[k] as f64) as f32);
    let told: Vec<String> = Kind::ALL.into_iter().filter(|&k| came[k as usize] > 0.0).map(|k| format!("{:.0} in {}", came[k as usize], k.name())).collect();
    println!("  Peoples came to pay mostly in one thing {:.0} times{}, and stopped {:.0} times. Now {}", came.iter().sum::<f32>(), if told.is_empty() { String::new() } else { format!(" ({})", told.join(", ")) }, sum(&|t| t.went as f64), now);
}

/// What a people pays in, for the live view: `"pays":{"in":what or null,"since":month or null,"shares":[[what, share, share of that taken to
/// pass on]],"purses":[[who, [[what, how much, share of its price they think they'd get for it]]]]},`. The purses are those of the chief and of the
/// five others who have most to pay with, and one of a kind is a measure, a bolt, a fleece or an animal.
pub(crate) fn shown(world: &World, tribe: &Tribe) -> String {
    if !on(world) {
        return String::new();
    }
    let book = world.money.books.get(&tribe.id);
    let (what, since) = book.and_then(|b| b.pays).map_or(("null".to_string(), "null".to_string()), |(k, m)| (format!("\"{}\"", k.name()), m.to_string()));
    let mut of: Vec<(Kind, (f32, f32))> = book.and_then(shares).map_or(Vec::new(), |s| Kind::ALL.into_iter().zip(s).filter(|x| x.1.0 >= 0.01).collect());
    of.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    let of: Vec<String> = of.iter().map(|(k, (share, on))| format!("[\"{}\",{share:.2},{on:.2}]", k.name())).collect();
    let has = |s: &Sim| Kind::ALL.into_iter().map(|k| holds(s, k) * k.price()).sum::<f32>();
    let mut rich: Vec<&Sim> = world.tribe_population(tribe).filter(|s| s.alive && has(s) >= PINCH).collect();
    rich.sort_by(|a, b| (tribe.chief == Some(b.id)).cmp(&(tribe.chief == Some(a.id))).then(has(b).total_cmp(&has(a))).then(a.id.cmp(&b.id)));
    rich.truncate(SHOWN);
    let purses: Vec<String> = rich.into_iter().map(|s| format!("[{},{}]", crate::chronicle::text(&s.name), purse_shown(world, s))).collect();
    format!("\"pays\":{{\"in\":{what},\"since\":{since},\"shares\":[{}],\"purses\":[{}]}},", of.join(","), purses.join(","))
}

fn purse_shown(world: &World, s: &Sim) -> String {
    let all: Vec<String> = Kind::ALL.into_iter().filter(|&k| holds(s, k) >= 0.05).map(|k| format!("[\"{}\",{:.1},{:.2}]", k.name(), holds(s, k), hope(world, s.id, k))).collect();
    format!("[{}]", all.join(","))
}

/// Whether as much comes out of a payment as went into it.
#[cfg(test)]
pub(crate) mod audit {
    use super::*;

    /// How much there is of each thing anywhere, what was lost or fell to nobody by worth, and how many are alive.
    pub(crate) type All = ([f64; KINDS], f64, usize);

    pub(crate) fn all(world: &World) -> All {
        let mut all = [0.0; KINDS];
        if world.money.audits.is_none() {
            return (all, 0.0, 0);
        }
        for kind in Kind::ALL {
            all[kind as usize] = world.sims.iter().map(|s| holds(s, kind) as f64).sum::<f64>();
            if let Some((_, deposit)) = kind.ore() {
                all[kind as usize] += world.tribes.iter().map(|t| t.resources[deposit as usize] as f64).sum::<f64>() + world.tribe.resources[deposit as usize] as f64;
            }
        }
        (all, world.stats.money.lost, world.sims.iter().filter(|s| s.alive).count())
    }

    fn check(world: &mut World, before: All, kinds: &[Kind]) {
        let after = all(world);
        let Some(n) = &mut world.money.audits else { return };
        *n += 1;
        // Those who die on the way leave what they have as they would at home.
        if after.2 != before.2 {
            return;
        }
        let gone = (after.1 - before.1).max(0.0);
        for &k in kinds {
            let less = before.0[k as usize] - after.0[k as usize];
            assert!(less > -1e-3 && less * k.price() as f64 <= gone + 1e-3 * before.0[k as usize].max(1.0), "{k:?}: {} became {}, and {gone} was lost", before.0[k as usize], after.0[k as usize]);
        }
    }

    pub(crate) fn home(world: &mut World, before: All) {
        check(world, before, &Kind::ALL);
    }

    /// Coin goes to guilds and gangs along the way as well.
    pub(crate) fn road(world: &mut World, before: All) {
        check(world, before, &Kind::ALL[..Kind::Coin as usize]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    /// Ten strangers with a store of their own on parcel 0, where there is a market, who have thought about such things and expect
    /// nobody to take anything.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: 10, trade: true, guilds: true, mining: true, husbandry: true, real_prices: true, free_prices: true, emergent_money: true, coin_first: true, estates: true, ..Config::flat() };
        let mut w = World::new(cfg, 3);
        let people = w.tribes[0].members.clone();
        w.tribes[0].chief = None;
        w.tribes[0].resources = mining::NO_ORE;
        for &id in &people {
            let s = w.sim_mut(id);
            (s.age, s.camp, s.patron, s.partner, s.store, s.grain, s.starvation, s.coin, s.knows) = (ages::ADULT + 100, 0, None, None, 3.0, 0.0, 0.0, 0.0, 0);
            (s.mother, s.father, s.children) = (None, None, Vec::new());
            s.traits.set(Trait::Ambition, 50.0);
            (s.herd, s.wool, s.purse) = (Default::default(), 0.0, Purse { formed: true, ..Purse::default() });
        }
        // There are plain squares all around, but metal is worth something.
        (w.cfg.terrain, w.cfg.fire, w.cfg.depletion) = (true, true, true);
        w.prices.insert(0, trade::Prices::USUAL);
        w.market_of.insert(0, 0);
        (w, people)
    }

    pub(crate) fn expects(w: &mut World, id: SimId, kind: Kind, share: f32) {
        let purse = &mut w.sim_mut(id).purse;
        (purse.formed, purse.hopes[kind as usize]) = (true, share);
        w.money.views.get_mut().clear();
    }

    pub(crate) fn pays_in(w: &mut World, tribe: u32, kind: Kind) {
        w.money.books.entry(tribe).or_default().pays = Some((kind, 0));
    }

    pub(crate) fn refusals(w: &World) -> usize {
        w.money.refused.borrow().len()
    }

    fn hope_of(w: &World, id: SimId, kind: Kind) -> f32 {
        hope(w, id, kind)
    }

    fn all(w: &World, kind: Kind) -> f32 {
        w.sims.iter().map(|s| holds(s, kind)).sum()
    }

    #[test]
    fn nobody_takes_what_they_have_no_use_for_unless_they_think_that_others_will() {
        let (mut w, m) = world();
        add(w.sim_mut(m[0]), Kind::Silver, 1.0);
        assert_eq!(settle(&mut w, m[0], m[1], 3.0), 0.0, "what is it good for?");
        assert_eq!(w.money.refused.borrow().get(&(m[0], Kind::Silver)), Some(&(m[1], 0.0)));
        // Someone who has seen others take it has some, though they will never wear a ring.
        expects(&mut w, m[1], Kind::Silver, 1.0);
        assert_eq!(uses(&w, m[1], Kind::Silver).0, 0.0);
        let paid = settle(&mut w, m[0], m[1], 3.0);
        assert!((paid - 3.0).abs() < 1e-3, "{paid}");
        // At a little less than it goes for: it has to be weighed, and there may be lead in it.
        let got = holds(w.sim(m[1]), Kind::Silver);
        assert!(got * Kind::Silver.price() > 3.05 && got < 0.7, "{got}");
        assert!((all(&w, Kind::Silver) - 1.0).abs() < 1e-5);
        let t = &w.stats.money.taken[0][Kind::Silver as usize];
        assert!(t[0] == 0.0 && (t[1] - 3.0).abs() < 1e-3, "it was taken to be passed on: {t:?}");
    }

    #[test]
    fn whoever_has_a_use_for_it_takes_it_whatever_others_think() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::Husbandry]);
        w.sim_mut(m[0]).herd[0] = 6.0;
        // Three goats of 0.6 each, and nobody cuts up a fourth.
        let paid = settle(&mut w, m[0], m[1], 1.9);
        assert!((1.5..=1.9).contains(&paid), "{paid}");
        assert_eq!(w.sim(m[1]).herd[0].fract(), 0.0);
        assert_eq!(all(&w, Kind::Goats), 6.0);
        assert!(w.stats.money.taken[0][Kind::Goats as usize][0] > 0.0 && w.stats.money.taken[0][Kind::Goats as usize][1] == 0.0);
    }

    #[test]
    fn a_cow_is_no_small_change() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::Husbandry]);
        w.sim_mut(m[0]).herd[herds::CATTLE] = 2.0;
        expects(&mut w, m[0], Kind::Cattle, 1.0);
        assert_eq!(settle(&mut w, m[0], m[1], 0.3), 0.0);
        assert_eq!(w.sim(m[0]).herd[herds::CATTLE], 2.0);
        // With wool as well they pay in that.
        w.sim_mut(m[0]).wool = 3.0;
        expects(&mut w, m[1], Kind::Wool, 0.9);
        assert!((settle(&mut w, m[0], m[1], 0.3) - 0.3).abs() < 1e-3);
        assert!(w.sim(m[1]).wool > 0.5);
    }

    #[test]
    fn what_they_can_do_without_goes_first() {
        let (mut w, m) = world();
        for kind in [Kind::Copper, Kind::Silver] {
            add(w.sim_mut(m[0]), kind, 5.0);
            expects(&mut w, m[1], kind, 1.0);
        }
        // They have heard that silver is good, and nothing of copper.
        expects(&mut w, m[0], Kind::Silver, 1.0);
        settle(&mut w, m[0], m[1], 2.0);
        assert!(holds(w.sim(m[1]), Kind::Copper) > 1.0 && holds(w.sim(m[1]), Kind::Silver) == 0.0);
    }

    #[test]
    fn a_price_is_settled_in_food_and_in_what_the_seller_takes_and_neither_is_paid_twice() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).store = 60.0;
        assert_eq!(worth::pay(&mut w, m[0], m[1], 2.0), None, "they have food enough");
        add(w.sim_mut(m[0]), Kind::Silver, 1.0);
        expects(&mut w, m[1], Kind::Silver, 1.0);
        let food = |w: &World| w.sims.iter().map(|s| s.store + s.grain - s.starvation).sum::<f32>();
        let had = food(&w);
        assert_eq!(worth::pay(&mut w, m[0], m[1], 2.0), Some(2.0));
        assert!((food(&w) - had).abs() < 1e-3 && (all(&w, Kind::Silver) - 1.0).abs() < 1e-5);
        assert!((w.sim(m[0]).store - 3.0).abs() < 1e-3, "all of it in silver");
        // What they agree on is what changes hands, to the last bit.
        for value in [0.1, 0.7, 1.3, 2.9] {
            let said = could_pay(&w, m[0], m[1], value);
            assert!((settle(&mut w, m[0], m[1], said) - said).abs() < 1e-3, "{value}");
        }
    }

    #[test]
    fn people_come_to_expect_what_they_see_and_soon_what_happens_to_them() {
        let (mut w, m) = world();
        w.activate(0);
        look_around(&mut w, &m, false);
        for _ in 0..5 {
            seen_at(&mut w, 0, Kind::Salt, 1.0);
        }
        learns(&mut w, m[0], Kind::Salt, 1.0);
        w.money.talk = std::mem::take(&mut w.money.news);
        think(&mut w, &m);
        let [paid, watched] = [m[0], m[1]].map(|id| hope(&w, id, Kind::Salt));
        assert!(paid > watched && watched > 0.02 && paid < 0.3, "{paid} {watched}");
        // Someone at another camp heard nothing of it, and nobody thinks more of copper.
        assert_eq!(hope(&w, m[1], Kind::Copper), 0.0);
        w.money.talk.clear();
        for _ in 0..12 {
            think(&mut w, &m);
        }
        assert!(hope(&w, m[1], Kind::Salt) > 0.9 * watched, "it takes long to forget");
        // It goes the other way as well.
        let before = hope(&w, m[0], Kind::Salt);
        learns(&mut w, m[0], Kind::Salt, 0.0);
        think(&mut w, &m);
        assert!(hope(&w, m[0], Kind::Salt) < 0.95 * before);
    }

    #[test]
    fn the_young_start_from_their_parents_and_from_who_around_them_has_a_use_for_it() {
        let (mut w, m) = world();
        expects(&mut w, m[0], Kind::Silver, 0.8);
        w.money.wanted.insert(0, [0.1; KINDS]);
        for id in [m[1], m[2]] {
            w.sim_mut(id).purse.formed = false;
        }
        w.sim_mut(m[1]).mother = Some(m[0]);
        form(&mut w, m[1]);
        form(&mut w, m[2]);
        let [child, stranger] = [m[1], m[2]].map(|id| hope(&w, id, Kind::Silver));
        assert!((child - (0.7 * 0.8 + 0.3 * 0.1)).abs() < 1e-5 && (stranger - 0.1).abs() < 1e-6);
    }

    #[test]
    fn coins_are_refused_by_strangers_but_not_where_people_take_the_metal() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).knows |= tech::with(&[Tech::Coinage]);
        w.sim_mut(m[0]).coin = 5.0;
        assert_eq!(settle(&mut w, m[0], m[1], 2.0), 0.0, "to know how to strike them is one thing");
        assert!(!guilds::takes_coin(&w, m[1]));
        // Whoever takes silver by weight takes them for what is in them.
        expects(&mut w, m[1], Kind::Silver, 1.0);
        assert!((settle(&mut w, m[0], m[1], 2.0) - 2.0).abs() < 1e-3);
        assert!(w.sim(m[1]).coin > 2.3, "not for what is on them: {}", w.sim(m[1]).coin);
        // And whoever sees others take them for more does so too.
        expects(&mut w, m[2], Kind::Coin, 1.0);
        let before = w.sim(m[0]).coin;
        assert!((settle(&mut w, m[0], m[2], 1.0) - 1.0).abs() < 1e-3 && before - w.sim(m[0]).coin < 1.02);
        assert!((all(&w, Kind::Coin) - 5.0).abs() < 1e-4);
    }

    #[test]
    fn metal_that_is_weighed_out_makes_people_think_of_coins() {
        let (mut w, m) = world();
        w.activate(0);
        w.tribe.resources[Deposit::Silver as usize] = 50.0;
        assert_eq!(mining::coin_metal(&w), 1.0, "it isn't enough to have it");
        w.activate(0);
        add(w.sim_mut(m[0]), Kind::Silver, 1.0);
        expects(&mut w, m[1], Kind::Silver, 1.0);
        settle(&mut w, m[0], m[1], 4.0);
        w.activate(0);
        assert!(mining::coin_metal(&w) > 3.0);
    }

    #[test]
    fn those_with_plenty_put_it_into_what_keeps_and_the_tribe_can_spare() {
        let (mut w, m) = world();
        w.activate(0);
        w.tribe.chief = Some(m[1]);
        w.tribe.resources[Deposit::Silver as usize] = 10.0;
        w.money.looks.insert(w.tribe.id, Look { spare: [0.0, 0.0, 0.0, 5.0, 0.0], ..Look::default() });
        w.sim_mut(m[0]).store = 40.0;
        save(&mut w, &m);
        assert_eq!(holds(w.sim(m[0]), Kind::Silver), 0.0, "not what nobody takes");
        expects(&mut w, m[0], Kind::Silver, 1.0);
        let had: f32 = m.iter().map(|&id| w.sim(id).store).sum();
        save(&mut w, &m);
        let got = holds(w.sim(m[0]), Kind::Silver);
        assert!(got > 0.1 && (got + w.tribe.resources[Deposit::Silver as usize] - 10.0).abs() < 1e-4, "{got}");
        assert!((m.iter().map(|&id| w.sim(id).store).sum::<f32>() - had).abs() < 1e-3 && w.sim(m[1]).store > 3.0);
    }

    #[test]
    fn a_purse_goes_to_the_children_and_a_robbers_share_to_the_robber() {
        let (mut w, m) = world();
        w.activate(0);
        for &c in &m[1..3] {
            w.sim_mut(c).mother = Some(m[0]);
            w.sim_mut(m[0]).children.push(c);
        }
        w.sim_mut(m[0]).purse.ore = [4.0, 0.0, 0.0, 1.0, 2.0];
        w.sim_mut(m[0]).alive = false;
        guilds::bequeath(&mut w, m[0], Some(m[1]));
        assert_eq!((w.sim(m[1]).purse.ore, w.sim(m[2]).purse.ore), ([2.0, 0.0, 0.0, 0.5, 1.0], [2.0, 0.0, 0.0, 0.5, 1.0]));
        assert_eq!(w.sim(m[0]).purse.ore, NO_ORE);
        take(&mut w, m[1], 0.5, m[3]);
        assert_eq!((w.sim(m[1]).purse.ore, w.sim(m[3]).purse.ore), ([1.0, 0.0, 0.0, 0.25, 0.5], [1.0, 0.0, 0.0, 0.25, 0.5]));
    }

    #[test]
    fn salt_of_ones_own_keeps_ones_own_food() {
        let (mut w, m) = world();
        w.cfg.spoilage = 0.06;
        w.activate(0);
        w.sim_mut(m[0]).store = 30.0;
        w.sim_mut(m[0]).purse.ore[Deposit::Salt as usize] = 1.0;
        use_up(&mut w, &m);
        assert!(w.sim(m[0]).purse.salted && !w.sim(m[1]).purse.salted);
        assert!((crate::pits::spoils(&w, m[0]) - 0.5).abs() < 1e-6 && crate::pits::spoils(&w, m[1]) == 1.0);
        assert!(holds(w.sim(m[0]), Kind::Salt) < 1.0 - mining::SALT_NEED);
    }

    #[test]
    fn a_people_pays_in_a_thing_when_most_of_it_was_taken_to_be_passed_on() {
        let year = |used: f32, passed: f32, n: f32| {
            let mut y: ([[f32; 2]; KINDS], f32) = Default::default();
            (y.0[Kind::Silver as usize], y.0[Kind::Wool as usize][0], y.1) = ([used, passed], 1.0, n);
            y
        };
        let (mut w, _) = world();
        w.activate(0);
        let mut once = |y| {
            w.money.books.entry(w.tribe.id).or_default().years = vec![y];
            reckon(&mut w);
            w.money.books[&w.tribe.id].pays.map(|p| p.0)
        };
        let mut told = |y: ([[f32; 2]; KINDS], f32)| (0..SETTLED).map(|_| once(y)).last().unwrap();
        assert_eq!(told(year(0.0, 3.0, 5.0)), None, "too little to tell");
        assert_eq!(told(year(3.0, 1.0, 50.0)), None, "they only wanted it for themselves");
        assert_eq!(told(year(0.0, 3.0, 50.0)), Some(Kind::Silver));
        assert_eq!(told(year(0.0, 0.8, 50.0)), Some(Kind::Silver), "nor does it stop at once");
        assert_eq!(told(year(0.0, 0.2, 50.0)), None);
        assert_eq!((w.stats.money.came[Kind::Silver as usize], w.stats.money.went), (1, 1));
    }

    #[test]
    fn a_few_odd_years_do_not_change_what_a_people_pays_in() {
        let (mut w, _) = world();
        w.activate(0);
        let mut year = |kind: Kind| {
            let mut y: ([[f32; 2]; KINDS], f32) = ([[0.0; 2]; KINDS], 50.0);
            y.0[kind as usize][1] = 3.0;
            w.money.books.entry(w.tribe.id).or_default().years = vec![y];
            reckon(&mut w);
            w.money.books[&w.tribe.id].pays.map(|p| p.0)
        };
        assert!((1..SETTLED).all(|_| year(Kind::Tin).is_none()));
        assert_eq!(year(Kind::Tin), Some(Kind::Tin));
        // Coin comes and goes for years without anyone saying that they pay in it.
        assert!((0..20).all(|k| year(if k % 4 == 3 { Kind::Tin } else { Kind::Coin }) == Some(Kind::Tin)));
        assert!((1..SETTLED).all(|_| year(Kind::Coin) == Some(Kind::Tin)));
        assert_eq!(year(Kind::Coin), Some(Kind::Coin));
        assert_eq!(w.stats.money.came.iter().sum::<u32>(), 2);
    }

    #[test]
    fn without_it_or_without_free_prices_nothing_changes() {
        let print = |cfg: Config| {
            let mut w = World::new(cfg, 5);
            (0..240).for_each(|_| w.step());
            (w.fingerprint(), w.stats.money.clone(), w.sims.iter().all(|s| s.purse == Purse::default()))
        };
        let base = Config { grid: 8, starting_population: 30, ..Config::default() };
        let (_, tally, bare) = print(Config { emergent_money: false, ..base.clone() });
        assert!(tally == Tally::default() && bare);
        let [with, without] = [true, false].map(|on| print(Config { free_prices: false, emergent_money: on, ..base.clone() }));
        assert_eq!(with, without);
    }

    #[test]
    fn over_a_run_nothing_comes_out_of_nowhere() {
        // Silver only comes out of the ground and from strangers, who don't call here.
        let cfg = Config { grid: 8, starting_population: 40, farming_tribes: 2, tech_eras: false, offmap: false, levant: false, ..Config::default() };
        let mut w = World::new(cfg, 7);
        w.tribes.iter_mut().for_each(|t| t.resources[Deposit::Silver as usize] = 20.0);
        w.money.audits = Some(0);
        let silver = |w: &World| {
            let dug = w.stats.mining.mined[Deposit::Silver as usize];
            let made = w.stats.luxury.silver as f32 + (w.stats.mining.silver_coins_minted / mining::SILVER_COIN);
            all(w, Kind::Silver) + w.tribes.iter().map(|t| t.resources[Deposit::Silver as usize]).sum::<f32>() + made - dug
        };
        let had = silver(&w);
        for _ in 0..600 {
            w.step();
            assert!(silver(&w) <= had + 0.05, "{} of {had}", silver(&w));
            assert!(w.money.cart == [0.0; KINDS], "nothing is left lying on a road");
            assert!(w.sims.iter().all(|s| s.purse.ore.iter().all(|n| *n >= 0.0 && n.is_finite()) && s.coin >= -1e-3));
            assert!(w.sims.iter().all(|s| s.purse.hopes.iter().all(|h| (0.0..=1.0).contains(h))));
        }
        assert!(w.stats.money.payments > 0 && w.money.audits > Some(100), "{:?}", w.money.audits);
    }

    #[test]
    fn those_who_think_alike_can_pay_each_other() {
        for kind in [Kind::Silver, Kind::Copper, Kind::Wool, Kind::Coin] {
            for hope in [0.3, 0.6, 0.8, 1.0] {
                let (mut w, m) = world();
                // What moths eat has to be a little better than that to be worth keeping at all.
                if kind == Kind::Wool && hope < 0.5 {
                    continue;
                }
                add(w.sim_mut(m[0]), kind, 20.0);
                m.iter().for_each(|&id| expects(&mut w, id, kind, hope));
                let paid = settle(&mut w, m[0], m[1], 2.0);
                assert!((paid - 2.0).abs() < 1e-3, "{kind:?} at {hope}: {paid}");
            }
        }
    }

    #[test]
    fn a_thing_that_is_always_taken_stays_as_good_as_it_was() {
        for (kind, hope) in [(Kind::Silver, 1.0), (Kind::Coin, 1.0), (Kind::Wool, 1.0), (Kind::Goats, 1.0), (Kind::Silver, 0.8)] {
            let (mut w, m) = world();
            for &id in &m {
                add(w.sim_mut(id), kind, 10.0);
                expects(&mut w, id, kind, hope);
            }
            for month in 0..80 {
                w.activate(0);
                w.month += 1;
                think(&mut w, &m);
                w.activate(0);
                dawn(&mut w);
                for i in 0..10 {
                    settle(&mut w, m[i], m[(i + 1 + month % 8) % 10], 1.0);
                }
            }
            let mean = m.iter().map(|&id| hope_of(&w, id, kind)).sum::<f32>() / 10.0;
            assert!(mean > 0.95 * hope, "{kind:?}: {mean} of {hope}");
        }
    }

    #[test]
    fn a_goat_for_a_small_debt_is_as_good_a_goat() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd[0] = 3.0;
        for &id in &m[..2] {
            w.sim_mut(id).knows |= tech::with(&[Tech::Husbandry]);
            expects(&mut w, id, Kind::Goats, 1.0);
        }
        w.sim_mut(m[0]).store = 0.0;
        let each = going(&w, m[1], Kind::Goats);
        assert!(settle(&mut w, m[0], m[1], 0.6 * each) > 0.5 * each);
        assert_eq!((w.sim(m[1]).herd[0], w.money.lived[&m[0]][Kind::Goats as usize]), (1.0, (1.0, 1.0)));
    }

    #[test]
    fn to_keep_a_thing_is_no_word_against_whoever_would_have_had_it() {
        let (mut w, m) = world();
        add(w.sim_mut(m[0]), Kind::Silver, 1.0);
        expects(&mut w, m[0], Kind::Silver, 1.0);
        // They would have it for most of what it goes for, but that isn't enough for someone with food to pay with.
        expects(&mut w, m[1], Kind::Silver, 0.7);
        assert_eq!(settle(&mut w, m[0], m[1], 2.0), 0.0);
        assert!(w.money.refused.borrow().is_empty());
        // For a fifth of it they hardly count as someone who takes it.
        expects(&mut w, m[1], Kind::Silver, 0.25);
        settle(&mut w, m[0], m[1], 2.0);
        let took = w.money.refused.borrow()[&(m[0], Kind::Silver)].1;
        assert!(took > 0.1 && took < 0.6, "{took}");
        // To hear it from the same neighbor every month is no news, and from another it is.
        hear(&mut w);
        assert_eq!(w.money.lived.remove(&m[0]).map(|x| x[Kind::Silver as usize].1), Some(1.0));
        settle(&mut w, m[0], m[1], 2.0);
        hear(&mut w);
        assert!(!w.money.lived.contains_key(&m[0]));
        settle(&mut w, m[0], m[2], 2.0);
        hear(&mut w);
        assert!(w.money.lived.contains_key(&m[0]) && w.stats.money.lowered == 2 && w.stats.money.refused[Kind::Silver as usize] == 1);
    }

    #[test]
    fn what_is_seen_after_the_day_is_done_is_talked_about_the_month_after() {
        let (mut w, m) = world();
        w.money.wanted.insert(0, [0.0; KINDS]);
        // Markets come last in a month.
        (0..5).for_each(|_| seen_at(&mut w, 0, Kind::Salt, 1.0));
        dusk(&mut w);
        dawn(&mut w);
        w.activate(0);
        think(&mut w, &m);
        assert!(hope_of(&w, m[3], Kind::Salt) > 0.02);
    }

    #[test]
    fn a_camp_pays_out_of_a_chest_with_what_is_in_it() {
        let (mut w, m) = world();
        w.tribes[0].resources[Deposit::Salt as usize] = 1.0;
        add(w.sim_mut(m[0]), Kind::Silver, 1.0);
        w.sim_mut(m[2]).wool = 4.0;
        let t = w.tribes[0].id;
        let mut spare = mining::NO_ORE;
        spare[Deposit::Salt as usize] = 1.0;
        for kind in [Kind::Silver, Kind::Wool, Kind::Salt] {
            expects(&mut w, m[5], kind, 1.0);
        }
        let all = chest(&w, &m[..4], Some((m[1], &spare)));
        assert!(all.iter().any(|s| s.tribal && s.kind == Kind::Salt && s.who == m[1]) && all.len() == 3, "{all:?}");
        let gives = from_chest(&w, &all, m[5], 3.0, 1.0, &[0.0; KINDS], Some(market::WOOL), 100.0);
        assert!((sum(&gives) - 3.0).abs() < 1e-3 && gives.iter().all(|g| g.kind != Kind::Wool), "nobody pays for wool with wool");
        // Someone else had the salt and most of the silver in the meantime.
        w.tribes[0].resources[Deposit::Salt as usize] = 0.25;
        w.sim_mut(m[0]).purse.ore[Deposit::Silver as usize] = 0.1;
        let left = still_there(&w, &all);
        let of = |kind: Kind| left.iter().filter(|s| s.kind == kind).map(|s| s.n).sum::<f32>();
        assert!((of(Kind::Salt) - 0.25).abs() < 1e-6 && (of(Kind::Silver) - 0.1).abs() < 1e-6 && of(Kind::Wool) == 4.0);
        let mut given = vec![from_chest(&w, &left, m[5], 30.0, 1.0, &[0.0; KINDS], None, 100.0)];
        let (packed, marks) = pack(&mut w, &left, &mut given);
        assert!(w.tribes[0].id == t && w.tribes[0].resources[Deposit::Salt as usize] == 0.0 && holds(w.sim(m[0]), Kind::Silver) == 0.0);
        // Nobody went, and all of it is where it was.
        unpack(&mut w, &left, &given, marks);
        assert!((w.tribes[0].resources[Deposit::Salt as usize] - 0.25).abs() < 1e-6 && (w.sim(m[2]).wool - 4.0).abs() < 1e-5);
        // This time they do, and half of it is taken from them.
        let (again, marks) = pack(&mut w, &left, &mut given);
        assert_eq!(again, packed);
        let (worth, rest) = with_cart(&mut w, packed, |w| lift(w, 0.5, m[7], false));
        assert!(worth > 0.0 && w.money.cart == [0.0; KINDS]);
        let counts = unload(&mut w, &left, &given, &[m[5]], (packed, rest), 1.0, marks);
        assert!((counts[0] - 0.5 * sum(&given[0])).abs() < 1e-3);
        for (kind, n) in [(Kind::Salt, 0.25), (Kind::Silver, 0.1), (Kind::Wool, 4.0)] {
            let [robber, seller] = [m[7], m[5]].map(|id| holds(w.sim(id), kind));
            assert!((robber - 0.5 * n).abs() < 1e-5 && (seller - 0.5 * n).abs() < 1e-5, "{kind:?}: {robber} {seller}");
        }
    }

    #[test]
    fn whoever_takes_a_share_of_a_cart_has_it_and_nobody_cuts_up_a_cow() {
        let (mut w, m) = world();
        let load: Lots = [2.0, 4.0, 1.0, 3.0, 5.0, 7.0, 1.0, 0.0, 0.0, 0.0];
        let total = |w: &World, left: Lots| -> Vec<f32> { Kind::ALL.iter().map(|&k| all(w, k) + left[k as usize]).collect() };
        for share in [0.1, 0.5, 0.9, 1.0] {
            m.iter().for_each(|&id| Kind::ALL.iter().for_each(|&k| _ = part_with(w.sim_mut(id), k, f32::MAX)));
            let (_, left) = with_cart(&mut w, load, |w| lift(w, share, m[0], false));
            assert!(total(&w, left).iter().zip(load).all(|(a, b)| (a - b).abs() < 1e-5));
            assert!([Kind::Cloth, Kind::Goats, Kind::Cattle].iter().all(|&k| left[k as usize].fract() == 0.0 && holds(w.sim(m[0]), k).fract() == 0.0));
        }
        // A chief who takes a toll by right leaves what nobody would have from them.
        m.iter().for_each(|&id| Kind::ALL.iter().for_each(|&k| _ = part_with(w.sim_mut(id), k, f32::MAX)));
        expects(&mut w, m[1], Kind::Silver, 1.0);
        with_cart(&mut w, load, |w| lift(w, 0.5, m[1], true));
        assert!(holds(w.sim(m[1]), Kind::Silver) == 0.5 && holds(w.sim(m[1]), Kind::Copper) == 0.0);
        // What goes down with a ship is lost.
        let (_, left) = with_cart(&mut w, load, |w| sinks(w, 1.0));
        assert!(left == [0.0; KINDS] && w.stats.money.lost > 0.0);
    }

    #[test]
    fn a_ring_isnt_paid_for_with_the_silver_that_goes_into_it() {
        let mut made = 0;
        for (theirs, jewelers) in [(12.0, 60.0), (20.0, 60.0), (20.0, 3.0), (50.0, 3.0), (50.0, 60.0)] {
            let (mut w, m) = world();
            w.activate(0);
            w.tribe.chief = Some(m[0]);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
            (w.cfg.luxuries, w.cfg.spoilage) = (true, 0.05);
            (w.sim_mut(m[0]).store, w.sim_mut(m[1]).store) = (theirs, jewelers);
            w.sim_mut(m[0]).purse.ore[Deposit::Silver as usize] = luxury::SILVER;
            expects(&mut w, m[1], Kind::Silver, 1.0);
            w.money.jewelers.insert(0, m[1]);
            rings(&mut w, &m);
            // Either there is a ring and no silver left, or it is where it was.
            let ring = w.treasures.chests.get(&m[0]).is_some_and(|c| c.own[Luxury::Jewelry as usize] == 1.0);
            let left = if ring { 0.0 } else { luxury::SILVER };
            assert_eq!([w.sim(m[0]).purse.ore[Deposit::Silver as usize], w.sim(m[1]).purse.ore[Deposit::Silver as usize]], [left, 0.0]);
            assert_eq!((w.sim(m[0]).store < theirs, w.stats.luxury.silver > 0.0), (ring, ring));
            made += ring as u32;
        }
        assert!(made > 0);
    }

    #[test]
    fn strangers_take_silver_by_weight_and_those_on_the_beach_see_it() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).purse.ore = [2.0, 0.0, 0.0, 0.5, 1.0];
        let worth = 0.5 * Kind::Silver.price() + 0.5 * Kind::Copper.price();
        assert!((to_strangers(&mut w, m[0], worth) - worth).abs() < 1e-4);
        let left = w.sim(m[0]).purse.ore;
        assert!(left[Deposit::Salt as usize] == 1.0 && (left[Deposit::Copper as usize] - 1.5).abs() < 1e-5 && left[Deposit::Silver as usize] == 0.0, "silver first, and no salt: {left:?}");
        strangers_ask(&mut w, 0);
        assert!(w.money.news[&0][Kind::Silver as usize].1 > 0.0);
    }
}
