//! Tributaries: tribes that pay a stronger one to be left in peace.
//!
//! A chief about to attack a neighbour may ask for tribute first. Whoever is
//! afraid enough gives in, and one who has just been beaten may give in too.
//! Twice a year a tributary sends a share of its food to the other's chief.
//! In return the two leave each other alone, and the overlord's people help to
//! defend it. It stops paying when it no longer fears them, and lives with
//! what comes of that. An overlord may pay tribute to another in turn.

use crate::camp;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::intertribal::{defence, main_camp};
use crate::sim::SimId;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Whom a tribe pays, and since when.
#[derive(Clone, Copy, Debug)]
pub struct Bond {
    pub to: u32,
    pub since: u32,
    /// Food sent so far.
    pub paid: f32,
}

/// Chance that a chief whose people have enough asks for tribute before attacking.
const ASK: f32 = 0.7;
/// Odds from which a neighbour begins to be afraid, and by how much more it
/// takes to be as afraid as can be.
const AFRAID: f32 = 0.7;
const TERROR: f32 = 2.0;
/// How much readier a tribe is to give in when it has just been beaten.
const BEATEN: f32 = 1.5;
/// Months between payments, and the share of its stores a tribe sends to a
/// chief of middling generosity.
const EVERY: u32 = 6;
const SHARE: f32 = 0.15;
/// Share of it that is lost on the way.
const LOST: f32 = 0.1;
/// How much each payment sours relations.
const RESENTED: f32 = 0.05;
/// Monthly chance that a tributary of middling ambition, with nothing to fear,
/// stops paying, and how many times stronger an overlord has to be for it never to dare.
const DEFY: f32 = 0.05;
const NEVER: f32 = 3.0;
/// How an overlord takes that.
const DEFIED: f32 = 0.5;
/// Monthly chance that a tributary slips away from a people without a chief.
const LEADERLESS: f64 = 0.1;
/// What is left of the will to fight between tributaries of one overlord.
const KEPT_PEACE: f64 = 0.2;
/// Steps an overlord's people go to defend a tributary, and how many of them do.
const HELP_REACH: usize = 3;
const HELP: f32 = 0.4;
/// How far helping sours relations with the attacker, and taking over
/// someone's tributary with them.
const MEDDLING: f32 = 0.2;
const POACHED: f32 = 0.3;

/// What came of tribute, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub asked: u32,
    /// Tribes that gave in when asked, and after they were beaten.
    pub gave_in: u32,
    pub after_defeat: u32,
    /// Those of them that had paid someone else until then.
    pub changed_hands: u32,
    pub food: f32,
    /// Tribe-months of paying.
    pub months: u32,
    pub defied: u32,
    /// Those freed by an overlord's end, distance or lack of a chief.
    pub slipped_away: u32,
    /// Attacks in which an overlord's people came to help, and how many did.
    pub defended: u32,
    pub helpers: u32,
    /// Most tribes that paid one overlord at a time, directly or not.
    pub most: u32,
}

fn lord_of(world: &World, id: u32) -> Option<u32> {
    world.tribes.iter().chain([&world.tribe]).find(|t| t.id == id).and_then(|t| t.pays_to).map(|b| b.to)
}

/// Everyone above a tribe, nearest first.
fn lords(world: &World, id: u32) -> Vec<u32> {
    let mut above = Vec::new();
    let mut at = id;
    while let Some(l) = lord_of(world, at).filter(|l| *l != id && !above.contains(l)) {
        above.push(l);
        at = l;
    }
    above
}

/// What is left of the will to attack, between tribes bound by tribute.
pub fn peace(world: &World, a: u32, b: u32) -> f64 {
    if !world.cfg.tributaries {
        return 1.0;
    }
    let (over_a, over_b) = (lords(world, a), lords(world, b));
    if over_a.contains(&b) || over_b.contains(&a) {
        0.0
    } else if over_a.iter().any(|l| over_b.contains(l)) {
        KEPT_PEACE
    } else {
        1.0
    }
}

/// Fighting strength tribe `b`'s overlord can be expected to add against `foe`.
pub fn help(world: &World, foe: u32, b: usize) -> f32 {
    let Some((l, at)) = protector(world, foe, b) else { return 0.0 };
    let division = world.tribes[l].customs[culture::DIVISION];
    HELP * near(world, l, at).into_iter().map(|id| crate::social::fighting_power(world.sim(id), division)).sum::<f32>()
}

