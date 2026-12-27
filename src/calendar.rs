//! The year of feasts.
//!
//! A people that knows several gods (see `roles`) keeps a **calendar**. Each month of the year has a need of its own, whoever is worshipped: the
//! sea opens, the ewes lamb, the first grain comes in, the fields want rain. Who has that need keeps a feast for it, and it goes to the god whose
//! business it is. So a people without fields has no feast of the first fruits, and one that never goes on the water none of the sea.
//!
//! **To whom a feast goes.** To the god who is for that, by the name that people have for it. If they have none, whoever comes nearest gets it, a
//! neighbour's god may be asked in, and until then the god at their head stands in. A feast stays with the god who has it, but one who is there for just
//! that gets it from a lesser one by coming later or having a priest, and from one who hardly has to do with it in any case. The god at the head has a day of its own, and may come
//! to be given another's feast where it is known for the same thing and has the priest and the followers while the other hasn't.
//!
//! **What a feast takes** is what rites took before (see `belief::hold_rite`): the food of four in a year is shared out among all feasts, more
//! to those that more people live by, and to those of a god with a priest there to see to it. A poor year makes for poor ones. The bonds, the warmth and the prestige
//! are those of rites, and are had once. Where a feast is kept for something, people don't thank the god for the same thing at home as well.
//!
//! **What it does.** All who come give that god a thought, and those who live by what it is for a good deal more: a sailor at the opening of the sea, a smith when
//! the forges are lit. Neighbours who are friends send a guest. A plague or a siege breaks a feast up, and one may be missed for want of anything to give, which the devout take ill.
//!
//! Nothing here asks how many follow a god. A god nobody has a need of has no feast, and may be forgotten.

use crate::belief::NO_FAITH;
use crate::chronicle::{list, text};
use crate::culture::FAITH;
use crate::diet;
use crate::farm;
use crate::genes::Trait;
use crate::herds;
use crate::maths::pick;
use crate::missions;
use crate::pantheon::{self, Cause, jealous, share};
use crate::roles::{self, Role};
use crate::sieges;
use crate::sim::{Sim, SimId, ages};
use crate::skills;
use crate::specialists;
use crate::tech::{self, Tech};
use crate::warbands;
use crate::world::{ChronicleKind, Tribe, World, people};
use rand::Rng;

/// What a feast is for, in the order of the local year, one for each month of it. The fat of the year is around the fourth and the lean around the tenth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feast {
    Sea,
    Lambs,
    /// The day of the god at their head.
    Own,
    Hunt,
    War,
    Forge,
    Health,
    Harvest,
    Weddings,
    Sun,
    Dead,
    Sowing,
}

pub const FEASTS: usize = 12;

impl Feast {
    pub const ALL: [Feast; FEASTS] = [
        Feast::Sea,
        Feast::Lambs,
        Feast::Own,
        Feast::Hunt,
        Feast::War,
        Feast::Forge,
        Feast::Health,
        Feast::Harvest,
        Feast::Weddings,
        Feast::Sun,
        Feast::Dead,
        Feast::Sowing,
    ];

    pub fn name(self) -> &'static str {
        [
            "the opening of the sea",
            "the lambing",
            "the great day",
            "the hunt and the pastures",
            "the taking up of arms",
            "the lighting of the forges",
            "the driving out of sickness",
            "the first fruits",
            "the weddings and the new beer",
            "the turning of the sun",
            "the day of the dead",
            "the sowing and the first rain",
        ][self as usize]
    }

    /// Whose business it is.
    fn role(self) -> Option<Role> {
        Some(match self {
            Feast::Sea => Role::Sea,
            Feast::Lambs | Feast::Harvest => Role::Grain,
            Feast::Own => return None,
            Feast::Hunt => Role::Wild,
            Feast::War => Role::War,
            Feast::Forge => Role::Crafts,
            Feast::Health => Role::Healing,
            Feast::Weddings => Role::Love,
            Feast::Sun => Role::Sun,
            Feast::Dead => Role::Dead,
            Feast::Sowing => Role::Storm,
        })
    }

    /// Whether it is about something that comes to everybody, however they live.
    fn everyones(self) -> bool {
        matches!(self, Feast::Own | Feast::Weddings | Feast::Sun | Feast::Dead)
    }
}

/// A feast that a people keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    pub feast: Feast,
    /// For whom, and since when that is.
    pub god: u32,
    given: u32,
    /// Since when they keep it at all, and when they last did.
    pub since: u32,
    last: Option<u32>,
    /// When it was last broken up.
    broken: Option<u32>,
    /// How much of their year hangs on it, next to the others.
    weight: f32,
}

/// One that is to be held this month.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Due {
    pub feast: Feast,
    pub god: u32,
    /// How much is given for it, next to one of four rites in a year; how much of the people it is for; and whether it is the greatest they have.
    pub size: f32,
    weight: f32,
    greatest: bool,
}

/// What came of them, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub kept: [u32; FEASTS],
    pub missed: u32,
    /// Broken up by a sickness or a siege.
    pub ruined: u32,
    pub guests: u32,
    /// Went over to the god at the head.
    pub taken_over: u32,
    /// Food given for the greatest one yet.
    most: f32,
}

