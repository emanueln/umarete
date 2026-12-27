//! The afterlife: what people believe becomes of them when they die, and what they do about it while they live.
//!
//! **A view of it.** Every faith comes to hold one of four views of what comes after death. Most early faiths
//! hold that the dead go down to **a grey land for all**, where they want for what they had and must be fed and
//! remembered by the living. Fierce peoples come to hold that the brave who fall in battle go to **a hall of the
//! gods**, to feast for ever. Peoples who judge harshly, and above all those who write their law and their faith
//! down, come to hold that every soul is **judged by its deeds**. A few, gentle with their dead and their enemies
//! alike and long used to letters, come to hold that the soul **returns** in another body. A new faith takes the
//! view of the faith it broke with, more often than not; otherwise, and for a faith of its own, its people's ways
//! decide it. Each year a faith may come round to the view its people's ways fit better, the further they have
//! drifted from the one it holds; and how much it makes of the afterlife at all drifts with how devout its people
//! are and how much they honour their dead. A faith's view goes wherever its people take it.
//!
//! **What it does.** How strongly someone holds it is how much their faith makes of it, times how devout they are.
//! Those who look for the hall of the brave fight harder: a host of them is stronger. Those who look for judgement,
//! or for a worse life next time, think twice before they steal. Where the dead want for what they had, more food
//! and coin go into the grave and less to the heirs, and a fighter goes into it with their weapon; where they are
//! judged or reborn, less does. Where the dead must be cared for, a grave is given its due, and gives the living
//! deeper roots in that ground (see `ancestors`).
//!
//! **Great tombs.** A ruler over many camps who holds strongly that the dead need what they had, and has the
//! means, may have a great tomb begun at the seat: a mound of earth, or a tomb of stone where people know masonry,
//! twice as great for a king. Whoever has time on their hands works on it for a wage out of the ruler's own
//! store, and where farmers owe labour, the ruler calls them up to it (see `corvee`). Whoever sees it finished
//! thinks the more of the ruler. When the ruler dies they are laid in it, if half of it stands, with part of what
//! they had; it gives their people deep roots there. Otherwise it is left as it stands.
//!
//! Draws from `World::afterlife_rng`. `--no-afterlife` turns it off; it needs belief.

use crate::ancestors::Roots;
use crate::banking::{self, Holder};
use crate::belief::{self, NO_FAITH};
use crate::camp::NO_CAMP;
use crate::culture::{self, Customs};
use crate::genes::Trait;
use crate::household;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::{Sim, SimId};
use crate::statecraft::Regime;
use crate::tech::{self, Artifact, Tech};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

// ---- Views ----

/// What a faith holds becomes of the dead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    /// A grey land for all, where the dead want for what they had.
    Shadow,
    /// A hall of the gods for those who fall bravely.
    Valour,
    /// A judgement of every soul by its deeds.
    Judgement,
    /// The soul comes back in another body.
    Rebirth,
}

pub const VIEWS: usize = 4;

impl View {
    pub const ALL: [View; VIEWS] = [View::Shadow, View::Valour, View::Judgement, View::Rebirth];

    pub fn name(self) -> &'static str {
        ["a grey land for all", "a hall for the brave", "a judgement by deeds", "rebirth"][self as usize]
    }

    /// What its people came to believe, to end a sentence.
    fn belief(self) -> &'static str {
        [
            "that the dead go down to a grey land, and want there for whatever they are not given",
            "that the brave who fall in battle go to feast for ever in the hall of the gods",
            "that every soul is judged by its deeds when it dies",
            "that the soul comes back after death in another body, better or worse by how it lived",
        ][self as usize]
    }
}

/// How much a faith makes of the afterlife, and what it holds of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hereafter {
    pub view: View,
    /// 0 to 1.
    pub hold: f32,
    pub since: u32,
}

/// Chance that a new faith keeps the view of the faith it broke with.
const KEEPS: f64 = 0.6;
/// Yearly chance that a faith comes round to the view that fits its people's ways better, where the one it holds
/// fits them not at all; and how far each year how much it makes of the afterlife goes towards what its people's
/// devotion and care for their dead have it.
const TURNS: f32 = 0.02;
const DRIFT: f32 = 0.1;

// ---- What it does, by view: Shadow, Valour, Judgement, Rebirth ----

