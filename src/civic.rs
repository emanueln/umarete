//! What towns and states are built with: kilns, weights and measures, written law, the
//! alphabet, clerks who tax and count, paved roads and aqueducts.
//!
//! **Kilns** get hotter than any hearth. Smiths get by with less charcoal and find out
//! sooner what the fire does to ore, houses of fired brick wear more slowly, and drains
//! lined with it are dug faster. **Weights and measures** that everybody goes by make people
//! readier to deal with strangers, and nobody feels cheated after.
//!
//! **Written law.** A chief with a scribe who knows how has the law written down. From then
//! on judges have to go by what can be shown, favour their own less and punish more
//! alike, and a life has a price that can be paid, which ends feuds. It is carved in stone, and
//! forgotten some years after the last who could read it. **The alphabet** takes months to learn and not years, so
//! many more can write. **Clerks** collect from far away nearly as well as from next door, and
//! tribes that have them don't fall apart as easily.
//!
//! **Paved roads** are laid where most people pass, and don't grow over; **aqueducts** bring
//! clean water to a town, and room for more people in it. Both take stone, a great deal of
//! work, and somebody who can direct it. Where there are clerks, the chief feeds those who do it.
//!
//! What a people has of all this is worked out once a month (`Tribe::arts`) and is nothing
//! at all with `--no-civic`. Draws from `World::civic_rng`.

use crate::camp::NO_CAMP;
use crate::land;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::SimId;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::trade;
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::writing;
use rand::Rng;

/// Charcoal left to burn with a kiln, how much sooner smiths work out what fire does to ore,
/// the wear of houses of fired brick next to others, and how much faster drains are dug.
const DRAUGHT: f32 = 0.7;
const HOTTER: f64 = 1.5;
const BRICK: f32 = 0.6;
const LINED: f32 = 1.3;
/// How much readier people are to deal by weights both sides go by, how much sooner they
/// think of coins, and what is left of the least a merchant wants to gain.
const FAIR_MEASURE: f64 = 1.3;
const BY_WEIGHT: f64 = 1.5;
const THIN_MARGIN: f32 = 0.7;

/// Records it takes to have the law written down, below which hardly anybody can read it, and
/// the monthly chance that it is forgotten then: it stands on stone, not in a ledger.
const TO_WRITE_LAW: f32 = 0.4;
const UNREAD: f32 = 0.1;
const FORGOTTEN: f64 = 1.0 / 120.0;
/// Monthly chance that a chief who could has it done.
const PROCLAIMED: f64 = 0.04;
/// What is left under the law of how far judges can favour someone, of the leeway they
/// have, of the chance to be convicted on nothing but suspicion, and of the rancour of those
/// who lose.
const PARTIAL: f32 = 0.4;
const LEEWAY: f32 = 0.4;
const NO_PROOF: f32 = 0.5;
const RANCOUR: f32 = 0.6;
/// How much sooner a family pays for the lives it took, and a boss gets both to stop.
const WERGILD: f32 = 5.0;
const SUMMONED: f32 = 1.5;

/// Share of grown-ups who can write with an alphabet, one in how many finds a use for it, and how much
/// better its apprentices do.
pub const LETTERED: f32 = 0.15;
const READERS: usize = 15;
const ABC: f64 = 1.4;

/// Share of the trouble of collecting from far off that is left with clerks, and of the
/// chance that a faction leaves; and how much more they get out of titled land.
const CLERKS: f32 = 0.4;
const HELD_TOGETHER: f32 = 0.6;
const ASSESSED: f32 = 1.5;
/// Records it takes to govern by.
const TO_GOVERN: f32 = 0.4;
/// People from which it takes clerks to keep track.
const MANY: usize = 60;

