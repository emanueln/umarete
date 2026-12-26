//! A court that can keep rolls and pay wages can keep more fighters and call
//! out more of its people. What happens when they meet depends on what they
//! bring to the field.

use crate::herds::Mount;
use crate::land;
use crate::sim::{Sim, SimId};
use crate::statecraft::Regime;
use crate::tech::{self, Artifact, Knowledge, Tech};
use crate::world::{Tribe, World};

/// The battles and the largest court retinue seen so far.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub battles: u32,
    pub fighters: u64,
    pub largest: u32,
    pub lethality: f64,
    pub deaths: u32,
    pub royal_fighters: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.war_scale
}

/// The captain's people may have been swapped into the active tribe.
pub(crate) fn people(world: &World, id: u32) -> Option<&Tribe> {
    if world.tribe.id == id {
        Some(&world.tribe)
    } else {
        world.tribe_index(id).map(|t| &world.tribes[t])
    }
}

pub(crate) fn lore(world: &World, tribe: &Tribe) -> Knowledge {
    if !world.cfg.advanced_tech {
        return 0;
    }
    if tribe.id == world.tribe.id {
        return world.lore();
    }
    tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).fold(0, |known, s| known | s.knows)
}

fn formal(tribe: &Tribe) -> bool {
    tribe.state.regime != Regime::Chiefs
}

fn roads(world: &World, tribe: &Tribe) -> f32 {
    if tribe.cells.is_empty() {
        return 0.0;
    }
    tribe.cells.iter().map(|&c| (world.land.road[c] / land::ROAD).clamp(0.0, 1.0)).sum::<f32>() / tribe.cells.len() as f32
}

/// How much more of a people a chief can reach with orders and rolls of names.
pub(crate) fn mobilization(world: &World, tribe: &Tribe) -> f32 {
    if !on(world) || tribe.records <= 0.0 {
        return 0.0;
    }
    let known = lore(world, tribe);
    if !tech::knows(known, Tech::Writing) {
        return 0.0;
    }
    let rolls = tribe.records.clamp(0.0, 1.0);
    let bureaucracy = tech::knows(known, Tech::Bureaucracy) as u8 as f32;
    let coin = tech::knows(known, Tech::Coinage) as u8 as f32;
    rolls * (0.10 + 0.06 * formal(tribe) as u8 as f32 + 0.06 * bureaucracy + 0.035 * coin + 0.045 * roads(world, tribe))
}

/// The chief's places for fighters beyond the ordinary court. These are
/// places on a roll: each fighter still has to be fed and paid.
pub(crate) fn extra_fighters(world: &World, tribe: &Tribe) -> usize {
    if !on(world) || !tribe.chiefdom || tribe.chief.is_none() || !formal(tribe) || tribe.records < 0.4 {
        return 0;
    }
    let known = lore(world, tribe);
    if !tech::knows(known, Tech::Writing) {
        return 0;
    }
    let adults = tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).count();
    let bureaucracy = tech::knows(known, Tech::Bureaucracy) as u8 as f32;
    let coin = tech::knows(known, Tech::Coinage) as u8 as f32;
    let support = (0.4 + 0.35 * bureaucracy + 0.25 * coin) * tribe.records.clamp(0.0, 1.0);
    (adults.saturating_sub(30) as f32 / 12.0 * support).min(16.0) as usize
}

/// The part of a band beyond the dozen a captain can keep together by hand.
pub(crate) fn band_growth(world: &World, tribe: &Tribe) -> usize {
    if !on(world) {
        return 0;
    }
    let known = lore(world, tribe);
    let has = |t| tech::knows(known, t);
    let metal = if has(Tech::Ironworking) { 10 } else if has(Tech::BronzeWeapon) { 7 } else if has(Tech::Copperworking) { 3 } else { 0 };
    let mounted = if has(Tech::Cavalry) { 2 } else { 0 };
    let rolls = if has(Tech::Writing) && tribe.records >= 0.5 && formal(tribe) {
        4 + 2 * has(Tech::Bureaucracy) as usize + 2 * has(Tech::Coinage) as usize
    } else {
        0
    };
    metal + mounted + rolls
}

/// The deadliness of the best weapon each of the opponents actually carries.
pub(crate) fn weapons(world: &World, side: &[SimId]) -> f64 {
    if side.is_empty() {
        return 1.0;
    }
    let best = |&id: &SimId| {
        let goods = &world.sim(id).goods;
        let has = |a: Artifact| goods[a as usize] > 0;
        if has(Artifact::SteelWeapon) { 2.65 }
        else if has(Artifact::IronWeapon) { 2.20 }
        else if has(Artifact::BronzeWeapon) || has(Artifact::CompositeBow) { 1.75 }
        else if has(Artifact::CopperWeapon) { 1.35 }
        else { 1.0 }
    };
    side.iter().map(best).sum::<f64>() / side.len() as f64
}

