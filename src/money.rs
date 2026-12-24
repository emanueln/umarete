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
//! to carry, and their doubts about whether it is any good. For less than a quarter of what it goes for they don't want it at all. Whoever pays gives
//! first what they would miss least, and nobody pays with half a goat.
//!
//! **Coin** is one of these things. To know how to strike it doesn't make anybody take it. It needs no
//! weighing and nobody has to look for lead in it, and it is worth no less than its metal to whoever takes that.
//!
//! Which thing is a people's money, if any, is only ever for the report to say. Nobody here knows. No rolls are made. `--no-emergent-money`
//! leaves things as they were, with nothing but food until someone knows coinage, and coin for everyone from then on.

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
use crate::mining::{self, Deposit, Ores};
use crate::nomads;
use crate::reputation;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::tech::{self, Artifact, Tech};
use crate::trade;
use crate::world::{ChronicleKind, Tribe, World, people};
use crate::worth;
use crate::writing;
use std::cell::RefCell;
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
}

pub const KINDS: usize = 8;

/// How much of each of them, by weight for salt and metal and by the piece for animals and bolts.
type Lots = [f32; KINDS];

/// Months that someone thinks they will have a thing before they pass it on, and share of its worth that goes into carrying
/// something as heavy as food for as long.
const WAIT: f32 = 6.0;
const CARRY: f32 = trade::TRANSIT_LOSS;
/// Share of salt that the damp gets each month, and of the animals of someone who doesn't know how to keep them.
const DAMP: f32 = 0.005;
const NEGLECT: f32 = 0.05;
/// How much less people would give for something they can't be sure of, of a stranger, and of someone whose people has true weights.
const DOUBTS: Lots = [0.04, 0.08, 0.12, 0.04, 0.04, 0.05, 0.05, 0.0];
const STRANGERS: f32 = 1.5;
const TRUE_WEIGHTS: f32 = 0.5;
/// How much it weighs with people that they may be left sitting on a thing, and how much less with the most ambitious.
const WARY: f32 = 0.5;
const DARING: f32 = 0.5;
/// Share of what it goes for below which nobody takes a thing, and from which someone is said to take coin.
const HARDLY: f32 = 0.25;
const TAKES: f32 = 0.5;
/// How many times its worth someone who needs their food gives in other things at most.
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
/// Purses that the live view shows for each people.
const SHOWN: usize = 6;

impl Kind {
    pub const ALL: [Kind; KINDS] = [Kind::Salt, Kind::Copper, Kind::Silver, Kind::Cloth, Kind::Wool, Kind::Goats, Kind::Cattle, Kind::Coin];

