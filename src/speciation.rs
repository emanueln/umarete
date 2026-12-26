//! Speciation: how peoples who share a tongue or a church grow apart once they
//! stop talking to one another.
//!
//! People who speak the same tongue and live within reach of one another keep
//! each other's speech from wandering far: they marry, trade and quarrel in it.
//! A people cut off from all others of its tongue, by distance, by the sea or by
//! long enmity, drifts a little every year, and after some centuries of it the
//! others would no longer understand them. Its speech is then a tongue of its
//! own, a daughter of the old one, as the Romance tongues are of Latin. All that
//! `tongue` does between peoples of different speech follows from that.
//!
//! The same goes for a faith. A people that keeps the faith of others it no
//! longer meets comes to keep it its own way. Where that way has come to differ
//! from what the faith teaches, the people's own priests in time hold to it as
//! the true teaching, and they and their holy places go over as one: a regional
//! church beside the parent faith, a rival to it wherever the two meet (see
//! `heresies`).

use crate::belief::{self, NO_FAITH};
use crate::names::{self, FAMILY_COUNT};
use crate::pantheon;
use crate::publicworks;
use crate::sim::SimId;
use crate::world::{ChronicleKind, World, people};
use rand::Rng;
use std::collections::BTreeMap;

/// Distance between two peoples' lands, centre to centre in parcels, within
/// which they are in full touch, and beyond which they are out of it.
const NEAR: f32 = 2.5;
const FAR: f32 = 6.0;
/// How many years of drift a year in full touch takes back.
const LEVELLING: f32 = 2.0;
/// Years apart after which a people's speech may become a tongue of its own,
/// and its faith a church of its own; and the yearly chance then.
const TONGUE_APART: f32 = 300.0;
const FAITH_APART: f32 = 180.0;
const BECOMES: f64 = 0.06;
/// How far a people's custom must have come from a tenet of its faith for its
/// own way to count as another teaching.
const DRIFTED: f32 = 0.2;
/// The most tongues there can be: everyone's mother tongue is a byte.
const MOST_TONGUES: usize = 256;

#[derive(Clone, Debug, Default)]
pub struct State {
    /// For each people by id: the tongue it speaks and the years its speech
    /// has gone its own way from others of it; and the same for its faith.
    tongue: BTreeMap<u32, (usize, f32)>,
    faith: BTreeMap<u32, (u32, f32)>,
}

/// Counts over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub tongues_born: u32,
    pub churches_born: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.speciation
}

/// How much two peoples, by their places in `tribes`, have to do with each
/// other: nothing if neither can get to the other, less the farther apart they
/// live, and nothing between peoples who are bitter enemies.
fn touch(world: &World, a: usize, b: usize) -> f32 {
    if !world.in_touch(a, b) {
        return 0.0;
    }
    let (x, y) = (&world.tribes[a], &world.tribes[b]);
    let near = ((FAR - world.land.gap(&x.cells, &y.cells)) / (FAR - NEAR)).clamp(0.0, 1.0);
    near * (1.0 + world.relation(x.id, y.id)).clamp(0.0, 1.0)
}

/// A year's drift for a people with others who share its tongue or faith (`kin`,
/// by their places in `tribes`), from `years` so far. A people with none of its
/// own anywhere is the whole of it, and there is nothing to drift from.
fn drift(world: &World, t: usize, kin: &[usize], years: f32) -> f32 {
    if kin.is_empty() {
        return 0.0;
    }
    let most = kin.iter().map(|&o| touch(world, t, o)).fold(0.0, f32::max);
    (years + (1.0 - most) - LEVELLING * most).max(0.0)
}

