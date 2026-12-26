//! Metal tools for everyday work: sickles and plowshares, picks, axes and
//! chisels, a set of them to a household.
//!
//! Anyone who knows the metal can make them, out of ore and charcoal (see
//! `mining`), but most come from a smith, on order (see `rest`), or from abroad
//! (see `trade`). Whoever works land, stone, ore or metal for a living wants a set,
//! before any weapon, and the best that is to be had. A household shares what it
//! has, and those it holds are put to work with it. Tools wear out, and then it
//! takes ore, charcoal and a smith again.
//!
//! Everything that a metal is good for as a tool is in `TIERS`. With tools, knowing
//! how to work iron does nothing for the fields or the workshop by itself: that
//! takes holding some.
//!
//! None of it is there without mining, or with `--no-metal-tools`. What is rolled
//! for tools alone is drawn from `World::tools_rng`.

use crate::bondage;
use crate::farm;
use crate::guilds;
use crate::land::Terrain;
use crate::marriage;
use crate::mining::{self, NO_ORE, Ores};
use crate::money;
use crate::ores::{self, Order};
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::steel;
use crate::tech::{self, Artifact, Knowledge, Tech};
use crate::urban;
use crate::world::World;

/// What tools do for the work people do with them, next to stone and wood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// How much more grain comes off the same field, and how much better yet crops
    /// do on heavy ground, the roots and clay under a forest.
    pub harvest: f32,
    pub heavy: f32,
    /// Plots more that a household clears in a year.
    pub clears: u32,
    /// How much more ore a miner gets out of the rock.
    pub picks: f32,
    /// How much faster walls, monuments, drains, mills and bridges go up.
    pub builds: f32,
    /// How much faster people make things.
    pub crafts: f32,
}

/// What everyone does without: stone and wood.
pub const STONE: Edge = Edge { harvest: 1.0, heavy: 1.0, clears: 0, picks: 1.0, builds: 1.0, crafts: 1.0 };

impl Edge {
    /// What it makes of the crops on some kind of ground.
    pub fn on_ground(&self, terrain: Terrain) -> f32 {
        if terrain == Terrain::Forest { self.heavy } else { 1.0 }
    }
}

/// A set of tools of one metal: what it takes, how long it lasts and what it does.
#[derive(Clone, Copy, Debug)]
pub struct Tier {
    pub name: &'static str,
    pub artifact: Artifact,
    /// The craft it takes to make one.
    pub tech: Tech,
    /// Ore, less what comes back from old tools cast anew, and wood for charcoal as a
    /// share of a parcel's.
    pub ore: Ores,
    pub fuel: f32,
    /// Months of work, and food used up meanwhile.
    pub work: f32,
    pub food: f32,
    /// Months it lasts, on average.
    pub lasts: f64,
    pub edge: Edge,
}

/// From the worst to the best. Copper is little better than stone but for cutting
/// wood; iron is common, holds up, and turns ground that nothing else does. Steel
/// (see `steel`) keeps its edge for longer yet, for a little more charcoal.
pub const TIERS: [Tier; 4] = [
    Tier {
        name: "copper",
        artifact: Artifact::CopperTools,
        tech: Tech::Copperworking,
        ore: [0.2, 0.0, 0.0, 0.0, 0.0],
        fuel: 0.01,
        work: 0.6,
        food: 0.2,
        lasts: 60.0,
        edge: Edge { harvest: 1.03, heavy: 1.03, clears: 0, picks: 1.1, builds: 1.05, crafts: 1.05 },
    },
    Tier {
        name: "bronze",
        artifact: Artifact::BronzeTools,
        tech: Tech::BronzeWeapon,
        ore: [0.16, 0.05, 0.0, 0.0, 0.0],
        fuel: 0.02,
        work: 0.8,
        food: 0.3,
        lasts: 96.0,
        edge: Edge { harvest: 1.07, heavy: 1.1, clears: 1, picks: 1.25, builds: 1.15, crafts: 1.12 },
    },
    Tier {
        name: "iron",
        artifact: Artifact::IronTools,
        tech: Tech::Ironworking,
        ore: [0.0, 0.0, 0.2, 0.0, 0.0],
        fuel: 0.05,
        work: 1.0,
        food: 0.4,
        lasts: 120.0,
        edge: Edge { harvest: 1.12, heavy: 1.3, clears: 2, picks: 1.5, builds: 1.3, crafts: 1.25 },
    },
    Tier {
        name: "steel",
        artifact: Artifact::SteelTools,
        tech: Tech::Steelworking,
        ore: [0.0, 0.0, 0.2, 0.0, 0.0],
        fuel: 0.065,
        work: 1.0,
        food: 0.4,
        lasts: 180.0,
        edge: Edge { harvest: 1.15, heavy: 1.4, clears: 2, picks: 1.7, builds: 1.4, crafts: 1.35 },
    },
];

