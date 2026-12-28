//! Sacrifice: what people give up to their gods that is worth more than a little food.
//!
//! **Animals from the herd.** Where people keep herds, the gift that counts is a beast. At a rite or a feast
//! each household that has animals to spare, beyond those it keeps to breed from, may lead one or more to the
//! altar: the more devout its people are, the more it is given to the god being honoured and the more it has to
//! spare, the more it gives. The god gets the bones and the fat; the meat is cooked and eaten by all who came,
//! the hungry first. In a hard time, a drought, a sickness, a birth that is near or a battle to come, someone who
//! turns to a god may promise it a beast, and someone whose prayer was heard may give one in thanks. Then the meat
//! goes round the households of the camp. Whoever gives is seen to give, and comes to be looked up to for it, and
//! gives a little more of their heart to that god. So herders turn the wealth of their herds into standing.
//!
//! **Votive hoards.** Metal is the costliest thing most people ever hold. Someone devout who has a blade or a
//! piece of armour more than they need, or metal not yet worked, may give some of it up when they ask a god for
//! help or thank one, though never the tools they work with. They bury it, or sink it in a river, at a place that
//! is holy to their people, a monument or a sacred grove if it has one. A ruler does so more readily, and now and
//! then at a rite too. Nobody takes back what was given: that metal is gone for good.
//!
//! **Those who follow a ruler into death.** Among a people where blood is everything, devout and mindful of its
//! dead, a great ruler may not go into the grave alone. When one dies, some of those who were bound to them may be
//! killed and laid beside them, more for a king than for a chief, and more readily where it was done before. Their
//! kin grieve. It is rare, and only where all of that comes together.
//!
//! Draws from `World::sacrifice_rng`. `--no-sacrifice` turns it off.

use crate::bondage;
use crate::culture;
use crate::herds::{self, CATTLE};
use crate::household;
use crate::mining::{self, Deposit};
use crate::ores;
use crate::pantheon::{self, Cause};
use crate::sim::{DeathCause, SimId};
use crate::statecraft::Regime;
use crate::tech::Artifact;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

// ---- Animals ----

/// Times the animals it takes to start a herd that a household keeps back to breed from.
const KEEPS: f32 = 2.0;
/// Share of their spare animals that a household gives at a rite where people are as devout as can be.
const AT_RITES: f32 = 0.03;
/// Chance that someone as devout as can be, with an animal to spare, promises one when they turn to a god in
/// trouble, and that they give one when they are heard.
const VOWS: f32 = 0.3;
const THANKS: f32 = 0.25;
/// Share of the meat that goes to the god: the bones and the fat.
const BURNT: f32 = 0.1;
/// Standing per month of food in the animals given.
const SHOWN: f32 = 0.75;
/// Share of the giver's devotion that goes to the god for each month of food given, and the most at once.
const BINDS: f32 = 0.01;
const MOST_BOUND: f32 = 0.1;

// ---- Metal ----

/// Chance that someone as devout as can be, with metal to spare, buries some of it when they ask a god for help
/// or thank one; how many times that for a ruler; and the chance that a ruler does so at a rite.
const HOARDS: f32 = 0.05;
const RULERS: f32 = 3.0;
const AT_A_RITE: f32 = 0.03;
/// Share of their spare blades and armour that goes into the ground, and of their metal not yet worked, beyond
/// what they keep back, by weight.
const GIVEN_UP: f32 = 0.3;
const UNWORKED: f32 = 0.15;
const RESERVE: f32 = 2.0;
/// Things of metal that people give up, the costliest first. Tools are worked with, and nobody gives up what
/// feeds them.
const METAL: [Artifact; 6] = [Artifact::SteelWeapon, Artifact::Mail, Artifact::BronzeArmor, Artifact::IronWeapon, Artifact::BronzeWeapon, Artifact::CopperWeapon];
/// Metal unworked that is given up.
const INGOTS: [Deposit; 3] = [Deposit::Copper, Deposit::Tin, Deposit::Iron];

