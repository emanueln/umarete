//! Camps: a tribe lives on one of its parcels and works the land around it.
//!
//! People forage at the camp and nearby first, so the ground there wears down
//! first. The land's yield already allows for ordinary walking; a camp whose
//! surroundings are worn out, or that sits off to one side, walks further than
//! it need, and fields far from it get less tending. Each month the head of the camp weighs what it can expect to eat
//! where it is against parcels within a few days' march. Moving costs time, and
//! stores and grain beyond what people can carry are left behind. Nobody ever
//! decides to settle: a camp stays while the food around it is plenty, its
//! fields are near, or it has more put by than it could take along.

use crate::food;
use crate::sim::SimId;
use crate::tech::Artifact;
use crate::wild;
use crate::world::World;

/// No camp pitched yet.
pub const NO_CAMP: usize = usize::MAX;

/// Time lost to walking for each step from the camp.
const WALK: f32 = 0.3;
/// How much each step from camp puts foragers off a parcel.
const PULL: f32 = 0.15;
/// Steps from camp within which fields are tended at no cost.
const FIELD_REACH: usize = 2;
/// Furthest a camp moves in one go, in steps.
const RANGE: usize = 3;
/// Share of a month's foraging lost for each step moved.
const MOVE_TIME: f32 = 0.15;
/// Months ahead a head counts on the gain of a better spot.
const HORIZON: f32 = 6.0;
/// How much better a spot must look to be worth moving to.
const BETTER: f32 = 1.05;
/// Food beyond its needs, next to them, that a camp sees no reason to seek.
const ENOUGH: f32 = 1.3;
/// Food each adult can carry, and the room a tool or garment takes of it.
const CARRY: f32 = 3.0;
const GOODS_ROOM: f32 = 0.25;

/// Steps between two parcels.
fn distance(world: &World, a: usize, b: usize) -> usize {
    let side = world.land.side;
    (a % side).abs_diff(b % side) + (a / side).abs_diff(b / side)
}

/// How much walking from a camp leaves of the time spent on a parcel.
fn walk_from(world: &World, camp: usize, cell: usize, free: usize) -> f32 {
    if camp == NO_CAMP || !world.cfg.camps {
        return 1.0;
    }
    1.0 / (1.0 + WALK * distance(world, camp, cell).saturating_sub(free) as f32)
}

/// How much the walk out from the active tribe's camp counts against a parcel
/// when foragers choose where to go.
pub fn pull(world: &World, cell: usize) -> f32 {
    let camp = world.tribe.camp;
    if camp == NO_CAMP || !world.cfg.camps {
        return 1.0;
    }
    1.0 / (1.0 + PULL * distance(world, camp, cell) as f32)
}

/// How much of the work on a field gets done, walking to it from the camp.
/// Fields close by cost nothing.
pub fn field_walk(world: &World, cell: usize) -> f32 {
    walk_from(world, world.tribe.camp, cell, FIELD_REACH)
}

/// The share of their walk that foragers have left from a camp, over all the
/// land they could go to.
fn worked_from(world: &World, camp: usize) -> f32 {
    let (mut near, mut walked) = (0.0f32, 0.0f32);
    for &c in &world.tribe.cells {
        let (y, w) = (wild::standing(world, c), walk_from(world, camp, c, 0));
        near += y * w;
        walked += y * w * w;
    }
    if near > 0.0 { walked / near } else { 0.0 }
}

/// What it is worked from the best spot the tribe holds.
fn best_worked(world: &World) -> f32 {
    world.tribe.cells.iter().map(|&c| worked_from(world, c)).fold(0.0, f32::max)
}

/// The share of a month's foraging a camp gets done. The land's yield already
/// allows for ordinary walking, so the best placed camp loses nothing; one
/// whose surroundings are worn out, or that sits off to one side, walks further.
pub fn time_left(world: &World) -> f32 {
    let camp = world.tribe.camp;
    if camp == NO_CAMP || !world.cfg.camps {
        return 1.0;
    }
    let best = best_worked(world);
    let time = if best > 0.0 { worked_from(world, camp) / best } else { 1.0 };
    time * (1.0 - world.tribe.moving)
}

/// What a camp on a parcel could expect to eat this month: wild food, given the
/// share of the best spot's foraging it would get done, and the share of the
/// harvest its fields bring.
fn prospect(world: &World, members: &[SimId], efforts: &[f32; wild::SOURCES], camp: usize, best: f32) -> f32 {
    let time = if best > 0.0 { worked_from(world, camp) / best } else { 1.0 };
    let wild = wild::expected(world, efforts, time);
    let crops: f32 = members
        .iter()
        .flat_map(|&id| &world.sim(id).fields)
        .map(|f| {
            let fertile = crate::farm::crop_yield(world.land.fertility[f.cell], 1.0);
            f.plots as f32 * f.seed * f.density * fertile * walk_from(world, camp, f.cell, FIELD_REACH) * food::FOOD_PER_CAPACITY
        })
        .sum();
    wild + crops
}

fn room(world: &World, members: &[SimId]) -> f32 {
    members
        .iter()
        .map(|&id| world.sim(id))
        .filter(|s| s.alive && s.is_adult())
        .map(|s| CARRY - GOODS_ROOM * Artifact::ALL.iter().map(|&a| s.goods[a as usize] as f32).sum::<f32>())
        .sum::<f32>()
        .max(0.0)
}

