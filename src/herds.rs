//! Herding: households keep goats and sheep, or cattle, for milk and meat.
//!
//! The first animals are caught wild and tamed; after that most herds start
//! from a few head given by someone who has them. A herd belongs to its
//! household and goes where it camps, grazing the land around. What it eats,
//! wild herds and gatherers don't get, so herding pays most where the land is
//! poor in food people can eat. Animals breed as long as there is pasture to
//! spare and starve when there isn't, as in a drought.
//!
//! Nobody is told to herd: a household weighs the milk and meat a month of
//! herding brings against what that month brings in foraging. It lives off the
//! milk and the yearly increase and, when hungry, the herd itself. Animals also
//! dung its fields, and sheep give wool to weave.
//!
//! Grass wears down where herds stay and takes a year or so to come back, and
//! poor ground dries out in the lean season while rich ground stays green.
//! Animals walk, so a camp can take any number along to better pasture. So can thieves and raiders, who drive them off.

use crate::bondage;
use crate::maths::Maths;
use crate::skills;
use crate::camp;
use crate::diet;
use crate::farm;
use crate::food;
use crate::genes::digests_milk;
use crate::land::Land;
use crate::marriage;
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::tech::{self, Tech};
use crate::wild;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

pub const SPECIES: usize = 2;
/// The kind that can draw a plow.
pub const CATTLE: usize = 1;
pub const NAMES: [&str; SPECIES] = ["goats and sheep", "cattle"];
/// Head of each kind a household keeps. Fractions stand for young animals.
pub type Herd = [f32; SPECIES];

/// What sets one kind of animal apart from another.
struct Kind {
    /// Food in one animal: months an adult could live on it.
    meat: f32,
    /// Food in the milk a herd gives each month, per animal in it, with all the
    /// pasture it could want: about half are females, and their young come first.
    milk: f32,
    /// Monthly growth of a herd with all the pasture it could want.
    growth: f32,
    /// Pasture one animal takes, next to a goat.
    feed: f32,
    /// How much good soil matters to its pasture: yield goes by fertility to this power.
    soil: f32,
    /// Share of an adult's month one animal takes to look after and milk.
    labour: f32,
    /// Share of each wild source lost where its herds graze all there is.
    crowds: [f32; wild::SOURCES],
    /// Wool in garments from an animal each month: early sheep had little, and goats less.
    wool: f32,
    /// Food an animal can carry when camp moves, on average over the herd.
    pack: f32,
    /// Animals caught to start a herd, or given to someone starting one.
    start: f32,
}

const KINDS: [Kind; SPECIES] = [
    Kind { meat: 0.5, milk: 0.016, growth: 0.03, feed: 1.0, soil: 0.3, labour: 0.007, crowds: [0.4, 0.1, 0.3], wool: 0.004, pack: 0.1, start: 8.0 },
    Kind { meat: 4.0, milk: 0.06, growth: 0.018, feed: 6.0, soil: 1.0, labour: 0.028, crowds: [0.8, 0.1, 0.1], wool: 0.0, pack: 1.0, start: 3.0 },
];

/// Pasture, in goats, that must pass through animals penned on a plot at night to dung it well.
const DUNG: f32 = 20.0;
/// Share of stored wool lost each month to moths and rot.
const MOTHS: f32 = 0.02;

/// Food fresh milk has over the same milk made into cheese or yoghurt, which
/// loses its sugar. Milk is counted as cheese, which everyone can live on.
const FRESH: f32 = 0.4;
/// Age up to which every child digests milk; `Kind::milk` allows for that.
const WEANED: u32 = ages::BIRTH + 60;

/// Goats an average parcel's pasture could feed, per person its wild food feeds.
const PASTURE: f32 = 90.0;
/// Steps from camp that herds are taken to graze.
const GRAZE_REACH: usize = 1;
/// Monthly regrowth of worn grass, as a share of what is missing, and the share
/// of it worn off by herds that eat all there is.
const REGROWTH: f32 = 0.1;
const WEAR: f32 = 0.1;
/// Share of a herd lost each month for every herd's worth of pasture it is short of.
const STARVE: f32 = 0.1;
/// Share of an untended herd that strays or is killed by wolves each month.
const STRAY: f32 = 0.05;
/// How well a herd is looked after by people who inherited it without knowing how.
const UNSKILLED: f32 = 0.8;
/// Most of a month anyone spends herding, and herding and farming together.
const MAX_HERD_TIME: f32 = 0.5;
const MAX_AWAY: f32 = 0.9;
/// Herding must beat foraging by this much per hour of work to be worth starting.
const WORTHWHILE: f32 = 1.1;
/// Months over which a household eats up what it has beyond the herd it wants.
const CULL: f32 = 12.0;
/// Food debt from which a household eats its breeding stock.
const EAT_STOCK: f32 = 1.0;
/// Monthly chance that a household that could gain by it tries to catch and
/// tame wild animals where they are plentiful, and that it asks for some.
const TAME_RATE: f64 = 0.04;
const ASK_RATE: f64 = 0.08;
/// A herd this many times as large as one just started needs no adding to, and
/// has some to give away.
const SMALL: f32 = 4.0;
/// Share of a parent's herd that goes to a child setting up house, at most.
const PORTION: f32 = 0.25;
/// Monthly chance someone living with a herd picks up how it is kept.
const HERD_LEARN: f64 = 0.03;
/// Months over which a camp weighs the grass at one spot against another.
const AHEAD: u32 = 6;
/// Most animals someone drives off from their own people, next to a herd just started.
const DRIVEN: f32 = 0.5;
/// Meat on the animals one raider can drive home.
const DRIVE: f32 = 5.0;

pub fn has_any(herd: &Herd) -> bool {
    herd.iter().any(|&n| n > 0.0)
}

/// Food a herd would make if it were all slaughtered.
pub fn meat(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.meat).sum()
}

/// Food a herd can carry on the move.
pub fn packs(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.pack).sum()
}

/// Plots a herd's dung keeps rich.
pub fn dungs(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.feed).sum::<f32>() / DUNG
}

