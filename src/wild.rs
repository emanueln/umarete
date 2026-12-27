//! Wild food that runs out: big game, small game and fish, and plants.
//!
//! Every parcel has some of each, in a mix that varies from place to place.
//! What people take shrinks the stock and what is left grows back, big game
//! slowest. Stocks yield most when about half full: below that, taking more
//! today means less for years. People split their month between the three by
//! what has paid lately, by what they are good at and have the tools for, and
//! by custom, so good hunters can empty a valley and then have to gather.

use crate::maths::Maths;
use crate::skills;
use crate::belief;
use crate::camp;
use crate::culture;
use crate::diet;
use crate::farm;
use crate::food::{self, FOOD_PER_CAPACITY};
use crate::genes::Trait;
use crate::guard;
use crate::land::{Land, Terrain};
use crate::physique;
use crate::marriage;
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::tech::{self, Tech};
use crate::world::World;
use rand::Rng;
use rand::seq::SliceRandom;

pub const SOURCES: usize = 3;
pub const BIG: usize = 0;
pub const SMALL: usize = 1;
pub const PLANTS: usize = 2;
pub const NAMES: [&str; SOURCES] = ["big game", "small game and fish", "plants"];

/// Each source's average share of the wild food.
pub const SHARE: [f32; SOURCES] = [0.3, 0.25, 0.45];
/// How much those shares vary from place to place, before smoothing.
const MIX_SPREAD: f32 = 0.9;
/// Monthly growth of a source when nearly gone: a herd takes over a decade to
/// come back, plants a couple of years.
const REGROWTH: [f32; SOURCES] = [0.025, 0.08, 0.2];
/// What could be taken from untouched land in a month, next to what it can
/// keep giving. Small game and plants near a camp are soon picked over, so what
/// people find day to day is far less than that.
const ABUNDANCE: [f32; SOURCES] = [3.5, 9.0, 8.0];
/// Share of the difference to neighbouring parcels that wanders in each month.
const WANDERING: f32 = 0.01;
/// How much of a parcel is picked over by taking a whole month's offer, and
/// the share of that which is back each month. Herds of big game only have
/// their stock, which takes years to come back.
const PICKING: [f32; SOURCES] = [0.0, 1.0, 1.0];
const RIPENING: f32 = 0.15;
/// How sharply people turn to what pays best.
const CHOOSINESS: f32 = 2.0;
/// Effort of an adult of middling ability, as in `Sim::effort`.
const EFFORT: f32 = 3.0;
/// Share of parcels where wild grain grows, and of the plant food there.
const GRAIN_PARCELS: f32 = 0.25;
const GRAIN_SHARE: f32 = 0.5;
/// How much of each source some kinds of ground have, next to the plains, and
/// how much more small game and fish there are on a river or a coast.
const FOREST: [f32; SOURCES] = [1.35, 1.0, 1.3];
const HILLS: [f32; SOURCES] = [1.1, 1.0, 0.85];
const MOUNTAIN: [f32; SOURCES] = [0.85, 0.85, 0.4];
const DESERT: [f32; SOURCES] = [0.45, 0.45, 0.3];
const FISH: f32 = 1.4;
const RIVER_FISH: f32 = 1.35;
/// How much likelier wild grain is to grow on a river and on the plains than elsewhere.
const RIVER_GRAIN: f32 = 1.4;
const PLAINS_GRAIN: f32 = 1.2;
/// Months of the local year in which wild grain is ripe.
const GRAIN_RIPE: std::ops::Range<u32> = 4..7;
/// Months a controlled burn keeps feeding the regrowth pulse.
pub const BURN_MONTHS: u32 = 9;
/// Monthly chance the active tribe burns a parcel, when a knower with the month free is picked.
const BURN_RATE: f64 = 0.05;
/// Chance a controlled burn escapes to a neighbouring parcel.
const ESCAPE_CHANCE: f64 = 0.10;
/// Share of each stock a burn leaves standing: plants are scorched away, game mostly driven off.
const BURN_STOCK: [f32; SOURCES] = [0.75, 0.50, 0.25];
/// Regrowth multiplier on burned land, per source (big game instead wanders in, below).
const BURN_REGROWTH: [f32; SOURCES] = [1.0, 1.5, 2.0];
/// Big game drawn into burned land: their wandering is multiplied by this while the pulse lasts.
const BURN_WANDERING: f32 = 4.0;
/// Extra offer on burned land at the pulse's peak, per source, fading as it expires.
const BURN_OFFER: [f32; SOURCES] = [0.20, 0.40, 0.60];

/// The wild food on every parcel.
pub struct Wild {
    /// Share of the parcel's wild food each source makes up.
    pub mix: Vec<[f32; SOURCES]>,
    /// How full each source is, 0 to 1.
    pub stock: Vec<[f32; SOURCES]>,
    /// How far each source is picked over for now, 0 to 1: the ripe plants
    /// gathered and the small game trapped or scared off.
    pub picked: Vec<[f32; SOURCES]>,
    /// Share of the plant food that is wild grain, which keeps.
    pub grain: Vec<f32>,
    /// How much wild food the kind of ground gives next to what its fertility
    /// says, 1 on average over a map; and 1 everywhere where terrain is off.
    pub lush: Vec<f32>,
}

/// How much of each source a parcel has for the kind of ground it is.
fn habitat(land: &Land, c: usize) -> [f32; SOURCES] {
    if !land.hex {
        return [1.0; SOURCES];
    }
    let mut has = match land.terrain[c] {
        Terrain::Plains => [1.0; SOURCES],
        Terrain::Forest => FOREST,
        Terrain::Hills => HILLS,
        Terrain::Mountain => MOUNTAIN,
        Terrain::Desert => DESERT,
        Terrain::Sea => return [0.0; SOURCES],
    };
    if land.is_coastal(c) {
        has[SMALL] *= FISH;
    } else if land.has_river(c) {
        has[SMALL] *= RIVER_FISH;
    }
    has
}

