//! What each god is for, and what a people knows of its gods.
//!
//! A god has a **role**: rain, the sun and justice, grain, love and birth, war, healing, the smith's work, the sea, the wild, or the
//! dead; and maybe a lesser one beside it. Where people of the time are known to have turned to a god for something, it is
//! that (see `levant`), and otherwise it is drawn.
//!
//! **A people knows its gods.** What they are called, whose child they are and which feast is theirs is no one person's to keep.
//! So each people has a **pantheon** (`Tribe::pantheon`), apart from the few gods each of them is given to
//! (`pantheon::gods`). Founders bring several from where they come from, and differ in whom they hold first. A god nobody
//! there is given to still has a feast now and then, and is there to be turned to when it is needed. One is forgotten when for two generations
//! nobody has held them or turned to them, and they have had no feast, monument or priest.
//!
//! **People turn to the god whose business it is**: in a drought, in sickness, before a birth or a battle, when they have been wronged,
//! at harvest, back from the hunt or the sea, at the forge, and when one of theirs has died. They thank the one they asked. If
//! their people has none for it, or theirs did nothing, they hear of one that neighbours have, or a stranger who lives among
//! them; and if there is none of those either, they ask the one they know best, who may come to be known for that as well.
//!
//! **Two gods of one role** may come to be seen as one, by those who worship both and by peoples who deal with each other and get on, and each
//! people goes on calling it what it always did. Gods of different roles never do, whatever else they share. Of them people tell
//! instead how they are related: husband and wife, parent and child, brother and sister, or enemies.
//!
//! **People who worship many gods have nothing against another's**: someone is a stranger to a people only as far as they are given to gods it
//! doesn't know, and two peoples so far as neither knows the other's. Those who hold a jealous faith deny all of it.
//!
//! Draws from `World::roles_rng`. It needs belief and many gods. With `--no-pantheons` gods have no roles, each people starts with one, and worlds
//! are the same as before to the last bit.

use crate::belief::{self, NO_FAITH, Taboo};
use crate::calendar;
use crate::chronicle::{list, or_null, text};
use crate::culture::FAITH;
use crate::levant;
use crate::maths::pick;
use crate::pantheon::{self, jealous, share};
use crate::sim::{Sim, SimId, ages};
use crate::specialists;
use crate::world::{ChronicleKind, Tribe, World, people};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// What people turn to a god for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Storm,
    Sun,
    Grain,
    Love,
    War,
    Healing,
    Crafts,
    Sea,
    Wild,
    Dead,
}

pub const ROLES: usize = 10;

impl std::str::FromStr for Role {
    type Err = String;

    fn from_str(word: &str) -> Result<Role, String> {
        Role::ALL.into_iter().find(|r| r.key() == word).ok_or_else(|| format!("no god is for \"{word}\": it is one of {}", Role::ALL.map(Role::key).join(", ")))
    }
}

impl Role {
    /// In a word, as commands have it.
    pub fn key(self) -> &'static str {
        ["storm", "sun", "grain", "love", "war", "healing", "crafts", "sea", "wild", "dead"][self as usize]
    }

    pub const ALL: [Role; ROLES] = [Role::Storm, Role::Sun, Role::Grain, Role::Love, Role::War, Role::Healing, Role::Crafts, Role::Sea, Role::Wild, Role::Dead];

    pub fn name(self) -> &'static str {
        ["storm and rain", "sun and justice", "grain and herds", "love and birth", "war", "sickness and healing", "crafts and metal", "the sea", "the hunt and the wild", "the dead"][self as usize]
    }
}

/// What a god is for, and beside that, and whether it is a goddess.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Office {
    pub main: Role,
    pub second: Option<Role>,
    pub she: bool,
}

/// What a faith's god is for, and what it was thanked for of late, whatever that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub office: Office,
    pub(crate) thanks: [f32; ROLES],
}

/// How two gods are related, in what people tell of them. Of a parent and child the parent comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    Spouses,
    Parent,
    Siblings,
    Rivals,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kin {
    pub a: u32,
    pub b: u32,
    pub bond: Bond,
}

/// From whom a people has a god that isn't its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A people, by tribe id.
    People(u32),
    /// A realm beyond the sea, by its number.
    Realm(usize),
}

/// A god that a people knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub god: u32,
    /// The faith by whose name they call it, whatever that has become since.
    pub called: u32,
    pub from: Option<Source>,
    /// Since when, and when anybody there last held it or turned to it, or kept its feast.
    pub since: u32,
    pub(crate) last: u32,
}

/// Chance that founders have brought each of the other gods that people of their tongue know, how many of them they have where gods have no names, and
/// the chance that one of those has a lesser role too.
const HANDED_DOWN: f64 = 0.85;
const NAMELESS: (usize, usize) = (3, 6);
const LESSER: f64 = 0.4;
/// How many times as many founders hold the god at the head of their people first, and the shares of the first three gods of each.
const HEAD: f32 = 2.0;
const FOUNDERS: [f32; 3] = [0.6, 0.25, 0.15];
/// Months in which nobody has held a god or turned to it, after which it is forgotten.
const FORGOTTEN: u32 = 60 * 12;
/// Share of a people's devotion from which they all know of a god that is new to them, and from which if they have none for that yet.
const HEARD_OF: f32 = 0.03;
const FILLS: f32 = 0.01;

/// How far a god is asked for its lesser role next to its first, and for anything else it is thanked for; how many thanks that takes, what of them is
/// forgotten in a year, and the least learnt fit that counts as having a god for a role instead of looking to neighbours.
pub(crate) const SECOND: f32 = 0.5;
const SOME_FIT: f32 = 0.05;
const LEARNT: f32 = 60.0;
const FADES: f32 = 0.05;
/// What a god weighs with whoever needs one: any that their people knows, on top of their own share in it; one of others; the one they know best where there
/// is none for it; and one who has just failed them.
const KNOWN: f32 = 0.3;
const ABROAD: f32 = 0.4;
const FAMILIAR: f32 = 0.2;
const FAILED: f32 = 0.2;
/// How ready people are to take up a god that is new to their people, if they have none for that, and if they have.
const NEEDED: f32 = 2.0;
const RIVAL: f32 = 0.3;

/// Chance that someone as devout as can be turns to a god at harvest, home from a voyage and when someone near to them died; and in a month at the forge or
/// one spent on big game; and what share of their devotion each brings it.
const HARVEST: (f32, f32) = (0.3, 0.04);
const VOYAGE: (f32, f32) = (0.2, 0.04);
const MOURNING: (f32, f32) = (0.5, 0.08);
const FORGE: (f32, f32) = (0.04, 0.04);
const HUNT: (f32, f32) = (0.04, 0.04);
/// How well a farmer remembers a blight for the harvest to be a bad one.
const BLIGHTED: f32 = 0.3;
/// How much somebody has to hold against another to ask for justice, below which they feel they have had it, and the months they wait for that.
const WRONGED: f32 = 0.3;
const RIGHTED: f32 = 0.2;
pub(crate) const WAITS: u32 = 24;

/// The part in a god's feast of those who know that god and aren't given to it.
const ALL_COME: f32 = 0.25;

/// Share of a people's grown-ups who have to hold another god first for it to take the place of the one at their head, and the share under which the old one
/// gives way to whichever has more than twice as many.
const UNSEATS: f32 = 0.5;
const FEW_LEFT: f32 = 0.05;
/// How fast peoples who keep the feasts of two gods of one role, or have a dear friend who does, come to see the two as one, next to people who are all given to both.
const TOGETHER: f32 = 0.5;
/// Chance in a year that people who all worship two gods come to tell of them as kin, and to how many others a god is related at the most.
const TALE: f32 = 0.03;
const RELATIVES: usize = 3;
/// What a god counts for with people who only know its kin.
const IN_LAW: f32 = 0.25;

/// Gods, and how much of each.
type Heard = Vec<(u32, f32)>;

/// What there is of it beside what peoples and faiths hold.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub kin: Vec<Kin>,
    /// Gods the active tribe hears of from others, and in which month of which tribe that was.
    heard: Option<(u32, u32, Heard)>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// How often people turned to a god for each, and how often that was one whose business it was, their own people's or another's.
    pub turned: [u32; ROLES],
    pub own: u32,
    pub others: u32,
    /// Gods peoples took over from each other and from beyond the sea, and those of them they had none for before.
    pub from_peoples: u32,
    pub from_realms: u32,
    pub filled: u32,
    pub forgotten: u32,
    /// Another god came to stand at the head of a people.
    pub heads: u32,
    /// Mergers of a breakaway with the god it left, of others of one role, and of any others.
    pub returned: u32,
    pub same: u32,
    pub cross: u32,
    pub tales: u32,
    pub feasts: calendar::Tally,
}

