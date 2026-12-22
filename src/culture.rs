//! Customs and the politics around them.
//!
//! A tribe has customs (how far men may take several wives; how far work is
//! split by sex; how fiercely it makes war; whom it spares; how much it values
//! clever people, how much it honours its dead, how strictly it keeps its taboos,
//! how devout it is and whether the children of slaves are slaves), each 0 to 1. Every sim holds their own view of each custom,
//! learned from their parents, drawn towards their patron's over time and bent
//! by self-interest. A patronage network's preferred customs are its members'
//! average view. The ruling network pulls the tribe's customs its way; without
//! a chief, customs drift towards the strength-weighted consensus. Networks
//! far from the tribe's customs grow aggrieved: they press the chief, challenge
//! for leadership, or split off to live by their own customs (see `politics`).

use crate::genes::Trait;
use crate::network::Network;
use crate::sim::Sim;
use crate::social::Factions;
use crate::world::{Tribe, World};
use rand::Rng;
use rand_chacha::ChaCha8Rng;

pub const COUNT: usize = 14;
/// How far custom accepts a man taking more than one wife, 0 (strict monogamy) to 1.
pub const POLYGYNY: usize = 0;
/// How far work is split by sex, 0 (not at all) to 1: who fights, who hunts
/// and who gathers.
pub const DIVISION: usize = 1;
/// How a tribe makes war: 0 is hit and run, 1 is a fight to the last enemy.
pub const FEROCITY: usize = 2;
/// Share of a beaten enemy's men, women and children who are spared when they
/// are at the tribe's mercy: 0 kills them all, 1 keeps them all.
pub const SPARE_MEN: usize = 3;
pub const SPARE_WOMEN: usize = 4;
pub const SPARE_CHILDREN: usize = 5;
/// How much a tribe values its clever people: zeal in tinkering and crafting,
/// teaching occasions, and store-backed materials for hungry tinkerers.
pub const INNOVATION: usize = 6;
/// How hard a tribe punishes crime: 0 lets it go, 1 kills for it (see `crime`).
pub const HARSHNESS: usize = 7;
/// How much spare land a tribe wants, and how far apart it spaces its births:
/// 0 fills the land it has. Only held where `--no-restraint` is off.
pub const RESTRAINT: usize = 8;
/// How much people care for good food over plenty of it (see `diet`): at 1
/// they would sooner hunt and herd, at 0 all food is alike. Only held where
/// `--no-nutrition` is off.
pub const RICH_FOOD: usize = 9;
/// How much a tribe honours its dead, and the ground they lie in (see
/// `ancestors`). Only held where `--no-ancestors` is off.
pub const ANCESTORS: usize = 10;
/// How strictly a tribe keeps off what its faith forbids it, and how much it
/// gives to rites, priests and monuments (see `belief`). Only held where
/// `--no-belief` is off.
pub const TABOO: usize = 11;
pub const FAITH: usize = 12;
/// How readily a tribe holds that a slave's child is a slave too: the chance
/// that one born to a slave is bound at birth (see `bondage`). Only held where
/// `--no-bondage` is off.
pub const HEREDITARY: usize = 13;

/// How much each custom matters in the tribe's politics. Marriage and work are
/// everyday matters; the treatment of enemies seldom comes up.
pub const WEIGHTS: Customs = [1.0, 1.0, 0.25, 0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5];
/// Names for reports and CSV columns.
pub const NAMES: [&str; COUNT] = ["polygyny", "division", "ferocity", "spare_men", "spare_women", "spare_children", "innovation", "harshness", "restraint", "rich_food", "ancestors", "taboo", "faith", "hereditary"];

/// A set of views on each custom, or a tribe's customs.
pub type Customs = [f32; COUNT];