/// Pasture for a kind of animal on a parcel in an average month of this year's
/// weather, as worn as it is: cleared land gives none.
fn pasture(land: &Land, c: usize, k: usize) -> f32 {
    let open = 1.0 - land.plots[c] as f32 * farm::WILD_PER_PLOT / land.parcel_capacity;
    PASTURE * land.parcel_capacity * land.fertility[c].to_the(KINDS[k].soil) * land.weather[c] * land.grass[c] * open.max(0.0)
}

/// The parcels a herd grazes from a camp: not those sacred to its owners.
fn range(land: &Land, tribe: &Tribe, camp: usize, camps: bool) -> Vec<usize> {
    let side = land.side;
    let steps = |c: usize| (c % side).abs_diff(camp % side) + (c / side).abs_diff(camp / side);
    let open = tribe.cells.iter().copied().filter(|c| !tribe.groves.contains(c));
    open.filter(|&c| !camps || camp == camp::NO_CAMP || steps(c) <= GRAZE_REACH).collect()
}

/// Work out afresh how much of each parcel's pasture herds take, and what that
/// costs the grass and wild food there.
pub fn survey(world: &mut World) {
    if !world.cfg.husbandry {
        return;
    }
    world.land.grazed.fill(0.0);
    world.land.crowded_out.fill([0.0; wild::SOURCES]);
    for tribe in &world.tribes {
        let mut by_camp: std::collections::BTreeMap<usize, Herd> = Default::default();
        for &id in &tribe.members {
            let s = &world.sims[id as usize];
            if s.alive && has_any(&s.herd) {
                let sum = by_camp.entry(s.camp).or_default();
                (0..SPECIES).for_each(|k| sum[k] += s.herd[k]);
            }
        }
        for (camp, herd) in by_camp {
            let cells = range(&world.land, tribe, camp, world.cfg.camps);
            for (k, kind) in KINDS.iter().enumerate() {
                let supply: f32 = cells.iter().map(|&c| pasture(&world.land, c, k)).sum();
                if herd[k] <= 0.0 || supply <= 0.0 {
                    continue;
                }
                // Herds spread out to where the grass is, so all of it is eaten alike.
                let share = herd[k] * kind.feed / supply;
                for &c in &cells {
                    world.land.grazed[c] += share;
                    let lost = &mut world.land.crowded_out[c];
                    (0..wild::SOURCES).for_each(|s| lost[s] = (lost[s] + share * kind.crowds[s]).min(0.9));
                }
            }
        }
    }
    for c in 0..world.land.len() {
        let g = world.land.grass[c];
        let worn = WEAR * world.land.grazed[c].min(1.0) * g;
        world.land.grass[c] = (g + REGROWTH * (1.0 - g) - worn).clamp(0.0, 1.0);
    }
}

/// The animals of everyone in a camp.
pub fn kept_by(world: &World, members: &[SimId]) -> Herd {
    std::array::from_fn(|k| members.iter().map(|&id| world.sim(id).herd[k]).sum())
}

/// What a kind of a camp's animals takes of the pasture around it, as a share.
fn taken(world: &World, herd: &Herd, camp: usize, k: usize) -> (Vec<usize>, f32) {
    let cells = range(&world.land, &world.tribe, camp, world.cfg.camps);
    let supply: f32 = cells.iter().map(|&c| pasture(&world.land, c, k)).sum();
    let share = if supply > 0.0 { herd[k] * KINDS[k].feed / supply } else { 0.0 };
    (cells, share)
}

/// Food a camp's herds would bring in a month, over the months ahead, if it moved from one parcel to
/// another, less what it would lose in animals short of pasture.
pub fn prospect(world: &World, herd: &Herd, here: usize, there: usize) -> f32 {
    let mut food = 0.0;
    for k in (0..SPECIES).filter(|&k| herd[k] > 0.0) {
        // Their own grazing goes with them; that of others stays.
        let own: Vec<_> = (0..SPECIES).filter(|&j| herd[j] > 0.0).map(|j| taken(world, herd, here, j)).collect();
        let (mut eaten, mut supply) = (0.0, 0.0);
        for c in range(&world.land, &world.tribe, there, world.cfg.camps) {
            let grass = pasture(&world.land, c, k);
            let mine: f32 = own.iter().filter(|(cells, _)| cells.contains(&c)).map(|o| o.1).sum();
            supply += grass * (0..AHEAD).map(|m| world.land.grass_season(c, world.month + m)).sum::<f32>() / AHEAD as f32;
            eaten += (world.land.grazed[c] - mine).max(0.0) * grass;
        }
        let grass: f32 = range(&world.land, &world.tribe, there, world.cfg.camps).iter().map(|&c| pasture(&world.land, c, k)).sum();
        let brought: f32 = (0..SPECIES).map(|j| taken(world, herd, there, j).1).sum::<f32>() * grass;
        let pressure = if supply > 0.0 { (eaten + brought) / supply } else { 10.0 };
        food += herd[k] * (growth(k, pressure) * KINDS[k].meat + milk(k, pressure));
    }
    food
}

/// A camp has moved: its herds graze around the new spot from now on.
pub fn move_along(world: &mut World, herd: &Herd, from: usize, to: usize) {
    for k in (0..SPECIES).filter(|&k| herd[k] > 0.0) {
        let (left, reached) = (taken(world, herd, from, k), taken(world, herd, to, k));
        for c in left.0 {
            world.land.grazed[c] = (world.land.grazed[c] - left.1).max(0.0);
        }
        for c in reached.0 {
            world.land.grazed[c] += reached.1;
        }
    }
}

/// Milk an animal gives in a month at this pressure on its pasture: the first
/// thing to go when it eats too little.
fn milk(k: usize, pressure: f32) -> f32 {
    KINDS[k].milk * (1.0 - pressure).max(0.0)
}

/// Food an animal brings in a month, in milk and in the increase of the herd.
fn yields(k: usize, pressure: f32) -> f32 {
    growth(k, pressure).max(0.0) * KINDS[k].meat + milk(k, pressure)
}

/// People the milk and increase of the herds on a parcel feed, in an average month.
pub fn feeds(land: &Land, c: usize) -> f32 {
    // Close enough for either kind: next to its pasture, each brings in much the same.
    let eaten = land.grazed[c].min(1.0);
    if eaten <= 0.0 {
        return 0.0;
    }
    let goats = eaten * pasture(land, c, 0);
    goats * yields(0, eaten) / food::FOOD_PER_CAPACITY
}

