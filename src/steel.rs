//! How iron came to beat bronze.
//!
//! The first iron out of a bloomery is no match for good bronze: soft, full of
//! slag, and it rusts. But there is ore for it in almost any hills, it takes no
//! tin, and a blade is soon hammered out, so whoever has no tin settles for it and
//! patrons arm their people with it by the dozen. After long enough at it some
//! smith finds out what charcoal and a trough of water do to it, and from then on
//! there is no reason to cast a bronze blade.
//!
//! Without it, as with `--no-steel`, iron is better than bronze from the first
//! day, and dearer. What is new here is worked out on `World::mining_rng`.

use crate::mining::{self, Deposit};
use crate::tech::{self, Artifact, Tech};
use crate::world::World;

/// The metals weapons are made of, by their place in a `Tally` and a year's record.
pub const METALS: [Artifact; 4] = [Artifact::CopperWeapon, Artifact::BronzeWeapon, Artifact::IronWeapon, Artifact::SteelWeapon];

/// The same from the worst to the best, with the curve and without. Whoever holds
/// one of these has no use for any that comes before it.
const CURVE: [Artifact; 4] = [Artifact::CopperWeapon, Artifact::IronWeapon, Artifact::BronzeWeapon, Artifact::SteelWeapon];
const NO_CURVE: [Artifact; 4] = METALS;

/// What a weapon of early iron adds in a fight, the months of work and the food it
/// takes, the monthly chance that it rusts away, and the wood for its charcoal.
pub const BLOOMERY: f32 = 1.4;
pub const BLOOMERY_WORK: f32 = 2.5;
pub const BLOOMERY_FOOD: f32 = 1.0;
pub const BLOOMERY_RUSTS: f64 = 1.0 / 110.0;
pub const BLOOMERY_FUEL: f32 = 0.12;
/// Steel takes a second, longer heat in charcoal.
pub const STEEL_FUEL: f32 = 0.16;
/// Iron ore that a weapon of either takes: there is less waste than in casting.
pub const IRON_NEEDED: f32 = 0.5;
/// How much more iron ore than copper someone digs in a month. It lies in thick
/// beds, close to the surface.
const THICK_BEDS: f32 = 2.0;

/// How much sooner than usual people work out steel once their tribe has plenty of
/// iron about, and how many weapons and sets of tools of it are plenty.
const USE_FOR_STEEL: f64 = 40.0;
const PLENTY: f64 = 20.0;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// The year each of `METALS` was first made into a weapon.
    pub first_forged: [Option<u32>; METALS.len()],
}

/// Whether iron starts out worse than bronze in this world, and can be bettered.
pub fn on(world: &World) -> bool {
    world.cfg.steel && world.cfg.advanced_tech && mining::on(world)
}

/// Weapons of metal in this world, from the worst to the best.
pub fn ladder(world: &World) -> &'static [Artifact] {
    if on(world) { &CURVE } else { &NO_CURVE }
}

/// Whether a thing is made of early iron, for which everything is different.
pub(crate) fn is_bloomery(world: &World, artifact: Artifact) -> bool {
    artifact == Artifact::IronWeapon && on(world)
}

/// How much more of something than usual there is to be dug in a month.
pub(crate) fn richness(world: &World, kind: Deposit) -> f32 {
    if kind == Deposit::Iron && on(world) { THICK_BEDS } else { 1.0 }
}

/// Whether anyone has ever made steel, so that others may want it.
pub(crate) fn heard_of(world: &World) -> bool {
    on(world) && world.stats.first_invented[Tech::Steelworking as usize].is_some()
}

/// Whether a patron finds a weapon too good for someone else: bronze, where there
/// is iron to be had for them.
pub(crate) fn too_dear(world: &World, artifact: Artifact, iron_to_be_had: impl FnOnce() -> bool) -> bool {
    artifact == Artifact::BronzeWeapon && on(world) && iron_to_be_had()
}

/// Whether someone who has so much put by would order a thing at such a cost.
/// Nobody holds out for a metal they can't pay for if a cheaper one will do.
pub(crate) fn affords(world: &World, artifact: Artifact, cost: f32, has: f32) -> bool {
    !artifact.is_metal() || !on(world) || has >= cost
}

