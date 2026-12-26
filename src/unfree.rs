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
use crate::culture;
use crate::eras::Era;
use crate::genes::Trait;
use crate::sim::{Sim, SimId};
use crate::world::World;

/// What is left of a month's work for a debt once keep is taken off, and how much
/// the debt grows in a month.
const COUNTS: f32 = 0.28;
const GROWS: f32 = 0.02;
/// Months after which a debtor or convict is as good as owned, and how far custom
/// must favour slavery.
const FOR_GOOD: u32 = 30;
const OWNED: f32 = 0.35;
/// Custom from which captors keep co-religionists in bondage instead of sparing them.
const SLAVER_OWNED: f32 = 0.45;
/// Custom from which starving self-sales go straight into slavery, and the debt
/// owed otherwise.
const FAMINE_SLAVE: f32 = 0.55;
const FAMINE_DEBT_UNFREE: f32 = 4.0;
/// Most slaves a household buys without greatness adding more.
const MOST_HELD_UNFREE: usize = 14;
/// Monthly manumission rates for generous owners and devout brethren.
const MANUMIT_UNFREE: f64 = 0.008;
const MANUMIT_BRETHREN_UNFREE: f64 = 0.015;
/// Slaver guild thresholds and tempo when `unfree` is on.
const SLAVER_LAWFUL: f32 = 0.30;
const SLAVER_OUTLAWED: f32 = 0.22;
const SLAVER_CAPITAL_UNFREE: f32 = 0.5;
const SLAVER_FOUND: f64 = 0.08;
const SLAVER_RING_FOUND: f64 = 0.10;
const SLAVER_RING_WEALTH: f32 = 2.0;
const SLAVER_STOCK: usize = 14;
const SLAVER_HUNT: f32 = 0.14;
const SLAVER_HIRED: usize = 6;
const SLAVER_CAUGHT: usize = 5;
const SLAVER_SELLS: f64 = 0.55;
/// Smaller bandit gangs and wider slave sales when `unfree` is on.
const KIDNAP_HANDS_UNFREE: usize = 1;
const KIDNAP_RATHER_SELL_BANDIT: f64 = 0.60;
const KIDNAP_SALE_REACH_UNFREE: usize = 8;
const KIDNAP_BUYS_UNFREE: f32 = 0.28;
/// Months after a birth in which a mother isn't sent.
const NURSES: u32 = 24;
/// Raiders to each captive for a people with work for them, and the most they
/// bring for each age from copper on.
const DRIVEN: usize = 2;
const MOST: [usize; 3] = [10, 16, 24];

/// What is left of the urge to run, and of the chance that the bound rise.
const RUNS: f32 = 0.5;
const RISES: f32 = 0.45;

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
    let mut harsh = std::collections::BTreeMap::new();
    for id in world.bound.clone() {
        if let Some(b) = world.sim_mut(id).bond.as_mut().filter(|b| matches!(b.kind, bondage::Kind::Debt | bondage::Kind::Penal) && b.owed > 0.0) {
            b.owed *= 1.0 + GROWS;
            let (kind, since, holder) = (b.kind, b.since, b.holder);
            if world.month < since + FOR_GOOD {
                continue;
            }
            let at = world.sim(id).tribe;
            let harsh = *harsh.entry(at).or_insert_with(|| {
                world.tribes.iter().any(|t| t.id == at && bondage::local_slaving(world, t) >= OWNED)
            });
            if harsh && bondage::room_for(world, holder, 0) {
                bondage::own(world, id);
                if kind == bondage::Kind::Debt {
                    world.stats.owned_for_debt += 1;
                }
            }
        }
    }
}