impl Wild {
    /// Untouched land.
    pub fn new(land: &Land, rng: &mut impl Rng) -> Self {
        let parcels = land.len();
        let vary: [Vec<f32>; SOURCES] = std::array::from_fn(|_| land.smooth_noise(MIX_SPREAD, rng));
        let (mix, mut lush): (Vec<[f32; SOURCES]>, Vec<f32>) = (0..parcels)
            .map(|c| {
                let (usual, habitat): ([f32; SOURCES], _) = (std::array::from_fn(|k| SHARE[k] * vary[k][c]), habitat(land, c));
                let raw: [f32; SOURCES] = std::array::from_fn(|k| usual[k] * habitat[k]);
                let total: f32 = raw.iter().sum();
                if total > 0.0 { (raw.map(|x| x / total), total / usual.iter().sum::<f32>()) } else { ([0.0; SOURCES], 0.0) }
            })
            .unzip();
        if land.hex {
            // The whole map feeds as many as it would without all this.
            let all: f32 = lush.iter().zip(land.fertility.iter()).map(|(l, f)| l * f).sum();
            let scale = land.fertility.iter().sum::<f32>() / all.max(1e-6);
            lush.iter_mut().for_each(|l| *l *= scale);
        }
        let mut stands = land.smooth_noise(1.0, rng);
        if land.hex {
            for (c, x) in stands.iter_mut().enumerate() {
                *x *= match land.terrain[c] {
                    _ if land.has_river(c) => RIVER_GRAIN,
                    Terrain::Plains => PLAINS_GRAIN,
                    Terrain::Sea => 0.0,
                    _ => 1.0,
                };
            }
        }
        let mut sorted: Vec<f32> = (0..parcels).filter(|&c| !land.is_sea(c)).map(|c| stands[c]).collect();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let bar = sorted[((sorted.len() as f32 * GRAIN_PARCELS) as usize).min(sorted.len() - 1)];
        let grain = stands.iter().map(|&x| if x > bar { GRAIN_SHARE } else { 0.0 }).collect();
        let stock = (0..parcels).map(|c| if land.is_sea(c) { [0.0; SOURCES] } else { [1.0; SOURCES] }).collect();
        Wild { mix, stock, picked: vec![[0.0; SOURCES]; parcels], grain, lush }
    }

    /// Share of what a parcel's wild food could sustain that it still can.
    pub fn health(&self, c: usize) -> f32 {
        (0..SOURCES).map(|k| self.mix[c][k] * sustains(self.stock[c][k])).sum()
    }
}

/// What a stock can keep giving, next to the most it could. A fuller stock
/// can be brought down to half and then yields the most.
fn sustains(stock: f32) -> f32 {
    if stock >= 0.5 { 1.0 } else { 4.0 * stock * (1.0 - stock) }
}

/// Food a source on a parcel can keep giving each month, at best, in an
/// average month.
fn sustainable(land: &Land, wild: &Wild, c: usize, k: usize) -> f32 {
    land.wild_area(c) * wild.mix[c][k] * FOOD_PER_CAPACITY
}

/// The food a full stock of a source holds.
pub fn whole(land: &Land, wild: &Wild, c: usize, k: usize) -> f32 {
    4.0 * sustainable(land, wild, c, k) / REGROWTH[k]
}

/// Share of a parcel's wild food left by herds crowding it out, where wild
/// food doesn't run out.
pub fn spared(crowded_out: &[f32; SOURCES]) -> f32 {
    1.0 - SHARE.iter().zip(crowded_out).map(|(s, x)| s * x).sum::<f32>()
}

/// A month's regrowth everywhere, with some animals and seed wandering in from
/// next door. Recently burned land regrows faster (ash and open ground) and
/// draws big game in; the pulse fades over `BURN_MONTHS`. Where herds graze,
/// stocks grow back less far.
pub fn regrow(land: &mut Land) {
    let Some(mut wild) = land.wild.take() else { return };
    let before = wild.stock.clone();
    for (c, stock) in wild.stock.iter_mut().enumerate() {
        if land.is_sea(c) {
            continue;
        }
        let around = land.neighbours(c);
        let around = || around.iter().filter(|&&n| !land.is_sea(n));
        let burned = land.burned.get(c).copied().unwrap_or(0) > 0;
        for k in 0..SOURCES {
            let s = before[c][k];
            let next_door = around().map(|&n| before[n][k]).sum::<f32>() / around().count().max(1) as f32;
            let growth = if burned { REGROWTH[k] * BURN_REGROWTH[k] } else { REGROWTH[k] };
            let wandering = if burned && k == BIG { WANDERING * BURN_WANDERING } else { WANDERING };
            stock[k] = (s + growth * s * (land.uncrowded(c, k) - s) + wandering * (next_door - s)).clamp(0.0, 1.0);
        }
    }
    for picked in wild.picked.iter_mut().flatten() {
        *picked *= 1.0 - RIPENING;
    }
    for b in &mut land.burned {
        *b = b.saturating_sub(1);
    }
    land.wild = Some(wild);
}

/// How much of the burn pulse is left on a parcel, 1 at the burn to 0 when it expires.
fn burn_frac(land: &Land, c: usize) -> f32 {
    land.burned.get(c).copied().unwrap_or(0) as f32 / BURN_MONTHS as f32
}

