//! Farming: households clear plots, sow them once a year, and live off the
//! harvest until the next one.
//!
//! A cleared plot gives up its wild food and yields several times as much in
//! crops. Nobody is told to farm: each year before sowing, a household that
//! knows how weighs what it expects to gather against what it needs, and
//! clears only as much land as it takes to make up the difference. Fields and
//! the grain from them belong to the household that works them.

use crate::food;
use crate::marriage;
use crate::sim::{SimId, ages};
use crate::tech::{self, Tech};
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

/// Plots of one household on one parcel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub cell: usize,
    pub plots: u32,
    /// Months since sowing; none while the field lies bare.
    pub sown: Option<u32>,
    /// How the crop has done so far: 1 at harvest is an average crop, well
    /// tended, on average land.
    pub growth: f32,
}

/// Wild food lost to a cleared plot, as people fed.
pub const WILD_PER_PLOT: f32 = 0.25;
/// Most of a parcel that can be cleared; the rest is too steep, wet or stony.
pub const MAX_CLEARED: f32 = 0.6;
/// People an average plot feeds in an average year, before losses in store.
pub const CROP_PER_PLOT: f32 = 1.0;
/// Good soil matters more to crops than to wild food: yield goes by
/// fertility to this power.
const CROP_FERTILITY: f32 = 1.5;
/// A bad (or good) year moves crops this much more than wild food.
const CROP_WEATHER: f32 = 1.5;
/// Months from sowing to harvest.
const GROWING: u32 = 8;
/// Month of the local year in which fields are sown. The year is fattest
/// around month 3 and leanest around month 9, so the harvest comes in just
/// before the lean season.
const SOWING: u32 = 11;
/// Share of an adult's month a growing plot takes.
const PLOT_LABOUR: f32 = 0.25;
/// Most of a month anyone spends in the fields.
const MAX_FIELD_TIME: f32 = 0.75;
/// Plots a household can clear in a year on top of what it has.
const CLEAR_PER_YEAR: u32 = 2;
/// How much more than its needs a household aims for, against bad years.
const SAFETY: f32 = 1.2;
/// Crops must beat foraging by this much per hour of work to be worth it.
const WORTHWHILE: f32 = 1.1;
/// Monthly chance someone working a household's fields picks up how it is done.
const FIELD_LEARN: f64 = 0.03;
/// Months of grain kept back when rationing until the next harvest.
const RESERVE_MONTHS: u32 = 2;
/// Months of food each adult of a household driven out can carry.
const CARRIED_GRAIN: f32 = 2.0;
/// Share of grain lost each month in a granary, against `spoilage` without.
const GRANARY_SPOILAGE: f32 = 0.01;

/// What a parcel's crops yield relative to an average parcel in an average year.
pub fn crop_yield(fertility: f32, weather: f32) -> f32 {
    fertility.powf(CROP_FERTILITY) * (1.0 + CROP_WEATHER * (weather - 1.0)).max(0.0)
}

/// Food in an average plot's harvest.
fn harvest_per_plot() -> f32 {
    CROP_PER_PLOT * 12.0 * food::FOOD_PER_CAPACITY
}

/// Month of the local year (0 to 11) on a tribe's land; the lean season comes
/// earlier or later from region to region.
fn local_month(world: &World) -> u32 {
    let phase = world.land.mean_phase(&world.tribe.cells).round() as i32;
    (world.month as i32 + phase).rem_euclid(12) as u32
}

/// The adults who work a household's fields: its head first, then any spouses.
/// None for someone who belongs to another's household: a wife or a captive.
fn household(world: &World, id: SimId) -> Option<Vec<SimId>> {
    let s = world.sim(id);
    if !s.alive || !s.is_adult() || s.is_bound(world.month) || (s.is_female() && s.partner.is_some()) {
        return None;
    }
    let mut adults = vec![id];
    adults.extend(marriage::spouses(s).into_iter().filter(|&p| world.sim(p).alive));
    Some(adults)
}

/// Who keeps the grain a sim lives off: themself or a spouse, if either has any.
pub fn grain_keeper(world: &World, id: SimId) -> Option<SimId> {
    std::iter::once(id)
        .chain(marriage::spouses(world.sim(id)))
        .find(|&k| world.sim(k).alive && world.sim(k).grain > 0.0)
}