/// Overrides a person's `HEREDITARY` bondage preference when `unfree` is on so
/// slaveholders and ranked elites back it while the bound and generous egalitarians oppose it.
pub(crate) fn hereditary(world: &World, sim: &Sim, p: &mut culture::Customs) {
    if !on(world) || !world.cfg.bondage {
        return;
    }
    let mut h = sim.norms[culture::HEREDITARY];
    if sim.holds > 0 {
        h += 0.35 * (sim.holds as f32 / 4.0).min(1.0);
    } else if sim.bond.is_some() {
        h -= 0.25;
    } else if (!world.cfg.hierarchy || sim.norms[culture::HIERARCHY] >= 0.35) && (sim.noble_house.is_some() || sim.fields.len() >= 4 || sim.rank >= 0.6) {
        h += 0.15;
    } else if (!world.cfg.hierarchy || sim.norms[culture::HIERARCHY] < 0.35) && sim.t(Trait::Generosity) >= 75.0 {
        h -= 0.20;
    }
    p[culture::HEREDITARY] = h.clamp(0.0, 1.0);
}

fn labour_raids(world: &World, a: usize) -> bool {
    if !on(world) {
        return false;
    }
    let tribe = &world.tribes[a];
    (world.cfg.provisioned_bondage || tribe.era >= Era::Copper) && bondage::local_slaving(world, tribe) >= OWNED
}

/// Whether raiders of tribe `a` take captives up to `bondage::TOO_OLD`.
pub(crate) fn raid_age(world: &World, a: usize, usual: u32) -> u32 {
    if labour_raids(world, a) {
        bondage::TOO_OLD
    } else {
        usual
    }
}

/// Share of raid captives who are women; slaving peoples take men too for labour.
pub(crate) fn raid_women(world: &World, a: usize, usual: f64) -> f64 {
    if labour_raids(world, a) {
        0.5
    } else {
        usual
    }
}

/// Whether `field_captives` uses the wider `bondage::TOO_OLD` age limit.
pub(crate) fn field_age(world: &World, a: usize, usual: u32) -> u32 {
    raid_age(world, a, usual)
}

/// Most captives taken from the beaten defenders in a fight for land.
pub(crate) fn field_cap(world: &World, a: usize, defenders: usize, usual: usize) -> usize {
    if labour_raids(world, a) {
        (defenders / 3).clamp(3, 10).max(usual)
    } else {
        usual
    }
}

/// Whether a captor's tribe still spares co-religionists from enslavement.
pub(crate) fn spares_co_religionists(world: &World, captor_tribe: u32) -> bool {
    if !on(world) {
        return true;
    }
    let tribe = if world.tribe.id == captor_tribe {
        Some(&*world.tribe)
    } else {
        world.tribes.iter().find(|t| t.id == captor_tribe)
    };
    tribe.is_none_or(|t| bondage::local_slaving(world, t) < SLAVER_OWNED)
}

/// Monthly manumission rate for generous holders and devout brethren.
pub(crate) fn manumit_rate(world: &World, brethren: bool, usual: f64) -> f64 {
    if on(world) {
        if brethren { MANUMIT_BRETHREN_UNFREE } else { MANUMIT_UNFREE }
    } else {
        usual
    }
}

/// Bond kind and starting debt when someone sells themselves in a famine.
pub(crate) fn famine_bond(world: &World, usual_debt: f32) -> (bondage::Kind, f32) {
    if !on(world) {
        return (bondage::Kind::Debt, usual_debt);
    }
    if bondage::local_slaving(world, &world.tribe) >= FAMINE_SLAVE {
        (bondage::Kind::Slave, 0.0)
    } else {
        (bondage::Kind::Debt, FAMINE_DEBT_UNFREE)
    }
}

/// Most slaves a household buys before greatness adds more.
pub(crate) fn most_held(world: &World, usual: usize) -> usize {
    if on(world) { MOST_HELD_UNFREE } else { usual }
}

pub(crate) fn slaver_lawful(world: &World, usual: f32) -> f32 {
    if on(world) { SLAVER_LAWFUL } else { usual }
}

pub(crate) fn slaver_outlawed(world: &World, usual: f32) -> f32 {
    if on(world) { SLAVER_OUTLAWED } else { usual }
}

pub(crate) fn slaver_capital(world: &World, usual: f32) -> f32 {
    if on(world) { SLAVER_CAPITAL_UNFREE } else { usual }
}

pub(crate) fn slaver_found(world: &World, usual: f64) -> f64 {
    if on(world) { SLAVER_FOUND } else { usual }
}

