//! Farming: households clear plots, sow them once a year, and live off the
//! harvest until the next one.
//!
//! A cleared plot gives up its wild food and yields several times as much in
//! crops. Nobody is told to farm: each year before sowing, a household that
//! knows how weighs what a plot would bring against the food its time in the
//! fields would cost, and if it comes out ahead, works toward growing all it
//! needs. Land once cleared is kept for as long as farming it pays.
//! Fields and the grain from them belong to the household that works them.
//!
//! Part of each harvest has to be sown again. The first farmers gather the
//! seed of wild plants, which yields little; every harvest from saved seed is
//! a little better, and good seed passes on with grain or as a gift. A
//! household keeps some back even in years it doesn't sow, and children take a
//! share when they set up house. Whoever starves, is robbed of it all or loses
//! their grain starts over.

use crate::nomads;
use crate::pantheon;
use crate::better_farming;
use crate::earthworks;
use crate::disasters;
use crate::pits;
use crate::crops::{self, Crop};
use crate::bondage;
use crate::maths::Maths;
use crate::skills;
use crate::diet;
use crate::camp;
use crate::food;
use crate::herds;
use crate::land::{Land, Terrain};
use crate::marriage;
use crate::mining;
use crate::physique;
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::tech::{self, Artifact, Tech};
use crate::tools;
use crate::urban;
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use rand::seq::SliceRandom;

/// Plots of one household on one parcel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub cell: usize,
    /// What it is sown with, or was last (see `crops`).
    pub kind: Crop,
    pub plots: u32,
    /// Months since sowing; none while the field lies bare.
    pub sown: Option<u32>,
    /// How the crop has done so far: 1 at harvest is an average crop, well
    /// tended, on average land.
    pub growth: f32,
    /// Quality of the seed it was last sown with: people an average plot feeds.
    pub seed: f32,
    /// Share of the field there was seed enough to sow.
    pub density: f32,
    /// How far dung has built up its soil, 0 to 1.
    pub manure: f32,
    /// Condition of its soil, from 0 worn out to 1 fresh, if that counts.
    pub soil: Option<f32>,
    /// Whether the tribe's records say whose it is (see `writing`).
    pub titled: bool,
    /// Sowing seasons in a row it has been left bare, where anyone keeps count.
    pub fallow: u8,
    /// The second month of sowing, if enemies kept the household off this field.
    pub sow_again: Option<u32>,
}

/// Old fields on a parcel, going back to the wild.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resting {
    pub plots: u32,
    pub soil: f32,
    pub months: u32,
}

impl Field {
    /// What it yields next to a field in usual condition.
    pub fn richness(&self) -> f32 {
        self.soil.map_or(1.0 + MANURE * self.manure, condition)
    }

    /// Whether animals dung it to speak of.
    pub fn dunged(&self) -> bool {
        self.manure > 0.25
    }

    /// People it would feed on average land in an average year, as last sown.
    /// One left fallow feeds nobody.
    pub fn worth(&self) -> f32 {
        if self.fallow > 0 { 0.0 } else { self.plots as f32 * self.seed * self.density * self.richness() }
    }

    /// Whether two pieces on one parcel are the same but for their size.
    pub(crate) fn matches(&self, other: &Field) -> bool {
        Field { plots: other.plots, ..*self } == *other
    }
}

/// Wild food lost to a cleared plot, as people fed.
pub const WILD_PER_PLOT: f32 = 0.25;
/// Most of a parcel that can be cleared; the rest is too steep, wet or stony.
pub const MAX_CLEARED: f32 = 0.6;
/// People an average plot feeds in an average year, before seed and losses in
/// store: sown with wild seed, and with the best seed generations can breed.
pub const WILD_SEED: f32 = 0.3;
const BEST_SEED: f32 = 1.2;
/// Share of the way to the best seed that each harvest from saved seed goes.
const IMPROVEMENT: f32 = 0.015;
/// Food it takes to sow a plot.
const SEED_PER_PLOT: f32 = 0.8;
/// Food debt from which a household eats its seed.
const EAT_SEED: f32 = 1.0;
/// Seed a household keeps back when it has no crop in the ground, and passes to
/// a child setting up house: enough to start farming again.
const SEED_STOCK: f32 = CLEAR_PER_YEAR as f32 * SEED_PER_PLOT;
/// Seed got from someone else makes up this much of the next sowing.
const GIFT_SHARE: f32 = 0.5;
/// Good soil matters more to crops than to wild food: yield goes by
/// fertility to this power.
pub(crate) const CROP_FERTILITY: f32 = 1.5;
/// A bad (or good) year moves crops this much more than wild food.
pub(crate) const CROP_WEATHER: f32 = 1.5;
/// How much more fresh soil yields than soil worn out, and the condition in
/// which it yields what fields did before soil counted.
const SOIL: f32 = 0.8;
pub(crate) const USUAL_SOIL: f32 = 0.6;
/// Share of what is left in the soil that a crop takes out, and share of what
/// is missing that comes back in a month of rest.
const CROPPING: f32 = 0.2;
const REST: f32 = 0.1 / 12.0;
/// Condition in which plenty of dung keeps a field that is cropped every year.
const DUNGED: f32 = 0.8;
/// Share of its condition that soil keeps without dung over the next four crops,
/// on average: households look that far ahead.
const LASTING: f32 = 0.74;
/// How much better a plot elsewhere must be to move to it.
const BETTER: f32 = 1.2;
/// Months for an old field to grow as much wild food as the land around it.
const OVERGROWN: f32 = 60.0;
/// How much more well dunged soil yields where soil doesn't wear out.
const MANURE: f32 = 0.5;
/// Share of the way there that a field's soil goes each month, up or down.
const DUNGING: f32 = 1.0 / 12.0;
/// Months from sowing to harvest.
pub(crate) const GROWING: u32 = 8;
/// Month of the local year in which fields are sown. The year is fattest
/// around month 3 and leanest around month 9, so the harvest comes in just
/// before the lean season.
pub(crate) const SOWING: u32 = 11;
/// Share of an adult's month a growing plot takes.
const PLOT_LABOUR: f32 = 0.25;
/// The same with a plow, and cattle to draw it.
const PLOWED_LABOUR: f32 = 0.15;
/// How much more crops yield on a riverbank than on the same ground elsewhere, and
/// how good a desert is for them once it is watered.
const RIVERBANK: f32 = 1.45;
const OASIS: f32 = 0.85;
/// Share of the usual labour that is left with a water mill in the camp, which
/// spares a household the threshing and grinding, and how much more grain it gets
/// out of a harvest.
const MILLED_LABOUR: f32 = 0.75;
const MILLED_GRAIN: f32 = 1.2;
/// What irrigation leaves of the harm a dry year does, and how much more it and
/// a calendar to sow by each bring in any year.
const DROUGHT_LEFT: f32 = 0.4;
const IRRIGATED: f32 = 1.1;
const WELL_TIMED: f32 = 1.1;
/// Most of a month anyone spends in the fields.
const MAX_FIELD_TIME: f32 = 0.75;
/// Plots a household can clear in a year on top of what it has.
const CLEAR_PER_YEAR: u32 = 2;
/// How many more they clear with iron tools.
const IRON_CLEARS: u32 = 1;
/// How much more than its needs a household aims for, against bad years.
const SAFETY: f32 = 1.2;
/// Crops must beat foraging by this much per hour of work to be worth it.
const WORTHWHILE: f32 = 1.1;
/// Farmers someone who would like to farm asks to be shown how, each month of sowing.
const ASKED: usize = 3;
/// Monthly chance someone working a household's fields picks up how it is done.
const FIELD_LEARN: f64 = 0.03;
/// Months of grain kept back when rationing until the next harvest.
const RESERVE_MONTHS: u32 = 2;
/// Months of food each adult of a household driven out can carry.
const CARRIED_GRAIN: f32 = 2.0;
/// Seasons in a row for which a field with a title may lie bare before it goes
/// back to the wild. One without goes at once.
const FALLOW_KEPT: u8 = 1;
/// Share of grain lost each month in a granary, against `spoilage` without.
pub(crate) const GRANARY_SPOILAGE: f32 = 0.01;
/// What each founder of a tribe that arrives farming has: plots, the soil in
/// them, seed that generations of sowing have made better than wild, practice,
/// and grain to eat until the harvest. Seed for bare fields comes on top.
const FOUNDING_PLOTS: u32 = 2;
const FOUNDING_SOIL: f32 = 0.8;
pub(crate) const FOUNDING_SEED: f32 = 0.85;
const FOUNDING_SKILL: f32 = 0.5;
const FOUNDING_GRAIN: f32 = 6.0;

/// What soil in this condition yields next to usual.
fn condition(soil: f32) -> f32 {
    1.0 + SOIL * (soil - USUAL_SOIL)
}

/// Mean condition of the soil of some fields, by plots.
pub fn soil_of<'a>(fields: impl Iterator<Item = &'a Field>) -> f32 {
    let (sum, plots) = fields.fold((0.0, 0), |(s, n), f| (s + f.plots as f32 * f.soil.unwrap_or(USUAL_SOIL), n + f.plots));
    sum / plots.max(1) as f32
}

/// Plots' worth of wild food that old fields still lack.
pub fn overgrown(resting: &[Resting]) -> f32 {
    resting.iter().map(|r| r.plots as f32 * (1.0 - r.months as f32 / OVERGROWN).max(0.0)).sum()
}

/// Plots on a parcel go back to the wild.
pub fn lay_down(land: &mut Land, cell: usize, plots: u32, soil: Option<f32>) {
    let Some(soil) = soil.filter(|_| plots > 0) else { return };
    land.resting.change(cell, |resting| match resting.iter_mut().find(|r| r.months == 0 && (r.soil - soil).abs() < 0.05) {
        Some(r) => {
            r.soil = (r.plots as f32 * r.soil + plots as f32 * soil) / (r.plots + plots) as f32;
            r.plots += plots;
        }
        None => resting.push(Resting { plots, soil, months: 0 }),
    });
}

/// The best ground left to clear on a parcel: how many plots, their soil, and
/// which old field they are, if any.
fn ground(land: &Land, cell: usize) -> (u32, f32, Option<usize>) {
    let room = land.room(cell);
    let old: u32 = land.resting[cell].iter().map(|r| r.plots).sum();
    if room > old {
        return (room - old, 1.0, None);
    }
    let best = (0..land.resting[cell].len()).max_by(|&a, &b| land.resting[cell][a].soil.total_cmp(&land.resting[cell][b].soil));
    best.map_or((room, 1.0, None), |i| (room.min(land.resting[cell][i].plots), land.resting[cell][i].soil, Some(i)))
}

/// What a parcel's fertility does for its crops (see `land::Fertility`).
pub fn fertile(fertility: f32) -> f32 {
    fertility.to_the(CROP_FERTILITY)
}

/// How much better or worse crops do on each kind of ground than its fertility
/// says: best by a `river`, which waters and renews its banks. Those in a desert
/// are as good as any but the plains'.
pub fn tillage(terrain: Terrain, river: bool) -> f32 {
    let dry = match terrain {
        Terrain::Desert if river => OASIS,
        Terrain::Plains => 1.15,
        Terrain::Forest => 0.85,
        Terrain::Hills => 0.75,
        Terrain::Desert => 0.25,
        Terrain::Mountain => 0.2,
        Terrain::Sea => 0.0,
    };
    if river { RIVERBANK * dry } else { dry }
}

/// What a parcel's crops yield relative to an average parcel in an average year.
pub fn crop_yield(land: &Land, cell: usize, weather: f32) -> f32 {
    land.fertility.crops(cell) * (1.0 + CROP_WEATHER * (weather - 1.0)).max(0.0)
}