/// How it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    /// Gods that anyone on the island holds or knows of, how many each people knows, and how many of those are borrowed.
    pub living: u32,
    pub known: f32,
    pub borrowed: f32,
    /// Share of the pairs of peoples with different gods at their head; how far what two peoples know differs; and the largest part of all devotion that is one god's.
    pub heads_apart: f32,
    pub known_apart: f32,
    pub greatest: f32,
    returned: u32,
    same: u32,
    kin: u32,
    forgotten: u32,
    turned: [u32; ROLES],
    pub feasts: calendar::Year,
}

pub fn on(world: &World) -> bool {
    world.cfg.pantheons && pantheon::on(world)
}

// ---- What a god is for ----

fn held(world: &World, god: u32) -> Option<&Held> {
    god.checked_sub(1).and_then(|k| world.faiths.get(k as usize)).and_then(|f| f.role.as_ref())
}

pub fn office(world: &World, god: u32) -> Option<Office> {
    held(world, god).map(|h| h.office)
}

/// A new faith's god gets its role: that of its cult, of the faith it broke with, or one by chance.
pub(crate) fn begins(world: &mut World, faith: u32) {
    if !on(world) || held(world, faith).is_some() {
        return;
    }
    let from = world.faiths[faith as usize - 1].from;
    let office = levant::office(world, faith).or_else(|| from.and_then(|f| office(world, f))).unwrap_or_else(|| {
        let main = Role::ALL[pick(&mut world.roles_rng, ROLES)];
        drawn_office(world, main)
    });
    world.faiths[faith as usize - 1].role = Some(Held { office, thanks: [0.0; ROLES] });
}

fn drawn_office(world: &mut World, main: Role) -> Office {
    let rng = &mut world.roles_rng;
    let second = Role::ALL[pick(rng, ROLES)];
    Office { main, second: Some(second).filter(|&s| s != main && rng.gen_bool(LESSER)), she: rng.gen_bool(0.5) }
}

/// How far a god is the one to ask for something, 0 to 1.
pub(crate) fn fit(world: &World, god: u32, role: Role) -> f32 {
    let Some(h) = held(world, god) else { return 0.0 };
    let learnt = SECOND * (h.thanks[role as usize] / LEARNT).min(1.0);
    let own = if h.office.main == role { 1.0 } else if h.office.second == Some(role) { SECOND } else { learnt };
    if crate::godhood::on(world) { crate::godhood::aspect(world, god, role, own) } else { own }
}

pub(crate) fn same_role(world: &World, a: u32, b: u32) -> bool {
    matches!((office(world, a), office(world, b)), (Some(x), Some(y)) if x.main == y.main)
}

/// A god is thanked for something.
pub(crate) fn thanked(world: &mut World, god: u32, role: Role) {
    crate::godhood::thanked(world, god, role, 1.0);
    if let Some(h) = &mut world.faiths[god as usize - 1].role {
        h.thanks[role as usize] += 1.0;
    }
}

// ---- What a people knows ----

/// Whether a god is one of those a people knows and keeps the feasts of.
pub(crate) fn honours(t: &Tribe, god: u32) -> bool {
    t.pantheon.iter().any(|k| k.god == god)
}

/// Whether a people knows no god whose first business is that of this one.
pub(crate) fn lacks(world: &World, t: &Tribe, god: u32) -> bool {
    on(world) && !t.pantheon.is_empty() && !t.pantheon.iter().any(|k| same_role(world, k.god, god))
}

/// How much more or less readily someone among a people takes up a god that others hold: gladly if they have none for that, and seldom if they have. Nobody
/// has to be talked into one twice.
pub(crate) fn room(world: &World, t: &Tribe, s: &Sim, god: u32) -> f32 {
    if !on(world) || god == NO_FAITH || jealous(world, god) || jealous(world, s.faith) || t.pantheon.is_empty() {
        1.0
    } else if honours(t, god) {
        if share(s, god) >= pantheon::THEIRS { 0.0 } else { 1.0 }
    } else if lacks(world, t, god) {
        NEEDED
    } else {
        RIVAL
    }
}

/// How far someone has the heart to give up all their gods for a jealous one, next to one who has a single god to give up.
pub(crate) fn dares(world: &World, s: &Sim, god: u32) -> f32 {
    if on(world) && jealous(world, god) { 1.0 / pantheon::gods(s).count().max(1) as f32 } else { 1.0 }
}

/// How much of someone's devotion goes to gods that a people knows.
pub(crate) fn among(s: &Sim, t: &Tribe) -> f32 {
    pantheon::gods(s).map(|(god, w)| if honours(t, god) { w } else { w.min(pantheon::held(t, god)) }).sum()
}

/// The same between two peoples, going by both.
pub(crate) fn between(a: &Tribe, b: &Tribe) -> f32 {
    let of = |a: &Tribe, b: &Tribe| pantheon::of_people(a).map(|(god, w)| if honours(b, god) { w } else { w.min(pantheon::held(b, god)) }).sum::<f32>();
    0.5 * (of(a, b) + of(b, a))
}

/// The same between two people: each knows the gods of their own people as well. Whoever allows no other god shares nothing with those who have any.
pub(crate) fn common(world: &World, a: &Sim, b: &Sim) -> f32 {
    if jealous(world, a.faith) || jealous(world, b.faith) {
        return pantheon::overlap(a, b);
    }
    let of = |a: &Sim, b: &Sim| {
        let around = world.tribe_around(b.id);
        pantheon::gods(a).map(|(god, w)| if share(b, god) > 0.0 || honours(around, god) { w } else { 0.0 }).sum::<f32>()
    };
    0.5 * (of(a, b) + of(b, a))
}

/// How much of two peoples' devotion goes to gods that the other only knows as kin of its own.
pub(crate) fn in_law(world: &World, a: &Tribe, b: &Tribe) -> f32 {
    if !on(world) || jealous(world, a.faith) || jealous(world, b.faith) {
        return 0.0;
    }
    let related = |god: u32, t: &Tribe| world.roles.kin.iter().any(|k| k.bond != Bond::Rivals && (k.a == god && honours(t, k.b) || k.b == god && honours(t, k.a)));
    let of = |a: &Tribe, b: &Tribe| pantheon::of_people(a).filter(|g| !honours(b, g.0) && related(g.0, b)).map(|g| g.1).sum::<f32>();
    IN_LAW * 0.5 * (of(a, b) + of(b, a))
}

/// How much a god's holy places and priests mean to a people: all of it for one they all know, whoever else they are each given to.
pub(crate) fn regard(t: &Tribe, god: u32) -> f32 {
    if honours(t, god) { 1.0 } else { pantheon::held(t, god) }
}

/// The part someone has in the feast of a god.
pub(crate) fn part(world: &World, s: &Sim, god: u32) -> f32 {
    let own = share(s, god);
    if on(world) && own < ALL_COME && honours(world.tribe_around(s.id), god) && !jealous(world, s.faith) { ALL_COME } else { own }
}

/// A people keeps what the god at its head forbids. Whoever is given to another god may keep off something more, but nobody has to go by all of them.
pub(crate) fn kept_by_all(world: &World, t: &Tribe, taboo: Taboo) -> bool {
    on(world) && honours(t, t.faith) && belief::taboo(world, t.faith) == Some(taboo)
}

/// The god at the head of the active tribe, by how many hold each first. The old one keeps its place as long as people know it, until most hold another,
/// or until almost nobody still puts it first and another has more than twice as many.
pub(crate) fn at_the_head(world: &World, first: &BTreeMap<u32, u32>) -> Option<u32> {
    let old = world.tribe.faith;
    if !on(world) || !honours(&world.tribe, old) {
        return None;
    }
    let all: u32 = first.values().sum();
    if let Some((&top, _)) = first.iter().find(|x| *x.1 as f32 > UNSEATS * all as f32) {
        return Some(top);
    }
    let kept = first.get(&old).copied().unwrap_or(0);
    if all > 0 && (kept as f32) < FEW_LEFT * all as f32
        && let Some((&top, &n)) = first.iter().max_by_key(|&(g, n)| (*n, std::cmp::Reverse(*g)))
        && n as f32 > 2.0 * kept as f32
    {
        return Some(top);
    }
    Some(old)
}

/// Whom the active tribe builds for next. The god at its head comes first, and then others who have a priest there to ask for it and nothing of their own yet.
pub(crate) fn builds_for(world: &World, head: u32) -> u32 {
    if !on(world) || jealous(world, head) {
        return head;
    }
    let t = &world.tribe;
    let whole = |god: u32| t.cells.iter().any(|&c| world.land.monument[c].is_some_and(|m| m.faith == god && m.progress >= 1.0));
    if !whole(head) {
        return head;
    }
    let serves = |god: u32| t.members.iter().map(|&m| world.sim(m)).any(|s| s.alive && s.faith == god && specialists::is_priest(s) && !s.is_bound(world.month));
    sorted(t).into_iter().map(|k| k.god).find(|&g| !whole(g) && serves(g)).unwrap_or(head)
}

/// A people calls a god by a name of its own.
pub(crate) fn called(t: &Tribe, god: u32) -> u32 {
    t.pantheon.iter().find(|k| k.god == god).map_or(god, |k| k.called)
}

