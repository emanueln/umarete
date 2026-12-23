//! Who people take after. Views spread by being copied, much faster than genes do.
//!
//! Everyone is born with some measure of **conformity**. Those with much of it come to
//! think as most people around them do, wherever they live. Those with little look at
//! who does best instead: whoever is held in highest regard there, and the chief above
//! others. So a view that most hold becomes the only one, one that a few great people
//! hold can take over, and a newcomer turns into a local in ten or twenty years. The young
//! are quickest to pick it all up. This comes on top of what people learn from their
//! parents and from whoever they follow (see `culture`).
//!
//! It is the same with techniques. Conformists are quicker to take up what everybody
//! does and slower with what hardly anyone does, and they try fewer things of their
//! own (see `tech`).

use crate::distinct;
use crate::camp;
use crate::culture::{self, Customs};
use crate::genes::{self, Gene};
use crate::sim::{Sim, SimId, ages};
use crate::tech::{self, Tech};
use crate::world::World;
use rand::Rng;

/// How often each people is looked at, in months.
const EVERY: u32 = 3;
/// Share of the way someone goes in that time towards what most people around them
/// hold, for the most conformist, and towards whoever does best, for the least.
const WITH_THE_MOST: f32 = 0.02;
const WITH_THE_BEST: f32 = 0.015;
/// How much quicker the young are, until this age.
const YOUNG: f32 = 2.0;
const GROWN: u32 = 25 * 12;
/// Fewest people around for there to be a majority of them.
const COMPANY: usize = 4;
/// How much of the regard for others a chief gets on top of their own.
const CHIEFLY: f32 = 1.5;
/// How much likelier the most conformist are than others to pick up what everybody
/// knows, and how much less likely to try things out for themselves.
const TAKES_UP: f32 = 0.5;
const ORIGINAL: f32 = 0.4;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// How far views moved, summed over people and customs, towards what most hold and
    /// towards whoever does best.
    pub majority: f64,
    pub model: f64,
}

/// What most of these people hold on each custom: the view in the middle.
fn most_hold(world: &World, people: &[SimId]) -> Customs {
    let mut views: Vec<f32> = Vec::with_capacity(people.len());
    std::array::from_fn(|k| {
        views.clear();
        views.extend(people.iter().map(|&id| world.sim(id).norms[k]));
        let middle = views.len() / 2;
        *views.select_nth_unstable_by(middle, f32::total_cmp).1
    })
}

/// Whoever is held in highest regard among these people.
fn model(world: &World, people: &[SimId]) -> SimId {
    let regard = |id: SimId| (1.0 + world.sim(id).prestige) * if world.tribe.chief == Some(id) { CHIEFLY } else { 1.0 };
    people.iter().copied().max_by(|&a, &b| regard(a).total_cmp(&regard(b)).then(b.cmp(&a))).expect("somebody is there")
}

/// People of the active tribe take after those they live with.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.imitation {
        return;
    }
    let old_enough: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).age >= ages::FORAGING).collect();
    world.tribe.practice = practice(world, &old_enough);
    if !(world.month + world.tribe.id).is_multiple_of(EVERY) {
        return;
    }
    let (group, camps) = camp::grouped(world, &old_enough);
    let mut there: Vec<Vec<SimId>> = vec![Vec::new(); camps.len()];
    for (&id, &g) in old_enough.iter().zip(&group) {
        there[g].push(id);
    }
    for people in there.iter().filter(|p| p.len() >= COMPANY) {
        let (most, best) = (most_hold(world, people), model(world, people));
        let example = world.sim(best).norms;
        for &id in people {
            let s = world.sim_mut(id);
            let conformity = s.makeup.of(Gene::Conformity) / 100.0;
            let quick = if s.age < GROWN { YOUNG } else { 1.0 };
            let with_most = quick * WITH_THE_MOST * conformity;
            let with_best = if id == best { 0.0 } else { quick * WITH_THE_BEST * (1.0 - conformity) };
            let (mut majority, mut model) = (0.0, 0.0);
            for k in 0..culture::COUNT {
                let own = distinct::bent(s, k);
                let aim = |others: f32| if own == 0.0 { others } else { (others + own).clamp(0.0, 1.0) };
                let (a, b) = (with_most * (aim(most[k]) - s.norms[k]), with_best * (aim(example[k]) - s.norms[k]));
                s.norms[k] += a + b;
                majority += a.abs();
                model += b.abs();
            }
            world.stats.imitation.majority += majority as f64;
            world.stats.imitation.model += model as f64;
        }
    }
}