/// The same for a household, by what it knows: irrigated fields yield more and
/// suffer less in a dry year, and a calendar tells when to sow (kept by one of
/// its own, or by whoever does in the tribe: see `tech::guided`). Metal tools make
/// something of heavy ground.
pub(crate) fn crop_yield_for(world: &World, adults: &[SimId]) -> impl Fn(&Land, usize, f32) -> f32 + use<> {
    // Where water has to be led to the fields, knowing how is not enough.
    let irrigates = !earthworks::on(world) && tech::any_masters(world, adults, Tech::Irrigation);
    let timed = tech::guided(world, adults, Tech::Calendar);
    let edge = tools::at_hand(world, adults[0]);
    let heavy = better_farming::heavy_plow(world, adults);
    let saves = world.cfg.irrigated_drought;
    move |land, cell, weather| {
        let mut yielded = if irrigates {
            // Ditches bring less, the lower rivers run.
            let left = DROUGHT_LEFT + (1.0 - DROUGHT_LEFT) * disasters::unwatered(land, cell);
            let felt = if weather < 1.0 { 1.0 + left * (weather - 1.0) } else { weather };
            IRRIGATED * crop_yield(land, cell, felt)
        } else if saves && 1.0 + CROP_WEATHER * (weather - 1.0) <= 0.0 {
            let (felt, better) = earthworks::felt(land, cell, weather);
            crop_yield(land, cell, felt) * better * crate::scars::salted(land, cell)
        } else {
            crop_yield(land, cell, weather) * earthworks::helps(land, cell, weather) * crate::scars::salted(land, cell)
        };
        if timed {
            yielded *= WELL_TIMED;
        }
        yielded * edge.on_ground(land.terrain[cell]) * better_farming::turned_over(land, cell, heavy)
    }
}

/// Share of an adult's month a growing plot takes a household.
pub(crate) fn plot_labour(world: &World, adults: &[SimId]) -> f32 {
    let team = || adults.iter().any(|&a| world.sim(a).herd[herds::CATTLE] >= 1.0);
    let by_hand = if tech::any_masters(world, adults, Tech::Plow) && team() { PLOWED_LABOUR * better_farming::effort(world, adults) } else { PLOT_LABOUR };
    if at_mill(world, adults) { MILLED_LABOUR * by_hand } else { by_hand }
}

/// Whether a household camps by a working water mill.
fn at_mill(world: &World, adults: &[SimId]) -> bool {
    adults.first().is_some_and(|&a| urban::mill_runs(world, world.sim(a).camp))
}

/// How much more grain a household gets out of its harvest for a mill.
fn milled(world: &World, adults: &[SimId]) -> f32 {
    if at_mill(world, adults) { MILLED_GRAIN } else { 1.0 }
}

/// Plots a household can clear in a year, with those it holds to help, and with
/// iron axes if it has a smith to go to (see `tech::guided`), or whatever axes it
/// does have where they are made of metal (see `tools`).
fn clears(world: &World, adults: &[SimId]) -> u32 {
    let own = if tools::on(world) { CLEAR_PER_YEAR + tools::at_hand(world, adults[0]).clears } else if tech::guided(world, adults, Tech::Ironworking) { CLEAR_PER_YEAR + IRON_CLEARS } else { CLEAR_PER_YEAR };
    own + better_farming::clears(world, adults) + bondage::workers(world, adults[0]).len() as u32 / 2
}

/// Food in a harvest from an average plot, sown with seed of this quality.
pub(crate) fn harvest_per_plot(seed: f32) -> f32 {
    seed * 12.0 * food::FOOD_PER_CAPACITY
}

/// Quality of the seed someone could sow: their own grain, or else wild.
pub(crate) fn grain_seed(s: &Sim) -> f32 {
    if s.grain > 0.0 { s.seed.max(WILD_SEED) } else { WILD_SEED }
}


/// Whether someone's grain includes seed that is worth keeping apart: better
/// than wild, and enough of it to matter.
fn holds_seed(s: &Sim) -> bool {
    s.grain >= 0.5 * SEED_PER_PLOT && s.seed > WILD_SEED + 1e-3
}

/// Whether a household has good seed and knows what to do with it.
pub fn keeps_seed(world: &World, adults: &[SimId]) -> bool {
    knows_how(world, adults) && adults.iter().any(|&a| holds_seed(world.sim(a)))
}

/// Month of the local year (0 to 11) on a tribe's land; the lean season comes
/// earlier or later from region to region.
pub fn local_month(world: &World) -> u32 {
    let phase = world.land.mean_phase(&world.tribe.cells).round() as i32;
    (world.month as i32 + phase).rem_euclid(12) as u32
}

/// Whether the harvest is in on some land and it isn't yet time to sow again.
pub(crate) fn rests(world: &World, cells: &[usize]) -> bool {
    let known: Vec<usize> = cells.iter().copied().filter(|&c| c != crate::camp::NO_CAMP).collect();
    let phase = if known.is_empty() { 0 } else { world.land.mean_phase(&known).round() as i32 };
    let local = (world.month as i32 + phase).rem_euclid(12) as u32;
    ((SOWING + GROWING) % 12..SOWING).contains(&local)
}

/// Whether the active tribe brought its harvest in less than so many months ago.
pub(crate) fn after_harvest(world: &World, months: u32) -> bool {
    (local_month(world) + 24 - SOWING - GROWING) % 12 < months
}

/// Whether the active tribe sows this month or next.
pub(crate) fn sowing_near(world: &World) -> bool {
    (SOWING + 12 - local_month(world)) % 12 <= 1
}

/// Months since a crop now in the ground was sown, going by the local month;
/// none between harvest and sowing, or when it is sown this very month.
fn standing_since(local: u32) -> Option<u32> {
    Some((local + 12 - SOWING) % 12).filter(|age| (1..GROWING).contains(age))
}

