//! Outcasts: people driven out by their chief whom no other tribe would take.
//!
//! They live in the wild between the tribes, on ground others hold. A band of
//! outcasts is a tribe like any other in how it eats, ages, quarrels and
//! raids, but it owns no land: its `cells` are only the parcels it dares to
//! use, out of the way of everyone's camps. Whoever holds that ground may
//! catch them on it. They ask to be let in somewhere, meet others like them,
//! and once there are enough of them, take land and become a people.

use crate::ancestors;
use crate::bandits;
use crate::belief;
use crate::camp;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::granary;
use crate::intertribal::{self, WHOLE_BAND};
use crate::land::NO_OWNER;
use crate::marriage;
use crate::pantheon;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::tongue;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

/// Where a band of outcasts comes from.
#[derive(Clone, Copy, Debug)]
pub struct Outcast {
    /// The people who drove them out.
    pub from: u32,
    /// The chief who did, until someone else leads there.
    pub judge: Option<SimId>,
}

/// How far, in steps, a band ranges from its camp.
const RANGE: usize = 2;
/// Steps within which bands find each other.
const MEET: usize = 3;
/// Monthly chance that two bands that could meet join up, and that someone
/// newly cast out falls in with a band nearby.
const MEET_RATE: f64 = 0.3;
const FALL_IN: f64 = 0.7;
/// Monthly chance someone alone in the wild comes to grief, shared among
/// however many look out for each other.
const PERIL: f32 = 0.015;
/// How bitter an exile is towards the chief who cast them out.
const BITTER: f32 = 0.6;
/// How far exile sours a band on those who drove it out.
const DRIVEN_OUT: f32 = 0.5;
/// Chance those who catch outcasts on their land kill one, at full ferocity.
const DEADLY: f64 = 0.3;
const SOURED: f32 = 0.02;

pub(crate) fn grown(world: &World, t: usize) -> Vec<SimId> {
    world.tribe_population(&world.tribes[t]).filter(|s| s.is_adult()).map(|s| s.id).collect()
}

/// Who the others follow: the chief if there is one, or the most renowned of
/// those who answer to nobody.
pub(crate) fn head(world: &World, t: usize) -> Option<SimId> {
    let adults = grown(world, t);
    world.tribes[t].chief.filter(|c| adults.contains(c)).or_else(|| {
        let free = adults.iter().copied().filter(|&id| world.sim(id).patron.is_none());
        free.max_by(|&a, &b| world.sim(a).prestige.total_cmp(&world.sim(b).prestige).then(b.cmp(&a)))
    })
}

/// Where a band camps.
pub(crate) fn camp_of(world: &World, t: usize) -> Option<usize> {
    let id = head(world, t).or_else(|| world.tribe_population(&world.tribes[t]).map(|s| s.id).next())?;
    Some(world.sim(id).camp).filter(|&c| c != camp::NO_CAMP)
}

/// Who chooses to share someone's exile: loyal spouses, close kin who care for
/// kin, mates from their crew, and the most loyal of their followers.
fn companions(world: &mut World, t: usize, exile: SimId) -> Vec<SimId> {
    let mut group = vec![exile];
    let month = world.month;
    for id in world.tribes[t].members.clone() {
        let s = world.sim(id);
        if id == exile || !s.alive || !s.is_adult() || s.is_bound(month) || world.tribes[t].chief == Some(id) {
            continue;
        }
        let loyal = s.t(Trait::Loyalty) / 100.0;
        let chance = if marriage::married(s, exile) {
            0.2 + 0.6 * loyal
        } else if social::close_kin(s, world.sim(exile)) {
            0.2 * social::kin_bias(s)
        } else if crate::crews::mates(world, id, exile) {
            0.3 + 0.5 * loyal
        } else if s.patron == Some(exile) {
            0.3 * loyal * loyal
        } else {
            continue;
        };
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            group.push(id);
        }
    }
    // Children go with their mother, or with their father if she is gone.
    for &id in &world.tribes[t].members {
        let s = world.sim(id);
        // One who is owned stays with their holder.
        if !s.alive || !s.is_born() || s.is_adult() || s.bond.is_some() || group.contains(&id) {
            continue;
        }
        let here = |p: SimId| world.sim(p).alive && world.tribes[t].members.contains(&p);
        let carer = s.mother.filter(|&m| here(m)).or(s.father.filter(|&f| here(f)));
        if carer.is_some_and(|c| group.contains(&c)) {
            group.push(id);
        }
    }
    group
}

