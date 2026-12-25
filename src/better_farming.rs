//! Better farming: cheese, fields that change crops, orchards, and the heavy plow.
//!
//! **Dairying.** Keeping animals is one thing and living off their milk another. Those
//! who don't know how to make cheese of it have the good of fresh milk only, which few
//! grown people can stomach; the rest sours, and much of it goes to the dogs. So where
//! nobody makes cheese it matters a good deal more to be born with the gene for milk (see
//! `herds`). Those who do put some by while the grass is green, for when it isn't.
//!
//! **Changing crops.** Those who have worked it out sow pulses where grain has worn the
//! soil, more of them the worse it is, and pulses then build the soil up. Blight finds
//! less to live on from one year to the next.
//!
//! **Orchards.** Those same people plant trees that take years to bear and then need
//! hardly any work: vines and olives in the hills, dates by a river in the desert, and fruit
//! elsewhere. The fruit is dried or pressed and kept with the grain, and whoever can brew
//! makes wine of half of it (see `brewing`), which is drunk, sold and carried over the
//! hills like beer.
//!
//! **The heavy plow.** A smith who knows it can put an iron share on a plow, and two oxen
//! draw it through ground that breaks others: the clay of a forest, the
//! sod of the steppe, and river banks.
//!
//! Draws from `World::better_farming_rng`.

use crate::belief;
use crate::brewing;
use crate::camp;
use crate::farm;
use crate::herds;
use crate::land::{Land, Terrain};
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::world::{ChronicleKind, World, people};
use rand::Rng;

/// The good people have of milk that they can neither drink fresh nor make cheese of.
const SOUR: f32 = 0.6;
/// Share of the milk above that of an average month that is made into cheese to keep, and
/// what is lost of that each month.
const PUT_BY: f32 = 0.8;
const RIND: f32 = 0.02;
/// Most of what cheese they have that a household eats in a month if nobody is hungry.
const SLICE: f32 = 0.3;
/// Monthly chance that someone picks up how it is done from those they live with.
const LEARN: f64 = 0.02;

/// How much more of its land than others a household puts down to something else than the
/// best crop, on soil that is worn out, and how much more of that to pulses.
const TURNS: f32 = 0.3;
const TO_PULSES: f32 = 1.5;
/// Share of what is missing from the soil that a crop of pulses puts back, plowed in.
const PLOWED_IN: f32 = 0.25;
/// How much less often blight comes to fields that all change crops.
const CLEAN: f32 = 0.5;

/// Months of work to plant a plot of trees, what they take each year, and years over
/// which people reckon the planting.
const PLANTING: f32 = 3.0;
const PICKING: f32 = 0.5;
const LASTS: f32 = 15.0;
/// Share of their free time people give to it, and most trees a household wants, in plots.
const SHARE: f32 = 0.25;
const MOST: f32 = 3.0;
/// Most plots of trees a parcel has room for, along its paths and on ground nobody plows.
const ROOM: f32 = 12.0;
/// Months until trees first bear and until they bear in full.
const BEARS: [f32; 2] = [36.0, 96.0];
/// Food from a plot of them in a year, and the month of the local year it comes in, when
/// the grain has been in for two.
const FRUIT: f32 = 1.6;
const PICKED: u32 = 9;
/// How much a dry year does to them, next to wild food.
const DEEP_ROOTS: f32 = 0.5;
/// Months without anyone to see to them until trees are lost.
const WILD_AGAIN: u16 = 60;
/// Share of the fruit that goes into wine, what comes of it, and jars from which a
/// household has enough.
const PRESSED: f32 = 0.5;
const WINE: f32 = 1.3;
const CELLAR: f32 = 4.0;

/// What the heavy plow does for crops in a forest, on the steppe and by a river, plots more it clears in
/// a year, the cattle that draw it, and work left next to a light one.
const CLAY: f32 = 1.3;
const TURF: f32 = 1.6;
const BANKS: f32 = 1.1;
const BREAKS: u32 = 1;
const TEAM: f32 = 2.0;
const DEEP: f32 = 0.9;

