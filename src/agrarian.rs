//! Land hunger: what comes of it when there are more people who would plough than land to plough.
//!
//! **How it presses.** Once a year, before sowing, it shows how many households of a people could
//! work fields and have none, and how much is left to clear within a walk of where they camp. Where
//! many have none and little is left, land is wanted.
//!
//! **Rents.** A lord asks what they can get. Where anybody can clear a field of their own nobody
//! stays for a high rent; where nobody can, tenants pay whatever a grasping lord asks and a kind one
//! doesn't (see `tenants`).
//!
//! **Buying.** Houses that would buy land and find none for sale, and tenants who would sooner
//! plough their own, push up what it goes for (see `worth`). A smallholder who can pay is as good a buyer as a
//! lord: whoever sells goes to the lord only to stay on their last land for a share of what it bears. A tenant
//! who comes to land of their own gives back as much of the lord's.
//!
//! **Anger.** The higher the rent the more it weighs on a tenant, and having no land at all weighs on
//! those who know how to farm. Rebels who win carve up what the lords of the place keep beyond
//! what feeds a house, for those among them who have none (see `peasants`).
//!
//! **Veterans.** A soldier who served for years and goes home to nothing may be given land by the ruler:
//! in a province first, where there is any, or out where the people's own land ends. The household goes
//! with them, and the province gets used to its new neighbours in time (see `armies`, `realms`).
//!
//! Rolls are on `World::agrarian_rng`. `--no-land-hunger` turns it off.

use crate::farm::{self, Field};
use crate::genes::Trait;
use crate::sim::{Sim, SimId};
use crate::tech::{self, Tech};
use crate::tenants::SHARE;
use crate::world::{ChronicleKind, World, people, person};
use crate::{camp, crops, intertribal, marriage};
use rand::Rng;
use std::collections::BTreeMap;

/// Plots a household without land would clear if it could, and the share of households with none to be had at
/// which land is wanted as much as can be.
const HOLDING: f32 = 4.0;
const MANY: f32 = 1.0 / 3.0;
/// Share of a day's work left after the walk to a field for it to be any use to somebody without land.
const WORTH_IT: f32 = 0.8;
/// The usual rent where there is land for everybody, how much more is asked where there is none, how much more
/// the most grasping lord asks and the kindest lets go, and the least and most anybody asks.
const EASY: f32 = 0.8;
const PRESSED: f32 = 0.5;
const GRASPS: f32 = 0.25;
const RENTS: [f32; 2] = [0.2, 0.5];
/// Plots a lord beaten by rebels keeps, those a landless rebel gets, and how far off they would go for it.
const KEEP: u32 = 4;
const EACH: u32 = 2;
const NEAR: usize = 2;
/// Months of service that earn a veteran land, plots they are given, and how likely the least and most open-handed
/// ruler is to give it.
const SERVED: u32 = 60;
const GRANT: u32 = 2;
const GIVES: [f32; 2] = [0.2, 0.9];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// How much each people wants for land, 0 to 1, as of its last sowing.
    pub pressure: BTreeMap<u32, f32>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Rents taken, and the sum of the shares they were taken at.
    pub rents: u32,
    pub shares: f64,
    pub highest: f32,
    /// Plots smallholders bought that a lord would have had, and tenants gave back.
    pub outbid: u32,
    pub given_back: u32,
    /// Plots rebels took of what lords kept, and the households that got them.
    pub carved: u32,
    pub rebels: u32,
    /// Veterans given land, those of them in a province, and those who asked and got none.
    pub settled: u32,
    pub in_provinces: u32,
    pub unrewarded: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.land_hunger
}

/// How much a people wants for land, 0 to 1.
pub(crate) fn pressure(world: &World, tribe: u32) -> f32 {
    world.agrarian.pressure.get(&tribe).copied().unwrap_or(0.0)
}