/// How many times as strong a host is whose every fighter holds as strongly as can be that the brave go to the
/// hall of the gods, less one.
const BRAVE: f32 = 0.4;
/// Share of the will to steal that fear of what comes after takes away from someone who holds it as strongly as
/// can be, by view.
const CONSCIENCE: f32 = 0.5;
const JUDGED: [f32; VIEWS] = [0.0, 0.0, 1.0, 0.6];
/// How many times what goes into the grave someone who holds it as strongly as can be is buried with, less one, by
/// view, and the least share of it.
const GOODS: f32 = 1.5;
const NEEDS: [f32; VIEWS] = [1.0, 0.6, -0.3, -0.6];
const LEAST_GOODS: f32 = 0.1;
/// Chance that a fighter goes into the grave with their best weapon, if they held it as strongly as can be.
const ARMS: f32 = 0.35;
const ARMED: [f32; VIEWS] = [0.5, 1.0, 0.0, 0.0];
/// Weapons, the best first.
const WEAPONS: [Artifact; 7] = [Artifact::SteelWeapon, Artifact::IronWeapon, Artifact::BronzeWeapon, Artifact::CopperWeapon, Artifact::CompositeBow, Artifact::Bow, Artifact::SpearThrower];
/// How many times the roots a grave gives its people, less one, where the dead must be cared for, and the least.
const CARE: f32 = 1.0;
const CARED: [f32; VIEWS] = [1.0, 0.4, 0.2, -0.5];
const LEAST_CARE: f32 = 0.3;

// ---- Tombs ----

/// How much a ruler would want a great tomb, by view.
const ENTOMBED: [f32; VIEWS] = [1.0, 0.6, 0.3, 0.0];
/// Yearly chance that a ruler begins one, holding all of that as strongly as can be and as ambitious as can be.
const BEGINS: f32 = 0.06;
/// Months of food the ruler's larder must have beyond what it keeps back, and what it keeps back before paying anyone.
const MEANS: f32 = 60.0;
const KEEPS_BACK: f32 = 12.0;
/// Months of work in a mound and in a tomb of stone, and how many times that for a king.
const MOUND: f32 = 300.0;
const STONE: f32 = 900.0;
const ROYAL: f32 = 2.0;
/// Food for a month's work, and share of their free time people give to it.
const WAGE: f32 = 0.5;
const SHARE: f32 = 0.3;
const TOO_WEAK: f32 = 0.5;
/// Prestige of the ruler who sees it finished.
const NAMED: f32 = 8.0;
/// Share of it that must stand for the ruler to be laid in it, share of their food and coin laid with them, and the
/// graves its people's roots there count for when it is whole.
const HALF: f32 = 0.5;
const LAID_WITH: f32 = 0.3;
const TOMB_ROOTS: f32 = 15.0;

/// A great tomb, finished or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Tomb {
    pub tribe: u32,
    pub ruler: SimId,
    pub cell: usize,
    pub begun: u32,
    /// Months of work it takes, and those put in.
    pub whole: f32,
    pub done: f32,
    pub stone: bool,
    pub finished: Option<u32>,
    /// When the ruler was laid in it, or it was left as it stood.
    pub laid: Option<u32>,
    pub left: Option<u32>,
}

impl Tomb {
    fn building(&self) -> bool {
        self.done < self.whole && self.laid.is_none() && self.left.is_none()
    }

    fn what(&self) -> &'static str {
        if self.stone { "a great tomb of stone" } else { "a great mound" }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Each faith's view, by faith.
    pub views: BTreeMap<u32, Hereafter>,
    pub tombs: Vec<Tomb>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Faiths that came to each view when they began, and that later came round to another.
    pub taught: [u32; VIEWS],
    pub turned: u32,
    /// Battles fought where one side was the braver for it, and those it won.
    pub braver: u32,
    pub braver_won: u32,
    /// Thefts that fear of what comes after held back, by the chances that it took away.
    pub deterred: f64,
    /// Food and coin buried beyond what would have been, and food and coin kept back from the grave, for it; and
    /// weapons buried.
    pub more_food: f64,
    pub more_coin: f64,
    pub less_food: f64,
    pub less_coin: f64,
    pub weapons: u32,
    /// Tombs begun, finished, rulers laid in them and tombs left as they stood; months of work for a wage, the
    /// wages, and months of work by those called up.
    pub begun: u32,
    pub finished: u32,
    pub laid: u32,
    pub left: u32,
    pub paid: f64,
    pub wages: f64,
    pub called: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.afterlife && world.cfg.belief
}

/// What someone's faith holds of the afterlife, and how strongly they hold it, 0 to 1.
pub(crate) fn held(world: &World, s: &Sim) -> Option<(View, f32)> {
    if s.faith == NO_FAITH {
        return None;
    }
    let h = world.afterlife.views.get(&s.faith)?;
    Some((h.view, h.hold * s.norms[culture::FAITH].clamp(0.0, 1.0)))
}