/// The trees of a household, all on one parcel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grove {
    pub cell: u32,
    pub plots: f32,
    /// Months since they were planted, on average.
    pub age: f32,
    /// Months nobody has been there to see to them.
    pub idle: u16,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Food in milk made into cheese that would have gone to waste, and in cheese put by.
    pub cheese: f64,
    pub put_by: f64,
    /// Plots of trees planted, households that lost theirs, food in the fruit and jars of wine.
    pub planted: f64,
    pub lost: u32,
    pub fruit: f64,
    pub wine: f64,
}

/// How things stand, for reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    /// Share of the households with animals that make cheese.
    pub dairies: f32,
    /// Share of all plots that belong to people who change crops, and that are worked
    /// with a heavy plow.
    pub rotated: f32,
    pub heavy: f32,
    /// Plots of trees.
    pub orchards: f32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.better_farming && world.cfg.advanced_tech
}

/// How much sooner than by the usual chance someone would work a technique out, for what
/// they live by: cheese comes to those with animals to milk and something to keep it in,
/// changing crops to those with tired fields who know when to water or sow them, and the
/// heavy plow to smiths where there is clay to break.
pub(crate) fn use_for(world: &World, id: SimId, t: Tech) -> f64 {
    let s = world.sim(id);
    match t {
        Tech::Dairying => {
            let stores = [Tech::Pottery, Tech::Granary].iter().any(|&t| tech::knows(s.knows, t));
            if world.cfg.husbandry && stores && herds::lives_with_herd(world, s) { 12.0 } else { 0.0 }
        }
        Tech::CropRotation => {
            let skilled = [Tech::Irrigation, Tech::Calendar].iter().any(|&t| tech::tribe_masters(world, t));
            if skilled && !s.fields.is_empty() { 8.0 * (1.0 - farm::soil_of(s.fields.iter())) as f64 } else { 0.0 }
        }
        Tech::HeavyPlow => {
            let clay = world.tribe.cells.iter().filter(|&&c| world.land.plots[c] > 0 && breaks(&world.land, c) > 1.0).count();
            if world.cfg.husbandry && clay > 0 { 10.0 } else { 0.0 }
        }
        _ => 0.0,
    }
}

// ---- Milk ----

/// Whether someone in a household makes cheese.
fn dairy(world: &World, adults: &[SimId]) -> bool {
    tech::any_masters(world, adults, Tech::Dairying)
}

/// The good a household has of its milk besides what it drinks fresh, next to people who
/// make cheese of all of it. `drinkers` is the share of its food that goes to those who
/// can drink it.
pub(crate) fn sours(world: &World, adults: &[SimId], drinkers: f32) -> f32 {
    if !on(world) || dairy(world, adults) { 1.0 } else { drinkers + (1.0 - drinkers) * SOUR }
}

/// What a household has of so much milk this month, one way or the other.
pub(crate) fn curdled(world: &mut World, adults: &[SimId], drinkers: f32, milk: f32) -> f32 {
    if !on(world) {
        return milk;
    }
    let left = milk * sours(world, adults, drinkers);
    if dairy(world, adults) {
        world.stats.better_farming.cheese += (milk * (1.0 - drinkers) * (1.0 - SOUR)) as f64;
    }
    left
}

/// A household has so much milk this month, in a season this green, still lacks so much
/// food, and makes cheese of some or eats what it has. Returns what is left of the milk
/// to eat now, with the cheese.
pub(crate) fn cheese(world: &mut World, id: SimId, adults: &[SimId], milk: f32, season: f32, lacking: f32, hungry: bool) -> f32 {
    if !on(world) || !(world.sim(id).cheese > 0.0 || dairy(world, adults)) {
        return milk;
    }
    let had = world.sim(id).cheese;
    if milk > 0.0 && season > 1.0 && !hungry && dairy(world, adults) {
        let kept = PUT_BY * milk * (1.0 - 1.0 / season);
        world.sim_mut(id).cheese = had + kept;
        world.stats.better_farming.put_by += kept as f64;
        return milk - kept;
    }
    let eaten = (lacking - milk).clamp(0.0, if hungry { had } else { SLICE * had });
    world.sim_mut(id).cheese = had - eaten;
    milk + eaten
}

// ---- Fields ----

/// Whether a household knows to change crops from year to year.
pub(crate) fn turns(world: &World, adults: &[SimId]) -> bool {
    on(world) && tech::any_masters(world, adults, Tech::CropRotation)
}

