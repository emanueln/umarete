//! Temple, crown and nobles, each with something the others want.
//!
//! **The temple has goods.** The devout give what they can spare to the priests, and no governor
//! collects from them. A rich temple is envied, and what a house's own people give it is so much
//! less for the house.
//!
//! **Nobles quarrel with it** over gifts out of the family, priests who answer to nobody on the
//! house's land, who is to follow as head, and whom a cousin may marry. A house remembers, and
//! wants the say for itself. A head who is devout lets it go.
//!
//! **A priest of a great house is pulled two ways.** Whoever holds harder to their house than to
//! their calling speaks for it, and counts for nothing with the temple. One who holds to the temple
//! is lost to the house, which minds that.
//!
//! **A ruler takes a side**, whichever pays: the loot of a rich temple and the thanks of nobles who
//! are sore at it, or the good will of the devout. They may tax what was exempt, and then take from
//! it outright. The priests may put such a ruler out of the temple, and then people are readier to
//! rise, until the ruler makes it good or is gone.
//!
//! None of it says who wins. What speaks for each way of ruling (see `statecraft`) comes of what
//! these have against each other. Rolls are on `World::temple_rng`. `--no-temple-politics` turns it
//! off.

use crate::belief;
use crate::culture;
use crate::genes::Trait;
use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::statecraft::Regime;
use crate::world::{ChronicleKind, World, people, person};
use crate::{coin, pantheon};
use rand::Rng;
use std::collections::BTreeMap;

/// Food people keep by before they give or are taxed.
const KEEPS: f32 = 3.0;
/// Monthly chance that someone devout gives to the temple, how devout that takes, the share of what
/// they can spare that the most devout part with, and the most anyone parts with at once.
const GIVES: f64 = 1.0 / 4.0;
const DEVOUT: f32 = 0.55;
const SHARE: f32 = 0.25;
const MOST: f32 = 4.0;
/// Months of food the priests have to each grown person for the temple to be as envied as can be.
const RICH: f32 = 0.5;
/// Monthly chance that the most ambitious and least devout head of a house finds something to
/// quarrel over, what it adds to what the house holds against the temple, and what is left of that
/// after a month.
const QUARREL: f64 = 1.0 / 12.0;
const SORE: f32 = 0.35;
const FADES: f32 = 0.98;
/// What a priest close kin to the head of a house holds to it for, over their loyalty.
const BLOOD: f32 = 0.25;
/// Monthly chance that a ruler makes up their mind about the temple, what has to be in it for them
/// to move against it, and the share of its goods that they tax each month or take at a stroke.
const DECIDES: f64 = 1.0 / 18.0;
const WORTH_IT: f32 = 0.35;
const TAX: f32 = 0.01;
const SEIZES: f32 = 0.4;
/// What it does to a house's slight when the ruler sides with it, or against it.
const PLEASED: f32 = 0.6;
const PASSED_OVER: f32 = 0.2;
/// Chance that priests as devout as can be, among people who are too, put out a ruler who taxes or
/// takes; the monthly chance that the meekest ruler of the most devout people makes it good; and
/// the share of their stores that it costs them.
const BANS: f64 = 0.8;
const SUBMITS: f64 = 1.0 / 12.0;
const PENANCE: f32 = 0.5;

/// What speaks against the temple for each sore house and for its riches, what a sore house adds to
/// wanting a council or a king to stand between them, and what a ruler loses by being put out.
const AGAINST: f32 = 0.1;
const ENVY: f32 = 0.2;
const OWN_SAY: f32 = 0.07;
const BETWEEN: f32 = 0.1;
const SHUNNED: f32 = 0.2;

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
    /// Exemptions set aside and given back, what was taxed, and what was taken outright.
    pub taxes: u32,
    pub restored: u32,
    pub taxed: f64,
    pub seizures: u32,
    pub seized: f64,
    pub bans: u32,
    pub penances: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.temple_politics && world.cfg.statecraft && world.cfg.belief
}