pub fn same_household(world: &World, a: SimId, b: SimId) -> bool {
    a == b || marriage::spouses(world.sim(a)).contains(&b)
}

/// Count each parcel's cleared plots afresh, after deaths, wars and moves.
pub fn survey(world: &mut World) {
    world.land.plots.fill(0);
    for tribe in &world.tribes {
        for &id in &tribe.members {
            for f in &world.sims[id as usize].fields {
                if world.land.owner[f.cell] == tribe.id {
                    world.land.plots[f.cell] += f.plots;
                }
            }
        }
    }
}

/// A month of farm work in the active tribe: planning and sowing in season,
/// tending what grows, and bringing in the harvest. Runs before the food
/// stage, so time in the fields is time not spent foraging.
pub fn farm_stage(world: &mut World) {
    let local = local_month(world);
    let tribe = world.tribe.id;
    let members = world.tribe.members.clone();
    for &id in &members {
        // Fields left behind on another tribe's land are gone.
        if !world.sim(id).fields.is_empty() {
            let owner = &world.land.owner;
            world.sims[id as usize].fields.retain(|f| owner[f.cell] == tribe);
        }
        world.sim_mut(id).farming = 0.0;
    }
    for &id in &members {
        let Some(adults) = household(world, id) else { continue };
        // A wife's fields and grain are the household's.
        for &p in &adults[1..] {
            let fields = std::mem::take(&mut world.sim_mut(p).fields);
            let grain = std::mem::take(&mut world.sim_mut(p).grain);
            take_over(world, id, fields, grain);
        }
        if (local == SOWING || local == (SOWING + 1) % 12) && world.sim(id).fields.iter().all(|f| f.sown.is_none()) {
            ask_a_farmer(world, &adults, &members);
            plan(world, &adults);
        }
        work(world, &adults);
    }
}

/// Add fields and grain to someone's own.
fn take_over(world: &mut World, id: SimId, fields: Vec<Field>, grain: f32) {
    let s = world.sim_mut(id);
    s.grain += grain;
    s.fields.extend(fields);
}

/// Before sowing, a household that is short of food and doesn't know how to
/// farm asks someone in the tribe who works fields, if anyone does. Whether
/// they are shown depends on the farmer, as with any teaching.
fn ask_a_farmer(world: &mut World, adults: &[SimId], members: &[SimId]) {
    let head = adults[0];
    let (need, wild) = needs_and_foraging(world, adults);
    if knows_how(world, adults) || !tech::can_learn(world.sim(head).knows, Tech::Cultivation) || wild >= SAFETY * need {
        return;
    }
    let farmers: Vec<SimId> = members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive && !s.fields.is_empty() && tech::knows(s.knows, Tech::Cultivation)
        })
        .collect();
    if let Some(&farmer) = farmers.choose(&mut world.rng) {
        tech::show(world, farmer, head, Tech::Cultivation);
    }
}

fn knows_how(world: &World, adults: &[SimId]) -> bool {
    adults.iter().any(|&a| tech::knows(world.sim(a).knows, Tech::Cultivation))
}

/// The head's children who still live off the household.
fn young<'a>(world: &'a World, head: SimId) -> impl Iterator<Item = SimId> + 'a {
    world.sim(head).children.iter().copied().filter(|&c| {
        let c = world.sim(c);
        c.alive && c.is_born() && !c.is_adult()
    })
}

/// Food a household needs in a year, and what its foraging lately brings in.
fn needs_and_foraging(world: &World, adults: &[SimId]) -> (f32, f32) {
    adults.iter().copied().chain(young(world, adults[0])).fold((0.0, 0.0), |(need, wild), id| {
        (need + 12.0 * food::need(world, id), wild + 12.0 * world.sim(id).foraged)
    })
}