/// Before the active tribe sows: how many could farm and have no land, and is there any left?
pub(crate) fn look_round(world: &mut World) {
    if !on(world) {
        return;
    }
    let id = world.tribe.id;
    let mut heads = 0u32;
    let mut landless: BTreeMap<usize, u32> = BTreeMap::new();
    for &m in &world.tribe.members {
        if farm::household(world, m).is_some() {
            heads += 1;
            if farm::ready(world, m) {
                *landless.entry(world.sim(m).camp).or_default() += 1;
            }
        }
    }
    // Land is no use to anybody who can't walk to it from where they camp.
    let home = world.tribe.camp;
    let mut without = 0.0;
    for (&camp, &n) in &landless {
        world.tribe.camp = camp;
        let near = world.tribe.cells.iter().filter(|c| !world.tribe.groves.contains(c) && camp::field_walk(world, **c) >= WORTH_IT);
        let room: u32 = near.map(|&c| world.land.room(c)).sum();
        without += (n as f32 - room as f32 / HOLDING).max(0.0);
    }
    world.tribe.camp = home;
    let wanted = (without / heads.max(1) as f32 / MANY).min(1.0);
    if wanted > 0.0 {
        world.agrarian.pressure.insert(id, wanted);
    } else {
        world.agrarian.pressure.remove(&id);
    }
}

// ---- Rents ----

/// Share of the harvest land goes for among a people.
pub(crate) fn going_share(world: &World, tribe: u32) -> f32 {
    if on(world) { (SHARE * (EASY + PRESSED * pressure(world, tribe))).clamp(RENTS[0], RENTS[1]) } else { SHARE }
}

/// Share of the harvest that a lord asks of their tenants.
pub(crate) fn rent_share(world: &World, lord: SimId) -> f32 {
    if !on(world) {
        return SHARE;
    }
    let l = world.sim(lord);
    let grasping = (l.t(Trait::Ambition) - l.t(Trait::Generosity)) / 100.0;
    (going_share(world, l.tribe) * (1.0 + GRASPS * grasping)).clamp(RENTS[0], RENTS[1])
}

/// A lord had their share of a harvest.
pub(crate) fn asked(world: &mut World, share: f32) {
    if on(world) {
        let t = &mut world.stats.agrarian;
        (t.rents, t.shares, t.highest) = (t.rents + 1, t.shares + share as f64, t.highest.max(share));
    }
}

// ---- Buying ----

/// Plots a tenant works for others, and would sooner have of their own.
pub(crate) fn rather_own(world: &World, id: SimId) -> u32 {
    if on(world) { world.leases.iter().filter(|l| l.tenant == id).map(|l| l.plots).sum() } else { 0 }
}

/// A tenant has bought so many plots, and gives back as many of those they rent.
pub(crate) fn give_back(world: &mut World, tenant: SimId, mut plots: u32) {
    if !on(world) {
        return;
    }
    while plots > 0 {
        let Some(i) = world.leases.iter().position(|l| l.tenant == tenant && l.plots > 0 && world.sim(l.lord).alive) else { return };
        let Some(field) = world.sim(tenant).fields.iter().position(|f| f.sown.is_none()) else { return };
        let lease = world.leases[i];
        let piece = farm::carve(world, tenant, field, plots.min(lease.plots));
        farm::hand_over(world, lease.lord, piece);
        world.leases[i].plots -= piece.plots;
        world.leases.retain(|l| l.plots > 0);
        plots -= piece.plots;
        world.stats.agrarian.given_back += piece.plots;
    }
}

// ---- Anger ----

/// How much having no land weighs on somebody who could farm it, 0 to 1.
pub(crate) fn wants_land(world: &World, s: &Sim) -> f32 {
    let wanted = pressure(world, s.tribe);
    let none = |s: &Sim| s.fields.is_empty();
    if wanted <= 0.0 || !none(s) || s.role.is_some() || s.guild.is_some() || !tech::knows(s.knows, Tech::Cultivation) || marriage::spouses(s).into_iter().any(|p| !none(world.sim(p))) {
        return 0.0;
    }
    // Those a lord put off their land remember having had some.
    if world.displaced.contains_key(&s.id) { wanted.max(0.5) } else { wanted }
}

