//! What makes a noble house more than a long list of cousins.
//!
//! Blood runs thin. Whoever is near the head of the house is noble, and so is anyone
//! who has made something of the name. The grandchildren of younger sons plough like
//! everybody else, and in time nobody remembers to bow.
//!
//! And it has land. A governor who has long run a camp comes to think of it as the
//! family's, and a ruler short of people to send lets it be so: the **house** holds
//! it from then on and the heir expects to follow. A ruler may put somebody else
//! there instead. The house remembers that, and one that once sat on the high seat
//! itself remembers more. Lords with something to remember are the quicker to send
//! the collectors home, and when one does others may take their chance.

use crate::culture::HIERARCHY;
use crate::genes::Trait;
use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::statecraft::Governor;
use crate::world::{ChronicleKind, World, people, person};
use crate::{realms, warbands};
use rand::Rng;

/// Grown people to each noble house a tribe has room for.
const ADULTS_EACH: usize = 90;
/// Yearly chance that someone of a younger branch is no longer thought noble.
const SINKS: f64 = 0.2;
/// Members up to which a house keeps count of all its cousins: it may need an heir.
const FEW: usize = 16;
/// How far people come to hold with rank where everybody eats from some patron's
/// hand and a chief has all there is to rule with, and how much of the way to it in a month.
const BOWING: [f32; 2] = [0.3, 0.6];
const LEARNED: f32 = 0.006;
/// Months of governing a camp before it may become the family's, and how soon it does then.
const LONG: u32 = 60;
const GRANTED: f64 = 1.0 / 36.0;
/// How far a grasping ruler begrudges a disloyal heir the place, and how much less kin.
const BEGRUDGES: f32 = 0.6;
const KIN: f32 = 0.3;
/// What a house holds against a ruler who did, what it feels each year for a seat
/// that was its own, and what is left of either after a year.
const SLIGHTED: f32 = 0.6;
const ONCE_RULED: f32 = 0.08;
const REMEMBERED: f32 = 0.9;
/// How much each land to be minded from afar speaks for having a king.
const ONE_HAND: f32 = 0.06;
/// What a slight adds to the will to go one's own way.
const STUNG: f64 = 0.4;

pub(crate) fn on(world: &World) -> bool {
    world.cfg.great_houses && world.cfg.hierarchy
}

/// How many grown people there are to a house, given what it was without this.
pub(crate) fn adults_each(world: &World, before: usize) -> usize {
    if on(world) { ADULTS_EACH } else { before }
}

/// A family needs something to be lord of. Where chiefs have little to rule with,
/// their friends have less.
pub(crate) fn founding(world: &World) -> f64 {
    if on(world) { realms::means(world, &world.tribe).min(1.0) as f64 } else { 1.0 }
}

/// People learn whom to bow to from who feeds them, judges them and hands out land.
/// This is how much more the active tribe holds with rank after a month of it.
pub(crate) fn whom_to_bow_to(world: &World, follow: f32) -> f32 {
    if !on(world) {
        return 0.0;
    }
    let to = BOWING[0] + BOWING[1] * follow * realms::means(world, &world.tribe).min(1.0);
    LEARNED * (to - world.tribe.customs[HIERARCHY]).max(0.0)
}

/// Whether someone keeps the name by what they are themself.
fn made_good(world: &World, id: SimId) -> bool {
    world.tribes.iter().any(|t| t.chief == Some(id) || t.state.governors.iter().any(|g| g.who == id) || t.realm.provinces.iter().any(|p| p.governor == Some(id)))
        || warbands::war_party(world, id).is_some()
}

/// Those of a house who are near enough its head, their children with them.
fn near(world: &World, h: usize) -> Vec<SimId> {
    let house = &world.noble_houses[h];
    let head = world.sim(house.head);
    let mut stay: Vec<SimId> = house.members.iter().copied().filter(|&m| {
        let s = world.sim(m);
        let grandchild = [s.father, s.mother].into_iter().flatten().any(|p| head.children.contains(&p));
        m == house.head || social::close_kin(s, head) || grandchild || made_good(world, m)
    }).collect();
    let children: Vec<SimId> = house.members.iter().copied().filter(|&m| {
        let s = world.sim(m);
        !s.is_adult() && !stay.contains(&m) && [s.father, s.mother].into_iter().flatten().any(|p| stay.contains(&p))
    }).collect();
    stay.extend(children);
    stay
}

