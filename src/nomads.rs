//! Nomads: peoples who live off their herds and go where the grass is.
//!
//! Nobody decides to be a nomad. A people that keeps many animals and works little land
//! for a couple of years on end has become one, and is one no longer once it lives by its fields.
//! Most of them come up on the **steppe**: plains and hills away from any river or coast, too
//! dry to be worth sowing without a heavy plow, where the grass is better than anywhere. There
//! it takes less to get a herd together, for there is more running wild.
//!
//! Nomads live in tents and carry them on their animals, so breaking camp costs them little
//! and they go further. Their herds graze not only their own land but any nobody holds within
//! two days of the camp. They think little of digging, and take up fields only when those
//! pay handsomely.
//!
//! What they lack they get from people who sow, one way or the other. They **trade** animals for grain,
//! and pay for tools and weapons in animals. Those who ride also **raid** further than others, and in a dry
//! year, when the grass fails, they come more often. So there is peace on the edge of the
//! steppe as long as it rains.
//!
//! Draws no random numbers.

use crate::cloth;
use crate::better_farming;
use crate::camp;
use crate::herds::{self, HORSES, SPECIES};
use crate::land::{Land, Terrain};
use crate::sim::SimId;
use crate::tech::{self, Tech};
use crate::world::{ChronicleKind, Config, Tribe, World, people};

/// Meat on the hoof to each of a people, and plots to each, that make nomads of them, and
/// with which they stay nomads.
const HERDS: [f32; 2] = [2.2, 0.8];
const FIELDS: [f32; 2] = [0.25, 0.45];
/// How much of the way there a month takes them, and the point from which they are, and
/// below which they are no longer.
const A_MONTH: f32 = 1.0 / 24.0;
const ARE: f32 = 0.65;
const WERE: f32 = 0.35;
/// Fewest people it is worth telling of.
const WORTH_TELLING: usize = 15;

/// Share of a parcel and those around it that is dry and open from which it is steppe.
const WIDE: f32 = 0.4;
/// What crops do on it next to the same ground with more rain, where the sod is as thick
/// as the soil under it, and how much more grass there is of what each kind of animal eats.
pub(crate) const SOD: f32 = 0.45;
pub(crate) const GRASS: [f32; SPECIES] = [1.5, 1.5, 1.8];
/// How much sooner people get wild animals together where all around is steppe.
const PLENTY: f32 = 2.0;
/// Steps from camp that nomads take their herds, and most a camp goes in a month, next to others.
pub(crate) const FURTHER: usize = 1;
const LONG_MARCH: usize = 2;
/// Share of the time that others take to break camp, and how much more their animals carry.
const TENTS: f32 = 0.4;
const WAGONS: f32 = 1.5;
/// How much more than for others a field must bring for nomads to stoop to it.
const STOOPS: f32 = 2.0;

/// Steps further that they ride to raid, and how much more they do when all the grass is gone.
const RIDE: usize = 2;
const PARCHED: f32 = 2.0;
/// Share of the grass that is gone when they come for want of it.
const SHORT: f32 = 0.25;
/// Animals beyond this many times a herd just started that nomads would part with, share
/// of those in a deal, animals below which others would have more, and what one is worth
/// next to the meat on it, and a horse.
const TO_SPARE: f32 = 2.0;
const PART_WITH: f32 = 0.5;
const FEW: f32 = 3.0;
const ON_THE_HOOF: f32 = 1.2;
const A_HORSE: f32 = 2.5;

/// What each founder of a people that arrives with herds has: animals of each kind, and
/// food put by.
const FOUNDING_HERD: [f32; SPECIES] = [12.0, 1.0, 0.7];
const FOUNDING_STORE: f32 = 2.0;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times a people took to the steppe, and gave it up for fields.
    pub took_up: u32,
    pub settled: u32,
    /// Raids nomads made, those in a year in which the grass failed, and how many they won.
    pub raids: u32,
    pub parched: u32,
    pub won: u32,
    /// Animals sold on the hoof, and food in those that went to pay for other things.
    pub sold: [f64; SPECIES],
    pub paid: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.nomads && world.cfg.husbandry && world.cfg.camps
}