/// Rebels have won: what the lords of the place keep past what feeds a house goes to those of them without land.
pub(crate) fn carve_up(world: &mut World, lords: &[SimId], rebels: &[SimId]) -> u32 {
    if !on(world) {
        return 0;
    }
    let mut landless: Vec<SimId> = rebels.iter().copied().filter(|&r| {
        let s = world.sim(r);
        s.alive && s.fields.is_empty() && s.role.is_none() && tech::knows(s.knows, Tech::Cultivation) && marriage::spouses(s).into_iter().all(|p| world.sim(p).fields.is_empty())
    }).collect();
    let mut given = 0;
    for &lord in lords {
        let mut over = world.sim(lord).fields.iter().map(|f| f.plots).sum::<u32>().saturating_sub(KEEP);
        while over > 0 {
            let cells: Vec<usize> = world.sim(lord).fields.iter().map(|f| f.cell).collect();
            let near = |r: SimId, c: usize| !world.cfg.camps || world.sim(r).camp < world.land.len() && world.land.distance(world.sim(r).camp, c) <= NEAR;
            let Some((field, k)) = cells.iter().enumerate().find_map(|(i, &c)| landless.iter().position(|&r| near(r, c)).map(|k| (i, k))) else { break };
            let to = landless.remove(k);
            // A couple needs land only once.
            let mates = marriage::spouses(world.sim(to));
            landless.retain(|r| !mates.contains(r));
            let piece = farm::carve(world, lord, field, EACH.min(over));
            farm::hand_over(world, to, piece);
            world.displaced.remove(&to);
            over -= piece.plots;
            given += piece.plots;
            world.stats.agrarian.rebels += 1;
        }
    }
    world.stats.agrarian.carved += given;
    given
}

// ---- Veterans ----

/// Someone goes home from the army of tribe `t` after so many months. All tribes must be in their places.
pub(crate) fn discharged(world: &mut World, t: usize, id: SimId, months: u32) {
    if !on(world) || months < SERVED {
        return;
    }
    let tribe = &world.tribes[t];
    let s = world.sim(id);
    let lacks = |s: &Sim| s.fields.is_empty();
    if !s.alive || !s.is_adult() || s.tribe != tribe.id || s.bond.is_some() || s.is_bound(world.month) || !lacks(s) || !marriage::spouses(s).into_iter().all(|p| lacks(world.sim(p)))
        || !tech::knows(s.knows, Tech::Cultivation) || crate::living::is(world, id) {
        return;
    }
    let Some(ruler) = tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    let open = |c: &usize| world.land.room(*c) >= GRANT && !tribe.groves.contains(c);
    // The best open ground in a province, or else as far out as the people's land goes.
    let best = |cells: &mut dyn Iterator<Item = usize>| cells.filter(open).max_by(|&a, &b| world.land.fertility.arable(a).total_cmp(&world.land.fertility.arable(b)).then(b.cmp(&a)));
    let province = best(&mut tribe.realm.provinces.iter().flat_map(|p| p.cells.iter().copied()).filter(|c| tribe.cells.contains(c)));
    let seat = tribe.realm.seat.unwrap_or(s.camp);
    let far = |c: usize| if seat < world.land.len() { world.land.distance(seat, c) } else { 0 };
    let frontier = || tribe.cells.iter().copied().filter(open).max_by(|&a, &b| far(a).cmp(&far(b)).then(b.cmp(&a)));
    let Some(cell) = province.or_else(frontier) else {
        world.stats.agrarian.unrewarded += 1;
        return;
    };
    let gives = GIVES[0] + (GIVES[1] - GIVES[0]) * world.sim(ruler).t(Trait::Generosity) / 100.0;
    if !world.agrarian_rng.gen_bool(gives.clamp(0.0, 1.0) as f64) {
        world.stats.agrarian.unrewarded += 1;
        return;
    }
    let seed = crops::best_seed(world, world.sim(id));
    let soil = world.cfg.soil.then_some(farm::USUAL_SOIL);
    world.land.plots[cell] += GRANT;
    world.land.crops[cell] += GRANT as f32 * seed;
    world.stats.plots_cleared += GRANT;
    farm::hand_over(world, id, Field { cell, plots: GRANT, sown: None, growth: 0.0, seed, density: 1.0, manure: 0.0, soil, titled: false, fallow: 0, sow_again: None, kind: Default::default() });
    if world.cfg.camps {
        for x in intertribal::household(world, t, id) {
            world.sim_mut(x).camp = cell;
        }
    }
    world.displaced.remove(&id);
    let first = world.stats.agrarian.settled == 0;
    world.stats.agrarian.settled += 1;
    world.stats.agrarian.in_provinces += province.is_some() as u32;
    crate::realms::settled(world, t, cell);
    if first {
        let tribe = world.tribes[t].id;
        let place = if province.is_some() { "in a province" } else { "where their own land ends" };
        let text = format!("{} gave {} land {place} for {} years in the army of the {}", person(ruler), person(id), months / 12, people(tribe));
        world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub pressure: f32,
    pub rent: f32,
    pub carved: u32,
    pub veterans: u32,
}

pub(crate) const CSV_HEAD: &str = ",land_hunger,rent_share,plots_carved_up,veterans_settled";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{:.3},{:.3},{},{}", self.pressure, self.rent, self.carved, self.veterans)
    }
}