    pub fn name(self) -> &'static str {
        ["salt", "copper", "silver", "cloth", "wool", "goats and sheep", "cattle", "coin"][self as usize]
    }

    /// The place in a purse of what is weighed, and what it is in the ground.
    fn ore(self) -> Option<(usize, Deposit)> {
        match self {
            Kind::Salt => Some((0, Deposit::Salt)),
            Kind::Copper => Some((1, Deposit::Copper)),
            Kind::Silver => Some((2, Deposit::Silver)),
            _ => None,
        }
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
    /// Measures of salt, copper and silver.
    pub ore: [f32; 3],
    /// Share of what each thing goes for that they think others would count it for, once they have thought about it at all.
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
    /// Food put into each thing by those who had plenty, by the worth of what they got.
    pub saved: Lots,
    /// Salt from purses that food was kept with, metal that went to the smiths and cloth that was worn, what the damp got, and
    /// what was lost on the road or buried, by worth.
    pub used: [f64; KINDS],
    pub spoiled: f64,
    pub lost: f64,
    pub looted: f64,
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

/// What some people did with each thing: how much of what it goes for it counted for, added up, and how often.
type News = [(f32, f32); KINDS];

/// What there is to know of a tribe for a month: ore its smiths are short of, what could be sold, and whether anyone knows coins.
#[derive(Clone, Copy, Debug, Default)]
struct Look {
    short: Ores,
    spare: Ores,
    coins: bool,
}

/// What a people was paid in, for those who look on. Nothing in the world goes by it but how soon someone thinks of coins, and that only by metal.
#[derive(Clone, Debug, Default)]
struct Book {
    /// By year, the latest last: worth taken by those with a use for a thing and by others, and how many payments.
    years: Vec<([[f32; 2]; KINDS], f32)>,
    pays: Option<(Kind, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// What was refused since anyone last thought about it, by who offered it, whoever they last asked, and what it would have counted for.
    refused: RefCell<BTreeMap<(SimId, Kind), (SimId, f32)>>,
    /// What everyone got for what they offered since they last thought about it, added up, and how often.
    lived: BTreeMap<(SimId, Kind), (f32, f32)>,
    /// What was seen this month at each camp, and what chiefs took, by their tribe.
    news: BTreeMap<usize, News>,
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
fn going(world: &World, id: SimId, kind: Kind) -> f32 {
    match kind.ware() {
        Some(ware) => (kind.price() * market::rate(world, world.sim(id).camp, ware)).max(worth::NEVER_ZERO),
        None => worth::going(world, id).1,
    }
}

// ---- What it is worth to them ----

fn look(world: &World, tribe: u32) -> Look {
    world.money.looks.get(&tribe).copied().unwrap_or_default()
}

/// Those someone dresses who have no garment of cloth.
fn bare(world: &World, id: SimId) -> f32 {
    farm::family(world, id).iter().filter(|&&f| world.sim(f).is_born() && !tech::has(&world.sim(f).goods, Artifact::Woollens)).count() as f32
}

/// How much of a thing someone has a use for in all, and which share of what it goes for that is worth to them.
fn uses(world: &World, id: SimId, kind: Kind) -> (f32, f32) {
    const NONE: (f32, f32) = (0.0, 0.0);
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
            let saves = (1.0 - mining::SALTED_SPOILAGE) * worth::rots(world, id) * worth::table(world, id).further().min(1.0);
            (SALT_FOR * need, (saves / (need * going(world, id, kind))).min(1.0))
        }
        Kind::Copper | Kind::Silver => {
            let deposit = if kind == Kind::Copper { Deposit::Copper } else { Deposit::Silver };
            let short = look(world, tribe.id).short[deposit as usize];
            if short > 0.0 && (specialists::is_smith(s) || tribe.chief == Some(id)) {
                return (short, 1.0);
            }
            if kind == Kind::Silver {
                // Jewelers have a use for it, and so does whoever could have a ring made of it by one at their camp.
                if world.money.jewelers.get(&s.camp) == Some(&id) {
                    return (luxury::SILVER * luxury::STOCK, 1.0);
                }
                let ring = world.money.jewelers.contains_key(&s.camp) && luxury::would_have(world, tribe, id, Luxury::Jewelry);
                return if ring { (luxury::SILVER, 1.0) } else { NONE };
            }
            // Whoever could make themselves a tool of it, if there were any.
            let lacks = short > 0.0 && tech::knows(s.knows, Tech::Copperworking) && !tech::has(&s.goods, Artifact::CopperTools);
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
        Kind::Coin => NONE,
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

/// What someone thinks that others would count a thing for.
fn hope(world: &World, id: SimId, kind: Kind) -> f32 {
    let s = world.sim(id);
    if s.purse.formed { s.purse.hopes[kind as usize] } else { world.money.wanted.get(&s.camp).map_or(0.0, |w| w[kind as usize]) }
}

/// Share of what a thing goes for that someone expects to have had for it in the end.
fn passes(world: &World, id: SimId, kind: Kind) -> f32 {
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

/// What someone takes off for their doubts about what another gives them.
fn doubts(world: &World, to: SimId, from: SimId, kind: Kind) -> f32 {
    let (home, payer) = (worth::home(world, to), world.sim(from).tribe);
    let strange = if payer == home.id { 1.0 } else { STRANGERS };
    let weighed = if kind.ore().is_some() && home.arts.weights { TRUE_WEIGHTS } else { 1.0 };
    DOUBTS[kind as usize] * strange * weighed * (1.0 - reputation::name(world, home.id, from)).clamp(0.0, 2.0)
}

/// Whether someone takes coin for what it goes for, or near enough.
pub(crate) fn takes_coin(world: &World, id: SimId) -> bool {
    passes(world, id, Kind::Coin) >= TAKES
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
    counts >= HARDLY && (!for_food || worth::table(world, id).further() < worth::going(world, id).1 * counts)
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
}

/// What someone has to pay with: first what they have no use for.
fn stocks(world: &World, id: SimId) -> Vec<Stock> {
    let s = world.sim(id);
    let mut all = Vec::new();
    for kind in Kind::ALL {
        let n = could_give(s, kind);
        if n <= 1e-3 || world.money.only_coin && kind != Kind::Coin {
            continue;
        }
        let (room, worth) = uses(world, id, kind);
        let (each, passes) = (going(world, id, kind), passes(world, id, kind).max(worth::NEVER_ZERO));
        let kept = if kind.whole() { room.ceil() } else { room }.min(n);
        for (n, worth) in [(n - kept, passes), (kept, passes.max(worth))] {
            if n > 1e-3 {
                all.push(Stock { who: id, kind, n, cost: each * worth, tribal: false });
            }
        }
    }
    all
}

/// How many times what a thing is worth to them someone would give of it rather than part with food for the same.
fn pressed(world: &World, from: SimId, to: SimId) -> f32 {
    let s = world.sim(from);
    if s.store.max(0.0) + s.grain < worth::table(world, from).need() {
        return PRESSED;
    }
    let counts = worth::house(world, to).further().min(worth::going(world, to).0).max(worth::NEVER_ZERO);
    (worth::table(world, from).further() / counts).clamp(1.0, PRESSED)
}

/// What of some stocks would be given to someone for something worth so much: first what costs those who have it least for what it
/// counts for. `had` is what they were promised already. Also what they won't have, and the share of its price it would count for.
fn plan(world: &World, all: &[Stock], to: SimId, value: f32, most: f32, had: &[f32; KINDS]) -> (Vec<Give>, Vec<(SimId, Kind, f32)>) {
    let mut gives: Vec<Give> = Vec::new();
    let mut refused: Vec<(SimId, Kind, f32, f32)> = Vec::new();
    if value <= 1e-4 || all.is_empty() {
        return (gives, Vec::new());
    }
    // For each stock what one of it counts for, first as far as they have a use for it.
    let mut known: [Option<(f32, f32, f32)>; KINDS] = [None; KINDS];
    let mut room = [0.0f32; KINDS];
    let mut lots: Vec<(f32, usize, bool, f32)> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let k = s.kind as usize;
        let (goes_for, use_share, pass) = *known[k].get_or_insert_with(|| {
            let (wants, share) = uses(world, to, s.kind);
            room[k] = (wants - holds(world.sim(to), s.kind) - had[k]).max(0.0);
            (going(world, to, s.kind), share, passes(world, to, s.kind))
        });
        if s.kind.whole() {
            room[k] = room[k].ceil();
        }
        let doubt = doubts(world, to, s.who, s.kind);
        let (used, passed) = ((use_share - doubt).max(0.0), (pass - doubt).max(0.0));
        let best = if room[k] > 1e-3 { used.max(passed) } else { passed };
        if best < HARDLY || s.cost > most * best * goes_for {
            if !refused.iter().any(|x| x.0 == s.who && x.1 == s.kind) {
                refused.push((s.who, s.kind, if best < HARDLY { 0.0 } else { best }, s.cost / goes_for));
            }
            continue;
        }
        if room[k] > 1e-3 && used > passed {
            lots.push((s.cost / (used * goes_for), i, true, used * goes_for));
        }
        if passed >= HARDLY && s.cost <= most * passed * goes_for {
            lots.push((s.cost / (passed * goes_for), i, false, passed * goes_for));
        }
    }
    lots.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)));
    let mut left: Vec<f32> = all.iter().map(|s| s.n).collect();
    let mut rest = value;
    let give = |i: usize, for_use: bool, n: f32, counts: f32| {
        let s = &all[i];
        let goes_for = n * known[s.kind as usize].map_or(0.0, |x| x.0);
        Give { stock: i, kind: s.kind, n, counts, goes_for, cost: n * s.cost, weighs: goes_for * s.kind.weighs(), for_use }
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
    (gives, refused.into_iter().filter(|r| r.3 < dearest).map(|(who, kind, share, _)| (who, kind, share)).collect())
}

fn sum(gives: &[Give]) -> f32 {
    gives.iter().map(|g| g.counts).sum()
}

/// What someone would hand another besides food for a sum in months of food as usually worth, and what they turn up their nose at.
fn between(world: &World, from: SimId, to: SimId, value: f32) -> (Vec<Stock>, Vec<Give>) {
    if from == to || value <= 1e-4 {
        return (Vec::new(), Vec::new());
    }
    let all = stocks(world, from);
    if all.is_empty() {
        return (all, Vec::new());
    }
    let (gives, refused) = plan(world, &all, to, value, pressed(world, from, to), &[0.0; KINDS]);
    note_refused(world, to, refused);
    (all, gives)
}

/// Others hear of it when they next think about such things.
pub(crate) fn note_refused(world: &World, to: SimId, refused: Vec<(SimId, Kind, f32)>) {
    let mut noted = world.money.refused.borrow_mut();
    refused.into_iter().for_each(|(who, kind, share)| _ = noted.insert((who, kind), (to, share)));
}

/// What someone could give another for something worth so much, in months of food as usually worth. It is what `settle` hands over right after.
pub(crate) fn could_pay(world: &World, from: SimId, to: SimId, value: f32) -> f32 {
    sum(&between(world, from, to, value).1)
}

/// Someone pays another a sum in coin or whatever else the other takes, as far as that goes. Returns how much of it that settled, in coin.
pub(crate) fn settle(world: &mut World, from: SimId, to: SimId, coins: f32) -> f32 {
    let each = worth::going(world, to).1;
    let (all, gives) = between(world, from, to, coins * each);
    for g in &gives {
        hand(world, &all[g.stock], g, to, 1.0, None);
    }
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
        let counts = passes(world, id, kind) - DOUBTS[kind as usize];
        if counts < HARDLY { 0.0 } else { n * counts * going(world, id, kind) }
    };
    let all: f32 = Kind::ALL.into_iter().map(each).sum();
    if all > 0.0 { all / worth::going(world, id).1 } else { 0.0 }
}

/// So much of a stock goes to someone, `kept` of it if there is a road between them, and the rest to `robber`. Everyone around takes note of it.
pub(crate) fn hand(world: &mut World, from: &Stock, g: &Give, to: SimId, kept: f32, robber: Option<u32>) -> f32 {
    let came = if g.kind.whole() { (g.n * kept + 1e-3).floor() } else { g.n * kept };
    if from.tribal {
        let (tribe, k) = (world.sim(from.who).tribe, g.kind.ore().map_or(0, |o| o.1 as usize));
        if let Some(t) = tribe_mut(world, tribe) {
            t.resources[k] = (t.resources[k] - g.n).max(0.0);
        }
    } else {
        add(world.sim_mut(from.who), g.kind, -g.n);
    }
    add(world.sim_mut(to), g.kind, came);
    let missing = g.n - came;
    if g.kind == Kind::Coin {
        // What robbers get of that is in their hands already (see `bandits`).
        world.stats.guilds.coin_traded += g.n;
    } else if missing > 0.0 {
        let head = robber.and_then(|b| world.tribe_index(b)).and_then(|b| crate::outcasts::head(world, b).or(world.tribes[b].chief)).filter(|&h| world.sim(h).alive);
        let worth = (missing / g.n * g.goes_for) as f64;
        match head {
            Some(h) => {
                add(world.sim_mut(h), g.kind, missing);
                world.stats.money.looted += worth;
            }
            None => world.stats.money.lost += worth,
        }
    }
    // What a thing counts for is theirs to find out who paid with it, and for all to see.
    let share = (g.counts / g.goes_for.max(worth::NEVER_ZERO)).min(1.0);
    learns(world, from.who, g.kind, share);
    seen_at(world, world.sim(from.who).camp, g.kind, share);
    if world.sim(to).camp != world.sim(from.who).camp {
        seen_at(world, world.sim(to).camp, g.kind, share);
    }
    let tribe = world.sim(to).tribe;
    if worth::home(world, to).chief == Some(to) {
        let news = &mut world.money.chiefs.entry(tribe).or_default()[g.kind as usize];
        *news = (news.0 + share, news.1 + 1.0);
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
    g.counts * if g.n > 0.0 { came / g.n } else { 0.0 }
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
    let mut all: Vec<Stock> = members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month)).flat_map(|&id| stocks(world, id)).collect();
    let Some((who, ores)) = ores else { return all };
    for kind in [Kind::Salt, Kind::Copper, Kind::Silver] {
        let n = kind.ore().map_or(0.0, |o| ores[o.1 as usize]);
        if n > 0.05 {
            all.push(Stock { who, kind, n, cost: market::TO_SMELT * going(world, who, kind), tribal: true });
        }
    }
    all
}

