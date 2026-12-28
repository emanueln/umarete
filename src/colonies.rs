//! Colonies: peoples that went over the sea from another, and what they keep of it.
//!
//! Peoples already go over the water: a crowded village hives off to open ground beside it, which may
//! be over a strait (`realms`), far camps go their own way, bachelors sail off to seize a coast
//! (`adventurers`). What comes of them afterwards is the same as for any other people.
//!
//! **Sailing out.** A people that knows boats, with a camp grown past what a village holds, may send
//! some of its households over the water, to the best open coast its boats reach from its own shore
//! (elsewhere on the island a long way round by foot, or other land), when that is better ground than
//! any still open that they could walk to. Whoever of the camp's heads of household is most ambitious leads, and their
//! kin and neighbours go along, up to a quarter of the camp. They take the tongue, the customs and the
//! gods along, and the ground they land on is theirs. Only those who live in the camp are asked: where
//! the leader's following there is more than a quarter of it, kin go first and the rest stay behind.
//! (`--no-small-colonies` lets every head take their whole following, wherever its people live.)
//!
//! A people that went over the sea from another, by sailing out or any other way, landing where no one
//! could have walked to from home, is its **colony**, and the two remember it.
//!
//! **The bond.** It is as warm at first as the two were with each other when they parted. Each year it
//! cools a little, the more the further apart they live; it holds while they keep the same faith and
//! speak the same tongue, and while it is warm the two think better of each other and are slow to
//! raid each other. A colony whose ruler is ambitious and owes little to anyone may go its own way
//! early, the more so where the bond is cool, and war between the two ends it at once.
//!
//! **In war.** When either is attacked, the other may come to its defence, if any of its people are
//! near enough to the fight, with a chance as great as the bond is warm.
//!
//! Someone whose life is being played (see `living`) never leads a sailing or breaks a bond unasked,
//! though they may go along when the head they follow sails.
//!
//! Rolls are on `World::colonies_rng`. `--no-colonies` turns it off.

use crate::sim::SimId;
use crate::world::{ChronicleKind, World, people};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// How long after its founding a people can still be taken for a colony of the people it left.
const NEW: u32 = 24;
/// How warm a bond starts between two peoples who parted as neither friends nor enemies, and what
/// their relations add or take.
const START: f32 = 0.7;
/// What the bond loses each year, and how much more for each parcel between the two lands; what a
/// faith and a tongue in common give back.
const FADES: f32 = 0.03;
const FAR: f32 = 0.002;
const FAITH: f32 = 0.01;
const TONGUE: f32 = 0.01;
/// How far a year of a warm bond moves the two peoples' relations toward friendship.
const FRIENDS: f32 = 0.08;
/// Below this the bond is gone; relations below this end it at once.
const COLD: f32 = 0.1;
const ENEMIES: f32 = -0.3;
/// Yearly chance that a colony's ruler as ambitious and as little loyal as can be, with a bond as cool
/// as can be, goes their own way.
const OWN_WAY: f32 = 0.25;
/// Grown people a camp can hold before some would sooner sail; yearly chance to, when there are twice
/// as many; how many have to go, and stay.
const TOWN: f32 = 40.0;
const SAIL: f32 = 0.2;
const SETTLERS: usize = 10;
/// Share of the camp's grown people who go at most.
const QUARTER: usize = 4;
/// Share of those near a fight who turn out when a mother or a colony comes to help, and how many
/// parcels off they may be: they come by boat.
pub(crate) const TURNOUT: f32 = 0.35;
pub(crate) const REACH: usize = 6;

/// The bond between a colony and the people it went out from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bond {
    pub mother: u32,
    pub since: u32,
    pub warmth: f32,
}

/// Colonies by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub bonds: BTreeMap<u32, Bond>,
    /// Colonies whose bond is over: they are not taken for colonies again.
    pub over: BTreeSet<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Colonies founded over the sea; bonds that cooled away, that a colony's ruler ended and that
    /// ended in war or when one of the two was gone.
    pub founded: u32,
    /// Of them, those founded by households who sailed out, and the people who went.
    pub sailed: u32,
    pub settlers: u32,
    pub cooled: u32,
    pub own_way: u32,
    pub war: u32,
    pub gone: u32,
    /// Times one came to the other's defence, and the people they sent.
    pub defended: u32,
    pub helpers: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.colonies
}

