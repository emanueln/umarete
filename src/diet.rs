//! What people eat, not just how much: meat, fish and milk are rich in protein
//! and fat, plants less so, and grain hardly at all.
//!
//! People who live on poor food for years get by, but grow up small, carry
//! less fat into a famine, and die sooner; small children die of it most. How much that counts when a
//! household chooses what to do with its time is a matter of taste: a custom,
//! learned from parents like any other (`culture::RICH_FOOD`). Those who value
//! good food hunt and herd where others would gather and sow. The hungry
//! take what fills them.

use crate::belief;
use crate::camp;
use crate::culture;
use crate::herds;
use crate::rest;
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::wild;
use crate::world::World;
use rand::Rng;
use std::collections::BTreeMap;

/// Where food comes from.
pub const SOURCES: usize = 5;
pub const GAME: usize = 0;
pub const PLANTS: usize = 1;
pub const WILD_GRAIN: usize = 2;
pub const CROPS: usize = 3;
pub const HERDS: usize = 4;
/// Protein and fat in each, next to meat.
const RICHNESS: [f32; SOURCES] = [1.0, 0.35, 0.15, 0.15, 1.0];
/// Richness of a diet that wants for nothing. More does no further good.
pub const ENOUGH: f32 = 0.5;
/// Months a diet takes to show in the body.
const MEMORY: f32 = 24.0;
/// How much a full taste for good food sways what a food is worth.
const SWAY: f32 = 0.6;
/// What a diet with nothing good in it would cost: added to the risk of dying of
/// age or in childbirth, and taken off the food debt people survive.
const FRAILTY: f64 = 1.0;
const LEANNESS: f32 = 0.3;
/// Monthly chance that a child under 5 dies of what such a diet leaves them open to.
const WEAKLING_DEATHS: f32 = 0.01;
const SMALL_CHILD: u32 = ages::BIRTH + 60;
/// And for those who grew up on it: strength in a fight, and food they need.
const STUNTING: f32 = 0.3;
const SMALLNESS: f32 = 0.15;
/// Share of a household's food that makes it one of farmers or herders.
const LIVELIHOOD: f32 = 1.0 / 3.0;

pub const WAYS: usize = 4;
pub const WAY_NAMES: [&str; WAYS] = ["hunters", "gatherers", "farmers", "herders"];

/// How people of one way of life fared, summed over months.
#[derive(Clone, Copy, Debug, Default)]
pub struct Way {
    pub months: f64,
    pub adult_months: f64,
    pub child_months: f64,
    /// Months lived by women who could bear children, and births.
    pub fertile_months: f64,
    pub births: u32,
    /// Food in network stores, granaries, on the hoof and in the body.
    pub store: f64,
    pub grain: f64,
    pub hoof: f64,
    pub body: f64,
    pub ate: f64,
    pub hungry: f64,
    pub nourished: f64,
    /// Of adults.
    pub stature: f64,
    pub adult_deaths: u32,
    pub child_deaths: u32,
    /// Times someone fell ill, and died of it.
    pub ill: u32,
    pub sick_deaths: u32,
}

impl Way {
    pub fn add(&mut self, o: &Way) {
        for (a, b) in [
            (&mut self.months, o.months),
            (&mut self.adult_months, o.adult_months),
            (&mut self.child_months, o.child_months),
            (&mut self.fertile_months, o.fertile_months),
            (&mut self.store, o.store),
            (&mut self.grain, o.grain),
            (&mut self.hoof, o.hoof),
            (&mut self.body, o.body),
            (&mut self.ate, o.ate),
            (&mut self.hungry, o.hungry),
            (&mut self.nourished, o.nourished),
            (&mut self.stature, o.stature),
        ] {
            *a += b;
        }
        self.births += o.births;
        self.adult_deaths += o.adult_deaths;
        self.child_deaths += o.child_deaths;
        self.ill += o.ill;
        self.sick_deaths += o.sick_deaths;
    }
}

/// How well a diet keeps someone, 0 to 1.
pub fn nourished(diet: f32) -> f32 {
    (diet / ENOUGH).min(1.0)
}

pub fn frailty(s: &Sim) -> f64 {
    1.0 + FRAILTY * (1.0 - nourished(s.diet) as f64)
}

pub fn fat(s: &Sim) -> f32 {
    1.0 - LEANNESS * (1.0 - nourished(s.diet))
}

