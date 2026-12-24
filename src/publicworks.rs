//! What the great of a town have built for everybody: baths, arenas, forums and temples.
//!
//! No people sets out to have any of it. Someone with more than they can eat, a mason to direct the
//! work and neighbours to be admired by has one begun, of the kind they care for themselves: the open-handed
//! baths where an aqueduct brings the water, the ambitious an arena, those who live by trade a forum, the
//! devout a temple. They put food and coin in its **chest**, and whoever has time on their hands works for a wage
//! out of it, the hungry as well. When the chest is empty the work stands still, and many a one is never finished.
//! Someone who sees another's name on a wall is the sooner to want their own on the next.
//!
//! **Baths** burn wood and pay attendants. Those who can pay at the door, and the poor come in
//! where the chest is full enough. They leave less filth to fall ill of, but an epidemic passes more
//! easily in the steam. They go cold without water, wood or money.
//!
//! **Arenas** stand empty until somebody pays for games. A crowd comes, from neighbouring peoples as well: it
//! eats at the host's cost, forgets what it was angry about, and thinks more of the host. Some bring a sickness, and
//! those with old scores to settle may start a riot.
//!
//! **Forums** have a floor of stone, set weights and people looking on. Others come to them from further off, prices find their
//! level sooner, and fewer dare to cheat. Merchant houses pay for their stalls. Nobles and merchants who meet there
//! every day find out that they could rule by themselves.
//!
//! **Temples** take a share of what the faithful can spare and gifts from pilgrims, who come from other
//! peoples of the faith. They feed the hungry of the town out of it. What is left makes a treasury, and everybody knows where it is.
//!
//! Frost and rain crack all of them, and so do earthquakes. Whoever takes the town takes what is in the chests.
//! With `--no-public-works` there are none. Draws from `World::public_works_rng`.

use crate::belief;
use crate::camp::{self, NO_CAMP};
use crate::coin;
use crate::culture;
use crate::disease;
use crate::genes::Trait;
use crate::guilds;
use crate::intertribal;
use crate::land::NO_OWNER;
use crate::letters;
use crate::mining;
use crate::patronage;
use crate::reputation;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sieges;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::statecraft::Regime;
use crate::tech::{self, Tech};
use crate::trade::{self, Cargo};
use crate::urban::{self, Tier};
use crate::vice::{self, Trade};
use crate::violence::{self, Grudge};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Work-months each takes, by `Kind`; a monument takes 36 and an aqueduct 40.
const WHOLE: [f32; KINDS] = [60.0, 90.0, 45.0, 120.0];
/// Food for a month's work, share of their free time people give to it, and hunger from which they can't.
const WAGE: f32 = 0.5;
const SHARE: f32 = 0.4;
const TOO_WEAK: f32 = 0.5;
/// What goes to ruin each month, below what it is no use to anybody, what is left when nobody calls it anything any
/// more, and below what somebody is paid to mend it.
const CRACKS: f32 = 0.0025;
const HALF: f32 = 0.5;
const RUBBLE: f32 = 0.05;
const WORN: f32 = 0.92;

/// Months of food to spare it takes to begin one, the monthly chance at full ambition and generosity, and how much
/// more for each that others in town have to their name.
const MEANS: f32 = 12.0;
const BEGINS: f32 = 0.03;
const RIVALRY: f32 = 0.5;
/// Share of what they can spare that a patron puts in the chest each month, the most, and what they like to see in
/// the chest of one that stands.
const PUTS_IN: f32 = 0.15;
const MOST: f32 = 12.0;
const IN_HAND: f32 = 5.0;
/// Monthly chance that a stranger to a work takes it up after its patron, or that a patron looks after one that stands.
const TAKES_UP: f32 = 0.1;
/// Prestige for each month of food given, and for having finished one.
const HONOURED: f32 = 0.2;
const NAMED: f32 = 6.0;

/// What baths ask at the door, months of food a guest has who pays it, what is in the chest where the poor get in for nothing,
/// wood a month and for each guest, in parcels of woods, and food for the attendants.
const ENTRY: f32 = 0.02;
const PAYS: f32 = 1.0;
const ENDOWED: f32 = 2.0;
const FIRES: f32 = 0.004;
const TUB: f32 = 0.0001;
const ATTENDANTS: f32 = 0.2;
/// Share of the filth that no longer does harm where everybody bathes, how much more an epidemic spreads, and how much it cheers.
const WASHED: f32 = 0.35;
const STEAM: f32 = 0.15;
const REFRESHED: f32 = 0.02;

/// Food to spare it takes to give games, monthly chance at full ambition, how much more from a chief, months between them, what one of
/// the crowd costs, and the fewest worth calling a crowd.
const HOST: f32 = 8.0;
const GAMES: f32 = 0.06;
const SEATED: f32 = 2.0;
const BETWEEN: u32 = 12;
const FARE: f32 = 0.08;
const CROWD: usize = 30;
/// Steps people come for games, and share of a camp that does.
const COMES: usize = 4;
const GOES: f32 = 0.2;
/// What games take off a grievance, what they leave of a grudge against the host, prestige for each of the crowd,
/// the winner's prize, and what each stranger spends in town.
const CHEERS: f32 = 0.15;
const FORGIVES: f32 = 0.7;
const RENOWN: f32 = 0.04;
const PRIZE: f32 = 1.0;
const SPENDS: f32 = 0.05;
const NEIGHBOURLY: f32 = 0.01;
/// Of the chance to catch something from the sick in a month at home, share there is in a day on the benches.
const BENCHES: f32 = 0.2;
/// Weight of a grudge from which people come to blows over it in a crowd, chance that they do, and the most fights.
const OLD_SCORES: f32 = 0.2;
const RIOT: f32 = 0.08;
const FIGHTS: usize = 4;

/// Share of its coffer that a merchant house pays for its stall in a month, and the most.
const STALL: f32 = 0.005;
const DUES: f32 = 0.5;
/// What a forum adds to how much a market draws people, steps further that they come, how much sooner prices move there,
/// and share of the cheating that is left.
const DRAW: f32 = 0.5;
const FURTHER: usize = 1;
const LEVELS: f32 = 0.5;
const WATCHED: f32 = 0.5;
/// How much sooner ideas pass where there is a forum or baths to talk in.
const TALK: f64 = 0.1;
/// What living by each adds to the rent of a house.
const ADDRESS: f32 = 0.12;
/// What a forum adds to the case for a council or merchants, a temple to that for priests, and how much a temple does to hold a
/// people together next to a monument.
const MEET: f32 = 0.08;
const HOLY: f32 = 0.12;
const GATHERS: f32 = 0.4;

