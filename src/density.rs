//! How full the land gets: about as full as it was.
//!
//! Hunters and gatherers live at one to every eight square kilometres or so, the first farmers at one
//! to every one or two, and peoples with bronze at two or three to each. Worlds used to stay at a fifth of that and
//! less, and it wasn't land they were short of. Epidemics kept them down: the more people there were, the more often
//! something jumped from a herd, half of it new to everyone.
//!
//! - **Old acquaintances.** The more sicknesses people have met, the likelier the next is one of those. Each time
//!   one comes back it is milder. New ones jump from herds less often.
//! - **Everyday sickness** and a **poor diet** kill fewer small children.
//! - The **wild** has 1.6 times as much to offer.
//! - Mothers who live off fields wait longer for the next child.
//! - **Fields** take up less of the wild, so more fit into a parcel, and bring in more.
//!
//! What a people can do with its land still comes of what it knows: draft animals and the plow, water led to the
//! fields, dung and iron make the difference between the ages.
//!
//! All of it are factors on what was there before. With `--no-density` they are 1.

use crate::world::{Config, World};

/// Sicknesses met at which the next one is as likely to be an old one as a new one.
const MET: f32 = 4.0;
/// How deadly a sickness is each time it comes back, next to the last time, and the mildest one gets.
const WORN: f32 = 0.7;
const MILDEST: f32 = 0.004;
/// How often they jump from animals, how many everyday sickness kills, and how many small children poor food does.
const JUMPS: f32 = 0.3;
/// Land in km² on which herds pass on that much. What starts somewhere goes round a whole map, so on a wider one it would
/// come as often for each herd and reach everyone: it goes by how thick the herds stand, not by how many there are.
const AROUND: f32 = 700.0;
const EASED: f32 = 0.5;
const FARE: f32 = 0.4;
/// What the wild has to offer.
const WILD: f32 = 1.6;
/// Wild food a plot takes the place of on a map of hexes, and what it brings in.
const ROOM: f32 = 0.3;
const HARVEST: f32 = 1.5;
/// How much longer mothers wait for the next child who live off fields alone, custom aside.
const SPACING: f32 = 1.4;

fn factor(world: &World, x: f32) -> f32 {
    if world.cfg.density { x } else { 1.0 }
}

/// Chance that a sickness that jumps from an animal is one people have met before, if that would be `usual`.
pub(crate) fn met_before(world: &World, usual: f64) -> f64 {
    let n = world.strains.len() as f32;
    if world.cfg.density { (n / (n + MET)) as f64 } else { usual }
}

/// A sickness people have met before is back.
pub(crate) fn back_again(world: &mut World, strain: usize) {
    if world.cfg.density && !world.outbreaks.iter().any(|o| o.strain == strain && o.end.is_none()) {
        let s = &mut world.strains[strain];
        s.deadly = (WORN * s.deadly).max(MILDEST.min(s.deadly));
    }
}

pub(crate) fn jumps(world: &World) -> f32 {
    let km2 = (0..world.land.len()).filter(|&c| !world.land.is_sea(c)).count() as f32 * world.land.parcel_km2();
    factor(world, JUMPS * (AROUND / km2).min(1.0))
}

pub(crate) fn everyday(world: &World) -> f32 {
    factor(world, EASED)
}

pub(crate) fn poor_fare(world: &World) -> f32 {
    factor(world, FARE)
}

/// How much longer a mother waits, who has this share of her food from fields.
pub(crate) fn spacing(world: &World, grain: f32) -> f32 {
    factor(world, 1.0 + (SPACING - 1.0) * grain)
}

/// People the wild of the whole map can feed, if it would be so many.
pub(crate) fn wild(cfg: &Config) -> f32 {
    if cfg.density && cfg.terrain { WILD * cfg.capacity } else { cfg.capacity }
}

/// How much less of the wild a plot takes the place of, and how much more it brings in, where parcels are hexes.
/// There is more of it on every bit of ground, but a field covers no more ground for it.
pub(crate) const INTENSIVE: (f32, f32) = (ROOM * WILD, HARVEST);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disease::Strain;

    /// A small world with parcels of the usual size, where everybody farms.
    fn small(density: bool, years: u32, seed: u64) -> World {
        let mut w = World::new(Config { grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 2, farming_tribes: 2, years, density, ..Config::default() }, seed);
        w.run();
        w
    }

    #[test]
    fn sicknesses_people_know_come_back_oftener_and_milder() {
        let mut w = World::new(Config { density: true, ..Config::bare() }, 1);
        assert_eq!(met_before(&w, 0.5), 0.0);
        for _ in 0..12 {
            w.strains.push(Strain { deadly: 0.1, catching: 0.2 });
        }
        assert_eq!(met_before(&w, 0.5), 0.75);
        back_again(&mut w, 3);
        assert!((w.strains[3].deadly - 0.07).abs() < 1e-6 && w.strains[2].deadly == 0.1);
        (0..100).for_each(|_| back_again(&mut w, 3));
        assert_eq!(w.strains[3].deadly, MILDEST);
        w.cfg.density = false;
        back_again(&mut w, 2);
        assert_eq!((met_before(&w, 0.5), w.strains[2].deadly), (0.5, 0.1));
        assert_eq!([jumps(&w), everyday(&w), poor_fare(&w), spacing(&w, 1.0)], [1.0; 4]);
    }

    #[test]
    fn fields_take_less_room_and_bring_in_more() {
        let land = |density| World::new(Config { density, terrain: true, ..Config::default().plain() }, 4).land;
        let (full, empty) = (land(true), land(false));
        let c = (0..full.len()).find(|&c| empty.room(c) > 5).unwrap();
        assert!(full.room(c) > 3 * empty.room(c));
        assert!((full.fertility.crops(c) / empty.fertility.crops(c) - HARVEST).abs() < 1e-3);
        assert_eq!(full.fertility[c], empty.fertility[c]);
    }

    #[test]
    fn farmers_fill_the_land_as_they_did() {
        let km2 = 0.77 * 32.0 * 32.0 * 0.866;
        let mean = |w: &World| w.stats.yearly.iter().skip(150).map(|y| y.population as f32).sum::<f32>() / (w.stats.yearly.len() - 150) as f32 / km2;
        // One world may fare badly all by itself, so there are two of each.
        let two = |density: bool| {
            let worlds = std::thread::scope(|s| [3, 4].map(|seed| s.spawn(move || mean(&small(density, 250, seed)))).map(|t| t.join().unwrap()));
            worlds.iter().sum::<f32>() / 2.0
        };
        let (full, empty) = (two(true), two(false));
        assert!(full > 0.4 && full < 2.5 && full > 1.5 * empty, "{full} and {empty}");
    }
}
