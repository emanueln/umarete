//! Settlements: camps that stay put and grow into villages and towns.
//!
//! Nobody founds a town. A camp whose people have fields and grain, a wall or a
//! monument is settled, and once enough people live there it is a village, then
//! a town, until enough of them have gone. Settled people can live closer
//! together than the ground around them alone would allow, and are slower to
//! leave.
//!
//! Where many live side by side, ideas and skills pass more easily, smiths find
//! more to do, food keeps better in shared stores, and walls can be built
//! higher. But waste piles up faster than people do. It makes them ill, more of
//! the ill die, epidemics pass more easily, and clean water and firewood are
//! further off. Whoever knows how to store grain may work out how to keep a
//! settlement clean. Digging drains takes free time that could have gone into
//! walls, gear or training, and drains nobody looks after silt up.
//!
//! Waste itself is `Land::filth` (see `disease`). Working out sanitation draws
//! from `World::urban_rng`; nothing else here draws at all.

use crate::civic;
use crate::camp::{self, NO_CAMP};
use crate::disease;
use crate::publicworks;
use crate::rest::{TRAIN_FOOD, TRAIN_RESERVE};
use crate::sim::{Sim, SimId};
use crate::specialists;
use crate::tech::{self, Tech};
use crate::world::{ChronicleKind, World, people};

/// How large a settlement is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    #[default]
    Camp,
    Village,
    Town,
}

/// People from which a settled camp is a village, and a village a town, and
/// below which they no longer are.
pub const VILLAGE_POP: usize = 25;
pub const VILLAGE_DROP: usize = 18;
pub const TOWN_POP: usize = 50;
pub const TOWN_DROP: usize = 38;
/// Share of a camp's adults in farming households, and strength of its wall,
/// from which it is settled.
const SETTLED_FARMERS: f32 = 1.0 / 3.0;
const SETTLED_FORT: f32 = 0.5;

/// How many more people than the ground around it feeds live in a settled camp,
/// a village and a town before some leave.
const SETTLED_ROOM: f32 = 1.25;
const VILLAGE_ROOM: f32 = 1.5;
const TOWN_ROOM: f32 = 2.0;

/// Drains, wells and latrines that silt up each month, of all a place needs.
pub const SANITATION_DECAY: f32 = 0.008;
/// Work-months of free time to give a fouled camp, a village and a town all the
/// drains they need.
const SANITATION_WORK: [f32; 3] = [6.0, 8.0, 14.0];
/// Share of their free time those who know how give to it.
const SANITATION_SHARE: f32 = 0.3;
/// Waste from which people dig drains even in a camp that is no village.
const FOUL_CAMP: f32 = 60.0;
/// Sanitation from which a settlement counts as drained, and below which it no longer does.
const DRAINED: f32 = 0.5;
const SILTED: f32 = 0.25;

/// What is left of a camp's waste where a river carries some of it off.
const RINSED: f32 = 0.85;
/// Work-months of free time to build a water mill, the share of their free time
/// people give to it, and the work a month that keeps one running.
const MILL_WORK: f32 = 8.0;
const MILL_SHARE: f32 = 0.3;
const MILL_UPKEEP: f32 = 0.05;
/// What a mill nobody sees to loses each month, and how far gone one is lost: from
/// then on it has to be built anew.
const MILL_DECAY: f32 = 0.008;
const MILL_RUIN: f32 = 0.25;

/// Share of the waste that full sanitation makes harmless.
const CLEANED: f32 = 0.95;
/// People beyond which each adds more waste than the last, and how many more
/// it takes for everyone's to double.
const SPARSE: f32 = 20.0;
const DENSE: f32 = 30.0;
/// How much deadlier everyday sickness is in the worst filth, and the share of a
/// month's foraging lost there.
const FOUL_FATAL: f32 = 0.75;
const FOUL_FORAGING: f32 = 0.25;
/// How much more readily an epidemic passes from one to another in a village and
/// a town, and the share of that which full sanitation takes away.
const CROWDING: [f32; 3] = [0.0, 0.3, 0.6];
const UNCROWDED: f32 = 0.7;

/// Work-months to raise a wall by as much as a whole palisade, beyond one.
pub const WALL_WORK: f32 = 8.0;
/// How strong the best town walls are, next to a palisade.
pub const TOWN_WALL: f32 = 2.0;
const VILLAGE_WALL: f32 = 1.4;
/// How much faster a town's smiths get on with heavy gear.
const WORKSHOP: f32 = 1.2;

/// What came of settlements, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Times a camp became a village, and a village a town.
    pub villages_risen: u32,
    pub towns_risen: u32,
    /// The most there have been at once.
    pub peak_villages: u32,
    pub peak_towns: u32,
    /// Times a settlement got at least half the drains it needs, and the months
    /// of work put into them.
    pub sanitation_built: u32,
    pub sanitation_work: f32,
}

/// Whether there are settlements at all: they grow out of camps.
pub(crate) fn on(world: &World) -> bool {
    world.cfg.urbanisation && world.cfg.camps
}

/// How large the settlement on a parcel is, as of the end of last month.
pub fn tier(world: &World, cell: usize) -> Tier {
    if !on(world) || cell == NO_CAMP {
        return Tier::Camp;
    }
    world.land.tier.get(cell).copied().unwrap_or_default()
}

/// How large the settlement on a parcel is to those of the active tribe who
/// camp there. Outcasts have no part in the life of a village or town, even
/// where they camp by one.
fn shared(world: &World, cell: usize) -> Tier {
    if world.tribe.outcast.is_some() { Tier::Camp } else { tier(world, cell) }
}

/// How far a settlement has the drains it needs, 0 to 1.
pub fn sanitation(world: &World, cell: usize) -> f32 {
    if !on(world) || cell == NO_CAMP {
        return 0.0;
    }
    world.land.sanitation.get(cell).copied().unwrap_or(0.0)
}

/// Whether people have made a camp their lasting home: a third of its adults
/// live in households with fields or grain, or it has a wall or a finished monument.
pub fn settled(world: &World, cell: usize, members: &[SimId]) -> bool {
    if !on(world) || cell == NO_CAMP {
        return false;
    }
    if camp::fort(world, cell) >= SETTLED_FORT || world.land.monument[cell].is_some_and(|m| m.progress >= 1.0) {
        return true;
    }
    let grows = |s: &Sim| !s.fields.is_empty() || s.grain > 0.0;
    let (mut adults, mut farmers) = (0u32, 0u32);
    for s in members.iter().map(|&id| world.sim(id)).filter(|s| s.is_adult()) {
        adults += 1;
        farmers += (grows(s) || s.partner.is_some_and(|p| grows(world.sim(p)))) as u32;
    }
    adults > 0 && farmers as f32 >= SETTLED_FARMERS * adults as f32
}

/// What a settlement is after a month with this many people. It grows and
/// shrinks by a step at a time, unless next to nobody is left.
fn next_tier(now: Tier, settled: bool, pop: usize) -> Tier {
    match now {
        _ if pop < VILLAGE_DROP => Tier::Camp,
        Tier::Camp if settled && pop >= VILLAGE_POP => Tier::Village,
        Tier::Village if !settled => Tier::Camp,
        Tier::Village if pop >= TOWN_POP => Tier::Town,
        Tier::Town if !settled || pop < TOWN_DROP => Tier::Village,
        _ => now,
    }
}