/// Founding tribe `t` arrives as farmers of long standing: camped on its best
/// parcel (at a real place, on its seat there) among cleared fields, with the know-how, good seed, and enough grain
/// to last until the harvest. In the growing season the crop is in the ground
/// already, as far along as it would be. From then on they farm or not as
/// anyone does. Draws no random numbers.
pub fn start_farming(world: &mut World, t: usize) {
    // Paleolithic foundations plus early farming; controlled fire only when enabled.
    const BASE: [Tech; 10] = [
        Tech::Cordage,
        Tech::SpearThrower,
        Tech::Bow,
        Tech::Nets,
        Tech::GrindingStone,
        Tech::Smoking,
        Tech::Herbalism,
        Tech::Clothing,
        Tech::Cultivation,
        Tech::Granary,
    ];
    let mut crafts: Vec<Tech> = BASE.to_vec();
    if world.cfg.fire {
        crafts.push(Tech::Fire);
    }
    let knowledge = tech::with(&crafts);
    world.activate(t);
    let (tribe, name) = (world.tribe.id, world.tribe.name.clone());
    let fertility = &world.land.fertility;
    let best = world.tribe.cells.iter().copied().max_by(|&a, &b| fertility.arable(a).total_cmp(&fertility.arable(b)));
    // At a real place they live where they are known to have lived.
    let best = crate::starts::of(&world.cfg).and_then(|s| s.seats().get(t).copied()).or(best);
    if let Some(best) = best.filter(|_| world.cfg.camps) {
        world.tribe.camp = best;
    }
    let sown = standing_since(local_month(world));
    let soil = world.cfg.soil.then_some(FOUNDING_SOIL);
    for id in world.tribe.members.clone() {
        let camp = world.tribe.camp;
        let s = world.sim_mut(id);
        s.camp = camp;
        s.knows |= knowledge;
        s.goods[Artifact::GrindingStone as usize] = 1;
        if !s.is_adult() {
            continue;
        }
        if world.cfg.skills {
            world.holdings_mut(id).skills[skills::FARMING] = FOUNDING_SKILL;
        }
        let mut left = FOUNDING_PLOTS;
        while left > 0 {
            // Nearest the camp and most fertile first, on to the next parcel when one is full.
            let Some(cell) = best_open(world, id) else { break };
            let plots = left.min(world.land.room(cell));
            let mut field = Field { cell, plots, sown, growth: 0.0, seed: FOUNDING_SEED, density: 1.0, manure: 0.0, soil, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
            let month = camp::field_walk(world, cell) * field.richness() * crop_yield(&world.land, cell, world.land.weather[cell]);
            field.growth = sown.unwrap_or(0) as f32 * month / GROWING as f32;
            world.land.plots[cell] += plots;
            world.land.crops[cell] += field.worth();
            world.land.tilth[cell] = soil.unwrap_or(world.land.tilth[cell]);
            world.holdings_mut(id).fields.push(field);
            left -= plots;
        }
        let bare = if sown.is_none() { FOUNDING_PLOTS - left } else { 0 };
        add_grain(world.sim_mut(id), FOUNDING_GRAIN + bare as f32 * SEED_PER_PLOT, FOUNDING_SEED);
    }
    crops::founders(world);
    world.tribe.territory = world.land.capacity_of(&world.tribe.cells);
    // Nobody later on is the first to do what they already did.
    for tech in crafts {
        world.chronicle_invention(tribe, tech as usize);
        world.stats.first_invented[tech as usize].get_or_insert((0, "founders".into(), name.clone()));
    }
    world.stats.first_farm.get_or_insert((0, name));
    world.activate(t);
}

/// The adults who work a household's fields: its head first, then any spouses.
/// None for someone who belongs to another's household: a wife or a captive.
pub fn household(world: &World, id: SimId) -> Option<Vec<SimId>> {
    let s = world.sim(id);
    // Whoever is held works for another household than their spouse's, and the dead for none.
    let gone = |p: SimId| world.sim(p).bond.is_some() || world.cfg.living_estates && !world.sim(p).alive;
    if !s.alive || !s.is_adult() || s.is_bound(world.month) || (s.is_female() && s.partner.is_some_and(|p| !gone(p))) {
        return None;
    }
    let mut adults = vec![id];
    adults.extend(marriage::mates(s).filter(|&p| world.sim(p).alive && !gone(p)));
    Some(adults)
}

/// Who keeps the grain a sim lives off: themself or a spouse, if either has any.
pub fn grain_keeper(world: &World, id: SimId) -> Option<SimId> {
    std::iter::once(id)
        .chain(marriage::mates(world.sim(id)))
        .find(|&k| world.sim(k).alive && world.sim(k).grain > 0.0)
}

fn standing(f: &Field) -> f32 {
    if f.sown.is_some_and(|age| age + f.kind.ripe() >= f.kind.grows()) {
        f.plots as f32 * harvest_per_plot(f.seed) * f.density * f.growth
    } else {
        0.0
    }
}

/// The fullest ripening field of a sim's household: whose it is, the parcel,
/// and the food standing in it.
pub fn ripe_field(world: &World, id: SimId) -> Option<(SimId, usize, f32)> {
    std::iter::once(id)
        .chain(marriage::spouses(world.sim(id)))
        .filter(|&k| world.sim(k).alive)
        .flat_map(|k| world.sim(k).fields.iter().map(move |f| (k, f.cell, standing(f))))
        .filter(|x| x.2 > 0.0)
        .max_by(|a, b| a.2.total_cmp(&b.2))
}

/// Someone cuts this much of a household's ripening crop on a parcel; the
/// harvest will be that much smaller.
pub fn cut_crop(world: &mut World, farmer: SimId, cell: usize, food: f32) {
    let mut left = food;
    for f in world.holdings_mut(farmer).fields.iter_mut().filter(|f| f.cell == cell) {
        let there = standing(f);
        if there > 0.0 {
            let cut = left.min(there);
            f.growth *= 1.0 - cut / there;
            left -= cut;
        }
    }
}

/// A passing party cuts only a little of the crop that is ready to eat.
pub(crate) fn campaign_cut(world: &mut World, id: SimId, cell: usize, need: f32) -> f32 {
    if !world.sim(id).fields.iter().any(|f| f.cell == cell && f.sown.is_some_and(|age| age >= 3)) {
        return 0.0;
    }
    let mut left = need;
    for f in &mut world.holdings_mut(id).fields {
        if f.cell != cell || !f.sown.is_some_and(|age| age >= 3) {
            continue;
        }
        let food = standing(f);
        if food > 0.0 {
            let cut = left.min(food * 0.15);
            f.growth *= 1.0 - cut / food;
            left -= cut;
        }
    }
    need - left
}

pub fn same_household(world: &World, a: SimId, b: SimId) -> bool {
    a == b || marriage::married(world.sim(a), b)
}

/// Count each parcel's cleared plots and what they yield afresh, after deaths, wars and moves.
pub fn survey(world: &mut World) {
    let none = vec![0; world.land.len()];
    let before = std::mem::replace(&mut world.land.plots, none);
    world.land.crops.fill(0.0);
    let mut soil = vec![0.0; world.land.len()];
    for tribe in &world.tribes {
        for &id in &tribe.members {
            for f in &world.sims[id as usize].fields {
                if world.land.owner[f.cell] == tribe.id {
                    world.land.plots[f.cell] += f.plots;
                    world.land.crops[f.cell] += f.worth();
                    soil[f.cell] += f.plots as f32 * f.soil.unwrap_or(USUAL_SOIL);
                }
            }
        }
    }
    // Land that religious orders hold (see `ascetics`).
    for (cell, plots) in crate::ascetics::held(world) {
        world.land.plots[cell] += plots;
        world.land.crops[cell] += plots as f32 * WILD_SEED;
        soil[cell] += plots as f32 * USUAL_SOIL;
    }
    if !world.cfg.soil {
        return;
    }
    let land = &mut *world.land;
    for c in 0..land.len() {
        if !land.resting[c].is_empty() {
            land.resting.change(c, |resting| {
                for r in resting.iter_mut() {
                    r.soil += REST * (1.0 - r.soil);
                    r.months += 1;
                }
                resting.retain(|r| r.soil < 0.95 || (r.months as f32) < OVERGROWN);
            });
        }
        // Fields whose holders died or left without giving them up.
        lay_down(land, c, before[c].saturating_sub(land.plots[c]), Some(land.tilth[c]));
        if land.plots[c] > 0 {
            land.tilth[c] = soil[c] / land.plots[c] as f32;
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
        world.holdings_mut(id).farming = 0.0;
    }
    let last = local == (SOWING + 1) % 12;
    if local == SOWING {
        crate::agrarian::look_round(world);
    }
    if local == SOWING || last {
        writing::land_market(world);
    }
    if local == SOWING {
        crate::demesne::market(world);
        crate::latifundia::turn_out(world);
    }
    crate::tenants::take_on(world);
    // A bad omen may make them wait for the next month to sow.
    let waits = local == SOWING && crate::omens::waits_to_sow(world);
    for &id in &members {
        let Some(adults) = household(world, id) else { continue };
        world.tribe.camp = world.sim(id).camp;
        // A wife's fields and grain are the household's.
        for &p in &adults[1..] {
            let fields = std::mem::take(&mut world.holdings_mut(p).fields);
            let grain = std::mem::take(&mut world.holdings_mut(p).grain);
            take_over(world, id, fields, grain, world.sim(p).seed);
            crops::share_seed(world, p, id);
        }
        let chooses = crate::living::is(world, id);
        if !chooses && last && crate::ravages::on(world) && world.sim(id).fields.iter().any(|f| f.sow_again == Some(world.month)) {
            if sow_fields(world, &adults, true) {
                first_sowing(world, id);
            }
        } else if !chooses && (local == SOWING && !waits || last) && world.sim(id).fields.iter().all(|f| f.sown.is_none()) {
            ask_a_farmer(world, &adults, &members);
            seek_seed(world, &adults, &members);
            crops::seek(world, id, &members);
            plan(world, &adults, local != SOWING);
        }
        if last {
            if crate::ravages::on(world) && world.sim(id).fields.iter().any(|f| f.sow_again.is_some()) {
                for f in &mut world.holdings_mut(id).fields {
                    f.sow_again = None;
                }
            }
            count_fallow(world, id);
        }
        work(world, &adults);
        dung(world, id);
    }
}

/// Crops wear out the soil of a household's fields, and rest and its animals'
/// dung build it up. What dung there is washes out without them.
fn dung(world: &mut World, head: SimId) {
    let fed: Vec<f32> = world.sim(head).fields.iter().map(|f| dunged(world, head, f.cell).min(1.0)).collect();
    let plowed_in = better_farming::plowed_in(world, head);
    let land = &world.land;
    for (f, fed) in world.sims[head as usize].fields.iter_mut().zip(fed) {
        f.manure += DUNGING * (fed - f.manure);
        if let Some(soil) = &mut f.soil {
            // The month of the harvest is over, so a crop is in the ground for one less.
            let taken = if let Some(share) = plowed_in.filter(|_| f.kind == Crop::Pulses && f.sown.is_some()) {
                -share / (f.kind.grows() - 1) as f32 * (1.0 - *soil)
            } else if f.sown.is_some() { CROPPING * f.kind.wears() * earthworks::washes(land, f.cell) / (f.kind.grows() - 1) as f32 * *soil } else { -REST * (1.0 - *soil) };
            *soil += DUNGING * fed * (1.0 - *soil) - taken;
        }
    }
}

/// Add fields and grain to someone's own.
pub(crate) fn take_over(world: &mut World, id: SimId, fields: Vec<Field>, grain: f32, seed: f32) {
    let s = world.sim_mut(id);
    add_grain(s, grain, seed);
    s.fields.extend(fields);
}

/// Before sowing, a household that doesn't know how to farm, but would gain by
/// it, asks around among those in the tribe who work fields. Whether
/// they are shown depends on the farmer, as with any teaching. Showing them
/// takes in how to grind the grain.
fn ask_a_farmer(world: &mut World, adults: &[SimId], members: &[SimId]) {
    let head = adults[0];
    if knows_how(world, adults) {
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
    let asked: Vec<SimId> = farmers.choose_multiple(&mut world.rng, ASKED).copied().collect();
    for farmer in asked {
        // Judged by what the farmer sows, on the best land they could clear.
        let seed = world.sim(farmer).fields.iter().map(|f| f.seed).fold(crops::best_seed(world, world.sim(head)), f32::max);
        if best_open(world, head).is_none_or(|cell| !pays(world, adults, cell, crop_on(world, adults, seed, cell, open_soil(world, cell)))) {
            return;
        }
        if tech::show(world, farmer, head, Tech::Cultivation) {
            world.learn(head, tech::with(Tech::Cultivation.requires()));
            return;
        }
    }
}

/// Whether someone could work fields if they had any.
pub(crate) fn ready(world: &World, id: SimId) -> bool {
    world.sim(id).role.is_none() && household(world, id).is_some_and(|adults| knows_how(world, &adults) && adults.iter().all(|&a| world.sim(a).fields.is_empty()))
}

pub(crate) fn knows_how(world: &World, adults: &[SimId]) -> bool {
    adults.iter().any(|&a| tech::knows(world.sim(a).knows, Tech::Cultivation))
}

/// The head's children who still live off the household.
pub fn young<'a>(world: &'a World, head: SimId) -> impl Iterator<Item = SimId> + 'a {
    world.sim(head).children.iter().copied().filter(|&c| {
        let c = world.sim(c);
        c.alive && c.is_born() && !c.is_adult()
    })
}

/// Everyone who lives off someone's fields and animals: themself, their
/// spouses, and the children of any of them who aren't grown.
pub fn family(world: &World, id: SimId) -> Vec<SimId> {
    let mut all = Vec::with_capacity(8);
    all.push(id);
    all.extend(marriage::mates(world.sim(id)).filter(|&p| world.sim(p).alive));
    for i in 0..all.len() {
        for child in young(world, all[i]) {
            if !all.contains(&child) {
                all.push(child);
            }
        }
    }
    all
}

/// Everyone who eats from someone's granary and herd: their family, and those the
/// household holds.
pub fn table(world: &World, id: SimId) -> Vec<SimId> {
    let mut all = family(world, id);
    let own = all.len();
    for held in bondage::dependents(world, id) {
        if !all[..own].contains(&held) {
            all.push(held);
        }
    }
    all
}

/// Food a household needs in a year for those it holds, its own children by
/// them apart.
pub fn yearly_keep(world: &World, head: SimId) -> f32 {
    let held = bondage::dependents(world, head);
    if held.is_empty() {
        return 0.0;
    }
    let own = family(world, head);
    held.into_iter().filter(|id| !own.contains(id)).map(|id| 12.0 * food::need(world, id)).sum()
}

/// Food a household needs in a year.
pub fn yearly_need(world: &World, adults: &[SimId]) -> f32 {
    adults.iter().copied().chain(young(world, adults[0])).map(|id| 12.0 * food::need(world, id)).sum()
}

/// How well a household's animals would dung its fields on a parcel in time,
/// and room for a few more: they are penned there at night, if camp is near.
fn dunged(world: &World, head: SimId, cell: usize) -> f32 {
    let s = world.sim(head);
    if !herds::has_any(&s.herd) || camp::field_walk(world, cell) < 1.0 {
        return 0.0;
    }
    let plots: u32 = s.fields.iter().map(|f| f.plots).sum();
    herds::dungs(&s.herd) / plots.max(CLEAR_PER_YEAR) as f32
}

/// Food a plot on a parcel would add in a year to a household sowing this
/// seed, after its seed and losses in store, with its soil in this condition.
pub(crate) fn crop_on(world: &World, adults: &[SimId], seed: f32, cell: usize, soil: f32) -> f32 {
    crops_on(world, adults, seed)(cell, soil)
}

/// The same for any number of plots, with what is the same for all of them worked out once.
pub(crate) fn crops_on<'a>(world: &'a World, adults: &'a [SimId], seed: f32) -> impl Fn(usize, f32) -> f32 + 'a {
    let lost = grain_spoilage(world, adults) * 6.0;
    let (per_plot, yields) = (harvest_per_plot(seed), crop_yield_for(world, adults));
    let (skill, milled, harvest) = (skills::prospects(world, adults, skills::FARMING), milled(world, adults), tools::at_hand(world, adults[0]).harvest);
    // What each parcel does for a plot on it, but for its soil: many plots lie on the same.
    let parcels = std::cell::RefCell::new(Vec::<(usize, [f32; 4])>::new());
    move |cell, soil| {
        let mut parcels = parcels.borrow_mut();
        let i = parcels.iter().position(|x| x.0 == cell).unwrap_or_else(|| {
            parcels.push((cell, [dunged(world, adults[0], cell).min(1.0), yields(&world.land, cell, 1.0), camp::field_walk(world, cell), earthworks::relief(world, cell)]));
            parcels.len() - 1
        });
        let [dunged, yields, walk, relief] = parcels[i].1;
        let rich = if world.cfg.soil { condition(soil * LASTING * (1.0 - dunged) + DUNGED * dunged) } else { 1.0 + MANURE * dunged };
        let yielded = per_plot * yields * walk * rich * relief * skill * milled * harvest;
        yielded * (1.0 - lost).max(0.0) - SEED_PER_PLOT
    }
}

/// Whether a plot bringing `crop` beats the food that tending it takes away:
/// what the household's foraging has actually been bringing in, and how much
/// better it likes that. Cleaning the ditches and mending the walls there takes time too
/// (see `earthworks`).
fn pays(world: &World, adults: &[SimId], cell: usize, crop: f32) -> bool {
    beats(world, adults, crop / nomads::stoops(world), plot_labour(world, adults) * GROWING as f32 + earthworks::upkeep(world, cell))
}

/// Whether so much more of a crop is worth so many months of a household's time.
pub(crate) fn beats(world: &World, adults: &[SimId], crop: f32, time: f32) -> bool {
    let per_month = adults.iter().map(|&a| world.sim(a).brought).sum::<f32>() / adults.len() as f32;
    let worth = diet::next_to_foraging(world, adults, diet::CROPS);
    crop * worth > time * per_month * WORTHWHILE
}

/// Put grain of some quality into someone's granary, mixing with what is there.
pub fn add_grain(s: &mut Sim, grain: f32, seed: f32) {
    let total = s.grain + grain;
    if grain > 0.0 {
        s.seed = (s.grain * s.seed + grain * seed) / total;
    }
    s.grain = total;
}

/// Decide how much to farm this year, then clear or give up land and sow.
/// Fields a household has no seed for by the `last` month of sowing are given up.
/// Those it has a title to lie bare for a season instead.
fn plan(world: &mut World, adults: &[SimId], last: bool) {
    let mut bare = Vec::new();
    decide(world, adults, last, &mut bare);
    world.holdings_mut(adults[0]).fields.extend(bare);
}

/// `bare` gets the fields to leave unsown.
fn decide(world: &mut World, adults: &[SimId], last: bool, bare: &mut Vec<Field>) {
    let head = adults[0];
    let moved = if world.cfg.soil { shift(world, adults, bare) } else { 0 };
    let held: u32 = world.sim(head).fields.iter().map(|f| f.plots).sum();
    let wanted = wanted_plots(world, adults);
    if wanted < held {
        abandon(world, head, held - wanted, bare);
    } else {
        let spare = (seed_at_hand(world, adults) as u32).saturating_sub(held);
        clear(world, head, (wanted - held).min(clears(world, adults) - moved).min(spare));
    }
    if !sow(world, adults) {
        if last && (!crate::ravages::on(world) || !world.sim(head).fields.iter().any(|f| crate::ravages::harried(world, f.cell))) {
            abandon(world, head, u32::MAX, bare);
        }
        return;
    }
    if holds_title(world.sim(head)) {
        tidy(&mut world.holdings_mut(head).fields);
    }
    first_sowing(world, head);
}

pub(crate) fn first_sowing(world: &mut World, head: SimId) {
    if world.stats.first_farm.is_none() {
        world.stats.first_farm = Some((world.month / 12, world.tribe.name.clone()));
        let tribe = world.tribe.id;
        let text = format!("{} of the {} sowed the first fields anyone ever worked", person(head), people(tribe));
        world.chronicle(ChronicleKind::Discovery, 3, tribe, text);
    }
}

/// Leave the most worn plots for better ground, if there is any in reach.
/// Returns how many: no more than can be cleared in a year. Those with a title
/// are kept to lie `bare`, and one that lies so already is left alone.
fn shift(world: &mut World, adults: &[SimId], bare: &mut Vec<Field>) -> u32 {
    let head = adults[0];
    let seed = crops::best_seed(world, world.sim(head));
    for f in &world.sims[head as usize].fields {
        world.stats.plots_planned[f.dunged() as usize] += f.plots;
    }
    let (mut moved, most) = (0, clears(world, adults));
    while moved < most {
        let Some(cell) = best_open(world, head) else { break };
        let (room, soil, _) = ground(&world.land, cell);
        let on = crops_on(world, adults, seed);
        let there = on(cell, soil);
        let crop = |f: &Field| on(f.cell, f.soil.unwrap_or(USUAL_SOIL));
        let fields = &world.sim(head).fields;
        let Some((worst, here)) = fields.iter().enumerate().filter(|(_, f)| f.fallow == 0).map(|(i, f)| (i, crop(f))).min_by(|a, b| a.1.total_cmp(&b.1)) else { break };
        if there <= BETTER * here.max(0.0) {
            break;
        }
        let n = room.min(most - moved).min(fields[worst].plots);
        drop(on);
        let dunged = world.sim(head).fields[worst].dunged();
        world.stats.plots_moved[dunged as usize] += n;
        // Clear first, so as not to take the same ground back.
        clear(world, head, n);
        leave(world, head, worst, n, bare);
        moved += n;
    }
    moved
}

/// Wild seed someone can gather, in food: what they can spare from reserves.
fn gatherable(s: &Sim) -> f32 {
    (-s.starvation).max(0.0)
}

/// Plots a household has seed for, saved and gathered.
pub(crate) fn seed_at_hand(world: &World, adults: &[SimId]) -> f32 {
    let gathered: f32 = adults.iter().map(|&a| gatherable(world.sim(a))).sum();
    // A hair more, so that rounding never costs a whole plot.
    (world.sim(adults[0]).grain + gathered) / SEED_PER_PLOT + 1e-3
}

/// Sow a household's fields with its own grain first, then with wild seed
/// gathered at the cost of its reserves. Short of seed, it sows thinly.
/// Returns whether anything was sown.
pub(crate) fn sow(world: &mut World, adults: &[SimId]) -> bool {
    sow_fields(world, adults, false)
}

fn sow_fields(world: &mut World, adults: &[SimId], retry: bool) -> bool {
    let head = adults[0];
    let ravages = crate::ravages::on(world);
    let mut fields = if ravages {
        let now = world.month;
        let harried: std::collections::BTreeSet<_> = world.sim(head).fields.iter().map(|f| f.cell)
            .filter(|&c| crate::ravages::harried(world, c)).collect();
        let mut blocked = 0;
        let ready = world.holdings_mut(head).fields.extract_if(.., |f| {
            if f.sown.is_some() || retry && f.sow_again != Some(now) {
                return false;
            }
            f.sow_again = None;
            if !harried.contains(&f.cell) {
                return true;
            }
            if !retry {
                f.sow_again = Some(now + 1);
                blocked += f.plots;
            }
            false
        }).collect::<Vec<_>>();
        world.ravages.tally.sowings_disrupted += blocked;
        if ready.is_empty() {
            return false;
        }
        ready
    } else {
        std::mem::take(&mut world.holdings_mut(head).fields)
    };
    let needed = fields.iter().map(|f| f.plots).sum::<u32>() as f32 * SEED_PER_PLOT;
    fields = crops::assign(world, head, fields);
    let s = world.sim_mut(head);
    let own = needed.min(s.grain);
    let quality = grain_seed(s);
    s.grain -= own;
    let mut gathered = 0.0;
    for &a in adults {
        let s = world.sim_mut(a);
        let more = (needed - own - gathered).max(0.0).min(gatherable(s));
        s.starvation += more;
        gathered += more;
    }
    let sown = own + gathered;
    if sown <= 0.0 {
        world.holdings_mut(head).fields.extend(fields);
        return false;
    }
    let seed = (own * quality + gathered * WILD_SEED) / sown;
    world.stats.seed_sown += sown as f64;
    for f in &mut fields {
        let seed = crops::sow(world, head, f.kind, f.plots, seed, own / sown);
        (f.sown, f.growth, f.seed, f.density, f.fallow) = (Some(0), 0.0, seed, sown / needed, 0);
    }
    world.holdings_mut(head).fields.extend(fields);
    true
}

/// A farming household may ask a relative, a gift partner or another farmer of
/// the tribe for a share of better seed than its own.
fn seek_seed(world: &mut World, adults: &[SimId], members: &[SimId]) {
    if !knows_how(world, adults) {
        return;
    }
    let head = adults[0];
    let source = match world.rng.gen_range(0..3) {
        0 => social::kin_of(world, head).choose(&mut world.rng).copied(),
        1 => world.sims[head as usize].gift_partners.choose(&mut world.rng).map(|g| g.partner),
        _ => members.choose(&mut world.rng).copied(),
    };
    let Some(giver) = source.filter(|&g| world.sim(g).alive).and_then(|g| grain_keeper(world, g)) else { return };
    let (mine, theirs) = (grain_seed(world.sim(head)), grain_seed(world.sim(giver)));
    if theirs <= mine || same_household(world, giver, head) || world.sim(giver).grain < SEED_PER_PLOT {
        return;
    }
    if world.rng.gen_bool(pantheon::helps(world, world.sim(giver), world.sim(head))) {
        // Enough to sow one plot, or to improve their own.
        world.holdings_mut(giver).grain -= SEED_PER_PLOT;
        world.holdings_mut(giver).prestige += SEED_PER_PLOT;
        let s = world.sim_mut(head);
        s.seed = if s.grain > 0.0 { mine + GIFT_SHARE * (theirs - mine) } else { theirs };
        s.grain += SEED_PER_PLOT;
        world.stats.seed_gifts += 1;
    }
}

/// Plots a household wants: if a plot brings more than the foraging it takes
/// the place of, enough to grow all it needs, and never fewer than those it
/// holds that still pay. No more than its adults can tend.
fn wanted_plots(world: &World, adults: &[SimId]) -> u32 {
    wanted_with(world, adults, None)
}

/// Plots the household that someone heads would work this year, as things are.
pub(crate) fn wants(world: &World, id: SimId) -> u32 {
    household(world, id).map_or(0, |adults| wanted_plots(world, &adults))
}

/// The same, if they could also have a plot of the soil given on a parcel.
fn wanted_with(world: &World, adults: &[SimId], offered: Option<(usize, f32)>) -> u32 {
    if !knows_how(world, adults) {
        return 0;
    }
    let head = world.sim(adults[0]);
    let edge = tools::at_hand(world, adults[0]);
    // Land they already work, or else the best they could clear.
    let good = |x: &(usize, f32)| near_fertility(world, x.0) * edge.on_ground(world.land.terrain[x.0]) * condition(x.1);
    let spots = head.fields.iter().map(|f| (f.cell, f.soil.unwrap_or(USUAL_SOIL)));
    let best = spots.chain(best_open(world, adults[0]).map(|c| (c, open_soil(world, c)))).chain(offered).max_by(|a, b| good(a).total_cmp(&good(b)));
    let Some(best) = best else { return 0 };
    let on = crops_on(world, adults, crops::best_seed(world, head));
    let crop = |(cell, soil): (usize, f32)| on(cell, soil);
    if !pays(world, adults, best.0, crop(best)) {
        return 0;
    }
    let field = |f: &Field| crop((f.cell, f.soil.unwrap_or(USUAL_SOIL)));
    let kept: u32 = head.fields.iter().filter(|f| pays(world, adults, f.cell, field(f))).map(|f| f.plots).sum();
    // Worn fields take more plots to live off.
    let held: u32 = head.fields.iter().map(|f| f.plots).sum();
    let each = if world.cfg.soil && held > 0 {
        (head.fields.iter().map(|f| f.plots as f32 * field(f)).sum::<f32>() / held as f32).max(crop(best) / 2.0)
    } else {
        crop(best)
    };
    // Those they hold tend plots too, eat from them, and are put to work on more.
    let workers = bondage::workers(world, adults[0]);
    let hands: f32 = adults.iter().chain(&workers).map(|&a| world.sim(a).labour * (1.0 - world.sim(a).service)).sum();
    let need = yearly_need(world, adults) + yearly_keep(world, adults[0]);
    let mut extra = bondage::SURPLUS_PLOTS * workers.len() as f32;
    // The grasping great put them to all they can tend, and sell what it brings in (see `latifundia`).
    if crate::latifundia::for_market(world, adults[0], &workers) {
        let tend = workers.iter().map(|&a| world.sim(a).labour * (1.0 - world.sim(a).service)).sum::<f32>() * MAX_FIELD_TIME / plot_labour(world, adults);
        extra = extra.max(tend);
    }
    let most = (hands * MAX_FIELD_TIME / plot_labour(world, adults)).floor();
    // Whoever lives off rents leaves that much of the ploughing alone.
    let paid = crate::manors::counts_on(world, adults[0]);
    if paid > 0.0 {
        return (SAFETY * disasters::sows(world) * (need - paid).max(0.0) / each + extra).ceil().clamp(0.0, most) as u32;
    }
    let spared = crate::tenants::spared(world, adults[0]);
    if spared > 0.0 {
        return (SAFETY * disasters::sows(world) * need / each + extra - spared).ceil().clamp(0.0, most) as u32;
    }
    (SAFETY * disasters::sows(world) * need / each + extra).ceil().max(kept as f32).clamp(0.0, most) as u32
}

/// A parcel's fertility, marked down for the walk to it from camp.
fn near_fertility(world: &World, cell: usize) -> f32 {
    world.land.fertility.arable(cell) * camp::field_walk(world, cell)
}

/// The most fertile parcel of the tribe near camp with land left to clear, for
/// someone with the tools they have.
pub(crate) fn best_open(world: &World, id: SimId) -> Option<usize> {
    // Outcasts hold no ground to clear.
    if world.tribe.outcast.is_some() {
        return None;
    }
    let (land, edge) = (&world.land, tools::at_hand(world, id));
    let worth = |c: usize| open_worth(world, c) * edge.on_ground(land.terrain[c]);
    let open = world.tribe.cells.iter().copied().filter(|&c| land.room(c) > 0 && !world.tribe.groves.contains(&c));
    open.map(|c| (c, worth(c))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// Condition of the best ground left to clear on a parcel.
fn open_soil(world: &World, cell: usize) -> f32 {
    if world.cfg.soil { ground(&world.land, cell).1 } else { USUAL_SOIL }
}

fn open_worth(world: &World, cell: usize) -> f32 {
    near_fertility(world, cell) * condition(open_soil(world, cell))
}

/// Clear new plots, on the best land left in the tribe's range.
pub(crate) fn clear(world: &mut World, id: SimId, mut plots: u32) {
    while plots > 0 {
        let Some(cell) = best_open(world, id) else { return };
        let (room, soil, old) = if world.cfg.soil { ground(&world.land, cell) } else { (world.land.room(cell), USUAL_SOIL, None) };
        let n = plots.min(room);
        if let Some(i) = old {
            world.land.resting.change(cell, |resting| {
                resting[i].plots -= n;
                if resting[i].plots == 0 {
                    resting.remove(i);
                }
            });
        }
        let soil = world.cfg.soil.then_some(soil);
        world.land.plots[cell] += n;
        let seed = crops::best_seed(world, world.sim(id));
        world.land.crops[cell] += n as f32 * seed;
        world.stats.plots_cleared += n;
        plots -= n;
        let fields = &mut world.holdings_mut(id).fields;
        // Worn plots are kept apart from fresh ones, and those with a title from
        // those without.
        let alike = |f: &Field| !f.titled && f.fallow == 0 && f.soil.zip(soil).is_none_or(|(a, b)| (a - b).abs() < 0.1);
        match fields.iter_mut().find(|f| f.cell == cell && f.sown.is_none() && alike(f)) {
            Some(f) => {
                f.soil = f.soil.zip(soil).map(|(a, b)| (a * f.plots as f32 + b * n as f32) / (f.plots + n) as f32);
                f.manure *= f.plots as f32 / (f.plots + n) as f32;
                f.plots += n;
            }
            None => fields.push(Field { cell, plots: n, sown: None, growth: 0.0, seed, density: 1.0, manure: 0.0, soil, titled: false, fallow: 0, sow_again: None, kind: Default::default() }),
        }
    }
}

/// How many more plots a household would work if it could have some of this field,
/// looking from where its head camps.
pub(crate) fn short_of(world: &mut World, id: SimId, field: &Field) -> u32 {
    let Some(adults) = household(world, id) else { return 0 };
    let home = world.sim(id).camp;
    let camp = std::mem::replace(&mut world.tribe.camp, home);
    let within = camp::field_walk(world, field.cell) > 0.0;
    let wanted = if within { wanted_with(world, &adults, Some((field.cell, field.soil.unwrap_or(USUAL_SOIL)))) } else { 0 };
    world.tribe.camp = camp;
    wanted.saturating_sub(world.sim(id).fields.iter().map(|f| f.plots).sum())
}

/// Those of some fields of others that are clearly better, for a farmer, than both the
/// worst plot they have and the best ground they could clear.
pub(crate) fn prime(world: &mut World, id: SimId, fields: &[(SimId, Field)]) -> Vec<(SimId, Field)> {
    let Some(adults) = household(world, id) else { return Vec::new() };
    let home = world.sim(id).camp;
    let camp = std::mem::replace(&mut world.tribe.camp, home);
    let seed = crops::best_seed(world, world.sim(id));
    let on = crops_on(world, &adults, seed);
    let crop = |f: &Field| on(f.cell, f.soil.unwrap_or(USUAL_SOIL));
    let own = world.sim(id).fields.iter().map(crop).min_by(f32::total_cmp);
    let better = own.map_or(Vec::new(), |own| {
        let open = best_open(world, id).map_or(0.0, |c| on(c, open_soil(world, c)));
        let bar = BETTER * own.max(open).max(0.0);
        fields.iter().copied().filter(|(h, f)| crop(f) > bar && !same_household(world, id, *h)).collect()
    });
    drop(on);
    world.tribe.camp = camp;
    better
}

/// Whether the active tribe is about to sow.
pub(crate) fn before_sowing(world: &World) -> bool {
    local_month(world) == SOWING
}

/// Food it takes to sow a household's fields.
pub(crate) fn seed_for(s: &Sim) -> f32 {
    s.fields.iter().map(|f| f.plots as f32 * SEED_PER_PLOT).sum()
}

/// Take some plots out of someone's field, still cleared and as they are.
pub(crate) fn carve(world: &mut World, id: SimId, field: usize, plots: u32) -> Field {
    let fields = &mut world.holdings_mut(id).fields;
    let piece = Field { plots: plots.min(fields[field].plots), ..fields[field] };
    fields[field].plots -= piece.plots;
    if fields[field].plots == 0 {
        fields.remove(field);
    }
    piece
}

/// Someone gets plots as they are, next to any just like them that they have.
pub(crate) fn hand_over(world: &mut World, id: SimId, piece: Field) {
    let fields = &mut world.holdings_mut(id).fields;
    match fields.iter_mut().find(|f| f.cell == piece.cell && f.matches(&piece)) {
        Some(f) => f.plots += piece.plots,
        None => fields.push(piece),
    }
}

/// These very plots change hands, if `from` has them.
pub(crate) fn pass_on(world: &mut World, from: SimId, to: SimId, piece: Field) {
    if let Some(field) = world.sim(from).fields.iter().position(|f| f.matches(&piece)) {
        let piece = carve(world, from, field, piece.plots);
        hand_over(world, to, piece);
    }
}

/// Whether someone holds any land by title.
fn holds_title(s: &Sim) -> bool {
    s.fields.iter().any(|f| f.titled)
}

/// Freshly sown pieces of one parcel, alike in title and soil, become one field.
fn tidy(fields: &mut Vec<Field>) {
    let mut whole: Vec<Field> = Vec::with_capacity(fields.len());
    for f in fields.drain(..) {
        let near = |a: Option<f32>, b: Option<f32>| a.zip(b).is_none_or(|(a, b)| (a - b).abs() < 0.1);
        match whole.iter_mut().find(|w| w.cell == f.cell && w.titled == f.titled && w.kind == f.kind && w.sown == f.sown && w.sow_again == f.sow_again && near(w.soil, f.soil)) {
            Some(w) => {
                let all = (w.plots + f.plots) as f32;
                let mean = |a: f32, b: f32| (a * w.plots as f32 + b * f.plots as f32) / all;
                (w.soil, w.manure) = (w.soil.zip(f.soil).map(|(a, b)| mean(a, b)), mean(w.manure, f.manure));
                w.plots += f.plots;
            }
            None => whole.push(f),
        }
    }
    *fields = whole;
}

/// Sowing is over: count another season for a household's fields left bare, and
/// let go of those with a title that have been so for too long.
fn count_fallow(world: &mut World, id: SimId) {
    if !holds_title(world.sim(id)) {
        return;
    }
    for f in world.holdings_mut(id).fields.iter_mut().filter(|f| f.sown.is_none()) {
        f.fallow = f.fallow.saturating_add(1);
    }
    while let Some(i) = world.sim(id).fields.iter().position(|f| f.titled && f.sown.is_none() && f.fallow > FALLOW_KEPT) {
        give_up(world, id, i, world.sim(id).fields[i].plots);
    }
}

/// Stop working some plots of one field. They go back to the wild, unless
/// there is a title to them: then they are put with those to lie `bare`.
fn leave(world: &mut World, id: SimId, field: usize, plots: u32, bare: &mut Vec<Field>) {
    let f = world.sim(id).fields[field];
    if f.titled && f.fallow <= FALLOW_KEPT {
        bare.push(Field { sow_again: None, ..carve(world, id, field, plots) });
    } else {
        give_up(world, id, field, plots);
    }
}

/// Stop working plots, the poorest first (see `leave`).
fn abandon(world: &mut World, id: SimId, mut plots: u32, bare: &mut Vec<Field>) {
    let mut fields = std::mem::take(&mut world.holdings_mut(id).fields);
    let good = |f: &Field| world.land.fertility.arable(f.cell) * f.soil.map_or(1.0, condition);
    fields.sort_by(|a, b| good(b).total_cmp(&good(a)));
    world.holdings_mut(id).fields = fields;
    while plots > 0 {
        let Some(last) = world.sim(id).fields.len().checked_sub(1) else { break };
        let n = plots.min(world.sim(id).fields[last].plots);
        leave(world, id, last, n, bare);
        plots -= n;
    }
}

/// Let some plots of one field go back to the wild.
fn give_up(world: &mut World, id: SimId, field: usize, plots: u32) {
    let f = &mut world.sims[id as usize].fields[field];
    f.plots -= plots;
    let f = *f;
    let land = &mut world.land;
    land.plots[f.cell] = land.plots[f.cell].saturating_sub(plots);
    let crops = &mut land.crops[f.cell];
    if f.fallow == 0 {
        *crops = (*crops - plots as f32 * f.seed * f.density * f.richness()).max(0.0);
    }
    lay_down(land, f.cell, plots, f.soil);
    if f.plots == 0 {
        world.holdings_mut(id).fields.remove(field);
    }
}

/// Tend the household's growing crops for a month, and harvest what is ripe.
/// Hands taken up by a baby or tinkering do less; a neglected crop yields less.
fn work(world: &mut World, adults: &[SimId]) {
    let head = adults[0];
    let growing: u32 = world.sim(head).fields.iter().filter(|f| f.sown.is_some()).map(|f| f.plots).sum();
    if growing == 0 {
        return;
    }
    // Those who can keep going get more done in the same time.
    let time_of = |world: &World, a: SimId| world.sim(a).home_time() * physique::toil(world.sim(a));
    let hands: f32 = adults.iter().map(|&a| time_of(world, a)).sum();
    let growing = if world.cfg.crop_diversity {
        world.sim(head).fields.iter().filter(|f| f.sown.is_some()).map(|f| f.plots as f32 * f.kind.labour()).sum()
    } else {
        growing as f32
    };
    let asked = growing * plot_labour(world, adults);
    // Those the household holds are sent to the fields first, and it does the rest.
    let workers = bondage::workers(world, head);
    let held: f32 = workers.iter().map(|&a| time_of(world, a)).sum();
    let sent = (asked / held.max(0.01)).min(MAX_FIELD_TIME);
    for &a in &workers {
        let s = world.sim_mut(a);
        s.farming = sent * (1.0 - s.service) * (1.0 - s.mining);
    }
    let done = if workers.is_empty() { 0.0 } else { sent * held };
    let time = ((asked - done).max(0.0) / hands.max(0.01)).min(MAX_FIELD_TIME);
    let shares = skills::shares(world, adults, skills::FARMING);
    for (&a, share) in adults.iter().zip(shares) {
        let s = world.sim_mut(a);
        s.farming = (time * share).min(MAX_FIELD_TIME) * (1.0 - s.service) * (1.0 - s.mining);
    }
    learn_by_doing(world, adults);
    for t in [Tech::Cultivation, Tech::Granary] {
        let known = adults.iter().any(|&a| tech::knows(world.sim(a).knows, t));
        bondage::learn(world, &workers, known, t, FIELD_LEARN);
    }
    let given: Vec<(SimId, f32)> = adults.iter().chain(&workers).map(|&a| (a, world.sim(a).spare_time() * world.sim(a).farming * physique::toil(world.sim(a)))).collect();
    let hours = if world.cfg.skills { given.iter().map(|g| g.1).sum() } else { time * hands + done };
    let care = (hours / asked).min(1.0) * skills::together(world, &given, skills::FARMING);
    let walks: Vec<f32> = world.sim(head).fields.iter().map(|f| camp::field_walk(world, f.cell)).collect();
    let yields = crop_yield_for(world, adults);
    let milled = milled(world, adults);
    let edge = tools::at_hand(world, head);
    let mut helped = 0.0f64;
    let land = &world.land;
    let (mut crop, mut quality, mut dunged) = (0.0f32, 0.0f32, 0.0f32);
    // The seed of what grain they have, or have just reaped, is none the worse for other crops.
    let grown = world.sim(head).fields.iter().filter(|f| f.kind == Crop::Grain && f.sown.is_some()).map(|f| f.seed).fold(world.sim(head).seed.max(WILD_SEED), f32::max);
    let (before, kept) = (world.sim(head).grain, grown);
    let (mut kinds, mut seeds) = ([0.0f32; crops::KINDS], [0.0f32; crops::KINDS]);
    // How the fields reaped did, next to an average crop (see `witchcraft`).
    let (mut reaped_plots, mut grew) = (0u32, 0.0f32);
    for (f, walk) in world.sims[head as usize].fields.iter_mut().zip(walks) {
        let Some(age) = f.sown else { continue };
        f.growth += care * walk * f.richness() * yields(land, f.cell, crops::felt(f.kind, land.weather[f.cell])) * crops::suits(land, f.cell, f.kind) / f.kind.grows() as f32;
        if age + 1 == f.kind.grows() {
            let reaped = f.plots as f32 * harvest_per_plot(f.seed) * f.density * f.growth * milled * edge.harvest;
            crop += reaped;
            (reaped_plots, grew) = (reaped_plots + f.plots, grew + f.plots as f32 * f.growth);
            helped += (reaped * (1.0 - 1.0 / (edge.harvest * edge.on_ground(land.terrain[f.cell])))) as f64;
            if f.soil.is_none() {
                dunged += reaped * (1.0 - 1.0 / f.richness());
            }
            let sown = f.seed / f.kind.yields();
            let better = sown + IMPROVEMENT * (BEST_SEED - sown);
            quality += reaped * if f.kind == Crop::Grain { better } else { kept };
            kinds[f.kind as usize] += reaped;
            seeds[f.kind as usize] = better;
            f.sown = None;
        } else {
            f.sown = Some(age + 1);
        }
    }
    if crop > 0.0 {
        // The best plants are kept for seed.
        add_grain(world.sim_mut(head), crop, quality / crop);
        crops::reaped(world, head, before, kinds, seeds);
        crate::roles::reaped(world, head);
        crate::tenants::reaped(world, head, crop);
        crate::manors::reaped(world, head, crop, done / (done + time * hands).max(0.01));
        world.stats.crops += crop as f64;
        world.stats.manured += dunged as f64;
        world.stats.tools.grain += helped;
    }
    if reaped_plots > 0 {
        crate::witchcraft::reaped(world, head, grew / reaped_plots as f32);
    }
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
                world.learn(id, tech::with(&[t]));
                world.stats.field_learned += 1;
            }
        }
    }
}