/// The name of a god alone, by its number or that of a faith that went into it.
fn name(world: &World, called: u32) -> String {
    levant::god(world, called).map_or_else(|| pantheon::told(world, called), String::from)
}

/// The founders of a people bring several gods from where they come from. `tribe.faith` is at their head.
pub(crate) fn found(world: &mut World, tribe: &mut Tribe) {
    if !on(world) {
        return;
    }
    let mut gods = vec![tribe.faith];
    let taken = |world: &World, gods: &[u32], main: Role| gods.iter().any(|&g| office(world, g).is_some_and(|o| o.main == main));
    if levant::on(world) {
        let tongue = tribe.language.family;
        for cult in levant::lore(world).tradition(tongue) {
            if !taken(world, &gods, cult.office.main) && world.roles_rng.gen_bool(HANDED_DOWN) {
                let god = belief::found(world, tribe.id, tribe.customs, None);
                levant::take_cult(world, god, tongue, &tribe.customs, Some(cult), None);
                pantheon::begins(world, god, pantheon::Origin::Old, tribe.id);
                gods.push(god);
            }
        }
    } else {
        let n = NAMELESS.0 + pick(&mut world.roles_rng, NAMELESS.1 - NAMELESS.0 + 1);
        for _ in 0..n {
            let open: Vec<Role> = Role::ALL.into_iter().filter(|&r| !taken(world, &gods, r)).collect();
            let main = open[pick(&mut world.roles_rng, open.len())];
            let office = drawn_office(world, main);
            let god = belief::found(world, tribe.id, tribe.customs, None);
            world.faiths[god as usize - 1].role = Some(Held { office, thanks: [0.0; ROLES] });
            pantheon::begins(world, god, pantheon::Origin::Old, tribe.id);
            gods.push(god);
        }
    }
    handed_down(world, &gods);
    tribe.pantheon = gods.into_iter().map(|god| known(world, god, None)).collect();
}

fn known(world: &World, god: u32, from: Option<Source>) -> Known {
    Known { god, called: god, from, since: world.month, last: world.month }
}

/// What people have always told of these gods.
fn handed_down(world: &mut World, gods: &[u32]) {
    for &a in gods {
        for &b in gods {
            let tale = levant::lore(world).tales.iter().find(|t| levant::god(world, a) == Some(t.0) && levant::god(world, b) == Some(t.1));
            if let Some(&(_, _, bond)) = tale
                && related(world, a, b).is_none()
            {
                world.roles.kin.push(Kin { a, b, bond });
            }
        }
    }
}

/// How people who have just come as one people are given to the gods they brought: each to one before others, and the god at their head oftenest.
pub(crate) fn devote(world: &mut World, tribe: &mut Tribe) {
    if !on(world) || tribe.pantheon.len() < 2 {
        return;
    }
    for id in tribe.members.clone() {
        if jealous(world, world.sim(id).faith) || specialists::is_priest(world.sim(id)) {
            continue;
        }
        let mut left: Vec<(u32, f32)> = tribe.pantheon.iter().map(|k| (k.god, if k.god == tribe.faith { HEAD } else { 1.0 })).collect();
        let mut own = Vec::new();
        for w in FOUNDERS {
            let Some(god) = drawn(world, &left) else { break };
            left.retain(|g| g.0 != god);
            own.push((god, w));
        }
        pantheon::bring_up(world, id, &own);
    }
    tribe.gods = pantheon::gods_among(world, &tribe.members);
}

/// People of a realm settle on the island with all its gods, and not only the one that is known here already.
pub(crate) fn settled(world: &mut World, t: usize, realm: Option<usize>) {
    let Some(r) = realm.filter(|_| on(world) && levant::on(world)) else { return };
    let id = world.tribes[t].id;
    let mut gods = vec![world.tribes[t].faith];
    for cult in levant::lore(world).tradition(world.offmap.realms[r].language.family) {
        if world.roles_rng.gen_bool(HANDED_DOWN) {
            let god = crate::missions::bring_one(world, r, id, Some(cult));
            if !jealous(world, god) && !gods.iter().any(|&g| same_role(world, g, god)) {
                gods.push(god);
            }
        }
    }
    handed_down(world, &gods);
    world.tribes[t].pantheon = gods.into_iter().map(|god| known(world, god, None)).collect();
    let mut tribe = std::mem::replace(&mut world.tribes[t], Tribe::new(id, world.cfg.election));
    devote(world, &mut tribe);
    world.tribes[t] = tribe;
}

/// At the start of the active tribe's month: gods that enough of them hold by now are known to all, and those nobody thinks of any more are forgotten.
pub(crate) fn remember(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    let gods = std::mem::take(&mut world.tribe.gods);
    let mut pantheon = std::mem::take(&mut world.tribe.pantheon);
    let cells = &world.tribe.cells;
    let has_monument = |god: u32| cells.iter().any(|&c| world.land.monument[c].is_some_and(|m| m.raised && m.faith == god));
    let has_priest = |god: u32| world.tribe.members.iter().map(|&m| world.sim(m)).any(|s| s.alive && s.faith == god && specialists::is_priest(s));
    for k in &mut pantheon {
        if gods.iter().any(|g| g.0 == k.god) || has_monument(k.god) || has_priest(k.god) {
            k.last = month;
        }
    }
    let before = pantheon.len();
    pantheon.retain(|k| month < k.last + FORGOTTEN);
    world.stats.roles.forgotten += (before - pantheon.len()) as u32;
    world.tribe.pantheon = pantheon;
    for &(god, w) in &gods {
        if honours(&world.tribe, god) || jealous(world, god) {
            continue;
        }
        let lacking = lacks(world, &world.tribe, god);
        if w >= if lacking { FILLS } else { HEARD_OF } {
            learn(world, god, lacking);
        }
    }
    world.tribe.gods = gods;
}

/// From whom the active tribe has a god: from those it gets on with best who know it, from beyond the sea, or it is its own.
fn source(world: &World, god: u32) -> (Option<Source>, u32) {
    let id = world.tribe.id;
    let f = &world.faiths[god as usize - 1];
    if f.tribe == id && f.land.is_none() || world.tribe.pantheon.is_empty() {
        return (None, god);
    }
    if let Some(r) = f.land {
        return (Some(Source::Realm(r)), god);
    }
    let knows = world.tribes.iter().filter(|t| t.id != id && t.outcast.is_none() && honours(t, god));
    let friend = knows.max_by(|x, y| world.relation(id, x.id).total_cmp(&world.relation(id, y.id)).then(y.id.cmp(&x.id)));
    friend.map_or(((f.tribe != id).then_some(Source::People(f.tribe)), god), |t| (Some(Source::People(t.id)), called(t, god)))
}

/// The active tribe takes a god in among its own.
fn learn(world: &mut World, god: u32, lacking: bool) {
    let (from, called) = source(world, god);
    let new = Known { called, ..known(world, god, from) };
    world.tribe.pantheon.push(new);
    let Some(from) = from else { return };
    let tally = &mut world.stats.roles;
    match from {
        Source::People(_) => tally.from_peoples += 1,
        Source::Realm(_) => tally.from_realms += 1,
    }
    tally.filled += lacking as u32;
    if !lacking {
        return;
    }
    let Some(office) = office(world, god) else { return };
    let first = world.stats.roles.filled == 1;
    let id = world.tribe.id;
    let whom = match from {
        Source::People(t) => format!("of the {}", people(t)),
        Source::Realm(r) => format!("of {} beyond the sea", levant::the(world, &world.offmap.realms[r].name)),
    };
    let of = levant::god(world, called).map_or_else(|| format!("that {whom}"), |name| format!("{name} {whom}"));
    let text = format!("The {}, who had no {} of {}, took up {of}", people(id), if office.she { "goddess" } else { "god" }, office.main.name());
    world.chronicle(ChronicleKind::Tribe, 1 + first as u8, id, text);
}

/// The active tribe has nobody for something it needs a god for, and asks in one that friends of theirs have. `id` is one of them.
pub(crate) fn ask_in(world: &mut World, id: SimId, role: Role) {
    let all: Vec<(u32, f32)> = elsewhere(world, id).into_iter().filter(|g| office(world, g.0).is_some_and(|o| o.main == role)).collect();
    if let Some(god) = drawn(world, &all) {
        learn(world, god, true);
    }
}

