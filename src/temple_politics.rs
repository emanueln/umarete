//! Temple, crown and nobles, each with something the others want.
//!
//! **The temple has goods.** The devout give what they can spare, into the chest of a temple where
//! one stands (see `publicworks`), else among its priests, and no governor collects from them. A
//! rich temple is envied, and what a house's own people give it is so much less for the house.
//!
//! **Nobles quarrel with it** over gifts out of the family, priests who answer to nobody on the
//! house's land, who is to follow as head, and whom a cousin may marry. A house remembers, and
//! wants the say for itself. A head who is devout lets it go. Where priests rule, they sit in
//! judgement over everybody, and every head with little faith is against it.
//!
//! **A priest of a great house is pulled two ways.** Whoever holds harder to their house than to
//! their calling speaks for it, and counts for nothing with the temple. One who holds to the temple
//! is lost to the house, which minds that.
//!
//! **A ruler takes a side**, whichever pays: the loot of a rich temple and the thanks of nobles who
//! are sore at it, or the good will of the devout. They may tax what was exempt, and then take from
//! it outright. The priests may put such a ruler out of the temple, and then people are readier to
//! rise, until the ruler makes it good or is gone. A ruler with restive houses may instead buy the
//! temple's blessing, which steadies the seat and which the ambitious resent.
//!
//! None of it says who wins. What speaks for each way of ruling (see `statecraft`) comes of what
//! these have against each other. Rolls are on `World::temple_rng`. `--no-temple-politics` turns it
//! off.

use crate::banking::{self, Holder};
use crate::belief;
use crate::camp;
use crate::culture;
use crate::genes::Trait;
use crate::household;
use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::living::Deed;
use crate::specialists;
use crate::statecraft::Regime;
use crate::world::{ChronicleKind, World, people, person};
use crate::publicworks::{self, Kind};
use crate::{coin, pantheon, peerage};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Food people keep by before they give or are taxed.
const KEEPS: f32 = 3.0;

pub(crate) fn keeps(world: &World, id: SimId) -> f32 {
    if world.cfg.household_stores { KEEPS * crate::writing::need_of_all(world, id).max(1.0) } else { KEEPS }
}
/// Monthly chance that someone devout gives to the priests, how devout that takes, the share of what
/// they can spare that the most devout part with, and the most anyone parts with at once. A people
/// with a temple standing gives to it oftener, and more.
const GIVES: f64 = 1.0 / 6.0;
const DEVOUT: f32 = 0.55;
const SHARE: f32 = 0.25;
const MOST: f32 = 2.0;
const TO_TEMPLE: f64 = 1.0 / 4.0;
const INTO_CHEST: f32 = 4.0;
/// How much of a temple has to stand for its chest to be used.
const STANDS: f32 = 0.5;
/// Months of food the temple has to each grown person for the temple to be as envied as can be.
const RICH: f32 = 0.5;
/// Monthly chance that the most ambitious and least devout head of a house finds something to
/// quarrel over, what it adds to what the house holds against the temple, and what is left of that
/// after a month.
const QUARREL: f64 = 1.0 / 8.0;
const SORE: f32 = 0.35;
const FADES: f32 = 0.992;
/// How much readier a head is to quarrel where priests rule, and again if the house once did.
const UNDER_PRIESTS: f32 = 1.5;
/// What a priest close kin to the head of a house holds to it for, over their loyalty.
const BLOOD: f32 = 0.25;
/// Monthly chance that a ruler makes up their mind about the temple, what has to be in it for them
/// to move against it, and the share of its goods that they tax each month or take at a stroke.
const DECIDES: f64 = 1.0 / 18.0;
const WORTH_IT: f32 = 0.35;
/// How far it weighs with a ruler, at most, that the temple keeps sheltering those who should be judged (see `procedure`).
const HARBOURED: f32 = 0.3;
const TAX: f32 = 0.01;
const SEIZES: f32 = 0.4;
/// What it does to a house's slight when the ruler sides with it, or against it.
const PLEASED: f32 = 0.6;
const PASSED_OVER: f32 = 0.2;
/// Chance that priests as devout as can be, among people who are too, put out a ruler, and the share
/// of that for a tax and for carrying goods off.
const BANS: f64 = 0.8;
const FOR_TAXING: f64 = 0.25;
const FOR_TAKING: f64 = 0.65;
/// What being put out adds to what a sore or undevout house holds against the temple.
const TAKEN_UP: f32 = 0.1;
/// Months before a temple can be raided again, and the least that is worth carrying off, to each
/// grown person and all told.
const AGAIN: u32 = 120;
const HAUL: f32 = 0.15;
const LEAST: f32 = 4.0;
/// What is left of the standing of a ruler who raids after being put out, and how it sours the devout.
const BRAZEN: f32 = 0.85;
const OUTRAGED: f32 = 0.15;
/// Monthly chance that the meekest ruler of the most devout people who has been put out makes it
/// good, and the share of what they have that it costs them.
const SUBMITS: f64 = 1.0 / 12.0;
const PENANCE: f32 = 0.5;
/// What slights have to add up to for a ruler to want the temple behind them, the share of what
/// they can spare that it costs and the most, what it does to the will to rise, and what it adds
/// each month to what an ambitious house holds against the temple.
const RESTIVE: f32 = 0.5;
const ENDOWS: f32 = 0.25;
const ENDOWMENT: f32 = 8.0;
const STEADIED: f64 = 0.75;
const RESENTED: f32 = 0.005;

/// What speaks against the temple for each sore house, for each head who wouldn't be ruled by it and
/// for its riches, what a sore house adds to wanting a council or a king to stand between them, what
/// a ruler gains by its blessing and loses by being put out.
const AGAINST: f32 = 0.12;
const UNRULY: f32 = 0.075;
const ENVY: f32 = 0.2;
const OWN_SAY: f32 = 0.08;
const BETWEEN: f32 = 0.12;
const BLESSED: f32 = 0.08;
const SHUNNED: f32 = 0.12;
/// The share of grown people who have to be of the great houses for what these have against the
/// temple to weigh in full.
const MANY: f32 = 0.25;

/// How things stand between the temple of a people, its ruler and its houses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    /// Whether the ruler has set the temple's exemption aside.
    pub taxed: bool,
    /// The ruler whom the priests have put out, and since when.
    pub banned: Option<(SimId, u32)>,
    /// What each house holds against the temple, by its place in `World::noble_houses`.
    pub grudges: BTreeMap<u32, f32>,
    /// Priests of great houses whose heart is with the house.
    pub torn: Vec<SimId>,
    /// The ruler who has bought the temple's blessing.
    pub blessed: Option<SimId>,
    /// When the temple was last raided.
    pub last_seized: Option<u32>,
    /// The ruler the houses have already thanked, or not, for going against the temple.
    pub sided_by: Option<SimId>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub gifts: u32,
    pub given: f64,
    /// Quarrels of houses with the temple: over gifts, the law on their land, the next head and a marriage.
    pub quarrels: [u32; 4],
    /// Priests who held to their house, and those who were lost to it.
    pub torn: u32,
    pub lost: u32,
    /// Exemptions set aside and given back, and the food and coin that was taxed and taken outright.
    pub taxes: u32,
    pub restored: u32,
    pub taxed: f64,
    pub taxed_coin: f64,
    pub seizures: u32,
    pub seized: f64,
    pub seized_coin: f64,
    pub bans: u32,
    pub penances: u32,
    /// Rulers who bought the temple's blessing, and what they paid.
    pub blessings: u32,
    pub endowed: f64,
}

pub fn on(world: &World) -> bool {
    world.cfg.temple_politics && world.cfg.statecraft && world.cfg.belief
}