/// Share of a household's grain lost each month: little if one of them knows
/// how to build a granary, less if one makes pots to seal it in, less if the tribe
/// has salt to keep the damp and the weevils out, and less in a village or town,
/// where stores are better built and watched.
pub(crate) fn grain_spoilage(world: &World, adults: &[SimId]) -> f32 {
    grain_spoilage_with(world, adults, world.tribe.salted)
}

/// The same among people who have salt or don't.
pub(crate) fn grain_spoilage_with(world: &World, adults: &[SimId], salted: bool) -> f32 {
    let lost = if adults.iter().any(|&a| tech::knows(world.sim(a).knows, Tech::Granary)) {
        GRANARY_SPOILAGE.min(world.cfg.spoilage)
    } else {
        world.cfg.spoilage
    };
    let lost = if !world.cfg.pits && tech::any_masters(world, adults, Tech::Pottery) { lost * (1.0 - tech::POTTERY_SAVES) } else { lost };
    let lost = if salted { lost * mining::SALTED_SPOILAGE } else { lost };
    let lost = adults.first().map_or(lost, |&a| lost * crops::spoils(world, world.sim(a)));
    adults.first().map_or(lost, |&a| lost * urban::grain_loss(world, world.sim(a).camp))
}

/// Months the grain of a tribe's farmers has to last, with a little kept back.
pub(crate) fn months_to_harvest(world: &World, cells: &[usize]) -> u32 {
    let phase = world.land.mean_phase(cells).round() as i32;
    let local = (world.month as i32 + phase).rem_euclid(12) as u32;
    1 + (SOWING + GROWING - 1 - local) % 12 + RESERVE_MONTHS
}