/// Once a year, between the peoples' months: who has drifted how far, and who
/// has drifted far enough.
pub fn year(world: &mut World) {
    if !on(world) || !world.month.is_multiple_of(12) || !world.between_months() {
        return;
    }
    let ids: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
    world.speciation.tongue.retain(|id, _| ids.contains(id));
    world.speciation.faith.retain(|id, _| ids.contains(id));
    let landed: Vec<usize> = (0..world.tribes.len()).filter(|&t| world.tribes[t].outcast.is_none() && !world.tribes[t].cells.is_empty()).collect();
    let mut tongues = Vec::new();
    let mut faiths = Vec::new();
    for &t in &landed {
        let (id, speaks, holds) = (world.tribes[t].id, world.tribes[t].language.family, world.tribes[t].faith);
        if world.cfg.tongues {
            let kin: Vec<usize> = landed.iter().copied().filter(|&o| o != t && world.tribes[o].language.family == speaks).collect();
            let was = world.speciation.tongue.get(&id).filter(|x| x.0 == speaks).map_or(0.0, |x| x.1);
            tongues.push((t, id, drift(world, t, &kin, was)));
        }
        if world.cfg.belief && holds != NO_FAITH {
            let kin: Vec<usize> = landed.iter().copied().filter(|&o| o != t && world.tribes[o].faith == holds).collect();
            let was = world.speciation.faith.get(&id).filter(|x| x.0 == holds).map_or(0.0, |x| x.1);
            faiths.push((t, id, drift(world, t, &kin, was)));
        }
    }
    // Another people may already have left this tongue or faith this year.
    for (t, id, years) in tongues {
        let years = if years >= TONGUE_APART && !landed.iter().any(|&o| o != t && world.tribes[o].language.family == world.tribes[t].language.family) { 0.0 } else { years };
        let years = if years >= TONGUE_APART && world.speciation_rng.gen_bool(BECOMES) && new_tongue(world, t) { 0.0 } else { years };
        world.speciation.tongue.insert(id, (world.tribes[t].language.family, years));
    }
    for (t, id, years) in faiths {
        let years = if years >= FAITH_APART && !landed.iter().any(|&o| o != t && world.tribes[o].faith == world.tribes[t].faith) { 0.0 } else { years };
        let years = if years >= FAITH_APART && world.speciation_rng.gen_bool(BECOMES) && new_church(world, t) { 0.0 } else { years };
        world.speciation.faith.insert(id, (world.tribes[t].faith, years));
    }
}

/// The number a tongue born of `tongue` takes: the first free one of the same
/// family, if any is left.
fn free_number(world: &World, tongue: usize) -> Option<usize> {
    (names::root(tongue)..MOST_TONGUES).step_by(FAMILY_COUNT).skip(1).find(|&n| world.dialects.get(n).is_none_or(Option::is_none))
}

/// The speech of the people at place `t` in `tribes` becomes a tongue of its
/// own, and so does that of all of them who speak it. Returns whether it did.
fn new_tongue(world: &mut World, t: usize) -> bool {
    let old = world.tribes[t].language.clone();
    let Some(number) = free_number(world, old.family) else { return false };
    let new = old.daughter(number, &mut world.speciation_rng);
    if world.dialects.len() <= number {
        world.dialects.resize(number + 1, None);
    }
    world.dialects[number] = Some(new.clone());
    let speakers: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&m| world.sim(m).tongue as usize == old.family).collect();
    for m in speakers {
        world.sim_mut(m).tongue = number as u8;
    }
    world.tribes[t].language = new;
    world.stats.speciation.tongues_born += 1;
    let tribe = world.tribes[t].id;
    let text = format!("The {} had kept to themselves so long that their speech was no longer {}, but a tongue of its own, {}", people(tribe), old.name(), world.tongue_name(number));
    world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
    true
}