/// Share of what the most devout can spare that a temple gets in a month, how much it has when they think that half of that
/// will do, and what of its stores spoils.
const TITHE: f32 = 0.005;
const ENOUGH: f32 = 40.0;
const SPOILS: f32 = 0.01;
/// Hunger from which a temple feeds someone, what it gives them, and share of its stores it parts with in a month.
const HUNGRY: f32 = 0.25;
const ALMS: f32 = 0.3;
const GIVES_OUT: f32 = 0.25;
/// Steps pilgrims go, monthly chance that a devout people sends some, how many, what each brings, and what it does for
/// both peoples.
const PILGRIMAGE: usize = 9;
const SETS_OUT: f32 = 0.02;
const PARTY: usize = 6;
const OFFERING: f32 = 0.4;
const FELLOWSHIP: f32 = 0.02;

/// Share of a chest that those who take a town carry off, and what is left standing of a work and of an aqueduct.
const LOOTED: f32 = 0.7;
const THROWN_DOWN: f32 = 0.6;
/// What it costs between two peoples when one robs the other's temple.
const SACRILEGE: f32 = 0.2;
/// A treasury people talk of, and months before the same people's chronicle tells of the same thing again.
const TREASURE: f32 = 5.0;
const TOLD_AGAIN: u32 = 240;

pub const KINDS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Baths,
    Arena,
    Forum,
    Temple,
}

impl Kind {
    pub const ALL: [Kind; KINDS] = [Kind::Baths, Kind::Arena, Kind::Forum, Kind::Temple];

    fn a(self) -> &'static str {
        ["baths", "an arena", "a forum", "a great temple"][self as usize]
    }

    fn the(self) -> &'static str {
        ["the baths", "the arena", "the forum", "the great temple"][self as usize]
    }
}

/// One that stands or is being built.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub kind: Kind,
    pub cell: usize,
    pub tribe: u32,
    /// The faith a temple is for.
    pub faith: u32,
    /// Who had it begun, and who sees to it now.
    pub by: SimId,
    patron: Option<SimId>,
    pub done: Option<u32>,
    /// How much of it stands, 0 to 1.
    pub state: f32,
    pub food: f32,
    pub coin: f32,
    /// Share of the town that used the baths last month.
    pub used: f32,
    /// When there were last games, or pilgrims.
    last: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub all: Vec<Work>,
    told: BTreeMap<(u8, u32), u32>,
}

/// What came of it, over a run. Sums are in months of food.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub begun: [u32; KINDS],
    pub finished: [u32; KINDS],
    /// Those that fell down again, or never came to anything.
    pub ruined: u32,
    pub abandoned: u32,
    /// Months of work, what was paid for it, and what patrons and others gave.
    pub work: f64,
    pub wages: f64,
    pub given: f64,
    /// Visits to baths, what was paid at the door, and months in which baths stood cold for want of water, wood or money.
    pub baths: u64,
    pub entry: f64,
    pub cold: [u32; 3],
    /// Games, the crowds, strangers among them, what it cost the hosts, riots, their dead, and people who caught something.
    pub games: u32,
    pub crowd: u64,
    pub strangers: u32,
    pub fare: f64,
    pub riots: u32,
    pub dead: u32,
    pub caught: u32,
    /// Stall money, tithes, what pilgrims brought and how many came, and the hungry who were fed and with how much.
    pub stalls: f64,
    pub tithes: f64,
    pub pilgrims: u32,
    pub offerings: f64,
    pub fed: u32,
    pub alms: f64,
    /// Times one was robbed by those who took the town, and what they got.
    pub sacked: u32,
    pub loot: f64,
}

/// How things stand, for the CSV.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub standing: [u32; KINDS],
    pub begun: u32,
    pub games: u32,
    pub pilgrims: u32,
    pub fed: u32,
    pub treasure: f32,
}

pub fn on(world: &World) -> bool {
    world.cfg.public_works && world.cfg.advanced_tech && urban::on(world)
}

/// What is in a chest, in months of food.
fn worth(world: &World, w: &Work) -> f32 {
    w.food + w.coin / trade::going(world, w.cell).grain.max(0.1)
}

/// How far a town has the good of one of these, 0 to 1.
pub(crate) fn serves(world: &World, cell: usize, kind: Kind) -> f32 {
    let there = world.public_works.all.iter().find(|w| w.cell == cell && w.kind == kind && w.done.is_some() && w.state >= HALF);
    there.map_or(0.0, |w| if kind == Kind::Baths { w.used } else { w.state })
}

fn any(world: &World, tribe: u32, kind: Kind) -> bool {
    world.public_works.all.iter().any(|w| w.tribe == tribe && w.kind == kind && w.done.is_some() && w.state >= HALF)
}

// ---- What they are good for ----

/// Share of the filth of a town that still does harm, and how much more readily an epidemic passes.
pub(crate) fn washed(world: &World, cell: usize) -> f32 {
    1.0 - WASHED * serves(world, cell, Kind::Baths)
}

pub(crate) fn steam(world: &World, cell: usize) -> f32 {
    1.0 + STEAM * serves(world, cell, Kind::Baths)
}

/// How much sooner ideas pass.
pub(crate) fn talk(world: &World, cell: usize) -> f64 {
    1.0 + TALK * (serves(world, cell, Kind::Baths) + serves(world, cell, Kind::Forum)) as f64
}

/// What more a market draws people for its forum, and from how many steps further.
pub(crate) fn draw(world: &World, cell: usize) -> f32 {
    DRAW * serves(world, cell, Kind::Forum)
}

pub(crate) fn further(world: &World, cell: usize) -> usize {
    if serves(world, cell, Kind::Forum) > 0.0 { FURTHER } else { 0 }
}

/// How much sooner prices move there, and share of the usual cheating where someone sells.
pub(crate) fn levels(world: &World, cell: usize) -> f32 {
    1.0 + LEVELS * serves(world, cell, Kind::Forum)
}

pub(crate) fn watched(world: &World, cells: [usize; 2]) -> f32 {
    1.0 - (1.0 - WATCHED) * cells.into_iter().map(|c| serves(world, c, Kind::Forum)).fold(0.0, f32::max)
}

/// How much more a house goes for in a town that has some.
pub(crate) fn address(world: &World, cell: usize) -> f32 {
    1.0 + ADDRESS * Kind::ALL.into_iter().filter(|&k| k != Kind::Arena).map(|k| serves(world, cell, k)).sum::<f32>()
}

/// What speaks for a council or merchants, and for priests, to rule a people.
pub(crate) fn meet(world: &World, tribe: u32) -> f32 {
    if any(world, tribe, Kind::Forum) { MEET } else { 0.0 }
}