/// What all of that is worth to those who have it, in coin. Nobody sees what others will say to it before they are there.
pub(crate) fn chest_worth(world: &World, all: &[Stock]) -> f32 {
    all.first().map_or(0.0, |s| all.iter().map(Stock::worth).sum::<f32>() / worth::going(world, s.who).1)
}

/// What a camp would hand someone from another for something worth so much, but none of `but`, the thing itself.
pub(crate) fn from_chest(world: &World, all: &[Stock], to: SimId, value: f32, had: &[f32; KINDS], but: Option<usize>, carry: f32) -> Vec<Give> {
    let without: Vec<Stock> = all.iter().map(|s| if but.is_some() && s.kind.ware() == but { Stock { n: 0.0, ..*s } } else { *s }).collect();
    let (mut gives, refused) = plan(world, &without, to, value, 1.0, had);
    note_refused(world, to, refused.into_iter().filter(|r| all.iter().any(|s| s.who == r.0 && s.kind == r.1 && s.n > 0.05)).collect());
    let mut left = carry;
    gives.retain(|g| {
        left -= g.weighs;
        left >= 0.0 && g.n > 0.0
    });
    gives
}

/// The coin that someone has in a camp's chest.
pub(crate) fn coin_of(all: &mut [Stock], who: SimId) -> Option<&mut f32> {
    all.iter_mut().find(|s| s.who == who && s.kind == Kind::Coin).map(|s| &mut s.n)
}

