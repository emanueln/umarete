//! What sets people apart, and peoples. Everybody copies those they live with (see
//! `imitation`), and left at that, all of them think alike in the end, in every tribe.
//!
//! Three things keep that from happening. Everyone has a **mind of their own**: a bent
//! on each custom, for life, which going along with others does not wear away. A band
//! that **parts** from its tribe makes a point of the things they fell out over, and
//! lives by them more than anyone had asked for. And **neighbours** who are not friends
//! each make more of what the other does not do, until there is no mistaking them.

use crate::belief;
use crate::culture::{self, Customs};
use crate::genes::Gene;
use crate::intertribal;
use crate::sim::{Sim, ages};
use crate::world::{ChronicleKind, Config, Tribe, World, people};
use rand::Rng;

/// How far one's own bent goes on a custom, either way, for the least conformist, and
/// the share of it that is left to the most.
const BENT: f32 = 0.2;
const MEEK: f32 = 0.5;
/// Customs a band that parts makes a point of, how far it goes on each, and how much
/// chance has to do with which.
const POINTS: usize = 3;
const BREAK: f32 = 0.25;
const WHIM: f32 = 0.1;
/// How often a people looks at its neighbours, in months; how many customs it makes
/// more of then, and how far it moves on them against its worst enemy.
const EVERY: u32 = 12;
const MARKS: usize = 3;
const CONTRAST: f32 = 0.02;
/// How well two peoples get on who don't care that they are alike, and how far apart
/// is far enough.
const FRIENDS: f32 = 0.3;
const ENOUGH: f32 = 0.45;
/// How far from others' a custom is that a people is known for, and how many of those
/// there are to tell of.
const STANDS_OUT: f32 = 0.2;
const KNOWN: usize = 3;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Bands that made a point of how they live, and how far they moved from it in all.
    pub parted: u32,
    pub broke: f64,
    /// Times a people made more of what its neighbours don't do, and how far that went.
    pub contrasts: u32,
    pub apart: f64,
}

/// Whether anybody holds a view on a custom: some come with what they belong to.
fn held(cfg: &Config, custom: usize) -> bool {
    match custom {
        culture::RESTRAINT => cfg.restraint,
        culture::RICH_FOOD => cfg.nutrition,
        culture::ANCESTORS => cfg.ancestors,
        culture::TABOO | culture::FAITH => cfg.belief,
        culture::HEREDITARY => cfg.bondage,
        culture::HIERARCHY => cfg.hierarchy,
        _ => true,
    }
}

/// Whether a custom is held one way or the other, and not in between.
fn firm(at: f32) -> bool {
    !(1.0 / 3.0..=2.0 / 3.0).contains(&at)
}

/// Customs and how they are held, in plain words: "monogamy, fierce war and harsh justice".
pub fn in_words(customs: impl Iterator<Item = (usize, f32)>) -> String {
    let words: Vec<&str> = customs.map(|(k, at)| belief::teaching(k, at)).collect();
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => words.concat(),
    }
}

/// The bent someone is born with on each custom.
pub(crate) fn born(world: &mut World) -> Customs {
    if !world.cfg.distinct {
        return [0.0; culture::COUNT];
    }
    std::array::from_fn(|k| {
        let bent = world.distinct_rng.gen_range(-BENT..=BENT);
        if held(&world.cfg, k) { bent } else { 0.0 }
    })
}

/// How far someone stays from what those around them hold on a custom, when they have
/// come as close as they ever will.
pub(crate) fn bent(s: &Sim, custom: usize) -> f32 {
    s.bent[custom] * (1.0 - MEEK * s.makeup.of(Gene::Conformity) / 100.0)
}

/// Everyone in a tribe comes to see a custom otherwise, and lives by it.
fn shift(world: &mut World, tribe: &mut Tribe, custom: usize, by: f32) -> f32 {
    let before = tribe.customs[custom];
    tribe.customs[custom] = (before + by).clamp(0.0, 1.0);
    for &id in &tribe.members {
        let s = world.sim_mut(id);
        s.norms[custom] = (s.norms[custom] + by).clamp(0.0, 1.0);
    }
    (tribe.customs[custom] - before).abs()
}

