//! What people's guts are made for: starch, and beer. Milk has a gene of its own
//! (see `herds` and `genes::digests_milk`).
//!
//! People who have lived on grain for a long time get more out of it: they need less
//! of it, and it keeps them better. The first
//! founders get little, as foragers do, and some peoples less than others. What it
//! takes to digest starch is wasted on those who eat hardly any, so it only spreads
//! where people live by their fields.
//!
//! Beer feeds those who take it well, and makes the others ill when they overdo it.
//! But those who take it well drink more of it, and come to need it sooner.

use crate::diet;
use crate::disease;
use crate::genes::{self, Gene};
use crate::sim::{DeathCause, Sim, SimId};
use crate::world::World;
use rand::Rng;

/// The way of life of those who live by their fields, by its place in
/// `diet::WAY_NAMES`.
pub(crate) const FARMERS: u8 = 2;

/// What founders come out at: between these from one people to the next, and this far
/// apart within one.
const STARCH: (f32, f32) = (15.0, 45.0);
const TOLERANCE: (f32, f32) = (10.0, 50.0);
const DIFFER: f32 = 25.0;
/// What founders get out of starch on average, against which the rest is measured.
const USUAL: f32 = 0.3;
/// How much more the best get out of a diet of nothing but starch than those who get
/// least, and what being made for it costs whatever they eat.
const GAIN: f32 = 0.12;
const COST: f32 = 0.04;
/// How much richer such a diet is to the best than to those who get least (see
/// `diet`).
const RICHER: f32 = 0.45;
/// How much likelier small children who get little out of it are to die of a diet of
/// nothing else, for all that others get.
const WEAKLINGS: f32 = 1.5;
/// Share of starch in plants people gather, next to grain.
const TUBERS: f32 = 0.2;

/// What beer feeds those who take it worst and best, next to others.
const FEEDS: (f32, f32) = (0.4, 1.6);
/// How much faster it becomes a habit for those who take it best than for those who
/// take it worst.
const HABIT: (f32, f32) = (0.6, 1.2);
/// Chance that an evening makes those ill who take it worst, how much likelier it is
/// for those who can't stay away, and share of middling adults it kills.
const QUEASY: f32 = 0.06;
const OVERDOES: f32 = 4.0;
const FATAL: f32 = 0.004;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Food people did without because they got more out of starch than founders do,
    /// less what being made for it cost.
    pub starch: f64,
    /// Times someone was ill after an evening's drinking, and died of it.
    pub ill: u32,
    pub died: u32,
}

fn between((low, high): (f32, f32), share: f32) -> f32 {
    low + (high - low) * share
}

/// What someone gets out of starch, 0 to 1: every bit more of what it takes brings
/// less than the one before.
fn gets_out(made_for: f32) -> f32 {
    made_for * (2.0 - made_for)
}

/// Share of someone's food that is starch, over about a year.
fn starchy(s: &Sim) -> f32 {
    (s.sources[diet::CROPS] + s.sources[diet::WILD_GRAIN] + TUBERS * s.sources[diet::PLANTS]).min(1.0)
}

/// How much of what others need to eat someone gets by on, for how they digest it.
pub fn appetite(world: &World, s: &Sim) -> f32 {
    if !world.cfg.dietary_genes {
        return 1.0;
    }
    let made_for = s.makeup.of(Gene::Starch) / 100.0;
    1.0 + COST * (made_for - USUAL) - GAIN * starchy(s) * (gets_out(made_for) - gets_out(USUAL))
}

/// How much richer than to others someone's diet is to them, for what they get out of
/// the starch in it.
pub fn richer(world: &World, s: &Sim) -> f32 {
    if !world.cfg.dietary_genes {
        return 0.0;
    }
    RICHER * starchy(s) * (gets_out(s.makeup.of(Gene::Starch) / 100.0) - gets_out(USUAL))
}

/// How much likelier than others a small child is to die of what it is fed.
pub fn weakly(world: &World, s: &Sim) -> f32 {
    if !world.cfg.dietary_genes {
        return 1.0;
    }
    (1.0 - WEAKLINGS * starchy(s) * (gets_out(s.makeup.of(Gene::Starch) / 100.0) - gets_out(USUAL))).max(0.0)
}

/// How much an evening's beer feeds someone, next to others, and how fast it becomes
/// a habit.
pub fn beer(world: &World, s: &Sim) -> (f32, f32) {
    if !world.cfg.dietary_genes {
        return (1.0, 1.0);
    }
    let takes = s.makeup.of(Gene::Tolerance) / 100.0;
    (between(FEEDS, takes), between(HABIT, takes))
}

/// The morning after. Those who don't take it well may fall ill, the sooner the more
/// they drink.
pub(crate) fn morning_after(world: &mut World, id: SimId) {
    if !world.cfg.dietary_genes || !world.sim(id).alive {
        return;
    }
    let s = world.sim(id);
    let badly = 1.0 - s.makeup.of(Gene::Tolerance) / 100.0;
    let chance = QUEASY * badly.powi(3) * (1.0 + OVERDOES * s.thirst);
    if !world.digestion_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return;
    }
    world.stats.digestion.ill += 1;
    if world.cfg.disease {
        let died = disease::fall_ill(world, id, FATAL * badly, DeathCause::Sickness);
        world.stats.digestion.died += died as u32;
    }
}