/// Once a year, with all tribes in their places.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) {
        return;
    }
    found(world);
    let ids: Vec<u32> = world.colonies.bonds.keys().copied().collect();
    for id in ids {
        keep(world, id);
    }
}

/// Peoples founded in the last year on land their parent could not walk to.
fn found(world: &mut World) {
    let month = world.month;
    let fresh: Vec<(u32, u32)> = world.lineage.iter().filter(|b| b.ended.is_none() && month.saturating_sub(b.founded) < NEW).filter_map(|b| b.parent.map(|p| (b.id, p))).collect();
    for (id, mother) in fresh {
        if world.colonies.bonds.contains_key(&id) || world.colonies.over.contains(&id) {
            continue;
        }
        let (Some(a), Some(m)) = (world.tribe_index(id), world.tribe_index(mother)) else { continue };
        let (t, home) = (&world.tribes[a], &world.tribes[m]);
        if t.outcast.is_some() || home.outcast.is_some() || t.cells.is_empty() || home.cells.is_empty() || !over_sea(world, &t.cells, &home.cells) {
            continue;
        }
        let warmth = (START + world.relation(id, mother)).clamp(0.0, 1.0);
        if warmth < COLD {
            continue;
        }
        world.colonies.bonds.insert(id, Bond { mother, since: month, warmth });
        world.stats.colonies.founded += 1;
        world.chronicle(ChronicleKind::Tribe, 1, id, format!("The {}, who had gone over the sea, held the {} for their mother people", people(id), people(mother)));
    }
}

/// At the end of the year, with all tribes in their places: crowded coastal camps may send households
/// over the sea.
pub(crate) fn sail(world: &mut World) {
    if !on(world) || !(world.month + 1).is_multiple_of(12) {
        return;
    }
    let mut sent = Vec::new();
    for i in 0..world.tribes.len() {
        let t = &world.tribes[i];
        if t.chief.is_some_and(|c| crate::living::is(world, c)) { continue; }
        let Ok((camp, grown, target, odds)) = voyage(world, i) else { continue };
        if !world.colonies_rng.gen_bool(odds) {
            continue;
        }
        world.activate(i);
        let new = send_out(world, camp, grown, target);
        world.activate(i);
        sent.extend(new);
    }
    land(world, &sent);
}

pub(crate) fn voyage(world: &World, i: usize) -> Result<(usize, usize, usize, f64), &'static str> {
    let t = &world.tribes[i];
    if !(world.month + 1).is_multiple_of(12) { return Err("households sail at year's end"); }
    if t.outcast.is_some() || t.members.is_empty() || t.cells.is_empty() { return Err("your people have no land"); }
    if !crate::tech::has_boats(world, i) { return Err("your people lack boats"); }
    let (camp, grown, target) = harbour(world, i).ok_or("no crowded camp with better ground over the sea")?;
    let press = (grown as f32 / TOWN - 1.0).clamp(0.0, 2.0);
    Ok((camp, grown, target, (SAIL * press).min(1.0) as f64))
}

pub(crate) fn order(world: &mut World, i: usize) -> Result<String, String> {
    let (camp, grown, target, odds) = voyage(world, i)?;
    if !world.living_rng.gen_bool(odds) { return Ok("The households chose to stay".into()); }
    world.activate(i);
    let sent = send_out(world, camp, grown, target);
    world.activate(i);
    let sailing = sent.ok_or("too few households can go or stay behind")?;
    land(world, &[sailing]);
    Ok(format!("You sent {} people over the sea", sailing.2))
}

fn land(world: &mut World, sent: &[(u32, SimId, usize)]) {
    for t in std::mem::take(&mut world.new_tribes) {
        let (id, from) = (t.id, t.founding.map_or(u32::MAX, |f| f.0));
        world.settle(t);
        if let Some(&(_, leader, n)) = sent.iter().find(|x| x.0 == id) {
            world.shift_relation(id, from, 0.3);
            let warmth = (START + world.relation(id, from)).clamp(0.0, 1.0);
            world.colonies.bonds.insert(id, Bond { mother: from, since: world.month, warmth });
            let c = &mut world.stats.colonies;
            (c.founded, c.sailed, c.settlers) = (c.founded + 1, c.sailed + 1, c.settlers + n as u32);
            world.chronicle(ChronicleKind::Tribe, 2, id, format!("{} led {n} of the {} over the sea, and they founded the {}", crate::world::person(leader), people(from), people(id)));
        }
    }
}

