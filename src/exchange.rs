//! Famine gift exchange (after the !Kung hxaro): adults keep gift partners in
//! neighbouring tribes and call on them when they go hungry. The weather is
//! patchy, so one band's bad year is often a neighbour's fair one, and the
//! partnerships pool that risk across borders.

use crate::genes::Trait;
use crate::sim::SimId;
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance, per pair of neighbouring tribes, that two of their adults meet.
const MEET_RATE: f64 = 0.2;
/// Gift partners a sim keeps at most.
const MAX_PARTNERS: usize = 3;
/// Tribes this hostile don't trade gifts.
const MIN_RELATION: f32 = -0.3;
/// Food debt at which a sim calls on a partner.
const HUNGRY: f32 = 0.5;
/// Relation gained each time a partner feeds someone from the other tribe.
const HELP_WARMTH: f32 = 0.02;
/// Prestige for feeding a hungry partner.
const HELP_PRESTIGE: f32 = 1.0;

const NO_TRIBE: u32 = u32::MAX;

pub fn exchange_stage(world: &mut World) {
    let month = world.month;
    // SimId -> tribe index, in the shared scratch table (reset at the end).
    let mut tribe_of = std::mem::take(&mut world.index_scratch);
    tribe_of.resize(world.sims.len(), NO_TRIBE);
    for (t, tribe) in world.tribes.iter().enumerate() {
        for &id in &tribe.members {
            tribe_of[id as usize] = t as u32;
        }
    }

    // New partnerships: two adults of neighbouring tribes meet, and each
    // agrees as far as they are generous.
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        for their_id in world.land.neighbouring_tribes(&world.tribes[a].cells, my_id) {
            if their_id < my_id || world.relation(my_id, their_id) < MIN_RELATION || !world.rng.gen_bool(MEET_RATE) {
                continue;
            }
            let Some(b) = world.tribe_index(their_id) else { continue };
            let open = |world: &World, t: usize| -> Vec<SimId> {
                world.tribes[t]
                    .members
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let s = world.sim(id);
                        s.alive && s.is_adult() && !s.is_bound(month) && s.gift_partners.len() < MAX_PARTNERS
                    })
                    .collect()
            };
            let (Some(&x), Some(&y)) = (open(world, a).choose(&mut world.rng), open(world, b).choose(&mut world.rng)) else {
                continue;
            };
            let agrees = |world: &mut World, id: SimId| {
                let p = (world.sim(id).t(Trait::Generosity) / 100.0) as f64;
                world.rng.gen_bool(p)
            };
            if agrees(world, x) && agrees(world, y) {
                world.sim_mut(x).gift_partners.push(y);
                world.sim_mut(y).gift_partners.push(x);
                world.stats.gift_partnerships += 1;
            }
        }
    }

    // The hungry call on their partners abroad. A partner with reserves feeds
    // them, more reliably the more generous they are; one who could but won't
    // ends the partnership.
    for t in 0..world.tribes.len() {
        let hungry: Vec<SimId> = world.tribes[t]
            .members
            .iter()
            .copied()
            .filter(|&id| {
                let s = world.sim(id);
                s.alive && s.is_adult() && s.starvation > HUNGRY && !s.gift_partners.is_empty()
            })
            .collect();
        for id in hungry {
            let mut partners = world.sim(id).gift_partners.clone();
            partners.shuffle(&mut world.rng);
            for p in partners {
                let partner = world.sim(p);
                let theirs = tribe_of[p as usize];
                if !partner.alive {
                    unlink(world, id, p);
                    continue;
                }
                if theirs == NO_TRIBE || theirs as usize == t {
                    continue;
                }
                let spare = (-partner.starvation).max(0.0);
                if spare <= 0.0 {
                    continue;
                }
                let willing = 0.5 + partner.t(Trait::Generosity) as f64 / 200.0;
                if !world.rng.gen_bool(willing) {
                    unlink(world, id, p);
                    world.stats.gift_partnerships_broken += 1;
                    continue;
                }
                let give = world.sim(id).starvation.min(spare);
                world.sim_mut(p).starvation += give;
                world.sim_mut(p).prestige += HELP_PRESTIGE;
                world.sim_mut(id).starvation -= give;
                world.stats.famine_help += 1;
                world.stats.famine_food += give;
                let (mine, other) = (world.tribes[t].id, world.tribes[theirs as usize].id);
                world.shift_relation(mine, other, HELP_WARMTH);
                if world.sim(id).starvation <= HUNGRY {
                    break;
                }
            }
        }
    }

    for tribe in &world.tribes {
        for &id in &tribe.members {
            tribe_of[id as usize] = NO_TRIBE;
        }
    }
    world.index_scratch = tribe_of;
}

fn unlink(world: &mut World, a: SimId, b: SimId) {
    world.sim_mut(a).gift_partners.retain(|&x| x != b);
    world.sim_mut(b).gift_partners.retain(|&x| x != a);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::{Config, Tribe};

    #[test]
    fn a_hungry_sim_is_fed_by_a_partner_abroad() {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            starting_population: 4,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        let mut w = World::new(cfg, 3);
        let mut other = Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(2);
        w.tribes.push(other);
        let (hungry, host) = (w.tribes[0].members[0], w.tribes[1].members[0]);
        w.sim_mut(hungry).gift_partners.push(host);
        w.sim_mut(host).gift_partners.push(hungry);
        w.sim_mut(host).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(hungry).starvation = 1.5;
        w.sim_mut(host).starvation = -1.0;
        exchange_stage(&mut w);
        assert!(w.sim(hungry).starvation < 1.5, "the partner shared");
        assert!(w.sim(host).starvation > -1.0, "out of their own reserves");
        assert!(w.index_scratch.iter().all(|&x| x == NO_TRIBE), "scratch table is reset");
    }
}