/// Everything that peoples know of one god is about the other from now on. Whoever knew both goes on with the name they had first.
pub(crate) fn renamed(world: &mut World, from: u32, into: u32) {
    let rewrite = |t: &mut Tribe| {
        t.pantheon.iter_mut().filter(|k| k.god == from).for_each(|k| k.god = into);
        let both: Vec<Known> = t.pantheon.iter().copied().filter(|k| k.god == into).collect();
        if let [a, b] = both[..] {
            let first = if (a.from.is_some(), a.since) <= (b.from.is_some(), b.since) { a } else { b };
            t.pantheon.retain(|k| k.god != into);
            t.pantheon.push(Known { last: a.last.max(b.last), ..first });
        }
        calendar::renamed(t, from, into);
    };
    world.tribes.iter_mut().for_each(rewrite);
    world.new_tribes.iter_mut().for_each(rewrite);
    rewrite(&mut world.tribe);
    if let (Some(old), Some(kept)) = (held(world, from).copied(), &mut world.faiths[into as usize - 1].role) {
        kept.thanks.iter_mut().zip(old.thanks).for_each(|(x, y)| *x += y);
    }
    let mut kin: Vec<Kin> = Vec::new();
    for mut k in std::mem::take(&mut world.roles.kin) {
        for x in [&mut k.a, &mut k.b] {
            if *x == from {
                *x = into;
            }
        }
        if k.a != k.b && !kin.iter().any(|o| (o.a, o.b) == (k.a, k.b) || (o.a, o.b) == (k.b, k.a)) {
            kin.push(k);
        }
    }
    world.roles.kin = kin;
    world.roles.heard = None;
}

// ---- Turning to one ----

/// One of several by weight.
fn drawn(world: &mut World, all: &[(u32, f32)]) -> Option<u32> {
    let sum: f32 = all.iter().map(|g| g.1).sum();
    if sum <= 0.0 {
        return None;
    }
    let mut x = world.roles_rng.gen_range(0.0..sum);
    for &(god, w) in all {
        if x < w {
            return Some(god);
        }
        x -= w;
    }
    all.iter().rev().find(|g| g.1 > 0.0).map(|g| g.0)
}

/// The gods that someone's people hear of from others, by how well they get on: those of neighbours, and of strangers who came over the sea to preach.
fn elsewhere(world: &mut World, id: SimId) -> Vec<(u32, f32)> {
    let t = world.tribe_around(id);
    let (tribe, month) = (t.id, world.month);
    if let Some((_, _, all)) = world.roles.heard.as_ref().filter(|h| (h.0, h.1) == (tribe, month)) {
        return all.clone();
    }
    let mut all: BTreeMap<u32, f32> = BTreeMap::new();
    for other in world.neighbouring_tribes(&t.cells, tribe) {
        let warm = 0.5 + 0.5 * world.relation(tribe, other);
        if warm < 0.45 {
            continue;
        }
        for k in world.tribes.iter().filter(|o| o.id == other).flat_map(|o| &o.pantheon) {
            let w = all.entry(k.god).or_default();
            *w = w.max(warm);
        }
    }
    for s in t.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && specialists::is_priest(s) && crate::missions::preaches(world, s.id)) {
        all.insert(s.faith, 1.0);
    }
    let all: Vec<(u32, f32)> = all.into_iter().filter(|g| !honours(t, g.0) && !jealous(world, g.0)).collect();
    world.roles.heard = Some((tribe, month, all.clone()));
    all
}

/// Whom someone turns to for something, after `failed` did nothing.
pub(crate) fn asks(world: &mut World, id: SimId, role: Role, failed: Option<u32>) -> Option<u32> {
    if crate::living::is(world, id) && world.is_stepping() { return None; }
    let s = world.sim(id);
    let first = Some(s.faith).filter(|&f| f != NO_FAITH)?;
    if jealous(world, first) {
        return Some(first);
    }
    let gods: Vec<(u32, f32)> = pantheon::gods(s).collect();
    let openness = pantheon::open(s, world.tribe_around(id));
    let ours = world.tribe_around(id).pantheon.iter().map(|k| k.god);
    let all: BTreeSet<u32> = ours.chain(gods.iter().map(|g| g.0)).filter(|&g| !jealous(world, g)).collect();
    // The more a god has been thanked for it, next to others for the same, the likelier it is asked.
    let most = all.iter().filter_map(|&g| held(world, g)).map(|h| h.thanks[role as usize]).fold(1.0f32, f32::max);
    let weigh = |god: u32| {
        let own = gods.iter().find(|g| g.0 == god).map_or(0.0, |g| g.1);
        let thanked = held(world, god).map_or(0.0, |h| h.thanks[role as usize]) / most;
        (KNOWN + own) * crate::godhood::all_ears(world, god, fit(world, god, role)) * (1.0 + thanked) * if Some(god) == failed { FAILED } else { 1.0 }
    };
    let mut open: Vec<(u32, f32)> = all.into_iter().map(|g| (g, weigh(g))).filter(|g| g.1 > 0.0).collect();
    let has_one = open.iter().any(|g| office(world, g.0).is_some_and(|o| o.main == role || o.second == Some(role)) || fit(world, g.0, role) >= SOME_FIT);
    let known = open.len();
    if !has_one || failed.is_some() {
        let others = elsewhere(world, id);
        open.extend(others.into_iter().filter(|g| office(world, g.0).is_some_and(|o| o.main == role)).map(|(g, w)| (g, ABROAD * openness * w)));
    }
    let foreign: BTreeSet<u32> = open[known..].iter().map(|g| g.0).collect();
    if known == 0 {
        // Any god can hear, and one they know may do as well as a stranger.
        open.push((first, FAMILIAR));
    }
    let god = drawn(world, &open)?;
    let month = world.month;
    if let Some(k) = around(world, id).pantheon.iter_mut().find(|k| k.god == god) {
        k.last = month;
    }
    let (own, other) = (has_one && !foreign.contains(&god), foreign.contains(&god));
    let tally = &mut world.stats.roles;
    tally.turned[role as usize] += 1;
    (tally.own, tally.others) = (tally.own + own as u32, tally.others + other as u32);
    Some(god)
}

/// The people around someone (see `World::tribe_around`), to change something about it.
fn around(world: &mut World, id: SimId) -> &mut Tribe {
    let at = world.tribe_around(id).id;
    if world.tribe.id != at
        && let Some(t) = world.tribe_index(at)
    {
        return &mut world.tribes[t];
    }
    &mut world.tribe
}

/// Something in someone's life went well, or badly, that is some god's business, and now and then they give it a thought and a little food.
fn occasion(world: &mut World, id: SimId, role: Role, (chance, gain): (f32, f32), well: bool) {
    if crate::living::is(world, id) && world.is_stepping() { return; }
    let s = world.sim(id);
    if !on(world) || !s.alive || !s.is_adult() || s.faith == NO_FAITH || !world.roles_rng.gen_bool((chance * s.norms[FAITH]).clamp(0.0, 1.0) as f64) {
        return;
    }
    let Some(god) = asks(world, id, role, None) else { return };
    pantheon::offer(world, id, god);
    if well {
        pantheon::thank_for(world, id, god, role, gain);
    } else {
        world.stats.pantheon.unanswered += 1;
        pantheon::lessen(world, id, god);
    }
}

/// Someone has brought in the harvest. Where the first fruits are kept as a feast, that is when they give thanks for it.
pub(crate) fn reaped(world: &mut World, id: SimId) {
    if calendar::keeps(world, Role::Grain) {
        return;
    }
    let well = world.sim(id).blighted < BLIGHTED;
    occasion(world, id, Role::Grain, HARVEST, well);
}

/// Someone spent this share of the month after big game.
pub(crate) fn hunted(world: &mut World, id: SimId, time: f32) {
    occasion(world, id, Role::Wild, (HUNT.0 * time.min(1.0), HUNT.1), true);
}

/// Those on board are back on land, whether or not the ship is.
pub(crate) fn landed(world: &mut World, party: &[SimId], well: bool) {
    for &id in party {
        occasion(world, id, Role::Sea, VOYAGE, well);
    }
}

/// Those near to someone who died commend them to whoever looks after the dead.
pub(crate) fn mourned(world: &mut World, dead: SimId) {
    if !on(world) {
        return;
    }
    let s = world.sim(dead);
    let near: BTreeSet<SimId> = s.partner.into_iter().chain(s.mother).chain(s.father).chain(s.children.iter().copied()).collect();
    for id in near {
        if world.sim(id).tribe == world.tribe.id {
            occasion(world, id, Role::Dead, MOURNING, true);
        }
    }
}

/// Smiths have a god of their own, and think of it now and then where it has no feast.
pub(crate) fn at_work(world: &mut World, id: SimId) {
    if specialists::is_smith(world.sim(id)) && !calendar::keeps(world, Role::Crafts) {
        occasion(world, id, Role::Crafts, FORGE, true);
    }
}

/// Whether somebody did someone enough of a wrong for them to ask for justice, and whether that is over: it was settled or paid for, whoever did it is
/// dead, or they have let go of it. To be poor or have a hard master is no wrong that a god sets right, or everyone would ask all the time.
pub(crate) fn wronged(world: &World, s: &Sim) -> bool {
    on(world) && s.grudges.iter().any(|g| g.weight >= WRONGED)
}

pub(crate) fn righted(s: &Sim) -> bool {
    s.grudges.iter().all(|g| let_go(g.weight))
}

/// Whether a grudge weighs too little to trouble a god with.
pub(crate) fn let_go(weight: f32) -> bool {
    weight < RIGHTED
}