pub(crate) fn holy(world: &World, tribe: u32) -> f32 {
    if any(world, tribe, Kind::Temple) { HOLY } else { 0.0 }
}

/// What a temple of its faith adds to the monuments that hold a people together.
pub(crate) fn gathers(world: &World, tribe: u32, faith: u32) -> f32 {
    let ours = world.public_works.all.iter().any(|w| w.tribe == tribe && w.faith == faith && w.kind == Kind::Temple && w.done.is_some() && w.state >= HALF);
    if ours { GATHERS } else { 0.0 }
}

// ---- Building ----

/// Someone of the active tribe works on what is being built or mended where they live, for a wage out of its chest.
/// Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if world.public_works.all.is_empty() || free <= 0.0 || world.tribe.outcast.is_some() {
        return 0.0;
    }
    let s = world.sim(id);
    let (camp, tribe) = (s.camp, world.tribe.id);
    if camp == NO_CAMP || !s.is_adult() || s.role.is_some() || s.is_bound(world.month) || s.starvation > TOO_WEAK {
        return 0.0;
    }
    let wants = |w: &Work| w.cell == camp && w.tribe == tribe && w.state < if w.done.is_some() { WORN } else { 1.0 };
    let Some(i) = world.public_works.all.iter().position(|w| wants(w) && worth(world, w) > 0.05) else { return 0.0 };
    let w = &world.public_works.all[i];
    let whole = WHOLE[w.kind as usize] / tech::mason_pace(world, id);
    let (left, chest) = ((1.0 - w.state) * whole, worth(world, w));
    let time = (SHARE * free).min(left).min(chest / WAGE);
    if time <= 0.0 {
        return 0.0;
    }
    let wage = WAGE * time;
    let paid = pay_out(world, i, id, wage);
    let w = &mut world.public_works.all[i];
    w.state = if time >= left { 1.0 } else { w.state + time / whole };
    let whole = w.state >= 1.0 && w.done.is_none();
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    // The hungry eat it on the spot.
    if world.sim(id).starvation > TRAIN_RESERVE {
        let s = world.sim_mut(id);
        let eats = (s.starvation - TRAIN_RESERVE).min(paid.0);
        (s.starvation, s.store) = (s.starvation - eats, s.store - eats);
    }
    let t = &mut world.stats.public_works;
    (t.work, t.wages) = (t.work + time as f64, t.wages + wage as f64);
    if whole {
        finished(world, i);
    }
    time
}

/// Someone gets so many months of food out of a chest: food as far as there is any, and coin for the rest. Returns both.
fn pay_out(world: &mut World, i: usize, to: SimId, sum: f32) -> (f32, f32) {
    let price = trade::going(world, world.public_works.all[i].cell).grain.max(0.1);
    let w = &mut world.public_works.all[i];
    let food = sum.min(w.food);
    let coin = ((sum - food) * price).min(w.coin).max(0.0);
    (w.food, w.coin) = (w.food - food, w.coin - coin);
    let s = world.sim_mut(to);
    (s.store, s.coin) = (s.store + food, s.coin + coin);
    (food, coin)
}

fn finished(world: &mut World, i: usize) {
    let month = world.month;
    let w = &mut world.public_works.all[i];
    w.done = Some(month);
    let (kind, tribe, by, patron) = (w.kind, w.tribe, w.by, w.patron);
    let count = &mut world.stats.public_works.finished[kind as usize];
    *count += 1;
    let first = *count == 1;
    // Whoever saw it through has their name on it.
    let whose = patron.filter(|&p| world.sim(p).alive).unwrap_or(by);
    if world.sim(whose).alive {
        world.sim_mut(whose).prestige += NAMED;
    }
    let tail = if first { ", the first anywhere" } else { "" };
    let began = if whose != by { format!(", which {} had begun", person(by)) } else { String::new() };
    let what = match kind {
        Kind::Baths => "opened baths to the townspeople",
        Kind::Arena => "finished an arena",
        Kind::Forum => "had the market paved and colonnades put up around it, a forum",
        Kind::Temple => "finished a great temple",
    };
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, tribe, format!("{} of the {} {what}{began}{tail}", person(whose), people(tribe)));
}

/// Someone puts so many months of food in a chest: in coin as far as they have any, and the rest from their store.
/// Returns what it came to.
pub(crate) fn put_in(world: &mut World, i: usize, id: SimId, sum: f32) -> (f32, f32) {
    let (has, _) = patronage::spare(world, id);
    let price = coin::price(world, id);
    let coin = guilds::purse(world, id).min(sum * price).max(0.0);
    let food = (sum - coin / price).clamp(0.0, has);
    let s = world.sim_mut(id);
    (s.coin, s.store) = (s.coin - coin, s.store - food);
    let w = &mut world.public_works.all[i];
    (w.coin, w.food) = (w.coin + coin, w.food + food);
    world.stats.public_works.given += (food + coin / price) as f64;
    (coin, food)
}

/// The works in a tribe that could do with a gift.
pub(crate) fn in_need(world: &World, tribe: u32) -> Option<usize> {
    world.public_works.all.iter().position(|w| w.tribe == tribe && (w.done.is_none() || worth(world, w) < IN_HAND))
}

pub(crate) fn name_of(world: &World, i: usize) -> &'static str {
    ["to the baths", "for the arena", "for the forum", "to the great temple"][world.public_works.all[i].kind as usize]
}

/// Whether a people's chronicle should tell of this, which it does now and then.
fn telling(world: &mut World, what: u8, tribe: u32) -> bool {
    let month = world.month;
    if world.public_works.told.get(&(what, tribe)).is_some_and(|&m| month < m + TOLD_AGAIN) {
        return false;
    }
    world.public_works.told.insert((what, tribe), month);
    true
}

// ---- A month in town ----

/// Once a month, with every tribe in its place.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let camps = camp::all_camps(world);
    for (t, cell, there) in &camps {
        let (t, cell) = (*t, *cell);
        let id = world.tribes[t].id;
        if cell == NO_CAMP || world.tribes[t].outcast.is_some() || world.land.owner[cell] != id {
            continue;
        }
        if urban::tier(world, cell) == Tier::Town {
            begin(world, t, cell, there);
        }
        for kind in Kind::ALL {
            let Some(i) = world.public_works.all.iter().position(|w| w.cell == cell && w.tribe == id && w.kind == kind) else { continue };
            fund(world, i, t, there);
            let w = &world.public_works.all[i];
            if w.done.is_none() || w.state < HALF || sieges::shut(world, cell) {
                world.public_works.all[i].used = 0.0;
                continue;
            }
            match kind {
                Kind::Baths => bathe(world, i, t, there),
                Kind::Arena => games(world, i, t, there, &camps),
                Kind::Forum => stalls(world, i, there),
                Kind::Temple => {
                    tithes(world, i, t, there);
                    pilgrims(world, i, t, &camps);
                }
            }
        }
    }
    weather(world);
}