fn put_by(world: &World, members: &[SimId]) -> f32 {
    members.iter().map(|&id| world.sim(id).store + world.sim(id).grain).sum()
}

/// The active tribe's camp for the month: whether to stay, and if not, where.
pub fn camp_stage(world: &mut World) {
    world.tribe.moving = 0.0;
    if !world.cfg.camps || world.tribe.cells.is_empty() {
        return;
    }
    let members: Vec<SimId> =
        world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_born()).collect();
    if members.is_empty() {
        return;
    }
    let here = world.tribe.camp;
    let held = world.tribe.cells.contains(&here);
    let efforts = wild::efforts_by_source(world, &members);
    let need: f32 = members.iter().map(|&id| food::need(world, id)).sum();
    let best_spot = best_worked(world);
    let prospect = |world: &World, c: usize| prospect(world, &members, &efforts, c, best_spot).min(ENOUGH * need);
    let now = if held { prospect(world, here) } else { 0.0 };
    let (stored, room) = (put_by(world, &members), room(world, &members));
    let lost = (stored - room).max(0.0);
    let mut best: Option<(usize, f32)> = None;
    for &c in &world.tribe.cells {
        // Driven off its old spot, a camp goes wherever is best.
        if held && (c == here || distance(world, here, c) > RANGE) {
            continue;
        }
        let there = prospect(world, c);
        let gain = if held {
            let steps = distance(world, here, c) as f32;
            if there <= BETTER * now {
                continue;
            }
            (there - now) * HORIZON - MOVE_TIME * steps * now - lost
        } else {
            there
        };
        if (!held || gain > 0.0) && best.is_none_or(|(_, g)| gain > g) {
            best = Some((c, gain));
        }
    }
    if held {
        let rich = (world.land.fertility[here] >= 1.0) as usize;
        world.stats.camp_months[rich] += 1;
        if best.is_some() {
            world.stats.camp_moves[rich] += 1;
        }
    }
    let Some((to, _)) = best else { return };
    world.tribe.camp = to;
    if here == NO_CAMP {
        return;
    }
    world.tribe.moving = (MOVE_TIME * distance(world, here, to) as f32).min(0.6);
    if stored > room {
        let keep = room / stored;
        for &id in &members {
            let s = world.sim_mut(id);
            s.store *= keep;
            s.grain *= keep;
        }
        world.stats.left_behind += (stored - room) as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::Config;

    /// A small band holding a whole 4 x 4 land, camped in a corner.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 160.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 20,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            depletion: true,
            camps: true,
        };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.cells = (0..16).collect();
        w.land.owner.fill(w.tribe.id);
        w.land.fertility.fill(1.0);
        w.tribe.camp = 0;
        let m = w.tribe.members.clone();
        (w, m)
    }

    fn exhaust(w: &mut World, cells: impl Fn(usize) -> bool) {
        let wild = w.land.wild.as_mut().unwrap();
        for (c, stock) in wild.stock.iter_mut().enumerate() {
            if cells(c) {
                *stock = [0.03; wild::SOURCES];
            }
        }
    }

    #[test]
    fn far_parcels_cost_walking() {
        let (mut w, _) = world();
        assert_eq!((pull(&w, 0), field_walk(&w, 2)), (1.0, 1.0));
        assert!(pull(&w, 1) < 1.0 && pull(&w, 15) < pull(&w, 2) && field_walk(&w, 15) < 1.0);
        assert!(time_left(&w) < 1.0, "a corner is a poor place to camp");
        w.tribe.camp = 5;
        assert!(time_left(&w) > 0.99, "the middle loses nothing");
    }

    #[test]
    fn a_camp_stays_on_rich_land_and_leaves_worn_out_land() {
        let (mut w, _) = world();
        w.tribe.camp = 5;
        for _ in 0..24 {
            camp_stage(&mut w);
        }
        assert_eq!(w.tribe.camp, 5, "there is plenty to eat");
        w.land.parcel_capacity = 2.0;
        exhaust(&mut w, |c| c % 4 < 2);
        camp_stage(&mut w);
        assert!(w.tribe.camp % 4 >= 2 && w.tribe.moving > 0.0);
    }

    #[test]
    fn stores_that_cannot_be_carried_keep_a_camp_and_are_lost_on_the_way() {
        let (mut w, m) = world();
        exhaust(&mut w, |c| c % 4 < 2);
        w.sim_mut(m[0]).grain = 10_000.0;
        camp_stage(&mut w);
        assert_eq!(w.tribe.camp, 0, "too much to leave behind");
        // Driven off the parcel, they can only take what they can carry.
        w.tribe.cells.retain(|&c| c != 0);
        camp_stage(&mut w);
        assert_ne!(w.tribe.camp, 0);
        assert!(w.sim(m[0]).grain <= room(&w, &m) && w.stats.left_behind > 9_000.0);
    }

    #[test]
    fn fields_hold_a_camp_nearby() {
        let (mut w, m) = world();
        exhaust(&mut w, |_| true);
        let field = crate::farm::Field { cell: 0, plots: 60, sown: Some(1), growth: 0.0, seed: 1.2, density: 1.0 };
        w.sim_mut(m[0]).fields = vec![field];
        let efforts = wild::efforts_by_source(&w, &m);
        let best = best_worked(&w);
        assert!(prospect(&w, &m, &efforts, 0, best) > prospect(&w, &m, &efforts, 15, best));
    }
}