/// Priests of the active tribe's gods who are free to act.
pub(crate) fn priests(world: &World) -> Vec<SimId> {
    let faith = world.tribe.faith;
    if faith == belief::NO_FAITH {
        return Vec::new();
    }
    let serves = |&id: &SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && !s.is_bound(world.month) && specialists::is_priest(s) && pantheon::theirs(&world.tribe, s.faith)
    };
    world.tribe.members.iter().copied().filter(serves).collect()
}

/// Noble houses of the active tribe with a grown head to speak for them.
fn houses(world: &World) -> Vec<(u32, SimId)> {
    let ours = |h: &&nobility::NobleHouse| h.ended.is_none() && h.tribe == world.tribe.id && h.members.len() > 1;
    let free = |h: &&nobility::NobleHouse| { let s = world.sim(h.head); s.alive && s.is_adult() && !s.is_bound(world.month) };
    world.noble_houses.iter().filter(ours).filter(free).map(|h| (h.id, h.head)).collect()
}

fn grown(world: &World) -> usize {
    world.tribe.members.iter().filter(|&&id| { let s = world.sim(id); s.alive && s.is_adult() }).count()
}

/// The temples of its faith that stand among the active tribe, by their place among the works.
pub(crate) fn temples(world: &World) -> Vec<usize> {
    let ours = |w: &crate::publicworks::Work| w.kind == Kind::Temple && w.tribe == world.tribe.id && w.done.is_some() && w.state >= STANDS && pantheon::theirs(&world.tribe, w.faith);
    world.public_works.all.iter().enumerate().filter(|x| ours(x.1)).map(|x| x.0).collect()
}

/// Goods of the temple and its priests, in months of food.
fn goods(world: &World, priests: &[SimId]) -> f32 {
    let hearths: BTreeSet<SimId> = priests.iter().map(|&id| household::owner(world, id)).collect();
    let food: f32 = hearths.into_iter().map(|h| world.sim(h).store.max(0.0)).sum();
    let money: f32 = priests.iter().map(|&id| world.sim(id).coin.max(0.0) / coin::price(world, id)).sum();
    food + money + chests(world)
}

/// What is in the chests of those temples, each at what coin buys where it stands.
fn chests(world: &World) -> f32 {
    temples(world).into_iter().map(|i| publicworks::worth(world, &world.public_works.all[i])).sum()
}

/// Takes `food` and `money` from someone and gives it to the temple: into a chest, the one where
/// they live if there is one, else in equal parts to the priests.
pub(crate) fn offer(world: &mut World, from: SimId, priests: &[SimId], food: f32, money: f32) {
    let holder = household::owner(world, from);
    world.sim_mut(holder).store -= food;
    let mut marks = banking::take(world, Holder::Person(from), money, None);
    world.sim_mut(from).coin -= money;
    let camp = world.sim(from).camp;
    let temples = temples(world);
    match temples.iter().copied().find(|&i| world.public_works.all[i].cell == camp).or(temples.first().copied()) {
        Some(i) => {
            banking::put(world, Holder::Temple(i), marks);
            let w = &mut world.public_works.all[i];
            w.food += food;
            w.coin += money;
        }
        None => {
            for (j, &id) in priests.iter().enumerate() {
                banking::put(world, Holder::Person(id), marks.share(1.0 / (priests.len() - j) as f32));
                household::put(world, id, food / priests.len() as f32);
                world.sim_mut(id).coin += money / priests.len() as f32;
            }
        }
    }
}

/// How envied the temple of the active tribe is for what it has, 0 to 1.
fn envy(world: &World, priests: &[SimId]) -> f32 {
    (goods(world, priests) / (RICH * grown(world).max(1) as f32)).min(1.0)
}

/// How sore the houses are at the temple, all together.
pub(crate) fn sore(world: &World) -> f32 {
    world.tribe.clergy.grudges.values().map(|g| g.min(1.0)).sum::<f32>().min(3.0)
}

/// Whether a priest of the active tribe speaks for the temple, rather than for their house.
pub(crate) fn wholehearted(world: &World, id: SimId) -> bool {
    !on(world) || !world.tribe.clergy.torn.contains(&id)
}

/// What all this adds to what speaks for each way of ruling the active tribe.
pub(crate) fn sway(world: &World) -> [f32; 6] {
    let mut add = [0.0; 6];
    if !on(world) {
        return add;
    }
    let (sore, envy) = (sore(world), envy(world, &priests(world)));
    add[Regime::Temple as usize] = -(AGAINST * sore + UNRULY * unruly(world)) * clout(world) - ENVY * envy;
    add[Regime::Council as usize] = OWN_SAY * sore;
    // A crown does well by standing between two that are at odds, unless one of them has put it out.
    add[Regime::Kingship as usize] = BETWEEN * sore.min(1.5) + if blessed(world) { BLESSED } else { 0.0 } - if banned(world) { SHUNNED } else { 0.0 };
    add
}

/// How much the great houses count for by their numbers, 0 to 1.
fn clout(world: &World) -> f32 {
    let noble = |&&id: &&SimId| { let s = world.sim(id); s.alive && s.is_adult() && nobility::house_of(world, id).is_some() };
    let nobles = world.tribe.members.iter().filter(noble).count();
    (nobles as f32 / (MANY * grown(world).max(1) as f32)).min(1.0)
}

/// How much the heads of established houses would not be ruled by priests: the less their faith,
/// the more their ambition and the more they have to lose.
fn unruly(world: &World) -> f32 {
    let push = |(house, head): (u32, SimId)| {
        let (h, s) = (&world.noble_houses[house as usize], world.sim(head));
        let stake = if !h.lands.is_empty() || !s.fields.is_empty() { 1.0 } else { 0.6 };
        peerage::has_a_say(world, h).then(|| (1.0 - s.norms[culture::FAITH]) * (0.5 + 0.5 * s.t(Trait::Ambition) / 100.0) * stake)
    };
    houses(world).into_iter().filter_map(push).sum::<f32>().min(3.0)
}

/// Whether whoever is chief has been put out of the temple, or has bought its blessing.
fn banned(world: &World) -> bool {
    world.tribe.clergy.banned.is_some_and(|b| world.tribe.chief == Some(b.0))
}

fn blessed(world: &World) -> bool {
    world.tribe.clergy.blessed.is_some_and(|b| world.tribe.chief == Some(b))
}

/// How much readier people are to rise against a ruler the priests have put out, unless sore houses
/// stand by them, and how much less against one they have blessed.
pub(crate) fn doubt(world: &World) -> f64 {
    if !on(world) {
        1.0
    } else if banned(world) {
        1.0 + 1.2 * world.tribe.customs[culture::FAITH] as f64 / (1.0 + 0.5 * sore(world) as f64)
    } else if blessed(world) {
        STEADIED
    } else {
        1.0
    }
}

/// Whether nothing may be collected from someone: they are a priest whose temple keeps its exemption.
pub(crate) fn exempt(world: &World, id: SimId) -> bool {
    on(world) && !world.tribe.clergy.taxed && specialists::is_priest(world.sim(id))
}

/// Once a month in the active tribe, which has `chief`.
pub(crate) fn tribe_month(world: &mut World, chief: SimId) {
    if !on(world) {
        return;
    }
    let priests = priests(world);
    let houses = houses(world);
    fade(world);
    // Whoever put a ruler out, that is over when the ruler is gone, or the priests are.
    if world.tribe.clergy.banned.is_some_and(|b| b.0 != chief) || priests.is_empty() {
        world.tribe.clergy.banned = None;
    }
    if world.tribe.clergy.blessed.is_some_and(|b| b != chief) || priests.is_empty() {
        world.tribe.clergy.blessed = None;
    }
    if priests.is_empty() {
        world.tribe.clergy.torn.clear();
        world.tribe.clergy.taxed = false;
        return;
    }
    give(world, &priests);
    torn(world, &priests);
    quarrel(world, &priests, &houses);
    // A high priest has no side to take.
    if world.tribe.state.regime != Regime::Temple && !priests.contains(&chief) {
        decide(world, chief, &priests, &houses);
        tax(world, chief, &priests);
        relent(world, chief, &priests);
        resent(world, &houses);
    } else {
        (world.tribe.clergy.taxed, world.tribe.clergy.banned, world.tribe.clergy.blessed) = (false, None, None);
    }
}

