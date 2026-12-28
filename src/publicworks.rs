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

use crate::banking::{self, Holder};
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
use crate::pantheon;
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
use crate::worth;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// Work-months each takes, by `Kind`; a monument takes 36 and an aqueduct 40.
const WHOLE: [f32; KINDS] = [220.0, 360.0, 160.0, 500.0];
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
const IN_HAND: f32 = 10.0;
/// Monthly chance that a stranger to a work takes it up after its patron, or that a patron looks after one that stands.
const TAKES_UP: f32 = 0.1;
/// Months without a gift after which people no longer count on whoever had it begun.
const PATIENCE: u32 = 60;
/// What is left standing of a temple that is made over to another faith.
const HALLOWED: f32 = 0.7;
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
/// will do, and what spoils of the food in any chest.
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

    pub(crate) fn the(self) -> &'static str {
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
    /// When someone last put anything in its chest.
    gift: u32,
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
    /// Temples made over to another faith.
    pub hallowed: u32,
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

/// What someone has beyond what they and all who follow them live on, in months of food.
fn means(world: &World, id: SimId) -> f32 {
    let (food, coin) = patronage::spare_at_home(world, id);
    food + coin
}

/// What is in a chest, in months of food.
pub(crate) fn worth(world: &World, w: &Work) -> f32 {
    w.food + w.coin / trade::going(world, w.cell).grain.max(worth::least(world, 0.1))
}

/// How far a town has the good of one of these, 0 to 1.
pub(crate) fn serves(world: &World, cell: usize, kind: Kind) -> f32 {
    let there = world.public_works.all.iter().find(|w| w.cell == cell && w.kind == kind && w.done.is_some() && w.state >= HALF);
    there.map_or(0.0, |w| if kind == Kind::Baths { w.used } else { w.state })
}

/// A temple of `faith` that stands whole with nothing in its chest, for a test.
#[cfg(test)]
pub(crate) fn temple(world: &mut World, faith: u32, cell: usize, by: SimId) -> usize {
    let tribe = world.tribe.id;
    world.public_works.all.push(Work { kind: Kind::Temple, cell, tribe, faith, by, patron: Some(by), done: Some(0), state: 1.0, food: 0.0, coin: 0.0, used: 0.0, gift: world.month, last: None });
    world.public_works.all.len() - 1
}

/// Whether a people has one that is of use, and if it is a temple, one of the faith it holds.
fn any(world: &World, tribe: u32, kind: Kind) -> bool {
    if kind == Kind::Temple {
        return std::iter::once(&*world.tribe).chain(&world.tribes).find(|t| t.id == tribe).is_some_and(|t| gather(world, t) > 0.0);
    }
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

/// The same for a people with several gods: by the temple that means most to them.
pub(crate) fn gather(world: &World, tribe: &Tribe) -> f32 {
    pantheon::of_people(tribe).map(|(god, _)| crate::roles::regard(tribe, god) * gathers(world, tribe.id, god)).fold(0.0, f32::max)
}

/// Temples of a god who became one with another are the other's too.
pub(crate) fn renamed(world: &mut World, from: u32, into: u32) {
    world.public_works.all.iter_mut().filter(|w| w.faith == from).for_each(|w| w.faith = into);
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
    world.holdings_mut(id).starvation += TRAIN_FOOD * time;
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

/// A public work of a people on a parcel that isn't finished, or else one that has worn, if there is
/// one, and the months of work it still wants.
pub(crate) fn unfinished(world: &World, tribe: u32, cell: usize) -> Option<(usize, f32)> {
    if !on(world) {
        return None;
    }
    let all = &world.public_works.all;
    let here = |w: &Work| w.cell == cell && w.tribe == tribe;
    let i = all.iter().position(|w| here(w) && w.done.is_none()).or_else(|| all.iter().position(|w| here(w) && w.state < WORN))?;
    let w = &all[i];
    Some((i, (1.0 - w.state) * WHOLE[w.kind as usize]))
}

/// So much of a month's work by someone called up by the ruler goes into a public work of the
/// active tribe on a parcel, unpaid out of its chest (see `corvee`): one that isn't finished, else one
/// that isn't whole. Returns whether that made it whole, or nothing if there was nothing to do.
pub(crate) fn labour(world: &mut World, cell: usize, by: SimId, time: f32) -> Option<bool> {
    let tribe = world.tribe.id;
    let all = &world.public_works.all;
    let here = |w: &Work| w.cell == cell && w.tribe == tribe && w.state < 1.0;
    let i = all.iter().position(|w| here(w) && w.done.is_none()).or_else(|| all.iter().position(here))?;
    let whole = WHOLE[all[i].kind as usize] / tech::mason_pace(world, by);
    let w = &mut world.public_works.all[i];
    w.state = (w.state + time / whole).min(1.0);
    let (mended, finishes) = (w.state >= 1.0, w.state >= 1.0 && w.done.is_none());
    world.stats.public_works.work += time as f64;
    if finishes {
        finished(world, i);
    }
    Some(mended)
}

/// Someone gets so many months of food out of a chest: food as far as there is any, and coin for the rest. Returns both.
fn pay_out(world: &mut World, i: usize, to: SimId, sum: f32) -> (f32, f32) {
    let price = trade::going(world, world.public_works.all[i].cell).grain.max(worth::least(world, 0.1));
    let w = &mut world.public_works.all[i];
    let food = sum.min(w.food);
    let coin = ((sum - food) * price).min(w.coin).max(0.0);
    (w.food, w.coin) = (w.food - food, w.coin - coin);
    banking::move_marks(world, Holder::Temple(i), Holder::Person(to), coin, None);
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
        world.holdings_mut(whose).prestige += NAMED;
    }
    let tail = if first { ", the first anywhere" } else { "" };
    let alive = world.sim(whose).alive;
    if alive {
        crate::epithets::consider(world, whose, crate::epithets::Epithet::Builder);
    }
    let began = if whose != by || !alive { format!(", which {} had begun", person(by)) } else { String::new() };
    let what = match kind {
        Kind::Baths => "opened baths to the townspeople",
        Kind::Arena => "finished an arena",
        Kind::Forum => "had the market paved and colonnades put up around it, a forum",
        Kind::Temple => "finished a great temple",
    };
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else if kind == Kind::Temple { 2 } else { 1 }, tribe, format!("{} {what}{began}{tail}", if alive { format!("{} of the {}", person(whose), people(tribe)) } else { format!("The people of the {}", people(tribe)) }));
}

/// Someone puts so many months of food in a chest: in coin as far as they have any, and the rest from their store.
/// Returns what it came to.
pub(crate) fn put_in(world: &mut World, i: usize, id: SimId, sum: f32) -> (f32, f32) {
    let (has, _) = patronage::spare_at_home(world, id);
    let price = coin::price(world, id);
    let coin = guilds::minted(world, id).min(sum * price).max(0.0);
    let food = (sum - coin / price).clamp(0.0, has);
    banking::move_marks(world, Holder::Person(id), Holder::Temple(i), coin, None);
    let s = world.sim_mut(id);
    (s.coin, s.store) = (s.coin - coin, s.store - food);
    let w = &mut world.public_works.all[i];
    (w.coin, w.food, w.gift) = (w.coin + coin, w.food + food, world.month);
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
        if !patronage::free(world, id) || s.starvation > 0.0 || s.store + s.coin / coin::price(world, id) < least {
            return None;
        }
        let spare = means(world, id);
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
    let has = |kind: Kind| world.public_works.all.iter().any(|w| w.cell == cell && w.kind == kind && (kind != Kind::Temple || w.faith == s.faith || pantheon::on(world) && pantheon::theirs(tribe, w.faith)));
    let watered = world.cfg.civic && world.land.aqueduct[cell] >= 1.0;
    let sold = trade::on(world) && trade::is_market(world, cell);
    let trades = guilds::formal_led_by(world, id).is_some() || matches!(tribe.state.regime, Regime::Merchants);
    let faith = s.faith;
    let monument = world.cfg.belief && faith != belief::NO_FAITH && pantheon::theirs(tribe, faith) && tribe.cells.iter().any(|&c| world.land.monument[c].is_some_and(|m| m.faith == faith && m.raised));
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
    if world.public_works.all.iter().filter(here).any(|w| w.done.is_none() || w.tribe != tribe) {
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
        // What others built to their gods will do for one's own.
        if let Some(w) = world.public_works.all.iter_mut().find(|w| w.cell == cell && w.kind == kind) {
            let old = w.faith;
            (w.faith, w.patron, w.state, w.gift) = (faith, Some(id), w.state * HALLOWED, world.month);
            world.stats.public_works.hallowed += 1;
            belief::defiled(world, old, tribe);
            world.chronicle(ChronicleKind::Tribe, 2, tribe, format!("{} of the {} had a temple that others had built hallowed to their own faith", person(id), people(tribe)));
            return;
        }
        world.public_works.all.push(Work { kind, cell, tribe, faith, by: id, patron: Some(id), done: None, state: 0.0, food: 0.0, coin: 0.0, used: 0.0, gift: world.month, last: None });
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
    // Someone who is only laid up for a while keeps their name on it, but not if nothing comes of it for years.
    let stalled = !done && chest < 1.0 && world.month >= w.gift + PATIENCE;
    let mut patron = w.patron.filter(|&p| world.sim(p).alive && world.sim(p).tribe == tribe && world.sim(p).bond.is_none() && !stalled);
    if patron.is_none() {
        // Their eldest who can afford it, or anybody else who would have the name of having done it.
        let heir = world.sim(by).children.iter().copied().filter(|&c| fits(world, c) && means(world, c) >= MEANS / 2.0).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)));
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
    let spare = means(world, p);
    let sum = need.min(PUTS_IN * spare).min(MOST);
    if spare < 1.0 || sum < 0.1 {
        return;
    }
    let price = coin::price(world, p);
    let (coin, food) = put_in(world, i, p, sum);
    let gave = food + coin / price;
    world.holdings_mut(p).prestige += HONOURED * gave;
    reputation::spoken_of(world, tribe, p, None, (0.02 * gave).min(0.1));
}

