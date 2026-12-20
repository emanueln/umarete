//! Deaths, reproduction, mating and aging.

use crate::genes::{Genome, Trait};
use crate::{marriage, politics, social, tech};
use crate::sim::{DeathCause, Sim, SimId, ages};
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Remove the dead from the tribe and deal with the consequences.
pub fn handle_deaths(world: &mut World) {
    let dead: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| !world.sim(id).alive).collect();
    if dead.is_empty() {
        return;
    }
    for &id in &dead {
        if world.tribe.chief == Some(id) {
            politics::chief_died(world);
        }
        // A dead leader's network store falls to the tribe; a dead debtor's debt is lost.
        let (store, debt) = (world.sim(id).store, world.sim(id).debt);
        world.tribe.food_store += store;
        world.sim_mut(id).store = 0.0;
        world.stats.defaulted += debt;
        // An unborn child dies with its mother.
        if let Some(fetus) = world.sim(id).carrying {
            world.kill(fetus, DeathCause::MotherDied);
        }
        pass_on_captives(world, id);
    }
    world.tribe.members.retain(|&id| world.sims[id as usize].alive);

    let month = world.month;
    let members = world.tribe.members.clone();
    for id in members {
        let dead: Vec<SimId> = marriage::spouses(world.sim(id)).into_iter().filter(|&p| !world.sim(p).alive).collect();
        for &p in &dead {
            marriage::unpair(world, id, p);
        }
        // Grief keeps the widowed from remarrying for a while; a man with other
        // wives still has a household.
        if !dead.is_empty() && world.sim(id).partner.is_none() {
            world.sim_mut(id).grieving_until = month + ages::GRIEF_MONTHS;
        }
    }
}

/// A dead captor's captives pass to their heir: their eldest adult child in
/// the tribe, else their partner, else their own patron. With no heir, or if
/// the heir would be the captive's own child, the captives go free.
fn pass_on_captives(world: &mut World, dead: SimId) {
    let month = world.month;
    let captives: Vec<SimId> = world
        .tribe
        .members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && s.patron == Some(dead) && s.is_bound(month)
        })
        .collect();
    if captives.is_empty() {
        return;
    }
    let in_tribe = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive && s.is_adult() && world.tribe.members.contains(&id)
    };
    let d = world.sim(dead);
    let mut heirs: Vec<SimId> = d.children.iter().copied().filter(|&c| in_tribe(world, c)).collect();
    heirs.sort_by_key(|&c| std::cmp::Reverse(world.sim(c).age));
    heirs.extend(d.partner.filter(|&p| in_tribe(world, p)));
    heirs.extend(d.patron.filter(|&p| in_tribe(world, p)));
    for captive in captives {
        let heir = heirs.iter().copied().find(|&h| {
            let s = world.sim(h);
            h != captive && s.mother != Some(captive) && s.father != Some(captive) && !world.sim(h).is_bound(month)
        });
        let s = world.sim_mut(captive);
        match heir {
            Some(h) => {
                s.patron = Some(h);
                world.stats.captives_inherited += 1;
            }
            None => {
                s.patron = None;
                s.bound_until = month;
                world.stats.captives_freed += 1;
            }
        }
    }
}

pub fn reproduction_stage(world: &mut World) {
    let women: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| is_fertile(world, id)).collect();
    for mother in women {
        let chance = conception_chance(world, mother);
        if world.rng.gen_range(1..=100) as f32 >= chance * 100.0 {
            continue;
        }
        let father = world.sim(mother).partner.expect("fertile women have partners");
        let genome = Genome::inherit(
            &world.sims[mother as usize].genome,
            &world.sims[father as usize].genome,
            world.cfg.mutation_rate,
            &mut world.rng,
        );
        let baby = world.add_sim(genome, Some(mother), Some(father), 0);
        world.tribe.members.push(baby);
        world.sim_mut(mother).carrying = Some(baby);
        world.sim_mut(mother).children.push(baby);
        world.sim_mut(father).children.push(baby);
    }
}

fn is_fertile(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.is_female()
        && s.is_adult()
        && s.age < ages::MENOPAUSE
        && s.carrying.is_none()
        && s.starvation <= 0.0
        && s.partner.is_some_and(|p| world.sim(p).alive)
        && wants_baby(world, s)
}

/// Longest wait between children, for a mother with maximal parental investment.
const MAX_BIRTH_SPACING: f32 = 36.0;

/// Don't try for a baby if one of your children is starving. Mothers with high
/// parental investment also wait longer before having another child.
fn wants_baby(world: &World, mother: &Sim) -> bool {
    let spacing = mother.t(Trait::ParentalInvestment) / 100.0 * MAX_BIRTH_SPACING;
    mother.children.iter().all(|&c| {
        let child = world.sim(c);
        !child.alive || child.is_adult() || (child.starvation <= 0.0 && child.age as f32 >= spacing)
    })
}

/// Monthly chance of conceiving: falls with the mother's age, and scales with
/// her fertility (0.5x to 1.5x) and the couple's libido (0.8x to 1.2x).
fn conception_chance(world: &World, mother: SimId) -> f32 {
    let m = world.sim(mother);
    let father = world.sim(m.partner.expect("fertile women have partners"));
    let fertility = 0.5 + m.t(Trait::Fertility) / 100.0;
    let libido = 0.8 + 0.4 * (m.t(Trait::Libido) + father.t(Trait::Libido)) / 200.0;
    (age_fertility(m.age) * fertility * libido).min(1.0)
}