pub fn build(s: &Sim) -> f32 {
    1.0 - STUNTING * (1.0 - s.stature)
}

pub fn appetite(s: &Sim) -> f32 {
    1.0 - SMALLNESS * (1.0 - s.stature)
}

/// Food by source from wild food by source.
pub fn from_wild(food: [f32; wild::SOURCES]) -> [f32; SOURCES] {
    let mut haul = [0.0; SOURCES];
    haul[GAME] = food[wild::BIG] + food[wild::SMALL];
    haul[PLANTS] = food[wild::PLANTS];
    haul
}

fn richness(haul: &[f32; SOURCES]) -> Option<f32> {
    let total: f32 = haul.iter().sum();
    (total > 1e-6).then(|| haul.iter().zip(RICHNESS).map(|(h, r)| h * r).sum::<f32>() / total)
}

/// How much someone cares what they eat, 0 to 1: their own view and the
/// custom around them alike. The hungry can't afford to.
pub fn taste(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let held = (s.norms[culture::RICH_FOOD] + world.tribe.customs[culture::RICH_FOOD]) / 2.0;
    held * (1.0 - s.starvation.clamp(0.0, 1.0))
}

/// What food of some richness is worth to someone, next to its amount.
fn worth(taste: f32, richness: f32) -> f32 {
    1.0 + SWAY * taste * (richness / ENOUGH - 1.0)
}

/// What each wild source is worth to someone.
pub fn wild_worth(taste: f32) -> [f32; wild::SOURCES] {
    let mut worths = [worth(taste, RICHNESS[GAME]); wild::SOURCES];
    worths[wild::PLANTS] = worth(taste, RICHNESS[PLANTS]);
    worths
}

/// The same, by someone's own taste. Nobody craves what their faith forbids.
pub fn wild_wants(world: &World, id: SimId) -> [f32; wild::SOURCES] {
    let mut worths = wild_worth(taste(world, id));
    if let Some(k) = belief::forbids(world, world.sim(id)) {
        worths[k] = worths[k].min(1.0);
    }
    worths
}

/// What food from a source is worth to a household, next to as much of what
/// foraging brings it.
pub fn next_to_foraging(world: &World, adults: &[SimId], source: usize) -> f32 {
    if !world.cfg.nutrition {
        return 1.0;
    }
    let sum = |f: &dyn Fn(f32, &Sim) -> f32| adults.iter().map(|&a| f(taste(world, a), world.sim(a))).sum::<f32>();
    sum(&|t, _| worth(t, RICHNESS[source])) / sum(&|t, s| worth(t, s.wild_fare)).max(0.1)
}

/// Remember how rich the food someone forages is, as a running average of a year.
pub fn note_wild(s: &mut Sim, haul: &[f32; SOURCES]) {
    if let Some(r) = richness(haul) {
        s.wild_fare += (r - s.wild_fare) / 12.0;
    }
}

#[derive(Default)]
struct Table {
    head: SimId,
    need: f32,
    people: f32,
    haul: [f32; SOURCES],
    hoof: f32,
    grain: f32,
}