/// What houses hold against the temple wears off. A house keeps it while it is one of the people's,
/// whoever can or can't speak for it just now.
fn fade(world: &mut World) {
    let tribe = world.tribe.id;
    let ours = |h: u32| world.noble_houses.get(h as usize).is_some_and(|h| h.ended.is_none() && h.tribe == tribe);
    let grudges = &mut world.tribe.clergy.grudges;
    grudges.retain(|&h, g| {
        *g *= FADES;
        *g > 0.05 && ours(h)
    });
}

/// Where there is no chiefdom there is nobody to put out or to bless.
pub(crate) fn lapse(world: &mut World) {
    if on(world) {
        (world.tribe.clergy.banned, world.tribe.clergy.blessed) = (None, None);
    }
}

/// Heads who want more say than a blessed ruler leaves them hold it against the temple.
fn resent(world: &mut World, houses: &[(u32, SimId)]) {
    if !blessed(world) {
        return;
    }
    for &(house, head) in houses {
        if unbowed(world, head) {
            add_sore(world, house, RESENTED);
        }
    }
}

/// Whether someone is ambitious and not devout.
fn unbowed(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.t(Trait::Ambition) > 50.0 && s.norms[culture::FAITH] < DEVOUT
}

fn add_sore(world: &mut World, house: u32, by: f32) {
    let g = world.tribe.clergy.grudges.entry(house).or_default();
    *g = (*g + by).min(1.5);
}

/// By taking sides in the old quarrel, a ruler loses the old priests' blessing.
pub(crate) fn new_faith(world: &mut World, chief: SimId, old: u32) {
    if !on(world) {
        return;
    }
    world.tribe.clergy.blessed = None;
    for id in priests(world).into_iter().filter(|&id| id != chief).collect::<Vec<_>>() {
        if world.sim(id).faith == old {
            let s = world.sim_mut(id);
            s.grievance += RESENTED * s.norms[culture::FAITH];
        }
    }
    for (house, head) in houses(world) {
        let s = world.sim(head);
        if head != chief && s.faith == old && s.norms[culture::FAITH] >= DEVOUT {
            add_sore(world, house, RESENTED);
            world.sim_mut(head).grievance += RESENTED;
        }
    }
}

/// Someone devout gives what they can spare.
fn give(world: &mut World, priests: &[SimId]) {
    let (chance, most) = if temples(world).is_empty() { (GIVES, MOST) } else { (TO_TEMPLE, INTO_CHEST) };
    if !world.temple_rng.gen_bool(chance) {
        return;
    }
    let spare = |id: SimId| {
        if crate::living::is(world, id) || crate::living::is(world, household::owner(world, id)) { 0.0 }
        else { gift_of(world, id, most) }
    };
    let could: Vec<(SimId, f32)> = world.tribe.members.iter().copied().map(|id| (id, spare(id))).filter(|x| x.1 > 0.0).collect();
    if could.is_empty() {
        return;
    }
    let (donor, gift) = could[crate::maths::pick(&mut world.temple_rng, could.len())];
    donate(world, priests, donor, gift);
}

fn gift_of(world: &World, id: SimId, most: f32) -> f32 {
    let s = world.sim(id);
    let holder = household::owner(world, id);
    let (store, keep) = (world.sim(holder).store, keeps(world, holder));
    let fit = s.alive && s.is_adult() && !s.is_bound(world.month) && !specialists::is_priest(s) && s.norms[culture::FAITH] >= DEVOUT && store > keep;
    if fit && pantheon::theirs(&world.tribe, s.faith) { ((store - keep) * SHARE * s.norms[culture::FAITH]).min(most) } else { 0.0 }
}

fn donate(world: &mut World, priests: &[SimId], donor: SimId, gift: f32) {
    offer(world, donor, priests, gift, 0.0);
    world.stats.temple.gifts += 1;
    world.stats.temple.given += gift as f64;
    if crate::heresies::on(world) {
        crate::heresies::given(world, world.tribe.id, world.sim(donor).faith, gift);
    }
    // A head who sees it go out of the family.
    let tribe = world.tribe.id;
    let Some((house, head)) = nobility::house_of(world, donor).filter(|h| h.tribe == tribe).map(|h| (h.id, h.head)) else { return };
    let h = world.sim(head);
    if head != donor && h.alive && !priests.iter().any(|&p| to_the_house(world, p, house)) && world.temple_rng.gen_bool((1.0 - h.norms[culture::FAITH]).clamp(0.0, 1.0) as f64) {
        fall_out(world, house, head, 0);
    }
}

/// Whether a priest is one of a house and speaks for it.
fn to_the_house(world: &World, priest: SimId, house: u32) -> bool {
    world.sim(priest).noble_house == Some(house) && world.tribe.clergy.torn.contains(&priest)
}

/// Priests of great houses choose between the two, as who they are has it.
fn torn(world: &mut World, priests: &[SimId]) {
    let was = std::mem::take(&mut world.tribe.clergy.torn);
    let tribe = world.tribe.id;
    for &id in priests {
        let Some((house, head)) = nobility::house_of(world, id).filter(|h| h.tribe == tribe).map(|h| (h.id, h.head)) else { continue };
        let s = world.sim(id);
        let blood = if id == head || social::close_kin(s, world.sim(head)) { BLOOD } else { 0.0 };
        if s.t(Trait::Loyalty) / 100.0 + blood > belief::calling(s) {
            world.tribe.clergy.torn.push(id);
            // They smooth things over.
            if let Some(g) = world.tribe.clergy.grudges.get_mut(&house) {
                *g *= 0.95;
            }
            if !was.contains(&id) {
                world.stats.temple.torn += 1;
                if world.stats.temple.torn == 1 {
                    let tribe = world.tribe.id;
                    world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{}, a priest of the {}, was born to a great house and would not go against it for the temple", person(id), people(tribe)));
                }
            }
        } else if world.temple_rng.gen_bool(QUARREL / 4.0) {
            world.stats.temple.lost += 1;
            add_sore(world, house, SORE / 2.0);
        }
    }
}

/// Heads of houses find what there is to quarrel over.
fn quarrel(world: &mut World, priests: &[SimId], houses: &[(u32, SimId)]) {
    let envy = envy(world, priests);
    let ruled = world.tribe.state.regime == Regime::Temple;
    for &(house, head) in houses {
        let s = world.sim(head);
        let under = if !ruled { 1.0 } else if world.noble_houses[house as usize].chiefs > 0 { UNDER_PRIESTS * UNDER_PRIESTS } else { UNDER_PRIESTS };
        let drive = (s.t(Trait::Ambition) / 100.0) * (1.0 - s.norms[culture::FAITH]) * (1.0 + envy) * under;
        if !world.temple_rng.gen_bool((QUARREL * drive as f64).clamp(0.0, 1.0)) {
            continue;
        }
        let h = &world.noble_houses[house as usize];
        let mut over = Vec::new();
        // A priest on the house's land or in its camp answers to the temple, not to the house, and
        // where priests rule they judge everybody.
        let s = world.sim(head);
        let among = |cell: usize| h.lands.contains(&cell) || cell != camp::NO_CAMP && (cell == s.camp || s.fields.iter().any(|f| f.cell == cell));
        if ruled || priests.iter().any(|&p| !to_the_house(world, p, house) && among(world.sim(p).camp)) {
            over.push(1);
        }
        // The head is old, and the priests will have their say on who follows.
        if world.sim(head).age >= 45 * 12 {
            over.push(2);
        }
        // Cousins marry to keep things in the family, and the priests forbid it.
        let kin_wed = h.members.iter().any(|&m| world.sim(m).alive && world.sim(m).partner.is_some_and(|p| blood(world, m, p)));
        if kin_wed {
            over.push(3);
        }
        if envy >= 0.5 {
            over.push(0);
        }
        if !over.is_empty() {
            let what = over[crate::maths::pick(&mut world.temple_rng, over.len())];
            fall_out(world, house, head, what);
        }
    }
}