/// Share of the grown-ups who know each technique.
fn practice(world: &World, people: &[SimId]) -> [f32; Tech::COUNT] {
    let mut known = [0.0; Tech::COUNT];
    let mut n = 0.0f32;
    for s in people.iter().map(|&id| world.sim(id)).filter(|s| s.is_adult()) {
        n += 1.0;
        for t in Tech::ALL {
            known[t as usize] += tech::knows(s.knows, t) as u32 as f32;
        }
    }
    known.map(|k| k / n.max(1.0))
}

/// How much likelier than others someone is to pick up a technique they are shown.
pub(crate) fn takes_up(world: &World, learner: SimId, t: Tech) -> f64 {
    let s = world.sim(learner);
    if !world.cfg.imitation || s.tribe != world.tribe.id {
        return 1.0;
    }
    let leans = 2.0 * s.makeup.of(Gene::Conformity) / 100.0 - 1.0;
    (1.0 + TAKES_UP * leans * (2.0 * world.tribe.practice[t as usize] - 1.0)) as f64
}

/// How much likelier than others someone is to try something out for themselves.
pub(crate) fn original(world: &World, s: &Sim) -> f64 {
    if !world.cfg.imitation {
        return 1.0;
    }
    (1.0 - ORIGINAL * (s.makeup.of(Gene::Conformity) - genes::MIDDLING) / 100.0) as f64
}

/// Founders have any measure of it.
pub(crate) fn found(world: &mut World, members: &[SimId]) {
    if !world.cfg.imitation {
        return;
    }
    for &id in members {
        let target = world.imitation_rng.gen_range(1.0..=100.0);
        genes::found(world, id, Gene::Conformity, target);
    }
}

