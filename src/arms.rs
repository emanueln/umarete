//! Better ways to fight: bows of horn and sinew, armor of bronze and of iron rings, cavalry, and
//! engines to break a wall with.
//!
//! **The composite bow** is wood, horn and sinew glued together and left to dry for a year. It shoots
//! further than any other, and is short enough to use from a horse or a chariot, so
//! herders come to it before others do. It takes no metal, which suits those who have
//! none.
//!
//! **Bronze armor** is scales or plate on leather. Nothing before iron stops a blade as well, and it
//! takes as much metal as two swords, so chiefs and captains have it, and a few of those who are
//! sworn to them. **Mail** comes to armorers who can work iron: nearly as good, and cheap enough
//! for anybody who follows them.
//!
//! **Cavalry** is what riders are with a bit, a saddle and a captain who has them drill:
//! they hold together in a charge, and go where no chariot can. A people that has it builds no more
//! chariots. **Siege engines** are rams, towers and mines: a wall is worth less than half against
//! those who bring them, though not in a raid, which is over before one could be built.
//!
//! What a people has of the last two is worked out once a month (`Tribe::arsenal`). Without
//! all this, as with `--no-arms`, nobody ever comes to it. Rolls are on `World::arms_rng`.

use crate::herds::{self, Mount};
use crate::nobility;
use crate::sim::SimId;
use crate::specialists;
use crate::tech::{self, Artifact, Tech};
use crate::urban;
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people};

pub const TECHS: [Tech; 4] = [Tech::CompositeBow, Tech::BronzeArmor, Tech::Cavalry, Tech::Siegecraft];

/// What each adds in a fight.
pub(crate) const BOW: f32 = 1.3;
pub(crate) const PLATE: f32 = 1.55;
pub(crate) const MAIL: f32 = 1.45;
/// How much more an archer with such a bow is worth on horseback or in a chariot.
const FROM_THE_SADDLE: f32 = 1.15;
/// How well a wall holds against engines, next to one that nobody has any for, and
/// how many it takes to build and man them.
const BREACHED: f32 = 0.4;
const CREW: usize = 12;
/// Horses in a people's hands from which it is as likely as can be to come to
/// cavalry, and weapons of bronze, iron or steel from which it is to come to armor.
const HERD: f64 = 20.0;
const FORGED: f64 = 10.0;

/// How a people goes to war.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arsenal {
    pub cavalry: bool,
    pub engines: bool,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Bows, suits of bronze and of mail made.
    pub bows: u32,
    pub plate: u32,
    pub mail: u32,
    /// Battles with cavalry in them, and those its side won.
    pub charges: u32,
    pub charges_won: u32,
    /// Battles with engines against a wall, and those the wall fell in.
    pub engines: u32,
    pub breached: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.arms && world.cfg.advanced_tech && world.cfg.war_prep
}

/// Whether one of these can be known in this world.
pub(crate) fn allowed(world: &World, t: Tech) -> bool {
    on(world)
        && match t {
            Tech::CompositeBow => world.cfg.husbandry,
            Tech::Cavalry => world.cfg.horses,
            Tech::Siegecraft => world.cfg.camps,
            _ => true,
        }
}

fn anyone(world: &World, tribe: &Tribe, t: Tech) -> bool {
    tech::any_masters(world, &tribe.members, t)
}

/// How much sooner than by the usual chance someone would work one of these out: the bow comes to
/// herders and most of all to nomads, armor to smiths who already forge bronze, iron or steel
/// blades, cavalry to those with horses and iron for bits, and engines to masons who know iron.
pub(crate) fn use_for(world: &World, id: SimId, t: Tech) -> f64 {
    if !allowed(world, t) {
        return 0.0;
    }
    let tribe = &world.tribe;
    let steppe = if tribe.nomads { 3.0 } else { 1.0 };
    match t {
        Tech::CompositeBow => {
            let keeps = herds::kept_by(world, &tribe.members);
            if keeps.iter().sum::<f32>() < 1.0 { 0.0 } else { steppe * (1.0 + (keeps[herds::HORSES] as f64 / HERD).min(1.0)) }
        }
        Tech::BronzeArmor => {
            let blades: u32 = world
                .tribe_population(tribe)
                .map(|s| {
                    s.goods[Artifact::BronzeWeapon as usize] as u32
                        + s.goods[Artifact::IronWeapon as usize] as u32
                        + s.goods[Artifact::SteelWeapon as usize] as u32
                })
                .sum();
            4.0 * (blades as f64 / FORGED).min(1.0)
        }
        Tech::Cavalry if anyone(world, tribe, Tech::Ironworking) => 4.0 * steppe * (herds::kept_by(world, &tribe.members)[herds::HORSES] as f64 / HERD).min(1.0),
        Tech::Siegecraft if anyone(world, tribe, Tech::Ironworking) => 1.0 + 2.0 * urban::tier(world, world.sim(id).camp) as u32 as f64,
        _ => 0.0,
    }
}