/// A band of outcasts, other than `t`, that someone who leaves camp `at` would meet.
fn band_near(world: &World, t: usize, at: usize) -> Option<usize> {
    (0..world.tribes.len()).find(|&b| {
        b != t
            && world.tribes[b].outcast.is_some()
            && camp_of(world, b).is_some_and(|c| at != camp::NO_CAMP && camp::distance(world, at, c) <= MEET)
    })
}

/// Start a band for people who leave tribe `t` for the wild. It has nobody in it yet.
pub(crate) fn new_band(world: &mut World, t: usize) -> usize {
    let (home, chief, past) = (world.tribes[t].id, world.tribes[t].chief, world.tribes[t].outcast);
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let mut tribe = Tribe::new(id, world.tribes[t].election);
    tribe.language = world.tribes[t].language.clone();
    tribe.customs = world.tribes[t].customs;
    tribe.sharing = world.tribes[t].sharing;
    (tribe.pantheon, tribe.calendar) = (world.tribes[t].pantheon.clone(), world.tribes[t].calendar.clone());
    tribe.mean_ancestry = world.tribes[t].mean_ancestry;
    tribe.mean_kin_preference = world.tribes[t].mean_kin_preference;
    let from = past.map_or(home, |o| o.from);
    tribe.outcast = Some(Outcast { from, judge: chief });
    world.strays.insert(id, from);
    world.tribes.push(tribe);
    world.tribes.len() - 1
}

/// People who were held in tribe `t` and got away live as outcasts from here on,
/// the first of them leading: with a band nearby, or as one of their own.
pub(crate) fn take_to_the_wild(world: &mut World, t: usize, group: &[SimId]) {
    let (home, first) = (world.tribes[t].id, group[0]);
    let near = band_near(world, t, world.sim(first).camp);
    let band = near.filter(|_| world.bondage_rng.gen_bool(FALL_IN)).and_then(|b| head(world, b).map(|h| (b, h)));
    let (b, leader) = band.unwrap_or_else(|| (new_band(world, t), first));
    intertribal::move_household(world, t, b, group, leader);
    world.shift_relation(home, world.tribes[b].id, -DRIVEN_OUT);
}

/// People who were held in tribe `t` and rose against it take a parcel, of its land
/// or beside it, and are a tribe from here on, the first of them leading. They live
/// by the customs they want themselves. Returns the new tribe's id.
pub(crate) fn found_free(world: &mut World, t: usize, group: &[SimId], cells: &[usize]) -> u32 {
    let home = world.tribes[t].id;
    let wants: Vec<culture::Customs> = group
        .iter()
        .map(|&id| world.sim(id))
        .filter(|s| s.is_adult())
        .map(|s| {
            let mut pref = culture::preference(s, None);
            crate::unfree::hereditary(world, s, &mut pref);
            pref
        })
        .collect();
    // Where they rose from, to tell whether they came over the sea.
    let from = group.first().map(|&id| world.sim(id).camp).filter(|&c| c != camp::NO_CAMP);
    let from = from.map_or_else(|| world.tribes[t].cells.clone(), |c| vec![c]);
    let camp_cell = cells.iter().copied().max_by(|&a, &b| world.land.fertility.arable(a).total_cmp(&world.land.fertility.arable(b)).then(b.cmp(&a))).unwrap_or(cells[0]);
    world.stats.terrain.sea_crossings += !world.land.joined(&from, &[camp_cell]) as u32;
    let b = new_band(world, t);
    world.tribes[b].outcast = None;
    let id = world.tribes[b].id;
    if !wants.is_empty() {
        let mean = std::array::from_fn(|k| wants.iter().map(|w| w[k]).sum::<f32>() / wants.len() as f32);
        culture::set(&mut world.tribes[b], mean);
    }
    intertribal::move_household(world, t, b, group, group[0]);
    if world.cfg.belief {
        world.tribes[b].faith = belief::tribe_faith(world, &world.tribes[b]);
        world.tribes[b].gods = pantheon::gods_among(world, &world.tribes[b].members);
    }
    for &cell in cells {
        let seized = world.land.owner[cell] == home;
        world.tribes[t].cells.retain(|&c| c != cell);
        world.land.owner[cell] = id;
        if seized {
            ancestors::taken(world, b, t, cell);
            belief::taken(world, b, t, cell);
        }
    }
    if world.cfg.camps {
        granary::follow(world, b, group, camp_cell);
        for &m in group {
            world.sim_mut(m).camp = camp_cell;
        }
    }
    become_people(world, b, home);
    world.shift_relation(home, id, -DRIVEN_OUT);
    id
}

