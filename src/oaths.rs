//! Oaths: what the people of a seat swear to whoever comes to it.
//!
//! **Swearing.** When someone takes the seat, every free grown-up of the people swears to them,
//! unless they would rather not: the ambitious who owe little to anybody, and those who bear a
//! grudge, may hold back their word. An oath binds only to the ruler it was sworn to, and only for
//! as long as that ruler sits in the seat; a new ruler is sworn to anew.
//!
//! **Keeping it.** Someone who has sworn thinks twice before trying for the seat, and when somebody
//! else does, may sit the fight out instead of going with them, and stay out with their own following.
//! Where most of a people has had enough and would turn the ruler out, those who lead them may keep
//! their word and go their own way instead. How far an oath holds goes by the loyal nature of who
//! swore it, and, where people believe, by how much they fear the gods it was sworn before.
//!
//! **Breaking it.** Whoever goes against the ruler they swore to all the same, by trying for the
//! seat or by fighting for whoever does, has broken it, and is spoken of for that.
//!
//! None of it decides a fight for the seat by itself: it only changes who comes to it.
//!
//! Rolls are on `World::oaths_rng`. `--no-oaths` turns it off.

use crate::culture;
use crate::genes::Trait;
use crate::sim::SimId;
use crate::world::World;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Chance that someone as ambitious and as little loyal as can be, and as sore, holds back their word.
const REFUSE: f32 = 0.4;
/// How much a grudge (`grievance`, 1 at most) weighs next to ambition in holding a word back.
const SORE: f32 = 0.5;
/// How far an oath holds for someone as loyal as can be who fears the gods as much as can be;
/// what loyalty and fear of the gods account for of it.
const HOLD: f32 = 0.85;
const LOYAL: f32 = 0.7;
const FEAR: f32 = 0.4;
/// What breaking an oath costs a name (`reputation::forsworn`).
pub(crate) const BROKEN: f32 = 0.3;

/// Who has sworn to whom, and since when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub sworn: BTreeMap<SimId, (SimId, u32)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Rulers sworn to, oaths sworn and words held back.
    pub accessions: u32,
    pub sworn: u32,
    pub refused: u32,
    /// The sworn who sat out a fight for the seat, and those who fought against their ruler all the same.
    pub kept: u32,
    pub broken: u32,
    /// Sworn people who tried for the seat themselves, and leaders of most of a people who kept
    /// their word and went instead of turning the ruler out.
    pub forsworn_claims: u32,
    pub went: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.oaths
}

/// How far an oath someone of the active tribe swore to its ruler now holds them, 0 if none does.
pub(crate) fn hold(world: &World, id: SimId) -> f32 {
    let Some(chief) = world.tribe.chief.filter(|_| on(world)) else { return 0.0 };
    if world.oaths.sworn.get(&id).is_none_or(|&(to, _)| to != chief) {
        return 0.0;
    }
    let s = world.sim(id);
    let fear = if world.cfg.belief { s.norms[culture::FAITH].clamp(0.0, 1.0) } else { 0.0 };
    HOLD * (1.0 - LOYAL + LOYAL * s.t(Trait::Loyalty) / 100.0) * (1.0 - FEAR + FEAR * fear)
}

/// What is left of someone's will to try for the seat once their oath has had its say.
pub(crate) fn restraint(world: &World, id: SimId) -> f64 {
    (1.0 - hold(world, id)) as f64
}