/// The townspeople go to the baths.
fn bathe(world: &mut World, i: usize, t: usize, there: &[SimId]) {
    let (cell, was) = (world.public_works.all[i].cell, world.public_works.all[i].used);
    let poor_too = worth(world, &world.public_works.all[i]) >= ENDOWED;
    let pays = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.is_adult() && s.starvation <= 0.0 && (s.store >= PAYS || guilds::minted(world, id) >= ENTRY * coin::price(world, id))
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
                let coin = guilds::minted(world, id).min(ENTRY * price);
                let food = (ENTRY - coin / price).max(0.0).min(world.sim(id).store);
                banking::move_marks(world, Holder::Person(id), Holder::Temple(i), coin, None);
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
            banking::move_marks(world, Holder::House(house as usize), Holder::Temple(i), dues, None);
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
    let own = patronage::spare_at_home(world, host).0;
    let (food, _) = patronage::provide_from(world, t, host, own, fare);
    if food < 0.5 * fare {
        // Too little to be had for them: the host keeps what there was.
        world.holdings_mut(host).store += food;
        return;
    }
    world.public_works.all[i].last = Some(world.month);
    for &id in &crowd {
        let s = world.sim_mut(id);
        s.grievance = (s.grievance - CHEERS).max(0.0);
        s.starvation = (s.starvation - food / crowd.len() as f32).max(s.starvation.min(-1.0));
        s.grudges.iter_mut().filter(|g| g.against == host).for_each(|g| g.weight *= FORGIVES);
    }
    world.holdings_mut(host).prestige += RENOWN * crowd.len() as f32;
    reputation::spoken_of(world, tribe, host, None, 0.1);
    // The best of those who try their strength takes the prize.
    let best = crowd.iter().copied().max_by(|&a, &b| world.sim(a).t(Trait::Strength).total_cmp(&world.sim(b).t(Trait::Strength)).then(b.cmp(&a)));
    if let Some(best) = best {
        let won = guilds::settle(world, host, best, PRIZE * price);
        if won <= 0.0 {
            let prize = PRIZE.min(world.sim(host).store.max(0.0));
            world.holdings_mut(host).store -= prize;
            crate::household::put(world, best, prize);
        }
        world.holdings_mut(best).prestige += 1.0;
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
    (tally.riots, tally.dead) = (tally.riots + (fights >= 2 || dead > 0) as u32, tally.dead + dead);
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
            world.holdings_mut(id).store -= food;
            crate::household::put(world, keeper, food);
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
    let served = world.tribes[t].members.iter().any(|&m| world.sim(m).alive && specialists::is_priest(world.sim(m)) && world.sim(m).faith == faith);
    let has = worth(world, &world.public_works.all[i]);
    let asks = TITHE * ENOUGH / (ENOUGH + has);
    if served {
        for &id in there {
            let s = world.sim(id);
            let part = pantheon::share(s, faith);
            if part == 0.0 || s.store < 1.0 && s.coin < 1.0 || !patronage::free(world, id) || s.starvation > 0.0 {
                continue;
            }
            let gives = asks * world.sim(id).norms[culture::FAITH] * means(world, id) * part;
            if gives > 0.0 {
                let given = world.stats.public_works.given;
                let price = coin::price(world, id);
                let (coin, food) = put_in(world, i, id, gives);
                world.stats.public_works.given = given;
                world.stats.public_works.tithes += (food + coin / price) as f64;
                if crate::heresies::on(world) {
                    crate::heresies::given(world, tribe, faith, food + coin / price);
                }
            }
        }
    }
    let mut hungry: Vec<SimId> = there.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).starvation >= HUNGRY).collect();
    hungry.sort_by(|&a, &b| world.sim(b).starvation.total_cmp(&world.sim(a).starvation).then(a.cmp(&b)));
    buy_grain(world, i, there, ALMS * hungry.len() as f32);
    // More where the faith makes charity a duty (see `charity`).
    let mut left = (GIVES_OUT * crate::charity::temple(world, faith)).min(1.0) * world.public_works.all[i].food;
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
    (tally.fed, tally.alms) = (tally.fed + fed, tally.alms + (ALMS * fed as f32) as f64);
    if fed >= 10 && telling(world, 13, tribe) {
        world.chronicle(ChronicleKind::Tribe, 1, tribe, format!("The temple of the {} opened its stores and fed {fed} of the hungry", people(tribe)));
    }
}

/// A temple that has more coin than grain buys some for the hungry, of whoever in town has most to spare.
fn buy_grain(world: &mut World, i: usize, there: &[SimId], wanted: f32) {
    let w = &world.public_works.all[i];
    let short = wanted / GIVES_OUT - w.food;
    if short <= 0.0 || w.coin <= 0.0 {
        return;
    }
    let price = trade::going(world, w.cell).grain.max(worth::least(world, 0.1));
    let sells = |&id: &SimId| patronage::free(world, id) && guilds::takes_coin(world, id);
    let Some(seller) = there.iter().copied().filter(sells).max_by(|&a, &b| world.sim(a).store.total_cmp(&world.sim(b).store).then(b.cmp(&a))) else { return };
    let food = short.min(world.public_works.all[i].coin / price).min(patronage::spare_at_home(world, seller).0);
    if banking::on(world) {
        let (value, _) = banking::tender(world, Holder::Temple(i), Holder::Person(seller), seller, food * price);
        let food = value / price;
        world.holdings_mut(seller).store -= food;
        world.public_works.all[i].food += food;
        return;
    }
    let s = world.sim_mut(seller);
    (s.store, s.coin) = (s.store - food, s.coin + food * price);
    let w = &mut world.public_works.all[i];
    (w.food, w.coin) = (w.food + food, (w.coin - food * price).max(0.0));
}