/// How strongly someone holds what weighs `by` for each view.
fn weighs(world: &World, s: &Sim, by: [f32; VIEWS]) -> f32 {
    held(world, s).map_or(0.0, |(v, strength)| by[v as usize] * strength)
}

// ---- Faiths ----

/// The grown-up followers of a faith: how many, their ways on average, and the share who know writing.
#[derive(Clone, Debug, Default)]
struct Followers {
    n: f32,
    norms: Customs,
    literate: f32,
    /// Their people, by how many of them are of it.
    peoples: BTreeMap<u32, u32>,
}

fn followers(world: &World) -> BTreeMap<u32, Followers> {
    let mut all: BTreeMap<u32, Followers> = BTreeMap::new();
    for s in world.population().filter(|s| s.alive && s.is_adult() && s.faith != NO_FAITH) {
        let f = all.entry(s.faith).or_default();
        f.n += 1.0;
        for (sum, x) in f.norms.iter_mut().zip(s.norms) {
            *sum += x;
        }
        f.literate += tech::knows(s.knows, Tech::Writing) as u8 as f32;
        *f.peoples.entry(s.tribe).or_default() += 1;
    }
    for f in all.values_mut() {
        f.norms.iter_mut().for_each(|x| *x /= f.n);
        f.literate /= f.n;
    }
    all
}

/// How well each view fits the ways of a faith's people.
fn fits(f: &Followers) -> [f32; VIEWS] {
    let c = &f.norms;
    let l = f.literate;
    [
        0.2 + c[culture::ANCESTORS],
        1.2 * c[culture::FEROCITY],
        (0.2 + c[culture::HARSHNESS]) * (0.15 + l),
        0.6 * (1.0 - c[culture::FEROCITY]) * (1.0 - c[culture::ANCESTORS]) * l * l,
    ]
}

/// How much a faith's people would make of the afterlife.
fn wanted(f: &Followers) -> f32 {
    (0.5 * (f.norms[culture::FAITH] + f.norms[culture::ANCESTORS])).clamp(0.0, 1.0)
}

/// The view that fits best: the first of the best.
fn best(fits: &[f32; VIEWS]) -> View {
    View::ALL.into_iter().fold(View::Shadow, |b, v| if fits[v as usize] > fits[b as usize] { v } else { b })
}

/// A view drawn by how well each fits.
fn drawn(world: &mut World, fits: &[f32; VIEWS]) -> View {
    let all: f32 = fits.iter().map(|x| x.max(0.0)).sum();
    if all <= 0.0 {
        return View::Shadow;
    }
    let mut at = world.afterlife_rng.gen_range(0.0..all);
    for v in View::ALL {
        at -= fits[v as usize].max(0.0);
        if at < 0.0 {
            return v;
        }
    }
    View::Shadow
}

/// At the turn of each year: faiths new since the last come to a view, and the others may come round to another.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    for (faith, f) in followers(world) {
        let fits = fits(&f);
        let wanted = wanted(&f);
        let Some(&had) = world.afterlife.views.get(&faith) else {
            let parent = belief::info(world, faith).and_then(|i| i.from).and_then(|p| world.afterlife.views.get(&p)).map(|h| h.view);
            let view = match parent {
                Some(v) if world.afterlife_rng.gen_bool(KEEPS) => v,
                _ => drawn(world, &fits),
            };
            world.afterlife.views.insert(faith, Hereafter { view, hold: wanted, since: month });
            world.stats.afterlife.taught[view as usize] += 1;
            continue;
        };
        let hold = had.hold + DRIFT * (wanted - had.hold);
        let to = best(&fits);
        let gap = if to == had.view { 0.0 } else { (fits[to as usize] - fits[had.view as usize]) / fits[to as usize] };
        let turns = gap > 0.0 && world.afterlife_rng.gen_bool((TURNS * gap).clamp(0.0, 1.0) as f64);
        let h = world.afterlife.views.get_mut(&faith).expect("held");
        h.hold = hold;
        if !turns {
            continue;
        }
        (h.view, h.since) = (to, month);
        world.stats.afterlife.turned += 1;
        let Some((&tribe, _)) = f.peoples.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) else { continue };
        let text = format!("Those of the faith of the {} came to believe {}", people(tribe), to.belief());
        world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
    }
    // A tomb whose ruler is dead or whose people are no more stands as it is.
    let gone: Vec<usize> = world.afterlife.tombs.iter().enumerate().filter(|(_, t)| t.building() && (!world.sim(t.ruler).alive || !world.tribes.iter().any(|x| x.id == t.tribe))).map(|(i, _)| i).collect();
    for i in gone {
        world.afterlife.tombs[i].left = Some(month);
        world.stats.afterlife.left += 1;
    }
}