/// The things themselves, in the same order.
const TOOLS: [Artifact; TIERS.len()] = {
    let mut all = [TIERS[0].artifact; TIERS.len()];
    let mut i = 0;
    while i < TIERS.len() {
        all[i] = TIERS[i].artifact;
        i += 1;
    }
    all
};

/// Sets for which a people likes to have the ore put by, per grown-up.
const PUT_BY: f32 = 0.5;

/// So many of each tier.
pub type PerTier = [u32; TIERS.len()];

/// What came of them, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Sets made, worn out, and sold at a camp or by a merchant house.
    pub forged: PerTier,
    pub worn: PerTier,
    pub sold: PerTier,
    /// Of those made, how many by smiths who live by it.
    pub by_smiths: u32,
    /// Grain and ore there would not have been without them.
    pub grain: f64,
    pub ore: f64,
}

/// Whether anyone makes tools of metal in this world.
pub fn on(world: &World) -> bool {
    world.cfg.metal_tools && mining::on(world)
}

/// Where something comes among the tiers, if it is a set of tools.
pub fn rank(artifact: Artifact) -> Option<usize> {
    TOOLS.iter().position(|&t| t == artifact)
}

pub fn tier(artifact: Artifact) -> Option<&'static Tier> {
    rank(artifact).map(|t| &TIERS[t])
}

/// Tools better than these, or none for what isn't a tool.
pub fn better(artifact: Artifact) -> &'static [Artifact] {
    rank(artifact).map_or(&[], |t| &TOOLS[t + 1..])
}

/// Everything there is to make, in the order in which people see to it: first what
/// they work with, then what they fight with.
pub fn first() -> impl Iterator<Item = Artifact> {
    TOOLS.into_iter().chain(Artifact::ALL.into_iter().filter(|a| !a.is_tool()))
}

// ---- Who has them, and who wants them ----

/// The best tools someone could take up: their household's or, for those who are
/// held, those of their holder's.
fn held(world: &World, s: &Sim) -> Option<usize> {
    let own = |s: &Sim| (0..TIERS.len()).rev().find(|&t| tech::has(&s.goods, TOOLS[t]));
    let heads = std::iter::once(s).chain(s.bond.map(|b| world.sim(b.holder)));
    heads.flat_map(|h| std::iter::once(h).chain(marriage::mates(h).map(|id| world.sim(id)))).filter(|s| s.alive).filter_map(own).max()
}

/// What someone has to work with: stone, where there is nothing else.
pub fn at_hand(world: &World, id: SimId) -> &'static Edge {
    if !on(world) {
        return &STONE;
    }
    held(world, world.sim(id)).map_or(&STONE, |t| &TIERS[t].edge)
}

/// Whether someone lives by work that takes tools: in their own fields, down a
/// mine or by sending others there, or as a smith, a mason or in a craft guild.
fn works(world: &World, s: &Sim) -> bool {
    !s.fields.is_empty()
        || s.mining > 0.0
        || specialists::is_smith(s)
        || tech::masters(world, s, Tech::Masonry)
        || guilds::in_craft_guild(world, s.id).is_some()
        || bondage::held_by(world, s.id).any(|h| world.sim(h).mining > 0.0)
}

/// Whether someone would have this thing made for them, as far as it is a tool:
/// always so for anything else, and never where there are none. Nobody asks for
/// steel where there can't be any.
pub fn wanted(world: &World, s: &Sim, artifact: Artifact) -> bool {
    let Some(t) = rank(artifact) else { return true };
    on(world) && (artifact != Artifact::SteelTools || steel::on(world)) && held(world, s).is_none_or(|has| has < t) && works(world, s)
}