pub(crate) fn slaver_ring_found(world: &World) -> f64 {
    if on(world) { SLAVER_RING_FOUND } else { 0.0 }
}

pub(crate) fn slaver_ring_wealth(_world: &World) -> f32 {
    SLAVER_RING_WEALTH
}

pub(crate) fn kidnap_hands(world: &World, usual: usize) -> usize {
    if on(world) { KIDNAP_HANDS_UNFREE } else { usual }
}

pub(crate) fn kidnap_rather_sell(world: &World, bandit: bool, usual: f64) -> f64 {
    if on(world) && bandit { KIDNAP_RATHER_SELL_BANDIT } else { usual }
}

pub(crate) fn kidnap_sale_reach(world: &World, usual: usize) -> usize {
    if on(world) { KIDNAP_SALE_REACH_UNFREE } else { usual }
}

pub(crate) fn kidnap_buys(world: &World, usual: f32) -> f32 {
    if on(world) { KIDNAP_BUYS_UNFREE } else { usual }
}

pub(crate) fn slaver_stock(world: &World, usual: usize) -> usize {
    if on(world) { SLAVER_STOCK } else { usual }
}

pub(crate) fn slaver_hunt(world: &World, usual: f32) -> f32 {
    if on(world) { SLAVER_HUNT } else { usual }
}

pub(crate) fn slaver_hired(world: &World, usual: usize) -> usize {
    if on(world) { SLAVER_HIRED } else { usual }
}

pub(crate) fn slaver_caught(world: &World, usual: usize) -> usize {
    if on(world) { SLAVER_CAUGHT } else { usual }
}

pub(crate) fn slaver_sells(world: &World, usual: f64) -> f64 {
    if on(world) { SLAVER_SELLS } else { usual }
}

