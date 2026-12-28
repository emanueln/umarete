//! Camps: a tribe lives in one or more camps, each on one of its parcels,
//! working the land around it.
//!
//! People forage at the camp and within a day's walk of it, so the ground there
//! wears down. The land's yield already allows for ordinary walking; a camp whose
//! surroundings are worn out walks further than it need, and fields far from it get less tending. Each month the head of the camp weighs what it can expect to eat
//! where it is against parcels within a few days' march. Moving costs time, and
//! stores and grain beyond what people can carry are left behind. Nobody ever
//! decides to settle: a camp stays while the food around it is plenty, its
//! fields are near, or it has more put by than it could take along. Herds walk
//! along, carrying some of the stores, and
//! need fresh pasture.
//!
//! A camp with more mouths than the ground around it feeds splits: someone
//! leads their following, or their close kin, to another part of the tribe's
//! land. In the fat season small camps join up again, and everyone visits. A
//! camp shares food among its own, and raids, thefts, matches and teaching
//! mostly stay within it or close by. A household of a farming camp that lives much
//! by its herds may go off with its kin to poorer ground nearby where the grass is
//! better, and their people take that ground if nobody holds it.

use crate::sieges;
use crate::nomads;
use crate::homes;
use crate::pits;
use crate::ancestors;
use crate::belief;
use crate::farm;
use crate::food;
use crate::granary;
use crate::salvage;
use crate::herds;
use crate::land::UNREACHABLE;
use crate::marriage;
use crate::social;
use crate::sim::SimId;
use crate::tech::{self, Artifact, Tech};
use crate::urban;
use crate::wild;
use crate::world::World;
use rand::Rng;

/// No camp pitched yet.
pub const NO_CAMP: usize = usize::MAX;

/// Time lost to walking for each step from the camp.
const WALK: f32 = 0.3;
/// How readily foragers go to a parcel this many steps from camp: gatherers and
/// trappers are back by night, hunters may follow big game for days.
const PULL: [f32; 4] = [1.0, 0.3, 0.05, 0.0];
const HUNT_PULL: [f32; 4] = [1.0, 0.7, 0.4, 0.2];
/// Share of their time foragers have left on evenly good ground.
const ORDINARY: f32 = 0.83;
/// Steps from camp within which fields are tended at no cost.
pub(crate) const FIELD_REACH: usize = 2;
/// Furthest a camp moves in one go, in steps.
const RANGE: usize = 3;
/// Share of a month's foraging lost for each step moved.
const MOVE_TIME: f32 = 0.07;
/// Months ahead a head counts on the gain of a better spot.
const HORIZON: f32 = 6.0;
/// How much better a spot must look to be worth moving to.
const BETTER: f32 = 1.05;
/// Food beyond its needs, next to them, that a camp sees no reason to seek.
const ENOUGH: f32 = 1.3;
/// Steps within which people of different camps still cross paths.
const REACH: usize = 2;
/// Fewest adults who make a camp of their own.
const MIN_CAMP: usize = 3;
/// Monthly chance a camp short of food around it splits.
const PART_RATE: f64 = 0.2;
/// Monthly chance in a good season that two camps that fit together join.
const JOIN_RATE: f64 = 0.3;
/// Season above which the tribe gathers.
pub const FAT_SEASON: f32 = 1.15;
/// Food each adult can carry, and the room a tool or garment takes of it.
const CARRY: f32 = 3.0;
const GOODS_ROOM: f32 = 0.25;
/// Food an adult who can build a cart takes along.
const CARTED: f32 = 4.5;
/// Work-months of free time needed to raise a full palisade at a camp.
pub const FORT_WORK: f32 = 4.0;
/// Share of a full palisade that weathers away each month.
pub const FORT_DECAY: f32 = 0.01;

/// Steps between two parcels.
pub fn distance(world: &World, a: usize, b: usize) -> usize {
    world.land.distance(a, b)
}

/// Steps between two parcels for people of the active tribe: over the water too
/// if they have `boats`, when that is shorter.
fn journey(world: &World, a: usize, b: usize, boats: bool) -> usize {
    if boats { world.land.boat_distance(a, b) } else { distance(world, a, b) }
}

/// How much walking from a camp leaves of the time spent on a parcel.
fn walk_from(world: &World, camp: usize, cell: usize, free: usize) -> f32 {
    if camp == NO_CAMP || !world.cfg.camps {
        return 1.0;
    }
    1.0 / (1.0 + WALK * distance(world, camp, cell).saturating_sub(free) as f32)
}

/// Which camp each member is in, as a position in the list of camps.
pub fn grouped(world: &World, members: &[SimId]) -> (Vec<usize>, Vec<usize>) {
    let mut camps: Vec<usize> = members.iter().map(|&id| world.sim(id).camp).collect();
    camps.sort_unstable();
    camps.dedup();
    let group = members.iter().map(|&id| camps.binary_search(&world.sim(id).camp).unwrap_or(0)).collect();
    (group, camps)
}

/// How much the walk out from a camp counts against a parcel when foragers
/// choose where to go.
pub fn pull(world: &World, camp: usize, cell: usize, source: usize) -> f32 {
    if camp == NO_CAMP || !world.cfg.camps {
        return 1.0;
    }
    let pull = if source == wild::BIG { &HUNT_PULL } else { &PULL };
    pull.get(distance(world, camp, cell)).copied().unwrap_or(0.0)
}

/// The same for every source at once.
pub fn pulls(world: &World, camp: usize, cell: usize) -> [f32; wild::SOURCES] {
    if camp == NO_CAMP || !world.cfg.camps {
        return [1.0; wild::SOURCES];
    }
    let steps = distance(world, camp, cell);
    let at = |pull: &[f32; 4]| pull.get(steps).copied().unwrap_or(0.0);
    let (hunt, gather) = (at(&HUNT_PULL), at(&PULL));
    std::array::from_fn(|k| if k == wild::BIG { hunt } else { gather })
}

/// The places in the active tribe's list of the parcels that foragers go to from a camp,
/// and how readily for each source.
pub fn in_reach(world: &World, camp: usize) -> Vec<(usize, [f32; wild::SOURCES])> {
    let pulls = world.tribe.cells.iter().enumerate().map(|(i, &c)| (i, pulls(world, camp, c)));
    pulls.filter(|x| x.1.iter().any(|&p| p > 0.0)).collect()
}

/// How much of the work on a field gets done, walking to it from the camp.
/// Fields close by cost nothing.
pub fn field_walk(world: &World, cell: usize) -> f32 {
    walk_from(world, world.tribe.camp, cell, FIELD_REACH)
}

/// The same, from any camp.
pub(crate) fn field_walk_from(world: &World, camp: usize, cell: usize) -> f32 {
    walk_from(world, camp, cell, FIELD_REACH)
}

/// The share of their time that foragers from a camp have left after walking
/// to the ground in reach, going where the food is: so many parcels, how readily
/// they go there and what stands on each.
fn worked_from(world: &World, camp: usize, ground: impl Iterator<Item = (usize, f32, f32)>) -> f32 {
    let (mut near, mut walked) = (0.0f32, 0.0f32);
    for (c, pull, standing) in ground {
        if pull > 0.0 {
            let y = pull * standing;
            near += y;
            walked += y * walk_from(world, camp, c, 0);
        }
    }
    if near > 0.0 { walked / near } else { 0.0 }
}

