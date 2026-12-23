//! Warm and cold country, and people made for one or the other.
//!
//! It is colder in the north of the map and up in the mountains, and warmer in the
//! south. People differ in how far their bodies are made for the cold, or for the
//! heat, and where it is much colder or hotter than suits them they burn more food,
//! have fewer children, and are likelier to die of sickness.
//! Children lose heat faster than grown-ups, so they cost more to raise in cold
//! country whatever they are made for. The founders of a people are made for the
//! country they start in, and what their descendants are made for is up to
//! selection.

use crate::genes::{Makeup, Polygene, MIDDLING};
use crate::land::{Land, SEASONS, Terrain};
use crate::physique;
use crate::sim::{Sim, SimId, ages, base_hunger};
use crate::tech::{self, Artifact};
use crate::world::{Tribe, World};
use rand::Rng;

/// How warm it is over the year in the middle of the map, in degrees, and how much
/// colder and warmer its northern and southern ends are.
pub const MILD: f32 = 14.0;
const LATITUDE: f32 = 8.0;
/// How far one parcel differs from its neighbours, before smoothing.
const LOCAL: f32 = 4.0;
/// What the ground makes of it: high ground is colder, deserts are hot, and the sea
/// keeps a coast from the worst of either.
const MOUNTAIN: f32 = -6.0;
const HILLS: f32 = -2.0;
const DESERT: f32 = 4.0;
const BY_THE_SEA: f32 = 0.75;
/// How much further the seasons swing for every degree colder it is.
const SWING: f32 = 0.03;

/// What suits those most made for the heat, and those most made for the cold.
const HOTTEST: f32 = 26.0;
const COLDEST: f32 = 2.0;
/// How far founders differ from what their country calls for.
const FOUNDERS_DIFFER: f32 = 25.0;
/// Degrees off from what suits them that people don't feel, and that warm clothes
/// make up for in the cold.
const BAND: f32 = 2.0;
const CLOTHES: f32 = 5.0;
/// How much more someone eats for every degree beyond that, and at most.
const BURDEN: f32 = 0.025;
const MOST_BURDEN: f32 = 0.3;
/// How much likelier a sickness is to kill them, and how much less readily a woman
/// conceives, for every degree, and what is left of that at least.
const FRAIL: f32 = 0.12;
const BARREN: f32 = 0.03;
const LEAST_FERTILE: f32 = 0.5;
/// Below how warm a country children cost more to raise, and how much for every
/// degree; and the same for heat, which is easier on them.
const CHILLY: f32 = MILD;
const CHILD_COLD: f32 = 0.025;
const SULTRY: f32 = 22.0;
const CHILD_HEAT: f32 = 0.01;
/// How strongly people keep away from country that doesn't suit them.
const DISLIKE: f32 = 4.0;

/// Food burnt over the run by people living where it doesn't suit them, and to keep
/// children warm.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub ill_suited: f64,
    pub children: f64,
}

/// What the climate adds to what someone eats, as shares of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Toll {
    pub ill_suited: f32,
    pub child: f32,
}

/// How warm each parcel is over the year, in degrees.
pub(crate) fn lie_of(land: &Land, rng: &mut impl Rng) -> Vec<f32> {
    let local = land.smooth_noise(1.0, rng);
    (0..land.len())
        .map(|c| {
            let (row, rows) = land.row(c);
            let south = if rows > 1 { 2.0 * row as f32 / (rows - 1) as f32 - 1.0 } else { 0.0 };
            let off = LATITUDE * south + LOCAL * (local[c] - 1.0);
            let ground = match land.terrain[c] {
                Terrain::Mountain => MOUNTAIN,
                Terrain::Hills => HILLS,
                Terrain::Desert => DESERT,
                _ => 0.0,
            };
            MILD + off * if land.is_coastal(c) { BY_THE_SEA } else { 1.0 } + ground
        })
        .collect()
}