/// The active tribe has a new ruler. Its free grown-ups swear to them, or hold back their word.
pub(crate) fn seated(world: &mut World, ruler: SimId) {
    if !on(world) {
        return;
    }
    // Oaths to rulers who are gone bind nobody.
    let living = |w: &World, to: SimId| w.sim(to).alive;
    let dead: Vec<SimId> = world.oaths.sworn.iter().filter(|&(&who, &(to, _))| !world.sim(who).alive || !living(world, to)).map(|(&who, _)| who).collect();
    for who in dead {
        world.oaths.sworn.remove(&who);
    }
    world.stats.oaths.accessions += 1;
    let month = world.month;
    let mut members = world.tribe.members.clone();
    members.sort_unstable();
    for id in members {
        let s = world.sim(id);
        if id == ruler || !s.alive || !s.is_adult() || s.is_bound(month) {
            continue;
        }
        let sore = s.grievance.clamp(0.0, 1.0);
        let refuse = REFUSE * (s.t(Trait::Ambition) / 100.0 * (1.0 - s.t(Trait::Loyalty) / 100.0) + SORE * sore).min(1.0);
        // Whoever is played swears unless they have said they won't.
        let refuses = if crate::living::is(world, id) { crate::living::withholds(world, id) } else { world.oaths_rng.gen_bool(refuse.clamp(0.0, 1.0) as f64) };
        if refuses {
            world.oaths.sworn.remove(&id);
            world.stats.oaths.refused += 1;
        } else {
            swear(world, id, ruler);
        }
    }
}

pub(crate) fn swear(world: &mut World, id: SimId, ruler: SimId) {
    world.oaths.sworn.insert(id, (ruler, world.month));
    world.stats.oaths.sworn += 1;
}

/// Someone of the active tribe goes against its ruler all the same. If they had sworn to them, the
/// oath is broken.
pub(crate) fn breaks(world: &mut World, id: SimId) -> bool {
    if hold(world, id) <= 0.0 {
        return false;
    }
    world.oaths.sworn.remove(&id);
    world.stats.oaths.broken += 1;
    crate::reputation::forsworn(world, id, BROKEN);
    true
}

/// Someone sworn to the ruler of the active tribe tried for the seat.
pub(crate) fn claims(world: &mut World, id: SimId) {
    if breaks(world, id) {
        world.stats.oaths.forsworn_claims += 1;
    }
}

/// Whether someone called to fight against the ruler they swore to keeps their word and stays out.
/// If they go all the same, the oath is broken. A fight only weighed beforehand (`settle` false) breaks
/// none: `forsworn` holds those who went in it, who aren't asked twice. Whoever is played (see `living`)
/// breaks no oath unasked.
pub(crate) fn keeps_with(world: &mut World, id: SimId, dice: Option<&mut ChaCha8Rng>, settle: bool, forsworn: &mut BTreeSet<SimId>) -> bool {
    let h = hold(world, id);
    if h <= 0.0 || forsworn.contains(&id) {
        return false;
    }
    if crate::living::is(world, id) || dice.unwrap_or(&mut world.oaths_rng).gen_bool(h as f64) {
        world.stats.oaths.kept += settle as u32;
        return true;
    }
    forsworn.insert(id);
    if settle {
        breaks(world, id);
    }
    false
}

/// Whether someone swore to `ruler`, and has not broken it.
pub(crate) fn bound_to(world: &World, id: SimId, ruler: SimId) -> bool {
    on(world) && world.oaths.sworn.get(&id).is_some_and(|o| o.0 == ruler)
}

/// Whether whoever leads most of a people that would turn the ruler out keeps their word, and goes.
pub(crate) fn goes_instead(world: &mut World, head: SimId) -> bool {
    let goes = keeps_it(world, head);
    world.stats.oaths.went += goes as u32;
    goes
}

/// Whether someone who swore to the ruler of the active tribe keeps their word when it comes to it.
pub(crate) fn keeps_it(world: &mut World, id: SimId) -> bool {
    let h = hold(world, id);
    h > 0.0 && world.oaths_rng.gen_bool(h as f64)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub sworn: u32,
    pub kept: u32,
    pub broken: u32,
}