/// Decide how much to farm this year, then clear or give up land and sow.
fn plan(world: &mut World, adults: &[SimId]) {
    let head = adults[0];
    let held: u32 = world.sim(head).fields.iter().map(|f| f.plots).sum();
    let wanted = wanted_plots(world, adults);
    if wanted < held {
        abandon(world, head, held - wanted);
    } else {
        clear(world, head, (wanted - held).min(CLEAR_PER_YEAR));
    }
    let fields = &mut world.sim_mut(head).fields;
    for f in fields.iter_mut() {
        f.sown = Some(0);
        f.growth = 0.0;
    }
    if !fields.is_empty() && world.stats.first_farm.is_none() {
        world.stats.first_farm = Some((world.month / 12, world.tribe.name.clone()));
    }
}

/// Plots a household wants: enough to cover what it needs beyond what it
/// expects to gather, if the work brings in more than foraging would, and no
/// more than its adults can tend.
fn wanted_plots(world: &World, adults: &[SimId]) -> u32 {
    if !knows_how(world, adults) {
        return 0;
    }
    let head = world.sim(adults[0]);
    let (need, wild) = needs_and_foraging(world, adults);
    // Land they already work, or else the best they could clear.
    let land = &world.land;
    let cell = head.fields.iter().map(|f| f.cell).chain(best_open(world)).max_by(|&a, &b| land.fertility[a].total_cmp(&land.fertility[b]));
    let Some(cell) = cell else { return 0 };
    let lost = grain_spoilage(world, adults) * 6.0;
    let crop = harvest_per_plot() * crop_yield(land.fertility[cell], 1.0) * (1.0 - lost).max(0.0);
    let per_month = adults.iter().map(|&a| world.sim(a).foraged).sum::<f32>() / adults.len() as f32;
    let forgone = PLOT_LABOUR * GROWING as f32 * per_month;
    if crop <= forgone * WORTHWHILE {
        return 0;
    }
    let short = SAFETY * need - wild;
    let hands: f32 = adults.iter().map(|&a| world.sim(a).labour).sum();
    let most = (hands * MAX_FIELD_TIME / PLOT_LABOUR).floor();
    (short / (crop - forgone)).ceil().clamp(0.0, most) as u32
}

/// The most fertile parcel of the tribe with land left to clear.
fn best_open(world: &World) -> Option<usize> {
    let land = &world.land;
    world.tribe.cells.iter().copied().filter(|&c| land.room(c) > 0).max_by(|&a, &b| land.fertility[a].total_cmp(&land.fertility[b]))
}

/// Clear new plots, on the best land left in the tribe's range.
fn clear(world: &mut World, id: SimId, mut plots: u32) {
    while plots > 0 {
        let Some(cell) = best_open(world) else { return };
        let n = plots.min(world.land.room(cell));
        world.land.plots[cell] += n;
        world.stats.plots_cleared += n;
        plots -= n;
        let fields = &mut world.sim_mut(id).fields;
        match fields.iter_mut().find(|f| f.cell == cell) {
            Some(f) => f.plots += n,
            None => fields.push(Field { cell, plots: n, sown: None, growth: 0.0 }),
        }
    }
}

/// Let plots go back to the wild, the poorest first.
fn abandon(world: &mut World, id: SimId, mut plots: u32) {
    let mut fields = std::mem::take(&mut world.sim_mut(id).fields);
    fields.sort_by(|a, b| world.land.fertility[b.cell].total_cmp(&world.land.fertility[a.cell]));
    while plots > 0 {
        let Some(f) = fields.last_mut() else { break };
        let n = plots.min(f.plots);
        f.plots -= n;
        plots -= n;
        world.land.plots[f.cell] = world.land.plots[f.cell].saturating_sub(n);
        if f.plots == 0 {
            fields.pop();
        }
    }
    world.sim_mut(id).fields = fields;
}