/// How much of the pasture around someone's camp is eaten, by any herds, in an
/// average month.
fn pressure(world: &World, camp: usize, k: usize) -> f32 {
    pressure_with(world, camp, k, |_| 1.0)
}

/// The same with this month's grass.
fn pressure_now(world: &World, camp: usize, k: usize) -> f32 {
    pressure_with(world, camp, k, |c| world.land.grass_season(c, world.month))
}

fn pressure_with(world: &World, camp: usize, k: usize, season: impl Fn(usize) -> f32) -> f32 {
    let land = &world.land;
    let (mut eaten, mut supply) = (0.0, 0.0);
    for c in range(land, &world.tribe, camp, world.cfg.camps) {
        let grass = pasture(land, c, k);
        supply += grass * season(c);
        eaten += land.grazed[c] * grass;
    }
    if supply > 0.0 { eaten / supply } else { 10.0 }
}

/// Monthly change of a herd as a share of it, at this pressure on its pasture.
fn growth(k: usize, pressure: f32) -> f32 {
    if pressure <= 1.0 { KINDS[k].growth * (1.0 - pressure) } else { -(STARVE * (pressure - 1.0)).min(0.5) }
}

/// What a month of herding brings, next to a month of foraging: above 1, it pays.
fn payoff(world: &World, adults: &[SimId], k: usize, pressure: f32) -> f32 {
    let foraging = adults.iter().map(|&a| world.sim(a).brought).sum::<f32>() / adults.len() as f32;
    yields_them(world, adults, k, pressure) / KINDS[k].labour / foraging.max(0.05) * diet::next_to_foraging(world, adults, diet::HERDS)
}

/// Share of a household's food that goes to people past weaning who can drink
/// milk fresh.
fn drinkers(world: &World, family: &[SimId]) -> f32 {
    if !world.cfg.lactase {
        return 0.0;
    }
    let (mut all, mut can) = (0.0, 0.0);
    for &id in family {
        let (s, need) = (world.sim(id), food::need(world, id));
        all += need;
        if s.age >= WEANED && digests_milk(s.lactase) {
            can += need;
        }
    }
    can / f32::max(all, 1e-6)
}

/// What an animal yields a household, which counts on the milk it can drink fresh.
fn yields_them(world: &World, adults: &[SimId], k: usize, pressure: f32) -> f32 {
    let family: Vec<SimId> = adults.iter().copied().chain(farm::young(world, adults[0])).collect();
    (yields(k, pressure) + FRESH * drinkers(world, &family) * milk(k, pressure)) * skills::prospects(world, adults, skills::HERDING)
}

/// Whether someone, or a parent they live with, or their spouse keeps animals.
pub fn lives_with_herd(world: &World, s: &Sim) -> bool {
    let keeps = |id: SimId| world.sim(id).alive && has_any(&world.sim(id).herd);
    let parents = [s.mother, s.father].into_iter().flatten().filter(|_| !s.is_adult());
    has_any(&s.herd) || s.partner.is_some_and(keeps) || parents.into_iter().any(keeps)
}

fn knows_how(world: &World, adults: &[SimId]) -> bool {
    adults.iter().any(|&a| tech::knows(world.sim(a).knows, Tech::Husbandry))
}

/// Animals of a kind a household would like to have: as many as it can tend,
/// or as it takes to live off them, fewer the less it pays.
fn wanted(world: &World, adults: &[SimId], k: usize, pressure: f32) -> f32 {
    // Those the household holds herd too, and eat of it.
    let workers = bondage::workers(world, adults[0]);
    let hands: f32 = adults.iter().chain(&workers).map(|&a| world.sim(a).labour * (1.0 - world.sim(a).service)).sum();
    let need = farm::yearly_need(world, adults) + farm::yearly_keep(world, adults[0]);
    let tended = hands * MAX_HERD_TIME / KINDS[k].labour;
    let fed = need / 12.0 / yields_them(world, adults, k, 0.5);
    let keen = (2.0 * payoff(world, adults, k, pressure) - 1.0).clamp(0.0, 1.0);
    tended.min(fed) * keen
}

/// A month of herding in the active tribe: herds breed or starve, and
/// households without one may start. Runs after the farm work and before the
/// food stage, so time with the herd is time not spent foraging.
pub fn herd_stage(world: &mut World) {
    if !world.cfg.husbandry {
        return;
    }
    let members = world.tribe.members.clone();
    let mut keepers = Vec::new();
    for &id in &members {
        world.sim_mut(id).herding = 0.0;
        if world.sim(id).alive && has_any(&world.sim(id).herd) {
            keepers.push(id);
        }
    }
    let known = members.iter().any(|&id| world.sim(id).alive && tech::knows(world.sim(id).knows, Tech::Husbandry));
    if !known && keepers.is_empty() {
        return;
    }
    for &id in &members {
        let Some(adults) = farm::household(world, id) else { continue };
        // A wife's animals join her husband's.
        for &p in &adults[1..] {
            let herd = std::mem::take(&mut world.sim_mut(p).herd);
            let wool = std::mem::take(&mut world.sim_mut(p).wool);
            join(world.sim_mut(id), &herd);
            world.sim_mut(id).wool += wool;
        }
        if has_any(&world.sim(id).herd) {
            tend(world, &adults);
        }
        if (0..SPECIES).all(|k| world.sim(id).herd[k] < SMALL * KINDS[k].start) {
            start(world, &adults, &keepers);
        }
    }
    // Nobody looks after the animals of someone held captive.
    for id in keepers {
        if world.sim(id).is_bound(world.month) {
            world.sim_mut(id).herd.iter_mut().for_each(|n| *n *= 1.0 - STRAY);
        }
    }
}

pub(crate) fn join(s: &mut Sim, herd: &Herd) {
    (0..SPECIES).for_each(|k| s.herd[k] += herd[k]);
}

/// Time a herd asks for, in adult months.
fn asks(herd: &Herd) -> f32 {
    herd.iter().zip(&KINDS).map(|(n, k)| n * k.labour).sum()
}