// ---- What people make of it ----

fn learns(world: &mut World, id: SimId, kind: Kind, share: f32) {
    let lived = world.money.lived.entry((id, kind)).or_default();
    *lived = (lived.0 + share, lived.1 + 1.0);
}

fn seen_at(world: &mut World, camp: usize, kind: Kind, share: f32) {
    if camp != NO_CAMP {
        let news = &mut world.money.news.entry(camp).or_default()[kind as usize];
        *news = (news.0 + share, news.1 + 1.0);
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
    let purse = &mut world.sim_mut(id).purse;
    (purse.hopes, purse.formed) = (hopes, true);
}

/// Everyone at a camp sees who there has a use for what.
fn look_around(world: &mut World, adults: &[SimId]) {
    let mut camps: BTreeMap<usize, (Lots, f32)> = BTreeMap::new();
    for &id in adults.iter().filter(|&&id| world.sim(id).camp != NO_CAMP) {
        let of = Kind::ALL.map(|kind| {
            let (room, share) = uses(world, id, kind);
            if room > 0.0 { share } else { 0.0 }
        });
        let at = camps.entry(world.sim(id).camp).or_default();
        (0..KINDS).for_each(|k| at.0[k] += of[k]);
        at.1 += 1.0;
    }
    for (camp, (mut wanted, n)) in camps {
        wanted.iter_mut().for_each(|w| *w /= n);
        wanted[Kind::Coin as usize] = mining::price(Deposit::Silver) / mining::SILVER_COIN * wanted[Kind::Silver as usize].max(wanted[Kind::Copper as usize]);
        world.money.wanted.insert(camp, wanted);
    }
}

/// What was refused since last time gets around as well.
fn hear(world: &mut World) {
    let refused = world.money.refused.take();
    for ((from, kind), (to, share)) in refused {
        world.stats.money.refused[kind as usize] += 1;
        learns(world, from, kind, share);
        seen_at(world, world.sim(to).camp, kind, share);
        if world.sim(to).camp != world.sim(from).camp {
            seen_at(world, world.sim(from).camp, kind, share);
        }
    }
}

fn think(world: &mut World, adults: &[SimId]) {
    let chiefs = world.money.chiefs.remove(&world.tribe.id).unwrap_or_default();
    let mut changed: Vec<(SimId, Lots)> = Vec::with_capacity(adults.len());
    for &id in adults {
        form(world, id);
        let s = world.sim(id);
        let (news, around) = (world.money.news.get(&s.camp), world.money.wanted.get(&s.camp));
        let near: Vec<&Purse> = s.partner.into_iter().chain(s.patron).map(|p| world.sim(p)).filter(|p| p.alive && p.purse.formed).map(|p| &p.purse).collect();
        let hopes = std::array::from_fn(|k| {
            let mut hope = s.purse.hopes[k];
            let mut hears = |(sum, n): (f32, f32), by: f32| {
                if n > 0.0 {
                    hope += by * n / (n + SURE) * (sum / n - hope);
                }
            };
            hears(news.map_or((0.0, 0.0), |n| n[k]), SEEN);
            hears(world.money.lived.get(&(id, Kind::ALL[k])).copied().unwrap_or_default(), LIVED);
            hears(chiefs[k], FROM_ABOVE);
            for p in &near {
                hope += NEAR * (p.hopes[k] - hope);
            }
            hope + FADES * (around.map_or(0.0, |w| w[k]) - hope)
        });
        changed.push((id, hopes));
    }
    for &id in adults {
        Kind::ALL.into_iter().for_each(|kind| _ = world.money.lived.remove(&(id, kind)));
    }
    // Nothing that is kept from month to month goes by what people hope for.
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
            let (spare, short) = mining::dealings(world, t);
            (world.tribes[t].id, Look { short, spare, coins: guilds::tribe_has_coinage(world, &world.tribes[t]) })
        })
        .collect();
    hear(world);
}