/// Once a year younger branches of a house may sink among the free folk.
pub(crate) fn branches(world: &mut World, h: usize) {
    if !on(world) || world.noble_houses[h].ended.is_some() || !(world.month as usize + h).is_multiple_of(12) {
        return;
    }
    grudge(world, h);
    let near = near(world, h);
    for m in world.noble_houses[h].members.clone() {
        if world.noble_houses[h].members.len() > FEW && !near.contains(&m) && world.nobility_rng.gen_bool(SINKS) {
            nobility::leave(world, h, m);
            world.stats.nobility.sunk += 1;
        }
    }
}

/// What a house forgives in a year and what it doesn't, and which land is still its own.
fn grudge(world: &mut World, h: usize) {
    let house = &world.noble_houses[h];
    let Some(t) = world.tribe_index(house.tribe) else { return };
    let ruler = world.tribes[t].chief.filter(|&c| world.sim(c).alive);
    let ours = ruler.is_some_and(|c| world.sim(c).noble_house == Some(h as u32));
    let in_laws = ruler.is_some_and(|c| house.members.iter().any(|&m| social::close_kin(world.sim(m), world.sim(c))));
    let once = ONCE_RULED * house.chiefs.min(5) as f32 / 5.0;
    let slight = if ours { 0.0 } else { house.slight * REMEMBERED * if in_laws { 0.7 } else { 1.0 } + if in_laws { 0.0 } else { once } };
    let mut lands = house.lands.clone();
    lands.retain(|&c| world.land.owner[c] == house.tribe);
    let house = &mut world.noble_houses[h];
    (house.slight, house.lands) = (slight.min(1.5), lands);
}

/// A governor has run a camp for so long that it is as good as theirs. Asked once every so many months.
pub(crate) fn grant(world: &mut World, chief: SimId, g: Governor, months: u32) {
    if !on(world) || world.month < g.since + LONG || nobility::aristocracy(world, &world.tribe) <= 0.0 {
        return;
    }
    let of = nobility::house_of(world, g.who).map(|h| h.id as usize);
    if of.is_some_and(|h| world.noble_houses[h].lands.contains(&g.cell)) || !world.nobility_rng.gen_bool(GRANTED * months as f64) {
        return;
    }
    let h = of.unwrap_or_else(|| nobility::found(world, g.who) as usize);
    for house in &mut world.noble_houses {
        house.lands.retain(|&c| c != g.cell);
    }
    let house = &mut world.noble_houses[h];
    house.lands.push(g.cell);
    house.slight *= 0.5;
    let (name, tribe) = (house.name.clone(), world.tribe.id);
    let first = world.stats.nobility.granted == 0;
    world.stats.nobility.granted += 1;
    let text = format!("{} had governed for the {} so long that {} gave the house of {name} the land to hold", person(g.who), people(tribe), person(chief));
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 1 }, tribe, text);
}