/// Burn one parcel: what is standing is scorched away or driven off, and the
/// regrowth pulse starts. Returns false if the land has no wild stocks to burn
/// (depletion off) or the parcel is already in its pulse.
pub(crate) fn apply_burn(land: &mut Land, c: usize) -> bool {
    if land.burned.get(c).copied().unwrap_or(0) > 0 {
        return false;
    }
    {
        let Some(wild) = &mut land.wild else { return false };
        for k in 0..SOURCES {
            wild.stock[c][k] *= BURN_STOCK[k];
        }
    }
    land.burned[c] = BURN_MONTHS;
    true
}

/// What an escaped fire does to the parcel it reaches: fields there are lost
/// and a palisade is half burned away. The pulse itself is left to regrow.
fn damage_escaped(world: &mut World, cell: usize) {
    world.land.fort[cell] = (world.land.fort[cell] - 0.5).max(0.0);
    for sim in world.sims.iter_mut() {
        if sim.fields.is_empty() {
            continue;
        }
        let held = std::mem::take(&mut sim.fields);
        for f in held {
            if f.cell == cell {
                world.land.plots[cell] = world.land.plots[cell].saturating_sub(f.plots);
                let crops = &mut world.land.crops[cell];
                *crops = (*crops - f.worth()).max(0.0);
                farm::lay_down(&mut world.land, cell, f.plots, f.soil);
            } else {
                sim.fields.push(f);
            }
        }
    }
}

/// Controlled burning: a fire-knower with the month free may burn the nearest
/// unfarmed, unburned parcel of the tribe's land to their camp. It costs the
/// quarter-month of tinkering time, and one burn in ten escapes to a neighbour.
pub fn burn_stage(world: &mut World) {
    if !world.cfg.fire || !world.cfg.depletion || world.land.wild.is_none() || world.tribe.outcast.is_some() {
        return;
    }
    let month = world.month;
    let candidates: Vec<SimId> = world
        .tribe
        .members
        .iter()
        .copied()
        .filter(|&id| {
            let s = world.sim(id);
            s.alive
                && s.is_adult()
                && !s.is_bound(month)
                && !s.tinkering
                && s.starvation <= 0.0
                && tech::knows(s.knows, Tech::Fire)
        })
        .collect();
    let Some(&burner) = candidates.choose(&mut world.rng) else { return };
    if !world.rng.gen_bool(BURN_RATE) {
        return;
    }
    let camp = world.sim(burner).camp;
    let nearest = |world: &World, c: usize| if camp == camp::NO_CAMP { 0 } else { camp::distance(world, camp, c) };
    let targets: Vec<usize> = world
        .tribe
        .cells
        .iter()
        .copied()
        .filter(|&c| world.land.burned[c] == 0 && world.land.plots[c] == 0 && !world.tribe.groves.contains(&c))
        .collect();
    let Some(near) = targets.iter().map(|&c| nearest(world, c)).min() else { return };
    let near: Vec<usize> = targets.into_iter().filter(|&c| nearest(world, c) == near).collect();
    let Some(&cell) = near.choose(&mut world.rng) else { return };
    let (burner_id, tribe_id) = (burner, world.tribe.id);
    let burner = world.sim_mut(burner);
    burner.tinkering = true;
    burner.prestige += 1.0;
    if !apply_burn(&mut world.land, cell) {
        return;
    }
    world.stats.fires_set += 1;
    if world.chronicle_first_burn(tribe_id) {
        let text = format!("{} set the first controlled burn of the {}", crate::world::person(burner_id), crate::world::people(tribe_id));
        world.chronicle(crate::world::ChronicleKind::Discovery, 1, tribe_id, text);
    }
    if world.rng.gen_bool(ESCAPE_CHANCE) {
        let around: Vec<usize> = world.land.neighbours(cell).into_iter().filter(|&n| !world.land.is_sea(n)).collect();
        if let Some(&next) = around.choose(&mut world.rng) && apply_burn(&mut world.land, next) {
            world.stats.fires_escaped += 1;
            let (owner, mine) = (world.land.owner[next], world.tribe.id);
            damage_escaped(world, next);
            if owner != crate::land::NO_OWNER && owner != mine {
                world.shift_relation(mine, owner, -0.05);
            }
        }
    }
}

/// How good someone is at each source, 1 for middling ability without tools:
/// big game takes a strong and steady hand and long legs, small game a quick one and
/// knowing its ways, and plants knowing what grows where and when.
fn aptitude(s: &Sim) -> [f32; SOURCES] {
    let [strength, dexterity, wits] = [Trait::Strength, Trait::Dexterity, Trait::Intelligence].map(|t| s.t(t));
    let mut able = [strength + dexterity, dexterity + wits, 2.0 * wits].map(|x| 0.5 + x / 200.0);
    able[BIG] *= physique::chase(s);
    std::array::from_fn(|k| able[k] * tech::source_bonus(s.knows, &s.goods, k) * skills::effect(s, if k == PLANTS { skills::GATHERING } else { skills::HUNTING }))
}

/// How custom pushes someone towards each source: where work is divided, men
/// hunt big game and women gather.
fn custom(s: &Sim, division: f32) -> [f32; SOURCES] {
    let lean = if s.is_female() { -division } else { division };
    [1.0 + lean, 1.0, 1.0 - lean]
}

/// How someone splits their month between the sources, by what each brings and
/// what that is worth to them.
fn split(s: &Sim, division: f32, returns: &[f32; SOURCES], worth: &[f32; SOURCES]) -> [f32; SOURCES] {
    split_by(s, aptitude(s), division, returns, worth)
}

/// The same for someone as good as this at each.
fn split_by(s: &Sim, able: [f32; SOURCES], division: f32, returns: &[f32; SOURCES], worth: &[f32; SOURCES]) -> [f32; SOURCES] {
    let custom = custom(s, division);
    let pull: [f32; SOURCES] = std::array::from_fn(|k| (able[k] * custom[k] * returns[k] * worth[k]).to_the(CHOOSINESS));
    let total: f32 = pull.iter().sum();
    if total > 0.0 { pull.map(|p| p / total) } else { SHARE }
}