/// How far the seasons swing where it is this warm.
pub(crate) fn swing(warmth: f32) -> f32 {
    SEASONS * (1.0 + SWING * (MILD - warmth)).clamp(0.6, 1.4)
}

/// How warm someone made this far for the cold likes it, in degrees.
fn likes(hardiness: f32) -> f32 {
    HOTTEST + (COLDEST - HOTTEST) * hardiness / 100.0
}

/// How warm someone likes it. Sparing bodies give off less heat.
pub fn comfort(s: &Sim) -> f32 {
    likes(s.makeup.hardiness) + physique::chill(s)
}

/// How many degrees too cold (below 0) or too hot it is somewhere for someone,
/// beyond what they don't feel.
fn off(warmth: f32, comfort: f32, warm: bool) -> f32 {
    let felt = warmth - comfort;
    if felt < 0.0 { (felt + BAND + if warm { CLOTHES } else { 0.0 }).min(0.0) } else { (felt - BAND).max(0.0) }
}

/// How much more people eat this many degrees from what suits them.
fn burden(off: f32) -> f32 {
    (BURDEN * off.abs()).min(MOST_BURDEN)
}

/// How a country strikes people looking for somewhere to live: 1 if it suits them.
pub(crate) fn suits(warmth: f32, comfort: f32, warm: bool) -> f32 {
    1.0 / (1.0 + DISLIKE * burden(off(warmth, comfort, warm)))
}

/// What a tribe looks for in new country, if it matters.
pub(crate) fn sought(world: &World, tribe: &Tribe) -> Option<f32> {
    world.cfg.climate.then_some(tribe.comfort)
}

/// How warm it is where someone lives: at their camp, or on their tribe's land.
fn around(world: &World, s: &Sim) -> f32 {
    match world.land.warmth.get(s.camp) {
        Some(&warmth) => warmth,
        None => std::iter::once(&world.tribe).chain(&world.tribes).find(|t| t.id == s.tribe).map_or(MILD, |t| t.warmth),
    }
}

/// Whether someone is dressed for the cold. Mothers wrap up their children.
fn dressed(world: &World, s: &Sim) -> bool {
    let has = |s: &Sim| !tech::lacks(world, &s.goods, Artifact::Clothing);
    has(s) || s.age < ages::ADULT && s.mother.is_some_and(|m| world.sim(m).alive && has(world.sim(m)))
}

/// How many degrees off from what suits them someone lives.
pub fn ill_suited(world: &World, s: &Sim) -> f32 {
    if world.cfg.climate { off(around(world, s), comfort(s), dressed(world, s)) } else { 0.0 }
}

/// How much likelier a sickness is to kill someone who lives where it doesn't suit
/// them.
pub(crate) fn frailty(world: &World, s: &Sim) -> f32 {
    1.0 + FRAIL * ill_suited(world, s).abs()
}

/// How readily a woman conceives where she lives, next to where it suits her.
pub(crate) fn conceives(world: &World, s: &Sim) -> f32 {
    (1.0 - BARREN * ill_suited(world, s).abs()).max(LEAST_FERTILE)
}

/// What the climate adds to what someone eats.
pub fn toll(world: &World, s: &Sim) -> Toll {
    if !world.cfg.climate {
        return Toll::default();
    }
    let (warmth, warm) = (around(world, s), dressed(world, s));
    let child = if s.age < ages::ADULT {
        let cold = (CHILLY - warmth - if warm { CLOTHES } else { 0.0 }).max(0.0);
        CHILD_COLD * cold + CHILD_HEAT * (warmth - SULTRY).max(0.0)
    } else {
        0.0
    };
    Toll { ill_suited: burden(off(warmth, comfort(s), warm)), child }
}

/// Count what the climate has the active tribe eat this month.
pub(crate) fn tally(world: &mut World, members: &[SimId]) {
    if !world.cfg.climate {
        return;
    }
    for &id in members {
        let s = world.sim(id);
        let (toll, hunger) = (toll(world, s), base_hunger(s.age) * s.metabolism());
        world.stats.climate.ill_suited += (hunger * toll.ill_suited) as f64;
        world.stats.climate.children += (hunger * toll.child) as f64;
    }
}