fn age_fertility(age: u32) -> f32 {
    let chance = if age <= 273 {
        0.25
    } else if age <= 369 {
        0.25 - 0.0005 * (age - 273) as f32
    } else {
        0.20 - 0.001 * (age - 369) as f32
    };
    chance.max(0.0)
}

/// Single men, in random order, each approach at most one woman they find desirable.
/// Single men court single women they find attractive enough. Where custom
/// allows, married men of standing may court another wife; she weighs his
/// standing as well as her taste.
pub fn mating_stage(world: &mut World) {
    let month = world.month;
    let polygyny = world.tribe.polygyny;
    let standing: std::collections::HashMap<SimId, f32> = if polygyny > 0.0 {
        marriage::standing(world, &world.tribe.members, world.tribe.chief).into_iter().collect()
    } else {
        Default::default()
    };
    let mut women: Vec<SimId> = Vec::new();
    let mut men: Vec<SimId> = Vec::new();
    for &id in &world.tribe.members {
        let s = world.sim(id);
        if !s.is_adult() || s.is_grieving(month) {
            continue;
        }
        if s.is_female() {
            if s.partner.is_none() {
                women.push(id);
            }
        } else if s.partner.is_none()
            || (marriage::may_take_wife(s, polygyny, standing.get(&id).copied().unwrap_or(0.0))
                && world.rng.gen_bool(marriage::seeks_wife(s)))
        {
            men.push(id);
        }
    }
    men.shuffle(&mut world.rng);
    women.shuffle(&mut world.rng);

    for man in men {
        let Some(pos) = women.iter().position(|&w| wants_to_approach(world.sim(man), world.sim(w))) else {
            continue;
        };
        let woman = women[pos];
        let cowife = world.sim(man).partner.is_some();
        let agrees = accepts(world.sim(woman), world.sim(man))
            && (!cowife || world.rng.gen_bool(marriage::accepts_cowife(standing.get(&man).copied().unwrap_or(0.0))));
        if agrees {
            women.swap_remove(pos);
            marriage::marry(world, man, woman);
            if cowife {
                world.stats.co_wives += 1;
                let n = marriage::wife_count(world.sim(man)) as u32;
                world.stats.most_wives = world.stats.most_wives.max(n);
            }
            social::marriage_alliance(world, man, woman);
        }
    }
}

/// A man approaches women at least as attractive as he is, lowered by libido.
pub fn wants_to_approach(man: &Sim, woman: &Sim) -> bool {
    man.t(Trait::Attractiveness) - (man.t(Trait::Libido) / 2.0).floor() < woman.t(Trait::Attractiveness)
}

pub fn accepts(woman: &Sim, man: &Sim) -> bool {
    woman.t(Trait::Attractiveness) - (woman.t(Trait::Libido) / 2.0).floor() < man.t(Trait::Attractiveness)
}

pub fn aging_stage(world: &mut World) {
    let members = world.tribe.members.clone();
    for id in members {
        let sim = world.sim_mut(id);
        sim.age += 1;
        let (age, mother) = (sim.age, sim.mother);
        if age == ages::BIRTH {
            world.stats.births += 1;
            if let Some(m) = mother {
                world.sim_mut(m).carrying = None;
                let mother = world.sim(m);
                let care = if tech::healer_near(world, mother) { tech::HERBAL_CHILDBIRTH } else { 1.0 };
                let risk = mother.childbirth_risk() * care;
                if world.rng.gen_bool(risk) {
                    world.kill(m, DeathCause::Childbirth);
                }
            }
        }
        let sim = world.sim(id);
        let risk = sim.old_age_risk() * if sim.age >= ages::SENESCENCE && tech::healer_near(world, sim) { tech::HERBAL_AGEING } else { 1.0 };
        if risk > 0.0 && world.rng.gen_bool(risk) {
            world.kill(id, DeathCause::OldAge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::Config;
    use std::collections::HashMap;

    #[test]
    fn partners_are_mutual_and_exclusive() {
        // In the Python version a woman stayed in the singles list after pairing,
        // so several men could end up "partnered" with her.
        let cfg = Config {
            capacity: 100.0,
            grid: 8,
            starting_population: 200,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        let mut w = World::new(cfg, 9);
        w.activate(0);
        w.tribe.polygyny = 0.0;
        for _ in 0..5 {
            mating_stage(&mut w);
        }
        let mut claimed: HashMap<SimId, u32> = HashMap::new();
        for &id in &w.tribe.members {
            if let Some(p) = w.sim(id).partner {
                assert!(marriage::married(w.sim(p), id), "partnership not mutual");
                *claimed.entry(p).or_default() += 1;
            }
        }
        assert!(!claimed.is_empty());
        assert!(claimed.values().all(|&n| n == 1));
    }

    #[test]
    fn simulation_is_reproducible() {
        let cfg = Config {
            capacity: 60.0,
            grid: 8,
            starting_population: 20,
            years: 50,
            election: ElectionMethod::Vote,
            forced_policy: None,
            challenges: true,
            mutation_rate: 0.01,
            spoilage: 0.05,
        };
        let run = |seed| {
            let mut w = World::new(cfg.clone(), seed);
            w.run();
            (w.sims.len(), w.stats.challenges, w.stats.births)
        };
        assert_eq!(run(5), run(5));
    }
}