/// Whom someone would ask a god of healing for: themselves, or a small child of theirs that is ill.
pub(crate) fn ailing(world: &World, s: &Sim) -> Option<SimId> {
    let ill = |s: &Sim| s.alive && world.month < s.ill_until;
    if !on(world) {
        return None;
    }
    let small = |c: &&Sim| c.is_born() && c.age < ages::FORAGING && ill(c);
    if ill(s) { Some(s.id) } else { s.children.iter().map(|&c| world.sim(c)).find(small).map(|c| c.id) }
}

/// Whether a priest prays over the sick to their own god: only where nobody knows a better one for it.
pub(crate) fn heals(world: &World, t: &Tribe, god: u32) -> bool {
    !on(world) || fit(world, god, Role::Healing) > 0.0 || !t.pantheon.iter().any(|k| fit(world, k.god, Role::Healing) > 0.0)
}

// ---- One god under two names, and gods who are kin ----

/// How well the peoples who have one of two gods know the other: from their own feasts, or from those of the best of their friends who has it.
pub(crate) fn touch(world: &World, a: u32, b: u32) -> f32 {
    let of = |god: u32| world.tribes.iter().filter(move |t| t.outcast.is_none() && honours(t, god));
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for (one, other) in [(a, b), (b, a)] {
        for x in of(one) {
            n += 1.0;
            sum += if honours(x, other) { 1.0 } else { of(other).map(|y| world.relation(x.id, y.id)).fold(0.0, f32::max) };
        }
    }
    TOGETHER * sum / n.max(1.0)
}

/// Each two gods of one role that anybody on the island still knows.
pub(crate) fn pairs(world: &World) -> Vec<(u32, u32)> {
    let gods: Vec<u32> = living(world).into_iter().filter(|&g| !jealous(world, g)).collect();
    let mut all = Vec::new();
    for (k, &a) in gods.iter().enumerate() {
        all.extend(gods[k + 1..].iter().filter(|&&b| same_role(world, a, b)).map(|&b| (a, b)));
    }
    all
}

/// All gods that someone holds first or beside others, or a people knows.
fn living(world: &World) -> BTreeSet<u32> {
    let known = world.tribes.iter().flat_map(|t| &t.pantheon).map(|k| k.god);
    known.chain(world.tribes.iter().flat_map(|t| pantheon::of_people(t).map(|g| g.0))).collect()
}

/// Of the peoples who have both of two gods, the part where each has priests or shrines of its own, whose people live by the difference.
pub(crate) fn told_apart(world: &World, a: u32, b: u32) -> f32 {
    let both = world.tribes.iter().filter(|t| pantheon::theirs(t, a) && pantheon::theirs(t, b));
    let (n, apart) = both.fold((0.0f32, 0.0f32), |(n, x), t| (n + 1.0, x + (pantheon::attended(world, t, a) && pantheon::attended(world, t, b)) as u32 as f32));
    apart / n.max(1.0)
}

/// What a year takes from the fame of gods.
pub(crate) fn year_passes(world: &mut World) {
    world.faiths.iter_mut().filter_map(|f| f.role.as_mut()).flat_map(|h| &mut h.thanks).for_each(|x| *x *= 1.0 - FADES);
}

pub(crate) fn related(world: &World, a: u32, b: u32) -> Option<Bond> {
    world.roles.kin.iter().find(|k| (k.a, k.b) == (a, b) || (k.a, k.b) == (b, a)).map(|k| k.bond)
}

/// People who worship two gods that have nothing to do with each other tell of them as kin after a while.
pub(crate) fn tell(world: &mut World, a: u32, b: u32, shared: f32) {
    let ties = |g: u32| world.roles.kin.iter().filter(|k| k.a == g || k.b == g).count();
    if jealous(world, a) || jealous(world, b) || related(world, a, b).is_some() || ties(a) >= RELATIVES || ties(b) >= RELATIVES {
        return;
    }
    let (Some(x), Some(y)) = (office(world, a), office(world, b)) else { return };
    let devotion = |t: &Tribe| pantheon::held(t, a).min(pantheon::held(t, b)) * t.members.len() as f32;
    let tellers = world.tribes.iter().filter(|t| t.outcast.is_none() && honours(t, a) && honours(t, b));
    let Some(t) = tellers.max_by(|x, y| devotion(x).total_cmp(&devotion(y)).then(y.id.cmp(&x.id))) else { return };
    let (id, names) = (t.id, [called(t, a), called(t, b)]);
    let borrowed = t.pantheon.iter().any(|k| (k.god == a || k.god == b) && k.from.is_some());
    if !world.roles_rng.gen_bool((TALE * shared).clamp(0.0, 1.0) as f64) {
        return;
    }
    let wed = |g: u32| world.roles.kin.iter().any(|k| k.bond == Bond::Spouses && (k.a == g || k.b == g));
    let mut open = vec![Bond::Parent, Bond::Siblings, Bond::Rivals];
    if x.she != y.she && !wed(a) && !wed(b) {
        open.push(Bond::Spouses);
    }
    let bond = open[pick(&mut world.roles_rng, open.len())];
    let turned = bond == Bond::Parent && world.roles_rng.gen_bool(0.5);
    let ((a, x), (b, y), names) = if turned { ((b, y), (a, x), [names[1], names[0]]) } else { ((a, x), (b, y), names) };
    world.roles.kin.push(Kin { a, b, bond });
    world.stats.roles.tales += 1;
    let is = match (bond, x.she, y.she) {
        (Bond::Spouses, false, _) => "is the husband of",
        (Bond::Spouses, true, _) => "is the wife of",
        (Bond::Parent, false, _) => "is the father of",
        (Bond::Parent, true, _) => "is the mother of",
        (Bond::Siblings, false, _) => "is the brother of",
        (Bond::Siblings, true, _) => "is the sister of",
        (Bond::Rivals, ..) => "has long been at odds with",
    };
    if borrowed {
        let text = format!("The {} have come to tell that {} {is} {}", people(id), name(world, names[0]), name(world, names[1]));
        world.chronicle(ChronicleKind::Tribe, 1, id, text);
    }
}

// ---- For those who look on ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let peoples: Vec<&Tribe> = world.tribes.iter().filter(|t| t.outcast.is_none() && !t.pantheon.is_empty()).collect();
    let n = peoples.len().max(1) as f32;
    let (mut pairs, mut heads, mut apart) = (0.0f32, 0.0f32, 0.0f32);
    for (k, x) in peoples.iter().enumerate() {
        for y in &peoples[k + 1..] {
            let both = x.pantheon.iter().filter(|g| honours(y, g.god)).count() as f32;
            let all = (x.pantheon.len() + y.pantheon.len()) as f32 - both;
            (pairs, heads, apart) = (pairs + 1.0, heads + (x.faith != y.faith) as u32 as f32, apart + 1.0 - both / all);
        }
    }
    let mut devotion: BTreeMap<u32, f32> = BTreeMap::new();
    for s in world.population().filter(|s| s.is_adult()) {
        pantheon::gods(s).for_each(|(god, w)| *devotion.entry(god).or_default() += w);
    }
    let all: f32 = devotion.values().sum();
    let t = &world.stats.roles;
    Year {
        living: living(world).len() as u32,
        known: peoples.iter().map(|t| t.pantheon.len()).sum::<usize>() as f32 / n,
        borrowed: peoples.iter().flat_map(|t| &t.pantheon).filter(|k| k.from.is_some()).count() as f32 / n,
        heads_apart: heads / pairs.max(1.0),
        known_apart: apart / pairs.max(1.0),
        greatest: devotion.values().fold(0.0f32, |a, &b| a.max(b)) / all.max(1.0),
        returned: t.returned,
        same: t.same,
        kin: world.roles.kin.len() as u32,
        forgotten: t.forgotten,
        turned: t.turned,
        feasts: calendar::year(world),
    }
}

pub(crate) const CSV_HEAD: &str = ",gods_living,gods_known,gods_borrowed,heads_apart,gods_apart,greatest_god,cults_returned,cults_same_role,gods_kin,gods_forgotten,asked_storm,asked_sun,asked_grain,asked_love,asked_war,asked_healing,asked_crafts,asked_sea,asked_wild,asked_dead";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let asked: String = self.turned.iter().map(|n| format!(",{n}")).collect();
        format!(
            ",{},{:.2},{:.2},{:.3},{:.3},{:.3},{},{},{},{}{asked}",
            self.living, self.known, self.borrowed, self.heads_apart, self.known_apart, self.greatest, self.returned, self.same, self.kin, self.forgotten
        )
    }
}