/// The devout of other peoples who share the faith come to see a temple.
fn pilgrims(world: &mut World, i: usize, t: usize, camps: &[(usize, usize, Vec<SimId>)]) {
    let w = &world.public_works.all[i];
    let (cell, faith, home) = (w.cell, w.faith, world.tribes[t].id);
    let book = letters::read_out(world, faith);
    for (o, from, theirs) in camps {
        let tribe = &world.tribes[*o];
        let them = tribe.id;
        if *o == t || tribe.outcast.is_some() || !pantheon::theirs(tribe, faith) || *from == NO_CAMP || sieges::shut(world, *from) || world.relation(home, them) < 0.0 || !world.can_reach(*o, t) || camp::distance(world, *from, cell) > PILGRIMAGE {
            continue;
        }
        let devotion = tribe.customs[culture::FAITH] * pantheon::held(tribe, faith);
        if !world.public_works_rng.gen_bool((SETS_OUT * devotion * book).clamp(0.0, 1.0) as f64) {
            continue;
        }
        let able = |world: &World, id: SimId| world.sim(id).starvation <= 0.0 && patronage::free(world, id) && world.sim(id).store + world.sim(id).coin >= PAYS + OFFERING;
        let keen = |world: &World, id: SimId| world.sim(id).norms[culture::FAITH] * pantheon::share(world.sim(id), faith);
        let mut party: Vec<SimId> = theirs.iter().copied().filter(|&id| pantheon::share(world.sim(id), faith) > 0.0 && able(world, id)).collect();
        party.sort_by(|&a, &b| keen(world, b).total_cmp(&keen(world, a)).then(a.cmp(&b)));
        party.truncate(PARTY);
        // And someone who only wants to see it.
        if (2..PARTY).contains(&party.len()) && pantheon::on(world) {
            let other = theirs.iter().copied().find(|&id| pantheon::share(world.sim(id), faith) == 0.0 && able(world, id));
            party.extend(other.filter(|&id| pantheon::curious(world, id, faith)));
        }
        if party.len() < 2 {
            continue;
        }
        let (mut food, mut coin, mut each) = (0.0, 0.0, Vec::new());
        for &id in &party {
            let c = guilds::minted(world, id).min(OFFERING * coin::price(world, id));
            let f = if c > 0.0 { 0.0 } else { OFFERING.min((world.sim(id).store - PAYS).max(0.0)) };
            each.push((c, f));
            (coin, food) = (coin + c, food + f);
        }
        let mut purses = Vec::new();
        if banking::on(world) {
            for (&id, &(sum, _)) in party.iter().zip(&each) {
                let marks = banking::take(world, Holder::Person(id), sum, None);
                world.banking.road.add(marks.clone());
                world.holdings_mut(id).coin -= sum;
                purses.push((id, sum, marks));
            }
        }
        let passage = trade::escort_payment(world, (*o, t), (*from, cell), &party, (food, coin), Cargo::Gift);
        if !passage.went {
            world.banking.road = Default::default();
            for (id, sum, marks) in purses {
                banking::put(world, Holder::Person(id), marks);
                world.holdings_mut(id).coin += sum;
            }
            continue;
        }
        let banks = banking::on(world);
        let marks = std::mem::take(&mut world.banking.road);
        banking::put(world, Holder::Temple(i), marks);
        for (&id, (c, f)) in party.iter().zip(each) {
            let s = world.sim_mut(id);
            if !banks {
                s.coin -= c;
            }
            s.store = (s.store - f).max(0.0);
            s.prestige += 0.5;
            s.grievance = (s.grievance - CHEERS).max(0.0);
        }
        party.retain(|&id| world.sim(id).alive);
        let brought = (food * passage.kept, coin * passage.coin_kept);
        let worth = brought.0 + brought.1 / trade::going(world, cell).grain.max(worth::least(world, 0.1));
        let w = &mut world.public_works.all[i];
        (w.food, w.coin, w.last) = (w.food + brought.0, w.coin + brought.1, Some(world.month));
        guests_spend(world, cell, &party);
        pantheon::seen(world, &party, faith);
        world.shift_relation(home, them, FELLOWSHIP);
        reputation::talk(world, *o, t);
        let tally = &mut world.stats.public_works;
        let first = tally.pilgrims == 0;
        tally.pilgrims += party.len() as u32;
        tally.offerings += worth as f64;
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
        w.food *= 1.0 - SPOILS;
        w.state -= if done || w.state > CRACKS { CRACKS } else { 0.0 };
        // Nobody has put a stone on it for years, or everybody has gone.
        let deserted = urban::tier(world, cell) == Tier::Camp;
        let w = &world.public_works.all[i];
        if done && w.state >= RUBBLE || !done && !(deserted || w.state <= RUBBLE && w.patron.is_none()) {
            i += 1;
            continue;
        }
        // Whoever leads those who hold the place has what was in the chest, or else whoever digs it up.
        let finder = world.tribe_index(w.tribe).and_then(|t| {
            let t = &world.tribes[t];
            t.chief.into_iter().chain(t.members.iter().copied()).find(|&id| world.sim(id).alive && world.sim(id).is_adult())
        });
        banking::work_removed(world, i, finder);
        let w = world.public_works.all.remove(i);
        if let Some(id) = finder {
            let s = world.sim_mut(id);
            (s.store, s.coin) = (s.store + w.food, s.coin + w.coin);
        } else {
            world.stats.guilds.coin_buried += w.coin;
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

/// Raiders have the run of a town. `to` takes what is in its chests, up to `food_cap` months of
/// bulky food across all works on `cell` (coin weighs nothing), and some of it all is thrown down.
/// Returns food taken, coin taken, and whether a temple was robbed and of what faith.
pub(crate) fn robbed(world: &mut World, cell: usize, to: Option<SimId>, food_cap: Option<f32>) -> (f32, f32, Option<u32>) {
    if world.public_works.all.is_empty() {
        return (0.0, 0.0, None);
    }
    let (mut food_total, mut coin_total, mut temple, mut broken) = (0.0, 0.0, None, false);
    let mut left = food_cap;
    for i in 0..world.public_works.all.len() {
        if world.public_works.all[i].cell != cell {
            continue;
        }
        let coin_rate = trade::going(world, world.public_works.all[i].cell).grain.max(worth::least(world, 0.1));
        let w = &mut world.public_works.all[i];
        let want = LOOTED * w.food;
        let food = match &mut left {
            Some(rem) => {
                let got = want.min(*rem).max(0.0);
                *rem = (*rem - got).max(0.0);
                got
            }
            None => want,
        };
        let coin = LOOTED * w.coin;
        (w.food, w.coin, w.state) = (w.food - food, w.coin - coin, w.state * THROWN_DOWN);
        if w.kind == Kind::Temple && w.done.is_some() {
            temple = Some(w.faith);
        }
        if let Some(to) = to {
            banking::move_marks(world, Holder::Temple(i), Holder::Person(to), coin, Some(LOOTED));
            let s = world.sim_mut(to);
            (s.store, s.coin) = (s.store + food, s.coin + coin);
        } else {
            banking::remove(world, Holder::Temple(i), coin, Some(LOOTED));
        }
        let coin = if banking::on(world) { coin + banking::temple_sacked(world, i, to) } else { coin };
        let took = food + coin / coin_rate;
        food_total += food;
        coin_total += coin;
        let tally = &mut world.stats.public_works;
        (tally.sacked, tally.loot) = (tally.sacked + 1, tally.loot + took as f64);
        broken = true;
    }
    if broken {
        world.land.aqueduct[cell] *= THROWN_DOWN;
    }
    (food_total, coin_total, temple)
}

/// People of tribe `a` took a town of tribe `b`'s, taking at most `food_cap` months of bulky food
/// from its chests. Returns what they did there (to end a sentence with), food taken, and coin taken.
pub(crate) fn sacked_with(world: &mut World, a: usize, b: usize, cell: usize, party: &[SimId], food_cap: Option<f32>) -> (String, f32, f32) {
    let leader = party.iter().copied().find(|&id| world.sim(id).alive);
    let (food, coin, temple) = robbed(world, cell, leader, food_cap);
    let coin_rate = trade::going(world, cell).grain.max(worth::least(world, 0.1));
    let got = food + coin / coin_rate;
    let (us, them) = (world.tribes[a].id, world.tribes[b].id);
    if let Some(faith) = temple.filter(|&f| !pantheon::theirs(&world.tribes[a], f)) {
        world.shift_relation(us, them, -SACRILEGE);
        belief::defiled(world, faith, us);
    }
    let tail = match temple {
        _ if got < TREASURE => String::new(),
        Some(_) => format!(". They emptied the temple treasury of the {}", people(them)),
        None => format!(". They broke open the town chests of the {}", people(them)),
    };
    (tail, food, coin)
}

/// People of tribe `a` took a town of tribe `b`'s. What they did there, to end a sentence with.
pub(crate) fn sacked(world: &mut World, a: usize, b: usize, cell: usize, party: &[SimId]) -> String {
    sacked_with(world, a, b, cell, party, None).0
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
        treasure: all.iter().fold(0.0, |sum, w| sum + worth(world, w)),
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
        "Public works: {} stand; {:.0} fell down and {:.0} were given up unfinished, and {:.0} temples were made over to another faith; {:.0} months of work for {:.0} food in wages, and patrons gave {:.0}. \
         {:.0} visits to the baths for {:.0} food at the door, and {:.0} months cold for want of water, {:.0} of wood and {:.0} of money. \
         {:.0} games before {:.0} people, {:.0} of them strangers, cost {:.0} food; {:.0} ended in riots with {:.0} dead, and {:.0} fell ill. \
         Merchants paid {:.0} coin for stalls. Temples took {:.0} in tithes and {:.0} from {:.0} pilgrims, and fed the hungry {:.0} times with {:.0}. {:.0} chests were broken open for {:.0}",
        kinds.join(", "), mean(&|t| t.ruined as f64), mean(&|t| t.abandoned as f64), mean(&|t| t.hallowed as f64), mean(&|t| t.work), mean(&|t| t.wages), mean(&|t| t.given),
        mean(&|t| t.baths as f64), mean(&|t| t.entry), mean(&|t| t.cold[0] as f64), mean(&|t| t.cold[1] as f64), mean(&|t| t.cold[2] as f64),
        mean(&|t| t.games as f64), mean(&|t| t.crowd as f64), mean(&|t| t.strangers as f64), mean(&|t| t.fare), mean(&|t| t.riots as f64), mean(&|t| t.dead as f64), mean(&|t| t.caught as f64),
        worlds[0].coins(mean(&|t| t.stalls)), mean(&|t| t.tithes), mean(&|t| t.offerings), mean(&|t| t.pilgrims as f64), mean(&|t| t.fed as f64), mean(&|t| t.alms), mean(&|t| t.sacked as f64), mean(&|t| t.loot)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief::Monument;
    use crate::guilds::{Guild, GuildKind};
    use crate::specialists::Role;
    use crate::violence::Cause;
    use crate::world::Config;

    /// `tribes` peoples of `n` grown-ups each, every people living together in a town on its own land. Nobody has
    /// anything, knows anything or bears a grudge, and no tribe is active.
    fn peoples(n: u32, tribes: u32) -> World {
        let cfg = Config { public_works: true, advanced_tech: true, camps: true, urbanisation: true, founding_tribes: tribes, starting_population: n, ..Config::bare() };
        let mut w = World::new(cfg, 4);
        for t in 0..tribes as usize {
            let (id, cell) = (w.tribes[t].id, w.tribes[t].cells[0]);
            (w.land.owner[cell], w.land.tier[cell]) = (id, Tier::Town);
            w.tribes[t].chief = None;
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.age, s.camp, s.partner, s.mother, s.father, s.patron, s.sits_out, s.beaten_until) = (30 * 12, cell, None, None, None, None, false, 0);
                (s.knows, s.starvation, s.store, s.coin, s.grievance, s.prestige, s.sick, s.role) = (0, 0.0, 0.0, 0.0, 0.0, 0.0, None, None);
                s.wives.clear();
                s.children.clear();
                s.grudges.clear();
                Trait::ALL.into_iter().for_each(|x| s.traits.set(x, 50.0));
            }
        }
        w
    }

    /// One town of `n`, its parcel, and its people.
    fn town(n: u32) -> (World, usize, Vec<SimId>) {
        let w = peoples(n, 1);
        let (cell, m) = (w.tribes[0].cells[0], w.tribes[0].members.clone());
        (w, cell, m)
    }

    /// A finished, whole work of the first tribe's with nothing in the chest.
    fn standing(w: &mut World, kind: Kind, cell: usize, by: SimId) -> usize {
        let tribe = w.tribes[0].id;
        w.public_works.all.push(Work { kind, cell, tribe, faith: belief::NO_FAITH, by, patron: Some(by), done: Some(0), state: 1.0, food: 0.0, coin: 0.0, used: 0.0, gift: w.month, last: None });
        w.public_works.all.len() - 1
    }

    /// The same barely begun.
    fn begun(w: &mut World, kind: Kind, cell: usize, by: SimId) -> usize {
        let i = standing(w, kind, cell, by);
        (w.public_works.all[i].done, w.public_works.all[i].state) = (None, 0.2);
        i
    }

    fn stores(w: &World, ids: &[SimId]) -> f32 {
        ids.iter().map(|&id| w.sim(id).store).sum()
    }

    /// Everything a town might ask of its works.
    fn good_of(w: &World, cell: usize) -> (f32, f32, f64, f32, usize, f32, f32, f32) {
        (washed(w, cell), steam(w, cell), talk(w, cell), draw(w, cell), further(w, cell), levels(w, cell), watched(w, [cell, cell]), address(w, cell))
    }

    const NOTHING: (f32, f32, f64, f32, usize, f32, f32, f32) = (1.0, 1.0, 1.0, 0.0, 0, 1.0, 1.0, 1.0);

    /// A town where someone could have a work begun: the second is a mason, the first is rich.
    fn ready(traits: f32) -> (World, usize, Vec<SimId>) {
        let (mut w, cell, m) = town(8);
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Masonry]);
        w.sim_mut(m[0]).store = MEANS + 100.0;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, traits);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, traits);
        (w, cell, m)
    }

    fn months(w: &mut World, n: u32) {
        for _ in 0..n {
            month(w);
            w.month += 1;
        }
    }

    #[test]
    fn switched_off_nothing_is_begun_built_or_drawn_and_nothing_counts() {
        let (mut w, cell, m) = ready(100.0);
        w.cfg.public_works = false;
        let before = w.public_works_rng.clone();
        months(&mut w, 1000);
        assert!(w.public_works.all.is_empty() && w.stats.public_works == Tally::default() && year(&w) == Year::default());
        w.activate(0);
        assert_eq!(build(&mut w, m[2], 1.0), 0.0);
        w.activate(0);
        assert_eq!(w.public_works_rng, before);
        let tribe = w.tribes[0].id;
        assert_eq!(good_of(&w, cell), NOTHING);
        assert_eq!((meet(&w, tribe), holy(&w, tribe), gathers(&w, tribe, 1)), (0.0, 0.0, 0.0));
        assert!(shown(&w).is_empty() && summary(std::slice::from_ref(&w)).is_none());
        assert!(!Config::bare().public_works && !Config::default().plain().public_works && Config::default().public_works);
    }

    #[test]
    fn a_town_without_any_works_gets_nothing_from_them() {
        let (w, cell, _) = town(6);
        let tribe = w.tribes[0].id;
        assert_eq!(good_of(&w, cell), NOTHING);
        assert_eq!((meet(&w, tribe), holy(&w, tribe), gathers(&w, tribe, 1)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn what_is_unfinished_or_half_in_ruin_is_no_use_to_anybody() {
        let (mut w, cell, m) = town(6);
        let tribe = w.tribes[0].id;
        for kind in Kind::ALL {
            let i = standing(&mut w, kind, cell, m[0]);
            (w.public_works.all[i].used, w.public_works.all[i].faith) = (1.0, 1);
        }
        assert_ne!(good_of(&w, cell), NOTHING);
        for (done, state) in [(None, 1.0), (Some(0), HALF - 0.01)] {
            w.public_works.all.iter_mut().for_each(|x| (x.done, x.state) = (done, state));
            assert_eq!(good_of(&w, cell), NOTHING);
            assert_eq!((meet(&w, tribe), holy(&w, tribe), gathers(&w, tribe, 1)), (0.0, 0.0, 0.0));
        }
    }

    #[test]
    fn a_rich_and_driven_person_in_a_town_with_a_mason_has_something_begun() {
        let (mut w, cell, m) = ready(100.0);
        months(&mut w, 200);
        let x = &w.public_works.all[0];
        assert_eq!((x.cell, x.by, x.kind, x.tribe), (cell, m[0], Kind::Arena, w.tribes[0].id));
        assert_eq!(w.stats.public_works.begun.iter().sum::<u32>(), 1, "one thing at a time");
        assert!(w.chronicle.iter().any(|e| e.text.contains("had an arena begun at their own cost")));
    }

    #[test]
    fn nobody_begins_anything_without_a_mason_a_town_or_the_means() {
        for lacks in 0..3 {
            let (mut w, cell, m) = ready(100.0);
            match lacks {
                0 => w.sim_mut(m[1]).knows = 0,
                1 => w.land.tier[cell] = Tier::Village,
                // The chief needs no other standing, only enough put by.
                _ => (w.tribes[0].chief, w.sim_mut(m[0]).store) = (Some(m[0]), MEANS - 1.0),
            }
            let before = w.public_works_rng.clone();
            months(&mut w, 2000);
            assert!(w.public_works.all.is_empty(), "{lacks}");
            assert_eq!(w.public_works_rng, before, "{lacks}");
        }
    }

    #[test]
    fn what_someone_would_have_built_follows_their_nature_and_what_the_town_has() {
        let (mut w, cell, m) = town(8);
        let tastes_of = |w: &mut World, ambition: f32, generosity: f32| {
            w.sim_mut(m[0]).traits.set(Trait::Ambition, ambition);
            w.sim_mut(m[0]).traits.set(Trait::Generosity, generosity);
            tastes(w, 0, cell, &m, m[0])
        };
        // A town with no aqueduct, no market and no monument only ever thinks of an arena.
        let bare = tastes_of(&mut w, 50.0, 50.0);
        assert!(bare[1] > 0.0 && bare[0] == 0.0 && bare[2] == 0.0 && bare[3] == 0.0, "{bare:?}");
        assert!(tastes_of(&mut w, 90.0, 50.0)[1] > bare[1]);

        (w.cfg.civic, w.land.aqueduct[cell]) = (true, 1.0);
        let meek = tastes_of(&mut w, 50.0, 10.0)[0];
        assert!(meek > 0.0 && tastes_of(&mut w, 50.0, 90.0)[0] > meek);
        w.land.aqueduct[cell] = 0.5;
        assert_eq!(tastes_of(&mut w, 50.0, 50.0)[0], 0.0, "half an aqueduct brings no water");

        w.cfg.trade = true;
        assert!(tastes_of(&mut w, 50.0, 50.0)[2] > 0.0);

        (w.cfg.belief, w.tribes[0].faith) = (true, 1);
        w.sim_mut(m[0]).faith = 1;
        w.sim_mut(m[0]).norms[culture::FAITH] = 0.9;
        assert_eq!(tastes_of(&mut w, 50.0, 50.0)[3], 0.0, "no monument yet");
        w.land.monument[cell] = Some(Monument { faith: 1, progress: 0.5, raised: false });
        assert_eq!(tastes_of(&mut w, 50.0, 50.0)[3], 0.0, "nor a finished one");
        w.land.monument[cell] = Some(Monument { faith: 1, progress: 1.0, raised: true });
        assert!(tastes_of(&mut w, 50.0, 50.0)[3] > 0.0);
        w.sim_mut(m[0]).faith = 2;
        assert_eq!(tastes_of(&mut w, 50.0, 50.0)[3], 0.0, "not of their faith");

        // What stands already is not wanted again.
        standing(&mut w, Kind::Arena, cell, m[0]);
        assert_eq!(tastes_of(&mut w, 50.0, 50.0)[1], 0.0);
    }

    #[test]
    fn work_goes_on_only_while_there_is_something_in_the_chest() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        w.activate(0);
        assert_eq!(build(&mut w, m[2], 1.0), 0.0);
        w.public_works.all[i].food = 0.2;
        let time = build(&mut w, m[2], 1.0);
        assert!(time > 0.0 && time <= 0.2 / WAGE + 1e-5 && w.public_works.all[i].state > 0.2);
        assert_eq!(build(&mut w, m[3], 1.0), 0.0, "it is spent");
        assert!(w.public_works.all[i].food >= 0.0);
    }

    #[test]
    fn wages_come_out_of_the_chest_in_food_first_and_then_coin() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        (w.public_works.all[i].food, w.public_works.all[i].coin) = (0.05, 5.0);
        w.sim_mut(m[2]).starvation = -1.0;
        w.activate(0);
        let time = build(&mut w, m[2], 1.0);
        let (s, x) = (w.sim(m[2]), &w.public_works.all[i]);
        assert!(time > 0.0);
        assert!((s.store - 0.05).abs() < 1e-5 && x.food == 0.0, "food goes first");
        assert!((s.store + s.coin - WAGE * time).abs() < 1e-4 && (s.coin + x.coin - 5.0).abs() < 1e-4);
        assert!((w.stats.public_works.wages - (WAGE * time) as f64).abs() < 1e-5 && w.stats.public_works.work > 0.0);
    }

    #[test]
    fn food_and_coin_only_change_hands_between_giver_chest_and_worker() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        (w.cfg.guilds, w.cfg.trade) = (true, true);
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Coinage]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (20.0, 3.0);
        w.activate(0);
        let (coin, food) = put_in(&mut w, i, m[0], 8.0);
        assert!((coin - 3.0).abs() < 1e-4 && (food - 5.0).abs() < 1e-4, "coin as far as it goes: {coin} {food}");
        let total = |w: &World| stores(w, &m) + m.iter().map(|&x| w.sim(x).coin).sum::<f32>() + w.public_works.all[i].food + w.public_works.all[i].coin;
        assert!((total(&w) - 23.0).abs() < 1e-3);
        assert!((w.stats.public_works.given - 8.0).abs() < 1e-4);
        w.sim_mut(m[2]).starvation = -1.0;
        assert!(build(&mut w, m[2], 1.0) > 0.0);
        assert!((total(&w) - 23.0).abs() < 1e-3);
    }

    #[test]
    fn a_hungry_worker_eats_their_wage_and_one_too_weak_does_not_work() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        w.public_works.all[i].food = 10.0;
        w.sim_mut(m[2]).starvation = TOO_WEAK + 0.01;
        w.sim_mut(m[3]).starvation = TOO_WEAK - 0.1;
        w.activate(0);
        assert_eq!(build(&mut w, m[2], 1.0), 0.0);
        let time = build(&mut w, m[3], 1.0);
        let (s, wage) = (w.sim(m[3]), WAGE * time);
        assert!(time > 0.0 && s.starvation < TOO_WEAK - 0.1, "fed by it: {}", s.starvation);
        let eaten = wage - s.store;
        assert!(eaten > 0.0 && (s.starvation - (TOO_WEAK - 0.1 + TRAIN_FOOD * time - eaten)).abs() < 1e-4);
        assert!((w.public_works.all[i].food + wage - 10.0).abs() < 1e-4);
    }

    #[test]
    fn finishing_a_work_gives_its_patron_a_name_and_a_line_in_the_chronicle() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Arena, cell, m[0]);
        (w.public_works.all[i].state, w.public_works.all[i].food) = (0.999, 10.0);
        w.sim_mut(m[2]).starvation = -1.0;
        w.activate(0);
        assert!(build(&mut w, m[2], 1.0) > 0.0);
        let x = &w.public_works.all[i];
        assert_eq!((x.state, x.done), (1.0, Some(w.month)));
        assert_eq!(w.stats.public_works.finished, [0, 1, 0, 0]);
        assert_eq!(w.sim(m[0]).prestige, NAMED);
        let text = &w.chronicle.last().unwrap().text;
        assert!(text.contains("finished an arena") && text.contains("the first anywhere"), "{text}");
    }

    #[test]
    fn what_stands_is_mended_only_once_it_is_worn() {
        let (mut w, cell, m) = town(6);
        let i = standing(&mut w, Kind::Forum, cell, m[0]);
        w.public_works.all[i].food = 10.0;
        w.sim_mut(m[2]).starvation = -1.0;
        w.activate(0);
        w.public_works.all[i].state = WORN + 0.01;
        assert_eq!(build(&mut w, m[2], 1.0), 0.0);
        w.public_works.all[i].state = WORN - 0.1;
        assert!(build(&mut w, m[2], 1.0) > 0.0 && w.public_works.all[i].state > WORN - 0.1);
    }

    #[test]
    fn an_heir_takes_up_what_a_dead_patron_left() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        w.sim_mut(m[0]).alive = false;
        w.sim_mut(m[0]).children = vec![m[2], m[3]];
        (w.sim_mut(m[2]).age, w.sim_mut(m[3]).age) = (25 * 12, 35 * 12);
        (w.sim_mut(m[2]).store, w.sim_mut(m[3]).store) = (MEANS + 20.0, MEANS + 20.0);
        fund(&mut w, i, 0, &m);
        assert_eq!(w.public_works.all[i].patron, Some(m[3]), "the eldest who can");
        assert!(w.public_works.all[i].food > 0.0, "and they see to it");
        assert_eq!(w.public_works.all[i].by, m[0]);
    }

    #[test]
    fn some_other_rich_person_takes_up_a_work_whose_patron_left_no_heir() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        w.sim_mut(m[0]).alive = false;
        w.sim_mut(m[1]).store = MEANS + 100.0;
        for _ in 0..1000 {
            fund(&mut w, i, 0, &m);
        }
        assert_eq!(w.public_works.all[i].patron, Some(m[1]));
        assert!(w.public_works.all[i].food > 0.0 && w.sim(m[1]).prestige > 0.0);
    }

    #[test]
    fn an_unfinished_work_in_a_deserted_place_is_given_up() {
        let (mut w, cell, m) = town(6);
        w.tribes[0].chief = Some(m[1]);
        let i = begun(&mut w, Kind::Forum, cell, m[0]);
        (w.public_works.all[i].food, w.public_works.all[i].coin) = (3.0, 2.0);
        weather(&mut w);
        assert_eq!(w.public_works.all.len(), 1, "not while people live there");
        w.land.tier[cell] = Tier::Camp;
        weather(&mut w);
        assert!(w.public_works.all.is_empty());
        assert_eq!((w.stats.public_works.abandoned, w.stats.public_works.ruined), (1, 0));
        let left = 3.0 * (1.0 - SPOILS) * (1.0 - SPOILS);
        assert!((w.sim(m[1]).store - left).abs() < 1e-4 && w.sim(m[1]).coin == 2.0, "the chief has what was in the chest");
    }

    #[test]
    fn what_nobody_mends_falls_to_ruin_and_is_told_of() {
        let (mut w, cell, m) = town(6);
        w.tribes[0].chief = Some(m[1]);
        let i = standing(&mut w, Kind::Arena, cell, m[0]);
        weather(&mut w);
        assert!((w.public_works.all[i].state - (1.0 - CRACKS)).abs() < 1e-5);
        w.public_works.all[i].food = 4.0;
        w.public_works.all[i].state = RUBBLE + 0.5 * CRACKS;
        weather(&mut w);
        assert!(w.public_works.all.is_empty());
        assert_eq!(w.stats.public_works.ruined, 1);
        assert!((w.sim(m[1]).store - 4.0 * (1.0 - SPOILS)).abs() < 1e-4);
        assert!(w.chronicle.last().unwrap().text.contains("nothing was left of it but rubble"));
    }

    #[test]
    fn whoever_takes_the_land_takes_the_works_on_it() {
        let (mut w, cell, m) = {
            let w = peoples(6, 2);
            let (cell, m) = (w.tribes[0].cells[0], w.tribes[0].members.clone());
            (w, cell, m)
        };
        let i = standing(&mut w, Kind::Forum, cell, m[0]);
        let other = w.tribes[1].id;
        w.land.owner[cell] = other;
        weather(&mut w);
        let x = &w.public_works.all[i];
        assert_eq!((x.tribe, x.patron, x.used), (other, None, 0.0));
    }

    #[test]
    fn a_shaking_of_the_ground_throws_down_only_what_stands_there() {
        let (mut w, cell, m) = town(6);
        let here = standing(&mut w, Kind::Forum, cell, m[0]);
        let there = standing(&mut w, Kind::Arena, cell + 1, m[0]);
        struck(&mut w, cell, 0.25);
        assert_eq!((w.public_works.all[here].state, w.public_works.all[there].state), (0.75, 1.0));
        struck(&mut w, cell, 3.0);
        assert_eq!(w.public_works.all[here].state, 0.0);
        struck(&mut w, cell + 1, -1.0);
        assert_eq!(w.public_works.all[there].state, 1.0);
    }

    #[test]
    fn those_who_take_a_town_carry_off_most_of_its_chests() {
        let mut w = peoples(6, 2);
        let (cell, them, us) = (w.tribes[1].cells[0], w.tribes[1].members.clone(), w.tribes[0].members.clone());
        let i = standing(&mut w, Kind::Forum, cell, them[0]);
        w.public_works.all[i].tribe = w.tribes[1].id;
        (w.public_works.all[i].food, w.public_works.all[i].coin) = (20.0, 10.0);
        w.land.aqueduct[cell] = 1.0;
        w.sim_mut(us[0]).alive = false;
        let text = sacked(&mut w, 0, 1, cell, &us);
        let x = &w.public_works.all[i];
        assert!((x.food - 20.0 * (1.0 - LOOTED)).abs() < 1e-3 && (x.coin - 10.0 * (1.0 - LOOTED)).abs() < 1e-3);
        assert_eq!((x.state, w.land.aqueduct[cell]), (THROWN_DOWN, THROWN_DOWN));
        let leader = w.sim(us[1]);
        assert!((leader.store - 20.0 * LOOTED).abs() < 1e-3 && (leader.coin - 10.0 * LOOTED).abs() < 1e-3);
        assert_eq!(w.stats.public_works.sacked, 1);
        assert!((w.stats.public_works.loot - (30.0 * LOOTED) as f64).abs() < 1e-3);
        assert!(text.contains("broke open the town chests"), "{text}");
        assert_eq!(w.relation(w.tribes[0].id, w.tribes[1].id), 0.0);
    }

    #[test]
    fn robbing_the_temple_of_another_faith_sours_relations() {
        for (their_faith, sours) in [(1, false), (2, true)] {
            let mut w = peoples(6, 2);
            w.cfg.belief = true;
            (w.tribes[0].faith, w.tribes[1].faith) = (1, their_faith);
            let (cell, them, us) = (w.tribes[1].cells[0], w.tribes[1].members.clone(), w.tribes[0].members.clone());
            let i = standing(&mut w, Kind::Temple, cell, them[0]);
            (w.public_works.all[i].tribe, w.public_works.all[i].faith, w.public_works.all[i].food) = (w.tribes[1].id, their_faith, 2.0 * TREASURE / LOOTED);
            let text = sacked(&mut w, 0, 1, cell, &us);
            assert!(text.contains("temple treasury"), "{text}");
            let relation = w.relation(w.tribes[0].id, w.tribes[1].id);
            assert_eq!(relation, if sours { -SACRILEGE } else { 0.0 });
            assert_eq!(w.holy_wrath.contains_key(&(their_faith, w.tribes[0].id)), sours);
        }
    }

    #[test]
    fn a_poor_chest_is_not_worth_speaking_of() {
        let (mut w, cell, m) = town(6);
        let i = standing(&mut w, Kind::Forum, cell, m[0]);
        w.public_works.all[i].food = 1.0;
        assert!(sacked(&mut w, 0, 0, cell, &m).is_empty());
    }

    #[test]
    fn a_town_with_two_works_loses_no_more_of_its_aqueduct_than_one_with_one() {
        let (mut w, cell, m) = town(6);
        standing(&mut w, Kind::Forum, cell, m[0]);
        standing(&mut w, Kind::Arena, cell, m[0]);
        w.land.aqueduct[cell] = 1.0;
        robbed(&mut w, cell, None, None);
        assert_eq!(w.land.aqueduct[cell], THROWN_DOWN);
    }

    #[test]
    fn robbed_caps_food_and_conserves_surplus() {
        let mut w = peoples(6, 2);
        let (cell, them, us) = (w.tribes[1].cells[0], w.tribes[1].members.clone(), w.tribes[0].members.clone());
        let i = standing(&mut w, Kind::Temple, cell, them[0]);
        let j = standing(&mut w, Kind::Forum, cell, them[0]);
        (w.public_works.all[i].tribe, w.public_works.all[i].food, w.public_works.all[i].coin) = (w.tribes[1].id, 100.0, 20.0);
        (w.public_works.all[j].tribe, w.public_works.all[j].food, w.public_works.all[j].coin) = (w.tribes[1].id, 100.0, 10.0);
        let food_before = w.public_works.all[i].food + w.public_works.all[j].food;
        let coin_before = w.public_works.all[i].coin + w.public_works.all[j].coin;
        let (food, coin, temple) = robbed(&mut w, cell, Some(us[0]), Some(15.0));
        let food_left = w.public_works.all[i].food + w.public_works.all[j].food;
        let coin_left = w.public_works.all[i].coin + w.public_works.all[j].coin;
        assert!((food - 15.0).abs() < 1e-4, "food capped at 15: {food}");
        assert!((food_left - (food_before - 15.0)).abs() < 1e-4, "surplus stays in chests");
        assert!((coin - coin_before * LOOTED).abs() < 1e-4, "coin is weightless");
        assert!((coin_left - coin_before * (1.0 - LOOTED)).abs() < 1e-4);
        assert!(temple.is_some());
        let rate = trade::going(&w, cell).grain.max(worth::least(&w, 0.1));
        assert!((w.stats.public_works.loot - (food + coin / rate) as f64).abs() < 1e-3, "loot matches what was actually taken");
    }

    /// A town with baths, water in the aqueduct, and everybody with enough to pay at the door.
    fn bathing() -> (World, usize, Vec<SimId>, usize) {
        let (mut w, cell, m) = town(10);
        (w.cfg.civic, w.land.aqueduct[cell]) = (true, 1.0);
        let i = standing(&mut w, Kind::Baths, cell, m[0]);
        for &id in &m {
            (w.sim_mut(id).store, w.sim_mut(id).grievance) = (PAYS + 1.0, 0.5);
        }
        w.public_works.all[i].food = ENDOWED;
        (w, cell, m, i)
    }

    #[test]
    fn baths_are_used_and_leave_less_filth_to_fall_ill_of() {
        let (mut w, cell, m, i) = bathing();
        w.land.filth[cell] = 10.0;
        let (filth, total) = (urban::effective_filth(&w, cell), stores(&w, &m) + w.public_works.all[i].food);
        bathe(&mut w, i, 0, &m);
        assert_eq!((w.public_works.all[i].used, w.stats.public_works.baths), (1.0, 10));
        assert!((urban::effective_filth(&w, cell) / filth - (1.0 - WASHED)).abs() < 1e-5);
        assert!((steam(&w, cell) - (1.0 + STEAM)).abs() < 1e-5 && talk(&w, cell) > 1.0 && address(&w, cell) > 1.0);
        assert!(m.iter().all(|&x| w.sim(x).grievance < 0.5));
        assert!((w.stats.public_works.entry - (10.0 * ENTRY) as f64).abs() < 1e-5);
        // The entry goes into the chest and the attendants' food comes out of it.
        assert!((stores(&w, &m) + w.public_works.all[i].food - total).abs() < 1e-4);
    }

    #[test]
    fn the_poor_get_into_baths_that_are_well_enough_endowed() {
        for (chest, visits) in [(ENDOWED, 10), (ENDOWED - 0.5, 9)] {
            let (mut w, _, m, i) = bathing();
            w.sim_mut(m[2]).store = 0.0;
            w.public_works.all[i].food = chest;
            bathe(&mut w, i, 0, &m);
            assert_eq!(w.stats.public_works.baths, visits);
        }
    }

    #[test]
    fn baths_go_cold_without_water_wood_or_money() {
        for why in 0..3 {
            let (mut w, cell, m, i) = bathing();
            bathe(&mut w, i, 0, &m);
            assert!(w.public_works.all[i].used > 0.0);
            match why {
                0 => w.land.aqueduct[cell] = 0.0,
                1 => {
                    let mut rng = w.public_works_rng.clone();
                    w.land.stock_wild(&mut rng);
                    w.land.wild.as_mut().unwrap().stock.iter_mut().for_each(|s| *s = [0.0; crate::wild::SOURCES]);
                }
                // One who can still pay at the door, and not enough for the attendants.
                _ => {
                    m.iter().for_each(|&x| w.sim_mut(x).store = 0.0);
                    w.sim_mut(m[0]).store = PAYS;
                    w.public_works.all[i].food = 0.0;
                }
            }
            bathe(&mut w, i, 0, &m);
            let mut cold = [0; 3];
            cold[why] = 1;
            assert_eq!(w.stats.public_works.cold, cold);
            assert_eq!(w.public_works.all[i].used, 0.0);
            assert_eq!(washed(&w, cell), 1.0);
            assert!(w.chronicle.last().unwrap().text.contains(["no water", "firewood", "nobody to pay"][why]));
        }
    }

    #[test]
    fn baths_nobody_can_pay_for_go_cold_for_want_of_money() {
        let (mut w, _, m, i) = bathing();
        m.iter().for_each(|&x| w.sim_mut(x).store = 0.0);
        w.public_works.all[i].food = 0.0;
        bathe(&mut w, i, 0, &m);
        assert_eq!(w.stats.public_works.cold, [0, 0, 1]);
    }

    /// A town of forty with an arena, whose first member has plenty and means to be seen, all of them sore.
    fn arena(seed: u64) -> (World, usize, Vec<SimId>, usize) {
        let (mut w, cell, m) = town(40);
        w.public_works_rng = rand::SeedableRng::seed_from_u64(seed);
        let i = standing(&mut w, Kind::Arena, cell, m[0]);
        w.sim_mut(m[0]).store = 100.0;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        for &id in &m[1..] {
            w.sim_mut(id).traits.set(Trait::Ambition, 0.0);
            (w.sim_mut(id).grievance, w.sim_mut(id).starvation) = (0.5, 0.1);
        }
        (w, cell, m, i)
    }

    /// Months go by until there are games.
    fn until_games(w: &mut World, i: usize, there: &[SimId]) {
        let camps = camp::all_camps(w);
        let had = w.stats.public_works.games;
        for _ in 0..2000 {
            games(w, i, 0, there, &camps);
            if w.stats.public_works.games > had {
                return;
            }
            w.month += 1;
        }
        panic!("no games");
    }

    #[test]
    fn games_cost_the_host_food_and_cheer_the_crowd() {
        let (mut w, _, m, i) = arena(1);
        until_games(&mut w, i, &m);
        let t = w.stats.public_works.clone();
        assert_eq!((t.games, t.crowd, t.strangers), (1, 39, 0));
        let fare = FARE * 39.0;
        assert!((w.sim(m[0]).store - (100.0 - fare - PRIZE)).abs() < 1e-3, "{}", w.sim(m[0]).store);
        assert!((stores(&w, &m[1..]) - PRIZE).abs() < 1e-3, "the winner has the prize");
        assert!(m[1..].iter().all(|&x| (w.sim(x).grievance - (0.5 - CHEERS)).abs() < 1e-5 && w.sim(x).starvation < 0.1));
        assert!((w.sim(m[0]).prestige - RENOWN * 39.0).abs() < 1e-3);
        assert!(w.chronicle.iter().any(|e| e.text.contains("gave games in the arena") && e.text.contains("a crowd of 39")));
    }

    #[test]
    fn there_are_no_games_without_a_crowd_or_a_host_with_food() {
        for lacks in 0..2 {
            let (mut w, _, m, i) = arena(2);
            let there = if lacks == 0 { m[..CROWD].to_vec() } else { m.clone() };
            if lacks == 1 {
                w.sim_mut(m[0]).store = HOST - 1.0;
            }
            let camps = camp::all_camps(&w);
            for _ in 0..1000 {
                games(&mut w, i, 0, &there, &camps);
                w.month += 1;
            }
            assert_eq!(w.stats.public_works.games, 0, "{lacks}");
        }
    }

    #[test]
    fn games_are_given_at_most_once_in_twelve_months() {
        let (mut w, _, m, i) = arena(3);
        let camps = camp::all_camps(&w);
        let mut held = Vec::new();
        for _ in 0..2000 {
            w.sim_mut(m[0]).store = 100.0;
            let had = w.stats.public_works.games;
            games(&mut w, i, 0, &m, &camps);
            if w.stats.public_works.games > had {
                held.push(w.month);
            }
            w.month += 1;
        }
        assert!(held.len() > 3, "{held:?}");
        assert!(held.windows(2).all(|x| x[1] - x[0] >= BETWEEN), "{held:?}");
    }

    #[test]
    fn old_scores_can_end_games_in_a_riot() {
        let (mut peaceful, mut fought) = (0, 0);
        for seed in 0..40 {
            for grudges in [false, true] {
                let (mut w, _, m, _) = arena(seed);
                w.tribes[0].customs[culture::FEROCITY] = 1.0;
                if grudges {
                    for k in 1..9 {
                        let against = m[k + 10];
                        w.sim_mut(m[k]).grudges.push(Grudge { against, weight: 1.0, cause: Cause::Beaten, feud: None });
                    }
                }
                let (fights, _) = riot(&mut w, 0, &m);
                assert!(fights <= FIGHTS);
                if grudges {
                    fought += fights;
                } else {
                    peaceful += fights;
                }
            }
        }
        assert!(peaceful == 0 && fought > 20, "{peaceful} {fought}");
    }

    /// The last ten live in a second camp next door, and can walk over to the games.
    fn with_a_second_camp(seed: u64) -> (World, Vec<SimId>, Vec<SimId>, usize) {
        let (mut w, cell, m, i) = arena(seed);
        let next = (0..w.land.len()).find(|&c| c != cell && camp::distance(&w, cell, c) == 1).unwrap();
        m[30..].iter().for_each(|&x| (w.sim_mut(x).camp, w.sim_mut(x).starvation) = (next, 0.0));
        (w, m[..30].to_vec(), m[30..].to_vec(), i)
    }

    #[test]
    fn people_from_other_camps_come_to_games_as_well() {
        let came = (0..20).any(|seed| {
            let (mut w, there, _, i) = with_a_second_camp(seed);
            until_games(&mut w, i, &there);
            w.stats.public_works.crowd > 29 && w.stats.public_works.strangers > 0
        });
        assert!(came);
    }

    #[test]
    fn everybody_from_elsewhere_in_the_crowd_counts_as_a_stranger() {
        for seed in 0..20 {
            let (mut w, there, _, i) = with_a_second_camp(seed);
            until_games(&mut w, i, &there);
            let t = &w.stats.public_works;
            assert_eq!(t.strangers as u64, t.crowd - (there.len() as u64 - 1), "{seed}");
        }
    }

    #[test]
    fn food_bought_for_games_is_counted_once() {
        let (mut w, _, m, i) = arena(5);
        (w.cfg.guilds, w.cfg.trade) = (true, true);
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Coinage]);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (0.0, 100.0);
        w.sim_mut(m[1]).store = 100.0;
        until_games(&mut w, i, &m);
        assert!(w.stats.public_works.fare <= (FARE * 40.0) as f64 + 1e-3, "{}", w.stats.public_works.fare);
    }

    /// A town with a temple of the first faith: everybody holds to it, and the second is its priest.
    fn temple() -> (World, usize, Vec<SimId>, usize) {
        let (mut w, cell, m) = town(8);
        w.cfg.belief = true;
        w.tribes[0].faith = 1;
        let i = standing(&mut w, Kind::Temple, cell, m[0]);
        w.public_works.all[i].faith = 1;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.faith, s.store) = (1, 30.0);
            s.norms[culture::FAITH] = 1.0;
        }
        w.sim_mut(m[1]).role = Some(Role::Priest);
        (w, cell, m, i)
    }

    #[test]
    fn a_temple_takes_tithes_only_where_a_priest_serves_it() {
        for served in [false, true] {
            let (mut w, _, m, i) = temple();
            if !served {
                w.sim_mut(m[1]).role = None;
            }
            let had = stores(&w, &m);
            tithes(&mut w, i, 0, &m);
            let (chest, t) = (w.public_works.all[i].food, &w.stats.public_works);
            assert_eq!(chest > 0.0, served);
            assert!((had - stores(&w, &m) - chest).abs() < 1e-3 && (t.tithes - chest as f64).abs() < 1e-3);
            assert_eq!(t.given, 0.0, "a tithe is no patron's gift");
        }
    }

    #[test]
    fn a_temple_feeds_the_hungry_of_the_town_out_of_its_stores() {
        let (mut w, _, m, i) = temple();
        w.public_works.all[i].food = 40.0;
        for &id in &m[4..] {
            (w.sim_mut(id).starvation, w.sim_mut(id).grievance, w.sim_mut(id).store) = (HUNGRY + 0.5, 0.5, 0.0);
        }
        w.sim_mut(m[1]).role = None;
        tithes(&mut w, i, 0, &m);
        assert_eq!((w.stats.public_works.fed, m.iter().filter(|&&x| w.sim(x).starvation > HUNGRY + 0.4).count()), (4, 0));
        assert!(m[4..].iter().all(|&x| (w.sim(x).starvation - (HUNGRY + 0.5 - ALMS)).abs() < 1e-5 && w.sim(x).grievance < 0.5));
        assert!((w.public_works.all[i].food - (40.0 - 4.0 * ALMS)).abs() < 1e-4);
    }

    /// Two peoples of one faith, the first with a temple, and the second devout.
    fn pilgrimage() -> (World, usize, Vec<SimId>, usize) {
        let mut w = peoples(8, 2);
        w.cfg.belief = true;
        let (cell, home) = (w.tribes[0].cells[0], w.tribes[0].members.clone());
        let theirs = w.tribes[1].members.clone();
        (w.tribes[0].faith, w.tribes[1].faith) = (1, 1);
        w.tribes[1].customs[culture::FAITH] = 1.0;
        let i = standing(&mut w, Kind::Temple, cell, home[0]);
        w.public_works.all[i].faith = 1;
        for &id in &theirs {
            let s = w.sim_mut(id);
            (s.faith, s.store, s.starvation) = (1, PAYS + OFFERING + 1.0, -1.0);
        }
        (w, cell, theirs, i)
    }

    #[test]
    fn pilgrims_of_the_same_faith_bring_what_they_no_longer_have() {
        let (mut w, _, theirs, i) = pilgrimage();
        let camps = camp::all_camps(&w);
        let had = stores(&w, &theirs);
        for _ in 0..2000 {
            pilgrims(&mut w, i, 0, &camps);
            if w.stats.public_works.pilgrims > 0 {
                break;
            }
        }
        let t = &w.stats.public_works;
        assert!(t.pilgrims >= 2 && t.pilgrims <= PARTY as u32, "{t:?}");
        let (gave, got) = (had - stores(&w, &theirs), w.public_works.all[i].food);
        assert!((gave - t.pilgrims as f32 * OFFERING).abs() < 1e-3, "{gave}");
        assert!(got > 0.0 && got <= gave + 1e-4 && (t.offerings - got as f64).abs() < 1e-4, "{got} of {gave}");
        assert!(w.relation(w.tribes[0].id, w.tribes[1].id) > 0.0);
        assert!(w.chronicle.iter().any(|e| e.text.contains("Pilgrims from the")));
    }

    #[test]
    fn nobody_makes_a_pilgrimage_to_another_faith_or_from_a_people_at_odds() {
        for why in 0..2 {
            let (mut w, _, theirs, i) = pilgrimage();
            match why {
                0 => {
                    w.tribes[1].faith = 2;
                    theirs.iter().for_each(|&x| w.sim_mut(x).faith = 2);
                }
                _ => {
                    let (a, b) = (w.tribes[0].id, w.tribes[1].id);
                    w.shift_relation(a, b, -0.5);
                }
            }
            let camps = camp::all_camps(&w);
            (0..2000).for_each(|_| pilgrims(&mut w, i, 0, &camps));
            assert_eq!(w.stats.public_works.pilgrims, 0, "{why}");
        }
    }

    #[test]
    fn a_forum_makes_cheating_rarer_and_draws_trade_from_further_off() {
        let (mut w, cell, m) = town(6);
        let tribe = w.tribes[0].id;
        let far = (0..w.land.len()).find(|&c| c != cell).unwrap();
        standing(&mut w, Kind::Forum, cell, m[0]);
        assert!((draw(&w, cell) - DRAW).abs() < 1e-5 && further(&w, cell) == FURTHER);
        assert!((levels(&w, cell) - (1.0 + LEVELS)).abs() < 1e-5);
        assert!((watched(&w, [cell, far]) - WATCHED).abs() < 1e-5 && (watched(&w, [far, cell]) - WATCHED).abs() < 1e-5);
        assert_eq!(watched(&w, [far, far]), 1.0);
        assert!(talk(&w, cell) > 1.0 && address(&w, cell) > 1.0);
        assert_eq!((meet(&w, tribe), holy(&w, tribe)), (MEET, 0.0));
    }

    #[test]
    fn merchant_houses_pay_for_their_stalls_at_the_forum() {
        let (mut w, cell, m) = town(6);
        (w.cfg.guilds, w.cfg.trade) = (true, true);
        let i = standing(&mut w, Kind::Forum, cell, m[0]);
        let house = |master, coffer| Guild { kind: GuildKind::Merchant, master, members: vec![master], tribe: 0, cell, coffer, larder: 0.0, founded: 0, ended: None, peak: 1, masters: 1, deals: 0, profit: 0.0, strike_until: 0, loans: Vec::new(), ring: false };
        w.guilds.push(house(m[1], 20.0));
        w.guilds.push(house(m[2], 10_000.0));
        stalls(&mut w, i, &m);
        let paid = 20.0 * STALL + DUES;
        assert!((w.public_works.all[i].coin - paid).abs() < 1e-4);
        assert!((w.guilds[0].coffer + w.guilds[1].coffer + paid - 10_020.0).abs() < 1e-2);
    }

    #[test]
    fn a_temple_holds_its_own_faithful_together_and_speaks_for_priests() {
        let (w, _, _, _) = temple();
        let tribe = w.tribes[0].id;
        assert_eq!((holy(&w, tribe), gathers(&w, tribe, 1), gathers(&w, tribe, 2), meet(&w, tribe)), (HOLY, GATHERS, 0.0, 0.0));
    }

    #[test]
    fn a_patron_puts_no_more_than_their_share_into_a_chest() {
        let (mut w, cell, m) = town(6);
        let i = begun(&mut w, Kind::Temple, cell, m[0]);
        w.sim_mut(m[0]).store = 20.0;
        let spare = means(&w, m[0]);
        fund(&mut w, i, 0, &m);
        let chest = w.public_works.all[i].food;
        assert!(chest > 0.0 && chest <= (PUTS_IN * spare).min(MOST) + 1e-4);
        assert!((w.sim(m[0]).store + chest - 20.0).abs() < 1e-4);
        assert!((w.sim(m[0]).prestige - HONOURED * chest).abs() < 1e-4);
    }

    #[test]
    fn nobody_gives_away_what_their_followers_live_on() {
        let (mut w, _, m) = town(20);
        w.sim_mut(m[0]).store = 100.0;
        let alone = means(&w, m[0]);
        for &id in &m[1..] {
            w.sim_mut(id).patron = Some(m[0]);
        }
        let followed = means(&w, m[0]);
        assert!(alone > 80.0 && followed < 0.5 * alone, "{alone} {followed}");
    }

    #[test]
    fn a_temple_with_nothing_but_coin_buys_grain_for_the_hungry() {
        let (mut w, _, m, i) = temple();
        (w.cfg.guilds, w.cfg.trade) = (true, true);
        for &id in &m {
            w.sim_mut(id).knows |= tech::with(&[Tech::Coinage]);
        }
        w.sim_mut(m[1]).role = None;
        w.public_works.all[i].coin = 100.0;
        (w.sim_mut(m[7]).starvation, w.sim_mut(m[7]).store) = (HUNGRY + 0.5, 0.0);
        let (food, coin) = (stores(&w, &m), w.public_works.all[i].coin);
        assert!(guilds::reckons_in_coin(&w, m[0]));
        tithes(&mut w, i, 0, &m);
        let x = &w.public_works.all[i];
        assert_eq!(w.stats.public_works.fed, 1);
        assert!((stores(&w, &m) + x.food + ALMS - food).abs() < 1e-3, "all of it came from someone");
        let paid: f32 = m.iter().map(|&id| w.sim(id).coin).sum();
        assert!(paid > 0.0 && (paid + x.coin - coin).abs() < 1e-3);
    }

    #[test]
    fn those_of_another_faith_make_a_temple_their_own() {
        let (mut w, cell, m) = ready(500.0);
        w.cfg.belief = true;
        w.tribes[0].faith = 1;
        w.land.monument[cell] = Some(belief::Monument { faith: 1, progress: 1.0, raised: true });
        for &id in &m {
            (w.sim_mut(id).faith, w.sim_mut(id).norms[culture::FAITH]) = (1, 0.9);
        }
        let i = standing(&mut w, Kind::Temple, cell, m[1]);
        w.public_works.all[i].faith = 2;
        let tribe = w.tribes[0].id;
        assert_eq!(holy(&w, tribe), 0.0, "it speaks for no priests of theirs");
        assert!(tastes(&w, 0, cell, &m, m[0])[Kind::Temple as usize] > 0.0);
        for _ in 0..20_000 {
            begin(&mut w, 0, cell, &m);
            if w.stats.public_works.hallowed > 0 {
                break;
            }
            w.public_works.all.retain(|x| x.kind == Kind::Temple);
        }
        let x = w.public_works.all.iter().find(|x| x.kind == Kind::Temple).unwrap();
        assert_eq!((x.faith, w.public_works.all.iter().filter(|x| x.kind == Kind::Temple).count()), (1, 1));
        assert!(x.state < 1.0 && holy(&w, tribe) > 0.0);
    }
}