/// The founders of a people are made for the country they start in, near enough.
pub(crate) fn found(world: &mut World, members: &[SimId], start: usize) {
    if !world.cfg.climate {
        return;
    }
    let fits = 100.0 * (HOTTEST - world.land.warmth[start]) / (HOTTEST - COLDEST);
    for &id in members {
        let target = fits + world.climate_rng.gen_range(-FOUNDERS_DIFFER..=FOUNDERS_DIFFER);
        let genes = Polygene::founder(target.clamp(0.0, 100.0), &mut world.climate_rng);
        world.sim_mut(id).makeup.set(Makeup::HARDINESS, genes);
    }
}

/// A child gets its genes for the climate from both parents.
pub(crate) fn inherit(world: &mut World, child: SimId, mother: SimId, father: SimId) {
    if world.cfg.climate {
        let [m, f] = [mother, father].map(|p| world.sim(p).makeup.genes(Makeup::HARDINESS));
        let genes = Polygene::inherit(m, f, world.cfg.mutation_rate, &mut world.climate_rng);
        world.sim_mut(child).makeup.set(Makeup::HARDINESS, genes);
    }
}

/// How warm a tribe's land is, and what would suit its grown-ups best.
pub(crate) fn measure(world: &World, tribe: &mut Tribe) {
    if !world.cfg.climate {
        return;
    }
    if !tribe.cells.is_empty() {
        tribe.warmth = tribe.cells.iter().map(|&c| world.land.warmth[c]).sum::<f32>() / tribe.cells.len() as f32;
    }
    let (n, sum) = tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).fold((0, 0.0), |(n, sum), s| (n + 1, sum + comfort(s)));
    if n > 0 {
        tribe.comfort = sum / n as f32;
    }
}

/// The same for the active tribe, every month.
pub(crate) fn month(world: &mut World) {
    if world.cfg.climate {
        let mut tribe = std::mem::replace(&mut world.tribe, Tribe::new(u32::MAX, world.cfg.election));
        measure(world, &mut tribe);
        world.tribe = tribe;
    }
}

/// How warm it is where people live, how far they are made for the cold, and how
/// many degrees they live from what suits them, on average.
pub fn of_all(world: &World) -> (f32, f32, f32) {
    let mut sums = (0.0, 0.0, 0.0);
    let mut n = 0.0f32;
    for s in world.population().filter(|_| world.cfg.climate) {
        sums = (sums.0 + around(world, s), sums.1 + s.makeup.hardiness, sums.2 + ill_suited(world, s).abs());
        n += 1.0;
    }
    if n > 0.0 { (sums.0 / n, sums.1 / n, sums.2 / n) } else { (MILD, MIDDLING, 0.0) }
}

