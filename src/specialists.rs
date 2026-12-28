//! Surplus, rank, and people who live by something other than finding food.
//!
//! Only a tribe that has had enough put by for a while comes to live under a
//! chief who can ask for tribute. When its stores run down, nobody takes a seat
//! that falls empty, and wanderers drift away from a chief in a few years. A
//! chief of high rank, or of people with fields or herds to hold them, stays
//! until someone brings them down. Without a chief the tribe falls apart into
//! networks with a head each, until it does better.
//!
//! Whoever holds power or wealth for long gains rank, which fades slowly and
//! passes in part to their children. It helps men marry and draws followers.
//! The hungry resent those above them for being so much better off.
//!
//! Chiefs, and heads of networks much richer than most, take people on: smiths,
//! who make things all month, fighters, who train and always turn out, and among
//! the devout priests, who lead rites and raise monuments (see `belief`). Under a
//! chief, those who can write keep the records as scribes (see `writing`). They
//! find no food of their own and live on what they are paid from the store, so
//! when it runs down they go back to foraging, or take their household to a
//! neighbouring tribe where someone can feed them.

use crate::belief;
use crate::calendar;
use crate::camp;
use crate::culture;
use crate::farm;
use crate::food;
use crate::guilds;
use crate::herds;
use crate::intertribal;
use crate::nobility;
use crate::pantheon;
use crate::politics::{self, Policy};
use crate::rest;
use crate::sim::{Sim, SimId};
use crate::skills;
use crate::social;
use crate::tech::{self, Artifact, Tech};
use crate::urban;
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::hosts;
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Months of food put by per person, averaged over a year, from which a tribe
/// comes to live under a chief, and below which nobody takes an empty seat and
/// a chief may lose their people.
pub const CHIEFDOM_FORM: f32 = 2.0;
pub const CHIEFDOM_LAPSE: f32 = 1.4;
/// Months in a row below that after which people drift away from a chief who is
/// not entrenched.
pub const BIG_MAN_LAPSE: u16 = 24;
/// Rank from which a chief's hold on the tribe outlasts any want.
pub const ENTRENCHED_RANK: f32 = 0.5;
/// Weight of the latest month in that average.
const SURPLUS_WEIGHT: f32 = 1.0 / 12.0;

/// Share of the way to the rank they can hope for that people go each month
/// they hold on to power or wealth, and the share of rank beyond that which
/// fades each month.
const RANK_GAIN: f32 = 1.0 / 60.0;
const RANK_FADE: f32 = 1.0 / 240.0;
/// The rank that wealth alone can bring; power brings all of it.
const WEALTHY_RANK: f32 = 0.6;
/// And serving a faith.
const PRIEST_RANK: f32 = 0.4;
/// And keeping the records.
const SCRIBE_RANK: f32 = 0.4;
/// Share of the higher parent's rank that a child is born with.
pub const INHERITED_RANK: f32 = 0.7;
/// Months of food per person from which a network can feed someone who finds
/// none, and how many times what most people have makes it wealthy.
const WELL_OFF: f32 = 2.0;
const WEALTHY: f32 = 1.5;
/// What the highest rank adds to a man's standing, in prestige, and to how
/// good a patron someone seems.
const RANK_STANDING: f32 = 10.0;
const RANK_APPEAL: f32 = 0.25;

/// Monthly grievance of someone starving, or who had a month's food taken from
/// them, for each step by which the one above is better off: all the food, or
/// all the rank. Grievance builds up to ten times this.
const UNFAIR: f32 = 0.1;
/// Food per person at which a store looks half as big as can be next to an empty one.
const PLENTY: f32 = 5.0;

/// Food an employer has per person they keep when they take another on, and
/// below which they let one go.
pub const HIRE_RESERVE: f32 = 6.0;
/// And before a second priest or scribe, whom only a chief has work for.
const SECOND_RESERVE: f32 = 9.0;
/// What a head who gets no tribute needs before that: about a year's pay.
const HEADS_RESERVE: f32 = 12.0;
pub const DISMISS_RESERVE: f32 = 2.5;
/// Least a specialist is paid a month: what an adult eats, and the upkeep of
/// their training or tools.
pub const WAGE: f32 = 1.15;
/// Monthly chance that someone who could take a specialist on does.
const HIRE_RATE: f64 = 0.25;
/// Most people a chief and any other head take on, and adults in a tribe for
/// each of its specialists.
const CHIEFS_RETAINERS: usize = 5;
const HEADS_RETAINERS: usize = 1;
const ADULTS_EACH: usize = 8;
/// Records below which a chief is in a hurry to find a scribe.
const FEW_RECORDS: f32 = 0.5;
/// Work for a second priest: monuments on the tribe's land, or grown-ups of its
/// faith; and for a second scribe: plots its people work, or grown-ups of a tribe
/// that has records to keep.
const PRIESTS_MONUMENTS: usize = 2;
const PRIESTS_FLOCK: usize = 100;
const SCRIBES_PLOTS: usize = 80;
const SCRIBES_PEOPLE: usize = 100;
/// Fighters a captain wants before a second specialist of any other kind.
const RETINUE: usize = 2;
/// Relation below which a specialist let go does not try a neighbouring tribe.
const HOSTILE: f32 = -0.1;
/// Chance that someone there who could feed them takes them on, and what is
/// added to it for a host as open to strangers as can be, for all the skill
/// there is, and for a smith who can make what nobody in the tribe can, or a
/// scribe where nobody can write.
const WELCOME: f64 = 0.4;
const WELCOME_OPEN: f64 = 0.3;
const WELCOME_SKILL: f64 = 0.2;
const WELCOME_CRAFT: f64 = 0.3;
/// And for a priest of the faith most there hold; one of another faith is met
/// with as much less.
const WELCOME_FAITH: f64 = 0.25;
/// Share of a month in service from which nothing is left for foraging.
pub const ALL_MONTH: f32 = 0.99;
/// Light jobs a smith does in a month (one more in a town, see `urban`), besides heavy work in what time is left.
pub const SMITH_JOBS: u8 = 3;
/// Share of their time in which even a smith with no orders keeps their hand in.
const PRACTICE: f32 = 0.25;

/// What someone does for a living instead of finding food.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Smith,
    Fighter,
    Priest,
    Scribe,
}

impl Role {
    /// Prestige an employer gains each month by having one at court.
    fn court_prestige(self) -> f32 {
        match self {
            Role::Priest => 0.18,
            Role::Scribe => 0.15,
            Role::Smith => 0.1,
            Role::Fighter => 0.06,
        }
    }
}

/// What came of all this, over a run.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub chiefdoms_formed: u32,
    pub chiefdoms_lapsed: u32,
    pub smiths_hired: u32,
    pub fighters_hired: u32,
    pub priests_hired: u32,
    pub scribes_hired: u32,
    /// Specialists let go because the food ran out, and for any other reason.
    pub shock_collapses: u32,
    pub let_go: u32,
    /// Those let go who were taken on in a neighbouring tribe, counted among
    /// the hired too.
    pub migrated: u32,
    /// Food paid to specialists.
    pub wages: f32,
    /// Light and heavy goods made by smiths.
    pub light_made: u32,
    pub heavy_made: u32,
    /// Prestige employers gained by those they keep.
    pub court_prestige: f64,
}

/// Whether the active tribe is one that lives under a chief, even if the seat
/// is empty for now.
pub fn chiefdom_active(world: &World) -> bool {
    !world.cfg.specialists || world.tribe.chiefdom
}

/// Whether anyone in the active tribe works fields on its land or keeps animals.
pub(crate) fn settled(world: &World) -> bool {
    let tribe = &world.tribe;
    let works = |s: &Sim| s.fields.iter().any(|f| f.plots > 0 && world.land.owner[f.cell] == tribe.id);
    world.tribe_population(tribe).any(|s| s.alive && (works(s) || herds::has_any(&s.herd)))
}

/// Whether want alone does not cost a chief their people: they have the rank to
/// be obeyed anyway, or the tribe has fields or herds it cannot walk away from.
fn entrenched(world: &World, chief: SimId) -> bool {
    world.sim(chief).rank >= ENTRENCHED_RANK || settled(world)
}

/// See how much food the active tribe has put by, and whether it comes to live
/// under a chief or no longer does.
pub fn update_chiefdom(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let held: Vec<f32> = world.tribe_population(&world.tribe).filter(|s| s.alive).map(|s| s.store + s.grain).collect();
    if held.is_empty() {
        (world.tribe.chiefdom, world.tribe.lean_months) = (false, 0);
        return;
    }
    // What waits in an empty seat is put by too.
    let now = (held.iter().sum::<f32>() + crate::privy::waiting(world, world.tribe.id).food) / held.len() as f32;
    let first = world.month == 0;
    let tribe = &mut world.tribe;
    tribe.surplus = if first { now } else { tribe.surplus + (now - tribe.surplus) * SURPLUS_WEIGHT };
    let (id, surplus) = (tribe.id, tribe.surplus);
    // Outcasts have no land to hold a chiefdom on.
    let wild = tribe.outcast.is_some();
    if !tribe.chiefdom {
        if !wild && surplus >= CHIEFDOM_FORM {
            tribe.chiefdom = true;
            world.stats.specialists.chiefdoms_formed += 1;
            let text = format!("The {} had enough put by to live under a chief", people(id));
            world.chronicle(ChronicleKind::Leadership, 1, id, text);
        }
        return;
    }
    if wild {
        lapse(world, 1, format!("Out in the wild, the {} lived under no chief", people(id)));
        return;
    }
    if surplus >= CHIEFDOM_LAPSE {
        tribe.lean_months = 0;
        return;
    }
    let Some(chief) = tribe.chief else {
        // Runs before anyone can succeed to the seat or claim it.
        let (rank, text) = match tribe.last_chief {
            Some(c) => (2, format!("With {} gone and little in store, nobody took the seat of the {}", person(c), people(id))),
            None => (1, format!("The {} had too little left in store to live under a chief", people(id))),
        };
        lapse(world, rank, text);
        return;
    };
    // A chief killed in a battle is cleared in `handle_deaths` later this month;
    // let the vacancy path handle the empty seat next month.
    if !world.sim(chief).alive {
        return;
    }
    if entrenched(world, chief) {
        world.tribe.lean_months = 0;
        return;
    }
    world.tribe.lean_months += 1;
    if world.tribe.lean_months >= BIG_MAN_LAPSE {
        lapse(world, 2, format!("After two lean years, the {} drifted away from their chief, {}", people(id), person(chief)));
    }
}

/// The active tribe no longer lives under a chief, for the reason told in `text`.
fn lapse(world: &mut World, rank: u8, text: String) {
    world.stats.specialists.chiefdoms_lapsed += 1;
    politics::end_reign(world);
    // With no seat to wait for anybody, people share out what it had.
    let (id, members) = (world.tribe.id, world.tribe.members.clone());
    crate::privy::share_out(world, id, &members);
    let tribe = &mut world.tribe;
    (tribe.chiefdom, tribe.lean_months) = (false, 0);
    // Whoever leads next takes over from nobody.
    (tribe.seat_heir, tribe.last_chief) = (None, None);
    (tribe.policy, tribe.concession_until) = (Policy::Merit, 0);
    let id = tribe.id;
    for m in world.tribe.members.clone() {
        // What they were born with.
        (world.holdings_mut(m).pays, world.holdings_mut(m).taken) = (1.0, 0.0);
    }
    world.chronicle(ChronicleKind::Leadership, rank, id, text);
}

/// Whoever keeps the store someone eats from: the furthest up their patrons who
/// camps with them. Also works for tribes other than the active one.
fn keeper(world: &World, id: SimId) -> SimId {
    if world.cfg.household_stores {
        return crate::household::hearth(world, id);
    }
    followed(world, id)
}

/// The furthest up someone's patrons who camps with them, or themself.
fn followed(world: &World, id: SimId) -> SimId {
    social::patrons_of(world, id).take_while(|&p| p != id && world.sim(p).alive && camp::same(world, id, p)).last().unwrap_or(id)
}

/// Food per person in each network of a tribe with more than one member, by
/// whoever keeps its store, and what most people in the tribe have.
fn networks(world: &World, tribe: &Tribe) -> (BTreeMap<SimId, f32>, f32) {
    // Whose food each of them lives on, and what they put by themself.
    let mut keepers: Vec<(SimId, f32)> = Vec::with_capacity(tribe.members.len());
    for s in world.tribe_population(tribe).filter(|s| s.alive) {
        let head = if world.cfg.household_stores || s.is_adult() { s.id } else { s.mother.into_iter().chain(s.father).find(|&p| world.sim(p).alive).unwrap_or(s.id) };
        let keeper = keeper(world, head);
        keepers.push((keeper, s.store + s.grain));
    }
    // Everyone's food is added up in the order of the members.
    keepers.sort_by_key(|x| x.0);
    let mut networks: Vec<(SimId, f32, usize)> = keepers
        .chunk_by(|a, b| a.0 == b.0)
        .map(|own| (own[0].0, own.iter().fold(0.0, |sum, x| sum + x.1) / own.len() as f32, own.len()))
        .collect();
    let shared = networks.iter().filter(|x| x.2 > 1).map(|x| (x.0, x.1)).collect();
    // What the one in the middle has, of everybody.
    networks.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    let mut before = 0;
    let middle = networks.iter().find(|x| {
        before += x.2;
        before > keepers.len() / 2
    });
    (shared, middle.map_or(0.0, |x| x.1))
}

/// Heads of networks with much more food per person than most in the tribe have.
fn wealthy(world: &World, tribe: &Tribe) -> Vec<SimId> {
    wealthy_of(world, networks(world, tribe))
}

fn wealthy_of(world: &World, (networks, usual): (BTreeMap<SimId, f32>, f32)) -> Vec<SimId> {
    let least = (WEALTHY * usual).max(WELL_OFF);
    networks.into_iter().filter(|&(k, each)| each >= least && world.sim(k).is_adult()).map(|x| x.0).collect()
}

/// Rank grows with power and wealth, a little every month, and fades to what
/// is left within reach without them.
pub fn update_strata(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let rich = wealthy(world, &world.tribe);
    let chief = world.tribe.chief.filter(|_| world.tribe.chiefdom);
    for id in world.tribe.members.clone() {
        let within_reach = if chief == Some(id) { 1.0 } else if rich.contains(&id) { WEALTHY_RANK } else { 0.0 };
        // Leading fighters is an honour too.
        let led = warbands::rank(world, id);
        let s = world.sim(id);
        let within_reach = if is_priest(s) { PRIEST_RANK.max(within_reach) } else { within_reach };
        let within_reach = if is_scribe(s) { SCRIBE_RANK.max(within_reach) } else { within_reach };
        // As far as their people let anyone rise, or for their blood.
        let (within_reach, fading) = nobility::standing(world, id, within_reach.max(led));
        let s = world.sim_mut(id);
        if s.rank < within_reach {
            s.rank += RANK_GAIN * (within_reach - s.rank);
        } else if s.is_adult() {
            // A child has nothing to lose it by yet.
            s.rank -= RANK_FADE * fading * (s.rank - within_reach);
        }
    }
}

/// What a child of these two is born with.
pub fn birth_rank(world: &World, mother: SimId, father: SimId) -> f32 {
    if !world.cfg.specialists {
        return 0.0;
    }
    (INHERITED_RANK * world.sim(mother).rank.max(world.sim(father).rank) * nobility::birthright(world, mother, father)).clamp(0.0, 1.0)
}

/// What rank adds to a man's standing among men.
pub fn standing(s: &Sim) -> f32 {
    RANK_STANDING * s.rank
}

