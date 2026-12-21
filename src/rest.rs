//! Stopping when there is enough: those who share food forage until this
//! month's needs and dues are covered and a few months are put by, then rest.
//! Ground that isn't worked keeps its stocks.

use crate::camp;
use crate::culture;
use crate::food;
use crate::genes::Trait;
use crate::politics::{self, Policy};
use crate::sim::SimId;
use crate::tech::{self, Artifact};
use crate::world::World;

/// Gathered beyond this month's needs, against bad luck.
const MARGIN: f32 = 0.2;
/// Months of need people like to have put by, for the lean season, and the
/// months over which they make up what is missing.
const RESERVE: f32 = 4.0;
const FILL: f32 = 3.0;
/// Nobody stays in camp all month.
const LEAST: f32 = 0.2;

/// Combat power gained at full martial training (+80%).
pub const TRAIN_BONUS: f32 = 0.8;
/// Duel roll bonus at full martial training.
pub const TRAIN_DUEL_BONUS: f32 = 3.0;
/// Share of the way to 1.0 gained per full month of training.
const TRAIN_GAIN: f32 = 0.15;
/// Monthly decay of martial training when not practiced.
const TRAIN_DECAY: f32 = 0.015;
/// Food cost of a full month of training exertion, drawn from reserves.
const TRAIN_FOOD: f32 = 0.12;
/// Minimum reserves (starvation at or below this) needed to spend calories training
/// or building heavy war gear.
const TRAIN_RESERVE: f32 = -0.15;
/// Monthly decay of an idle heavy crafting project.
const PROJECT_DECAY: f32 = 0.02;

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