// ---- What it does ----

/// How many times as strong a host is for its fighters' hope of the hall of the brave.
pub(crate) fn brave(world: &World, side: &[SimId]) -> f32 {
    if !on(world) || side.is_empty() {
        return 1.0;
    }
    let sum: f32 = side.iter().map(|&id| weighs(world, world.sim(id), [0.0, 1.0, 0.0, 0.0])).sum();
    1.0 + BRAVE * sum / side.len() as f32
}

/// A battle was fought by hosts so many times as strong for it: count it, if one was the braver.
pub(crate) fn fought(world: &mut World, brave: [f32; 2], first_won: bool) {
    if !on(world) || (brave[0] - brave[1]).abs() < 0.01 {
        return;
    }
    let t = &mut world.stats.afterlife;
    t.braver += 1;
    t.braver_won += ((brave[0] > brave[1]) == first_won) as u32;
}

/// The chance that someone steals, less what fear of what comes after takes away from it.
pub(crate) fn tempted(world: &mut World, id: SimId, chance: f32) -> f32 {
    if !on(world) {
        return chance;
    }
    let held = 1.0 - CONSCIENCE * weighs(world, world.sim(id), JUDGED);
    world.stats.afterlife.deterred += (chance.clamp(0.0, 1.0) * (1.0 - held)) as f64;
    chance * held
}

/// How many times what goes into someone's grave they are buried with, for what their faith holds the dead need.
pub(crate) fn goods(world: &World, id: SimId) -> f32 {
    if !on(world) {
        return 1.0;
    }
    (1.0 + GOODS * weighs(world, world.sim(id), NEEDS)).max(LEAST_GOODS)
}

/// So much coin and food went into someone's grave, `times` what it would have been: count the difference.
pub(crate) fn buried(world: &mut World, coin: f32, food: f32, times: f32) {
    if !on(world) || times == 1.0 || times <= 0.0 {
        return;
    }
    let part = ((times - 1.0) / times) as f64;
    let t = &mut world.stats.afterlife;
    if part > 0.0 {
        (t.more_coin, t.more_food) = (t.more_coin + coin as f64 * part, t.more_food + food as f64 * part);
    } else {
        (t.less_coin, t.less_food) = (t.less_coin - coin as f64 * part, t.less_food - food as f64 * part);
    }
}

/// How many times the roots someone's grave gives their people, for the care their faith holds the dead need.
pub(crate) fn care(world: &World, id: SimId) -> f32 {
    if !on(world) {
        return 1.0;
    }
    (1.0 + CARE * weighs(world, world.sim(id), CARED)).max(LEAST_CARE)
}

/// One of the active tribe's dead goes into the ground: a fighter may take their weapon, and a ruler goes into
/// their tomb.
pub(crate) fn bury(world: &mut World, id: SimId) {
    let s = world.sim(id);
    if !on(world) || !s.is_born() || !s.is_adult() {
        return;
    }
    if let Some(&a) = WEAPONS.iter().find(|&&a| s.goods[a as usize] > 0) {
        let chance = ARMS * weighs(world, s, ARMED);
        if chance > 0.0 && world.afterlife_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            world.sim_mut(id).goods[a as usize] -= 1;
            let t = &mut world.stats.afterlife;
            t.weapons += 1;
            if t.weapons == 1 {
                let tribe = world.tribe.id;
                let text = format!("The {} laid {} in the grave with their weapon, to carry it into the life to come", people(tribe), person(id));
                world.chronicle(ChronicleKind::Tribe, 1, tribe, text);
            }
        }
    }
    entomb(world, id);
}

// ---- Tombs ----

/// The tomb of a ruler that is being built, if there is one.
fn tomb_of(world: &World, ruler: SimId) -> Option<usize> {
    world.afterlife.tombs.iter().position(|t| t.ruler == ruler && t.building())
}