/// How much better a patron rank makes someone seem.
pub fn appeal(s: &Sim) -> f32 {
    1.0 + RANK_APPEAL * s.rank
}

/// How unequal some amounts are: 0 if all are alike, towards 1 if one has everything.
pub fn gini(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let (n, all) = (sorted.len() as f32, sorted.iter().sum::<f32>());
    if all <= 0.0 {
        return 0.0;
    }
    let weighted: f32 = sorted.iter().enumerate().map(|(i, x)| (i + 1) as f32 * x).sum();
    (2.0 * weighted / (n * all) - (n + 1.0) / n).clamp(0.0, 1.0)
}

/// How unequally food is held among the adults in `members`. A network's store
/// counts as held by all its adults, the more by those of higher rank, and
/// grain by the household.
pub fn tribe_gini(world: &World, members: &[SimId]) -> f32 {
    let adults: Vec<&Sim> = members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).collect();
    let keepers: Vec<SimId> = adults.iter().map(|s| keeper(world, s.id)).collect();
    let mut networks: BTreeMap<SimId, (f32, f32)> = Default::default();
    for (s, &k) in adults.iter().zip(&keepers) {
        let network = networks.entry(k).or_default();
        network.0 += s.store;
        network.1 += 1.0 + s.rank;
    }
    let held: Vec<f32> = adults
        .iter()
        .zip(&keepers)
        .map(|(s, k)| {
            let head = s.partner.filter(|&p| s.is_female() && world.sim(p).alive).map_or(*s, |p| world.sim(p));
            let wives = crate::marriage::spouses(head).into_iter().map(|w| world.sim(w)).filter(|w| w.alive);
            let (grain, n) = wives.fold((head.grain, 1.0), |(grain, n), w| (grain + w.grain, n + 1.0));
            let (store, shares) = networks[k];
            store * (1.0 + s.rank) / shares + grain / n
        })
        .collect();
    gini(&held)
}

/// Food per person in every network of the active tribe, by whoever keeps its
/// store. Empty without specialists, where nobody compares.
pub fn held(world: &World) -> BTreeMap<SimId, f32> {
    if world.cfg.specialists { networks(world, &world.tribe).0 } else { BTreeMap::new() }
}

/// What a hungry head, or one whose food is taken, holds against whoever is
/// above them for having so much more. A store counts by how many live off it
/// (`held`), and someone who keeps none has only what is their own.
pub fn resentment(world: &World, held: &BTreeMap<SimId, f32>, id: SimId, above: Option<SimId>, hunger: f32) -> f32 {
    let Some(above) = above.filter(|&a| world.cfg.specialists && a != id) else { return 0.0 };
    let (s, a) = (world.sim(id), world.sim(above));
    let extracted = if s.patron == Some(above) { s.patron_taken } else { s.taken };
    let has = |s: &Sim| held.get(&s.id).copied().unwrap_or(s.store + s.grain);
    let (ours, theirs) = (has(s), has(a));
    let gap = ((theirs - ours) / (theirs + ours + PLENTY)).max(0.0) + (a.rank - s.rank).max(0.0);
    UNFAIR * (hunger + extracted) * gap
}

/// Whether someone lives by fighting, and so always turns out if they can.
pub fn is_fighter(s: &Sim) -> bool {
    s.role == Some(Role::Fighter)
}

pub fn is_smith(s: &Sim) -> bool {
    s.role == Some(Role::Smith)
}

/// Whether someone lives by leading rites (see `belief`).
pub fn is_priest(s: &Sim) -> bool {
    s.role == Some(Role::Priest)
}

/// Whether someone lives by keeping the records (see `writing`).
pub fn is_scribe(s: &Sim) -> bool {
    s.role == Some(Role::Scribe)
}

/// Whether someone fights in wars at all: priests never do, nobody arms those
/// they hold, and some sit out of all fights for now.
pub fn goes_to_war(s: &Sim) -> bool {
    !s.sits_out && !is_priest(s) && s.bond.is_none()
}

/// Share of their time a smith's light jobs took this month. A town's customers
/// come to the workshop, so the job more they do there takes no longer in all.
fn light_work(s: &Sim) -> f32 {
    tech::TINKER_TIME * s.jobs.min(SMITH_JOBS) as f32
}

/// Time a specialist has this month for their own work, after small jobs.
pub fn trade_time(s: &Sim) -> f32 {
    s.service * s.spare_time() * (1.0 - light_work(s))
}

/// Time a smith spent getting better at their craft this month: at small jobs
/// and heavy work, or failing those, keeping their hand in.
pub fn practice(s: &Sim) -> f32 {
    if !is_smith(s) {
        return 0.0;
    }
    let time = s.service * s.spare_time();
    (time * light_work(s) + s.crafted).max(PRACTICE * time)
}

/// Whether a smith makes things for someone: their employer, those who follow
/// them, and everyone if they work for the chief.
pub fn serves(world: &World, smith: SimId, payer: SimId) -> bool {
    world.sim(smith).retainer_of.is_some_and(|employer| {
        employer == payer || world.tribe.chief == Some(employer) || social::patrons_of(world, payer).any(|p| p == employer)
    })
}

/// Someone goes back to finding their own food.
pub fn release(world: &mut World, id: SimId) {
    let s = world.sim_mut(id);
    (s.role, s.service, s.retainer_of, s.jobs) = (None, 0.0, None, 0);
}

/// What someone has to feed others with. A head's store was everybody's, but at
/// a hearth the family eats first: a month's food for all of them is not to spare.
fn reserve(world: &World, id: SimId) -> f32 {
    let keeper = crate::household::owner(world, id);
    let s = world.sim(keeper);
    if world.cfg.household_stores {
        return s.store + s.grain - writing::need_among(world, keeper, &world.tribe_around(keeper).members);
    }
    s.store + s.grain
}

/// Whether someone has that much to feed others with. What is put by at all settles
/// it for most who haven't, without counting mouths.
fn can_spare(world: &World, id: SimId, much: f32) -> bool {
    let s = world.sim(crate::household::owner(world, id));
    s.store + s.grain >= much && reserve(world, id) >= much
}

/// How many already serve those an employer lives among, of one kind or in all, if they
/// feed `own` of them. Where each hearth keeps its store, those at one house do for all
/// who follow the same head in camp, as when they all ate from one. Fighters by
/// themselves are each captain's own. `members` need not be the active tribe's.
fn at_hand(world: &World, members: &[SimId], employer: SimId, role: Option<Role>, own: usize) -> usize {
    if !world.cfg.household_stores || role == Some(Role::Fighter) {
        return own;
    }
    let head = followed(world, employer);
    let kind = |s: &Sim| s.role.is_some() && (role.is_none() || s.role == role);
    let serves = |s: &Sim| s.alive && kind(s) && s.retainer_of.is_some_and(|e| e == employer || followed(world, e) == head);
    members.iter().filter(|&&id| serves(world.sim(id))).count()
}

/// Someone who could feed others in their tribe: free, and with a living of
/// their own. `members` is sorted.
fn can_employ(world: &World, members: &[SimId], id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && s.role.is_none() && members.binary_search(&id).is_ok()
}

/// Those who feed specialists look at what they have left, and let go of some or
/// take on another. Runs before the month's work is shared out.
pub fn manage_retainers(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    let mut members = world.tribe.members.clone();
    members.sort_unstable();
    let mut kept: BTreeMap<SimId, Vec<SimId>> = Default::default();
    for &id in &members {
        let s = world.sim(id);
        let (Some(_), Some(employer)) = (s.role, s.retainer_of) else { continue };
        // People who no longer care much for rites feed nobody to lead them.
        let wanted = !is_priest(s) || belief::keeps_priests(&world.tribe) && calendar::has_work(world, s);
        // Nor is there anything to write down without a chief.
        let wanted = wanted && (!is_scribe(s) || world.tribe.chiefdom);
        // And a captain is nobody's fighter.
        let wanted = wanted && warbands::led_by(world, id).is_none();
        if s.alive && !s.is_bound(world.month) && world.tribe.chief != Some(id) && wanted && can_employ(world, &members, employer) {
            kept.entry(employer).or_default().push(id);
        } else {
            let_go(world, id);
            world.stats.specialists.let_go += 1;
        }
    }
    let extra = hosts::extra_fighters(world, &world.tribe);
    for (&employer, retainers) in &mut kept {
        // The least use goes first: fighters, then a priest, then a scribe, then
        // a smith. The truly devout keep their priest to the last. Before any of
        // them go the priest and scribe there are already better ones of.
        let priests = if world.tribe.customs[culture::FAITH] >= belief::DEVOUT { 4 } else { 1 };
        retainers.sort_by(|&a, &b| {
            let use_of = |id: SimId| match world.sim(id) {
                s if is_priest(s) => (priests, belief::calling(s)),
                s if is_scribe(s) => (2, writing::learning(s)),
                s => (if is_smith(s) { 3 } else { 0 }, s.combat_power(world)),
            };
            let (a, b) = (use_of(a), use_of(b));
            b.0.cmp(&a.0).then(b.1.total_cmp(&a.1))
        });
        let chief = world.tribe.chiefdom && world.tribe.chief == Some(employer);
        if hosts::on(world) {
            // If the rolls shrink, the guard gives up the places the court still needs.
            let (ordinary, places) = if chief { (CHIEFS_RETAINERS, extra) } else { (HEADS_RETAINERS, 0) };
            let civil = retainers.iter().filter(|&&id| !is_fighter(world.sim(id))).count();
            let mut armed = retainers.len() - civil;
            let allowed = places + ordinary.saturating_sub(civil);
            while armed > allowed && let Some(i) = retainers.iter().rposition(|&id| is_fighter(world.sim(id))) {
                let_go(world, retainers.remove(i));
                world.stats.specialists.let_go += 1;
                armed -= 1;
            }
        }
        if extra == 0 || world.tribe.chief != Some(employer) {
            for is_one in [is_priest, is_scribe] {
                let spare = retainers.iter().enumerate().filter(|x| is_one(world.sim(*x.1))).map(|x| x.0).nth(1);
                if let Some(i) = spare {
                    let id = retainers.remove(i);
                    retainers.push(id);
                }
            }
        }
        while !retainers.is_empty() && !can_spare(world, employer, DISMISS_RESERVE * retainers.len() as f32) {
            let_go(world, retainers.pop().expect("not empty"));
            world.stats.specialists.shock_collapses += 1;
        }
    }
    if world.cfg.household_stores {
        part_with_spare(world, &mut kept, extra);
    }
    hire(world, &members, &kept, extra);
    if hosts::on(world) && world.tribe.chiefdom && let Some(chief) = world.tribe.chief {
        let fighters = royal_fighters(world, &members, chief) as u32;
        world.stats.hosts.royal_fighters = world.stats.hosts.royal_fighters.max(fighters);
    }
    hold_court(world);
}

/// A house that comes to follow somebody no longer needs a priest or smith of its own
/// if there is one among its new head's people already. A head who had to give up their store
/// could keep nobody; one who keeps it lets go of those there is no more use for. A second
/// of a kind stays only where a rich chief has work for them (see `has_use`).
/// The head's own stay first, and the least use, last in each of `kept`, go first.
fn part_with_spare(world: &mut World, kept: &mut BTreeMap<SimId, Vec<SimId>>, extra: usize) {
    let chief = world.tribe.chief.filter(|_| world.tribe.chiefdom);
    let chiefs = chief.map(|c| followed(world, c));
    let mut employers: Vec<(SimId, bool, SimId)> = kept.keys().map(|&e| (followed(world, e), Some(e) != chief && followed(world, e) != e, e)).collect();
    employers.sort_unstable();
    let mut fed: BTreeMap<SimId, usize> = BTreeMap::new();
    let mut of_a_kind: BTreeMap<(SimId, Role), usize> = BTreeMap::new();
    let mut chiefs_own: BTreeSet<Role> = BTreeSet::new();
    for (head, _, employer) in employers {
        let most = if chiefs == Some(head) { CHIEFS_RETAINERS } else { HEADS_RETAINERS };
        let fed = fed.entry(head).or_default();
        let theirs = kept.get_mut(&employer).expect("one of them");
        let mut i = 0;
        while i < theirs.len() {
            let id = theirs[i];
            let Some(role) = world.sim(id).role.filter(|&r| r != Role::Fighter) else { i += 1; continue };
            let same = of_a_kind.entry((head, role)).or_default();
            // The chief's own second priest or scribe was taken on for the work there is.
            let own_second = Some(employer) == chief && !chiefs_own.insert(role) && role != Role::Smith;
            let spare = *same == 0 || own_second
                || chief.is_some_and(|c| chiefs == Some(head) && has_use(world, &world.tribe, c, role, (*fed + i, *same)));
            if spare {
                *same += 1;
                i += 1;
            } else {
                theirs.remove(i);
                let_go(world, id);
                world.stats.specialists.let_go += 1;
            }
        }
        let places = if Some(employer) == chief { extra } else { 0 };
        let scaled = hosts::on(world);
        let mut fighters = if scaled { theirs.iter().filter(|&&id| is_fighter(world.sim(id))).count() } else { 0 };
        while *fed + theirs.len() - places.min(fighters) > most && !theirs.is_empty() {
            let spare = if fighters > places { theirs.iter().rposition(|&id| is_fighter(world.sim(id))) } else { None };
            let id = theirs.remove(spare.unwrap_or(theirs.len() - 1));
            if scaled && is_fighter(world.sim(id)) {
                fighters -= 1;
            }
            let_go(world, id);
            world.stats.specialists.let_go += 1;
        }
        *fed += theirs.len() - places.min(fighters);
    }
}

/// Those who feed specialists are looked up to for the court they keep.
fn hold_court(world: &mut World) {
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        let (Some(role), Some(employer), true) = (s.role, s.retainer_of, s.alive) else { continue };
        let gain = role.court_prestige();
        world.holdings_mut(employer).prestige += gain;
        world.stats.specialists.court_prestige += gain as f64;
    }
}

/// Whether an employer who feeds `has` specialists, `same` of them of a kind,
/// has a use for another of that kind, whose keep they can afford (see `at_hand`). One smith,
/// priest or scribe is enough for anyone but a rich chief with a great deal for
/// the last two to do.
fn has_use(world: &World, tribe: &Tribe, employer: SimId, role: Role, (has, same): (usize, usize)) -> bool {
    if role == Role::Fighter || same == 0 {
        return true;
    }
    let chief = tribe.chiefdom && tribe.chief == Some(employer);
    // A people with feasts for several gods can do with a priest for more of them, as it grows.
    let gods = if role == Role::Priest { calendar::feasted(tribe) } else { 0 };
    if same > 1 && same >= gods || !chief || !can_spare(world, employer, SECOND_RESERVE * (has + 1) as f32) {
        return false;
    }
    let adults = || tribe.members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult());
    match role {
        Role::Priest => {
            let monuments = tribe.cells.iter().filter(|&&c| world.land.monument[c].as_ref().is_some_and(|m| m.raised)).count();
            monuments >= PRIESTS_MONUMENTS * same || adults().filter(|s| pantheon::among(s, tribe) >= 0.5).count() >= PRIESTS_FLOCK * same
        }
        Role::Scribe => {
            let (titled, untitled) = writing::estate(world, tribe);
            titled + untitled >= SCRIBES_PLOTS || tribe.records >= FEW_RECORDS && adults().count() >= SCRIBES_PEOPLE
        }
        _ => false,
    }
}

