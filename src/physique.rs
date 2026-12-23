//! How long people can keep going, how sparing their bodies are with food, and what
//! heavy work costs them.
//!
//! Endurance is not strength: those who have it walk further from camp, wear down
//! big game, get more done in a field and arrive at a battle fresher, but fight no
//! better for it. They are lean, and starve sooner. Sparing bodies burn less and
//! store more fat, so they get through a famine, but they conceive less readily and
//! are quick to feel the cold.
//!
//! What everyone eats covers an ordinary month of gathering. Hunting big game,
//! tending fields and herds, digging and building walls take more out of people than
//! that, by the time they give it. Training, tinkering and making gear do as well
//! (see `rest`, `tech`), and are counted there.

use crate::camp;
use crate::genes::{Makeup, MIDDLING, Polygene};
use crate::land::UNREACHABLE;
use crate::sim::{Sim, SimId};
use crate::world::World;
use rand::Rng;

/// Food a whole month of each kind of heavy work takes on top.
pub const HUNT: f32 = 0.05;
pub const FIELD: f32 = 0.10;
pub const HERD: f32 = 0.03;
pub const MINE: f32 = 0.15;
pub const BUILD: f32 = 0.15;
/// What is left of what people eat otherwise, once that is reckoned apart: about as
/// much less as heavy work takes on average.
const IDLE: f32 = 0.98;
/// How much less food heavy work takes out of those who can keep going longest than
/// out of those who can't.
const EASE: f32 = 0.4;
/// How much less of their time they lose to walking, how much more big game they
/// bring in, and how much more they get done in a field.
const LEGS: f32 = 0.5;
const CHASE: f32 = 0.2;
const TOIL: f32 = 0.16;
/// Strength an army without any endurance loses with every step of its march, and
/// how many steps tell.
const WEARY: f32 = 0.04;
const FAR: usize = 6;
/// How much less food debt they survive.
const LEAN: f32 = 0.1;

/// How much less the most sparing bodies burn than the least, how much more food
/// debt they survive, how much less readily they conceive, and how many degrees
/// warmer they like it.
const SPARING: f32 = 0.08;
const FAT: f32 = 0.2;
const BARREN: f32 = 0.2;
const CHILL: f32 = 3.0;

/// Food burnt on heavy work over the run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub hunting: f64,
    pub fields: f64,
    pub herds: f64,
    pub mines: f64,
    pub walls: f64,
}

impl Tally {
    pub fn food(&self) -> f64 {
        self.hunting + self.fields + self.herds + self.mines + self.walls
    }
}

/// 1 for middling genes, and `span` more from one end of the range to the other.
fn over(value: f32, span: f32) -> f32 {
    1.0 + span * (value - MIDDLING) / 100.0
}

/// What is left of what someone would eat in a month, before any heavy work.
pub fn at_rest(world: &World) -> f32 {
    if world.cfg.physique { IDLE } else { 1.0 }
}

/// How much of what others burn someone's body gets by on.
pub fn burns(s: &Sim) -> f32 {
    over(s.makeup.thrift, -SPARING)
}

/// How much food debt someone survives, next to others.
pub fn fat(s: &Sim) -> f32 {
    over(s.makeup.thrift, FAT) * over(s.makeup.endurance, -LEAN)
}

/// How readily a woman conceives, next to others.
pub fn conceives(s: &Sim) -> f32 {
    over(s.makeup.thrift, -BARREN)
}

/// How many degrees warmer than others someone likes it.
pub fn chill(s: &Sim) -> f32 {
    CHILL * (s.makeup.thrift - MIDDLING) / 100.0
}

/// How much more big game someone brings in for being able to keep after it.
pub fn chase(s: &Sim) -> f32 {
    over(s.makeup.endurance, CHASE)
}

/// How much more someone gets done in a field.
pub fn toil(s: &Sim) -> f32 {
    over(s.makeup.endurance, TOIL)
}

/// Share of a month's foraging someone gets done, where walking leaves others
/// `time` of it.
pub fn reach(world: &World, s: &Sim, time: f32) -> f32 {
    if world.cfg.physique { 1.0 - (1.0 - time) * over(s.makeup.endurance, -LEGS) } else { time }
}

