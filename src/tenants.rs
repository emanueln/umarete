//! Land worked by one household and owned by another.
//!
//! **How it comes about.** A farmer who has to sell their land in a bad year sells it
//! to somebody great, who has no wish to plough it: the seller stays where they
//! are and gives a share of every harvest for it from then on. And before sowing a
//! lord looks for people without land to work what their own household needn't.
//!
//! **What comes of it.** The landless have something to do, and the great live off
//! others: with rent enough coming in they leave the plough alone. In time land gathers
//! in few hands, and a house can be rich without sitting on any seat.
//!
//! A tenant's land goes to their heir with what is owed for it, and a lord's rents
//! to their own. Where neither is left, or one of them goes away, whoever ploughs it has it.
//!
//! Draws nothing at random. `--no-tenants` turns it off.

use crate::farm;
use crate::guilds;
use crate::nobility;
use crate::sim::SimId;
use crate::camp;
use crate::world::World;

/// Share of the harvest that usually goes to the lord (see `agrarian::rent_share`).
pub(crate) const SHARE: f32 = 0.33;
/// Most plots a landless household is given at a time, and what a lord keeps for the
/// household until there are rents enough.
const GIVEN: u32 = 4;
const OWN: f32 = 4.0;
/// Rented plots to each of their own that a lord can do without.
const FOR_EACH: f32 = 3.0;

/// So many plots of what a household works are somebody else's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
    pub tenant: SimId,
    pub lord: SimId,
    pub plots: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub sold_and_stayed: u32,
    pub taken_on: u32,
    pub rent: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.tenants
}

/// Whether someone is great enough to have others plough for them.
pub(crate) fn lordly(world: &World, id: SimId) -> bool {
    on(world) && (world.tribe.chief == Some(id) || nobility::noble(world, id) || guilds::patrician(world, id))
}

/// Plots others work for a lord.
pub(crate) fn rented(world: &World, lord: SimId) -> u32 {
    world.leases.iter().filter(|l| l.lord == lord).map(|l| l.plots).sum()
}

/// Plots a household works that are its own to sell.
pub(crate) fn free_plots(world: &World, id: SimId) -> u32 {
    let all: u32 = world.sim(id).fields.iter().map(|f| f.plots).sum();
    all.saturating_sub(world.leases.iter().filter(|l| l.tenant == id).map(|l| l.plots).sum())
}

/// Plots a household needn't work itself for the rent it has.
pub(crate) fn spared(world: &World, id: SimId) -> f32 {
    if world.leases.is_empty() { 0.0 } else { rented(world, id) as f32 / FOR_EACH }
}

pub(crate) fn let_to(world: &mut World, lord: SimId, tenant: SimId, plots: u32) {
    match world.leases.iter_mut().find(|l| l.lord == lord && l.tenant == tenant) {
        Some(l) => l.plots += plots,
        None => world.leases.push(Lease { tenant, lord, plots }),
    }
}

/// The land someone just sold to a lord is ploughed by them as before.
pub(crate) fn stays(world: &mut World, seller: SimId, lord: SimId, piece: farm::Field) {
    farm::pass_on(world, lord, seller, piece);
    let_to(world, lord, seller, piece.plots);
    world.stats.tenants.sold_and_stayed += piece.plots;
}

/// Before sowing, lords of the active tribe find people without land for what they
/// needn't plough themselves.
pub(crate) fn take_on(world: &mut World) {
    if !on(world) || !farm::before_sowing(world) {
        return;
    }
    let members = world.tribe.members.clone();
    let mut landless: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).fields.is_empty() && !lordly(world, id) && farm::ready(world, id)).collect();
    for lord in members {
        if landless.is_empty() {
            return;
        }
        if world.sim(lord).fields.is_empty() || !lordly(world, lord) || farm::household(world, lord).is_none() {
            continue;
        }
        while let Some(i) = landless.iter().position(|&t| camp::within_reach(world, t, lord) && !farm::same_household(world, t, lord)) {
            let own: u32 = world.sim(lord).fields.iter().map(|f| f.plots).sum();
            // What they plough themselves, or all their bound can tend (see `latifundia`).
            let kept = crate::latifundia::tends(world, lord).unwrap_or_else(|| (OWN - spared(world, lord)).max(0.0));
            let over = own as f32 - kept;
            let Some(field) = world.sim(lord).fields.iter().position(|f| f.sown.is_none()).filter(|_| over >= 1.0) else { break };
            let tenant = landless.remove(i);
            let piece = farm::carve(world, lord, field, GIVEN.min(over as u32));
            farm::hand_over(world, tenant, piece);
            let_to(world, lord, tenant, piece.plots);
            world.stats.tenants.taken_on += 1;
        }
    }
}