/// How well a household looks after its herd in the time it gives it, 1 for
/// well by people of usual experience.
fn care(world: &World, adults: &[SimId]) -> f32 {
    let hours: Vec<(SimId, f32)> = bondage::with_workers(world, adults).iter().map(|&a| (a, world.sim(a).spare_time() * world.sim(a).herding)).collect();
    let given: f32 = hours.iter().map(|h| h.1).sum();
    let skill = if knows_how(world, adults) { 1.0 } else { UNSKILLED } * skills::together(world, &hours, skills::HERDING);
    (given / asks(&world.sim(adults[0]).herd).max(1e-6)).min(1.0) * skill
}

/// Look after a household's herd for a month: it takes time, and the animals
/// breed or starve by how much pasture is left this season.
fn tend(world: &mut World, adults: &[SimId]) {
    let head = adults[0];
    let herd = world.sim(head).herd;
    // Those the household holds are sent out with the animals first.
    let workers = bondage::workers(world, head);
    let mut asked = asks(&herd);
    let held: f32 = workers.iter().map(|&a| world.sim(a).home_time()).sum();
    let sent = (asked / held.max(0.01)).min(MAX_HERD_TIME);
    for &a in &workers {
        let s = world.sim_mut(a);
        s.herding = sent.min(MAX_AWAY - s.farming).max(0.0) * (1.0 - s.service);
        asked -= s.herding * s.spare_time();
    }
    let hands: f32 = adults.iter().map(|&a| world.sim(a).home_time()).sum();
    let farming = adults.iter().map(|&a| world.sim(a).farming).fold(0.0, f32::max);
    let time = (asked.max(0.0) / hands.max(0.01)).min(MAX_HERD_TIME).min(MAX_AWAY - farming);
    let shares = skills::shares(world, adults, skills::HERDING);
    for (&a, share) in adults.iter().zip(shares) {
        let s = world.sim_mut(a);
        s.herding = (time * share).min(MAX_HERD_TIME).min(MAX_AWAY - s.farming) * (1.0 - s.service);
    }
    let care = care(world, adults);
    let camp = world.sim(head).camp;
    for k in 0..SPECIES {
        if herd[k] <= 0.0 {
            continue;
        }
        let change = growth(k, pressure_now(world, camp, k));
        world.stats.starved_animals[k] += (herd[k] * -change).max(0.0) as f64;
        let left = herd[k] * (1.0 + change - STRAY * (1.0 - care).max(0.0));
        // A last animal alone is no herd.
        world.sim_mut(head).herd[k] = if left < 1.0 { 0.0 } else { left };
    }
    let shorn = care * world.sim(head).herd.iter().zip(&KINDS).map(|(n, k)| n * k.wool).sum::<f32>();
    let s = world.sim_mut(head);
    s.wool = s.wool * (1.0 - MOTHS) + shorn;
    world.stats.wool += shorn as f64;
    learn_by_doing(world, adults);
    bondage::learn(world, &workers, knows_how(world, adults), Tech::Husbandry, HERD_LEARN);
}

/// Spouses and children old enough to help pick up how a herd is kept.
fn learn_by_doing(world: &mut World, adults: &[SimId]) {
    if !knows_how(world, adults) {
        return;
    }
    let children: Vec<SimId> = farm::young(world, adults[0]).filter(|&c| world.sim(c).age >= ages::FORAGING).collect();
    for id in adults.iter().copied().chain(children) {
        if tech::can_learn(world.sim(id).knows, Tech::Husbandry) && world.herd_rng.gen_bool(HERD_LEARN) {
            world.sim_mut(id).knows |= tech::with(&[Tech::Husbandry]);
            world.stats.field_learned += 1;
        }
    }
}

/// A household with few animals or none that would gain by more asks a relative, a
/// friend or someone near for a few, or catches some from the wild.
fn start(world: &mut World, adults: &[SimId], keepers: &[SimId]) {
    let head = adults[0];
    let camp = world.sim(head).camp;
    let knows = knows_how(world, adults);
    if !knows && keepers.is_empty() {
        return;
    }
    let pays: [f32; SPECIES] = std::array::from_fn(|k| payoff(world, adults, k, pressure(world, camp, k)));
    if !pays.iter().any(|&p| p > WORTHWHILE) {
        return;
    }
    if world.herd_rng.gen_bool(ASK_RATE)
        && let Some(&giver) = keepers.choose(&mut world.herd_rng)
    {
        ask(world, head, giver, knows, &pays);
        return;
    }
    let near = range(&world.land, &world.tribe, camp, world.cfg.camps);
    let game = match &world.land.wild {
        Some(w) => near.iter().map(|&c| w.stock[c][wild::BIG]).sum::<f32>() / near.len().max(1) as f32,
        None => 1.0,
    };
    if !knows || !world.herd_rng.gen_bool(TAME_RATE * game as f64) {
        return;
    }
    // Whichever come their way, sooner those that do better here.
    let k = if world.herd_rng.gen_bool((pays[0] / (pays[0] + pays[1])) as f64) { 0 } else { 1 };
    world.sim_mut(head).herd[k] += KINDS[k].start;
    world.stats.herds_tamed += 1;
    if world.stats.first_herd.is_none() {
        world.stats.first_herd = Some((world.month / 12, world.tribe.name.clone()));
        let tribe = world.tribe.id;
        let text = format!("{} of the {} tamed the first {} anyone ever kept", person(head), people(tribe), NAMES[k]);
        world.chronicle(ChronicleKind::Discovery, 3, tribe, text);
    }
}

/// Someone asks a herder for animals to start with, and to be shown how if
/// they don't know. The herder agrees as they are generous, if they can spare any.
fn ask(world: &mut World, head: SimId, giver: SimId, knows: bool, pays: &[f32; SPECIES]) {
    let spare = |k: usize| world.sim(giver).herd[k] >= SMALL * KINDS[k].start && pays[k] > WORTHWHILE;
    let Some(k) = (0..SPECIES).filter(|&k| spare(k)).max_by(|&a, &b| pays[a].total_cmp(&pays[b])) else { return };
    if !world.sim(giver).alive || farm::same_household(world, giver, head) || !camp::within_reach(world, head, giver) {
        return;
    }
    if !knows {
        let ready = tech::can_learn(world.sim(head).knows, Tech::Husbandry) && tech::knows(world.sim(giver).knows, Tech::Husbandry);
        if !ready || !tech::show(world, giver, head, Tech::Husbandry) {
            return;
        }
    }
    let chance = social::generosity_chance(world.sim(giver), world.sim(head));
    if world.herd_rng.gen_bool(chance) {
        let n = KINDS[k].start;
        let g = world.sim_mut(giver);
        g.herd[k] -= n;
        g.prestige += n * KINDS[k].meat;
        world.sim_mut(head).herd[k] += n;
        world.stats.herds_given += 1;
    }
}