/// This month's ration from each member's own grain, spread evenly until the
/// next harvest with a little kept back. Unless the household is starving, seed
/// is set aside first: enough for its bare fields, or with no crop in the ground
/// a stock of good seed, which is kept dry and doesn't spoil. The ration joins
/// what they gathered, so it is shared, taxed and stored by the same rules.
/// What is left spoils.
pub fn rations(world: &mut World, members: &[SimId]) -> Vec<f32> {
    let months = 1 + (SOWING + GROWING - 1 - local_month(world)) % 12 + RESERVE_MONTHS + disasters::keeps_back(world);
    members
        .iter()
        .map(|&id| {
            if world.sim(id).grain <= 0.0 {
                return 0.0;
            }
            let mut adults = marriage::spouses(world.sim(id));
            adults.push(id);
            let lost = grain_spoilage(world, &adults);
            pits::kept(world, id, lost * world.sim(id).grain);
            let keeps = 1.0 - lost * pits::spoils(world, id);
            let starving = adults.iter().any(|&a| world.sim(a).starvation > EAT_SEED);
            let stocks = keeps_seed(world, &adults);
            let family = table(world, id);
            let hungry = if family.iter().any(|&f| world.sim(f).starvation > 0.0) { family.iter().map(|&f| food::need(world, f)).sum() } else { 0.0f32 };
            let s = world.sim_mut(id);
            // Nothing is set aside for land left fallow on purpose.
            let bare: u32 = s.fields.iter().filter(|f| f.sown.is_none() && !(f.titled && f.fallow > 0)).map(|f| f.plots).sum();
            let stock = if stocks && s.fields.iter().all(|f| f.sown.is_none()) { SEED_STOCK } else { 0.0 };
            let seed = if starving { 0.0 } else { (bare as f32 * SEED_PER_PLOT).max(stock) };
            // A hungry family opens the granary.
            let ration = ((s.grain - seed).max(0.0) / months as f32).max(hungry.min(s.grain - seed));
            let left = s.grain - ration;
            let dry = seed.min(left);
            s.grain = dry + (left - dry) * keeps;
            crate::living::spent_food(world, id, 0.0, left - world.sim(id).grain, "spoiled");
            ration
        })
        .collect()
}