/// Work-months to pave a parcel and to bring water to a town, the share of their free time
/// people give to it, and what goes to ruin each month with nobody to see to it.
const PAVING: f32 = 5.0;
const CHANNEL: f32 = 40.0;
const SHARE: f32 = 0.3;
const CRACKS: f32 = 0.004;
/// How much a paved road adds to the speed of a trodden one, and share of what goes to waste
/// on the way that it saves on top.
pub const PAVED: f32 = 1.0;
const SMOOTH: f32 = 0.4;
/// How many more than others live in a town with an aqueduct, and share of its waste that is
/// washed away.
const ROOM: f32 = 1.35;
const FLUSHED: f32 = 0.4;
/// Food a chief keeps for each of the people before feeding any builders.
const IN_HAND: f32 = 0.1;

/// The law of a people, written down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Law {
    /// Since when, whose it is, and how harsh the custom was then.
    pub since: u32,
    pub by: SimId,
    pub harsh: f32,
}

/// What a people has of all this.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arts {
    pub kilns: bool,
    pub weights: bool,
    pub alphabet: bool,
    /// Whether clerks run it for its chief.
    pub clerks: bool,
    pub law: Option<Law>,
    /// The parcel to pave next, if someone knows how and there is one.
    pub paving: Option<usize>,
    pub channels: bool,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times a chief had the law written down, and it was lost.
    pub laws: u32,
    pub lapsed: u32,
    /// Accusations heard under it, and feuds ended with blood money at its price.
    pub heard: u32,
    pub settled: u32,
    /// Parcels paved, aqueducts finished, months of work in both and food chiefs gave for it.
    pub paved: u32,
    pub aqueducts: u32,
    pub work: f64,
    pub fed: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.civic && world.cfg.advanced_tech
}

pub const TECHS: [Tech; 7] = [Tech::Kilns, Tech::Weights, Tech::WrittenLaw, Tech::Alphabet, Tech::Bureaucracy, Tech::PavedRoads, Tech::Aqueducts];

/// Whether one of these can be known in this world.
pub(crate) fn allowed(world: &World, t: Tech) -> bool {
    on(world)
        && match t {
            Tech::Kilns => true,
            Tech::Weights => world.cfg.trade,
            Tech::PavedRoads => world.cfg.trade && world.cfg.terrain,
            Tech::Aqueducts => urban::on(world),
            _ => world.cfg.writing,
        }
}

fn anyone(world: &World, t: Tech) -> bool {
    tech::tribe_masters(world, t)
}

/// How much sooner than by the usual chance someone would work a technique out: kilns come to
/// potters who live in one place, weights to those with a market, law and the alphabet to
/// people of letters, clerks to a chiefdom too big to keep in one head, and roads and
/// aqueducts to masons where there is a use for them.
pub(crate) fn use_for(world: &World, id: SimId, t: Tech) -> f64 {
    if !allowed(world, t) {
        return 0.0;
    }
    let tier = urban::tier(world, world.sim(id).camp) as u32 as f64;
    let led = world.tribe.chief.is_some();
    let records = writing::strength(world) as f64;
    match t {
        Tech::Kilns => 1.0 + 2.0 * tier,
        Tech::Weights => trade::markets_of(world, &world.tribe).min(4) as f64,
        // More of it where many quarrels come before a chief.
        Tech::WrittenLaw if led => records * (1.0 + tier),
        Tech::Alphabet => 1.0 + 2.0 * records,
        Tech::Bureaucracy if led && world.tribe.members.len() >= MANY => records * (1.0 + world.tribe.members.len() as f64 / 100.0),
        // Iron picks cut stone for whole roads.
        Tech::PavedRoads if anyone(world, Tech::Ironworking) => busiest(world, &world.tribe).map_or(0.0, |_| 4.0),
        Tech::Aqueducts if anyone(world, Tech::Ironworking) => 3.0 * tier,
        _ => 0.0,
    }
}

/// How much sooner someone with a kiln finds out what fire does to ore.
pub(crate) fn hot_fire(world: &World) -> f64 {
    if world.tribe.arts.kilns { HOTTER } else { 1.0 }
}