/// This month's milk and meat from each member's own herd. In ordinary times the
/// meat is the increase of a herd as large as they want, and little of a smaller one. A
/// hungry household slaughters what it needs, sooner from a large herd than from
/// a small one, and keeps enough to breed from unless it is starving. The food joins what they gathered, so it is shared,
/// taxed and stored by the same rules.
pub fn produce(world: &mut World, members: &[SimId]) -> Vec<f32> {
    members
        .iter()
        .map(|&id| {
            let herd = world.sim(id).herd;
            if !world.sim(id).alive || !has_any(&herd) {
                return 0.0;
            }
            let mut adults = marriage::spouses(world.sim(id));
            adults.insert(0, id);
            adults.retain(|&a| world.sim(a).alive && (a == id || world.sim(a).bond.is_none()));
            let mut family: Vec<SimId> = adults.iter().copied().chain(farm::young(world, id)).collect();
            family.extend(bondage::dependents(world, id).into_iter().filter(|h| !family.contains(h)).collect::<Vec<_>>());
            let hunger = family.iter().map(|&a| world.sim(a).starvation).fold(f32::MIN, f32::max);
            let mut lacking: f32 = family.iter().map(|&a| food::need(world, a)).sum();
            // Fresh milk doesn't keep: the household drinks what it can and makes
            // cheese of the rest.
            let drinkers = drinkers(world, &family);
            let mut thirst = lacking;
            let camp = world.sim(id).camp;
            let season = world.land.season_of(&world.tribe.cells, world.month);
            let care = care(world, &adults);
            let mut got = 0.0;
            for (k, kind) in KINDS.iter().enumerate() {
                let n = herd[k];
                if n <= 0.0 {
                    continue;
                }
                let pressure = pressure(world, camp, k);
                // Most of it comes when the grass does.
                let milk = n * milk(k, pressure_now(world, camp, k)) * season * care;
                let drunk = milk.min(thirst);
                thirst -= drunk;
                let fresh = FRESH * drinkers * drunk;
                world.stats.fresh_milk += fresh as f64;
                let milk = milk + fresh;
                lacking = (lacking - milk).max(0.0);
                got += milk;
                world.stats.milk[k] += milk as f64;
                let wanted = wanted(world, &adults, k, pressure);
                let increase = n * growth(k, pressure).max(0.0) * (n / wanted.max(1.0)).min(1.0);
                let regular = increase + (n - wanted).max(0.0) / CULL;
                let kept = if hunger > EAT_STOCK { 0.0 } else { kind.start };
                // A herd still growing is spared as long as they can stand it.
                let bears = EAT_STOCK * (1.0 - n / wanted.max(1.0)).max(0.0);
                let hungry = if hunger > bears { lacking / kind.meat } else { 0.0 };
                let killed = regular.max(hungry).min((n - kept).max(0.0));
                lacking = (lacking - killed * kind.meat).max(0.0);
                world.sim_mut(id).herd[k] = n - killed;
                got += killed * kind.meat;
                world.stats.slaughtered[k] += killed as f64;
                world.stats.meat[k] += (killed * kind.meat) as f64;
            }
            got
        })
        .collect()
}

/// Whoever holds the animals of someone's household.
pub fn keeper(world: &World, id: SimId) -> Option<SimId> {
    std::iter::once(id).chain(marriage::spouses(world.sim(id))).find(|&p| world.sim(p).alive && has_any(&world.sim(p).herd))
}

/// The animal a hungry thief would get most from, how many they would need
/// to still this hunger, and the food in it that they need.
pub fn prey(herd: &Herd, hunger: f32) -> Option<(usize, f32, f32)> {
    let options = (0..SPECIES).filter(|&k| herd[k] >= 1.0).map(|k| {
        let n = (hunger / KINDS[k].meat).ceil().min(herd[k].floor());
        (k, n, hunger.min(n * KINDS[k].meat))
    });
    options.max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)))
}

/// How many of each kind someone would drive off to add to a herd of their
/// own: a few, if they know how to keep them and want more than they have.
pub fn covets(world: &World, id: SimId) -> Herd {
    if !world.cfg.husbandry || !tech::knows(world.sim(id).knows, Tech::Husbandry) {
        return [0.0; SPECIES];
    }
    let Some(adults) = farm::household(world, id) else { return [0.0; SPECIES] };
    let (own, camp) = (keeper(world, id).map_or([0.0; SPECIES], |k| world.sim(k).herd), world.sim(id).camp);
    std::array::from_fn(|k| {
        let n = (DRIVEN * KINDS[k].start).ceil();
        let small = own[k] < SMALL * KINDS[k].start;
        if small && wanted(world, &adults, k, pressure(world, camp, k)) >= own[k] + n { n } else { 0.0 }
    })
}

/// Someone drives off animals: to join the thief's own, or to be eaten.
/// Returns the meat on them.
pub fn drive_off(world: &mut World, from: SimId, k: usize, n: f32, to: Option<SimId>) -> f32 {
    let left = world.sim(from).herd[k] - n;
    world.sim_mut(from).herd[k] = if left < 1.0 { 0.0 } else { left };
    if let Some(to) = to {
        world.sim_mut(to).herd[k] += n;
    }
    n * KINDS[k].meat
}

/// Give back stolen animals from a household's own, and what is still owed in food.
pub fn give_back(world: &mut World, from: SimId, to: SimId, k: usize, n: f32) -> f32 {
    let back = keeper(world, from).map_or(0.0, |keeper| {
        let back = n.min(world.sim(keeper).herd[k]);
        drive_off(world, keeper, k, back, Some(to));
        back
    });
    (n - back) * KINDS[k].meat
}