/// Smiths make sets for those they serve between other jobs, as many things a month
/// as they do of any (see `tech::tech_stage`): for themself first, so that the rest
/// goes the faster, then for their employer. Whoever a set is for pays the smith for
/// what goes into it, or whoever they follow or work for does.
pub fn smith_stage(world: &mut World) {
    if !on(world) || !world.cfg.specialists {
        return;
    }
    let members = world.tribe.members.clone();
    let free = |world: &World, id: SimId| world.sim(id).alive && world.sim(id).is_adult() && !world.sim(id).is_bound(world.month);
    for &smith in &members {
        let s = world.sim(smith);
        let Some(employer) = s.retainer_of.filter(|_| specialists::is_smith(s) && free(world, smith) && !guilds::on_strike(world, smith)) else { continue };
        let (camp, knows, most) = (s.camp, s.knows, urban::smith_jobs(world, s.camp));
        let can: Vec<Artifact> = TIERS.iter().rev().filter(|t| tech::knows(knows, t.tech)).map(|t| t.artifact).collect();
        if can.is_empty() {
            continue;
        }
        for id in [smith, employer].into_iter().chain(members.iter().copied().filter(|&m| m != smith && m != employer)) {
            if world.sim(smith).jobs >= most {
                break;
            }
            let s = world.sim(id);
            let order = |payer: SimId| Order { user: id, payer, maker: Some(smith), camp };
            let payer = |a: Artifact| {
                let pays = |&p: &SimId| free(world, p) && world.sim(p).store >= a.food_cost(world) && specialists::serves(world, smith, p) && ores::could_have_made(world, order(p), a);
                [Some(id), s.patron, s.retainer_of].into_iter().flatten().find(pays)
            };
            let makes = |&a: &Artifact| {
                free(world, id)
                    && wanted(world, s, a)
                    && (mining::can_forge(world, None, camp, &[a]) || !ores::on(world) && a == Artifact::CopperTools && mining::could_forge_with(world, camp, a, money::brings_copper(world, id)))
                    && (!ores::on(world) || payer(a).is_some())
            };
            let Some(artifact) = can.iter().copied().find(makes) else { continue };
            let food = artifact.food_cost(world);
            let Some(payer) = payer(artifact) else { continue };
            let order = order(payer);
            let Some(metal) = ores::gathers(world, order, artifact) else { continue };
            world.sim_mut(payer).store -= food;
            guilds::dues(world, smith, food);
            if ores::on(world) {
                ores::pays_for(world, payer, metal);
            } else if !mining::can_forge(world, None, camp, &[artifact]) {
                money::puts_in_copper(world, id, mining::for_a_tool(world));
            }
            mining::smelt(world, None, camp, artifact);
            let s = world.sim_mut(smith);
            (s.jobs, s.made) = (s.jobs + 1, s.made.saturating_add(1));
            world.sim_mut(id).goods[artifact as usize] += 1;
            world.stats.commissions += 1;
            forged(world, smith, artifact);
        }
    }
}

/// Ore that a people who know `k` like to have by them for tools, on top of what
/// they want it for otherwise.
pub fn ore_wanted(world: &World, k: Knowledge, adults: f32) -> Ores {
    let mut ore = NO_ORE;
    for t in TIERS.iter().filter(|t| on(world) && tech::knows(k, t.tech)) {
        for (sum, each) in ore.iter_mut().zip(t.ore) {
            *sum += PUT_BY * adults * each;
        }
    }
    ore
}

/// How far the tools of some people get them, next to stone, on the average.
pub fn together(world: &World, people: &[SimId], what: impl Fn(&Edge) -> f32) -> f32 {
    people.iter().map(|&id| what(at_hand(world, id))).sum::<f32>() / people.len().max(1) as f32
}

// ---- The books ----

/// A set is finished, by a smith or by someone in their spare time.
pub fn forged(world: &mut World, maker: SimId, artifact: Artifact) {
    let Some(t) = rank(artifact) else { return };
    let smith = specialists::is_smith(world.sim(maker));
    world.stats.tools.forged[t] += 1;
    world.stats.tools.by_smiths += smith as u32;
}

/// A set changed hands for food or coin.
pub fn sold(world: &mut World, artifact: Artifact) {
    if let Some(t) = rank(artifact) {
        world.stats.tools.sold[t] += 1;
    }
}

pub fn worn(world: &mut World, artifact: Artifact) {
    if let Some(t) = rank(artifact) {
        world.stats.tools.worn[t] += 1;
    }
}

/// Sets that some people hold, by tier.
pub fn count<'a>(people: impl Iterator<Item = &'a Sim>) -> PerTier {
    let mut held = PerTier::default();
    for s in people {
        for (n, tool) in held.iter_mut().zip(TOOLS) {
            *n += s.goods[tool as usize] as u32;
        }
    }
    held
}