/// A specialist of the active tribe loses their place. If they are free to go
/// where they like, they look for another one this month.
fn let_go(world: &mut World, id: SimId) {
    let s = world.sim(id);
    // A fighter with comrades here stays with them.
    let stays = is_fighter(s) && warbands::of(world, id).is_some();
    if let Some(role) = s.role.filter(|_| !stays && s.alive && !s.is_bound(world.month) && world.tribe.chief != Some(id)) {
        world.seeking_work.push((world.tribe.id, id, role));
    }
    release(world, id);
}

/// How many ordinary specialists a tribe has the people and the towns for,
/// beyond those already retained in those places. The tribe need not be active.
pub(crate) fn room(world: &World, cells: &[usize], members: &[SimId], retained: usize) -> usize {
    let adults = members.iter().filter(|&&id| world.sim(id).alive && world.sim(id).is_adult()).count();
    (adults / ADULTS_EACH + urban::towns_on(world, cells)).saturating_sub(retained)
}

/// Those in a tribe with more than enough food around them to feed specialists:
/// a chief whose network does well, then the heads of wealthy networks.
fn employers(world: &World, tribe: &Tribe) -> Vec<SimId> {
    let chief = tribe.chief.filter(|_| tribe.chiefdom);
    let networks = networks(world, tribe);
    let provides = |c: &SimId| networks.0.get(c).is_some_and(|&each| each >= WELL_OFF);
    let mut employers: Vec<SimId> = chief.into_iter().filter(provides).collect();
    employers.extend(wealthy_of(world, networks).into_iter().filter(|&id| Some(id) != chief));
    employers
}

fn royal_fighters(world: &World, members: &[SimId], chief: SimId) -> usize {
    members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.retainer_of == Some(chief) && is_fighter(s)).count()
}

/// Whether there is a place at this table for another specialist, in the
/// ordinary court or on the chief's rolls. Everyone costs the same reserve.
fn feeding_slots(world: &World, tribe: &Tribe, members: &[SimId], employer: SimId, has: usize, (extra, fighters): (usize, usize)) -> (bool, bool) {
    let chief = tribe.chiefdom && tribe.chief == Some(employer);
    let (most, each) = if chief { (CHIEFS_RETAINERS, HIRE_RESERVE) } else { (HEADS_RETAINERS, HEADS_RESERVE) };
    let dedicated = extra.min(fighters);
    if has - dedicated >= most && fighters >= extra || !can_employ(world, members, employer) || !can_spare(world, employer, each * (has + 1) as f32) {
        return (false, false);
    }
    let ordinary = at_hand(world, members, employer, None, has) - dedicated < most;
    (ordinary, fighters < extra)
}

/// Whether an employer can feed another ordinary specialist. `members` is sorted.
pub(crate) fn can_feed_more(world: &World, tribe: &Tribe, members: &[SimId], employer: SimId, has: usize) -> bool {
    let extra = if tribe.chief == Some(employer) { hosts::extra_fighters(world, tribe) } else { 0 };
    let fighters = if extra > 0 { royal_fighters(world, members, employer).min(has) } else { 0 };
    feeding_slots(world, tribe, members, employer, has, (extra, fighters)).0
}

/// The chief and the heads of wealthy networks each take on at most one more.
fn hire(world: &mut World, members: &[SimId], kept: &BTreeMap<SimId, Vec<SimId>>, extra: usize) {
    let chief = world.tribe.chief;
    let fighters = if extra > 0 { royal_fighters(world, members, chief.expect("chief's rolls")) } else { 0 };
    let ordinary = kept.values().map(Vec::len).sum::<usize>() - extra.min(fighters);
    let mut room = room(world, &world.tribe.cells, members, ordinary);
    for employer in employers(world, &world.tribe) {
        let has = kept.get(&employer).map_or(&[][..], |r| &r[..]);
        let rolls = if chief == Some(employer) { (extra, fighters) } else { (0, 0) };
        let (ordinary, military) = feeding_slots(world, &world.tribe, members, employer, has.len(), rolls);
        let ordinary = ordinary && room > 0;
        if !(ordinary || military) || !world.specialist_rng.gen_bool(HIRE_RATE) {
            continue;
        }
        let fighter = || best_fighter(world, members, employer).map(|id| (id, Role::Fighter));
        if !ordinary {
            if let Some((id, role)) = fighter() {
                take_on(world, employer, id, role);
            }
            continue;
        }
        let of = |role: Role| at_hand(world, members, employer, Some(role), has.iter().filter(|&&r| world.sim(r).role == Some(role)).count());
        let smith = if of(Role::Smith) > 0 { None } else { best_smith(world, members, employer) };
        let priest = if of(Role::Priest) > 0 { None } else { best_priest(world, members, employer) };
        let (smith, priest) = (smith.map(|id| (id, Role::Smith)), priest.map(|id| (id, Role::Priest)));
        // The truly devout look for a priest before anyone else.
        let first = if world.tribe.customs[culture::FAITH] >= belief::DEVOUT { priest.or(smith) } else { smith.or(priest) };
        let scribe = || if of(Role::Scribe) > 0 { None } else { best_scribe(world, members, employer) };
        let first = first.or_else(|| scribe().map(|id| (id, Role::Scribe)));
        // Where few can write, a chief with no records to speak of and someone to
        // keep them takes them on second, before anyone else gets the place.
        let lacks_records = world.cfg.castes && world.tribe.chief == Some(employer) && !has.is_empty() && world.tribe.records < FEW_RECORDS;
        let clerk = if lacks_records { scribe().map(|id| (id, Role::Scribe)) } else { None };
        let first = clerk.or(first);
        // A captain keeps some of their own people under arms before looking for
        // more of any other kind; one who can feed but one feeds a fighter.
        let armed = of(Role::Fighter);
        let one = world.tribe.chief != Some(employer);
        let arms = armed < RETINUE && (one || !has.is_empty()) && warbands::led_by(world, employer).is_some();
        let first = if arms && clerk.is_none() { fighter().or(first) } else { first };
        // One of each will do before a second priest, and then a second scribe.
        let second = |role: Role| of(role) > 0 && has_use(world, &world.tribe, employer, role, (has.len(), of(role)));
        let another = || {
            let priest = second(Role::Priest).then(|| best_priest(world, members, employer)).flatten().map(|id| (id, Role::Priest));
            priest.or_else(|| second(Role::Scribe).then(|| best_scribe(world, members, employer)).flatten().map(|id| (id, Role::Scribe)))
        };
        let chosen = first.or_else(another).or_else(fighter);
        let Some((id, role)) = chosen else { continue };
        take_on(world, employer, id, role);
        if role != Role::Fighter || !military {
            room -= 1;
        }
    }
}

/// Those of `able` who are not going hungry, or all if everyone is: someone
/// starving is slow to be of any use.
fn fed_first(world: &World, able: Vec<SimId>) -> Vec<SimId> {
    let fed: Vec<SimId> = able.iter().copied().filter(|&id| world.sim(id).starvation <= 0.0).collect();
    if fed.is_empty() { able } else { fed }
}

/// Someone starts to live by a craft or by arms, at another's table.
pub fn take_on(world: &mut World, employer: SimId, id: SimId, role: Role) {
    let leaves_mine = world.cfg.leave_the_mine;
    let s = world.sim_mut(id);
    (s.role, s.service, s.retainer_of) = (Some(role), 1.0, Some(employer));
    // Fields and herds are left to their household from the first day.
    (s.farming, s.herding, s.crafted) = (0.0, 0.0, 0.0);
    // So is a mine, or they would be away more than a whole month.
    if leaves_mine {
        s.mining = 0.0;
    }
    // Things begun for themselves are left lying.
    s.project = s.project.filter(|p| p.payer.is_some());
    match role {
        Role::Smith => world.stats.specialists.smiths_hired += 1,
        Role::Fighter => world.stats.specialists.fighters_hired += 1,
        Role::Priest => world.stats.specialists.priests_hired += 1,
        Role::Scribe => world.stats.specialists.scribes_hired += 1,
    }
    if role == Role::Fighter {
        warbands::enlist(world, employer, id);
    }
}

/// Whether someone leads thieves, a boss among them.
fn leads_gang(world: &World, id: SimId) -> bool {
    world.sim(id).crew.is_some_and(|c| world.crews[c as usize].leader == id)
}

/// Those at whose table any of `members` lives, sorted.
fn hosts(world: &World, members: &[SimId]) -> Vec<SimId> {
    let mut hosts: Vec<SimId> = members.iter().filter_map(|&m| world.sim(m).retainer_of).collect();
    hosts.sort_unstable();
    hosts
}

/// Whether someone in a tribe could give up finding food to work for another. `hosts` are
/// those who feed anyone there.
fn eligible(world: &World, tribe: &Tribe, hosts: &[SimId], id: SimId) -> bool {
    let s = world.sim(id);
    // Nobody leaves small children without anyone to find them food.
    let alone = s.partner.is_none_or(|p| !world.sim(p).alive);
    let needed = || alone && s.children.iter().map(|&c| world.sim(c)).any(|c| c.alive && c.is_born() && !c.is_adult());
    s.alive
        && s.is_adult()
        && !s.sits_out
        && s.role.is_none()
        && s.retainer_of.is_none()
        && !s.is_bound(world.month)
        && tribe.chief != Some(id)
        && !leads_gang(world, id)
        && warbands::led_by(world, id).is_none()
        && !needed()
        && hosts.binary_search(&id).is_err()
}

/// Those in the active tribe who could work for `employer`, who camp with them.
fn candidates(world: &World, members: &[SimId], employer: SimId) -> impl Iterator<Item = SimId> {
    let hosts = hosts(world, &world.tribe.members);
    members.iter().copied().filter(move |&id| id != employer && camp::same(world, employer, id) && eligible(world, &world.tribe, &hosts, id))
}

/// Everything someone knows how to make.
fn crafts(world: &World, id: SimId) -> impl Iterator<Item = Artifact> {
    let knows = world.sim(id).knows;
    Artifact::ALL.into_iter().filter(move |a| tech::knows(knows, a.tech()))
}

/// The best hand at crafts who knows how to make something.
fn best_smith(world: &World, members: &[SimId], employer: SimId) -> Option<SimId> {
    let able = candidates(world, members, employer).filter(|&id| crafts(world, id).next().is_some()).collect();
    skills::best(world, fed_first(world, able).into_iter(), skills::CRAFTING)
}

/// Whoever is most given to a faith, where people care for rites: one who
/// shares the faith of those they would lead, if there is any.
fn best_priest(world: &World, members: &[SimId], employer: SimId) -> Option<SimId> {
    if !world.cfg.belief || !belief::wants_priests(&world.tribe) {
        return None;
    }
    let able: Vec<SimId> = candidates(world, members, employer)
        .filter(|&id| !crate::living::is(world, id) && belief::called(world.sim(id)) && pantheon::theirs(&world.tribe, world.sim(id).faith))
        // Work begun for others is finished first.
        .filter(|&id| world.sim(id).project.is_none_or(|p| p.payer.is_none()))
        .collect();
    // The more worship a god, and the fewer serve it already, the more use there is for a priest of it.
    let mut wanted: Vec<(u32, f32)> = Vec::new();
    let mut calling = |id: SimId| {
        let faith = world.sim(id).faith;
        let known = wanted.iter().find(|x| x.0 == faith).map(|x| x.1);
        let wants = known.unwrap_or_else(|| {
            wanted.push((faith, pantheon::wanted(world, faith)));
            wanted[wanted.len() - 1].1
        });
        belief::calling(world.sim(id)) * nobility::ordained(world, id) * wants
    };
    let called = fed_first(world, able).into_iter().map(|id| (calling(id), id)).reduce(|a, b| if b.0 > a.0 { b } else { a });
    called.map(|x| x.1)
}

/// Whoever is best suited to keep the records, of those who can write. Only a
/// chief's people have any to keep.
fn best_scribe(world: &World, members: &[SimId], employer: SimId) -> Option<SimId> {
    if !world.cfg.writing || !world.tribe.chiefdom {
        return None;
    }
    let able: Vec<SimId> = candidates(world, members, employer)
        // Work begun for others is finished first.
        .filter(|&id| writing::literate(world.sim(id)) && world.sim(id).project.is_none_or(|p| p.payer.is_none()))
        .collect();
    let learning = |id: SimId| writing::learning(world.sim(id));
    fed_first(world, able).into_iter().reduce(|a, b| if learning(b) > learning(a) { b } else { a })
}

/// The strongest whom custom lets fight, a captain's own comrades before any others.
fn best_fighter(world: &World, members: &[SimId], employer: SimId) -> Option<SimId> {
    let division = world.tribe.customs[culture::DIVISION];
    let power = |id: SimId| social::fighting_power(world, world.sim(id), division);
    let able = candidates(world, members, employer)
        // Work begun for others is finished first.
        .filter(|&id| world.sim(id).project.is_none_or(|p| p.payer.is_none()) && power(id) > 0.0)
        .collect::<Vec<_>>();
    let sworn: Vec<SimId> = able.iter().copied().filter(|&id| warbands::led_by(world, employer).is_some() && warbands::comrades(world, id, employer)).collect();
    let able = if sworn.is_empty() { able } else { sworn };
    fed_first(world, able).into_iter().reduce(|a, b| if power(b) > power(a) { b } else { a })
}

/// Specialists let go this month offer their services to the neighbouring
/// tribes, those with the most food first (a priest to those of their own
/// faith, then to the most devout). Whoever is taken on brings their
/// household along, and the rest go back to finding food at home. Runs while
/// every tribe is in its place.
pub fn seek_service(world: &mut World) {
    if !world.cfg.specialists {
        return;
    }
    for (from, id, role) in std::mem::take(&mut world.seeking_work) {
        if role == Role::Priest && crate::living::is(world, id) { continue; }
        // They may have died, been carried off, left or found work since.
        let Some(a) = world.tribe_index(from) else { continue };
        let tribe = &world.tribes[a];
        let paid_work = world.sim(id).project.as_ref().is_some_and(|p| p.payer.is_some());
        if !tribe.members.contains(&id) || world.month < world.sim(id).settled_until || paid_work || !eligible(world, tribe, &hosts(world, &tribe.members), id) {
            continue;
        }
        let household = intertribal::household(world, a, id);
        if ties_at_home(world, tribe, id, &household) {
            continue;
        }
        let mut hosts: Vec<(usize, SimId)> = world
            .neighbouring_tribes(&tribe.cells, from)
            .into_iter()
            .filter(|&to| world.relation(from, to) >= HOSTILE)
            .filter_map(|to| world.tribe_index(to))
            .filter_map(|b| opening(world, &world.tribes[b], id, role).map(|employer| (b, employer)))
            .collect();
        hosts.sort_by(|x, y| reserve(world, y.1).total_cmp(&reserve(world, x.1)));
        if role == Role::Priest {
            let faith = world.sim(id).faith;
            let draw = |b: usize| (pantheon::theirs(&world.tribes[b], faith), world.tribes[b].customs[culture::FAITH]);
            hosts.sort_by(|x, y| {
                let (x, y) = (draw(x.0), draw(y.0));
                y.0.cmp(&x.0).then(y.1.total_cmp(&x.1))
            });
        }
        for (b, employer) in hosts {
            let chance = welcome(world, &world.tribes[b], employer, id, role);
            if world.specialist_rng.gen_bool(chance) {
                enter_abroad(world, (a, b), &household, employer, role);
                break;
            }
        }
    }
}