/// How much sooner than usual people of the active tribe work out steel: not at all
/// without ore of their own, and the sooner the more iron they have in hand. It
/// comes of years at the anvil.
pub(crate) fn use_for(world: &World, ore: bool) -> f64 {
    if !ore || !on(world) {
        return 0.0;
    }
    let iron: u32 = world.tribe_population(&world.tribe).map(|s| s.goods[Artifact::IronWeapon as usize] as u32 + s.goods[Artifact::IronTools as usize] as u32).sum();
    USE_FOR_STEEL * (iron as f64 / PLENTY).min(1.0)
}

/// A weapon of metal is finished.
pub(crate) fn forged(world: &mut World, artifact: Artifact) {
    if !on(world) {
        return;
    }
    if let Some(k) = METALS.iter().position(|&m| m == artifact) {
        world.stats.steel.first_forged[k].get_or_insert(world.month / 12);
    }
}

/// How many weapons of each of `METALS` people have, and what share of the
/// grown-ups hold any.
pub fn held(world: &World) -> ([u32; METALS.len()], f32) {
    let (mut held, mut armed, mut adults) = ([0; METALS.len()], 0, 0);
    for s in world.population() {
        for (n, m) in held.iter_mut().zip(METALS) {
            *n += s.goods[m as usize] as u32;
        }
        if s.is_adult() {
            adults += 1;
            armed += METALS.iter().any(|&m| tech::has(&s.goods, m)) as u32;
        }
    }
    (held, armed as f32 / adults.max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{Land, Terrain};
    use crate::sim::{Project, SimId};
    use crate::world::Config;
    use crate::{report, rest, trade};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const CAMP: usize = 27;
    const CU: Artifact = Artifact::CopperWeapon;
    const BZ: Artifact = Artifact::BronzeWeapon;
    const FE: Artifact = Artifact::IronWeapon;
    const ST: Artifact = Artifact::SteelWeapon;

    /// A tribe of fed grown-ups on a wooded plain with nothing in the ground, who
    /// know nothing yet, and the same without steel if it is not `curved`.
    fn world(curved: bool) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: 12, steel: curved, ..Config::default() };
        let mut w = World::new(cfg, 42);
        w.land = Land::on(8, 600.0, vec![Terrain::Forest; 64], &mut ChaCha8Rng::seed_from_u64(1));
        w.land.stock_wild(&mut ChaCha8Rng::seed_from_u64(2));
        let id = w.tribes[0].id;
        (w.tribes[0].cells, w.land.owner[CAMP]) = (vec![CAMP], id);
        w.tribes[0].groves.clear();
        let m = w.tribes[0].members.clone();
        for &x in &m {
            let s = w.sim_mut(x);
            (s.age, s.partner, s.patron, s.camp) = (300, None, None, CAMP);
            (s.store, s.grain, s.starvation, s.knows, s.carrying) = (0.0, 0.0, -1.0, 0, None);
        }
        w.activate(0);
        (w, m)
    }

    fn put(w: &mut World, id: SimId, a: Artifact) {
        w.sim_mut(id).goods[a as usize] = 1;
    }

    /// Which of `METALS` someone holds.
    fn has(w: &World, id: SimId) -> [u8; 4] {
        METALS.map(|a| w.sim(id).goods[a as usize])
    }

    // ---- Without it ----

    #[test]
    fn switched_off_nothing_changes() {
        // From before there was any steel: foraging, farming, and with iron in use.
        for (seed, farming_tribes, was) in [(5, 0, 0x277ef49b), (5, 4, 0x93088db5), (12, 4, 0x8ee8ecc3)] {
            let mut w = World::new(Config { years: 40, farming_tribes, steel: false, metal_tools: false, lasting_metal: false, murder: false, kidnapping: false, gambling: false, prostitution: false, slavers: false, ..Config::default() }, seed);
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}, {farming_tribes} farming tribes");
            assert_eq!((w.stats.inventions[Tech::Steelworking as usize], w.stats.mining.steel_weapons), (0, 0));
            assert!(w.stats.steel == Tally::default() && !heard_of(&w));
        }
    }

    #[test]
    fn there_is_no_curve_without_ore_or_advanced_techniques() {
        for cfg in [Config { terrain: false, grid: 12, ..Config::default() }, Config { mining: false, ..Config::default() }, Config { advanced_tech: false, ..Config::default() }] {
            let run = |steel: bool| {
                let mut w = World::new(Config { years: 20, farming_tribes: 4, steel, ..cfg.clone() }, 3);
                assert!(!on(&w) && ladder(&w) == NO_CURVE);
                w.run();
                w.fingerprint()
            };
            assert_eq!(run(true), run(false));
        }
    }

    // ---- The metals ----

    #[test]
    fn early_iron_is_worse_than_bronze_but_cheap_and_steel_beats_both() {
        let (w, _) = world(true);
        let fights = |a: Artifact| {
            let mut goods = [0; Artifact::COUNT];
            goods[a as usize] = 1;
            tech::combat_bonus(&w, 0, &goods)
        };
        assert_eq!(METALS.map(fights), [1.3, 1.5, 1.4, 1.75]);
        assert_eq!(METALS.map(|a| (a.work_cost(&w), a.food_cost(&w))), [(2.5, 0.9), (4.0, 1.5), (2.5, 1.0), (3.0, 1.2)]);
        assert_eq!(METALS.map(|a| (1.0 / a.wear_in(&w)).round()), [96.0, 180.0, 110.0, 240.0]);
        assert!(METALS.iter().all(|a| a.is_metal() && a.is_heavy() && a.takes_ore() && tech::can_use(0, *a)));
        assert!(trade::price(&w, FE) < trade::price(&w, ST) && trade::price(&w, ST) < trade::price(&w, BZ));
        // As it ever was without the curve.
        let (w, _) = world(false);
        assert_eq!((FE.work_cost(&w), FE.food_cost(&w), (1.0 / FE.wear_in(&w)).round()), (5.0, 1.9, 140.0));
        let mut goods = [0; Artifact::COUNT];
        goods[FE as usize] = 1;
        assert_eq!(tech::combat_bonus(&w, 0, &goods), 1.75);
    }

    #[test]
    fn whoever_holds_a_better_metal_has_no_use_for_a_worse() {
        // Whether someone with only the first of each pair could use the second.
        let order = |curved: bool| {
            let (w, _) = world(curved);
            [(BZ, FE), (FE, BZ), (CU, FE), (FE, CU), (FE, ST), (BZ, ST), (ST, BZ)].map(|(held, new)| {
                let mut goods = [0; Artifact::COUNT];
                goods[held as usize] = 1;
                let lacks = tech::lacks(&w, &goods, new);
                assert_eq!(lacks, !tech::superseded(&w, &goods, new, |_| false));
                // Nobody fights with two at once, but with the better.
                let better = if lacks { new } else { held };
                goods[new as usize] = 1;
                let both = tech::combat_bonus(&w, 0, &goods);
                (goods[held as usize], goods[new as usize]) = (0, 0);
                goods[better as usize] = 1;
                assert_eq!(both, tech::combat_bonus(&w, 0, &goods));
                lacks
            })
        };
        assert_eq!(order(true), [false, true, true, false, true, true, false]);
        assert_eq!(order(false)[..4], [true, false, true, false]);
    }

    // ---- At the forge ----

    #[test]
    fn smiths_settle_for_iron_without_tin_and_go_over_to_steel() {
        let forge = |curved: bool, techs: &[Tech], tin: f32, held: Option<Artifact>| {
            let (mut w, m) = world(curved);
            w.sim_mut(m[1]).knows = tech::with(techs);
            held.into_iter().for_each(|a| put(&mut w, m[1], a));
            w.tribe.resources = [4.0, tin, 4.0, 0.0, 0.0];
            for _ in 0..8 {
                w.sim_mut(m[1]).starvation = -1.0;
                rest::spend_free_time(&mut w, &m, &vec![0.1; m.len()]);
            }
            has(&w, m[1])
        };
        let both = [Tech::BronzeWeapon, Tech::Ironworking];
        let all = [Tech::Copperworking, Tech::BronzeWeapon, Tech::Ironworking, Tech::Steelworking];
        assert_eq!(forge(true, &both, 4.0, None), [0, 1, 0, 0]);
        assert_eq!(forge(true, &both, 0.0, None), [0, 0, 1, 0], "no tin, so iron has to do");
        assert_eq!(forge(true, &both, 0.0, Some(BZ)), [0, 1, 0, 0], "nobody trades bronze for iron");
        assert_eq!(forge(true, &all, 4.0, None), [0, 0, 0, 1]);
        assert_eq!(forge(true, &all, 4.0, Some(BZ)), [0, 1, 0, 1], "steel takes the place of bronze");
        assert_eq!(forge(false, &both, 4.0, None), [0, 0, 1, 0], "iron is best without the curve");
    }

    #[test]
    fn begun_iron_is_dropped_for_bronze_in_hand() {
        let (mut w, m) = world(true);
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Ironworking]);
        put(&mut w, m[1], BZ);
        w.sim_mut(m[1]).project = Some(Project { artifact: FE, progress: 2.0, recipient: m[1], payer: None });
        rest::spend_free_time(&mut w, &m, &vec![0.1; m.len()]);
        assert!(w.sim(m[1]).project.is_none() && has(&w, m[1]) == [0, 1, 0, 0]);
    }

    /// What a patron and their client have after a smith has had time to arm them
    /// both, where there is ore for every metal. Nobody comes for more than one.
    fn armed(curved: bool, techs: &[Tech], store: f32) -> ([u8; 4], [u8; 4]) {
        let (mut w, m) = world(curved);
        let (payer, client, smith) = (m[0], m[1], m[2]);
        w.sim_mut(smith).knows = tech::with(techs);
        METALS.into_iter().for_each(|a| put(&mut w, smith, a));
        (w.sim_mut(client).patron, w.sim_mut(smith).patron) = (Some(payer), Some(payer));
        for _ in 0..150 {
            w.tribe.resources = [9.0, 9.0, 9.0, 0.0, 0.0];
            w.sim_mut(payer).store = store;
            w.sim_mut(smith).starvation = -1.0;
            rest::spend_free_time(&mut w, &m, &vec![0.2; m.len()]);
        }
        (has(&w, payer), has(&w, client))
    }

    #[test]
    fn patrons_keep_bronze_for_themselves_and_arm_their_people_with_iron() {
        let both = [Tech::BronzeWeapon, Tech::Ironworking];
        assert_eq!(armed(true, &both, 50.0), ([0, 1, 0, 0], [0, 0, 1, 0]));
        assert_eq!(armed(true, &[Tech::BronzeWeapon], 50.0), ([0, 1, 0, 0], [0, 1, 0, 0]), "bronze if there is no iron");
        assert_eq!(armed(false, &both, 50.0), ([0, 0, 1, 0], [0, 0, 1, 0]));
        // Whoever can't pay for bronze makes do as well.
        assert_eq!(armed(true, &both, 1.4), ([0, 0, 1, 0], [0, 0, 1, 0]));
        assert_eq!(armed(true, &[Tech::BronzeWeapon], 1.4).0, [0; 4]);
        // Steel is for everyone.
        let all = [Tech::BronzeWeapon, Tech::Ironworking, Tech::Steelworking];
        assert_eq!(armed(true, &all, 50.0), ([0, 0, 0, 1], [0, 0, 0, 1]));
    }

    #[test]
    fn iron_takes_less_ore_and_there_is_more_of_it_to_dig() {
        let (mut w, _) = world(true);
        w.tribe.resources = [0.0, 0.0, IRON_NEEDED, 0.0, 0.0];
        assert!(mining::can_forge(&w, None, CAMP, &[FE]) && mining::can_forge(&w, None, CAMP, &[ST]));
        mining::smelt(&mut w, None, CAMP, ST);
        assert_eq!((w.tribe.resources, w.stats.mining.charcoal_burned), (mining::NO_ORE, STEEL_FUEL));
        assert_eq!([Deposit::Iron, Deposit::Copper].map(|k| richness(&w, k)), [THICK_BEDS, 1.0]);
        let (mut w, _) = world(false);
        w.tribe.resources = [0.0, 0.0, IRON_NEEDED, 0.0, 0.0];
        assert!(!mining::can_forge(&w, None, CAMP, &[FE]) && richness(&w, Deposit::Iron) == 1.0);
    }

    // ---- Working it out ----

    #[test]
    fn steel_comes_only_to_those_who_have_worked_iron_for_a_while() {
        assert!(Tech::Steelworking.is_learned() && Tech::Steelworking.requires() == [Tech::Ironworking] && Tech::Steelworking.ease() < Tech::Ironworking.ease());
        let likely = |curved: bool, ore: f32, weapons: usize| {
            let (mut w, m) = world(curved);
            w.tribe.resources[Deposit::Iron as usize] = ore;
            w.sim_mut(m[0]).goods[FE as usize] = weapons as u8;
            mining::use_for(&w, Tech::Steelworking)
        };
        assert_eq!([likely(true, 0.0, 20), likely(true, 1.0, 0), likely(false, 1.0, 20)], [0.0; 3]);
        let (mut w, m) = world(true);
        w.tribe.resources[Deposit::Iron as usize] = 1.0;
        w.sim_mut(m[0]).goods[Artifact::IronTools as usize] = 5;
        assert_eq!(mining::use_for(&w, Tech::Steelworking), likely(true, 1.0, 5), "tools are as good a school");
        assert!(likely(true, 1.0, 5) < likely(true, 1.0, 20) && likely(true, 1.0, 20) == likely(true, 1.0, 60));

        let found = |known: &[Tech], curved: bool, skill: f32| {
            let (mut w, m) = world(curved);
            w.tribe.resources[Deposit::Iron as usize] = 1.0;
            put(&mut w, m[0], FE);
            w.sim_mut(m[0]).goods[FE as usize] = 20;
            let mut n = 0;
            for _ in 0..4000 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.knows, s.starvation, s.skills[crate::skills::CRAFTING]) = (tech::with(known), -1.0, skill);
                    s.traits.set(crate::genes::Trait::Inventiveness, 100.0);
                    s.traits.set(crate::genes::Trait::Intelligence, 100.0);
                }
                tech::work_out_metals(&mut w, &m);
                n = w.stats.inventions[Tech::Steelworking as usize];
            }
            n
        };
        let (novices, masters) = (found(&[Tech::Ironworking], true, 0.0), found(&[Tech::Ironworking], true, 1.0));
        assert!(novices > 0 && masters as f32 > 1.2 * novices as f32, "{novices} {masters}");
        assert_eq!([found(&[Tech::BronzeWeapon], true, 1.0), found(&[Tech::Ironworking], false, 1.0)], [0, 0]);
    }

    // ---- Whole worlds ----

    #[test]
    fn the_metals_follow_one_another() {
        let run = || {
            let mut w = World::new(Config { years: 105, farming_tribes: 4, murder: false, kidnapping: false, gambling: false, prostitution: false, slavers: false, ..Config::default() }, 16);
            w.run();
            w
        };
        let w = run();
        let first = METALS.map(|a| w.stats.first_invented[a.tech() as usize].as_ref().expect("all of them by now").0);
        assert!(first.is_sorted(), "{first:?}");
        let made = w.stats.mining.weapons();
        assert!(made[2] > 0 && made[2..].iter().sum::<u32>() > made[1], "{made:?}");
        for (made, first) in made.iter().zip(w.stats.steel.first_forged) {
            assert_eq!(*made > 0, first.is_some());
        }
        let last = w.stats.yearly.last().unwrap();
        assert_eq!((last.metal_forged, (last.metal_held, last.armed)), (made, held(&w)));
        assert_eq!(w.fingerprint(), run().fingerprint());
    }

    #[test]
    fn the_yearly_record_tells_of_arms_only_with_the_curve() {
        for steel in [true, false] {
            let mut w = World::new(Config { years: 1, steel, metal_tools: false, ..Config::default() }, 2);
            w.run();
            let mut out = Vec::new();
            report::write_csv(&[w], &mut out).unwrap();
            let text = String::from_utf8(out).unwrap();
            let mut lines = text.lines().map(|l| l.split(',').collect::<Vec<_>>());
            let (names, values) = (lines.next().unwrap(), lines.next().unwrap());
            assert_eq!(names.len(), values.len());
            assert_eq!(names.windows(4).any(|x| x == ["bronze_held", "iron_held", "steel_held", "armed"]), steel);
        }
    }
}