/// The report's line.
pub(crate) fn line(world: &World) -> Option<String> {
    if !on(world) {
        return None;
    }
    let (now, t) = (year(world), &world.stats.roles);
    let turned: Vec<String> = Role::ALL.iter().zip(t.turned).filter(|x| x.1 > 0).map(|(r, n)| format!("{n} for {}", r.name())).collect();
    let all: u32 = t.turned.iter().sum();
    Some(format!(
        "Pantheons: {} gods are known, {:.1} to each people, {:.1} of them from others; {:.0}% of the pairs of peoples have different gods at their head, and what two of them know is {:.0}% different. The greatest god has {:.0}% of all devotion. \
         People turned to a god {all} times ({}), {:.0}% of them to one of their own people's for that and {:.0}% to a stranger's. Peoples took over {} gods from each other and {} from beyond the sea, {} of them for something they had none for, and forgot {}; \
         another came to stand at the head {} times. {} cults went back to the god they had left, {} others became one with a god of the same role and {} with one of another; {} gods are told of as kin. {} fights were holy wars",
        now.living, now.known, now.borrowed, 100.0 * now.heads_apart, 100.0 * now.known_apart, 100.0 * now.greatest,
        turned.join(", "), 100.0 * t.own as f32 / all.max(1) as f32, 100.0 * t.others as f32 / all.max(1) as f32,
        t.from_peoples, t.from_realms, t.filled, t.forgotten, t.heads, t.returned, t.same, t.cross, now.kin, world.stats.pantheon.holy_wars
    ))
}

/// Where a people has a god from, if not from its own forebears.
fn lender(world: &World, from: Source) -> String {
    match from {
        Source::People(t) => world.lineage.iter().find(|b| b.id == t).map_or_else(|| "outcasts".to_string(), |b| format!("the {}", b.name)),
        Source::Realm(r) => levant::the(world, &world.offmap.realms[r].name),
    }
}

/// A people's name for one of its gods, for the report and the page: the god's alone, unless it has two of that name.
fn own_name(world: &World, t: &Tribe, k: &Known) -> String {
    let same = |name: &str| t.pantheon.iter().any(|o| o.god != k.god && levant::god(world, o.called) == Some(name));
    levant::god(world, k.called).filter(|name| !same(name)).map_or_else(|| levant::cult_name(world, k.called).unwrap_or_else(|| pantheon::name(world, k.called)), String::from)
}

/// All the gods of a people by its own names with their roles, for the report.
pub(crate) fn listed(world: &World, t: &Tribe) -> String {
    let one = |k: &Known| {
        let role = office(world, k.god).map_or("", |o| o.main.name());
        let from = k.from.map_or_else(String::new, |f| format!(", from {}", lender(world, f)));
        let feasts = calendar::told(world, t, k.god);
        format!("{} ({role}{from}{feasts}; {:.0}%)", own_name(world, t, k), 100.0 * pantheon::held(t, k.god))
    };
    if t.pantheon.is_empty() { String::new() } else { format!("; honours {}", sorted(t).iter().map(one).collect::<Vec<_>>().join(", ")) }
}

/// The most worshipped first.
fn sorted(t: &Tribe) -> Vec<Known> {
    let mut all = t.pantheon.clone();
    all.sort_by(|a, b| pantheon::held(t, b.god).total_cmp(&pantheon::held(t, a.god)).then(a.god.cmp(&b.god)));
    all
}

/// A people's gods for the page, as `[faith, its name here, share, whom it is from or null, month since when]`.
pub(crate) fn shown_of(world: &World, t: &Tribe) -> String {
    if !on(world) {
        return String::new();
    }
    let all = list(sorted(t), |k| format!("[{},{},{:.2},{},{}]", k.god, text(&own_name(world, t, &k)), pantheon::held(t, k.god), or_null(k.from.map(|f| text(&lender(world, f)))), k.since));
    format!("\"pantheon\":{all},")
}

/// What a faith's god is for, the first thing first, whether it is a goddess, and its kin as `[faith, what that one is to it]`, for the page.
pub(crate) fn shown(world: &World, god: u32) -> String {
    let Some(o) = office(world, god).filter(|_| on(world)) else { return String::new() };
    let kin = list(world.roles.kin.iter().filter(|k| k.a == god || k.b == god), |k| {
        let other = if k.a == god { k.b } else { k.a };
        let she = office(world, other).is_some_and(|o| o.she);
        let is = match (k.bond, k.a == other, she) {
            (Bond::Spouses, _, she) => if she { "wife" } else { "husband" },
            (Bond::Parent, true, she) => if she { "mother" } else { "father" },
            (Bond::Parent, false, she) => if she { "daughter" } else { "son" },
            (Bond::Siblings, _, she) => if she { "sister" } else { "brother" },
            (Bond::Rivals, ..) => "rival",
        };
        format!("[{other},{}]", text(is))
    });
    format!(",\"roles\":{},\"she\":{},\"kin\":{kin}", list(std::iter::once(o.main).chain(o.second), |r| text(r.name())), o.she)
}

/// Where gods have no names, one goes by its role and whose it is.
pub(crate) fn plainly(world: &World, god: u32) -> Option<String> {
    let o = office(world, god).filter(|_| on(world))?;
    Some(format!("the {} of {}", if o.she { "goddess" } else { "god" }, o.main.name()))
}

/// How many times the god at the head of the active tribe has changed is counted here.
pub(crate) fn heads(world: &mut World, old: u32) {
    world.stats.roles.heads += (old != NO_FAITH && old != world.tribe.faith && world.tribe.outcast.is_none()) as u32;
}

/// How open people are to a stranger's god, for those who preach one: more if there is none for that among them.
pub(crate) fn hearing(world: &World, t: &Tribe, god: u32) -> f32 {
    if lacks(world, t, god) { NEEDED } else { 1.0 }
}

/// How far a priest has something to fear from another's god: all the way if it is for the same.
pub(crate) fn rivals(world: &World, a: u32, b: u32) -> f32 {
    if !on(world) || same_role(world, a, b) || jealous(world, a) || jealous(world, b) { 1.0 } else { RIVAL }
}