/// Whether a specialist's household has someone who won't leave: a chief, whom
/// `household` leaves out, someone who lives at another's table or feeds others
/// at their own, or who leads a gang.
fn ties_at_home(world: &World, tribe: &Tribe, id: SimId, household: &[SimId]) -> bool {
    let weds_chief = |h: SimId| crate::marriage::spouses(world.sim(h)).into_iter().any(|p| tribe.chief == Some(p));
    let hosts = hosts(world, &tribe.members);
    let stays = |h: SimId| h != id && (world.sim(h).role.is_some() || hosts.binary_search(&h).is_ok() || leads_gang(world, h));
    household.iter().any(|&h| weds_chief(h) || stays(h))
}

/// Who in a tribe that holds land could take on a stranger, by the same rules
/// as for their own people: of several, the one with the most food.
fn opening(world: &World, tribe: &Tribe, id: SimId, role: Role) -> Option<SimId> {
    let of_use = match role {
        Role::Smith => crafts(world, id).next().is_some(),
        Role::Fighter => culture::fights(world.sim(id), tribe.customs[culture::DIVISION]) > 0.0,
        Role::Priest => world.cfg.belief && belief::wants_priests(tribe),
        Role::Scribe => world.cfg.writing && tribe.chiefdom && writing::literate(world.sim(id)),
    };
    if tribe.outcast.is_some() || !of_use {
        return None;
    }
    let mut members = tribe.members.clone();
    members.sort_unstable();
    let retained: Vec<&Sim> = members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && s.retainer_of.is_some()).collect();
    let extra = hosts::extra_fighters(world, tribe);
    let fighters = if extra > 0 { royal_fighters(world, &members, tribe.chief.expect("chief's rolls")) } else { 0 };
    let room = room(world, &tribe.cells, &members, retained.len() - extra.min(fighters));
    if room == 0 && (role != Role::Fighter || fighters >= extra) {
        return None;
    }
    employers(world, tribe)
        .into_iter()
        .filter(|&e| {
            let theirs = || retained.iter().filter(|s| s.retainer_of == Some(e));
            let same = theirs().filter(|s| s.role == Some(role)).count();
            let counts = (theirs().count(), at_hand(world, &members, e, Some(role), same));
            let rolls = if tribe.chief == Some(e) { (extra, fighters) } else { (0, 0) };
            let (ordinary, military) = feeding_slots(world, tribe, &members, e, counts.0, rolls);
            (ordinary && room > 0 || military && role == Role::Fighter) && has_use(world, tribe, e, role, counts)
        })
        .reduce(|x, y| if reserve(world, y) > reserve(world, x) { y } else { x })
}

pub(crate) fn priesthood(world: &World, id: SimId) -> Option<(SimId, f64)> {
    let t = &world.tribe;
    let s = world.sim(id);
    if !world.cfg.specialists || !belief::called(s) || !pantheon::theirs(t, s.faith)
        || s.project.is_some_and(|p| p.payer.is_some()) || !eligible(world, t, &hosts(world, &t.members), id) {
        return None;
    }
    let e = opening(world, t, id, Role::Priest)?;
    (e != id && camp::same(world, e, id)).then(|| (e, welcome(world, t, e, id, Role::Priest)))
}

/// Chance that an employer in another tribe takes on a specialist who asks.
fn welcome(world: &World, tribe: &Tribe, employer: SimId, id: SimId, role: Role) -> f64 {
    let s = world.sim(id);
    let skill = match role {
        Role::Smith => s.skills[skills::CRAFTING],
        Role::Fighter => s.skills[skills::FIGHTING],
        // They are judged by how devout they are, and how well thought of.
        Role::Priest => (belief::calling(s) + standing(s) / RANK_STANDING).min(1.0),
        Role::Scribe => writing::learning(s),
    };
    let creed = match role {
        Role::Priest if pantheon::theirs(tribe, s.faith) => WELCOME_FAITH,
        Role::Priest => -WELCOME_FAITH,
        _ => 0.0,
    };
    let known = tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive).fold(0, |all, s| all | s.knows);
    let new_craft = match role {
        Role::Smith => crafts(world, id).any(|a| !tech::knows(known, a.tech())),
        Role::Scribe => !tech::knows(known, Tech::Writing),
        _ => false,
    };
    let chance = WELCOME
        + WELCOME_OPEN * intertribal::openness(world, employer)
        + WELCOME_SKILL * skill as f64
        + if new_craft { WELCOME_CRAFT } else { 0.0 }
        + creed;
    chance.clamp(0.0, 1.0)
}

/// The first of `household` goes to serve someone in another tribe (`a` to `b`)
/// and the rest come along. Their fields stay with whoever would inherit them.
fn enter_abroad(world: &mut World, (a, b): (usize, usize), household: &[SimId], employer: SimId, role: Role) {
    let (id, from, to) = (household[0], world.tribes[a].id, world.tribes[b].id);
    farm::leave_behind(world, a, household);
    intertribal::move_household(world, a, b, household, employer);
    take_on(world, employer, id, role);
    if hosts::on(world) && role == Role::Fighter && world.tribes[b].chiefdom && world.tribes[b].chief == Some(employer) {
        let fighters = royal_fighters(world, &world.tribes[b].members, employer) as u32;
        world.stats.hosts.royal_fighters = world.stats.hosts.royal_fighters.max(fighters);
    }
    world.stats.specialists.migrated += 1;
    let trade = match role {
        Role::Smith => "smith",
        Role::Fighter => "fighter",
        Role::Priest => "priest",
        Role::Scribe => "scribe",
    };
    let text = format!("{}, a {trade} of the {}, went to serve {} of the {}", person(id), people(from), person(employer), people(to));
    world.chronicle(ChronicleKind::Tribe, 1, from, text);
}

/// What someone is paid a month: more if they are big enough to need it.
pub fn wage(world: &World, id: SimId) -> f32 {
    WAGE.max(food::need(world, id) + rest::TRAIN_FOOD)
}

/// Food someone owes their specialists each month.
pub fn wage_bill(world: &World, head: SimId) -> f32 {
    let theirs = world.tribe.members.iter().filter(|&&id| world.sim(id).retainer_of == Some(head) && world.sim(id).alive);
    theirs.map(|&id| wage(world, id)).sum()
}