/// Nobody would take them in: `exile` leaves tribe `t` for the wild, with
/// whoever goes along, and joins a band nearby or starts one.
pub fn cast_out(world: &mut World, t: usize, exile: SimId) {
    let (home, chief) = (world.tribes[t].id, world.tribes[t].chief);
    let at = world.sim(exile).camp;
    let group = companions(world, t, exile);
    farm::leave_behind(world, t, &group);
    let near = band_near(world, t, at);
    let band = near.filter(|_| world.rng.gen_bool(FALL_IN)).and_then(|b| head(world, b).map(|h| (b, h)));
    let (b, leader) = band.unwrap_or_else(|| (new_band(world, t), exile));
    // Those who followed the exile still do.
    let followed: Vec<SimId> = group.iter().copied().filter(|&id| world.sim(id).patron == Some(exile)).collect();
    intertribal::move_household(world, t, b, &group, leader);
    if leader != exile {
        for id in followed {
            world.sim_mut(id).patron = Some(exile);
        }
    }
    world.shift_relation(home, world.tribes[b].id, -DRIVEN_OUT);
    if let Some(chief) = chief {
        violence::resent(world, exile, chief, BITTER, Cause::Judged);
    }
    world.stats.cast_out_alone += 1;
    world.stats.shared_exile += group.len() as u32 - 1;
    let n = group.len() - 1;
    let with = match n {
        0 => " alone".to_string(),
        1 => " with one other".to_string(),
        n => format!(" with {n} others"),
    };
    let text = format!("Nobody would take in {}, driven out by the {}, who went into the wild{with}", person(exile), people(home));
    world.chronicle(ChronicleKind::Blood, 1, home, text);
}

/// A month in the wild for every band of outcasts.
pub fn month(world: &mut World) {
    if !world.cfg.outcasts {
        return;
    }
    for t in 0..world.tribes.len() {
        let Some(outcast) = world.tribes[t].outcast else { continue };
        let adults = grown(world, t);
        world.stats.outcast_months += world.tribe_population(&world.tribes[t]).count() as u32;
        forgive(world, t, outcast);
        // The wild, and whoever holds the ground they are on.
        let peril = PERIL / adults.len().max(1) as f32;
        for &id in &adults {
            if world.rng.gen_bool(peril as f64 * crate::lifetimes::mortal(world)) {
                world.stats.lost_in_the_wild += 1;
                world.kill_by(id, DeathCause::Punishment, None, Some("alone in the wild, an outcast".into()));
            }
        }
        caught(world, t);
    }
    meet(world);
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() && grown(world, t).len() >= WHOLE_BAND && bandits::would_settle(world, t) {
            find_open_land(world, t);
        }
    }
    range(world);
}

/// Once someone else leads those who drove them out, they may ask to come home.
fn forgive(world: &mut World, t: usize, outcast: Outcast) {
    let Some(judge) = outcast.judge else { return };
    let home = world.tribe_index(outcast.from);
    if home.is_none_or(|h| world.tribes[h].chief == Some(judge)) {
        return;
    }
    world.tribes[t].outcast = Some(Outcast { judge: None, ..outcast });
    let id = world.tribes[t].id;
    let relation = world.relation(id, outcast.from);
    world.shift_relation(id, outcast.from, (-relation).max(0.0));
}

/// Those who watch the ground a band camps on may catch it there.
fn caught(world: &mut World, t: usize) {
    let Some(at) = camp_of(world, t) else { return };
    let owner = world.land.owner[at];
    let Some(o) = world.tribe_index(owner).filter(|&o| o != t && !bandits::shielded(world, t, owner)) else { return };
    if !world.rng.gen_bool(world.land.watch[at].clamp(0.0, 1.0) as f64) {
        return;
    }
    world.stats.outcasts_caught += 1;
    let id = world.tribes[t].id;
    world.shift_relation(id, owner, -SOURED);
    let fierce = world.tribes[o].customs[culture::FEROCITY] as f64;
    let adults = grown(world, t);
    if let Some(&victim) = adults.choose(&mut world.rng)
        && world.rng.gen_bool((DEADLY * fierce).clamp(0.0, 1.0))
    {
        let watch = grown(world, o).into_iter().filter(|&m| !world.sim(m).sits_out).min_by_key(|&m| (camp::steps_to(world, m, at), m));
        world.kill_by(victim, DeathCause::Raid, watch, Some(format!("as an outcast on the land of the {}", people(owner))));
    }
}