/// Once a month in the active tribe: once a year, its ruler may have a tomb begun.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) || !world.month.is_multiple_of(12) || !world.cfg.farming {
        return;
    }
    let tribe = &world.tribe;
    let Some(ruler) = tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    if !tribe.chiefdom || tribe.outcast.is_some() || world.afterlife.tombs.iter().any(|t| t.ruler == ruler) {
        return;
    }
    let s = world.sim(ruler);
    let cell = tribe.realm.seat.unwrap_or(s.camp);
    if cell == NO_CAMP || cell >= world.land.len() {
        return;
    }
    let want = weighs(world, s, ENTOMBED);
    if want <= 0.0 || world.sim(household::owner(world, ruler)).store < MEANS + KEEPS_BACK {
        return;
    }
    let ambition = s.t(Trait::Ambition) / 100.0;
    if !world.afterlife_rng.gen_bool((BEGINS * want * ambition).clamp(0.0, 1.0) as f64) {
        return;
    }
    let stone = tech::tribe_masters(world, Tech::Masonry);
    let king = world.tribe.state.regime == Regime::Kingship;
    let whole = if stone { STONE } else { MOUND } * if king { ROYAL } else { 1.0 };
    let (id, month) = (world.tribe.id, world.month);
    let tomb = Tomb { tribe: id, ruler, cell, begun: month, whole, done: 0.0, stone, finished: None, laid: None, left: None };
    let what = tomb.what();
    world.afterlife.tombs.push(tomb);
    let t = &mut world.stats.afterlife;
    t.begun += 1;
    if t.begun == 1 {
        let text = format!("{} of the {} had {what} begun, to lie in when they died", person(ruler), people(id));
        world.chronicle(ChronicleKind::Tribe, 2, id, text);
    }
}

/// So much work went into a tomb: whether that finished it.
fn work(world: &mut World, i: usize, time: f32) -> bool {
    let t = &mut world.afterlife.tombs[i];
    t.done = (t.done + time).min(t.whole);
    if t.done < t.whole {
        return false;
    }
    let month = world.month;
    t.finished = Some(month);
    let (ruler, tribe, what) = (t.ruler, t.tribe, t.what());
    if world.sim(ruler).alive {
        world.sim_mut(ruler).prestige += NAMED;
    }
    world.stats.afterlife.finished += 1;
    let rank = if world.stats.afterlife.finished == 1 { 2 } else { 1 };
    let text = format!("{what} was raised for {} of the {}, to lie in when they died", person(ruler), people(tribe));
    world.chronicle(ChronicleKind::Tribe, rank, tribe, text);
    true
}

/// Someone of the active tribe works on the tomb being built where they live, for a wage out of the ruler's store.
/// Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if !on(world) || free <= 0.0 || world.afterlife.tombs.is_empty() {
        return 0.0;
    }
    let s = world.sim(id);
    let (camp, tribe) = (s.camp, world.tribe.id);
    if camp == NO_CAMP || !s.is_adult() || s.role.is_some() || s.is_bound(world.month) || s.starvation > TOO_WEAK {
        return 0.0;
    }
    let Some(i) = world.afterlife.tombs.iter().position(|t| t.cell == camp && t.tribe == tribe && t.building() && world.sim(t.ruler).alive) else { return 0.0 };
    let larder = household::owner(world, world.afterlife.tombs[i].ruler);
    if larder == household::owner(world, id) {
        return 0.0;
    }
    let spare = world.sim(larder).store - KEEPS_BACK;
    let left = world.afterlife.tombs[i].whole - world.afterlife.tombs[i].done;
    let time = (SHARE * free).min(left).min(spare / WAGE);
    if time <= 0.0 {
        return 0.0;
    }
    let wage = WAGE * time;
    world.sim_mut(larder).store -= wage;
    let s = world.sim_mut(id);
    s.store += wage;
    s.starvation += TRAIN_FOOD * time;
    // The hungry eat it on the spot.
    if s.starvation > TRAIN_RESERVE {
        let eats = (s.starvation - TRAIN_RESERVE).min(wage);
        (s.starvation, s.store) = (s.starvation - eats, s.store - eats);
    }
    let t = &mut world.stats.afterlife;
    (t.paid, t.wages) = (t.paid + time as f64, t.wages + wage as f64);
    work(world, i, time);
    time
}

/// Where the active tribe's ruler's tomb is being built, and the months of work it still wants (see `corvee`).
pub(crate) fn left(world: &World, ruler: SimId) -> Option<(usize, f32)> {
    if !on(world) {
        return None;
    }
    let t = &world.afterlife.tombs[tomb_of(world, ruler)?];
    (t.tribe == world.tribe.id).then_some((t.cell, t.whole - t.done))
}

/// So much of a month's work by someone the ruler called up goes into the ruler's tomb on a parcel. Returns
/// whether that finished it, or nothing if there is nothing to do there.
pub(crate) fn labour(world: &mut World, cell: usize, time: f32) -> Option<bool> {
    let tribe = world.tribe.id;
    let i = world.afterlife.tombs.iter().position(|t| t.cell == cell && t.tribe == tribe && t.building())?;
    world.stats.afterlife.called += time as f64;
    Some(work(world, i, time))
}