/// The share of a month's foraging a camp gets done. The land's yield already
/// allows for ordinary walking, so a camp on evenly good ground loses nothing;
/// one whose surroundings are worn out walks further, and one that lives in its
/// own filth looks further for clean water and is not at its best.
pub fn time_left(world: &World, camp: usize) -> f32 {
    let pulled = world.tribe.cells.iter().map(|&c| (c, pull(world, camp, c, wild::PLANTS))).filter(|x| x.1 > 0.0);
    time_with(world, camp, pulled.map(|(c, pull)| (c, pull, wild::standing(world, c))))
}

/// The same, given the parcels in reach (see `worked_from`).
fn time_with(world: &World, camp: usize, ground: impl Iterator<Item = (usize, f32, f32)>) -> f32 {
    if camp == NO_CAMP || !world.cfg.camps {
        return 1.0;
    }
    (worked_from(world, camp, ground) / ORDINARY).min(1.0) * urban::foraging(world, camp)
}

/// What the active tribe's parcels have to offer this month, to any of its camps.
struct Country {
    ground: wild::Ground,
    /// What stands on each of them.
    standing: Vec<f32>,
}

impl Country {
    fn of(world: &World) -> Self {
        Country { ground: wild::ground(world), standing: world.tribe.cells.iter().map(|&c| wild::standing(world, c)).collect() }
    }
}

/// What a camp has to go by when it weighs one parcel against another: all that
/// is the same wherever it stands.
struct Outlook<'a> {
    country: &'a Country,
    people: usize,
    efforts: [f32; wild::SOURCES],
    /// How hard the tribe's other camps press on each of its parcels.
    pressed: Vec<[f32; wild::SOURCES]>,
    /// The parcel of each of the camp's fields, and what it brings in a year.
    fields: Vec<(usize, f32)>,
}

impl<'a> Outlook<'a> {
    fn new(world: &World, country: &'a Country, members: &[SimId], efforts: [f32; wild::SOURCES], pressed: Vec<[f32; wild::SOURCES]>) -> Self {
        let fields = members.iter().flat_map(|&id| &world.sim(id).fields);
        Outlook {
            country,
            people: members.len(),
            efforts,
            pressed,
            fields: fields.map(|f| (f.cell, f.worth() * crate::farm::crop_yield(&world.land, f.cell, 1.0))).collect(),
        }
    }

    /// What the camp could expect to eat this month on a parcel: wild food from the
    /// ground in reach, shared with the tribe's other camps, and the share of the
    /// harvest its fields bring.
    fn prospect(&self, world: &World, camp: usize) -> f32 {
        let near = in_reach(world, camp);
        let time = time_with(world, camp, near.iter().map(|&(i, pulls)| (world.tribe.cells[i], pulls[wild::PLANTS], self.country.standing[i])));
        let wild = wild::expected(&self.country.ground, &self.efforts, time, self.people, &near, &self.pressed);
        wild + self.crops(world, camp)
    }

    /// A month's share of what the camp's fields bring in, worked from a parcel.
    fn crops(&self, world: &World, camp: usize) -> f32 {
        self.fields.iter().map(|&(cell, brings)| brings * walk_from(world, camp, cell, FIELD_REACH) * food::FOOD_PER_CAPACITY).sum()
    }
}

fn room(world: &World, members: &[SimId]) -> f32 {
    members
        .iter()
        .map(|&id| world.sim(id))
        .filter(|s| s.alive && s.is_adult())
        .map(|s| {
            let carry = if tech::masters(world, s, Tech::Wheel) { CARTED } else { CARRY };
            carry - GOODS_ROOM * Artifact::ALL.iter().map(|&a| s.goods[a as usize] as f32).sum::<f32>()
        })
        .sum::<f32>()
        .max(0.0)
}

fn own_food(world: &World, members: &[SimId]) -> f32 {
    members.iter().map(|&id| world.sim(id).store + world.sim(id).grain).sum()
}

/// What these people have, and what is in the granary of their camp.
fn put_by(world: &World, members: &[SimId]) -> f32 {
    let own = own_food(world, members);
    if world.cfg.household_stores { own + granary::beside(world, members) } else { own }
}

/// How much more these people and their animals can carry than what is their own.
pub(crate) fn free_hands(world: &World, members: &[SimId]) -> f32 {
    (room(world, members) + herds::packs(&herds::kept_by(world, members)) - own_food(world, members)).max(0.0)
}

/// How far a camp's stores go beyond what it can carry, 0 to 1: at 1 it has
/// twice as much.
pub fn overloaded(world: &World, members: &[SimId]) -> f32 {
    let room = room(world, members) + herds::packs(&herds::kept_by(world, members));
    (put_by(world, members) / room.max(0.1) - 1.0).clamp(0.0, 1.0)
}

/// How strong the palisade at a camp parcel is, 0 to 1, or up to 2 with the walls
/// of a town, and more with stone (see `sieges`). Walls longer than those who are left
/// can man are no use.
pub fn fort(world: &World, camp: usize) -> f32 {
    if !world.cfg.camps || !world.cfg.war_prep || camp == NO_CAMP {
        return 0.0;
    }
    world.land.fort.get(camp).copied().unwrap_or(0.0).clamp(0.0, urban::fort_cap(world, camp)) + sieges::stone(world, camp)
}

/// Whether two sims live in the same camp.
pub fn same(world: &World, a: SimId, b: SimId) -> bool {
    !world.cfg.camps || world.sim(a).camp == world.sim(b).camp
}

/// Steps between two sims' camps.
pub fn apart(world: &World, a: SimId, b: SimId) -> usize {
    let (a, b) = (world.sim(a).camp, world.sim(b).camp);
    if !world.cfg.camps || a == NO_CAMP || b == NO_CAMP { 0 } else { distance(world, a, b) }
}

/// Whether two sims' camps are close enough that they cross paths.
pub fn within_reach(world: &World, a: SimId, b: SimId) -> bool {
    apart(world, a, b) <= REACH
}

/// Steps from someone's camp to a parcel, and whether they pass by it.
pub fn steps_to(world: &World, id: SimId, cell: usize) -> usize {
    let at = world.sim(id).camp;
    if !world.cfg.camps || at == NO_CAMP { 0 } else { distance(world, at, cell) }
}

pub fn near_parcel(world: &World, id: SimId, cell: usize) -> bool {
    steps_to(world, id, cell) <= REACH
}

/// Whether the whole tribe is together this month, as it is in good seasons.
pub fn gathered(world: &World) -> bool {
    !world.cfg.camps || world.kept.season(world) > FAT_SEASON
}

/// The furthest up someone's patrons who camps with them: whose food they
/// share in. Some tribe has to be active, or everyone comes out as their own leader
/// (see `leader_anytime`).
pub fn leader_of(world: &World, id: SimId) -> SimId {
    if !world.cfg.camps {
        return social::leader_of(world, id);
    }
    furthest_up(world, id, world.tribe.members.len())
}

/// The same between tribes' months as well.
pub(crate) fn leader_anytime(world: &World, id: SimId) -> SimId {
    if world.cfg.camps && world.between_months() { furthest_up(world, id, usize::MAX) } else { leader_of(world, id) }
}

/// The same where between tribes' months people only know who feeds them with `Config::belonging`,
/// and otherwise live on their own then.
pub(crate) fn leader_kept(world: &World, id: SimId) -> SimId {
    if world.cfg.belonging { leader_anytime(world, id) } else { leader_of(world, id) }
}