/// Whether two are of one blood, as near as cousins. Being married makes nobody so.
fn blood(world: &World, a: SimId, b: SimId) -> bool {
    let parents = |id: SimId| { let s = world.sim(id); [s.mother, s.father].into_iter().flatten() };
    let near = |id: SimId| -> Vec<SimId> { std::iter::once(id).chain(parents(id)).chain(parents(id).flat_map(parents)).collect() };
    let (of_a, of_b) = (near(a), near(b));
    // A parent or grandparent of the other, or one both have.
    of_a.iter().any(|x| of_b.contains(x))
}

fn fall_out(world: &mut World, house: u32, head: SimId, what: usize) {
    add_sore(world, house, SORE);
    let first = world.stats.temple.quarrels[what] == 0;
    world.stats.temple.quarrels[what] += 1;
    let tribe = world.tribe.id;
    let (name, them) = (world.noble_houses[house as usize].name.clone(), people(tribe));
    let text = match what {
        0 => format!("{} of the house of {name} held that the priests of the {them} had grown fat on what belonged to the family", person(head)),
        1 => format!("{} would not have a priest sit in judgement on the land of the house of {name}, among the {them}", person(head)),
        2 => format!("The priests of the {them} claimed a say in who should follow {} at the head of the house of {name}, and were told to keep to their altars", person(head)),
        _ => format!("The priests of the {them} forbade a marriage in the house of {name}, and {} did not forgive it", person(head)),
    };
    world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 1 }, tribe, text);
}

/// The ruler weighs what the temple has against what it can do to them.
fn decide(world: &mut World, chief: SimId, priests: &[SimId], houses: &[(u32, SimId)]) {
    if crate::living::is(world, chief) || !world.temple_rng.gen_bool(DECIDES) {
        return;
    }
    let c = world.sim(chief);
    let (ambition, faith) = (c.t(Trait::Ambition) / 100.0, c.norms[culture::FAITH]);
    let devotion = world.tribe.customs[culture::FAITH];
    let pull = ambition * envy(world, priests) + 0.25 * sore(world) + 0.3 * (1.0 - faith) - 0.6 * faith * devotion + HARBOURED * crate::procedure::harboured(world);
    // Nobody acts on it for sure.
    let against = pull + world.temple_rng.gen_range(-0.2..0.2) >= WORTH_IT;
    if against {
        press(world, chief, priests, houses);
    } else {
        if world.tribe.clergy.taxed && faith >= DEVOUT { restore(world, chief, houses); }
        seek_blessing(world, chief, priests, houses);
    }
}

fn restore(world: &mut World, chief: SimId, houses: &[(u32, SimId)]) {
    let tribe = world.tribe.id;
    world.tribe.clergy.taxed = false;
    world.stats.temple.restored += 1;
    world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} gave the priests of the {} their exemption back", person(chief), people(tribe)));
    take_sides(world, houses, false);
}

fn press(world: &mut World, chief: SimId, priests: &[SimId], houses: &[(u32, SimId)]) {
    let tribe = world.tribe.id;
    let cost = if !world.tribe.clergy.taxed {
        world.tribe.clergy.taxed = true;
        let first = world.stats.temple.taxes == 0;
        world.stats.temple.taxes += 1;
        world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("{} had the goods of the priests of the {} taxed like anybody's", person(chief), people(tribe)));
        FOR_TAXING
    } else if seize(world, chief, priests) {
        if banned(world) {
            brazen(world, chief);
        }
        FOR_TAKING
    } else {
        return;
    };
    world.tribe.clergy.blessed = None;
    // Houses thank or blame a ruler for it once.
    if world.tribe.clergy.sided_by != Some(chief) {
        world.tribe.clergy.sided_by = Some(chief);
        take_sides(world, houses, true);
    }
    ban(world, chief, priests, houses, BANS * cost);
}

/// A ruler already put out who raids the temple all the same loses standing, and the devout take it
/// to heart.
fn brazen(world: &mut World, chief: SimId) {
    world.sim_mut(chief).prestige *= BRAZEN;
    let devout = |&id: &SimId| { let s = world.sim(id); id != chief && s.alive && s.is_adult() && !s.is_bound(world.month) && s.norms[culture::FAITH] >= DEVOUT };
    let devout: Vec<SimId> = world.tribe.members.iter().copied().filter(devout).collect();
    for id in devout {
        world.sim_mut(id).grievance += OUTRAGED;
    }
}

/// A ruler with slighted houses may make the temple a gift for its blessing, the likelier the more
/// faith they have in it themself.
fn seek_blessing(world: &mut World, chief: SimId, priests: &[SimId], houses: &[(u32, SimId)]) {
    let Ok(gift) = endowment(world, chief, houses) else { return };
    let faith = world.sim(chief).norms[culture::FAITH];
    if world.temple_rng.gen_bool((0.3 + 0.6 * faith).clamp(0.0, 1.0) as f64) {
        bless(world, chief, priests, houses, gift);
    }
}

fn endowment(world: &World, chief: SimId, houses: &[(u32, SimId)]) -> Result<f32, &'static str> {
    let clergy = &world.tribe.clergy;
    if clergy.taxed { return Err("the priests pay tax"); }
    if clergy.banned.is_some() { return Err("the priests have put you out"); }
    if clergy.blessed == Some(chief) { return Err("you have their blessing already"); }
    let slights: f32 = houses.iter().map(|&(h, _)| world.noble_houses[h as usize].slight).sum();
    if slights <= RESTIVE { return Err("the noble houses are quiet"); }
    let holder = household::owner(world, chief);
    let gift = (ENDOWS * (world.sim(holder).store - keeps(world, holder))).min(ENDOWMENT);
    if gift <= 0.0 { return Err("you have no food to spare"); }
    Ok(gift)
}

fn bless(world: &mut World, chief: SimId, priests: &[SimId], houses: &[(u32, SimId)], gift: f32) {
    offer(world, chief, priests, gift, 0.0);
    world.tribe.clergy.blessed = Some(chief);
    for &(house, head) in houses {
        if unbowed(world, head) {
            add_sore(world, house, SORE);
        }
    }
    let first = world.stats.temple.blessings == 0;
    world.stats.temple.blessings += 1;
    world.stats.temple.endowed += gift as f64;
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("{} made the temple of the {} a rich gift, and its priests blessed their rule before the restive houses", person(chief), people(tribe)));
}

/// Houses that are sore at the temple think better of a ruler who goes against it, and the devout worse.
fn take_sides(world: &mut World, houses: &[(u32, SimId)], against: bool) {
    for &(house, head) in houses {
        let sore = world.tribe.clergy.grudges.contains_key(&house);
        let devout = world.sim(head).norms[culture::FAITH] >= DEVOUT;
        let h = &mut world.noble_houses[house as usize];
        if sore && against {
            h.slight *= PLEASED;
        } else if sore && !against || devout && against {
            h.slight = (h.slight + PASSED_OVER).min(1.5);
        }
    }
}

/// What a `share` of the goods of the temple and of what priests have over what they keep by is
/// worth, in months of food.
fn worth_taking(world: &World, priests: &[SimId], share: f32) -> f32 {
    let hearths: BTreeSet<SimId> = priests.iter().map(|&id| household::owner(world, id)).collect();
    let food: f32 = hearths.into_iter().map(|h| (world.sim(h).store - keeps(world, h)).max(0.0)).sum();
    let money: f32 = priests.iter().map(|&id| world.sim(id).coin.max(0.0) / coin::price(world, id)).sum();
    share * (food + money + chests(world))
}

