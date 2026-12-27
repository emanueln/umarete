//! Scars on the land: what people do to the ground that it does not get over in a lifetime.
//!
//! Soil that crops wear out comes back with rest and dung (see `farm`), woods cut for charcoal grow
//! again (see `mining`), and grass grows back once the herds move on (see `herds`). Some harm is
//! slower to come and much slower to go.
//!
//! **Salt.** Water led to a field in hot, dry country leaves behind what was in it when it
//! dries off. Year by year the salt comes up, and the more water and the hotter the sun, the
//! sooner: a ditch from a river in the desert salts its fields within a few lifetimes, rain-fed
//! fields in the hills hardly ever. Salted ground yields less of everything. Only rain washes it
//! out again, and slowly. Nobody here knows why their fields fail; they farm them while they pay,
//! and leave them when they don't.
//!
//! **Soil washed away.** Bare ground on a slope loses its soil to the rain: ground cleared for
//! fields and not terraced, woods stripped for charcoal, grass grazed down to the earth. What goes
//! is the ground itself, so the parcel is worse for crops, for grass and for wild food from then on.
//! Flat ground loses little. Where the ground is covered again, soil forms, over centuries.
//! It never falls below a share of what it was.
//!
//! **Woods that don't come back.** Trees grow back only as far as there is soil for them: on a
//! hillside that has lost half its soil, the woods come back half as thick, and charcoal burners
//! there run short for good.
//!
//! Nothing here is decided by anyone, and nothing draws a random number. With `--no-scars` the
//! land heals from everything, as before.

use crate::earthworks::{self, Work};
use crate::land::{Land, Terrain};
use crate::world::{ChronicleKind, World, people};

/// Salt a year of water brings to a parcel all of whose plots are watered from a river,
/// where it is as hot and dry as it gets, and the share of its salt that a usual year's
/// rain washes out.
const SALTING: f32 = 0.006;
const LEACH: f32 = 0.01;
/// Share of a crop that salt takes from ground as salty as it gets.
const HURT: f32 = 0.75;
/// How dry each kind of ground is, from wet to desert, and how dry the grassland of
/// nomads is.
const DRY: [f32; Terrain::COUNT] = [0.35, 0.05, 0.2, 0.05, 1.0, 0.0];
const STEPPE_DRY: f32 = 0.8;
/// Warmth below which the sun draws up no salt, and the degrees over it that make a usual sun.
const COOL: f32 = 10.0;
const SUN: f32 = 8.0;

/// Share of its ground a parcel that is all bare loses in a year of usual rain, by how
/// steep it is: flat, hills, mountains.
const ERODES: [f32; 3] = [0.0002, 0.002, 0.004];
/// How bare stripped woods leave a parcel, and grass grazed past what it can stand.
const STRIPPED_BARE: f32 = 0.5;
const GRAZED_BARE: f32 = 0.5;
/// Below this a parcel counts as covered, and its soil forms again: this share of what it
/// lost, a year.
const COVERED: f32 = 0.1;
const FORMS: f32 = 0.001;
/// Share of what it was that a parcel's ground never falls below.
const FLOOR: f32 = 0.4;

/// Salt from which a parcel counts as salted, and a share of its ground lost from which it
/// counts as worn away.
const SALTY: f32 = 0.3;
const WORN: f32 = 0.2;

/// Salt in each parcel's fields, what its ground was worth before anyone wore it down, and
/// whether its salt or its loss has been told of. Empty where the land heals from everything.
#[derive(Clone, Debug, Default)]
pub struct Scars {
    salt: Vec<f32>,
    first: Vec<f32>,
    told: Vec<u8>,
}

impl Scars {
    pub(crate) fn on(&self) -> bool {
        !self.first.is_empty()
    }
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Parcels that came to be salted, and that lost a fifth of their ground.
    pub salted: u32,
    pub worn: u32,
    /// Most of all the land's ground lost at once.
    pub most_lost: f32,
}

/// How it stands at a year's end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Year {
    /// Mean salt in watered parcels, parcels salted now, share of all ground lost, parcels
    /// worn away now.
    pub salt: f32,
    pub worst: f32,
    pub salted: u32,
    pub lost: f32,
    pub worn: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.scars
}

/// The land is as it was made.
pub(crate) fn lay(world: &mut World) {
    if !on(world) {
        return;
    }
    let n = world.land.len();
    let first = world.land.fertility.to_vec();
    world.land.scars = Scars { salt: vec![0.0; n], first, told: vec![0; n] };
}