/// Bands that camp near each other join up, the smaller going to the larger.
fn meet(world: &mut World) {
    let bands: Vec<usize> = (0..world.tribes.len()).filter(|&t| world.tribes[t].outcast.is_some()).collect();
    for (i, &x) in bands.iter().enumerate() {
        for &y in &bands[i + 1..] {
            let near = camp_of(world, x).zip(camp_of(world, y)).is_some_and(|(p, q)| camp::distance(world, p, q) <= MEET);
            if !near || violence::at_feud(world, &world.tribes[x].members, &world.tribes[y].members) || !world.rng.gen_bool(MEET_RATE) {
                continue;
            }
            let (a, b) = if grown(world, x).len() < grown(world, y).len() { (x, y) } else { (y, x) };
            let Some(leader) = head(world, b) else { continue };
            intertribal::move_in(world, a, b, leader);
            bandits::merged(world, a, b);
            world.stats.bands_met += 1;
        }
    }
}

/// Enough of them to hold land: they settle any open ground they are on.
/// Without any, they have to fight for it (see `intertribal`).
pub(crate) fn find_open_land(world: &mut World, t: usize) {
    let open = world.tribes[t].cells.iter().copied().filter(|&c| world.land.owner[c] == NO_OWNER);
    if let Some(c) = open.max_by(|&a, &b| world.land.worth(a).total_cmp(&world.land.worth(b))) {
        world.land.owner[c] = world.tribes[t].id;
        settle(world, t);
    }
}

/// A band has won land: from here on they are a people of their own, and no
/// longer count on anyone else's ground.
pub fn settle(world: &mut World, t: usize) {
    let Some(outcast) = world.tribes[t].outcast.take() else { return };
    if world.tribes[t].hideout.take().is_some() {
        world.stats.bandits.settled += 1;
    }
    let spoken = world.tribes[t].language.family;
    become_people(world, t, outcast.from);
    let (id, speaks) = (world.tribes[t].id, world.tribes[t].language.family);
    tongue::tell_revival(world, id, speaks, outcast.from, spoken);
    world.stats.outcasts_settled += 1;
    if let Some(founder) = head(world, t) {
        belief::liberation_faith(world, t, founder, false);
    }
}

/// People who hold land for the first time take a name, and what they own is theirs.
fn become_people(world: &mut World, t: usize, from: u32) {
    let id = world.tribes[t].id;
    let own: Vec<usize> = (0..world.land.len()).filter(|&c| world.land.owner[c] == id).collect();
    world.tribes[t].cells = own;
    let (spoken, members) = (world.tribes[t].language.clone(), world.tribes[t].members.clone());
    let language = tongue::daughter(world, &spoken, &members);
    world.tribes[t].name = world.name_tribe(&language);
    world.tribes[t].language = language;
    world.found_people(t, from);
}

