//! A camp's food stays where it was laid down. Whoever takes charge of the
//! camp gets the key and whoever is hungry there may ask for a share.

use crate::genes::Trait;
use crate::sim::SimId;
use crate::world::{Tribe, World};
use crate::{camp, household, pits, salvage};
use std::collections::{BTreeMap, BTreeSet};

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

/// A new chief takes the key where they live. Returns the previous keeper and
/// the food under its roof, which stays put.
pub(crate) fn take_key(world: &mut World, chief: SimId) -> (Option<SimId>, f32) {
    let cell = site(world, chief);
    let Some(g) = world.tribe.granaries.get_mut(&cell) else { return (None, 0.0) };
    let old = g.keeper;
    g.keeper = chief;
    (Some(old), g.food)
}

/// People who share by custom need only a keeper. Else a chief or patron
/// with food to spare must be willing to put some of their own in first.
pub(crate) fn open(world: &mut World, cell: usize, heads: &[SimId], pool: bool, by_need: bool) -> bool {
    let chief = world.tribe.chief.filter(|&id| world.sim(id).alive && site(world, id) == cell);
    let old = world.tribe.granaries.get(&cell);
    // Whoever is bound hands the key back.
    let here = |&id: &SimId| world.sim(id).alive && world.sim(id).tribe == world.tribe.id && site(world, id) == cell && world.sim(id).bond.is_none() && !world.sim(id).is_bound(world.month);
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
    crate::living::spent_food(world, head, food, 0.0, "went to the common granary");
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

/// Give this heap to a camp, on top of what it has already.
fn pile(granaries: &mut BTreeMap<usize, Granary>, cell: usize, g: Granary) {
    granaries.entry(cell).and_modify(|old| old.food += g.food).or_insert(g);
}

/// Granaries change hands along with a camp or the ground they stand on.
/// Where the new owners have one there already, the food goes in with it.
pub(crate) fn transfer(from: &mut Tribe, to: &mut Tribe, moves: impl Fn(usize) -> bool) {
    for cell in from.granaries.keys().copied().filter(|&c| moves(c)).collect::<Vec<_>>() {
        if let Some(g) = from.granaries.remove(&cell) {
            pile(&mut to.granaries, cell, g);
        }
    }
}

/// The same between two of the tribes in `World::tribes`.
pub(crate) fn hand_over(world: &mut World, from: usize, to: usize, moves: impl Fn(usize) -> bool) {
    if world.cfg.household_stores && !world.tribes[from].granaries.is_empty()
        && let Ok([a, b]) = world.tribes.get_disjoint_mut([from, to]) {
            transfer(a, b, moves);
    }
}

/// The camps these people have to themselves, with none of `others` about.
pub(crate) fn whole_camps(world: &World, leaving: &[SimId], others: &[SimId]) -> BTreeSet<usize> {
    let at = |ids: &[SimId]| ids.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_born()).map(|&id| site(world, id)).collect::<BTreeSet<_>>();
    &at(leaving) - &at(others)
}

/// What is under the common roof in the camps where these people live.
pub(crate) fn beside(world: &World, members: &[SimId]) -> f32 {
    let Some(granaries) = members.first().map(|&id| &world.tribe_around(id).granaries).filter(|g| !g.is_empty()) else { return 0.0 };
    let sites: BTreeSet<_> = members.iter().map(|&id| site(world, id)).collect();
    sites.iter().filter_map(|c| granaries.get(c)).map(|g| g.food).sum()
}

/// A camp moves and takes along this share of the common food. The rest
/// stays on the old ground, where nobody will eat it.
pub(crate) fn move_along(world: &mut World, here: usize, to: usize, keep: f32) {
    if let Some(mut g) = world.tribe.granaries.remove(&here) {
        let carried = g.food * keep;
        world.stats.household.left += f64::from(g.food - carried);
        salvage::leave(world, world.tribe.id, here, g.food - carried);
        g.food = carried;
        pile(&mut world.tribe.granaries, to, g);
    }
}