/// How much more of its land a household sets aside for other crops than the best, and
/// how much more of that it wants for pulses, on soil in this condition.
pub(crate) fn rests(world: &World, head: SimId, soil: f32) -> (f32, f32) {
    if turns(world, &[head]) { (TURNS * (1.0 - soil), 1.0 + TO_PULSES * (1.0 - soil)) } else { (0.0, 1.0) }
}

/// Share of what is missing from the soil that pulses put back while they grow, for those
/// who plow them in.
pub(crate) fn plowed_in(world: &World, head: SimId) -> Option<f32> {
    turns(world, &[head]).then_some(PLOWED_IN)
}

/// How much less often blight comes where this share of the fields changes crops.
pub(crate) fn clean(turned: f32) -> f32 {
    1.0 - CLEAN * turned.clamp(0.0, 1.0)
}

/// How much better crops do on a parcel's ground for a plow that turns it over.
fn breaks(land: &Land, cell: usize) -> f32 {
    let clay = if land.terrain[cell] == Terrain::Forest {
        CLAY
    } else if land.fertility.is_steppe(cell) {
        TURF
    } else {
        1.0
    };
    if land.has_river(cell) && land.terrain[cell] != Terrain::Desert { clay * BANKS } else { clay }
}

/// Whether a household works its fields with a heavy plow: it knows how to plow, has the
/// oxen, and a smith to go to for the share.
pub(crate) fn heavy_plow(world: &World, adults: &[SimId]) -> bool {
    on(world)
        && tech::any_masters(world, adults, Tech::Plow)
        && adults.iter().map(|&a| world.sim(a).herd[herds::CATTLE]).sum::<f32>() >= TEAM
        && tech::guided(world, adults, Tech::HeavyPlow)
}

/// What it makes of a parcel's ground, the share of the work left, and plots more to clear.
pub(crate) fn turned_over(land: &Land, cell: usize, heavy: bool) -> f32 {
    if heavy { breaks(land, cell) } else { 1.0 }
}

pub(crate) fn effort(world: &World, adults: &[SimId]) -> f32 {
    if heavy_plow(world, adults) { DEEP } else { 1.0 }
}

pub(crate) fn clears(world: &World, adults: &[SimId]) -> u32 {
    if heavy_plow(world, adults) { BREAKS } else { 0 }
}

// ---- Trees ----

/// How well trees do on a parcel: vines and olives like a slope, and dates a river in the
/// desert.
fn suits(land: &Land, cell: usize) -> f32 {
    match land.terrain[cell] {
        Terrain::Hills => 1.3,
        Terrain::Desert if land.has_river(cell) => 1.3,
        Terrain::Plains => 0.9,
        Terrain::Forest => 0.7,
        Terrain::Mountain => 0.5,
        Terrain::Desert | Terrain::Sea => 0.0,
    }
}

/// What people grow there.
fn kind(land: &Land, cell: usize) -> &'static str {
    match land.terrain[cell] {
        Terrain::Hills => "vines and olives",
        Terrain::Desert => "date palms",
        _ => "fruit trees",
    }
}

/// How much of a full crop trees of this age bear.
fn bearing(age: f32) -> f32 {
    ((age - BEARS[0]) / (BEARS[1] - BEARS[0])).clamp(0.0, 1.0)
}

/// Whether trees on a parcel would bring a household more than the time they take.
fn pays(world: &World, adults: &[SimId], cell: usize) -> bool {
    farm::beats(world, adults, FRUIT * suits(&world.land, cell), PICKING + PLANTING / LASTS)
}

/// Where a household would plant: where its trees are, or the best of the parcels it has
/// fields on that has room left.
fn site(world: &World, adults: &[SimId], taken: &[(u32, f32)]) -> Option<u32> {
    let head = world.sim(adults[0]);
    if let Some(g) = head.grove {
        return (g.idle == 0 && g.plots < MOST).then_some(g.cell);
    }
    let room = |c: usize| ROOM - taken.iter().filter(|t| t.0 as usize == c).map(|t| t.1).sum::<f32>();
    let open = head.fields.iter().map(|f| f.cell).filter(|&c| suits(&world.land, c) > 0.0 && room(c) >= MOST && camp::field_walk(world, c) >= 1.0);
    open.reduce(|a, b| if suits(&world.land, b) > suits(&world.land, a) { b } else { a }).map(|c| c as u32)
}