/// Share with tools of metal at hand of the households that farm, and of those who
/// went down a mine this month.
pub fn equipped(world: &World) -> [f32; 2] {
    let share = |of: &dyn Fn(&Sim) -> bool| {
        let (n, with) = world.population().filter(|s| of(s)).fold((0, 0), |(n, with), s| (n + 1, with + held(world, s).is_some() as u32));
        with as f32 / n.max(1) as f32
    };
    [share(&|s| farm::household(world, s.id).is_some() && !s.fields.is_empty()), share(&|s| s.mining > 0.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bondage::Kind;
    use crate::farm::Field;
    use crate::land::{Land, UNREACHABLE};
    use crate::mining::{Deposit, Mine};
    use crate::sim::Sex;
    use crate::specialists::Role;
    use crate::world::Config;
    use crate::{report, rest, trade, wild};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    /// Where the two tribes of `world` camp, three steps apart on an open plain
    /// with woods next to the first.
    const HERE: usize = 27;
    const THERE: usize = 30;
    const WOODS: usize = 26;

    /// Two tribes of fed, single grown-ups who know nothing yet, with ore of every
    /// kind put by.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 2, starting_population: 12, own_metal: false, ..Config::default() };
        let mut w = World::new(cfg, 42);
        let mut terrain = vec![Terrain::Plains; 64];
        terrain[WOODS] = Terrain::Forest;
        *w.land = Land::on(8, 600.0, terrain, &mut ChaCha8Rng::seed_from_u64(1));
        w.land.stock_wild(&mut ChaCha8Rng::seed_from_u64(2));
        for (t, camp) in [(0, HERE), (1, THERE)] {
            let id = w.tribes[t].id;
            (w.tribes[t].cells, w.tribes[t].camp) = (vec![camp], camp);
            w.tribes[t].groves.clear();
            w.tribes[t].resources = [20.0; Deposit::COUNT];
            w.land.owner[camp] = id;
            for m in w.tribes[t].members.clone() {
                let s = w.sim_mut(m);
                (s.age, s.partner, s.patron, s.camp, s.tribe, s.sex) = (300, None, None, camp, id, Sex::Male);
                (s.store, s.grain, s.starvation, s.knows, s.carrying) = (10.0, 0.0, -1.0, 0, None);
                s.wives.clear();
                s.children.clear();
            }
            w.tribes[t].chief = Some(w.tribes[t].members[0]);
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.activate(0);
        (w, a, b)
    }

    fn give(w: &mut World, id: SimId, tool: Artifact) {
        w.sim_mut(id).goods[tool as usize] = 1;
    }

    fn field(cell: usize) -> Field {
        Field { cell, plots: 2, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: Some(0.8), titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    /// Someone who lives by the forge, fed by the chief.
    fn employ(w: &mut World, smith: SimId, employer: SimId, knows: &[Tech]) {
        let s = w.sim_mut(smith);
        (s.role, s.retainer_of, s.service, s.knows) = (Some(Role::Smith), Some(employer), 1.0, tech::with(knows));
    }

    const ALL: [Tech; 4] = [Tech::Copperworking, Tech::BronzeWeapon, Tech::Ironworking, Tech::Steelworking];

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before anyone had metal tools (at 5221805).
        for (farming_tribes, was) in [(0, 0x277e_f49b_u32), (4, 0x9308_8db5)] {
            let mut w = World::new(Config { years: 40, farming_tribes, metal_tools: false, steel: false, lasting_metal: false, ..Config::default().lawful() }, 5);
            let untouched = w.tools_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "{farming_tribes} farming tribes: {:08x}", w.fingerprint());
            assert!(w.tools_rng == untouched, "nobody drew from it");
            assert_eq!(w.stats.tools, Tally::default());
            assert_eq!(count(w.sims.iter()), PerTier::default());
        }
    }

    #[test]
    fn there_are_none_without_mining() {
        let (mut w, a, _) = world();
        give(&mut w, a[0], Artifact::IronTools);
        assert!(on(&w) && at_hand(&w, a[0]).harvest > 1.0);
        for off in [|c: &mut Config| c.metal_tools = false, |c: &mut Config| c.mining = false, |c: &mut Config| c.terrain = false] {
            let cfg = w.cfg.clone();
            off(&mut w.cfg);
            assert!(!on(&w) && *at_hand(&w, a[0]) == STONE);
            w.cfg = cfg;
        }
    }

    #[test]
    fn each_metal_is_better_than_the_last_and_none_is_a_weapon() {
        for pair in TIERS.windows(2) {
            let (a, b) = (pair[0].edge, pair[1].edge);
            assert!(a.harvest < b.harvest && a.heavy < b.heavy && a.clears <= b.clears && a.picks < b.picks && a.builds < b.builds && a.crafts < b.crafts);
            assert!(pair[0].lasts < pair[1].lasts && pair[0].fuel < pair[1].fuel);
        }
        let edge = TIERS[0].edge;
        assert!([edge.harvest, edge.heavy, edge.picks, edge.builds, edge.crafts].iter().all(|&x| x > 1.0), "and copper than stone");
        let (w, ..) = world();
        let mut goods = [0; Artifact::COUNT];
        for (t, tool) in TOOLS.into_iter().enumerate() {
            goods[tool as usize] = 1;
            assert!(tool.is_tool() && !tool.is_metal() && tool.takes_ore() && tool.is_heavy() && tech::can_use(0, tool));
            assert_eq!(better(tool).len(), TIERS.len() - 1 - t);
            assert!(tech::superseded(&w, &goods, TOOLS[0], |_| false) == (t > 0));
        }
        assert_eq!(tech::combat_bonus(&w, Knowledge::MAX, &goods), 1.0);
        assert!(better(Artifact::SteelWeapon).is_empty() && !Artifact::SteelWeapon.is_tool() && !Artifact::IronWeapon.is_tool());
        assert_eq!(first().count(), Artifact::COUNT);
    }

    #[test]
    fn a_household_shares_its_tools_and_so_do_those_it_holds() {
        let (mut w, a, _) = world();
        let (man, wife, slave, other) = (a[1], a[2], a[3], a[4]);
        (w.sim_mut(man).partner, w.sim_mut(wife).partner) = (Some(wife), Some(man));
        w.sim_mut(crate::household::hearth(&w, man)).grain = 8.0;
        assert!(bondage::bind(&mut w, slave, man, Kind::Slave, 1.0));
        give(&mut w, wife, Artifact::BronzeTools);
        for id in [man, wife, slave] {
            assert_eq!(*at_hand(&w, id), TIERS[1].edge);
        }
        assert_eq!(*at_hand(&w, other), STONE);
        // Only those who live by it want any, and only better ones than they have.
        let wants = |w: &World, id: SimId| TOOLS.map(|t| wanted(w, w.sim(id), t));
        assert_eq!([wants(&w, man), wants(&w, other)], [[false; 4]; 2]);
        for id in [man, other] {
            w.sim_mut(id).fields.push(field(HERE));
        }
        assert_eq!([wants(&w, man), wants(&w, other)], [[false, false, true, true], [true; 4]]);
        assert!(wanted(&w, w.sim(a[5]), Artifact::Shield), "nothing else is any business of ours");
        w.sim_mut(a[5]).mining = 0.25;
        assert_eq!(wants(&w, a[5]), [true; 4]);
        w.cfg.steel = false;
        assert_eq!(wants(&w, a[5]), [true, true, true, false]);
        assert!((together(&w, &[man, other], |e| e.picks) - (1.0 + TIERS[1].edge.picks) / 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_smith_equips_the_people_with_the_best_there_is_ore_for() {
        let made = |ore: Ores, wood: f32, knows: &[Tech]| {
            let (mut w, a, _) = world();
            employ(&mut w, a[1], a[0], knows);
            for &id in &a[2..] {
                w.sim_mut(id).fields.push(field(HERE));
            }
            w.land.wild.as_mut().unwrap().stock.iter_mut().for_each(|s| s[wild::PLANTS] = wood);
            w.tribe.resources = ore;
            smith_stage(&mut w);
            let first = count([w.sim(a[1])].into_iter());
            for _ in 0..20 {
                w.sim_mut(a[1]).jobs = 0;
                smith_stage(&mut w);
            }
            let sets = count(a.iter().map(|&id| w.sim(id)));
            assert_eq!(sets, w.stats.tools.forged);
            assert_eq!(sets.iter().sum::<u32>(), w.stats.tools.by_smiths);
            assert!(w.tribe.resources.iter().all(|&x| x >= 0.0));
            let paid = a.iter().map(|&id| 10.0 - w.sim(id).store).sum::<f32>();
            (first, sets, paid > 0.0, w.tribe.resources)
        };
        let plenty = [20.0; Deposit::COUNT];
        let (first, sets, paid, _) = made(plenty, 1.0, &ALL);
        assert_eq!((first, sets, paid), ([0, 0, 0, 1], [0, 0, 0, 11], true), "their own first, and none for the idle chief");
        assert_eq!(made(plenty, 1.0, &ALL[..3]).1, [0, 0, 11, 0]);
        assert_eq!(made(plenty, 1.0, &ALL[..2]).1, [0, 11, 0, 0]);
        assert_eq!(made([20.0, 0.0, 0.0, 0.0, 0.0], 1.0, &ALL).1, [11, 0, 0, 0], "no tin and no iron");
        assert_eq!(made(plenty, 0.0, &ALL).1, [0; 4], "no charcoal");
        assert_eq!(made(plenty, 1.0, &[Tech::Cultivation]).1, [0; 4]);
        let (_, sets, _, left) = made([0.0, 0.0, 0.5, 0.0, 0.0], 1.0, &ALL);
        assert!(sets == [0, 0, 0, 2] && (left[2] - 0.1).abs() < 1e-5, "{sets:?} {left:?}");
    }

    #[test]
    fn whoever_knows_how_makes_their_own_even_where_nobody_arms() {
        for war_prep in [true, false] {
            let (mut w, a, _) = world();
            w.cfg.war_prep = war_prep;
            w.sim_mut(a[1]).knows = tech::with(&[Tech::Copperworking]);
            w.sim_mut(a[1]).fields.push(field(HERE));
            let made = |w: &World| [Artifact::CopperTools, Artifact::CopperWeapon].map(|x| w.sim(a[1]).goods[x as usize]);
            rest::spend_free_time(&mut w, &a, &vec![0.1; a.len()]);
            assert_eq!(made(&w), [1, 0], "a living first");
            for _ in 0..8 {
                w.sim_mut(a[1]).starvation = -1.0;
                rest::spend_free_time(&mut w, &a, &vec![0.1; a.len()]);
            }
            assert_eq!(made(&w), [1, war_prep as u8]);
            assert_eq!((w.stats.tools.forged, w.stats.tools.by_smiths), ([1, 0, 0, 0], 0));
            assert!(war_prep || w.stats.train_time == 0.0);
        }
    }

    // ---- What they are good for ----

    #[test]
    fn farmers_reap_more_and_clear_more_and_make_something_of_the_forest() {
        // What a plot would bring on the plain and in the woods, and plots cleared at once.
        let farms = |tool: Option<Artifact>, smithy: bool| {
            let (mut w, a, _) = world();
            (w.tribe.cells, w.land.owner[WOODS]) = (vec![HERE, WOODS], w.tribe.id);
            if smithy {
                w.sim_mut(a[5]).knows = tech::with(&[Tech::Ironworking]);
            }
            // Mouths enough that they want more land than they can clear.
            for wife in [a[2], a[3], a[4]] {
                (w.sim_mut(wife).sex, w.sim_mut(wife).partner, w.sim_mut(wife).brought) = (Sex::Female, Some(a[1]), 0.1);
            }
            (w.sim_mut(a[1]).partner, w.sim_mut(a[1]).wives) = (Some(a[2]), vec![a[3], a[4]]);
            let s = w.sim_mut(a[1]);
            (s.knows, s.grain, s.seed, s.brought) = (tech::with(&[Tech::GrindingStone, Tech::Cultivation, Tech::Granary]), 40.0, 0.8, 0.1);
            if let Some(tool) = tool {
                give(&mut w, a[1], tool);
            }
            let brings = [HERE, WOODS].map(|c| farm::crop_on(&w, &a[1..2], 0.8, c, 0.8));
            while !farm::before_sowing(&w) {
                w.month += 1;
            }
            farm::farm_stage(&mut w);
            let plots: u32 = w.sim(a[1]).fields.iter().map(|f| f.plots).sum();
            let had = w.sim(a[1]).grain;
            for _ in 0..8 {
                w.month += 1;
                w.sim_mut(a[1]).starvation = -1.0;
                farm::farm_stage(&mut w);
            }
            (brings, plots, (w.sim(a[1]).grain - had) / plots.max(1) as f32, w.stats.tools.grain)
        };
        let stone = farms(None, false);
        assert_eq!((stone.1, stone.3), (2, 0.0));
        assert_eq!(farms(None, true), stone, "knowing iron does nothing by itself");
        let mut last = stone;
        for tier in TIERS {
            let with = farms(Some(tier.artifact), false);
            assert!(with.0[0] > last.0[0] && with.0[1] > last.0[1] && with.2 > last.2 && with.3 > last.3, "{}: {with:?} after {last:?}", tier.name);
            assert!(with.0[1] / with.0[0] > last.0[1] / last.0[0], "most in the woods");
            assert_eq!(with.1, 2 + tier.edge.clears);
            last = with;
        }
    }

    #[test]
    fn miners_get_more_out_of_the_rock_but_not_out_of_a_salt_pan() {
        let digs = |tool: Option<Artifact>, kind: Deposit, rock: bool| {
            let (mut w, a, _) = world();
            w.tribe.resources = NO_ORE;
            w.land.mines = vec![Mine { cell: HERE, kind, initial: 500.0, reserves: 500.0, opened: None, exhausted: false, depth: 0.0, miners: 0, slaves: 0, last_yield: 0.0, rock }];
            w.sim_mut(a[0]).knows = tech::with(&[Tech::Copperworking, Tech::Saltmaking]);
            // The bound use what their holder has.
            let mouths = (a.len() - 8) as f32;
            w.sim_mut(a[0]).grain = 5.0 + mouths * (2.0 + mouths);
            for &id in &a[8..] {
                assert!(bondage::bind(&mut w, id, a[0], Kind::Slave, 1.0));
            }
            if let Some(tool) = tool {
                a[..8].iter().for_each(|&id| give(&mut w, id, tool));
            }
            mining::month(&mut w);
            let m = &w.land.mines[0];
            assert!(m.slaves > 0);
            (m.last_yield / (m.slaves as f32 * 0.5 + m.miners as f32 * 0.25), w.stats.tools.ore)
        };
        let (stone, none) = digs(None, Deposit::Copper, true);
        assert_eq!(none, 0.0);
        for tier in TIERS {
            let (each, more) = digs(Some(tier.artifact), Deposit::Copper, true);
            assert!((each / stone - tier.edge.picks).abs() < 1e-4 && more > 0.0, "{}: {each} {stone}", tier.name);
        }
        assert_eq!(digs(Some(Artifact::IronTools), Deposit::Salt, false), digs(None, Deposit::Salt, false));
    }

    #[test]
    fn a_mason_directs_the_work_whoevers_month_it_is() {
        let (mut w, a, _) = world();
        (w.cfg.castes, w.cfg.advanced_tech) = (true, true);
        let paces = |w: &mut World| {
            let during = tech::mason_pace(w, a[1]);
            w.activate(0);
            let after = tech::mason_pace(w, a[1]);
            w.activate(0);
            [during, after]
        };
        let [plain, same] = paces(&mut w);
        assert_eq!(plain, same);
        w.learn(a[0], tech::with(&[Tech::Masonry]));
        let [during, after] = paces(&mut w);
        assert!(during > plain && during == after, "{plain} {during} {after}");
    }

    #[test]
    fn builders_and_craftsmen_get_on_faster() {
        let (mut w, a, _) = world();
        w.sim_mut(a[1]).knows = tech::with(&[Tech::Ironworking]);
        assert_eq!([tech::iron_tools(&w, a[1]), tech::mason_pace(&w, a[1])], [1.0; 2], "knowing iron does nothing by itself");
        for tier in TIERS {
            w.sim_mut(a[1]).goods = [0; Artifact::COUNT];
            give(&mut w, a[1], tier.artifact);
            assert_eq!([tech::iron_tools(&w, a[1]), tech::mason_pace(&w, a[1])], [tier.edge.crafts, tier.edge.builds]);
        }
        w.cfg.metal_tools = false;
        assert_eq!([tech::iron_tools(&w, a[1]), tech::mason_pace(&w, a[1])], [1.25, 1.0], "as it was");
    }

    #[test]
    fn tools_wear_out_and_a_smith_replaces_them() {
        let (mut w, a, _) = world();
        for (t, tool) in TOOLS.into_iter().enumerate() {
            w.sim_mut(a[2 + t]).goods[tool as usize] = 200;
        }
        for _ in 0..24 {
            tech::tech_stage(&mut w);
        }
        for (t, tier) in TIERS.iter().enumerate() {
            let left = 200.0 * (1.0 - 1.0 / tier.lasts).powi(24);
            let has = w.sim(a[2 + t]).goods[tier.artifact as usize] as f64;
            assert!((has - left).abs() < 25.0, "{}: {has}, not {left}", tier.name);
            assert_eq!(w.stats.tools.worn[t], 200 - has as u32);
        }
        // A farmer whose set breaks has another before long.
        employ(&mut w, a[1], a[0], &[Tech::Copperworking]);
        w.sim_mut(a[6]).fields.push(field(HERE));
        let (mut without, forged) = (0, w.stats.tools.forged[0]);
        for _ in 0..600 {
            a.iter().for_each(|&id| (w.sim_mut(id).store, w.sim_mut(id).starvation) = (10.0, -1.0));
            w.tribe.resources = [20.0; Deposit::COUNT];
            tech::tech_stage(&mut w);
            without += (w.sim(a[6]).goods[Artifact::CopperTools as usize] == 0) as u32;
        }
        assert!(w.stats.tools.forged[0] - forged > 5 && without < 60, "{without} months without");
    }

    #[test]
    fn tools_and_the_ore_for_them_go_abroad() {
        let (mut w, a, b) = world();
        let plain = {
            w.cfg.metal_tools = false;
            let plain = mining::dealings(&w, 1);
            w.cfg.metal_tools = true;
            plain
        };
        w.sim_mut(b[0]).knows = tech::with(&[Tech::Ironworking]);
        w.tribes[1].resources = NO_ORE;
        let short = mining::dealings(&w, 1).1;
        assert!(short[Deposit::Iron as usize] > 3.0 + 0.2 * 12.0 && plain.1[Deposit::Iron as usize] == 0.0, "{short:?}");
        w.sim_mut(b[0]).knows = 0;
        w.activate(0);
        employ(&mut w, a[1], a[0], &ALL[..1]);
        w.shift_relation(w.tribes[0].id, w.tribes[1].id, 0.8);
        assert!(w.land.distance(HERE, THERE) < UNREACHABLE);
        w.sim_mut(b[1]).fields.push(field(THERE));
        for _ in 0..30 {
            a.iter().chain(&b).for_each(|&id| w.sim_mut(id).starvation = 0.0);
            w.sim_mut(b[0]).store = 100.0;
            w.month += 1;
            trade::dawn(&mut w);
            trade::month(&mut w);
        }
        assert_eq!(w.sim(b[1]).goods[Artifact::CopperTools as usize], 1);
        assert_eq!((w.stats.tools.sold, w.stats.tools.forged), ([1, 0, 0, 0], [1, 0, 0, 0]));
    }

    // ---- Whole worlds ----

    #[test]
    fn a_whole_world_works_with_metal_and_keeps_its_books() {
        let run = || {
            let mut w = World::new(Config { years: 90, farming_tribes: 4, tech_eras: false, earthworks: false, coastal_readiness: false, ..Config::default() }, 1);
            w.run();
            w
        };
        let (w, again) = rayon::join(run, run);
        let t = &w.stats.tools;
        let held = count(w.population());
        for k in 0..TIERS.len() {
            // Some are buried, or left by the dead of peoples that are gone.
            assert!(t.forged[k] >= t.worn[k] + held[k] && t.sold[k] <= 2 * t.forged[k], "{t:?} {held:?}");
        }
        assert!(t.forged[0] > 20 && t.worn[0] > 0 && t.sold.iter().sum::<u32>() > 0 && t.by_smiths > 0 && t.grain > 0.0 && t.ore > 0.0, "{t:?}");
        assert!(equipped(&w)[0] > 0.1, "ordinary farmers have them");
        let last = w.stats.yearly.last().unwrap();
        assert_eq!((last.tools_forged, last.tools_held, last.tooled), (t.forged, held, equipped(&w)));
        assert_eq!((w.fingerprint(), t), (again.fingerprint(), &again.stats.tools));
    }

    #[test]
    fn steel_goes_into_tools_as_well_once_someone_works_it_out() {
        let mut w = World::new(Config { years: 105, farming_tribes: 4, ..Config::default().lawful() }, 16);
        w.run();
        let found = w.stats.first_invented[Tech::Steelworking as usize].as_ref().expect("steel by now").0;
        let years = &w.stats.yearly;
        let first = years.iter().find(|y| y.tools_forged[3] > 0).expect("and tools of it");
        assert!(first.year >= found && first.tools_forged[2] > 0, "iron came before");
        assert!(w.stats.mining.steel_weapons > 0);
    }

    #[test]
    fn the_yearly_table_tells_of_tools_only_where_there_are_any() {
        let table = |metal_tools: bool| {
            let mut w = World::new(Config { years: 2, metal_tools, ..Config::default() }, 3);
            w.run();
            let mut out = Vec::new();
            report::write_csv(&[w], &mut out).unwrap();
            let rows: Vec<Vec<String>> = String::from_utf8(out).unwrap().lines().map(|l| l.split(',').map(str::to_string).collect()).collect();
            assert!(rows.iter().all(|r| r.len() == rows[0].len()));
            rows[0].clone()
        };
        let (with, without) = (table(true), table(false));
        assert_eq!(with.len(), without.len() + 2 * TIERS.len() + 2);
        let at = with.iter().position(|c| c.contains("_tools_")).expect("tools");
        assert!(with[..at] == without[..at] && with.ends_with(&without[at..]) && with.contains(&"iron_tools_held".to_string()));
    }
}
