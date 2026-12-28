//! Ditches that bring water to the fields, and terraces that hold a slope.
//!
//! Knowing how to lead water is not enough: somebody has to dig. Ditches belong to the
//! parcel, and water as many plots as they were dug for, whoever works them. The nearer a
//! river, the more they bring. Silt fills them, and floods wash them out, so they last
//! only as long as people clean them every year.
//!
//! Fields on a slope lose their soil sooner than others. Walls of dry stone and earth
//! make steps of it that keep the soil and the rain, and turn hills into good ground
//! and mountains into fair. A terrace nobody sees to slides down, and what soil it held goes with it.
//!
//! Nobody is told to dig. Every household weighs what water or a wall would add to its
//! harvest against the time that it takes to make and keep them up, going by how dry the
//! last years have been, and counts that time when it asks whether a field pays (see
//! `farm`).

use crate::camp;
use crate::disasters;
use crate::farm;
use crate::land::{Land, Terrain};
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::tools;
use crate::world::{ChronicleKind, World, people};

/// What people dig.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Ditch,
    Terrace,
}

/// Months of work that a plot's worth takes, and the share of them that falls in
/// again each month.
const COST: [f32; 2] = [2.0, 5.0];
const DECAY: [f32; 2] = [0.02, 0.005];
/// Years over which people reckon the work of making them.
const LASTS: f32 = 10.0;
/// Share of their free time people give to them.
const SHARE: f32 = 0.4;
/// How much faster it goes where a chief can call people together.
const TOGETHER: f32 = 1.25;

/// Water there is to lead to a plot: from a river along the parcel, from one next to it,
/// and where there is only rain to catch.
const BY_A_RIVER: f32 = 1.0;
const NEAR_ONE: f32 = 0.7;
const RAIN: f32 = 0.25;
/// How much more a watered plot yields in any year, and in a desert, and the share of the harm of a dry year
/// that water keeps off.
const WATERED: f32 = 0.25;
const BLOOMS: f32 = 1.6;
const KEEPS_OFF: f32 = 0.7;

/// How much more a plot on a slope yields once it is level, in hills and in mountains.
const LEVELLED: [f32; 2] = [0.4, 2.5];
/// How much faster crops wear out the soil of a slope, and the share of its soil that a
/// field loses when all its walls slide.
const WASHES: [f32; 2] = [0.4, 1.0];
const SLIDES: f32 = 0.5;

/// How much of each year goes into what people expect of the next ones.
const REMEMBERED: f32 = 0.15;
/// Share of its plots watered from which a parcel counts as watered, and below which it
/// no longer does.
const KEPT: f32 = 0.6;
const LOST: f32 = 0.2;
/// Plots watered or levelled there from which it is worth telling.
const WORTH_TELLING: f32 = 6.0;

/// What has been dug, parcel by parcel. Empty where nobody digs at all.
#[derive(Clone, Debug, Default)]
pub struct Works {
    /// Plots there are ditches and terraces for.
    of: [Vec<f32>; 2],
    /// Whether it has been counted as watered, and as levelled.
    counted: [Vec<bool>; 2],
    /// How far short of a usual year the last ones fell, on average.
    short: Vec<f32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Months of work put into ditches and terraces.
    pub work: [f64; 2],
    /// Times a parcel's fields came to be watered or levelled, and times that was lost.
    pub made: [u32; 2],
    pub lost: [u32; 2],
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.earthworks && world.cfg.farming && world.cfg.advanced_tech
}

/// Which kind of slope a parcel is, if any.
fn slope(land: &Land, cell: usize) -> Option<usize> {
    match land.terrain[cell] {
        Terrain::Hills => Some(0),
        Terrain::Mountain => Some(1),
        _ => None,
    }
}

/// Share of a parcel's plots there are ditches or terraces for.
pub fn share(land: &Land, cell: usize, work: Work) -> f32 {
    land.works.of[work as usize].get(cell).map_or(0.0, |&n| (n / land.plots[cell].max(1) as f32).min(1.0))
}

/// Terraces for so many of a parcel's plots, for tests elsewhere.
#[cfg(test)]
pub(crate) fn level(land: &mut Land, cell: usize, terraces: f32) {
    let n = land.len();
    let of = &mut land.works.of[Work::Terrace as usize];
    if of.len() < n {
        of.resize(n, 0.0);
    }
    of[cell] = terraces;
}