/// Raiders drive off up to this share of a beaten camp's animals, as many as
/// they can handle. The leader and those who know how to keep animals share them.
pub fn plunder(world: &mut World, victims: &[SimId], party: &[SimId], leader: SimId, share: f32) -> Herd {
    let herd = kept_by(world, victims);
    let raiders: Vec<SimId> = party.iter().copied().filter(|&id| world.sim(id).alive).collect();
    let worth = meat(&herd) * share;
    if worth <= 0.0 || raiders.is_empty() {
        return [0.0; SPECIES];
    }
    let part = share * (raiders.len() as f32 * DRIVE / worth).min(1.0);
    for &id in victims {
        for n in world.sim_mut(id).herd.iter_mut() {
            let left = *n * (1.0 - part);
            *n = if left < 1.0 { 0.0 } else { left };
        }
    }
    let keeps = |id: SimId| tech::knows(world.sim(id).knows, Tech::Husbandry) || has_any(&world.sim(id).herd);
    let takers: Vec<SimId> = std::iter::once(leader).chain(raiders.into_iter().filter(|&id| id != leader && keeps(id))).collect();
    let driven: Herd = herd.map(|n| n * part);
    for k in 0..SPECIES {
        // Not so many ways that nobody gets enough to breed from.
        let ways = ((driven[k] / KINDS[k].start) as usize).clamp(1, takers.len());
        for &id in &takers[..ways] {
            world.sim_mut(id).herd[k] += driven[k] / ways as f32;
        }
        world.stats.animals_raided[k] += driven[k] as f64;
    }
    world.sim_mut(leader).prestige += meat(&driven) * 0.25;
    world.stats.herd_raids += 1;
    driven
}

/// Animals in words, if there are any to speak of.
pub fn count(herd: &Herd) -> Option<String> {
    let kinds: Vec<String> = (0..SPECIES).filter(|&k| herd[k] >= 1.0).map(|k| format!("{:.0} {}", herd[k], NAMES[k])).collect();
    (!kinds.is_empty()).then(|| kinds.join(" and "))
}

/// Someone come of age gets a share of a parent's herd, if it is large enough
/// to divide.
pub fn set_up_house(world: &mut World, id: SimId) {
    let s = world.sim(id);
    for parent in [s.mother, s.father].into_iter().flatten() {
        if !world.sim(parent).alive || !world.tribe.members.contains(&parent) {
            continue;
        }
        let keeper = std::iter::once(parent)
            .chain(marriage::spouses(world.sim(parent)))
            .find(|&p| p != id && world.sim(p).alive && has_any(&world.sim(p).herd));
        let Some(keeper) = keeper else { continue };
        let share: Herd = std::array::from_fn(|k| {
            let n = world.sim(keeper).herd[k] * PORTION;
            if n >= KINDS[k].start { n } else { 0.0 }
        });
        (0..SPECIES).for_each(|k| world.sim_mut(keeper).herd[k] -= share[k]);
        join(world.sim_mut(id), &share);
        return;
    }
}

/// A dead herder's animals go to whoever would take over their fields; with
/// nobody to take them they run wild.
pub fn inherit(world: &mut World, dead: SimId) {
    let herd = std::mem::take(&mut world.sim_mut(dead).herd);
    if !has_any(&herd) {
        return;
    }
    let wool = std::mem::take(&mut world.sim_mut(dead).wool);
    if let Some(heir) = farm::heir(world, dead, &world.tribe.members) {
        world.stats.herds_inherited += 1;
        world.sim_mut(heir).wool += wool;
        join(world.sim_mut(heir), &herd);
    }
}