/// Share of their foraging someone spends on plants.
pub fn gathers(world: &World, id: SimId) -> f32 {
    let worth = if world.cfg.nutrition { diet::wild_wants(world, id) } else { [1.0; SOURCES] };
    let split = split(world.sim(id), world.tribe.customs[culture::DIVISION], &world.tribe.returns, &worth);
    match belief::shuns(world) {
        Some(shuns) => {
            let split = keep_off(split, shuns);
            split[PLANTS] / split.iter().sum::<f32>()
        }
        None => split[PLANTS],
    }
}

/// What a taboo on one source leaves of how someone splits their month: they
/// give that source less, and only part of the time goes to the others. The
/// rest is lost to walking past what others would have taken.
fn keep_off(split: [f32; SOURCES], (forbidden, strictness): (usize, f32)) -> [f32; SOURCES] {
    let kept = split[forbidden] * strictness;
    let others: f32 = (0..SOURCES).filter(|&k| k != forbidden).map(|k| split[k]).sum();
    // Someone good for nothing else takes up the rest as most people do.
    let (lean, others) = if others > 0.0 { (split, others) } else { (SHARE, 1.0 - SHARE[forbidden]) };
    std::array::from_fn(|k| if k == forbidden { split[k] - kept } else { split[k] + belief::REDIRECTED * kept * lean[k] / others })
}

/// How much of their month each member puts into each source.
fn efforts(world: &World, members: &[SimId]) -> Vec<[f32; SOURCES]> {
    let division = world.tribe.customs[culture::DIVISION];
    let shuns = belief::shuns(world);
    members
        .iter()
        .map(|&id| {
            let s = world.sim(id);
            let worth = if world.cfg.nutrition { diet::wild_wants(world, id) } else { [1.0; SOURCES] };
            let (time, able) = (EFFORT * s.working_month(), aptitude(s));
            let split = split_by(s, able, division, &world.tribe.returns, &worth);
            let split = shuns.map_or(split, |x| keep_off(split, x));
            std::array::from_fn(|k| time * able[k] * split[k])
        })
        .collect()
}

/// A camp's whole effort on each source. Without depletion there is no telling
/// them apart, and it all counts as the first.
pub fn efforts_by_source(world: &World, members: &[SimId]) -> [f32; SOURCES] {
    if world.land.wild.is_none() {
        return std::array::from_fn(|k| if k == 0 { food::effort(world, members).iter().sum() } else { 0.0 });
    }
    let efforts = efforts(world, members);
    std::array::from_fn(|k| efforts.iter().map(|e| e[k]).sum())
}

/// Food each source on a parcel has to give this month. Burned land offers more
/// of what regrows and what the fire drew in, fading as the pulse expires.
fn offers(land: &Land, wild: &Wild, c: usize) -> [f32; SOURCES] {
    let (area, burn) = (land.wild_area(c), burn_frac(land, c));
    std::array::from_fn(|k| {
        let pulse = 1.0 + BURN_OFFER[k] * burn;
        area * wild.mix[c][k] * FOOD_PER_CAPACITY * land.weather[c] * ABUNDANCE[k] * wild.stock[c][k] * (1.0 - wild.picked[c][k]) * pulse
    })
}

/// What a parcel has to give foragers of the active tribe now, of everything:
/// nothing if it is sacred to them.
pub fn standing(world: &World, c: usize) -> f32 {
    if world.tribe.groves.contains(&c) {
        return 0.0;
    }
    match &world.land.wild {
        Some(wild) => offers(&world.land, wild, c).iter().sum(),
        None => world.land.wild_capacity(&[c]),
    }
}

/// How hard the other camps of the tribe press on each of its parcels, in people.
pub fn pressed(world: &World, others: &[(usize, usize)]) -> Vec<[f32; SOURCES]> {
    let on = |c: usize| {
        others.iter().fold([0.0; SOURCES], |mut on, &(camp, people)| {
            let pulls = camp::pulls(world, camp, c);
            (0..SOURCES).for_each(|k| on[k] += people as f32 * pulls[k]);
            on
        })
    };
    world.tribe.cells.iter().map(|&c| on(c)).collect()
}

/// What the active tribe's ground has to give this month, wherever a camp stands.
pub enum Ground {
    /// All of it together, where wild food doesn't run out.
    Whole(f32),
    /// What each source offers on each of the tribe's parcels, this season; none on
    /// those sacred to them.
    Parcels(Vec<Option<[f32; SOURCES]>>),
}

pub fn ground(world: &World) -> Ground {
    let cells = &world.tribe.cells;
    let season = world.land.season_of(cells, world.month);
    match &world.land.wild {
        None => Ground::Whole((world.land.wild_capacity(&belief::open_ground(&world.tribe)) * food::FOOD_PER_CAPACITY * season).max(0.01)),
        Some(wild) => {
            let offered = |&c: &usize| (!world.tribe.groves.contains(&c)).then(|| offers(&world.land, wild, c).map(|x| x * season));
            Ground::Parcels(cells.iter().map(offered).collect())
        }
    }
}