/// How far a child's views may stray from their parents' at tradition 0;
/// at tradition 100 they keep to them exactly.
const MAX_STRAY: f32 = 0.3;
/// Founders' views spread around their tribe's customs by this much.
const FOUNDER_SPREAD: f32 = 0.2;
/// Monthly pull of a client's views towards their patron's.
const CONFORMITY: f32 = 0.01;
/// How far standing sways a man's view of polygyny, and strength a woman's
/// view of the division of labour.
const STANDING_INTEREST: f32 = 0.3;
const STRENGTH_INTEREST: f32 = 0.3;
/// How much harsher people are who have a store or granary to lose, and how much milder
/// those with a full record of offences.
const OWNER_INTEREST: f32 = 0.2;
const OFFENDER_INTEREST: f32 = 0.5;
/// Store at which half of that interest shows.
const OWNER_HALF: f32 = 5.0;
/// How much more those who live on poor food want better.
const POOR_FARE_INTEREST: f32 = 0.3;
/// How much more the old, who will be ancestors soon, want the dead honoured,
/// and those with fields to pass on; and how much less the hungry do.
const ELDER_INTEREST: f32 = 0.4;
const HEIRLOOM_INTEREST: f32 = 0.2;
const HUNGRY_INTEREST: f32 = 0.5;
/// How much more priests want their people devout, and the old; and how much
/// less the hungry care for that, and for what is forbidden.
const PRIEST_INTEREST: f32 = 0.5;
const PIOUS_OLD_AGE: f32 = 0.2;
const FAMINE_DOUBTS: f32 = 0.3;
const FAMINE_BREAKS: f32 = 0.6;
/// How much more those who own slaves want their children to be slaves as well,
/// and how many they own when that shows in full; and how much less the bound
/// want it, and those who own nobody and are this generous.
const SLAVER_INTEREST: f32 = 0.25;
const SLAVER_FULL: f32 = 4.0;
const MILD_INTEREST: f32 = 0.2;
const MILD: f32 = 60.0;
/// Age in months from which that shows, and until it shows in full.
const ELDER: f32 = 40.0 * 12.0;
const ELDER_SPAN: f32 = 25.0 * 12.0;
/// How much more a man without a wife wants the enemy's women spared.
const BACHELOR_INTEREST: f32 = 0.2;
/// Monthly pull of the ruling network on customs, and of consensus without a chief.
const RULING_PULL: f32 = 0.01;
const CONSENSUS_PULL: f32 = 0.005;
/// Gap (weighted and summed over customs) a network tolerates before it grows aggrieved,
/// and the grievance per unit of gap beyond that, per month.
pub const TOLERANCE: f32 = 0.3;
pub const GAP_GRIEVANCE: f32 = 0.3;
/// How far a successful press moves customs towards the pressing network.
pub const CONCESSION_STEP: f32 = 0.2;

/// Raising the land's yield when men hunt and women gather, at full
/// division and with men and women putting in equal effort.
pub const COMPLEMENTARITY: f32 = 0.15;

pub fn of(tribe: &Tribe) -> Customs {
    tribe.customs
}

pub fn set(tribe: &mut Tribe, customs: Customs) {
    tribe.customs = clamp(customs);
}

fn clamp(c: Customs) -> Customs {
    c.map(|v| v.clamp(0.0, 1.0))
}

/// A newborn's views: their parents' average, or for founders their tribe's
/// customs, with some noise. The less traditional the child (0..100), the
/// further their views may stray from their parents'.
/// The later customs draw on streams of their own (`own`), so that
/// without it (none) every other draw stays as it was.
pub fn inherited(parents: &[&Sim], tribe: Customs, tradition: f32, rng: &mut impl Rng, own: [(&[usize], Option<&mut ChaCha8Rng>); 5]) -> Customs {
    let mut views = tribe;
    let spread = if parents.is_empty() { FOUNDER_SPREAD } else { MAX_STRAY * (1.0 - tradition / 100.0).clamp(0.0, 1.0) };
    if !parents.is_empty() {
        for (k, v) in views.iter_mut().enumerate() {
            *v = parents.iter().map(|p| p.norms[k]).sum::<f32>() / parents.len() as f32;
        }
    }
    if spread > 0.0 {
        for v in &mut views[..RESTRAINT] {
            *v += rng.gen_range(-spread..=spread);
        }
    }
    for (customs, mut stream) in own {
        for &custom in customs {
            match &mut stream {
                Some(own) if spread > 0.0 => views[custom] += own.gen_range(-spread..=spread),
                Some(_) => {}
                None => views[custom] = 0.0,
            }
        }
    }
    clamp(views)
}

/// How much more division of labour a woman wants per share of her usual work
/// she can't do: 0.3 in the last month of pregnancy.
const MOTHER_INTEREST: f32 = 0.6;