/// The same, going up no more than `most` patrons.
fn furthest_up(world: &World, id: SimId, most: usize) -> SimId {
    let mut top = id;
    for p in social::patrons_of(world, id).take(most) {
        if !world.sim(p).alive || !same(world, id, p) {
            break;
        }
        top = p;
    }
    top
}

/// The camps of the active tribe, by parcel, each with its living members.
pub fn camps(world: &World) -> Vec<(usize, Vec<SimId>)> {
    by_parcel(world, &world.tribe.members)
}

/// Every camp: whose it is (an index into `World::tribes`), where, and who lives there.
pub(crate) fn all_camps(world: &World) -> Vec<(usize, usize, Vec<SimId>)> {
    (0..world.tribes.len())
        .flat_map(|t| by_parcel(world, &world.tribes[t].members).into_iter().map(move |(c, m)| (t, c, m)))
        .collect()
}

/// The living, born members, by the parcel they camp on, in order of parcel.
fn by_parcel(world: &World, members: &[SimId]) -> Vec<(usize, Vec<SimId>)> {
    let mut camps: Vec<(usize, Vec<SimId>)> = Vec::new();
    for &id in members {
        let s = world.sim(id);
        if s.alive && s.is_born() {
            match camps.iter_mut().find(|x| x.0 == s.camp) {
                Some(camp) => camp.1.push(id),
                None => camps.push((s.camp, vec![id])),
            }
        }
    }
    camps.sort_unstable_by_key(|x| x.0);
    camps
}

/// Who speaks for a camp: the chief if there, else the adult with no patron in
/// the camp whom most there follow.
pub fn head_of(world: &World, members: &[SimId]) -> Option<SimId> {
    let adults: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    if let Some(chief) = world.tribe.chief.filter(|c| adults.contains(c)) {
        return Some(chief);
    }
    let mut following: std::collections::BTreeMap<SimId, usize> = Default::default();
    for &id in &adults {
        *following.entry(leader_of(world, id)).or_default() += 1;
    }
    following.into_iter().max_by_key(|&(id, n)| (n, std::cmp::Reverse(id))).map(|(id, _)| id)
}

/// Put everyone somewhere: children with whoever raises them, wives with their
/// husbands, and anyone new to the tribe or off its land with their patron,
/// their parents or the chief.
pub(crate) fn settle_members(world: &mut World) {
    let members = world.tribe.members.clone();
    let mut ours = vec![false; world.land.len()];
    world.tribe.cells.iter().for_each(|&c| ours[c] = true);
    let held = |world: &World, id: SimId| ours.get(world.sim(id).camp) == Some(&true);
    // Everyone's camp until now, in the order of their ids.
    let mut was: Vec<(SimId, usize)> = members.iter().map(|&id| (id, world.sim(id).camp)).collect();
    was.sort_unstable();
    let place = |id: SimId| was.binary_search_by_key(&id, |x| x.0).ok();
    let here = |world: &World, id: SimId| world.sim(id).alive && place(id).is_some();
    // Nobody follows a tie over water their tribe can't cross, unless there is
    // none of its land on their side of it: then they were ferried over to it.
    let boats = tech::sails(world, &world.tribe);
    let reach = |world: &World, id: SimId, to: usize| {
        let from = place(id).map_or(NO_CAMP, |i| was[i].1);
        let near = |c: usize| journey(world, from, c, boats) < UNREACHABLE;
        from == NO_CAMP || to == NO_CAMP || near(to) || !world.tribe.cells.iter().any(|&c| near(c))
    };
    // The fullest of the camps that will do, or else the best ground.
    let fullest = |world: &World, will_do: &dyn Fn(usize) -> bool| {
        let mut count: std::collections::BTreeMap<usize, usize> = Default::default();
        for &id in &members {
            let camp = world.sim(id).camp;
            if held(world, id) && will_do(camp) {
                *count.entry(camp).or_default() += 1;
            }
        }
        count.into_iter().max_by_key(|&(c, n)| (n, std::cmp::Reverse(c))).map(|x| x.0).or_else(|| {
            let cells = world.tribe.cells.iter().copied().filter(|&c| will_do(c));
            cells.max_by(|&a, &b| wild::standing(world, a).total_cmp(&wild::standing(world, b)))
        })
    };
    // Where those who have no other tie go: the chief's camp, or the fullest.
    let chief = world.tribe.chief.filter(|&c| here(world, c) && held(world, c)).map(|c| world.sim(c).camp);
    let main = chief.or_else(|| fullest(world, &|_| true)).unwrap_or(NO_CAMP);
    for &id in &members {
        if !held(world, id) {
            let s = world.sim(id);
            let ties = [s.patron, s.mother, s.father];
            let tie = ties.into_iter().flatten().find(|&t| here(world, t) && held(world, t) && reach(world, id, world.sim(t).camp));
            let camp = match tie {
                Some(t) => world.sim(t).camp,
                None if reach(world, id, main) => main,
                None => fullest(world, &|c| reach(world, id, c)).unwrap_or(main),
            };
            world.sim_mut(id).camp = camp;
        }
    }
    for &id in &members {
        let s = world.sim(id);
        if s.is_adult() && s.is_female()
            && let Some(husband) = s.partner.filter(|&p| here(world, p)) {
                let camp = world.sim(husband).camp;
                if reach(world, id, camp) {
                    world.sim_mut(id).camp = camp;
                }
            }
    }
    // The bound live where their holder does.
    for id in world.bound.clone() {
        if let Some(holder) = world.sim(id).bond.map(|b| b.holder).filter(|&h| here(world, h) && here(world, id)) {
            let camp = world.sim(holder).camp;
            if reach(world, id, camp) {
                world.sim_mut(id).camp = camp;
            }
        }
    }
    // Children stay with their mother wherever she is.
    for &id in &members {
        let s = world.sim(id);
        if !s.is_adult()
            && s.bond.is_none()
            && let Some(parent) = [s.mother, s.father, world.adopted.get(&id).copied().filter(|_| world.cfg.orphans_follow)].into_iter().flatten().find(|&p| here(world, p)) {
                let camp = world.sim(parent).camp;
                if s.mother == Some(parent) || reach(world, id, camp) {
                    world.sim_mut(id).camp = camp;
                }
            }
    }
}

/// People the ground at and next to a parcel feeds this year.
fn feeds(world: &World, camp: usize) -> f32 {
    world.tribe.cells.iter().filter(|&&c| distance(world, camp, c) <= 1).map(|&c| world.land.yield_of(c)).sum()
}

/// Whoever could go off with `leader`: their followers in the camp, spouses
/// included, and if those are too few to make a camp, their close kin too.
fn party_of(world: &World, members: &[SimId], leader: SimId) -> Vec<SimId> {
    let adults: Vec<SimId> = members.iter().copied().filter(|&id| world.sim(id).is_adult()).collect();
    let mut party: Vec<SimId> = adults
        .iter()
        .copied()
        .filter(|&id| id == leader || social::patrons_of(world, id).take(adults.len()).any(|p| p == leader))
        .collect();
    let add_spouses = |party: &mut Vec<SimId>| {
        let mut i = 0;
        while i < party.len() {
            for p in marriage::spouses(world.sim(party[i])) {
                if adults.contains(&p) && !party.contains(&p) {
                    party.push(p);
                }
            }
            i += 1;
        }
    };
    add_spouses(&mut party);
    if party.len() < MIN_CAMP {
        for &id in &adults {
            if !party.contains(&id) && social::close_kin(world.sim(id), world.sim(leader)) {
                party.push(id);
            }
        }
        add_spouses(&mut party);
    }
    party
}