/// Land with no ditches or terraces anywhere yet, for tests elsewhere.
#[cfg(test)]
pub(crate) fn untouched(land: &mut Land) {
    let n = land.len();
    land.works.of = [vec![0.0; n], vec![0.0; n]];
}

/// How much water there is to lead to a parcel's fields.
pub(crate) fn water(land: &Land, cell: usize) -> f32 {
    if land.has_river(cell) {
        BY_A_RIVER
    } else if land.neighbours(cell).into_iter().any(|n| land.has_river(n)) {
        NEAR_ONE
    } else {
        RAIN
    }
}

/// What crops do on a parcel in a year like this, if so much of it is watered and
/// levelled, next to what they would do with neither.
fn does(land: &Land, cell: usize, weather: f32, watered: f32, levelled: f32) -> f32 {
    let mut yielded = 1.0;
    if watered > 0.0 {
        let water = water(land, cell) * watered;
        // Ditches bring less, the lower rivers run.
        let kept = KEEPS_OFF * water * (1.0 - disasters::unwatered(land, cell));
        let felt = if weather < 1.0 { 1.0 + (1.0 - kept) * (weather - 1.0) } else { weather };
        let of = |w: f32| (1.0 + farm::CROP_WEATHER * (w - 1.0)).max(0.0);
        yielded *= if of(weather) > 0.0 { of(felt) / of(weather) } else { 1.0 };
        // A river that already runs through a desert has been counted.
        let blooms = land.terrain[cell] == Terrain::Desert && !land.has_river(cell);
        yielded *= 1.0 + if blooms { BLOOMS } else { WATERED } * water;
    }
    if levelled > 0.0
        && let Some(s) = slope(land, cell)
    {
        yielded *= 1.0 + LEVELLED[s] * levelled;
    }
    yielded
}

/// The weather that crops on a parcel make of a year like this, with what its ditches keep off, and how much
/// better they do for all that has been dug there. Unlike `helps`, it leaves something of a year in which nothing
/// would grow without ditches.
pub(crate) fn felt(land: &Land, cell: usize, weather: f32) -> (f32, f32) {
    if land.works.short.is_empty() {
        return (weather, 1.0);
    }
    let kept = KEEPS_OFF * water(land, cell) * share(land, cell, Work::Ditch) * (1.0 - disasters::unwatered(land, cell));
    let felt = if weather < 1.0 { 1.0 + (1.0 - kept) * (weather - 1.0) } else { weather };
    (felt, helps(land, cell, 1.0))
}

/// How much better the crops on a parcel do for what has been dug there.
pub(crate) fn helps(land: &Land, cell: usize, weather: f32) -> f32 {
    if land.works.short.is_empty() {
        return 1.0;
    }
    does(land, cell, weather, share(land, cell, Work::Ditch), share(land, cell, Work::Terrace))
}

/// What people expect of crops on a parcel that is so far watered and levelled, year in
/// and year out, next to a usual year with neither.
fn expects(land: &Land, cell: usize, watered: f32, levelled: f32) -> f32 {
    let bad = land.works.short.get(cell).copied().unwrap_or(0.0);
    // They think of usual years, and what the bad ones among them would cost.
    let kept = KEEPS_OFF * water(land, cell) * watered * (1.0 - disasters::unwatered(land, cell));
    does(land, cell, 1.0, watered, levelled) * (1.0 + farm::CROP_WEATHER * bad * kept)
}

/// What what has been dug on a parcel adds to what people expect of its crops, on top of
/// a usual year's.
pub(crate) fn relief(world: &World, cell: usize) -> f32 {
    let land = &world.land;
    if !on(world) {
        return 1.0;
    }
    expects(land, cell, share(land, cell, Work::Ditch), share(land, cell, Work::Terrace)) / helps(land, cell, 1.0)
}

/// Months of work a year it takes to keep up what a plot on a parcel has of ditches and
/// terraces.
pub(crate) fn upkeep(world: &World, cell: usize) -> f32 {
    if !on(world) {
        return 0.0;
    }
    [Work::Ditch, Work::Terrace].into_iter().map(|w| 12.0 * DECAY[w as usize] * COST[w as usize] * share(&world.land, cell, w)).sum()
}

/// How much sooner crops wear out the soil of a parcel for lying on a slope.
pub(crate) fn washes(land: &Land, cell: usize) -> f32 {
    if land.works.short.is_empty() {
        return 1.0;
    }
    slope(land, cell).map_or(1.0, |s| 1.0 + WASHES[s] * (1.0 - share(land, cell, Work::Terrace)))
}