/// How far people of the coldest and the warmest third of the living are made for
/// the cold, and how warm it is there: `[(warmth, hardiness); 2]`.
pub fn ends(world: &World) -> Option<[(f32, f32); 2]> {
    let mut all: Vec<(f32, f32)> = world.population().map(|s| (around(world, s), s.makeup.hardiness)).collect();
    if !world.cfg.climate || all.len() < 6 {
        return None;
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let third = all.len() / 3;
    let mean = |x: &[(f32, f32)]| (x.iter().map(|p| p.0).sum::<f32>() / x.len() as f32, x.iter().map(|p| p.1).sum::<f32>() / x.len() as f32);
    Some([mean(&all[..third]), mean(&all[all.len() - third..])])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food;
    use crate::genes::{Genome, Trait};
    use crate::world::Config;

    fn made_for(w: &mut World, id: SimId, hardiness: f32) {
        w.sim_mut(id).makeup.hardiness = hardiness;
    }

    /// One tribe on land that is all this warm, whose grown-ups are middling and
    /// alike.
    fn world(warmth: f32) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { climate: true, ..Config::bare() }, 3);
        w.land.warmth.fill(warmth);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            made_for(&mut w, id, MIDDLING);
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
        w.activate(0);
        month(&mut w);
        (w, m)
    }

    #[test]
    fn it_is_colder_in_the_north_and_in_the_mountains() {
        let w = World::new(Config { climate: true, ..Config::default() }, 5);
        let mean = |keep: &dyn Fn(usize) -> bool| {
            let all: Vec<f32> = (0..w.land.len()).filter(|&c| keep(c)).map(|c| w.land.warmth[c]).collect();
            all.iter().sum::<f32>() / all.len() as f32
        };
        let north = |c: usize| w.land.row(c).0 < w.land.side / 3;
        let south = |c: usize| w.land.row(c).0 >= 2 * w.land.side / 3;
        assert!(mean(&north) + 6.0 < mean(&south));
        assert!((mean(&|_| true) - MILD).abs() < 2.0);
        // Next to flat land in the same rows.
        for c in (0..w.land.len()).filter(|&c| w.land.terrain[c] == Terrain::Mountain) {
            let level = |x: usize| w.land.row(x).0 == w.land.row(c).0 && w.land.terrain[x] == Terrain::Plains && !w.land.is_coastal(x);
            if (0..w.land.len()).any(level) {
                assert!(w.land.warmth[c] < mean(&level));
            }
        }
        // The seasons swing further where it is cold, about the same yearly average.
        let swings = |c: usize| (0..12).map(|m| w.land.season(c, m)).fold(0.0, f32::max);
        let (cold, hot) = ((0..w.land.len()).min_by(|&a, &b| w.land.warmth[a].total_cmp(&w.land.warmth[b])).unwrap(), (0..w.land.len()).max_by(|&a, &b| w.land.warmth[a].total_cmp(&w.land.warmth[b])).unwrap());
        assert!(swings(cold) > swings(hot) + 0.05);
        assert!((0..12).all(|m| (0..w.land.len()).all(|c| w.land.season(c, m) > 0.0 && w.land.grass_season(c, m) > 0.0)));
        assert!(World::new(Config { climate: false, ..Config::default() }, 5).land.warmth.is_empty());
    }

    #[test]
    fn people_eat_more_where_the_climate_does_not_suit_them() {
        let (mut w, m) = world(MILD);
        let plain = food::need(&w, m[0]);
        w.cfg.climate = false;
        assert_eq!(food::need(&w, m[0]), plain, "it suits them, so it is as if there was no climate");
        w.cfg.climate = true;
        // Made for the cold and for the heat.
        made_for(&mut w, m[1], 100.0);
        made_for(&mut w, m[2], 0.0);
        let toll = |w: &World, id| food::need(w, id) / plain;
        for (warmth, better, worse) in [(4.0, m[1], m[2]), (24.0, m[2], m[1])] {
            w.tribe.warmth = warmth;
            assert_eq!(toll(&w, better), 1.0, "at {warmth} degrees");
            assert!(toll(&w, m[0]) > 1.1 && toll(&w, worse) > toll(&w, m[0]), "at {warmth} degrees");
            assert!(conceives(&w, w.sim(better)) == 1.0 && conceives(&w, w.sim(worse)) < 0.8);
            assert!(frailty(&w, w.sim(better)) == 1.0 && frailty(&w, w.sim(worse)) > 1.5);
        }
        // Warm clothes make up for some cold, and for no heat.
        let felt = |w: &World| toll(w, m[0]);
        for (warmth, helps) in [(4.0, true), (24.0, false)] {
            w.tribe.warmth = warmth;
            let bare = felt(&w);
            w.sim_mut(m[0]).goods[Artifact::Clothing as usize] = 1;
            assert_eq!(felt(&w) / tech::warmth(&w.sim(m[0]).goods) < bare - 1e-4, helps);
            w.sim_mut(m[0]).goods[Artifact::Clothing as usize] = 0;
        }
    }

    #[test]
    fn children_cost_more_to_raise_in_the_cold() {
        let (mut w, m) = world(MILD);
        let genome = Genome::founder(&mut w.rng);
        let child = w.add_sim(genome, Some(m[0]), Some(m[1]), 60);
        let cost = |w: &mut World, warmth: f32| {
            w.tribe.warmth = warmth;
            food::need(w, child)
        };
        // Whatever they are made for, so take one the cold suits.
        made_for(&mut w, child, 100.0);
        assert_eq!(toll(&w, w.sim(child)).child, 0.0);
        let mild = food::need(&w, child) / (1.0 + toll(&w, w.sim(child)).ill_suited);
        assert!(cost(&mut w, 4.0) > 1.2 * mild);
        assert_eq!(toll(&w, w.sim(child)), Toll { ill_suited: 0.0, child: CHILD_COLD * 10.0 });
        assert_eq!(toll(&w, w.sim(m[0])).child, 0.0, "grown-ups pay nothing of it");
        // Their mother wraps them up, if she has anything to do it with.
        w.sim_mut(m[0]).goods[Artifact::Clothing as usize] = 1;
        assert_eq!(toll(&w, w.sim(child)).child, CHILD_COLD * (10.0 - CLOTHES));
    }

    #[test]
    fn founders_are_made_for_their_country_and_children_take_after_their_parents() {
        for (seed, warmth) in [(1, 6.0), (2, MILD), (3, 22.0)] {
            let (mut w, m) = world(warmth);
            w.climate_rng = rand::SeedableRng::seed_from_u64(seed);
            found(&mut w, &m, 0);
            let mean = m.iter().map(|&id| comfort(w.sim(id))).sum::<f32>() / m.len() as f32;
            assert!((mean - warmth).abs() < 3.0, "{mean} at {warmth} degrees");
            let genome = Genome::founder(&mut w.rng);
            let child = w.add_sim(genome, Some(m[0]), Some(m[1]), 0);
            assert_eq!(w.sim(child).makeup.hardiness, MIDDLING);
            inherit(&mut w, child, m[0], m[1]);
            let [a, b, c] = [m[0], m[1], child].map(|id| w.sim(id).makeup.hardiness);
            assert!(c > a.min(b) - 12.0 && c < a.max(b) + 12.0 && c != MIDDLING);
        }
    }

    #[test]
    fn people_look_for_country_that_suits_them() {
        let (mut w, _) = world(MILD);
        w.land.warmth[1] = 2.0;
        w.land.warmth[2] = 24.0;
        let outfit = |comfort: f32| crate::land::Outfit { boats: false, warm: false, farms: false, comfort: Some(comfort) };
        assert_eq!(w.land.shelter(0, outfit(MILD)), 1.0);
        assert!(w.land.shelter(1, outfit(MILD)) < 0.7 && w.land.shelter(2, outfit(MILD)) < 0.7);
        assert_eq!((w.land.shelter(1, outfit(2.0)), w.land.shelter(2, outfit(24.0))), (1.0, 1.0));
        assert_eq!(w.land.shelter(1, crate::land::Outfit { comfort: None, ..outfit(0.0) }), 1.0);
    }

    #[test]
    fn a_people_that_moves_to_the_cold_comes_to_be_made_for_it() {
        // Mean change over 250 years, for people made for the south.
        let change = |moves: bool| {
            let runs = 8;
            let one = |seed: u64| {
                let cfg = Config { climate: true, disease: true, years: 250, capacity: 150.0, ..Config::bare() };
                let mut w = World::new(cfg, seed);
                let m = w.tribes[0].members.clone();
                w.land.warmth.fill(20.0);
                found(&mut w, &m, 0);
                let before = of_all(&w).1;
                if moves {
                    w.land.warmth.fill(8.0);
                }
                w.run();
                of_all(&w).1 - before
            };
            (0..runs).map(one).sum::<f32>() / runs as f32
        };
        let (moved, stayed) = (change(true), change(false));
        assert!(moved > 3.0 && stayed.abs() < 2.5 && moved > stayed + 3.0, "{moved} against {stayed}");
    }
}