/// Someone carried off leaves their animals to whoever would inherit them.
pub fn leave_behind(world: &mut World, t: usize, id: SimId) {
    let herd = std::mem::take(&mut world.sim_mut(id).herd);
    if !has_any(&herd) {
        return;
    }
    if let Some(heir) = farm::heir(world, id, &world.tribes[t].members).filter(|&h| h != id) {
        join(world.sim_mut(heir), &herd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::politics::ElectionMethod;
    use crate::world::Config;

    /// A tribe of four single adults who know how to keep animals.
    fn world() -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 100.0,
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
            farming: false,
            farming_tribes: 0,
            depletion: true,
            camps: false,
            restraint: false,
            war_prep: false,
            fire: false,
            husbandry: true,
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
            urbanisation: false,
            advanced_tech: false,
            warbands: false,
            bondage: false,
            castes: false,
            tongues: false,
            trade: false,
            bandits: false,
        };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            s.knows = tech::with(&[Tech::Cordage, Tech::SpearThrower, Tech::Husbandry]);
            (s.foraged, s.brought) = (1.0, 1.0);
        }
        (w, m)
    }

    /// Refresh the pasture taken, with the active tribe's herds counted in.
    fn graze(w: &mut World) {
        w.activate(0);
        survey(w);
        w.activate(0);
    }

    /// Goats that would eat all the pasture the tribe has.
    fn all_pasture(w: &World) -> f32 {
        w.tribe.cells.iter().map(|&c| pasture(&w.land, c, 0)).sum()
    }

    /// Goats left after some years, eating only the regular share.
    fn after(w: &mut World, id: SimId, years: u32) -> f32 {
        for _ in 0..12 * years {
            graze(w);
            herd_stage(w);
            w.sim_mut(id).starvation = -1.0;
            produce(w, &[id]);
            w.month += 1;
        }
        w.sim(id).herd[0]
    }

    #[test]
    fn a_herd_grows_while_feeding_its_household_and_starves_without_pasture() {
        let (mut w, m) = world();
        // Nobody else starts a herd of their own.
        m[1..].iter().for_each(|&id| w.sim_mut(id).knows = 0);
        w.sim_mut(m[0]).herd[0] = 20.0;
        let left = after(&mut w, m[0], 10);
        assert!(left > 30.0, "{left}");
        assert!(w.stats.meat[0] > 1.0 && w.stats.starved_animals[0] == 0.0);

        let (mut w, m) = world();
        let most = all_pasture(&w);
        w.sim_mut(m[0]).herd[0] = 3.0 * most;
        graze(&mut w);
        herd_stage(&mut w);
        assert!(w.sim(m[0]).herd[0] < 2.9 * most && w.stats.starved_animals[0] > 0.0);
    }

    #[test]
    fn a_drought_kills_animals_that_the_land_could_feed_before() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd[0] = 0.6 * all_pasture(&w);
        graze(&mut w);
        let usual = growth(0, pressure(&w, camp::NO_CAMP, 0));
        w.land.weather.fill(0.4);
        graze(&mut w);
        let dry = growth(0, pressure(&w, camp::NO_CAMP, 0));
        assert!(usual > 0.0 && dry < 0.0, "{usual} {dry}");
    }

    #[test]
    fn herding_pays_only_where_foraging_is_poor_and_pasture_is_left() {
        let (mut w, m) = world();
        assert!(payoff(&w, &m[..1], 0, 0.3) > WORTHWHILE);
        assert!(payoff(&w, &m[..1], 0, 0.9) < 1.0, "overgrazed");
        w.sim_mut(m[0]).brought = 4.0;
        assert!(payoff(&w, &m[..1], 0, 0.3) < 1.0, "rich foraging");
        // Nobody starts a herd that wouldn't pay.
        for &id in &m {
            w.sim_mut(id).brought = 6.0;
        }
        for _ in 0..500 {
            herd_stage(&mut w);
        }
        assert_eq!(w.stats.herds_tamed, 0);
        for &id in &m {
            w.sim_mut(id).brought = 1.0;
        }
        for _ in 0..500 {
            herd_stage(&mut w);
        }
        assert!(w.stats.herds_tamed > 0 && w.stats.first_herd.is_some());
    }

    #[test]
    fn grazing_takes_from_wild_food_and_herding_from_foraging_time() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd[0] = 0.5 * all_pasture(&w);
        graze(&mut w);
        let (c, free) = (w.tribe.cells[0], w.sim(m[0]).working_month());
        assert!((w.land.grazed[c] - 0.5).abs() < 1e-3 && w.land.uncrowded(c, wild::BIG) < 1.0);
        assert!(feeds(&w.land, c) > 0.0);
        for _ in 0..240 {
            wild::regrow(&mut w.land);
        }
        assert!(w.land.wild.as_ref().unwrap().stock[c][wild::BIG] < 0.9);
        herd_stage(&mut w);
        assert!(w.sim(m[0]).herding > 0.0 && w.sim(m[0]).working_month() < free);
        assert_eq!(w.sim(m[1]).herding, 0.0);
    }

    #[test]
    fn the_hungry_spare_a_small_herd_until_they_starve() {
        let (mut w, m) = world();
        let start = KINDS[0].start;
        let mut killed = |n: f32, debt: f32| {
            w.sim_mut(m[0]).herd[0] = n;
            w.sim_mut(m[0]).starvation = debt;
            let got = produce(&mut w, &m)[0];
            assert!((got - (n - w.sim(m[0]).herd[0]) * KINDS[0].meat).abs() < 1e-3);
            n - w.sim(m[0]).herd[0]
        };
        assert!(killed(2.0 * start, 0.2) < 0.5, "bears it");
        assert!(killed(1000.0, 0.2) > 1.0, "plenty to spare");
        assert_eq!(killed(start, 0.99), 0.0, "breeding stock is kept");
        assert!(killed(start, 1.5) > 1.0, "starving");
    }

    #[test]
    fn a_tended_herd_gives_milk_while_there_is_pasture() {
        let (mut w, m) = world();
        let most = all_pasture(&w);
        let mut milked = |n: f32, tended: bool| {
            let before = w.stats.milk[0];
            for &id in &m {
                (w.sim_mut(id).herd, w.sim_mut(id).herding, w.sim_mut(id).starvation) = ([0.0; SPECIES], 0.0, -1.0);
            }
            w.sim_mut(m[0]).herd[0] = n;
            graze(&mut w);
            if tended {
                herd_stage(&mut w);
            }
            let got = produce(&mut w, &m)[0];
            assert!(got >= (w.stats.milk[0] - before) as f32 - 1e-3, "it is part of what they bring home");
            (w.stats.milk[0] - before) as f32 / n
        };
        let good = milked(20.0, true);
        assert!(good > 0.5 * KINDS[0].milk, "{good}");
        assert_eq!(milked(20.0, false), 0.0, "nobody milks them");
        assert!(milked(1.5 * most, true) == 0.0, "no pasture, no milk");
    }

    #[test]
    fn those_who_can_drink_milk_get_more_out_of_a_herd() {
        let (mut w, m) = world();
        w.cfg.lactase = true;
        let mut got = |copies: [bool; 2], n: f32| {
            for &id in &m {
                (w.sim_mut(id).herd, w.sim_mut(id).herding, w.sim_mut(id).starvation) = ([0.0; SPECIES], 0.0, -1.0);
            }
            w.sim_mut(m[0]).lactase = copies;
            w.sim_mut(m[0]).herd[0] = n;
            graze(&mut w);
            herd_stage(&mut w);
            let before = (w.stats.milk[0], w.stats.fresh_milk);
            let pays = payoff(&w, &m[..1], 0, 0.3);
            produce(&mut w, &m);
            (w.stats.milk[0] - before.0, w.stats.fresh_milk - before.1, pays)
        };
        let (cheese, one, two) = (got([false; 2], 20.0), got([true, false], 20.0), got([true; 2], 20.0));
        assert_eq!(cheese.1, 0.0);
        assert!((one.0 / cheese.0 - 1.4).abs() < 0.01, "{one:?} {cheese:?}");
        assert!((one.0 / two.0 - 1.0).abs() < 0.01, "one copy is enough");
        assert!(one.2 > cheese.2, "herding pays them more");
        w.cfg.lactase = false;
        w.sim_mut(m[0]).lactase = [true; 2];
        assert_eq!(drinkers(&w, &m), 0.0);
    }

    #[test]
    fn children_get_one_copy_of_the_lactase_gene_from_each_parent() {
        let (mut w, m) = world();
        let genome = w.sim(m[0]).genome.clone();
        w.sim_mut(m[0]).lactase = [true; 2];
        w.sim_mut(m[1]).lactase = [false; 2];
        let mut child = |a, b| {
            let c = w.add_sim(genome.clone(), Some(a), Some(b), 0);
            w.tribe.members.push(c);
            c
        };
        let c = child(m[0], m[1]);
        let grandchildren: Vec<_> = (0..400).map(|_| child(c, m[1])).collect();
        assert_eq!(w.sim(c).lactase, [true, false]);
        let share = crate::genes::carriers(grandchildren.iter().map(|&g| w.sim(g)));
        assert!((share - 0.5).abs() < 0.1, "{share}");
    }

    #[test]
    fn herds_pass_to_heirs_children_and_those_left_behind() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).children = vec![m[1]];
        w.sim_mut(m[1]).mother = Some(m[0]);
        w.sim_mut(m[0]).herd = [100.0, 0.0];
        set_up_house(&mut w, m[1]);
        assert_eq!((w.sim(m[0]).herd[0], w.sim(m[1]).herd[0]), (75.0, 25.0));
        w.kill(m[0], crate::sim::DeathCause::OldAge);
        inherit(&mut w, m[0]);
        assert_eq!((w.sim(m[0]).herd[0], w.sim(m[1]).herd[0]), (0.0, 100.0));
        w.sim_mut(m[1]).children = vec![m[2]];
        w.activate(0);
        leave_behind(&mut w, 0, m[1]);
        assert_eq!((w.sim(m[1]).herd[0], w.sim(m[2]).herd[0]), (0.0, 100.0));
    }

    #[test]
    fn herds_do_better_on_pasture_nobody_else_grazes() {
        let (mut w, m) = world();
        w.cfg.camps = true;
        w.tribe.cells = (0..16).collect();
        w.land.fertility.fill(1.0);
        w.land.weather.fill(1.0);
        w.land.grazed.fill(0.0);
        w.sim_mut(m[0]).herd = [100.0, 0.0];
        let herd = kept_by(&w, &m);
        // Its own grazing around camp 0 is no reason to leave...
        let (_, own) = taken(&w, &herd, 0, 0);
        for c in taken(&w, &herd, 0, 0).0 {
            w.land.grazed[c] = own;
        }
        let stay = prospect(&w, &herd, 0, 0);
        let alone = herd[0] * yields(0, own);
        assert!((stay / alone - 1.0).abs() < 0.03, "{stay} {alone}");
        // ...but that of others is.
        w.land.grazed[0] += 3.0;
        assert!(prospect(&w, &herd, 0, 0) < 0.5 * stay && prospect(&w, &herd, 0, 15) > 0.9 * stay);
        let before = w.land.grazed[15];
        move_along(&mut w, &herd, 0, 15);
        assert!(w.land.grazed[15] > before && (w.land.grazed[0] - 3.0).abs() < 1e-4);
    }

    #[test]
    fn grazed_grass_wears_down_and_comes_back() {
        let (mut w, m) = world();
        let c = w.tribe.cells[0];
        let months = |w: &mut World, n: usize| {
            (0..n).for_each(|_| graze(w));
            w.land.grass[c]
        };
        w.sim_mut(m[0]).herd[0] = 0.4 * all_pasture(&w);
        let before = pressure(&w, camp::NO_CAMP, 0);
        let worn = months(&mut w, 24);
        assert!((0.4..0.8).contains(&worn), "{worn}");
        assert!(pressure(&w, camp::NO_CAMP, 0) > before + 0.4, "worn ground feeds fewer");
        w.sim_mut(m[0]).herd[0] = 0.0;
        assert!(months(&mut w, 24) > 0.9, "left alone, it recovers");
    }

    #[test]
    fn rich_ground_stays_green_when_poor_ground_dries_out() {
        let (mut w, _) = world();
        w.land.fertility[0] = 0.6;
        w.land.fertility[1] = 1.4;
        let year = |c: usize| (0..12).map(|m| w.land.grass_season(c, m)).collect::<Vec<_>>();
        let (poor, rich) = (year(0), year(1));
        let least = |x: &[f32]| x.iter().copied().fold(f32::MAX, f32::min);
        assert!(least(&poor) < 0.3 && least(&rich) > 0.6);
        assert!((poor.iter().sum::<f32>() - 12.0).abs() < 1e-3, "it is as much over the year");
    }

    #[test]
    fn raiders_drive_off_what_they_can_handle_and_share_it_with_other_herders() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd = [1000.0, 0.0];
        w.sim_mut(m[2]).knows = 0;
        let driven = plunder(&mut w, &m[..1], &m[1..], m[1], 0.5);
        assert!((meat(&driven) - 3.0 * DRIVE).abs() < 1e-3);
        assert!((w.sim(m[0]).herd[0] + driven[0] - 1000.0).abs() < 1e-2);
        assert_eq!(w.sim(m[2]).herd[0], 0.0, "doesn't know how to keep them");
        assert!((w.sim(m[1]).herd[0] + w.sim(m[3]).herd[0] - driven[0]).abs() < 1e-3 && w.sim(m[3]).herd[0] > 0.0);
        // Never more than their share of a small herd.
        w.sim_mut(m[0]).herd = [20.0, 0.0];
        assert!((plunder(&mut w, &m[..1], &m[1..], m[1], 0.5)[0] - 10.0).abs() < 1e-3);
    }

    #[test]
    fn someone_killed_this_month_slaughters_nothing() {
        let (mut w, m) = world();
        w.sim_mut(m[0]).herd = [50.0, 0.0];
        w.kill(m[0], crate::sim::DeathCause::OldAge);
        assert_eq!(produce(&mut w, &m), vec![0.0; 4]);
    }

    #[test]
    fn a_run_is_the_same_with_and_without_herding_until_someone_invents_it() {
        let run = |husbandry: bool| {
            let (w, _) = world();
            let cfg = Config { husbandry, starting_population: 20, capacity: 200.0, ..w.cfg.clone() };
            let mut w = World::new(cfg, 7);
            let mut seen = Vec::new();
            while w.stats.inventions[Tech::Husbandry as usize] == 0 && w.month < 1200 {
                seen.push((w.population().count(), w.stats.foraged));
                w.step_month();
            }
            seen
        };
        let (with, without) = (run(true), run(false));
        assert!(with.len() > 12);
        assert_eq!(with[..], without[..with.len()]);
    }

    #[test]
    fn sheep_give_wool_and_cattle_do_not() {
        let shorn = |herd: Herd| {
            let (mut w, m) = world();
            w.sim_mut(m[0]).herd = herd;
            (0..12).for_each(|_| tend(&mut w, &[m[0]]));
            w.sim(m[0]).wool
        };
        assert!((1.0..2.0).contains(&shorn([30.0, 0.0])), "{}", shorn([30.0, 0.0]));
        assert_eq!(shorn([0.0, 5.0]), 0.0);
    }
}