/// Someone come of age gets seed from their mother's or father's household, if
/// either has good seed to spare.
pub fn set_up_house(world: &mut World, id: SimId) {
    let s = world.sim(id);
    for parent in [s.mother, s.father].into_iter().flatten() {
        if !world.sim(parent).alive || !world.tribe.members.contains(&parent) {
            continue;
        }
        if start_off(world, parent, id) {
            return;
        }
    }
}

/// Someone who begins with nothing gets seed from the household of `from`, if it has good seed to spare. Returns whether it had.
pub(crate) fn start_off(world: &mut World, from: SimId, id: SimId) -> bool {
    let Some(keeper) = grain_keeper(world, from).filter(|&k| k != id && holds_seed(world.sim(k))) else { return false };
    let k = world.sim_mut(keeper);
    let (share, seed) = (SEED_STOCK.min(k.grain / 2.0), k.seed);
    k.grain -= share;
    crate::living::spent_food(world, keeper, 0.0, share, "went to another household for seed");
    add_grain(world.sim_mut(id), share, seed);
    crops::share_seed(world, keeper, id);
    true
}

/// A dead farmer's fields and grain stay with their household: the partner, if
/// there are children still to raise, else the eldest adult child, the partner
/// or the patron. With nobody to take them the land goes back to the wild.
pub fn inherit(world: &mut World, dead: SimId) {
    let fields = std::mem::take(&mut world.holdings_mut(dead).fields);
    let grain = std::mem::take(&mut world.holdings_mut(dead).grain);
    if fields.is_empty() && grain <= 0.0 {
        return;
    }
    let staying = world.tribe.members.clone();
    let plots: u32 = fields.iter().map(|f| f.plots).sum();
    let shares = if crate::inheritance::on(world) { crate::inheritance::heirs(world, dead, plots, &staying) } else { None };
    if let Some(heir) = shares.as_ref().map(|(land, _)| land[0]).or_else(|| heir(world, dead, &staying)) {
        world.stats.plots_inherited += plots;
        crate::tenants::inherited(world, dead, heir);
        crate::manors::inherited(world, dead, heir);
        writing::note_estate(world, dead, heir, &fields);
        if let Some(shares) = shares {
            crate::inheritance::pass_on(world, dead, fields, grain, shares);
        } else {
            take_over(world, heir, fields, grain, world.sim(dead).seed);
        }
        pits::pass_on(world, dead, heir);
        crops::share_seed(world, dead, heir);
    }
}