/// Tend the household's growing crops for a month, and harvest what is ripe.
/// Hands taken up by a baby or tinkering do less; a neglected crop yields less.
fn work(world: &mut World, adults: &[SimId]) {
    let head = adults[0];
    let growing: u32 = world.sim(head).fields.iter().filter(|f| f.sown.is_some()).map(|f| f.plots).sum();
    if growing == 0 {
        return;
    }
    let hands: f32 = adults.iter().map(|&a| world.sim(a).spare_time()).sum();
    let asked = growing as f32 * PLOT_LABOUR;
    let time = (asked / hands.max(0.01)).min(MAX_FIELD_TIME);
    for &a in adults {
        world.sim_mut(a).farming = time;
    }
    learn_by_doing(world, adults);
    let care = (time * hands / asked).min(1.0);
    let land = &world.land;
    let mut crop = 0.0;
    for f in &mut world.sims[head as usize].fields {
        let Some(age) = f.sown else { continue };
        f.growth += care * crop_yield(land.fertility[f.cell], land.weather[f.cell]) / GROWING as f32;
        if age + 1 == GROWING {
            crop += f.plots as f32 * harvest_per_plot() * f.growth;
            f.sown = None;
        } else {
            f.sown = Some(age + 1);
        }
    }
    world.sim_mut(head).grain += crop;
    world.stats.crops += crop as f64;
}

/// Spouses, and children old enough to help, pick up what the household knows
/// of farming by working alongside.
fn learn_by_doing(world: &mut World, adults: &[SimId]) {
    let helpers: Vec<SimId> =
        adults.iter().copied().chain(young(world, adults[0]).filter(|&c| world.sim(c).age >= ages::FORAGING)).collect();
    for t in [Tech::Cultivation, Tech::Granary] {
        if !adults.iter().any(|&a| tech::knows(world.sim(a).knows, t)) {
            continue;
        }
        for &id in &helpers {
            if tech::can_learn(world.sim(id).knows, t) && world.rng.gen_bool(FIELD_LEARN) {
                world.sim_mut(id).knows |= tech::with(&[t]);
                world.stats.field_learned += 1;
            }
        }
    }
}

/// Share of a household's grain lost each month: little if one of them knows
/// how to build a granary.
fn grain_spoilage(world: &World, adults: &[SimId]) -> f32 {
    if adults.iter().any(|&a| tech::knows(world.sim(a).knows, Tech::Granary)) {
        GRANARY_SPOILAGE.min(world.cfg.spoilage)
    } else {
        world.cfg.spoilage
    }
}

/// This month's ration from each member's own grain, spread evenly until the
/// next harvest with a little kept back. It joins what they gathered, so it is
/// shared, taxed and stored by the same rules. What is left spoils.
pub fn rations(world: &mut World, members: &[SimId]) -> Vec<f32> {
    let months = 1 + (SOWING + GROWING - 1 - local_month(world)) % 12 + RESERVE_MONTHS;
    members
        .iter()
        .map(|&id| {
            if world.sim(id).grain <= 0.0 {
                return 0.0;
            }
            let mut adults = marriage::spouses(world.sim(id));
            adults.push(id);
            let keeps = 1.0 - grain_spoilage(world, &adults);
            let s = world.sim_mut(id);
            let ration = s.grain / months as f32;
            s.grain = (s.grain - ration) * keeps;
            ration
        })
        .collect()
}

/// A dead farmer's fields and grain stay with their household: the partner, if
/// there are children still to raise, else the eldest adult child, the partner
/// or the patron. With nobody to take them the land goes back to the wild.
pub fn inherit(world: &mut World, dead: SimId) {
    let fields = std::mem::take(&mut world.sim_mut(dead).fields);
    let grain = std::mem::take(&mut world.sim_mut(dead).grain);
    if fields.is_empty() && grain <= 0.0 {
        return;
    }
    let staying = world.tribe.members.clone();
    if let Some(heir) = heir(world, dead, &staying) {
        world.stats.plots_inherited += fields.iter().map(|f| f.plots).sum::<u32>();
        take_over(world, heir, fields, grain);
    }
}

/// Who takes over someone's fields, among `staying`.
fn heir(world: &World, id: SimId, staying: &[SimId]) -> Option<SimId> {
    let here = |id: SimId| world.sim(id).alive && world.sim(id).is_adult() && staying.contains(&id);
    let d = world.sim(id);
    let partner = marriage::spouses(d).into_iter().find(|&p| here(p));
    let raising = d.children.iter().any(|&c| world.sim(c).alive && !world.sim(c).is_adult());
    let eldest = d.children.iter().copied().filter(|&c| here(c)).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)));
    partner.filter(|_| raising).or(eldest).or(partner).or(d.patron.filter(|&p| here(p)))
}