/// Who in a town could have something built, or pay for games: the chief, the high-born, masters and the very rich.
fn great(world: &World, t: usize, there: &[SimId], least: f32) -> Vec<(SimId, f32)> {
    let chief = world.tribes[t].chief;
    let rich = |&id: &SimId| {
        let s = world.sim(id);
        if !patronage::free(world, id) || s.starvation > 0.0 || s.store + s.coin < least {
            return None;
        }
        let spare = patronage::means(world, id);
        (spare >= least && (chief == Some(id) || patronage::of_standing(world, id, spare))).then_some((id, spare))
    };
    there.iter().filter_map(rich).collect()
}

fn mean(world: &World, ids: &[SimId], f: impl Fn(&crate::sim::Sim) -> f32) -> f32 {
    ids.iter().map(|&id| f(world.sim(id))).sum::<f32>() / ids.len().max(1) as f32
}

/// How much someone would like a town to have each of these, by what they are like. Nothing for what it
/// has already or couldn't have.
fn tastes(world: &World, t: usize, cell: usize, there: &[SimId], id: SimId) -> [f32; KINDS] {
    let (s, tribe) = (world.sim(id), &world.tribes[t]);
    let (ambition, generosity) = (s.t(Trait::Ambition) / 100.0, s.t(Trait::Generosity) / 100.0);
    let has = |kind: Kind| world.public_works.all.iter().any(|w| w.cell == cell && w.kind == kind);
    let watered = world.cfg.civic && world.land.aqueduct[cell] >= 1.0;
    let sold = trade::on(world) && trade::is_market(world, cell);
    let trades = guilds::led_by(world, id).is_some() || matches!(tribe.state.regime, Regime::Merchants);
    let faith = s.faith;
    let monument = world.cfg.belief && faith != belief::NO_FAITH && tribe.faith == faith && tribe.cells.iter().any(|&c| world.land.monument[c].is_some_and(|m| m.faith == faith && m.raised));
    let devout = s.norms[culture::FAITH] * letters::read_out(world, faith) + if specialists::is_priest(s) { 1.0 } else { 0.0 };
    let wants = [
        if watered { (0.2 + generosity) * (0.5 + 2.0 * urban::foul(world, cell)) } else { 0.0 },
        (0.1 + ambition) * (0.4 + mean(world, there, |s| s.grievance).min(1.0)) * if tribe.chief == Some(id) { 1.5 } else { 1.0 },
        if sold { 0.4 + if trades { 1.0 } else { 0.0 } + if tribe.arts.weights { 0.3 } else { 0.0 } } else { 0.0 },
        if monument { 1.2 * devout } else { 0.0 },
    ];
    std::array::from_fn(|k| if has(Kind::ALL[k]) { 0.0 } else { wants[k] })
}

/// Someone may have something new begun, if nothing else is being built in the town.
fn begin(world: &mut World, t: usize, cell: usize, there: &[SimId]) {
    let tribe = world.tribes[t].id;
    let here = |w: &&Work| w.cell == cell;
    if world.public_works.all.iter().filter(here).any(|w| w.done.is_none() || w.tribe != tribe) || world.public_works.all.iter().filter(here).count() >= KINDS {
        return;
    }
    if !tech::any_masters(world, &world.tribes[t].members, Tech::Masonry) {
        return;
    }
    for (id, _) in great(world, t, there, MEANS) {
        let s = world.sim(id);
        let others = world.public_works.all.iter().filter(|w| w.tribe == tribe && w.by != id).count() as f32;
        let drive = (s.t(Trait::Ambition) + s.t(Trait::Generosity)) / 200.0 * (1.0 + RIVALRY * others);
        if !world.public_works_rng.gen_bool((BEGINS * drive).clamp(0.0, 1.0) as f64) {
            continue;
        }
        let tastes = tastes(world, t, cell, there, id);
        let all: f32 = tastes.iter().sum();
        if all <= 0.0 {
            continue;
        }
        let mut x = world.public_works_rng.gen_range(0.0..all);
        let mut kind = None;
        for (k, w) in tastes.into_iter().enumerate().filter(|x| x.1 > 0.0) {
            kind = Some(Kind::ALL[k]);
            if x < w {
                break;
            }
            x -= w;
        }
        let Some(kind) = kind else { continue };
        let faith = if kind == Kind::Temple { world.sim(id).faith } else { belief::NO_FAITH };
        world.public_works.all.push(Work { kind, cell, tribe, faith, by: id, patron: Some(id), done: None, state: 0.0, food: 0.0, coin: 0.0, used: 0.0, last: None });
        world.stats.public_works.begun[kind as usize] += 1;
        if world.stats.public_works.begun[kind as usize] == 1 {
            world.chronicle(ChronicleKind::Tribe, 1, tribe, format!("{} of the {} had {} begun at their own cost", person(id), people(tribe), kind.a()));
        }
        return;
    }
}

/// Whoever sees to a work puts something in its chest.
fn fund(world: &mut World, i: usize, t: usize, there: &[SimId]) {
    let tribe = world.tribes[t].id;
    let w = &world.public_works.all[i];
    let (kind, done, state, by) = (w.kind, w.done.is_some(), w.state, w.by);
    let chest = worth(world, w);
    let fits = |world: &World, id: SimId| patronage::free(world, id) && world.sim(id).tribe == tribe;
    // Someone who is only laid up for a while keeps their name on it.
    let mut patron = w.patron.filter(|&p| world.sim(p).alive && world.sim(p).tribe == tribe && world.sim(p).bond.is_none());
    if patron.is_none() {
        // Their eldest who can afford it, or anybody else who would have the name of having done it.
        let heir = world.sim(by).children.iter().copied().filter(|&c| fits(world, c) && patronage::means(world, c) >= MEANS / 2.0).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)));
        patron = heir.or_else(|| {
            let rich = great(world, t, there, MEANS);
            if rich.is_empty() || !world.public_works_rng.gen_bool(TAKES_UP as f64) {
                return None;
            }
            Some(rich[crate::maths::pick(&mut world.public_works_rng, rich.len())].0)
        });
        world.public_works.all[i].patron = patron;
    }
    let Some(p) = patron.filter(|&p| fits(world, p)) else { return };
    let left = (1.0 - state) * WHOLE[kind as usize] * WAGE;
    let need = if done { IN_HAND } else { left } - chest;
    let sees_to_it = |world: &mut World| {
        let kind = world.sim(p).t(Trait::Generosity) / 100.0;
        world.public_works_rng.gen_bool((TAKES_UP * 2.0 * kind) as f64)
    };
    if need < 0.25 || done && !sees_to_it(world) {
        return;
    }
    let spare = patronage::means(world, p);
    let sum = need.min(PUTS_IN * spare).min(MOST);
    if spare < 1.0 || sum < 0.1 {
        return;
    }
    let price = coin::price(world, p);
    let (coin, food) = put_in(world, i, p, sum);
    let gave = food + coin / price;
    world.sim_mut(p).prestige += HONOURED * gave;
    reputation::spoken_of(world, tribe, p, None, (0.02 * gave).min(0.1));
}