/// A month of every settlement: drains silt up, waste piles up if `disease`
/// doesn't see to it, and settlements grow and shrink. Every tribe has had its month.
pub fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let camps = camp::all_camps(world);
    if !world.cfg.disease {
        disease::waste(world, &camps);
    }
    // Outcasts live out of sight of whoever holds the land.
    let mut people_at: Vec<(u32, Vec<SimId>)> = vec![(0, Vec::new()); world.land.len()];
    for (t, cell, members) in camps {
        if cell != NO_CAMP && world.tribes[t].outcast.is_none() {
            let here = &mut people_at[cell];
            if members.len() > here.1.len() {
                here.0 = world.tribes[t].id;
            }
            here.1.extend(members);
        }
    }
    // Masons see to the drains where their tribe lives, and on its land.
    let masons: Vec<u32> = world.tribes.iter().filter(|t| tech::any_masters(world, &t.members, Tech::Masonry)).map(|t| t.id).collect();
    for (cell, (tribe, members)) in people_at.into_iter().enumerate() {
        let tended = masons.contains(&world.land.owner[cell]) || !members.is_empty() && masons.contains(&tribe);
        let decay = if tended { tech::MASON_DECAY * SANITATION_DECAY } else { SANITATION_DECAY };
        let left = (world.land.sanitation[cell] - decay).max(0.0);
        world.land.sanitation[cell] = left;
        world.land.drained[cell] &= left >= SILTED;
        let was = world.land.tier[cell];
        let now = next_tier(was, settled(world, cell, &members), members.len());
        world.land.tier[cell] = now;
        if now > was {
            risen(world, tribe, now);
        }
    }
    let count = |tier| world.land.tier.iter().filter(|&&t| t == tier).count() as u32;
    let (villages, towns) = (count(Tier::Village), count(Tier::Town));
    let t = &mut world.stats.urban;
    t.peak_villages = t.peak_villages.max(villages);
    t.peak_towns = t.peak_towns.max(towns);
}

/// A settlement has grown. A people's first village and first town are told of.
fn risen(world: &mut World, tribe: u32, tier: Tier) {
    let t = &mut world.stats.urban;
    let (count, rank, what) = match tier {
        Tier::Town => (&mut t.towns_risen, 2, "town"),
        _ => (&mut t.villages_risen, 1, "village"),
    };
    *count += 1;
    let first = *count == 1;
    if world.chronicle_settlement(tribe, tier) {
        let tail = if first { ", the first anywhere" } else { "" };
        world.chronicle(ChronicleKind::Tribe, rank, tribe, format!("A {what} grew up among the {}{tail}", people(tribe)));
    }
}

/// How many more people than the ground around it feeds can live in a camp
/// before some leave. `settled` says whether it is (see `settled`).
pub fn capacity_factor(world: &World, cell: usize, settled: bool) -> f32 {
    match tier(world, cell) {
        Tier::Town => TOWN_ROOM * civic::room(world, cell),
        Tier::Village => VILLAGE_ROOM,
        Tier::Camp if settled && on(world) => SETTLED_ROOM,
        Tier::Camp => 1.0,
    }
}

/// How much better than usual another spot must look for people to leave homes,
/// walls and drains behind.
pub fn attachment(world: &World, cell: usize) -> f32 {
    [1.0, 1.5, 2.0][tier(world, cell) as usize]
}

/// How much more often people tinker and teach with many others around.
pub fn boost(world: &World, cell: usize) -> f64 {
    [1.0, 1.4, 2.0][shared(world, cell) as usize] * publicworks::talk(world, cell)
}

/// The strongest wall a settlement has the people to build and to man, next to
/// a palisade.
pub fn fort_cap(world: &World, cell: usize) -> f32 {
    [1.0, VILLAGE_WALL, TOWN_WALL][tier(world, cell) as usize]
}

/// Work-months it takes to bring a wall up to `cap`.
pub fn wall_needs(fort: f32, cap: f32) -> f32 {
    (1.0 - fort).max(0.0) * camp::FORT_WORK + (cap - fort.max(1.0)).max(0.0) * WALL_WORK
}

/// What a wall comes to with some more work: past a palisade it takes longer.
pub fn raise_wall(fort: f32, work: f32, cap: f32) -> f32 {
    let palisade = (1.0 - fort).max(0.0) * camp::FORT_WORK;
    let raised = if work <= palisade { fort + work / camp::FORT_WORK } else { fort.max(1.0) + (work - palisade) / WALL_WORK };
    raised.min(cap)
}

/// Light jobs a smith does in a month: more where there are many customers.
pub fn smith_jobs(world: &World, cell: usize) -> u8 {
    specialists::SMITH_JOBS + (shared(world, cell) == Tier::Town) as u8
}

/// How fast a smith gets on with heavy gear, next to one with no workshop.
pub fn workshop(world: &World, cell: usize) -> f32 {
    if shared(world, cell) == Tier::Town { WORKSHOP } else { 1.0 }
}

/// Towns on a tribe's parcels: each has room for a specialist more.
pub fn towns_on(world: &World, cells: &[usize]) -> usize {
    cells.iter().filter(|&&c| shared(world, c) == Tier::Town).count()
}

/// Villages and towns on a tribe's parcels, which need not be the active one.
pub fn settlements_on(world: &World, cells: &[usize]) -> usize {
    cells.iter().filter(|&&c| tier(world, c) != Tier::Camp).count()
}

/// Share of the usual losses of grain, and of other stores, in a settlement.
pub fn grain_loss(world: &World, cell: usize) -> f32 {
    [1.0, 0.8, 0.65][shared(world, cell) as usize]
}

pub fn store_loss(world: &World, cell: usize) -> f32 {
    [1.0, 0.85, 0.75][shared(world, cell) as usize]
}

/// How much more waste each of `n` people living together leaves than they
/// would in a small camp.
pub fn density_waste(world: &World, n: usize) -> f32 {
    if on(world) { 1.0 + (n as f32 - SPARSE).max(0.0) / DENSE } else { 1.0 }
}

/// Waste on a parcel that does people harm: what drains don't carry off.
pub fn effective_filth(world: &World, cell: usize) -> f32 {
    world.land.filth[cell] * (1.0 - CLEANED * sanitation(world, cell)) * publicworks::washed(world, cell)
}

/// Share of the waste people leave on a parcel that stays there: less by a river.
pub fn rinsed(world: &World, cell: usize) -> f32 {
    let flushed = civic::flushed(world, cell);
    if world.land.has_river(cell) { RINSED * flushed } else { flushed }
}

/// How foul it is to live on a parcel, 0 to 1.
pub fn foul(world: &World, cell: usize) -> f32 {
    if !on(world) || cell == NO_CAMP {
        return 0.0;
    }
    disease::foulness(effective_filth(world, cell))
}

/// How much deadlier everyday sickness is on fouled ground.
pub fn deadlier(world: &World, cell: usize) -> f32 {
    1.0 + FOUL_FATAL * foul(world, cell)
}

/// What foraging from a fouled spot leaves of a month's work.
pub fn foraging(world: &World, cell: usize) -> f32 {
    1.0 - FOUL_FORAGING * foul(world, cell)
}

/// How much more readily an epidemic passes between people who live this close.
pub fn contagion(world: &World, cell: usize) -> f32 {
    1.0 + CROWDING[tier(world, cell) as usize] * (1.0 - UNCROWDED * sanitation(world, cell)) * publicworks::steam(world, cell)
}

/// Whether someone who lives there has cause to work out how to keep a place clean.
pub fn can_invent(world: &World, cell: usize) -> bool {
    shared(world, cell) > Tier::Camp
}