/// The fullest camp of tribe `i`, if it has outgrown a village; how many grown people it has; and the
/// best open coast that boats reach from the people's own coast over the water, if it is better than
/// any open ground they could walk to.
fn harbour(world: &World, i: usize) -> Option<(usize, usize, usize)> {
    let t = &world.tribes[i];
    let mut grown = std::collections::BTreeMap::<usize, usize>::new();
    for s in world.tribe_population(t).filter(|s| s.is_adult()) {
        if t.cells.contains(&s.camp) {
            *grown.entry(s.camp).or_default() += 1;
        }
    }
    let (camp, n) = grown.into_iter().filter(|&(_, n)| n as f32 > TOWN).max_by_key(|&(c, n)| (n, std::cmp::Reverse(c)))?;
    let outfit = crate::tech::outfit(world, t);
    let on_foot = crate::land::Outfit { boats: false, ..outfit };
    let land = &world.land;
    // What is still open to walk to, at its best.
    let walk = land.open_frontier(&t.cells, on_foot).first().map_or(0.0, |&c| land.appeal(c, outfit));
    let mut over: Vec<usize> = t.cells.iter().flat_map(|&c| land.sea_links[c].iter().map(|&(o, _)| o)).filter(|&c| land.is_free(c) && !land.neighbours(c).iter().any(|n| t.cells.contains(n))).collect();
    over.sort_unstable();
    over.dedup();
    let target = over.into_iter().max_by(|&a, &b| land.appeal(a, outfit).total_cmp(&land.appeal(b, outfit)).then(b.cmp(&a)))?;
    (land.appeal(target, outfit) > walk.max(0.0)).then_some((camp, n, target))
}

pub(crate) struct Party {
    leader: SimId,
    leaving: std::collections::HashSet<SimId>,
    divorces: Vec<(SimId, SimId)>,
}

pub(crate) fn party(world: &World, f: &crate::social::Factions, camp: usize, grown: usize) -> Option<Party> {
    if world.cfg.small_colonies {
        return few(world, f, camp, grown);
    }
    use crate::social;
    let ruling = world.tribe.chief.and_then(|c| f.pos_of(c)).map(|c| f.root[c] as usize);
    let mut heads: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i && Some(i) != ruling && !crate::living::is(world, f.adults[i]) && world.sim(f.adults[i]).camp == camp && !world.sim(f.adults[i]).is_bound(world.month)).collect();
    let &first = heads.iter().max_by(|&&a, &&b| world.sim(f.adults[a]).t(crate::genes::Trait::Ambition).total_cmp(&world.sim(f.adults[b]).t(crate::genes::Trait::Ambition)).then(f.adults[b].cmp(&f.adults[a])))?;
    let leader = f.adults[first];
    let kin = social::kin_of(world, leader);
    heads.retain(|&h| h != first);
    heads.sort_by_key(|&h| (!kin.contains(&f.adults[h]), f.adults[h]));
    let mut going = vec![first];
    for h in heads {
        if social::split_adult_counts(world, f, &going).0 * QUARTER >= grown {
            break;
        }
        going.push(h);
    }
    let (leave, stay) = social::split_adult_counts(world, f, &going);
    let adults: Vec<SimId> = going.iter().flat_map(|&l| f.following(l)).map(|i| f.adults[i]).collect();
    if leave < SETTLERS || stay < SETTLERS {
        return None;
    }
    let (leaving, divorces) = social::households(world, adults.into_iter());
    if world.tribe.chief.is_some_and(|c| leaving.contains(&c)) {
        return None;
    }
    Some(Party { leader, leaving, divorces })
}