/// The townspeople go to the baths.
fn bathe(world: &mut World, i: usize, t: usize, there: &[SimId]) {
    let (cell, was) = (world.public_works.all[i].cell, world.public_works.all[i].used);
    let poor_too = worth(world, &world.public_works.all[i]) >= ENDOWED;
    let pays = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.is_adult() && s.starvation <= 0.0 && (s.store >= PAYS || guilds::purse(world, id) >= ENTRY)
    };
    let guests: Vec<SimId> = there.iter().copied().filter(|&id| world.sim(id).alive && !world.sim(id).is_bound(world.month) && (poor_too || pays(world, id) || !world.sim(id).is_adult())).collect();
    let paying = guests.iter().filter(|&&id| pays(world, id)).count();
    let cold = if world.land.aqueduct[cell] < HALF {
        Some(0)
    } else if worth(world, &world.public_works.all[i]) + ENTRY * (paying as f32) < ATTENDANTS {
        Some(2)
    } else if !mining::fell(world, t, cell, FIRES + TUB * guests.len() as f32) {
        Some(1)
    } else {
        for &id in &guests {
            if pays(world, id) {
                let price = coin::price(world, id);
                let coin = guilds::purse(world, id).min(ENTRY * price);
                let food = (ENTRY - coin / price).max(0.0).min(world.sim(id).store);
                let s = world.sim_mut(id);
                (s.coin, s.store) = (s.coin - coin, s.store - food);
                let w = &mut world.public_works.all[i];
                (w.coin, w.food) = (w.coin + coin, w.food + food);
                world.stats.public_works.entry += (food + coin / price) as f64;
            }
        }
        None
    };
    if let Some(why) = cold {
        world.public_works.all[i].used = 0.0;
        world.stats.public_works.cold[why] += 1;
        let tribe = world.tribes[t].id;
        if was > 0.0 && telling(world, 10, tribe) {
            let why = ["with no water in the aqueduct", "for want of firewood", "with nobody to pay for them"][why];
            world.chronicle(ChronicleKind::Tribe, 0, tribe, format!("The baths of the {} went cold {why}", people(tribe)));
        }
        return;
    }
    // Whoever has least stokes the fires.
    let poorest = there.iter().copied().filter(|&id| world.sim(id).is_adult() && patronage::free(world, id)).min_by(|&a, &b| world.sim(a).store.total_cmp(&world.sim(b).store).then(a.cmp(&b)));
    if let Some(p) = poorest {
        pay_out(world, i, p, ATTENDANTS);
    }
    for &id in &guests {
        let s = world.sim_mut(id);
        s.grievance = (s.grievance - REFRESHED).max(0.0);
    }
    world.stats.public_works.baths += guests.len() as u64;
    world.public_works.all[i].used = guests.len() as f32 / there.len() as f32;
}

/// Merchant houses with their master in town pay for their stalls.
fn stalls(world: &mut World, i: usize, there: &[SimId]) {
    for house in guilds::houses(world) {
        let g = &mut world.guilds[house as usize];
        if there.contains(&g.master) {
            let dues = (STALL * g.coffer).clamp(0.0, DUES);
            g.coffer -= dues;
            world.public_works.all[i].coin += dues;
            world.stats.public_works.stalls += dues as f64;
        }
    }
}

// ---- Games ----