/// What the active tribe has to go to war with.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let has = |t: Tech| anyone(world, &world.tribe, t);
    let now = Arsenal { cavalry: has(Tech::Cavalry), engines: has(Tech::Siegecraft) };
    world.tribe.arsenal = now;
}

/// Whether someone who could smith knows what a thing takes, and it is known in this
/// world at all: bronze plate takes bronze blades, and rings are of iron. `None` stands
/// for the active tribe.
pub(crate) fn can_work(world: &World, t: Option<usize>, artifact: Artifact) -> bool {
    let tribe: &Tribe = t.map_or(&world.tribe, |t| &world.tribes[t]);
    match artifact {
        Artifact::BronzeArmor => anyone(world, tribe, Tech::BronzeWeapon),
        Artifact::Mail => anyone(world, tribe, Tech::Ironworking),
        _ => true,
    }
}

/// Whether anybody has ever made one, so that others may want it.
pub(crate) fn heard_of(world: &World, artifact: Artifact) -> bool {
    let t = &world.stats.arms;
    match artifact {
        Artifact::CompositeBow => t.bows > 0,
        Artifact::BronzeArmor => t.plate > 0,
        Artifact::Mail => t.mail > 0,
        _ => true,
    }
}

/// Whether a patron finds armor too good for someone else: bronze is for those of rank and
/// the patron's own sworn.
pub(crate) fn too_dear(world: &World, payer: SimId, who: SimId, artifact: Artifact) -> bool {
    artifact == Artifact::BronzeArmor && who != payer && !nobility::noble(world, who) && warbands::of(world, who).is_none_or(|b| world.warbands[b].captain != payer)
}

/// Whether someone has a use for a chariot still.
pub(crate) fn drives(world: &World, id: SimId) -> bool {
    !of_tribe(world, id).cavalry
}

fn of_tribe(world: &World, id: SimId) -> Arsenal {
    if !on(world) {
        return Arsenal::default();
    }
    let tribe = world.sim(id).tribe;
    if world.tribe.id == tribe {
        return world.tribe.arsenal;
    }
    world.tribe_index(tribe).map_or_else(Arsenal::default, |t| world.tribes[t].arsenal)
}

/// How someone who has a horse goes into a fight.
pub(crate) fn mounted(world: &World, id: SimId, mount: Mount) -> Mount {
    if of_tribe(world, id).cavalry { Mount::Cavalry } else { mount }
}

/// How much harder someone fights who can shoot from the saddle.
pub(crate) fn mounted_archer(world: &World, id: SimId, mount: Mount) -> f32 {
    let s = world.sim(id);
    if mount != Mount::Foot && tech::has(&s.goods, Artifact::CompositeBow) && tech::can_use(s.knows, Artifact::CompositeBow) { FROM_THE_SADDLE } else { 1.0 }
}

/// How well walls hold against tribe `a` when it comes to stay, with so many of them.
pub(crate) fn walls_against(world: &World, a: usize, party: usize) -> f32 {
    if world.tribes[a].arsenal.engines && party >= CREW { BREACHED } else { 1.0 }
}

/// A battle at a wall is over that tribe `a` brought engines to. Returns how to tell of it.
pub(crate) fn at_the_wall(world: &mut World, won: bool) -> &'static str {
    world.stats.arms.engines += 1;
    world.stats.arms.breached += won as u32;
    if won { ", breaking the wall with rams and towers" } else { ", and their rams and towers burned before the wall" }
}

/// Something is finished.
pub(crate) fn made(world: &mut World, artifact: Artifact) {
    let tally = &mut world.stats.arms;
    let (n, what) = match artifact {
        Artifact::CompositeBow => (&mut tally.bows, "a bow of horn and sinew"),
        Artifact::BronzeArmor => (&mut tally.plate, "a suit of bronze armor"),
        Artifact::Mail => (&mut tally.mail, "a coat of iron rings"),
        _ => return,
    };
    *n += 1;
    if *n == 1 {
        let id = world.tribe.id;
        world.chronicle(ChronicleKind::Discovery, 2, id, format!("Somebody of the {} made {what}, the first there ever was", people(id)));
    }
}

