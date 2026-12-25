//! What makes a noble: that others work for them.
//!
//! **Dues.** Land is plentiful, so few need to rent any of a lord. What rulers have to give
//! are the dues of the families who work it. They hand those of a few families at a time to nobles
//! they are kin to, can rely on or need, and get so much less from them themselves. A new
//! ruler from another house takes some of it back, and the house remembers.
//!
//! **Fed by others.** Whoever has rents, dues, followers and slaves enough lets the plough
//! alone. One who has to walk behind it like anybody else isn't looked up to as much.
//!
//! **Room for so many.** A house stays noble as far as what others bring in for it goes round:
//! those nearest its head first, and whoever rules, governs or leads a warband
//! provides for themselves. Dues and rents go to one heir. The others live with them, find a
//! place of their own, or are free folk like the rest after some years.
//!
//! What rulers grant and take back is drawn on `World::manors_rng`. `--no-manors` turns it off.

use crate::camp;
use crate::eras::Era;
use crate::farm;
use crate::genes::Trait;
use crate::gentry;
use crate::guilds;
use crate::marriage;
use crate::nobility;
use crate::sim::SimId;
use crate::social;
use crate::specialists;
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Share of a harvest that is due to the lord, what is left for the ruler to ask of such
/// a family, and how it sours them each time.
const DUES: f32 = 0.15;
const TO_THE_CROWN: f32 = 0.5;
const SOURS: f32 = 0.03;
/// Monthly chance that a ruler has something to give, families in a gift, and the most of
/// their people's families they part with.
const GIVES: f64 = 1.0 / 12.0;
const GIFT: usize = 4;
const MOST: f32 = 0.3;
/// Chance that a new ruler of another house takes back what the last one gave, for the most ambitious.
const TAKES_BACK: f32 = 0.5;
const SLIGHTED: f32 = 0.1;
/// Months of food a year that others have to bring in for each grown noble.
pub(crate) const LIVING: f32 = 60.0;
/// Years a new house has to come by it.
const GRACE: u32 = 3;
/// Yearly chance that a noble whom nobody provides for is one no longer, and next to that for the head
/// of a new house, whose name is worth the more the longer it has been heard, by so many years.
const SINKS: f64 = 0.5;
const HEAD: f64 = 0.3;
const HEARD: f64 = 30.0;
/// Share of a living, or months of food in savings, that a head can make do with.
const MAKES_DO: f32 = 0.25;
const SAVED: f32 = 24.0;
/// Years in the seat before a ruler of common birth is taken for a noble.
const SEATED: u32 = 5;
/// Share of the usual regard for blood left to a noble who ploughs.
const PLOUGHS: f32 = 0.75;
/// Food someone of the house has to have over before they see to another, and from how little on that one is seen to.
const OVER: f32 = 8.0;
const LITTLE: f32 = 4.0;

/// A family whose dues a ruler gave to somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fief {
    pub family: SimId,
    pub lord: SimId,
    /// The ruler who gave it, or let it stand.
    pub by: SimId,
}

/// What a household had in a year, in months of food.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    /// Brought by others: rents, dues and what followers give.
    pub paid: f32,
    /// Grown by those they hold.
    pub worked: f32,
    /// Grown with their own hands.
    pub own: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Living {
    pub now: Year,
    pub last: Year,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub granted: u32,
    pub taken_back: u32,
    pub dues: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.manors && gentry::on(world)
}

// ---- What a household lives on ----

fn note(world: &mut World, id: SimId, f: impl FnOnce(&mut Year)) {
    if on(world) {
        f(&mut world.livings.entry(id).or_default().now);
    }
}

/// Somebody else's grain came to `lord`.
pub(crate) fn paid(world: &mut World, lord: SimId, food: f32) {
    note(world, lord, |y| y.paid += food);
}