/// The parcel of a tribe's with the most traffic of those that are not paved.
fn busiest(world: &World, tribe: &Tribe) -> Option<usize> {
    let land = &world.land;
    let worn = tribe.cells.iter().copied().filter(|&c| land.road[c] >= land::ROAD && land.paved[c] < 1.0 && !land.is_sea(c));
    // What has been begun is finished first.
    worn.max_by(|&a, &b| (land.paved[a] > 0.0).cmp(&(land.paved[b] > 0.0)).then(land.road[a].total_cmp(&land.road[b])).then(b.cmp(&a)))
}

/// The active tribe takes stock of what it has, and its chief may have the law written down.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    if world.tribe.outcast.is_some() {
        world.tribe.arts = Arts::default();
        return;
    }
    let (law, records) = (world.tribe.arts.law, writing::strength(world));
    let forgotten = law.is_some() && records < UNREAD && world.civic_rng.gen_bool(FORGOTTEN);
    let standing = law.filter(|_| !forgotten);
    let known = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult()).fold(0, |k, s| k | s.knows);
    let has = |t: Tech| allowed(world, t) && tech::knows(known, t);
    let arts = Arts {
        kilns: has(Tech::Kilns),
        weights: has(Tech::Weights),
        alphabet: has(Tech::Alphabet),
        clerks: has(Tech::Bureaucracy) && world.tribe.chief.is_some() && records >= TO_GOVERN,
        law: standing,
        paving: if has(Tech::PavedRoads) { busiest(world, &world.tribe) } else { None },
        channels: has(Tech::Aqueducts),
    };
    let writes_law = has(Tech::WrittenLaw);
    world.stats.civic.lapsed += (law.is_some() && arts.law.is_none()) as u32;
    world.tribe.arts = arts;
    if let Some(chief) = world.tribe.chief
        && arts.law.is_none()
        && writes_law
        && records >= TO_WRITE_LAW
        && specialists::chiefdom_active(world)
        && world.civic_rng.gen_bool(PROCLAIMED)
    {
        proclaim(world, chief);
    }
}

/// A chief has the law written down.
fn proclaim(world: &mut World, chief: SimId) {
    let harsh = world.tribe.customs[crate::culture::HARSHNESS];
    world.tribe.arts.law = Some(Law { since: world.month, by: chief, harsh });
    world.sim_mut(chief).prestige += 3.0;
    crate::epithets::consider(world, chief, crate::epithets::Epithet::Lawgiver);
    world.stats.civic.laws += 1;
    let first = world.stats.civic.laws == 1;
    let how = match harsh {
        h if h < 1.0 / 3.0 => ". Most of it can be paid for",
        h if h <= 2.0 / 3.0 => "",
        _ => ". It asks for a life for a life",
    };
    let tail = if first { ", the first anywhere" } else { "" };
    let id = world.tribe.id;
    let text = format!("{} had the law of the {} written down for all to see{tail}{how}", person(chief), people(id));
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, id, text);
}

// ---- What it is good for ----

/// Share of the usual charcoal that smiths of a tribe burn.
pub(crate) fn draught(tribe: &Tribe) -> f32 {
    if tribe.arts.kilns { DRAUGHT } else { 1.0 }
}

/// Wear of the houses of the active tribe that are more than huts.
pub(crate) fn brick(world: &World) -> f32 {
    if world.tribe.arts.kilns { BRICK } else { 1.0 }
}

/// How fast it digs drains.
pub(crate) fn lined(world: &World) -> f32 {
    if world.tribe.arts.kilns { LINED } else { 1.0 }
}

/// How much readier people of two tribes are to deal, and the least a house from the first
/// wants to gain next to what others do.
pub(crate) fn fair_measure(world: &World, a: usize, b: usize) -> f64 {
    if world.tribes[a].arts.weights && world.tribes[b].arts.weights { FAIR_MEASURE } else { 1.0 }
}