/// Where the ways of the people at place `t` in `tribes` have come apart from
/// what their faith teaches, they hold to their own as the faith, with their
/// priests and holy places. Returns whether they did.
fn new_church(world: &mut World, t: usize) -> bool {
    let (parent, customs) = (world.tribes[t].faith, world.tribes[t].customs);
    let Some(old) = belief::info(world, parent).filter(|f| f.merged.is_none()) else { return false };
    let mut tenets = old.tenets;
    let mut changed = false;
    for k in belief::open_customs(world) {
        if let Some(stance) = tenets[k].filter(|&stance| (customs[k] - stance).abs() >= DRIFTED) {
            tenets[k] = Some(stance + (customs[k] - stance) * 0.5);
            changed = true;
        }
    }
    if !changed {
        return false;
    }
    world.activate(t);
    let new = belief::doctrinal_branch(world, parent, tenets);
    crate::heresies::regional(world, new);
    let keep: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).faith == parent).collect();
    for m in keep {
        pantheon::follow(world, m, new);
    }
    world.tribe.faith = new;
    let tribe = world.tribe.id;
    for &c in &world.tribe.cells {
        if let Some(m) = world.land.monument[c].as_mut().filter(|m| m.faith == parent) {
            m.faith = new;
        }
    }
    for w in world.public_works.all.iter_mut().filter(|w| w.tribe == tribe && w.kind == publicworks::Kind::Temple && w.faith == parent) {
        w.faith = new;
    }
    pantheon::count(world);
    pantheon::broke(world, new);
    world.stats.speciation.churches_born += 1;
    let text = format!("The {} had kept {} apart from others so long that they kept it their own way, and called it {}", people(tribe), pantheon::told(world, parent), pantheon::told(world, new));
    world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
    world.activate(t);
    true
}

/// Tongues and families spoken, and faiths held, by peoples with land.
pub fn counts(world: &World) -> (u32, u32, u32) {
    let landed = || world.landed().filter(|t| !t.cells.is_empty());
    let mut tongues: Vec<usize> = landed().map(|t| t.language.family).collect();
    let mut faiths: Vec<u32> = landed().map(|t| t.faith).filter(|&f| f != NO_FAITH).collect();
    tongues.sort_unstable();
    tongues.dedup();
    faiths.sort_unstable();
    faiths.dedup();
    let mut families: Vec<usize> = tongues.iter().map(|&t| names::root(t)).collect();
    families.sort_unstable();
    families.dedup();
    (tongues.len() as u32, families.len() as u32, faiths.len() as u32)
}

pub(crate) const CSV_HEAD: &str = ",tribal_tongues,tribal_language_families,tribal_faiths,tongues_born,regional_churches";

/// One year's row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    tongues: u32,
    families: u32,
    faiths: u32,
    tally: Tally,
}

pub(crate) fn of_year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let (tongues, families, faiths) = counts(world);
    Year { tongues, families, faiths, tally: world.stats.speciation }
}

impl Year {
    pub(crate) fn csv(self) -> String {
        format!(",{},{},{},{},{}", self.tongues, self.families, self.faiths, self.tally.tongues_born, self.tally.churches_born)
    }
}

