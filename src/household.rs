//! Who lives at one hearth, what they have put by and who feeds them.

use crate::sim::{DeathCause, SimId};
use crate::world::World;
use crate::{camp, specialists};
use std::collections::BTreeMap;

/// The bound eat with their holder, children with a parent and wives with
/// their husband. Nobody eats from a hearth in another camp.
pub fn hearth(world: &World, id: SimId) -> SimId {
    let mut at = id;
    for _ in 0..4 {
        let s = world.sim(at);
        let here = |&p: &SimId| p != at && world.sim(p).alive && world.sim(p).tribe == s.tribe && camp::same(world, at, p);
        let next = if let Some(b) = s.bond {
            Some(b.holder).filter(here)
        } else if s.is_bound(world.month) {
            s.patron.filter(here)
        } else if !s.is_adult() {
            s.mother.into_iter().chain(s.father).find(here)
        } else if s.is_female() {
            s.partner.filter(here)
        } else {
            None
        };
        let Some(next) = next else { break };
        at = next;
    }
    at
}

/// The old ways of finding a keeper differ when camps part, or in the
/// weeks between two peoples' turns. Keep each to its own occasions.
pub(crate) fn larder(world: &World, id: SimId) -> SimId {
    camp::leader_of(world, id)
}

pub(crate) fn anytime(world: &World, id: SimId) -> SimId {
    camp::leader_anytime(world, id)
}

pub(crate) fn kept(world: &World, id: SimId) -> SimId {
    camp::leader_kept(world, id)
}

pub(crate) fn across_camps(world: &World, id: SimId) -> SimId {
    crate::social::leader_of(world, id)
}

/// Whether someone puts food by in a store of their own.
pub(crate) fn keeps(world: &World, id: SimId) -> bool {
    world.sim(id).patron.is_none()
}

/// What reached the table over the run. Count only food eaten, including
/// what went to rebuild a person's strength after a hungry month.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub home: f64,
    pub pool: f64,
    pub wages: f64,
    pub patrons: f64,
    pub loans: f64,
    pub relief: f64,
    pub rites: f64,
    pub rot: f64,
    pub months: u64,
}

/// Where a mouthful came from last. What the family gathered or took from
/// its own store makes up the rest.
#[derive(Clone, Copy, Default)]
pub(crate) struct Plate {
    pub pool: f32,
    pub wages: f32,
    pub patrons: f32,
    pub loans: f32,
    pub relief: f32,
    pub rites: f32,
}

impl Tally {
    pub(crate) fn meal(&mut self, plate: Plate, mut eaten: f32) {
        self.months += 1;
        for (source, amount) in [
            (&mut self.wages, plate.wages), (&mut self.pool, plate.pool), (&mut self.patrons, plate.patrons),
            (&mut self.loans, plate.loans), (&mut self.relief, plate.relief), (&mut self.rites, plate.rites),
        ] {
            let ate = amount.min(eaten);
            *source += f64::from(ate);
            eaten -= ate;
        }
        self.home += f64::from(eaten);
    }
}

/// Stocks at year's end and running totals. Grain counts even when someone
/// other than the head keeps it for seed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub gini: f32,
    pub food: Tally,
    pub sales: u32,
    pub starved: u32,
    pub children: u32,
}

pub(crate) fn year(world: &World) -> Year {
    if !world.cfg.household_stores {
        return Year::default();
    }
    let mut stores = BTreeMap::new();
    for s in world.population() {
        *stores.entry(hearth(world, s.id)).or_insert(0.0) += s.store + s.grain;
    }
    Year {
        gini: specialists::gini(&stores.into_values().collect::<Vec<_>>()),
        food: world.stats.household,
        sales: world.stats.bondage.self_indentured,
        starved: world.stats.deaths[DeathCause::Starvation as usize],
        children: world.stats.deaths[DeathCause::ChildhoodStarvation as usize],
    }
}

pub(crate) const CSV_HEAD: &str = ",household_gini,ate_home,ate_pool,ate_wages,ate_patron,ate_loans,ate_relief,ate_feasts,store_rot,self_sales,person_months,starved_adults,starved_children";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let t = self.food;
        format!(",{:.4},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{},{}", self.gini, t.home, t.pool, t.wages, t.patrons, t.loans, t.relief, t.rites, t.rot, self.sales, t.months, self.starved, self.children)
    }
}

pub(crate) fn print(worlds: &[World]) {
    for w in worlds.iter().filter(|w| w.cfg.household_stores) {
        let t = w.stats.household;
        let years = &w.stats.yearly;
        let gini = years.iter().map(|y| y.household.gini).sum::<f32>() / years.len().max(1) as f32;
        println!("Households in world {} had a mean yearly Gini of {gini:.3} in food and grain. They ate {:.0} from home, {:.0} from the pool, {:.0} in wages, {:.0} from patrons, {:.0} on loan, {:.0} in relief and {:.0} at rites. {:.0} rotted and {} people sold themselves.",
            w.seed, t.home, t.pool, t.wages, t.patrons, t.loans, t.relief, t.rites, t.rot, w.stats.bondage.self_indentured);
    }
}