/// Nobody has dug anything yet, but they may.
pub(crate) fn break_ground(world: &mut World) {
    let n = world.land.len();
    if on(world) {
        world.land.works = Works { of: [vec![0.0; n], vec![0.0; n]], counted: [vec![false; n], vec![false; n]], short: vec![0.0; n] };
    }
}

/// This year's weather is in, and people remember what kind of years they have been having.
pub(crate) fn new_year(world: &mut World) {
    let land = &mut *world.land;
    for (short, w) in land.works.short.iter_mut().zip(&land.weather) {
        *short += REMEMBERED * ((1.0 - w).max(0.0) - *short);
    }
}

/// Whether more ditches or terraces on a parcel would bring a household more than the
/// time they take, at what an hour of theirs is worth.
fn pays(world: &World, adults: &[SimId], cell: usize, work: Work) -> bool {
    let land = &world.land;
    let k = work as usize;
    if work == Work::Terrace && slope(land, cell).is_none() {
        return false;
    }
    let has = [Work::Ditch, Work::Terrace].map(|w| share(land, cell, w));
    let mut then = has;
    then[k] = 1.0;
    let now = expects(land, cell, has[0], has[1]);
    let more = (expects(land, cell, then[0], then[1]) - now) / now.max(1e-3);
    let fields = &world.sim(adults[0]).fields;
    let Some(f) = fields.iter().find(|f| f.cell == cell) else { return false };
    let gain = more * farm::crop_on(world, adults, f.seed, cell, f.soil.unwrap_or(0.6)).max(0.0);
    let time = COST[k] * (12.0 * DECAY[k] + 1.0 / LASTS) * (1.0 - has[k]);
    farm::beats(world, adults, gain, time)
}

/// What has been dug falls in, and households see whether they should do anything about
/// it, in the active tribe.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let members = world.tribe.members.clone();
    let knows = [tech::any_masters(world, &members, Tech::Irrigation), tech::any_masters(world, &members, Tech::Masonry) || tech::any_masters(world, &members, Tech::Irrigation)];
    for &id in &members {
        world.sim_mut(id).digs = None;
    }
    if world.tribe.outcast.is_some() || !(knows[0] || knows[1]) {
        return;
    }
    for &id in &members {
        if world.sim(id).fields.is_empty() {
            continue;
        }
        let Some(adults) = farm::household(world, id) else { continue };
        let home = world.sim(id).camp;
        let before = std::mem::replace(&mut world.tribe.camp, home);
        let cells: Vec<usize> = world.sim(id).fields.iter().map(|f| f.cell).collect();
        // What is further along, or falls in faster, is seen to first.
        let digs = cells.into_iter().filter(|&c| camp::field_walk(world, c) > 0.0).find_map(|c| {
            [Work::Ditch, Work::Terrace].into_iter().find(|&w| knows[w as usize] && share(&world.land, c, w) < 0.97 && pays(world, &adults, c, w)).map(|w| (c as u32, w))
        });
        world.tribe.camp = before;
        for a in adults {
            world.sim_mut(a).digs = digs;
        }
    }
}

/// Someone gives part of their free time to the ditches or terraces their fields need.
/// Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    let s = world.sim(id);
    let Some((cell, work)) = s.digs else { return 0.0 };
    if free <= 0.0 || s.role.is_some() || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE {
        return 0.0;
    }
    let (cell, k) = (cell as usize, work as usize);
    let missing = (world.land.plots[cell] as f32 - world.land.works.of[k][cell]).max(0.0) * COST[k];
    let pace = if work == Work::Terrace { tech::mason_pace(world, id) } else { tools::at_hand(world, id).builds } * if world.tribe.chiefdom { TOGETHER } else { 1.0 };
    let time = (SHARE * free).min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD).min(missing / pace);
    if time <= 0.0 {
        return 0.0;
    }
    world.land.works.of[k][cell] += time * pace / COST[k];
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    world.stats.earthworks.work[k] += time as f64;
    time
}

/// Months of work the ditches of a parcel still want.
pub(crate) fn ditch_left(land: &Land, cell: usize) -> f32 {
    let k = Work::Ditch as usize;
    land.works.of[k].get(cell).map_or(0.0, |&has| (land.plots[cell] as f32 - has).max(0.0) * COST[k] / TOGETHER)
}