/// Food a share of a month of some heavy work takes out of someone.
pub fn cost(s: &Sim, work: f32, time: f32) -> f32 {
    work * time * over(s.makeup.endurance, -EASE)
}

/// What a march to a battlefield leaves of someone's strength.
pub fn after_march(world: &World, id: SimId, to: Option<usize>) -> f32 {
    let s = world.sim(id);
    let steps = match to {
        Some(at) if world.cfg.physique && s.camp != camp::NO_CAMP => camp::distance(world, s.camp, at),
        _ => 0,
    };
    // Over the sea they are rowed there.
    let steps = if steps >= UNREACHABLE { 0 } else { steps.min(FAR) };
    1.0 - WEARY * steps as f32 * (1.0 - s.makeup.endurance / 100.0)
}

/// Someone gave this share of the month to big game.
pub(crate) fn hunted(world: &mut World, id: SimId, time: f32) {
    let taken = cost(world.sim(id), HUNT, time);
    world.sim_mut(id).starvation += taken;
    world.stats.physique.hunting += taken as f64;
}

/// Someone gave this share of the month to a wall.
pub(crate) fn built(world: &mut World, id: SimId, time: f32) {
    let taken = cost(world.sim(id), BUILD, time);
    world.sim_mut(id).starvation += taken;
    world.stats.physique.walls += taken as f64;
}

/// What this month's work in fields, herds and mines takes out of the people of the
/// active tribe.
pub(crate) fn exert(world: &mut World, members: &[SimId]) {
    if !world.cfg.physique {
        return;
    }
    for &id in members {
        let s = world.sim(id);
        let time = s.spare_time();
        let [field, herd, mine] = [(FIELD, s.farming), (HERD, s.herding), (MINE, s.mining)].map(|(work, share)| cost(s, work, time * share));
        world.sim_mut(id).starvation += field + herd + mine;
        let t = &mut world.stats.physique;
        t.fields += field as f64;
        t.herds += herd as f64;
        t.mines += mine as f64;
    }
}

const BOTH: [usize; 2] = [Makeup::ENDURANCE, Makeup::THRIFT];

/// Founders have any endurance and any thrift, like most other traits.
pub(crate) fn found(world: &mut World, members: &[SimId]) {
    if !world.cfg.physique {
        return;
    }
    for &id in members {
        for which in BOTH {
            let target = world.physique_rng.gen_range(1.0..=100.0);
            let genes = Polygene::founder(target, &mut world.physique_rng);
            world.sim_mut(id).makeup.set(which, genes);
        }
    }
}

/// A child gets both from both parents.
pub(crate) fn inherit(world: &mut World, child: SimId, mother: SimId, father: SimId) {
    if !world.cfg.physique {
        return;
    }
    for which in BOTH {
        let [m, f] = [mother, father].map(|p| world.sim(p).makeup.genes(which));
        let genes = Polygene::inherit(m, f, world.cfg.mutation_rate, &mut world.physique_rng);
        world.sim_mut(child).makeup.set(which, genes);
    }
}