/// A month in the active tribe: people pick up from their own how it is done, trees grow
/// and bear, and households see whether to plant any.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let members = world.tribe.members.clone();
    let picked = farm::local_month(world) == PICKED;
    let taken: Vec<(u32, f32)> = members.iter().filter_map(|&id| world.sim(id).grove).map(|g| (g.cell, g.plots)).collect();
    for &id in &members {
        let s = world.sim_mut(id);
        (s.plants, s.cheese) = (None, s.cheese * (1.0 - RIND));
        tend(world, id, picked);
        let Some(adults) = farm::household(world, id) else { continue };
        learn(world, &adults);
        if world.tribe.outcast.is_some() || world.sim(id).fields.is_empty() || !turns(world, &adults) {
            continue;
        }
        let home = world.sim(id).camp;
        let before = std::mem::replace(&mut world.tribe.camp, home);
        let site = site(world, &adults, &taken).filter(|&c| pays(world, &adults, c as usize));
        world.tribe.camp = before;
        for a in adults {
            world.sim_mut(a).plants = site.map(|c| (c, id));
        }
    }
}

/// Whoever lives with someone who makes cheese or changes crops picks it up.
fn learn(world: &mut World, adults: &[SimId]) {
    for t in [Tech::Dairying, Tech::CropRotation] {
        if !adults.iter().any(|&a| tech::knows(world.sim(a).knows, t)) {
            continue;
        }
        let young: Vec<SimId> = farm::young(world, adults[0]).filter(|&c| world.sim(c).age >= crate::sim::ages::FORAGING).collect();
        for id in adults.iter().copied().chain(young) {
            if tech::can_learn(world.sim(id).knows, t) && world.better_farming_rng.gen_bool(LEARN) {
                world.learn(id, tech::with(&[t]));
            }
        }
    }
}

/// Someone's trees grow a month older, bear once a year, and go wild with nobody there.
fn tend(world: &mut World, id: SimId, picked: bool) {
    let Some(mut g) = world.sim(id).grove else { return };
    let cell = g.cell as usize;
    let home = world.sim(id).camp;
    let before = std::mem::replace(&mut world.tribe.camp, home);
    let near = world.land.owner[cell] == world.tribe.id && camp::field_walk(world, cell) > 0.0;
    world.tribe.camp = before;
    g.age += 1.0;
    g.idle = if near { 0 } else { g.idle + 1 };
    if g.idle > WILD_AGAIN {
        world.stats.better_farming.lost += 1;
        world.sim_mut(id).grove = None;
        return;
    }
    world.sim_mut(id).grove = Some(g);
    if !picked || g.idle > 0 {
        return;
    }
    let weather = (1.0 + DEEP_ROOTS * (world.land.weather[cell] - 1.0)).max(0.0);
    let fruit = FRUIT * g.plots * bearing(g.age) * suits(&world.land, cell) * weather;
    if fruit <= 0.0 {
        return;
    }
    let s = world.sim(id);
    let vintner = brewing::on(world) && belief::dry(world, s) == 0.0 && s.beer < CELLAR && {
        let mut adults = crate::marriage::spouses(s);
        adults.push(id);
        tech::any_masters(world, &adults, Tech::Brewing)
    };
    let pressed = if vintner { PRESSED * fruit } else { 0.0 };
    let s = world.sim_mut(id);
    let seed = s.seed;
    farm::add_grain(s, fruit - pressed, seed);
    s.beer += WINE * pressed;
    let t = &mut world.stats.better_farming;
    t.fruit += fruit as f64;
    t.wine += (WINE * pressed) as f64;
}