/// Specialists get their month's food from their employer's store, or failing
/// that from their grain. Returns what each of `members` was paid.
pub fn pay_retainers(world: &mut World, members: &[SimId]) -> Vec<f32> {
    let mut paid = vec![0.0; members.len()];
    if !world.cfg.specialists {
        return paid;
    }
    for (&id, paid) in members.iter().zip(&mut paid) {
        let (s, month) = (world.sim(id), world.month);
        let Some(employer) = s.retainer_of.filter(|&e| s.role.is_some() && !s.is_bound(month) && world.sim(e).alive && world.sim(e).tribe == s.tribe) else {
            continue;
        };
        let wage = wage(world, id);
        let payer = crate::household::owner(world, employer);
        let e = world.sim_mut(payer);
        let from_store = wage.min(e.store);
        let from_grain = (wage - from_store).min(e.grain);
        e.store -= from_store;
        e.grain -= from_grain;
        *paid = from_store + from_grain;
        world.stats.specialists.wages += *paid;
        // Only those who have had their food get anything besides.
        if *paid >= wage {
            guilds::stipend(world, employer, id);
        }
    }
    paid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genes::Trait;
    use crate::network;
    use crate::social::Factions;
    use crate::world::Config;

    /// Everything on but specialists. Later additions belong here switched off.
    fn before() -> Config {
        Config {
            years: 0,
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
            guilds: false,
            ..Config::flat().lawful()
        }
    }

    /// Fed adults of one tribe, everyone their own head.
    fn world(n: u32) -> (World, Vec<SimId>) {
        let cfg = Config {
            capacity: 300.0,
            grid: 4,
            founding_tribes: 1,
            starting_population: n,
            challenges: false,
            crime: false,
            spoilage: 0.0,
            camps: false,
            nutrition: false,
            disease: false,
            ancestors: false,
            breakups: false,
            specialists: true,
            ..before()
        };
        let mut w = World::new(cfg, 6);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.tribe.customs[culture::DIVISION] = 0.0;
        for &id in &m {
            let s = w.sim_mut(id);
            (s.starvation, s.age, s.foraged) = (-1.0, 300, 3.0);
            for t in [Trait::Generosity, Trait::Ambition, Trait::Loyalty] {
                s.traits.set(t, 50.0);
            }
        }
        (w, m)
    }

    fn follow(w: &mut World, clients: &[SimId], patron: SimId) {
        for &c in clients {
            w.sim_mut(c).patron = Some(patron);
        }
    }

    /// Everyone eats as much as most people do.
    fn average_build(w: &mut World, m: &[SimId]) {
        for &id in m {
            for t in [Trait::Strength, Trait::Constitution] {
                w.sim_mut(id).traits.set(t, 50.0);
            }
        }
    }

    fn stock(w: &mut World, each: f32) {
        for id in w.tribe.members.clone() {
            w.sim_mut(id).store = each;
        }
    }

    #[test]
    fn without_a_surplus_nobody_becomes_chief_or_takes_tribute() {
        let (mut w, m) = world(12);
        follow(&mut w, &m[1..5], m[0]);
        for month in 0..36 {
            w.month = month;
            stock(&mut w, 0.9 * CHIEFDOM_FORM);
            politics::politics_stage(&mut w);
            assert!(!w.tribe.chiefdom && w.tribe.chief.is_none());
            food::food_stage(&mut w);
        }
        // Not even someone who already called themselves chief could collect any.
        w.tribe.chief = Some(m[0]);
        stock(&mut w, 0.0);
        food::food_stage(&mut w);
        assert_eq!((w.stats.tribute_asked, w.stats.tribute_paid, w.stats.claims), (0.0, 0.0, 0));
        assert_eq!(w.stats.chiefless_months, 36);
        w.tribe.chief = None;
        assert!(!politics::seat_winner(&mut w, m[0]), "nor can a fight put anyone in a seat there isn't");
        w.cfg.specialists = false;
        assert!(politics::seat_winner(&mut w, m[0]));
    }

    #[test]
    fn a_lasting_surplus_makes_a_chiefdom_and_lasting_want_ends_it() {
        let (mut w, m) = world(12);
        w.month = 1;
        follow(&mut w, &m[1..6], m[0]);
        let mut waited = 0;
        while w.tribe.chief.is_none() {
            stock(&mut w, 2.0 * CHIEFDOM_FORM);
            politics::politics_stage(&mut w);
            w.month += 1;
            waited += 1;
            assert!(waited < 120, "somebody leads in the end");
        }
        assert!(waited > 6, "one good month is not enough: {waited}");
        assert!(w.tribe.chiefdom && w.stats.specialists.chiefdoms_formed == 1);
        food::food_stage(&mut w);
        assert!(w.stats.tribute_paid > 0.0);

        // Between the two thresholds nothing changes.
        let between = (CHIEFDOM_FORM + CHIEFDOM_LAPSE) / 2.0;
        w.tribe.surplus = between;
        stock(&mut w, between);
        politics::politics_stage(&mut w);
        assert!(w.tribe.chief.is_some());

        // Nor does a year of want cost a chief the seat, but some more does.
        for month in 0..12 + BIG_MAN_LAPSE {
            assert!(month >= 12 || w.tribe.chief.is_some(), "{month}");
            for &id in &m {
                // Nobody stays in the seat long enough to be sure of it.
                w.sim_mut(id).rank = 0.0;
            }
            stock(&mut w, 0.0);
            politics::politics_stage(&mut w);
            w.month += 1;
        }
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none() && w.tribe.policy == Policy::Merit);
        assert_eq!(w.stats.specialists.chiefdoms_lapsed, 1);
        assert_eq!(w.stats.reigns.len(), 1);
        assert!(w.reigns.iter().all(|r| r.3.is_some()));
        assert!(m.iter().all(|&id| w.sim(id).taken == 0.0));
        assert!(m[1..6].iter().any(|&id| w.sim(id).patron.is_some()), "the networks are still there");
        let paid = w.stats.tribute_paid;
        food::food_stage(&mut w);
        assert_eq!(w.stats.tribute_paid, paid);
    }

    /// A tribe with nothing in store under a chief of no rank, of whom it has
    /// long had one.
    fn poor_chiefdom() -> (World, Vec<SimId>) {
        let (mut w, m) = world(12);
        w.month = 100;
        follow(&mut w, &m[1..6], m[0]);
        (w.tribe.chief, w.tribe.last_chief, w.tribe.chief_since) = (Some(m[0]), Some(m[0]), 50);
        w.reigns.push((w.tribe.id, m[0], 50, None));
        (w.tribe.chiefdom, w.tribe.surplus) = (true, 0.0);
        stock(&mut w, 0.0);
        (w, m)
    }

    fn a_field(cell: usize) -> crate::farm::Field {
        crate::farm::Field { cell, plots: 2, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }
    }

    #[test]
    fn nobody_takes_an_empty_seat_in_want() {
        for heir in [false, true] {
            for lean in [true, false] {
                let (mut w, m) = poor_chiefdom();
                // Not even someone with rank, or among people with fields.
                w.sim_mut(m[1]).rank = 1.0;
                w.sim_mut(m[1]).fields = vec![a_field(w.tribe.cells[0])];
                w.sim_mut(m[2]).taken = 1.0;
                (w.tribe.lean_months, w.tribe.concession_until, w.tribe.policy) = (5, 200, Policy::Equal);
                politics::end_reign(&mut w);
                w.tribe.seat_heir = heir.then_some(m[1]);
                if !lean {
                    w.tribe.surplus = 1.1 * CHIEFDOM_LAPSE;
                    stock(&mut w, 1.1 * CHIEFDOM_LAPSE);
                    politics::politics_stage(&mut w);
                    assert!(w.tribe.chiefdom && w.stats.specialists.chiefdoms_lapsed == 0);
                    assert_eq!(w.stats.successions + w.stats.claims, 1, "with enough in store the seat is filled as ever");
                    assert_eq!(w.tribe.lean_months, 0);
                    continue;
                }
                politics::politics_stage(&mut w);
                let t = &w.tribe;
                assert!(!t.chiefdom && t.chief.is_none() && t.seat_heir.is_none() && t.last_chief.is_none());
                assert_eq!((t.lean_months, t.concession_until, t.policy), (0, 0, Policy::Merit));
                assert_eq!((w.sim(m[2]).pays, w.sim(m[2]).taken), (1.0, 0.0));
                assert_eq!((w.stats.successions, w.stats.claims, w.stats.specialists.chiefdoms_lapsed), (0, 0, 1));
                let news = w.chronicle.iter().find(|e| e.text.contains("nobody took the seat")).expect("news");
                assert!(news.text.starts_with(&format!("With {} gone and little in store", person(m[0]))), "{}", news.text);
            }
        }
        // A seat nobody ever sat in is not missed.
        let (mut w, _) = poor_chiefdom();
        (w.tribe.chief, w.tribe.last_chief) = (None, None);
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom);
        assert!(w.chronicle.last().expect("news").text.contains("too little left in store to live under a chief"));
    }

    #[test]
    fn an_entrenched_chief_outlasts_famine_but_their_specialists_do_not() {
        type Hold = fn(&mut World, &[SimId]);
        let holds: [(&str, Hold); 3] = [
            ("rank", |w, m| w.sim_mut(m[0]).rank = ENTRENCHED_RANK),
            ("fields", |w, m| w.sim_mut(m[7]).fields = vec![a_field(w.tribe.cells[0])]),
            ("herds", |w, m| w.sim_mut(m[7]).herd[0] = 3.0),
        ];
        for (what, hold) in holds {
            let (mut w, m) = poor_chiefdom();
            hold(&mut w, &m);
            take_on(&mut w, m[0], m[8], Role::Smith);
            take_on(&mut w, m[0], m[9], Role::Fighter);
            w.tribe.lean_months = BIG_MAN_LAPSE - 1;
            for _ in 0..5 * BIG_MAN_LAPSE {
                update_chiefdom(&mut w);
                manage_retainers(&mut w);
                w.month += 1;
                assert!(w.tribe.chiefdom && w.tribe.chief == Some(m[0]) && w.tribe.lean_months == 0, "{what}");
            }
            assert!(w.sim(m[8]).role.is_none() && w.sim(m[9]).role.is_none(), "{what}");
            assert_eq!((w.stats.specialists.shock_collapses, w.stats.specialists.chiefdoms_lapsed), (2, 0), "{what}");
            // Once they are gone, so is the chiefdom.
            politics::end_reign(&mut w);
            update_chiefdom(&mut w);
            assert!(!w.tribe.chiefdom, "{what}");
        }
    }

    #[test]
    fn what_waits_in_an_empty_seat_is_still_put_by() {
        for privy in [false, true] {
            let (mut w, m) = poor_chiefdom();
            (w.cfg.privy, w.cfg.hierarchy) = (privy, true);
            // Just enough to live under a chief, and most of it in the ruler's store.
            w.tribe.surplus = 1.01 * CHIEFDOM_LAPSE;
            w.sim_mut(m[0]).store = 1.1 * CHIEFDOM_LAPSE * m.len() as f32;
            w.sim_mut(m[0]).alive = false;
            politics::chief_died(&mut w);
            assert_eq!(w.vaults.len(), privy as usize);
            if !privy {
                w.sim_mut(m[1]).store = std::mem::take(&mut w.sim_mut(m[0]).store);
            }
            w.tribe.seat_heir = Some(m[1]);
            w.tribe.members.retain(|&x| x != m[0]);
            for _ in 0..3 {
                update_chiefdom(&mut w);
            }
            assert!(w.tribe.chiefdom && w.stats.specialists.chiefdoms_lapsed == 0, "{privy}");
            politics::install_chief(&mut w, m[1]);
            assert!(w.vaults.is_empty() && w.sim(m[1]).store > CHIEFDOM_LAPSE * m.len() as f32);
        }
    }

    #[test]
    fn wanderers_drift_away_from_a_chief_after_two_lean_years() {
        let (mut w, m) = poor_chiefdom();
        // Fields on another people's land hold nobody here.
        let lost = w.tribe.cells[0];
        w.land.owner[lost] = w.tribe.id + 1;
        w.sim_mut(m[3]).fields = vec![a_field(lost)];
        w.sim_mut(m[0]).rank = 0.9 * ENTRENCHED_RANK;
        let lean = |w: &mut World, months: u16| {
            for _ in 0..months {
                w.tribe.surplus = 0.0;
                update_chiefdom(w);
                w.month += 1;
            }
        };
        lean(&mut w, BIG_MAN_LAPSE - 1);
        assert!(w.tribe.chiefdom && w.tribe.chief == Some(m[0]) && w.tribe.lean_months == BIG_MAN_LAPSE - 1);
        // One better month and they start counting again.
        w.tribe.surplus = 2.0 * CHIEFDOM_LAPSE;
        update_chiefdom(&mut w);
        assert_eq!(w.tribe.lean_months, 0);
        lean(&mut w, BIG_MAN_LAPSE - 1);
        assert!(w.tribe.chief == Some(m[0]) && w.stats.specialists.chiefdoms_lapsed == 0);
        lean(&mut w, 1);
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none() && w.tribe.last_chief.is_none() && w.tribe.lean_months == 0);
        assert_eq!((w.stats.specialists.chiefdoms_lapsed, w.stats.reigns.len()), (1, 1));
        assert!(w.reigns.iter().all(|r| r.3.is_some()));
        let text = &w.chronicle.last().expect("news").text;
        assert!(text.starts_with("After two lean years, the ") && text.ends_with(&person(m[0])), "{text}");
    }

    #[test]
    fn a_miner_taken_on_leaves_the_mine_for_the_rest_of_the_month() {
        for leaves in [true, false] {
            let (mut w, m) = world(4);
            w.cfg.leave_the_mine = leaves;
            w.sim_mut(m[1]).mining = crate::mining::FREE_TIME;
            take_on(&mut w, m[0], m[1], Role::Smith);
            let s = w.sim(m[1]);
            assert_eq!(s.away() <= 1.0, leaves, "away {}", s.away());
        }
    }

    #[test]
    fn specialists_live_off_their_employer_until_the_food_runs_out() {
        let (mut w, m) = world(12);
        let (employer, smith, fighter) = (m[0], m[1], m[2]);
        // One who pools nothing and takes nothing back.
        w.cfg.forced_policy = Some(Policy::Merit);
        average_build(&mut w, &m);
        w.sim_mut(employer).store = 40.0;
        take_on(&mut w, employer, smith, Role::Smith);
        take_on(&mut w, employer, fighter, Role::Fighter);
        for _ in 0..12 {
            manage_retainers(&mut w);
            food::food_stage(&mut w);
            w.month += 1;
        }
        for id in [smith, fighter] {
            let s = w.sim(id);
            assert_eq!((s.working_month(), s.foraged), (0.0, 3.0), "they find no food, and remember what they used to");
            assert!(s.starvation <= 0.0, "but go without none: {}", s.starvation);
        }
        assert!((w.stats.specialists.wages - 24.0 * WAGE).abs() < 1e-3);
        assert_eq!(wage_bill(&w, employer), 2.0 * WAGE);

        w.sim_mut(employer).store = 0.0;
        w.sim_mut(employer).grain = 0.0;
        manage_retainers(&mut w);
        assert_eq!(w.stats.specialists.shock_collapses, 2);
        for id in [smith, fighter] {
            let s = w.sim(id);
            assert_eq!((s.role, s.service, s.retainer_of), (None, 0.0, None));
            assert!(s.working_month() > 0.0);
        }
        food::food_stage(&mut w);
        for id in [smith, fighter] {
            assert!(w.sim(id).foraged.is_finite() && w.sim(id).foraged > 0.0 && w.sim(id).foraged != 3.0, "back to foraging");
        }
    }

    #[test]
    fn specialists_in_a_network_are_fed_once() {
        for policy in [Policy::Equal, Policy::Need, Policy::KinFirst, Policy::Merit] {
            let (mut w, m) = world(8);
            average_build(&mut w, &m);
            w.cfg.forced_policy = Some(policy);
            follow(&mut w, &m[1..5], m[0]);
            // The land gives nothing, so that the only food there is comes from the store.
            (w.cfg.depletion, w.tribe.territory) = (false, 0.0);
            for id in [m[1], m[2]] {
                w.sim_mut(id).starvation = 0.0;
            }
            w.sim_mut(m[0]).store = 100.0;
            take_on(&mut w, m[0], m[1], Role::Smith);
            food::food_stage(&mut w);
            let (smith, other) = (w.sim(m[1]), w.sim(m[2]));
            assert!((w.stats.specialists.wages - WAGE).abs() < 1e-6);
            assert_eq!(smith.debt, 0.0, "{policy:?}: they owe nothing for what they were paid");
            if policy == Policy::Merit {
                assert!(smith.ate <= WAGE + 1e-6 && other.debt > 0.0, "{} {}", smith.ate, other.debt);
                assert!((w.stats.lent - m[2..5].iter().map(|&id| w.sim(id).debt).sum::<f32>()).abs() < 1e-5);
            } else {
                // Both came in as hungry, so they need as much to get over it.
                assert!((smith.ate - other.ate).abs() < 1e-4, "{policy:?}: {} {}", smith.ate, other.ate);
                assert!(smith.starvation < -0.8, "but for what training took");
            }
        }
    }

    #[test]
    fn a_large_fighter_is_paid_enough_to_train_without_going_hungry() {
        let (mut w, m) = world(6);
        w.cfg.forced_policy = Some(Policy::Merit);
        for t in [Trait::Strength, Trait::Constitution] {
            w.sim_mut(m[1]).traits.set(t, 100.0);
        }
        assert!(food::need(&w, m[1]) > WAGE);
        w.sim_mut(m[0]).store = 100.0;
        w.sim_mut(m[1]).starvation = 0.0;
        take_on(&mut w, m[0], m[1], Role::Fighter);
        assert_eq!(wage_bill(&w, m[0]), wage(&w, m[1]));
        for _ in 0..24 {
            food::food_stage(&mut w);
            assert!(w.sim(m[1]).starvation <= 1e-4, "{}", w.sim(m[1]).starvation);
        }
        assert!(w.sim(m[1]).skills[skills::FIGHTING] > 0.8);
    }

    #[test]
    fn a_farmer_taken_on_leaves_the_fields_at_once() {
        let (mut w, m) = world(6);
        (w.sim_mut(m[1]).farming, w.sim_mut(m[1]).herding) = (0.4, 0.3);
        take_on(&mut w, m[0], m[1], Role::Smith);
        let s = w.sim(m[1]);
        assert_eq!((s.away(), s.working_month()), (1.0, 0.0));
        assert!(s.effort(0.0) >= 0.0);
    }

    #[test]
    fn nobody_starving_is_taken_on_if_others_are_to_be_had() {
        let (mut w, m) = world(8);
        for &id in &m[1..] {
            (w.sim_mut(id).knows, w.sim_mut(id).starvation) = (tech::with(&[Tech::GrindingStone]), 0.5);
        }
        w.sim_mut(m[1]).skills[skills::CRAFTING] = 1.0;
        assert_eq!(best_smith(&w, &m, m[0]), Some(m[1]), "if everyone is");
        w.sim_mut(m[3]).starvation = 0.0;
        assert_eq!(best_smith(&w, &m, m[0]), Some(m[3]));
        assert_eq!(best_fighter(&w, &m, m[0]), Some(m[3]));
    }

    #[test]
    fn outcasts_and_the_dead_live_under_no_chief() {
        let (mut w, m) = world(12);
        follow(&mut w, &m[1..], m[0]);
        let outcast = Some(crate::outcasts::Outcast { from: 99, judge: None });
        w.tribe.outcast = outcast;
        for month in 0..24 {
            w.month = month;
            stock(&mut w, 5.0 * CHIEFDOM_FORM);
            update_chiefdom(&mut w);
            assert!(!w.tribe.chiefdom);
        }
        // Once they settle they may, and driven out again they may not.
        w.tribe.outcast = None;
        update_chiefdom(&mut w);
        assert!(w.tribe.chiefdom);
        w.tribe.chief = Some(m[0]);
        w.tribe.outcast = outcast;
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none());

        // Neither counts in the yearly figures, nor does a people that is gone.
        let snapshot = |outcast, dead: bool| {
            let mut w = World::new(Config { specialists: true, ..before() }, 3);
            let last = w.tribes.len() - 1;
            for t in &mut w.tribes {
                (t.chiefdom, t.surplus) = (true, 3.0);
            }
            (w.tribes[last].outcast, w.tribes[last].surplus) = (outcast, 50.0);
            if dead {
                w.tribes[last].members.clear();
            }
            for _ in 0..12 {
                w.month += 1;
            }
            w.record_year();
            let y = w.stats.yearly.last().expect("a year").clone();
            (y.chiefdoms as usize, last, y.surplus_max, y.surplus_mean)
        };
        let (n, others, max, _) = snapshot(None, false);
        assert_eq!((n, max), (others + 1, 50.0));
        for (outcast, dead) in [(outcast, false), (None, true)] {
            let (n, others, max, mean) = snapshot(outcast, dead);
            assert_eq!((n, max), (others, 3.0));
            assert!((mean - 3.0).abs() < 1e-5);
        }

        w.tribe.outcast = None;
        w.tribe.chiefdom = true;
        w.tribe.members.clear();
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom);
    }

    #[test]
    fn a_fallen_chiefs_rank_fades_to_what_wealth_brings_and_the_seat_is_forgotten() {
        let (mut w, m) = world(24);
        average_build(&mut w, &m);
        follow(&mut w, &m[1..4], m[0]);
        (w.tribe.chief, w.tribe.last_chief) = (Some(m[0]), Some(m[0]));
        (w.tribe.chiefdom, w.tribe.surplus) = (true, 0.0);
        w.tribe.lean_months = BIG_MAN_LAPSE - 1;
        w.reigns.push((w.tribe.id, m[0], 0, None));
        update_chiefdom(&mut w);
        assert!(!w.tribe.chiefdom && w.tribe.chief.is_none() && w.tribe.last_chief.is_none());

        w.sim_mut(m[0]).store = 60.0;
        w.sim_mut(m[0]).rank = 0.9;
        let mut last = 0.9;
        for _ in 0..240 {
            update_strata(&mut w);
            let rank = w.sim(m[0]).rank;
            assert!(rank < last && rank > WEALTHY_RANK && last - rank < 0.01, "{last} {rank}");
            last = rank;
        }
        assert!(last < 0.75, "{last}");

        // The next chief takes the seat from nobody, but is not the first.
        w.tribe.chiefdom = true;
        follow(&mut w, &m[5..9], m[4]);
        assert!(politics::seat_winner(&mut w, m[4]));
        let text = &w.chronicle.last().expect("news").text;
        assert!(!text.contains(" from ") && !text.contains(" after ") && !text.contains("first"), "{text}");
    }

    #[test]
    fn a_leaders_fighters_count_once_in_a_fight_for_land() {
        use crate::intertribal::{band, defence, together};
        let (mut w, m) = world(12);
        w.cfg.ancestors = false;
        w.tribe.cohesion = 0.5;
        follow(&mut w, &m[1..4], m[0]);
        follow(&mut w, &m[4..5], m[1]);
        let strength = |w: &mut World| {
            w.activate(0);
            let own = band(w, 0, defence(w, 0));
            w.activate(0);
            let f = Factions::build(w);
            let i = f.pos_of(m[0]).expect("an adult");
            let (sum, naive) = (together(w, &f, i, own), f.expected[i] + own);
            f.release(w);
            (own, sum, naive)
        };
        let (own, sum, naive) = strength(&mut w);
        assert_eq!(sum.to_bits(), naive.to_bits(), "without fighters nothing is different");
        // One fed by the leader, and one by a follower who may not come.
        let power = |w: &World, id: SimId| w.sim(id).combat_power(w);
        take_on(&mut w, m[0], m[8], Role::Fighter);
        let (with_one, sum_one, naive_one) = strength(&mut w);
        let p = power(&w, m[8]);
        assert!((naive_one - sum_one - p).abs() < 1e-3, "{naive_one} {sum_one} {p}");
        let turnout = 1.0 - (with_one - own) / p;
        assert!((sum_one - sum - p * (1.0 - turnout)).abs() < 1e-3, "they add only their certainty to the band");
        take_on(&mut w, m[1], m[9], Role::Fighter);
        let (_, sum_two, naive_two) = strength(&mut w);
        let led = naive_two - sum_two - p;
        assert!(led > 0.0 && led < power(&w, m[9]), "{led}");
    }

    #[test]
    fn fighters_do_not_come_for_the_graves() {
        use crate::intertribal::{band, defence};
        let (mut w, m) = world(8);
        w.cfg.ancestors = true;
        w.tribe.customs[culture::ANCESTORS] = 1.0;
        for &id in &m {
            w.sim_mut(id).camp = w.tribe.cells[0];
        }
        take_on(&mut w, m[0], m[1], Role::Fighter);
        let mut own = |dead: f32| {
            let (tribe, cell) = (w.tribe.id, w.tribe.cells[0]);
            w.land.roots[cell] = vec![crate::ancestors::Roots { tribe, dead }];
            w.activate(0);
            let (home, away) = (defence(&w, 0), band(&w, 0, defence(&w, 0)));
            w.activate(0);
            (home, away)
        };
        let (bare, rooted) = (own(0.0), own(60.0));
        assert!(rooted.0 > 1.1 * bare.0);
        assert!((rooted.1 - bare.1).abs() < 1e-3, "{} {}", rooted.1, bare.1);
    }

    #[test]
    fn a_patron_pays_from_the_hearth_even_when_she_holds_the_key() {
        let (mut w, m) = world(8);
        w.cfg.household_stores = true;
        let (man, patron, fighter) = (m[0], m[1], m[2]);
        w.sim_mut(man).sex = crate::sim::Sex::Male;
        w.sim_mut(patron).sex = crate::sim::Sex::Female;
        crate::marriage::marry(&mut w, man, patron);
        w.tribe.chief = Some(patron);
        let cell = crate::granary::site(&w, patron);
        assert!(crate::granary::open(&mut w, cell, &m, true, true));
        w.sim_mut(man).store = 15.0;
        crate::granary::deposit(&mut w, cell, man, 10.0);
        take_on(&mut w, patron, fighter, Role::Fighter);
        let paid = pay_retainers(&mut w, &m);
        assert!(paid[2] > 0.0);
        assert!((w.sim(man).store + paid[2] - 5.0).abs() < 1e-5);
        assert_eq!(crate::granary::under_key(&w, patron), 10.0);
    }

    #[test]
    fn a_house_feeds_its_own_before_it_takes_anyone_on() {
        for stores in [false, true] {
            let (mut w, mut m) = world(8);
            m.sort_unstable();
            w.cfg.household_stores = stores;
            let (man, wife) = (m[0], m[1]);
            w.sim_mut(man).sex = crate::sim::Sex::Male;
            w.sim_mut(wife).sex = crate::sim::Sex::Female;
            crate::marriage::marry(&mut w, man, wife);
            let month = food::need(&w, man) + food::need(&w, wife);
            let hires = |w: &World| can_feed_more(w, &w.tribe, &m, man, 0);
            w.sim_mut(man).store = HEADS_RESERVE + 0.9 * month;
            assert_eq!(hires(&w), !stores, "a year's pay, but not a month's food besides");
            w.sim_mut(man).store = HEADS_RESERVE + 1.1 * month;
            assert!(hires(&w));
            // Nor does the family go without to keep someone.
            take_on(&mut w, man, m[2], Role::Fighter);
            w.sim_mut(man).store = DISMISS_RESERVE + 0.9 * month;
            manage_retainers(&mut w);
            assert_eq!(is_fighter(w.sim(m[2])), !stores);
        }
    }

    #[test]
    fn one_house_keeps_a_priest_for_all_who_follow_the_same_head() {
        for stores in [false, true] {
            let (mut w, mut m) = world(12);
            m.sort_unstable();
            w.cfg.household_stores = stores;
            let (head, client, stranger) = (m[0], m[1], m[2]);
            follow(&mut w, &[client], head);
            stock(&mut w, 100.0);
            let hires = |w: &World, e: SimId| can_feed_more(w, &w.tribe, &m, e, 0);
            assert!([head, client, stranger].iter().all(|&e| hires(&w, e)));
            take_on(&mut w, client, m[5], Role::Priest);
            assert_eq!(hires(&w, head), !stores);
            assert!(hires(&w, stranger), "who has their own people");
            // A chief may keep more, but has no need of another priest.
            (w.tribe.chief, w.tribe.chiefdom) = (Some(head), true);
            assert!(hires(&w, head));
            assert_eq!(at_hand(&w, &m, head, Some(Role::Priest), 0), stores as usize);
            assert_eq!(at_hand(&w, &m, head, Some(Role::Smith), 0), 0);
            take_on(&mut w, client, m[6], Role::Fighter);
            assert_eq!(at_hand(&w, &m, head, Some(Role::Fighter), 0), 0, "a captain's fighters are nobody else's");
        }
    }

    #[test]
    fn a_house_that_follows_another_lets_go_of_a_second_priest() {
        for stores in [false, true] {
            let (mut w, m) = world(24);
            w.cfg.household_stores = stores;
            (w.cfg.belief, w.tribe.faith, w.tribe.customs[culture::FAITH]) = (true, 1, 0.5);
            for &id in &m {
                w.sim_mut(id).faith = 1;
            }
            stock(&mut w, 100.0);
            take_on(&mut w, m[0], m[5], Role::Priest);
            take_on(&mut w, m[1], m[6], Role::Priest);
            manage_retainers(&mut w);
            assert!(is_priest(w.sim(m[5])) && is_priest(w.sim(m[6])), "one for each head's people");
            follow(&mut w, &[m[0]], m[1]);
            manage_retainers(&mut w);
            assert!(is_priest(w.sim(m[6])), "the head's own stays");
            assert_eq!(is_priest(w.sim(m[5])), !stores);
        }
    }

    #[test]
    fn the_chiefs_rolls_make_room_for_fighters_but_do_not_feed_them() {
        let (mut w, m) = world(160);
        let chief = m[0];
        (w.cfg.war_scale, w.cfg.household_stores, w.cfg.advanced_tech) = (true, true, true);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(chief), true);
        w.tribe.state.regime = crate::statecraft::Regime::Kingship;
        w.tribe.records = 1.0;
        w.tribe.customs[culture::FAITH] = 1.0;
        w.learn(chief, tech::with(&[Tech::Writing, Tech::Bureaucracy, Tech::Coinage]));
        w.sim_mut(chief).store = 120.0;
        for (&id, role) in m[1..4].iter().zip([Role::Smith, Role::Priest, Role::Scribe]) {
            take_on(&mut w, chief, id, role);
        }
        for &id in &m[4..12] {
            take_on(&mut w, chief, id, Role::Fighter);
        }
        manage_retainers(&mut w);
        assert!(royal_fighters(&w, &m, chief) >= 8);
        assert!(w.stats.hosts.royal_fighters >= 8);

        let bill = wage_bill(&w, chief);
        let store = w.sim(chief).store;
        pay_retainers(&mut w, &m);
        assert!((store - w.sim(chief).store - bill).abs() < 1e-4);

        w.sim_mut(chief).store = 8.0 + writing::need_among(&w, chief, &m);
        manage_retainers(&mut w);
        assert!(m[1..4].iter().all(|&id| w.sim(id).retainer_of == Some(chief)));
        assert_eq!(royal_fighters(&w, &m, chief), 0);
    }

    #[test]
    fn the_guard_gives_up_its_places_when_the_rolls_shrink() {
        for stores in [false, true] {
            for lost_records in [false, true] {
                let (mut w, m) = world(160);
                let chief = m[0];
                (w.cfg.war_scale, w.cfg.household_stores, w.cfg.advanced_tech) = (true, stores, true);
                (w.tribe.chief, w.tribe.chiefdom) = (Some(chief), true);
                w.tribe.state.regime = crate::statecraft::Regime::Council;
                w.tribe.records = 1.0;
                w.tribe.customs[culture::FAITH] = 1.0;
                w.sim_mut(chief).store = 200.0;
                w.learn(chief, tech::with(&[Tech::Writing, Tech::Bureaucracy, Tech::Coinage]));
                for (&id, role) in m[1..6].iter().zip([Role::Smith, Role::Priest, Role::Priest, Role::Scribe, Role::Scribe]) {
                    take_on(&mut w, chief, id, role);
                }
                for &id in &m[6..14] {
                    take_on(&mut w, chief, id, Role::Fighter);
                }
                manage_retainers(&mut w);
                assert!(royal_fighters(&w, &m, chief) >= 8);
                if lost_records {
                    w.tribe.records = 0.0;
                } else {
                    w.tribe.state.regime = crate::statecraft::Regime::Chiefs;
                }
                manage_retainers(&mut w);
                assert!(m[1..6].iter().all(|&id| w.sim(id).retainer_of == Some(chief)));
                assert_eq!(royal_fighters(&w, &m, chief), 0, "stores {stores}, records lost {lost_records}");
            }
        }
    }

    #[test]
    fn a_fighter_who_enters_service_from_abroad_counts_that_month() {
        let mut w = World::new(Config { war_scale: true, specialists: true, founding_tribes: 2, ..Config::bare() }, 6);
        let (fighter, chief) = (w.tribes[0].members[0], w.tribes[1].members[0]);
        (w.tribes[1].chief, w.tribes[1].chiefdom) = (Some(chief), true);
        assert_eq!(w.stats.hosts.royal_fighters, 0);
        enter_abroad(&mut w, (0, 1), &[fighter], chief, Role::Fighter);
        assert_eq!(w.sim(fighter).retainer_of, Some(chief));
        assert_eq!(w.stats.hosts.royal_fighters, 1);
    }

    #[test]
    fn those_who_follow_the_chief_keep_one_smith_between_them() {
        for stores in [false, true] {
            let (mut w, mut m) = world(24);
            m.sort_unstable();
            w.cfg.household_stores = stores;
            (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
            stock(&mut w, 100.0);
            take_on(&mut w, m[0], m[5], Role::Smith);
            take_on(&mut w, m[1], m[6], Role::Smith);
            take_on(&mut w, m[1], m[7], Role::Fighter);
            follow(&mut w, &[m[1]], m[0]);
            let mut kept = BTreeMap::from([(m[0], vec![m[5]]), (m[1], vec![m[6], m[7]])]);
            if stores {
                part_with_spare(&mut w, &mut kept, 0);
            }
            assert!(is_smith(w.sim(m[5])) && is_fighter(w.sim(m[7])), "the chief's own, and the fighter");
            assert_eq!(is_smith(w.sim(m[6])), !stores);
        }
    }

    #[test]
    fn grain_pays_when_the_store_cannot_and_one_retainer_goes_before_two() {
        let (mut w, m) = world(8);
        average_build(&mut w, &m);
        (w.sim_mut(m[0]).store, w.sim_mut(m[0]).grain) = (0.5, 10.0);
        take_on(&mut w, m[0], m[1], Role::Fighter);
        let paid = pay_retainers(&mut w, &m);
        assert!((paid[1] - WAGE).abs() < 1e-6 && paid[2] == 0.0);
        assert!(w.sim(m[0]).store == 0.0 && (w.sim(m[0]).grain - (10.5 - WAGE)).abs() < 1e-5);
        take_on(&mut w, m[0], m[2], Role::Smith);
        w.sim_mut(m[0]).grain = 1.5 * DISMISS_RESERVE;
        manage_retainers(&mut w);
        assert!(is_smith(w.sim(m[2])) && w.sim(m[1]).role.is_none());
        // And the last goes with their employer.
        w.sim_mut(m[0]).alive = false;
        manage_retainers(&mut w);
        assert!(w.sim(m[2]).role.is_none());
        assert_eq!((w.stats.specialists.shock_collapses, w.stats.specialists.let_go), (1, 1));
    }

    #[test]
    fn a_rich_chief_takes_on_a_smith_and_then_fighters() {
        let (mut w, m) = world(30);
        follow(&mut w, &m[1..], m[0]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
        w.sim_mut(m[4]).knows = tech::with(&[Tech::GrindingStone]);
        w.sim_mut(m[4]).skills[skills::CRAFTING] = 0.9;
        w.sim_mut(m[5]).knows = tech::with(&[Tech::GrindingStone]);
        w.sim_mut(m[6]).skills[skills::CRAFTING] = 1.0;
        w.sim_mut(m[0]).store = 0.9 * HIRE_RESERVE;
        for _ in 0..50 {
            manage_retainers(&mut w);
        }
        assert_eq!(wage_bill(&w, m[0]), 0.0, "not on so little");
        w.sim_mut(m[0]).store = 500.0;
        for _ in 0..100 {
            manage_retainers(&mut w);
        }
        assert!(is_smith(w.sim(m[4])), "the best of those who know a craft");
        let fighters: Vec<SimId> = m.iter().copied().filter(|&id| is_fighter(w.sim(id))).collect();
        assert_eq!(fighters.len(), 30 / ADULTS_EACH - 1);
        let weakest = fighters.iter().map(|&id| w.sim(id).combat_power(&w)).fold(f32::MAX, f32::min);
        let others = m[1..].iter().filter(|&&id| w.sim(id).role.is_none()).map(|&id| w.sim(id).combat_power(&w)).fold(0.0, f32::max);
        assert!(weakest > others, "fighters are the strongest: {weakest} {others}");
    }

    #[test]
    fn a_court_makes_its_keeper_looked_up_to() {
        let gains = |role: Role| {
            let (mut w, m) = world(12);
            w.sim_mut(m[0]).store = 100.0;
            w.tribe.customs[culture::FAITH] = 1.0;
            (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
            take_on(&mut w, m[0], m[1], role);
            hold_court(&mut w);
            assert!(m[1..].iter().all(|&id| w.sim(id).prestige == 0.0));
            assert!((w.stats.specialists.court_prestige - w.sim(m[0]).prestige as f64).abs() < 1e-6);
            // Every month, for as long as they are kept.
            manage_retainers(&mut w);
            let kept = w.stats.specialists.court_prestige;
            assert!(kept > 1.9 * role.court_prestige() as f64);
            w.sim_mut(m[1]).alive = false;
            hold_court(&mut w);
            assert_eq!(w.stats.specialists.court_prestige, kept);
            role.court_prestige()
        };
        let [priest, scribe, smith, fighter] = [Role::Priest, Role::Scribe, Role::Smith, Role::Fighter].map(gains);
        assert!(priest > scribe && scribe > smith && smith > fighter && fighter > 0.0);

        let (mut w, m) = world(12);
        w.cfg.specialists = false;
        w.sim_mut(m[0]).store = 500.0;
        (0..50).for_each(|_| manage_retainers(&mut w));
        assert!(w.stats.specialists.court_prestige == 0.0 && m.iter().all(|&id| w.sim(id).prestige == 0.0));
    }

    /// Priests and scribes at the table of a chief with so much food, after some
    /// years, where everyone is devout, can write, and works so many plots.
    fn learned_court(people: u32, store: f32, plots: u32, monuments: usize) -> (World, Vec<SimId>, [usize; 2]) {
        let (mut w, m) = world(people);
        (w.cfg.belief, w.cfg.writing) = (true, true);
        follow(&mut w, &m[1..], m[0]);
        (w.tribe.chief, w.tribe.chiefdom, w.tribe.records) = (Some(m[0]), true, 1.0);
        (w.tribe.faith, w.tribe.customs[culture::FAITH]) = (1, 0.5);
        for &id in &m {
            let s = w.sim_mut(id);
            (s.faith, s.norms[culture::FAITH], s.knows) = (1, 0.9, tech::with(&[Tech::Writing]));
        }
        w.sim_mut(m[0]).fields = vec![crate::farm::Field { plots, ..a_field(w.tribe.cells[0]) }];
        for &c in &w.tribe.cells[..monuments] {
            w.land.monument[c] = Some(belief::Monument { faith: 1, progress: 1.0, raised: true });
        }
        w.sim_mut(m[0]).store = store;
        (0..200).for_each(|_| manage_retainers(&mut w));
        let kept = [Role::Priest, Role::Scribe].map(|r| m.iter().filter(|&&id| w.sim(id).role == Some(r)).count());
        (w, m, kept)
    }

    #[test]
    fn only_a_rich_chief_with_much_for_them_to_do_keeps_two_priests_or_scribes() {
        let court = |people, store, plots, monuments| learned_court(people, store, plots, monuments).2;
        assert_eq!(court(60, 1000.0, 2, 0), [1, 1], "a small people, however rich");
        assert_eq!(court(60, 1000.0, SCRIBES_PLOTS as u32, 0), [1, 2], "much land");
        assert_eq!(court(60, 1000.0, 2, PRIESTS_MONUMENTS), [2, 1], "monuments");
        assert_eq!(court(120, 1000.0, 2, 0), [2, 2], "many people");

        let (mut w, m, _) = learned_court(120, 1000.0, 2, 0);
        // Each kind has a use only while there is ample food, and no more than two.
        let has = |w: &World, n| has_use(w, &w.tribe, m[0], Role::Scribe, (4, n));
        assert!(has(&w, 0) && has(&w, 1) && !has(&w, 2) && !has_use(&w, &w.tribe, m[0], Role::Smith, (1, 1)));
        w.sim_mut(m[0]).store = 0.99 * SECOND_RESERVE * 5.0;
        assert!(has(&w, 0) && !has(&w, 1));

        // The second of each is the first to go when it runs short, before a fighter.
        let roles = |w: &World| {
            let mut roles: Vec<u8> = m.iter().filter_map(|&id| w.sim(id).role).map(|r| r as u8).collect();
            roles.sort_unstable();
            roles
        };
        let (fighter, priest, scribe) = (Role::Fighter as u8, Role::Priest as u8, Role::Scribe as u8);
        assert_eq!(roles(&w), [fighter, priest, priest, scribe, scribe]);
        for left in [vec![fighter, priest, priest, scribe], vec![fighter, priest, scribe], vec![priest, scribe]] {
            w.sim_mut(m[0]).store = left.len() as f32 * DISMISS_RESERVE;
            manage_retainers(&mut w);
            assert_eq!(roles(&w), left);
        }
    }

    #[test]
    fn specialists_leave_fields_and_herds_to_their_household() {
        let (mut w, m) = world(6);
        let s = w.sim_mut(m[1]);
        (s.farming, s.herding) = (0.0, 0.0);
        assert_eq!(s.home_time(), s.spare_time());
        take_on(&mut w, m[0], m[1], Role::Fighter);
        assert_eq!(w.sim(m[1]).home_time(), 0.0);
        assert_eq!(skills::shares(&w, &m[1..3], skills::FARMING).len(), 2);
        assert!(skills::shares(&w, &m[1..3], skills::FARMING).iter().all(|x| x.is_finite()));
        assert!(skills::shares(&w, &m[1..2], skills::FARMING).iter().all(|x| x.is_finite()), "even alone");
    }

    #[test]
    fn inequality_is_measured_between_nothing_and_everything() {
        assert_eq!(gini(&[]), 0.0);
        assert_eq!(gini(&[0.0; 4]), 0.0);
        assert!(gini(&[2.0; 5]).abs() < 1e-6);
        assert!((gini(&[0.0, 0.0, 0.0, 8.0]) - 0.75).abs() < 1e-6);
        assert!((gini(&[3.0, 1.0]) - gini(&[1.0, 3.0])).abs() < 1e-6);
        assert!((gini(&[1.0, 3.0]) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn long_power_and_wealth_bring_rank_and_children_are_born_to_it() {
        let (mut w, m) = world(24);
        follow(&mut w, &m[1..4], m[0]);
        follow(&mut w, &m[5..8], m[4]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(m[0]), true);
        for &id in &m {
            w.sim_mut(id).store = 1.0;
        }
        let equal = tribe_gini(&w, &m);
        (w.sim_mut(m[0]).store, w.sim_mut(m[4]).store) = (60.0, 60.0);
        let at_first = tribe_gini(&w, &m);
        for _ in 0..240 {
            update_strata(&mut w);
        }
        let (chief, rich) = (w.sim(m[0]).rank, w.sim(m[4]).rank);
        assert!(chief > 0.9 && rich > 0.5 && rich < chief, "{chief} {rich}");
        assert_eq!(w.sim(m[9]).rank, 0.0);
        let later = tribe_gini(&w, &m);
        assert!(at_first > equal + 0.1 && later > at_first, "{equal} {at_first} {later}");

        assert!((birth_rank(&w, m[9], m[0]) - INHERITED_RANK * chief).abs() < 1e-6);
        assert_eq!(birth_rank(&w, m[0], m[4]), birth_rank(&w, m[4], m[0]), "through either parent");
        assert!(standing(w.sim(m[0])) > standing(w.sim(m[4])) && appeal(w.sim(m[0])) > 1.0);
        // It outlasts the seat, but not for ever.
        (w.tribe.chief, w.tribe.chiefdom) = (None, false);
        w.sim_mut(m[0]).store = 0.0;
        for _ in 0..12 {
            update_strata(&mut w);
        }
        let after = w.sim(m[0]).rank;
        assert!(after < chief && after > 0.9 * chief);
        w.cfg.specialists = false;
        assert_eq!(birth_rank(&w, m[9], m[0]), 0.0);
    }

    #[test]
    fn babies_get_their_rank_when_conceived() {
        let (mut w, m) = world(20);
        let woman = m.iter().copied().find(|&id| w.sim(id).is_female()).expect("a woman");
        let man = m.iter().copied().find(|&id| !w.sim(id).is_female()).expect("a man");
        crate::marriage::marry(&mut w, man, woman);
        w.sim_mut(man).rank = 0.8;
        for _ in 0..500 {
            crate::life::reproduction_stage(&mut w);
        }
        let baby = w.sim(woman).carrying.expect("with time");
        assert!((w.sim(baby).rank - INHERITED_RANK * 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_smith_makes_several_things_a_month_and_gets_better_at_it() {
        let (mut w, m) = world(8);
        let (employer, smith) = (m[0], m[1]);
        follow(&mut w, &m[2..], employer);
        let craft = tech::with(&[Tech::GrindingStone]);
        for &id in &m {
            w.sim_mut(id).knows = craft;
        }
        w.sim_mut(employer).store = 50.0;
        take_on(&mut w, employer, smith, Role::Smith);
        // Nobody else is in a state to make anything.
        for &id in &m[2..] {
            w.sim_mut(id).starvation = 0.5;
        }
        w.sim_mut(employer).starvation = 0.5;
        w.sim_mut(smith).starvation = 0.0;
        let skill = w.sim(smith).skills[skills::CRAFTING];
        tech::tech_stage(&mut w);
        assert_eq!((w.sim(smith).jobs, w.stats.specialists.light_made), (SMITH_JOBS, SMITH_JOBS as u32));
        assert_eq!(w.sim(smith).starvation, 0.0, "they are paid by the month, not by the piece");
        assert!((trade_time(w.sim(smith)) - w.sim(smith).spare_time() * (1.0 - 3.0 * tech::TINKER_TIME)).abs() < 1e-6);
        skills::month(&mut w, &m, &vec![0.5; m.len()]);
        assert!(w.sim(smith).skills[skills::CRAFTING] > skill);
        // Everyone gets one in the end, and then there is nothing left to do.
        for _ in 0..12 {
            tech::tech_stage(&mut w);
        }
        assert!(m.iter().filter(|&&id| tech::has(&w.sim(id).goods, Artifact::GrindingStone)).count() >= 7);
    }

    #[test]
    fn a_smith_learns_by_what_they_make() {
        let (mut w, m) = world(6);
        take_on(&mut w, m[0], m[1], Role::Smith);
        let mut s = w.sim(m[1]).clone();
        let time = s.spare_time();
        let mut learnt = |jobs, crafted| {
            (s.jobs, s.crafted) = (jobs, crafted);
            practice(&s)
        };
        assert_eq!(learnt(0, 0.0), PRACTICE * time);
        assert!((learnt(3, 0.0) - 0.75 * time).abs() < 1e-6);
        assert!((learnt(3, 0.25 * time) - time).abs() < 1e-6);
        release(&mut w, m[1]);
        assert_eq!(practice(w.sim(m[1])), 0.0);

        // What goes into heavy work is noted.
        w.sim_mut(m[0]).knows = tech::with(&[Tech::Shield]);
        w.sim_mut(m[1]).knows = tech::with(&[Tech::Shield]);
        w.sim_mut(m[0]).store = 50.0;
        take_on(&mut w, m[0], m[1], Role::Smith);
        w.sim_mut(m[1]).starvation = 0.0;
        rest::spend_free_time(&mut w, &m, &[1.0; 6]);
        assert!(w.sim(m[1]).crafted > 0.0 && practice(w.sim(m[1])) >= w.sim(m[1]).crafted);
    }

    /// Months until the head gets a shield from someone, working all month or in spare time.
    fn months_to_a_shield(role: Option<Role>) -> u32 {
        let (mut w, m) = world(6);
        let (head, maker) = (m[0], m[1]);
        w.sim_mut(maker).patron = Some(head);
        w.sim_mut(maker).goods[Artifact::Shield as usize] = 1;
        for id in [head, maker] {
            w.sim_mut(id).knows = tech::with(&[Tech::Shield]);
        }
        w.sim_mut(head).store = 50.0;
        if let Some(role) = role {
            take_on(&mut w, head, maker, role);
            // They need not lack for one of their own.
            w.sim_mut(maker).goods[Artifact::Shield as usize] = 0;
        }
        for month in 1..400 {
            for &id in &m {
                w.sim_mut(id).starvation = if id == maker && role.is_some() { 0.0 } else { -1.0 };
            }
            rest::spend_free_time(&mut w, &m, &[1.0, 0.7, 1.0, 1.0, 1.0, 1.0]);
            if tech::has(&w.sim(head).goods, Artifact::Shield) {
                return month;
            }
        }
        400
    }

    #[test]
    fn a_smith_makes_heavy_gear_sooner_than_someone_in_their_spare_time() {
        let (smith, other) = (months_to_a_shield(Some(Role::Smith)), months_to_a_shield(None));
        assert!(smith <= 3 && 2 * smith < other && other < 400, "{smith} {other}");
        assert_eq!(months_to_a_shield(Some(Role::Fighter)), 400, "fighters make nothing");
    }

    #[test]
    fn a_chiefs_smith_serves_everyone_and_a_heads_only_their_own() {
        let (mut w, m) = world(6);
        follow(&mut w, &m[2..3], m[0]);
        take_on(&mut w, m[0], m[1], Role::Smith);
        assert!(serves(&w, m[1], m[0]) && serves(&w, m[1], m[2]) && !serves(&w, m[1], m[3]));
        w.tribe.chief = Some(m[0]);
        assert!(serves(&w, m[1], m[3]));
    }

    #[test]
    fn fighters_train_all_month_and_always_come() {
        let (mut w, m) = world(8);
        let (employer, fighter, rival) = (m[0], m[1], m[2]);
        // The fighter follows someone else, and would hardly come for anyone's sake.
        follow(&mut w, &[fighter, m[3]], rival);
        for id in [fighter, m[3]] {
            w.sim_mut(id).traits.set(Trait::Loyalty, 0.0);
        }
        take_on(&mut w, employer, fighter, Role::Fighter);
        let before = w.sim(fighter).combat_power(&w);
        // Others work all month, as they do without restraint.
        for _ in 0..24 {
            w.sim_mut(fighter).starvation = 0.0;
            rest::spend_free_time(&mut w, &m, &vec![1.0; m.len()]);
        }
        assert!(w.sim(fighter).skills[skills::FIGHTING] > 0.8 && w.sim(fighter).combat_power(&w) > 1.3 * before);
        assert_eq!(w.sim(m[3]).skills[skills::FIGHTING], 0.0);

        let f = Factions::build(&mut w);
        let at = |id: SimId| f.pos_of(id).expect("an adult");
        assert!(f.fights_for(at(fighter), at(employer)));
        let alone = social::fighting_power(&w, w.sim(employer), 0.0);
        assert!((f.expected[at(employer)] - alone - w.sim(fighter).combat_power(&w)).abs() < 1e-3);
        for _ in 0..50 {
            assert_eq!(f.rally(&mut w, at(employer), &[]), [fighter]);
            assert!(!f.rally(&mut w, at(rival), &[]).contains(&fighter), "not even for their patron");
        }
        w.sim_mut(fighter).sits_out = true;
        assert!(f.rally(&mut w, at(employer), &[]).is_empty(), "unless they cannot fight");
        f.release(&mut w);
    }

    #[test]
    fn a_tribes_fighters_count_in_full_when_it_is_attacked() {
        let (mut w, m) = world(8);
        w.tribe.cohesion = 0.0;
        w.activate(0);
        let before = crate::intertribal::defence(&w, 0);
        let s = w.sim_mut(m[1]);
        (s.role, s.service, s.retainer_of) = (Some(Role::Fighter), 1.0, Some(m[0]));
        assert!(crate::intertribal::defence(&w, 0) > before);
    }

    #[test]
    fn the_hungry_resent_whoever_has_more_and_takes_more() {
        let (mut w, m) = world(6);
        follow(&mut w, &m[1..3], m[0]);
        let (rich, poor) = (m[0], m[1]);
        assert_eq!(resentment(&w, &held(&w), poor, Some(rich), 1.0), 0.0, "all alike");
        w.sim_mut(rich).store = 30.0;
        let gap = resentment(&w, &held(&w), poor, Some(rich), 1.0);
        assert!(gap > 0.0);
        assert_eq!(resentment(&w, &held(&w), poor, Some(rich), 0.0), 0.0, "the fed don't mind");
        w.sim_mut(poor).patron_taken = 0.5;
        assert!(resentment(&w, &held(&w), poor, Some(rich), 0.0) > 0.0, "unless they pay for it");
        w.sim_mut(rich).rank = 1.0;
        assert!(resentment(&w, &held(&w), poor, Some(rich), 1.0) > 2.0 * gap);

        let grievance = |w: &mut World| {
            w.sim_mut(poor).grievance = 0.0;
            let f = Factions::build(w);
            let networks = network::networks(w, &f);
            network::update_grievance(w, &f, &networks);
            f.release(w);
            w.sim(poor).grievance
        };
        let with = grievance(&mut w);
        w.cfg.specialists = false;
        assert!(with > grievance(&mut w));
    }

    #[test]
    fn patrons_dues_are_remembered() {
        let (mut w, m) = world(6);
        w.cfg.forced_policy = Some(Policy::Merit);
        follow(&mut w, &m[1..2], m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 100.0);
        w.tribe.territory = 100.0;
        food::food_stage(&mut w);
        assert!(w.sim(m[1]).patron_taken > 0.0);
        assert_eq!(w.sim(m[2]).patron_taken, 0.0);
    }

    const SMITHING: Tech = Tech::GrindingStone;

    /// A tribe whose chief has nothing left, next to one whose chief has plenty
    /// and will take in anyone of use. The first of the poor knows a craft that
    /// nobody else does and is as good at it, and at fighting, as can be.
    fn poor_and_rich() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { founding_tribes: 2, starting_population: 24, ..world(4).0.cfg };
        let mut w = World::new(cfg, 6);
        for c in 0..w.land.len() {
            w.land.owner[c] = w.tribes[c / (w.land.len() / 2)].id;
        }
        for t in 0..2 {
            let id = w.tribes[t].id;
            w.tribes[t].cells = (0..w.land.len()).filter(|&c| w.land.owner[c] == id).collect();
            w.tribes[t].customs[culture::DIVISION] = 0.0;
            let m = w.tribes[t].members.clone();
            for &m in &m {
                let s = w.sim_mut(m);
                (s.starvation, s.age, s.store, s.grain, s.knows) = (-1.0, 300, 0.0, 0.0, 0);
            }
            follow(&mut w, &m[1..], m[0]);
            (w.tribes[t].chief, w.tribes[t].chiefdom) = (Some(m[0]), true);
        }
        let (poor, rich) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        let host = w.sim_mut(rich[0]);
        host.store = 500.0;
        host.traits.set(Trait::Generosity, 100.0);
        host.traits.set(Trait::KinPreference, 0.0);
        let s = w.sim_mut(poor[1]);
        s.knows = tech::with(&[SMITHING]);
        (s.skills[skills::CRAFTING], s.skills[skills::FIGHTING]) = (1.0, 1.0);
        (w, poor, rich)
    }

    /// The poor chief takes someone on, cannot keep them, and they look around.
    fn lose_place(w: &mut World, id: SimId, role: Role) {
        w.activate(0);
        let chief = w.tribe.chief.expect("a chief");
        take_on(w, chief, id, role);
        manage_retainers(w);
        w.activate(0);
        assert!(w.sim(id).role.is_none() && w.seeking_work.contains(&(w.tribes[0].id, id, role)));
        seek_service(w);
        assert!(w.seeking_work.is_empty());
    }

    #[test]
    fn a_specialist_let_go_takes_their_household_to_a_rich_neighbour() {
        for role in [Role::Smith, Role::Fighter] {
            let (mut w, poor, rich) = poor_and_rich();
            let id = poor[1];
            let spouse = poor[2..].iter().copied().find(|&p| w.sim(p).is_female() != w.sim(id).is_female()).expect("someone");
            let (man, wife) = if w.sim(id).is_female() { (spouse, id) } else { (id, spouse) };
            crate::marriage::marry(&mut w, man, wife);
            let genome = w.sim(id).genome.clone();
            let child = w.add_sim(genome, Some(wife), Some(man), 100);
            w.tribes[0].members.push(child);
            for p in [man, wife] {
                w.sim_mut(p).children = vec![child];
            }
            w.sim_mut(id).fields = vec![a_field(w.tribes[0].cells[0])];
            let mut tries = 0;
            while w.sim(id).role.is_none() {
                lose_place(&mut w, id, role);
                tries += 1;
                assert!(tries < 50, "{role:?}");
            }
            assert!(role == Role::Fighter || tries == 1, "nobody turns away a master of a craft they lack");
            for p in [id, spouse, child] {
                assert!(w.tribes[1].members.contains(&p) && !w.tribes[0].members.contains(&p));
                assert_eq!(w.sim(p).settled_until, w.month + 60);
            }
            assert_eq!((w.tribes[0].members.len(), w.tribes[1].members.len()), (22, 27));
            let s = w.sim(id);
            assert_eq!((s.role, s.retainer_of, s.service), (Some(role), Some(rich[0]), 1.0));
            assert_eq!((s.patron, s.farming, s.herding), (Some(rich[0]), 0.0, 0.0));
            assert_eq!((s.knows, s.skills[skills::CRAFTING]), (tech::with(&[SMITHING]), 1.0));
            assert!(crate::marriage::married(s, spouse) && crate::marriage::married(w.sim(spouse), id));
            assert!(s.fields.is_empty() && w.sim(poor[0]).fields.len() == 1, "the land stays with those at home");
            assert_eq!(w.stats.specialists.migrated, 1);
            let (from, to) = (people(w.tribes[0].id), people(w.tribes[1].id));
            let trade = if role == Role::Smith { "smith" } else { "fighter" };
            let news = w.chronicle.last().expect("news");
            assert_eq!(news.text, format!("{}, a {trade} of the {from}, went to serve {} of the {to}", person(id), person(rich[0])));
            assert_eq!((news.kind, news.rank), (ChronicleKind::Tribe, 1));

            // They keep their place there, and are paid for it.
            w.activate(1);
            let members = w.tribe.members.clone();
            for &m in &members {
                w.sims[m as usize].tribe = w.tribe.id;
            }
            manage_retainers(&mut w);
            assert_eq!(w.sim(id).role, Some(role));
            let paid = pay_retainers(&mut w, &members);
            assert!(paid[members.iter().position(|&m| m == id).expect("here")] >= WAGE);
        }
    }

    #[test]
    fn a_neighbours_town_has_room_for_one_more() {
        let goes = |tier| {
            let (mut w, poor, rich) = poor_and_rich();
            (w.cfg.camps, w.cfg.urbanisation) = (true, true);
            for (t, members) in [&poor, &rich].into_iter().enumerate() {
                let home = w.tribes[t].cells[0];
                members.iter().for_each(|&id| w.sim_mut(id).camp = home);
            }
            let home = w.tribes[1].cells[0];
            w.land.tier[home] = tier;
            // As many as the tribe has the people for.
            for &r in &rich[1..=24 / ADULTS_EACH] {
                take_on(&mut w, rich[0], r, Role::Fighter);
            }
            (0..50).any(|_| {
                lose_place(&mut w, poor[1], Role::Smith);
                w.sim(poor[1]).retainer_of == Some(rich[0])
            })
        };
        assert!(goes(urban::Tier::Town));
        assert!(!goes(urban::Tier::Village));
    }

    /// Whether the skilled one never leaves, however often they try.
    fn stays_home(what: &str, role: Role, set: impl Fn(&mut World, &[SimId], &[SimId])) {
        let (mut w, poor, rich) = poor_and_rich();
        set(&mut w, &poor, &rich);
        let here = w.tribes[0].members.len();
        for _ in 0..100 {
            lose_place(&mut w, poor[1], role);
            let s = w.sim(poor[1]);
            assert!(s.role.is_none() && s.retainer_of.is_none() && s.service == 0.0 && s.working_month() > 0.0, "{what}");
        }
        assert_eq!((w.tribes[0].members.len(), w.stats.specialists.migrated), (here, 0), "{what}");
    }

    #[test]
    fn a_specialist_goes_only_where_they_are_wanted() {
        for role in [Role::Smith, Role::Fighter] {
            stays_home("hostile", role, |w, _, _| w.shift_relation(w.tribes[0].id, w.tribes[1].id, 2.0 * HOSTILE));
            stays_home("poor", role, |w, _, rich| w.sim_mut(rich[0]).store = 0.9 * HIRE_RESERVE);
            stays_home("much of it promised", role, |w, _, rich| {
                take_on(w, rich[0], rich[1], Role::Fighter);
                w.sim_mut(rich[0]).store = 1.9 * HIRE_RESERVE;
            });
            stays_home("full", role, |w, _, rich| {
                for &r in &rich[1..=24 / ADULTS_EACH] {
                    take_on(w, rich[0], r, Role::Fighter);
                }
            });
            stays_home("only a head, who has one", role, |w, _, rich| {
                (w.tribes[1].chief, w.tribes[1].chiefdom) = (None, false);
                take_on(w, rich[0], rich[1], Role::Fighter);
            });
            stays_home("outcasts", role, |w, _, _| w.tribes[1].outcast = Some(crate::outcasts::Outcast { from: 99, judge: None }));
            stays_home("not next door", role, |w, _, _| w.land.owner.fill(w.tribes[0].id));
            stays_home("just came", role, |w, poor, _| w.sim_mut(poor[1]).settled_until = 1);
        }
        stays_home("has a smith", Role::Smith, |w, _, rich| take_on(w, rich[0], rich[1], Role::Smith));
        stays_home("knows no craft", Role::Smith, |w, poor, _| w.sim_mut(poor[1]).knows = 0);
        stays_home("only men fight", Role::Fighter, |w, poor, _| {
            w.sim_mut(poor[1]).sex = crate::sim::Sex::Female;
            w.tribes[1].customs[culture::DIVISION] = 1.0;
        });
    }

    #[test]
    fn nobody_leaves_with_someone_who_has_a_place_at_home() {
        fn wed(w: &mut World, poor: &[SimId], spouse: SimId) {
            (w.sim_mut(poor[1]).sex, w.sim_mut(spouse).sex) = (crate::sim::Sex::Female, crate::sim::Sex::Male);
            crate::marriage::marry(w, spouse, poor[1]);
        }
        stays_home("chief", Role::Smith, |w, poor, _| wed(w, poor, poor[0]));
        // Someone at home still has the means to keep one.
        let feed = |w: &mut World, poor: &[SimId]| (w.sim_mut(poor[4]).store, w.sim_mut(poor[4]).patron) = (50.0, None);
        stays_home("a fighter", Role::Smith, |w, poor, _| {
            wed(w, poor, poor[2]);
            feed(w, poor);
            take_on(w, poor[4], poor[2], Role::Fighter);
        });
        stays_home("feeds a fighter", Role::Smith, |w, poor, _| {
            wed(w, poor, poor[4]);
            feed(w, poor);
            take_on(w, poor[4], poor[2], Role::Fighter);
        });
        // A husband's other wife counts too.
        stays_home("a fighting wife", Role::Smith, |w, poor, _| {
            wed(w, poor, poor[2]);
            w.sim_mut(poor[3]).sex = crate::sim::Sex::Female;
            crate::marriage::marry(w, poor[2], poor[3]);
            feed(w, poor);
            take_on(w, poor[4], poor[3], Role::Fighter);
        });
        let gang = |w: &mut World, boss: SimId| {
            let (members, takings, dues) = (vec![boss], 0.0, 0.0);
            w.crews.push(crate::crews::Crew { leader: boss, members, founded: 0, jobs: 0, takings, peak: 1, ended: None, run: true, dues, bosses: 1, last: None });
            w.sim_mut(boss).crew = Some(w.crews.len() as u32 - 1);
        };
        stays_home("a boss", Role::Smith, |w, poor, _| {
            wed(w, poor, poor[2]);
            gang(w, poor[2]);
        });
        stays_home("is a boss", Role::Fighter, |w, poor, _| gang(w, poor[1]));
    }

    #[test]
    fn only_the_free_look_for_another_place() {
        type Fate = fn(&mut World, SimId, SimId);
        let fates: [(&str, bool, Fate); 5] = [
            ("their employer died", true, |w, e, _| w.sim_mut(e).alive = false),
            ("their employer was carried off", true, |w, e, _| w.sim_mut(e).bound_until = 100),
            ("they died", false, |w, _, id| w.sim_mut(id).alive = false),
            ("they were carried off", false, |w, _, id| w.sim_mut(id).bound_until = 100),
            ("they became chief", false, |w, _, id| w.tribe.chief = Some(id)),
        ];
        for (what, looks, fate) in fates {
            let (mut w, m) = world(12);
            w.sim_mut(m[0]).store = 100.0;
            take_on(&mut w, m[0], m[1], Role::Smith);
            fate(&mut w, m[0], m[1]);
            manage_retainers(&mut w);
            let queue = if looks { vec![(w.tribe.id, m[1], Role::Smith)] } else { vec![] };
            assert_eq!(w.seeking_work, queue, "{what}");
        }

        // Whoever finds a place at home again, or dies, goes nowhere.
        for dies in [false, true] {
            let (mut w, poor, _) = poor_and_rich();
            w.seeking_work.push((w.tribes[0].id, poor[1], Role::Smith));
            if dies {
                w.sim_mut(poor[1]).alive = false;
            } else {
                take_on(&mut w, poor[0], poor[1], Role::Fighter);
            }
            seek_service(&mut w);
            assert!(w.tribes[0].members.contains(&poor[1]) && w.seeking_work.is_empty());
        }
        // And without specialists there is nobody to look, nor any draw.
        let (mut w, poor, _) = poor_and_rich();
        w.cfg.specialists = false;
        w.seeking_work.push((w.tribes[0].id, poor[1], Role::Smith));
        let before = w.specialist_rng.clone();
        seek_service(&mut w);
        assert!(w.tribes[0].members.contains(&poor[1]) && w.seeking_work.len() == 1 && w.specialist_rng == before);
    }

    #[test]
    fn hosts_want_skill_and_crafts_they_lack() {
        let (mut w, poor, rich) = poor_and_rich();
        let id = poor[1];
        let chance = |w: &World, role| welcome(w, &w.tribes[1], rich[0], id, role);
        let master = chance(&w, Role::Smith);
        w.sim_mut(rich[5]).knows = tech::with(&[SMITHING]);
        let known = chance(&w, Role::Smith);
        assert!(master > known && (known - chance(&w, Role::Fighter)).abs() < 1e-9);
        w.sim_mut(id).skills[skills::CRAFTING] = 0.2;
        let clumsy = chance(&w, Role::Smith);
        w.sim_mut(rich[0]).traits.set(Trait::KinPreference, 100.0);
        let closed = chance(&w, Role::Smith);
        assert!(known > clumsy && clumsy > closed && closed >= WELCOME);
    }

    #[test]
    fn switched_off_nothing_changes() {
        // What these worlds came to before there were specialists (at 9265b89, inventing as rarely as now, with intelligence
        // in the place of food skill).
        // Taken again when intelligence came to count toward breakthroughs.
        // Taken again when crime came to be rarer; without crime they had not changed.
        for (seed, was) in [(7, 0xdb6b_5d29), (11, 0x53cd_814b)] {
            let mut w = World::new(Config { years: 40, ..before() }, seed);
            let mut fresh = w.specialist_rng.clone();
            w.run();
            assert_eq!(w.fingerprint(), was, "seed {seed}: {:08x}", w.fingerprint());
            assert_eq!(w.specialist_rng.gen_range(0..u64::MAX), fresh.gen_range(0..u64::MAX), "no draws");
            assert!(w.seeking_work.is_empty() && w.stats.specialists.migrated == 0);
            assert!(w.sims.iter().all(|s| s.rank == 0.0 && s.patron_taken == 0.0 && s.role.is_none() && s.service == 0.0 && s.jobs == 0));
            assert!(w.tribes.iter().all(|t| !t.chiefdom && t.surplus == 0.0 && t.lean_months == 0));
        }
    }

    #[test]
    fn chiefdoms_and_specialists_come_and_go_in_a_whole_world() {
        let mut w = World::new(Config { years: 60, specialists: true, ..before() }, 4);
        for _ in 0..12 * w.cfg.years {
            w.step();
            assert!(w.landed().all(|t| t.chiefdom || t.chief.is_none()), "no chief without a surplus");
            for s in w.population() {
                assert!(s.foraged.is_finite() && s.starvation.is_finite() && s.store >= -1e-3 && s.grain >= -1e-3);
                assert_eq!(s.role.is_some(), s.retainer_of.is_some());
            }
            assert!(w.seeking_work.is_empty(), "nobody looks for longer than a month");
            let mut all: Vec<SimId> = w.tribes.iter().flat_map(|t| t.members.iter().copied()).collect();
            all.sort_unstable();
            assert!(all.windows(2).all(|x| x[0] != x[1]), "nobody lives in two places");
        }
        let t = &w.stats.specialists;
        assert!(t.chiefdoms_formed > 0 && t.chiefdoms_lapsed > 0, "{t:?}");
        assert!(t.smiths_hired + t.fighters_hired > 0 && t.shock_collapses > 0 && t.wages > 0.0, "{t:?}");
        assert!(t.migrated > 0 && t.migrated <= t.let_go + t.shock_collapses, "{t:?}");
        assert_eq!(t.migrated as usize, w.chronicle.iter().filter(|e| e.text.contains(" went to serve ")).count());
        let y = w.stats.yearly.iter();
        assert!(y.clone().any(|y| y.chiefdoms > 0) && y.clone().any(|y| y.fighters + y.smiths > 0) && y.clone().all(|y| (0.0..=1.0).contains(&y.gini)));
    }
}