/// This month's meals, once everyone has eaten: those who share food eat alike, first what came in
/// and then what is in store. `hauls` is what each member brought home.
/// Stores remember how rich they are; food that changes hands otherwise
/// (stolen, given or taken as tribute) counts as what is there already.
pub fn meals(world: &mut World, members: &[SimId], needs: &[f32], hauls: &[[f32; SOURCES]]) {
    let mut sorted = members.to_vec();
    sorted.sort_unstable();
    let keys: Vec<SimId> = members.iter().map(|&id| rest::sharers(world, &sorted, id)).collect();
    let mut tables: BTreeMap<SimId, Table> = Default::default();
    // People eating from each store.
    let mut stores: BTreeMap<SimId, f32> = Default::default();
    let heads: Vec<SimId> = keys.iter().map(|&k| Some(camp::leader_of(world, k)).filter(|l| sorted.binary_search(l).is_ok()).unwrap_or(k)).collect();
    for i in 0..members.len() {
        let s = world.sim(members[i]);
        let t = tables.entry(keys[i]).or_default();
        t.head = heads[i];
        t.need += needs[i];
        t.people += 1.0;
        t.hoof += herds::meat(&s.herd);
        t.grain += s.grain;
        t.haul.iter_mut().zip(hauls[i]).for_each(|(a, b)| *a += b);
        *stores.entry(heads[i]).or_default() += 1.0;
    }
    // Richness of each table's meals.
    let mut meals: BTreeMap<SimId, Option<f32>> = Default::default();
    for (&key, t) in &tables {
        let made: f32 = t.haul.iter().sum();
        let fresh = made.min(t.need);
        let quality = richness(&t.haul);
        let h = world.sim_mut(t.head);
        let stored = (t.need - fresh).min(h.store);
        let eaten = fresh + stored;
        meals.insert(key, (eaten > 1e-6).then(|| (fresh * quality.unwrap_or(0.0) + stored * h.store_fare) / eaten));
        if let Some(q) = quality.filter(|_| made > fresh) {
            let more = made - fresh;
            let before = (h.store - more).max(0.0);
            h.store_fare = (before * h.store_fare + more * q) / (before + more);
        }
    }
    for (i, &id) in members.iter().enumerate() {
        if !world.sim(id).alive {
            continue;
        }
        let t = &tables[&keys[i]];
        let store = world.sim(heads[i]).store / stores[&heads[i]];
        let total: f32 = t.haul.iter().sum();
        let s = world.sim_mut(id);
        if let Some(q) = meals[&keys[i]] {
            s.diet += (q - s.diet) / MEMORY;
        }
        if !s.is_adult() {
            s.stature += (nourished(s.diet) - s.stature) / s.age.max(1) as f32;
        }
        if total > 1e-6 {
            s.sources.iter_mut().zip(t.haul).for_each(|(a, h)| *a += (h / total - *a) / 12.0);
        }
        s.way = way(&s.sources) as u8;
        let s = world.sim(id);
        let (adult, hungry) = (s.is_adult(), s.starvation > 0.0);
        let sums = Way {
            months: 1.0,
            adult_months: adult as u8 as f64,
            child_months: !adult as u8 as f64,
            fertile_months: (adult && s.is_female() && s.age < ages::MENOPAUSE) as u8 as f64,
            store: store as f64,
            grain: (t.grain / t.people) as f64,
            hoof: (t.hoof / t.people) as f64,
            body: (-s.starvation).max(0.0) as f64,
            ate: s.ate as f64,
            hungry: hungry as u8 as f64,
            nourished: nourished(s.diet) as f64,
            stature: if adult { s.stature as f64 } else { 0.0 },
            ..Way::default()
        };
        let w = s.way as usize;
        world.stats.ways[w].add(&sums);
        let s = world.sim(id);
        let risk = WEAKLING_DEATHS * (1.0 - nourished(s.diet));
        if s.age < SMALL_CHILD && risk > 0.0 && world.diet_rng.gen_bool(risk as f64) {
            world.kill(id, DeathCause::PoorFood);
        }
    }
}