/// What a sim wants the customs to be: their views, bent by self-interest.
/// A man of high standing gains from polygyny, a low one loses wives to it;
/// a strong woman loses by being kept from hunting and fighting; one slowed by
/// pregnancy or a baby gains when men take on the heavy work; a man without
/// a wife may find one among the enemy's women if they live. Whoever keeps a
/// store wants thieves punished harder; a known offender, more gently. Those
/// who eat poorly want better. The old and those with fields to pass on want the
/// dead honoured; the hungry have other cares, and break taboos. Those who own
/// slaves want to own their children; the bound and the generous do not.
pub fn preference(sim: &Sim, standing: Option<f32>) -> Customs {
    let mut p = sim.norms;
    let owned = sim.store + sim.grain + crate::herds::meat(&sim.herd);
    p[HARSHNESS] += OWNER_INTEREST * owned / (owned + OWNER_HALF) - OFFENDER_INTEREST * sim.infamy;
    p[RICH_FOOD] += POOR_FARE_INTEREST * (1.0 - crate::diet::nourished(sim.diet));
    // In proportion: whoever cares nothing for the dead has no such reasons.
    let (old, hungry) = (((sim.age as f32 - ELDER) / ELDER_SPAN).clamp(0.0, 1.0), sim.starvation.clamp(0.0, 1.0));
    p[ANCESTORS] *= 1.0 + ELDER_INTEREST * old
        + if sim.fields.is_empty() { 0.0 } else { HEIRLOOM_INTEREST }
        - HUNGRY_INTEREST * hungry;
    p[TABOO] *= 1.0 - FAMINE_BREAKS * hungry;
    p[FAITH] *= 1.0 + PIOUS_OLD_AGE * old - FAMINE_DOUBTS * hungry
        + if crate::specialists::is_priest(sim) { PRIEST_INTEREST } else { 0.0 };
    // Where nobody is owned, everyone's view of it is 0 and stays there.
    if sim.holds > 0 {
        p[HEREDITARY] += SLAVER_INTEREST * (sim.holds as f32 / SLAVER_FULL).min(1.0);
    } else if sim.bond.is_some() || sim.t(Trait::Generosity) >= MILD {
        p[HEREDITARY] -= MILD_INTEREST;
    }
    if sim.is_female() {
        p[DIVISION] -= STRENGTH_INTEREST * (sim.t(Trait::Strength) - 50.0) / 50.0;
        p[DIVISION] += MOTHER_INTEREST * (1.0 - sim.labour);
    } else {
        if let Some(s) = standing {
            p[POLYGYNY] += STANDING_INTEREST * (s - 0.5) * 2.0;
        }
        if sim.partner.is_none() {
            p[SPARE_WOMEN] += BACHELOR_INTEREST;
        }
    }
    clamp(p)
}

/// Distance between two sets of customs, weighted by how much each matters.
pub fn gap(a: Customs, b: Customs) -> f32 {
    (0..COUNT).map(|k| WEIGHTS[k] * (a[k] - b[k]).abs()).sum()
}

/// The ruling network pulls customs its way; without a chief they drift
/// towards the consensus of all networks, weighted by strength.
pub fn update_customs(world: &mut World, f: &Factions, networks: &[Network]) {
    let current = of(&world.tribe);
    let ruling = world.tribe.chief.and_then(|c| f.pos_of(c)).map(|c| f.root[c] as usize);
    let (target, pull) = match ruling {
        Some(r) => (networks[r].customs, RULING_PULL),
        None => {
            let roots: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i).collect();
            let total: f32 = roots.iter().map(|&r| f.expected[r]).sum();
            if total <= 0.0 {
                return;
            }
            let mut t = [0.0; COUNT];
            for &r in &roots {
                for k in 0..COUNT {
                    t[k] += networks[r].customs[k] * f.expected[r] / total;
                }
            }
            (t, CONSENSUS_PULL)
        }
    };
    let next: Customs = std::array::from_fn(|k| current[k] + pull * (target[k] - current[k]));
    set(&mut world.tribe, next);
}

/// Customs moved at most `CONCESSION_STEP` towards `wanted`.
pub fn towards(current: Customs, wanted: Customs) -> Customs {
    std::array::from_fn(|k| current[k] + (wanted[k] - current[k]).clamp(-CONCESSION_STEP, CONCESSION_STEP))
}

/// A chief gives in to a pressing network: customs move its way.
pub fn concede(world: &mut World, wanted: Customs) {
    let next = towards(of(&world.tribe), wanted);
    set(&mut world.tribe, next);
}