pub(crate) const CSV_HEAD: &str = ",oaths_sworn,oaths_kept,oaths_broken";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{}", self.sworn, self.kept, self.broken)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.oaths;
    Year { sworn: world.oaths.sworn.len() as u32, kept: t.kept, broken: t.broken }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.oaths;
    format!(
        "Oaths: {} rulers sworn to, by {} oaths in all and {} who held back their word; {} who had sworn sat out a fight for the seat and {} fought against their ruler all the same; {} who had sworn tried for the seat themselves; {} who led most of a people kept their word and went rather than turn the ruler out; {} oaths standing now",
        t.accessions,
        t.sworn,
        t.refused,
        t.kept,
        t.broken - t.forsworn_claims.min(t.broken),
        t.forsworn_claims,
        t.went,
        world.oaths.sworn.len()
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&who, &(to, at)) in &world.oaths.sworn {
        [who, to, at].into_iter().for_each(&mut mix);
    }
    let draws = world.oaths_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// One people of `n` grown-ups of middling traits in one camp, as devout as `faith`; oaths on or off.
    fn people_of(n: u32, on: bool, faith: f32) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, oaths: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        for &p in &m {
            for t in Trait::ALL {
                w.sim_mut(p).traits.set(t, 50.0);
            }
            let s = w.sim_mut(p);
            (s.age, s.grievance) = (30 * 12, 0.0);
            s.norms[culture::FAITH] = faith;
        }
        (w, m)
    }

    fn keeps(w: &mut World, id: SimId) -> bool {
        keeps_with(w, id, None, true, &mut BTreeSet::new())
    }

    #[test]
    fn someone_whose_life_is_played_breaks_no_oath_unasked() {
        let (mut w, m) = people_of(6, true, 0.0);
        for &p in &m {
            let s = w.sim_mut(p);
            s.traits.set(Trait::Ambition, 0.0);
            s.traits.set(Trait::Loyalty, 0.0);
        }
        w.tribe.chief = Some(m[0]);
        seated(&mut w, m[0]);
        w.activate(0);
        crate::living::act(&mut w, crate::god::Act::Live(Some(m[1]))).unwrap();
        w.activate(0);
        assert!((0..50).all(|_| keeps(&mut w, m[1])));
        assert!(!(0..50).all(|_| keeps(&mut w, m[2])));
        claims(&mut w, m[1]);
        assert_eq!(hold(&w, m[1]), 0.0, "but may choose to go against the ruler");
    }

    #[test]
    fn whoever_is_played_swears_unless_they_said_they_would_not() {
        let (mut w, m) = people_of(3, true, 1.0);
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
        w.sim_mut(m[1]).grievance = 1.0;
        crate::living::play_here(&mut w, m[1]);
        for _ in 0..100 {
            seated(&mut w, m[0]);
            assert!(bound_to(&w, m[1], m[0]));
        }
    }

    #[test]
    fn refuse_when_asked_then_swear_later() {
        use crate::{god::Act::*, living::{self, Deed::*}};
        let (mut w, m) = people_of(3, true, 1.0);
        w.tribe.chief = Some(m[0]);
        swear(&mut w, m[1], m[0]);
        w.activate(0);
        living::act(&mut w, Live(Some(m[1]))).unwrap();
        assert_eq!(living::offered(&w, Withhold), None);
        living::act(&mut w, Do(Withhold)).unwrap();
        assert!(bound_to(&w, m[1], m[0]));
        assert_eq!(living::act(&mut w, Do(Withhold)).unwrap_err(), "you have already decided to refuse");
        w.activate(0);
        w.tribe.chief = Some(m[2]);
        seated(&mut w, m[2]);
        assert!(!w.oaths.sworn.contains_key(&m[1]));
        assert!(w.stats.oaths.refused > 0);
        w.activate(0);
        w.month += 1;
        living::month(&mut w);
        assert_eq!(living::offered(&w, Swear), None);
        let sworn = w.stats.oaths.sworn;
        living::act(&mut w, Do(Swear)).unwrap();
        assert_eq!(w.oaths.sworn[&m[1]], (m[2], w.month));
        assert_eq!(w.stats.oaths.sworn, sworn + 1);
        assert_eq!(living::act(&mut w, Do(Swear)).unwrap_err(), "you have already sworn to this ruler");
        w.cfg.oaths = false;
        let page = living::shown(&w);
        assert!(!page.contains("do swear") && !page.contains("do refuse oath"));
    }

    #[test]
    fn everyone_but_the_ruler_swears_and_nobody_when_off() {
        let (mut w, m) = people_of(12, true, 0.5);
        for &p in &m {
            w.sim_mut(p).traits.set(Trait::Ambition, 0.0);
        }
        w.tribe.chief = Some(m[0]);
        seated(&mut w, m[0]);
        assert_eq!(w.oaths.sworn.len(), m.len() - 1);
        assert!(!w.oaths.sworn.contains_key(&m[0]));
        assert!(hold(&w, m[1]) > 0.0);
        let (mut off, m) = people_of(12, false, 0.5);
        off.tribe.chief = Some(m[0]);
        seated(&mut off, m[0]);
        assert!(off.oaths.sworn.is_empty());
        assert_eq!(off.oaths_rng.get_word_pos(), 0);
        assert_eq!(hold(&off, m[1]), 0.0);
    }

    #[test]
    fn an_oath_binds_only_to_the_ruler_it_was_sworn_to() {
        let (mut w, m) = people_of(6, true, 0.5);
        for &p in &m {
            w.sim_mut(p).traits.set(Trait::Ambition, 0.0);
        }
        w.tribe.chief = Some(m[0]);
        seated(&mut w, m[0]);
        assert!(hold(&w, m[2]) > 0.0);
        w.tribe.chief = Some(m[1]);
        assert_eq!(hold(&w, m[2]), 0.0, "sworn to someone else");
        assert!(!keeps(&mut w, m[2]));
        assert_eq!(w.stats.oaths.broken, 0);
    }

    #[test]
    fn the_loyal_and_devout_are_held_harder() {
        let (mut w, m) = people_of(6, true, 1.0);
        for &p in &m {
            w.sim_mut(p).traits.set(Trait::Ambition, 0.0);
        }
        w.tribe.chief = Some(m[0]);
        seated(&mut w, m[0]);
        let middling = hold(&w, m[1]);
        w.sim_mut(m[2]).traits.set(Trait::Loyalty, 100.0);
        assert!(hold(&w, m[2]) > middling);
        w.sim_mut(m[3]).norms[culture::FAITH] = 0.0;
        assert!(hold(&w, m[3]) < middling);
        w.cfg.belief = false;
        assert_eq!(hold(&w, m[1]), hold(&w, m[3]), "without belief nobody fears the gods");
    }

    #[test]
    fn the_ambitious_and_sore_hold_back_their_word() {
        let mut refused = 0;
        for seed in 0..40 {
            let (mut w, m) = people_of(10, true, 0.5);
            w.oaths_rng = rand::SeedableRng::seed_from_u64(seed);
            for &p in &m {
                let s = w.sim_mut(p);
                s.traits.set(Trait::Ambition, 100.0);
                s.traits.set(Trait::Loyalty, 0.0);
            }
            w.tribe.chief = Some(m[0]);
            seated(&mut w, m[0]);
            refused += w.stats.oaths.refused;
        }
        // 360 grown-ups, each refusing four times in ten.
        assert!((110..=180).contains(&refused), "{refused}");
    }

    #[test]
    fn breaking_an_oath_costs_it_and_a_name() {
        let (mut w, m) = people_of(6, true, 0.0);
        for &p in &m {
            let s = w.sim_mut(p);
            s.traits.set(Trait::Ambition, 0.0);
            s.traits.set(Trait::Loyalty, 0.0);
        }
        w.tribe.chief = Some(m[0]);
        seated(&mut w, m[0]);
        let mut kept = Vec::new();
        for &p in &m[1..] {
            if keeps(&mut w, p) {
                kept.push(p);
            }
        }
        assert_eq!(w.stats.oaths.kept as usize, kept.len());
        assert_eq!(w.stats.oaths.broken as usize, m.len() - 1 - kept.len());
        for &p in &m[1..] {
            assert_eq!(hold(&w, p) > 0.0, kept.contains(&p), "a broken oath is gone, a kept one stands");
        }
        if let Some(&p) = kept.first() {
            claims(&mut w, p);
            assert_eq!((w.stats.oaths.forsworn_claims, hold(&w, p)), (1, 0.0));
        }
    }
}
