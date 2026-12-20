//! Foraging and food distribution.
//!
//! Each month every sim forages, then the tribe's food is shared out according
//! to the chief's distribution policy (see `politics::Policy`).

use crate::genes::Trait;
use crate::politics::Policy;
use crate::sim::{DeathCause, SimId, ages, base_hunger};
use crate::world::World;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};

const STARVATION_LIMIT: f32 = 3.0;
/// Fraction of kin's food need the chief additionally wastes on status, scaled by ambition.
const TRIBUTE: f32 = 0.25;

/// What a sim needs to eat this month. A pregnant woman also eats for the unborn child.
pub fn need(world: &World, id: SimId) -> f32 {
    let sim = world.sim(id);
    let mut need = base_hunger(sim.age);
    if let Some(fetus) = sim.carrying {
        need += base_hunger(world.sim(fetus).age);
    }
    need
}

pub fn food_stage(world: &mut World) {
    let members: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).is_born()).collect();
    if members.is_empty() {
        return;
    }
    let needs: Vec<f32> = members.iter().map(|&id| need(world, id)).collect();
    let total_need: f32 = needs.iter().sum();
    let difficulty = (total_need / world.cfg.capacity * 100.0).max(1.0);
    let production: Vec<f32> = members.iter().map(|&id| world.sim(id).production(difficulty)).collect();
    let recovery: Vec<f32> = members.iter().map(|&id| (world.sim(id).starvation + 1.0).max(0.0)).collect();

    let policy = world.tribe.policy;
    world.stats.policy_months[policy as usize] += 1;
    let ctx = Ctx { members: &members, needs: &needs, production: &production, recovery: &recovery };
    let alloc = match policy {
        Policy::Merit => merit(world, &ctx),
        Policy::Equal => equal(world, &ctx),
        Policy::Need => by_need(world, &ctx),
        Policy::KinFirst => kin_first(world, &ctx),
    };
    eat(world, &members, &needs, &alloc);
}

struct Ctx<'a> {
    members: &'a [SimId],
    needs: &'a [f32],
    production: &'a [f32],
    recovery: &'a [f32],
}

/// Everyone keeps what they gather. Parents pass their surplus to their own
/// dependent children; anyone still short draws on the communal store.
/// This is roughly what the Python version did.
fn merit(world: &mut World, c: &Ctx) -> Vec<f32> {
    let mut alloc = c.production.to_vec();
    let index: HashMap<SimId, usize> = c.members.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    for i in 0..c.members.len() {
        let mut surplus = alloc[i] - c.needs[i];
        if surplus <= 0.0 {
            continue;
        }
        for &child in &world.sim(c.members[i]).children {
            let Some(&j) = index.get(&child) else { continue };
            if world.sim(child).is_adult() {
                continue;
            }
            let give = (c.needs[j] - alloc[j]).max(0.0).min(surplus);
            alloc[j] += give;
            alloc[i] -= give;
            surplus -= give;
            if surplus <= 0.0 {
                break;
            }
        }
    }
    let mut order: Vec<usize> = (0..c.members.len()).collect();
    order.shuffle(&mut world.rng);
    let mut store = world.tribe.food_store;
    for i in order {
        let take = (c.needs[i] - alloc[i]).max(0.0).min(store);
        alloc[i] += take;
        store -= take;
    }
    world.tribe.food_store = store;
    alloc
}

/// Pool everything; everyone gets the same fraction of what they need.
fn equal(world: &mut World, c: &Ctx) -> Vec<f32> {
    let mut pool = c.production.iter().sum::<f32>() + world.tribe.food_store;
    let mut alloc = vec![0.0; c.members.len()];
    let all: Vec<usize> = (0..c.members.len()).collect();
    fill_proportional(&mut alloc, &all, c.needs, &mut pool);
    fill_proportional(&mut alloc, &all, c.recovery, &mut pool);
    world.tribe.food_store = pool;
    alloc
}