fn pursuit(vanguard: Option<Mount>) -> f64 {
    match vanguard {
        Some(Mount::Horse) => 1.20,
        Some(Mount::Chariot) => 1.35,
        Some(Mount::Cavalry) => 1.50,
        _ => 1.0,
    }
}

fn scale(fighters: usize) -> f64 {
    1.0 + 0.30 * (fighters.saturating_sub(20).min(100) as f64 / 100.0)
}

fn armor(s: &Sim) -> f64 {
    let has = |a: Artifact| s.goods[a as usize] > 0;
    let body: f64 = if has(Artifact::BronzeArmor) { 0.62 }
        else if has(Artifact::Mail) { 0.68 }
        else if has(Artifact::Armor) { 0.85 }
        else { 1.0 };
    if has(Artifact::Shield) { (body * 0.90).max(0.50) } else { body }
}

/// The same weapons cut deeper in a press, and mounted victors catch the
/// beaten as they run. What each fighter wears is their own protection.
pub(crate) fn battle_lethality(victim: &Sim, opposing_weapons: f64, vanguard: Option<Mount>, fighters: usize) -> f64 {
    opposing_weapons * pursuit(vanguard) * scale(fighters) * armor(victim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::warbands;
    use crate::world::Config;
    use rand::RngCore;

    fn tribe(n: u32) -> (World, Vec<SimId>) {
        let cfg = Config { war_scale: true, advanced_tech: true, starting_population: n, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let ids = w.tribe.members.clone();
        for &id in &ids {
            w.sim_mut(id).age = ages::ADULT;
        }
        (w, ids)
    }

    #[test]
    fn weapons_are_counted_once_for_each_person_who_carries_them() {
        let (mut w, ids) = tribe(4);
        let id = ids[0];
        for (weapon, lethal) in [
            (Artifact::SpearThrower, 1.0), (Artifact::Bow, 1.0), (Artifact::CopperWeapon, 1.35),
            (Artifact::BronzeWeapon, 1.75), (Artifact::CompositeBow, 1.75),
            (Artifact::IronWeapon, 2.20), (Artifact::SteelWeapon, 2.65),
        ] {
            w.sim_mut(id).goods = Default::default();
            w.sim_mut(id).goods[weapon as usize] = 1;
            assert_eq!(weapons(&w, &[id]), lethal, "{}", weapon.name());
        }
        w.sim_mut(id).goods[Artifact::IronWeapon as usize] = 1;
        assert_eq!(weapons(&w, &[id, ids[1]]), (1.0 + 2.65) / 2.0);
    }

    #[test]
    fn a_shield_covers_the_best_armor_someone_has() {
        let (mut w, ids) = tribe(4);
        let id = ids[0];
        for (piece, protection) in [(Artifact::Armor, 0.85), (Artifact::Mail, 0.68), (Artifact::BronzeArmor, 0.62)] {
            w.sim_mut(id).goods[piece as usize] = 1;
            assert_eq!(armor(w.sim(id)), protection);
        }
        w.sim_mut(id).goods[Artifact::Shield as usize] = 1;
        let protected = armor(w.sim(id));
        assert_eq!(protected, 0.62 * 0.90);
        assert!(protected >= 0.50);
        w.sim_mut(id).goods = Default::default();
        w.sim_mut(id).goods[Artifact::Shield as usize] = 1;
        assert_eq!(armor(w.sim(id)), 0.90);
    }

    #[test]
    fn horses_catch_the_beaten_and_weapons_cut_deeper_in_a_press() {
        let (w, ids) = tribe(4);
        let person = w.sim(ids[0]);
        for (mount, lethal) in [(None, 1.0), (Some(Mount::Horse), 1.20), (Some(Mount::Chariot), 1.35), (Some(Mount::Cavalry), 1.50)] {
            assert_eq!(battle_lethality(person, 1.0, mount, 20), lethal);
        }
        for (fighters, lethal) in [(10, 1.0), (70, 1.15), (120, 1.30), (300, 1.30)] {
            assert_eq!(battle_lethality(person, 1.0, None, fighters), lethal);
        }
    }

    #[test]
    fn the_rolls_pay_for_more_fighters_and_metal_arms_grow_warbands() {
        let (mut w, ids) = tribe(240);
        let chief = ids[0];
        (w.tribe.chief, w.tribe.chiefdom) = (Some(chief), true);
        assert_eq!((mobilization(&w, &w.tribe), extra_fighters(&w, &w.tribe), band_growth(&w, &w.tribe)), (0.0, 0, 0));
        w.learn(chief, tech::with(&[Tech::Copperworking]));
        assert_eq!(band_growth(&w, &w.tribe), 3);
        w.learn(chief, tech::with(&[Tech::BronzeWeapon]));
        assert_eq!(band_growth(&w, &w.tribe), 7);
        w.learn(chief, tech::with(&[Tech::Writing]));
        w.tribe.records = 0.6;
        assert_eq!(extra_fighters(&w, &w.tribe), 0, "a chief without a court");
        w.tribe.state.regime = Regime::Kingship;
        let (early_levy, early_guard) = (mobilization(&w, &w.tribe), extra_fighters(&w, &w.tribe));
        assert!(early_levy > 0.05 && (1..8).contains(&early_guard));
        w.learn(chief, tech::with(&[Tech::Bureaucracy, Tech::Coinage, Tech::Ironworking, Tech::Cavalry]));
        w.tribe.records = 1.0;
        for c in w.tribe.cells.clone() {
            w.land.road[c] = land::ROAD;
        }
        assert!(mobilization(&w, &w.tribe) > 0.25);
        w.tribe.cohesion = 1.0;
        let turnout = |w: &World| crate::intertribal::defence_turnout(w, &w.tribe, |usual| usual);
        assert_eq!(turnout(&w), 0.92);
        assert_eq!(extra_fighters(&w, &w.tribe), 16);
        let band = warbands::form(&mut w, chief, &ids[1..]);
        assert_eq!(w.warbands[band].members.len(), 32);
        w.cfg.war_scale = false;
        assert_eq!(turnout(&w), 0.8);
        assert_eq!((mobilization(&w, &w.tribe), extra_fighters(&w, &w.tribe), band_growth(&w, &w.tribe)), (0.0, 0, 0));
        let band = warbands::form(&mut w, ids[50], &ids[51..]);
        assert_eq!(w.warbands[band].members.len(), warbands::MAX_BAND);
    }

    #[test]
    fn the_same_peoples_rolls_put_more_of_its_adults_in_the_field() {
        let (mut w, ids) = tribe(240);
        let chief = ids[0];
        (w.tribe.chief, w.tribe.chiefdom, w.tribe.cohesion) = (Some(chief), true, 0.5);
        w.tribe.customs[crate::culture::DIVISION] = 0.0;
        w.tribe.state.regime = Regime::Council;
        w.tribe.records = 1.0;
        w.learn(chief, tech::with(&[Tech::Writing, Tech::Bureaucracy, Tech::Coinage]));
        w.activate(0);

        let rng = w.rng.clone();
        w.cfg.war_scale = false;
        let before = crate::intertribal::host(&mut w, 0, chief);
        w.rng = rng;
        w.cfg.war_scale = true;
        let levied = crate::intertribal::host(&mut w, 0, chief);
        assert!(levied.len() > before.len() + 40, "{} to {}", before.len(), levied.len());
    }

    #[test]
    fn small_unarmed_skirmishes_keep_the_same_rolls_and_outcomes() {
        let run = |enabled| {
            let (mut w, ids) = tribe(10);
            w.cfg.war_scale = enabled;
            let before = w.hosts_rng.clone().next_u64();
            let won = crate::intertribal::battle(&mut w, &ids[..5], &ids[5..], (0.5, 0.5), (1.0, 1.0), (0.0, 1.0, None), ("in battle", None));
            assert_eq!(w.hosts_rng.next_u64(), before);
            assert_eq!(w.stats.hosts.battles, u32::from(enabled));
            (won, ids.iter().map(|&id| w.sim(id).alive).collect::<Vec<_>>(), w.rng.next_u64())
        };
        assert_eq!(run(false), run(true));
    }

    #[test]
    fn only_runs_with_war_scale_add_host_columns() {
        let (mut w, _) = tribe(4);
        let csv = |w: &World| {
            let mut output = Vec::new();
            crate::report::write_csv(std::slice::from_ref(w), &mut output).unwrap();
            String::from_utf8(output).unwrap()
        };
        assert!(csv(&w).contains(",host_battles,host_size_mean,"));
        w.cfg.war_scale = false;
        assert!(!csv(&w).contains(",host_battles,"));
    }
}