/// How things stand, for reports: bows, suits of bronze and mail, and peoples with cavalry and engines.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    pub bows: u32,
    pub plate: u32,
    pub mail: u32,
    pub cavalry: u32,
    pub engines: u32,
}

pub fn of_all(world: &World) -> Stock {
    if !on(world) {
        return Stock::default();
    }
    let mut stock = Stock::default();
    for s in world.population() {
        let held = |a: Artifact| s.goods[a as usize] as u32;
        stock.bows += held(Artifact::CompositeBow);
        stock.plate += held(Artifact::BronzeArmor);
        stock.mail += held(Artifact::Mail);
    }
    for t in world.tribes.iter().filter(|t| !t.members.is_empty()) {
        stock.cavalry += t.arsenal.cavalry as u32;
        stock.engines += t.arsenal.engines as u32;
    }
    stock
}

/// Grown-ups a craft of war gives work to in a tribe, beside those who live by the forge.
pub(crate) fn trade(world: &World, tribe: &Tribe, t: Tech) -> usize {
    let serving = |f: fn(&crate::sim::Sim) -> bool| world.tribe_population(tribe).filter(|s| s.alive && !s.is_bound(world.month) && f(s)).count();
    match t {
        Tech::CompositeBow | Tech::BronzeArmor => serving(specialists::is_smith),
        Tech::Cavalry => serving(specialists::is_fighter).div_ceil(4),
        _ => urban::settlements_on(world, &tribe.cells).min(3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Terrain;
    use crate::sim::SimId;
    use crate::world::Config;

    /// One tribe, the active one, of people who know nothing.
    fn world(cfg: Config) -> (World, Vec<SimId>) {
        let mut w = World::new(cfg, 4);
        let m = w.tribes[0].members.clone();
        w.activate(0);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.knows, s.age, s.goods) = (0, 400, [0; Artifact::COUNT]);
        }
        (w, m)
    }

    fn armed() -> Config {
        Config { arms: true, advanced_tech: true, war_prep: true, husbandry: true, horses: true, camps: true, ..Config::bare() }
    }

    fn give(w: &mut World, id: SimId, a: Artifact) {
        w.sim_mut(id).goods[a as usize] = 1;
    }

    #[test]
    fn the_better_of_two_bows_or_suits_of_armor_is_the_one_that_counts() {
        let (w, _) = world(armed());
        let mut goods = [0; Artifact::COUNT];
        let archer = tech::with(&[Tech::Bow, Tech::Armor]);
        for (a, worth) in [(Artifact::Bow, 1.15), (Artifact::CompositeBow, BOW), (Artifact::Armor, BOW * 1.3), (Artifact::Mail, BOW * MAIL), (Artifact::BronzeArmor, BOW * PLATE)] {
            goods[a as usize] = 1;
            assert!((tech::combat_bonus(&w, archer, &goods) - worth).abs() < 1e-5, "{}", a.name());
        }
        // Anybody can put on armor of metal, but it takes an archer to use a bow.
        assert!((tech::combat_bonus(&w, 0, &goods) - PLATE).abs() < 1e-5);
        // It hunts as well as the plain one, and nobody makes that any more.
        let (mut plain, mut better) = ([0; Artifact::COUNT], [0; Artifact::COUNT]);
        (plain[Artifact::Bow as usize], better[Artifact::CompositeBow as usize]) = (1, 1);
        assert_eq!(tech::forage_bonus(archer, &plain), tech::forage_bonus(archer, &better));
        assert!(!tech::lacks(&w, &better, Artifact::Bow) && tech::lacks(&w, &plain, Artifact::CompositeBow));
    }

    #[test]
    fn mail_takes_somebody_who_works_iron_and_bronze_is_for_the_few() {
        let (mut w, m) = world(armed());
        assert!(!can_work(&w, None, Artifact::Mail) && !can_work(&w, None, Artifact::BronzeArmor));
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Ironworking]);
        assert!(can_work(&w, None, Artifact::Mail) && !can_work(&w, None, Artifact::BronzeArmor));
        w.sim_mut(m[2]).knows = tech::with(&[Tech::BronzeWeapon]);
        assert!(can_work(&w, None, Artifact::BronzeArmor));
        assert!(too_dear(&w, m[0], m[1], Artifact::BronzeArmor));
        assert!(!too_dear(&w, m[0], m[0], Artifact::BronzeArmor) && !too_dear(&w, m[0], m[1], Artifact::Mail));
    }

    #[test]
    fn iron_only_smith_can_work_mail_but_not_bronze_armor() {
        let (mut w, m) = world(armed());
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Armor, Tech::Ironworking, Tech::BronzeArmor]);
        assert!(can_work(&w, None, Artifact::Mail));
        assert!(!can_work(&w, None, Artifact::BronzeArmor));
    }

    #[test]
    fn cavalry_rides_where_chariots_cannot_and_drives_none() {
        let (mut w, m) = world(armed());
        for &id in &m[..2] {
            w.sim_mut(id).knows = tech::with(&[Tech::Horsemanship]);
            w.sim_mut(id).herd[herds::HORSES] = 5.0;
        }
        give(&mut w, m[0], Artifact::Chariot);
        assert_eq!(herds::mounts(&w, &m[..3]), [Mount::Chariot, Mount::Horse, Mount::Foot]);
        w.sim_mut(m[3]).knows = tech::with(&[Tech::Cavalry]);
        month(&mut w);
        assert_eq!(herds::mounts(&w, &m[..3]), [Mount::Cavalry, Mount::Cavalry, Mount::Foot]);
        assert!(!drives(&w, m[0]));
        for ground in [Terrain::Plains, Terrain::Hills, Terrain::Forest, Terrain::Mountain] {
            assert!(herds::charge(Mount::Cavalry, ground) > herds::charge(Mount::Chariot, ground), "{ground:?}");
        }
        // An archer is worth more from the saddle.
        give(&mut w, m[1], Artifact::CompositeBow);
        assert_eq!(mounted_archer(&w, m[1], Mount::Cavalry), 1.0, "who can't shoot");
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::Bow]);
        assert_eq!((mounted_archer(&w, m[1], Mount::Cavalry), mounted_archer(&w, m[1], Mount::Foot)), (FROM_THE_SADDLE, 1.0));
    }

    #[test]
    fn engines_take_a_crew_and_nothing_comes_of_it_without_the_switch() {
        let (mut w, m) = world(armed());
        w.sim_mut(m[0]).knows = tech::with(&TECHS);
        month(&mut w);
        w.activate(0);
        assert_eq!((walls_against(&w, 0, CREW), walls_against(&w, 0, CREW - 1)), (BREACHED, 1.0));
        let (mut w, m) = world(Config { arms: false, ..armed() });
        w.sim_mut(m[0]).knows = tech::with(&TECHS);
        month(&mut w);
        assert!(w.tribe.arsenal == Arsenal::default() && TECHS.iter().all(|&t| use_for(&w, m[1], t) == 0.0) && of_all(&w) == Stock::default());
    }

    #[test]
    fn each_comes_to_those_who_have_a_use_for_it() {
        let (mut w, m) = world(armed());
        assert!(TECHS.iter().all(|&t| use_for(&w, m[0], t) == 0.0));
        w.sim_mut(m[0]).herd[herds::HORSES] = 20.0;
        let settled = use_for(&w, m[0], Tech::CompositeBow);
        w.tribe.nomads = true;
        assert!(settled > 0.0 && use_for(&w, m[0], Tech::CompositeBow) > 2.0 * settled);
        assert_eq!(use_for(&w, m[0], Tech::Cavalry), 0.0, "nobody to forge a bit");
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Ironworking]);
        assert!(use_for(&w, m[0], Tech::Cavalry) > 0.0 && use_for(&w, m[0], Tech::Siegecraft) > 0.0);
        assert_eq!(use_for(&w, m[0], Tech::BronzeArmor), 0.0);
        give(&mut w, m[2], Artifact::BronzeWeapon);
        assert!(use_for(&w, m[0], Tech::BronzeArmor) > 0.0);
    }

    #[test]
    fn iron_and_steel_weapons_also_drive_bronze_armor() {
        for blade in [Artifact::IronWeapon, Artifact::SteelWeapon] {
            let (mut w, m) = world(armed());
            assert_eq!(use_for(&w, m[0], Tech::BronzeArmor), 0.0);
            give(&mut w, m[0], blade);
            assert!(use_for(&w, m[0], Tech::BronzeArmor) > 0.0, "{}", blade.name());
        }
    }
}