/// A ruler who died is laid in their tomb, if half of it stands, with part of what they had; otherwise it is left.
fn entomb(world: &mut World, id: SimId) {
    let Some(i) = world.afterlife.tombs.iter().position(|t| t.ruler == id && t.laid.is_none() && t.left.is_none()) else { return };
    let month = world.month;
    let (share, tribe, cell, what) = {
        let t = &world.afterlife.tombs[i];
        (t.done / t.whole, t.tribe, t.cell, t.what())
    };
    if share < HALF {
        world.afterlife.tombs[i].left = Some(month);
        world.stats.afterlife.left += 1;
        return;
    }
    world.afterlife.tombs[i].laid = Some(month);
    let s = world.sim(id);
    let (coin, food) = (LAID_WITH * s.coin.max(0.0), LAID_WITH * s.store.max(0.0));
    if coin > 0.0 {
        banking::remove(world, Holder::Person(id), coin, Some(LAID_WITH));
    }
    let s = world.sim_mut(id);
    (s.coin, s.store) = (s.coin - coin, s.store - food);
    if world.cfg.ancestors && cell < world.land.len() {
        let dead = TOMB_ROOTS * share;
        let roots = &mut world.land.roots[cell];
        match roots.iter_mut().find(|r| r.tribe == tribe) {
            Some(r) => r.dead += dead,
            None => roots.push(Roots { tribe, dead }),
        }
    }
    let t = &mut world.stats.afterlife;
    t.laid += 1;
    (t.more_coin, t.more_food) = (t.more_coin + coin as f64, t.more_food + food as f64);
    let rank = if t.laid == 1 { 2 } else { 1 };
    let text = format!("{} was laid in {what}, and much of what they had with them", person(id));
    world.chronicle(ChronicleKind::Tribe, rank, tribe, text);
}

// ---- Reports ----

/// Yearly snapshot for CSV export: shares of the living by their faith's view, tombs and weapons buried.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub shares: [f32; VIEWS],
    pub building: u32,
    pub finished: u32,
    pub weapons: u32,
}

pub(crate) const CSV_HEAD: &str = ",afterlife_shadow,afterlife_valour,afterlife_judgement,afterlife_rebirth,tombs_building,tombs_finished,grave_weapons";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [a, b, c, d] = self.shares;
        format!(",{a:.3},{b:.3},{c:.3},{d:.3},{},{},{}", self.building, self.finished, self.weapons)
    }
}

