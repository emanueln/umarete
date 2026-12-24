//! A camp's food stays where it was laid down. Whoever takes charge of the
//! camp gets the key and whoever is hungry there may ask for a share.

use crate::genes::Trait;
use crate::sim::SimId;
use crate::world::World;
use crate::{household, pits};

#[derive(Clone, Debug)]
pub(crate) struct Granary {
    pub keeper: SimId,
    pub food: f32,
    pub by_need: bool,
}

impl Granary {
    pub fn take(&mut self, want: f32) -> f32 {
        let given = self.food.min(want.max(0.0));
        self.food -= given;
        given
    }
}

pub(crate) fn site(world: &World, id: SimId) -> usize {
    if world.cfg.camps { world.sim(id).camp } else { crate::camp::NO_CAMP }
}

/// People who share by custom need only a keeper. Else a chief or patron
/// with food to spare must be willing to put some of their own in first.
pub(crate) fn open(world: &mut World, cell: usize, heads: &[SimId], pool: bool, by_need: bool) -> bool {
    let chief = world.tribe.chief.filter(|&id| world.sim(id).alive && site(world, id) == cell);
    let old = world.tribe.granaries.get(&cell);
    let here = |&id: &SimId| world.sim(id).alive && world.sim(id).tribe == world.tribe.id && site(world, id) == cell;
    let keeper = chief.or_else(|| old.map(|g| g.keeper).filter(here)).or_else(|| {
        heads.iter().copied().filter(|&id| world.sim(id).is_adult() && (pool || old.is_some() || heads.iter().any(|&x| world.sim(x).patron == Some(id))))
            .max_by(|&a, &b| world.sim(a).prestige.total_cmp(&world.sim(b).prestige))
    });
    let Some(keeper) = keeper else { return false };
    if old.is_none() && !pool {
        let k = world.sim(keeper);
        if k.t(Trait::Generosity) + k.t(Trait::Ambition) <= 100.0 || world.sim(household::hearth(world, keeper)).store < 3.0 {
            return false;
        }
    }
    let g = world.tribe.granaries.entry(cell).or_insert(Granary { keeper, food: 0.0, by_need });
    g.keeper = keeper;
    g.by_need = by_need;
    true
}

pub(crate) fn deposit(world: &mut World, cell: usize, head: SimId, amount: f32) {
    let food = amount.min(world.sim(head).store).max(0.0);
    world.sim_mut(head).store -= food;
    world.tribe.granaries.get_mut(&cell).unwrap().food += food;
}

pub(crate) fn rot(world: &mut World, rate: f32) {
    let rate = (rate * pits::granary_loss(world)).clamp(0.0, 1.0);
    let mut lost = 0.0;
    for g in world.tribe.granaries.values_mut() {
        let before = g.food;
        g.food *= 1.0 - rate;
        lost += f64::from(before - g.food);
    }
    world.stats.household.rot += lost;
}

pub(crate) fn under_key(world: &World, keeper: SimId) -> f32 {
    if !world.cfg.household_stores {
        return 0.0;
    }
    world.tribe.granaries.get(&site(world, keeper)).filter(|g| g.keeper == keeper).map_or(0.0, |g| g.food)
}

pub(crate) fn steal(world: &mut World, keeper: SimId, amount: f32) -> f32 {
    let cell = site(world, keeper);
    world.tribe.granaries.get_mut(&cell).filter(|g| g.keeper == keeper).map_or(0.0, |g| g.take(amount))
}

/// What the raiders can still carry after stripping the houses.
pub(crate) fn sack(world: &mut World, victims: &[SimId], share: f32, mut room: f32) -> f32 {
    let Some(&first) = victims.first() else { return 0.0 };
    let Some(t) = world.tribe_index(world.sim(first).tribe) else { return 0.0 };
    let mut loot = 0.0;
    for cell in victims.iter().map(|&id| site(world, id)).collect::<std::collections::BTreeSet<_>>() {
        if let Some(g) = world.tribes[t].granaries.get_mut(&cell) {
            let taken = g.take((g.food * share).min(room));
            loot += taken;
            room -= taken;
        }
    }
    loot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn a_new_chief_takes_the_key_and_raiders_take_only_what_they_can_carry() {
        let mut w = World::new(Config { household_stores: true, starting_population: 6, ..Config::bare() }, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        let cell = site(&w, m[0]);
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).store = 9.0;
        assert!(open(&mut w, cell, &m, true, true));
        deposit(&mut w, cell, m[0], 8.0);
        w.tribe.chief = Some(m[1]);
        let own = w.sim(m[1]).store;
        assert!(open(&mut w, cell, &m, true, true));
        assert_eq!((w.sim(m[0]).store, w.sim(m[1]).store, under_key(&w, m[1])), (1.0, own, 8.0));
        w.activate(0);
        assert_eq!(sack(&mut w, &m, 0.5, 2.0), 2.0);
        assert_eq!(sack(&mut w, &m, 1.0, 12.0), 6.0);
        assert_eq!(w.tribes[0].granaries[&cell].food, 0.0);
    }
}