pub(crate) fn margin(world: &World, a: usize, b: usize) -> f32 {
    if world.tribes[a].arts.weights && world.tribes[b].arts.weights { THIN_MARGIN } else { 1.0 }
}

/// How much sooner people of the active tribe think of coins.
pub(crate) fn by_weight(world: &World) -> f64 {
    if world.tribe.arts.weights { BY_WEIGHT } else { 1.0 }
}

/// The law of the active tribe, where someone is brought before a judge.
fn law(world: &World) -> bool {
    world.tribe.arts.law.is_some()
}

/// How far judges of the active tribe can favour someone.
pub(crate) fn partial(world: &World) -> f32 {
    if law(world) { PARTIAL } else { 1.0 }
}

/// Share of their leeway they have when they pass sentence.
pub(crate) fn leeway(world: &World) -> f32 {
    if law(world) { LEEWAY } else { 1.0 }
}

/// What the law leaves of the chance to be found guilty with this much to show for it.
pub(crate) fn proof(world: &World, evidence: f32) -> f32 {
    if law(world) { NO_PROOF + (1.0 - NO_PROOF) * evidence.clamp(0.0, 1.0) } else { 1.0 }
}

/// What is left of the rancour of those who lose before a judge.
pub(crate) fn rancour(world: &World) -> f32 {
    if law(world) { RANCOUR } else { 1.0 }
}

/// How much sooner feuds in the active tribe end with blood money, and because a boss says so.
pub(crate) fn wergild(world: &World) -> f32 {
    if law(world) { WERGILD } else { 1.0 }
}

pub(crate) fn summoned(world: &World) -> f32 {
    if law(world) { SUMMONED } else { 1.0 }
}

/// How many more a tribe has work for who can write, and how much better they learn it.
pub(crate) fn readers(tribe: &Tribe, adults: usize) -> usize {
    if tribe.arts.alphabet { adults / READERS } else { 0 }
}

pub(crate) fn abc(world: &World) -> f64 {
    if world.tribe.arts.alphabet { ABC } else { 1.0 }
}

/// Share left of the trouble the active tribe's chief has collecting from far off, and of the chance that a
/// faction leaves; and how much more there is to be had for titles.
pub(crate) fn far(world: &World) -> f32 {
    if world.tribe.arts.clerks { CLERKS } else { 1.0 }
}

pub(crate) fn held_together(world: &World) -> f32 {
    if world.tribe.arts.clerks { HELD_TOGETHER } else { 1.0 }
}

pub(crate) fn assessed(world: &World) -> f32 {
    if world.tribe.arts.clerks { ASSESSED } else { 1.0 }
}

/// Share of the usual losses on the way that a paved parcel leaves.
pub(crate) fn smooth(paved: f32) -> f32 {
    1.0 - SMOOTH * paved
}

/// How many more live in a town for its aqueduct, and share of its waste that stays.
pub(crate) fn room(world: &World, cell: usize) -> f32 {
    1.0 + (ROOM - 1.0) * world.land.aqueduct[cell]
}

pub(crate) fn flushed(world: &World, cell: usize) -> f32 {
    1.0 - FLUSHED * world.land.aqueduct[cell]
}

// ---- Building ----