// ---- Funerals ----

/// How far a people must hold that blood is everything, and how devout it must be, for anyone to follow a ruler
/// into death.
const BLOOD: f32 = 0.6;
const DEVOUT: f32 = 0.4;
/// Chance that it is done for a king where all of that is as strong as can be; and what a ruler of many camps
/// and a plain chief count for next to a king.
const FOLLOWS: f32 = 0.6;
const GREATNESS: [f32; 3] = [1.0, 0.5, 0.2];
/// How many times as likely it is for each time this people did it before, up to the most.
const PRECEDENT: f32 = 1.0;
const MOST_PRECEDENT: u32 = 3;
/// Share of those bound to them who are killed at most, and the most of them, for a king, a ruler of many
/// camps and a chief.
const SHARE_KILLED: [f32; 3] = [0.5, 0.35, 0.25];
const MOST_KILLED: [usize; 3] = [8, 4, 2];
/// Grievance of each close kin of someone killed.
const GRIEF: f32 = 0.2;

/// A place where offerings lie in the ground or the water.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hoard {
    /// Whose holy place it was when the first was laid there.
    pub tribe: u32,
    pub since: u32,
    /// Offerings laid there, the things of metal in them, and the metal in all of it by weight.
    pub offerings: u32,
    pub things: u32,
    pub metal: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Hoards by parcel.
    pub hoards: BTreeMap<usize, Hoard>,
    /// Funerals at which people were killed, by the people that held them.
    pub followed: BTreeMap<u32, u32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Animals given, by kind, at rites and in hard times, and the meat in them eaten and burnt.
    pub animals: [f32; herds::SPECIES],
    pub at_rites: f32,
    pub in_need: f32,
    pub meat: f64,
    pub burnt: f64,
    /// Households that gave at a rite, and those that promised a beast or gave one in thanks.
    pub givers: u32,
    pub vows: u32,
    /// Standing won by it.
    pub prestige: f64,
    /// Offerings of metal, the things in them and the metal in all of it by weight, and how much of that was
    /// given by rulers.
    pub hoarded: u32,
    pub things: u32,
    pub metal: f64,
    pub by_rulers: f64,
    /// Rulers' funerals at which people were killed, and how many.
    pub funerals: u32,
    pub killed: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.sacrifice && world.cfg.belief
}

// ---- Animals ----

/// The kind of animal someone would give, the biggest they can spare, and how many of it they can spare.
fn spare(world: &World, keeper: SimId) -> Option<(usize, f32)> {
    let herd = world.sim(keeper).herd;
    [CATTLE, 0].into_iter().map(|k| (k, (herd[k] - KEEPS * herds::to_start(k)).floor())).find(|&(_, n)| n >= 1.0)
}

/// Someone gives `n` animals of a kind to a god. Returns the meat that is eaten.
fn slaughter(world: &mut World, giver: SimId, keeper: SimId, k: usize, n: f32, god: u32) -> f32 {
    let meat = n * herds::meat_of(k);
    world.sim_mut(keeper).herd[k] -= n;
    world.sim_mut(giver).prestige += SHOWN * meat;
    bind(world, giver, god, meat);
    let t = &mut world.stats.sacrifice;
    t.animals[k] += n;
    t.meat += ((1.0 - BURNT) * meat) as f64;
    t.burnt += (BURNT * meat) as f64;
    t.prestige += (SHOWN * meat) as f64;
    if t.animals.iter().sum::<f32>() == n {
        let tribe = world.sim(giver).tribe;
        let beasts = match (k, n as u32) {
            (CATTLE, 1) => "an ox".to_string(),
            (CATTLE, n) => format!("{n} cattle"),
            (_, 1) => "a goat".to_string(),
            (_, n) => format!("{n} goats"),
        };
        let text = format!("{} gave {beasts} to the gods, and the {} feasted on the meat", person(giver), people(tribe));
        world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
    }
    (1.0 - BURNT) * meat
}