/// The way of life that food from these sources makes.
fn way(sources: &[f32; SOURCES]) -> usize {
    let settled = sources[CROPS].max(sources[HERDS]);
    if settled >= LIVELIHOOD {
        if sources[CROPS] >= sources[HERDS] { 2 } else { 3 }
    } else {
        (sources[GAME] <= sources[PLANTS] + sources[WILD_GRAIN]) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genes::Trait;
    use crate::politics::ElectionMethod;
    use crate::world::Config;

    fn world() -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 4,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            depletion: true,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: false,
            husbandry: true,
            nutrition: true,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            urbanisation: false,
            advanced_tech: false,
            warbands: false,
            bondage: false,
            castes: false,
            tongues: false,
            trade: false,
            bandits: false,
        };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    /// Months of living off one source.
    fn live_off(w: &mut World, m: &[SimId], source: usize, months: usize) {
        let mut haul = [0.0; SOURCES];
        haul[source] = 1.0;
        for _ in 0..months {
            meals(w, m, &vec![1.0; m.len()], &vec![haul; m.len()]);
        }
    }

    #[test]
    fn years_on_grain_wear_people_down_and_meat_does_not() {
        let (mut w, m) = world();
        let body = |w: &World| (w.sim(m[0]).childbirth_risk(), w.sim(m[0]).starvation_limit());
        let before = body(&w);
        live_off(&mut w, &m, GAME, 120);
        assert_eq!(body(&w), before);
        live_off(&mut w, &m, CROPS, 3);
        assert_eq!(body(&w), before, "a season of it does no harm");
        live_off(&mut w, &m, CROPS, 120);
        let after = body(&w);
        assert!(after.0 > 1.5 * before.0 && after.1 < 0.85 * before.1);
        assert_eq!(WAY_NAMES[w.sim(m[0]).way as usize], "farmers");
        assert_eq!(w.sim(m[0]).stature, 1.0, "adults don't shrink");
    }

    #[test]
    fn children_raised_on_grain_grow_up_small() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).age = ages::BIRTH + 24;
        w.sim_mut(m[1]).age = ages::BIRTH + 24;
        let grow = |w: &mut World, id: SimId, source: usize| {
            while !w.sim(id).is_adult() {
                live_off(w, &[id], source, 1);
                w.sim_mut(id).age += 1;
            }
            w.sim(id).stature
        };
        let (meat, grain) = (grow(&mut w, m[0], HERDS), grow(&mut w, m[1], CROPS));
        assert!(meat > 0.99 && grain < 0.6, "{meat} {grain}");
        assert!(w.sim(m[1]).combat_power() < 0.9 * w.sim(m[0]).combat_power());
        assert!(w.sim(m[1]).metabolism() < w.sim(m[0]).metabolism(), "but they need less");
    }

    #[test]
    fn small_children_die_of_poor_food_and_older_ones_do_not() {
        let survive = |source: usize, age: u32| {
            let (mut w, m) = world();
            (0..200)
                .filter(|_| {
                    let s = w.sim_mut(m[0]);
                    (s.alive, s.age, s.diet) = (true, age, RICHNESS[source]);
                    live_off(&mut w, &m[..1], source, 24);
                    w.sim(m[0]).alive
                })
                .count()
        };
        assert_eq!(survive(HERDS, ages::BIRTH + 6), 200);
        let on_grain = survive(CROPS, ages::BIRTH + 6);
        assert!((140..190).contains(&on_grain), "{on_grain}");
        assert_eq!(survive(CROPS, SMALL_CHILD), 200);
    }

    #[test]
    fn stores_remember_what_they_hold() {
        let (mut w, m) = world();
        // A lone hunter's store fills up with meat, then feeds them.
        w.sim_mut(m[0]).store = 9.0;
        w.sim_mut(m[0]).store_fare = 0.0;
        let mut haul = [0.0; SOURCES];
        haul[GAME] = 10.0;
        meals(&mut w, &m[..1], &[1.0], &[haul]);
        assert!((w.sim(m[0]).store_fare - 1.0).abs() < 1e-5, "all of it came in this month");
        w.sim_mut(m[0]).diet = 0.2;
        meals(&mut w, &m[..1], &[1.0], &[[0.0; SOURCES]]);
        assert!((w.sim(m[0]).diet - (0.2 + 0.8 / MEMORY)).abs() < 1e-5);
    }

    #[test]
    fn taste_draws_people_to_meat_unless_they_are_hungry() {
        let (mut w, m) = world();
        w.tribe.customs[culture::RICH_FOOD] = 1.0;
        w.sim_mut(m[0]).norms[culture::RICH_FOOD] = 1.0;
        w.sim_mut(m[1]).norms[culture::RICH_FOOD] = 0.0;
        assert_eq!((taste(&w, m[0]), taste(&w, m[1])), (1.0, 0.5));
        let game = |w: &World| {
            let e = wild::efforts_by_source(w, &m[..1]);
            e[wild::BIG] / e.iter().sum::<f32>()
        };
        let choosy = game(&w);
        assert!(next_to_foraging(&w, &m[..1], CROPS) < 0.7 && next_to_foraging(&w, &m[..1], HERDS) > 1.3);
        w.sim_mut(m[0]).starvation = 1.0;
        assert!(game(&w) < choosy);
        assert_eq!(next_to_foraging(&w, &m[..1], CROPS), 1.0);
    }

    #[test]
    fn a_way_of_life_is_where_the_food_comes_from() {
        let name = |s: [f32; SOURCES]| WAY_NAMES[way(&s)];
        assert_eq!(name([0.6, 0.4, 0.0, 0.0, 0.0]), "hunters");
        assert_eq!(name([0.4, 0.4, 0.2, 0.0, 0.0]), "gatherers");
        assert_eq!(name([0.3, 0.3, 0.0, 0.4, 0.0]), "farmers");
        assert_eq!(name([0.0, 0.2, 0.0, 0.35, 0.45]), "herders");
    }
}