/// Someone gives part of their free time to the road or the aqueduct their tribe is
/// building, if they live close enough and have enough to eat. The chief feeds them if clerks
/// see to it and there is food to spare. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    let arts = world.tribe.arts;
    if free <= 0.0 || arts.paving.is_none() && !arts.channels {
        return 0.0;
    }
    let s = world.sim(id);
    let camp = s.camp;
    if camp == NO_CAMP || s.role.is_some() || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE {
        return 0.0;
    }
    let town = arts.channels && urban::tier(world, camp) == Tier::Town && world.land.aqueduct[camp] < 1.0;
    let road = arts.paving.filter(|&c| crate::camp::distance(world, camp, c) <= 2 && world.land.paved[c] < 1.0);
    let (cell, whole) = match (town, road) {
        (true, _) => (camp, CHANNEL),
        (_, Some(c)) => (c, PAVING),
        _ => return 0.0,
    };
    let whole = whole / tech::mason_pace(world, id);
    let has = if town { world.land.aqueduct[cell] } else { world.land.paved[cell] };
    let time = (SHARE * free).min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD).min((1.0 - has) * whole);
    let now = if time >= (1.0 - has) * whole { 1.0 } else { has + time / whole };
    *(if town { &mut world.land.aqueduct[cell] } else { &mut world.land.paved[cell] }) = now;
    pay(world, id, TRAIN_FOOD * time);
    world.stats.civic.work += time as f64;
    if now >= 1.0 {
        finished(world, town);
    }
    time
}

/// The food a day's work takes comes from the chief's store, or else out of their own.
pub(crate) fn pay(world: &mut World, id: SimId, food: f32) {
    let chief = world.tribe.chief.filter(|&c| world.tribe.arts.clerks && c != id).map(|c| crate::household::owner(world, c));
    if let Some(c) = chief.filter(|&c| world.sim(c).store > IN_HAND * world.tribe.members.len() as f32 + food) {
        world.sim_mut(c).store -= food;
        world.stats.civic.fed += food as f64;
    } else {
        world.sim_mut(id).starvation += food;
    }
}

fn finished(world: &mut World, town: bool) {
    let t = &mut world.stats.civic;
    let count = if town { &mut t.aqueducts } else { &mut t.paved };
    *count += 1;
    let first = *count == 1;
    let id = world.tribe.id;
    let tail = if first { ", the first anywhere" } else { "" };
    if town {
        world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, id, format!("The {} brought water to their town over an aqueduct{tail}", people(id)));
    } else {
        // The next stretch is for next month.
        world.tribe.arts.paving = None;
        if first || world.tribe.cells.iter().filter(|&&c| world.land.paved[c] >= 1.0).count() == 1 {
            world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 1 }, id, format!("The {} paved a road with stone{tail}", people(id)));
        }
    }
}

/// Stone that no mason sees to cracks and silts up. Every tribe has had its month.
pub(crate) fn weather(world: &mut World) {
    if !on(world) || world.land.paved.iter().chain(&world.land.aqueduct).all(|&x| x <= 0.0) {
        return;
    }
    let masons: Vec<u32> = world.tribes.iter().filter(|t| tech::any_masters(world, &t.members, Tech::Masonry)).map(|t| t.id).collect();
    let land = &mut *world.land;
    for c in 0..land.len() {
        // Those who know how mend it as they go.
        if masons.contains(&land.owner[c]) {
            continue;
        }
        for x in [&mut land.paved[c], &mut land.aqueduct[c]] {
            *x = (*x - CRACKS).max(0.0);
        }
    }
}

/// How things stand, for reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    /// Peoples under written law and run by clerks, parcels paved, and towns with an aqueduct.
    pub laws: u32,
    pub clerks: u32,
    pub paved: u32,
    pub aqueducts: u32,
}