/// Someone who knows how gives part of their free time to their settlement's
/// drains, if they have enough to eat. It is hard work, and costs food.
/// Specialists are paid for other work and don't dig, and outcasts have no place
/// of their own to dig in. Returns the time spent.
pub fn build(world: &mut World, id: SimId, free: f32) -> f32 {
    if !on(world) || free <= 0.0 || world.tribe.outcast.is_some() {
        return 0.0;
    }
    let s = world.sim(id);
    if s.role.is_some() || !tech::knows(s.knows, Tech::Sanitation) || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE {
        return 0.0;
    }
    let affordable = (TRAIN_RESERVE - s.starvation) / TRAIN_FOOD;
    dig(world, id, (SANITATION_SHARE * free).min(affordable))
}

/// Someone digs drains where they live for up to this long, if any are needed.
/// Returns how long it took.
pub(crate) fn dig(world: &mut World, id: SimId, time: f32) -> f32 {
    let cell = world.sim(id).camp;
    if !on(world) || cell == NO_CAMP || world.tribe.outcast.is_some() {
        return 0.0;
    }
    let (tier, has) = (tier(world, cell), world.land.sanitation[cell]);
    if has >= 1.0 || tier == Tier::Camp && world.land.filth[cell] < FOUL_CAMP {
        return 0.0;
    }
    let whole = SANITATION_WORK[tier as usize] / (tech::mason_pace(world, id) * civic::lined(world));
    let time = time.min((1.0 - has) * whole);
    let now = (has + time / whole).min(1.0);
    world.land.sanitation[cell] = now;
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    world.stats.urban.sanitation_work += time;
    if now >= DRAINED && !world.land.drained[cell] {
        world.land.drained[cell] = true;
        world.stats.urban.sanitation_built += 1;
    }
    time
}

// ---- Water mills ----

/// Whether anyone could build water mills at all.
fn mills_on(world: &World) -> bool {
    world.cfg.terrain && world.cfg.advanced_tech && world.cfg.camps
}

/// Whether a finished water mill stands where people camp.
pub fn mill_runs(world: &World, cell: usize) -> bool {
    mills_on(world) && world.land.mill.get(cell).is_some_and(|&m| m >= 1.0)
}

/// Someone gives part of their free time to the water mill by the river where
/// they camp, if anyone in the tribe knows how to build one and they have enough to
/// eat. It costs food like any hard work. One that stands takes little to keep up,
/// and a single pair of hands sees to that. Outcasts, specialists and the bound do
/// other things. Returns the time spent.
pub fn build_mill(world: &mut World, id: SimId, free: f32) -> f32 {
    let cell = world.sim(id).camp;
    if free <= 0.0 || !mills_on(world) || cell == NO_CAMP || !world.land.has_river(cell) || world.land.mill_kept[cell] || world.tribe.outcast.is_some() {
        return 0.0;
    }
    let s = world.sim(id);
    if s.role.is_some() || s.is_bound(world.month) || s.starvation > TRAIN_RESERVE || !tech::tribe_masters(world, Tech::WaterMill) {
        return 0.0;
    }
    let (has, able) = (world.land.mill[cell], free.min((TRAIN_RESERVE - s.starvation) / TRAIN_FOOD));
    let time = if has >= 1.0 {
        world.land.mill_kept[cell] = true;
        able.min(MILL_UPKEEP)
    } else {
        let whole = MILL_WORK / tech::mason_pace(world, id);
        let missing = (1.0 - has) * whole;
        let time = (MILL_SHARE * able).min(missing);
        world.land.mill[cell] = if time >= missing { 1.0 } else { has + time / whole };
        // What is done this month holds until the next.
        world.land.mill_kept[cell] = time >= missing;
        time
    };
    world.sim_mut(id).starvation += TRAIN_FOOD * time;
    if world.land.mill[cell] >= 1.0 && !std::mem::replace(&mut world.land.milled[cell], true) {
        world.stats.terrain.mills_built += 1;
        let first = world.stats.terrain.mills_built == 1;
        let tribe = world.tribe.id;
        let tail = if first { ", the first anywhere" } else { "" };
        world.chronicle(ChronicleKind::Tribe, if first { 2 } else { 1 }, tribe, format!("The {} built a water mill by the river{tail}", people(tribe)));
    }
    time
}