pub(crate) fn line(world: &World) -> String {
    let (tongues, families, faiths) = counts(world);
    let Tally { tongues_born, churches_born } = world.stats.speciation;
    format!("Speciation: tongues spoken by peoples with land {tongues}, families {families}, faiths held {faiths}; daughter tongues born {tongues_born}, regional churches {churches_born}")
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let state = &world.speciation;
    for (&id, &(tongue, years)) in &state.tongue {
        [id, tongue as u32, years.to_bits()].into_iter().for_each(&mut mix);
    }
    for (&id, &(faith, years)) in &state.faith {
        [id, faith, years.to_bits()].into_iter().for_each(&mut mix);
    }
    mix(world.stats.speciation.tongues_born);
    mix(world.stats.speciation.churches_born);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::Language;
    use crate::world::Config;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const BASQUE: usize = 7;

    /// Two peoples of one tongue and one faith, the first in the corner of an
    /// island eight parcels across and the second at `cell`.
    fn world(cell: usize, faiths: bool) -> World {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 12, years: 0, speciation: true, universal_faiths: faiths, ..Config::flat() };
        let mut w = World::new(cfg, 7);
        let lang = Language::of_family(false, BASQUE, &mut ChaCha8Rng::seed_from_u64(1));
        for (t, cell) in [(0, 0), (1, cell)] {
            w.tribes[t].language = lang.clone();
            w.tribes[t].cells = vec![cell];
            w.tribes[t].faith = 1;
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.tongue, s.faith) = (BASQUE as u8, 1);
            }
        }
        w
    }

    fn years(w: &mut World, n: u32) {
        for _ in 0..n {
            w.month += 12;
            year(w);
        }
    }

    #[test]
    fn peoples_far_apart_come_to_speak_tongues_of_their_own() {
        let mut w = world(63, false);
        years(&mut w, (TONGUE_APART as u32) - 1);
        assert_eq!(w.stats.speciation.tongues_born, 0, "not yet");
        years(&mut w, 300);
        assert_eq!(w.stats.speciation.tongues_born, 1, "once one has, the other has nobody left to drift from");
        let t = w.tribes.iter().position(|t| t.language.family != BASQUE).expect("one of them speaks otherwise");
        let new = w.tribes[t].language.family;
        assert!(new >= FAMILY_COUNT && names::root(new) == BASQUE && w.dialects[new].is_some());
        assert!(w.tribes[t].members.iter().all(|&m| w.sim(m).tongue as usize == new));
        assert!(w.tribes[1 - t].members.iter().all(|&m| w.sim(m).tongue as usize == BASQUE));
        assert!(w.tongue_name(new) != "Basque" && w.tribes[t].language.family_name() == "Basque");
        assert!(w.chronicle.iter().any(|e| e.text.contains(w.tongue_name(new))));
    }

    #[test]
    fn the_last_people_of_a_tongue_has_nobody_left_to_drift_from() {
        let mut w = world(63, false);
        years(&mut w, TONGUE_APART as u32 - 1);
        while !w.speciation_rng.clone().gen_bool(BECOMES) {
            w.speciation_rng.r#gen::<u64>();
        }
        years(&mut w, 1);
        assert_eq!(w.stats.speciation.tongues_born, 1);
        assert_eq!(w.speciation.tongue[&w.tribes[1].id].1, 0.0);
    }

    #[test]
    fn neighbours_keep_each_others_speech_but_enemies_do_not() {
        let mut w = world(1, false);
        years(&mut w, 800);
        assert_eq!(w.stats.speciation.tongues_born, 0);
        assert!(w.speciation.tongue.values().all(|x| x.1 == 0.0));
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(a, b, -1.0);
        years(&mut w, 800);
        assert_eq!(w.stats.speciation.tongues_born, 1);
    }

    #[test]
    fn a_people_long_apart_keeps_its_faith_its_own_way() {
        let mut w = world(63, true);
        let tenets = belief::info(&w, 1).unwrap().tenets;
        // The near one keeps what the faith teaches, the far one has gone its own way.
        for (k, stance) in tenets.iter().enumerate() {
            if let Some(stance) = stance {
                (w.tribes[0].customs[k], w.tribes[1].customs[k]) = (*stance, 1.0 - stance.round());
            }
        }
        years(&mut w, 400);
        assert_eq!(w.stats.speciation.churches_born, 1);
        let new = w.tribes[1].faith;
        assert!(new != 1 && w.tribes[0].faith == 1 && belief::info(&w, new).unwrap().from == Some(1));
        assert!(w.tribes[1].members.iter().all(|&m| w.sim(m).faith == new));
        assert!(crate::heresies::rival(&w, 1, new), "a rival of the parent faith");
        assert!(crate::heresies::name(&w, new).is_some_and(|n| n.starts_with("the Rite of the")));
    }

    #[test]
    fn a_faith_kept_as_it_is_taught_stays_one() {
        let mut w = world(63, true);
        let tenets = belief::info(&w, 1).unwrap().tenets;
        for (k, stance) in tenets.iter().enumerate() {
            if let Some(stance) = stance {
                w.tribes[1].customs[k] = *stance;
            }
        }
        years(&mut w, 400);
        assert_eq!(w.stats.speciation.churches_born, 0);
    }

    #[test]
    fn switched_off_nothing_drifts_and_nothing_is_drawn() {
        let mut w = world(63, true);
        w.cfg.speciation = false;
        years(&mut w, 800);
        assert!(w.speciation.tongue.is_empty() && w.speciation.faith.is_empty());
        assert_eq!(w.speciation_rng.get_word_pos(), 0);
        assert_eq!(w.dialects.len(), FAMILY_COUNT);
    }
}