/// A crowded camp sends a party off to the best spot well away from the others.
fn part(world: &mut World, camp: usize, members: &[SimId], taken: &[usize]) {
    let born = members.len() as f32;
    let room = urban::capacity_factor(world, camp, urban::settled(world, camp, members));
    if born <= feeds(world, camp) * room || !world.rng.gen_bool(PART_RATE) {
        return;
    }
    let Some(head) = head_of(world, members) else { return };
    let adults = members.iter().filter(|&&id| world.sim(id).is_adult()).count();
    // The largest party that leaves at least as many behind.
    let party = members
        .iter()
        .copied()
        .filter(|&id| id != head && world.sim(id).is_adult())
        .map(|id| party_of(world, members, id))
        .filter(|p| p.len() >= MIN_CAMP && 2 * p.len() <= adults && !p.contains(&head))
        .max_by_key(|p| p.len());
    let Some(party) = party else { return };
    let outfit = tech::outfit(world, &world.tribe);
    let good = |c: usize| feeds(world, c) * world.land.shelter(c, outfit);
    let clear_of = |c: usize, gap: usize| taken.iter().all(|&t| distance(world, c, t) >= gap);
    let spot = [2, 1].into_iter().find_map(|gap| {
        world
            .tribe
            .cells
            .iter()
            .copied()
            .filter(|&c| clear_of(c, gap) && !world.tribe.groves.contains(&c) && journey(world, camp, c, outfit.boats) < UNREACHABLE)
            .max_by(|&a, &b| good(a).total_cmp(&good(b)))
    });
    let Some(spot) = spot else { return };
    for &id in &party {
        world.sim_mut(id).camp = spot;
    }
    world.stats.camp_partings += 1;
}

/// Share of a household's food that its herds must bring in, for it to go off and herd.
const LIVES_BY_HERDS: f32 = 0.2;
/// How much more food its herds must bring in on the new ground than at the old camp.
const BETTER_GRASS: f32 = 1.3;
/// The same, for households looking further afield for open ground (see `crowded_herds`).
const BETTER_GRASS_CROWDED: f32 = 1.15;
/// Tillage below which ground is poor for crops: hills, mountains, desert and the steppe.
const POOR: f32 = 0.8;
/// Monthly chance that a camp sends off households pressed for grass.
const HERDERS_PART_RATE: f64 = 0.1;