/// What was seen this month is old news in the next.
pub(crate) fn dusk(world: &mut World) {
    if on(world) {
        world.money.news.clear();
        let camps: std::collections::BTreeSet<usize> = world.population().map(|s| s.camp).collect();
        world.money.wanted.retain(|c, _| camps.contains(c));
        let mut lived = std::mem::take(&mut world.money.lived);
        lived.retain(|x, _| world.sim(x.0).alive);
        world.money.lived = lived;
    }
}

/// A month in the active tribe: what lies in purses is used or goes damp, those with plenty put some of it by, and all of them think
/// about what they saw.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    if (world.month + world.tribe.id).is_multiple_of(12) || adults.iter().any(|&id| world.sim(id).camp != NO_CAMP && !world.money.wanted.contains_key(&world.sim(id).camp)) {
        look_around(world, &adults);
    }
    let mut jewelers = std::mem::take(&mut world.money.jewelers);
    jewelers.retain(|_, j| world.sim(*j).tribe != world.tribe.id);
    jewelers.extend(adults.iter().filter(|&&id| luxury::makes_jewelry(world, id)).map(|&id| (world.sim(id).camp, id)));
    world.money.jewelers = jewelers;
    think(world, &adults);
    use_up(world, &adults);
    rings(world, &adults);
    to_the_stock(world, &adults);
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
            world.sim_mut(id).purse.salted = false;
        }
        let salt = holds(world.sim(id), Kind::Salt);
        if salt > 0.0 {
            let need = mining::SALT_NEED * worth::mouths(world, id);
            let (room, share) = if salted { (0.0, 0.0) } else { uses(world, id, Kind::Salt) };
            if room > 0.0 && salt >= need && share >= passes(world, id, Kind::Salt) {
                add(world.sim_mut(id), Kind::Salt, -need);
                world.sim_mut(id).purse.salted = true;
                world.stats.money.used[Kind::Salt as usize] += (need * Kind::Salt.price()) as f64;
            }
            let damp = DAMP * holds(world.sim(id), Kind::Salt);
            add(world.sim_mut(id), Kind::Salt, -damp);
            world.stats.money.spoiled += (damp * Kind::Salt.price()) as f64;
        }
        if world.sim(id).cloth[0] >= 1.0 {
            let lacks = |&f: &SimId| world.sim(f).is_born() && !tech::has(&world.sim(f).goods, Artifact::Woollens);
            if let Some(who) = farm::family(world, id).into_iter().find(lacks) {
                add(world.sim_mut(id), Kind::Cloth, -1.0);
                world.sim_mut(who).goods[Artifact::Woollens as usize] += 1;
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
        let Some(&jeweler) = world.money.jewelers.get(&s.camp) else { continue };
        let fee = (luxury::price(Luxury::Jewelry) * market::rate(world, s.camp, market::fine(Luxury::Jewelry)) - luxury::SILVER * going(world, id, Kind::Silver)).max(0.0);
        let table = worth::table(world, id);
        if !world.sim(jeweler).alive || table.own() < fee + SAVES_FROM * table.need() || passes(world, id, Kind::Silver) >= 1.0 || worth::pay(world, id, jeweler, fee).is_none() || holds(world.sim(id), Kind::Silver) < luxury::SILVER {
            continue;
        }
        add(world.sim_mut(id), Kind::Silver, -luxury::SILVER);
        luxury::ring(world, id, jeweler);
        world.stats.money.used[Kind::Silver as usize] += (luxury::SILVER * Kind::Silver.price()) as f64;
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
            add(world.sim_mut(id), kind, -n);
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
    let ores = look(world, world.tribe.id).spare;
    let mut chests: BTreeMap<usize, Vec<Stock>> = BTreeMap::new();
    for id in savers {
        let camp = world.sim(id).camp;
        let chest = chests.entry(camp).or_insert_with(|| {
            let here: Vec<SimId> = adults.iter().copied().filter(|&m| world.sim(m).camp == camp).collect();
            let treasurer = trade::treasurer(world, &world.tribe, &here);
            let mut all = self::chest(world, &here, treasurer.map(|t| (t, &ores)));
            all.retain(|s| s.kind != Kind::Coin);
            all
        });
        let (budget, mine) = (spare(world, id), worth::table(world, id));
        // The most of what they hope to have in the end for each month of food as they feel it.
        let mut best: Option<(usize, f32, f32, f32)> = None;
        let mut hopes: [Option<f32>; KINDS] = [None; KINDS];
        for (i, s) in chest.iter().enumerate().filter(|(_, s)| s.who != id && s.n > 0.0) {
            let hope = *hopes[s.kind as usize].get_or_insert_with(|| passes(world, id, s.kind));
            let each = going(world, id, s.kind);
            if hope < HARDLY || s.cost > each || best.is_some_and(|b| hope <= b.3) {
                continue;
            }
            let (grain, theirs) = (worth::going(world, s.who).0, worth::house(world, s.who));
            let n = (budget * theirs.further().min(grain) / each).min(s.n);
            let n = if s.kind.whole() { (n + 1e-3).floor() } else { n };
            let Some(food) = theirs.asks(n * each).map(|f| f.max(n * each / grain)).filter(|&f| f <= 2.0 * budget && n * each >= PINCH) else { continue };
            if mine.misses(food) < n * each * hope {
                best = Some((i, n, food, hope));
            }
        }
        let Some((i, n, food, _)) = best else { continue };
        let s = chest[i];
        chest[i].n -= n;
        if s.tribal {
            let k = s.kind.ore().map_or(0, |o| o.1 as usize);
            let n = n.min(world.tribe.resources[k]);
            world.tribe.resources[k] -= n;
            add(world.sim_mut(id), s.kind, n);
        } else {
            let n = n.min(could_give(world.sim(s.who), s.kind));
            add(world.sim_mut(s.who), s.kind, -n);
            add(world.sim_mut(id), s.kind, n);
        }
        world.sim_mut(id).store -= food;
        let keeper = trade::keeper(world, s.who);
        world.sim_mut(keeper).store += food;
        world.stats.money.saved[s.kind as usize] += n * going(world, id, s.kind);
        learns(world, s.who, s.kind, 1.0);
        seen_at(world, camp, s.kind, 1.0);
    }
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
        add(world.sim_mut(id), Kind::Silver, -silver);
        world.stats.money.used[Kind::Silver as usize] += (silver * Kind::Silver.price()) as f64;
    }
    silver
}