/// Takes that share for the chief, and returns the food and the coin.
fn levy(world: &mut World, chief: SimId, priests: &[SimId], share: f32) -> (f32, f32) {
    let hearths: BTreeSet<SimId> = priests.iter().map(|&id| household::owner(world, id)).collect();
    let (mut food, mut money) = (0.0, 0.0);
    for h in hearths {
        let f = share * (world.sim(h).store - keeps(world, h)).max(0.0);
        world.sim_mut(h).store -= f;
        crate::living::spent_food(world, h, f, 0.0, "was levied on the priests");
        food += f;
    }
    for &id in priests {
        let m = share * world.sim(id).coin.max(0.0);
        banking::move_marks(world, Holder::Person(id), Holder::Person(chief), m, Some(share));
        world.sim_mut(id).coin -= m;
        money += m;
    }
    for i in temples(world) {
        let w = &mut world.public_works.all[i];
        let (f, m) = (share * w.food, share * w.coin);
        w.food -= f;
        w.coin -= m;
        (food, money) = (food + f, money + m);
        banking::move_marks(world, Holder::Temple(i), Holder::Person(chief), m, Some(share));
    }
    household::put(world, chief, food);
    world.sim_mut(chief).coin += money;
    (food, money)
}

fn tax(world: &mut World, chief: SimId, priests: &[SimId]) {
    if world.tribe.clergy.taxed {
        let (food, money) = levy(world, chief, priests, TAX);
        world.stats.temple.taxed += food as f64;
        world.stats.temple.taxed_coin += money as f64;
    }
}

/// Carries off what there is, if there is enough to be worth it and it is long since the last time.
fn seize(world: &mut World, chief: SimId, priests: &[SimId]) -> bool {
    if can_seize(world, priests).is_err() { return false; }
    let (food, money) = levy(world, chief, priests, SEIZES);
    world.tribe.clergy.last_seized = Some(world.month);
    let first = world.stats.temple.seizures == 0;
    world.stats.temple.seizures += 1;
    world.stats.temple.seized += food as f64;
    world.stats.temple.seized_coin += money as f64;
    for &id in priests {
        world.sim_mut(id).grievance += 0.3;
    }
    let tribe = world.tribe.id;
    let haul = match (food >= 0.5, world.coins(money) >= 0.5) {
        (true, true) => format!("{food:.0} months of food and {pieces:.0} coin", pieces = world.coins(money)),
        (false, true) => format!("{pieces:.0} coin", pieces = world.coins(money)),
        _ => format!("{food:.0} months of food"),
    };
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("{} had {haul} carried out of the temple of the {}", person(chief), people(tribe)));
    true
}

/// The priests may put a ruler out, unless one of them is too much the ruler's kin to hear of it.
fn ban(world: &mut World, chief: SimId, priests: &[SimId], houses: &[(u32, SimId)], odds: f64) {
    if world.tribe.clergy.banned.is_some() {
        return;
    }
    let house = world.sim(chief).noble_house;
    let true_to_it: Vec<SimId> = priests.iter().copied().filter(|&p| wholehearted(world, p) || world.sim(p).noble_house != house).collect();
    if true_to_it.is_empty() {
        return;
    }
    let calling = true_to_it.iter().map(|&p| belief::calling(world.sim(p))).sum::<f32>() / true_to_it.len() as f32;
    if !world.temple_rng.gen_bool((odds * (calling * world.tribe.customs[culture::FAITH]) as f64).clamp(0.0, 1.0)) {
        return;
    }
    world.tribe.clergy.banned = Some((chief, world.month));
    let first = world.stats.temple.bans == 0;
    world.stats.temple.bans += 1;
    world.sim_mut(chief).prestige *= 0.7;
    // The quarrel is taken up by those who had one already, or no great faith.
    for &(house, head) in houses {
        if world.tribe.clergy.grudges.contains_key(&house) || world.sim(head).norms[culture::FAITH] < DEVOUT {
            add_sore(world, house, TAKEN_UP);
        }
    }
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("The priests of the {} put {} out of the temple, and said that nobody was bound to obey them", people(tribe), person(chief)));
}

/// A ruler who has been put out may give in: the meeker they are and the more devout their people,
/// the sooner, and later with houses behind them.
fn relent(world: &mut World, chief: SimId, priests: &[SimId]) {
    if crate::living::is(world, chief) || world.tribe.clergy.banned.is_none_or(|b| b.0 != chief) {
        return;
    }
    let meek = 1.0 - world.sim(chief).t(Trait::Ambition) / 100.0;
    let chance = SUBMITS * (meek * world.tribe.customs[culture::FAITH] / (1.0 + sore(world))) as f64;
    if !world.temple_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        return;
    }
    submit(world, chief, priests);
}

fn penance(world: &World, chief: SimId) -> (f32, f32) {
    let holder = household::owner(world, chief);
    (PENANCE * (world.sim(holder).store - keeps(world, holder)).max(0.0), PENANCE * world.sim(chief).coin.max(0.0))
}

fn submit(world: &mut World, chief: SimId, priests: &[SimId]) {
    let (food, money) = penance(world, chief);
    offer(world, chief, priests, food, money);
    (world.tribe.clergy.banned, world.tribe.clergy.taxed) = (None, false);
    world.stats.temple.penances += 1;
    let tribe = world.tribe.id;
    let gave = if food + money > 0.0 { ", gave back what they could" } else { ", having nothing to give back," };
    world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} stood barefoot before the priests of the {}{gave} and was taken in again", person(chief), people(tribe)));
}

fn can_seize(world: &World, priests: &[SimId]) -> Result<(), &'static str> {
    if world.tribe.clergy.last_seized.is_some_and(|m| world.month < m + AGAIN) {
        return Err("ten years must pass between seizures");
    }
    if worth_taking(world, priests, SEIZES) < (HAUL * grown(world) as f32).max(LEAST) {
        return Err("there is too little to carry off");
    }
    Ok(())
}

fn donation(world: &World, chief: SimId) -> Result<f32, &'static str> {
    let most = if temples(world).is_empty() { MOST } else { INTO_CHEST };
    let gift = gift_of(world, chief, most);
    if gift <= 0.0 { return Err("you must be free, devout, of their faith and have food to spare"); }
    Ok(gift)
}

/// Like the monthly reckoning, these questions need the tribe in hand.
pub(crate) fn terms(world: &World, chief: SimId, deed: Deed) -> Result<String, &'static str> {
    use Deed::*;
    let tribe = &world.tribe;
    if !tribe.chiefdom || tribe.outcast.is_some() { return Err("you need a chiefdom"); }
    let priests = priests(world);
    if priests.is_empty() { return Err("no priests serve your people"); }
    if deed == TempleGift {
        let gift = donation(world, chief)?;
        return Ok(format!("Give {gift:.2} food from your household. Your house may begrudge it."));
    }
    if tribe.state.regime == Regime::Temple || priests.contains(&chief) { return Err("the priests themselves rule"); }
    let taxed = tribe.clergy.taxed;
    Ok(match deed {
        Blessing => {
            let gift = endowment(world, chief, &houses(world))?;
            format!("Give {gift:.2} food for the priests’ support. Proud houses may turn against them.")
        }
        Tax if taxed => return Err("the priests already pay tax"),
        Tax => "Take one percent of their surplus and coin each month. You lose their blessing and they may put you out.".into(),
        Exempt | Plunder if !taxed => return Err("the priests are exempt from tax"),
        Exempt if world.sim(chief).norms[culture::FAITH] < DEVOUT => return Err("you lack the devotion to restore their exemption"),
        Exempt => "Give up the tax. Houses at odds with the priests may take it badly.".into(),
        Plunder => {
            can_seize(world, &priests)?;
            "Take forty percent of their surplus and coin. The priests may put you out. If they already have, you lose standing.".into()
        }
        Penance => {
            if !banned(world) { return Err("the priests have not put you out"); }
            let (food, money) = penance(world, chief);
            format!("Give back {food:.2} food and {:.2} coin and give up the tax to be taken in again.", world.coins(money))
        }
        _ => unreachable!(),
    })
}

