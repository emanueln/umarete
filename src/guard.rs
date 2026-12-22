//! Poaching and guarding: the hungry forage on a neighbour's land, and tribes
//! keep watch on their own.
//!
//! A tribe that loses food to outsiders gives some of its foraging time to
//! watching, and gives it up again when the losses stop. The watch on a parcel
//! is thinner the more land each person has to cover and the further it lies
//! from a camp. Whoever is caught is driven off, and may have to fight; friends
//! and close kin are let be. When one dies of it, their kin hold it against
//! whoever stood watch (see `violence`).

use crate::camp;
use crate::culture;
use crate::sim::{DeathCause, SimId};
use crate::social;
use crate::wild::{self, SOURCES, Wild};
use crate::world::World;
use rand::Rng;

/// Most of its foraging time a tribe gives to the watch.
const MOST_GUARD: f32 = 0.2;
/// How fast a tribe stands down, and takes up the watch for each share of its
/// food it has lost.
const STAND_DOWN: f32 = 0.95;
const ALARM: f32 = 1.0;
/// Chance of catching a poacher, per unit of guard time and adult for each
/// parcel held, at a camp.
const WATCH: f32 = 3.0;
const MOST_WATCH: f32 = 0.9;
/// Monthly chance a hungry adult goes poaching where the pickings are as good
/// as at home and nobody watches.
const APPETITE: f32 = 0.5;
/// Steps from camp a poacher will go.
const RANGE: usize = 3;
/// Share of the month a trip takes from foraging at home.
const TRIP: f32 = 0.5;
/// Relations from which a neighbour is let in.
const FRIENDLY: f32 = 0.2;
/// Chance a poacher who is caught dies for it, in the fiercest tribe.
const DEADLY: f64 = 0.05;
/// How much catching one sours relations.
const SOURED: f32 = 0.02;

/// Set out who watches what this month, and let each tribe's guard answer what
/// it lost last month.
pub fn survey(world: &mut World) {
    if !world.cfg.restraint {
        return;
    }
    world.land.watch.fill(0.0);
    for t in 0..world.tribes.len() {
        if world.tribes[t].outcast.is_some() {
            continue;
        }
        let cells = world.tribes[t].cells.clone();
        let lost: f32 = cells.iter().map(|&c| std::mem::take(&mut world.land.poached[c])).sum();
        let adults: Vec<SimId> =
            world.tribes[t].members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
        let eaten = adults.len().max(1) as f32;
        let guard = (world.tribes[t].guard * STAND_DOWN + ALARM * (lost / eaten).min(1.0)).min(MOST_GUARD);
        world.tribes[t].guard = if guard < 0.005 { 0.0 } else { guard };
        let camps: Vec<usize> = adults.iter().map(|&id| world.sim(id).camp).filter(|&c| c != camp::NO_CAMP).collect();
        for &c in &cells {
            let steps = camps.iter().map(|&at| camp::distance(world, at, c)).min().unwrap_or(0);
            let watch = WATCH * guard * adults.len() as f32 / cells.len() as f32 / (1.0 + steps as f32);
            world.land.watch[c] = watch.min(MOST_WATCH);
        }
    }
}