/// The last year of someone's household.
fn year(world: &World, id: SimId) -> Year {
    let mut sum = Year::default();
    if !world.livings.is_empty() {
        for x in std::iter::once(id).chain(marriage::spouses(world.sim(id))) {
            if let Some(l) = world.livings.get(&x) {
                (sum.paid, sum.worked, sum.own) = (sum.paid + l.last.paid, sum.worked + l.last.worked, sum.own + l.last.own);
            }
        }
    }
    sum
}

/// Food a household can count on from others, so that it needn't grow it.
pub(crate) fn counts_on(world: &World, id: SimId) -> f32 {
    if on(world) { year(world, id).paid.max(0.0) } else { 0.0 }
}

/// Whether a household lives more off others than by its own hands.
pub(crate) fn fed(world: &World, id: SimId) -> bool {
    let y = year(world, id);
    y.paid + y.worked > y.own
}

/// What is left of the regard for a noble's blood.
pub(crate) fn regard(world: &World, id: SimId) -> f32 {
    if !on(world) || fed(world, id) || year(world, id).own <= 0.0 { 1.0 } else { PLOUGHS }
}

/// Whether someone has what it takes to found a house.
pub(crate) fn could_found(world: &World, id: SimId) -> bool {
    let y = year(world, id);
    // Without `privy` whoever has any place of their own will do.
    !on(world) || y.paid + y.worked >= LIVING || if crate::privy::on(world) { has_sat(world, id) } else { provides(world, id) }
}

/// Whether someone has ruled the active tribe for so long that nobody remembers them as one of the common folk.
fn has_sat(world: &World, id: SimId) -> bool {
    world.tribe.chief == Some(id) && world.month >= world.tribe.chief_since + 12 * SEATED
}

/// The yearly chance that one of house `h` whom nobody provides for sinks. The head is the last to go,
/// and doesn't while they have a little.
pub(crate) fn sinks(world: &World, h: usize, id: SimId) -> f64 {
    let house = &world.noble_houses[h];
    if house.head != id || !crate::privy::on(world) {
        return SINKS;
    }
    let (s, y) = (world.sim(id), year(world, id));
    if y.paid + y.worked >= MAKES_DO * LIVING || s.store + s.grain + guilds::purse(world, id) >= SAVED {
        return 0.0;
    }
    SINKS * HEAD / (1.0 + (world.month - house.founded) as f64 / 12.0 / HEARD)
}

/// A household brought in its harvest, so much of it by the hands of those it holds.
pub(crate) fn reaped(world: &mut World, head: SimId, crop: f32, by_others: f32) {
    if !on(world) || crop <= 0.0 {
        return;
    }
    note(world, head, |y| (y.worked, y.own) = (y.worked + crop * by_others, y.own + crop * (1.0 - by_others)));
    let Some(lord) = world.fiefs.iter().find(|f| f.family == head).map(|f| f.lord).filter(|&l| world.sim(l).alive) else { return };
    let s = world.sim_mut(head);
    let (due, seed) = ((DUES * crop).min(s.grain), s.seed);
    s.grain -= due;
    s.grievance += SOURS;
    farm::add_grain(world.sim_mut(lord), due, seed);
    world.stats.manors.dues += due as f64;
    paid(world, lord, due);
}

/// What is left of what a ruler gets of someone.
pub(crate) fn crown(world: &World, id: SimId) -> f32 {
    if world.fiefs.iter().any(|f| f.family == id) { TO_THE_CROWN } else { 1.0 }
}

// ---- Who has how much ----