/// So much of a month's work by someone called up by the ruler goes into the ditches of a parcel
/// (see `corvee`). Returns whether that gave all its plots ditches, or nothing if there was nothing
/// to do.
pub(crate) fn dig(world: &mut World, cell: usize, by: SimId, time: f32) -> Option<bool> {
    let k = Work::Ditch as usize;
    let has = *world.land.works.of[k].get(cell)?;
    let plots = world.land.plots[cell] as f32;
    if has >= plots {
        return None;
    }
    let pace = tools::at_hand(world, by).builds * TOGETHER;
    world.land.works.of[k][cell] = (has + time * pace / COST[k]).min(plots);
    world.stats.earthworks.work[k] += time as f64;
    Some(world.land.works.of[k][cell] >= plots)
}

/// Silt and rain have their way with all of it, and word goes round of what was made and
/// what was lost. Every tribe has had its month.
pub(crate) fn weather(world: &mut World) {
    if !on(world) {
        return;
    }
    let mut slid: Vec<(usize, f32)> = Vec::new();
    for c in 0..world.land.len() {
        for work in [Work::Ditch, Work::Terrace] {
            let k = work as usize;
            let was = world.land.works.of[k][c];
            if was <= 0.0 {
                continue;
            }
            world.land.works.of[k][c] = if was < 0.05 { 0.0 } else { was * (1.0 - DECAY[k]) };
            let (now, plots) = (share(&world.land, c, work), world.land.plots[c] as f32);
            let works = &mut world.land.works;
            let counted = &mut works.counted[k][c];
            if !*counted && now >= KEPT && plots >= WORTH_TELLING {
                *counted = true;
                world.stats.earthworks.made[k] += 1;
                made(world, c, work);
            } else if *counted && works.of[k][c] < LOST * plots.max(WORTH_TELLING) {
                *counted = false;
                world.stats.earthworks.lost[k] += 1;
                if work == Work::Terrace {
                    slid.push((c, SLIDES));
                }
                fell_in(world, c, work, plots);
            }
        }
    }
    slides(world, &slid);
}

/// The soil that terraces held goes with them.
fn slides(world: &mut World, slid: &[(usize, f32)]) {
    if slid.is_empty() {
        return;
    }
    for t in 0..world.tribes.len() {
        for i in 0..world.tribes[t].members.len() {
            let s = &mut world.sims[world.tribes[t].members[i] as usize];
            for f in &mut s.fields {
                if let Some((_, share)) = slid.iter().find(|x| x.0 == f.cell)
                    && let Some(soil) = &mut f.soil
                {
                    *soil *= 1.0 - share;
                }
            }
        }
    }
}

fn made(world: &mut World, cell: usize, work: Work) {
    let first = world.stats.earthworks.made[work as usize] == 1;
    let owner = world.land.owner[cell];
    if !first || !world.tribes.iter().any(|t| t.id == owner) {
        return;
    }
    let what = match work {
        Work::Ditch => "dug ditches to water their fields",
        Work::Terrace => "built terraces up the slopes for their fields",
    };
    world.chronicle(ChronicleKind::Discovery, 2, owner, format!("The {} {what}, the first anywhere", people(owner)));
}

fn fell_in(world: &mut World, cell: usize, work: Work, plots: f32) {
    let owner = world.land.owner[cell];
    if plots < WORTH_TELLING || !world.tribes.iter().any(|t| t.id == owner) {
        return;
    }
    let what = match work {
        Work::Ditch => "ditches of the {} silted up, and their fields were left to the rain",
        Work::Terrace => "terraces of the {} slid down the slope, and took the soil with them",
    };
    world.chronicle(ChronicleKind::Tribe, 1, owner, format!("The {}", what.replace("{}", &people(owner))));
}

/// Water or a shaking ground undoes this share of what was dug on a parcel.
pub(crate) fn struck(land: &mut Land, cell: usize, water: f32, shaking: f32) {
    for (k, harm) in [water, shaking].into_iter().enumerate() {
        if let Some(n) = land.works.of[k].get_mut(cell) {
            *n *= 1.0 - harm.clamp(0.0, 1.0);
        }
    }
}