/// Each band uses the ground around its camp, out of the way of the tribes'
/// own camps as far as it can.
fn range(world: &mut World) {
    let mut pitched: Vec<usize> = world
        .tribes
        .iter()
        .filter(|t| t.outcast.is_none())
        .flat_map(|t| world.tribe_population(t).map(|s| s.camp))
        .filter(|&c| c != camp::NO_CAMP)
        .collect();
    pitched.sort_unstable();
    pitched.dedup();
    let clear = |world: &World, c: usize| pitched.iter().map(|&p| camp::distance(world, p, c)).min().unwrap_or(usize::MAX);
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_none() {
            continue;
        }
        let Some(at) = camp_of(world, t) else { continue };
        // Bandits stay where the road is.
        if let Some(lair) = world.tribes[t].hideout.as_ref().map(|h| h.cell) {
            let near = |c: usize| c == lair || camp::distance(world, lair, c) <= bandits::RANGE && clear(world, c) > 0;
            world.tribes[t].cells = (0..world.land.len()).filter(|&c| near(c)).collect();
            continue;
        }
        let around: Vec<usize> = (0..world.land.len()).filter(|&c| camp::distance(world, at, c) <= RANGE).collect();
        let away = around.iter().map(|&c| clear(world, c)).max().unwrap_or(0).min(2);
        world.tribes[t].cells = around.into_iter().filter(|&c| clear(world, c) >= away).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    /// One tribe of `n` single, unrelated adults who hold the western half of
    /// a small map and all camp in one corner.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        let m = w.tribes[0].members.clone();
        let id = w.tribes[0].id;
        w.land.owner.fill(NO_OWNER);
        w.tribes[0].cells = (0..64).filter(|c| c % 8 < 4).collect();
        for c in w.tribes[0].cells.clone() {
            w.land.owner[c] = id;
        }
        for &p in &m {
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp) = (ages::ADULT + 100, None, 0);
        }
        w.tribes[0].chief = Some(m[0]);
        (w, m)
    }

    #[test]
    fn exiles_nobody_takes_in_live_on_with_their_loyal_people() {
        let mut followed = 0;
        for seed in 0..40 {
            let (mut w, m) = world(12);
            w.sim_mut(m[2]).patron = Some(m[1]);
            w.sim_mut(m[2]).traits.set(Trait::Loyalty, 100.0);
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            cast_out(&mut w, 0, m[1]);
            assert!(w.sim(m[1]).alive);
            assert_eq!(w.tribes.len(), 2);
            let band = &w.tribes[1];
            assert_eq!(band.outcast.map(|o| (o.from, o.judge)), Some((w.tribes[0].id, Some(m[0]))));
            assert!(band.members.contains(&m[1]) && !w.tribes[0].members.contains(&m[1]));
            assert!(w.relation(band.id, w.tribes[0].id) < -0.4);
            assert!(w.sim(m[1]).grudges.iter().any(|g| g.against == m[0]), "they hold it against the chief");
            if band.members.contains(&m[2]) {
                followed += 1;
                assert_eq!(w.sim(m[2]).patron, Some(m[1]));
            }
            assert_eq!(w.landed().count(), 1, "outcasts are not counted as a tribe");
        }
        assert!((4..25).contains(&followed), "{followed} of 40");
    }

    #[test]
    fn bands_keep_away_from_camps_and_own_nothing() {
        let (mut w, m) = world(12);
        w.sim_mut(m[1]).camp = 2;
        cast_out(&mut w, 0, m[1]);
        range(&mut w);
        let owned = w.land.owner.clone();
        let cells = w.tribes[1].cells.clone();
        assert!(!cells.is_empty() && cells.iter().all(|&c| camp::distance(&w, 0, c) >= 2), "{cells:?}");
        for _ in 0..12 {
            w.step_month();
        }
        let band = w.tribes.iter().find(|t| t.outcast.is_some());
        assert!(band.is_none_or(|b| w.land.owner.iter().all(|&o| o != b.id)));
        assert_eq!(owned.iter().filter(|&&o| o != NO_OWNER).count(), 32);
    }

    #[test]
    fn a_new_chief_at_home_lets_them_ask_to_come_back() {
        let (mut w, m) = world(12);
        cast_out(&mut w, 0, m[1]);
        let (home, band) = (w.tribes[0].id, w.tribes[1].id);
        month(&mut w);
        assert!(w.relation(home, band) < 0.0);
        w.tribes[0].chief = Some(m[3]);
        month(&mut w);
        assert_eq!(w.relation(home, band), 0.0);
    }

    #[test]
    fn enough_outcasts_on_open_land_become_a_people() {
        let (mut w, m) = world(30);
        let home = w.tribes[0].id;
        for &id in &m[1..14] {
            w.sim_mut(id).camp = 7;
            cast_out(&mut w, 0, id);
        }
        // Bring every band together.
        while let Some(t) = (2..w.tribes.len()).find(|&t| !w.tribes[t].members.is_empty()) {
            let leader = head(&w, 1).unwrap();
            intertribal::move_in(&mut w, t, 1, leader);
        }
        assert_eq!(grown(&w, 1).len(), 13);
        range(&mut w);
        find_open_land(&mut w, 1);
        let t = &w.tribes[1];
        assert!(t.outcast.is_none());
        assert_eq!(t.cells.len(), 1);
        assert_eq!(w.land.owner[t.cells[0]], t.id);
        let branch = w.lineage.iter().find(|b| b.id == t.id).expect("a people of their own");
        assert_eq!(branch.parent, Some(home));
        assert!(w.lineage.windows(2).all(|x| x[0].id < x[1].id));
        assert_eq!(w.stats.outcasts_settled, 1);
    }
}