/// What strangers pay someone in silver by weight is their own.
pub(crate) fn paid_silver(world: &mut World, to: SimId, worth: f32) {
    add(world.sim_mut(to), Kind::Silver, worth / Kind::Silver.price());
}

// ---- What is left, and what is taken ----

/// What is in someone's purse besides coin goes to those who have their coin, or into the ground with the last of a people.
pub(crate) fn inherit(world: &mut World, dead: SimId, heir: Option<SimId>) {
    let ore = std::mem::take(&mut world.sim_mut(dead).purse.ore);
    if ore == [0.0; 3] {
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
        world.stats.money.lost += Kind::ALL[..3].iter().zip(ore).map(|(k, n)| (n * k.price()) as f64).sum::<f64>();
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
        world.sim_mut(id).purse.ore.iter_mut().zip(ore).for_each(|(has, n)| *has += part * n);
    }
}

/// So much of what is in someone's purse besides coin is taken from them.
pub(crate) fn take(world: &mut World, from: SimId, share: f32, to: SimId) {
    let ore = world.sim(from).purse.ore;
    if ore == [0.0; 3] || from == to {
        return;
    }
    world.sim_mut(from).purse.ore = ore.map(|n| n * (1.0 - share));
    world.sim_mut(to).purse.ore.iter_mut().zip(ore).for_each(|(has, n)| *has += share * n);
    world.stats.money.looted += Kind::ALL[..3].iter().zip(ore).map(|(k, n)| (share * n * k.price()) as f64).sum::<f64>();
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
        return;
    }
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
        let taken: String = self.taken.iter().map(|x| format!(",{x:.1}")).collect();
        let pays: String = self.pays_in.iter().map(|x| format!(",{x}")).collect();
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