/// How dry the sun leaves a parcel's fields, from 0 to 2.
fn dry(land: &Land, c: usize) -> f32 {
    let ground = if land.fertility.is_steppe(c) { DRY[land.terrain[c] as usize].max(STEPPE_DRY) } else { DRY[land.terrain[c] as usize] };
    let sun = land.warmth.get(c).map_or(1.0, |&w| ((w - COOL) / SUN).clamp(0.0, 2.0));
    ground * sun
}

/// How steep a parcel is, as `ERODES` counts it.
fn steep(land: &Land, c: usize) -> Option<usize> {
    match land.terrain[c] {
        Terrain::Sea => None,
        Terrain::Hills => Some(1),
        Terrain::Mountain => Some(2),
        _ => Some(0),
    }
}

/// How bare a parcel's ground lies, 0 to 1.
fn bare(land: &Land, c: usize) -> f32 {
    let cleared = (land.plots[c] as f32 * land.wild_per_plot() / land.parcel_capacity.max(1e-6)).min(1.0);
    let open = cleared * (1.0 - earthworks::share(land, c, Work::Terrace));
    let stripped = if land.stripped.get(c).is_some_and(|&s| s) { STRIPPED_BARE } else { 0.0 };
    let grazed = GRAZED_BARE * (land.grazed.get(c).copied().unwrap_or(0.0) - 1.0).clamp(0.0, 1.0);
    (open + stripped + grazed).min(1.0)
}

/// What salt leaves of a crop on a parcel.
pub(crate) fn salted(land: &Land, c: usize) -> f32 {
    land.scars.salt.get(c).map_or(1.0, |&s| 1.0 - HURT * s)
}

/// How thick woods can grow back on a parcel, next to before anyone wore it down.
pub(crate) fn cover(land: &Land, c: usize) -> f32 {
    land.scars.first.get(c).map_or(1.0, |&f| if f > 0.0 { (land.fertility[c] / f).min(1.0) } else { 1.0 })
}

/// A ditch left behind after the last field is gone carries no water.
fn watered(land: &Land, c: usize) -> f32 {
    if land.plots[c] == 0 { 0.0 } else { earthworks::share(land, c, Work::Ditch) }
}

/// A year has gone by: water has dried off the fields and rain has fallen on bare ground.
pub(crate) fn new_year(world: &mut World) {
    if !on(world) || !world.land.scars.on() {
        return;
    }
    let mut told = Vec::new();
    let land = &mut *world.land;
    for c in 0..land.len() {
        let Some(k) = steep(land, c) else { continue };
        let rain = land.weather.get(c).copied().unwrap_or(1.0).clamp(0.5, 1.5);
        let watered = watered(land, c);
        let brought = if watered > 0.0 { SALTING * watered * earthworks::water(land, c) * dry(land, c) } else { 0.0 };
        let salt = &mut land.scars.salt[c];
        *salt = ((*salt + brought) * (1.0 - LEACH * rain)).clamp(0.0, 1.0);
        let bare = bare(land, c);
        let (first, now) = (land.scars.first[c], land.fertility[c]);
        let then = if bare < COVERED {
            now + FORMS * (first - now)
        } else {
            (now - ERODES[k] * bare * rain * now).max(FLOOR * first)
        };
        if then != now {
            land.fertility.wear(c, then);
        }
        let (salty, worn) = (land.scars.salt[c] >= SALTY, first > 0.0 && then <= (1.0 - WORN) * first);
        let was = land.scars.told[c];
        if salty && was & 1 == 0 {
            land.scars.told[c] |= 1;
            told.push((c, true));
        }
        if worn && was & 2 == 0 {
            land.scars.told[c] |= 2;
            told.push((c, false));
        }
    }
    let lost = lost(&world.land);
    world.stats.scars.most_lost = world.stats.scars.most_lost.max(lost);
    for (c, salt) in told {
        if salt {
            world.stats.scars.salted += 1;
        } else {
            world.stats.scars.worn += 1;
        }
        tell(world, c, salt);
    }
}

/// Share of all the land's ground that has been lost.
fn lost(land: &Land) -> f32 {
    let first: f32 = land.scars.first.iter().sum();
    let now: f32 = land.scars.first.iter().zip(land.fertility.iter()).map(|(_, &f)| f).sum();
    if first > 0.0 { (1.0 - now / first).max(0.0) } else { 0.0 }
}