/// A ruler gives the dues of a few families to someone of a noble house.
pub(crate) fn grant(world: &mut World) {
    if !on(world) || world.tribe.era < Era::Bronze || !gentry::looks_up(world) {
        return;
    }
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    if !world.manors_rng.gen_bool(GIVES) {
        return;
    }
    let taken: BTreeSet<SimId> = world.fiefs.iter().map(|f| f.family).chain(world.leases.iter().map(|l| l.tenant)).collect();
    let members = &world.tribe.members;
    let families: Vec<SimId> = members.iter().copied().filter(|&id| !world.sim(id).fields.is_empty()).collect();
    let given = families.iter().filter(|id| world.fiefs.iter().any(|f| f.family == **id)).count();
    let left = ((MOST * families.len() as f32) as usize).saturating_sub(given).min(GIFT);
    if left == 0 {
        return;
    }
    let c = world.sim(chief);
    let favour = |id: SimId| {
        let s = world.sim(id);
        let kin = if social::close_kin(s, c) { 0.6 } else { 0.0 };
        let serves = if gentry::in_office(world, id) || warbands::war_party(world, id).is_some() || specialists::is_fighter(s) { 0.5 } else { 0.0 };
        let slight = nobility::house_of(world, id).map_or(0.0, |h| h.slight);
        kin + serves + s.t(Trait::Loyalty) / 100.0 + 0.5 * s.rank - slight
    };
    let wants = |id: SimId| {
        let s = world.sim(id);
        let y = year(world, id);
        id != chief && s.alive && s.is_adult() && !s.is_bound(world.month) && nobility::noble(world, id) && y.paid + y.worked < 2.0 * LIVING && !world.fiefs.iter().any(|f| f.lord == id && f.by == chief && y.paid <= 0.0)
    };
    let Some(lord) = members.iter().copied().filter(|&id| wants(id)).max_by(|&a, &b| favour(a).total_cmp(&favour(b)).then(b.cmp(&a))) else { return };
    let free = |id: SimId| {
        let s = world.sim(id);
        id != chief && !taken.contains(&id) && !nobility::noble(world, id) && !s.is_bound(world.month) && !social::close_kin(s, world.sim(lord)) && !marriage::married(s, lord) && !social::close_kin(s, c)
    };
    let mut near: Vec<SimId> = families.into_iter().filter(|&id| free(id)).collect();
    near.sort_by_key(|&id| (!camp::within_reach(world, id, lord), id));
    near.truncate(left);
    if near.is_empty() {
        return;
    }
    let n = near.len();
    world.fiefs.extend(near.into_iter().map(|family| Fief { family, lord, by: chief }));
    let first = world.stats.manors.granted == 0;
    world.stats.manors.granted += n as u32;
    let (tribe, name) = (world.tribe.id, nobility::house_of(world, lord).map_or(String::new(), |h| h.name.clone()));
    let families = if n == 1 { "a family".to_string() } else { format!("{n} families") };
    let text = format!("{} gave {} of the house of {name} what {families} of the {} owed of their harvests", person(chief), person(lord), people(tribe));
    world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 0 }, tribe, text);
}

/// Someone's fields went to their heir, and what is owed of them too.
pub(crate) fn inherited(world: &mut World, dead: SimId, heir: SimId) {
    for f in world.fiefs.iter_mut().filter(|f| f.family == dead) {
        f.family = heir;
    }
}

/// Who comes into a lord's dues: their eldest who is of the house, or else its head.
fn heir(world: &World, lord: SimId) -> Option<SimId> {
    let fit = |id: SimId| world.sim(id).alive && world.sim(id).is_adult() && world.sim(id).bond.is_none() && nobility::noble(world, id);
    let of = world.sim(lord);
    let eldest = of.children.iter().copied().filter(|&c| fit(c)).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)));
    eldest.or(of.partner.filter(|&p| fit(p))).or(of.noble_house.map(|h| world.noble_houses[h as usize].head).filter(|&h| fit(h)))
}