/// Hungry members of the active tribe try their luck over the border. `efforts`
/// is what each puts into foraging and `returns` what that brings at home; food
/// from outside is added to `food`, less the part of the month not spent at home.
pub fn poach(world: &mut World, wild: &mut Wild, members: &[SimId], efforts: &[[f32; SOURCES]], returns: &[f32; SOURCES], food: &mut [f32]) {
    if !world.cfg.restraint {
        return;
    }
    let own = world.tribe.id;
    let border: Vec<usize> = {
        let land = &world.land;
        let mut cells: Vec<usize> = world.tribe.cells.iter().flat_map(|&c| land.neighbours(c)).collect();
        cells.retain(|&c| land.owner[c] != own && land.owner[c] != crate::land::NO_OWNER);
        // Holy ground is holy on either side of the border.
        cells.retain(|&c| !crate::belief::reveres(world, &world.tribe, c));
        cells.sort_unstable();
        cells.dedup();
        cells
    };
    if border.is_empty() || world.tribe.cells.is_empty() {
        return;
    }
    // How full each source is at home.
    let home: [f32; SOURCES] =
        std::array::from_fn(|k| world.tribe.cells.iter().map(|&c| wild.stock[c][k]).sum::<f32>() / world.tribe.cells.len() as f32);
    for (i, &id) in members.iter().enumerate() {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() || s.starvation <= 0.0 || s.is_bound(world.month) {
            continue;
        }
        let (hunger, from) = (s.starvation.min(1.0), s.camp);
        // What the trip would bring from a parcel, next to the same time at home.
        let worth = |wild: &Wild, c: usize| -> (f32, [f32; SOURCES]) {
            let gets: [f32; SOURCES] =
                std::array::from_fn(|k| efforts[i][k] * returns[k] * (wild.stock[c][k] / home[k].max(0.01)).min(2.0));
            let usual: f32 = (0..SOURCES).map(|k| efforts[i][k] * returns[k]).sum();
            (gets.iter().sum::<f32>() / usual.max(1e-6), gets)
        };
        let spot = border
            .iter()
            .copied()
            .filter(|&c| from == camp::NO_CAMP || camp::distance(world, from, c) <= RANGE)
            .map(|c| (c, worth(wild, c).0 * (1.0 - world.land.watch[c])))
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        let Some((cell, pickings)) = spot else { continue };
        if !world.rng.gen_bool((APPETITE * hunger * pickings.min(1.5)).clamp(0.0, 1.0) as f64) {
            continue;
        }
        world.stats.poach_trips += 1;
        let owner = world.land.owner[cell];
        let Some(o) = world.tribe_index(owner) else { continue };
        let welcome = world.relation(own, owner) >= FRIENDLY
            || social::kin_of(world, id).iter().any(|k| world.tribes[o].members.contains(k));
        food[i] *= 1.0 - TRIP;
        if welcome {
            world.stats.let_in += 1;
        } else if world.rng.gen_bool(world.land.watch[cell] as f64) {
            world.stats.poachers_caught += 1;
            world.shift_relation(own, owner, -SOURED);
            let fierce = world.tribes[o].customs[culture::FEROCITY] as f64;
            if world.rng.gen_bool(DEADLY * fierce) {
                world.stats.poachers_killed += 1;
                let context = format!("when caught poaching on the land of the {}", crate::world::people(owner));
                // Whoever of the owners camps nearest stood watch.
                let watch = world.tribes[o].members.iter().copied().filter(|&m| {
                    let s = world.sim(m);
                    s.alive && s.is_adult() && !s.sits_out
                });
                let watch = watch.min_by_key(|&m| (camp::steps_to(world, m, cell), m));
                world.kill_by(id, DeathCause::Raid, watch, Some(context));
            }
            continue;
        }
        let gets = worth(wild, cell).1;
        for k in 0..SOURCES {
            let whole = wild::whole(&world.land, wild, cell, k);
            if whole <= 0.0 {
                continue;
            }
            let take = (gets[k] * TRIP).min(wild.stock[cell][k] * whole);
            wild.stock[cell][k] = (wild.stock[cell][k] - take / whole).max(0.0);
            food[i] += take;
            world.stats.poached += take as f64;
            if !welcome {
                world.land.poached[cell] += take;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::{Config, Tribe};

    /// Two bands on a 4 x 4 land, the first on the left half.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 12,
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
            restraint: true,
            war_prep: false,
            fire: true,
            husbandry: false,
            nutrition: false,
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
        let mut w = World::new(cfg, 4);
        let mut other = Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(6);
        w.tribes[0].cells = (0..16).filter(|c| c % 4 < 2).collect();
        other.cells = (0..16).filter(|c| c % 4 >= 2).collect();
        for c in 0..16 {
            w.land.owner[c] = (c % 4 >= 2) as u32;
        }
        w.tribes.push(other);
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        for id in a.iter().chain(&b) {
            let s = w.sim_mut(*id);
            (s.mother, s.father, s.age, s.starvation) = (None, None, 300, 0.0);
            s.children.clear();
        }
        w.activate(0);
        (w, a, b)
    }

    fn trips(w: &mut World, m: &[SimId]) -> f32 {
        let mut wild = w.land.wild.take().unwrap();
        let mut food = vec![1.0f32; m.len()];
        for _ in 0..20 {
            poach(w, &mut wild, m, &vec![[1.0; SOURCES]; m.len()], &[0.5; SOURCES], &mut food);
        }
        w.land.wild = Some(wild);
        food.iter().sum()
    }

    #[test]
    fn only_the_hungry_poach_and_it_comes_off_the_neighbours_land() {
        let (mut w, a, _) = world();
        trips(&mut w, &a);
        assert_eq!(w.stats.poach_trips, 0);
        for &id in &a {
            w.sim_mut(id).starvation = 1.0;
        }
        trips(&mut w, &a);
        assert!(w.stats.poach_trips > 0 && w.stats.poached > 0.0);
        let wild = w.land.wild.as_ref().unwrap();
        assert!((0..16).any(|c| c % 4 == 2 && wild.stock[c][0] < 1.0));
        assert!((0..16).filter(|c| c % 4 < 2).all(|c| wild.stock[c] == [1.0; SOURCES]));
    }

    #[test]
    fn losses_raise_a_watch_that_catches_poachers_and_friends_pass() {
        let (mut w, a, _) = world();
        w.activate(0);
        survey(&mut w);
        assert!(w.land.watch.iter().all(|&x| x == 0.0), "nothing lost, nobody watching");
        w.land.poached[2] = 100.0;
        survey(&mut w);
        assert_eq!(w.tribes[1].guard, MOST_GUARD);
        let spread = w.land.watch[2];
        assert!(spread > 0.0);
        w.tribes[1].cells.truncate(2);
        w.land.poached[2] = 100.0;
        survey(&mut w);
        assert!(w.land.watch[w.tribes[1].cells[0]] > spread, "less land is easier to watch");
        for &id in &a {
            w.sim_mut(id).starvation = 1.0;
        }
        w.land.watch.fill(MOST_WATCH);
        w.activate(0);
        trips(&mut w, &a);
        assert!(w.stats.poachers_caught > 0 && w.relation(0, 1) < 0.0);
        let caught = w.stats.poachers_caught;
        w.shift_relation(0, 1, 2.0);
        trips(&mut w, &a);
        assert!(w.stats.let_in > 0 && w.stats.poachers_caught == caught);
    }
}
