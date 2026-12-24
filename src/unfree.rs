//! Why there are more than a handful of slaves and bound workers.
//!
//! **Debt.** Whoever can't pay works for their creditor, married or not. A husband
//! goes, and his wife keeps the fields as well as she can. While he works the debt grows
//! as debts do, and what he does is worth little next to what he eats, so it takes
//! some years and not one winter. Nobody sends a woman with a baby.
//!
//! Where custom is harsh and holds with slavery, whoever hasn't paid after some years never
//! will, and is their creditor's for good.
//!
//! **War.** Among people who live by huts and hunting a captive is one more mouth. With
//! fields, mines and houses to work there is always use for more hands, and a
//! band brings home as many as it can drive before it, as long as somebody has use for them.
//!
//! **Nowhere to go.** Few ran, with their face and speech known everywhere and strange
//! peoples all around, and fewer rose: risings were what masters feared and
//! seldom saw.
//!
//! Draws nothing of its own. `--no-unfree` turns it off.

use crate::bondage;
use crate::eras::Era;
use crate::sim::SimId;
use crate::world::World;

/// What is left of a month's work for a debt once keep is taken off, and how much
/// the debt grows in a month.
const COUNTS: f32 = 0.4;
const GROWS: f32 = 0.015;
/// Months after which a debtor is as good as owned, and how far custom must favour slavery.
const FOR_GOOD: u32 = 48;
const OWNED: f32 = 0.45;
/// Months after a birth in which a mother isn't sent.
const NURSES: u32 = 24;
/// Raiders to each captive for a people with work for them, and the most they
/// bring for each age from copper on.
const DRIVEN: usize = 2;
const MOST: [usize; 3] = [5, 7, 9];

/// What is left of the urge to run, and of the chance that the bound rise.
const RUNS: f32 = 0.5;
const RISES: f32 = 0.2;

pub(crate) fn on(world: &World) -> bool {
    world.cfg.unfree
}

/// Whether someone's family would go under without them, so that nobody holds them for a debt.
pub(crate) fn needed_at_home(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    if !on(world) {
        return s.partner.is_some();
    }
    let baby = || s.children.iter().map(|&c| world.sim(c)).any(|c| c.alive && c.age < crate::sim::ages::BIRTH + NURSES);
    let alone = || s.partner.is_some_and(|p| world.sim(p).bond.is_some());
    s.is_female() && (s.carrying.is_some() || baby()) || alone()
}

pub(crate) fn runs(world: &World) -> f32 {
    if on(world) { RUNS } else { 1.0 }
}

pub(crate) fn rises(world: &World) -> f32 {
    if on(world) { RISES } else { 1.0 }
}

/// What so much work takes off a debt.
pub(crate) fn counts(world: &World, work: f32) -> f32 {
    if on(world) { COUNTS * work } else { work }
}

/// A month goes by for everyone who owes work.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for id in world.bound.clone() {
        if let Some(b) = world.sim_mut(id).bond.as_mut().filter(|b| b.kind == bondage::Kind::Debt && b.owed > 0.0) {
            b.owed *= 1.0 + GROWS;
            let since = b.since;
            let at = world.sim(id).tribe;
            let harsh = world.tribes.iter().any(|t| t.id == at && bondage::slaving(&t.customs) >= OWNED);
            if harsh && world.month >= since + FOR_GOOD {
                bondage::own(world, id);
                world.stats.owned_for_debt += 1;
            }
        }
    }
}

/// Most captives a band of tribe `a` brings home, if others would bring `usual`.
pub(crate) fn driven_home(world: &World, a: usize, raiders: usize, usual: usize) -> usize {
    let era = world.tribes[a].era;
    if !on(world) || era < Era::Copper {
        return usual;
    }
    (raiders / DRIVEN).min(MOST[era as usize - Era::Copper as usize]).max(usual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn a_husband_can_be_held_for_a_debt_but_not_a_mother_with_a_baby() {
        let mut w = World::new(Config { bondage: true, unfree: true, ..Config::bare() }, 3);
        w.activate(0);
        let m = w.tribe.members.clone();
        let man = *m.iter().find(|&&i| !w.sim(i).is_female()).unwrap();
        let wife = *m.iter().find(|&&i| w.sim(i).is_female()).unwrap();
        (w.sim_mut(man).partner, w.sim_mut(wife).partner) = (Some(wife), Some(man));
        assert!(!needed_at_home(&w, man) && !needed_at_home(&w, wife));
        let baby = *m.iter().find(|&&i| i != man && i != wife).unwrap();
        w.sim_mut(baby).age = 12;
        w.sim_mut(wife).children.push(baby);
        assert!(needed_at_home(&w, wife) && !needed_at_home(&w, man));
        w.cfg.unfree = false;
        assert!(needed_at_home(&w, man), "as it was");
    }

    #[test]
    fn a_band_brings_home_more_where_there_is_work_for_them() {
        let mut w = World::new(Config { bondage: true, unfree: true, ..Config::bare() }, 3);
        assert_eq!(driven_home(&w, 0, 20, 3), 3);
        w.tribes[0].era = Era::Bronze;
        assert_eq!([driven_home(&w, 0, 20, 3), driven_home(&w, 0, 8, 3), driven_home(&w, 0, 4, 3)], [7, 4, 3]);
    }
}