fn tell(world: &mut World, c: usize, salt: bool) {
    let owner = world.land.owner[c];
    if !world.tribes.iter().any(|t| t.id == owner) {
        return;
    }
    let first = if salt { world.stats.scars.salted == 1 } else { world.stats.scars.worn == 1 };
    let text = if salt {
        format!("Salt came up white in the fields of the {}, and the grain grew thin there{}", people(owner), if first { ", the first anywhere" } else { "" })
    } else {
        format!("Rain carried the soil off the bare ground of the {}, and it would not come back{}", people(owner), if first { ", the first anywhere" } else { "" })
    };
    world.chronicle(ChronicleKind::Tribe, if first { 2 } else { 1 }, owner, text);
}

pub(crate) fn year(world: &World) -> Year {
    let land = &world.land;
    if !land.scars.on() {
        return Year::default();
    }
    let watered: Vec<usize> = (0..land.len()).filter(|&c| watered(land, c) > 0.0).collect();
    let salt = if watered.is_empty() { 0.0 } else { watered.iter().map(|&c| land.scars.salt[c]).sum::<f32>() / watered.len() as f32 };
    let salted = land.scars.salt.iter().filter(|&&s| s >= SALTY).count() as u32;
    let worn = land.scars.first.iter().zip(land.fertility.iter()).filter(|&(&f, &now)| f > 0.0 && now <= (1.0 - WORN) * f).count() as u32;
    let worst = land.scars.salt.iter().fold(0.0f32, |a, &b| a.max(b));
    Year { salt, worst, salted, lost: lost(land), worn }
}

pub(crate) const CSV_HEAD: &str = ",salt_watered,salt_worst,parcels_salted,ground_lost,parcels_worn";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{:.3},{:.3},{},{:.4},{}", self.salt, self.worst, self.salted, self.lost, self.worn)
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.scars;
    let y = year(world);
    format!(
        "Scars on the land: {} parcels came to be salted and {} lost a fifth of their ground; {} salted and {} worn away now, watered fields {:.0}% as salty as it gets on average and {:.0}% at worst; {:.1}% of all the land's ground lost now, at most {:.1}%",
        t.salted, t.worn, y.salted, y.worn, 100.0 * y.salt, 100.0 * y.worst, 100.0 * y.lost, 100.0 * t.most_lost
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn world(scars: bool) -> World {
        let cfg = Config { starting_population: 4, capacity: 160.0, farming: true, advanced_tech: true, soil: true, camps: true, earthworks: true, scars, ..Config::bare() };
        World::new(cfg, 3)
    }

    #[test]
    fn nothing_is_kept_without_it() {
        let w = world(false);
        assert!(!w.land.scars.on());
        assert_eq!(salted(&w.land, 0), 1.0);
        assert_eq!(cover(&w.land, 0), 1.0);
    }

    #[test]
    fn bare_slopes_lose_their_ground_and_covered_ones_get_it_back() {
        let mut w = world(true);
        let c = (0..w.land.len()).find(|&c| !w.land.is_sea(c)).unwrap();
        w.land.terrain[c] = Terrain::Hills;
        w.land.grazed[c] = 1.1;
        let untouched = w.land.fertility[c];
        new_year(&mut w);
        assert_eq!(w.land.fertility[c], untouched);
        w.land.grazed[c] = 0.0;
        w.land.stripped[c] = true;
        let first = w.land.fertility[c];
        for _ in 0..100 {
            new_year(&mut w);
        }
        let worn = w.land.fertility[c];
        assert!(worn < 0.95 * first && worn >= FLOOR * first, "{worn} of {first}");
        assert!(cover(&w.land, c) < 0.95, "woods come back thinner");
        w.land.stripped[c] = false;
        for _ in 0..200 {
            new_year(&mut w);
        }
        assert!(w.land.fertility[c] > worn && w.land.fertility[c] <= first, "it forms again, slowly");
    }

    #[test]
    fn salt_comes_up_only_where_water_is_led() {
        let mut w = world(true);
        for _ in 0..50 {
            new_year(&mut w);
        }
        assert!(w.land.scars.salt.iter().all(|&s| s == 0.0), "no ditches, no salt");
        assert_eq!(year(&w).salted, 0);
    }

    #[test]
    fn csv_columns_match_header() {
        assert_eq!(Year::default().csv().matches(',').count(), CSV_HEAD.matches(',').count());
    }
}