/// Who takes over someone's fields, among `staying`. Nobody bound: they own nothing.
pub fn heir(world: &World, id: SimId, staying: &[SimId]) -> Option<SimId> {
    let here = |id: SimId| world.sim(id).alive && world.sim(id).is_adult() && world.sim(id).bond.is_none() && staying.contains(&id);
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
            take_over(world, heir, fields, left, world.sim(id).seed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sex;
    use crate::world::Config;

    /// A tribe of unmarried farmers in the sowing month, short of wild food.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { capacity: 300.0, starting_population: 4, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        while local_month(&w) != SOWING {
            w.month += 1;
        }
        let m = w.tribe.members.clone();
        for &id in &m {
            w.sim_mut(id).knows = tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
            let s = w.sim_mut(id);
            (s.foraged, s.brought) = (0.5, 0.5);
            // Enough good seed for a few plots.
            (s.grain, s.seed) = (3.0, 1.0);
        }
        (w, m)
    }

    fn plots(w: &World, id: SimId) -> u32 {
        w.sim(id).fields.iter().map(|f| f.plots).sum()
    }

    #[test]
    fn a_widow_sees_to_her_fields_before_the_funeral() {
        let (mut w, m) = world();
        (w.sim_mut(m[0]).sex, w.sim_mut(m[1]).sex) = (crate::sim::Sex::Male, crate::sim::Sex::Female);
        (w.sim_mut(m[0]).partner, w.sim_mut(m[1]).partner) = (Some(m[1]), Some(m[0]));
        assert_eq!(household(&w, m[1]), None, "he heads it while he lives");
        w.sim_mut(m[0]).alive = false;
        w.cfg.living_estates = false;
        assert_eq!(household(&w, m[1]), None);
        w.cfg.living_estates = true;
        assert_eq!(household(&w, m[1]), Some(vec![m[1]]));
    }

    #[test]
    fn a_comfortable_household_farms_when_it_pays() {
        let (mut w, m) = world();
        let comfortable = 1.3 * food::need(&w, m[0]);
        let s = w.sim_mut(m[0]);
        (s.foraged, s.brought) = (comfortable, comfortable);
        assert!(wanted_plots(&w, &[m[0]]) > 0, "not short, but a plot beats foraging");
        w.land.fertility.fill(0.4);
        w.sim_mut(m[0]).seed = WILD_SEED;
        assert_eq!(wanted_plots(&w, &[m[0]]), 0, "not with wild seed on poor land");
    }

    #[test]
    fn resting_is_not_counted_as_food_the_fields_would_cost() {
        let (mut w, m) = world();
        // Could gather plenty in a full month, but rests most of it.
        let s = w.sim_mut(m[0]);
        (s.foraged, s.brought) = (5.0, 0.5);
        assert!(wanted_plots(&w, &[m[0]]) > 0);
        w.sim_mut(m[0]).brought = 5.0;
        assert_eq!(wanted_plots(&w, &[m[0]]), 0);
    }

    #[test]
    fn only_hungry_households_who_know_how_take_up_farming() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).knows = 0;
        (w.sim_mut(m[2]).foraged, w.sim_mut(m[2]).brought) = (5.0, 5.0);
        farm_stage(&mut w);
        assert!(plots(&w, m[0]) > 0);
        assert_eq!(plots(&w, m[1]), 0, "does not know how");
        assert_eq!(plots(&w, m[2]), 0, "foraging pays far better");
        assert!(w.sim(m[0]).farming > 0.0 && w.sim(m[2]).farming == 0.0);
        let spent = w.sim(m[0]).effort(0.0);
        w.sim_mut(m[0]).farming = 0.0;
        assert!(spent < w.sim(m[0]).effort(0.0), "time in the fields is not spent foraging");
    }

    #[test]
    fn a_season_of_work_brings_one_harvest_that_lasts_the_year() {
        let (mut w, m) = world();
        for month in 0..GROWING {
            farm_stage(&mut w);
            if month == 0 {
                let sown = plots(&w, m[0]) as f32 * SEED_PER_PLOT;
                assert!((w.sim(m[0]).grain - (3.0 - sown)).abs() < 1e-5, "seed comes out of the grain");
                w.sim_mut(m[0]).grain = 0.0;
            }
            w.month += 1;
        }
        let grain = w.sim(m[0]).grain;
        let seed = w.sim(m[0]).seed;
        assert!(seed > 1.0 && seed < BEST_SEED, "each harvest is a little better");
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
        w.land.crops.iter_mut().for_each(|c| *c *= WILD_SEED);
        assert!(w.land.capacity_of(&cells) < 1.2 * all, "wild seed gains little");
        w.land.crops.iter_mut().for_each(|c| *c /= WILD_SEED);
        assert!(cells.iter().all(|&c| w.land.room(c) == 0));
        let held = plots(&w, m[0]);
        clear(&mut w, m[1], 1);
        assert_eq!(plots(&w, m[1]), 0, "no land left");
        abandon(&mut w, m[0], held, &mut Vec::new());
        assert_eq!(w.land.wild_capacity(&cells), wild);
        assert!(w.sim(m[0]).fields.is_empty());
    }

    #[test]
    fn the_eldest_son_keeps_the_land_and_his_sister_gets_grain() {
        let (mut w, m) = world();
        w.cfg.inheritance = true;
        w.cfg.farming = true;
        let tribe = w.sim(m[0]).tribe;
        w.heirship.insert(tribe, crate::inheritance::Custom { split: 0.0, sons: 1.0, usual: 10.0, open: 0.0 });
        w.sim_mut(m[0]).children = m[1..].to_vec();
        for &id in &m[1..] {
            w.sim_mut(id).sex = Sex::Male;
            w.sim_mut(id).grain = 0.0;
        }
        w.sim_mut(m[1]).sex = Sex::Female;
        w.sim_mut(m[2]).age = w.sim(m[3]).age + 1;
        clear(&mut w, m[0], 3);
        w.sim_mut(m[0]).alive = false;
        inherit(&mut w, m[0]);
        assert_eq!((plots(&w, m[2]), w.sim(m[2]).grain), (3, 2.0));
        assert_eq!((plots(&w, m[1]), w.sim(m[1]).grain), (0, 1.0));
        assert_eq!(w.sim(m[3]).grain, 0.0);
        let t = &w.stats.inheritance;
        assert_eq!((t.scarce.heirs, t.scarce.shared, t.dowries), (1, 0, 1));
    }

    #[test]
    fn fields_stay_in_the_household_and_are_lost_with_the_land() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).sex = Sex::Male;
        w.sim_mut(m[1]).sex = Sex::Female;
        marriage::marry(&mut w, m[0], m[1]);
        for &id in &m {
            w.sim_mut(id).grain = 0.0;
        }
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
        (w.sim_mut(m[2]).foraged, w.sim_mut(m[2]).brought) = (5.0, 5.0);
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
        assert!(knows(m[3]) && tech::knows(w.sim(m[3]).knows, Tech::GrindingStone), "shown how to grind it too");
    }

    #[test]
    fn a_hungry_family_opens_the_granary() {
        let (mut w, m) = world();
        let id = m[0];
        let ration = |w: &mut World, hunger: f32| {
            (w.sim_mut(id).grain, w.sim_mut(id).starvation) = (6.0, hunger);
            rations(w, &[id])[0]
        };
        let (even, hungry) = (ration(&mut w, -0.5), ration(&mut w, 0.5));
        let need = food::need(&w, id);
        assert!(even < need && (hungry - need).abs() < 1e-4, "{even} {hungry} {need}");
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
        w.land.fertility.fill(1.0);
        assert_eq!(crop_yield(&w.land, 0, 1.0), 1.0);
        assert!(crop_yield(&w.land, 0, 0.7) < 0.7);
    }

    #[test]
    fn fields_are_kept_through_a_good_year_while_they_pay() {
        let (mut w, m) = world();
        let plenty = 1.3 * food::need(&w, m[0]);
        for &id in &m[..2] {
            (w.sim_mut(id).foraged, w.sim_mut(id).brought) = (plenty, plenty);
        }
        clear(&mut w, m[0], 1);
        assert!(wanted_plots(&w, &[m[0]]) > 1, "not short, but farming pays: grow all they need");
        assert!(wanted_plots(&w, &[m[1]]) > 0, "and others start, short or not");
        (w.sim_mut(m[0]).foraged, w.sim_mut(m[0]).brought) = (5.0, 5.0);
        assert_eq!(wanted_plots(&w, &[m[0]]), 0, "foraging pays far better");
    }

    #[test]
    fn retry_sows_only_the_plots_harrying_kept_bare() {
        let cfg = Config { war_ravages: true, crop_diversity: true, founding_tribes: 2, ..Config::bare() };
        let mut w = World::new(cfg, 11);
        let leader = w.tribes[0].members[0];
        let farmer = w.tribes[1].members[0];
        let (harried, clear) = (w.tribes[1].cells[0], w.tribes[0].cells[0]);
        let field = Field { cell: harried, kind: Crop::Grain, plots: 2, sown: None, growth: 0.0, seed: 1.0,
            density: 1.0, manure: 0.0, soil: None, titled: true, fallow: 0, sow_again: None };
        let standing = Field { cell: clear, kind: Crop::Pulses, sown: Some(3), growth: 0.4, ..field };
        w.sim_mut(farmer).fields = vec![field, standing];
        w.sim_mut(farmer).grain = 10.0;
        w.sim_mut(farmer).strains = [1.0, 1.0];
        let war = crate::ravages::begin(&mut w, 0, 1, leader, true);
        crate::ravages::waste(&mut w, war, 1, harried, 1.0, false, true);
        crate::ravages::end_siege(&mut w, war);
        w.month += 1;
        assert!(!sow(&mut w, &[farmer]));
        assert_eq!(w.ravages.tally.sowings_disrupted, 2);
        assert_eq!(w.sim(farmer).fields[0].sow_again, Some(w.month + 1));
        assert_eq!(w.sim(farmer).fields[1], standing);

        // Planning set this piece aside to rest, even though it is on the same parcel.
        let fallow = Field { kind: Crop::Tubers, fallow: 1, ..field };
        w.sim_mut(farmer).fields.push(fallow);
        w.month += 1;
        crate::ravages::dawn(&mut w);
        assert!(sow_fields(&mut w, &[farmer], true));
        let fields = &w.sim(farmer).fields;
        assert_eq!(fields[..2], [standing, fallow]);
        assert!(fields[2..].iter().all(|f| f.sown == Some(0) && f.sow_again.is_none()));
        assert_eq!(fields[2..].iter().map(|f| f.plots).sum::<u32>(), 2);
        assert_eq!(w.ravages.tally.sowings_disrupted, 2);
        assert!(!sow_fields(&mut w, &[farmer], true));
    }

    #[test]
    fn good_seed_is_kept_through_years_without_sowing_unless_people_starve() {
        let (mut w, m) = world();
        w.sim_mut(m[1]).seed = WILD_SEED;
        for _ in 0..60 {
            rations(&mut w, &m);
            w.month += 1;
        }
        let s = w.sim(m[0]);
        assert!(s.grain >= SEED_STOCK && s.seed == 1.0);
        assert!(w.sim(m[1]).grain < 0.5, "wild grain is just eaten");
        w.sim_mut(m[0]).starvation = 2.0;
        for _ in 0..60 {
            rations(&mut w, &m);
            w.month += 1;
        }
        assert!(!holds_seed(w.sim(m[0])), "famine loses it");
    }

    #[test]
    fn children_take_seed_with_them_when_they_set_up_house() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).mother = Some(m[1]);
        w.sim_mut(m[0]).grain = 0.0;
        set_up_house(&mut w, m[0]);
        let s = w.sim(m[0]);
        assert_eq!((s.grain, s.seed), (1.5, 1.0), "half of what the parent has, at most");
        assert_eq!(w.sim(m[1]).grain, 1.5);
        w.sim_mut(m[2]).mother = Some(m[3]);
        w.sim_mut(m[2]).grain = 0.0;
        w.sim_mut(m[3]).seed = WILD_SEED;
        set_up_house(&mut w, m[2]);
        assert_eq!(w.sim(m[2]).grain, 0.0, "no good seed to give");
    }

    #[test]
    fn exiles_leave_their_fields_and_most_grain_to_kin() {
        let (mut w, m) = world();
        for &id in &m {
            w.sim_mut(id).grain = 0.0;
        }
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

    #[test]
    fn the_first_farmers_gather_wild_seed_from_their_reserves() {
        let (mut w, m) = world();
        for (id, reserves) in [(m[0], 1.0), (m[1], 0.0)] {
            clear(&mut w, id, 1);
            w.sim_mut(id).grain = 0.0;
            w.sim_mut(id).starvation = -reserves;
        }
        assert!(sow(&mut w, &[m[0]]));
        let s = w.sim(m[0]);
        assert_eq!((s.fields[0].seed, s.fields[0].density), (WILD_SEED, 1.0), "their old strain went with the grain");
        assert!((s.starvation - (SEED_PER_PLOT - 1.0)).abs() < 1e-6);
        assert!(!sow(&mut w, &[m[1]]), "someone without reserves or grain has nothing to sow");
        // Half the seed, half the field.
        clear(&mut w, m[2], 2);
        w.sim_mut(m[2]).grain = SEED_PER_PLOT;
        w.sim_mut(m[2]).starvation = 0.0;
        assert!(sow(&mut w, &[m[2]]));
        assert!((w.sim(m[2]).fields[0].density - 0.5).abs() < 1e-5);
    }

    #[test]
    fn seed_is_set_aside_after_the_harvest_unless_people_starve() {
        let left = |starvation: f32| {
            let (mut w, m) = world();
            clear(&mut w, m[0], 2);
            w.month += 11;
            w.sim_mut(m[0]).grain = 2.0 * SEED_PER_PLOT;
            w.sim_mut(m[0]).starvation = starvation;
            (rations(&mut w, &m)[0], w.sim(m[0]).grain)
        };
        assert_eq!(left(0.5).0, 0.0, "they go hungry rather than eat their seed");
        assert!(left(1.5).0 > 0.0, "up to a point");
    }

    #[test]
    fn good_seed_passes_on_with_grain_and_as_a_gift() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).seed = 0.4;
        w.sim_mut(m[0]).grain = 1.0;
        let s = w.sim_mut(m[0]);
        add_grain(s, 3.0, 0.8);
        assert!((s.seed - 0.7).abs() < 1e-6 && s.grain == 4.0, "mixed by weight");
        w.sim_mut(m[1]).grain = 0.0;
        w.sim_mut(m[2]).traits.set(crate::genes::Trait::Generosity, 100.0);
        for _ in 0..100 {
            if w.stats.seed_gifts == 0 {
                seek_seed(&mut w, &[m[1]], &[m[2]]);
            }
        }
        assert_eq!((w.sim(m[1]).grain, w.sim(m[1]).seed), (SEED_PER_PLOT, 1.0));
        assert!((w.sim(m[2]).grain - (3.0 - SEED_PER_PLOT)).abs() < 1e-6);
    }

    #[test]
    fn crops_wear_out_soil_and_rest_and_dung_restore_it() {
        let (mut w, m) = world();
        w.cfg.soil = true;
        let cell = w.tribe.cells[0];
        w.tribe.camp = cell;
        let field = Field { cell, plots: 2, sown: Some(0), growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: Some(1.0), titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        let mut after = |field: Field, herd: f32, years: u32| {
            w.sim_mut(m[0]).herd[0] = herd;
            w.sim_mut(m[0]).fields = vec![field];
            for month in 0..12 * years {
                // In the ground for all of the growing season but the harvest month.
                let growing = month % 12 < GROWING - 1;
                w.sim_mut(m[0]).fields[0].sown = field.sown.filter(|_| growing);
                dung(&mut w, m[0]);
            }
            w.sim(m[0]).fields[0].soil.unwrap()
        };
        let (one, ten) = (after(field, 0.0, 1), after(field, 0.0, 10));
        assert!(one > 0.75 && one < 0.9 && ten < 0.35 && ten > 0.0, "{one} {ten}");
        let kept = after(field, 100.0, 10);
        assert!((kept - DUNGED).abs() < 0.1, "{kept}");
        let worn = Field { soil: Some(0.2), sown: None, ..field };
        let (some, long) = (after(worn, 0.0, 3), after(worn, 0.0, 25));
        assert!(some < 0.5 && long > 0.9, "{some} {long}");
        assert!(worn.richness() < 1.0 && field.richness() > 1.0);
    }

    #[test]
    fn worn_fields_are_left_for_fresh_ground_and_the_land_remembers() {
        let (mut w, m) = world();
        w.cfg.soil = true;
        let head = m[0];
        w.sim_mut(head).knows = tech::with(&[Tech::Cultivation]);
        clear(&mut w, head, 2);
        let cell = w.sim(head).fields[0].cell;
        assert_eq!(w.sim(head).fields[0].soil, Some(1.0), "new ground is fresh");
        assert_eq!(shift(&mut w, &[head], &mut Vec::new()), 0, "nothing better to be had");
        w.sim_mut(head).fields[0].soil = Some(0.1);
        assert_eq!(shift(&mut w, &[head], &mut Vec::new()), 2);
        assert_eq!(plots(&w, head), 2);
        assert!(soil_of(w.sim(head).fields.iter()) > 0.9);
        assert_eq!(w.land.resting[cell], vec![Resting { plots: 2, soil: 0.1, months: 0 }]);
        // Nobody clears it again while there is better.
        assert!(w.land.room(cell) <= 2 || ground(&w.land, cell).1 == 1.0);
        let bare = w.land.wild_area(cell);
        w.sim_mut(head).fields.clear();
        // Fields whose holder is gone are left to rest too.
        survey(&mut w);
        let old = |w: &World| w.land.resting.iter().flatten().map(|r| r.plots).sum::<u32>();
        assert_eq!(old(&w), 4);
        (0..120).for_each(|_| survey(&mut w));
        assert_eq!(old(&w), 2, "those hardly worn are wild again");
        let r = w.land.resting[cell].iter().find(|r| r.soil < 0.9).unwrap();
        assert!(r.soil > 0.5 && w.land.wild_area(cell) > bare, "{r:?}");
    }

    #[test]
    fn animals_penned_on_the_fields_make_them_yield_more() {
        let (mut w, m) = world();
        let cell = 0;
        w.sim_mut(m[0]).camp = cell;
        w.tribe.camp = cell;
        let field = Field { cell, plots: 2, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(m[0]).fields = vec![field];
        let plain = crop_on(&w, &[m[0]], 1.0, cell, USUAL_SOIL);
        dung(&mut w, m[0]);
        assert_eq!(w.sim(m[0]).fields[0].manure, 0.0);
        w.sim_mut(m[0]).herd = [20.0, 0.0, 0.0];
        assert!(crop_on(&w, &[m[0]], 1.0, cell, USUAL_SOIL) > 1.1 * plain, "and people reckon with it");
        (0..60).for_each(|_| dung(&mut w, m[0]));
        let half = w.sim(m[0]).fields[0].richness();
        assert!((half - (1.0 + MANURE / 2.0)).abs() < 0.02, "20 goats do for half of 2 plots: {half}");
        w.sim_mut(m[0]).herd = [0.0, 40.0, 0.0];
        (0..60).for_each(|_| dung(&mut w, m[0]));
        assert!((w.sim(m[0]).fields[0].richness() - 1.0 - MANURE).abs() < 0.02, "no more than so much");
        w.sim_mut(m[0]).herd = [0.0, 0.0, 0.0];
        (0..60).for_each(|_| dung(&mut w, m[0]));
        assert!(w.sim(m[0]).fields[0].richness() < 1.01, "it washes out");
    }

    /// The usual world, with some of its four founding tribes farming.
    fn usual(farming_tribes: u32, seed: u64) -> World {
        World::new(Config { farming_tribes, ..Config::flat() }, seed)
    }

    fn farmers(w: &World, t: usize) -> usize {
        w.tribes[t].members.iter().filter(|&&id| plots(w, id) > 0).count()
    }

    #[test]
    fn some_founding_tribes_start_as_farmers_and_the_rest_as_ever() {
        let (plain, w) = (usual(0, 1), usual(2, 1));
        assert!(plain.sims.iter().all(|s| s.fields.is_empty() && s.grain == 0.0 && s.knows == 0));
        assert!(plain.stats.first_farm.is_none() && plain.land.plots.iter().all(|&n| n == 0));
        for (t, tribe) in w.tribes.iter().enumerate() {
            for &id in &tribe.members {
                let (s, before) = (w.sim(id), plain.sim(id));
                if t < 2 {
                    assert_eq!(plots(&w, id), FOUNDING_PLOTS);
                    assert!([Tech::GrindingStone, Tech::Cultivation, Tech::Granary].iter().all(|&k| tech::knows(s.knows, k)));
                    assert!(tech::has(&s.goods, Artifact::GrindingStone) && s.skills[skills::FARMING] == FOUNDING_SKILL);
                    assert!(s.grain >= FOUNDING_GRAIN && s.seed > WILD_SEED && tribe.cells.contains(&s.camp));
                    assert!(s.fields.iter().all(|f| w.land.owner[f.cell] == tribe.id && f.soil == Some(FOUNDING_SOIL)));
                } else {
                    assert_eq!(format!("{s:?}"), format!("{before:?}"), "foragers are who they would have been");
                }
            }
        }
        // Every plot is on the books, and no parcel is cleared beyond its limit.
        let empty = w.land.room(w.land.plots.iter().position(|&n| n == 0).unwrap());
        assert_eq!(w.land.plots.iter().sum::<u32>(), 2 * 20 * FOUNDING_PLOTS);
        assert!(w.land.plots.iter().all(|&n| n <= empty));
        assert_eq!(w.rng, plain.rng, "no draws");
        let all = usual(4, 1);
        assert!((0..4).all(|t| farmers(&all, t) == 20));
        assert!((0..4).all(|t| farmers(&usual(9, 1), t) == 20), "no more than there are");
    }

    #[test]
    fn nobody_starts_farming_in_a_world_without_it() {
        let run = |farming_tribes: u32| {
            let mut w = World::new(Config { farming: false, farming_tribes, ..Config::flat() }, 1);
            assert!(w.sims.iter().all(|s| s.fields.is_empty() && s.knows == 0));
            (0..24).for_each(|_| w.step_month());
            w.fingerprint()
        };
        assert_eq!(run(0), run(4));
    }

    #[test]
    fn founding_farmers_arrive_in_step_with_the_seasons() {
        assert_eq!([SOWING, 0, 5, 6, 7, 10].map(standing_since), [None, Some(1), Some(6), Some(7), None, None]);
        let (mut growing, mut bare) = (0, 0);
        for seed in 0..12 {
            let mut w = usual(4, seed);
            for t in 0..4 {
                w.activate(t);
                let sown = standing_since(local_month(&w));
                for &id in &w.tribe.members {
                    let s = w.sim(id);
                    assert!(s.fields.iter().all(|f| f.sown == sown && (f.growth > 0.0) == sown.is_some()));
                    let seed = if sown.is_some() { 0.0 } else { FOUNDING_PLOTS as f32 * SEED_PER_PLOT };
                    assert!((s.grain - FOUNDING_GRAIN - seed).abs() < 1e-5);
                }
                if sown.is_some() { growing += 1 } else { bare += 1 }
                w.activate(t);
            }
        }
        assert!(growing > 0 && bare > 0, "{growing} {bare}");
    }

    #[test]
    fn founding_farmers_go_on_farming() {
        for seed in [3, 4, 6] {
            let mut w = World::new(Config { farming_tribes: 2, ..Config::flat().lawful() }, seed);
            let mut harvested = Vec::new();
            for _ in 0..15 {
                let before = w.stats.crops;
                (0..12).for_each(|_| w.step());
                harvested.push(w.stats.crops - before);
            }
            assert!(harvested.iter().all(|&h| h > 50.0), "a harvest every year: {harvested:?}");
            assert!(w.stats.seed_sown > 0.0);
            for root in 0..2 {
                let line: Vec<&Sim> = w.landed().filter(|t| w.root_of(t.id) == Some(root)).flat_map(|t| w.tribe_population(t)).collect();
                let farmed = line.iter().map(|s| s.sources[diet::CROPS]).sum::<f32>() / line.len().max(1) as f32;
                assert!(line.len() >= 20 && farmed > 0.25, "seed {seed}, line {root}: {} people, {farmed}", line.len());
                assert!(line.iter().any(|s| !s.fields.is_empty()));
            }
        }
    }

    #[test]
    fn founding_farmers_never_hold_their_fields_sacred() {
        let mut groves = 0;
        for seed in 0..12 {
            let mut w = usual(4, seed);
            w.step_month();
            for t in &w.tribes {
                groves += t.groves.len();
                assert!(t.groves.iter().all(|&c| w.land.plots[c] == 0 && t.members.iter().all(|&m| w.sim(m).camp != c)));
            }
        }
        assert!(groves > 0);
    }

    #[test]
    fn founding_farmers_know_all_paleolithic_techs() {
        let paleo = [
            Tech::Cordage,
            Tech::SpearThrower,
            Tech::Bow,
            Tech::Nets,
            Tech::GrindingStone,
            Tech::Smoking,
            Tech::Herbalism,
            Tech::Clothing,
            Tech::Fire,
            Tech::Cultivation,
            Tech::Granary,
        ];
        let w = usual(2, 1);
        for t in 0..2 {
            for &id in &w.tribes[t].members {
                for &tech in &paleo {
                    assert!(tech::knows(w.sim(id).knows, tech), "farmer lacks {tech:?}");
                }
                assert!(!tech::knows(w.sim(id).knows, Tech::Husbandry));
                assert!(!tech::knows(w.sim(id).knows, Tech::BronzeWeapon));
            }
        }
        // Non-farming tribes still start with nothing unlocked.
        for t in 2..w.tribes.len() {
            for &id in &w.tribes[t].members {
                assert_eq!(w.sim(id).knows, 0);
            }
        }
        // Respects --no-fire.
        let no_fire = World::new(Config { farming_tribes: 1, fire: false, ..Config::flat() }, 1);
        assert!(no_fire.tribes[0].members.iter().all(|&id| !tech::knows(no_fire.sim(id).knows, Tech::Fire)));
    }
}