/// Some of the people in `World::tribes[t]` are about to leave together for `to`. From
/// each camp they leave they take what their hands are free for, and the rest is lost.
pub(crate) fn follow(world: &mut World, t: usize, group: &[SimId], to: usize) {
    if !world.cfg.household_stores || !world.cfg.camps || world.tribes[t].granaries.is_empty() {
        return;
    }
    let mut parties = BTreeMap::<usize, Vec<SimId>>::new();
    for &id in group.iter().filter(|&&id| world.sim(id).alive && world.sim(id).camp != to) {
        parties.entry(world.sim(id).camp).or_default().push(id);
    }
    for (here, who) in parties {
        let Some(mut g) = world.tribes[t].granaries.remove(&here) else { continue };
        let food = g.take(camp::free_hands(world, &who));
        world.stats.left_behind += f64::from(g.food);
        world.stats.household.left += f64::from(g.food);
        salvage::leave(world, world.tribes[t].id, here, g.food);
        if food > 0.0 {
            pile(&mut world.tribes[t].granaries, to, Granary { food, ..g });
        }
    }
}

/// Nobody lives beside some granaries any more, since the camp joined another,
/// parted for good or lost its ground. Those who `were` there take what their hands
/// are free for to wherever they went, the largest party first. When nobody
/// remembers who they were, only the keeper goes back for some.
pub(crate) fn fetch(world: &mut World, were: &[(usize, Vec<SimId>)]) {
    let pitched: BTreeSet<usize> = camp::camps(world).into_iter().map(|c| c.0).collect();
    for cell in world.tribe.granaries.keys().copied().filter(|c| !pitched.contains(c)).collect::<Vec<_>>() {
        let Some(mut g) = world.tribe.granaries.remove(&cell) else { continue };
        let keeper = [g.keeper];
        let were = were.iter().find(|c| c.0 == cell).map_or(&keeper[..], |c| &c.1);
        let mut parties = BTreeMap::<usize, Vec<SimId>>::new();
        for &id in were.iter().filter(|&&id| world.sim(id).alive && world.tribe.members.contains(&id)) {
            parties.entry(world.sim(id).camp).or_default().push(id);
        }
        let mut parties: Vec<_> = parties.into_iter().collect();
        parties.sort_by_key(|(to, who)| (std::cmp::Reverse(who.len()), *to));
        for (to, who) in parties {
            let food = g.take(camp::free_hands(world, &who));
            if food > 0.0 {
                pile(&mut world.tribe.granaries, to, Granary { food, ..g });
            }
        }
        world.stats.left_behind += f64::from(g.food);
        world.stats.household.left += f64::from(g.food);
        salvage::leave(world, world.tribe.id, cell, g.food);
    }
}

#[cfg(test)]
pub(crate) fn under_key(world: &World, keeper: SimId) -> f32 {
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

    #[test]
    fn someone_bound_gives_up_the_key() {
        let mut w = World::new(Config { household_stores: true, starting_population: 6, ..Config::bare() }, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        let cell = site(&w, m[0]);
        w.tribe.granaries.insert(cell, Granary { keeper: m[1], food: 1.0, by_need: true });
        assert!(open(&mut w, cell, &m, true, true));
        assert_eq!(w.tribe.granaries[&cell].keeper, m[1]);
        w.sim_mut(m[1]).bound_until = 100;
        let heads: Vec<_> = m.iter().copied().filter(|&id| id != m[1]).collect();
        assert!(open(&mut w, cell, &heads, true, true));
        assert_ne!(w.tribe.granaries[&cell].keeper, m[1]);
    }

    #[test]
    fn the_same_world_with_other_common_food_or_debts_is_another() {
        let mut w = World::new(Config { household_stores: true, starting_population: 6, ..Config::bare() }, 5);
        w.cfg.household_stores = false;
        let without = w.fingerprint();
        w.tribes[0].sharing = crate::politics::Policy::Equal;
        assert_eq!(w.fingerprint(), without);
        w.cfg.household_stores = true;
        let was = w.fingerprint();
        w.tribes[0].sharing = crate::politics::Policy::Need;
        assert_ne!(w.fingerprint(), was);
        let was = w.fingerprint();
        w.tribes[0].granaries.insert(3, Granary { keeper: 0, food: 1.0, by_need: true });
        let stocked = w.fingerprint();
        w.food_loans.entry(0).or_default().insert(1, 0.5);
        let owing = w.fingerprint();
        assert!(was != stocked && stocked != owing && was != owing);
        w.cfg.household_stores = false;
        assert_eq!(w.fingerprint(), without);
    }
}