/// The party of `--small-colonies`: people of the sailing camp alone, and no more grown people than a
/// quarter of it, though as many as a colony needs may always go. Spouses and others who come with a
/// household count, wherever they live.
fn few(world: &World, f: &crate::social::Factions, camp: usize, grown: usize) -> Option<Party> {
    use crate::social;
    let limit = (grown / QUARTER).max(SETTLERS);
    let ruling = world.tribe.chief.and_then(|c| f.pos_of(c)).map(|c| f.root[c] as usize);
    let free = |id: SimId| {
        let s = world.sim(id);
        s.camp == camp && !s.is_bound(world.month) && Some(id) != world.tribe.chief
    };
    let mut heads: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i && Some(i) != ruling && !crate::living::is(world, f.adults[i]) && free(f.adults[i])).collect();
    let ambition = |i: usize| world.sim(f.adults[i]).t(crate::genes::Trait::Ambition);
    heads.sort_by(|&a, &b| ambition(b).total_cmp(&ambition(a)).then(f.adults[a].cmp(&f.adults[b])));
    // The party with these asked as well, if their households do not make it too large.
    let fits = |going: &[SimId], asked: &[SimId]| {
        let all: Vec<SimId> = going.iter().chain(asked).copied().collect();
        let (leaving, _) = social::households(world, all.iter().copied());
        let count = world.tribe.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult() && leaving.contains(&m)).count();
        (count <= limit && !world.tribe.chief.is_some_and(|c| leaving.contains(&c))).then_some((all, count))
    };
    // The most ambitious head whose own household can go leads.
    let (first, (mut going, mut count)) = heads.iter().find_map(|&h| Some((h, fits(&[], &[f.adults[h]])?)))?;
    let leader = f.adults[first];
    let kin = social::kin_of(world, leader);
    // Slaves go where whoever holds them goes, and are not asked.
    let asked = |id: SimId| free(id) && world.sim(id).bond.is_none();
    let mut own: Vec<SimId> = f.following(first).into_iter().skip(1).map(|i| f.adults[i]).filter(|&id| asked(id)).collect();
    own.sort_by_key(|&id| (!kin.contains(&id), id));
    for id in own {
        if count >= limit {
            break;
        }
        if !going.contains(&id) && let Some(more) = fits(&going, &[id]) {
            (going, count) = more;
        }
    }
    heads.retain(|&h| h != first);
    heads.sort_by_key(|&h| (!kin.contains(&f.adults[h]), f.adults[h]));
    for h in heads {
        if count >= limit {
            break;
        }
        let theirs: Vec<SimId> = f.following(h).into_iter().map(|i| f.adults[i]).filter(|&id| asked(id) && !going.contains(&id)).collect();
        if let Some(more) = fits(&going, &theirs) {
            (going, count) = more;
        }
    }
    let (leaving, divorces) = social::households(world, going.into_iter());
    let stay = world.tribe.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult() && !leaving.contains(&m)).count();
    (count >= SETTLERS && stay >= SETTLERS).then_some(Party { leader, leaving, divorces })
}

/// Where a party has parted someone from the one they follow, they follow the next above them who is on
/// their side of the water, if there is one.
fn follow_on(world: &mut World, leaving: &std::collections::HashSet<SimId>) {
    let parted: Vec<(SimId, SimId)> = world
        .tribe
        .members
        .iter()
        .filter_map(|&m| {
            let side = leaving.contains(&m);
            world.sim(m).patron.filter(|p| leaving.contains(p) != side)?;
            let next = crate::social::patrons_of(world, m).find(|&p| p != m && leaving.contains(&p) == side)?;
            Some((m, next))
        })
        .collect();
    for (m, next) in parted {
        world.sim_mut(m).patron = Some(next);
        world.sim_mut(m).gratitude = 0.0;
    }
}

fn send_out(world: &mut World, camp: usize, grown: usize, target: usize) -> Option<(u32, SimId, usize)> {
    use crate::social;
    let f = social::Factions::build(world);
    let sailing = party(world, &f, camp, grown);
    f.release(world);
    let Party { leader, leaving, divorces } = sailing?;
    for (a, b) in divorces {
        crate::marriage::unpair(world, a, b);
    }
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let mut t = crate::world::Tribe::new(id, world.tribe.election);
    t.language = world.tribe.language.clone();
    t.name = world.name_tribe(&t.language);
    t.customs = world.tribe.customs;
    t.sharing = world.tribe.sharing;
    t.members = world.tribe.members.iter().copied().filter(|m| leaving.contains(m)).collect();
    t.cells = vec![target];
    t.founding = Some((world.tribe.id, 1));
    t.surplus = world.tribe.surplus;
    t.lessons = crate::lessons::taken_along(world);
    (t.era, t.reached, t.reached_at) = (world.tribe.era, world.tribe.reached, world.tribe.reached_at);
    (t.pantheon, t.calendar) = (world.tribe.pantheon.clone(), world.tribe.calendar.clone());
    world.land.owner[target] = id;
    for &m in &t.members {
        world.sim_mut(m).camp = target;
    }
    let n = t.members.len();
    if world.cfg.small_colonies {
        follow_on(world, &leaving);
    }
    social::part(world, t, &leaving);
    Some((id, leader, n))
}