#[cfg(test)]
mod tests {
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

    fn expects(w: &mut World, id: SimId, kind: Kind, share: f32) {
        w.sim_mut(id).purse.hopes[kind as usize] = share;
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
        // They have heard that silver is good and copper isn't.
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
        look_around(&mut w, &m);
        for _ in 0..5 {
            seen_at(&mut w, 0, Kind::Salt, 1.0);
        }
        learns(&mut w, m[0], Kind::Salt, 1.0);
        think(&mut w, &m);
        let [paid, watched] = [m[0], m[1]].map(|id| hope(&w, id, Kind::Salt));
        assert!(paid > watched && watched > 0.02 && paid < 0.3, "{paid} {watched}");
        // Someone at another camp heard nothing of it, and nobody thinks more of copper.
        assert_eq!(hope(&w, m[1], Kind::Copper), 0.0);
        w.money.news.clear();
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
        w.sim_mut(m[0]).purse.ore = [2.0, 4.0, 1.0];
        w.sim_mut(m[0]).alive = false;
        guilds::bequeath(&mut w, m[0], Some(m[1]));
        assert_eq!((w.sim(m[1]).purse.ore, w.sim(m[2]).purse.ore), ([1.0, 2.0, 0.5], [1.0, 2.0, 0.5]));
        assert_eq!(w.sim(m[0]).purse.ore, [0.0; 3]);
        take(&mut w, m[1], 0.5, m[3]);
        assert_eq!((w.sim(m[1]).purse.ore, w.sim(m[3]).purse.ore), ([0.5, 1.0, 0.25], [0.5, 1.0, 0.25]));
    }