/// The overlord who would defend tribe `b`, and the camp to be defended.
fn protector(world: &World, foe: u32, b: usize) -> Option<(usize, usize)> {
    let lord = world.cfg.tributaries.then_some(world.tribes[b].pays_to?.to).filter(|&l| l != foe)?;
    let l = world.tribe_index(lord)?;
    Some((l, main_camp(world, b)?)).filter(|_| world.tribes[l].chief.is_some())
}

/// Those of a tribe who could be at a camp in time to defend it.
fn near(world: &World, t: usize, at: usize) -> Vec<SimId> {
    let could = |id: &SimId| {
        let s = world.sim(*id);
        s.alive && s.is_adult() && !s.sits_out && s.camp != camp::NO_CAMP && camp::distance(world, at, s.camp) <= HELP_REACH
    };
    world.tribes[t].members.iter().copied().filter(could).collect()
}

/// The overlord's people who come to defend tribe `b` against `foe`.
pub fn defenders(world: &mut World, foe: u32, b: usize) -> Vec<SimId> {
    let Some((l, at)) = protector(world, foe, b) else { return Vec::new() };
    let division = world.tribes[l].customs[culture::DIVISION];
    let mut came = near(world, l, at);
    came.retain(|&id| {
        let chance = HELP * culture::fights(world.sim(id), division);
        world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64)
    });
    if !came.is_empty() {
        world.stats.tribute.defended += 1;
        world.stats.tribute.helpers += came.len() as u32;
        let lord = world.tribes[l].id;
        world.shift_relation(lord, foe, -MEDDLING);
    }
    came
}

/// How likely a tribe is to give in to one that has such odds against it: the
/// fiercer the others, the less proud its chief and the less it hangs together.
fn fear(world: &World, a: usize, b: usize, odds: f32) -> f32 {
    let t = &world.tribes[b];
    let pride = t.chief.map_or(0.5, |c| world.sim(c).t(Trait::Ambition) / 100.0);
    let fierce = 0.7 + 0.6 * world.tribes[a].customs[culture::FEROCITY];
    ((odds - AFRAID) / TERROR).clamp(0.0, 1.0) * fierce * (1.0 - 0.5 * pride) * (1.2 - 0.4 * t.cohesion)
}

/// Whether tribe `a` could have `b` for a tributary: both hold land, and
/// neither is above the other already.
fn could_bind(world: &World, a: usize, b: usize) -> bool {
    let (x, y) = (&world.tribes[a], &world.tribes[b]);
    x.outcast.is_none() && y.outcast.is_none() && x.chief.is_some() && !lords(world, x.id).contains(&y.id) && !lords(world, y.id).contains(&x.id)
}