/// Allocate each living adult's unallocated free time after foraging, farming
/// and tinkering. Adults put free time into building labor-intensive war gear
/// they know how to make, then into training for war (driven by threat,
/// ferocity, ambition and loyalty), and rest the remainder.
pub fn spend_free_time(world: &mut World, members: &[SimId], work: &[f32]) {
    let my_id = world.tribe.id;
    let threat = world
        .land
        .neighbouring_tribes(&world.tribe.cells, my_id)
        .into_iter()
        .map(|other| (-world.relation(my_id, other)).max(0.0))
        .fold(0.0f32, f32::max);
    let ferocity = world.tribe.customs[culture::FEROCITY];
    let division = world.tribe.customs[culture::DIVISION];
    let month = world.month;
    for (&id, &w) in members.iter().zip(work) {
        let s = world.sim(id);
        if !s.alive || !s.is_adult() {
            continue;
        }
        let free = ((1.0 - w) * s.working_month()).max(0.0);
        let is_farmer = !s.fields.is_empty() || s.partner.is_some_and(|p| !world.sim(p).fields.is_empty());
        world.sim_mut(id).free_time = free;
        world.stats.free_time += free as f64;
        if is_farmer {
            world.stats.farmer_turns += 1;
            world.stats.farmer_free += free as f64;
        } else {
            world.stats.forager_turns += 1;
            world.stats.forager_free += free as f64;
        }
        if !world.cfg.war_prep {
            continue;
        }
        let s = world.sim_mut(id);
        s.training *= 1.0 - TRAIN_DECAY;
        let mut free_left = free;
        let mut crafted = 0.0f32;
        let target = s
            .project
            .filter(|&(a, _)| tech::knows(s.knows, a.tech()) && !tech::has(&s.goods, a))
            .or_else(|| {
                Artifact::ALL
                    .into_iter()
                    .find(|&a| a.is_heavy() && tech::knows(s.knows, a.tech()) && !tech::has(&s.goods, a))
                    .map(|a| (a, 0.0))
            });
        let mut finished = None;
        if let Some((artifact, mut progress)) = target {
            if free_left > 0.0 && !s.is_bound(month) && s.starvation <= TRAIN_RESERVE {
                let cost = artifact.work_cost();
                let food_per_work = artifact.food_cost() / cost;
                let remaining = (cost - progress).max(0.0);
                let affordable = ((TRAIN_RESERVE - s.starvation) / food_per_work).max(0.0);
                crafted = free_left.min(remaining).min(affordable);
                progress += crafted;
                free_left -= crafted;
                s.starvation += food_per_work * crafted;
                if progress + 1e-5 >= cost {
                    s.goods[artifact as usize] += 1;
                    s.project = None;
                    finished = Some(artifact);
                } else {
                    s.project = Some((artifact, progress));
                }
            } else if progress > 0.0 {
                progress *= 1.0 - PROJECT_DECAY;
                s.project = (progress >= 0.01).then_some((artifact, progress));
            }
        } else {
            s.project = None;
        }
        let mut trained = 0.0f32;
        if free_left > 0.0 && !s.is_bound(month) && !s.sits_out && s.starvation <= TRAIN_RESERVE {
            let fights = culture::fights(s, division);
            let edge = (s.t(Trait::Ambition).max(s.t(Trait::Loyalty)) / 100.0).clamp(0.0, 1.0);
            let drive = ((0.25 + 0.5 * ferocity + 0.5 * threat) * (0.4 + 0.6 * edge) * fights).clamp(0.0, 1.0);
            let affordable = ((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD).max(0.0);
            trained = (free_left * drive).min(affordable);
            if trained > 0.0 {
                s.training = (s.training + TRAIN_GAIN * trained * (1.0 - s.training)).min(1.0);
                s.starvation += TRAIN_FOOD * trained;
            }
        }
        let heavy = [Artifact::Shield, Artifact::Armor, Artifact::BronzeWeapon]
            .into_iter()
            .filter(|&a| tech::has(&s.goods, a))
            .count() as u64;
        if let Some(a) = finished {
            world.stats.goods_built += 1;
            let k = match a {
                Artifact::Shield => 0,
                Artifact::Armor => 1,
                _ => 2,
            };
            world.stats.heavy_built[k] += 1;
        }
        world.stats.craft_time += crafted as f64;
        world.stats.train_time += trained as f64;
        if is_farmer {
            world.stats.farmer_craft += crafted as f64;
            world.stats.farmer_train += trained as f64;
            world.stats.farmer_heavy += heavy;
        } else {
            world.stats.forager_craft += crafted as f64;
            world.stats.forager_train += trained as f64;
            world.stats.forager_heavy += heavy;
        }
    }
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
            war_prep: true,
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

    #[test]
    fn adults_train_for_war_in_free_time_when_fed() {
        let (mut w, m) = world();
        let (trained, busy, hungry) = (m[0], m[1], m[2]);
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
            w.sim_mut(id).traits.set(Trait::Ambition, 90.0);
        }
        w.tribe.customs[culture::FEROCITY] = 0.8;
        w.tribe.customs[culture::DIVISION] = 0.0;
        let power_before = w.sim(trained).combat_power();
        w.sim_mut(hungry).starvation = 0.5;
        let work = vec![0.2, 1.0, 0.2, 0.5, 0.5, 0.5];
        for _ in 0..12 {
            w.sim_mut(trained).starvation = -1.0;
            spend_free_time(&mut w, &m, &work);
        }
        assert!(w.sim(trained).training > 0.2, "got {}", w.sim(trained).training);
        assert!(w.sim(trained).combat_power() > power_before);
        assert_eq!(w.sim(busy).training, 0.0, "no free time means no training");
        assert_eq!(w.sim(hungry).training, 0.0, "hungry adults do not train");
        // Training decays when not practiced.
        let peak = w.sim(trained).training;
        spend_free_time(&mut w, &m, &vec![1.0; m.len()]);
        assert!(w.sim(trained).training < peak);
    }

    #[test]
    fn war_prep_off_leaves_training_at_zero() {
        let (mut w, m) = world();
        w.cfg.war_prep = false;
        for &id in &m {
            w.sim_mut(id).starvation = -1.0;
        }
        spend_free_time(&mut w, &m, &vec![0.2; m.len()]);
        assert!(m.iter().all(|&id| w.sim(id).training == 0.0));
        assert!(w.sim(m[0]).free_time > 0.0, "free time is still measured");
    }

    #[test]
    fn heavy_war_gear_requires_sustained_free_time_and_surplus() {
        let (mut w, m) = world();
        let (farmer, forager, hungry) = (m[0], m[1], m[2]);
        for &id in &[farmer, forager, hungry] {
            w.sim_mut(id).knows = tech::with(&[tech::Tech::BronzeWeapon]);
            w.sim_mut(id).starvation = -1.0;
        }
        w.sim_mut(hungry).starvation = 0.0;
        // farmer has 0.8 free/month; forager has 0.08 free/month; hungry has 0.8 free but no surplus.
        let work = vec![0.2, 0.92, 0.2, 1.0, 1.0, 1.0];
        for _ in 0..6 {
            w.sim_mut(farmer).starvation = -1.0;
            w.sim_mut(forager).starvation = -1.0;
            spend_free_time(&mut w, &m, &work);
        }
        assert!(tech::has(&w.sim(farmer).goods, Artifact::BronzeWeapon), "6 off-season months finish a bronze weapon");
        assert!(!tech::has(&w.sim(forager).goods, Artifact::BronzeWeapon), "little free time cannot finish in 6 months");
        assert!(w.sim(forager).project.is_some_and(|(a, p)| a == Artifact::BronzeWeapon && p > 0.4 && p < 0.6));
        assert!(!tech::has(&w.sim(hungry).goods, Artifact::BronzeWeapon));
        assert_eq!(w.sim(hungry).project, None);
        assert_eq!(w.stats.heavy_built[2], 1);
    }
}