/// Food of how many rites goes into the feasts of a year, and the most of it that one can have.
const RITES: f32 = 4.0;
const GREATEST: f32 = 1.5;
/// Share of a people's living that has to hang on something for them to begin a feast for it, and below which they let it go.
const BEGINS: f32 = 0.08;
const ENDS: f32 = 0.03;
/// What a feast weighs that is for something everybody has to do with, and one that is only for some, on top of the share of people who live by it; how much more
/// the great day weighs; and one whose god has a priest there.
const EVERYONES: f32 = 0.4;
const SOME: f32 = 0.1;
const GREAT_DAY: f32 = 0.5;
const PRESSED: f32 = 1.25;
/// Share of their devotion that a feast brings a god from the most devout: from all who come, for a feast that is for everybody, and from those who live by what
/// it is for, who have a year's living to thank it for or to ask of it.
const ALL_WHO_COME: f32 = 0.01;
const LIVES_BY_IT: f32 = 0.05;
/// The share someone sets out with in a god who is new to them. A smaller one comes to that much, but only for some of them.
const TAKES_TO: f32 = 0.1;
/// Months that have to pass before the same feast comes again, for people who have moved to where the year is another; and since when it was last held for the calendar to count as kept.
const ONCE: u32 = 6;
const LAPSES: u32 = 24;
/// Chance in a year that a feast without a god of its own gets one of a neighbour's, and that one passes to the god at the head.
const ASKED_IN: f64 = 0.1;
const TAKES_OVER: f64 = 0.05;
/// Share of the grown-ups who are ill for a feast to be broken up.
const PLAGUE: f32 = 0.1;
/// How much more the most ambitious chief gives at the greatest feast, to be seen giving.
const LAVISH: f32 = 0.5;
/// How well a people has to get on with another to send somebody to its feasts, and the weight from which one draws them.
const FRIENDS: f32 = 0.2;
const DRAWS: f32 = 0.4;
/// What the most devout hold against those around them when a feast of a god of theirs is missed.
const MISSES: f32 = 0.03;
/// How good a hand at a craft has to be to live by it, and how much someone hangs on the sea who can handle a boat and never goes far.
const SKILLED: f32 = 0.35;
const ASHORE: f32 = 0.25;
/// How many times as much as at any before for a feast to be told of.
const TOLD_OF: f32 = 2.0;
/// Months in which people only find out what a great feast is, before one is told of as the greatest ever.
const UNTOLD: u32 = 120;

/// Whether the active tribe has a year of feasts, if it holds any rites at all. Those who allow no other god hold theirs as ever.
pub(crate) fn on(world: &World, ruling: u32) -> bool {
    roles::on(world) && ruling != NO_FAITH && !jealous(world, ruling)
}

/// Whether the active tribe gives this god its due once a year, all together, so that nobody has to on their own.
pub(crate) fn keeps(world: &World, role: Role) -> bool {
    world.tribe.calendar.iter().any(|k| k.feast.role() == Some(role) && k.last.is_some_and(|m| world.month < m + LAPSES))
}

/// The part a god has in the feasts of a people's year.
pub(crate) fn part_of_year(t: &Tribe, god: u32) -> f32 {
    let all: f32 = t.calendar.iter().map(|k| k.weight).sum();
    t.calendar.iter().filter(|k| k.god == god).map(|k| k.weight).sum::<f32>() / all.max(1e-6)
}

/// How far someone in the active tribe lives by what a feast is for, 0 to 1.
fn hangs_on(world: &World, s: &Sim, feast: Feast) -> f32 {
    let eats = |source: usize| s.sources[source].clamp(0.0, 1.0);
    let lately = |since: u32| since > 0 && world.month < since + 12;
    let children = || s.children.iter().map(|&c| world.sim(c)).filter(|c| c.alive && c.is_born());
    let yes = |x: bool| x as u32 as f32;
    match feast {
        Feast::Sowing | Feast::Harvest => eats(diet::CROPS).max(yes(!s.fields.is_empty())),
        Feast::Lambs => eats(diet::HERDS).max(yes(herds::has_any(&s.herd))),
        Feast::Hunt => (eats(diet::GAME) + if world.tribe.nomads { eats(diet::HERDS) } else { 0.0 }).min(1.0),
        Feast::Sea if s.camp >= world.land.len() || !world.land.is_coastal(s.camp) => 0.0,
        Feast::Sea if tech::knows(s.knows, Tech::Sailing) => 1.0,
        Feast::Sea => ASHORE * yes(tech::knows(s.knows, Tech::Boats)),
        Feast::War => yes(specialists::is_fighter(s) || warbands::of(world, s.id).is_some()),
        Feast::Forge => yes(specialists::is_smith(s) || world.cfg.skills && s.skills[skills::CRAFTING] >= SKILLED),
        Feast::Health => yes(lately(s.ill_until) || children().any(|c| c.age < ages::FORAGING && lately(c.ill_until))),
        Feast::Weddings => yes(s.carrying.is_some() || children().any(|c| c.age < ages::BIRTH + 24)),
        Feast::Sun => yes(world.tribe.chief == Some(s.id) || roles::wronged(world, s)),
        Feast::Dead => yes(lately(s.grieving_until)),
        Feast::Own => 0.0,
    }
}