/// Once a month: dues pass on, fall back or are taken back, and once a year the books are closed.
pub(crate) fn upkeep(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut fiefs = std::mem::take(&mut world.fiefs);
    // Each ruler makes up their mind about each lord once.
    let mut minds: BTreeMap<(SimId, SimId), bool> = BTreeMap::new();
    fiefs.retain_mut(|f| {
        if !world.sim(f.lord).alive {
            let Some(h) = heir(world, f.lord) else { return false };
            f.lord = h;
        }
        if world.sim(f.family).fields.is_empty() && let Some(p) = world.sim(f.family).partner.filter(|&p| !world.sim(p).fields.is_empty()) {
            f.family = p;
        }
        let (family, lord) = (world.sim(f.family), world.sim(f.lord));
        if !family.alive || family.fields.is_empty() || family.tribe != lord.tribe || !nobility::noble(world, f.lord) || nobility::noble(world, f.family) || lord.is_bound(world.month) {
            return false;
        }
        let Some(chief) = world.tribe_index(lord.tribe).and_then(|t| world.tribes[t].chief) else { return true };
        if chief == f.by || chief == f.lord {
            return true;
        }
        let c = world.sim(chief);
        let ours = social::close_kin(c, lord) || c.noble_house.is_some() && c.noble_house == lord.noble_house;
        let grabs = if ours { 0.0 } else { TAKES_BACK * c.t(Trait::Ambition) / 100.0 * (1.5 - lord.t(Trait::Loyalty) / 100.0) };
        let back = *minds.entry((chief, f.lord)).or_insert_with(|| world.manors_rng.gen_bool(grabs.clamp(0.0, 1.0) as f64));
        if back {
            world.stats.manors.taken_back += 1;
        }
        f.by = chief;
        !back
    });
    world.fiefs = fiefs;
    for ((_, lord), back) in minds {
        if back && let Some(h) = world.sim(lord).noble_house {
            let house = &mut world.noble_houses[h as usize];
            house.slight = (house.slight + SLIGHTED).min(1.5);
        }
    }
    if world.month.is_multiple_of(12) {
        let mut livings = std::mem::take(&mut world.livings);
        livings.retain(|&id, l| {
            (l.last, l.now) = (l.now, Year::default());
            l.last != Year::default() && world.sim(id).alive
        });
        world.livings = livings;
    }
}

// ---- Who is noble ----

/// Whether someone needn't be provided for: they have a place of their own.
fn provides(world: &World, id: SimId) -> bool {
    gentry::in_office(world, id) || warbands::war_party(world, id).is_some()
}

/// The grown of a house for whom what others bring in doesn't go round.
pub(crate) fn unprovided(world: &World, h: usize) -> Vec<SimId> {
    let house = &world.noble_houses[h];
    if world.month < house.founded + 12 * GRACE {
        return Vec::new();
    }
    let mut grown: Vec<SimId> = house.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).is_adult()).collect();
    let comes = |id: &SimId| world.livings.get(id).map_or(0.0, |l| l.last.paid + l.last.worked);
    let mut left: f32 = grown.iter().map(comes).sum();
    let settled: BTreeSet<SimId> = grown.iter().copied().filter(|&m| provides(world, m)).collect();
    let head = world.sim(house.head);
    // The head, those with a living of their own, and then those nearest the head, the eldest first.
    grown.sort_by(|&a, &b| {
        let key = |id: SimId| (id == house.head, comes(&id) >= LIVING, head.partner == Some(id), head.children.contains(&id), world.sim(id).age);
        key(b).cmp(&key(a)).then(a.cmp(&b))
    });
    grown.retain(|&m| {
        if settled.contains(&m) || world.sim(m).partner.is_some_and(|p| settled.contains(&p)) {
            return false;
        }
        left -= LIVING;
        left < 0.0
    });
    grown
}