/// Whoever gives to a god gives a little more of their heart to it, where it can have it.
fn bind(world: &mut World, id: SimId, god: u32, food: f32) {
    let s = world.sim(id);
    if !pantheon::on(world) || pantheon::jealous(world, god) || pantheon::jealous(world, s.faith) || pantheon::share(s, god) >= 1.0 {
        return;
    }
    pantheon::deepen(world, id, god, (BINDS * food).min(MOST_BOUND), Cause::Prayer);
}

/// At a rite of the active tribe for `god`, heads of the households of `members` (`leader_of[i] == i`) who have
/// animals to spare give some, as many as their devotion, that of their people and what they have allow, and a
/// ruler may bury metal. Returns the meat to be eaten by all.
pub(crate) fn at_rite(world: &mut World, members: &[SimId], leader_of: &[usize], god: u32, size: f32) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let devotion = world.tribe.customs[culture::FAITH];
    let mut seen: BTreeSet<SimId> = BTreeSet::new();
    let mut eaten = 0.0;
    for (i, &id) in members.iter().enumerate() {
        let s = world.sim(id);
        if leader_of[i] != i || crate::living::is(world, id) || !s.alive || !s.is_adult() || s.starvation > 0.0 {
            continue;
        }
        let Some(keeper) = herds::keeper(world, id).filter(|&k| seen.insert(k)) else { continue };
        let Some((k, spare)) = spare(world, keeper) else { continue };
        let part = crate::roles::part(world, s, god);
        let wish = AT_RITES * part * devotion * size * spare;
        let n = (wish.floor() + world.sacrifice_rng.gen_bool(wish.fract().clamp(0.0, 1.0) as f64) as u8 as f32).min(spare);
        if n < 1.0 {
            continue;
        }
        world.stats.sacrifice.givers += 1;
        world.stats.sacrifice.at_rites += n;
        eaten += slaughter(world, id, keeper, k, n, god);
    }
    if let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive)
        && world.sacrifice_rng.gen_bool((AT_A_RITE * devotion * size).clamp(0.0, 1.0) as f64)
    {
        hoard(world, chief, god);
    }
    eaten
}

/// Someone in trouble turned to `god`, or was heard by them (`thanks`): they may give a beast, or bury metal.
fn in_need(world: &mut World, id: SimId, god: u32, thanks: bool) {
    let s = world.sim(id);
    if !on(world) || crate::living::is(world, id) || !s.alive || !s.is_adult() || !crate::patronage::free(world, id) {
        return;
    }
    let devotion = s.norms[culture::FAITH];
    if let Some(keeper) = herds::keeper(world, id)
        && let Some((k, _)) = spare(world, keeper)
        && world.sacrifice_rng.gen_bool(((if thanks { THANKS } else { VOWS }) * devotion).clamp(0.0, 1.0) as f64)
    {
        world.stats.sacrifice.vows += 1;
        world.stats.sacrifice.in_need += 1.0;
        let meat = slaughter(world, id, keeper, k, 1.0, god);
        share_out(world, id, meat);
    }
    let ruler = world.tribe_around(id).chief == Some(id);
    if spare_metal(world, id) && world.sacrifice_rng.gen_bool((HOARDS * devotion * if ruler { RULERS } else { 1.0 }).clamp(0.0, 1.0) as f64) {
        hoard(world, id, god);
    }
}

/// Someone turns to a god in a hard time: a drought, a sickness, a birth or a battle.
pub(crate) fn vowed(world: &mut World, id: SimId, god: u32) {
    in_need(world, id, god, false);
}

/// A god heard someone.
pub(crate) fn thanked(world: &mut World, id: SimId, god: u32) {
    in_need(world, id, god, true);
}

/// The meat of a beast given in a hard time goes round the households of the giver's camp.
fn share_out(world: &mut World, giver: SimId, meat: f32) {
    let camp = world.sim(giver).camp;
    let near: Vec<SimId> = world.tribe_around(giver).members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).is_adult() && world.sim(m).camp == camp).collect();
    let homes: BTreeSet<SimId> = near.into_iter().map(|m| household::owner(world, m)).chain(std::iter::once(household::owner(world, giver))).collect();
    let each = meat / homes.len() as f32;
    for h in homes {
        world.sim_mut(h).store += each;
    }
}