/// Clients' views drift towards their patron's.
pub fn conform(world: &mut World) {
    let members = world.tribe.members.clone();
    for id in members {
        let Some(p) = world.sim(id).patron else { continue };
        let theirs = world.sim(p).norms;
        let s = world.sim_mut(id);
        for k in 0..COUNT {
            s.norms[k] += CONFORMITY * (theirs[k] - s.norms[k]);
        }
    }
}

/// How fully a sim takes part in fighting: men always; women as far as the
/// tribe doesn't keep fighting for men.
pub fn fights(sim: &Sim, division: f32) -> f32 {
    if sim.is_female() { 1.0 - division } else { 1.0 }
}

/// The custom that decides whether this sim, once beaten, is spared.
pub fn mercy(sim: &Sim, customs: &Customs) -> f32 {
    customs[match (sim.is_adult(), sim.is_female()) {
        (false, _) => SPARE_CHILDREN,
        (true, true) => SPARE_WOMEN,
        (true, false) => SPARE_MEN,
    }]
}

/// How far foraging leans on hunting (strength, dexterity): men hunt more
/// and women gather more, the more work is divided.
pub fn hunting_weight(sim: &Sim, division: f32) -> f32 {
    if sim.is_female() { 1.0 - division } else { 1.0 + division }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pregnant_and_nursing_women_want_work_divided() {
        let cfg = crate::world::Config {
            capacity: 100.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 1,
            years: 0,
            election: crate::politics::ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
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
        let mut w = World::new(cfg, 1);
        w.activate(0);
        let id = w.tribe.members[0];
        let s = w.sim_mut(id);
        s.sex = crate::sim::Sex::Female;
        s.traits.set(Trait::Strength, 50.0);
        s.norms = [0.4; COUNT];
        assert!((preference(s, None)[DIVISION] - 0.4).abs() < 1e-6);
        s.labour = 0.5;
        assert!((preference(s, None)[DIVISION] - 0.7).abs() < 1e-6);
        s.labour = 0.8;
        assert!((preference(s, None)[DIVISION] - 0.52).abs() < 1e-6);
    }

    #[test]
    fn owners_want_hereditary_bondage_and_the_bound_and_the_generous_do_not() {
        let cfg = crate::world::Config { founding_tribes: 4, starting_population: 10, years: 0, ..Default::default() };
        let w = World::new(cfg.clone(), 1);
        let held: Vec<f32> = w.tribes.iter().map(|t| t.customs[HEREDITARY]).collect();
        assert!(held.iter().all(|v| (0.0..=1.0).contains(v)) && held.iter().any(|&v| v != held[0]));
        let mut s = w.sims[0].clone();
        s.norms = [0.5; COUNT];
        s.traits.set(Trait::Generosity, 40.0);
        let wants = |s: &Sim| preference(s, None)[HEREDITARY];
        assert_eq!(wants(&s), 0.5);
        s.holds = 1;
        let one = wants(&s);
        s.holds = 4;
        let four = wants(&s);
        s.holds = 40;
        assert!(0.5 < one && one < four && (four - 0.75).abs() < 1e-6 && wants(&s) == four);
        s.traits.set(Trait::Generosity, 90.0);
        assert_eq!(wants(&s), four, "whatever they are like");
        s.holds = 0;
        assert!((wants(&s) - 0.3).abs() < 1e-6);
        s.traits.set(Trait::Generosity, 40.0);
        s.bond = Some(crate::bondage::Bond { kind: crate::bondage::Kind::Slave, holder: 1, owed: 0.0, since: 0 });
        assert!((wants(&s) - 0.3).abs() < 1e-6);
        // Nobody has a view of it where nobody is owned.
        let off = World::new(crate::world::Config { bondage: false, ..cfg }, 1);
        assert!(off.tribes.iter().all(|t| t.customs[HEREDITARY] == 0.0));
        assert!(off.sims.iter().all(|s| s.norms[HEREDITARY] == 0.0 && wants(s) == 0.0));
        assert!(off.faiths.iter().all(|f| f.tenets[HEREDITARY].is_none()));
    }

    #[test]
    fn concessions_and_gaps() {
        let (a, b) = ([0.2, 0.9, 0.0, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.5, 0.4, 1.0, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!((gap(a, b) - 1.05).abs() < 1e-6, "war customs weigh a quarter as much");
        let next = towards(a, [0.8, 0.85, 0.0, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!((next[0] - 0.4).abs() < 1e-6, "at most one step");
        assert!((next[1] - 0.85).abs() < 1e-6, "no further than wanted");
    }
}