/// The same for the grown-ups of the active tribe between them.
fn needed(world: &World, feast: Feast) -> f32 {
    if feast == Feast::Own {
        return 0.0;
    }
    let grown = world.tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && s.is_adult());
    let (n, sum) = grown.fold((0.0f32, 0.0f32), |(n, sum), s| (n + 1.0, sum + hangs_on(world, s, feast)));
    sum / n.max(1.0)
}

fn priest(world: &World, god: u32) -> bool {
    world.tribe.members.iter().map(|&m| world.sim(m)).any(|s| s.alive && s.faith == god && specialists::is_priest(s) && !s.is_bound(world.month))
}

fn weighs(world: &World, feast: Feast, god: u32, need: f32) -> f32 {
    let base = if feast.everyones() { EVERYONES } else { SOME } + if feast == Feast::Own { GREAT_DAY } else { 0.0 };
    (base + need) * if priest(world, god) { PRESSED } else { 1.0 }
}

/// Which of the gods a people knows comes nearest to what a feast is for, if any does.
fn nearest(world: &World, t: &Tribe, role: Role) -> Option<u32> {
    let all = t.pantheon.iter().map(|k| (k.god, roles::fit(world, k.god, role), pantheon::held(t, k.god))).filter(|g| g.1 > 0.0);
    all.reduce(|a, b| if (b.1, b.2) > (a.1, a.2) { b } else { a }).map(|g| g.0)
}

/// For whom the active tribe holds a feast this year, if `old` is whose it was. `leader` is one of them who leads their rites.
fn whose(world: &mut World, feast: Feast, old: Option<&Kept>, leader: SimId) -> u32 {
    let head = world.tribe.faith;
    let Some(role) = feast.role() else { return head };
    let fit = |world: &World, god: u32| roles::fit(world, god, role);
    if nearest(world, &world.tribe, role).is_none_or(|g| fit(world, g) < 1.0) && world.roles_rng.gen_bool(ASKED_IN) {
        roles::ask_in(world, leader, role);
    }
    let best = nearest(world, &world.tribe, role);
    let Some(old) = old.filter(|k| roles::honours(&world.tribe, k.god) && fit(world, k.god) > 0.0) else { return best.unwrap_or(head) };
    // One who is there for just that gets it from one who isn't, if they have come since or have a priest to ask for it, or the other hardly has to do with it.
    let come = |g: u32| world.tribe.pantheon.iter().any(|k| k.god == g && k.since > old.given) || priest(world, g);
    if let Some(better) = best.filter(|&g| fit(world, old.god) < 1.0 && fit(world, g) >= 1.0 && (come(g) || fit(world, old.god) < roles::SECOND)) {
        return better;
    }
    let greater = head != old.god && fit(world, head) >= roles::SECOND && pantheon::held(&world.tribe, head) > pantheon::held(&world.tribe, old.god) && priest(world, head) && !priest(world, old.god);
    if greater && world.roles_rng.gen_bool(TAKES_OVER) {
        world.stats.roles.feasts.taken_over += 1;
        return head;
    }
    old.god
}

/// The feast that comes this month in the active tribe, if one does and nothing breaks it up.
pub(crate) fn due(world: &mut World, leader: SimId) -> Option<Due> {
    let month = world.month;
    if world.tribe.calendar.is_empty() {
        // What they have always kept.
        for feast in Feast::ALL {
            let need = needed(world, feast);
            if feast.everyones() || need >= BEGINS {
                let god = whose(world, feast, None, leader);
                let weight = weighs(world, feast, god, need);
                world.tribe.calendar.push(Kept { feast, god, given: month, since: month, last: None, broken: None, weight });
            }
        }
    }
    let feast = Feast::ALL[farm::local_month(world) as usize];
    let need = needed(world, feast);
    let old = world.tribe.calendar.iter().copied().find(|k| k.feast == feast);
    if !feast.everyones() && need < if old.is_some() { ENDS } else { BEGINS } {
        world.tribe.calendar.retain(|k| k.feast != feast);
        return None;
    }
    if old.is_some_and(|k| k.last.is_some_and(|m| month < m + ONCE)) {
        return None;
    }
    let god = whose(world, feast, old.as_ref(), leader);
    let given = old.filter(|k| k.god == god).map_or(month, |k| k.given);
    let weight = weighs(world, feast, god, need);
    world.tribe.calendar.retain(|k| k.feast != feast);
    world.tribe.calendar.push(Kept { feast, god, given, since: old.map_or(month, |k| k.since), last: Some(month), broken: old.and_then(|k| k.broken), weight });
    let id = world.tribe.id;
    let trouble = broken_up(world);
    if old.is_none() && trouble.is_none() && world.tribe.outcast.is_none() {
        let text = format!("The {} kept {} for the first time, for {}", people(id), feast.name(), pantheon::told_by(world, &world.tribe, god));
        world.chronicle(ChronicleKind::Tribe, 0, id, text);
    }
    if let Some(why) = trouble {
        world.stats.roles.feasts.ruined += 1;
        // One trouble can cost them many feasts in a row, and the first says it all. The great day is always missed.
        let known = world.tribe.calendar.iter().any(|k| k.broken.is_some_and(|m| month < m + 12));
        world.tribe.calendar.iter_mut().filter(|k| k.feast == feast).for_each(|k| k.broken = Some(month));
        if (feast == Feast::Own || !known) && world.tribe.outcast.is_none() {
            let text = format!("Nobody kept {} of the {} that year: {why}", feast.name(), people(id));
            world.chronicle(ChronicleKind::Tribe, 1, id, text);
        }
        forgone(world, god);
        return None;
    }
    let all: f32 = world.tribe.calendar.iter().map(|k| k.weight).sum();
    let greatest = world.tribe.calendar.iter().all(|k| k.weight <= weight);
    Some(Due { feast, god, size: (RITES * weight / all).min(GREATEST), weight, greatest })
}