/// The heir to a camp that a house holds, if there is one and the ruler lets them have it.
pub(crate) fn heir(world: &mut World, chief: SimId, cell: usize) -> Option<SimId> {
    if !on(world) {
        return None;
    }
    let tribe = world.tribe.id;
    let h = world.noble_houses.iter().position(|h| h.ended.is_none() && h.tribe == tribe && h.lands.contains(&cell))?;
    let house = &world.noble_houses[h];
    let head = world.sim(house.head);
    let fit = |&id: &SimId| {
        let s = world.sim(id);
        id != chief && s.alive && s.is_adult() && !s.is_bound(world.month) && s.carrying.is_none() && world.tribe.members.contains(&id)
            && !world.tribe.state.governors.iter().any(|g| g.who == id)
    };
    let key = |id: SimId| (world.sim(id).camp == cell, id == house.head, social::close_kin(world.sim(id), head), world.sim(id).age, std::cmp::Reverse(id));
    let who = house.members.iter().copied().filter(fit).max_by_key(|&id| key(id))?;
    let (s, c) = (world.sim(who), world.sim(chief));
    let kin = if social::close_kin(s, c) || s.noble_house.is_some() && s.noble_house == c.noble_house { KIN } else { 1.0 };
    let begrudged = BEGRUDGES * kin * c.t(Trait::Ambition) / 100.0 * (1.0 - s.t(Trait::Loyalty) / 100.0 + 0.5 * house.slight);
    let name = house.name.clone();
    if !world.nobility_rng.gen_bool(begrudged.clamp(0.0, 1.0) as f64) {
        world.stats.nobility.inherited += 1;
        return Some(who);
    }
    let house = &mut world.noble_houses[h];
    house.lands.retain(|&c| c != cell);
    house.slight = (house.slight + SLIGHTED).min(1.5);
    world.stats.nobility.refused += 1;
    world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} would not let {} have the land that the house of {name} had held among the {}", person(chief), person(who), people(tribe)));
    None
}

/// Someone has followed the last governor of a province. If it was within the house that is the way of it.
pub(crate) fn followed(world: &mut World, last: SimId, who: SimId) {
    let of = world.sim(who).noble_house;
    if on(world) && of.is_some() && world.sim(last).noble_house == of && world.noble_houses[of.unwrap() as usize].lands.contains(&world.sim(who).camp) {
        world.stats.nobility.inherited += 1;
    }
}

/// What speaks for one ruler over many lands, and the houses with enough behind them
/// to have a say of their own.
pub(crate) fn one_hand(world: &World) -> f32 {
    if on(world) { ONE_HAND * (world.tribe.realm.provinces.len() + world.tribe.state.governors.len()).min(4) as f32 } else { 0.0 }
}

pub(crate) fn has_a_say(world: &World, h: &nobility::NobleHouse) -> bool {
    !on(world) || !h.lands.is_empty() || h.members.len() >= FEW / 2
}

/// How much someone of the last governor's house is looked to for the next in a province.
pub(crate) fn succeeds(world: &World, last: Option<SimId>, id: SimId) -> f32 {
    let house = |id: SimId| world.sim(id).noble_house;
    if on(world) && last.is_some_and(|g| house(g).is_some() && house(g) == house(id)) { 1.0 } else { 0.0 }
}

/// The will of a governor to go their own way, given what their house has against the ruler.
pub(crate) fn resentment(world: &World, id: SimId, drive: f64) -> f64 {
    match nobility::house_of(world, id) {
        Some(h) if on(world) => drive * (1.0 + h.slight as f64) + STUNG * h.slight as f64 * (1.0 - world.sim(id).t(Trait::Loyalty) as f64 / 100.0),
        _ => drive,
    }
}

/// One lord has sent the collectors home. Others with a slight to remember may follow.
pub(crate) fn rise_with(world: &mut World, first: SimId) {
    if !on(world) {
        return;
    }
    let slight = |world: &World, id: SimId| nobility::house_of(world, id).map_or(0.0, |h| h.slight);
    let mut also = Vec::new();
    for g in world.tribe.state.governors.clone() {
        let will = 0.6 * slight(world, g.who) * (1.0 - world.sim(g.who).t(Trait::Loyalty) / 100.0);
        if will > 0.0 && world.nobility_rng.gen_bool(will.min(1.0) as f64) {
            also.push(g.who);
        }
    }
    if also.is_empty() {
        return;
    }
    world.tribe.state.governors.retain(|g| !also.contains(&g.who));
    world.tribe.breakaway.extend(&also);
    world.stats.nobility.joined += also.len() as u32;
    let names: Vec<String> = also.iter().map(|&id| person(id)).collect();
    let tribe = world.tribe.id;
    world.chronicle(ChronicleKind::Leadership, 3, tribe, format!("{} had long had cause against the ruler of the {}, and rose along with {}", names.join(" and "), people(tribe), person(first)));
}