/// Once a year: peoples that are gone want for nothing.
pub(crate) fn year(world: &mut World) {
    let there: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
    world.agrarian.pressure.retain(|t, _| there.contains(t));
}

pub(crate) fn year_row(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    // By how many people feel it.
    let (mut felt, mut all) = (0.0, 0.0);
    for t in world.landed() {
        felt += pressure(world, t.id) * t.members.len() as f32;
        all += t.members.len() as f32;
    }
    let shares: f32 = world.leases.iter().map(|l| rent_share(world, l.lord) * l.plots as f32).sum();
    let plots: u32 = world.leases.iter().map(|l| l.plots).sum();
    let t = &world.stats.agrarian;
    Year { pressure: felt / f32::max(all, 1.0), rent: shares / plots.max(1) as f32, carved: t.carved, veterans: t.settled }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.agrarian;
    let y = year_row(world);
    format!(
        "Land hunger: {:.2} of 1 now, with rents at {:.0}% of the harvest; {:.0}% on average over the run and {:.0}% at most; smallholders bought {} plots a lord would have had, and tenants gave back {}; rebels took {} plots of what lords kept, for {} households; {} veterans were given land, {} of them in a province, and {} went home with none",
        y.pressure, 100.0 * y.rent, 100.0 * t.shares / t.rents.max(1) as f64, 100.0 * t.highest, t.outbid, t.given_back, t.carved, t.rebels, t.settled, t.in_provinces, t.unrewarded
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    let y = year_row(world);
    if y.pressure < 0.05 {
        return String::new();
    }
    format!("Land hunger. Many could farm and have no land; lords ask {:.0}% of the harvest.", 100.0 * y.rent)
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&t, &p) in &world.agrarian.pressure {
        [t, p.to_bits()].into_iter().for_each(&mut mix);
    }
    let draws = world.agrarian_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tenants;
    use crate::world::Config;

    /// One farming people, all free, single and grown, who know how to farm; the first is their ruler.
    fn world(on: bool) -> (World, Vec<SimId>) {
        let cfg = Config { land_hunger: on, tenants: true, farming: true, farming_tribes: 1, founding_tribes: 1, starting_population: 24, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.patron, s.mother, s.father) = (30 * 12, None, None, None, None);
            (s.wives, s.children, s.role, s.bond) = (Vec::new(), Vec::new(), None, None);
            s.knows |= tech::with(&[Tech::Cultivation]);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        w.tribes[0].chief = Some(m[0]);
        (w, m)
    }

    fn plots(w: &World, id: SimId) -> u32 {
        w.sim(id).fields.iter().map(|f| f.plots).sum()
    }

    fn give(w: &mut World, id: SimId, plots: u32) {
        let cell = w.tribes[0].cells.first().copied().unwrap_or(w.tribe.cells.first().copied().unwrap_or(0));
        w.sim_mut(id).fields = if plots == 0 { Vec::new() } else { vec![Field { cell, plots, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }] };
    }

    #[test]
    fn land_is_wanted_where_many_have_none_and_nothing_is_left_to_clear() {
        let (mut w, m) = world(true);
        // Half of them have fields.
        m.iter().enumerate().for_each(|(i, &id)| give(&mut w, id, if i % 2 == 0 { 0 } else { 3 }));
        w.activate(0);
        let id = w.tribe.id;
        let near = w.tribe.cells[0];
        m.iter().for_each(|&id| w.sim_mut(id).camp = near);
        w.land.plots.fill(0);
        look_round(&mut w);
        let open = pressure(&w, id);
        // Open ground a long way off is no help to anybody.
        w.cfg.camps = true;
        let far = (0..w.land.len()).max_by_key(|&c| w.land.distance(near, c)).unwrap();
        assert!(camp::field_walk_from(&w, near, far) < WORTH_IT);
        w.tribe.cells = vec![near, far];
        w.land.plots[near] += w.land.room(near);
        look_round(&mut w);
        assert_eq!(pressure(&w, id), 1.0);
        w.cfg.camps = false;
        for c in w.tribe.cells.clone() {
            w.land.plots[c] += w.land.room(c);
        }
        look_round(&mut w);
        assert!(open < 1.0 && pressure(&w, id) == 1.0, "{open}");
        m.iter().for_each(|&id| give(&mut w, id, 3));
        look_round(&mut w);
        assert_eq!(pressure(&w, id), 0.0);
    }

    #[test]
    fn rents_go_by_how_much_land_is_wanted_and_who_asks() {
        let (mut w, m) = world(true);
        let (id, lord, tenant) = (w.tribes[0].id, m[1], m[2]);
        let easy = rent_share(&w, lord);
        w.agrarian.pressure.insert(id, 1.0);
        let pressed = rent_share(&w, lord);
        assert!(easy < SHARE && pressed > SHARE);
        w.sim_mut(lord).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(lord).traits.set(Trait::Generosity, 0.0);
        let grasping = rent_share(&w, lord);
        assert!(grasping > pressed && grasping <= RENTS[1]);
        give(&mut w, tenant, 2);
        tenants::let_to(&mut w, lord, tenant, 2);
        (w.sim_mut(tenant).grain, w.sim_mut(lord).grain) = (10.0, 0.0);
        tenants::reaped(&mut w, tenant, 10.0);
        assert!((w.sim(lord).grain - 10.0 * grasping).abs() < 1e-4);
        w.cfg.land_hunger = false;
        assert_eq!((rent_share(&w, lord), going_share(&w, id)), (SHARE, SHARE));
    }

    #[test]
    fn a_tenant_with_land_of_their_own_gives_back_as_much() {
        let (mut w, m) = world(true);
        let (lord, tenant) = (m[1], m[2]);
        give(&mut w, lord, 1);
        give(&mut w, tenant, 5);
        tenants::let_to(&mut w, lord, tenant, 3);
        assert_eq!(rather_own(&w, tenant), 3);
        give_back(&mut w, tenant, 2);
        assert_eq!((plots(&w, lord), plots(&w, tenant), rather_own(&w, tenant)), (3, 3, 1));
        give_back(&mut w, tenant, 5);
        assert_eq!((plots(&w, lord), plots(&w, tenant), w.leases.len()), (4, 2, 0));
    }

    #[test]
    fn rebels_without_land_carve_up_what_a_lord_can_spare() {
        for on in [true, false] {
            let (mut w, m) = world(on);
            give(&mut w, m[1], 9);
            m[2..6].iter().for_each(|&id| give(&mut w, id, 0));
            give(&mut w, m[5], 1);
            let given = carve_up(&mut w, &[m[1]], &m[2..6]);
            // Nobody who has land gets more, and the lord is left with enough to live on.
            assert_eq!(given, if on { 5 } else { 0 });
            assert_eq!((plots(&w, m[1]), plots(&w, m[5])), (9 - given, 1));
        }
    }

    #[test]
    fn only_long_service_and_no_land_earn_a_veteran_any() {
        let (mut w, m) = world(true);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        m.iter().for_each(|&id| give(&mut w, id, 0));
        give(&mut w, m[1], 1);
        discharged(&mut w, 0, m[1], 200);
        discharged(&mut w, 0, m[2], SERVED - 1);
        assert_eq!((w.stats.agrarian.settled, w.agrarian_rng.get_word_pos()), (0, 0));
        for &id in &m[3..13] {
            discharged(&mut w, 0, id, SERVED);
        }
        let t = w.stats.agrarian;
        assert_eq!(t.settled + t.unrewarded, 10);
        assert!(t.settled >= 6);
        assert_eq!(m[3..13].iter().map(|&id| plots(&w, id)).sum::<u32>(), GRANT * t.settled);
        assert!(w.chronicle.iter().any(|e| e.text.contains("years in the army")));
    }

    #[test]
    fn switched_off_nothing_is_kept_or_drawn() {
        let (mut w, m) = world(false);
        discharged(&mut w, 0, m[1], 200);
        w.activate(0);
        look_round(&mut w);
        assert!(w.agrarian == State::default() && w.stats.agrarian == Tally::default());
        assert_eq!((wants_land(&w, w.sim(m[1])), w.agrarian_rng.get_word_pos()), (0.0, 0));
    }
}
