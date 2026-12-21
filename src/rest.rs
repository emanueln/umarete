//! Stopping when there is enough: those who share food forage until this
//! month's needs and dues are covered and a few months are put by, then rest.
//! Ground that isn't worked keeps its stocks.

use crate::camp;
use crate::food;
use crate::politics::{self, Policy};
use crate::sim::SimId;
use crate::world::World;

/// Gathered beyond this month's needs, against bad luck.
const MARGIN: f32 = 0.2;
/// Months of need people like to have put by, for the lean season, and the
/// months over which they make up what is missing.
const RESERVE: f32 = 4.0;
const FILL: f32 = 3.0;
/// Nobody stays in camp all month.
const LEAST: f32 = 0.2;

#[derive(Default)]
struct Share {
    need: f32,
    have: f32,
    /// What a full month's foraging by all of them would bring.
    reach: f32,
    hungry: bool,
}

/// Who shares what `id` brings home: their network if it pools, else their
/// household.
fn sharers(world: &World, members: &[SimId], id: SimId) -> SimId {
    let s = world.sim(id);
    let here = |p: SimId| world.sim(p).alive && members.binary_search(&p).is_ok();
    let id = if s.is_adult() { id } else { [s.mother, s.father].into_iter().flatten().find(|&p| here(p)).unwrap_or(id) };
    let head = camp::leader_of(world, id);
    let pooling = head != id || members.iter().any(|&m| m != id && world.sim(m).patron == Some(id) && world.sim(m).is_adult());
    if pooling && here(head) && politics::policy_of(world, head) != Policy::Merit {
        return head;
    }
    let s = world.sim(id);
    s.partner.filter(|&p| s.is_female() && here(p)).unwrap_or(id)
}

/// The share of a month each member needs to work this month.
pub fn work(world: &World, members: &[SimId]) -> Vec<f32> {
    if !world.cfg.restraint {
        return vec![1.0; members.len()];
    }
    let mut sorted = members.to_vec();
    sorted.sort_unstable();
    let season = world.land.season_of(&world.tribe.cells, world.month);
    let keys: Vec<SimId> = members.iter().map(|&id| sharers(world, &sorted, id)).collect();
    let mut shares: std::collections::BTreeMap<SimId, Share> = Default::default();
    for (&id, &key) in members.iter().zip(&keys) {
        let s = world.sim(id);
        let share = shares.entry(key).or_default();
        share.need += food::need(world, id);
        share.have += s.store + s.grain + (-s.starvation).max(0.0);
        share.reach += s.foraged * (1.0 - s.farming) * season;
        share.hungry |= s.starvation > 0.0;
    }
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive);
    keys.iter()
        .map(|&key| {
            let share = &shares[&key];
            if share.hungry || share.reach <= 0.0 {
                return 1.0;
            }
            let dues = chief.filter(|&c| c != key).map_or(0.0, |c| politics::tribute_rate(world.sim(c)) * world.sim(key).pays);
            let wanted = share.need * (1.0 + MARGIN) + (share.need * RESERVE - share.have) / FILL;
            (wanted / (1.0 - dues).max(0.5) / share.reach).clamp(LEAST, 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::Config;

    fn world() -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 6,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
            depletion: true,
            camps: false,
            restraint: true,
        };
        let mut w = World::new(cfg, 4);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.foraged, s.starvation) = (None, None, 300, 3.0, 0.0);
        }
        (w, m)
    }

    #[test]
    fn people_stop_when_they_have_enough() {
        let (mut w, m) = world();
        let easy = work(&w, &m)[0];
        assert!(easy < 1.0, "a good forager doesn't need the whole month: {easy}");
        w.sim_mut(m[0]).store = 100.0;
        assert_eq!(work(&w, &m)[0], LEAST, "with plenty put by");
        w.sim_mut(m[0]).store = 0.0;
        w.sim_mut(m[0]).foraged = 0.5;
        assert_eq!(work(&w, &m)[0], 1.0, "a poor one does");
        w.sim_mut(m[0]).foraged = 3.0;
        w.sim_mut(m[0]).starvation = 0.5;
        assert_eq!(work(&w, &m)[0], 1.0, "and the hungry");
        w.cfg.restraint = false;
        assert!(work(&w, &m).iter().all(|&x| x == 1.0));
    }

    #[test]
    fn resting_leaves_more_on_the_land_and_is_not_mistaken_for_want() {
        let take = |store: f32| {
            let (mut w, m) = world();
            for &id in &m {
                w.sim_mut(id).store = store;
            }
            let worked = work(&w, &m);
            let food: f32 = crate::wild::harvest(&mut w, &m, &worked).iter().sum();
            (food, w.sim(m[0]).foraged)
        };
        let (busy, idle) = (take(0.0), take(100.0));
        assert!(idle.0 < 0.5 * busy.0, "{idle:?} {busy:?}");
        assert!(idle.1 > 0.9 * busy.1, "what they could gather is not forgotten");
    }
}