/// How far apart views are: between two people of one tribe, and between what two
/// tribes hold on average, by custom that anyone holds. Both weighted by people.
pub fn spread(world: &World) -> (f32, f32) {
    let mut within = 0.0f64;
    let mut all = 0.0f64;
    let mut whole = [0.0f64; culture::COUNT];
    let mut means: Vec<([f64; culture::COUNT], f64)> = Vec::new();
    for t in world.landed() {
        let people: Vec<&Sim> = world.tribe_population(t).filter(|s| s.is_adult()).collect();
        let n = people.len() as f64;
        if n < 2.0 {
            continue;
        }
        let mean: [f64; culture::COUNT] = std::array::from_fn(|k| people.iter().map(|s| s.norms[k] as f64).sum::<f64>() / n);
        for s in &people {
            within += (0..culture::COUNT).map(|k| (s.norms[k] as f64 - mean[k]).powi(2)).sum::<f64>();
        }
        whole.iter_mut().zip(mean).for_each(|(w, m)| *w += n * m);
        means.push((mean, n));
        all += n;
    }
    if all == 0.0 {
        return (0.0, 0.0);
    }
    let whole = whole.map(|w| w / all);
    let between = means.iter().map(|(mean, n)| n * (0..culture::COUNT).map(|k| (mean[k] - whole[k]).powi(2)).sum::<f64>()).sum::<f64>();
    let per = all * culture::COUNT as f64;
    ((within / per).sqrt() as f32, (between / per).sqrt() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// The only tribe, which is the active one, all middling.
    fn world() -> (World, Vec<SimId>) {
        let mut w = World::new(Config { imitation: true, ..Config::bare() }, 4);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.norms, s.prestige, s.age) = ([0.2; culture::COUNT], 0.0, 400);
            s.makeup.put(Gene::Conformity, 50.0);
        }
        w.activate(0);
        w.tribe.chief = None;
        (w, m)
    }

    fn years(w: &mut World, years: u32) {
        for _ in 0..12 * years {
            w.month += 1;
            month(w);
        }
    }

    #[test]
    fn conformists_come_to_think_as_most_do_and_others_as_the_best_do() {
        let (mut w, m) = world();
        let (follower, freethinker, best) = (m[0], m[1], m[2]);
        for &id in &m[..3] {
            w.sim_mut(id).norms = [0.8; culture::COUNT];
        }
        for &id in &m {
            w.sim_mut(id).makeup.put(Gene::Conformity, 100.0);
        }
        w.sim_mut(freethinker).makeup.put(Gene::Conformity, 0.0);
        w.sim_mut(freethinker).norms = [0.2; culture::COUNT];
        w.sim_mut(best).makeup.put(Gene::Conformity, 0.0);
        w.sim_mut(best).prestige = 20.0;
        years(&mut w, 25);
        let holds = |id: SimId| w.sim(id).norms[0];
        assert!(holds(follower) < 0.3, "thinks like the others by now: {}", holds(follower));
        assert!(holds(freethinker) > 0.6, "thinks like the best of them: {}", holds(freethinker));
        assert_eq!(holds(best), 0.8, "who has nobody to look up to");
        assert!(w.stats.imitation.majority > 0.0 && w.stats.imitation.model > 0.0);
        // Nothing of it without it.
        let (mut w, m) = world();
        w.cfg.imitation = false;
        w.sim_mut(m[0]).norms = [0.8; culture::COUNT];
        years(&mut w, 10);
        assert_eq!(w.sim(m[0]).norms, [0.8; culture::COUNT]);
    }

    #[test]
    fn a_view_takes_over_well_within_a_lifetime() {
        // Twelve of twenty hold it: more than half, so in time so does everyone.
        let share = |conformity: f32, after: u32| {
            let (mut w, m) = world();
            for (i, &id) in m.iter().enumerate() {
                w.sim_mut(id).makeup.put(Gene::Conformity, conformity);
                w.sim_mut(id).norms = [if i < 12 { 0.9 } else { 0.1 }; culture::COUNT];
            }
            // The one they look up to is of the few.
            w.sim_mut(m[19]).prestige = 10.0;
            years(&mut w, after);
            m.iter().filter(|&&id| w.sim(id).norms[0] > 0.5).count()
        };
        assert_eq!((share(100.0, 0), share(100.0, 30)), (12, 20));
        assert_eq!(share(0.0, 30), 0, "the few win where people look up instead of around");
    }

    #[test]
    fn the_young_and_newcomers_pick_things_up_and_a_few_people_are_no_majority() {
        let (mut w, m) = world();
        for &id in &m[..2] {
            w.sim_mut(id).norms = [0.8; culture::COUNT];
        }
        w.sim_mut(m[0]).age = ages::ADULT;
        years(&mut w, 2);
        assert!(w.sim(m[0]).norms[0] < w.sim(m[1]).norms[0] && w.sim(m[1]).norms[0] < 0.78);
        let (mut w, m) = world();
        w.tribe.members.truncate(COMPANY - 1);
        w.sim_mut(m[0]).norms = [0.8; culture::COUNT];
        years(&mut w, 2);
        assert_eq!(w.sim(m[0]).norms[0], 0.8);
    }

    #[test]
    fn conformists_learn_what_all_know_and_try_out_less() {
        let (mut w, m) = world();
        for &id in &m {
            w.sim_mut(id).knows = tech::with(&[Tech::Cordage]);
        }
        w.sim_mut(m[2]).knows = tech::with(&[Tech::Cordage, Tech::Cultivation]);
        w.sim_mut(m[0]).makeup.put(Gene::Conformity, 100.0);
        w.sim_mut(m[1]).makeup.put(Gene::Conformity, 0.0);
        w.sims.iter_mut().for_each(|s| s.tribe = w.tribe.id);
        years(&mut w, 1);
        let (c, f) = (m[0], m[1]);
        assert!(takes_up(&w, c, Tech::Cordage) > 1.4 && takes_up(&w, f, Tech::Cordage) < 0.6);
        assert!(takes_up(&w, c, Tech::Cultivation) < 0.6 && takes_up(&w, f, Tech::Cultivation) > 1.4);
        assert!(original(&w, w.sim(c)) < 0.85 && original(&w, w.sim(f)) > 1.15);
        w.cfg.imitation = false;
        assert_eq!((takes_up(&w, c, Tech::Cordage), original(&w, w.sim(c))), (1.0, 1.0));
    }

    #[test]
    fn peoples_grow_alike_within_and_stay_apart_from_each_other() {
        let run = |imitation: bool| {
            let runs = 6;
            let all: Vec<(f32, f32)> = (0..runs)
                .map(|seed| {
                    let mut w = World::new(Config { imitation, founding_tribes: 4, capacity: 200.0, grid: 8, years: 60, ..Config::bare() }, seed);
                    w.run();
                    spread(&w)
                })
                .collect();
            let mean = |f: fn(&(f32, f32)) -> f32| all.iter().map(f).sum::<f32>() / runs as f32;
            (mean(|x| x.0), mean(|x| x.1))
        };
        let (with, without) = (run(true), run(false));
        assert!(with.0 < 0.8 * without.0 && with.1 > with.0, "{with:?} against {without:?}");
    }
}