/// Someone pays for games in the arena, now and then.
fn games(world: &mut World, i: usize, t: usize, there: &[SimId], camps: &[(usize, usize, Vec<SimId>)]) {
    let (cell, tribe, chief) = (world.public_works.all[i].cell, world.tribes[t].id, world.tribes[t].chief);
    if world.public_works.all[i].last.is_some_and(|m| world.month < m + BETWEEN) {
        return;
    }
    let sore = mean(world, there, |s| s.grievance).min(1.0);
    let mut host = None;
    for (id, spare) in great(world, t, there, HOST) {
        // Those who rule look to games all the more when people are sore.
        let seat = if chief == Some(id) { SEATED * (0.5 + 1.5 * sore) } else { 1.0 };
        let chance = GAMES * world.sim(id).t(Trait::Ambition) / 100.0 * seat;
        if world.public_works_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            host = Some((id, spare));
            break;
        }
    }
    let Some((host, spare)) = host else { return };
    let comes = |world: &World, id: SimId| {
        let s = world.sim(id);
        id != host && s.alive && s.is_adult() && !s.sits_out && !s.is_bound(world.month)
    };
    let mut crowd: Vec<SimId> = there.iter().copied().filter(|&id| comes(world, id)).collect();
    let locals = crowd.len();
    // From other camps, and from peoples they are not at odds with.
    let mut from: Vec<usize> = Vec::new();
    let near = intertribal::neighbours_of(world, t);
    for (o, c, theirs) in camps {
        let welcome = *o == t || near.contains(o) && world.tribes[*o].outcast.is_none() && world.relation(tribe, world.tribes[*o].id) >= 0.0;
        if *c == cell || *c == NO_CAMP || !welcome || camp::distance(world, cell, *c) > COMES || sieges::shut(world, *c) {
            continue;
        }
        let before = crowd.len();
        for &id in theirs {
            if comes(world, id) && world.sim(id).starvation <= HUNGRY && world.public_works_rng.gen_bool(GOES as f64) {
                crowd.push(id);
            }
        }
        if *o != t && crowd.len() > before && !from.contains(o) {
            from.push(*o);
        }
    }
    let fare = (FARE * crowd.len() as f32).min(0.5 * spare);
    if crowd.len() < CROWD || fare < 0.5 * FARE * crowd.len() as f32 {
        return;
    }
    let price = coin::price(world, host);
    let (food, _) = patronage::provide(world, t, host, fare);
    if food < 0.5 * fare {
        // Too little to be had for them: the host keeps what there was.
        world.sim_mut(host).store += food;
        return;
    }
    world.public_works.all[i].last = Some(world.month);
    for &id in &crowd {
        let s = world.sim_mut(id);
        s.grievance = (s.grievance - CHEERS).max(0.0);
        s.starvation = (s.starvation - food / crowd.len() as f32).max(s.starvation.min(-1.0));
        s.grudges.iter_mut().filter(|g| g.against == host).for_each(|g| g.weight *= FORGIVES);
    }
    world.sim_mut(host).prestige += RENOWN * crowd.len() as f32;
    reputation::spoken_of(world, tribe, host, None, 0.1);
    // The best of those who try their strength takes the prize.
    let best = crowd.iter().copied().max_by(|&a, &b| world.sim(a).t(Trait::Strength).total_cmp(&world.sim(b).t(Trait::Strength)).then(b.cmp(&a)));
    if let Some(best) = best {
        let won = guilds::settle(world, host, best, PRIZE * price);
        if won <= 0.0 {
            let prize = PRIZE.min(world.sim(host).store.max(0.0));
            world.sim_mut(host).store -= prize;
            world.sim_mut(best).store += prize;
        }
        world.sim_mut(best).prestige += 1.0;
    }
    let strangers = guests_spend(world, cell, &crowd[locals..]);
    for &o in &from {
        let them = world.tribes[o].id;
        world.shift_relation(tribe, them, NEIGHBOURLY);
        reputation::talk(world, t, o);
    }
    let caught = benches(world, &crowd);
    let (fights, dead) = riot(world, t, &crowd);
    let tally = &mut world.stats.public_works;
    (tally.games, tally.crowd, tally.strangers) = (tally.games + 1, tally.crowd + crowd.len() as u64, tally.strangers + strangers);
    (tally.fare, tally.caught) = (tally.fare + food as f64, tally.caught + caught);
    (tally.riots, tally.dead) = (tally.riots + (fights > 0) as u32, tally.dead + dead);
    let first = tally.games == 1;
    if first || fights >= 2 && telling(world, 11, tribe) || telling(world, 12, tribe) {
        let abroad = match from.as_slice() {
            [] => String::new(),
            [o] => format!(", some of them from the {}", people(world.tribes[*o].id)),
            _ => format!(", some of them from {} other peoples", from.len()),
        };
        let end = match (fights, dead) {
            (0 | 1, 0) => String::new(),
            (_, 0) => ". Old scores were settled on the benches, and it ended in a riot".into(),
            (_, 1) => ". Old scores were settled on the benches, and one was dead when it was over".into(),
            (_, n) => format!(". Old scores were settled on the benches, and {n} were dead when it was over"),
        };
        let tail = if first { ". Nobody had seen anything like it" } else { "" };
        world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 1 }, tribe, format!("{} gave games in the arena of the {} before a crowd of {}{abroad}{end}{tail}", person(host), people(tribe), crowd.len()));
    }
}

/// Those who came from elsewhere eat and drink in town, at an inn if there is one. Returns how many there were.
fn guests_spend(world: &mut World, cell: usize, guests: &[SimId]) -> u32 {
    let inn = world.houses.iter().position(|h| h.closed.is_none() && h.trade == Trade::Tavern && h.cell == cell);
    if let Some(h) = inn {
        let keeper = world.houses[h].keeper;
        for &id in guests.iter().filter(|&&id| id != keeper) {
            let price = coin::price(world, id);
            let coin = guilds::settle(world, id, keeper, SPENDS * price);
            let food = (SPENDS - coin / price).max(0.0).min((world.sim(id).store - PAYS).max(0.0));
            world.sim_mut(id).store -= food;
            world.sim_mut(keeper).store += food;
            vice::earned(world, h, coin + food);
        }
    }
    guests.len() as u32
}

/// Whatever is going round passes along the benches. Returns how many caught it.
fn benches(world: &mut World, crowd: &[SimId]) -> u32 {
    let mut sick: BTreeMap<u16, u32> = BTreeMap::new();
    for strain in crowd.iter().filter_map(|&id| world.sim(id).sick) {
        *sick.entry(strain).or_default() += 1;
    }
    let mut caught = 0;
    for (strain, n) in sick {
        let chance = BENCHES * world.strains[strain as usize].catching * (n as f32 / 5.0).min(1.0);
        for &id in crowd {
            if world.sim(id).alive && world.public_works_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                let tribe = world.sim(id).tribe;
                caught += disease::infect(world, id, tribe, strain as usize) as u32;
            }
        }
    }
    caught
}

/// People of tribe `t` with old scores to settle sit too close to each other. Returns how many fights there were, and how
/// many died of it.
fn riot(world: &mut World, t: usize, crowd: &[SimId]) -> (usize, u32) {
    let tribe = world.tribes[t].id;
    let ours: std::collections::BTreeSet<SimId> = crowd.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).tribe == tribe).collect();
    let mut sore: Vec<(f32, SimId, Grudge)> = Vec::new();
    for &id in &ours {
        let worst = world.sim(id).grudges.iter().filter(|g| g.weight >= OLD_SCORES && ours.contains(&g.against)).max_by(|a, b| a.weight.total_cmp(&b.weight));
        sore.extend(worst.map(|g| (g.weight, id, *g)));
    }
    sore.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    sore.truncate(FIGHTS);
    let ferocity = world.tribes[t].customs[culture::FEROCITY];
    let all: Vec<SimId> = ours.iter().copied().collect();
    let mut fights = 0;
    world.activate(t);
    for (weight, id, grudge) in sore {
        let other = grudge.against;
        if !world.sim(id).alive || !world.sim(other).alive || social::close_kin(world.sim(id), world.sim(other)) {
            continue;
        }
        // One fight sets off the next.
        let chance = RIOT * weight * (0.5 + ferocity) * (1.0 + fights as f32);
        if world.public_works_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            violence::attack(world, id, other, grudge, &all, &all, true);
            fights += 1;
        }
    }
    world.activate(t);
    let dead = if fights > 0 { ours.iter().filter(|&&id| !world.sim(id).alive).count() } else { 0 };
    (fights, dead as u32)
}

// ---- Temples ----