// ---- Metal ----

/// How much of a thing someone can spare: all but one.
fn to_spare(world: &World, id: SimId, a: Artifact) -> u8 {
    world.sim(id).goods[a as usize].saturating_sub(1)
}

fn spare_metal(world: &World, id: SimId) -> bool {
    METAL.iter().any(|&a| to_spare(world, id, a) > 0) || (ores::on(world) && INGOTS.iter().any(|&d| ores::holds(world.sim(id), d as usize) > RESERVE))
}

/// The holy place of someone's people nearest to hand: a monument or a sacred grove of theirs, or else the river
/// by their camp, or the camp.
fn holy_place(world: &World, id: SimId) -> usize {
    let t = world.tribe_around(id);
    let mut cells = t.cells.clone();
    cells.sort_unstable();
    cells.iter().copied().find(|&c| world.land.monument[c].is_some() || world.land.sacred[c].is_some()).unwrap_or(world.sim(id).camp)
}

/// Someone buries some of their spare metal at a holy place, for `god`.
fn hoard(world: &mut World, id: SimId, god: u32) {
    if crate::living::is(world, id) || !spare_metal(world, id) {
        return;
    }
    let (mut things, mut metal) = (0u32, 0.0f32);
    for &a in &METAL {
        let spare = to_spare(world, id, a);
        if spare == 0 {
            continue;
        }
        // Whoever gives at all gives at least the best thing they can spare.
        let wish = GIVEN_UP * spare as f32;
        let drawn = wish.floor() as u8 + world.sacrifice_rng.gen_bool(wish.fract() as f64) as u8;
        let n = drawn.max((things == 0) as u8).min(spare);
        if n == 0 {
            continue;
        }
        world.sim_mut(id).goods[a as usize] -= n;
        things += n as u32;
        metal += n as f32 * mining::recipe(world, a).0[..Deposit::Silver as usize].iter().sum::<f32>();
    }
    if ores::on(world) {
        for d in INGOTS {
            let k = d as usize;
            let over = ores::holds(world.sim(id), k) - RESERVE;
            if over > 0.0 {
                let given = UNWORKED * over;
                world.sim_mut(id).purse.ore[k] -= given;
                ores::lost(world, d, given);
                metal += given;
            }
        }
    }
    if things == 0 && metal <= 0.0 {
        return;
    }
    let cell = holy_place(world, id);
    let (tribe, month) = (world.tribe_around(id).id, world.month);
    let h = world.sacrifice.hoards.entry(cell).or_insert_with(|| Hoard { tribe, since: month, ..Hoard::default() });
    (h.offerings, h.things, h.metal) = (h.offerings + 1, h.things + things, h.metal + metal);
    let ruler = world.tribe_around(id).chief == Some(id);
    let t = &mut world.stats.sacrifice;
    (t.hoarded, t.things, t.metal) = (t.hoarded + 1, t.things + things, t.metal + metal as f64);
    if ruler {
        t.by_rulers += metal as f64;
    }
    let first = t.hoarded == 1;
    bind(world, id, god, metal);
    if first {
        let text = format!("{} gave up metal to the gods, and buried it where it would lie for ever", person(id));
        world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
    }
}

// ---- Funerals ----

/// How great a ruler the dead chief of the active tribe was: a king, one over many camps, or a chief.
fn rank(world: &World) -> usize {
    match () {
        _ if world.tribe.state.regime == Regime::Kingship => 0,
        _ if world.tribe.chiefdom => 1,
        _ => 2,
    }
}