pub fn of_all(world: &World) -> Stock {
    if !on(world) {
        return Stock::default();
    }
    let count = |f: fn(&Arts) -> bool| world.landed().filter(|t| !t.members.is_empty() && f(&t.arts)).count() as u32;
    let whole = |x: &[f32]| x.iter().filter(|&&x| x >= 0.5).count() as u32;
    Stock { laws: count(|a| a.law.is_some()), clerks: count(|a| a.clerks), paved: whole(&world.land.paved), aqueducts: whole(&world.land.aqueduct) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::tech::Knowledge;
    use crate::world::Config;

    /// The only tribe, the active one, with a chief, records and this much knowledge.
    fn world(knows: Knowledge) -> (World, Vec<SimId>) {
        let cfg = Config { civic: true, advanced_tech: true, writing: true, trade: true, terrain: true, camps: true, urbanisation: true, ..Config::bare() };
        let mut w = World::new(cfg, 4);
        let m = w.tribes[0].members.clone();
        w.activate(0);
        for &id in &m {
            w.sim_mut(id).knows = 0;
            w.sim_mut(id).starvation = -0.6;
        }
        w.sim_mut(m[1]).knows = knows;
        (w.tribe.chief, w.tribe.records, w.tribe.chiefdom) = (Some(m[0]), 1.0, true);
        (w, m)
    }

    #[test]
    fn a_people_has_what_somebody_in_it_knows_and_nothing_without_the_switch() {
        let all = TECHS.iter().fold(0, |k, &t| k | tech::with(&[t]));
        let (mut w, _) = world(all);
        month(&mut w);
        let a = w.tribe.arts;
        assert!(a.kilns && a.weights && a.alphabet && a.clerks && a.channels && a.paving.is_none(), "{a:?}");
        assert_eq!((draught(&w.tribe), brick(&w), lined(&w), far(&w), assessed(&w)), (DRAUGHT, BRICK, LINED, CLERKS, ASSESSED));
        // Clerks answer to someone, and go by their records.
        for (chief, records) in [(None, 1.0), (w.tribe.chief, 0.3)] {
            (w.tribe.chief, w.tribe.records) = (chief, records);
            month(&mut w);
            assert!(!w.tribe.arts.clerks && w.tribe.arts.kilns);
        }
        let (mut w, _) = world(all);
        w.cfg.civic = false;
        month(&mut w);
        assert_eq!(w.tribe.arts, Arts::default());
        assert_eq!((draught(&w.tribe), partial(&w), leeway(&w), proof(&w, 0.1), wergild(&w), held_together(&w)), (1.0, 1.0, 1.0, 1.0, 1.0, 1.0));
    }

    #[test]
    fn a_chief_has_the_law_written_down_and_it_lasts_as_long_as_the_records() {
        let (mut w, m) = world(tech::with(&[Tech::Writing, Tech::WrittenLaw]));
        w.tribe.customs[culture::HARSHNESS] = 0.9;
        while w.tribe.arts.law.is_none() {
            month(&mut w);
        }
        assert_eq!(w.tribe.arts.law.map(|l| (l.by, l.harsh)), Some((m[0], 0.9)));
        assert!(w.chronicle.last().unwrap().text.contains("a life for a life"));
        // Hearsay counts for less, and being caught for as much as ever.
        assert_eq!((proof(&w, 0.0), proof(&w, 1.0), partial(&w), rancour(&w)), (NO_PROOF, 1.0, PARTIAL, RANCOUR));
        // The next chief is bound by it too.
        w.tribe.chief = Some(m[2]);
        month(&mut w);
        assert_eq!(w.tribe.arts.law.unwrap().by, m[0]);
        w.tribe.records = 0.0;
        let mut months = 0;
        while w.tribe.arts.law.is_some() {
            month(&mut w);
            months += 1;
        }
        assert!(months > 1 && w.stats.civic.lapsed == 1, "{months}");
        assert_eq!(w.stats.civic.laws, 1, "nobody writes it down again without records");
    }

    #[test]
    fn many_hands_pave_the_busiest_road_and_nothing_grows_over_it() {
        let (mut w, m) = world(tech::with(&[Tech::Masonry, Tech::PavedRoads]));
        let c = w.tribe.cells.iter().copied().find(|&c| !w.land.is_sea(c)).unwrap();
        w.land.road[c] = 1.2;
        for &id in &m {
            w.sim_mut(id).camp = c;
        }
        month(&mut w);
        assert_eq!(w.tribe.arts.paving, Some(c));
        let mut worked = 0.0;
        while w.land.paved[c] < 1.0 {
            for &id in &m {
                worked += build(&mut w, id, 0.5);
                w.sim_mut(id).starvation = -0.6;
            }
        }
        assert!(worked > PAVING / 2.0 && worked <= PAVING, "{worked}, for one mason directs nobody else here");
        assert_eq!((w.stats.civic.paved, w.tribe.arts.paving), (1, None));
        for _ in 0..600 {
            w.land.overgrow();
        }
        assert!(w.land.road[c] >= 1.0, "it never grows over");
        assert!(smooth(1.0) < smooth(0.0) && smooth(0.0) == 1.0);
        // A chief with clerks feeds those who do the work.
        w.land.paved[c] = 0.0;
        w.tribe.arts = Arts { clerks: true, paving: Some(c), ..Arts::default() };
        w.sim_mut(m[0]).store = 50.0;
        assert!(build(&mut w, m[3], 0.5) > 0.0);
        assert!(w.sim(m[0]).store < 50.0 && w.sim(m[3]).starvation == -0.6 && w.stats.civic.fed > 0.0);
        // Without a mason on the land it goes to ruin.
        w.sim_mut(m[1]).knows = 0;
        w.land.paved[c] = 1.0;
        w.activate(0);
        for _ in 0..12 * 30 {
            weather(&mut w);
        }
        assert_eq!(w.land.paved[c], 0.0);
    }

    #[test]
    fn an_aqueduct_makes_room_in_a_town_and_washes_it_clean() {
        let (mut w, m) = world(tech::with(&[Tech::Masonry, Tech::Aqueducts]));
        let c = w.tribe.cells[0];
        w.land.tier[c] = Tier::Town;
        for &id in &m {
            w.sim_mut(id).camp = c;
        }
        let (before, dirty) = (urban::capacity_factor(&w, c, true), urban::rinsed(&w, c));
        month(&mut w);
        while w.land.aqueduct[c] < 1.0 {
            for &id in &m {
                build(&mut w, id, 1.0);
                w.sim_mut(id).starvation = -0.6;
            }
        }
        assert!((urban::capacity_factor(&w, c, true) / before - ROOM).abs() < 1e-4);
        assert!((urban::rinsed(&w, c) / dirty - (1.0 - FLUSHED)).abs() < 1e-4);
        assert!(w.chronicle.last().unwrap().text.contains("aqueduct, the first anywhere"));
        // No village has one built.
        w.land.tier[c] = Tier::Village;
        w.land.aqueduct[c] = 0.0;
        assert_eq!(build(&mut w, m[4], 1.0), 0.0);
    }

    #[test]
    fn people_think_of_things_they_have_a_use_for() {
        let (mut w, m) = world(0);
        for t in [Tech::PavedRoads, Tech::Aqueducts, Tech::Weights] {
            assert_eq!(use_for(&w, m[2], t), 0.0, "{}", t.name());
        }
        let law = use_for(&w, m[2], Tech::WrittenLaw);
        assert!(law > 0.0 && use_for(&w, m[2], Tech::Kilns) > 0.0 && use_for(&w, m[2], Tech::Alphabet) > 0.0);
        w.tribe.chief = None;
        assert_eq!(use_for(&w, m[2], Tech::WrittenLaw), 0.0, "nobody to judge by it");
        // Somebody who can work iron, and a road to pave.
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Ironworking]);
        let c = w.tribe.cells.iter().copied().find(|&c| !w.land.is_sea(c)).unwrap();
        w.land.road[c] = 1.0;
        assert!(use_for(&w, m[2], Tech::PavedRoads) > 0.0);
        w.cfg.civic = false;
        assert!(TECHS.iter().all(|&t| use_for(&w, m[2], t) == 0.0));
    }

    #[test]
    fn more_can_write_with_an_alphabet() {
        let (mut w, _) = world(0);
        assert_eq!((readers(&w.tribe, 60), abc(&w)), (0, 1.0));
        w.tribe.arts.alphabet = true;
        assert_eq!((readers(&w.tribe, 60), abc(&w)), (4, ABC));
    }
}
