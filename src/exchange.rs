//! Famine gift exchange (after the !Kung hxaro): adults keep gift partners in
//! other tribes, near and far, and call on them when they go hungry. Weather
//! varies by region and the lean season comes at different times in different
//! places, so a distant partner's good year often falls in your bad one: the
//! partnerships pool risk across the land. Food carried far loses some on the way.
//!
//! Partners keep count. Someone who owes a partner is all but obliged to help
//! them in turn; someone who has taken a lot without giving back finds their
//! partner less and less willing, and a refusal ends the pact. Sims who marry
//! or flee into another tribe keep ties with the close kin they left behind.

use crate::maths::Maths;
use crate::genes::Trait;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::tech::{self, Tech};
use crate::trade;
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance that two adults of tribes next to each other meet; it falls
/// off with distance, and tribes farther apart than `MAX_REACH` parcels never meet.
const MEET_RATE: f64 = 0.2;
const REACH: f32 = 2.5;
const MAX_REACH: f32 = 6.0;
/// Share of food lost per parcel it is carried to a partner.
const TRANSIT_LOSS: f32 = 0.05;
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

/// Food owed (either way) at which willingness changes by a factor of e.
const TRUST: f32 = 2.0;

const NO_TRIBE: u32 = u32::MAX;

/// A gift partnership, as one side sees it.
#[derive(Clone, Copy, Debug)]
pub struct Gift {
    pub partner: SimId,
    /// Food given to the partner minus food received from them: positive
    /// means the partner owes this sim.
    pub balance: f32,
}

fn balance(sim: &Sim, partner: SimId) -> f32 {
    sim.gift_partners.iter().find(|g| g.partner == partner).map_or(0.0, |g| g.balance)
}

fn add_balance(world: &mut World, sim: SimId, partner: SimId, food: f32) {
    if let Some(g) = world.sim_mut(sim).gift_partners.iter_mut().find(|g| g.partner == partner) {
        g.balance += food;
    }
}

fn link(world: &mut World, a: SimId, b: SimId) {
    world.sim_mut(a).gift_partners.push(Gift { partner: b, balance: 0.0 });
    world.sim_mut(b).gift_partners.push(Gift { partner: a, balance: 0.0 });
}

fn has_room(s: &Sim) -> bool {
    s.gift_partners.len() < MAX_PARTNERS
}

/// How willing `helper` is to feed `asker`. Generosity sets the base, and
/// for close kin, kin preference if it is higher. A debt to the asker makes
/// helping all but certain; a debt the asker owes makes it ever less likely.
pub fn willingness(helper: &Sim, asker: &Sim) -> f64 {
    let mut base = 0.5 + helper.t(Trait::Generosity) / 200.0;
    if social::close_kin(helper, asker) {
        base = base.max(0.5 + helper.t(Trait::KinPreference) / 200.0);
    }
    let owed = balance(helper, asker.id);
    let w = if owed < 0.0 { base + (1.0 - base) * (1.0 - (owed / TRUST).e_to()) } else { base * (-owed / TRUST).e_to() };
    w as f64
}