/// What keeps people from coming together this month.
fn broken_up(world: &World) -> Option<&'static str> {
    let grown = world.tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && s.is_adult());
    let (n, sick) = grown.fold((0.0f32, 0.0f32), |(n, sick), s| (n + 1.0, sick + s.sick.is_some() as u32 as f32));
    if sick >= PLAGUE * n.max(1.0) {
        Some("there was a sickness about")
    } else if world.tribe.cells.iter().any(|&c| sieges::shut(world, c)) {
        Some("an enemy sat before their town")
    } else {
        None
    }
}

/// A god had no feast when it was due.
fn forgone(world: &mut World, god: u32) {
    for id in world.tribe.members.clone() {
        let s = world.sim(id);
        if s.alive && s.is_adult() {
            let sore = MISSES * s.norms[FAITH] * share(s, god);
            world.sim_mut(id).grievance += sore;
        }
    }
}

/// Nobody had anything to give for it.
pub(crate) fn missed(world: &mut World, due: &Due) {
    world.stats.roles.feasts.missed += 1;
    forgone(world, due.god);
}

/// The part someone has in a feast, and by which they give for it.
pub(crate) fn part(world: &World, s: &Sim, due: &Due) -> f32 {
    let own = roles::part(world, s, due.god);
    if jealous(world, s.faith) { own } else { own.max(hangs_on(world, s, due.feast)) }
}

/// How much more someone gives than they would for the god alone.
pub(crate) fn lavish(world: &World, s: &Sim, due: &Due) -> f32 {
    if due.greatest && world.tribe.chief == Some(s.id) { 1.0 + LAVISH * s.t(Trait::Ambition) / 100.0 } else { 1.0 }
}

/// Someone thinks of a god at its feast. What is too little to begin with takes hold of some of them only, so that all of them together give it what they would have.
fn moved(world: &mut World, id: SimId, god: u32, by: f32) {
    let s = world.sim(id);
    if by <= 0.0 || jealous(world, god) || jealous(world, s.faith) {
        return;
    }
    let new = share(s, god) == 0.0;
    if !new || by >= TAKES_TO {
        pantheon::deepen(world, id, god, by, Cause::Feast);
    } else if world.roles_rng.gen_bool((by / TAKES_TO) as f64) {
        pantheon::deepen(world, id, god, TAKES_TO, Cause::Feast);
    }
}

/// The active tribe has held a feast, for which this much food was given.
pub(crate) fn held(world: &mut World, due: &Due, given: f32) {
    let (id, month) = (world.tribe.id, world.month);
    if let Some(k) = world.tribe.pantheon.iter_mut().find(|k| k.god == due.god) {
        k.last = month;
    }
    for m in world.tribe.members.clone() {
        let s = world.sim(m);
        if !s.alive || !s.is_adult() || s.sick.is_some() {
            continue;
        }
        let blighted = if due.feast == Feast::Harvest { s.blighted.clamp(0.0, 1.0) } else { 0.0 };
        let by = s.norms[FAITH] * (ALL_WHO_COME * due.weight.min(1.0) + LIVES_BY_IT * hangs_on(world, s, due.feast) * (1.0 - blighted));
        moved(world, m, due.god, by);
    }
    if let Some(role) = due.feast.role() {
        crate::godhood::thanked(world, due.god, role, crate::godhood::FEASTED);
    }
    guests(world, due);
    let tally = &mut world.stats.roles.feasts;
    tally.kept[due.feast as usize] += 1;
    if month < UNTOLD || tally.most == 0.0 {
        tally.most = tally.most.max(given);
    } else if given >= TOLD_OF * tally.most {
        tally.most = given;
        let text = format!("The {} kept {} for {} as no one ever had, with food for {given:.0} people for a month", people(id), due.feast.name(), pantheon::told_by(world, &world.tribe, due.god));
        world.chronicle(ChronicleKind::Tribe, 1, id, text);
    }
}