/// Camps held by noble houses now.
pub(crate) fn lands(world: &World) -> usize {
    world.noble_houses.iter().filter(|h| h.ended.is_none()).map(|h| h.lands.len()).sum()
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.nobility;
    format!(
        "Noble lands: {} held of a ruler now; {} given to a house over time, {} passed to an heir and {} kept from one; {} lords rose because another had; {} people of younger branches were nobles no longer",
        lands(world), t.granted, t.inherited, t.refused, t.joined, t.sunk
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// One people that sets store by blood, the first of whom is chief.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { founding_tribes: 1, starting_population: 60, hierarchy: true, great_houses: true, farming: false, ..Config::bare() };
        let mut w = World::new(cfg, 9);
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.mother, s.father) = (None, None, 400, None, None);
            (s.wives, s.children, s.carrying) = (Vec::new(), Vec::new(), None);
        }
        w.tribes[0].customs[HIERARCHY] = 0.8;
        let m = w.tribes[0].members.clone();
        w.tribes[0].chief = Some(m[0]);
        w.activate(0);
        (w, m)
    }

    /// `head` founds a house with these children, who have children of their own in turn.
    fn line_of(w: &mut World, ids: &[SimId]) -> usize {
        for pair in ids.windows(2) {
            w.sim_mut(pair[0]).children.push(pair[1]);
            w.sim_mut(pair[1]).father = Some(pair[0]);
        }
        let h = nobility::found(w, ids[0]) as usize;
        for &id in &ids[1..] {
            if w.sim(id).noble_house.is_none() {
                w.sim_mut(id).noble_house = Some(h as u32);
                w.noble_houses[h].members.push(id);
            }
        }
        h
    }

    #[test]
    fn a_great_grandchild_ploughs_like_everybody_else() {
        let (mut w, m) = world();
        let h = line_of(&mut w, &m[1..6]);
        assert_eq!(w.noble_houses[h].members.len(), 5);
        for &id in &m[20..20 + FEW] {
            w.sim_mut(id).noble_house = Some(h as u32);
            w.noble_houses[h].members.push(id);
        }
        for _ in 0..1200 {
            w.month += 1;
            branches(&mut w, h);
        }
        assert!(w.noble_houses[h].members.starts_with(&m[1..4]), "the head, a child and a grandchild");
        assert_eq!((w.noble_houses[h].members.len(), w.stats.nobility.sunk), (FEW, 5), "a house keeps some cousins");
    }

    #[test]
    fn a_house_keeps_its_land_unless_the_ruler_begrudges_it() {
        let after = |ambition: f32, loyalty: f32| {
            let (mut w, m) = world();
            w.month = 100;
            let cell = w.tribe.cells[0];
            let g = Governor { who: m[1], cell, since: 0 };
            while w.stats.nobility.granted == 0 {
                grant(&mut w, m[0], g, 1);
            }
            let h = w.sim(m[1]).noble_house.expect("a lord is noble") as usize;
            assert_eq!(w.noble_houses[h].lands, vec![cell]);
            w.sim_mut(m[2]).noble_house = Some(h as u32);
            w.noble_houses[h].members.push(m[2]);
            w.sim_mut(m[1]).alive = false;
            w.sim_mut(m[0]).traits.set(Trait::Ambition, ambition);
            w.sim_mut(m[2]).traits.set(Trait::Loyalty, loyalty);
            let mut kept = 0;
            for _ in 0..200 {
                w.noble_houses[h].slight = 0.0;
                w.noble_houses[h].lands = vec![cell];
                kept += (heir(&mut w, m[0], cell) == Some(m[2])) as u32;
            }
            assert!(resentment(&w, m[2], 0.1) >= 0.1);
            kept
        };
        assert_eq!(after(0.0, 0.0), 200);
        assert!((40..140).contains(&after(100.0, 0.0)));
        assert_eq!(after(100.0, 100.0), 200);
    }
}