/// A household of a farming camp that lives much by its herds goes off with its kin to
/// poorer ground nearby where the grass is better: their own people's, or open ground
/// next to it (with `crowded_herds`, anywhere within reach), which their people take for them.
pub(crate) fn herders_part(world: &mut World, camp: usize, members: &[SimId], taken: &mut Vec<usize>) {
    if !world.cfg.herding_camps || !world.cfg.husbandry || camp == NO_CAMP || world.tribe.outcast.is_some() {
        return;
    }
    let adults = members.iter().filter(|&&id| world.sim(id).is_adult()).count();
    let farming = members.iter().filter(|&&id| world.sim(id).is_adult() && !world.sim(id).fields.is_empty()).count();
    if 2 * farming < adults || !world.herders_rng.gen_bool(HERDERS_PART_RATE) {
        return;
    }
    let Some(head) = head_of(world, members) else { return };
    let lives_by_herds = |world: &World, id: SimId| {
        let house = farm::household(world, id)?;
        let herd = herds::kept_by(world, &house);
        if !herds::has_any(&herd) {
            return None;
        }
        let need: f32 = house.iter().copied().chain(farm::young(world, id)).map(|p| food::need(world, p)).sum();
        let grazing = herds::Grazing::from(world, &herd, camp);
        let here = grazing.prospect(world, camp);
        (here >= LIVES_BY_HERDS * need).then_some(here / need)
    };
    // The household that lives most by its herds, with those who would go along.
    let best = members
        .iter()
        .copied()
        .filter(|&id| id != head)
        .filter_map(|id| lives_by_herds(world, id).map(|here| (id, here)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    let Some((leader, _)) = best else { return };
    let party = party_of(world, members, leader);
    if party.contains(&head) || 2 * party.len() > adults {
        return;
    }
    let herd = herds::kept_by(world, &party);
    let grazing = herds::Grazing::from(world, &herd, camp);
    let outfit = tech::outfit(world, &world.tribe);
    let land = &world.land;
    let near = |c: usize| distance(world, camp, c) <= RANGE && journey(world, camp, c, outfit.boats) < UNREACHABLE;
    let ours = world.tribe.cells.iter().copied().filter(|&c| !world.tribe.groves.contains(&c));
    // Open ground next to their people's, or anywhere within reach if they look further afield.
    let afield = world.cfg.crowded_herds;
    let open = (0..land.len()).filter(|&c| land.is_free(c) && (afield || land.neighbours(c).iter().any(|&n| land.owner[n] == world.tribe.id)));
    let poor = |c: usize| land.fertility.tillage(c) < POOR && land.plots[c] == 0;
    let clear = |c: usize| taken.iter().all(|&t| distance(world, c, t) >= 1);
    let here = grazing.prospect(world, camp) * land.shelter(camp, outfit);
    let good = |c: usize| grazing.forecast(world, c, land.is_free(c)) * land.shelter(c, outfit);
    let spot = ours.chain(open).filter(|&c| near(c) && poor(c) && clear(c)).max_by(|&a, &b| good(a).total_cmp(&good(b)).then(b.cmp(&a)));
    let better = if afield { BETTER_GRASS_CROWDED } else { BETTER_GRASS };
    let Some(spot) = spot.filter(|&c| good(c) > better * here.max(0.0)) else { return };
    if world.land.owner[spot] != world.tribe.id {
        world.land.owner[spot] = world.tribe.id;
        world.tribe.cells.push(spot);
        world.stats.herders_claimed += 1;
    }
    for &id in &party {
        world.sim_mut(id).camp = spot;
    }
    taken.push(spot);
    world.stats.herders_parted += 1;
}

/// A family gets out of reach of someone in the tribe: to an existing camp far
/// enough away, or if it is large enough, to a new one on the best ground
/// there, but never to a sacred grove. Returns whether there was anywhere to go.
pub fn flee(world: &mut World, party: &[SimId], from: SimId) -> bool {
    let danger = world.sim(from).camp;
    if !world.cfg.camps || danger == NO_CAMP {
        return false;
    }
    let pitched: Vec<usize> = camps(world).iter().map(|c| c.0).collect();
    let spots = world.tribe.cells.iter().copied().filter(|&c| distance(world, c, danger) > REACH && !world.tribe.groves.contains(&c));
    let spots = spots.filter(|c| party.len() >= MIN_CAMP || pitched.contains(c));
    let outfit = tech::outfit(world, &world.tribe);
    let good = |c: usize| feeds(world, c) * world.land.shelter(c, outfit);
    let spots = spots.filter(|&c| journey(world, danger, c, outfit.boats) < UNREACHABLE);
    let Some(spot) = spots.max_by(|&a, &b| good(a).total_cmp(&good(b))) else { return false };
    for &id in party {
        world.sim_mut(id).camp = spot;
    }
    settle_members(world);
    true
}

/// Small camps join the nearest; in a good season, camps that fit on one
/// spot's ground may join up, unless there is a feud between them.
fn join(world: &mut World) {
    let together = gathered(world);
    let boats = tech::sails(world, &world.tribe);
    let mut all = camps(world);
    all.sort_by_key(|(_, m)| m.len());
    for i in 0..all.len() {
        let (camp, members) = (all[i].0, std::mem::take(&mut all[i].1));
        let adults = members.iter().filter(|&&id| world.sim(id).is_adult()).count();
        let nearest = all[i + 1..].iter().enumerate().map(|(k, (c, _))| (journey(world, camp, *c, boats), i + 1 + k)).min();
        let nearest = nearest.filter(|x| x.0 < UNREACHABLE).map(|x| x.1);
        let Some(k) = nearest else {
            all[i].1 = members;
            continue;
        };
        let (other, n) = (all[k].0, all[k].1.len());
        let room = urban::capacity_factor(world, other, urban::settled(world, other, &all[k].1));
        let fits = together
            && journey(world, camp, other, boats) <= RANGE
            && (members.len() + n) as f32 <= 0.8 * feeds(world, other) * room
            && !crate::violence::at_feud(world, &members, &all[k].1)
            && world.rng.gen_bool(JOIN_RATE);
        if adults >= MIN_CAMP && !fits {
            all[i].1 = members;
            continue;
        }
        for &id in &members {
            world.sim_mut(id).camp = other;
        }
        all[k].1.extend(members);
        world.stats.camp_joinings += 1;
    }
}

/// The active tribe's camps for the month: who camps together, and whether
/// each camp stays or moves.
pub fn camp_stage(world: &mut World) {
    if !world.cfg.camps || world.tribe.cells.is_empty() {
        return;
    }
    for &id in &world.tribe.members.clone() {
        world.sim_mut(id).moving = 0.0;
    }
    // Who lives beside each granary, before anyone goes anywhere.
    let were = if world.tribe.granaries.is_empty() { Vec::new() } else { camps(world) };
    if world.cfg.war_prep && world.tribe.outcast.is_none() {
        let kept = tech::mason_decay(world, &world.tribe.members);
        for c in world.tribe.cells.clone() {
            let fort = world.land.fort[c];
            // Only the walls of a town are stronger than a palisade, and they last.
            let decay = if fort > 1.0 { 0.5 * FORT_DECAY } else { FORT_DECAY };
            world.land.fort[c] = (fort - decay * kept).max(0.0);
        }
    }
    settle_members(world);
    join(world);
    if !gathered(world) {
        let all = camps(world);
        let taken: Vec<usize> = all.iter().map(|x| x.0).collect();
        for (camp, members) in all {
            part(world, camp, &members, &taken);
        }
        if world.cfg.herding_camps {
            let all = camps(world);
            let mut taken: Vec<usize> = all.iter().map(|x| x.0).collect();
            for (camp, members) in all {
                herders_part(world, camp, &members, &mut taken);
            }
        }
        settle_members(world);
    }
    let all = camps(world);
    let mut pitched: Vec<(usize, usize)> = all.iter().map(|x| (x.0, x.1.len())).collect();
    let country = Country::of(world);
    for (camp, members) in all {
        if let Some(to) = move_camp(world, &country, camp, &members, &pitched) {
            // Nobody pitches camp where others are.
            pitched.iter_mut().filter(|x| x.0 == camp).for_each(|x| x.0 = to);
            pitched.sort_unstable();
        }
    }
    if !were.is_empty() {
        granary::fetch(world, &were);
    }
}

/// Whether one camp stays where it is, and if not, where it goes. `pitched` are all the
/// camps of the tribe, and how many people are in each.
fn move_camp(world: &mut World, country: &Country, here: usize, members: &[SimId], pitched: &[(usize, usize)]) -> Option<usize> {
    if here == NO_CAMP {
        return None;
    }
    let others: Vec<(usize, usize)> = pitched.iter().copied().filter(|x| x.0 != here).collect();
    let outlook = Outlook::new(world, country, members, wild::efforts_by_source(world, members), wild::pressed(world, &others));
    let need: f32 = members.iter().map(|&id| food::need(world, id)).sum();
    let herd = herds::kept_by(world, members);
    let grazing = herds::Grazing::from(world, &herd, here);
    let prospect = |world: &World, c: usize| {
        // Animals are savings that don't spoil: their owners seek good pasture
        // however much else there is to eat.
        outlook.prospect(world, c).min(ENOUGH * need) + grazing.prospect(world, c)
    };
    let now = prospect(world, here);
    let (further, tents, wagons) = nomads::march(world);
    let (stored, room) = (put_by(world, members), room(world, members) + wagons * herds::packs(&herd));
    // Houses stay where they are.
    let lost = (stored - room - pits::could_leave(world, members)).max(0.0) + homes::worth(world, members, here);
    let mut best: Option<(usize, f32)> = None;
    let mut held_back = false;
    // People don't lightly leave homes, walls and drains.
    let better = BETTER * urban::attachment(world, here);
    let outfit = tech::outfit(world, &world.tribe);
    for &c in &world.tribe.cells {
        let steps = journey(world, here, c, outfit.boats);
        if c == here || steps > RANGE + further || world.tribe.groves.contains(&c) || others.iter().any(|o| o.0 == c) {
            continue;
        }
        let there = prospect(world, c) * world.land.shelter(c, outfit);
        // A hungry camp minds what lies on the ground there.
        let heap = salvage::pull(world, c, members, need * HORIZON);
        if there <= better * now && heap <= 0.0 {
            continue;
        }
        let gain = (there - now) * HORIZON + heap - tents * MOVE_TIME * steps as f32 * now.max(0.0) - lost;
        let wrench = ancestors::reluctance(world, need, here, c);
        held_back |= gain > 0.0 && gain <= wrench;
        let gain = gain - wrench - belief::reluctance(world, need, here, c);
        if gain > 0.0 && best.is_none_or(|(_, g)| gain > g) {
            best = Some((c, gain));
        }
    }
    let rich = (world.land.fertility[here] >= 1.0) as usize;
    let grown = outlook.crops(world, here);
    let kind = if grown > need / 2.0 {
        2
    } else if herds::meat(&herd) > need {
        3
    } else {
        (grown > 0.0) as usize
    };
    world.stats.camp_months[rich] += 1;
    world.stats.camp_kinds[kind].0 += 1;
    let Some((to, _)) = best else {
        world.stats.stayed_by_graves += held_back as u32;
        return None;
    };
    // A bad omen may keep them where they are for now.
    if let Some(head) = head_of(world, members)
        && crate::omens::stays(world, head)
    {
        return None;
    }
    world.stats.camp_moves[rich] += 1;
    world.stats.camp_kinds[kind].1 += 1;
    let moving = (tents * MOVE_TIME * journey(world, here, to, outfit.boats) as f32).min(0.6);
    let keep = if stored > room { room / stored } else { 1.0 };
    world.stats.left_behind += (stored - room).max(0.0) as f64;
    pits::leave(world, members, keep);
    for &id in members {
        let s = world.sim_mut(id);
        (s.camp, s.moving) = (to, moving);
        s.store *= keep;
        s.grain *= keep;
    }
    granary::move_along(world, here, to, keep);
    herds::move_along(world, &herd, here, to);
    Some(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// A small band holding a whole 4 x 4 land, camped in a corner.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config { capacity: 160.0, depletion: true, camps: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        w.tribe.cells = (0..16).collect();
        w.land.owner.fill(w.tribe.id);
        w.land.fertility.fill(1.0);
        w.tribe.camp = 0;
        let m = w.tribe.members.clone();
        (w, m)
    }

    #[test]
    fn an_orphan_goes_where_those_who_took_them_in_go() {
        for on in [false, true] {
            let (mut w, m) = world();
            w.cfg.orphans_follow = on;
            for &id in &m {
                let s = w.sim_mut(id);
                (s.camp, s.partner, s.patron, s.mother, s.father) = (0, None, None, None, None);
            }
            let (child, kind) = (m[0], m[1]);
            w.sim_mut(child).age = crate::sim::ages::BIRTH + 60;
            w.adopted.insert(child, kind);
            w.sim_mut(kind).camp = 1;
            settle_members(&mut w);
            assert_eq!(w.sim(kind).camp, 1);
            assert_eq!(w.sim(child).camp, on as usize);
        }
    }

    #[test]
    fn a_household_that_lives_by_its_herds_takes_them_up_into_the_hills() {
        use crate::land::{Land, Terrain};
        use rand::SeedableRng;
        for (on, claim) in [(false, false), (true, false), (true, true)] {
            let cfg = Config { capacity: 160.0, camps: true, husbandry: true, farming: true, herding_camps: on, ..Config::bare() };
            let mut w = World::new(cfg, 5);
            // Plains in the north, and hills to the south.
            let ground = (0..16).map(|c| if c < 8 { Terrain::Plains } else { Terrain::Hills }).collect();
            *w.land = Land::on(4, 160.0, ground, &mut rand_chacha::ChaCha8Rng::seed_from_u64(1));
            w.land.fertility.fill(1.0);
            w.land.fertility.enrich(herds::MARGINAL);
            // The plains are under the plough.
            let cleared = (0.9 * w.land.parcel_capacity / w.land.wild_per_plot()) as u32;
            (0..8).for_each(|c| w.land.plots[c] = cleared);
            w.activate(0);
            w.tribe.cells = (0..16).collect();
            w.land.owner.fill(w.tribe.id);
            let m = w.tribe.members.clone();
            for &id in &m {
                let s = w.sim_mut(id);
                s.camp = 0;
                if s.is_adult() {
                    s.fields = vec![crate::farm::Field { cell: 0, plots: 2, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: Some(0.8), titled: false, fallow: 0, sow_again: None, kind: Default::default() }];
                }
            }
            if claim {
                w.tribe.cells.truncate(8);
                w.land.owner[8..].fill(crate::land::NO_OWNER);
            }
            let mut taken = vec![0];
            let head = head_of(&w, &m).unwrap();
            let leader = *m.iter().find(|&&id| id != head && farm::household(&w, id).is_some_and(|h| !h.contains(&head))).unwrap();
            w.sim_mut(leader).herd[0] = 300.0;
            for _ in 0..200 {
                herders_part(&mut w, 0, &m, &mut taken);
                settle_members(&mut w);
                if w.sim(leader).camp != 0 {
                    break;
                }
            }
            let to = w.sim(leader).camp;
            assert_eq!(to != 0, on, "{to}");
            assert_eq!(w.stats.herders_parted > 0, on);
            assert_eq!(w.stats.herders_claimed > 0, claim);
            assert!(taken.contains(&to) && w.tribe.cells.contains(&to));
            assert_eq!(w.land.owner[to], w.tribe.id);
            if on {
                assert!(w.land.fertility.tillage(to) < POOR && distance(&w, 0, to) > 1, "{to}");
                assert_eq!(w.sim(head).camp, 0);
            }
        }
    }

    #[test]
    fn herders_looking_further_afield_take_open_ground_beyond_a_neighbours() {
        use crate::land::{Land, Terrain};
        use rand::SeedableRng;
        for on in [false, true] {
            let cfg = Config { capacity: 160.0, camps: true, husbandry: true, farming: true, herding_camps: true, crowded_herds: on, ..Config::bare() };
            let mut w = World::new(cfg, 5);
            // Ploughed plains in the north, and hills to the south past a neighbour's strip.
            let ground = (0..16).map(|c| if c < 8 { Terrain::Plains } else { Terrain::Hills }).collect();
            *w.land = Land::on(4, 160.0, ground, &mut rand_chacha::ChaCha8Rng::seed_from_u64(1));
            w.land.fertility.fill(1.0);
            w.land.fertility.enrich(herds::MARGINAL);
            let cleared = (0.9 * w.land.parcel_capacity / w.land.wild_per_plot()) as u32;
            (0..8).for_each(|c| w.land.plots[c] = cleared);
            w.activate(0);
            w.tribe.cells = (0..8).collect();
            w.land.owner[..8].fill(w.tribe.id);
            w.land.owner[8..12].fill(w.tribe.id + 1);
            w.land.owner[12..].fill(crate::land::NO_OWNER);
            let m = w.tribe.members.clone();
            for &id in &m {
                let s = w.sim_mut(id);
                s.camp = 0;
                if s.is_adult() {
                    s.fields = vec![crate::farm::Field { cell: 0, plots: 2, sown: None, growth: 0.0, seed: 0.8, density: 1.0, manure: 0.0, soil: Some(0.8), titled: false, fallow: 0, sow_again: None, kind: Default::default() }];
                }
            }
            let mut taken = vec![0];
            let head = head_of(&w, &m).unwrap();
            let leader = *m.iter().find(|&&id| id != head && farm::household(&w, id).is_some_and(|h| !h.contains(&head))).unwrap();
            w.sim_mut(leader).herd[0] = 300.0;
            for _ in 0..200 {
                herders_part(&mut w, 0, &m, &mut taken);
                settle_members(&mut w);
                if w.sim(leader).camp != 0 {
                    break;
                }
            }
            let to = w.sim(leader).camp;
            assert_eq!(to >= 12, on, "{to}");
            assert_eq!(w.stats.herders_claimed > 0, on);
            if on {
                assert_eq!(w.land.owner[to], w.tribe.id);
                assert!(w.tribe.cells.contains(&to) && distance(&w, 0, to) <= RANGE);
            }
        }
    }

    fn exhaust(w: &mut World, cells: impl Fn(usize) -> bool) {
        let wild = w.land.wild.as_mut().unwrap();
        for (c, stock) in wild.stock.iter_mut().enumerate() {
            if cells(c) {
                *stock = [0.03; wild::SOURCES];
            }
        }
    }

    fn move_on(w: &mut World, here: usize, members: &[SimId]) {
        let pitched: Vec<(usize, usize)> = camps(w).iter().map(|x| (x.0, x.1.len())).collect();
        let country = Country::of(w);
        move_camp(w, &country, here, members, &pitched);
    }

    #[test]
    fn nobody_flees_into_a_sacred_grove() {
        // Where some of a camp go to get away from someone in it.
        let fled = |groves: Vec<usize>| {
            let (mut w, m) = world();
            for &id in &m {
                let s = w.sim_mut(id);
                (s.camp, s.age, s.partner) = (0, 300, None);
            }
            w.tribe.groves = groves;
            let went = flee(&mut w, &m[1..=MIN_CAMP], m[0]);
            (went, w.sim(m[1]).camp)
        };
        let (went, usual) = fled(vec![]);
        assert!(went && usual != 0);
        let (went, other) = fled(vec![usual]);
        assert!(went && other != 0 && other != usual, "{usual} then {other}");
        assert_eq!(fled((1..16).collect()), (false, 0), "there is nowhere else");
    }

    #[test]
    fn nobody_follows_a_tie_over_water_without_boats() {
        let (mut w, m) = world();
        let mut map = crate::terrain::tests::strait();
        map[0] = crate::land::Terrain::Plains;
        crate::terrain::tests::lay(&mut w, map);
        // Land on both sides of the strait; one man and his household on each.
        w.tribe.cells = vec![1, 5, 6];
        w.tribe.chief = Some(m[0]);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.camp, s.age, s.partner, s.patron, s.mother, s.father, s.knows) = (1, 300, None, None, None, None, 0);
        }
        let (away, wife, child) = (m[1], m[2], m[3]);
        // Their camps are on ground the tribe no longer holds, or far from their ties.
        for id in [away, child] {
            (w.sim_mut(id).camp, w.sim_mut(id).patron) = (7, Some(m[0]));
        }
        w.sim_mut(wife).camp = 5;
        w.sim_mut(wife).partner = Some(m[0]);
        let female = m.iter().copied().find(|&id| w.sim(id).is_female() && ![m[0], away, wife, child].contains(&id));
        let mother = female.expect("a woman among them");
        (w.sim_mut(child).age, w.sim_mut(child).mother) = (24, Some(mother));
        settle_members(&mut w);
        assert!([5, 6].contains(&w.sim(away).camp), "{}", w.sim(away).camp);
        assert_eq!(w.sim(wife).camp, 5);
        assert_eq!(w.sim(child).camp, 1, "a child goes with its mother");
    }

    #[test]
    fn far_parcels_cost_walking() {
        let (mut w, _) = world();
        w.tribe.camp = 0;
        assert_eq!((pull(&w, 0, 0, wild::PLANTS), field_walk(&w, 2)), (1.0, 1.0));
        assert!(pull(&w, 0, 1, wild::PLANTS) < pull(&w, 0, 1, wild::BIG) && field_walk(&w, 15) < 1.0);
        assert_eq!(pull(&w, 0, 15, wild::BIG), 0.0, "too far for a day");
        assert!(time_left(&w, 5) > 0.95, "evenly good ground costs nothing extra");
        exhaust(&mut w, |c| c == 5);
        assert!(time_left(&w, 5) < 0.9, "worn out ground at the camp does");
    }

    #[test]
    fn a_camp_expects_food_from_the_ground_in_reach_less_what_others_take() {
        let (mut w, m) = world();
        let efforts = wild::efforts_by_source(&w, &m);
        let at = |w: &World, c: usize, others: &[(usize, usize)]| Outlook::new(w, &Country::of(w), &m, efforts, wild::pressed(w, others)).prospect(w, c);
        assert!(at(&w, 5, &[]) > at(&w, 0, &[]), "a corner has less around it");
        assert!(at(&w, 5, &[]) > at(&w, 5, &[(6, 20)]), "neighbours take their share");
        let before = at(&w, 0, &[]);
        exhaust(&mut w, |c| c == 15);
        assert!((at(&w, 0, &[]) / before - 1.0).abs() < 0.01, "land out of reach doesn't matter");
    }

    #[test]
    fn foragers_strip_the_ground_and_move_on_and_fields_hold_them() {
        let moves = |plots: u32| {
            let (mut w, m) = world();
            pitch(&mut w, 5);
            w.land.parcel_capacity = 2.0;
            if plots > 0 {
                let field = crate::farm::Field { cell: 5, plots, sown: Some(1), growth: 0.0, seed: 1.2, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
                w.sim_mut(m[0]).fields = vec![field];
            }
            let mut moves = 0;
            for month in 0..24 {
                w.month = month;
                let here = band_camp(&w);
                move_on(&mut w, here, &m);
                moves += (band_camp(&w) != here) as u32;
                wild::harvest(&mut w, &m, &vec![1.0; m.len()], &mut vec![Default::default(); m.len()]);
                wild::regrow(&mut w.land);
            }
            moves
        };
        let (foragers, farmers) = (moves(0), moves(100));
        assert!((3..=18).contains(&foragers), "foragers moved {foragers} times in two years");
        assert_eq!(farmers, 0);
    }

    /// Everyone in the band camped on one parcel.
    fn pitch(w: &mut World, camp: usize) {
        for id in w.tribe.members.clone() {
            w.sim_mut(id).camp = camp;
        }
    }

    fn band_camp(w: &World) -> usize {
        w.sim(w.tribe.members[0]).camp
    }

    #[test]
    fn a_camp_stays_on_rich_land_and_leaves_worn_out_land() {
        let (mut w, m) = world();
        pitch(&mut w, 5);
        for _ in 0..24 {
            move_on(&mut w, 5, &m);
        }
        assert_eq!(band_camp(&w), 5, "there is plenty to eat");
        w.land.parcel_capacity = 2.0;
        exhaust(&mut w, |c| c % 4 < 2);
        move_on(&mut w, 5, &m);
        assert!(band_camp(&w) % 4 >= 2 && w.sim(m[0]).moving > 0.0, "to fresh land, {}", band_camp(&w));
    }

    #[test]
    fn people_are_slow_to_leave_their_dead() {
        let after = |honour: f32, graves: &[usize], left: f32| {
            let (mut w, m) = world();
            w.cfg.ancestors = true;
            w.tribe.customs[crate::culture::ANCESTORS] = honour;
            pitch(&mut w, 5);
            w.land.parcel_capacity = 2.0;
            let wild = w.land.wild.as_mut().unwrap();
            for c in (0..16).filter(|c| c % 4 < 2) {
                wild.stock[c] = wild.stock[c].map(|x| x * left);
            }
            for &c in graves {
                w.land.roots[c].push(ancestors::Roots { tribe: w.tribe.id, dead: 200.0 });
            }
            move_on(&mut w, 5, &m);
            (band_camp(&w), w.stats.stayed_by_graves)
        };
        assert_ne!(after(1.0, &[], 0.08).0, 5, "without graves they go where the food is");
        assert_eq!(after(1.0, &[5], 0.08), (5, 1), "with them they stay, though it costs them food");
        assert_ne!(after(0.0, &[5], 0.08).0, 5, "graves nobody honours hold nobody");
        assert_ne!(after(1.0, &(0..16).collect::<Vec<_>>(), 0.08).0, 5, "nor do they if there are graves everywhere");
    }

    #[test]
    fn a_camp_follows_the_grass_for_its_herds() {
        let after = |grazed: f32, herd: f32| {
            let (mut w, m) = world();
            pitch(&mut w, 5);
            w.land.parcel_capacity = 2.0;
            w.sim_mut(m[0]).herd = [herd, 0.0, 0.0];
            for c in (0..16).filter(|c| c % 4 < 2) {
                w.land.grazed[c] = grazed;
            }
            move_on(&mut w, 5, &m);
            (band_camp(&w), w.sim(m[0]).herd[0], w.stats.camp_kinds[3].1)
        };
        assert_eq!(after(2.0, 0.0).0, 5, "nothing to gain without animals");
        assert_eq!(after(0.0, 200.0).0, 5, "nor while there is grass");
        let (camp, herd, moves) = after(2.0, 200.0);
        assert!(camp != 5 && moves == 1, "to fresh pasture");
        assert_eq!(herd, 200.0, "animals walk along");
    }

    #[test]
    fn a_herd_carries_stores_on_the_move() {
        let kept = |herd: f32| {
            let (mut w, m) = world();
            pitch(&mut w, 5);
            w.land.parcel_capacity = 2.0;
            exhaust(&mut w, |c| c % 4 < 2);
            w.sim_mut(m[0]).herd = [herd, 0.0, 0.0];
            let carried = room(&w, &m);
            w.sim_mut(m[0]).grain = carried + 5.0;
            move_on(&mut w, 5, &m);
            assert_ne!(band_camp(&w), 5);
            w.sim(m[0]).grain - carried
        };
        assert!(kept(0.0) < 0.1);
        assert!((kept(30.0) - 3.0).abs() < 0.1);
    }

    #[test]
    fn stores_that_cannot_be_carried_keep_a_camp_and_are_lost_on_the_way() {
        let (mut w, m) = world();
        w.land.parcel_capacity = 2.0;
        exhaust(&mut w, |c| c % 4 < 2);
        pitch(&mut w, 0);
        w.sim_mut(m[0]).grain = 10_000.0;
        move_on(&mut w, 0, &m);
        assert_eq!(band_camp(&w), 0, "too much to leave behind");
        w.sim_mut(m[0]).grain = room(&w, &m) + 1.0;
        move_on(&mut w, 0, &m);
        assert!(band_camp(&w) != 0 && w.sim(m[0]).grain <= room(&w, &m) + 1e-3 && w.stats.left_behind > 0.9);
    }

    #[test]
    fn fields_hold_a_camp_nearby() {
        let (mut w, m) = world();
        exhaust(&mut w, |_| true);
        let field = crate::farm::Field { cell: 0, plots: 60, sown: Some(1), growth: 0.0, seed: 1.2, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() };
        w.sim_mut(m[0]).fields = vec![field];
        let efforts = wild::efforts_by_source(&w, &m);
        let alone = vec![[0.0; wild::SOURCES]; 16];
        let country = Country::of(&w);
        let outlook = Outlook::new(&w, &country, &m, efforts, alone);
        assert!(outlook.prospect(&w, 0) > outlook.prospect(&w, 15));
    }

    #[test]
    fn camp_palisades_weather_away_and_need_war_prep() {
        let (mut w, _m) = world();
        w.cfg.war_prep = true;
        w.land.fort[5] = 0.5;
        camp_stage(&mut w);
        assert!((w.land.fort[5] - (0.5 - FORT_DECAY)).abs() < 1e-5);
        assert!((fort(&w, 5) - w.land.fort[5]).abs() < 1e-5);
        w.cfg.war_prep = false;
        assert_eq!(fort(&w, 5), 0.0);
    }

    #[test]
    fn a_crowded_camp_splits_and_a_tiny_one_joins_up() {
        let (mut w, m) = world();
        w.land.parcel_capacity = 1.0;
        let adults: Vec<SimId> = m.iter().copied().filter(|&id| w.sim(id).is_adult()).collect();
        for &id in &adults {
            (w.sim_mut(id).partner, w.sim_mut(id).patron) = (None, None);
        }
        // One lieutenant with followers of their own.
        let (head, second) = (adults[0], adults[1]);
        for (i, &id) in adults.iter().enumerate().skip(1) {
            w.sim_mut(id).patron = Some(if i > 1 && i < 6 { second } else { head });
        }
        pitch(&mut w, 0);
        for _ in 0..100 {
            if w.stats.camp_partings == 0 {
                let all = camps(&w)[0].1.clone();
                part(&mut w, 0, &all, &[0]);
            }
        }
        let gone = w.sim(second).camp;
        assert!(gone != 0 && w.sim(adults[2]).camp == gone && w.sim(head).camp == 0);
        assert_eq!(w.sim(second).patron, Some(head), "they keep their patron");
        assert_eq!(leader_of(&w, adults[2]), second, "and share with their own camp");
        // Left alone, one person can't keep a camp.
        for &id in &adults {
            w.sim_mut(id).camp = if id == adults[7] { 15 } else { 0 };
        }
        join(&mut w);
        assert_eq!(w.sim(adults[7]).camp, 0);
    }

    /// Worn out ground around a camp whose people have nothing but this much in their granary.
    fn granary_at(here: usize, food: f32) -> (World, Vec<SimId>) {
        let (mut w, m) = world();
        w.cfg.household_stores = true;
        w.land.parcel_capacity = 2.0;
        pitch(&mut w, here);
        for &id in &m {
            (w.sim_mut(id).store, w.sim_mut(id).grain) = (0.0, 0.0);
        }
        w.tribe.granaries.insert(here, granary::Granary { keeper: m[0], food, by_need: true });
        (w, m)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_camp_takes_what_it_can_from_its_granary() {
        let (mut w, m) = granary_at(0, 10_000.0);
        exhaust(&mut w, |c| c % 4 < 2);
        assert_eq!((put_by(&w, &m), overloaded(&w, &m)), (10_000.0, 1.0));
        move_on(&mut w, 0, &m);
        assert_eq!(band_camp(&w), 0, "too much to leave behind");
        let had = room(&w, &m) + 1.0;
        w.tribe.granaries.get_mut(&0).unwrap().food = had;
        move_on(&mut w, 0, &m);
        let to = band_camp(&w);
        assert!(to != 0 && !w.tribe.granaries.contains_key(&0));
        let carried = f64::from(w.tribe.granaries[&to].food);
        assert!(close(carried, f64::from(room(&w, &m))) && close(carried + w.stats.left_behind, f64::from(had)), "{carried} of {had}");
        assert!(close(w.stats.household.left, 1.0) && w.stats.household.rot == 0.0);
    }

    #[test]
    fn a_camp_that_joins_another_fetches_its_common_food() {
        for much in [2.0, 10_000.0] {
            let (mut w, m) = granary_at(5, 3.0);
            let away: Vec<SimId> = m.iter().copied().filter(|&id| w.sim(id).is_adult()).take(2).collect();
            for &id in &away {
                w.sim_mut(id).camp = 15;
            }
            w.tribe.granaries.insert(15, granary::Granary { keeper: away[0], food: much, by_need: true });
            let were = camps(&w);
            pitch(&mut w, 5);
            let hands = free_hands(&w, &away);
            granary::fetch(&mut w, &were);
            assert_eq!(w.tribe.granaries.keys().copied().collect::<Vec<_>>(), [5]);
            let carried = much.min(hands);
            assert!(close(f64::from(w.tribe.granaries[&5].food), f64::from(3.0 + carried)));
            assert!(close(w.stats.left_behind, f64::from(much - carried)));
        }
    }

    #[test]
    fn the_month_leaves_no_granary_where_nobody_lives() {
        let (mut w, m) = granary_at(5, 1.0);
        // Those who lived by this one are gone, and so is its keeper.
        w.tribe.granaries.insert(15, granary::Granary { keeper: m[1], food: 4.0, by_need: true });
        w.sim_mut(m[1]).alive = false;
        camp_stage(&mut w);
        let pitched: Vec<usize> = camps(&w).iter().map(|c| c.0).collect();
        assert!(w.tribe.granaries.keys().all(|c| pitched.contains(c)));
        let kept: f64 = w.tribe.granaries.values().map(|g| f64::from(g.food)).sum();
        assert!(close(kept + w.stats.left_behind, 5.0) && w.stats.left_behind >= 4.0);
    }

    #[test]
    fn a_hungry_camp_moves_toward_food_left_on_the_ground() {
        let went = |switch: bool| {
            let (mut w, m) = granary_at(0, 0.0);
            (w.cfg.abandoned_granaries, w.land.parcel_capacity) = (true, 75.0);
            for &id in &m {
                w.sim_mut(id).starvation = 1.0;
            }
            salvage::leave(&mut w, 0, 2, 500.0);
            w.cfg.abandoned_granaries = switch;
            move_on(&mut w, 0, &m);
            band_camp(&w)
        };
        assert_eq!((went(true), went(false)), (2, 0));
    }
}