/// The open country away from rivers and the sea dries out into steppe, before anybody
/// comes to live there.
pub(crate) fn dry_out(cfg: &Config, land: &mut Land) {
    if !(cfg.nomads && cfg.husbandry && cfg.camps && cfg.terrain) {
        return;
    }
    let wet = |c: usize| land.has_river(c) || land.is_coastal(c);
    let dry = |c: usize| matches!(land.terrain[c], Terrain::Plains | Terrain::Hills | Terrain::Desert) && !wet(c);
    let steppe = (0..land.len())
        .map(|c| {
            let around: Vec<usize> = land.neighbours(c).into_iter().collect();
            let open = around.iter().filter(|&&n| dry(n)).count() + 1;
            dry(c) && land.terrain[c] != Terrain::Desert && open as f32 >= WIDE * (around.len() + 1) as f32
        })
        .collect();
    land.fertility.dry_out(steppe);
}

/// How much sooner people who camp somewhere get a herd together from the wild.
pub(crate) fn plenty(world: &World, near: &[usize]) -> f64 {
    if !on(world) || near.is_empty() {
        return 1.0;
    }
    let open = near.iter().filter(|&&c| world.land.fertility.is_steppe(c)).count() as f32 / near.len() as f32;
    (1.0 + PLENTY * open) as f64
}

/// Steps from camp that a people's herds graze beyond the usual, and whether they go on
/// land nobody holds.
pub(crate) fn wander(tribe: &Tribe) -> usize {
    if tribe.nomads { FURTHER } else { 0 }
}

/// Steps further than others that camps of the active tribe go in a month, the share of
/// the time that it takes them, and how much more their animals carry.
pub(crate) fn march(world: &World) -> (usize, f32, f32) {
    if world.tribe.nomads { (LONG_MARCH, TENTS, WAGONS) } else { (0, 1.0, 1.0) }
}

/// How much more a field must bring to be worth it to people of the active tribe.
pub(crate) fn stoops(world: &World) -> f32 {
    if world.tribe.nomads { STOOPS } else { 1.0 }
}

// ---- Raids ----

/// Steps further than others that riders of a tribe go to raid.
pub(crate) fn rides(tribe: &Tribe) -> usize {
    if tribe.nomads { RIDE } else { 0 }
}

/// Share of its grass that a people's land lacks this month.
fn parched(world: &World, tribe: &Tribe) -> f32 {
    let land = &world.land;
    let lacks: f32 = tribe.cells.iter().map(|&c| (1.0 - land.weather[c].min(1.0) * land.grass[c]).max(0.0)).sum();
    lacks / tribe.cells.len().max(1) as f32
}

/// How much more a tribe is out to raid for want of grass.
pub(crate) fn driven(world: &World, tribe: &Tribe) -> f32 {
    if tribe.nomads { 1.0 + PARCHED * parched(world, tribe) } else { 1.0 }
}

/// Nomads of tribe `a` have raided another.
pub(crate) fn raided(world: &mut World, a: usize, won: bool) {
    if !world.tribes[a].nomads {
        return;
    }
    let dry = parched(world, &world.tribes[a]) > SHORT;
    let t = &mut world.stats.nomads;
    t.raids += 1;
    t.parched += dry as u32;
    t.won += won as u32;
}

// ---- Trade ----

/// Animals of a kind that someone among nomads would part with.
pub(crate) fn spare(world: &World, id: SimId, k: usize) -> f32 {
    let s = world.sim(id);
    if !s.alive || s.is_bound(world.month) { 0.0 } else { (PART_WITH * (s.herd[k] - TO_SPARE * herds::to_start(k))).max(0.0).floor() }
}

/// Animals nomads bring to sell: whose, of what kind and how many.
pub(crate) fn sells(world: &World, tribe: &Tribe, members: &[SimId]) -> Option<(SimId, usize, f32)> {
    if !tribe.nomads {
        return None;
    }
    let lots = members.iter().flat_map(|&id| (0..SPECIES).map(move |k| (id, k))).map(|(id, k)| (id, k, spare(world, id, k).min(herds::to_start(k))));
    lots.filter(|x| x.2 >= 1.0).max_by(|a, b| price(a.1, a.2).total_cmp(&price(b.1, b.2)).then(b.0.cmp(&a.0)))
}