/// Friends from next door send somebody, who brings what they eat and goes home with the god on their mind.
fn guests(world: &mut World, due: &Due) {
    if due.weight < DRAWS || world.tribe.outcast.is_some() {
        return;
    }
    let id = world.tribe.id;
    for other in world.neighbouring_tribes(&world.tribe.cells, id) {
        if world.relation(id, other) < FRIENDS {
            continue;
        }
        let Some(t) = world.tribes.iter().position(|t| t.id == other && t.outcast.is_none()) else { continue };
        let free: Vec<SimId> = world.tribes[t].members.iter().copied().filter(|&m| { let s = world.sim(m); s.alive && s.is_adult() && s.sick.is_none() && !s.is_bound(world.month) }).collect();
        if free.is_empty() {
            continue;
        }
        let guest = free[pick(&mut world.roles_rng, free.len())];
        world.stats.roles.feasts.guests += 1;
        let (s, home) = (world.sim(guest), &world.tribes[t]);
        let by = s.norms[FAITH] * pantheon::open(s, home) * roles::room(world, home, s, due.god) * (ALL_WHO_COME + LIVES_BY_IT * hangs_on(world, s, due.feast));
        moved(world, guest, due.god, by.min(TAKES_TO));
    }
}

/// Whether a priest has anything to do in the active tribe: a feast to hold, or enough people who follow their god to live by.
pub(crate) fn has_work(world: &World, s: &Sim) -> bool {
    let t = &world.tribe;
    !roles::on(world) || t.calendar.is_empty() || jealous(world, s.faith) || t.calendar.iter().any(|k| k.god == s.faith) || pantheon::held(t, s.faith) >= pantheon::THEIRS || missions::preaches(world, s.id)
}

/// How many gods have a feast in a people's year.
pub(crate) fn feasted(t: &Tribe) -> usize {
    let mut gods: Vec<u32> = t.calendar.iter().map(|k| k.god).collect();
    gods.sort_unstable();
    gods.dedup();
    gods.len()
}

/// Everything about one god is about another from now on.
pub(crate) fn renamed(t: &mut Tribe, from: u32, into: u32) {
    t.calendar.iter_mut().filter(|k| k.god == from).for_each(|k| k.god = into);
}

// ---- For those who look on ----

/// How it stands at the end of a year, and what there was of it so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    kept: [u32; FEASTS],
    missed: u32,
    ruined: u32,
    guests: u32,
    /// Food given at rites and feasts, burnt or eaten.
    food: f64,
    /// Priests of the god at the head of their people, and of others.
    pub priests: [u32; 2],
    /// Mean shares of the first, second and third god of a people, and how many have a twentieth or more.
    pub first: [f32; 3],
    pub some: f32,
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.roles.feasts;
    let mut now = Year { kept: t.kept, missed: t.missed, ruined: t.ruined, guests: t.guests, food: world.stats.belief.offerings as f64 + world.stats.belief.feast_food as f64, ..Year::default() };
    let mut n = 0.0f32;
    for t in world.tribes.iter().filter(|t| t.outcast.is_none() && !t.gods.is_empty()) {
        n += 1.0;
        for (sum, g) in now.first.iter_mut().zip(&t.gods) {
            *sum += g.1;
        }
        now.some += t.gods.iter().filter(|g| g.1 >= 0.05).count() as f32;
        for s in t.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && specialists::is_priest(s)) {
            now.priests[(s.faith != t.faith) as usize] += 1;
        }
    }
    now.first.iter_mut().chain([&mut now.some]).for_each(|x| *x /= n.max(1.0));
    now
}

pub(crate) const CSV_HEAD: &str = ",first_god,second_god,third_god,gods_with_a_twentieth,priests_of_the_head,priests_of_others,rite_food,feasts_missed,feasts_broken_up,feast_guests,feast_sea,feast_lambs,feast_own,feast_hunt,feast_war,feast_forge,feast_health,feast_harvest,feast_weddings,feast_sun,feast_dead,feast_sowing";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [a, b, c] = self.first;
        let kept: String = self.kept.iter().map(|n| format!(",{n}")).collect();
        format!(",{a:.3},{b:.3},{c:.3},{:.2},{},{},{:.0},{},{},{}{kept}", self.some, self.priests[0], self.priests[1], self.food, self.missed, self.ruined, self.guests)
    }
}

/// The report's line.
pub(crate) fn line(world: &World) -> Option<String> {
    if !roles::on(world) {
        return None;
    }
    let (now, t) = (year(world), &world.stats.roles.feasts);
    let kinds: Vec<String> = Feast::ALL.iter().zip(t.kept).filter(|x| x.1 > 0).map(|(f, n)| format!("{n} for {}", f.name())).collect();
    let year = world.tribes.iter().filter(|t| t.outcast.is_none() && !t.calendar.is_empty()).map(|t| t.calendar.len());
    let (n, sum) = year.fold((0, 0), |(n, sum), k| (n + 1, sum + k));
    Some(format!(
        "Feasts: {} were kept{}, {} missed and {} broken up by sickness or an enemy; {} guests came from neighbours, and {} feasts passed to the god at the head. A people keeps {:.1} in a year. {:.0} food was given at rites and feasts. \
         A people's first god has {:.0}% of its devotion, the second {:.0}% and the third {:.0}%, and {:.1} have 5% or more. {} priests serve the god at the head of their people and {} others",
        t.kept.iter().sum::<u32>(),
        if kinds.is_empty() { String::new() } else { format!(" ({})", kinds.join(", ")) },
        t.missed, t.ruined, t.guests, t.taken_over, sum as f32 / n.max(1) as f32, now.food,
        100.0 * now.first[0], 100.0 * now.first[1], 100.0 * now.first[2], now.some, now.priests[0], now.priests[1]
    ))
}