/// Whether land at `there` lies over the water from `home`: on other land, or where the two touch only
/// across the sea.
fn over_sea(world: &World, there: &[usize], home: &[usize]) -> bool {
    let land = &world.land;
    if !land.joined(there, home) {
        return true;
    }
    let touch = there.iter().any(|&c| land.neighbours(c).iter().any(|n| home.contains(n)));
    !touch && there.iter().any(|&c| land.sea_links[c].iter().any(|&(o, _)| home.contains(&o)))
}

/// A year of one bond.
fn keep(world: &mut World, id: u32) {
    let Some(bond) = world.colonies.bonds.get(&id).copied() else { return };
    let (Some(a), Some(m)) = (world.tribe_index(id), world.tribe_index(bond.mother)) else {
        end(world, id);
        world.stats.colonies.gone += 1;
        return;
    };
    if world.relation(id, bond.mother) < ENEMIES {
        end(world, id);
        world.stats.colonies.war += 1;
        world.chronicle(ChronicleKind::Tribe, 1, id, format!("The {} and the {} had come to blows, and the colony owed its mother people nothing more", people(id), people(bond.mother)));
        return;
    }
    let (t, home) = (&world.tribes[a], &world.tribes[m]);
    let apart = match (t.cells.first(), home.cells.first()) {
        (Some(&x), Some(&y)) => world.land.distance_km(x, y) * 1000.0 / world.land.parcel_meters,
        _ => 0.0,
    };
    let kept = FAITH * (t.faith == home.faith && t.faith != crate::belief::NO_FAITH) as u32 as f32 + TONGUE * (t.language.family == home.language.family) as u32 as f32;
    let warmth = (bond.warmth - FADES - FAR * apart + kept).clamp(0.0, 1.0);
    // An ambitious ruler who owes little to anybody may break with the mother people. Nobody settles
    // that for a ruler someone is living as (see `living`).
    let ruler = t.chief.filter(|&c| world.sim(c).alive && !crate::living::is(world, c));
    let leaves = ruler.map_or(0.0, |c| {
        let s = world.sim(c);
        OWN_WAY * s.t(crate::genes::Trait::Ambition) / 100.0 * (1.0 - s.t(crate::genes::Trait::Loyalty) / 100.0) * (1.0 - warmth)
    });
    if leaves > 0.0 && world.colonies_rng.gen_bool(leaves.clamp(0.0, 1.0) as f64) {
        break_away(world, id, bond.mother, ruler.unwrap());
        return;
    }
    if warmth < COLD {
        end(world, id);
        world.stats.colonies.cooled += 1;
        world.chronicle(ChronicleKind::Tribe, 0, id, format!("The {} had long forgotten that they came over the sea from the {}", people(id), people(bond.mother)));
        return;
    }
    world.shift_relation(id, bond.mother, FRIENDS * warmth);
    if let Some(b) = world.colonies.bonds.get_mut(&id) {
        b.warmth = warmth;
    }
}

pub(crate) fn break_away(world: &mut World, id: u32, mother: u32, ruler: SimId) {
    end(world, id);
    world.stats.colonies.own_way += 1;
    let who = crate::world::person(ruler);
    world.chronicle(ChronicleKind::Tribe, 1, id, format!("{who} of the {} would no longer look to the {} as their mother people", people(id), people(mother)));
}

fn end(world: &mut World, id: u32) {
    world.colonies.bonds.remove(&id);
    world.colonies.over.insert(id);
}

/// The people bound to the one with this id, other than `foe`, and how warm the bond is.
fn kin_over_sea(world: &World, id: u32, foe: u32) -> Vec<(u32, f32)> {
    let mut out: Vec<(u32, f32)> = world.colonies.bonds.get(&id).filter(|b| b.mother != foe).map(|b| (b.mother, b.warmth)).into_iter().collect();
    out.extend(world.colonies.bonds.iter().filter(|&(&c, b)| b.mother == id && c != foe).map(|(&c, b)| (c, b.warmth)));
    out
}

/// Which bound peoples come to the defence of tribe `b` against `foe`: their indices in `world.tribes`.
pub(crate) fn coming(world: &mut World, b: usize, foe: u32) -> Vec<usize> {
    if !on(world) {
        return Vec::new();
    }
    let id = world.tribes[b].id;
    let mut come = Vec::new();
    for (other, warmth) in kin_over_sea(world, id, foe) {
        let Some(o) = world.tribe_index(other) else { continue };
        if world.tribes[o].outcast.is_none() && world.colonies_rng.gen_bool(warmth.clamp(0.0, 1.0) as f64) {
            come.push(o);
        }
    }
    come
}