/// The active tribe's chief is among `dead`. Where blood is everything and people are devout and mindful of the
/// dead, some of those bound to them may be killed to go with them. Returns whether anyone was.
pub(crate) fn funeral(world: &mut World, dead: &[SimId]) -> bool {
    if !on(world) {
        return false;
    }
    let Some(ruler) = world.tribe.chief.filter(|c| dead.contains(c)) else { return false };
    let customs = world.tribe.customs;
    let (blood, devotion, dead_matter) = (customs[culture::HIERARCHY], customs[culture::FAITH], customs[culture::ANCESTORS]);
    if blood < BLOOD || devotion < DEVOUT || world.sim(ruler).faith == crate::belief::NO_FAITH {
        return false;
    }
    let mut bound: Vec<SimId> = bondage::held_by(world, ruler).filter(|&b| world.sim(b).is_adult() && world.sim(b).tribe == world.tribe.id).collect();
    if bound.is_empty() {
        return false;
    }
    let rank = rank(world);
    let done = world.sacrifice.followed.get(&world.tribe.id).copied().unwrap_or(0).min(MOST_PRECEDENT);
    let chance = FOLLOWS * GREATNESS[rank] * (blood - BLOOD) / (1.0 - BLOOD) * devotion * (0.5 + 0.5 * dead_matter) * (1.0 + PRECEDENT * done as f32);
    if !world.sacrifice_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    // Those closest to them go first: a concubine, then whoever served in the house.
    bound.sort_by_key(|&b| (world.sim(b).concubine_of != Some(ruler), !crate::servants::indoors(world, b), b));
    let wish = SHARE_KILLED[rank] * bound.len() as f32 * world.sacrifice_rng.gen_range(0.5..1.0f32);
    let n = (wish.round() as usize).clamp(1, MOST_KILLED[rank]).min(bound.len());
    for &b in &bound[..n] {
        let s = world.sim(b);
        let kin: Vec<SimId> = s.partner.into_iter().chain(s.mother).chain(s.father).chain(s.children.iter().copied()).filter(|&k| world.sim(k).alive).collect();
        for k in kin {
            world.sim_mut(k).grievance += GRIEF;
        }
        world.kill(b, DeathCause::Sacrificed);
    }
    let tribe = world.tribe.id;
    *world.sacrifice.followed.entry(tribe).or_default() += 1;
    let t = &mut world.stats.sacrifice;
    (t.funerals, t.killed) = (t.funerals + 1, t.killed + n as u32);
    let first = t.funerals == 1;
    let whom = if n == 1 { "one of those who had served them was".to_string() } else { format!("{n} of those who had served them were") };
    let text = format!("When {} died, {whom} killed and laid in the grave beside them", person(ruler));
    world.chronicle(ChronicleKind::Tribe, 1 + first as u8, tribe, text);
    true
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub animals: f32,
    pub meat: f64,
    pub hoards: u32,
    pub metal: f64,
    pub killed: u32,
}