/// Those of a house who have plenty see to those of it who have next to nothing.
pub(crate) fn provide(world: &mut World) {
    if !on(world) {
        return;
    }
    let has = |world: &World, id: SimId| world.sim(crate::household::owner(world, id)).store + world.sim(id).grain;
    let nobles: Vec<(u32, SimId)> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).filter_map(|id| nobility::house_of(world, id).map(|h| (h.id, id))).collect();
    for &(h, id) in &nobles {
        if has(world, id) >= LITTLE {
            continue;
        }
        let rich = nobles.iter().filter(|x| x.0 == h && x.1 != id && has(world, x.1) > OVER && world.sim(x.1).grain >= 1.0).map(|x| x.1);
        if let Some(from) = rich.max_by(|&a, &b| has(world, a).total_cmp(&has(world, b)).then(b.cmp(&a))) {
            let seed = world.sim(from).seed;
            world.sim_mut(from).grain -= 1.0;
            farm::add_grain(world.sim_mut(id), 1.0, seed);
            // They count on it from then on, and sow less.
            paid(world, id, 1.0);
            paid(world, from, -1.0);
        }
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.manors;
    let lords: BTreeSet<SimId> = world.fiefs.iter().map(|f| f.lord).collect();
    let nobles: Vec<SimId> = world.population().filter(|s| s.is_adult() && nobility::noble(world, s.id)).map(|s| s.id).collect();
    let fed = nobles.iter().filter(|&&id| fed(world, id)).count();
    format!(
        "Dues: {} families owe a share of their harvests to {} nobles now; rulers gave away those of {} and took back those of {}, and {:.0} food was paid. {fed} of {} grown nobles live off others",
        world.fiefs.len(), lords.len(), t.granted, t.taken_back, t.dues, nobles.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { manors: true, gentry: true, hierarchy: true, farming: true, farming_tribes: 1, founding_tribes: 1, ..Config::bare() };
        let mut w = World::new(cfg, 3);
        w.activate(0);
        let m = w.tribe.members.iter().copied().filter(|&i| w.sim(i).is_adult()).collect();
        (w, m)
    }

    #[test]
    fn a_house_keeps_as_many_nobles_as_others_feed() {
        let (mut w, m) = world();
        let h = nobility::found(&mut w, m[0]) as usize;
        for &id in &m[1..4] {
            if !nobility::noble(&w, id) {
                nobility::join(&mut w, h as u32, id);
            }
        }
        for &id in &w.noble_houses[h].members.clone() {
            w.sim_mut(id).partner = None;
        }
        let grown = w.noble_houses[h].members.iter().filter(|&&i| w.sim(i).is_adult()).count();
        assert!(unprovided(&w, h).is_empty(), "a new house has some years");
        w.month = 12 * GRACE;
        assert_eq!(unprovided(&w, h).len(), grown);
        w.livings.insert(m[0], Living { last: Year { paid: 2.0 * LIVING, ..Year::default() }, ..Living::default() });
        assert_eq!(unprovided(&w, h).len(), grown - 2);
        assert!(!unprovided(&w, h).contains(&m[0]));
    }

    #[test]
    fn a_family_owes_its_lord_until_there_is_none() {
        let (mut w, m) = world();
        let with_land: Vec<SimId> = m.iter().copied().filter(|&i| !w.sim(i).fields.is_empty()).collect();
        let (lord, family) = (with_land[0], with_land[1]);
        nobility::found(&mut w, lord);
        w.fiefs.push(Fief { family, lord, by: lord });
        (w.sim_mut(family).grain, w.sim_mut(lord).grain) = (10.0, 0.0);
        reaped(&mut w, family, 10.0, 0.0);
        assert!((w.sim(lord).grain - 10.0 * DUES).abs() < 1e-4 && (w.livings[&lord].now.paid - 10.0 * DUES).abs() < 1e-4);
        assert!(crown(&w, family) == TO_THE_CROWN && crown(&w, lord) == 1.0);
        let (house, lone) = (w.sim(lord).noble_house.unwrap() as usize, Vec::new());
        w.noble_houses[house].members = vec![lord];
        (w.sim_mut(lord).alive, w.sim_mut(lord).children, w.sim_mut(lord).partner) = (false, lone, None);
        upkeep(&mut w);
        assert!(w.fiefs.is_empty());
    }
}