/// In which month of the year, 1 to 12, a people keeps a feast.
fn month_of(world: &World, t: &Tribe, feast: Feast) -> i32 {
    let phase = world.land.mean_phase(&t.cells).round() as i32;
    (feast as i32 - phase).rem_euclid(12) + 1
}

/// The feasts of a people for the page, through the year, as `[faith, what, month]`.
pub(crate) fn shown(world: &World, t: &Tribe) -> String {
    let mut all: Vec<(i32, Kept)> = t.calendar.iter().map(|&k| (month_of(world, t, k.feast), k)).collect();
    all.sort_by_key(|x| (x.0, x.1.feast));
    format!("\"feasts\":{},", list(all, |(m, k)| format!("[{},{},{m}]", k.god, text(k.feast.name()))))
}

/// The feasts of one god among a people, for the report.
pub(crate) fn told(world: &World, t: &Tribe, god: u32) -> String {
    let mut all: Vec<(i32, Feast)> = t.calendar.iter().filter(|k| k.god == god).map(|k| (month_of(world, t, k.feast), k.feast)).collect();
    all.sort_unstable();
    all.iter().map(|(m, f)| format!(", {} in month {m}", f.name())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief;
    use crate::culture;
    use crate::pantheon::Others;
    use crate::specialists::Role as Work;
    use crate::world::Config;

    fn world(tribes: u32, pantheons: bool) -> World {
        let mut w = World::new(Config { grid: 6, founding_tribes: tribes, starting_population: 30, years: 0, pantheons, ..Config::default() }, 4);
        for id in 0..w.sims.len() as SimId {
            let s = w.sim_mut(id);
            (s.starvation, s.age, s.store) = (-1.0, 300, 6.0);
            s.norms[FAITH] = 1.0;
        }
        w
    }

    fn new_god(w: &mut World, t: usize, main: Role) -> u32 {
        let god = belief::found(w, w.tribes[t].id, [0.5; culture::COUNT], None);
        w.faiths[god as usize - 1].role = Some(roles::Held { office: roles::Office { main, second: None, she: false }, thanks: [0.0; roles::ROLES] });
        god
    }

    fn set_local_month(w: &mut World, want: Feast) {
        let target = want as i32;
        for m in 0..12u32 {
            w.month = m;
            if farm::local_month(w) as i32 == target {
                return;
            }
        }
        panic!("could not find local month for {want:?}");
    }

    #[test]
    fn calendar_follows_way_of_life_farmers_vs_foragers_and_coastal_vs_inland() {
        let mut w = world(2, true);
        let coastal = (0..w.land.len()).find(|&c| w.land.is_coastal(c)).unwrap();
        let inland = (0..w.land.len()).find(|&c| !w.land.is_coastal(c)).unwrap();
        w.activate(0);
        let m = w.tribe.members.clone();
        // Foragers inland: no sowing, harvest, or sea feast.
        for &id in &m {
            let s = w.sim_mut(id);
            s.sources = [0.0; diet::SOURCES];
            s.sources[diet::GAME] = 0.8;
            s.camp = inland;
            s.knows = tech::with(&[Tech::Sailing]);
            s.fields.clear();
        }
        let leader = m[0];
        set_local_month(&mut w, Feast::Own);
        let _ = due(&mut w, leader);
        let kept = |w: &World, f: Feast| w.tribe.calendar.iter().any(|k| k.feast == f);
        assert!(kept(&w, Feast::Own) && kept(&w, Feast::Weddings) && kept(&w, Feast::Sun) && kept(&w, Feast::Dead));
        assert!(kept(&w, Feast::Hunt));
        assert!(!kept(&w, Feast::Sowing) && !kept(&w, Feast::Harvest) && !kept(&w, Feast::Sea));
        // Farmers on the coast with sailing: sowing, harvest, and sea all appear.
        w.tribe.calendar.clear();
        for &id in &m {
            let s = w.sim_mut(id);
            s.sources = [0.0; diet::SOURCES];
            s.sources[diet::CROPS] = 0.8;
            s.camp = coastal;
            s.knows = tech::with(&[Tech::Sailing]);
        }
        let _ = due(&mut w, leader);
        assert!(kept(&w, Feast::Sowing) && kept(&w, Feast::Harvest) && kept(&w, Feast::Sea));
    }

    #[test]
    fn feast_goes_to_specialist_and_head_with_priest_can_take_over() {
        let mut w = world(1, true);
        let head = new_god(&mut w, 0, Role::Storm);
        let other = new_god(&mut w, 0, Role::Grain);
        w.faiths[head as usize - 1].role = Some(roles::Held { office: roles::Office { main: Role::Storm, second: Some(Role::Dead), she: false }, thanks: [0.0; roles::ROLES] });
        w.faiths[other as usize - 1].role = Some(roles::Held { office: roles::Office { main: Role::Grain, second: Some(Role::Dead), she: false }, thanks: [0.0; roles::ROLES] });
        let m = w.tribes[0].members.clone();
        w.tribes[0].faith = head;
        w.tribes[0].pantheon = vec![roles::Known { god: head, called: head, from: None, since: 0, last: 0 }];
        w.tribes[0].gods = vec![(head, 0.8), (other, 0.2)];
        w.activate(0);
        // Before Grain arrives, Storm stands in for Harvest.
        let got = whose(&mut w, Feast::Harvest, None, m[0]);
        assert_eq!(got, head);
        // Once Grain joins after the feast was given, Grain takes Harvest over.
        w.month = 12;
        w.tribe.pantheon.push(roles::Known { god: other, called: other, from: None, since: 12, last: 12 });
        let old = Kept { feast: Feast::Harvest, god: head, given: 0, since: 0, last: Some(0), broken: None, weight: 0.5 };
        assert_eq!(whose(&mut w, Feast::Harvest, Some(&old), m[0]), other);
        // Head god with a priest and larger following can take over a shared feast from a god without one.
        let priest = m[0];
        (w.sim_mut(priest).faith, w.sim_mut(priest).others, w.sim_mut(priest).role) = (head, Others::default(), Some(Work::Priest));
        let dead_old = Kept { feast: Feast::Dead, god: other, given: 0, since: 0, last: Some(0), broken: None, weight: 0.5 };
        let mut took = false;
        for _ in 0..200 {
            if whose(&mut w, Feast::Dead, Some(&dead_old), m[1]) == head {
                took = true;
                break;
            }
        }
        assert!(took && w.stats.roles.feasts.taken_over > 0);
    }

    #[test]
    fn whoever_hardly_has_to_do_with_a_feast_neither_keeps_it_from_a_specialist_nor_takes_it() {
        let mut w = world(1, true);
        let head = new_god(&mut w, 0, Role::Storm);
        let grain = new_god(&mut w, 0, Role::Grain);
        let sun = new_god(&mut w, 0, Role::Sun);
        // The god at the head has been thanked for a harvest once, and hardly more.
        w.faiths[head as usize - 1].role.as_mut().unwrap().thanks[Role::Grain as usize] = 1.0;
        let trace = roles::fit(&w, head, Role::Grain);
        assert!(trace > 0.0 && trace < roles::SECOND, "{trace}");
        let m = w.tribes[0].members.clone();
        w.tribes[0].faith = head;
        w.tribes[0].pantheon = [head, grain, sun].map(|g| roles::Known { god: g, called: g, from: None, since: 0, last: 0 }).to_vec();
        w.tribes[0].gods = vec![(head, 0.8), (grain, 0.1), (sun, 0.1)];
        w.activate(0);
        w.month = 24;
        // The grain god was there already and has no priest, and gets it all the same.
        let kept = |god: u32| Kept { feast: Feast::Harvest, god, given: 12, since: 0, last: Some(12), broken: None, weight: 0.5 };
        assert_eq!(whose(&mut w, Feast::Harvest, Some(&kept(head)), m[0]), grain);
        // From one known for it as a lesser thing, it doesn't pass so.
        w.faiths[sun as usize - 1].role.as_mut().unwrap().office.second = Some(Role::Grain);
        assert_eq!(whose(&mut w, Feast::Harvest, Some(&kept(sun)), m[0]), sun);
        // Nor does a priest at the head's side take it with so little to go on.
        let priest = m[0];
        (w.sim_mut(priest).faith, w.sim_mut(priest).others, w.sim_mut(priest).role) = (head, Others::default(), Some(Work::Priest));
        assert!((0..400).all(|_| whose(&mut w, Feast::Harvest, Some(&kept(sun)), m[1]) == sun));
        assert_eq!(w.stats.roles.feasts.taken_over, 0);
    }

    #[test]
    fn plague_and_siege_break_up_feasts_and_missed_feast_causes_grievance() {
        let mut w = world(2, true);
        let head = w.tribes[0].faith;
        let cell = w.tribes[0].cells[0];
        let m = w.tribes[0].members.clone();
        w.activate(0);
        set_local_month(&mut w, Feast::Own);
        for &id in &m {
            pantheon::bring_up(&mut w, id, &[(head, 1.0)]);
            w.sim_mut(id).grievance = 0.0;
            w.sim_mut(id).sick = Some(0);
        }
        assert!(due(&mut w, m[0]).is_none());
        assert_eq!(w.stats.roles.feasts.ruined, 1);
        assert!(w.tribe.members.iter().any(|&id| w.sim(id).grievance > 0.0));
        // Clear sickness, lay siege, and check siege breaks up the feast too.
        for &id in &m {
            w.sim_mut(id).sick = None;
            w.sim_mut(id).grievance = 0.0;
        }
        w.month += 12;
        w.sieges.push(sieges::Siege { by: w.tribes[1].id, on: w.tribe.id, cell, leader: w.tribes[1].members[0], party: Vec::new(), strong: 1, since: 0, aim: sieges::Aim::Spoils });
        assert!(due(&mut w, m[0]).is_none());
        assert_eq!(w.stats.roles.feasts.ruined, 2);
        // Missed feast for want of food adds grievance and increments missed.
        w.sieges.clear();
        for &id in &m {
            w.sim_mut(id).grievance = 0.0;
        }
        let d = Due { feast: Feast::Own, god: head, size: 1.0, weight: 0.9, greatest: true };
        missed(&mut w, &d);
        assert_eq!(w.stats.roles.feasts.missed, 1);
        assert!(w.tribe.members.iter().any(|&id| w.sim(id).grievance > 0.0));
    }

    #[test]
    fn the_first_feast_a_plague_breaks_up_is_told_of_and_no_record_is_set_early() {
        let mut w = world(1, true);
        let head = w.tribes[0].faith;
        let m = w.tribes[0].members.clone();
        w.activate(0);
        let told = |w: &World, what: &str| w.chronicle.iter().filter(|e| e.text.contains(what)).count();
        for &id in &m {
            w.sim_mut(id).sick = Some(0);
        }
        for feast in [Feast::Weddings, Feast::Dead] {
            set_local_month(&mut w, feast);
            assert!(due(&mut w, m[0]).is_none());
        }
        assert_eq!((w.stats.roles.feasts.ruined, told(&w, "Nobody kept"), told(&w, "for the first time")), (2, 1, 0));
        let d = Due { feast: Feast::Harvest, god: head, size: 1.0, weight: 0.5, greatest: false };
        w.month = 0;
        held(&mut w, &d, 1.0);
        held(&mut w, &d, 40.0);
        w.month = UNTOLD;
        held(&mut w, &d, 60.0);
        assert_eq!(told(&w, "as no one ever had"), 0);
        held(&mut w, &d, 80.0);
        assert_eq!(told(&w, "as no one ever had"), 1);
    }

    #[test]
    fn priests_and_multi_god_count_and_unfeasted_priest_has_no_work() {
        let mut w = world(1, true);
        let a = w.tribes[0].faith;
        let b = new_god(&mut w, 0, Role::Sea);
        let c = new_god(&mut w, 0, Role::Crafts);
        w.tribes[0].calendar = vec![
            Kept { feast: Feast::Own, god: a, given: 0, since: 0, last: None, broken: None, weight: 0.9 },
            Kept { feast: Feast::Sun, god: a, given: 0, since: 0, last: None, broken: None, weight: 0.4 },
            Kept { feast: Feast::Sea, god: b, given: 0, since: 0, last: None, broken: None, weight: 0.4 },
        ];
        w.tribes[0].gods = vec![(a, 0.9), (b, 0.09), (c, 0.01)];
        let m = w.tribes[0].members.clone();
        (w.sim_mut(m[0]).faith, w.sim_mut(m[0]).others) = (b, Others::default());
        (w.sim_mut(m[1]).faith, w.sim_mut(m[1]).others) = (c, Others::default());
        assert_eq!(feasted(&w.tribes[0]), 2);
        w.activate(0);
        assert!(has_work(&w, w.sim(m[0])));
        assert!(!has_work(&w, w.sim(m[1])));
    }

    #[test]
    fn friendly_neighbours_send_guests_to_weighty_feasts() {
        let mut w = world(2, true);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        let half = w.land.len() / 2;
        for c in 0..w.land.len() {
            w.land.owner[c] = if c < half { a } else { b };
        }
        (w.tribes[0].cells, w.tribes[1].cells) = ((0..half).collect(), (half..w.land.len()).collect());
        w.shift_relation(a, b, 0.5);
        let god = w.tribes[0].faith;
        w.activate(0);
        let d = Due { feast: Feast::Own, god, size: 1.0, weight: DRAWS + 0.2, greatest: true };
        held(&mut w, &d, 5.0);
        assert_eq!(w.stats.roles.feasts.guests, 1);
    }

    #[test]
    fn renamed_updates_calendar_god_on_merge() {
        let mut w = world(1, true);
        let (a, b) = (w.tribes[0].faith, new_god(&mut w, 0, Role::Storm));
        w.tribes[0].calendar = vec![
            Kept { feast: Feast::Sowing, god: a, given: 0, since: 0, last: None, broken: None, weight: 0.5 },
            Kept { feast: Feast::Own, god: b, given: 0, since: 0, last: None, broken: None, weight: 0.9 },
        ];
        renamed(&mut w.tribes[0], a, b);
        assert!(w.tribes[0].calendar.iter().all(|k| k.god == b));
    }

    #[test]
    fn off_switch_does_nothing() {
        let mut w = world(1, false);
        let head = w.tribes[0].faith;
        let tid = w.tribes[0].id;
        let other = belief::found(&mut w, tid, [0.5; culture::COUNT], None);
        let m = w.tribes[0].members.clone();
        w.sim_mut(m[0]).faith = other;
        w.activate(0);
        assert!(!on(&w, head));
        assert!(line(&w).is_none());
        assert!(has_work(&w, w.sim(m[0])));
        assert_eq!(told(&w, &w.tribe, head), "");
    }

    #[test]
    fn roles_and_calendar_csv_headers_match_rows() {
        let w = world(2, true);
        let r_year = roles::year(&w);
        assert_eq!(roles::CSV_HEAD.split(',').count(), r_year.csv().split(',').count());
        let c_year = year(&w);
        assert_eq!(CSV_HEAD.split(',').count(), c_year.csv().split(',').count());
    }
}