/// Wild food `people` could expect in a month from a camp on a parcel, for this
/// much effort, getting this share of its time to foraging: from the ground in
/// reach, less what other camps take of it (`pressed`). `near` are the places of the
/// parcels in reach in the tribe's list, and how readily people go there for each source.
pub fn expected(ground: &Ground, efforts: &[f32; SOURCES], time: f32, people: usize, near: &[(usize, [f32; SOURCES])], pressed: &[[f32; SOURCES]]) -> f32 {
    let parcels = match ground {
        Ground::Whole(offered) => return offered * taken_of(efforts[0] * time / offered),
        Ground::Parcels(parcels) => parcels,
    };
    let mut ours: Vec<(f32, f32)> = Vec::with_capacity(near.len());
    (0..SOURCES)
        .map(|k| {
            // Our share of what each parcel in reach offers, and how near it is.
            ours.clear();
            for &(i, pulls) in near {
                let Some(offered) = parcels[i] else { continue };
                let pull = pulls[k];
                if pull > 0.0 {
                    let share = people as f32 * pull / (people as f32 * pull + pressed[i][k]);
                    ours.push((offered[k] * share, pull));
                }
            }
            let total: f32 = ours.iter().map(|(o, pull)| o * pull).sum();
            if total <= 0.0 {
                return 0.0;
            }
            // Each parcel gets effort by what it offers and how near it is. Those as near
            // as each other get as much for what they offer.
            let mut like: [(f32, f32); 4] = [(0.0, 0.0); 4];
            ours.iter()
                .map(|&(o, pull)| {
                    let at = like.iter().position(|x| x.0 == pull || x.0 == 0.0);
                    let taken = || taken_of(efforts[k] * time * pull / total);
                    o * at.map_or_else(taken, |at| {
                        if like[at].0 == 0.0 {
                            like[at] = (pull, taken());
                        }
                        like[at].1
                    })
                })
                .sum()
        })
        .sum()
}

/// Share of what is on offer that this much effort for each unit of it brings in.
fn taken_of(effort: f32) -> f32 {
    1.0 - (-effort).e_to()
}

/// What each member brings home from the ground around their camp. Each source
/// on each parcel gives diminishing returns, like the land as a whole does
/// without depletion, and shrinks by what is taken.
/// Ripe wild grain goes into the gatherer's own granary; the rest is returned,
/// and noted by source in `hauls`.
pub fn harvest(world: &mut World, members: &[SimId], work: &[f32], hauls: &mut [[f32; diet::SOURCES]]) -> Vec<f32> {
    let Some(mut wild) = world.land.wild.take() else { return vec![0.0; members.len()] };
    let mut by_source = vec![[0.0f32; SOURCES]; members.len()];
    let division = world.tribe.customs[culture::DIVISION];
    // Each member works only as much of the month as they need to.
    // Time on watch is not spent foraging.
    let watching = 1.0 - world.tribe.guard;
    let efforts: Vec<[f32; SOURCES]> = efforts(world, members).iter().zip(work).map(|(e, &w)| e.map(|x| x * w * watching)).collect();
    let (group, camps) = camp::grouped(world, members);
    // Each camp's share of its time left for foraging after walking and moving.
    let reach: Vec<f32> = camps.iter().map(|&c| camp::time_left(world, c)).collect();
    let reach: Vec<f32> = members.iter().zip(&group).map(|(&id, &g)| physique::reach(world, world.sim(id), reach[g]) * (1.0 - world.sim(id).moving)).collect();
    let land = &world.land;
    let season = land.season_of(&world.tribe.cells, world.month);
    let balance = balance(world, members, &efforts);
    let niches = 1.0 + culture::COMPLEMENTARITY * division * balance;
    let ripe = GRAIN_RIPE.contains(&farm::local_month(world));
    let mut food = vec![0.0f32; members.len()];
    let mut grain = vec![0.0f32; members.len()];
    let mut returns = [0.0f32; SOURCES];
    // What outcasts take from ground others hold, who notice.
    let mut missed: Vec<(usize, f32)> = Vec::new();
    // Taking from one source leaves the others as they were.
    let offered: Vec<Option<[f32; SOURCES]>> =
        world.tribe.cells.iter().map(|&c| (!world.tribe.groves.contains(&c)).then(|| offers(land, &wild, c))).collect();
    let near: Vec<Vec<(usize, [f32; SOURCES])>> = camps.iter().map(|&camp| camp::in_reach(world, camp)).collect();
    for k in 0..SOURCES {
        let on_offer: Vec<(usize, f32)> =
            world.tribe.cells.iter().zip(&offered).map(|(&c, o)| (c, o.map_or(0.0, |o| o[k] * season * niches))).collect();
        let worked: Vec<f32> = efforts.iter().zip(&reach).map(|(e, r)| e[k] * r).collect();
        let effort: f32 = worked.iter().sum();
        // Foragers go where a day out from their camp brings most, so the
        // parcels around a camp are worn down first, and camps near each other
        // get in each other's way. Even where nobody goes, count what a little
        // work would bring in.
        let mut theirs = vec![0.0f32; camps.len()];
        for (w, &g) in worked.iter().zip(&group) {
            theirs[g] += w;
        }
        let least = 0.01 / camps.len() as f32;
        // For each camp, the parcels it reaches with its share of effort on each.
        let goes: Vec<Vec<(usize, f32)>> = near
            .iter()
            .map(|near| {
                let pulled: Vec<(usize, f32)> = near.iter().map(|&(i, pulls)| (i, on_offer[i].1 * pulls[k])).filter(|x| x.1 > 0.0).collect();
                let near: f32 = pulled.iter().map(|x| x.1).sum();
                pulled.into_iter().map(|(i, p)| (i, p / near.max(1e-9))).collect()
            })
            .collect();
        let mut pressure = vec![0.0f32; on_offer.len()];
        for (cells, e) in goes.iter().zip(&theirs) {
            cells.iter().for_each(|&(i, share)| pressure[i] += share * e.max(least));
        }
        // What a unit of effort brings in on each parcel.
        let yields: Vec<f32> = pressure
            .iter()
            .zip(&on_offer)
            .map(|(&e, x)| {
                let full = e / x.1.max(1e-6);
                if full > 1e-4 { taken_of(full) / full } else { 1.0 }
            })
            .collect();
        let mut per_effort = vec![0.0f32; camps.len()];
        let mut from_grain = vec![0.0f32; camps.len()];
        let mut taken = vec![0.0f32; on_offer.len()];
        for (g, cells) in goes.iter().enumerate() {
            for &(i, share) in cells {
                let got = share * yields[i];
                per_effort[g] += got;
                taken[i] += theirs[g] * got;
                if k == PLANTS && ripe {
                    from_grain[g] += got * wild.grain[on_offer[i].0];
                }
            }
            from_grain[g] /= per_effort[g].max(1e-9);
        }
        let weight = |g: usize| theirs[g].max(least);
        returns[k] = (0..camps.len()).map(|g| weight(g) * per_effort[g]).sum::<f32>() / (0..camps.len()).map(weight).sum::<f32>().max(1e-9);
        if effort <= 0.0 {
            continue;
        }
        world.stats.wild_food[k] += taken.iter().sum::<f32>() as f64;
        for (&(c, offered), taken) in on_offer.iter().zip(&taken) {
            if offered > 0.0 {
                let picked = &mut wild.picked[c][k];
                *picked += (1.0 - *picked) * PICKING[k] * taken / offered;
            }
            let whole = whole(land, &wild, c, k);
            if whole > 0.0 {
                wild.stock[c][k] = (wild.stock[c][k] - taken / whole).max(0.0);
            }
            if world.tribe.outcast.is_some() {
                missed.push((c, *taken));
            }
        }
        for (i, e) in efforts.iter().enumerate() {
            let g = group[i];
            let got = e[k] * reach[i] * per_effort[g];
            let keeps = if from_grain[g] > 0.0 && stores_wild_grain(world, members[i]) { got * from_grain[g] } else { 0.0 };
            food[i] += got - keeps;
            by_source[i][k] = got - keeps;
            grain[i] += keeps;
        }
    }
    for (old, new) in world.tribe.returns.iter_mut().zip(returns) {
        *old = (*old + new) / 2.0;
    }
    let own = food.clone();
    guard::poach(world, &mut wild, members, &efforts, &returns, &mut food);
    for (i, haul) in hauls.iter_mut().enumerate() {
        // Poachers take from each source much as they do at home.
        let more = if own[i] > 0.0 { food[i] / own[i] } else { 1.0 };
        *haul = diet::from_wild(by_source[i].map(|x| x * more));
        diet::note_wild(world.sim_mut(members[i]), haul);
    }
    world.land.wild = Some(wild);
    for (c, food) in missed {
        if world.land.owner[c] != crate::land::NO_OWNER {
            world.land.poached[c] += food;
        }
    }
    for (i, &id) in members.iter().enumerate() {
        let s = world.sim_mut(id);
        // Those who don't forage remember what it brought when they did.
        if s.service < specialists::ALL_MONTH {
            s.note_foraged((food[i] + grain[i]) / work[i], food[i] + grain[i]);
        }
        if grain[i] > 0.0 {
            farm::add_grain(s, grain[i], farm::WILD_SEED);
            world.stats.wild_grain += grain[i] as f64;
            world.stats.foraged += grain[i] as f64;
        }
        if crate::godhood::on(world) && efforts[i][BIG] > 0.0 {
            crate::godhood::hunted(world, id);
        }
        if crate::roles::on(world) && efforts[i][BIG] > 0.0 {
            crate::roles::hunted(world, id, efforts[i][BIG] / EFFORT);
        }
        if world.cfg.physique && efforts[i][BIG] > 0.0 {
            physique::hunted(world, id, efforts[i][BIG] / (EFFORT * aptitude(world.sim(id))[BIG]));
        }
    }
    food
}