    #[test]
    fn salt_of_ones_own_keeps_ones_own_food() {
        let (mut w, m) = world();
        w.cfg.spoilage = 0.06;
        w.activate(0);
        w.sim_mut(m[0]).store = 30.0;
        w.sim_mut(m[0]).purse.ore[0] = 1.0;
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
        let mut told = |y| {
            w.money.books.entry(w.tribe.id).or_default().years = vec![y];
            reckon(&mut w);
            w.money.books[&w.tribe.id].pays.map(|p| p.0)
        };
        assert_eq!(told(year(0.0, 3.0, 5.0)), None, "too little to tell");
        assert_eq!(told(year(3.0, 1.0, 50.0)), None, "they only wanted it for themselves");
        assert_eq!(told(year(0.0, 3.0, 50.0)), Some(Kind::Silver));
        assert_eq!(told(year(0.0, 0.8, 50.0)), Some(Kind::Silver), "nor does it stop at once");
        assert_eq!(told(year(0.0, 0.2, 50.0)), None);
        assert_eq!((w.stats.money.came[Kind::Silver as usize], w.stats.money.went), (1, 1));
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
        let silver = |w: &World| {
            let dug = w.stats.mining.mined[Deposit::Silver as usize];
            let made = w.stats.luxury.silver as f32 + (w.stats.mining.silver_coins_minted / mining::SILVER_COIN);
            all(w, Kind::Silver) + w.tribes.iter().map(|t| t.resources[Deposit::Silver as usize]).sum::<f32>() + made - dug
        };
        let had = silver(&w);
        for _ in 0..600 {
            w.step();
            assert!(silver(&w) <= had + 0.05, "{} of {had}", silver(&w));
            assert!(w.sims.iter().all(|s| s.purse.ore.iter().all(|n| *n >= 0.0 && n.is_finite()) && s.coin >= -1e-3));
            assert!(w.sims.iter().all(|s| s.purse.hopes.iter().all(|h| (0.0..=1.0).contains(h))));
        }
        assert!(w.stats.money.payments > 0);
    }
}