/// Whether someone would keep animals of this kind if they had a few more: they know how,
/// and have too few to divide.
pub(crate) fn would_keep(world: &World, id: SimId, k: usize) -> bool {
    let s = world.sim(id);
    let craft = if k == HORSES { Tech::Horsemanship } else { Tech::Husbandry };
    on(world) && (k != HORSES || world.cfg.horses) && tech::knows(s.knows, craft) && s.herd[k] < FEW * herds::to_start(k)
}

pub(crate) fn price(k: usize, n: f32) -> f32 {
    let mut lot = [0.0; SPECIES];
    lot[k] = n;
    herds::meat(&lot) * over_meat(k)
}

/// What an animal usually goes for next to the meat on it.
pub(crate) fn over_meat(k: usize) -> f32 {
    if k == HORSES { A_HORSE } else { ON_THE_HOOF }
}

/// Animals change hands, or are driven off by robbers.
pub(crate) fn sold(world: &mut World, from: SimId, to: Option<SimId>, k: usize, n: f32) {
    let n = n.min(world.sim(from).herd[k]);
    herds::drive_off(world, from, k, n, to);
    world.stats.nomads.sold[k] += n as f64;
}

/// Nomads have no grain to pay with, but have animals: who has most to spare here, and
/// the food in them.
pub(crate) fn purse(world: &World, tribe: &Tribe, members: &[SimId]) -> Option<(SimId, f32)> {
    if !tribe.nomads {
        return None;
    }
    let meat = |id: SimId| herds::meat(&std::array::from_fn(|k| if k == HORSES { 0.0 } else { spare(world, id, k) }));
    members.iter().map(|&id| (id, meat(id))).filter(|x| x.1 >= 1.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
}

/// Someone pays so much food in animals.
pub(crate) fn pay(world: &mut World, id: SimId, mut food: f32) {
    world.stats.nomads.paid += food as f64;
    for k in (0..HORSES).rev() {
        let mut one = [0.0; SPECIES];
        one[k] = 1.0;
        let each = herds::meat(&one);
        let n = spare(world, id, k).min(food / each);
        world.sim_mut(id).herd[k] -= n;
        food -= n * each;
    }
}

// ---- Who they are ----

/// Whether so much meat on the hoof and so many plots to each make nomads of a people that
/// is one already, or not.
fn lives_by_herds(meat: f32, plots: f32, already: bool) -> bool {
    let k = already as usize;
    meat >= HERDS[k] && plots <= FIELDS[k]
}

/// A month in the active tribe: it sees what it lives by.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let people_of = |world: &World| world.tribe_population(&world.tribe).count().max(1);
    let n = people_of(world);
    let mut herd = [0.0; SPECIES];
    let mut plots = 0;
    for s in world.tribe_population(&world.tribe) {
        (0..SPECIES).for_each(|k| herd[k] += s.herd[k]);
        plots += s.fields.iter().map(|f| f.plots).sum::<u32>();
    }
    let was = world.tribe.nomads;
    let so = lives_by_herds(herds::meat(&herd) / n as f32, plots as f32 / n as f32, was) && world.tribe.outcast.is_none();
    let tribe = &mut world.tribe;
    tribe.roams += A_MONTH * (so as u8 as f32 - tribe.roams);
    tribe.nomads = if was { tribe.roams > WERE } else { tribe.roams > ARE };
    if tribe.nomads == was {
        return;
    }
    let id = tribe.id;
    let t = &mut world.stats.nomads;
    let text = if was {
        t.settled += 1;
        if plots == 0 {
            return;
        }
        format!("The {} gave up their wandering and settled down by their fields", people(id))
    } else {
        t.took_up += 1;
        format!("The {} took to following their herds from pasture to pasture", people(id))
    };
    if n >= WORTH_TELLING {
        world.chronicle(ChronicleKind::Tribe, 1, id, text);
    }
}