/// Those that came.
pub(crate) fn came(world: &mut World, fighters: &[SimId]) {
    if !fighters.is_empty() {
        world.stats.colonies.defended += 1;
        world.stats.colonies.helpers += fighters.len() as u32;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub colonies: u32,
    pub founded: u32,
    pub defended: u32,
}

pub(crate) const CSV_HEAD: &str = ",colonies,colonies_founded,colonies_defended";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{}", self.colonies, self.founded, self.defended)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.colonies;
    Year { colonies: world.colonies.bonds.len() as u32, founded: t.founded, defended: t.defended }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.colonies;
    let warm = world.colonies.bonds.values().map(|b| b.warmth).sum::<f32>() / world.colonies.bonds.len().max(1) as f32 + 0.0;
    format!(
        "Colonies: {} peoples went over the sea from another and held to it as their mother people, {} of them sent out by a crowded camp with {} people in all; {} bonds cooled away, {} ended by a colony's ruler, {} in war and {} when one of the two was gone; one came to the other's defence {} times with {} people; {} colonies now, their bonds at {:.2} on average",
        t.founded, t.sailed, t.settlers, t.cooled, t.own_way, t.war, t.gone, t.defended, t.helpers, world.colonies.bonds.len(), warm
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&id, b) in &world.colonies.bonds {
        [id, b.mother, b.since, b.warmth.to_bits()].into_iter().for_each(&mut mix);
    }
    world.colonies.over.iter().for_each(|&id| mix(id));
    let draws = world.colonies_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn two(on: bool) -> World {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 10, colonies: on, ..Config::flat() };
        World::new(cfg, 42)
    }

    fn bind(w: &mut World, warmth: f32) -> (u32, u32) {
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        w.colonies.bonds.insert(b, Bond { mother: a, since: 0, warmth });
        (a, b)
    }

    #[test]
    fn a_warm_bond_makes_friends_and_cools_with_the_years() {
        let mut w = two(true);
        let (a, b) = bind(&mut w, 0.8);
        for t in 0..2 {
            w.tribes[t].chief = None;
        }
        new_year(&mut w);
        let after = w.colonies.bonds[&b].warmth;
        assert!(after < 0.8 + FAITH + TONGUE, "{after}");
        assert!(w.relation(a, b) > 0.0);
        for _ in 0..100 {
            new_year(&mut w);
        }
        assert!(!w.colonies.bonds.contains_key(&b), "a bond left alone cools away");
        assert_eq!(w.stats.colonies.cooled, 1);
    }

    #[test]
    fn war_ends_the_bond() {
        let mut w = two(true);
        let (a, b) = bind(&mut w, 0.9);
        w.shift_relation(a, b, -0.8);
        new_year(&mut w);
        assert!(!w.colonies.bonds.contains_key(&b));
        assert_eq!(w.stats.colonies.war, 1);
    }

    #[test]
    fn the_bound_come_to_each_others_defence_but_not_against_each_other() {
        let mut w = two(true);
        let (a, b) = bind(&mut w, 1.0);
        assert_eq!(kin_over_sea(&w, b, 99), vec![(a, 1.0)]);
        assert_eq!(kin_over_sea(&w, a, 99), vec![(b, 1.0)]);
        assert!(kin_over_sea(&w, b, a).is_empty());
        assert_eq!(coming(&mut w, 1, 99), vec![0]);
        let mut off = two(false);
        bind(&mut off, 1.0);
        assert!(coming(&mut off, 1, 99).is_empty());
        new_year(&mut off);
        assert_eq!(off.colonies_rng.get_word_pos(), 0);
    }

    fn live_as(w: &mut World, who: SimId) {
        w.sim_mut(who).age = w.sim(who).age.max(300);
        crate::living::act(w, crate::god::Act::Live(Some(who))).unwrap();
    }

    #[test]
    fn a_ruler_someone_lives_as_does_not_break_a_bond_unasked() {
        for lived in [false, true] {
            let mut w = two(true);
            let (_, b) = bind(&mut w, 0.4);
            let ruler = w.tribes[1].members[0];
            w.tribes[1].chief = Some(ruler);
            if lived {
                live_as(&mut w, ruler);
            }
            let genes = &mut w.sim_mut(ruler).traits;
            genes.set(crate::genes::Trait::Ambition, 100.0);
            genes.set(crate::genes::Trait::Loyalty, 0.0);
            for _ in 0..100 {
                if let Some(bond) = w.colonies.bonds.get_mut(&b) {
                    bond.warmth = 0.4;
                }
                keep(&mut w, b);
            }
            assert_eq!(w.stats.colonies.own_way, !lived as u32);
            assert_eq!(w.colonies.bonds.contains_key(&b), lived);
        }
    }

    #[test]
    fn someone_whose_life_is_played_does_not_lead_a_sailing() {
        for lived in [false, true] {
            let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 120, ..Config::flat() };
            let mut w = World::new(cfg, 42);
            w.activate(0);
            let camp = w.tribe.cells[0];
            for m in w.tribe.members.clone() {
                w.sim_mut(m).camp = camp;
            }
            let f = crate::social::Factions::build(&mut w);
            let ruling = w.tribe.chief.and_then(|c| f.pos_of(c)).map(|c| f.root[c] as usize);
            let who = (0..f.len()).find(|&i| f.root[i] as usize == i && Some(i) != ruling).map(|i| f.adults[i]).unwrap();
            f.release(&mut w);
            for m in w.tribe.members.clone() {
                w.sim_mut(m).traits.set(crate::genes::Trait::Ambition, if m == who { 100.0 } else { 10.0 });
            }
            if lived {
                w.activate(0);
                live_as(&mut w, who);
                w.activate(0);
            }
            let grown = w.tribe.members.iter().filter(|&&m| w.sim(m).is_adult()).count();
            let target = (0..w.land.owner.len()).find(|&c| w.land.is_free(c)).unwrap();
            let (_, leader, _) = send_out(&mut w, camp, grown, target).expect("some sail");
            assert_eq!(leader == who, !lived);
            assert_eq!(w.tribe.members.contains(&who), lived);
        }
    }

    /// A people whose camp of `here` grown people and others elsewhere all follow one ambitious head,
    /// but for the ruler. The head and everyone's households are sorted out: nobody is married.
    fn one_great_following(on: bool, here: usize) -> (World, SimId, usize) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: 200, small_colonies: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.activate(0);
        let camp = w.tribe.cells[0];
        let adults: Vec<SimId> = w.tribe.members.iter().copied().filter(|&m| w.sim(m).is_adult()).collect();
        assert!(adults.len() > here + 20, "{}", adults.len());
        let (ruler, head) = (adults[0], adults[1]);
        w.tribe.chief = Some(ruler);
        for m in w.tribe.members.clone() {
            let s = w.sim_mut(m);
            (s.partner, s.patron, s.camp) = (None, None, camp + 1);
            s.wives.clear();
        }
        for (i, &a) in adults.iter().enumerate() {
            let s = w.sim_mut(a);
            // A dozen follow nobody, so that enough stay.
            s.patron = (i > 1 && i + 12 < adults.len()).then_some(head);
            s.camp = if i <= here { camp } else { camp + 1 };
            s.traits.set(crate::genes::Trait::Ambition, if a == head { 100.0 } else { 10.0 });
        }
        (w, head, camp)
    }

    fn sailing(w: &mut World, camp: usize, grown: usize) -> (SimId, Vec<SimId>) {
        let f = crate::social::Factions::build(w);
        let party = party(w, &f, camp, grown).expect("some sail");
        f.release(w);
        let mut grown: Vec<SimId> = party.leaving.iter().copied().filter(|&m| w.sim(m).is_adult()).collect();
        grown.sort_unstable();
        (party.leader, grown)
    }

    #[test]
    fn a_great_following_sends_no_more_than_a_quarter_of_the_camp() {
        let (mut w, head, camp) = one_great_following(true, 80);
        let (leader, gone) = sailing(&mut w, camp, 80);
        assert_eq!((leader, gone.len()), (head, 20));
        assert!(gone.iter().all(|&m| w.sim(m).camp == camp));
        let (mut off, head, camp) = one_great_following(false, 80);
        let all = off.tribe.members.iter().filter(|&&m| off.sim(m).is_adult()).count() - 13;
        let (leader, gone) = sailing(&mut off, camp, 80);
        assert_eq!((leader, gone.len()), (head, all), "the whole following, wherever it lives");
    }

    #[test]
    fn a_small_camp_can_still_send_enough_for_a_colony() {
        let (mut w, _, camp) = one_great_following(true, 41);
        assert_eq!(sailing(&mut w, camp, 41).1.len(), SETTLERS);
    }

    #[test]
    fn those_parted_from_a_patron_follow_the_next_above_on_their_side() {
        let mut w = two(true);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[2]);
        follow_on(&mut w, &[m[0], m[2]].into_iter().collect());
        assert_eq!(w.sim(m[2]).patron, Some(m[0]));
        assert_eq!(w.sim(m[3]).patron, Some(m[1]));
    }

    #[test]
    fn a_colony_can_go_its_own_way_once() {
        use crate::{god::Act::Do, living::{self, Deed::BreakAway}};
        let mut w = two(true);
        let (_, b) = bind(&mut w, 0.8);
        let ruler = w.tribes[1].members[0];
        w.tribes[1].chief = Some(ruler);
        live_as(&mut w, ruler);
        assert_eq!(living::offered(&w, BreakAway), None);
        living::act(&mut w, Do(BreakAway)).unwrap();
        assert!(w.colonies.over.contains(&b) && !w.colonies.bonds.contains_key(&b));
        assert_eq!(w.stats.colonies.own_way, 1);
        assert_eq!(living::act(&mut w, Do(BreakAway)).unwrap_err(), "you owe no mother people a bond");
        w.cfg.colonies = false;
        let page = living::shown(&w);
        assert!(!page.contains("do sail") && !page.contains("do break away"));
    }

    fn harbour_town() -> (World, SimId, usize) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: 120, colonies: true, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.cfg.terrain = true;
        let camp = w.tribes[0].cells[0];
        let ruler = w.tribes[0].members[0];
        w.tribes[0].chief = Some(ruler);
        for m in w.tribes[0].members.clone() {
            let s = w.sim_mut(m);
            s.camp = camp;
            s.age = 300;
            s.knows = crate::tech::with(&[crate::tech::Tech::Boats]);
        }
        let target = (0..w.land.owner.len()).find(|&c| w.land.is_free(c) && !w.land.neighbours(c).iter().any(|n| w.tribes[0].cells.contains(n))).unwrap();
        for c in 0..w.land.owner.len() {
            if c != target && w.land.is_free(c) { w.land.owner[c] = w.tribes[0].id; }
        }
        w.land.sea_links[camp] = vec![(target, 1)];
        (w, ruler, target)
    }

    #[test]
    fn the_ruler_sends_households_at_years_end() {
        use crate::{god::Act::Do, living::{self, Deed::Sail}};
        use rand::SeedableRng;
        let (mut w, ruler, target) = harbour_town();
        live_as(&mut w, ruler);
        assert_eq!(living::act(&mut w, Do(Sail)).unwrap_err(), "households sail at year's end");
        w.month = 11;
        living::month(&mut w);
        let odds = living::offered(&w, Sail).unwrap();
        sail(&mut w);
        assert_eq!(w.stats.colonies.sailed, 0);
        let mut sailed = 0;
        for seed in 0..200 {
            let (mut trial, _, _) = harbour_town();
            trial.month = 11;
            trial.living_rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            order(&mut trial, 0).unwrap();
            sailed += trial.stats.colonies.sailed;
            if trial.stats.colonies.sailed > 0 { w.living_rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed); }
        }
        assert!((sailed as f64 / 200.0 - odds).abs() < 0.08);
        living::act(&mut w, Do(Sail)).unwrap();
        assert_eq!(w.stats.colonies.sailed, 1);
        assert_eq!(w.colonies.bonds[&w.land.owner[target]].mother, w.tribes[0].id);
        assert!(w.tribes[0].members.contains(&ruler));
        assert_eq!(living::act(&mut w, Do(Sail)).unwrap_err(), "you have already asked this year");
    }

    #[test]
    fn only_a_people_that_went_over_the_sea_is_a_colony() {
        let mut w = two(true);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        let i = w.lineage.iter().position(|x| x.id == b).unwrap();
        w.lineage[i].parent = Some(a);
        w.lineage[i].founded = w.month;
        let over = over_sea(&w, &w.tribes[1].cells, &w.tribes[0].cells);
        new_year(&mut w);
        assert_eq!(w.colonies.bonds.contains_key(&b), over);
    }
}