pub(crate) const CSV_HEAD: &str = ",animals_sacrificed,sacrificial_meat,votive_hoards,votive_metal,retainers_killed";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{:.0},{:.1},{},{:.2},{}", self.animals, self.meat, self.hoards, self.metal, self.killed)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.sacrifice;
    Year { animals: t.animals.iter().sum(), meat: t.meat, hoards: t.hoarded, metal: t.metal, killed: t.killed }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.sacrifice;
    let [goats, cattle, _] = t.animals;
    format!(
        "Sacrifice: {:.0} goats and sheep and {:.0} cattle given to the gods, {:.0} at rites by {} households and {:.0} in hard times or in thanks; {:.0} food of meat eaten and {:.0} burnt, {:.0} standing won; {} offerings of metal at {} places, {} things and {:.1} measures of metal in all ({:.1} of it from rulers); {} rulers' funerals at which {} of those bound to them were killed",
        goats, cattle, t.at_rites, t.givers, t.in_need, t.meat, t.burnt, t.prestige, t.hoarded, world.sacrifice.hoards.len(), t.things, t.metal, t.by_rulers, t.funerals, t.killed
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&cell, h) in &world.sacrifice.hoards {
        [cell as u32, h.tribe, h.since, h.offerings, h.things, h.metal.to_bits()].into_iter().for_each(&mut mix);
    }
    for (&t, &n) in &world.sacrifice.followed {
        [t, n].into_iter().for_each(&mut mix);
    }
    let draws = world.sacrifice_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bondage::{Bond, Kind};
    use crate::genes::Trait;
    use crate::sim::ages;
    use crate::world::Config;

    /// One people of `n` grown-ups, all of one faith and as devout as can be, with sacrifice on or off.
    fn people_of(n: u32, on: bool, seed: u64) -> (World, Vec<SimId>, u32) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, sacrifice: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.sacrifice_rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        let (id, customs) = (w.tribe.id, w.tribe.customs);
        let god = crate::belief::found(&mut w, id, customs, None);
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.starvation, s.patron, s.store, s.faith) = (ages::ADULT + 100, None, 0, 0.0, None, 5.0, god);
            s.norms[culture::FAITH] = 1.0;
            s.traits.set(Trait::Tradition, 50.0);
        }
        w.tribe.faith = god;
        w.tribe.chief = Some(m[0]);
        w.tribe.customs[culture::FAITH] = 1.0;
        (w, m, god)
    }

    fn everyone_a_head(m: &[SimId]) -> Vec<usize> {
        (0..m.len()).collect()
    }

    #[test]
    fn whoever_is_played_keeps_their_beasts_and_bronze() {
        let (mut w, m, god) = people_of(8, true, 1);
        w.sim_mut(m[1]).herd = [60.0, 12.0, 0.0];
        w.sim_mut(m[1]).goods[Artifact::BronzeWeapon as usize] = 3;
        crate::living::play_here(&mut w, m[1]);
        for _ in 0..40 {
            at_rite(&mut w, &m, &everyone_a_head(&m), god, 1.0);
            vowed(&mut w, m[1], god);
        }
        hoard(&mut w, m[1], god);
        assert_eq!(w.sim(m[1]).herd, [60.0, 12.0, 0.0]);
        assert_eq!(w.sim(m[1]).goods[Artifact::BronzeWeapon as usize], 3);
    }

    #[test]
    fn herders_give_beasts_at_rites_and_the_meat_is_eaten() {
        let (mut w, m, god) = people_of(8, true, 1);
        w.sim_mut(m[1]).herd = [60.0, 12.0, 0.0];
        // Too few to spare any.
        w.sim_mut(m[2]).herd = [10.0, 0.0, 0.0];
        let heads = everyone_a_head(&m);
        let mut eaten = 0.0;
        for _ in 0..40 {
            eaten += at_rite(&mut w, &m, &heads, god, 1.0);
        }
        let t = w.stats.sacrifice.clone();
        assert!(t.at_rites >= 1.0 && eaten > 0.0, "{t:?}");
        assert!(w.sim(m[1]).herd[CATTLE] < 12.0 && w.sim(m[1]).prestige > 0.0);
        assert_eq!(w.sim(m[2]).herd[0], 10.0);
        // They keep enough to breed from.
        assert!(w.sim(m[1]).herd[CATTLE] >= KEEPS * herds::to_start(CATTLE));
        let all: f32 = t.animals.iter().zip(0..).map(|(n, k)| n * herds::meat_of(k)).sum();
        assert!((eaten - (1.0 - BURNT) * all).abs() < 1e-3 && (t.meat - eaten as f64).abs() < 1e-2);
    }

    #[test]
    fn a_beast_given_in_a_hard_time_goes_round_the_camp() {
        let (mut w, m, god) = people_of(6, true, 2);
        w.sim_mut(m[1]).herd = [0.0, 20.0, 0.0];
        let food = |w: &World| m.iter().map(|&p| w.sim(p).store).sum::<f32>();
        let before = food(&w);
        for _ in 0..30 {
            vowed(&mut w, m[1], god);
        }
        let given = w.stats.sacrifice.in_need;
        assert!(given >= 1.0);
        assert!((food(&w) - before - given * (1.0 - BURNT) * herds::meat_of(CATTLE)).abs() < 1e-3);
        assert!(w.sim(m[3]).store > 5.0, "the neighbours get their share");
    }

    #[test]
    fn spare_metal_goes_into_the_ground_for_good() {
        let (mut w, m, god) = people_of(4, true, 3);
        w.sim_mut(m[1]).goods[Artifact::BronzeWeapon as usize] = 3;
        w.sim_mut(m[1]).goods[Artifact::BronzeTools as usize] = 3;
        w.sim_mut(m[2]).goods[Artifact::BronzeWeapon as usize] = 1;
        hoard(&mut w, m[1], god);
        hoard(&mut w, m[2], god);
        let held = w.sim(m[1]).goods[Artifact::BronzeWeapon as usize];
        assert!((1..3).contains(&held), "{held}");
        assert_eq!(w.sim(m[1]).goods[Artifact::BronzeTools as usize], 3, "nobody gives up their tools");
        assert_eq!(w.sim(m[2]).goods[Artifact::BronzeWeapon as usize], 1, "nor their only blade");
        let t = &w.stats.sacrifice;
        assert_eq!((t.hoarded, t.things), (1, 3 - held as u32));
        assert_eq!(w.sacrifice.hoards.values().map(|h| h.things).sum::<u32>(), t.things);
    }

    /// A king with six slaves dies.
    fn kings_death(blood: f32, seed: u64) -> (World, Vec<SimId>) {
        let (mut w, m, _) = people_of(10, true, seed);
        w.tribe.customs[culture::HIERARCHY] = blood;
        w.tribe.customs[culture::ANCESTORS] = 1.0;
        w.tribe.state.regime = Regime::Kingship;
        for &b in &m[4..] {
            w.sim_mut(b).bond = Some(Bond { kind: Kind::Slave, holder: m[0], owed: 0.0, since: 0 });
            w.bound.push(b);
        }
        w.kill(m[0], DeathCause::OldAge);
        (w, m)
    }

    #[test]
    fn those_bound_to_a_king_may_follow_them_only_where_blood_is_everything() {
        let mut followed = 0;
        for seed in 0..20 {
            let (mut w, m) = kings_death(1.0, seed);
            if funeral(&mut w, &[m[0]]) {
                followed += 1;
                let killed: Vec<SimId> = m.iter().copied().filter(|&p| w.sim(p).death == Some(DeathCause::Sacrificed)).collect();
                assert!(!killed.is_empty() && killed.len() <= MOST_KILLED[0] && killed.iter().all(|&p| m[4..].contains(&p)));
                assert_eq!(w.stats.sacrifice.killed as usize, killed.len());
                assert!(m[1..4].iter().all(|&p| w.sim(p).alive));
            }
        }
        assert!(followed > 0);
        for seed in 0..20 {
            let (mut w, m) = kings_death(BLOOD - 0.1, seed);
            assert!(!funeral(&mut w, &[m[0]]));
            assert_eq!(w.sacrifice_rng.get_word_pos(), 0);
        }
    }

    #[test]
    fn switched_off_nothing_is_given_and_nothing_drawn() {
        let (mut w, m, god) = people_of(8, false, 4);
        w.sim_mut(m[1]).herd = [60.0, 12.0, 0.0];
        w.sim_mut(m[1]).goods[Artifact::BronzeWeapon as usize] = 3;
        let heads = everyone_a_head(&m);
        for _ in 0..40 {
            assert_eq!(at_rite(&mut w, &m, &heads, god, 1.0), 0.0);
            vowed(&mut w, m[1], god);
            thanked(&mut w, m[1], god);
        }
        assert_eq!((w.sim(m[1]).herd, w.sim(m[1]).goods[Artifact::BronzeWeapon as usize]), ([60.0, 12.0, 0.0], 3));
        assert_eq!(w.sacrifice_rng.get_word_pos(), 0);
        assert_eq!(w.stats.sacrifice, Tally::default());
    }
}