/// Founding tribe `t` arrives with its herds: camped on its best pasture, with the
/// know-how and animals enough to live off. From then on they live as they like. Draws no
/// random numbers.
pub(crate) fn start_herding(world: &mut World, t: usize) {
    let mut crafts = vec![Tech::Cordage, Tech::SpearThrower, Tech::Bow, Tech::Smoking, Tech::Herbalism, Tech::Clothing, Tech::Husbandry];
    if world.cfg.fire {
        crafts.push(Tech::Fire);
    }
    if world.cfg.horses {
        crafts.push(Tech::Horsemanship);
    }
    if better_farming::on(world) {
        crafts.push(Tech::Dairying);
    }
    if cloth::on(world) {
        crafts.push(Tech::Weaving);
    }
    let knowledge = tech::with(&crafts);
    world.activate(t);
    let (tribe, name) = (world.tribe.id, world.tribe.name.clone());
    let grass = |c: usize| world.land.fertility.pasture(c, 0);
    if let Some(best) = world.tribe.cells.iter().copied().max_by(|&a, &b| grass(a).total_cmp(&grass(b)).then(b.cmp(&a))) {
        world.tribe.camp = best;
    }
    let camp = world.tribe.camp;
    for id in world.tribe.members.clone() {
        let horses = world.cfg.horses;
        let s = world.sim_mut(id);
        (s.camp, s.knows) = (camp, s.knows | knowledge);
        if s.is_adult() {
            (0..SPECIES).filter(|&k| k != HORSES || horses).for_each(|k| s.herd[k] += FOUNDING_HERD[k]);
            s.store += FOUNDING_STORE;
        }
    }
    (world.tribe.nomads, world.tribe.roams) = (true, 1.0);
    for t in crafts {
        world.chronicle_invention(tribe, t as usize);
        world.stats.first_invented[t as usize].get_or_insert((0, "founders".into(), name.clone()));
    }
    world.stats.first_herd.get_or_insert((0, name));
    world.activate(t);
}

