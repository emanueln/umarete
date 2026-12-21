//! Lieutenants: sub-networks inside a patronage network.
//!
//! An adult who follows a patron and has at least `MIN_FOLLOWING` adults in
//! their own following, counting themselves, is a lieutenant of their direct
//! patron. Lieutenants can be nested, and someone counts in the following of
//! every lieutenant above them. Each month we measure each lieutenant's size,
//! strength, hunger and preferred customs, and how restless they are with the
//! network they are in. They are measured only; they do not act on it yet.

use crate::culture::{self, Customs};
use crate::social::{Factions, NONE};
use crate::world::World;

/// Adults a following needs, counting the lieutenant, to be a sub-network.
pub const MIN_FOLLOWING: usize = 3;
/// Monthly decay of a lieutenant's unrest.
const UNREST_DECAY: f32 = 0.9;
/// Unrest above which a lieutenant counts as restless.
pub const RESTLESS_THRESHOLD: f32 = 0.5;

pub struct Lieutenant {
    /// Position in `Factions`.
    pub pos: usize,
    /// Position of the direct patron in `Factions`.
    pub boss: usize,
    /// Adults in the following, counting the lieutenant.
    pub size: usize,
    /// Expected fighting strength of the following (`f.expected[pos]`).
    pub strength: f32,
    /// Mean hunger of the following.
    pub hunger: f32,
    /// Mean preferred customs of the following.
    pub customs: Customs,
}

/// The lieutenants of the active tribe, in ascending `pos` order.
pub fn lieutenants(world: &World, f: &Factions) -> Vec<Lieutenant> {
    let n = f.len();
    let standing = &world.tribe.standing;
    let mut sizes = vec![0usize; n];
    let mut hunger = vec![0.0f32; n];
    let mut customs = vec![[0.0f32; culture::COUNT]; n];
    // Walk from each adult up the patron chain, adding them to every ancestor's
    // sums. Their own position is included, so a following counts its leader.
    for i in 0..n {
        let id = f.adults[i];
        let sim = world.sim(id);
        let hunger_i = sim.starvation.max(0.0);
        let pref = culture::preference(sim, standing.get(&id).copied());
        let mut j = i;
        loop {
            sizes[j] += 1;
            hunger[j] += hunger_i;
            for k in 0..culture::COUNT {
                customs[j][k] += pref[k];
            }
            if f.patron[j] == NONE {
                break;
            }
            j = f.patron[j] as usize;
        }
    }
    let mut out = Vec::new();
    for i in 0..n {
        if f.patron[i] == NONE || sizes[i] < MIN_FOLLOWING {
            continue;
        }
        let size = sizes[i];
        let mean_customs = customs[i].map(|v| v / size as f32);
        out.push(Lieutenant {
            pos: i,
            boss: f.patron[i] as usize,
            size,
            strength: f.expected[i],
            hunger: hunger[i] / size as f32,
            customs: mean_customs,
        });
    }
    out
}