pub(crate) fn order(world: &mut World, chief: SimId, deed: Deed) -> Result<String, String> {
    use Deed::*;
    terms(world, chief, deed)?;
    let priests = priests(world);
    let houses = houses(world);
    Ok(match deed {
        TempleGift => {
            let gift = donation(world, chief)?;
            donate(world, &priests, chief, gift);
            format!("You gave the priests {gift:.2} food")
        }
        Blessing => {
            let gift = endowment(world, chief, &houses)?;
            bless(world, chief, &priests, &houses, gift);
            "The priests blessed your rule before the houses".into()
        }
        Tax | Plunder => {
            press(world, chief, &priests, &houses);
            if deed == Tax { "You taxed the priests" } else { "You carried off the temple’s wealth" }.into()
        }
        Exempt => {
            restore(world, chief, &houses);
            "You gave the priests their exemption back".into()
        }
        Penance => {
            submit(world, chief, &priests);
            "You stood barefoot before the priests and they took you in again".into()
        }
        _ => unreachable!(),
    })
}

pub(crate) fn line(worlds: &[World]) -> String {
    let sum = |f: &dyn Fn(&Tally) -> f64| worlds.iter().map(|w| f(&w.stats.temple)).sum::<f64>();
    format!(
        "Temple, crown and nobles: {:.0} gifts of {:.0} food to temples and priests; houses quarrelled with the temple {:.0} times over gifts, {:.0} over who judges on their land, {:.0} over who should follow and {:.0} over a marriage; {:.0} priests held to their house and {:.0} times one was lost to it; exemptions were set aside {:.0} times and given back {:.0}, {:.0} food and {:.0} coin was taxed and {:.0} times {:.0} food and {:.0} coin was carried off; {:.0} rulers were put out of the temple and {:.0} did penance; {:.0} bought its blessing with {:.0} food",
        sum(&|t| t.gifts as f64),
        sum(&|t| t.given),
        sum(&|t| t.quarrels[0] as f64),
        sum(&|t| t.quarrels[1] as f64),
        sum(&|t| t.quarrels[2] as f64),
        sum(&|t| t.quarrels[3] as f64),
        sum(&|t| t.torn as f64),
        sum(&|t| t.lost as f64),
        sum(&|t| t.taxes as f64),
        sum(&|t| t.restored as f64),
        sum(&|t| t.taxed),
        crate::coin::reported(worlds, sum(&|t| t.taxed_coin)),
        sum(&|t| t.seizures as f64),
        sum(&|t| t.seized),
        crate::coin::reported(worlds, sum(&|t| t.seized_coin)),
        sum(&|t| t.bans as f64),
        sum(&|t| t.penances as f64),
        sum(&|t| t.blessings as f64),
        sum(&|t| t.endowed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::specialists::Role;
    use crate::world::Config;

    /// One devout people with a chief, two priests and two houses.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { statecraft: true, belief: true, specialists: true, hierarchy: true, temple_politics: true, founding_tribes: 1, starting_population: 40, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.wives, s.faith, s.store, s.coin) = (ages::ADULT + 80, None, Vec::new(), 1, 10.0, 0.0);
            s.norms[culture::FAITH] = 0.3;
            for x in Trait::ALL {
                s.traits.set(x, 50.0);
            }
        }
        (w.tribes[0].faith, w.tribes[0].chief, w.tribes[0].chiefdom) = (1, Some(m[0]), true);
        w.tribes[0].customs[culture::FAITH] = 0.9;
        for &id in &m[1..3] {
            w.sim_mut(id).role = Some(Role::Priest);
            w.sim_mut(id).norms[culture::FAITH] = 0.9;
        }
        w.activate(0);
        for pair in [[m[3], m[4]], [m[5], m[6]]] {
            let h = nobility::found(&mut w, pair[0]) as usize;
            nobility::join(&mut w, h as u32, pair[1]);
        }
        (w, m)
    }

    /// Food and coin everybody has between them.
    fn all(w: &World, m: &[SimId]) -> (f32, f32) {
        m.iter().fold((0.0, 0.0), |(f, c), &id| (f + w.sim(id).store, c + w.sim(id).coin))
    }

    #[test]
    fn a_ruler_can_give_and_ask_for_a_blessing() {
        use crate::living::{act, offered, Deed::*};
        use crate::god::Act::*;
        let (mut w, m) = world(1);
        w.sim_mut(m[0]).norms[culture::FAITH] = 1.0;
        w.noble_houses[0].slight = 1.0;
        let before = all(&w, &m);
        w.activate(0);
        act(&mut w, Live(Some(m[0]))).unwrap();
        for deed in [TempleGift, Blessing] {
            offered(&w, deed);
            act(&mut w, Do(deed)).unwrap();
            assert!(act(&mut w, Do(deed)).is_err());
        }
        assert_eq!(w.tribes[0].clergy.blessed, Some(m[0]));
        assert_eq!((w.stats.temple.gifts, w.stats.temple.blessings), (1, 1));
        assert!(same(before, all(&w, &m)));
    }

    #[test]
    fn a_ruler_can_tax_exempt_seize_and_do_penance() {
        use crate::living::{act, offered, Deed::*};
        use crate::god::Act::*;
        let (mut w, m) = world(1);
        w.sim_mut(m[0]).norms[culture::FAITH] = 1.0;
        w.sim_mut(m[1]).coin = 40.0;
        let before = all(&w, &m);
        w.activate(0);
        act(&mut w, Live(Some(m[0]))).unwrap();
        for deed in [Tax, Exempt, Tax, Plunder, Penance] {
            w.month += 1;
            if deed == Penance { w.tribes[0].clergy.banned = Some((m[0], w.month)); }
            crate::living::month(&mut w);
            offered(&w, deed);
            act(&mut w, Do(deed)).unwrap();
            assert_eq!(w.tribes[0].clergy.taxed, matches!(deed, Tax | Plunder));
        }
        assert!(w.tribes[0].clergy.banned.is_none());
        assert_eq!((w.stats.temple.taxes, w.stats.temple.restored, w.stats.temple.seizures, w.stats.temple.penances), (2, 1, 1, 1));
        assert!(same(before, all(&w, &m)));
    }

    #[test]
    fn whoever_is_played_does_not_pay_a_gift_or_penance() {
        let (mut w, m) = world(1);
        let priests = priests(&w);
        w.sim_mut(m[0]).norms[culture::FAITH] = 1.0;
        w.sim_mut(m[0]).store = 60.0;
        w.tribe.clergy.banned = Some((m[0], 0));
        crate::living::play_here(&mut w, m[0]);
        for _ in 0..300 {
            give(&mut w, &priests);
            relent(&mut w, m[0], &priests);
        }
        assert!(banned(&w));
        assert_eq!(w.sim(m[0]).store, 60.0);
    }

    #[test]
    fn whoever_is_played_makes_no_bargain_or_quarrel_with_the_temple() {
        let (mut w, m) = world(1);
        crate::living::play_here(&mut w, m[0]);
        let before = w.temple_rng.get_word_pos();
        decide(&mut w, m[0], &m[1..3], &[]);
        assert_eq!(w.temple_rng.get_word_pos(), before);
    }

    #[test]
    fn gifts_taxes_seizures_and_penance_move_goods_and_make_none() {
        let (mut w, m) = world(1);
        for &id in &m[7..12] {
            w.sim_mut(id).norms[culture::FAITH] = 0.9;
            w.sim_mut(id).store = 60.0;
        }
        w.sim_mut(m[1]).coin = 40.0;
        let before = all(&w, &m);
        let priests = priests(&w);
        assert_eq!(priests, vec![m[1], m[2]]);
        (0..100).for_each(|_| give(&mut w, &priests));
        assert!(w.stats.temple.gifts > 0 && goods(&w, &priests) > 30.0);
        w.tribe.clergy.taxed = true;
        tax(&mut w, m[0], &priests);
        seize(&mut w, m[0], &priests);
        assert!(w.stats.temple.seizures == 1 && w.sim(m[0]).coin > 0.0);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        w.tribe.clergy.banned = Some((m[0], 0));
        assert!(doubt(&w) > 1.0 && sway(&w)[Regime::Kingship as usize] < 0.0);
        (0..600).for_each(|_| relent(&mut w, m[0], &priests));
        assert!(w.stats.temple.penances == 1 && w.tribe.clergy.banned.is_none() && !w.tribe.clergy.taxed);
        let after = all(&w, &m);
        assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01, "{before:?} {after:?}");
    }

    #[test]
    fn sore_houses_and_a_rich_temple_speak_against_rule_by_priests() {
        let (mut w, m) = world(2);
        for &id in &m[3..7] {
            w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(id).norms[culture::FAITH] = 0.0;
            w.sim_mut(id).age = 50 * 12;
        }
        let poor = sway(&w);
        for _ in 0..200 {
            tribe_month(&mut w, m[0]);
        }
        assert!(w.stats.temple.quarrels[2] > 0 && sore(&w) > 0.0);
        let now = sway(&w);
        assert!(now[Regime::Temple as usize] < poor[Regime::Temple as usize] && now[Regime::Council as usize] > 0.0);
        w.cfg.temple_politics = false;
        assert_eq!((sway(&w), doubt(&w), exempt(&w, m[1])), ([0.0; 6], 1.0, false));
    }

    #[test]
    fn a_noble_priest_holds_to_house_or_temple_as_they_are() {
        let (mut w, m) = world(3);
        w.sim_mut(m[4]).role = Some(Role::Priest);
        w.sim_mut(m[4]).traits.set(Trait::Loyalty, 100.0);
        torn(&mut w, &[m[4]]);
        assert!(!wholehearted(&w, m[4]) && w.stats.temple.torn == 1);
        w.sim_mut(m[4]).traits.set(Trait::Loyalty, 0.0);
        w.sim_mut(m[4]).norms[culture::FAITH] = 1.0;
        w.sim_mut(m[4]).traits.set(Trait::Tradition, 100.0);
        torn(&mut w, &[m[4]]);
        assert!(wholehearted(&w, m[4]));
    }

    /// Food and coin everybody and every temple has.
    fn everything(w: &World) -> (f32, f32) {
        let people = w.sims.iter().fold((0.0, 0.0), |(f, c), s| (f + s.store, c + s.coin));
        w.public_works.all.iter().fold(people, |(f, c), x| (f + x.food, c + x.coin))
    }

    fn same(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
    }

    #[test]
    fn a_temple_chest_takes_gifts_and_penance_and_is_robbed_by_rulers() {
        let (mut w, m) = world(4);
        let cell = w.sim(m[0]).camp;
        let i = crate::publicworks::temple(&mut w, 1, cell, m[1]);
        w.public_works.all[i].coin = 30.0;
        for &id in &m[7..12] {
            w.sim_mut(id).norms[culture::FAITH] = 0.9;
            w.sim_mut(id).store = 60.0;
        }
        let before = everything(&w);
        let priests = priests(&w);
        (0..100).for_each(|_| give(&mut w, &priests));
        let food = w.public_works.all[i].food;
        assert!(food > 20.0 && w.sim(m[1]).store == 10.0, "into the chest and not the priest's store");
        assert!(goods(&w, &priests) > food + 20.0);
        assert!(seize(&mut w, m[0], &priests));
        assert!(w.public_works.all[i].food < food && w.public_works.all[i].coin < 30.0 && w.sim(m[0]).coin > 0.0);
        let food = w.public_works.all[i].food;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        w.tribe.clergy.banned = Some((m[0], 0));
        (0..600).for_each(|_| relent(&mut w, m[0], &priests));
        assert!(w.stats.temple.penances == 1 && w.public_works.all[i].food > food);
        assert!(same(before, everything(&w)), "{before:?} {:?}", everything(&w));
    }

    #[test]
    fn where_priests_rule_the_houses_quarrel_over_who_judges() {
        let (mut w, m) = world(5);
        for &id in &m[3..7] {
            w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(id).norms[culture::FAITH] = 0.0;
        }
        // Priests far from any house have no say there.
        let (near, far) = (w.sim(m[3]).camp, w.tribe.cells[0] + 1);
        (w.sim_mut(m[1]).camp, w.sim_mut(m[2]).camp) = (far, far);
        let (priests, houses) = (priests(&w), houses(&w));
        (0..200).for_each(|_| quarrel(&mut w, &priests, &houses));
        assert!(near != far && w.stats.temple.quarrels[1] == 0);
        w.tribe.state.regime = Regime::Temple;
        (0..200).for_each(|_| quarrel(&mut w, &priests, &houses));
        assert!(w.stats.temple.quarrels[1] > 0);
    }

    #[test]
    fn a_torn_high_priest_is_no_saint() {
        let (mut w, m) = world(6);
        w.tribe.chief = Some(m[1]);
        w.sim_mut(m[1]).norms[culture::FAITH] = 1.0;
        w.sim_mut(m[1]).traits.set(Trait::Tradition, 100.0);
        assert!(belief::called(w.sim(m[1])));
        let temple = |w: &World| crate::statecraft::leanings(w)[Regime::Temple as usize];
        let whole = temple(&w);
        w.tribe.clergy.torn.push(m[1]);
        // One priest the fewer, and no saint on the seat.
        assert!((whole - temple(&w) - 0.15).abs() < 0.001, "{whole} {}", temple(&w));
    }

    #[test]
    fn with_nothing_to_take_nobody_is_put_out() {
        let (mut w, m) = world(7);
        for &id in &m[1..3] {
            w.sim_mut(id).store = 2.0;
        }
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).norms[culture::FAITH] = 0.0;
        w.tribe.clergy.taxed = true;
        let (priests, houses) = (priests(&w), houses(&w));
        assert!(!seize(&mut w, m[0], &priests));
        for _ in 0..600 {
            w.tribe.clergy.grudges.insert(houses[0].0, 1.0);
            decide(&mut w, m[0], &priests, &houses);
        }
        assert_eq!((w.stats.temple.seizures, w.stats.temple.bans), (0, 0));
    }

    #[test]
    fn a_ruler_with_restive_houses_buys_a_blessing() {
        for chest in [false, true] {
            let (mut w, m) = world(8);
            if chest {
                let cell = w.sim(m[0]).camp;
                crate::publicworks::temple(&mut w, 1, cell, m[1]);
            }
            w.sim_mut(m[0]).store = 40.0;
            w.sim_mut(m[0]).norms[culture::FAITH] = 0.9;
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
            w.sim_mut(m[3]).traits.set(Trait::Ambition, 80.0);
            let (priests, houses) = (priests(&w), houses(&w));
            for &(h, _) in &houses {
                w.noble_houses[h as usize].slight = 0.4;
            }
            let (before, plain) = (everything(&w), sway(&w)[Regime::Kingship as usize]);
            (0..600).for_each(|_| decide(&mut w, m[0], &priests, &houses));
            assert_eq!((w.tribe.clergy.blessed, w.stats.temple.blessings), (Some(m[0]), 1));
            assert!(same(before, everything(&w)) && w.sim(m[0]).store == 32.0);
            assert!(w.tribe.clergy.grudges.contains_key(&houses[0].0) && !w.tribe.clergy.grudges.contains_key(&houses[1].0));
            assert_eq!(doubt(&w), STEADIED);
            let grudge = w.tribe.clergy.grudges[&houses[0].0];
            resent(&mut w, &houses);
            assert!(w.tribe.clergy.grudges[&houses[0].0] > grudge);
            let now = sway(&w)[Regime::Kingship as usize];
            w.tribe.clergy.blessed = None;
            assert!((now - sway(&w)[Regime::Kingship as usize] - BLESSED).abs() < 0.001 && now > plain);
            // It goes with the ruler.
            w.tribe.clergy.blessed = Some(m[0]);
            w.tribe.chief = Some(m[7]);
            tribe_month(&mut w, m[7]);
            assert_eq!(w.tribe.clergy.blessed, None);
            // And with a tax.
            w.tribe.chief = Some(m[0]);
            w.tribe.clergy.blessed = Some(m[0]);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[0]).norms[culture::FAITH] = 0.0;
            for _ in 0..600 {
                w.tribe.clergy.grudges.insert(houses[0].0, 1.0);
                decide(&mut w, m[0], &priests, &houses);
            }
            assert!(w.tribe.clergy.taxed && w.tribe.clergy.blessed.is_none());
        }
    }

    #[test]
    fn a_marriage_is_forbidden_between_cousins_and_no_other_couple() {
        for cousins in [false, true] {
            let (mut w, m) = world(9);
            w.sim_mut(m[3]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[3]).norms[culture::FAITH] = 0.0;
            (w.sim_mut(m[3]).partner, w.sim_mut(m[4]).partner) = (Some(m[4]), Some(m[3]));
            if cousins {
                // Their fathers had one mother.
                (w.sim_mut(m[3]).father, w.sim_mut(m[4]).father) = (Some(m[8]), Some(m[9]));
                (w.sim_mut(m[8]).mother, w.sim_mut(m[9]).mother) = (Some(m[10]), Some(m[10]));
            }
            let (priests, houses) = (priests(&w), houses(&w));
            (0..400).for_each(|_| quarrel(&mut w, &priests, &houses[..1]));
            assert_eq!(w.stats.temple.quarrels[3] > 0, cousins);
        }
    }

    #[test]
    fn a_temple_is_not_raided_again_for_years_and_the_houses_give_thanks_once() {
        let (mut w, m) = world(10);
        for &id in &m[1..3] {
            w.sim_mut(id).store = 80.0;
        }
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).norms[culture::FAITH] = 0.0;
        w.sim_mut(m[0]).prestige = 1.0;
        w.sim_mut(m[7]).norms[culture::FAITH] = 0.9;
        let (priests, houses) = (priests(&w), houses(&w));
        w.noble_houses[houses[0].0 as usize].slight = 1.0;
        w.tribe.clergy.banned = Some((m[0], 0));
        for _ in 0..600 {
            w.tribe.clergy.grudges.insert(houses[0].0, 1.0);
            decide(&mut w, m[0], &priests, &houses);
        }
        assert_eq!(w.stats.temple.seizures, 1);
        assert_eq!(w.noble_houses[houses[0].0 as usize].slight, PLEASED);
        assert!(w.sim(m[0]).prestige == BRAZEN && w.sim(m[7]).grievance == OUTRAGED);
        w.month += AGAIN;
        assert!(seize(&mut w, m[0], &priests));
    }

    #[test]
    fn a_priest_keeps_their_goods_from_governor_and_ruler_until_taxed() {
        let (mut w, m) = world(11);
        for &id in &m[1..3] {
            w.sim_mut(id).store = 30.0;
        }
        let there = [m[1], m[7]];
        for taxed in [false, true] {
            w.tribe.clergy.taxed = taxed;
            let held = |w: &World| (w.sim(m[1]).store, w.sim(m[7]).store);
            let before = held(&w);
            crate::statecraft::collect(&mut w, m[0], m[8], &there);
            let after = held(&w);
            assert!(after.1 < before.1 && (after.0 < before.0) == taxed, "{before:?} {after:?}");
            crate::realms::dues(&mut w, m[0], m[8], &there, 1.0);
            let last = held(&w);
            assert!(last.1 < after.1 && (last.0 < after.0) == taxed, "{after:?} {last:?}");
        }
    }

    #[test]
    fn coin_is_penance_too() {
        let (mut w, m) = world(12);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).coin) = (1.0, 20.0);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        w.tribe.clergy.banned = Some((m[0], 0));
        let priests = priests(&w);
        let before = everything(&w);
        (0..600).for_each(|_| relent(&mut w, m[0], &priests));
        assert!(w.sim(m[0]).coin == 10.0 && w.sim(m[1]).coin == 5.0 && same(before, everything(&w)));
    }

    #[test]
    fn a_married_queen_and_shared_priest_hearth_conserve_food() {
        use crate::sim::Sex;
        let (mut w, m) = world(10);
        w.cfg.household_stores = true;
        // Queen m[0] married to m[7], who holds the hearth's food.
        w.sim_mut(m[0]).sex = Sex::Female;
        w.sim_mut(m[7]).sex = Sex::Male;
        (w.sim_mut(m[0]).partner, w.sim_mut(m[7]).partner) = (Some(m[7]), Some(m[0]));
        (w.sim_mut(m[0]).store, w.sim_mut(m[7]).store) = (0.0, 50.0);
        w.sim_mut(m[0]).norms[culture::FAITH] = 0.9;
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        // Priestess m[2] married to priest m[1] at the same hearth.
        w.sim_mut(m[2]).sex = Sex::Female;
        w.sim_mut(m[1]).sex = Sex::Male;
        (w.sim_mut(m[2]).partner, w.sim_mut(m[1]).partner) = (Some(m[1]), Some(m[2]));
        (w.sim_mut(m[2]).store, w.sim_mut(m[1]).store) = (0.0, 40.0);
        let camp = w.sim(m[0]).camp;
        for &id in &[m[0], m[1], m[2], m[7]] {
            w.sim_mut(id).camp = camp;
        }
        let (priests, houses) = (priests(&w), houses(&w));
        for &(h, _) in &houses {
            w.noble_houses[h as usize].slight = 0.5;
        }
        let before = everything(&w);
        (0..600).for_each(|_| decide(&mut w, m[0], &priests, &houses));
        assert_eq!(w.stats.temple.blessings, 1);
        assert!(w.sim(m[7]).store < 50.0 && w.sim(m[0]).store == 0.0 && same(before, everything(&w)));
        // Levy deduplicates the shared priest hearth (taken once, not twice).
        let priest_food = w.sim(m[1]).store;
        let expected_food = SEIZES * (priest_food - keeps(&w, m[1])).max(0.0);
        let (taken, _) = levy(&mut w, m[0], &priests, SEIZES);
        assert!((taken - expected_food).abs() < 1e-3 && (w.sim(m[1]).store - (priest_food - expected_food)).abs() < 1e-3);
        assert!(w.sim(m[2]).store == 0.0 && same(before, everything(&w)));
        // Penance draws from the queen's husband's hearth.
        w.tribe.clergy.banned = Some((m[0], 0));
        let hearth_before = w.sim(m[7]).store;
        (0..600).for_each(|_| relent(&mut w, m[0], &priests));
        assert_eq!(w.stats.temple.penances, 1);
        assert!(w.sim(m[7]).store < hearth_before && w.sim(m[0]).store == 0.0 && same(before, everything(&w)));
    }

    #[test]
    fn two_runs_go_the_same_way() {
        let run = || {
            let cfg = Config { grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 2, starting_population: 80, farming_tribes: 2, statecraft: true, belief: true, specialists: true, hierarchy: true, temple_politics: true, many_gods: true, ..Config::bare() };
            let mut w = World::new(cfg, 42);
            (0..600).for_each(|_| w.step());
            (w.fingerprint(), w.stats.temple.clone())
        };
        assert_eq!(run(), run());
    }
}