/// The faithful of a town give their temple a share of what they can spare, and it feeds the hungry.
fn tithes(world: &mut World, i: usize, t: usize, there: &[SimId]) {
    let (faith, tribe) = (world.public_works.all[i].faith, world.tribes[t].id);
    world.public_works.all[i].food *= 1.0 - SPOILS;
    let served = world.tribes[t].members.iter().any(|&m| world.sim(m).alive && specialists::is_priest(world.sim(m)) && world.sim(m).faith == faith);
    let has = worth(world, &world.public_works.all[i]);
    let asks = TITHE * ENOUGH / (ENOUGH + has);
    if served {
        for &id in there {
            let s = world.sim(id);
            if s.faith != faith || s.store < 1.0 && s.coin < 1.0 || !patronage::free(world, id) || s.starvation > 0.0 {
                continue;
            }
            let gives = asks * world.sim(id).norms[culture::FAITH] * patronage::means(world, id);
            if gives > 0.0 {
                let given = world.stats.public_works.given;
                let price = coin::price(world, id);
                let (coin, food) = put_in(world, i, id, gives);
                world.stats.public_works.given = given;
                world.stats.public_works.tithes += (food + coin / price) as f64;
            }
        }
    }
    let mut hungry: Vec<SimId> = there.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).starvation >= HUNGRY).collect();
    hungry.sort_by(|&a, &b| world.sim(b).starvation.total_cmp(&world.sim(a).starvation).then(a.cmp(&b)));
    let mut left = GIVES_OUT * world.public_works.all[i].food;
    let mut fed = 0;
    for id in hungry {
        if left < ALMS {
            break;
        }
        left -= ALMS;
        world.public_works.all[i].food -= ALMS;
        let s = world.sim_mut(id);
        s.starvation -= ALMS;
        s.grievance = (s.grievance - REFRESHED).max(0.0);
        fed += 1;
    }
    let tally = &mut world.stats.public_works;
    let first = tally.fed == 0 && fed > 0;
    (tally.fed, tally.alms) = (tally.fed + fed, tally.alms + (ALMS * fed as f32) as f64);
    if first || fed >= 10 && telling(world, 13, tribe) {
        world.chronicle(ChronicleKind::Tribe, 1, tribe, format!("The temple of the {} opened its stores and fed {fed} of the hungry", people(tribe)));
    }
}

/// The devout of other peoples who share the faith come to see a temple.
fn pilgrims(world: &mut World, i: usize, t: usize, camps: &[(usize, usize, Vec<SimId>)]) {
    let w = &world.public_works.all[i];
    let (cell, faith, home) = (w.cell, w.faith, world.tribes[t].id);
    let book = letters::read_out(world, faith);
    for (o, from, theirs) in camps {
        let tribe = &world.tribes[*o];
        let them = tribe.id;
        if *o == t || tribe.outcast.is_some() || tribe.faith != faith || *from == NO_CAMP || sieges::shut(world, *from) || world.relation(home, them) < 0.0 || !world.can_reach(*o, t) || camp::distance(world, *from, cell) > PILGRIMAGE {
            continue;
        }
        let devotion = tribe.customs[culture::FAITH];
        if !world.public_works_rng.gen_bool((SETS_OUT * devotion * book).clamp(0.0, 1.0) as f64) {
            continue;
        }
        let goes = |&id: &SimId| world.sim(id).faith == faith && world.sim(id).starvation <= 0.0 && patronage::free(world, id) && world.sim(id).store + world.sim(id).coin >= PAYS + OFFERING;
        let mut party: Vec<SimId> = theirs.iter().copied().filter(goes).collect();
        party.sort_by(|&a, &b| world.sim(b).norms[culture::FAITH].total_cmp(&world.sim(a).norms[culture::FAITH]).then(a.cmp(&b)));
        party.truncate(PARTY);
        if party.len() < 2 {
            continue;
        }
        let (mut food, mut coin, mut each) = (0.0, 0.0, Vec::new());
        for &id in &party {
            let c = guilds::purse(world, id).min(OFFERING * coin::price(world, id));
            let f = if c > 0.0 { 0.0 } else { OFFERING.min((world.sim(id).store - PAYS).max(0.0)) };
            each.push((c, f));
            (coin, food) = (coin + c, food + f);
        }
        let passage = trade::escort_payment(world, (*o, t), (*from, cell), &party, (food, coin), Cargo::Gift);
        if !passage.went {
            continue;
        }
        for (&id, (c, f)) in party.iter().zip(each) {
            let s = world.sim_mut(id);
            (s.coin, s.store) = (s.coin - c, (s.store - f).max(0.0));
            s.prestige += 0.5;
            s.grievance = (s.grievance - CHEERS).max(0.0);
        }
        party.retain(|&id| world.sim(id).alive);
        let brought = (food * passage.kept, coin * passage.coin_kept);
        let w = &mut world.public_works.all[i];
        (w.food, w.coin, w.last) = (w.food + brought.0, w.coin + brought.1, Some(world.month));
        guests_spend(world, cell, &party);
        world.shift_relation(home, them, FELLOWSHIP);
        reputation::talk(world, *o, t);
        let tally = &mut world.stats.public_works;
        let first = tally.pilgrims == 0;
        tally.pilgrims += party.len() as u32;
        tally.offerings += (brought.0 + brought.1) as f64;
        if first {
            world.chronicle(ChronicleKind::Tribe, 1, home, format!("Pilgrims from the {} came to the temple of the {} with offerings, the first to go so far for their faith", people(them), people(home)));
        }
    }
}

// ---- Ruin ----

/// All of them crack, and those in a place that somebody else holds are theirs now.
fn weather(world: &mut World) {
    let mut i = 0;
    while i < world.public_works.all.len() {
        let w = &world.public_works.all[i];
        let (kind, cell, owner, done) = (w.kind, w.cell, world.land.owner[w.cell], w.done.is_some());
        if owner != w.tribe && owner != NO_OWNER && world.tribe_index(owner).is_some_and(|t| world.tribes[t].outcast.is_none()) {
            let w = &mut world.public_works.all[i];
            (w.tribe, w.patron, w.used) = (owner, None, 0.0);
        }
        let w = &mut world.public_works.all[i];
        w.state -= if done || w.state > CRACKS { CRACKS } else { 0.0 };
        // Nobody has put a stone on it for years, or everybody has gone.
        let deserted = urban::tier(world, cell) == Tier::Camp;
        let w = &world.public_works.all[i];
        if done && w.state >= RUBBLE || !done && !(deserted || w.state <= RUBBLE && w.patron.is_none()) {
            i += 1;
            continue;
        }
        let w = world.public_works.all.remove(i);
        // Whoever holds the place has what was in the chest.
        if let Some(chief) = world.tribe_index(w.tribe).and_then(|t| world.tribes[t].chief).filter(|&c| world.sim(c).alive) {
            let s = world.sim_mut(chief);
            (s.store, s.coin) = (s.store + w.food, s.coin + w.coin);
        }
        if !done {
            world.stats.public_works.abandoned += 1;
            continue;
        }
        world.stats.public_works.ruined += 1;
        if telling(world, 14, w.tribe) {
            world.chronicle(ChronicleKind::Tribe, 1, w.tribe, format!("Nobody had mended {} that {} built, and nothing was left of it but rubble", kind.the(), person(w.by)));
        }
    }
}