/// Plots of all there are that have water led to them, plots on slopes that are level,
/// and all plots on slopes.
pub fn of(world: &World, cells: impl Iterator<Item = usize>) -> [f32; 4] {
    let mut sum = [0.0; 4];
    if !on(world) {
        return sum;
    }
    for c in cells {
        let plots = world.land.plots[c] as f32;
        sum[0] += plots;
        sum[1] += plots * share(&world.land, c, Work::Ditch);
        if slope(&world.land, c).is_some() {
            sum[2] += plots;
            sum[3] += plots * share(&world.land, c, Work::Terrace);
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farm::Field;
    use crate::world::Config;

    const HERE: usize = 9;

    /// A farmer camped by four plots of their own, who knows how to lead water and to lay stone.
    fn world(ground: Terrain) -> (World, SimId) {
        let cfg = Config { starting_population: 4, capacity: 160.0, farming: true, advanced_tech: true, soil: true, camps: true, earthworks: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.cells = (0..16).collect();
        w.land.terrain[HERE] = ground;
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.starvation, s.camp, s.brought) = (None, None, 300, -1.0, HERE, 1.0);
            (s.children, s.fields, s.knows) = (Vec::new(), Vec::new(), 0);
        }
        let s = w.sim_mut(m[0]);
        s.knows = tech::with(&[Tech::Cultivation, Tech::Irrigation, Tech::Masonry]);
        s.fields = vec![Field { cell: HERE, kind: Default::default(), plots: 4, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: Some(0.6), titled: false, fallow: 0, sow_again: None }];
        w.tribe.camp = HERE;
        w.land.plots[HERE] = 4;
        (w, m[0])
    }

    fn dig(w: &mut World, cell: usize, ditches: f32, terraces: f32) {
        (w.land.works.of[0][cell], w.land.works.of[1][cell]) = (ditches, terraces);
    }

    #[test]
    fn salt_washes_out_when_the_fields_are_left() {
        let (mut w, _) = world(Terrain::Desert);
        w.cfg.scars = true;
        crate::scars::lay(&mut w);
        dig(&mut w, HERE, 4.0, 0.0);
        crate::scars::new_year(&mut w);
        let salt = crate::scars::year(&w).salt;
        assert!(salt > 0.0);
        w.land.plots[HERE] = 0;
        crate::scars::new_year(&mut w);
        let after = crate::scars::year(&w);
        assert_eq!(after.salt, 0.0);
        assert!(after.worst > 0.0 && after.worst < salt);
    }

    #[test]
    fn ditches_save_their_share_when_nothing_else_grows() {
        let (mut w, m) = world(Terrain::Plains);
        w.cfg.irrigated_drought = true;
        dig(&mut w, HERE, 4.0, 0.0);
        let crops = |w: &World, weather: f32| farm::crop_yield_for(w, &[m])(&w.land, HERE, weather);
        // Just short of where the crops on dry ground die, and past it.
        let edge = 1.0 - 1.0 / farm::CROP_WEATHER;
        let (short, past) = (crops(&w, edge + 1e-3), crops(&w, edge - 1e-3));
        assert!(short > 0.1 && (short - past).abs() < 0.01, "{short} and {past}");
        assert!(crops(&w, 0.3) > 0.0 && crops(&w, 0.3) < past);
        w.cfg.irrigated_drought = false;
        assert_eq!((crops(&w, edge + 1e-3), crops(&w, edge - 1e-3)), (short, 0.0));
        w.cfg.irrigated_drought = true;
        dig(&mut w, HERE, 0.0, 0.0);
        assert_eq!(crops(&w, edge - 1e-3), 0.0, "without ditches it is all lost");
    }

    #[test]
    fn water_makes_a_good_year_better_and_a_dry_one_less_bad() {
        let (mut w, _) = world(Terrain::Plains);
        assert_eq!([helps(&w.land, HERE, 1.0), helps(&w.land, HERE, 0.6)], [1.0; 2]);
        dig(&mut w, HERE, 4.0, 0.0);
        let rain = [helps(&w.land, HERE, 1.0), helps(&w.land, HERE, 0.6)];
        assert!(rain[0] > 1.0 && rain[1] > rain[0], "{rain:?}");
        dig(&mut w, HERE, 2.0, 0.0);
        let half = helps(&w.land, HERE, 1.0);
        assert!(half > 1.0 && half < rain[0], "for half the plots");
        // The more so by a river, until it runs dry.
        let land = &w.land;
        assert_eq!(water(land, HERE), RAIN);
        assert!(does(land, HERE, 0.6, 1.0, 0.0) > does(land, HERE, 0.6, 0.5, 0.0));
        let before = does(land, HERE, 0.6, 1.0, 0.0);
        w.land.river_low[HERE] = 1.0;
        assert!(does(&w.land, HERE, 0.6, 1.0, 0.0) < before && does(&w.land, HERE, 1.0, 1.0, 0.0) > 1.0);
    }

    #[test]
    fn terraces_make_ground_of_a_slope_and_keep_its_soil() {
        for (ground, better) in [(Terrain::Hills, 0.4), (Terrain::Mountain, 2.5), (Terrain::Plains, 0.0)] {
            let (mut w, _) = world(ground);
            let loose = washes(&w.land, HERE);
            dig(&mut w, HERE, 0.0, 4.0);
            assert!((helps(&w.land, HERE, 1.0) - 1.0 - better).abs() < 1e-5);
            assert_eq!(washes(&w.land, HERE), 1.0);
            assert_eq!(loose > 1.0, ground != Terrain::Plains);
        }
    }

    #[test]
    fn a_household_digs_what_pays_and_keeps_it_up() {
        let (mut w, id) = world(Terrain::Hills);
        for _ in 0..60 {
            month(&mut w);
            w.sim_mut(id).starvation = -1.0;
            build(&mut w, id, 0.6);
            weather(&mut w);
        }
        assert!(share(&w.land, HERE, Work::Terrace) > 0.8, "{:?}", w.stats.earthworks);
        assert!(w.stats.earthworks.work[1] > 8.0 && upkeep(&w, HERE) > 0.2);
        // It pays the less, the more an hour is worth elsewhere.
        w.sim_mut(id).brought = 50.0;
        month(&mut w);
        assert_eq!(w.sim(id).digs, None);
        // Those who don't know how leave it.
        w.sim_mut(id).brought = 1.0;
        w.sim_mut(id).knows = tech::with(&[Tech::Cultivation]);
        dig(&mut w, HERE, 0.0, 0.0);
        month(&mut w);
        assert_eq!(w.sim(id).digs, None);
    }

    #[test]
    fn dry_years_are_a_reason_to_dig() {
        let (mut w, id) = world(Terrain::Plains);
        let worth = |w: &World| expects(&w.land, HERE, 1.0, 0.0) / expects(&w.land, HERE, 0.0, 0.0);
        let before = worth(&w);
        w.land.weather.fill(0.5);
        (0..10).for_each(|_| new_year(&mut w));
        assert!(worth(&w) > before + 0.04, "{} {before}", worth(&w));
        // Someone for whom it only just didn't pay changes their mind.
        let pays_at = |w: &mut World, dry: bool| {
            w.land.works.short.fill(if dry { 0.4 } else { 0.0 });
            (1..400).map(|k| k as f32 * 0.05).take_while(|&b| { w.sim_mut(id).brought = b; pays(w, &[id], HERE, Work::Ditch) }).count()
        };
        assert!(pays_at(&mut w, true) > pays_at(&mut w, false));
    }

    #[test]
    fn what_nobody_sees_to_is_lost_and_takes_the_soil_along() {
        let (mut w, id) = world(Terrain::Hills);
        w.land.plots[HERE] = 8;
        dig(&mut w, HERE, 8.0, 8.0);
        w.tribes[0] = crate::world::Tribe::clone(&w.tribe);
        weather(&mut w);
        assert_eq!(w.stats.earthworks.made, [1, 1]);
        let mut years = [0; 2];
        for month in 0..600 {
            weather(&mut w);
            for k in 0..2 {
                if years[k] == 0 && w.stats.earthworks.lost[k] == 1 {
                    years[k] = month / 12;
                    assert_eq!(w.sim(id).fields[0].soil.unwrap() < 0.4, k == 1);
                }
            }
        }
        assert!((4..10).contains(&years[0]) && (20..35).contains(&years[1]), "{years:?}");
        dig(&mut w, HERE, 8.0, 8.0);
        struck(&mut w.land, HERE, 0.5, 0.25);
        assert_eq!((w.land.works.of[0][HERE], w.land.works.of[1][HERE]), (4.0, 6.0));
    }

    #[test]
    fn switched_off_nothing_needs_digging() {
        let (mut w, id) = world(Terrain::Hills);
        w.cfg.earthworks = false;
        w.land.works = Works::default();
        month(&mut w);
        assert!(w.sim(id).digs.is_none() && build(&mut w, id, 0.5) == 0.0 && upkeep(&w, HERE) == 0.0);
        assert_eq!([helps(&w.land, HERE, 0.5), washes(&w.land, HERE), relief(&w, HERE)], [1.0; 3]);
        struck(&mut w.land, HERE, 1.0, 1.0);
        weather(&mut w);
    }
}