/// Which way a people goes on a custom to be less like another: the way it already
/// leans, and any way if it is just the same.
fn away(world: &mut World, mine: f32, theirs: f32) -> f32 {
    let toss = if world.distinct_rng.gen_bool(0.5) { 1.0 } else { -1.0 };
    if mine == theirs { toss } else { (mine - theirs).signum() }
}

/// How far a custom can still go that way.
fn room(at: f32, way: f32) -> f32 {
    if way > 0.0 { 1.0 - at } else { at }
}

/// The band `tribe` has left the people `from` and makes a point of it.
pub(crate) fn part(world: &mut World, tribe: &mut Tribe, from: u32) {
    let Some(theirs) = world.tribe_index(from).map(|p| world.tribes[p].customs).filter(|_| world.cfg.distinct) else { return };
    let mut points: Vec<(usize, f32, f32)> = Vec::new();
    for (k, &old) in theirs.iter().enumerate() {
        if !held(&world.cfg, k) {
            continue;
        }
        let mine = tribe.customs[k];
        let way = away(world, mine, old);
        let whim = world.distinct_rng.gen_range(0.0..=WHIM);
        points.push((k, way, ((mine - old).abs() + whim) * room(mine, way)));
    }
    points.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    points.truncate(POINTS);
    for &(k, way, _) in &points {
        world.stats.distinct.broke += shift(world, tribe, k, way * BREAK) as f64;
    }
    world.stats.distinct.parted += 1;
    let hold = in_words(points.iter().map(|&(k, ..)| (k, tribe.customs[k])).filter(|&(_, v)| firm(v)));
    let hold = if hold.is_empty() { hold } else { format!(": they hold with {hold}") };
    let text = format!("The {} would not live as the {} do{hold}", people(tribe.id), people(from));
    world.chronicle(ChronicleKind::Tribe, 2, tribe.id, text);
}

/// Peoples look at the neighbour they get on with worst, and make more of what sets
/// them apart from it.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.distinct {
        return;
    }
    for t in 0..world.tribes.len() {
        let id = world.tribes[t].id;
        if world.tribes[t].outcast.is_none() && !world.tribes[t].members.is_empty() && (world.month + id).is_multiple_of(EVERY) {
            contrast(world, t);
        }
    }
}

fn contrast(world: &mut World, t: usize) {
    let id = world.tribes[t].id;
    let regard = |world: &World, b: usize| world.relation(id, world.tribes[b].id);
    let near: Vec<usize> = intertribal::neighbours_of(world, t).into_iter().filter(|&b| world.tribes[b].outcast.is_none()).collect();
    let Some(rival) = near.into_iter().min_by(|&a, &b| regard(world, a).total_cmp(&regard(world, b)).then(world.tribes[a].id.cmp(&world.tribes[b].id))) else { return };
    let dislike = ((FRIENDS - regard(world, rival)) / (FRIENDS + 1.0)).max(0.0);
    if dislike == 0.0 {
        return;
    }
    let (mine, theirs) = (world.tribes[t].customs, world.tribes[rival].customs);
    let mut marks: Vec<(usize, f32)> = (0..culture::COUNT).filter(|&k| held(&world.cfg, k)).map(|k| (k, (mine[k] - theirs[k]).abs())).filter(|m| m.1 < ENOUGH).collect();
    marks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    marks.truncate(MARKS);
    let mut tribe = std::mem::replace(&mut world.tribes[t], Tribe::new(u32::MAX, world.cfg.election));
    for (k, _) in marks {
        let way = away(world, mine[k], theirs[k]);
        world.stats.distinct.apart += shift(world, &mut tribe, k, way * CONTRAST * dislike) as f64;
    }
    world.stats.distinct.contrasts += 1;
    world.tribes[t] = tribe;
}