/// Measure the lieutenants and update their unrest with the network they are
/// in, counting them in the run's statistics. Every adult who is not a
/// lieutenant has no unrest.
pub fn update_unrest(world: &mut World, f: &Factions, network_customs: &[Customs]) -> Vec<Lieutenant> {
    let n = f.len();
    let mut net_hunger = vec![0.0f32; n];
    let mut net_size = vec![0usize; n];
    for i in 0..n {
        let r = f.root[i] as usize;
        net_hunger[r] += world.sim(f.adults[i]).starvation.max(0.0);
        net_size[r] += 1;
    }
    for i in 0..n {
        if f.root[i] as usize == i && net_size[i] >= 2 {
            world.stats.network_months += 1;
        }
    }
    let mut deepest = 0u32;
    for i in 0..n {
        let mut levels = 1u32;
        let mut j = i;
        while f.patron[j] != NONE {
            j = f.patron[j] as usize;
            levels += 1;
        }
        deepest = deepest.max(levels);
    }
    world.stats.deepest_network = world.stats.deepest_network.max(deepest);

    let list = lieutenants(world, f);
    // Clear everyone, so that whoever stopped being a lieutenant keeps none,
    // but carry on from last month's unrest for those who still are.
    let before: Vec<f32> = f.adults.iter().map(|&id| std::mem::take(&mut world.sim_mut(id).unrest)).collect();
    let mut restless = 0u32;
    for l in &list {
        debug_assert!(l.strength.is_finite(), "expected strength should be a real number");
        let r = f.root[l.boss] as usize;
        let rest_hunger = (net_hunger[r] - l.hunger * l.size as f32) / (net_size[r] - l.size) as f32;
        let sim = world.sim_mut(f.adults[l.pos]);
        sim.unrest = before[l.pos] * UNREST_DECAY
            + (l.hunger - rest_hunger).max(0.0)
            + culture::GAP_GRIEVANCE * (culture::gap(l.customs, network_customs[r]) - culture::TOLERANCE).max(0.0);
        if sim.unrest > RESTLESS_THRESHOLD {
            restless += 1;
        }
    }
    world.stats.lieutenant_months += list.len() as u32;
    world.stats.lieutenant_followers += list.iter().map(|l| l.size as u32).sum::<u32>();
    world.stats.restless_lieutenant_months += restless;
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::politics::ElectionMethod;
    use crate::sim::{Sex, SimId};
    use crate::world::Config;

    fn world(population: u32) -> World {
        let cfg = Config {
            capacity: 100.0,
            grid: 8,
            founding_tribes: 1,
            starting_population: population,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        w.tribe.customs[culture::DIVISION] = 0.0;
        w
    }

    /// root m0 -> A m1 -> B m2, C m3; root m0 -> D m4.
    fn chain(w: &mut World) -> Vec<SimId> {
        let m = w.tribe.members.clone();
        w.sim_mut(m[1]).patron = Some(m[0]);
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        w.sim_mut(m[4]).patron = Some(m[0]);
        m
    }

    /// Give everyone the same views and situation, so only hunger differs.
    fn same_views(w: &mut World) {
        w.tribe.standing.clear();
        let members = w.tribe.members.clone();
        for id in members {
            let s = w.sim_mut(id);
            s.sex = Sex::Male;
            s.partner = None;
            s.norms = [0.5; culture::COUNT];
        }
    }

    #[test]
    fn only_a_sub_network_leader_is_a_lieutenant() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        w.sim_mut(m[1]).starvation = 0.5;
        w.sim_mut(m[2]).starvation = 0.0;
        w.sim_mut(m[3]).starvation = 1.0;
        let f = Factions::build(&mut w);
        let ls = lieutenants(&w, &f);
        assert_eq!(ls.len(), 1, "only A leads a following of 3");
        let l = &ls[0];
        assert_eq!(l.pos, f.pos_of(m[1]).unwrap());
        assert_eq!(l.boss, f.pos_of(m[0]).unwrap());
        assert_eq!(l.size, 3);
        assert_eq!(l.strength, f.expected[l.pos]);
        assert!((l.hunger - 0.5).abs() < 1e-6, "hunger {}", l.hunger);
        f.release(&mut w);
    }

    #[test]
    fn hungry_sub_network_in_a_fed_network_gains_unrest() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        let prefs = culture::network_preferences(&w, &f);
        let ls = update_unrest(&mut w, &f, &prefs);
        assert_eq!(ls.len(), 1);
        assert!((w.sim(m[1]).unrest - 0.25).abs() < 1e-6, "unrest {}", w.sim(m[1]).unrest);
        for &id in &[m[0], m[2], m[3], m[4]] {
            assert_eq!(w.sim(id).unrest, 0.0, "only a lieutenant has unrest");
        }
        f.release(&mut w);
    }

    #[test]
    fn unrest_builds_up_month_by_month() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        let prefs = culture::network_preferences(&w, &f);
        update_unrest(&mut w, &f, &prefs);
        update_unrest(&mut w, &f, &prefs);
        let expected = 0.25 * UNREST_DECAY + 0.25;
        assert!((w.sim(m[1]).unrest - expected).abs() < 1e-6, "unrest {}", w.sim(m[1]).unrest);
        f.release(&mut w);
    }

    #[test]
    fn equally_hungry_network_with_same_customs_stays_calm() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        let members = w.tribe.members.clone();
        for id in members {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        let prefs = culture::network_preferences(&w, &f);
        let ls = update_unrest(&mut w, &f, &prefs);
        assert_eq!(ls.len(), 1);
        assert_eq!(w.sim(m[1]).unrest, 0.0);
        f.release(&mut w);
    }

    #[test]
    fn someone_who_stops_being_a_lieutenant_drops_to_zero() {
        let mut w = world(5);
        let m = chain(&mut w);
        same_views(&mut w);
        for &id in &[m[1], m[2], m[3]] {
            w.sim_mut(id).starvation = 0.25;
        }
        let f = Factions::build(&mut w);
        let prefs = culture::network_preferences(&w, &f);
        update_unrest(&mut w, &f, &prefs);
        f.release(&mut w);
        assert!(w.sim(m[1]).unrest > 0.0);

        // C stops following A, so A's following is only A and B.
        w.sim_mut(m[3]).patron = Some(m[0]);
        let f = Factions::build(&mut w);
        let prefs = culture::network_preferences(&w, &f);
        let ls = update_unrest(&mut w, &f, &prefs);
        assert!(ls.is_empty());
        assert_eq!(w.sim(m[1]).unrest, 0.0);
        f.release(&mut w);
    }
}