/// Priests of the active tribe's gods who are free to act.
fn priests(world: &World) -> Vec<SimId> {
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

/// Goods the priests have, in months of food.
fn goods(world: &World, priests: &[SimId]) -> f32 {
    priests.iter().map(|&id| { let s = world.sim(id); s.store.max(0.0) + s.coin.max(0.0) / coin::price(world, id) }).sum()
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
    add[Regime::Temple as usize] = -AGAINST * sore - ENVY * envy;
    add[Regime::Council as usize] = OWN_SAY * sore;
    let banned = world.tribe.clergy.banned.is_some_and(|b| world.tribe.chief == Some(b.0));
    // A crown does well by standing between two that are at odds, unless one of them has put it out.
    add[Regime::Kingship as usize] = BETWEEN * sore.min(1.0) - if banned { SHUNNED } else { 0.0 };
    add
}

/// How much readier people are to rise against a ruler the priests have put out.
pub(crate) fn doubt(world: &World) -> f64 {
    let banned = on(world) && world.tribe.clergy.banned.is_some_and(|b| world.tribe.chief == Some(b.0));
    if banned { 1.0 + 2.0 * world.tribe.customs[culture::FAITH] as f64 } else { 1.0 }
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
    for g in world.tribe.clergy.grudges.values_mut() {
        *g *= FADES;
    }
    world.tribe.clergy.grudges.retain(|h, g| *g > 0.05 && houses.iter().any(|x| x.0 == *h));
    // Whoever put a ruler out, that is over when the ruler is gone, or the priests are.
    if world.tribe.clergy.banned.is_some_and(|b| b.0 != chief) || priests.is_empty() {
        world.tribe.clergy.banned = None;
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
    } else {
        (world.tribe.clergy.taxed, world.tribe.clergy.banned) = (false, None);
    }
}

fn add_sore(world: &mut World, house: u32, by: f32) {
    let g = world.tribe.clergy.grudges.entry(house).or_default();
    *g = (*g + by).min(1.5);
}

/// Someone devout gives what they can spare to whichever priest is most called.
fn give(world: &mut World, priests: &[SimId]) {
    if !world.temple_rng.gen_bool(GIVES) {
        return;
    }
    let spare = |id: SimId| {
        let s = world.sim(id);
        let fit = s.alive && s.is_adult() && !s.is_bound(world.month) && !specialists::is_priest(s) && s.norms[culture::FAITH] >= DEVOUT && s.store > KEEPS;
        if fit && pantheon::theirs(&world.tribe, s.faith) { ((s.store - KEEPS) * SHARE * s.norms[culture::FAITH]).min(MOST) } else { 0.0 }
    };
    let could: Vec<(SimId, f32)> = world.tribe.members.iter().copied().map(|id| (id, spare(id))).filter(|x| x.1 > 0.0).collect();
    if could.is_empty() {
        return;
    }
    let (donor, gift) = could[crate::maths::pick(&mut world.temple_rng, could.len())];
    let calling = |&id: &SimId| belief::calling(world.sim(id));
    let Some(to) = priests.iter().copied().max_by(|a, b| calling(a).total_cmp(&calling(b)).then(b.cmp(a))) else { return };
    world.sim_mut(donor).store -= gift;
    world.sim_mut(to).store += gift;
    world.stats.temple.gifts += 1;
    world.stats.temple.given += gift as f64;
    // A head who sees it go out of the family.
    let Some((house, head)) = nobility::house_of(world, donor).map(|h| (h.id, h.head)) else { return };
    let h = world.sim(head);
    if head != donor && h.alive && !to_the_house(world, to, house) && world.temple_rng.gen_bool((1.0 - h.norms[culture::FAITH]).clamp(0.0, 1.0) as f64) {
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
    for &id in priests {
        let Some((house, head)) = nobility::house_of(world, id).map(|h| (h.id, h.head)) else { continue };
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
    for &(house, head) in houses {
        let s = world.sim(head);
        let drive = (s.t(Trait::Ambition) / 100.0) * (1.0 - s.norms[culture::FAITH]) * (1.0 + envy);
        if !world.temple_rng.gen_bool((QUARREL * drive as f64).clamp(0.0, 1.0)) {
            continue;
        }
        let h = &world.noble_houses[house as usize];
        let mut over = Vec::new();
        // A priest on the house's land answers to the temple, not to the house.
        if priests.iter().any(|&p| h.lands.contains(&world.sim(p).camp) && !to_the_house(world, p, house)) {
            over.push(1);
        }
        // The head is old, and the priests will have their say on who follows.
        if world.sim(head).age >= 45 * 12 {
            over.push(2);
        }
        // Cousins marry to keep things in the family, and the priests forbid it.
        let kin_wed = h.members.iter().any(|&m| world.sim(m).alive && world.sim(m).partner.is_some_and(|p| h.members.contains(&p) || social::close_kin(world.sim(m), world.sim(p))));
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
    if !world.temple_rng.gen_bool(DECIDES) {
        return;
    }
    let c = world.sim(chief);
    let (ambition, faith) = (c.t(Trait::Ambition) / 100.0, c.norms[culture::FAITH]);
    let devotion = world.tribe.customs[culture::FAITH];
    let pull = ambition * envy(world, priests) + 0.25 * sore(world) + 0.3 * (1.0 - faith) - 0.6 * faith * devotion;
    // Nobody acts on it for sure.
    let against = pull + world.temple_rng.gen_range(-0.2..0.2) >= WORTH_IT;
    let tribe = world.tribe.id;
    if !against {
        if world.tribe.clergy.taxed && faith >= DEVOUT {
            world.tribe.clergy.taxed = false;
            world.stats.temple.restored += 1;
            world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} gave the priests of the {} their exemption back", person(chief), people(tribe)));
            take_sides(world, houses, false);
        }
        return;
    }
    if !world.tribe.clergy.taxed {
        world.tribe.clergy.taxed = true;
        let first = world.stats.temple.taxes == 0;
        world.stats.temple.taxes += 1;
        world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("{} had the goods of the priests of the {} taxed like anybody's", person(chief), people(tribe)));
    } else {
        seize(world, chief, priests);
    }
    take_sides(world, houses, true);
    ban(world, chief, priests);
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

/// Takes `share` of what each priest has over what they keep by, and returns what it was worth.
fn levy(world: &mut World, chief: SimId, priests: &[SimId], share: f32) -> f32 {
    let mut sum = 0.0;
    for &id in priests {
        let price = coin::price(world, id);
        let s = world.sim(id);
        let (food, money) = (share * (s.store - KEEPS).max(0.0), share * s.coin.max(0.0));
        let s = world.sim_mut(id);
        s.store -= food;
        s.coin -= money;
        let c = world.sim_mut(chief);
        c.store += food;
        c.coin += money;
        sum += food + money / price;
    }
    sum
}

fn tax(world: &mut World, chief: SimId, priests: &[SimId]) {
    if world.tribe.clergy.taxed {
        let sum = levy(world, chief, priests, TAX);
        world.stats.temple.taxed += sum as f64;
    }
}

fn seize(world: &mut World, chief: SimId, priests: &[SimId]) {
    let sum = levy(world, chief, priests, SEIZES);
    if sum < 1.0 {
        return;
    }
    let first = world.stats.temple.seizures == 0;
    world.stats.temple.seizures += 1;
    world.stats.temple.seized += sum as f64;
    for &id in priests {
        world.sim_mut(id).grievance += 0.3;
    }
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("{} had {sum:.0} months of food carried out of the temple of the {}", person(chief), people(tribe)));
}

/// The priests may put a ruler out, unless one of them is too much the ruler's kin to hear of it.
fn ban(world: &mut World, chief: SimId, priests: &[SimId]) {
    if world.tribe.clergy.banned.is_some() {
        return;
    }
    let house = world.sim(chief).noble_house;
    let true_to_it: Vec<SimId> = priests.iter().copied().filter(|&p| wholehearted(world, p) || world.sim(p).noble_house != house).collect();
    if true_to_it.is_empty() {
        return;
    }
    let calling = true_to_it.iter().map(|&p| belief::calling(world.sim(p))).sum::<f32>() / true_to_it.len() as f32;
    if !world.temple_rng.gen_bool((BANS * (calling * world.tribe.customs[culture::FAITH]) as f64).clamp(0.0, 1.0)) {
        return;
    }
    world.tribe.clergy.banned = Some((chief, world.month));
    let first = world.stats.temple.bans == 0;
    world.stats.temple.bans += 1;
    world.sim_mut(chief).prestige *= 0.5;
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, format!("The priests of the {} put {} out of the temple, and said that nobody was bound to obey them", people(tribe), person(chief)));
}

/// A ruler who has been put out may give in: the meeker they are and the more devout their people,
/// the sooner, and later with houses behind them.
fn relent(world: &mut World, chief: SimId, priests: &[SimId]) {
    if world.tribe.clergy.banned.is_none_or(|b| b.0 != chief) {
        return;
    }
    let meek = 1.0 - world.sim(chief).t(Trait::Ambition) / 100.0;
    let chance = SUBMITS * (meek * world.tribe.customs[culture::FAITH] / (1.0 + sore(world))) as f64;
    if !world.temple_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        return;
    }
    let penance = PENANCE * (world.sim(chief).store - KEEPS).max(0.0);
    world.sim_mut(chief).store -= penance;
    for &id in priests {
        world.sim_mut(id).store += penance / priests.len() as f32;
    }
    (world.tribe.clergy.banned, world.tribe.clergy.taxed) = (None, false);
    world.stats.temple.penances += 1;
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} stood barefoot before the priests of the {}, gave back what they could and was taken in again", person(chief), people(tribe)));
}

pub(crate) fn line(worlds: &[World]) -> String {
    let sum = |f: &dyn Fn(&Tally) -> f64| worlds.iter().map(|w| f(&w.stats.temple)).sum::<f64>();
    format!(
        "Temple, crown and nobles: {:.0} gifts of {:.0} food to the priests; houses quarrelled with the temple {:.0} times over gifts, {:.0} over who judges on their land, {:.0} over who should follow and {:.0} over a marriage; {:.0} priests held to their house and {:.0} times one was lost to it; exemptions were set aside {:.0} times and given back {:.0}, {:.0} food was taxed and {:.0} times {:.0} was carried off; {:.0} rulers were put out of the temple and {:.0} did penance",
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
        sum(&|t| t.seizures as f64),
        sum(&|t| t.seized),
        sum(&|t| t.bans as f64),
        sum(&|t| t.penances as f64)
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