/// Most captives a band of tribe `a` brings home, if others would bring `usual`.
pub(crate) fn driven_home(world: &World, a: usize, raiders: usize, usual: usize) -> usize {
    if world.cfg.provisioned_bondage {
        return if labour_raids(world, a) {
            let want = bondage::local_slaving(world, &world.tribes[a]);
            ((raiders / DRIVEN) as f32 * want) as usize
        } else {
            usual
        }.min(MOST[2]).max(usual);
    }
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
        assert_eq!([driven_home(&w, 0, 20, 3), driven_home(&w, 0, 40, 3), driven_home(&w, 0, 8, 3), driven_home(&w, 0, 4, 3)], [10, 16, 4, 3]);
        w.tribes[0].era = Era::Iron;
        assert_eq!(driven_home(&w, 0, 60, 3), 24);
    }

    #[test]
    fn hereditary_bondage_is_backed_by_elites_in_ranked_societies_and_opposed_by_egalitarians() {
        let mut w = World::new(Config { bondage: true, hierarchy: true, unfree: true, ..Config::bare() }, 5);
        w.activate(0);
        let id = w.tribe.members[0];
        let mut base = [0.5; crate::culture::COUNT];
        base[culture::HIERARCHY] = 0.5;
        w.sim_mut(id).norms = base;
        w.sim_mut(id).traits.set(Trait::Generosity, 40.0);
        w.sim_mut(id).holds = 2;
        let mut p = base;
        hereditary(&w, w.sim(id), &mut p);
        assert!((p[culture::HEREDITARY] - 0.675).abs() < 1e-6);

        // Slaveholder override off: bound person lowers hereditary preference.
        w.sim_mut(id).holds = 0;
        w.sim_mut(id).bond = Some(bondage::Bond { kind: bondage::Kind::Slave, holder: w.tribe.members[1], owed: 0.0, since: 0 });
        let mut p = base;
        hereditary(&w, w.sim(id), &mut p);
        assert!((p[culture::HEREDITARY] - 0.25).abs() < 1e-6);

        // Ranked high-status free person backs it.
        w.sim_mut(id).bond = None;
        w.sim_mut(id).rank = 0.8;
        let mut p = base;
        hereditary(&w, w.sim(id), &mut p);
        assert!((p[culture::HEREDITARY] - 0.65).abs() < 1e-6);

        // Generous egalitarian opposes it.
        w.sim_mut(id).norms[culture::HIERARCHY] = 0.1;
        w.sim_mut(id).traits.set(Trait::Generosity, 80.0);
        let mut p = w.sim(id).norms;
        hereditary(&w, w.sim(id), &mut p);
        assert!((p[culture::HEREDITARY] - 0.30).abs() < 1e-6);

        // Off mode leaves preferences untouched.
        w.cfg.unfree = false;
        let mut p = w.sim(id).norms;
        hereditary(&w, w.sim(id), &mut p);
        assert_eq!(p[culture::HEREDITARY], 0.5);
    }

    #[test]
    fn chronic_debt_and_penal_bonds_convert_to_slavery_under_unfree() {
        let mut w = World::new(Config { bondage: true, unfree: true, ..Config::bare() }, 7);
        w.tribes[0].customs[culture::HARSHNESS] = 0.4;
        w.tribes[0].customs[culture::HEREDITARY] = 0.4;
        let m = w.tribes[0].members.clone();
        assert!(bondage::bind(&mut w, m[1], m[0], bondage::Kind::Debt, 3.0));
        assert!(bondage::bind(&mut w, m[2], m[0], bondage::Kind::Penal, 2.0));
        w.month = FOR_GOOD - 1;
        month(&mut w);
        assert_eq!(w.sim(m[1]).bond.unwrap().kind, bondage::Kind::Debt);
        assert_eq!(w.sim(m[2]).bond.unwrap().kind, bondage::Kind::Penal);
        assert_eq!(w.stats.owned_for_debt, 0);

        w.month = FOR_GOOD;
        month(&mut w);
        assert_eq!(w.sim(m[1]).bond.unwrap().kind, bondage::Kind::Slave);
        assert_eq!(w.sim(m[2]).bond.unwrap().kind, bondage::Kind::Slave);
        assert_eq!(w.stats.owned_for_debt, 1, "only Debt increments owned_for_debt");

        let mut off = World::new(Config { bondage: true, unfree: false, ..Config::bare() }, 7);
        off.tribes[0].customs[culture::HARSHNESS] = 0.4;
        off.tribes[0].customs[culture::HEREDITARY] = 0.4;
        let m = off.tribes[0].members.clone();
        assert!(bondage::bind(&mut off, m[1], m[0], bondage::Kind::Debt, 3.0));
        off.month = FOR_GOOD + 24;
        month(&mut off);
        assert_eq!(off.sim(m[1]).bond.unwrap().kind, bondage::Kind::Debt);
        assert_eq!(off.stats.owned_for_debt, 0);
    }

    #[test]
    fn slaving_realms_enslave_co_religionists_and_expand_famine_self_sales() {
        let mut w = World::new(Config { bondage: true, unfree: true, ..Config::bare() }, 11);
        w.tribes[0].era = Era::Copper;
        w.tribes[0].customs[culture::HARSHNESS] = 0.6;
        w.tribes[0].customs[culture::HEREDITARY] = 0.6;
        let id = w.tribes[0].id;
        assert!(!spares_co_religionists(&w, id));
        assert_eq!(raid_age(&w, 0, 300), bondage::TOO_OLD);
        assert_eq!(raid_women(&w, 0, 0.8), 0.5);
        assert_eq!(field_cap(&w, 0, 18, 3), 6);
        w.activate(0);
        assert_eq!(famine_bond(&w, 2.5), (bondage::Kind::Slave, 0.0));
        w.tribe.customs[culture::HARSHNESS] = 0.4;
        w.tribe.customs[culture::HEREDITARY] = 0.4;
        assert_eq!(famine_bond(&w, 2.5), (bondage::Kind::Debt, FAMINE_DEBT_UNFREE));
        w.cfg.unfree = false;
        assert!(spares_co_religionists(&w, id));
        assert_eq!(raid_age(&w, 0, 300), 300);
        assert_eq!(raid_women(&w, 0, 0.8), 0.8);
        assert_eq!(field_cap(&w, 0, 18, 3), 3);
        assert_eq!(famine_bond(&w, 2.5), (bondage::Kind::Debt, 2.5));
    }
}