/// A household brought in so much: the lord's share of it is taken to them.
pub(crate) fn reaped(world: &mut World, tenant: SimId, crop: f32) {
    if world.leases.is_empty() || crop <= 0.0 {
        return;
    }
    let all: u32 = world.sim(tenant).fields.iter().map(|f| f.plots).sum();
    for l in world.leases.clone().into_iter().filter(|l| l.tenant == tenant) {
        let share = crate::agrarian::rent_share(world, l.lord);
        crate::agrarian::asked(world, share);
        let s = world.sim_mut(tenant);
        let due = (share * crop * (l.plots as f32 / all.max(1) as f32).min(1.0)).min(s.grain);
        let seed = s.seed;
        s.grain -= due;
        farm::add_grain(world.sim_mut(l.lord), due, seed);
        world.stats.tenants.rent += due as f64;
        crate::manors::paid(world, l.lord, due);
    }
}

/// Someone's fields went to their heir, and so does what is owed for them.
pub(crate) fn inherited(world: &mut World, dead: SimId, heir: SimId) {
    for l in world.leases.iter_mut().filter(|l| l.tenant == dead) {
        l.tenant = heir;
    }
}

/// Once a month: rents go to a lord's heir, and those that can't be had any more are forgotten.
pub(crate) fn upkeep(world: &mut World) {
    if world.leases.is_empty() {
        return;
    }
    let mut leases = std::mem::take(&mut world.leases);
    leases.retain_mut(|l| {
        if !world.sim(l.lord).alive {
            let grown = |&c: &SimId| world.sim(c).alive && world.sim(c).is_adult() && world.sim(c).bond.is_none();
            let of = world.sim(l.lord);
            let Some(heir) = of.partner.into_iter().filter(grown).chain(of.children.iter().copied().filter(grown)).next() else { return false };
            l.lord = heir;
        }
        // A wife ploughs on for a husband who was taken or bound.
        if world.sim(l.tenant).fields.is_empty() && let Some(p) = world.sim(l.tenant).partner.filter(|&p| !world.sim(p).fields.is_empty()) {
            l.tenant = p;
        }
        let (tenant, lord) = (world.sim(l.tenant), world.sim(l.lord));
        l.plots = l.plots.min(tenant.fields.iter().map(|f| f.plots).sum());
        l.plots > 0 && l.tenant != l.lord && tenant.alive && tenant.tribe == lord.tribe && tenant.partner != Some(l.lord)
    });
    world.leases = leases;
}

/// Tenant households, and the lords they plough for.
pub(crate) fn count(world: &World) -> (usize, usize, u32) {
    let each = |f: fn(&Lease) -> SimId| world.leases.iter().map(f).collect::<std::collections::BTreeSet<_>>().len();
    (each(|l| l.tenant), each(|l| l.lord), world.leases.iter().map(|l| l.plots).sum())
}

pub(crate) fn line(world: &World) -> String {
    let (tenants, lords, plots) = count(world);
    let t = &world.stats.tenants;
    format!("Tenants: {tenants} households work {plots} plots for {lords} lords now; {} plots were sold by people who stayed on them, {} without land were taken on, and {:.0} food was paid in rent", t.sold_and_stayed, t.taken_on, t.rent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    #[test]
    fn a_tenant_gives_a_third_and_heirs_come_into_both_sides_of_it() {
        let mut w = World::new(Config { tenants: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() }, 3);
        let m = w.tribes[0].members.clone();
        let with_land: Vec<SimId> = m.iter().copied().filter(|&i| !w.sim(i).fields.is_empty()).collect();
        let (lord, tenant, heir) = (with_land[0], with_land[1], with_land[2]);
        let plots = w.sim(tenant).fields.iter().map(|f| f.plots).sum();
        let_to(&mut w, lord, tenant, plots);
        (w.sim_mut(tenant).grain, w.sim_mut(lord).grain) = (10.0, 0.0);
        reaped(&mut w, tenant, 10.0);
        assert!((w.sim(lord).grain - 3.3).abs() < 1e-4 && (w.sim(tenant).grain - 6.7).abs() < 1e-4);
        w.sim_mut(lord).alive = false;
        w.sim_mut(lord).children = vec![heir];
        upkeep(&mut w);
        assert_eq!(w.leases, [Lease { tenant, lord: heir, plots }]);
        w.sim_mut(heir).alive = false;
        w.sim_mut(heir).children = Vec::new();
        upkeep(&mut w);
        assert!(w.leases.is_empty(), "nobody is left to ask for it");
    }
}