/// Which gods among a people someone about to break with one of them might put first instead.
pub(crate) fn others_of(world: &World, god: u32) -> Vec<u32> {
    if on(world) { world.tribe.pantheon.iter().map(|k| k.god).filter(|&g| g != god && !jealous(world, g)).collect() } else { Vec::new() }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture;
    use crate::names::{FAMILY_COUNT, Tongues};
    use crate::pantheon::Others;
    use crate::specialists::Role as Work;
    use crate::world::Config;

    /// Founding tribes as they start out on a small island, with nobody devout by chance and everyone fed.
    fn world(tribes: u32, levant: bool) -> World {
        let mut w = World::new(Config { grid: 6, founding_tribes: tribes, starting_population: 30, years: 0, levant, ..Config::default() }, 4);
        for id in 0..w.sims.len() as SimId {
            let s = w.sim_mut(id);
            (s.starvation, s.age, s.store) = (-1.0, 300, 6.0);
            s.norms[FAITH] = 1.0;
        }
        w
    }

    fn role(w: &World, god: u32) -> Role {
        office(w, god).unwrap().main
    }

    /// A god of tribe `t` with this role, which gets one if it had none.
    fn of_role(w: &mut World, t: usize, main: Role) -> u32 {
        if let Some(k) = w.tribes[t].pantheon.iter().find(|k| role(w, k.god) == main) {
            return k.god;
        }
        let god = new_god(w, t, main);
        let k = known(w, god, None);
        w.tribes[t].pantheon.push(k);
        god
    }

    fn new_god(w: &mut World, t: usize, main: Role) -> u32 {
        let god = belief::found(w, w.tribes[t].id, [0.5; culture::COUNT], None);
        w.faiths[god as usize - 1].role = Some(Held { office: Office { main, second: None, she: false }, thanks: [0.0; ROLES] });
        god
    }

    fn lose(w: &mut World, t: usize, main: Role) {
        let gone: Vec<u32> = w.tribes[t].pantheon.iter().map(|k| k.god).filter(|&g| fit(w, g, main) > 0.0).collect();
        w.tribes[t].pantheon.retain(|k| !gone.contains(&k.god));
        let left = w.tribes[t].pantheon[0].god;
        for id in w.tribes[t].members.clone() {
            pantheon::bring_up(w, id, &[(left, 1.0)]);
        }
    }

    #[test]
    fn founders_bring_several_gods_of_different_roles_and_differ_in_whom_they_hold_first() {
        for levant in [true, false] {
            let w = world(4, levant);
            for t in &w.tribes {
                let mut roles: Vec<Role> = t.pantheon.iter().map(|k| role(&w, k.god)).collect();
                assert!(roles.len() >= 3 && honours(t, t.faith), "{roles:?}");
                roles.sort();
                roles.dedup();
                assert_eq!(roles.len(), t.pantheon.len());
                let first: BTreeSet<u32> = w.tribe_population(t).map(|s| s.faith).collect();
                assert!(first.len() > 1 && first.iter().all(|&g| honours(t, g)));
                assert!(w.tribe_population(t).all(|s| (among(s, t) - 1.0).abs() < 1e-4), "nobody is a stranger to their own people");
                // Each can be told from the others.
                let names: BTreeSet<String> = t.pantheon.iter().map(|k| own_name(&w, t, k)).collect();
                assert_eq!(names.len(), t.pantheon.len(), "{names:?}");
            }
            assert!(between(&w.tribes[0], &w.tribes[1]) < 0.01);
        }
    }

    #[test]
    fn every_old_cult_has_a_role_and_no_tongue_has_one_god_twice() {
        for lore in [Tongues::Levant, Tongues::Italy].map(levant::lore_of) {
            let mut all: Vec<&str> = Vec::new();
            for tongue in 0..FAMILY_COUNT {
                let gods: Vec<&str> = lore.tradition(tongue).map(|c| c.god).collect();
                assert!(lore.tradition(tongue).map(|c| c.office.main).collect::<BTreeSet<_>>().len() >= 4, "{gods:?}");
                assert!(lore.tradition(tongue).all(|c| c.office.second != Some(c.office.main)), "{gods:?}");
                all.extend(gods);
            }
            assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len(), "{all:?}");
            assert!(lore.tales.iter().all(|t| t.0 != t.1 && all.contains(&t.0) && all.contains(&t.1)));
            assert!(lore.asked.iter().flat_map(|gods| gods.iter()).all(|g| all.contains(g)));
        }
    }

    #[test]
    fn people_turn_to_the_god_whose_business_it_is() {
        let mut w = world(1, true);
        let (sea, dead) = (of_role(&mut w, 0, Role::Sea), of_role(&mut w, 0, Role::Dead));
        let id = w.tribes[0].members[0];
        // They are given to neither.
        let head = w.tribes[0].faith;
        pantheon::bring_up(&mut w, id, &[(head, 1.0)]);
        let count = |w: &mut World, role: Role, god: u32| (0..200).filter(|_| asks(w, id, role, None) == Some(god)).count();
        assert!(count(&mut w, Role::Sea, sea) > 120 && count(&mut w, Role::Dead, dead) > 100);
        assert_eq!((count(&mut w, Role::Dead, sea), count(&mut w, Role::Sea, dead)), (0, 0));
        // And thank the one they asked.
        let before = share(w.sim(id), sea);
        while w.stats.pantheon.answered == 0 {
            occasion(&mut w, id, Role::Sea, (1.0, 0.1), true);
        }
        assert!(before == 0.0 && w.sims.iter().any(|s| s.id == id && pantheon::gods(s).any(|g| fit(&w, g.0, Role::Sea) > 0.0)));
    }

    #[test]
    fn a_god_who_is_thanked_for_something_else_long_enough_is_asked_for_it() {
        let mut w = world(1, true);
        lose(&mut w, 0, Role::Sea);
        let god = w.tribes[0].pantheon[0].god;
        assert_eq!(fit(&w, god, Role::Sea), 0.0);
        (0..200).for_each(|_| thanked(&mut w, god, Role::Sea));
        assert_eq!(fit(&w, god, Role::Sea), SECOND);
        (0..200).for_each(|_| year_passes(&mut w));
        assert!(fit(&w, god, Role::Sea) < 0.01, "it is forgotten again");
    }

    #[test]
    fn a_people_without_a_god_for_it_hears_of_a_neighbours() {
        let mut w = world(2, true);
        let theirs = of_role(&mut w, 1, Role::Healing);
        lose(&mut w, 0, Role::Healing);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        // Side by side, and friends.
        let half = w.land.len() / 2;
        for c in 0..w.land.len() {
            w.land.owner[c] = if c < half { a } else { b };
        }
        (w.tribes[0].cells, w.tribes[1].cells) = ((0..half).collect(), (half..w.land.len()).collect());
        w.shift_relation(a, b, 0.5);
        w.activate(0);
        assert!(lacks(&w, &w.tribe, theirs));
        for id in w.tribe.members.clone() {
            if asks(&mut w, id, Role::Healing, None) == Some(theirs) {
                pantheon::thank_for(&mut w, id, theirs, Role::Healing, 0.12);
            }
        }
        pantheon::count(&mut w);
        let k = *w.tribe.pantheon.iter().find(|k| k.god == theirs).expect("it is known now");
        assert_eq!((k.from, w.stats.roles.from_peoples, w.stats.roles.filled), (Some(Source::People(b)), 1, 1));
        assert!(w.stats.roles.others > 0 && !lacks(&w, &w.tribe, theirs));
        assert!(w.chronicle.iter().any(|e| e.text.contains("who had no")), "{:?}", w.chronicle.last());
        // One more for the same finds little room.
        let rival = new_god(&mut w, 1, Role::Healing);
        let s = w.sim(w.tribe.members[0]);
        assert_eq!(room(&w, &w.tribe, s, rival), RIVAL);
    }

    #[test]
    fn a_god_nobody_holds_is_still_there_to_be_turned_to_until_it_is_forgotten() {
        let mut w = world(1, true);
        let god = of_role(&mut w, 0, Role::Crafts);
        let head = w.tribes[0].faith;
        w.tribes[0].members.clone().into_iter().for_each(|id| pantheon::bring_up(&mut w, id, &[(head, 1.0)]));
        w.activate(0);
        w.month = FORGOTTEN - 1;
        pantheon::count(&mut w);
        assert!(pantheon::held(&w.tribe, god) == 0.0 && honours(&w.tribe, god));
        let id = w.tribe.members[0];
        while asks(&mut w, id, Role::Crafts, None) != Some(god) {}
        w.month = 2 * FORGOTTEN - 2;
        pantheon::count(&mut w);
        assert!(honours(&w.tribe, god) && honours(&w.tribe, head));
        w.month += 1;
        pantheon::count(&mut w);
        assert!(!honours(&w.tribe, god) && honours(&w.tribe, head) && w.stats.roles.forgotten > 0);
    }

    /// Two gods that a people all worship and teach nothing, after so many years.
    fn after(years: u32, first: Role, other: Role) -> World {
        let mut w = world(1, true);
        w.tribes[0].pantheon.clear();
        w.roles.kin.clear();
        let (a, b) = (new_god(&mut w, 0, first), new_god(&mut w, 0, other));
        for god in [a, b] {
            (w.faiths[god as usize - 1].tenets, w.faiths[god as usize - 1].jealous) = (Default::default(), false);
            let k = known(&w, god, None);
            w.tribes[0].pantheon.push(k);
        }
        w.tribes[0].faith = a;
        w.tribes[0].members.clone().into_iter().for_each(|id| pantheon::bring_up(&mut w, id, &[(a, 0.6), (b, 0.4)]));
        w.tribes[0].gods = pantheon::gods_among(&w, &w.tribes[0].members);
        for year in 1..=years {
            w.month = 12 * year;
            pantheon::month(&mut w);
        }
        w
    }

    #[test]
    fn gods_of_one_role_become_one_and_others_never_do_but_are_told_of_as_kin() {
        let same = after(150, Role::Storm, Role::Storm);
        assert_eq!((same.stats.pantheon.mergers, same.stats.roles.same, same.stats.roles.cross), (1, 1, 0));
        assert!(same.tribes[0].pantheon.len() == 1 && same.roles.kin.is_empty());
        let other = after(400, Role::Storm, Role::Grain);
        assert_eq!((other.stats.pantheon.mergers, other.stats.roles.tales, other.roles.kin.len()), (0, 1, 1));
        assert!(other.pantheon.alike.is_empty() && other.tribes[0].pantheon.len() == 2);
        assert!(shown(&other, other.roles.kin[0].a).contains("\"kin\":[["));
    }

    #[test]
    fn each_people_goes_on_calling_a_god_by_its_own_name() {
        let mut w = world(2, true);
        let (a, b) = (new_god(&mut w, 0, Role::Storm), new_god(&mut w, 1, Role::Storm));
        for (t, god) in [(0, a), (1, b)] {
            w.tribes[t].pantheon.retain(|k| w.faiths[k.god as usize - 1].role.unwrap().office.main != Role::Storm);
            let k = known(&w, god, None);
            w.tribes[t].pantheon.push(k);
            w.tribes[t].members.clone().into_iter().for_each(|id| pantheon::bring_up(&mut w, id, &[(god, 1.0)]));
            w.tribes[t].gods = vec![(god, 1.0)];
        }
        pantheon::merge(&mut w, a, b);
        let god = pantheon::now(&w, a);
        assert_eq!(pantheon::now(&w, b), god);
        assert_eq!((called(&w.tribes[0], god), called(&w.tribes[1], god)), (a, b));
        assert_ne!(pantheon::told_by(&w, &w.tribes[0], god), pantheon::told_by(&w, &w.tribes[1], god));
        assert_eq!((w.stats.roles.same, w.stats.roles.returned), (1, 0));
        assert!(w.chronicle.iter().any(|e| e.text.contains("by its own name")));
    }

    #[test]
    fn a_jealous_faith_has_no_part_in_any_of_it() {
        let mut w = world(1, true);
        let strict = new_god(&mut w, 0, Role::Storm);
        w.faiths[strict as usize - 1].jealous = true;
        let m = w.tribes[0].members.clone();
        pantheon::bring_up(&mut w, m[0], &[(strict, 1.0)]);
        w.tribes[0].gods = vec![(strict, 0.5), (w.tribes[0].faith, 0.5)];
        w.activate(0);
        remember(&mut w);
        assert!(!honours(&w.tribe, strict), "nobody keeps its feasts beside others");
        assert_eq!((common(&w, w.sim(m[0]), w.sim(m[1])), asks(&mut w, m[0], Role::Sea, None)), (0.0, Some(strict)));
        assert!(common(&w, w.sim(m[1]), w.sim(m[2])) > 0.99);
        // The more gods there are to give up, the harder it is.
        assert!(dares(&w, w.sim(m[1]), strict) < 0.5);
        assert!(pairs(&w).iter().all(|p| p.0 != strict && p.1 != strict));
        assert_eq!(room(&w, &w.tribe, w.sim(m[1]), strict), 1.0);
        assert!(!calendar::on(&w, strict));
    }

    #[test]
    fn a_people_keeps_what_its_first_god_forbids_and_not_what_all_of_them_do() {
        let mut w = world(1, true);
        let head = w.tribes[0].faith;
        let others: Vec<u32> = w.tribes[0].pantheon.iter().map(|k| k.god).filter(|&g| g != head).collect();
        w.faiths[head as usize - 1].taboo = Taboo::BigGame;
        for (god, taboo) in others.iter().zip([Taboo::SmallGame, Taboo::Plants, Taboo::Grove].into_iter().cycle()) {
            w.faiths[*god as usize - 1].taboo = taboo;
        }
        let kept = |w: &World, taboo| pantheon::heed(pantheon::forbidden_to(w, &w.tribes[0], taboo));
        assert_eq!(kept(&w, Taboo::BigGame), 1.0);
        assert!([Taboo::SmallGame, Taboo::Plants, Taboo::Grove].into_iter().all(|t| kept(&w, t) < 0.7));
    }

    #[test]
    fn the_god_at_the_head_stays_until_most_hold_another() {
        let mut w = world(1, true);
        w.activate(0);
        let (head, other) = (w.tribe.faith, w.tribe.pantheon[1].god);
        assert_eq!(at_the_head(&w, &BTreeMap::from([(head, 2), (other, 10), (99, 9)])), Some(head));
        assert_eq!(at_the_head(&w, &BTreeMap::from([(head, 2), (other, 20), (99, 9)])), Some(other));
    }

    #[test]
    fn priests_of_other_gods_get_something_built_too() {
        let mut w = world(1, true);
        let (head, other) = (w.tribes[0].faith, w.tribes[0].pantheon[1].god);
        let (c, id) = (w.tribes[0].cells[0], w.tribes[0].members[0]);
        (w.sim_mut(id).faith, w.sim_mut(id).others, w.sim_mut(id).role) = (other, Others::default(), Some(Work::Priest));
        w.activate(0);
        assert_eq!(builds_for(&w, head), head);
        w.land.monument[c] = Some(belief::Monument { faith: head, progress: 1.0, raised: true });
        assert_eq!(builds_for(&w, head), other);
    }

    #[test]
    fn justice_is_asked_for_a_wrong_and_not_for_a_hard_life_and_healing_for_a_sick_child() {
        use crate::violence::{Cause, resent};
        let mut w = world(1, true);
        w.activate(0);
        let m = w.tribe.members.clone();
        w.sim_mut(m[0]).grievance = 2.0;
        assert!(!wronged(&w, w.sim(m[0])));
        w.cfg.crime = true;
        resent(&mut w, m[0], m[1], 0.8, Cause::Robbed);
        assert!(wronged(&w, w.sim(m[0])) && !righted(w.sim(m[0])));
        w.sim_mut(m[0]).grudges.clear();
        assert!(righted(w.sim(m[0])));
        assert_eq!(ailing(&w, w.sim(m[2])), None);
        (w.sim_mut(m[3]).age, w.sim_mut(m[3]).ill_until) = (24, w.month + 2);
        w.sim_mut(m[2]).children = vec![m[3]];
        assert_eq!(ailing(&w, w.sim(m[2])), Some(m[3]));
        w.sim_mut(m[2]).ill_until = w.month + 2;
        assert_eq!(ailing(&w, w.sim(m[2])), Some(m[2]));
    }

    #[test]
    fn tiny_learnt_fit_does_not_block_borrowing_from_a_neighbour() {
        let mut w = world(2, true);
        let theirs = of_role(&mut w, 1, Role::Healing);
        lose(&mut w, 0, Role::Healing);
        let own = w.tribes[0].pantheon[0].god;
        thanked(&mut w, own, Role::Healing);
        assert!(fit(&w, own, Role::Healing) > 0.0 && fit(&w, own, Role::Healing) < SOME_FIT);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        let half = w.land.len() / 2;
        for c in 0..w.land.len() {
            w.land.owner[c] = if c < half { a } else { b };
        }
        (w.tribes[0].cells, w.tribes[1].cells) = ((0..half).collect(), (half..w.land.len()).collect());
        w.shift_relation(a, b, 0.5);
        w.activate(0);
        let id = w.tribe.members[0];
        let borrowed = (0..200).filter(|_| asks(&mut w, id, Role::Healing, None) == Some(theirs)).count();
        assert!(borrowed > 0, "a single thank shouldn't shut out a neighbour's healing god");
    }

    #[test]
    fn a_god_with_a_raised_monument_or_priest_is_not_forgotten() {
        let mut w = world(1, true);
        let (stone, priested, idle) = (of_role(&mut w, 0, Role::Crafts), of_role(&mut w, 0, Role::Sea), of_role(&mut w, 0, Role::Dead));
        let head = w.tribes[0].faith;
        w.tribes[0].members.clone().into_iter().for_each(|id| pantheon::bring_up(&mut w, id, &[(head, 1.0)]));
        let c = w.tribes[0].cells[0];
        w.land.monument[c] = Some(belief::Monument { faith: stone, progress: 1.0, raised: true });
        let priest = w.tribes[0].members[0];
        (w.sim_mut(priest).faith, w.sim_mut(priest).others, w.sim_mut(priest).role) = (priested, Others::default(), Some(Work::Priest));
        w.tribes[0].gods.clear();
        w.activate(0);
        w.month = FORGOTTEN + 1;
        remember(&mut w);
        assert!(honours(&w.tribe, stone) && honours(&w.tribe, priested) && !honours(&w.tribe, idle));
    }

    #[test]
    fn a_jealous_tribe_does_not_share_pantheon_overlap_with_polytheists() {
        let mut w = world(2, true);
        let strict = new_god(&mut w, 0, Role::Storm);
        w.faiths[strict as usize - 1].jealous = true;
        w.tribes[1].pantheon = w.tribes[0].pantheon.clone();
        w.tribes[1].gods = w.tribes[0].gods.clone();
        w.tribes[0].faith = strict;
        w.tribes[0].gods = vec![(strict, 1.0)];
        assert_eq!(pantheon::between(&w, &w.tribes[0], &w.tribes[1]), 0.0);
        assert_eq!(pantheon::between(&w, &w.tribes[1], &w.tribes[0]), 0.0);
        assert_eq!(in_law(&w, &w.tribes[0], &w.tribes[1]), 0.0);
    }

    #[test]
    fn a_head_god_under_five_percent_yields_to_a_clear_leader() {
        let mut w = world(1, true);
        w.activate(0);
        let (head, a, b, c) = (w.tribe.faith, w.tribe.pantheon[1].god, w.tribe.pantheon[2].god, 99u32);
        assert_eq!(at_the_head(&w, &BTreeMap::from([(head, 1), (a, 12), (b, 10), (c, 9)])), Some(a));
        assert_eq!(at_the_head(&w, &BTreeMap::from([(head, 0), (a, 10), (b, 10)])), Some(a));
        let mut flat: BTreeMap<u32, u32> = (100..112).map(|g| (g, 2)).collect();
        flat.insert(head, 1);
        assert_eq!(at_the_head(&w, &flat), Some(head));
    }

    #[test]
    fn worlds_stay_sound_and_the_switch_draws_nothing() {
        let run = |pantheons: bool| {
            let cfg = Config { grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 3, farming_tribes: 2, tech_pace: 2.0, years: 50, pantheons, ..Config::default() };
            let mut w = World::new(cfg, 5);
            w.run_while(|w| {
                let there = |god: u32| god > 0 && w.faiths[god as usize - 1].merged.is_none();
                for t in &w.tribes {
                    let gods: BTreeSet<u32> = t.pantheon.iter().map(|k| k.god).collect();
                    assert!(gods.len() == t.pantheon.len() && gods.iter().all(|&g| there(g) && !jealous(w, g)));
                }
                assert!(w.roles.kin.iter().all(|k| k.a != k.b && there(k.a) && there(k.b)));
                true
            });
            w
        };
        let (with, without) = (run(true), run(false));
        assert!(with.stats.roles.own > 0 && with.stats.roles.cross == 0 && line(&with).is_some());
        assert!(without.tribes.iter().all(|t| t.pantheon.is_empty()) && without.faiths.iter().all(|f| f.role.is_none()));
        assert_eq!(without.roles_rng, World::new(Config { years: 0, ..without.cfg.clone() }, 5).roles_rng);
        assert_eq!((line(&without), shown(&without, 1), shown_of(&without, &without.tribes[0])), (None, String::new(), String::new()));
    }
}