/// What a people is known for among the others: the customs it is furthest from them on,
/// if it is far, with how it holds them.
pub fn known_for(world: &World, tribe: &Tribe) -> Vec<(usize, f32)> {
    let others: Vec<&Customs> = world.landed().filter(|t| t.id != tribe.id && !t.members.is_empty()).map(|t| &t.customs).collect();
    if !world.cfg.distinct || others.is_empty() || tribe.outcast.is_some() {
        return Vec::new();
    }
    let mut known: Vec<(usize, f32)> = (0..culture::COUNT)
        .filter(|&k| held(&world.cfg, k))
        .map(|k| (k, (tribe.customs[k] - others.iter().map(|c| c[k]).sum::<f32>() / others.len() as f32).abs()))
        .filter(|&(k, far)| far >= STANDS_OUT && firm(tribe.customs[k]))
        .collect();
    known.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    known.into_iter().take(KNOWN).map(|(k, _)| (k, tribe.customs[k])).collect()
}

/// Share of people over 5 who hold some view well away from what most in their tribe do.
pub fn odd_ones(world: &World) -> f32 {
    let (mut odd, mut all) = (0, 0);
    for t in world.landed() {
        let grown: Vec<&Sim> = world.tribe_population(t).filter(|s| s.alive && s.age >= ages::FORAGING).collect();
        let n = grown.len().max(1) as f32;
        let mean: Customs = std::array::from_fn(|k| grown.iter().map(|s| s.norms[k]).sum::<f32>() / n);
        odd += grown.iter().filter(|s| (0..culture::COUNT).any(|k| (s.norms[k] - mean[k]).abs() >= STANDS_OUT)).count();
        all += grown.len();
    }
    odd as f32 / all.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imitation;
    use crate::sim::SimId;

    /// Two peoples side by side, all middling and just alike.
    fn world() -> World {
        let mut w = World::new(Config { imitation: true, distinct: true, founding_tribes: 2, ..Config::bare() }, 4);
        for t in 0..2 {
            w.tribes[t].customs = [0.5; culture::COUNT];
            for id in w.tribes[t].members.clone() {
                let s = w.sim_mut(id);
                (s.norms, s.bent, s.prestige, s.age) = ([0.5; culture::COUNT], [0.0; culture::COUNT], 0.0, 400);
                s.makeup.put(Gene::Conformity, 50.0);
            }
        }
        w
    }

    /// They hold land next to each other.
    fn side_by_side(w: &mut World) {
        let at = w.tribes[0].cells[0];
        let beside = w.land.neighbours(at).into_iter().next().unwrap();
        for t in 0..2 {
            for c in std::mem::take(&mut w.tribes[t].cells) {
                w.land.owner[c] = crate::land::NO_OWNER;
            }
        }
        for (t, c) in [(0, at), (1, beside)] {
            let mut tribe = std::mem::replace(&mut w.tribes[t], Tribe::new(u32::MAX, w.cfg.election));
            w.claim(&mut tribe, c);
            w.tribes[t] = tribe;
        }
    }

    fn years(w: &mut World, years: u32) {
        for _ in 0..12 * years {
            w.month += 1;
            month(w);
        }
    }

    fn gap(w: &World) -> f32 {
        (0..culture::COUNT).map(|k| (w.tribes[0].customs[k] - w.tribes[1].customs[k]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn everyone_keeps_a_mind_of_their_own() {
        let settled = |bent: f32, conformity: f32| {
            let mut w = world();
            let odd: SimId = w.tribes[0].members[1];
            w.sim_mut(odd).bent[0] = bent;
            w.sim_mut(odd).makeup.put(Gene::Conformity, conformity);
            w.activate(0);
            w.tribe.chief = None;
            for _ in 0..12 * 100 {
                w.month += 1;
                imitation::month(&mut w);
            }
            w.sim(odd).norms[0]
        };
        assert!((settled(0.2, 0.0) - 0.7).abs() < 0.01 && (settled(-0.2, 100.0) - 0.4).abs() < 0.01);
        assert_eq!(settled(0.0, 50.0), 0.5);
        // Everybody is born with some, on what people have a view of.
        let w = World::new(Config { distinct: true, ..Config::bare() }, 4);
        assert!(w.sims.iter().all(|s| s.bent[0] != 0.0 && s.bent[0].abs() <= BENT && s.bent[culture::FAITH] == 0.0));
        let w = World::new(Config::bare(), 4);
        assert!(w.sims.iter().all(|s| s.bent == [0.0; culture::COUNT]));
    }

    #[test]
    fn a_band_that_leaves_makes_a_point_of_what_they_fell_out_over() {
        let mut w = world();
        let mut band = w.tribes.remove(1);
        band.customs[0] = 0.6;
        band.customs[1] = 0.3;
        let before = band.customs;
        let from = w.tribes[0].id;
        part(&mut w, &mut band, from);
        assert!((band.customs[0] - 0.85).abs() < 1e-6 && (band.customs[1] - 0.05).abs() < 1e-6, "{:?}", band.customs);
        assert_eq!((0..culture::COUNT).filter(|&k| band.customs[k] != before[k]).count(), POINTS);
        assert!(band.members.iter().all(|&id| (w.sim(id).norms[0] - 0.75).abs() < 1e-6), "and they all mean it");
        assert_eq!(w.tribes[0].customs, [0.5; culture::COUNT], "those they left live as they did");
        let told = &w.chronicle.last().unwrap().text;
        assert!(told.contains("would not live as") && told.contains("polygyny") && told.contains("shared work"), "{told}");
        // Nobody minds without it.
        w.cfg.distinct = false;
        let same = band.customs;
        part(&mut w, &mut band, from);
        assert_eq!(band.customs, same);
    }

    #[test]
    fn neighbours_grow_apart_unless_they_are_friends() {
        let after = |relation: f32| {
            let mut w = world();
            side_by_side(&mut w);
            let (a, b) = (w.tribes[0].id, w.tribes[1].id);
            w.shift_relation(a, b, relation);
            years(&mut w, 60);
            assert!(w.tribes.iter().all(|t| t.customs[culture::FAITH] == 0.5), "nobody has a view of that here");
            gap(&w)
        };
        let (enemies, strangers, friends) = (after(-1.0), after(0.0), after(1.0));
        assert!((ENOUGH..ENOUGH + 0.1).contains(&enemies) && strangers > 0.1 && strangers <= enemies, "{enemies} {strangers}");
        assert_eq!(friends, 0.0);
    }

    #[test]
    fn a_people_is_known_for_what_others_do_not_do() {
        let mut w = world();
        assert!(known_for(&w, &w.tribes[0]).is_empty(), "they are all alike");
        w.tribes[0].customs[0] = 0.95;
        w.tribes[0].customs[1] = 0.1;
        w.tribes[0].customs[2] = 0.65;
        let known = known_for(&w, &w.tribes[0]);
        assert_eq!(in_words(known.into_iter()), "polygyny and shared work");
        assert!(known_for(&w, &w.tribes[1]).is_empty(), "who are neither here nor there");
        w.cfg.distinct = false;
        assert!(known_for(&w, &w.tribes[0]).is_empty());
        assert_eq!(in_words([(0, 0.1), (2, 0.9), (7, 0.9)].into_iter()), "monogamy, fierce war and harsh justice");
    }

    #[test]
    fn peoples_stay_apart_for_centuries() {
        let run = |distinct: bool| {
            let spreads: Vec<(f32, f32)> = (0..3)
                .map(|seed| {
                    let mut w = World::new(Config { imitation: true, distinct, founding_tribes: 4, capacity: 200.0, grid: 8, years: 120, ..Config::bare() }, seed);
                    w.run();
                    imitation::spread(&w)
                })
                .collect();
            let mean = |f: fn(&(f32, f32)) -> f32| spreads.iter().map(f).sum::<f32>() / spreads.len() as f32;
            (mean(|x| x.0), mean(|x| x.1))
        };
        let (with, without) = (run(true), run(false));
        assert!(with.1 > 1.2 * without.1 && with.0 > 1.2 * without.0 && with.1 > with.0, "{with:?} against {without:?}");
    }
}
