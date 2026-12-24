//! What makes a noble house more than a long list of cousins.
//!
//! Blood runs thin. Whoever is near the head of the house is noble, and so is anyone
//! who has made something of the name. The grandchildren of younger sons plough like
//! everybody else, and in time nobody remembers to bow.

use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::world::World;
use crate::{realms, warbands};
use rand::Rng;

/// Grown people to each noble house a tribe has room for.
const ADULTS_EACH: usize = 90;
/// Yearly chance that someone of a younger branch is no longer thought noble.
const SINKS: f64 = 0.2;

pub(crate) fn on(world: &World) -> bool {
    world.cfg.great_houses && world.cfg.hierarchy
}

/// How many grown people there are to a house, given what it was without this.
pub(crate) fn adults_each(world: &World, before: usize) -> usize {
    if on(world) { ADULTS_EACH } else { before }
}

/// A family needs something to be lord of. Where chiefs have little to rule with,
/// their friends have less.
pub(crate) fn founding(world: &World) -> f64 {
    if on(world) { realms::means(world, &world.tribe).min(1.0) as f64 } else { 1.0 }
}

/// Whether someone keeps the name by what they are themself.
fn made_good(world: &World, id: SimId) -> bool {
    world.tribes.iter().any(|t| t.chief == Some(id) || t.state.governors.iter().any(|g| g.who == id) || t.realm.provinces.iter().any(|p| p.governor == Some(id)))
        || warbands::war_party(world, id).is_some()
}

/// Those of a house who are near enough its head, their children with them.
fn near(world: &World, h: usize) -> Vec<SimId> {
    let house = &world.noble_houses[h];
    let head = world.sim(house.head);
    let mut stay: Vec<SimId> = house.members.iter().copied().filter(|&m| {
        let s = world.sim(m);
        let grandchild = [s.father, s.mother].into_iter().flatten().any(|p| head.children.contains(&p));
        m == house.head || social::close_kin(s, head) || grandchild || made_good(world, m)
    }).collect();
    let children: Vec<SimId> = house.members.iter().copied().filter(|&m| {
        let s = world.sim(m);
        !s.is_adult() && !stay.contains(&m) && [s.father, s.mother].into_iter().flatten().any(|p| stay.contains(&p))
    }).collect();
    stay.extend(children);
    stay
}

/// Once a year younger branches of a house may sink among the free folk.
pub(crate) fn branches(world: &mut World, h: usize) {
    if !on(world) || world.noble_houses[h].ended.is_some() || !(world.month as usize + h).is_multiple_of(12) {
        return;
    }
    let near = near(world, h);
    for m in world.noble_houses[h].members.clone() {
        if !near.contains(&m) && world.nobility_rng.gen_bool(SINKS) {
            nobility::leave(world, h, m);
            world.stats.nobility.sunk += 1;
        }
    }
}