/// A sim who has just moved to another tribe keeps gift ties with close
/// adult kin still in the tribe they left, as far as both sides care to.
pub fn keep_ties(world: &mut World, mover: SimId, left: usize) {
    let kin: Vec<SimId> = social::kin_of(world, mover)
        .into_iter()
        .filter(|k| world.tribes[left].members.contains(k))
        .collect();
    for k in kin {
        let (m, s) = (world.sim(mover), world.sim(k));
        if !has_room(m) || !has_room(s) || m.gift_partners.iter().any(|g| g.partner == k) {
            continue;
        }
        let care = |x: &Sim| (x.t(Trait::Generosity).max(x.t(Trait::KinPreference)) / 100.0) as f64;
        let (a, b) = (care(m), care(s));
        if world.rng.gen_bool(a) && world.rng.gen_bool(b) {
            link(world, mover, k);
            world.stats.gift_partnerships += 1;
            world.stats.kin_partnerships += 1;
        }
    }
}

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

    let centres: Vec<Option<(f32, f32)>> = world.tribes.iter().map(|t| world.land.centre(&t.cells)).collect();
    let distance = |a: usize, b: usize| match (centres[a], centres[b]) {
        (Some((ax, ay)), Some((bx, by))) => ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt(),
        _ => f32::INFINITY,
    };

    // New partnerships: two adults of tribes within reach meet, more often
    // the closer the tribes are, and each agrees as far as they are generous.
    for a in 0..world.tribes.len() {
        let my_id = world.tribes[a].id;
        for b in a + 1..world.tribes.len() {
            let d = distance(a, b);
            if d > MAX_REACH {
                continue;
            }
            let their_id = world.tribes[b].id;
            let meet = MEET_RATE * (-(d - 1.0).max(0.0) / REACH).e_to() as f64;
            if world.relation(my_id, their_id) < MIN_RELATION || !world.rng.gen_bool(meet) {
                continue;
            }
            let open = |world: &World, t: usize| -> Vec<SimId> {
                world.tribes[t]
                    .members
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let s = world.sim(id);
                        s.alive && s.is_adult() && !s.is_bound(month) && has_room(s)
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
            if agrees(world, x) && agrees(world, y) && !world.sim(x).gift_partners.iter().any(|g| g.partner == y) {
                link(world, x, y);
                world.stats.gift_partnerships += 1;
            }
        }
    }

    // The hungry call on their partners abroad. A partner with reserves feeds
    // them as far as they are willing (see `willingness`); one who could but
    // won't ends the partnership.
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
            let mut partners: Vec<SimId> = world.sim(id).gift_partners.iter().map(|g| g.partner).collect();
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
                let owed_to_asker = balance(partner, id) < 0.0;
                let willing = willingness(partner, world.sim(id));
                if !world.rng.gen_bool(willing.clamp(0.0, 1.0)) {
                    unlink(world, id, p);
                    world.stats.gift_partnerships_broken += 1;
                    continue;
                }
                let lost = if tech::masters(world, world.sim(p), Tech::Wheel) { tech::CART_LOSS * TRANSIT_LOSS } else { TRANSIT_LOSS };
                let carried = 1.0 - lost * distance(t, theirs as usize).min(MAX_REACH);
                let give = (world.sim(id).starvation / carried).min(spare);
                // Whoever helps has to get there, and may think better of it.
                let kept = if trade::on(world) {
                    let (from, to) = (world.sim(p).camp, world.sim(id).camp);
                    let porters = trade::porters(world, theirs as usize, from, give, Some(p));
                    if porters.is_empty() {
                        continue;
                    }
                    let passage = trade::escort_shipment(world, theirs as usize, t, from, to, &porters, give, trade::Cargo::Gift);
                    if !passage.went {
                        continue;
                    }
                    trade::meet(world, &porters, id);
                    passage.kept
                } else {
                    1.0
                };
                world.sim_mut(p).starvation += give;
                world.sim_mut(id).starvation -= give * carried * kept;
                world.stats.famine_distance += distance(t, theirs as usize).min(MAX_REACH) * give;
                // Nothing is owed to, or thought of, someone who died on the way.
                if world.sim(p).alive {
                    world.sim_mut(p).prestige += HELP_PRESTIGE;
                    add_balance(world, p, id, give);
                    add_balance(world, id, p, -give);
                }
                world.stats.famine_help += 1;
                if owed_to_asker {
                    world.stats.famine_help_returned += 1;
                }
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
    world.sim_mut(a).gift_partners.retain(|g| g.partner != b);
    world.sim_mut(b).gift_partners.retain(|g| g.partner != a);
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
            founding_tribes: 1,
            starting_population: 4,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            depletion: false,
            camps: false,
            restraint: false,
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
        let mut w = World::new(cfg, 3);
        let mut other = Tribe::new(1, ElectionMethod::Tournament);
        other.members = w.tribes[0].members.split_off(2);
        w.tribes.push(other);
        let (hungry, host) = (w.tribes[0].members[0], w.tribes[1].members[0]);
        link(&mut w, hungry, host);
        w.sim_mut(host).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(hungry).starvation = 1.5;
        w.sim_mut(host).starvation = -1.0;
        exchange_stage(&mut w);
        assert!(w.sim(hungry).starvation < 1.5, "the partner shared");
        assert!(w.sim(host).starvation > -1.0, "out of their own reserves");
        assert!(w.index_scratch.iter().all(|&x| x == NO_TRIBE), "scratch table is reset");
        let given = -balance(w.sim(hungry), host);
        assert!(given > 0.0 && (balance(w.sim(host), hungry) - given).abs() < 1e-6, "both sides keep count");
    }

    #[test]
    fn only_those_fit_to_travel_carry_a_gift_abroad() {
        // A hungry one and their partner abroad, who is sworn off the road:
        // what was given, and whether the partner got the credit.
        let fed = |others_fit: bool| {
            let cfg = Config { grid: 4, founding_tribes: 1, starting_population: 4, years: 0, ..Config::default() };
            let mut w = World::new(cfg, 3);
            let mut other = Tribe::new(1, ElectionMethod::Tournament);
            other.members = w.tribes[0].members.split_off(2);
            w.tribes.push(other);
            w.tribes[1].cells = vec![1];
            for (t, cell) in [(0, 0), (1, 1)] {
                for id in w.tribes[t].members.clone() {
                    let s = w.sim_mut(id);
                    (s.age, s.camp, s.starvation, s.bond, s.sits_out) = (crate::sim::ages::ADULT + 100, cell, 0.0, None, false);
                    s.gift_partners.clear();
                }
            }
            let (hungry, host, porter) = (w.tribes[0].members[0], w.tribes[1].members[0], w.tribes[1].members[1]);
            link(&mut w, hungry, host);
            w.sim_mut(host).traits.set(Trait::Generosity, 100.0);
            w.sim_mut(host).sits_out = true;
            w.sim_mut(porter).sits_out = !others_fit;
            w.sim_mut(hungry).starvation = 1.5;
            w.sim_mut(host).starvation = -1.0;
            exchange_stage(&mut w);
            let went = w.trade_contacts.contains(&(porter, hungry));
            assert!(!w.trade_contacts.iter().any(|c| c.0 == host), "the unfit stay at home");
            (went, w.stats.famine_help, w.sim(hungry).starvation < 1.5)
        };
        assert_eq!(fed(true), (true, 1, true));
        assert_eq!(fed(false), (false, 0, false));
    }

    #[test]
    fn partners_repay_debts_and_tire_of_takers() {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 2,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            farming_tribes: 0,
            depletion: false,
            camps: false,
            restraint: false,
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
        let mut w = World::new(cfg, 3);
        let (a, b) = (w.tribes[0].members[0], w.tribes[0].members[1]);
        for id in [a, b] {
            w.sim_mut(id).traits.set(Trait::Generosity, 20.0);
            w.sim_mut(id).mother = None;
        }
        link(&mut w, a, b);
        let fresh = willingness(w.sim(a), w.sim(b));
        // b has taken 6 food from a and given nothing back.
        add_balance(&mut w, a, b, 6.0);
        add_balance(&mut w, b, a, -6.0);
        assert!(willingness(w.sim(a), w.sim(b)) < fresh * 0.1, "a tires of a taker");
        assert!(willingness(w.sim(b), w.sim(a)) > 0.95, "b is all but obliged to help a");
    }
}