/// Share of the living whose faith holds each view.
fn shares(world: &World) -> [f32; VIEWS] {
    let mut n = [0.0f32; VIEWS];
    let mut all = 0.0f32;
    for s in world.population().filter(|s| s.alive) {
        all += 1.0;
        if let Some((v, _)) = held(world, s) {
            n[v as usize] += 1.0;
        }
    }
    n.map(|x| x / all.max(1.0))
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.afterlife;
    Year { shares: shares(world), building: world.afterlife.tombs.iter().filter(|t| t.building()).count() as u32, finished: t.finished, weapons: t.weapons }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.afterlife;
    let [a, b, c, d] = shares(world).map(|x| 100.0 * x);
    let [ta, tb, tc, td] = t.taught;
    format!(
        "Afterlife: faiths came to hold a grey land for all {ta} times, a hall for the brave {tb}, a judgement by deeds {tc} and rebirth {td}, and {} came round to another view; now {a:.0}%, {b:.0}%, {c:.0}% and {d:.0}% of the living hold each; {} battles where one side fought the harder for it, {} of them won by that side; {:.1} thefts held back by fear of what comes after; {:.0} food and {:.0} coin more buried for the dead and {:.0} food and {:.0} coin kept from the grave, and {} fighters buried with their weapon; {} great tombs begun, {} finished, {} rulers laid in them and {} left as they stood, after {:.0} months of work for {:.0} food in wages and {:.0} months by those called up",
        t.turned, t.braver, t.braver_won, t.deterred, t.more_food, world.coins(t.more_coin), t.less_food, world.coins(t.less_coin), t.weapons, t.begun, t.finished, t.laid, t.left, t.paid, t.wages, t.called
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.afterlife.tombs.is_empty() {
        return String::new();
    }
    let building = world.afterlife.tombs.iter().filter(|t| t.building()).count();
    let t = &world.stats.afterlife;
    format!("Great tombs. {building} being built, {} finished, {} rulers laid in them.", t.finished, t.laid)
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&f, h) in &world.afterlife.views {
        [f, h.view as u32, h.hold.to_bits(), h.since].into_iter().for_each(&mut mix);
    }
    for t in &world.afterlife.tombs {
        [t.tribe, t.ruler, t.cell as u32, t.begun, t.done.to_bits(), t.laid.unwrap_or(0), t.left.unwrap_or(0)].into_iter().for_each(&mut mix);
    }
    let draws = world.afterlife_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    /// One people of `n` grown-ups, all of one faith and as devout as can be, with the afterlife on or off.
    fn people_of(n: u32, on: bool, seed: u64) -> (World, Vec<SimId>, u32) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, afterlife: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.afterlife_rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        let (id, customs) = (w.tribe.id, w.tribe.customs);
        let god = crate::belief::found(&mut w, id, customs, None);
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.starvation, s.patron, s.store, s.faith) = (ages::ADULT + 100, None, 0, 0.0, None, 5.0, god);
            s.norms[culture::FAITH] = 1.0;
        }
        w.tribe.faith = god;
        w.tribe.chief = Some(m[0]);
        (w, m, god)
    }

    fn holding(w: &mut World, faith: u32, view: View) {
        w.afterlife.views.insert(faith, Hereafter { view, hold: 1.0, since: 0 });
    }

    #[test]
    fn a_new_faith_comes_to_a_view_by_its_peoples_ways_or_its_parents() {
        let (mut w, m, god) = people_of(8, true, 1);
        for &p in &m {
            let s = w.sim_mut(p);
            (s.norms[culture::FEROCITY], s.norms[culture::ANCESTORS], s.norms[culture::HARSHNESS]) = (1.0, 0.0, 0.0);
        }
        let tribe = w.tribe.id;
        w.activate(0);
        let mut valour = 0;
        for seed in 0..20 {
            w.afterlife.views.clear();
            w.afterlife_rng = rand::SeedableRng::seed_from_u64(seed);
            new_year(&mut w);
            valour += (w.afterlife.views[&god].view == View::Valour) as u32;
        }
        assert!(valour >= 14, "fierce peoples look for the hall of the brave: {valour}");
        // A faith that breaks with one holding rebirth keeps it more often than its ways alone would have it.
        let customs = w.tribes[0].customs;
        w.activate(0);
        let branch = crate::belief::found(&mut w, tribe, customs, Some(god));
        for &p in &m[4..] {
            w.sim_mut(p).faith = branch;
        }
        w.activate(0);
        let mut kept = 0;
        for seed in 0..20 {
            w.afterlife.views.clear();
            holding(&mut w, god, View::Rebirth);
            w.afterlife_rng = rand::SeedableRng::seed_from_u64(seed);
            new_year(&mut w);
            kept += (w.afterlife.views[&branch].view == View::Rebirth) as u32;
        }
        assert!((6..20).contains(&kept), "{kept}");
    }

    #[test]
    fn a_faith_comes_round_to_the_view_that_fits_its_people() {
        let (mut w, m, god) = people_of(8, true, 2);
        for &p in &m {
            let s = w.sim_mut(p);
            (s.norms[culture::FEROCITY], s.norms[culture::ANCESTORS]) = (1.0, 0.0);
        }
        w.activate(0);
        holding(&mut w, god, View::Shadow);
        for _ in 0..400 {
            new_year(&mut w);
        }
        let h = w.afterlife.views[&god];
        assert_eq!(h.view, View::Valour);
        assert_eq!(w.stats.afterlife.turned, 1);
        assert!((h.hold - 0.5).abs() < 0.01, "as devout as can be, with no care for the dead: {}", h.hold);
    }

    #[test]
    fn the_hope_of_the_hall_makes_a_host_stronger() {
        let (mut w, m, god) = people_of(8, true, 3);
        assert_eq!(brave(&w, &m), 1.0, "no view yet");
        holding(&mut w, god, View::Valour);
        assert!((brave(&w, &m) - (1.0 + BRAVE)).abs() < 1e-5);
        holding(&mut w, god, View::Judgement);
        assert_eq!(brave(&w, &m), 1.0);
    }

    #[test]
    fn fear_of_judgement_holds_back_thieves() {
        let (mut w, m, god) = people_of(4, true, 4);
        holding(&mut w, god, View::Judgement);
        assert!((tempted(&mut w, m[1], 0.2) - 0.2 * (1.0 - CONSCIENCE)).abs() < 1e-6);
        assert!((w.stats.afterlife.deterred - 0.1).abs() < 1e-6);
        holding(&mut w, god, View::Valour);
        assert_eq!(tempted(&mut w, m[1], 0.2), 0.2);
    }

    #[test]
    fn the_dead_who_want_for_things_get_more_of_them_and_the_reborn_less() {
        let (mut w, m, god) = people_of(4, true, 5);
        holding(&mut w, god, View::Shadow);
        assert!((goods(&w, m[1]) - (1.0 + GOODS)).abs() < 1e-6 && care(&w, m[1]) > 1.0);
        holding(&mut w, god, View::Rebirth);
        assert!(goods(&w, m[1]) < 1.0 && care(&w, m[1]) < 1.0);
        // A fighter goes into the grave with the best weapon they had.
        holding(&mut w, god, View::Valour);
        w.sim_mut(m[2]).goods[Artifact::BronzeWeapon as usize] = 1;
        w.sim_mut(m[2]).goods[Artifact::Bow as usize] = 1;
        let mut buried = false;
        for seed in 0..10 {
            w.afterlife_rng = rand::SeedableRng::seed_from_u64(seed);
            bury(&mut w, m[2]);
            if w.sim(m[2]).goods[Artifact::BronzeWeapon as usize] == 0 {
                buried = true;
                break;
            }
        }
        assert!(buried && w.sim(m[2]).goods[Artifact::Bow as usize] == 1 && w.stats.afterlife.weapons == 1);
    }

    #[test]
    fn a_ruler_has_a_tomb_built_and_is_laid_in_it() {
        let (mut w, m, god) = people_of(12, true, 6);
        holding(&mut w, god, View::Shadow);
        let ruler = m[0];
        w.tribe.chiefdom = true;
        w.sim_mut(ruler).store = 400.0;
        w.sim_mut(ruler).traits.set(Trait::Ambition, 100.0);
        for _ in 0..40 {
            tribe_month(&mut w);
            w.month += 12;
            if !w.afterlife.tombs.is_empty() {
                break;
            }
        }
        assert_eq!(w.afterlife.tombs.len(), 1, "a devout, ambitious ruler with the means begins one");
        let whole = w.afterlife.tombs[0].whole;
        assert_eq!(left(&w, ruler), Some((0, whole)));
        // Everyone else works on it for a wage.
        let before = w.sim(ruler).store;
        let mut time = 0.0;
        while w.afterlife.tombs[0].finished.is_none() && time < 10_000.0 {
            for &p in &m[1..] {
                time += build(&mut w, p, 1.0);
            }
        }
        assert!(w.afterlife.tombs[0].finished.is_some() && (time - whole).abs() < 1e-2);
        assert!((before - w.sim(ruler).store - WAGE * whole).abs() < 0.5);
        assert!(w.sim(ruler).prestige >= NAMED);
        w.sim_mut(ruler).store = 10.0;
        w.kill(ruler, crate::sim::DeathCause::OldAge);
        bury(&mut w, ruler);
        assert!(w.afterlife.tombs[0].laid.is_some() && w.stats.afterlife.laid == 1);
        assert!((w.sim(ruler).store - 10.0 * (1.0 - LAID_WITH)).abs() < 1e-4);
        assert!(crate::ancestors::depth(&w, w.tribe.id, 0) > 0.0, "it gives its people roots there");
    }

    #[test]
    fn switched_off_nothing_changes_and_nothing_is_drawn() {
        let (mut w, m, god) = people_of(8, false, 7);
        w.tribe.chiefdom = true;
        w.sim_mut(m[0]).store = 400.0;
        w.sim_mut(m[2]).goods[Artifact::BronzeWeapon as usize] = 1;
        w.activate(0);
        new_year(&mut w);
        w.activate(0);
        holding(&mut w, god, View::Valour);
        for _ in 0..20 {
            tribe_month(&mut w);
            w.month += 12;
        }
        bury(&mut w, m[2]);
        assert_eq!((brave(&w, &m), tempted(&mut w, m[1], 0.2), goods(&w, m[1]), care(&w, m[1])), (1.0, 0.2, 1.0, 1.0));
        assert_eq!(build(&mut w, m[1], 1.0), 0.0);
        assert_eq!(w.sim(m[2]).goods[Artifact::BronzeWeapon as usize], 1);
        assert!(w.afterlife.tombs.is_empty() && w.afterlife.views.len() == 1);
        assert_eq!(w.afterlife_rng.get_word_pos(), 0);
        assert_eq!(w.stats.afterlife, Tally::default());
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