/// Whether someone puts ripe wild grain by: an adult who can grind it. Farmers
/// eat it fresh, so as not to mix it with their better seed.
fn stores_wild_grain(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.is_adult()
        && tech::knows(s.knows, Tech::GrindingStone)
        && s.fields.is_empty()
        && marriage::mates(s).all(|p| world.sim(p).fields.is_empty())
        && !farm::keeps_seed(world, &[marriage::spouses(s), vec![id]].concat())
}

/// How evenly men and women share the work, 0 to 1.
fn balance(world: &World, members: &[SimId], efforts: &[[f32; SOURCES]]) -> f32 {
    let (mut men, mut all) = (0.0f32, 0.0f32);
    for (&id, e) in members.iter().zip(efforts) {
        let e: f32 = e.iter().sum();
        all += e;
        men += if world.sim(id).is_female() { 0.0 } else { e };
    }
    if all > 0.0 { 1.0 - ((2.0 * men - all) / all).abs() } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sex;
    use crate::world::Config;

    fn world(people: u32) -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: people, farming: false, depletion: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    fn stock(w: &World, k: usize) -> f32 {
        let wild = w.land.wild.as_ref().expect("depletion is on");
        w.tribe.cells.iter().map(|&c| wild.stock[c][k]).sum::<f32>() / w.tribe.cells.len() as f32
    }

    /// Months of foraging, with regrowth.
    fn forage(w: &mut World, m: &[SimId], months: u32) -> f32 {
        let before: f64 = w.stats.wild_food.iter().sum();
        for _ in 0..months {
            regrow(&mut w.land);
            harvest(w, m, &vec![1.0; m.len()], &mut vec![[0.0; diet::SOURCES]; m.len()]);
            w.month += 1;
        }
        (w.stats.wild_food.iter().sum::<f64>() - before) as f32 / months as f32
    }

    #[test]
    fn hunted_out_land_gives_less_and_recovers_once_people_leave() {
        let (mut w, m) = world(60);
        assert_eq!(w.land.capacity_of(&w.tribe.cells), w.land.wild_capacity(&w.tribe.cells));
        let untouched = w.land.capacity_of(&w.tribe.cells);
        let first = forage(&mut w, &m, 12);
        forage(&mut w, &m, 600);
        let later = forage(&mut w, &m, 12);
        assert!(later < 0.8 * first, "{first} then {later}");
        assert!(stock(&w, BIG) < 0.35, "big game goes first: {}", stock(&w, BIG));
        assert!(stock(&w, BIG) < stock(&w, PLANTS));
        assert!(w.land.capacity_of(&w.tribe.cells) < untouched);
        let hunted = (stock(&w, BIG), stock(&w, PLANTS));
        for _ in 0..36 {
            regrow(&mut w.land);
        }
        let after = (stock(&w, BIG), stock(&w, PLANTS));
        assert!(after.1 > 0.9 && after.0 > hunted.0, "plants are back within 3 years");
        assert!(after.0 < 0.9, "herds are not");
        for _ in 0..600 {
            regrow(&mut w.land);
        }
        assert!(stock(&w, BIG) > 0.9, "but come back in time");
    }

    #[test]
    fn a_small_band_can_live_off_the_land_for_good() {
        let (mut w, m) = world(8);
        forage(&mut w, &m, 600);
        assert!((0..SOURCES).all(|k| stock(&w, k) > 0.4));
    }

    #[test]
    fn people_turn_to_what_pays_what_they_are_good_at_and_what_custom_says() {
        let (mut w, m) = world(2);
        w.sim_mut(m[0]).sex = Sex::Male;
        w.sim_mut(m[1]).sex = Sex::Female;
        let even = [1.0; SOURCES];
        let (man, woman) = (w.sim(m[0]).clone(), w.sim(m[1]).clone());
        assert_eq!(split(&man, 0.0, &even, &[1.0; SOURCES]), split(&woman, 0.0, &even, &[1.0; SOURCES]));
        assert!(split(&man, 0.8, &even, &[1.0; SOURCES])[BIG] > split(&woman, 0.8, &even, &[1.0; SOURCES])[BIG]);
        assert!(split(&woman, 0.8, &even, &[1.0; SOURCES])[PLANTS] > split(&man, 0.8, &even, &[1.0; SOURCES])[PLANTS]);
        assert!(split(&man, 0.0, &[0.2, 1.0, 1.0], &[1.0; SOURCES])[BIG] < 0.1, "nobody hunts where the game is gone");
        let mut strong = man.clone();
        strong.traits.set(Trait::Strength, 100.0);
        assert!(split(&strong, 0.0, &even, &[1.0; SOURCES])[BIG] > split(&man, 0.0, &even, &[1.0; SOURCES])[BIG]);
        let mut archer = man.clone();
        archer.knows = tech::with(&[Tech::Cordage, Tech::SpearThrower, Tech::Bow]);
        archer.goods[tech::Artifact::Bow as usize] = 1;
        assert!(aptitude(&archer)[BIG] > aptitude(&man)[BIG]);
        assert_eq!(aptitude(&archer)[PLANTS], aptitude(&man)[PLANTS]);
    }

    #[test]
    fn half_the_time_a_taboo_frees_is_lost() {
        let kept = keep_off(SHARE, (BIG, 0.7));
        assert!((kept[BIG] - 0.3 * SHARE[BIG]).abs() < 1e-6);
        assert!((kept.iter().sum::<f32>() - (1.0 - 0.7 * SHARE[BIG] * (1.0 - belief::REDIRECTED))).abs() < 1e-6);
        assert!((kept[SMALL] / kept[PLANTS] - SHARE[SMALL] / SHARE[PLANTS]).abs() < 1e-5, "the rest keeps its proportions");
        // Someone who did nothing else still finds something.
        let only = keep_off([1.0, 0.0, 0.0], (BIG, 0.7));
        assert!(only.iter().all(|x| *x > 0.0) && (only.iter().sum::<f32>() - 0.65).abs() < 1e-6);
        assert_eq!(keep_off([0.0, 0.5, 0.5], (BIG, 0.7)), [0.0, 0.5, 0.5]);
    }

    #[test]
    fn better_hunters_take_more_and_leave_less() {
        let left = |power: f32| {
            let (mut w, m) = world(40);
            for &id in &m {
                w.sim_mut(id).traits.set(Trait::Strength, power);
                w.sim_mut(id).traits.set(Trait::Dexterity, power);
            }
            forage(&mut w, &m, 360);
            stock(&w, BIG)
        };
        assert!(left(100.0) < left(20.0));
    }

    #[test]
    fn ripe_wild_grain_keeps_for_those_who_can_grind_it() {
        let (mut w, m) = world(4);
        w.land.wild.as_mut().unwrap().grain.fill(GRAIN_SHARE);
        w.sim_mut(m[0]).knows = tech::with(&[Tech::GrindingStone]);
        while !GRAIN_RIPE.contains(&farm::local_month(&w)) {
            w.month += 1;
        }
        let food = harvest(&mut w, &m, &vec![1.0; m.len()], &mut vec![[0.0; diet::SOURCES]; m.len()]);
        assert!(w.sim(m[0]).grain > 0.0 && w.sim(m[1]).grain == 0.0);
        assert!((w.sim(m[0]).grain + food[0] - food[1]).abs() < 0.05, "stored, not extra");
        assert_eq!(w.sim(m[0]).seed, farm::WILD_SEED);
        // A farmer doesn't mix it with their seed.
        let field = farm::Field { cell: 0, plots: 1, sown: Some(1), growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(m[0]).fields = vec![field];
        w.sim_mut(m[0]).seed = 0.8;
        harvest(&mut w, &m, &vec![1.0; m.len()], &mut vec![[0.0; diet::SOURCES]; m.len()]);
        assert_eq!(w.sim(m[0]).seed, 0.8);
        w.sim_mut(m[0]).fields.clear();
        w.sim_mut(m[0]).grain = 0.0;
        while GRAIN_RIPE.contains(&farm::local_month(&w)) {
            w.month += 1;
        }
        harvest(&mut w, &m, &vec![1.0; m.len()], &mut vec![[0.0; diet::SOURCES]; m.len()]);
        assert_eq!(w.sim(m[0]).grain, 0.0, "only in season");
    }

    #[test]
    fn a_controlled_burn_scorches_then_pulses_regrowth_and_offers() {
        let (mut w, _) = world(4);
        let c = w.tribe.cells[0];
        let around = w.land.neighbours(c);
        {
            let wild = w.land.wild.as_mut().unwrap();
            wild.stock[c] = [0.4, 0.4, 0.4];
            for n in around {
                wild.stock[n] = [1.0, 1.0, 1.0];
            }
        }
        assert!(apply_burn(&mut w.land, c));
        assert_eq!(w.land.burned[c], BURN_MONTHS);
        assert!(!apply_burn(&mut w.land, c), "already in its pulse");
        let stocks = w.land.wild.as_ref().unwrap().stock[c];
        assert!((stocks[BIG] - 0.3).abs() < 1e-6 && (stocks[SMALL] - 0.2).abs() < 1e-6 && (stocks[PLANTS] - 0.1).abs() < 1e-6, "{stocks:?}");
        // The pulse raises what the parcel offers at the same stocks.
        let offered = standing(&w, c);
        w.land.burned[c] = 0;
        assert!(standing(&w, c) < offered);
        w.land.burned[c] = BURN_MONTHS;
        // One month: plants and small game regrow faster, big game wanders in.
        regrow(&mut w.land);
        let stocks = w.land.wild.as_ref().unwrap().stock[c];
        assert!(stocks[PLANTS] > 0.14, "plants {}", stocks[PLANTS]);
        assert!(stocks[SMALL] > 0.22, "small game {}", stocks[SMALL]);
        assert!(stocks[BIG] > 0.33, "big game {}", stocks[BIG]);
        assert_eq!(w.land.burned[c], BURN_MONTHS - 1);
        for _ in 1..BURN_MONTHS {
            regrow(&mut w.land);
        }
        assert_eq!(w.land.burned[c], 0, "the pulse expires");
    }

    #[test]
    fn an_escaped_fire_destroys_fields_and_half_a_palisade() {
        let (mut w, m) = world(4);
        let c = w.land.neighbours(w.tribe.cells[0])[0];
        let field = farm::Field { cell: c, plots: 2, sown: Some(1), growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(m[0]).fields = vec![field];
        (w.land.plots[c], w.land.crops[c], w.land.fort[c]) = (2, 1.6, 1.0);
        damage_escaped(&mut w, c);
        assert!(w.sim(m[0]).fields.is_empty());
        assert_eq!((w.land.plots[c], w.land.crops[c]), (0, 0.0));
        assert_eq!(w.land.fort[c], 0.5);
    }

    #[test]
    fn a_fire_knower_burns_unfarmed_land_and_only_with_depletion() {
        let (mut w, m) = world(4);
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Fire]);
        w.sim_mut(m[0]).starvation = -1.0;
        let owned = w.tribe.cells.clone();
        for _ in 0..500 {
            burn_stage(&mut w);
            if w.stats.fires_set > 0 {
                break;
            }
        }
        assert!(w.stats.fires_set > 0, "the knower eventually burns");
        assert!(w.sim(m[0]).tinkering, "burning costs the burner part of the month");
        assert!(owned.iter().any(|&c| w.land.burned[c] > 0 && w.land.plots[c] == 0));
        // Nobody knows fire: nothing burns. And with depletion off, fire is moot.
        let (mut nobody, _) = world(4);
        for _ in 0..50 {
            burn_stage(&mut nobody);
        }
        assert_eq!(nobody.stats.fires_set, 0);
        let (mut plentiful, p) = world(4);
        plentiful.cfg.depletion = false;
        plentiful.sim_mut(p[0]).knows = tech::with(&[Tech::Fire]);
        for _ in 0..50 {
            burn_stage(&mut plentiful);
        }
        assert_eq!(plentiful.stats.fires_set, 0);
    }

    #[test]
    fn without_fire_nobody_invents_it_or_burns() {
        let tinker = |fire: bool| {
            let (mut w, m) = world(4);
            w.cfg.fire = fire;
            // Fire is all that is left to work out.
            let rest: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| t != Tech::Fire).collect();
            w.sim_mut(m[0]).knows = tech::with(&rest);
            for _ in 0..40_000 {
                // Kept fed and inventive, so only the setting can hold them back.
                w.sim_mut(m[0]).traits.set(Trait::Inventiveness, 100.0);
                w.sim_mut(m[0]).starvation = -1.0;
                tech::tech_stage(&mut w);
            }
            w.stats.inventions[Tech::Fire as usize]
        };
        assert!(tinker(true) > 0);
        assert_eq!(tinker(false), 0);

        let (mut w, m) = world(4);
        w.cfg.fire = false;
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Fire]);
        w.sim_mut(m[0]).starvation = -1.0;
        for _ in 0..500 {
            burn_stage(&mut w);
        }
        assert_eq!(w.stats.fires_set, 0);
    }

    #[test]
    fn picked_over_ground_is_back_within_a_year() {
        let (mut w, _) = world(4);
        let on_offer = |w: &World| offers(&w.land, w.land.wild.as_ref().unwrap(), 4)[PLANTS];
        w.land.wild.as_mut().unwrap().picked[4] = [0.8; SOURCES];
        let stripped = on_offer(&w);
        (0..12).for_each(|_| regrow(&mut w.land));
        assert!(stripped < 0.25 * on_offer(&w), "{stripped} {}", on_offer(&w));
        assert!(w.land.wild.as_ref().unwrap().picked[4][PLANTS] < 0.15);
    }
}