/// Someone gives part of their free time to planting. Returns the time spent.
pub(crate) fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    let s = world.sim(id);
    let Some((cell, head)) = s.plants else { return 0.0 };
    if free <= 0.0 || s.role.is_some() || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE || !world.sim(head).alive {
        return 0.0;
    }
    let had = world.sim(head).grove.unwrap_or(Grove { cell, ..Grove::default() });
    let time = (SHARE * free).min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD).min((MOST - had.plots).max(0.0) * PLANTING);
    if time <= 0.0 {
        return 0.0;
    }
    let more = time / PLANTING;
    let plots = had.plots + more;
    world.sim_mut(head).grove = Some(Grove { plots, age: had.age * had.plots / plots, ..had });
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    let t = &mut world.stats.better_farming;
    let first = t.planted == 0.0;
    t.planted += more as f64;
    if first {
        let owner = world.tribe.id;
        let what = kind(&world.land, cell as usize);
        world.chronicle(ChronicleKind::Discovery, 1, owner, format!("The {} planted {what}, the first anywhere to wait for trees to bear", people(owner)));
    }
    time
}

/// The trees and cheese of someone who died go to their heir.
pub(crate) fn inherit(world: &mut World, dead: SimId) {
    let s = world.sim_mut(dead);
    let (grove, cheese) = (s.grove.take(), std::mem::take(&mut s.cheese));
    if grove.is_none() && cheese <= 0.0 {
        return;
    }
    let staying = world.tribe.members.clone();
    let Some(heir) = farm::heir(world, dead, &staying) else { return };
    let h = world.sim_mut(heir);
    h.cheese += cheese;
    // Of two, they see to the larger.
    let plots = |g: Option<Grove>| g.map_or(0.0, |g| g.plots);
    if plots(grove) > plots(h.grove) {
        h.grove = grove;
    }
}