/// Water mills that nobody saw to this month fall into disrepair, those that
/// masons on the land look after more slowly. Every tribe has had its month.
pub fn weather_mills(world: &mut World) {
    if !mills_on(world) || world.land.mill.iter().all(|&m| m <= 0.0) {
        return;
    }
    let masons: Vec<u32> = world.tribes.iter().filter(|t| tech::any_masters(world, &t.members, Tech::Masonry)).map(|t| t.id).collect();
    let land = &mut world.land;
    for c in 0..land.len() {
        if !std::mem::take(&mut land.mill_kept[c]) && land.mill[c] > 0.0 {
            let decay = if masons.contains(&land.owner[c]) { tech::MASON_DECAY * MILL_DECAY } else { MILL_DECAY };
            land.mill[c] = (land.mill[c] - decay).max(0.0);
            land.milled[c] &= land.mill[c] >= MILL_RUIN;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief::Monument;
    use crate::culture;
    use crate::disease::Strain;
    use crate::genes::Trait;
    use crate::outcasts::Outcast;
    use crate::specialists::Role;
    use crate::tech::Artifact;
    use crate::world::Config;
    use crate::{farm, food, rest, wild};
    use rand::Rng;

    const HOME: usize = 5;

    /// Settlements, and next to nothing else.
    fn plain() -> Config {
        Config {
            capacity: 160.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: 60,
            challenges: false,
            crime: false,
            restraint: false,
            war_prep: false,
            fire: false,
            husbandry: false,
            nutrition: false,
            disease: false,
            lactase: false,
            skills: false,
            soil: false,
            ancestors: false,
            breakups: false,
            joining: false,
            outcasts: false,
            crews: false,
            bosses: false,
            crackdowns: false,
            turf: false,
            tributaries: false,
            specialists: false,
            belief: false,
            writing: false,
            ..Config::flat()
        }
    }

    /// One tribe of middling, well-fed adults, all camped on one parcel and
    /// holding the whole land. No tribe is active.
    fn world(cfg: Config) -> (World, Vec<SimId>) {
        let mut w = World::new(cfg, 5);
        w.tribes[0].cells = (0..w.land.len()).collect();
        w.land.owner.fill(w.tribes[0].id);
        w.tribes[0].customs = [0.5; culture::COUNT];
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            Trait::ALL.into_iter().for_each(|t| s.traits.set(t, 50.0));
            (s.camp, s.age, s.starvation, s.foraged) = (HOME, 300, -1.0, 3.0);
        }
        (w, m)
    }

    fn at(cfg: Config, tier: Tier) -> (World, Vec<SimId>) {
        let (mut w, m) = world(cfg);
        w.land.tier[HOME] = tier;
        (w, m)
    }

    /// `n` people live at home, each with this much grain, and the rest nowhere.
    fn live(w: &mut World, m: &[SimId], n: usize, grain: f32) {
        for (i, &id) in m.iter().enumerate() {
            let s = w.sim_mut(id);
            (s.camp, s.grain) = (if i < n { HOME } else { NO_CAMP }, grain);
        }
    }

    // ---- Tiers ----

    #[test]
    fn settled_camps_become_villages_and_towns_at_the_stated_numbers_and_shrink_later() {
        let (mut w, m) = world(plain());
        let mut after = |n: usize| {
            live(&mut w, &m, n, 1.0);
            month(&mut w);
            w.land.tier[HOME]
        };
        use Tier::{Camp, Town, Village};
        let grown = [(24, Camp), (25, Village), (18, Village), (49, Village), (50, Town), (38, Town)];
        let shrunk = [(37, Village), (49, Village), (18, Village), (17, Camp), (24, Camp), (25, Village), (50, Town), (17, Camp)];
        for (n, tier) in grown.into_iter().chain(shrunk) {
            assert_eq!(after(n), tier, "with {n} people");
        }
        let t = &w.stats.urban;
        assert_eq!((t.villages_risen, t.towns_risen, t.peak_villages, t.peak_towns), (2, 2, 1, 1));
        // Only the first of each is told of.
        let told: Vec<(u8, &str)> = w.chronicle.iter().filter(|e| e.text.contains("grew up")).map(|e| (e.rank, &e.text[..])).collect();
        assert_eq!(told, [(1, "A village grew up among the {t0}, the first anywhere"), (2, "A town grew up among the {t0}, the first anywhere")]);
    }

    #[test]
    fn only_people_with_fields_a_wall_or_a_monument_settle() {
        let grown = |change: &dyn Fn(&mut World, &[SimId])| {
            let (mut w, m) = world(Config { war_prep: true, ..plain() });
            change(&mut w, &m);
            month(&mut w);
            w.land.tier[HOME]
        };
        let monument = |progress| Some(Monument { faith: 1, progress, raised: false });
        let farm = |w: &mut World, m: &[SimId], n: usize| m[..n].iter().for_each(|&id| w.sim_mut(id).grain = 1.0);
        assert_eq!(grown(&|_, _| ()), Tier::Camp, "sixty foragers who will move on");
        assert_eq!(grown(&|w, m| farm(w, m, 19)), Tier::Camp);
        assert_eq!(grown(&|w, m| farm(w, m, 20)), Tier::Village, "a third");
        assert_eq!(grown(&|w, _| w.land.fort[HOME] = 0.4), Tier::Camp);
        assert_eq!(grown(&|w, _| w.land.fort[HOME] = 0.5), Tier::Village);
        assert_eq!(grown(&|w, _| w.land.monument[HOME] = monument(0.9)), Tier::Camp);
        assert_eq!(grown(&|w, _| w.land.monument[HOME] = monument(1.0)), Tier::Village);
        // A partner's grain counts too; and a town that lives by nothing breaks up.
        let wed = |w: &mut World, m: &[SimId]| (0..20).for_each(|i| w.sim_mut(m[i]).partner = Some(m[i + 20]));
        assert_eq!(grown(&|w, m| { wed(w, m); m[20..40].iter().for_each(|&id| w.sim_mut(id).grain = 1.0) }), Tier::Village);
        assert_eq!(grown(&|w, _| w.land.tier[HOME] = Tier::Town), Tier::Village);
        assert_eq!(grown(&|w, _| w.land.tier[HOME] = Tier::Village), Tier::Camp);
        // Outcasts have no settlements.
        assert_eq!(grown(&|w, m| { farm(w, m, 60); w.tribes[0].outcast = Some(outcast()) }), Tier::Camp);
    }

    fn outcast() -> Outcast {
        Outcast { from: 0, judge: None }
    }

    // ---- What holds people together ----

    #[test]
    fn a_town_holds_people_whom_a_camp_would_send_away() {
        // Sixty people where the ground feeds fifty.
        let partings = |tier, grain: f32| {
            let (mut w, m) = at(plain(), tier);
            w.land.fertility.fill(1.0);
            w.land.weather.fill(1.0);
            w.activate(0);
            for month in 0..60 {
                w.month = month;
                for (i, &id) in m.iter().enumerate() {
                    let s = w.sim_mut(id);
                    (s.camp, s.grain, s.patron) = (HOME, grain, (i % 6 != 0).then(|| m[i - i % 6]));
                }
                camp::camp_stage(&mut w);
            }
            w.stats.camp_partings
        };
        assert!(partings(Tier::Camp, 0.0) > 0);
        assert_eq!([partings(Tier::Camp, 0.1), partings(Tier::Village, 0.0), partings(Tier::Town, 0.0)], [0; 3]);
        let (w, _) = at(plain(), Tier::Camp);
        assert_eq!([capacity_factor(&w, HOME, false), capacity_factor(&w, HOME, true)], [1.0, 1.25]);
    }

    #[test]
    fn it_takes_more_to_move_a_village_and_most_to_move_a_town() {
        // How little food may be left around home before people go.
        let bears = |tier| {
            (1..=60).map(|k| 0.9f32.powi(k)).find(|&left| {
                let (mut w, m) = at(Config { starting_population: 20, ..plain() }, tier);
                w.land.fertility.fill(1.0);
                w.land.parcel_capacity = 2.0;
                let near: Vec<usize> = (0..w.land.len()).filter(|&c| camp::distance(&w, c, 0) <= 2).collect();
                let stock = &mut w.land.wild.as_mut().expect("the land can be worn out").stock;
                near.iter().for_each(|&c| stock[c] = [left; wild::SOURCES]);
                w.land.tier.swap(0, HOME);
                m.iter().for_each(|&id| w.sim_mut(id).camp = 0);
                w.activate(0);
                camp::camp_stage(&mut w);
                w.stats.camp_moves != [0, 0]
            })
        };
        let left = [Tier::Camp, Tier::Village, Tier::Town].map(|t| bears(t).unwrap_or(0.0));
        assert!(left[0] > left[1] && left[1] > left[2], "{left:?}");
    }

    // ---- Ideas ----

    /// Months tinkered, and lessons to grown-ups and to children, over many
    /// identical months.
    fn ideas(tier: Tier, out: bool) -> [f64; 3] {
        let (mut w, m) = at(plain(), tier);
        w.activate(0);
        w.tribe.outcast = out.then(outcast);
        let some = tech::with(&[Tech::Cordage, Tech::Smoking, Tech::Herbalism, Tech::GrindingStone]);
        for _ in 0..800 {
            for (i, &id) in m.iter().enumerate() {
                let s = w.sim_mut(id);
                (s.starvation, s.age) = (-1.0, if i < 40 { 300 } else { 100 });
                s.traits.set(Trait::Generosity, 100.0);
                s.traits.set(Trait::KinPreference, 0.0);
                s.knows = if i % 2 == 0 && i < 40 { some } else { 0 };
                if i >= 40 {
                    (s.mother, s.father) = (Some(m[0]), Some(m[2]));
                }
            }
            tech::tech_stage(&mut w);
        }
        [w.stats.tinkering, w.stats.taught.iter().sum(), w.stats.child_learned].map(f64::from)
    }

    #[test]
    fn people_tinker_and_teach_more_where_many_live() {
        let [camp, village, town] = [Tier::Camp, Tier::Village, Tier::Town].map(|t| ideas(t, false));
        for k in 0..3 {
            let (v, t) = (village[k] / camp[k], town[k] / camp[k]);
            assert!((1.25..1.6).contains(&v) && (1.75..2.25).contains(&t), "{k}: {v} {t} of {}", camp[k]);
        }
    }

    #[test]
    fn sanitation_is_worked_out_in_settlements_even_with_nothing_else_left() {
        let found = |tier, granary: bool, urbanisation: bool| {
            let (mut w, m) = at(Config { urbanisation, starting_population: 12, ..plain() }, tier);
            w.activate(0);
            let known: Vec<Tech> = Tech::ALL.into_iter().filter(|&t| t != Tech::Sanitation && (granary || t != Tech::Granary)).collect();
            let known = tech::with(&known);
            (0..4000).any(|_| {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.knows, s.starvation) = (known, -1.0);
                    // Beyond anyone real, or it would take them too long, and
                    // keeping it to themselves.
                    [Trait::Generosity, Trait::KinPreference, Trait::Loyalty].into_iter().for_each(|t| s.traits.set(t, 0.0));
                    s.traits.set(Trait::Inventiveness, 1000.0);
                }
                tech::tech_stage(&mut w);
                m.iter().any(|&id| tech::knows(w.sim(id).knows, Tech::Sanitation))
            })
        };
        assert!(found(Tier::Village, true, true) && found(Tier::Town, true, true));
        assert!(!found(Tier::Camp, true, true), "nobody needs drains in a camp");
        assert!(!found(Tier::Town, false, true), "nor knows how to line a pit without granaries");
        assert!(!found(Tier::Town, true, false));
    }

    #[test]
    fn working_out_sanitation_leaves_the_other_odds_alone() {
        // Someone alone with half of all there is to learn still open.
        let draws = |drains: bool| {
            let (mut w, m) = at(Config { starting_population: 1, ..plain() }, Tier::Village);
            w.activate(0);
            let known = tech::with(&[Tech::GrindingStone, Tech::Cultivation, Tech::Granary]);
            for _ in 0..500 {
                let s = w.sim_mut(m[0]);
                (s.knows, s.starvation) = (known | if drains { 0 } else { tech::with(&[Tech::Sanitation]) }, -1.0);
                tech::tech_stage(&mut w);
            }
            (w.rng, w.herd_rng, w.writing_rng, w.stats.tinkering, w.urban_rng)
        };
        let (with, without) = (draws(true), draws(false));
        assert_eq!((&with.0, &with.1, &with.2, with.3), (&without.0, &without.1, &without.2, without.3));
        assert!(with.3 > 0 && with.4 != without.4, "but it was thought of");
    }

    // ---- Waste, and what becomes of it ----

    /// How often each falls ill in a year, foraging time left, and the harmful waste,
    /// where `n` people live for thirty years, with this much grain each.
    fn years(n: usize, grain: f32, tier: Tier, drains: f32) -> (f32, f32, f32) {
        let (mut w, m) = at(Config { disease: true, starting_population: 60, ..plain() }, tier);
        w.land.sanitation[HOME] = drains;
        let mut ill = 0;
        for month in 0..360 {
            w.month = month;
            live(&mut w, &m, n, grain);
            m.iter().for_each(|&id| w.sim_mut(id).alive = true);
            disease::disease_stage(&mut w);
            ill += m[..n].iter().filter(|&&id| w.sim(id).ill_until == month + 2).count();
        }
        m.iter().for_each(|&id| w.sim_mut(id).alive = true);
        w.activate(0);
        (ill as f32 / n as f32 / 30.0, camp::time_left(&w, HOME), effective_filth(&w, HOME))
    }

    #[test]
    fn towns_are_fouler_than_camps_and_drains_help() {
        // The same sixty people, moving their huts about or tied to their stores.
        let (camp, town, drained) = (years(60, 0.0, Tier::Camp, 0.0), years(60, 20.0, Tier::Town, 0.0), years(60, 20.0, Tier::Town, 1.0));
        assert!(town.0 > 3.0 * camp.0 && town.1 < 0.85 * camp.1, "{camp:?} {town:?}");
        assert!((drained.2 / town.2 - 0.05).abs() < 0.01, "{town:?} {drained:?}");
        assert!(drained.0 < 0.9 * town.0 && drained.1 > town.1, "{town:?} {drained:?}");
        // In a village, waste is not so far beyond what drains can deal with.
        let (village, drained) = (years(30, 20.0, Tier::Village, 0.0), years(30, 20.0, Tier::Village, 1.0));
        assert!(village.0 < town.0 && drained.0 < 0.75 * village.0, "{village:?} {drained:?}");
        // Each leaves more waste in a town: twice the people, over three times the waste.
        assert!(town.2 > 3.0 * village.2, "{town:?} {village:?}");
    }

    #[test]
    fn everyday_sickness_kills_more_in_filth() {
        let deaths = |filth: f32, drains: f32| {
            let (mut w, m) = at(Config { disease: true, ..plain() }, Tier::Town);
            for month in 0..2000 {
                w.month = month;
                (w.land.filth[HOME], w.land.sanitation[HOME]) = (filth, drains);
                m.iter().for_each(|&id| w.sim_mut(id).alive = true);
                disease::disease_stage(&mut w);
            }
            let sick: u32 = w.stats.ways.iter().map(|x| x.ill).sum();
            w.stats.ways.iter().map(|x| x.sick_deaths).sum::<u32>() as f32 / sick as f32
        };
        let (clean, foul, drained) = (deaths(0.0, 0.0), deaths(1500.0, 0.0), deaths(200.0, 1.0));
        assert!(foul > 1.8 * clean && drained < 0.8 * foul, "{clean} {foul} {drained}");
    }

    #[test]
    fn epidemics_pass_more_easily_in_towns_without_drains() {
        // How many of the healthy catch it from one of them in a month.
        let caught = |tier, drains: f32| {
            let (mut w, m) = at(Config { disease: true, ..plain() }, tier);
            w.strains.push(Strain { deadly: 0.0, catching: 0.1 });
            w.land.sanitation[HOME] = drains;
            let mut n = 0;
            for _ in 0..300 {
                for &id in &m {
                    let s = w.sim_mut(id);
                    (s.alive, s.sick) = (true, None);
                    s.immune.clear();
                }
                let first = w.sim_mut(m[0]);
                (first.sick, first.immune) = (Some(0), vec![0]);
                disease::disease_stage(&mut w);
                n += m.iter().filter(|&&id| w.sim(id).sick.is_some()).count();
            }
            n as f32 / 300.0 / 59.0
        };
        let (camp, village, town, drained) = (caught(Tier::Camp, 0.0), caught(Tier::Village, 0.0), caught(Tier::Town, 0.0), caught(Tier::Town, 1.0));
        assert!(camp < village && village < town, "{camp} {village} {town}");
        assert!((town / camp - 1.6).abs() < 0.15 && (drained / camp - 1.18).abs() < 0.12, "{camp} {town} {drained}");
        // However catching, nobody can be more than certain to catch it.
        let (w, _) = at(plain(), Tier::Town);
        assert!((contagion(&w, HOME) - 1.6).abs() < 1e-6);
    }

    #[test]
    fn waste_and_drains_are_kept_track_of_where_nobody_falls_ill() {
        let filth = |disease: bool| {
            let (mut w, m) = world(Config { disease, ..plain() });
            w.land.sanitation[HOME] = 1.0;
            for _ in 0..10 {
                live(&mut w, &m, 60, 20.0);
                m.iter().for_each(|&id| w.sim_mut(id).alive = true);
                month(&mut w);
                disease::disease_stage(&mut w);
            }
            assert!((w.land.sanitation[HOME] - (1.0 - 10.0 * SANITATION_DECAY)).abs() < 1e-5);
            assert_eq!(w.land.tier[HOME], Tier::Town);
            (w.land.filth[HOME], w.stats.deaths.iter().sum::<u32>())
        };
        let (off, on) = (filth(false), filth(true));
        assert!(off.0 > 500.0 && off.1 == 0);
        assert!((off.0 / on.0 - 1.0).abs() < 1e-4, "just as much: {off:?} {on:?}");
    }

    // ---- Drains ----

    type Change = dyn Fn(&mut World, SimId);

    /// What someone who knows how, with most of a month to spare, gives to drains.
    fn dug(tier: Tier, change: &Change) -> f32 {
        let (mut w, m) = at(plain(), tier);
        w.activate(0);
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Sanitation]);
        change(&mut w, m[0]);
        let work: Vec<f32> = (0..m.len()).map(|i| if i == 0 { 0.2 } else { 1.0 }).collect();
        rest::spend_free_time(&mut w, &m, &work);
        let (time, left) = (w.stats.urban.sanitation_work, w.sim(m[0]).starvation);
        if time > 0.0 {
            assert!(w.land.sanitation[HOME] > 0.0 && left > -1.0, "it is hungry work");
        }
        time
    }

    #[test]
    fn those_who_know_how_dig_drains_in_their_free_time() {
        let usual = dug(Tier::Town, &|_, _| ());
        assert!((usual - SANITATION_SHARE * 0.8).abs() < 1e-5, "{usual}");
        assert_eq!(dug(Tier::Town, &|w, _| w.cfg.war_prep = true), usual, "whether people make ready for war or not");
        assert_eq!(dug(Tier::Village, &|_, _| ()), usual);
        assert!(dug(Tier::Town, &|w, id| w.sim_mut(id).starvation = TRAIN_RESERVE - 0.01) < usual, "as far as food allows");
        assert!(dug(Tier::Camp, &|w, _| w.land.filth[HOME] = 60.0) > 0.0);
        let nobody: [(&str, Tier, &Change); 12] = [
            ("a clean camp", Tier::Camp, &|w, _| w.land.filth[HOME] = 59.0),
            ("knows nothing", Tier::Town, &|w, id| w.sim_mut(id).knows = 0),
            ("hungry", Tier::Town, &|w, id| w.sim_mut(id).starvation = 0.0),
            ("captive", Tier::Town, &|w, id| w.sim_mut(id).bound_until = 10),
            ("has no camp", Tier::Town, &|w, id| w.sim_mut(id).camp = NO_CAMP),
            ("smith", Tier::Town, &|w, id| specialists::take_on(w, w.tribe.members[1], id, Role::Smith)),
            ("fighter", Tier::Town, &|w, id| w.sim_mut(id).role = Some(Role::Fighter)),
            ("priest", Tier::Town, &|w, id| w.sim_mut(id).role = Some(Role::Priest)),
            ("scribe", Tier::Town, &|w, id| w.sim_mut(id).role = Some(Role::Scribe)),
            ("outcast", Tier::Town, &|w, _| w.tribe.outcast = Some(outcast())),
            ("done", Tier::Town, &|w, _| w.land.sanitation[HOME] = 1.0),
            ("switched off", Tier::Town, &|w, _| w.cfg.urbanisation = false),
        ];
        for (who, tier, change) in nobody {
            assert_eq!(dug(tier, change), 0.0, "{who}");
        }
    }

    #[test]
    fn drains_are_finished_counted_once_and_silt_up() {
        for (tier, whole) in [(Tier::Camp, 6.0), (Tier::Village, 8.0), (Tier::Town, 14.0)] {
            let (mut w, m) = at(plain(), tier);
            w.land.filth[HOME] = FOUL_CAMP;
            w.activate(0);
            w.sim_mut(m[0]).knows = tech::with(&[Tech::Sanitation]);
            for _ in 0..200 {
                w.sim_mut(m[0]).starvation = -1.0;
                build(&mut w, m[0], 1.0);
            }
            assert_eq!(w.land.sanitation[HOME], 1.0);
            assert!((w.stats.urban.sanitation_work - whole).abs() < 1e-3, "{}", w.stats.urban.sanitation_work);
            assert_eq!(w.stats.urban.sanitation_built, 1);
            w.activate(0);
            for _ in 0..70 {
                month(&mut w);
            }
            // Halfway silted up, a little work is upkeep and not a new start.
            let upkeep = |w: &mut World| {
                w.activate(0);
                w.sim_mut(m[0]).starvation = -1.0;
                (0..5).for_each(|_| { build(w, m[0], 1.0); });
                w.activate(0);
                w.stats.urban.sanitation_built
            };
            assert!(w.land.sanitation[HOME] < DRAINED);
            assert_eq!(upkeep(&mut w), 1);
            for _ in 0..200 {
                month(&mut w);
            }
            assert_eq!(w.land.sanitation[HOME], 0.0, "even where nobody lives any more");
        }
    }

    // ---- Walls, workshops and stores ----

    #[test]
    fn only_towns_build_real_walls() {
        let cfg = || Config { war_prep: true, ..plain() };
        for (tier, cap, work) in [(Tier::Camp, 1.0, 4.0), (Tier::Village, 1.4, 7.2), (Tier::Town, 2.0, 12.0)] {
            let (mut w, m) = at(cfg(), tier);
            w.activate(0);
            w.sim_mut(m[0]).knows = tech::with(&[Tech::Fortification]);
            let time: Vec<f32> = (0..m.len()).map(|i| if i == 0 { 0.2 } else { 1.0 }).collect();
            for _ in 0..100 {
                w.sim_mut(m[0]).starvation = -1.0;
                rest::spend_free_time(&mut w, &m, &time);
            }
            assert!((camp::fort(&w, HOME) - cap).abs() < 1e-4 && (w.land.fort[HOME] - cap).abs() < 1e-4);
            assert!((w.stats.fort_time as f32 - work).abs() < 1e-3, "{tier:?} took {}", w.stats.fort_time);
        }
    }

    #[test]
    fn walls_outlast_a_town_but_need_its_people() {
        let (mut w, _) = at(Config { war_prep: true, ..plain() }, Tier::Town);
        w.land.fort[HOME] = 2.0;
        let strong = crate::intertribal::defence(&w, 0);
        w.land.tier[HOME] = Tier::Village;
        assert!((camp::fort(&w, HOME) - 1.4).abs() < 1e-6 && w.land.fort[HOME] == 2.0);
        w.land.fort[HOME] = 0.0;
        assert!((strong / crate::intertribal::defence(&w, 0) - 1.6).abs() < 1e-4);
        // They weather half as fast as palisades.
        (w.land.fort[HOME], w.land.fort[HOME + 1]) = (1.8, 0.8);
        w.activate(0);
        camp::camp_stage(&mut w);
        assert!((w.land.fort[HOME] - (1.8 - 0.5 * camp::FORT_DECAY)).abs() < 1e-6);
        assert!((w.land.fort[HOME + 1] - (0.8 - camp::FORT_DECAY)).abs() < 1e-6);
        assert!((raise_wall(0.9, 1.2, 2.0) - 1.1).abs() < 1e-6, "a palisade first, and then a wall");
    }

    /// The light jobs a smith gets done in a month, how far they come with a
    /// shield in a month of nothing else, or in what those jobs leave of the
    /// same month, and the room for more specialists.
    fn smithy(tier: Tier, same_month: bool) -> (u8, f32, usize) {
        let cfg = Config { specialists: true, war_prep: true, starting_population: 16, ..plain() };
        let (mut w, m) = at(cfg, tier);
        w.activate(0);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.knows, s.patron, s.starvation) = (tech::with(&[Tech::GrindingStone]), (id != m[0]).then_some(m[0]), 0.5);
        }
        w.sim_mut(m[0]).store = 50.0;
        specialists::take_on(&mut w, m[0], m[1], Role::Smith);
        w.sim_mut(m[1]).starvation = 0.0;
        tech::tech_stage(&mut w);
        let jobs = w.sim(m[1]).jobs;
        assert_eq!(jobs as u32, w.stats.specialists.light_made);
        // And then one shield.
        for id in [m[0], m[1]] {
            w.sim_mut(id).knows = tech::with(&[Tech::Shield]);
        }
        w.sim_mut(m[1]).tinkering = false;
        if !same_month {
            w.sim_mut(m[1]).jobs = 0;
            w.sim_mut(m[1]).service = 0.5;
        }
        rest::spend_free_time(&mut w, &m, &[1.0; 16]);
        let shield = w.sim(m[1]).project.filter(|p| p.artifact == Artifact::Shield).expect("not done yet");
        (jobs, shield.progress, specialists::room(&w, &w.tribe.cells, &m, 0))
    }

    #[test]
    fn smiths_in_towns_get_more_done() {
        let (village, town) = (smithy(Tier::Village, false), smithy(Tier::Town, false));
        assert_eq!((village.0, town.0), (3, 4));
        assert!((town.1 / village.1 - 1.2).abs() < 1e-4, "{village:?} {town:?}");
        assert_eq!((village.2, town.2), (2, 3));
    }

    #[test]
    fn a_town_smiths_extra_job_leaves_as_much_time_for_heavy_gear() {
        let (village, town) = (smithy(Tier::Village, true), smithy(Tier::Town, true));
        assert_eq!((village.0, town.0), (3, 4));
        assert!(village.1 > 0.0 && (town.1 / village.1 - 1.2).abs() < 1e-4, "{village:?} {town:?}");
    }

    #[test]
    fn outcasts_by_a_town_get_nothing_from_it() {
        let measures = |tier, out: bool| {
            let (mut w, m) = at(plain(), tier);
            w.activate(0);
            w.tribe.outcast = out.then(outcast);
            m.iter().for_each(|&id| w.sim_mut(id).grain = 100.0);
            let rates = [grain_loss(&w, HOME), store_loss(&w, HOME), workshop(&w, HOME), boost(&w, HOME) as f32];
            let counts = (smith_jobs(&w, HOME), towns_on(&w, &w.tribe.cells), can_invent(&w, HOME));
            let eaten = farm::rations(&mut w, &m)[0];
            (rates, counts, eaten, w.sim(m[0]).grain)
        };
        let camp = measures(Tier::Camp, false);
        for tier in [Tier::Village, Tier::Town] {
            assert_eq!(measures(tier, true), camp);
            assert_ne!(measures(tier, false), camp);
        }
        // Nor do they pass things on more easily.
        assert_eq!(ideas(Tier::Town, true), ideas(Tier::Camp, true));
    }

    #[test]
    fn food_keeps_better_in_shared_stores() {
        let lost = |tier| {
            let (mut w, m) = at(Config { starting_population: 6, ..plain() }, tier);
            w.activate(0);
            for &id in &m {
                w.sim_mut(id).grain = 100.0;
            }
            let eaten = farm::rations(&mut w, &m)[0];
            let grain = 100.0 - eaten - w.sim(m[0]).grain;
            for &id in &m {
                (w.sim_mut(id).grain, w.sim_mut(id).store, w.sim_mut(id).starvation) = (0.0, 1000.0, -1.0);
            }
            food::food_stage(&mut w);
            (grain, 6000.0 - m.iter().map(|&id| w.sim(id).store).sum::<f32>())
        };
        let (camp, village, town) = (lost(Tier::Camp), lost(Tier::Village), lost(Tier::Town));
        assert!((village.0 / camp.0 - 0.8).abs() < 1e-3 && (town.0 / camp.0 - 0.65).abs() < 1e-3, "{camp:?} {village:?} {town:?}");
        // What they gathered and ate this month is the same everywhere.
        assert!(((camp.1 - village.1) / (camp.1 - town.1) - 0.6).abs() < 0.01 && camp.1 > town.1 + 70.0, "{camp:?} {village:?} {town:?}");
    }

    // ---- Whole worlds ----

    /// Everything a settlement could change, as it is when there are none.
    fn untouched(w: &World) {
        assert!(w.land.tier.iter().all(|&t| t == Tier::Camp) && w.land.sanitation.iter().all(|&s| s == 0.0));
        assert!(w.land.fort.iter().all(|&f| f <= 1.0));
        assert!(w.sims.iter().all(|s| !tech::knows(s.knows, Tech::Sanitation) && s.jobs <= specialists::SMITH_JOBS));
        assert_eq!(format!("{:?}", w.stats.urban), format!("{:?}", Tally::default()));
        assert!(w.stats.yearly.iter().all(|y| (y.villages, y.towns, y.sanitation_mean) == (0, 0, 0.0)));
    }

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there were settlements (at b9aef0b, inventing as rarely as now).
        // Taken again when faiths came to be reformed from within; without belief they had not changed.
        // Taken again when crime came to be rarer; without crime they had not changed.
        // Taken again when courts came to bring prestige and a second priest or scribe; without either they had not changed.
        for (seed, farming_tribes, was) in [(7, 0, 0x84c2_447d), (3, 4, 0x6fdd_db85)] {
            let mut w = World::new(Config { years: 40, farming_tribes, urbanisation: false, advanced_tech: false, warbands: false, bondage: false, castes: false, tongues: false, trade: false, bandits: false, guilds: false, ..Config::flat().lawful() }, seed);
            let mut fresh = w.urban_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert_eq!(w.urban_rng.gen_range(0..u64::MAX), fresh.gen_range(0..u64::MAX), "no draws");
            untouched(&w);
        }
    }

    #[test]
    fn switched_off_every_measure_is_neutral() {
        for cfg in [Config { urbanisation: false, ..plain() }, Config { camps: false, ..plain() }] {
            let (mut w, m) = at(cfg, Tier::Town);
            (w.land.filth[HOME], w.land.sanitation[HOME]) = (500.0, 1.0);
            assert_eq!((tier(&w, HOME), sanitation(&w, HOME), settled(&w, HOME, &m)), (Tier::Camp, 0.0, false));
            let ones = [capacity_factor(&w, HOME, true), attachment(&w, HOME), fort_cap(&w, HOME), workshop(&w, HOME), grain_loss(&w, HOME)];
            assert_eq!(ones, [1.0; 5]);
            let ones = [store_loss(&w, HOME), density_waste(&w, 60), deadlier(&w, HOME), foraging(&w, HOME), contagion(&w, HOME)];
            assert_eq!(ones, [1.0; 5]);
            assert_eq!((boost(&w, HOME), effective_filth(&w, HOME), foul(&w, HOME)), (1.0, 500.0, 0.0));
            assert_eq!((smith_jobs(&w, HOME), towns_on(&w, &[HOME]), can_invent(&w, HOME)), (specialists::SMITH_JOBS, 0, false));
            month(&mut w);
            assert_eq!((w.land.filth[HOME], w.land.sanitation[HOME], w.land.tier[HOME]), (500.0, 1.0, Tier::Town));
        }
    }

    #[test]
    fn without_camps_there_are_no_settlements() {
        let run = |urbanisation| {
            let mut w = World::new(Config { years: 20, farming_tribes: 4, camps: false, urbanisation, ..Config::flat() }, 3);
            w.run();
            untouched(&w);
            w.fingerprint()
        };
        assert_eq!(run(true), run(false));
    }

    /// A world of farmers after some years, with everything checked each month.
    /// Its founders may know how to dig drains: few worlds work it out so soon.
    fn grown(seed: u64, years: u32, disease: bool, drains: bool) -> World {
        let mut w = World::new(Config { years, farming_tribes: 4, disease, ..Config::flat() }, seed);
        if drains {
            w.sims.iter_mut().for_each(|s| s.knows |= tech::with(&[Tech::Sanitation]));
        }
        for _ in 0..12 * years {
            w.step();
            assert!(w.land.sanitation.iter().all(|s| (0.0..=1.0).contains(s)) && w.land.fort.iter().all(|f| (0.0..=TOWN_WALL).contains(f)));
            assert!(w.land.filth.iter().all(|f| f.is_finite() && *f >= 0.0));
            assert!(w.population().all(|s| s.starvation.is_finite() && s.store > -1e-3));
        }
        w
    }

    #[test]
    fn towns_grow_up_in_a_whole_world() {
        let w = grown(1, 18, true, false);
        let t = &w.stats.urban;
        assert!(t.villages_risen > 0 && t.towns_risen > 0 && t.peak_towns > 0, "{t:?}");
        assert!(w.stats.yearly.iter().any(|y| y.villages > 0 && y.towns > 0 && y.filth_mean > 0.0));
        assert_eq!(w.fingerprint(), grown(1, 18, true, false).fingerprint());
    }

    #[test]
    fn drains_are_dug_in_a_whole_world_without_disease() {
        let w = grown(3, 25, false, true);
        assert!(w.stats.urban.sanitation_built > 0 && w.stats.urban.sanitation_work > 0.0);
        assert!(w.stats.yearly.iter().any(|y| y.filth_mean > 0.0 && y.sanitation_mean > 0.25));
        assert_eq!(w.stats.deaths[crate::sim::DeathCause::Sickness as usize], 0);
    }

    // ---- Water mills ----

    /// People with free time by a river, of whom one knows water mills if `known`.
    fn millers(known: bool) -> (World, Vec<SimId>) {
        let (mut w, m) = at(plain(), Tier::Camp);
        *w.land = crate::land::Land::on(4, 160.0, vec![crate::land::Terrain::Plains; 16], &mut rand_chacha::ChaCha8Rng::clone(&w.terrain_rng));
        (w.cfg.terrain, w.cfg.advanced_tech) = (true, true);
        w.land.fertility.fill(1.0);
        w.land.owner.fill(w.tribes[0].id);
        w.land.set_river_edge(HOME, HOME + 1);
        if known {
            w.sim_mut(m[0]).knows |= tech::with(&[Tech::WaterMill]);
        }
        w.activate(0);
        (w, m)
    }

    fn mill_months(w: &mut World, m: &[SimId], months: u32) {
        for _ in 0..months {
            for &id in m {
                w.sim_mut(id).starvation = -1.0;
                build_mill(w, id, 0.3);
            }
            w.activate(0);
            weather_mills(w);
            w.activate(0);
        }
    }

    #[test]
    fn those_who_know_how_build_a_mill_by_a_river_and_keep_it_up() {
        let (mut w, m) = millers(true);
        mill_months(&mut w, &m, 1);
        assert!(w.land.mill[HOME] > 0.0 && !mill_runs(&w, HOME), "it takes a while");
        mill_months(&mut w, &m, 24);
        assert!(mill_runs(&w, HOME) && w.stats.terrain.mills_built == 1);
        let told: Vec<&str> = w.chronicle.iter().map(|e| &e.text[..]).filter(|t| t.contains("mill")).collect();
        assert_eq!(told, ["The {t0} built a water mill by the river, the first anywhere"]);
        // Left alone it stops, and falls apart; seen to again in time, it is the same mill.
        w.activate(0);
        weather_mills(&mut w);
        assert!(!mill_runs(&w, HOME) && w.land.mill[HOME] > 0.98);
        w.activate(0);
        mill_months(&mut w, &m, 2);
        assert!(mill_runs(&w, HOME) && w.stats.terrain.mills_built == 1);
        w.activate(0);
        (0..200).for_each(|_| weather_mills(&mut w));
        assert_eq!(w.land.mill[HOME], 0.0);

        let none = |known: bool, change: &dyn Fn(&mut World)| {
            let (mut w, m) = millers(known);
            change(&mut w);
            mill_months(&mut w, &m, 24);
            w.land.mill.iter().all(|&x| x == 0.0) && w.stats.terrain.mills_built == 0
        };
        assert!(!none(true, &|_| ()) && none(false, &|_| ()));
        assert!(none(true, &|w| w.land.river_edge.fill(0)), "no river");
        assert!(none(true, &|w| w.cfg.advanced_tech = false) && none(true, &|w| w.cfg.terrain = false));
        assert!(none(true, &|w| w.tribe.outcast = Some(outcast())));
    }

    #[test]
    fn a_mill_spares_labour_and_brings_in_more_grain() {
        let (mut w, m) = millers(true);
        let house = &m[..1];
        w.sim_mut(m[0]).knows |= tech::with(&[Tech::GrindingStone, Tech::Cultivation]);
        // A crop in its last month, in good time to be reaped.
        let reaped = |w: &mut World| {
            let field = farm::Field { cell: HOME, plots: 2, sown: Some(7), growth: 0.875, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
            let s = w.sim_mut(m[0]);
            (s.fields, s.grain) = (vec![field], 0.0);
            farm::farm_stage(w);
            w.sim(m[0]).grain
        };
        // Seed for the next year comes off what they reckon with either way.
        let plan = |w: &World| farm::crop_on(w, house, 1.0, HOME, 0.6) - farm::crop_on(w, house, 0.5, HOME, 0.6);
        let bare = (farm::plot_labour(&w, house), plan(&w), reaped(&mut w), w.sim(m[0]).farming);
        w.land.mill[HOME] = 1.0;
        let mill = (farm::plot_labour(&w, house), plan(&w), reaped(&mut w), w.sim(m[0]).farming);
        let near = |a: f32, b: f32| assert!((a / b - 1.0).abs() < 1e-3, "{a} for {b}: {bare:?} {mill:?}");
        near(mill.0, 0.75 * bare.0);
        near(mill.1, 1.2 * bare.1);
        near(mill.2, 1.2 * bare.2);
        near(mill.3, 0.75 * bare.3);
        w.land.mill[HOME] = 0.99;
        assert_eq!(farm::plot_labour(&w, house), bare.0, "not until it is finished");
    }

    #[test]
    fn a_river_carries_some_waste_off() {
        let (mut w, m) = millers(false);
        // More put by than they could carry off, so they leave their waste in one spot.
        m.iter().for_each(|&id| w.sim_mut(id).store = 1e3);
        let camps = [(0, HOME, m.clone()), (0, HOME + 3, m.clone())];
        disease::waste(&mut w, &camps);
        assert!((w.land.filth[HOME] / w.land.filth[HOME + 3] - 0.85).abs() < 1e-4);
    }

    #[test]
    fn a_people_that_knows_mills_builds_them_in_the_course_of_things() {
        let run = |advanced_tech: bool| {
            let mut w = World::new(Config { years: 30, farming_tribes: 4, advanced_tech, ..Config::default() }, 1);
            for id in w.tribes.iter().flat_map(|t| t.members.clone()).collect::<Vec<_>>() {
                w.sim_mut(id).knows |= tech::with(&[Tech::Cordage, Tech::GrindingStone, Tech::Wheel, Tech::WaterMill]);
            }
            let mut ran = 0;
            while w.month < 360 {
                w.step_month();
                ran += (0..w.land.len()).filter(|&c| mill_runs(&w, c)).count();
            }
            assert!((0..w.land.len()).all(|c| w.land.mill[c] == 0.0 || w.land.has_river(c)));
            (w.stats.terrain.mills_built, ran)
        };
        let (built, ran) = run(true);
        assert!(built > 0 && ran > 60, "{built} mills, {ran} months of them");
        assert_eq!(run(false), (0, 0));
    }
}