/// A household driven out of tribe `t` leaves its fields to whoever would
/// inherit them and still lives there. It takes along the grain its adults can
/// carry and leaves the rest with the fields.
pub fn leave_behind(world: &mut World, t: usize, household: &[SimId]) {
    let staying: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|m| !household.contains(m)).collect();
    let mut carried = household.iter().filter(|&&id| world.sim(id).is_adult()).count() as f32 * CARRIED_GRAIN;
    for &id in household {
        let s = world.sim_mut(id);
        let fields = std::mem::take(&mut s.fields);
        let taken = s.grain.min(carried);
        let left = s.grain - taken;
        s.grain = taken;
        carried -= taken;
        if (!fields.is_empty() || left > 0.0)
            && let Some(heir) = heir(world, id, &staying)
        {
            take_over(world, heir, fields, left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::sim::Sex;
    use crate::world::Config;

    /// A tribe of unmarried farmers in the sowing month, short of wild food.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 300.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 4,
            years: 0,
            election: ElectionMethod::Tournament,
            forced_policy: None,
            challenges: false,
            crime: false,
            mutation_rate: 0.01,
            spoilage: 0.05,
            farming: true,
        };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        while local_month(&w) != SOWING {
            w.month += 1;
        }
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
            w.sim_mut(id).foraged = 0.5;
        }
        (w, m)
    }

    fn plots(w: &World, id: SimId) -> u32 {
        w.sim(id).fields.iter().map(|f| f.plots).sum()
    }

    #[test]
    fn only_hungry_households_who_know_how_take_up_farming() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).knows = 0;
        w.sim_mut(m[2]).foraged = 5.0;
        farm_stage(&mut w);
        assert!(plots(&w, m[0]) > 0);
        assert_eq!(plots(&w, m[1]), 0, "does not know how");
        assert_eq!(plots(&w, m[2]), 0, "gathers plenty");
        assert!(w.sim(m[0]).farming > 0.0 && w.sim(m[2]).farming == 0.0);
        let spent = w.sim(m[0]).effort(0.0);
        w.sim_mut(m[0]).farming = 0.0;
        assert!(spent < w.sim(m[0]).effort(0.0), "time in the fields is not spent foraging");
    }

    #[test]
    fn a_season_of_work_brings_one_harvest_that_lasts_the_year() {
        let (mut w, m) = world();
        for month in 0..GROWING {
            assert_eq!(w.sim(m[0]).grain, 0.0, "nothing to eat after {month} months");
            farm_stage(&mut w);
            w.month += 1;
        }
        let grain = w.sim(m[0]).grain;
        assert!(grain > 3.0, "harvest {grain}");
        w.month -= 1;
        let mut eaten = Vec::new();
        for _ in 0..11 {
            w.month += 1;
            eaten.push(rations(&mut w, &m)[0]);
        }
        assert!(eaten.iter().all(|&r| r > 0.0));
        assert!(w.sim(m[0]).grain > 0.0, "some is kept back");
        assert!(eaten.iter().sum::<f32>() < grain);
    }

    #[test]
    fn clearing_trades_wild_food_for_more_crops_and_has_a_limit() {
        let (mut w, m) = world();
        let cells = w.tribe.cells.clone();
        let (wild, all) = (w.land.wild_capacity(&cells), w.land.capacity_of(&cells));
        assert_eq!(wild, all);
        clear(&mut w, m[0], 10_000);
        assert!(w.land.wild_capacity(&cells) < 0.45 * wild);
        assert!(w.land.capacity_of(&cells) > 1.5 * all);
        assert!(cells.iter().all(|&c| w.land.room(c) == 0));
        let held = plots(&w, m[0]);
        clear(&mut w, m[1], 1);
        assert_eq!(plots(&w, m[1]), 0, "no land left");
        abandon(&mut w, m[0], held);
        assert_eq!(w.land.wild_capacity(&cells), wild);
        assert!(w.sim(m[0]).fields.is_empty());
    }

    #[test]
    fn fields_stay_in_the_household_and_are_lost_with_the_land() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).sex = Sex::Male;
        w.sim_mut(m[1]).sex = Sex::Female;
        marriage::marry(&mut w, m[0], m[1]);
        clear(&mut w, m[1], 2);
        w.sim_mut(m[1]).grain = 4.0;
        w.month += 3;
        farm_stage(&mut w);
        assert_eq!((plots(&w, m[0]), plots(&w, m[1])), (2, 0), "a couple farms together");
        w.sim_mut(m[2]).mother = Some(m[1]);
        w.sim_mut(m[0]).children = vec![m[2]];
        w.sim_mut(m[0]).alive = false;
        inherit(&mut w, m[0]);
        assert_eq!((plots(&w, m[2]), w.sim(m[2]).grain), (2, 4.0), "the grown child inherits");
        let cell = w.sim(m[2]).fields[0].cell;
        w.land.owner[cell] = 99;
        farm_stage(&mut w);
        assert_eq!(plots(&w, m[2]), 0);
    }

    #[test]
    fn knowledge_spreads_through_the_household_and_to_the_hungry_who_ask() {
        let (mut w, m) = world();
        let farmer = m[0];
        let genome = w.sim(farmer).genome.clone();
        let child = w.add_sim(genome, Some(farmer), None, ages::FORAGING);
        w.tribe.members.push(child);
        w.sim_mut(farmer).children = vec![child];
        for id in [child, m[1], m[2], m[3]] {
            w.sim_mut(id).knows = tech::with(&[Tech::GrindingStone]);
        }
        w.sim_mut(m[2]).foraged = 5.0;
        w.sim_mut(m[3]).knows = 0;
        w.sim_mut(farmer).traits.set(crate::genes::Trait::Generosity, 100.0);
        w.sim_mut(farmer).traits.set(crate::genes::Trait::KinPreference, 0.0);
        clear(&mut w, farmer, 1);
        for _ in 0..200 {
            learn_by_doing(&mut w, &[farmer]);
            for id in [m[1], m[2], m[3]] {
                ask_a_farmer(&mut w, &[id], &m);
            }
        }
        let knows = |id: SimId| tech::knows(w.sim(id).knows, Tech::Cultivation);
        assert!(knows(child), "the child learns by helping");
        assert!(knows(m[1]), "a hungry neighbour asks");
        assert!(!knows(m[2]), "someone who gathers plenty doesn't");
        assert!(!knows(m[3]), "no use without the grinding stone");
    }

    #[test]
    fn granaries_keep_grain_and_dry_years_hurt_crops_more_than_wild_food() {
        let (mut w, m) = world();
        for &id in &m[..2] {
            w.sim_mut(id).grain = 10.0;
        }
        w.sim_mut(m[1]).knows |= tech::with(&[Tech::Granary]);
        rations(&mut w, &m);
        assert!(w.sim(m[1]).grain > w.sim(m[0]).grain);
        assert_eq!(crop_yield(1.0, 1.0), 1.0);
        assert!(crop_yield(1.0, 0.7) < 0.7);
    }

    #[test]
    fn exiles_leave_their_fields_and_most_grain_to_kin() {
        let (mut w, m) = world();
        clear(&mut w, m[0], 2);
        w.sim_mut(m[0]).grain = 5.0;
        w.sim_mut(m[0]).patron = Some(m[1]);
        w.activate(0);
        leave_behind(&mut w, 0, &[m[0]]);
        assert_eq!((plots(&w, m[0]), w.sim(m[0]).grain), (0, CARRIED_GRAIN));
        assert_eq!((plots(&w, m[1]), w.sim(m[1]).grain), (2, 5.0 - CARRIED_GRAIN), "their patron, for want of kin");
        w.sim_mut(m[2]).children = vec![m[3]];
        clear_for(&mut w, m[2]);
        leave_behind(&mut w, 0, &[m[2]]);
        assert_eq!((plots(&w, m[2]), plots(&w, m[3])), (0, 1), "a grown child who stays");
    }

    fn clear_for(w: &mut World, id: SimId) {
        w.activate(0);
        clear(w, id, 1);
        w.activate(0);
    }
}