/// Tribe `a`'s chief, about to attack `b`, asks for tribute instead. Returns
/// whether they got it, and the attack is off.
pub fn demanded(world: &mut World, a: usize, b: usize, leader: SimId, odds: f32, hunger: f32) -> bool {
    if !world.cfg.tributaries || world.tribes[a].chief != Some(leader) || !could_bind(world, a, b) {
        return false;
    }
    // The hungry can't wait for the next payment.
    if !world.rng.gen_bool((ASK * (1.0 - hunger)).clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.stats.tribute.asked += 1;
    let gives_in = world.rng.gen_bool(fear(world, a, b, odds).clamp(0.0, 1.0) as f64);
    if gives_in {
        world.stats.tribute.gave_in += 1;
        bind(world, a, b, "rather than fight");
    }
    gives_in
}

/// Tribe `b` was beaten by `a`, and may give in now.
pub fn beaten(world: &mut World, a: usize, b: usize, odds: f32) {
    let standing = world.tribes[b].members.iter().any(|&id| world.sim(id).alive && world.sim(id).is_adult());
    if !world.cfg.tributaries || !standing || !could_bind(world, a, b) {
        return;
    }
    if world.rng.gen_bool((BEATEN * fear(world, a, b, odds)).clamp(0.0, 1.0) as f64) {
        world.stats.tribute.after_defeat += 1;
        bind(world, a, b, "after being beaten");
    }
}

fn bind(world: &mut World, a: usize, b: usize, why: &str) {
    let (lord, id) = (world.tribes[a].id, world.tribes[b].id);
    let before = world.tribes[b].pays_to.replace(Bond { to: lord, since: world.month, paid: 0.0 });
    let mut text = format!("The {} agreed to pay the {} tribute {why}", people(id), people(lord));
    if let Some(old) = before {
        world.stats.tribute.changed_hands += 1;
        world.shift_relation(lord, old.to, -POACHED);
        text += &format!(", and no longer pay the {}", people(old.to));
    }
    world.chronicle(ChronicleKind::War, 2, id, text);
}

/// A people was conquered: those who paid it pay the conquerors now.
pub fn inherit(world: &mut World, from: u32, to: u32) {
    for t in &mut world.tribes {
        if let Some(b) = t.pays_to.as_mut().filter(|b| b.to == from) {
            b.to = to;
        }
        if t.id == to && t.pays_to.is_some_and(|b| b.to == to) {
            t.pays_to = None;
        }
    }
}

/// A month of tribute: payments, defiance, and bonds that lapse.
pub fn month(world: &mut World) {
    if !world.cfg.tributaries {
        return;
    }
    for b in 0..world.tribes.len() {
        let Some(bond) = world.tribes[b].pays_to else { continue };
        let id = world.tribes[b].id;
        let near = |world: &World| world.land.neighbouring_tribes(&world.tribes[b].cells, id).contains(&bond.to);
        let lord = world.tribe_index(bond.to).filter(|&l| world.tribes[l].outcast.is_none() && !world.tribes[l].members.is_empty() && near(world));
        let leaderless = lord.is_some_and(|l| world.tribes[l].chief.is_none());
        let Some(l) = lord.filter(|_| !leaderless || !world.rng.gen_bool(LEADERLESS)) else {
            world.tribes[b].pays_to = None;
            world.stats.tribute.slipped_away += 1;
            world.chronicle(ChronicleKind::War, 1, id, format!("The {} no longer had to pay the {}", people(id), people(bond.to)));
            continue;
        };
        world.stats.tribute.months += 1;
        if defies(world, b, l) {
            continue;
        }
        let since = world.month - bond.since;
        if since > 0 && since.is_multiple_of(EVERY) {
            pay(world, b, l);
        }
    }
    let ids: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
    let under = ids.iter().map(|l| ids.iter().filter(|&&t| lords(world, t).contains(l)).count() as u32);
    let most = under.max().unwrap_or(0);
    world.stats.tribute.most = world.stats.tribute.most.max(most);
}

/// Whether a tributary refuses to pay from now on.
fn defies(world: &mut World, b: usize, l: usize) -> bool {
    let ratio = defence(world, l) / defence(world, b).max(1.0);
    let t = &world.tribes[b];
    let pride = t.chief.map_or(0.3, |c| world.sim(c).t(Trait::Ambition) / 100.0);
    let hunger = t.members.iter().map(|&id| world.sim(id).starvation.clamp(0.0, 1.0)).sum::<f32>() / t.members.len().max(1) as f32;
    let chance = DEFY * (0.5 + pride) * (1.0 + hunger) * (1.0 - ratio / NEVER).max(0.0);
    if !world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let (id, lord) = (world.tribes[b].id, world.tribes[l].id);
    let who = world.tribes[b].chief.map_or_else(|| format!("The {}", people(id)), |c| format!("{} of the {}", person(c), people(id)));
    world.tribes[b].pays_to = None;
    world.stats.tribute.defied += 1;
    world.shift_relation(id, lord, -DEFIED);
    world.chronicle(ChronicleKind::War, 2, id, format!("{who} refused to pay the {} tribute any longer", people(lord)));
    true
}

/// A tributary sends part of what every store and granary holds to the
/// overlord's chief.
fn pay(world: &mut World, b: usize, l: usize) {
    let Some(chief) = world.tribes[l].chief else { return };
    let share = SHARE * (1.5 - world.sim(chief).t(Trait::Generosity) / 100.0);
    let mut sent = 0.0;
    for id in world.tribes[b].members.clone() {
        let s = world.sim_mut(id);
        let (food, grain, seed) = (s.store * share, s.grain * share, s.seed);
        s.store -= food;
        s.grain -= grain;
        sent += food + grain;
        let c = world.sim_mut(chief);
        c.store += food * (1.0 - LOST);
        if grain > 0.0 {
            farm::add_grain(c, grain * (1.0 - LOST), seed);
        }
    }
    if let Some(bond) = &mut world.tribes[b].pays_to {
        bond.paid += sent;
    }
    world.stats.tribute.food += sent;
    let (id, lord) = (world.tribes[b].id, world.tribes[l].id);
    world.shift_relation(id, lord, -RESENTED);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// Two or three founding tribes, all with a chief and some food.
    fn world(seed: u64) -> World {
        let cfg = Config { grid: 8, founding_tribes: 3, starting_population: 60, ..Config::default() };
        let mut w = World::new(cfg, 42);
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        for t in 0..3 {
            let first = w.tribe_population(&w.tribes[t]).find(|s| s.is_adult()).map(|s| s.id);
            w.tribes[t].chief = first;
            let chief = first.unwrap();
            w.sim_mut(chief).store = 100.0;
            w.sim_mut(chief).traits.set(Trait::Generosity, 50.0);
            w.sim_mut(chief).traits.set(Trait::Ambition, 50.0);
        }
        w
    }

    #[test]
    fn the_weak_give_in_and_the_strong_do_not() {
        let got = |odds: f32| {
            (0..80)
                .filter(|&seed| {
                    let mut w = world(seed);
                    let chief = w.tribes[0].chief.unwrap();
                    let gave = demanded(&mut w, 0, 1, chief, odds, 0.0);
                    assert_eq!(gave, w.tribes[1].pays_to.is_some());
                    gave
                })
                .count()
        };
        assert_eq!(got(0.6), 0);
        assert!(got(3.0) > 15, "{}", got(3.0));
    }

    #[test]
    fn tribute_goes_to_the_chief_and_buys_peace() {
        let mut w = world(1);
        bind(&mut w, 0, 1, "");
        bind(&mut w, 0, 2, "");
        let id = |w: &World, t: usize| w.tribes[t].id;
        let (a, b, c) = (id(&w, 0), id(&w, 1), id(&w, 2));
        assert_eq!((peace(&w, a, b), peace(&w, b, a), peace(&w, b, c)), (0.0, 0.0, KEPT_PEACE));
        let (from, to) = (w.tribes[1].chief.unwrap(), w.tribes[0].chief.unwrap());
        pay(&mut w, 1, 0);
        assert!((w.sim(from).store - 100.0 * (1.0 - SHARE)).abs() < 1e-3);
        assert!((w.sim(to).store - 100.0 * (1.0 + SHARE * (1.0 - LOST))).abs() < 1e-3);
        assert!(!could_bind(&w, 1, 0), "a tributary can't ask its overlord");
        // Their own tributaries come along when a people is conquered.
        inherit(&mut w, a, c);
        assert_eq!(w.tribes[1].pays_to.unwrap().to, c);
        assert!(w.tribes[2].pays_to.is_none(), "nobody pays themselves");
    }

    #[test]
    fn an_overlord_nearby_helps_to_defend() {
        let mut w = world(2);
        for t in 0..2 {
            for id in w.tribes[t].members.clone() {
                w.sim_mut(id).camp = t;
            }
        }
        let foe = w.tribes[2].id;
        assert_eq!(help(&w, foe, 1), 0.0);
        bind(&mut w, 0, 1, "");
        assert!(help(&w, foe, 1) > 0.0);
        let came = defenders(&mut w, foe, 1);
        assert!(!came.is_empty() && came.iter().all(|id| w.tribes[0].members.contains(id)));
        let lord = w.tribes[0].id;
        assert!(w.relation(lord, foe) < 0.0);
        assert!(defenders(&mut w, lord, 1).is_empty(), "not against themselves");
    }

    #[test]
    fn a_tributary_strong_enough_stops_paying() {
        let (mut weak, mut strong) = (0, 0);
        for seed in 0..100 {
            for (few, count) in [(1, &mut weak), (0, &mut strong)] {
                let mut w = world(seed);
                bind(&mut w, 0, 1, "");
                // Hardly anyone is left on one side.
                let chief = w.tribes[few].chief.unwrap();
                w.tribes[few].members.retain(|&m| m == chief);
                *count += defies(&mut w, 1, 0) as u32;
            }
        }
        assert_eq!(weak, 0);
        assert!(strong > 0);
    }
}