/// Peoples that are nomads, how many they are, and the camps they live in.
pub fn count(world: &World) -> [u32; 3] {
    let mut sum = [0; 3];
    for t in world.tribes.iter().filter(|t| t.nomads) {
        let mut camps: Vec<usize> = world.tribe_population(t).map(|s| s.camp).filter(|&c| c != camp::NO_CAMP).collect();
        sum[0] += 1;
        sum[1] += world.tribe_population(t).count() as u32;
        camps.sort_unstable();
        camps.dedup();
        sum[2] += camps.len() as u32;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farm::Field;

    const HERE: usize = 27;

    /// Two bands of herders on an open plain, the first of them active and camped in the middle.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { starting_population: 6, founding_tribes: 2, capacity: 400.0, grid: 8, farming: true, husbandry: true, horses: true, camps: true, nomads: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.land.owner.fill(crate::land::NO_OWNER);
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        w.land.grass.fill(1.0);
        w.tribe.cells = vec![HERE];
        w.land.owner[HERE] = w.tribe.id;
        w.tribe.camp = HERE;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.camp, s.age, s.partner, s.patron, s.fields) = (HERE, 300, None, None, Vec::new());
            s.knows = tech::with(&[Tech::Husbandry]);
        }
        (w, m)
    }

    fn herds_for(w: &mut World, m: &[SimId], goats: f32) {
        m.iter().for_each(|&id| w.sim_mut(id).herd[0] = goats);
    }

    #[test]
    fn whoever_lives_by_their_herds_for_long_enough_becomes_a_nomad() {
        let (mut w, m) = world();
        herds_for(&mut w, &m, 20.0);
        month(&mut w);
        assert!(!w.tribe.nomads, "not in a month");
        (0..36).for_each(|_| month(&mut w));
        assert!(w.tribe.nomads && w.stats.nomads.took_up == 1);
        // A few fields don't change them, and a bad winter doesn't either.
        herds_for(&mut w, &m, 2.0);
        (0..6).for_each(|_| month(&mut w));
        assert!(w.tribe.nomads);
        herds_for(&mut w, &m, 20.0);
        let field = Field { cell: HERE, kind: Default::default(), plots: 3, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None };
        m.iter().for_each(|&id| w.sim_mut(id).fields = vec![field]);
        (0..48).for_each(|_| month(&mut w));
        assert!(!w.tribe.nomads && w.stats.nomads.settled == 1, "they live by their fields now");
    }

    #[test]
    fn their_herds_graze_what_nobody_holds_and_camps_cost_them_little_to_move() {
        let (mut w, m) = world();
        herds_for(&mut w, &m, 10.0);
        let herd = herds::kept_by(&w, &m);
        assert_eq!((herds::grazing(&w, &herd, HERE).0, march(&w)), (vec![HERE], (0, 1.0, 1.0)));
        w.tribe.nomads = true;
        let (cells, share) = herds::grazing(&w, &herd, HERE);
        assert!(cells.len() > 5 && cells.iter().all(|&c| w.land.distance(c, HERE) <= 1 + FURTHER), "{cells:?}");
        assert!(march(&w).1 < 1.0 && stoops(&w) > 1.0);
        // But not on their neighbours' land.
        let theirs = cells[1];
        w.land.owner[theirs] = 99;
        let (fewer, more) = herds::grazing(&w, &herd, HERE);
        assert!(!fewer.contains(&theirs) && more > share);
    }

    #[test]
    fn they_raid_further_and_more_when_the_grass_fails() {
        let (mut w, _) = world();
        assert_eq!((rides(&w.tribe), driven(&w, &w.tribe)), (0, 1.0));
        w.tribe.nomads = true;
        let good = driven(&w, &w.tribe);
        w.land.weather.fill(0.4);
        assert!(rides(&w.tribe) > 0 && driven(&w, &w.tribe) > good && good >= 1.0);
        w.activate(0);
        raided(&mut w, 0, true);
        raided(&mut w, 1, true);
        assert_eq!((w.stats.nomads.raids, w.stats.nomads.parched, w.stats.nomads.won), (1, 1, 1), "the others aren't nomads");
    }

    #[test]
    fn they_sell_animals_to_spare_and_pay_in_them() {
        let (mut w, m) = world();
        herds_for(&mut w, &m[..1], 60.0);
        w.sim_mut(m[1]).herd[HORSES] = 9.0;
        assert_eq!((sells(&w, &w.tribe, &m), purse(&w, &w.tribe, &m)), (None, None), "others live off theirs");
        w.tribe.nomads = true;
        let (who, k, n) = sells(&w, &w.tribe, &m).expect("some to spare");
        assert_eq!((who, k), (m[1], HORSES), "the dearest first");
        let (payer, worth) = purse(&w, &w.tribe, &m).expect("goats");
        assert_eq!(payer, m[0], "nobody eats horses");
        pay(&mut w, payer, 4.0);
        assert!((w.sim(payer).herd[0] - 52.0).abs() < 1e-3 && worth > 4.0);
        // Whoever knows how to keep them and has few would have more.
        w.sim_mut(m[2]).knows |= tech::with(&[Tech::Horsemanship]);
        assert!(would_keep(&w, m[2], HORSES) && !would_keep(&w, m[3], HORSES) && !would_keep(&w, m[0], 0));
        sold(&mut w, who, Some(m[2]), k, n);
        assert_eq!((w.sim(m[2]).herd[HORSES], w.sim(who).herd[HORSES]), (n, 9.0 - n));
        sold(&mut w, who, None, k, 1.0);
        assert_eq!(w.sim(who).herd[HORSES], 8.0 - n, "driven off");
    }

    #[test]
    fn a_people_can_arrive_with_its_herds() {
        let w = World::new(Config { farming_tribes: 1, pastoral_tribes: 2, ..Config::default() }, 2);
        assert_eq!(w.tribes.iter().map(|t| t.nomads).collect::<Vec<_>>(), [false, true, true, false]);
        let t = &w.tribes[1];
        assert!(t.members.iter().map(|&id| w.sim(id)).filter(|s| s.is_adult()).all(|s| s.fields.is_empty() && s.herd[0] > 0.0 && tech::knows(s.knows, Tech::Husbandry)));
        assert_eq!(count(&w)[0], 2);
    }

    #[test]
    fn open_country_far_from_water_is_steppe_good_for_grass_and_little_else() {
        let w = World::new(Config::default(), 3);
        let off = World::new(Config { nomads: false, ..Config::default() }, 3);
        let steppe: Vec<usize> = (0..w.land.len()).filter(|&c| w.land.fertility.is_steppe(c)).collect();
        let land = (0..w.land.len()).filter(|&c| w.land.terrain[c] != Terrain::Sea).count();
        assert!(steppe.len() * 20 > land && steppe.len() * 2 < land, "{} of {land}", steppe.len());
        for &c in &steppe {
            assert!(!w.land.has_river(c) && !w.land.is_coastal(c));
            assert!(w.land.fertility.crops(c) < 0.5 * off.land.fertility.crops(c) && w.land.fertility.pasture(c, 0) > off.land.fertility.pasture(c, 0));
        }
        assert!((0..off.land.len()).all(|c| !off.land.fertility.is_steppe(c)));
    }
}