/// Founders of a people are much alike in both, and get little out of either.
pub(crate) fn found(world: &mut World, members: &[SimId]) {
    if !world.cfg.dietary_genes {
        return;
    }
    for (gene, range) in [(Gene::Starch, STARCH), (Gene::Tolerance, TOLERANCE)] {
        let people = world.digestion_rng.gen_range(range.0..=range.1);
        for &id in members {
            let target = people + world.digestion_rng.gen_range(-DIFFER..=DIFFER);
            genes::found(world, id, gene, target);
        }
    }
}

/// Count what people of the active tribe save by it this month.
pub(crate) fn tally(world: &mut World, members: &[SimId], needs: &[f32]) {
    if world.cfg.dietary_genes {
        for (&id, need) in members.iter().zip(needs) {
            let by = appetite(world, world.sim(id));
            world.stats.digestion.starch += (need * (1.0 / by - 1.0)) as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food;
    use crate::world::Config;

    fn world(cfg: Config) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { dietary_genes: true, nutrition: true, ..cfg }, 4);
        let m = w.tribes[0].members.clone();
        w.activate(0);
        (w, m)
    }

    fn eats(w: &mut World, id: SimId, source: usize, starch: f32) -> f32 {
        let s = w.sim_mut(id);
        s.sources = [0.0; diet::SOURCES];
        s.sources[source] = 1.0;
        s.makeup.put(Gene::Starch, starch);
        appetite(w, w.sim(id))
    }

    #[test]
    fn those_made_for_starch_live_on_less_grain() {
        let (mut w, m) = world(Config::bare());
        let id = m[0];
        let usual = 100.0 * USUAL;
        for source in 0..diet::SOURCES {
            assert!((eats(&mut w, id, source, usual) - 1.0).abs() < 1e-6, "founders eat as ever");
        }
        for grain in [diet::CROPS, diet::WILD_GRAIN] {
            assert!(eats(&mut w, id, grain, 80.0) < 0.98 && eats(&mut w, id, grain, 5.0) > 1.03);
        }
        assert!(eats(&mut w, id, diet::GAME, 80.0) > 1.01, "and it is wasted on hunters");
        // More of it brings less and less, so the most is not the best even for farmers.
        assert!(eats(&mut w, id, diet::CROPS, 80.0) < eats(&mut w, id, diet::CROPS, 100.0));
        let need = |w: &mut World, starch| {
            eats(w, id, diet::CROPS, starch);
            food::need(w, id)
        };
        let (made, not) = (need(&mut w, 80.0), need(&mut w, 5.0));
        assert!(made < 0.95 * not);
        let kept = |w: &mut World, starch| {
            eats(w, id, diet::CROPS, starch);
            richer(w, w.sim(id))
        };
        assert!(kept(&mut w, 80.0) > 0.05 && kept(&mut w, 5.0) < -0.05, "and grain keeps them better");
        w.cfg.dietary_genes = false;
        assert_eq!(need(&mut w, 80.0), need(&mut w, 5.0));
    }

    #[test]
    fn beer_feeds_those_who_take_it_well_and_makes_the_others_ill() {
        let (mut w, m) = world(Config { disease: true, ..Config::bare() });
        let mut ill = |takes: f32, thirst: f32| {
            w.sim_mut(m[0]).makeup.put(Gene::Tolerance, takes);
            w.sim_mut(m[0]).thirst = thirst;
            let before = w.stats.digestion.ill;
            for _ in 0..2000 {
                (w.sim_mut(m[0]).alive, w.sim_mut(m[0]).starvation) = (true, -1.0);
                morning_after(&mut w, m[0]);
            }
            (w.stats.digestion.ill - before, beer(&w, w.sim(m[0])))
        };
        let (well, badly, worse) = (ill(90.0, 0.0), ill(10.0, 0.0), ill(10.0, 1.0));
        assert!(well.0 < 5 && badly.0 > 40 && worse.0 > 3 * badly.0, "{well:?} {badly:?} {worse:?}");
        assert!(well.1.0 > 2.0 * badly.1.0, "it feeds them more");
        assert!(well.1.1 > badly.1.1, "and they come to need it sooner");
    }

    #[test]
    fn founders_of_a_people_are_much_alike() {
        let (w, _) = world(Config { founding_tribes: 1, ..Config::bare() });
        for gene in [Gene::Starch, Gene::Tolerance] {
            let all: Vec<f32> = w.sims.iter().map(|s| s.makeup.of(gene)).collect();
            let mean = all.iter().sum::<f32>() / all.len() as f32;
            assert!((5.0..60.0).contains(&mean), "{mean}");
            assert!(all.iter().all(|v| (v - mean).abs() < 40.0));
        }
    }

    #[test]
    fn children_made_for_starch_live_longer_among_farmers_only() {
        // How much better made for it those who grew up are than all who were born.
        let favoured = |farming: bool| {
            let (mut sum, mut worlds) = (0.0, 0.0);
            for seed in 0..10 {
                let cfg = Config { dietary_genes: true, nutrition: true, depletion: true, farming, farming_tribes: farming as u32, capacity: 150.0, years: 200, ..Config::bare() };
                let mut w = World::new(cfg, seed);
                w.run();
                let born = || w.sims.iter().filter(|s| s.mother.is_some() && s.is_born() && (!s.alive || s.is_adult()));
                sum += genes::mean(born().filter(|s| s.is_adult()), Gene::Starch) - genes::mean(born(), Gene::Starch);
                worlds += 1.0;
            }
            sum / worlds
        };
        let (farmers, foragers) = (favoured(true), favoured(false));
        assert!(farmers > 0.15 && farmers > foragers + 0.2, "{farmers} against {foragers}");
    }
}