/// Pool everything; children, pregnant women and the hungriest are fed first.
fn by_need(world: &mut World, c: &Ctx) -> Vec<f32> {
    let mut pool = c.production.iter().sum::<f32>() + world.tribe.food_store;
    let mut alloc = vec![0.0; c.members.len()];
    let mut order: Vec<usize> = (0..c.members.len()).collect();
    let priority = |i: usize| {
        let s = world.sim(c.members[i]);
        let dependent = !s.is_adult() || s.carrying.is_some();
        (dependent, s.starvation)
    };
    order.sort_by(|&a, &b| {
        let (pa, pb) = (priority(a), priority(b));
        pb.0.cmp(&pa.0).then(pb.1.total_cmp(&pa.1))
    });
    fill_sequential(&mut alloc, &order, c.needs, &mut pool);
    fill_sequential(&mut alloc, &order, c.recovery, &mut pool);
    world.tribe.food_store = pool;
    alloc
}

/// The chief's family eats first and in full, the chief skims a tribute
/// that is simply consumed, and everyone else shares what is left equally.
fn kin_first(world: &mut World, c: &Ctx) -> Vec<f32> {
    let Some(chief) = world.tribe.chief else { return equal(world, c) };
    let kin = chief_kin(world, chief);
    let (kin_idx, rest_idx): (Vec<usize>, Vec<usize>) =
        (0..c.members.len()).partition(|&i| kin.contains(&c.members[i]));

    let mut pool = c.production.iter().sum::<f32>() + world.tribe.food_store;
    let kin_need: f32 = kin_idx.iter().map(|&i| c.needs[i]).sum();
    let tribute = TRIBUTE * kin_need * world.sim(chief).t(Trait::Ambition) / 100.0;
    pool -= tribute.min(pool);

    let mut alloc = vec![0.0; c.members.len()];
    fill_sequential(&mut alloc, &kin_idx, c.needs, &mut pool);
    fill_sequential(&mut alloc, &kin_idx, c.recovery, &mut pool);
    fill_proportional(&mut alloc, &rest_idx, c.needs, &mut pool);
    fill_proportional(&mut alloc, &rest_idx, c.recovery, &mut pool);
    world.tribe.food_store = pool;
    alloc
}

/// The chief, their partner, children and grandchildren.
fn chief_kin(world: &World, chief: SimId) -> HashSet<SimId> {
    let mut kin = HashSet::from([chief]);
    let c = world.sim(chief);
    kin.extend(c.partner);
    for &child in &c.children {
        kin.insert(child);
        kin.extend(world.sim(child).children.iter().copied());
    }
    kin
}

fn fill_proportional(alloc: &mut [f32], idx: &[usize], want: &[f32], pool: &mut f32) {
    let total: f32 = idx.iter().map(|&i| want[i]).sum();
    if total <= 0.0 || *pool <= 0.0 {
        return;
    }
    let fraction = (*pool / total).min(1.0);
    for &i in idx {
        alloc[i] += want[i] * fraction;
    }
    *pool -= total * fraction;
}

fn fill_sequential(alloc: &mut [f32], order: &[usize], want: &[f32], pool: &mut f32) {
    for &i in order {
        let give = want[i].min(*pool);
        alloc[i] += give;
        *pool -= give;
    }
}

/// Apply what each sim actually ate: deficits become starvation, surpluses
/// rebuild reserves (down to -1) and anything beyond that goes to the store.
fn eat(world: &mut World, members: &[SimId], needs: &[f32], alloc: &[f32]) {
    let mut starved = Vec::new();
    for (i, &id) in members.iter().enumerate() {
        let diff = alloc[i] - needs[i];
        let sim = world.sim_mut(id);
        sim.starvation -= diff;
        if sim.starvation > STARVATION_LIMIT {
            starved.push((id, sim.age));
        } else if sim.starvation < -1.0 {
            let excess = -1.0 - sim.starvation;
            sim.starvation = -1.0;
            world.tribe.food_store += excess;
        }
    }
    for (id, age) in starved {
        let cause = if age >= ages::ADULT { DeathCause::Starvation } else { DeathCause::ChildhoodStarvation };
        world.kill(id, cause);
    }
    world.tribe.food_store *= 1.0 - world.cfg.spoilage;
}