/// The ground shook, or the sea came over a parcel: this much of what stands there comes down.
pub(crate) fn struck(world: &mut World, cell: usize, f: f32) {
    for w in world.public_works.all.iter_mut().filter(|w| w.cell == cell) {
        w.state *= 1.0 - f.clamp(0.0, 1.0);
    }
}

/// Raiders have the run of a town. `to` takes what is in its chests, and some of it all is thrown down. Returns what they got
/// in months of food, and whether a temple was robbed, and of what faith.
pub(crate) fn robbed(world: &mut World, cell: usize, to: Option<SimId>) -> (f32, Option<u32>) {
    if world.public_works.all.is_empty() {
        return (0.0, None);
    }
    let (mut got, mut temple, mut broken) = (0.0, None, false);
    for i in 0..world.public_works.all.len() {
        if world.public_works.all[i].cell != cell {
            continue;
        }
        let took = LOOTED * worth(world, &world.public_works.all[i]);
        let w = &mut world.public_works.all[i];
        let (food, coin) = (LOOTED * w.food, LOOTED * w.coin);
        (w.food, w.coin, w.state) = (w.food - food, w.coin - coin, w.state * THROWN_DOWN);
        if w.kind == Kind::Temple && w.done.is_some() {
            temple = Some(w.faith);
        }
        if let Some(to) = to {
            let s = world.sim_mut(to);
            (s.store, s.coin) = (s.store + food, s.coin + coin);
        }
        got += took;
        let tally = &mut world.stats.public_works;
        (tally.sacked, tally.loot) = (tally.sacked + 1, tally.loot + took as f64);
        broken = true;
    }
    if broken {
        world.land.aqueduct[cell] *= THROWN_DOWN;
    }
    (got, temple)
}

/// People of tribe `a` took a town of tribe `b`'s. What they did there, to end a sentence with.
pub(crate) fn sacked(world: &mut World, a: usize, b: usize, cell: usize, party: &[SimId]) -> String {
    let leader = party.iter().copied().find(|&id| world.sim(id).alive);
    let (got, temple) = robbed(world, cell, leader);
    let (us, them) = (world.tribes[a].id, world.tribes[b].id);
    if let Some(faith) = temple.filter(|&f| f != world.tribes[a].faith) {
        world.shift_relation(us, them, -SACRILEGE);
        belief::defiled(world, faith, us);
    }
    match temple {
        _ if got < TREASURE => String::new(),
        Some(_) => format!(". They emptied the temple treasury of the {}", people(them)),
        None => format!(". They broke open the town chests of the {}", people(them)),
    }
}

// ---- Reports ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.public_works;
    let all = &world.public_works.all;
    Year {
        standing: std::array::from_fn(|k| all.iter().filter(|w| w.kind as usize == k && w.done.is_some() && w.state >= HALF).count() as u32),
        begun: t.begun.iter().sum(),
        games: t.games,
        pilgrims: t.pilgrims,
        fed: t.fed,
        treasure: all.iter().map(|w| worth(world, w)).sum(),
    }
}

pub(crate) const CSV_HEAD: &str = ",baths,arenas,forums,temples,works_begun,games,pilgrims,fed_by_temples,town_chests";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [b, a, f, t] = self.standing;
        format!(",{b},{a},{f},{t},{},{},{},{},{:.1}", self.begun, self.games, self.pilgrims, self.fed, self.treasure)
    }
}

/// The report's line on them, on average over some worlds.
pub(crate) fn summary(worlds: &[World]) -> Option<String> {
    let worlds: Vec<&World> = worlds.iter().filter(|w| on(w)).collect();
    if worlds.is_empty() {
        return None;
    }
    let mean = |f: &dyn Fn(&Tally) -> f64| worlds.iter().map(|w| f(&w.stats.public_works)).sum::<f64>() / worlds.len() as f64;
    let stands = |k: usize| worlds.iter().map(|w| year(w).standing[k]).sum::<u32>() as f64 / worlds.len() as f64;
    let kinds: Vec<String> = ["baths", "arenas", "forums", "great temples"]
        .iter()
        .enumerate()
        .map(|(k, name)| format!("{:.0} {name} ({:.0} begun, {:.0} finished)", stands(k), mean(&|t| t.begun[k] as f64), mean(&|t| t.finished[k] as f64)))
        .collect();
    Some(format!(
        "Public works: {} stand; {:.0} fell down and {:.0} were given up unfinished; {:.0} months of work for {:.0} food in wages, and patrons gave {:.0}. \
         {:.0} visits to the baths for {:.0} food at the door, and {:.0} months cold for want of water, {:.0} of wood and {:.0} of money. \
         {:.0} games before {:.0} people, {:.0} of them strangers, cost {:.0} food; {:.0} ended in riots with {:.0} dead, and {:.0} fell ill. \
         Merchants paid {:.0} coin for stalls. Temples took {:.0} in tithes and {:.0} from {:.0} pilgrims, and fed the hungry {:.0} times with {:.0}. {:.0} chests were broken open for {:.0}",
        kinds.join(", "), mean(&|t| t.ruined as f64), mean(&|t| t.abandoned as f64), mean(&|t| t.work), mean(&|t| t.wages), mean(&|t| t.given),
        mean(&|t| t.baths as f64), mean(&|t| t.entry), mean(&|t| t.cold[0] as f64), mean(&|t| t.cold[1] as f64), mean(&|t| t.cold[2] as f64),
        mean(&|t| t.games as f64), mean(&|t| t.crowd as f64), mean(&|t| t.strangers as f64), mean(&|t| t.fare), mean(&|t| t.riots as f64), mean(&|t| t.dead as f64), mean(&|t| t.caught as f64),
        mean(&|t| t.stalls), mean(&|t| t.tithes), mean(&|t| t.offerings), mean(&|t| t.pilgrims as f64), mean(&|t| t.fed as f64), mean(&|t| t.alms), mean(&|t| t.sacked as f64), mean(&|t| t.loot)
    ))
}

/// For the live view: `,"works":[[parcel, kind, percent standing, finished, months of food in the chest, who had it begun]]`, and nothing where there
/// are none.
pub(crate) fn shown(world: &World) -> String {
    if world.public_works.all.is_empty() {
        return String::new();
    }
    let each: Vec<String> = world.public_works.all.iter().map(|w| format!("[{},{},{:.0},{},{:.0},{}]", w.cell, w.kind as u8, 100.0 * w.state, w.done.is_some() as u8, worth(world, w), crate::chronicle::text(&world.sim(w.by).name))).collect();
    format!(",\"works\":[{}]", each.join(","))
}