/// How things stand among some tribes.
pub fn of<'a>(world: &World, tribes: impl Iterator<Item = &'a crate::world::Tribe>) -> Stock {
    if !on(world) {
        return Stock::default();
    }
    let (mut herders, mut dairies, mut plots) = (0u32, 0u32, [0.0f32; 3]);
    let mut orchards = 0.0;
    for t in tribes {
        let smith = world.cfg.castes && tech::any_masters(world, &t.members, Tech::HeavyPlow);
        for s in t.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive) {
            orchards += s.grove.map_or(0.0, |g| g.plots);
            if herds::has_any(&s.herd) {
                herders += 1;
                dairies += tech::knows(s.knows, Tech::Dairying) as u32;
            }
            let n = s.fields.iter().map(|f| f.plots).sum::<u32>() as f32;
            plots[0] += n;
            if tech::knows(s.knows, Tech::CropRotation) {
                plots[1] += n;
            }
            if s.herd[herds::CATTLE] >= TEAM && tech::knows(s.knows, Tech::Plow) && (smith || tech::knows(s.knows, Tech::HeavyPlow)) {
                plots[2] += n;
            }
        }
    }
    let share = |n: f32| n / plots[0].max(1.0);
    Stock { dairies: dairies as f32 / herders.max(1) as f32, rotated: share(plots[1]), heavy: share(plots[2]), orchards }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crops::Crop;
    use crate::farm::Field;
    use crate::world::Config;

    const HERE: usize = 9;

    /// A household of one, camped by four plots of their own, among a few others with nothing.
    fn world(ground: Terrain) -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: 6, capacity: 160.0, farming: true, husbandry: true, advanced_tech: true, soil: true, camps: true, crop_diversity: true, better_farming: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.cells = (0..16).collect();
        w.land.owner[..16].fill(w.tribe.id);
        w.land.terrain[HERE] = ground;
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.partner, s.patron, s.age, s.starvation, s.camp, s.brought, s.grain) = (None, None, 300, -1.0, HERE, 1.0, 0.0);
            (s.children, s.fields, s.knows) = (Vec::new(), Vec::new(), 0);
        }
        let s = w.sim_mut(m[0]);
        s.knows = tech::with(&[Tech::Cultivation, Tech::Husbandry]);
        s.fields = vec![Field { cell: HERE, kind: Crop::Grain, plots: 4, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: Some(0.3), titled: false, fallow: 0, sow_again: None }];
        w.tribe.camp = HERE;
        w.land.plots[HERE] = 4;
        (w, m)
    }

    fn teach(w: &mut World, id: SimId, t: Tech) {
        w.sim_mut(id).knows |= tech::with(&[t]);
    }

    #[test]
    fn those_who_make_no_cheese_have_the_good_of_little_milk_unless_they_can_drink_it() {
        let (mut w, m) = world(Terrain::Plains);
        assert_eq!([sours(&w, &m[..1], 0.0), sours(&w, &m[..1], 1.0)], [SOUR, 1.0]);
        teach(&mut w, m[0], Tech::Dairying);
        assert_eq!(sours(&w, &m[..1], 0.0), 1.0);
        assert_eq!(curdled(&mut w, &m[..1], 0.0, 2.0), 2.0);
        assert_eq!(w.stats.better_farming.cheese, 2.0 * (1.0 - SOUR) as f64);
        w.cfg.better_farming = false;
        assert_eq!(sours(&w, &m[1..2], 0.0), 1.0, "as it was before anyone asked");
    }

    #[test]
    fn cheese_is_put_by_while_the_grass_is_green_and_eaten_when_it_is_not() {
        let (mut w, m) = world(Terrain::Plains);
        assert_eq!(cheese(&mut w, m[0], &m[..1], 1.0, 1.5, 1.0, false), 1.0, "who doesn't know how keeps none");
        teach(&mut w, m[0], Tech::Dairying);
        let eaten = cheese(&mut w, m[0], &m[..1], 1.0, 1.5, 1.0, false);
        let kept = w.sim(m[0]).cheese;
        assert!(kept > 0.1 && (eaten + kept - 1.0).abs() < 1e-5);
        assert_eq!(cheese(&mut w, m[0], &m[..1], 1.0, 1.5, 1.0, true), 1.0, "the hungry keep nothing");
        let lean = cheese(&mut w, m[0], &m[..1], 0.2, 0.6, 1.0, false);
        assert!(lean > 0.2 && lean < 0.2 + kept);
        assert!(cheese(&mut w, m[0], &m[..1], 0.0, 0.6, 9.0, true) > 0.0 && w.sim(m[0]).cheese < 1e-6);
        w.sim_mut(m[0]).cheese = 1.0;
        month(&mut w);
        assert!(w.sim(m[0]).cheese < 1.0);
    }

    #[test]
    fn those_who_change_crops_sow_pulses_on_tired_soil_and_mend_it() {
        let pulses = |knows: bool, soil: f32| {
            let (mut w, m) = world(Terrain::Plains);
            let s = w.sim_mut(m[0]);
            (s.grain, s.seed, s.strains) = (10.0, 0.9, [0.0, 0.8]);
            s.fields[0].plots = 100;
            s.fields[0].soil = Some(soil);
            if knows {
                teach(&mut w, m[0], Tech::CropRotation);
            }
            let fields = std::mem::take(&mut w.sim_mut(m[0]).fields);
            w.sim_mut(m[0]).fields = crate::crops::assign(&mut w, m[0], fields);
            w.sim(m[0]).fields.iter().filter(|f| f.kind == Crop::Pulses).map(|f| f.plots).sum::<u32>()
        };
        assert!(pulses(true, 0.3) > 2 * pulses(false, 0.3) && pulses(true, 0.3) < 70, "{} {}", pulses(true, 0.3), pulses(false, 0.3));
        assert!(pulses(true, 0.9) < pulses(true, 0.3));
        let after = |knows: bool, kind: Crop| {
            let (mut w, m) = world(Terrain::Plains);
            if knows {
                teach(&mut w, m[0], Tech::CropRotation);
            }
            let f = &mut w.sim_mut(m[0]).fields[0];
            (f.kind, f.sown) = (kind, Some(0));
            for _ in 0..6 {
                farm::farm_stage(&mut w);
                w.sim_mut(m[0]).fields[0].sown = Some(0);
            }
            w.sim(m[0]).fields[0].soil.expect("it counts")
        };
        assert!(after(true, Crop::Pulses) > 0.3 && after(false, Crop::Pulses) < 0.3);
        assert_eq!(after(true, Crop::Grain), after(false, Crop::Grain));
        assert!(clean(1.0) < clean(0.4) && clean(0.0) == 1.0);
    }

    #[test]
    fn it_takes_oxen_a_smith_and_clay_for_the_heavy_plow_to_be_of_use() {
        let (mut w, m) = world(Terrain::Forest);
        let head = &m[..1];
        teach(&mut w, m[0], Tech::Plow);
        w.sim_mut(m[0]).herd[herds::CATTLE] = 3.0;
        let yields = |w: &World, cell: usize| farm::crop_yield_for(w, head)(&w.land, cell, 1.0);
        let light = (yields(&w, HERE), farm::plot_labour(&w, head));
        w.cfg.castes = true;
        teach(&mut w, m[1], Tech::HeavyPlow);
        assert!(heavy_plow(&w, head), "they go to the smith");
        let heavy = (yields(&w, HERE), farm::plot_labour(&w, head));
        assert!((heavy.0 / light.0 - CLAY).abs() < 1e-4 && heavy.1 < light.1);
        w.land.terrain[HERE] = Terrain::Plains;
        assert_eq!(turned_over(&w.land, HERE, true), 1.0, "light soil needs no more than a light plow");
        w.sim_mut(m[0]).herd[herds::CATTLE] = 1.0;
        assert!(!heavy_plow(&w, head), "with one ox");
    }

    #[test]
    fn an_orchard_is_planted_waited_for_and_left_to_children() {
        let (mut w, m) = world(Terrain::Hills);
        month(&mut w);
        assert_eq!(w.sim(m[0]).plants, None, "nobody showed them how");
        teach(&mut w, m[0], Tech::CropRotation);
        month(&mut w);
        assert_eq!(w.sim(m[0]).plants, Some((HERE as u32, m[0])));
        for _ in 0..100 {
            w.sim_mut(m[0]).starvation = -1.0;
            build(&mut w, m[0], 1.0);
        }
        let g = w.sim(m[0]).grove.expect("planted");
        assert!((g.plots - MOST).abs() < 1e-3, "{g:?}");
        // Nothing for years, then every autumn.
        let mut years = Vec::new();
        for _ in 0..12 {
            let before = w.stats.better_farming.fruit;
            for _ in 0..12 {
                month(&mut w);
                w.month += 1;
            }
            years.push(w.stats.better_farming.fruit - before);
        }
        assert!(years[..2].iter().all(|&f| f == 0.0) && years[4] > 0.0 && years[11] > years[4], "{years:?}");
        assert!(w.sim(m[0]).grain > 0.0 && w.sim(m[0]).beer == 0.0);
        // Their child has them after them, and loses them by leaving.
        w.sim_mut(m[0]).children = vec![m[1]];
        w.sim_mut(m[1]).mother = Some(m[0]);
        w.sim_mut(m[0]).alive = false;
        inherit(&mut w, m[0]);
        assert_eq!(w.sim(m[1]).grove.map(|g| g.plots), Some(MOST));
        w.land.owner[HERE] = 99;
        (0..=WILD_AGAIN).for_each(|_| month(&mut w));
        assert_eq!((w.sim(m[1]).grove, w.stats.better_farming.lost), (None, 1));
    }

    #[test]
    fn whoever_brews_makes_wine_of_their_fruit() {
        let (mut w, m) = world(Terrain::Hills);
        w.cfg.brewing = true;
        teach(&mut w, m[0], Tech::Brewing);
        w.sim_mut(m[0]).grove = Some(Grove { cell: HERE as u32, plots: 2.0, age: 200.0, idle: 0 });
        tend(&mut w, m[0], true);
        assert!(w.sim(m[0]).beer > 1.0 && w.stats.better_farming.wine > 1.0);
        let cellar = w.sim(m[0]).beer;
        w.sim_mut(m[0]).beer = CELLAR;
        tend(&mut w, m[0], true);
        assert_eq!(w.sim(m[0]).beer, CELLAR, "full");
        assert!(cellar < CELLAR);
    }

    #[test]
    fn without_it_nobody_works_any_of_it_out() {
        let run = |better_farming: bool| {
            let mut w = World::new(Config { years: 30, farming_tribes: 2, better_farming, ..Config::default() }, 2);
            while !w.is_extinct() && w.month < 360 {
                w.step();
            }
            let known = w.population().fold(0, |k, s| k | s.knows);
            [Tech::Dairying, Tech::CropRotation, Tech::HeavyPlow].iter().any(|&t| tech::knows(known, t)) || w.stats.better_farming != Tally::default()
        };
        assert!(!run(false));
    }
}