/// Mean endurance and thrift of the living.
pub fn of_all(world: &World) -> (f32, f32) {
    let mut sums = (0.0, 0.0);
    let mut n = 0.0f32;
    for s in world.population() {
        sums = (sums.0 + s.makeup.endurance, sums.1 + s.makeup.thrift);
        n += 1.0;
    }
    if n > 0.0 { (sums.0 / n, sums.1 / n) } else { (MIDDLING, MIDDLING) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food;
    use crate::genes::Trait;
    use crate::wild::BIG;
    use crate::world::Config;
    use crate::{farm, intertribal, wild};

    /// The only tribe, which is the active one: well-fed grown-ups who are all alike.
    fn world(cfg: Config) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { physique: true, ..cfg }, 4);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.makeup, s.starvation, s.partner, s.patron, s.labour, s.foraged) = (Makeup::default(), -1.0, None, None, 1.0, 1.0);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        w.activate(0);
        (w, m)
    }

    #[test]
    fn middling_bodies_are_as_people_were_before() {
        let (w, m) = world(Config::bare());
        let s = w.sim(m[0]);
        assert_eq!((burns(s), fat(s), conceives(s), chill(s), chase(s), toil(s)), (1.0, 1.0, 1.0, 0.0, 1.0, 1.0));
        assert!((reach(&w, s, 0.6) - 0.6).abs() < 1e-6);
    }

    #[test]
    fn those_with_endurance_get_more_done_and_fight_no_better() {
        let (mut w, m) = world(Config { depletion: true, ..Config::bare() });
        (w.sim_mut(m[0]).makeup.endurance, w.sim_mut(m[1]).makeup.endurance) = (90.0, 10.0);
        let [keen, slack] = [m[0], m[1]].map(|id| w.sim(id));
        assert_eq!(keen.combat_power(&w), slack.combat_power(&w));
        assert_eq!(keen.combat_stat(Trait::Strength), slack.combat_stat(Trait::Strength));
        // Far from camp, after big game, and in a field.
        assert!(reach(&w, keen, 0.5) > reach(&w, slack, 0.5) + 0.15 && reach(&w, keen, 1.0) == 1.0);
        assert!(toil(keen) > 1.1 * toil(slack));
        let [a, b] = [m[0], m[1]].map(|id| wild::efforts_by_source(&w, &[id]));
        assert!(a[BIG] > 1.1 * b[BIG]);
        // They have less to live on when there is nothing to eat.
        assert!(keen.starvation_limit() < 0.95 * slack.starvation_limit());
        assert!(cost(keen, FIELD, 1.0) < cost(slack, FIELD, 1.0));
    }

    #[test]
    fn a_long_march_tires_those_without_endurance_most() {
        let (mut w, m) = world(Config { grid: 8, camps: true, ..Config::bare() });
        (w.sim_mut(m[0]).makeup.endurance, w.sim_mut(m[1]).makeup.endurance) = (90.0, 10.0);
        for &id in &m[..2] {
            w.sim_mut(id).camp = 0;
        }
        let left = |w: &World, id: SimId, at: usize| after_march(w, id, Some(at));
        assert_eq!((left(&w, m[0], 0), left(&w, m[1], 0)), (1.0, 1.0), "fresh at home");
        assert!(left(&w, m[1], 1) > left(&w, m[1], 4), "further is worse");
        assert!(left(&w, m[0], 4) > 0.97 && left(&w, m[1], 4) < 0.9);
        assert_eq!(left(&w, m[1], 6), left(&w, m[1], 7), "up to a point");
        assert_eq!(after_march(&w, m[1], None), 1.0);
        w.cfg.physique = false;
        assert_eq!(left(&w, m[1], 7), 1.0);
        w.cfg.physique = true;
        // It tells in battle.
        let won = |endurance: f32| {
            (0..400)
                .filter(|&i| {
                    let (mut w, m) = world(Config { grid: 8, camps: true, ..Config::bare() });
                    w.rng = rand::SeedableRng::seed_from_u64(i);
                    let (far, near) = m.split_at(10);
                    for &id in &m {
                        w.sim_mut(id).makeup.endurance = endurance;
                        w.sim_mut(id).camp = if far.contains(&id) { 0 } else { 6 };
                    }
                    intertribal::battle(&mut w, far, near, (0.5, 0.5), (1.0, 1.0), (0.0, 1.0, Some(6)), "a test")
                })
                .count()
        };
        let (keen, slack) = (won(100.0), won(0.0));
        assert!(keen > slack + 20, "won {keen} against {slack}");
    }

    #[test]
    fn heavy_work_takes_food_and_gathering_does_not() {
        let (mut w, m) = world(Config { depletion: true, ..Config::bare() });
        w.sim_mut(m[0]).farming = 0.5;
        w.sim_mut(m[1]).mining = 0.5;
        w.sim_mut(m[2]).herding = 0.5;
        exert(&mut w, &m[..4]);
        let taken = [0, 1, 2, 3].map(|i| w.sim(m[i]).starvation + 1.0);
        for (taken, work) in taken.into_iter().zip([FIELD, MINE, HERD, 0.0]) {
            assert!((taken - 0.5 * work).abs() < 1e-6, "{taken} for {work}");
        }
        // Big game takes some, and nobody pays for what they gather.
        let after = |w: &mut World, stock: [f32; wild::SOURCES], id: SimId| {
            w.sim_mut(id).starvation = -1.0;
            w.tribe.returns = stock;
            wild::harvest(w, &[id], &[1.0], &mut [[0.0; crate::diet::SOURCES]]);
            w.sim(id).starvation + 1.0
        };
        assert_eq!(after(&mut w, [0.0, 0.0, 1.0], m[4]), 0.0);
        let hunted = after(&mut w, [1.0, 0.0, 0.0], m[4]);
        assert!(hunted > 0.5 * HUNT && hunted < FIELD, "{hunted}");
        // Building a wall does, for the time it takes.
        built(&mut w, m[5], 0.5);
        assert!((w.sim(m[5]).starvation + 1.0 - 0.5 * BUILD).abs() < 1e-6);
        assert!(w.stats.physique.walls > 0.0 && w.stats.physique.fields > 0.0 && w.stats.physique.hunting > 0.0);
        w.cfg.physique = false;
        w.sim_mut(m[0]).starvation = -1.0;
        exert(&mut w, &m[..1]);
        assert_eq!(w.sim(m[0]).starvation, -1.0);
    }

    #[test]
    fn fields_ask_less_time_of_those_who_can_keep_going() {
        let time = |endurance: f32| {
            let (mut w, m) = world(Config::bare());
            let s = w.sim_mut(m[0]);
            s.makeup.endurance = endurance;
            (s.knows, s.starvation, s.foraged, s.brought, s.grain, s.seed) = (crate::tech::with(&[crate::tech::Tech::Cultivation]), 0.5, 0.5, 0.5, 3.0, 1.0);
            for _ in 0..12 {
                farm::farm_stage(&mut w);
                w.month += 1;
                if w.sim(m[0]).farming > 0.0 {
                    break;
                }
            }
            (w.sim(m[0]).farming, w.sim(m[0]).fields.iter().map(|f| f.plots).sum::<u32>())
        };
        let (keen, slack) = (time(100.0), time(0.0));
        assert!(keen.1 > 0 && keen.1 == slack.1 && keen.0 < 0.9 * slack.0, "{keen:?} against {slack:?}");
    }

    #[test]
    fn sparing_bodies_get_by_on_less_and_have_fewer_children() {
        let (mut w, m) = world(Config::bare());
        (w.sim_mut(m[0]).makeup.thrift, w.sim_mut(m[1]).makeup.thrift) = (100.0, 0.0);
        let [thrifty, not] = [m[0], m[1]].map(|id| w.sim(id));
        assert!(food::need(&w, m[0]) < 0.95 * food::need(&w, m[1]));
        assert!(thrifty.starvation_limit() > 1.15 * not.starvation_limit());
        assert!(conceives(thrifty) < 0.85 * conceives(not));
        assert!(crate::climate::comfort(thrifty) > crate::climate::comfort(not) + 2.0, "and they feel the cold");
    }

    #[test]
    fn famine_favours_thrift_and_plenty_does_not() {
        let change = |cfg: &dyn Fn() -> Config, runs: u64| {
            let one = |seed: u64| {
                let mut w = World::new(Config { physique: true, farming: false, ..cfg() }, seed);
                let before = of_all(&w).1;
                w.run();
                (of_all(&w).1 - before, of_all(&w).1)
            };
            let all: Vec<(f32, f32)> = (0..runs).map(one).collect();
            (all.iter().map(|x| x.0).sum::<f32>() / runs as f32, all.iter().map(|x| x.1).fold(0.0, f32::max))
        };
        // Nothing keeps, and there is little of it; or there is more than anyone can eat.
        let lean = change(&|| Config { capacity: 100.0, spoilage: 0.3, years: 200, ..Config::bare() }, 16);
        let rich = change(&|| Config { capacity: 5000.0, years: 80, ..Config::bare() }, 8);
        assert!(lean.0 > 2.5 && lean.0 > rich.0 + 2.5, "{lean:?} against {rich:?}");
        assert!(rich.1 < 80.0, "far from as high as it goes: {rich:?}");
    }
}
