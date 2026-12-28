//! Many gods: people worship several, and come to see two of them as one.
//!
//! `Sim::faith` is the god someone holds first. Beside it they may have up to three `others`, each
//! with a share of their devotion; the first has what is left, so the shares always come to one.
//! Two questions carry everything: how big someone's **share** in a god is, and how far the gods of
//! two people, or of two peoples, **overlap** (the sum of the smaller shares). Offerings, tithes, gifts and
//! pilgrimages go by the first, and so do taboos and teachings. Resentment, marriage, mercy, persecution
//! and holy war go by the second.
//!
//! **Taking up others.** People take up a god of whoever they are married to, of a patron or chief, of a priest
//! who lives among them, of those they trade with, or of a temple they went to see. And in a
//! drought, a sickness, a war or before a birth they make an offering to a god and ask for help. When
//! it is over they thank the one they asked last, whether or not it did anything. When it is not, they ask
//! another. Devotion drifts to the gods who have rites, priests and temples where someone lives, and
//! who are worshipped in their house. What falls under a small share is dropped, and a god
//! who outgrows the first becomes the first.
//!
//! **One god under two names.** Where many people worship two gods who teach much the same, and the peoples who
//! hold them get on, the two slowly come to be seen as one. Then one cult passes into the other with all it has. Its number
//! still leads to what became of it (`now`).
//!
//! **Jealous faiths** allow no other god. Whoever takes one up gives up all others, and has to give it up to
//! take up another. That makes them hard to join and hard to leave, and those who hold them share nothing with anyone else.
//!
//! Missionaries, schisms and priests from over the sea can all come in by one door: `turn`.
//!
//! Draws from `World::pantheon_rng`. With `--no-many-gods` nobody has any others, every share is one or
//! nothing, and no draws are made.

use crate::belief::{self, NO_FAITH, Taboo, Tenets};
use crate::chronicle::{list, or_null, text};
use crate::culture::{self, TABOO};
use crate::disasters;
use crate::genes::Trait;
use crate::levant;
use crate::maths::Maths;
use crate::patronage;
use crate::publicworks;
use crate::calendar;
use crate::roles::{self, Role};
use crate::sim::{Sim, SimId, ages};
use crate::social;
use crate::specialists;
use crate::world::{ChronicleKind, Tribe, World, people};
use rand::Rng;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// How many gods someone may have beside the first, how many where gods have no roles and there is no year of feasts to bring each to mind (see
/// `roles`), and the share under which one is dropped.
pub const MOST: usize = 6;
const FEW: usize = 3;
const LEAST: f32 = 0.06;
/// How many times the share of the first another needs to become the first.
const OUTGROWS: f32 = 1.1;
/// The least a priest keeps for the god they serve.
const PRIESTLY: f32 = 0.6;
/// Share of a people's devotion from which a god counts as one of theirs: they look after its monuments and
/// spare its groves, and its priests speak for them.
pub(crate) const THEIRS: f32 = 0.15;
/// Share from which it has feasts of its own, and how many more a ruler's god has.
const FEASTED: f32 = 0.05;
const RULERS: f32 = 1.5;
/// Shares up to which a taboo is not kept at all, and from which it is kept as by those with no other god.
const HEEDED: [f32; 2] = [0.3, 0.7];

/// Share that a god gets whom someone takes up, or comes round to further.
const TAKES_UP: f32 = 0.2;
/// The same for one who seemed to help, by what it was about: a drought, a sickness, a birth, a war or a wrong.
const THANKS: [f32; 5] = [0.2, 0.12, 0.1, 0.12, 0.12];
/// The least a god gets of someone who never worshipped it before.
const FIRST_THANKS: f32 = 0.1;
/// What is left of a god's share who didn't.
const FORSAKEN: f32 = 0.6;
/// What going to its temple adds.
const SEEN: f32 = 0.06;

/// Monthly chance that someone who is open to it takes up a god of whoever they are married to, and the chance
/// that one of two who trade takes up the other's.
const AT_HOME: f32 = 0.006;
const TRADERS: f32 = 0.02;
/// Chance that someone who has not worshipped a god goes along to see its temple.
const GOES_ALONG: f32 = 0.3;

/// Monthly drift of devotion to gods as they are served, and what counts for that: fresh rites, a priest,
/// a monument or temple, whoever they are married to, and habit; and how much more all of it counts for the more there is.
const DRIFT: f32 = 0.006;
const RITES: f32 = 0.35;
const PRIEST: f32 = 0.25;
const TEMPLE: f32 = 0.2;
const HOUSE: f32 = 0.4;
const HABIT: f32 = 0.3;
const SATED: f32 = 0.75;

/// Monthly chance that the most devout ask a god for help, in the same order as `THANKS` (in a war, that those who
/// fought credit the god their leader asked), and the months they wait for rain.
const PRAYS: [f32; 5] = [0.5, 0.8, 0.6, 0.6, 0.1];
const PATIENCE: u32 = 12;
/// Thanks that a god is remembered for when it first comes up, by what it is for; how much of that is forgotten in a year;
/// and how much more often one is asked for what it is known for than for what it isn't.
const FIRST_KNOWN: f32 = 20.0;
const FORGOTTEN: f32 = 0.05;
const FAME: f32 = 8.0;
/// Weight of a god someone only knows of when they choose whom to ask, and of one who has just failed them.
const KNOWN: f32 = 0.3;
const FAILED: f32 = 0.2;
/// Share of their store that they offer, the most of it, and what of it a priest of that god gets.
const OFFERS: f32 = 0.04;
const MOST_OFFERED: f32 = 1.0;
const PRIESTS_PART: f32 = 0.5;
/// Months before a birth that a mother starts to pray.
const NEAR_TERM: u32 = 3;

/// Chance that a faith is jealous: one that a people has always held, one of a band that left, one a prophet
/// preaches against the old, one of the freed and one of outcasts; what is added where people were leaned
/// on for their faith in the last years, and the least if the faith it broke with was.
const JEALOUS: [f32; 5] = [0.02, 0.05, 0.12, 0.25, 0.1];
const EMBITTERED: f32 = 0.25;
const REMEMBERED: u32 = 20 * 12;
const LIKE_THE_OLD: f32 = 0.5;
/// How readily people give up all other gods for one, or a jealous god for others, next to taking one up beside theirs.
const GIVES_UP: f32 = 0.25;
/// How many times as much a jealous faith resents others and is resented, and as seldom it marries out.
const RESENTS: f32 = 2.0;
const APART: f32 = 1.5;
/// How much a chief with many gods minds someone who only has others, next to one who allows no other or
/// someone who refuses theirs.
const TOLERATES: f32 = 0.2;

/// How fast two gods come to be seen as one, in a year, if everyone who holds one holds the other, they teach the same and
/// all are friends; how much is forgotten of it in a year; how far apart on average their teachings may be; the least share
/// of the smaller cult who must hold both, and how many; how many times as fast it goes for two faiths of a god of one name; and
/// how much the priests and temples of two gods undo of it in a year where all who worship them live by one.
const GROW_ALIKE: f32 = 0.08;
const GROW_APART: f32 = 0.01;
const TOO_FAR: f32 = 0.45;
const IN_BOTH: f32 = 0.15;
const FEWEST: u32 = 6;
const NAMESAKES: f32 = 2.0;
const TOLD_APART: f32 = 0.03;
/// Relations between their peoples below which it goes backwards instead, and what it does for them when two become one.
const HOSTILE: f32 = -0.1;
const ONE_FAITH: f32 = 0.2;
/// Followers of the smaller next to the larger from which what only the smaller teaches is kept.
const HEARD: f32 = 0.4;

/// The gods someone has beside the first, with the share of each. Places without a god have none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Others([(u32, f32); MOST]);

/// What people ask a god for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Drought,
    Sickness,
    /// Of this one, themselves or a small child of theirs, whatever ails them. Where some god is for healing, people don't wait for a plague to ask it.
    Ill(SimId),
    /// Of this child.
    Birth(SimId),
    /// Done to them by others. Only where some god is for justice (see `roles`).
    Wrong,
}

impl Trouble {
    fn kind(self) -> usize {
        match self {
            Trouble::Drought => 0,
            Trouble::Sickness | Trouble::Ill(_) => 1,
            Trouble::Birth(_) => 2,
            Trouble::Wrong => 4,
        }
    }
}

const WAR: usize = 3;
/// The same in the order of `THANKS`, for those who turn to a god for its role.
const ROLE_OF: [Role; 5] = [Role::Storm, Role::Healing, Role::Love, Role::War, Role::Sun];

/// Whom someone asked for help, with what and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vow {
    pub god: u32,
    pub trouble: Trouble,
    pub since: u32,
}

/// Through whom, or for what, someone takes up a god.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Spouse,
    Patron,
    Priest,
    Neighbours,
    Trade,
    Temple,
    Prayer,
    Force,
    /// At a feast of its own (see `calendar`).
    Feast,
}

pub const CAUSES: usize = 9;
const TOLD: [&str; CAUSES] = ["by marriage", "from patrons and chiefs", "from priests", "from neighbours", "in trade", "at temples", "for answered prayers", "by force", "at feasts"];

/// Why someone drops one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lost {
    Neglect,
    Unanswered,
    /// For others who mattered more.
    Crowded,
    /// For a jealous one, or with one.
    Renounced,
}

/// Where a new faith comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Old,
    Band,
    Prophet,
    Freed,
    Outcast,
}

/// What came of it, over a run. The last four are counted without many gods too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub taken_up: [u32; CAUSES],
    pub dropped: [u32; 4],
    /// Another god became the first.
    pub outgrown: u32,
    /// Would-be prophets who joined those who broke with the old faith before them.
    pub joined: u32,
    pub mergers: u32,
    pub jealous: u32,
    /// Offered with a prayer, in months of food, and what of it went to priests; prayers answered and not.
    pub offered: f64,
    pub to_priests: f64,
    pub prayers: u32,
    pub answered: u32,
    pub unanswered: u32,
    /// People leaned on by chiefs of a jealous faith; for one, by others; and the rest.
    pub leaned: [u32; 3],
    /// Fights that were holy wars to those who began them; risings by people who shared too little with their ruler; and
    /// marriages at home, and those among them of people who hold different gods first.
    pub holy_wars: u32,
    pub risings: u32,
    pub weddings: u32,
    pub mixed: u32,
}

/// How it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// How far two cults are on the way to be seen as one, 0 to 1, the lower number first.
    pub alike: BTreeMap<(u32, u32), f32>,
    /// When somebody was last leaned on for their faith, by tribe.
    leaned: BTreeMap<u32, u32>,
    /// Those still alive who went along when a faith broke with another, by faith.
    broke: BTreeMap<u32, Vec<SimId>>,
}

/// How it stands at the end of a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    /// Share of the grown-ups with more than one god, gods for each, and how far someone's overlap with those of their
    /// people, and those of one people with another's.
    pub several: f32,
    pub gods: f32,
    pub within: f32,
    pub between: f32,
    pub faiths: u32,
    pub jealous: u32,
    pub jealous_people: u32,
    taken_up: u32,
    dropped: u32,
    mergers: u32,
    leaned: [u32; 3],
}

pub fn on(world: &World) -> bool {
    world.cfg.many_gods && world.cfg.belief
}

// ---- Shares ----

/// Rounding is no difference of faith.
fn snug(x: f32) -> f32 {
    if x > 0.999 { 1.0 } else if x < 0.001 { 0.0 } else { x }
}

impl Others {
    /// What the first god has.
    fn leave(&self) -> f32 {
        1.0 - self.0.iter().fold(0.0, |sum, g| sum + g.1)
    }
}

/// How many gods people have room for beside the first.
fn beside_one(world: &World) -> usize {
    if roles::on(world) { MOST } else { FEW }
}

/// Someone's gods with the share of each, the one they hold first before the others.
pub fn gods(s: &Sim) -> impl Iterator<Item = (u32, f32)> + use<> {
    gods_of(s.faith, s.others)
}

pub(crate) fn gods_of(faith: u32, others: Others) -> impl Iterator<Item = (u32, f32)> {
    std::iter::once((faith, others.leave())).chain(others.0).filter(|g| g.0 != NO_FAITH)
}

/// Someone's share in a god: all or nothing for those who only have one.
pub fn share(s: &Sim, god: u32) -> f32 {
    if s.faith == god {
        s.others.leave()
    } else if god == NO_FAITH {
        0.0
    } else {
        s.others.0.iter().find(|g| g.0 == god).map_or(0.0, |g| g.1)
    }
}

/// How far the gods of two people overlap, 0 to 1.
pub fn overlap(a: &Sim, b: &Sim) -> f32 {
    if a.others == Others::default() && b.others == Others::default() {
        return if a.faith == b.faith { 1.0 } else { 0.0 };
    }
    snug(gods(a).map(|(god, w)| w.min(share(b, god))).sum())
}

/// How far two people have gods in common. Where each people knows several, those of someone's people count as well (see `roles`).
pub(crate) fn common(world: &World, a: &Sim, b: &Sim) -> f32 {
    if roles::on(world) { snug(roles::common(world, a, b)) } else { overlap(a, b) }
}

/// A people's gods, each with the mean share it has of its grown-ups, as of the start of their month. A people who
/// have not had one yet go by the one faith they hold.
pub(crate) fn of_people(t: &Tribe) -> impl Iterator<Item = (u32, f32)> + '_ {
    let one = t.gods.is_empty().then_some((t.faith, 1.0));
    one.into_iter().chain(t.gods.iter().copied()).filter(|g| g.0 != NO_FAITH)
}

/// The share a god has of a people's devotion.
pub(crate) fn held(t: &Tribe, god: u32) -> f32 {
    if t.gods.is_empty() {
        return if t.faith == god { 1.0 } else { 0.0 };
    }
    t.gods.iter().find(|g| g.0 == god).map_or(0.0, |g| g.1)
}

/// Whether a god is one of a people's.
pub(crate) fn theirs(t: &Tribe, god: u32) -> bool {
    held(t, god) >= THEIRS || roles::honours(t, god)
}

/// How far the gods of two peoples overlap.
pub(crate) fn between(world: &World, a: &Tribe, b: &Tribe) -> f32 {
    if !a.pantheon.is_empty() && !b.pantheon.is_empty() && !jealous(world, a.faith) && !jealous(world, b.faith) {
        return snug(roles::between(a, b));
    }
    if a.gods.is_empty() && b.gods.is_empty() {
        return if a.faith == b.faith { 1.0 } else { 0.0 };
    }
    snug(of_people(a).map(|(god, w)| w.min(held(b, god))).sum())
}

/// How far someone's gods are those of a people.
pub(crate) fn among(s: &Sim, t: &Tribe) -> f32 {
    if !t.pantheon.is_empty() {
        return snug(roles::among(s, t));
    }
    if t.gods.is_empty() {
        return if t.faith == NO_FAITH && s.faith == NO_FAITH { 1.0 } else { share(s, t.faith) };
    }
    snug(gods(s).map(|(god, w)| w.min(held(t, god))).sum())
}

/// How strictly a taboo is kept that comes with this share of someone's devotion, next to by those with no other god.
pub(crate) fn heed(share: f32) -> f32 {
    let x = ((share - HEEDED[0]) / (HEEDED[1] - HEEDED[0])).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The share of someone's devotion that goes to gods who forbid something.
pub(crate) fn forbidden(world: &World, s: &Sim, taboo: Taboo) -> f32 {
    let own = gods(s).filter(|g| belief::taboo(world, g.0) == Some(taboo)).map(|g| g.1).sum();
    if roles::on(world) && !jealous(world, s.faith) && roles::kept_by_all(world, world.tribe_around(s.id), taboo) { HEEDED[1].max(own) } else { own }
}

/// The same for a people.
pub(crate) fn forbidden_to(world: &World, t: &Tribe, taboo: Taboo) -> f32 {
    let own = of_people(t).filter(|g| belief::taboo(world, g.0) == Some(taboo)).map(|g| g.1).sum();
    if roles::kept_by_all(world, t, taboo) { HEEDED[1].max(own) } else { own }
}

/// Whether a faith allows no other god.
pub fn jealous(world: &World, god: u32) -> bool {
    god.checked_sub(1).and_then(|k| world.faiths.get(k as usize)).is_some_and(|f| f.jealous)
}

/// What became of a faith: itself, or what it was merged into.
pub fn now(world: &World, god: u32) -> u32 {
    let mut god = god;
    while let Some((into, _)) = god.checked_sub(1).and_then(|k| world.faiths.get(k as usize)).and_then(|f| f.merged) {
        god = into;
    }
    god
}

/// Lay down whom someone worships, by weights: the least and the last are dropped, and shares set to come to one. `kept` holds on to
/// the first whatever happens, and `most` is how many there may be beside it. Returns how many were dropped.
fn arrange(s: &mut Sim, all: &mut Vec<(u32, f32)>, kept: bool, most: usize) -> u32 {
    let (faith, others, lost) = arranged(s.faith, s.others, all, kept, most);
    (s.faith, s.others) = (faith, others);
    lost
}

/// The same for someone who holds these, without doing it: whom they would hold first, whom beside it, and how many they would drop.
fn arranged(mut faith: u32, mut others: Others, all: &mut Vec<(u32, f32)>, kept: bool, most: usize) -> (u32, Others, u32) {
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let Some(&(top, best)) = all.first() else { return (faith, others, 0) };
    let own = all.iter().find(|g| g.0 == faith).map_or(0.0, |g| g.1);
    let sum: f32 = all.iter().map(|g| g.1).sum();
    if kept {
        // Whoever serves a god has the others in what is left.
        let rest = (sum - own).max(1e-6);
        let room = (1.0 - PRIESTLY) / PRIESTLY * own.max(1e-6);
        if rest > room {
            all.iter_mut().filter(|g| g.0 != faith).for_each(|g| g.1 *= room / rest);
        }
    } else if best > OUTGROWS * own {
        faith = top;
    }
    let sum: f32 = all.iter().map(|g| g.1).sum();
    let had = all.len();
    all.retain(|g| g.0 == faith || g.1 >= LEAST * sum);
    if let Some(at) = all.iter().position(|g| g.0 == faith) {
        let own = all.remove(at);
        all.truncate(most);
        all.insert(0, own);
    }
    let sum: f32 = all.iter().map(|g| g.1).sum();
    others = Others::default();
    for (place, g) in others.0.iter_mut().zip(&all[1..]) {
        *place = (g.0, g.1 / sum);
    }
    (faith, others, (had - all.len()) as u32)
}

/// A god gets a further share of someone's devotion, out of that of all their others. Neither may be jealous.
/// Returns whether they hold another first now.
pub(crate) fn deepen(world: &mut World, id: SimId, god: u32, by: f32, cause: Cause) -> bool {
    if crate::living::is(world, id) && world.is_stepping() && !matches!(cause, Cause::Force | Cause::Prayer) { return false; }
    let most = beside_one(world);
    let s = world.sim_mut(id);
    let (old, had) = (s.faith, share(s, god) > 0.0);
    if had && s.others == Others::default() {
        return false;
    }
    let mut all: Vec<(u32, f32)> = gods(s).map(|(g, w)| (g, w * (1.0 - by) + if g == god { by } else { 0.0 })).collect();
    if !had {
        all.push((god, by));
    }
    let priest = specialists::is_priest(s);
    let lost = arrange(s, &mut all, priest, most);
    let (has, turned) = (share(s, god) > 0.0, s.faith != old);
    let tally = &mut world.stats.pantheon;
    tally.taken_up[cause as usize] += (!had && has) as u32;
    // One who found no room was never taken up.
    tally.dropped[Lost::Crowded as usize] += lost - (!had && !has) as u32;
    tally.outgrown += turned as u32;
    turned
}

/// A god who didn't help loses some of someone's devotion.
pub(crate) fn lessen(world: &mut World, id: SimId, god: u32) {
    let s = world.sim(id);
    if share(s, god) == 0.0 || s.others == Others::default() {
        return;
    }
    let priest = specialists::is_priest(s);
    let mut all: Vec<(u32, f32)> = gods(s).map(|(g, w)| (g, if g == god { w * FORSAKEN } else { w })).collect();
    let most = beside_one(world);
    let s = world.sim_mut(id);
    let old = s.faith;
    let lost = arrange(s, &mut all, priest, most);
    let turned = s.faith != old;
    world.stats.pantheon.dropped[Lost::Unanswered as usize] += lost;
    world.stats.pantheon.outgrown += turned as u32;
}

/// How much more of someone's devotion a god would have after all this, or less: `Some` is a further share as in `deepen`, and `None` a prayer
/// it did nothing about, as in `lessen`. Nothing is changed.
pub(crate) fn would_give(world: &World, id: SimId, god: u32, steps: &[Option<f32>]) -> f32 {
    let s = world.sim(id);
    if !s.alive || !s.is_adult() {
        return 0.0;
    }
    let (kept, most, jealous) = (specialists::is_priest(s), beside_one(world), jealous(world, god) || jealous(world, s.faith));
    let of = |faith: u32, others: Others| gods_of(faith, others).find(|g| g.0 == god).map_or(0.0, |g| g.1);
    let (mut faith, mut others) = (s.faith, s.others);
    for &step in steps {
        let had = of(faith, others) > 0.0;
        if had && others == Others::default() || step.is_none() && !had || step.is_some() && jealous {
            continue;
        }
        let mut all: Vec<(u32, f32)> = gods_of(faith, others).map(|(g, w)| (g, match step {
            Some(by) => w * (1.0 - by) + if g == god { by } else { 0.0 },
            None => if g == god { w * FORSAKEN } else { w },
        })).collect();
        if let (false, Some(by)) = (had, step) {
            all.push((god, by));
        }
        (faith, others, _) = arranged(faith, others, &mut all, kept, most);
    }
    of(faith, others) - share(s, god)
}

/// What share of someone's devotion it is worth to a god to be thanked for this.
pub(crate) fn thanks_for(trouble: Trouble) -> f32 {
    THANKS[trouble.kind()]
}

/// Someone holds one god and no other.
fn only(world: &mut World, id: SimId, god: u32) {
    let s = world.sim_mut(id);
    let gone = gods(s).filter(|g| g.0 != god).count() as u32;
    (s.faith, s.others) = (god, Others::default());
    world.stats.pantheon.dropped[Lost::Renounced as usize] += gone;
}

/// Someone comes round to a god. This is the one door by which people take up any: beside those they have, or if either allows no
/// other, instead of all of them, and that is much to ask. Returns whether they hold another first now.
pub(crate) fn turn(world: &mut World, id: SimId, god: u32, cause: Cause) -> bool {
    if crate::living::is(world, id) && world.is_stepping() && cause != Cause::Force { return false; }
    if !on(world) {
        world.sim_mut(id).faith = god;
        return true;
    }
    let god = now(world, god);
    let s = world.sim(id);
    if god == NO_FAITH || share(s, god) >= 1.0 {
        return false;
    }
    if jealous(world, god) || jealous(world, s.faith) {
        if specialists::is_priest(s) || cause != Cause::Force && !world.pantheon_rng.gen_bool(willing(world, s, god)) {
            return false;
        }
        only(world, id, god);
        world.stats.pantheon.taken_up[cause as usize] += 1;
        return true;
    }
    deepen(world, id, god, TAKES_UP, cause)
}

/// Those who go along with a new faith hold it in place of the one it broke with, and keep their others if it lets them.
pub(crate) fn follow(world: &mut World, id: SimId, new: u32) {
    if jealous(world, new) {
        only(world, id, new);
        return;
    }
    let s = world.sim_mut(id);
    s.faith = new;
    if let Some(g) = s.others.0.iter_mut().find(|g| g.0 == new) {
        *g = (NO_FAITH, 0.0);
    }
}

/// How many times as readily someone listens to talk of other gods: those who allow no other are kept to theirs by whoever holds it with them.
pub(crate) fn kept_to(world: &World, s: &Sim) -> f32 {
    if jealous(world, s.faith) { belief::company(world, s) } else { 1.0 }
}

/// Chance that someone helps out another who asks. Those of a faith that allows no other are as good as kin to each other, the devout most.
pub(crate) fn helps(world: &World, giver: &Sim, asker: &Sim) -> f64 {
    let chance = social::generosity_chance(giver, asker);
    if on(world) && giver.faith == asker.faith && jealous(world, giver.faith) {
        1.0 - (1.0 - chance) * (1.0 - giver.norms[culture::FAITH] as f64)
    } else {
        chance
    }
}

/// The gods of some people as they are now, with the mean share of each: for a people that has just become one of its own and may have
/// holy ground before its first month, and for those who leave the island.
pub(crate) fn gods_among(world: &World, group: &[SimId]) -> Vec<(u32, f32)> {
    if on(world) { counted(world, group) } else { Vec::new() }
}

/// What became of gods that were taken along, the most worshipped first. Beside one who allows no other there are none.
pub(crate) fn brought(world: &World, gods: &[(u32, f32)]) -> Vec<(u32, f32)> {
    let mut sums: BTreeMap<u32, f32> = Default::default();
    gods.iter().for_each(|&(god, w)| *sums.entry(now(world, god)).or_default() += w);
    let mut all: Vec<(u32, f32)> = sums.into_iter().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let first = all.first().map(|g| g.0);
    all.retain(|g| Some(g.0) == first || first.is_some_and(|f| !jealous(world, f)) && !jealous(world, g.0));
    all
}

/// A newcomer was brought up with these gods.
pub(crate) fn bring_up(world: &mut World, id: SimId, gods: &[(u32, f32)]) {
    let Some(&(first, _)) = gods.first() else { return };
    let most = beside_one(world);
    let s = world.sim_mut(id);
    (s.faith, s.others) = (first, Others::default());
    arrange(s, &mut gods.to_vec(), false, most);
}

/// What a child holds beside the god they were given first: some of what each parent does.
pub(crate) fn passed_on(world: &World, parents: &[&Sim], faith: u32, weight: impl Fn(&Sim) -> f32) -> Others {
    let mut others = Others::default();
    if !on(world) || jealous(world, faith) || parents.iter().all(|p| p.others == Others::default() && now(world, p.faith) == faith) {
        return others;
    }
    let mut all: Vec<(u32, f32)> = vec![(faith, 0.0)];
    for p in parents {
        for (god, w) in gods(p) {
            let (god, w) = (now(world, god), w * weight(p));
            if jealous(world, god) {
                continue;
            }
            match all.iter_mut().find(|g| g.0 == god) {
                Some(g) => g.1 += w,
                None => all.push((god, w)),
            }
        }
    }
    let own = all.remove(0).1;
    if own <= 0.0 {
        return others;
    }
    let sum = own + all.iter().map(|g| g.1).sum::<f32>();
    all.retain(|g| g.1 >= LEAST * sum);
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.truncate(beside_one(world));
    let sum = own + all.iter().map(|g| g.1).sum::<f32>();
    for (place, g) in others.0.iter_mut().zip(all) {
        *place = (g.0, g.1 / sum);
    }
    others
}

/// How much use the active tribe has for another priest of a god, next to a people of one god who have none.
pub(crate) fn wanted(world: &World, god: u32) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let has = world.tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && specialists::is_priest(s) && s.faith == god).count();
    0.5 + 0.5 * held(&world.tribe, god).max(calendar::part_of_year(&world.tribe, god)) / (1 + has) as f32
}

/// Which of someone's gods a gift is for: each as often as its share.
pub(crate) fn one_of(world: &mut World, id: SimId) -> u32 {
    if !on(world) || world.sim(id).others == Others::default() {
        return world.sim(id).faith;
    }
    let all: Vec<(u32, f32)> = gods(world.sim(id)).collect();
    drawn(world, &all).unwrap_or(world.sim(id).faith)
}

/// Which god the active tribe's next rite is for. Each of theirs has its feasts, and a small one more of them than its share of the
/// worship; their ruler's has more again. Those who allow no other hold rites for no other.
pub(crate) fn honoured(world: &mut World, ruling: u32) -> Option<u32> {
    if !on(world) || jealous(world, ruling) {
        return None;
    }
    if roles::on(world) {
        return None;
    }
    let ours = |g: &(u32, f32)| g.0 == ruling || g.1 >= FEASTED && !jealous(world, g.0);
    let mut all: Vec<(u32, f32)> = of_people(&world.tribe).filter(ours).collect();
    all.iter_mut().for_each(|g| g.1 = g.1.sqrt() * if g.0 == ruling { RULERS } else { 1.0 });
    if all.len() < 2 { None } else { drawn(world, &all) }
}

/// One of several by weight.
fn drawn(world: &mut World, all: &[(u32, f32)]) -> Option<u32> {
    let sum: f32 = all.iter().map(|g| g.1).sum();
    if sum <= 0.0 {
        return None;
    }
    let mut x = world.pantheon_rng.gen_range(0.0..sum);
    for &(god, w) in all {
        if x < w {
            return Some(god);
        }
        x -= w;
    }
    all.iter().rev().find(|g| g.1 > 0.0).map(|g| g.0)
}

// ---- A month among one's own ----

/// The gods of some people's grown-ups as they are now, the most worshipped first.
fn counted(world: &World, members: &[SimId]) -> Vec<(u32, f32)> {
    let mut sums: BTreeMap<u32, f32> = Default::default();
    let mut n = 0.0f32;
    for s in members.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult() && s.faith != NO_FAITH) {
        n += 1.0;
        for (god, w) in gods(s) {
            *sums.entry(god).or_default() += w;
        }
    }
    let mut all: Vec<(u32, f32)> = sums.into_iter().map(|(god, w)| (god, w / n)).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// At the start of the active tribe's month: whom they worship between them.
pub(crate) fn count(world: &mut World) {
    if on(world) {
        world.tribe.gods = counted(world, &world.tribe.members);
        roles::remember(world);
    }
}

/// How well each god is served where the active tribe lives. The first that is done for one counts most. A feast in a people's calendar does its
/// work on the day (see `calendar`), and counts for nothing here.
fn served(world: &World) -> Vec<(u32, f32)> {
    let tribe = &world.tribe;
    let rite = |god: u32| world.month < tribe.rite_until && tribe.rite_faith == god && !calendar::on(world, belief::ruling_faith(world));
    let priest = |god: u32| tribe.members.iter().map(|&m| world.sim(m)).any(|s| s.alive && specialists::is_priest(s) && s.faith == god);
    let of = |god: u32| [(RITES, rite(god)), (PRIEST, priest(god)), (TEMPLE, shrine(world, tribe, god))].into_iter().filter(|x| x.1).map(|x| x.0).sum::<f32>().sqrt();
    of_people(tribe).map(|(god, _)| (god, of(god))).collect()
}

/// How open someone is to a god who isn't theirs: those who hold with tradition least, and most among people who care for gods at all.
pub(crate) fn open(s: &Sim, around: &Tribe) -> f32 {
    (1.25 - s.t(Trait::Tradition) / 100.0).clamp(0.25, 1.0) * (0.5 + around.customs[culture::FAITH])
}

/// Once a month people of the active tribe ask gods for help and thank them for it, take up what is worshipped in their house, and
/// care more for the gods who are served where they live.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let dry = disasters::parched(world, &world.tribe);
    let served = served(world);
    // Whom they thank for rain, and how many had never worshipped that god before.
    let mut thanked: BTreeMap<u32, [u32; 2]> = Default::default();
    for id in world.tribe.members.clone() {
        if !world.sim(id).alive || !world.sim(id).is_adult() {
            continue;
        }
        pray(world, id, dry, &mut thanked);
        if crate::living::is(world, id) { continue; }
        roles::at_work(world, id);
        at_home(world, id);
        drift(world, id, &served);
    }
    give_thanks(world, thanked);
}

/// Someone takes up a god of whoever they are married to.
fn at_home(world: &mut World, id: SimId) {
    let s = world.sim(id);
    let Some(p) = s.partner.map(|p| world.sim(p)).filter(|p| p.alive) else { return };
    if p.faith == s.faith && p.others == Others::default() || specialists::is_priest(s) {
        return;
    }
    let Some((god, _)) = gods(p).filter(|g| g.1 >= THEIRS && share(s, g.0) == 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))) else { return };
    let chance = AT_HOME * (0.5 + 0.5 * p.norms[culture::FAITH]) * open(s, &world.tribe) * belief::resonance(world, s, god) * kept_to(world, s) * roles::room(world, &world.tribe, s, god);
    if world.pantheon_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        turn(world, id, god, Cause::Spouse);
    }
}

/// Devotion drifts to where it is called for: each god's share comes nearer to the part it has of all that keeps someone
/// at worship. So several gods can be looked after beside each other, and one whom nobody serves any more fades.
fn drift(world: &mut World, id: SimId, served: &[(u32, f32)]) {
    let s = world.sim(id);
    if s.others == Others::default() {
        return;
    }
    let partner = s.partner.map(|p| world.sim(p)).filter(|p| p.alive);
    let priest = specialists::is_priest(s);
    let habit = HABIT * (0.5 + s.t(Trait::Tradition) / 100.0);
    let calls = |(god, w): (u32, f32)| {
        let all = habit * w + served.iter().find(|g| g.0 == god).map_or(0.0, |g| g.1) + partner.map_or(0.0, |p| HOUSE * share(p, god));
        // A god who has much already gains less by more, so a small one can live on in a house that keeps to it.
        all.to_the(SATED)
    };
    let mut all: Vec<(u32, f32)> = gods(s).collect();
    let called: Vec<f32> = all.iter().map(|&g| calls(g)).collect();
    let sum: f32 = called.iter().sum();
    for (g, x) in all.iter_mut().zip(called) {
        g.1 += DRIFT * (x / sum - g.1);
    }
    let most = beside_one(world);
    let s = world.sim_mut(id);
    let old = s.faith;
    let lost = arrange(s, &mut all, priest, most);
    let turned = s.faith != old;
    world.stats.pantheon.dropped[Lost::Neglect as usize] += lost;
    world.stats.pantheon.outgrown += turned as u32;
}

/// What a god is known for, as parts of one: births are commoner than droughts, so what counts is how much of all the thanks for
/// each it gets.
fn renown(world: &World, god: u32) -> [f32; 4] {
    let known = world.faiths[god as usize - 1].known;
    let mut part = [0.0f32; 4];
    for (k, x) in part.iter_mut().enumerate() {
        let all: f32 = world.faiths.iter().filter(|f| f.merged.is_none()).map(|f| f.known[k]).sum();
        *x = known[k] / all.max(1.0);
    }
    let sum: f32 = part.iter().sum();
    if sum > 0.0 { part.map(|x| x / sum) } else { [0.25; 4] }
}

/// Whom someone asks for help, after `failed` did nothing: one of their own, or one they know of. Those of neighbours only cross their mind once their
/// own have failed them.
fn asks(world: &mut World, id: SimId, what: usize, around: &[(u32, f32)], failed: Option<u32>) -> Option<u32> {
    if roles::on(world) {
        return roles::asks(world, id, ROLE_OF[what], failed);
    }
    let s = world.sim(id);
    let mut all: Vec<(u32, f32)> = gods(s).collect();
    if !jealous(world, s.faith) {
        let openness = open(s, world.tribe_around(id));
        let house = s.partner.map(|p| world.sim(p)).filter(|p| p.alive);
        for (god, w) in around.iter().copied().chain(house.into_iter().flat_map(gods)) {
            if share(s, god) == 0.0 && !jealous(world, god) {
                // A few who swear by a god are enough for all to have heard of it.
                let w = KNOWN * w.sqrt() * openness;
                match all.iter_mut().find(|g| g.0 == god) {
                    Some(g) => g.1 = g.1.max(w),
                    None => all.push((god, w)),
                }
            }
        }
    }
    if let Some(g) = all.iter_mut().find(|g| Some(g.0) == failed) {
        g.1 *= FAILED;
    }
    all.iter_mut().for_each(|g| g.1 *= 1.0 + FAME * renown(world, g.0)[what]);
    drawn(world, &all)
}

/// The gods someone in the active tribe hears of: those of their own people, and of neighbours who aren't enemies.
fn heard_of(world: &World, abroad: bool) -> Vec<(u32, f32)> {
    let mut all: Vec<(u32, f32)> = of_people(&world.tribe).collect();
    if abroad {
        for other in world.neighbouring_tribes(&world.tribe.cells, world.tribe.id) {
            if world.relation(world.tribe.id, other) >= HOSTILE {
                all.extend(world.tribes.iter().filter(|t| t.id == other).flat_map(of_people));
            }
        }
    }
    all
}

/// Someone in trouble asks a god for help, and thanks it, or gives up on it, later.
fn trouble(world: &World, s: &Sim, dry: bool) -> Option<Trouble> {
    let trouble = match s.carrying {
        _ if dry => Some(Trouble::Drought),
        _ if s.sick.is_some() => Some(Trouble::Sickness),
        Some(child) if world.sim(child).age + NEAR_TERM >= ages::BIRTH => Some(Trouble::Birth(child)),
        _ if roles::wronged(world, s) => Some(Trouble::Wrong),
        _ => None,
    };
    trouble.or_else(|| roles::ailing(world, s).map(Trouble::Ill))
}

/// In trouble a person may ask even a god they have only heard of.
pub(crate) fn may_ask(world: &World, s: &Sim, god: u32) -> bool {
    on(world) && (god == s.faith || !jealous(world, god) && !jealous(world, s.faith))
        && trouble(world, s, disasters::parched(world, &world.tribe)).is_some()
}

pub(crate) fn petition(world: &mut World, id: SimId, god: u32) {
    world.stats.pantheon.prayers += 1;
    if !on(world) { return; }
    if let Some(trouble) = trouble(world, world.sim(id), disasters::parched(world, &world.tribe)) {
        world.sim_mut(id).vow = Some(Vow { god, trouble, since: world.month });
    } else {
        deepen(world, id, god, SEEN, Cause::Prayer);
    }
}

pub(crate) fn renounce(world: &mut World, id: SimId, god: u32) {
    let most = beside_one(world);
    let s = world.sim_mut(id);
    let mut kept = gods(s).filter(|g| g.0 != god).collect();
    arrange(s, &mut kept, specialists::is_priest(s), most);
    if s.vow.is_some_and(|v| v.god == god) { s.vow = None; }
    world.stats.pantheon.dropped[Lost::Renounced as usize] += 1;
}

pub(crate) fn willing(world: &World, s: &Sim, god: u32) -> f64 {
    if on(world) && (jealous(world, god) || jealous(world, s.faith)) {
        if specialists::is_priest(s) { 0.0 } else { (GIVES_UP * roles::dares(world, s, god)) as f64 }
    } else { 1.0 }
}

fn pray(world: &mut World, id: SimId, dry: bool, thanked: &mut BTreeMap<u32, [u32; 2]>) {
    let s = world.sim(id);
    let month = world.month;
    let trouble = trouble(world, s, dry);
    let mut failed = None;
    if let Some(vow) = s.vow {
        let heard = match vow.trouble {
            Trouble::Drought if dry => (month >= vow.since + PATIENCE).then_some(false),
            Trouble::Drought => Some(true),
            Trouble::Sickness => s.sick.is_none().then_some(true),
            Trouble::Ill(who) if !world.sim(who).alive => Some(false),
            Trouble::Ill(who) => (month >= world.sim(who).ill_until).then_some(true),
            Trouble::Wrong if roles::righted(s) => Some(true),
            Trouble::Wrong => (month >= vow.since + roles::WAITS).then_some(false),
            Trouble::Birth(child) => {
                let c = world.sim(child);
                (!c.alive || s.carrying != Some(child)).then_some(c.alive)
            }
        };
        let Some(heard) = heard else {
            // An old petition over a wrong gives way to a drought, a plague or a birth.
            if crate::living::is(world, id) { return; }
            if vow.trouble == Trouble::Wrong && matches!(trouble, Some(Trouble::Drought | Trouble::Sickness | Trouble::Birth(_))) {
                world.sim_mut(id).vow = None;
            } else {
                return;
            }
            let Some(trouble) = trouble else { return };
            let devotion = world.sim(id).norms[culture::FAITH];
            if !world.pantheon_rng.gen_bool((PRAYS[trouble.kind()] * devotion).clamp(0.0, 1.0) as f64) {
                return;
            }
            let around = if roles::on(world) { Vec::new() } else { heard_of(world, false) };
            let Some(god) = asks(world, id, trouble.kind(), &around, None) else { return };
            offer(world, id, god);
            crate::sacrifice::vowed(world, id, god);
            world.sim_mut(id).vow = Some(Vow { god, trouble, since: month });
            return;
        };
        world.sim_mut(id).vow = None;
        if heard {
            let new = share(world.sim(id), vow.god) == 0.0;
            thank(world, id, vow.god, vow.trouble.kind());
            if !crate::living::is(world, id) { crate::sacrifice::thanked(world, id, vow.god); }
            if vow.trouble == Trouble::Drought {
                let n = thanked.entry(vow.god).or_default();
                (n[0], n[1]) = (n[0] + 1, n[1] + new as u32);
            }
            return;
        }
        world.stats.pantheon.unanswered += 1;
        lessen(world, id, vow.god);
        let same = !roles::on(world) || trouble.is_some_and(|t| t.kind() == vow.trouble.kind());
        // There is nothing more to ask for, or no hurry to ask another.
        if same && matches!(vow.trouble, Trouble::Wrong | Trouble::Ill(_)) {
            return;
        }
        if same {
            failed = Some(vow.god);
        }
    }
    let Some(trouble) = trouble else { return };
    let devotion = world.sim(id).norms[culture::FAITH];
    if crate::living::is(world, id) { return; }
    if failed.is_none() && !world.pantheon_rng.gen_bool((PRAYS[trouble.kind()] * devotion).clamp(0.0, 1.0) as f64) {
        return;
    }
    let around = if roles::on(world) { Vec::new() } else { heard_of(world, failed.is_some()) };
    let Some(god) = asks(world, id, trouble.kind(), &around, failed) else { return };
    offer(world, id, god);
    crate::sacrifice::vowed(world, id, god);
    world.sim_mut(id).vow = Some(Vow { god, trouble, since: month });
}

/// Someone who has food to spare gives a little of it with a prayer. A priest of that god who lives among them gets some of it, and the rest is burnt.
pub(crate) fn offer(world: &mut World, id: SimId, god: u32) {
    if crate::living::is(world, id) && world.is_stepping() { return; }
    world.stats.pantheon.prayers += 1;
    let gift = offering(world, id);
    if gift <= 0.0 { return; }
    give(world, id, god, gift);
}

pub(crate) fn offering(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    let gift = (OFFERS * (0.5 + s.norms[culture::FAITH]) * (s.store - 1.0)).clamp(0.0, MOST_OFFERED);
    if gift <= 0.0 || !patronage::free(world, id) || s.starvation > 0.0 { 0.0 } else { gift }
}

fn give(world: &mut World, id: SimId, god: u32, gift: f32) {
    let priest = world.tribe_around(id).members.iter().copied().find(|&m| m != id && specialists::is_priest(world.sim(m)) && patronage::free(world, m) && world.sim(m).faith == god);
    world.sim_mut(id).store -= gift;
    if let Some(p) = priest {
        crate::household::put(world, p, PRIESTS_PART * gift);
        world.stats.pantheon.to_priests += (PRIESTS_PART * gift) as f64;
    }
    world.stats.pantheon.offered += gift as f64;
}

/// A god seemed to help someone.
fn thank(world: &mut World, id: SimId, god: u32, what: usize) {
    if let Some(x) = world.faiths[god as usize - 1].known.get_mut(what) {
        *x += 1.0;
    }
    thank_for(world, id, god, ROLE_OF[what], THANKS[what]);
}

/// The same for anything that is some god's business, by what share of their devotion that is worth.
pub(crate) fn thank_for(world: &mut World, id: SimId, god: u32, role: Role, gain: f32) {
    world.stats.pantheon.answered += 1;
    roles::thanked(world, god, role);
    let s = world.sim(id);
    if jealous(world, god) || jealous(world, s.faith) {
        // A jealous god is only ever asked by its own.
        return;
    }
    if share(s, god) < 1.0 {
        // Whoever thanks a god for the first time means it, however small the matter.
        let gain = if share(s, god) == 0.0 { gain.max(FIRST_THANKS) } else { gain };
        deepen(world, id, god, gain, Cause::Prayer);
    }
}

/// The active tribe's thanks for rain, if enough of them agree on whom they owe it to.
fn give_thanks(world: &mut World, thanked: BTreeMap<u32, [u32; 2]>) {
    let Some((god, [n, new])) = thanked.into_iter().max_by_key(|&(god, [n, _])| (n, Reverse(god))) else { return };
    let grown = world.tribe.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).is_adult()).count() as u32;
    if n < 5 || 5 * n < grown {
        return;
    }
    let id = world.tribe.id;
    let strange = 2 * new >= n;
    let tail = if strange { ", whom most of them had never worshipped before" } else { "" };
    let text = format!("When the rains came back the {} thanked {} for it{tail}", people(id), called_here(world, &world.tribe, god));
    world.chronicle(ChronicleKind::Tribe, 1 + strange as u8, id, text);
}

/// Before a battle whoever leads a side asks a god for victory, with an offering. Returns which.
pub(crate) fn before_battle(world: &mut World, leader: SimId) -> Option<u32> {
    if !on(world) || !world.sim(leader).alive || world.sim(leader).faith == NO_FAITH {
        return None;
    }
    let around: Vec<(u32, f32)> = of_people(world.tribe_around(leader)).collect();
    let god = asks(world, leader, WAR, &around, None)?;
    offer(world, leader, god);
    crate::sacrifice::vowed(world, leader, god);
    Some(god)
}

/// Some who fought beside each other lived to see how it ended, and which god had been asked.
pub(crate) fn fought(world: &mut World, asked: Option<u32>, party: &[SimId], won: bool) {
    let Some(god) = asked else { return };
    for &id in party {
        let s = world.sim(id);
        if !s.alive || !world.pantheon_rng.gen_bool((PRAYS[WAR] * s.norms[culture::FAITH]).clamp(0.0, 1.0) as f64) {
            continue;
        }
        if won {
            thank(world, id, god, WAR);
        } else if share(world.sim(id), god) > 0.0 {
            world.stats.pantheon.unanswered += 1;
            lessen(world, id, god);
        }
    }
}

// ---- Abroad ----

/// Traders tell each other of their gods.
pub(crate) fn on_the_road(world: &mut World, carriers: &[SimId], host: SimId) {
    if !on(world) {
        return;
    }
    for &c in carriers {
        for (from, to) in [(c, host), (host, c)] {
            let (a, b) = (world.sim(from), world.sim(to));
            if !a.alive || !b.alive || specialists::is_priest(b) || a.faith == NO_FAITH || share(b, a.faith) > 0.0 {
                continue;
            }
            let chance = TRADERS * a.norms[culture::FAITH] * open(b, world.tribe_around(to)) * belief::resonance(world, b, a.faith) * kept_to(world, b) * roles::room(world, world.tribe_around(to), b, a.faith);
            let god = a.faith;
            if world.pantheon_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
                turn(world, to, god, Cause::Trade);
            }
        }
    }
}

/// Whether someone goes along with pilgrims to a temple of a god they have never worshipped.
pub(crate) fn curious(world: &mut World, id: SimId, god: u32) -> bool {
    let s = world.sim(id);
    if !on(world) || share(s, god) > 0.0 || jealous(world, s.faith) || jealous(world, god) {
        return false;
    }
    let chance = GOES_ALONG * open(s, world.tribe_around(id)) * s.norms[culture::FAITH];
    world.pantheon_rng.gen_bool(chance.clamp(0.0, 1.0) as f64)
}

/// Pilgrims have seen the temple of a god.
pub(crate) fn seen(world: &mut World, party: &[SimId], god: u32) {
    if !on(world) || jealous(world, god) {
        return;
    }
    for &id in party {
        if share(world.sim(id), god) == 0.0 {
            turn(world, id, god, Cause::Temple);
        } else {
            deepen(world, id, god, SEEN, Cause::Temple);
        }
    }
}

// ---- Jealous faiths ----

/// Whether a faith that has just come about allows no other.
pub(crate) fn begins(world: &mut World, faith: u32, origin: Origin, tribe: u32) {
    if !on(world) {
        return;
    }
    roles::begins(world, faith);
    // It is for something from the first, and may become known for something else.
    let what = world.pantheon_rng.gen_range(0..4u32) as usize;
    let what = match roles::office(world, faith) {
        Some(o) => ROLE_OF[..=WAR].iter().position(|&r| r == o.main),
        None => Some(levant::asked_for(world, faith).unwrap_or(what)),
    };
    if let Some(what) = what {
        world.faiths[faith as usize - 1].known[what] = FIRST_KNOWN;
    }
    let leaned = world.pantheon.leaned.get(&tribe).is_some_and(|&m| world.month < m + REMEMBERED);
    let old = world.faiths[faith as usize - 1].from.is_some_and(|f| jealous(world, now(world, f)));
    // A god that has its place among others of old doesn't deny them.
    let chance = if roles::on(world) && origin == Origin::Old { 0.0 } else { JEALOUS[origin as usize] } + if leaned { EMBITTERED } else { 0.0 };
    let chance = if old { chance.max(LIKE_THE_OLD) } else { chance };
    if world.pantheon_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        world.faiths[faith as usize - 1].jealous = true;
        world.stats.pantheon.jealous += 1;
    }
}

/// The faiths that went into `god`, itself included, and broke with what is `other` now.
fn breaks(world: &World, god: u32, other: u32) -> impl Iterator<Item = u32> + '_ {
    world.faiths.iter().filter(move |f| now(world, f.id) == god && f.from.is_some_and(|x| now(world, x) == other)).map(|f| f.id)
}

/// Whether a god is that of people who broke with another.
pub(crate) fn broke_with(world: &World, god: u32, other: u32) -> bool {
    god != other && breaks(world, god, other).next().is_some()
}

/// A faith has just broken with another, and those who hold it now won't forget why.
pub(crate) fn broke(world: &mut World, faith: u32) {
    if on(world) {
        let who = world.sims.iter().filter(|s| s.alive && s.is_adult() && s.faith == faith).map(|s| s.id).collect();
        world.pantheon.broke.insert(faith, who);
    }
}

/// Whether anyone is alive who was there when one of two gods' people broke with the other's.
fn unforgotten(world: &World, a: u32, b: u32) -> bool {
    breaks(world, a, b).chain(breaks(world, b, a)).any(|f| world.pantheon.broke.contains_key(&f))
}

/// A sentence to tell of a new faith with, if it is a jealous one.
pub(crate) fn claims(world: &World, faith: u32) -> &'static str {
    match (jealous(world, faith), world.stats.pantheon.jealous) {
        (false, _) => "",
        (true, 1) => ". It allows no other god beside its own, and nobody had ever heard of such a thing",
        (true, _) => ". It allows no other god beside its own",
    }
}

/// How much someone resents a ruler for their gods, next to how much they would one who shares none of them.
pub(crate) fn resents(world: &World, s: &Sim, ruling: u32, chief: Option<&Sim>) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let apart = 1.0 - chief.filter(|c| c.faith == ruling).map_or_else(|| share(s, ruling), |c| common(world, s, c));
    apart * if jealous(world, s.faith) || jealous(world, ruling) { RESENTS } else { 1.0 }
}

/// How much less two people would marry for what each believes, 0 to 1 or more.
pub(crate) fn estranged(world: &World, a: &Sim, b: &Sim) -> f32 {
    (1.0 - common(world, a, b)) * if jealous(world, a.faith) || jealous(world, b.faith) { APART } else { 1.0 }
}

/// Whether a ruler minds what someone believes, and how much next to one who minds it most. Those who allow no other god lean on
/// anyone else, and are leaned on by anyone; whoever has several himself seldom sees what is wrong with another.
pub(crate) fn minds(world: &World, ruler: &Sim, s: &Sim) -> f32 {
    if crate::heresies::rival(world, ruler.faith, s.faith) {
        return 1.0;
    }
    let apart = 1.0 - common(world, ruler, s);
    if apart <= 0.5 {
        0.0
    } else if !on(world) || jealous(world, ruler.faith) || jealous(world, s.faith) {
        apart
    } else {
        TOLERATES * apart
    }
}

/// Whether a ruler looks the other way after all.
pub(crate) fn lets_be(world: &mut World, ruler: SimId, id: SimId) -> bool {
    let minds = minds(world, world.sim(ruler), world.sim(id));
    on(world) && !world.pantheon_rng.gen_bool(minds.clamp(0.0, 1.0) as f64)
}

/// Somebody was leaned on, and it is not forgotten.
pub(crate) fn leaned_on(world: &mut World, ruler: SimId, id: SimId) {
    if !on(world) {
        return;
    }
    let of = if jealous(world, world.sim(ruler).faith) { 0 } else if jealous(world, world.sim(id).faith) { 1 } else { 2 };
    world.stats.pantheon.leaned[of] += 1;
    let (tribe, month) = (world.tribe.id, world.month);
    world.pantheon.leaned.insert(tribe, month);
}

/// Between two people who marry: whether they hold different gods first.
pub(crate) fn wed(world: &mut World, a: SimId, b: SimId) {
    let mixed = world.cfg.belief && world.sim(a).faith != world.sim(b).faith;
    let tally = &mut world.stats.pantheon;
    (tally.weddings, tally.mixed) = (tally.weddings + 1, tally.mixed + mixed as u32);
}

// ---- One god under two names ----

/// How far apart two faiths' teachings are, on what both have a view of. Where they never speak of the same thing, there
/// is not much to quarrel about, nor to agree on.
fn quarrel(a: &Tenets, b: &Tenets) -> f32 {
    let gaps: Vec<f32> = a.iter().zip(b).filter_map(|(x, y)| Some(((*x)? - (*y)?).abs())).collect();
    if gaps.is_empty() { TOO_FAR / 2.0 } else { gaps.iter().sum::<f32>() / gaps.len() as f32 }
}

/// How far two gods are asked for the same things, 0 to 1.
fn same_use(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let dot = |x: &[f32; 4], y: &[f32; 4]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>();
    let size = dot(a, a) * dot(b, b);
    if size > 0.0 { dot(a, b) / size.sqrt() } else { 1.0 }
}

/// Once a year between tribes' months: gods who are worshipped by the same people come to be seen as one, or are told apart again.
pub(crate) fn month(world: &mut World) {
    if !on(world) || !world.month.is_multiple_of(12) {
        return;
    }
    let (mut holders, mut both): (BTreeMap<u32, u32>, BTreeMap<(u32, u32), u32>) = Default::default();
    for s in world.population().filter(|s| s.is_adult()) {
        let mut own: Vec<u32> = gods(s).map(|g| g.0).collect();
        own.sort_unstable();
        for (k, &a) in own.iter().enumerate() {
            *holders.entry(a).or_default() += 1;
            own[k + 1..].iter().for_each(|&b| *both.entry((a, b)).or_default() += 1);
        }
    }
    world.faiths.iter_mut().flat_map(|f| &mut f.known).for_each(|x| *x *= 1.0 - FORGOTTEN);
    let mut broke = std::mem::take(&mut world.pantheon.broke);
    broke.values_mut().for_each(|who| who.retain(|&id| world.sim(id).alive));
    broke.retain(|_, who| !who.is_empty());
    world.pantheon.broke = broke;
    let kept_up = kept_up(world);
    roles::year_passes(world);
    let mut alike = std::mem::take(&mut world.pantheon.alike);
    for (pair, x) in &mut alike {
        *x -= GROW_APART;
        if !roles::on(world) && (!holders.contains_key(&pair.0) || !holders.contains_key(&pair.1)) {
            *x = 0.0;
        }
    }
    if roles::on(world) {
        between_roles(world, &holders, &both, &mut alike);
        both.clear();
    }
    for (&(a, b), &n) in &both {
        let shared = n as f32 / holders[&a].min(holders[&b]) as f32;
        if n < FEWEST || shared < IN_BOTH || jealous(world, a) || jealous(world, b) || crate::heresies::rival(world, a, b) {
            continue;
        }
        let (x, y) = (&world.faiths[a as usize - 1], &world.faiths[b as usize - 1]);
        let namesakes = levant::god(world, a).is_some_and(|god| levant::god(world, b) == Some(god));
        let like = (1.0 - quarrel(&x.tenets, &y.tenets) / TOO_FAR).max(0.0) * if namesakes { NAMESAKES } else { same_use(&renown(world, a), &renown(world, b)) };
        let warm = warmth(world, a, b);
        if warm < HOSTILE {
            alike.entry((a, b)).and_modify(|x| *x -= 2.0 * GROW_APART);
        } else if like > 0.0 && !unforgotten(world, a, b) {
            // Those who serve either of them live by the difference.
            let apart: f32 = [a, b].iter().filter_map(|god| kept_up.get(god)).sum::<f32>() / 2.0;
            *alike.entry((a, b)).or_default() += GROW_ALIKE * shared * like * (0.5 + warm.max(0.0)).min(1.0) - TOLD_APART * apart;
        }
    }
    alike.retain(|_, x| *x > 0.0);
    let mut one: Vec<((u32, u32), f32)> = alike.iter().filter(|x| *x.1 >= 1.0).map(|(&k, &x)| (k, x)).collect();
    world.pantheon.alike = alike;
    one.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    for ((a, b), _) in one {
        // Either may have become another this very year.
        if world.faiths[a as usize - 1].merged.is_none() && world.faiths[b as usize - 1].merged.is_none() && !crate::heresies::rival(world, a, b) {
            merge(world, a, b);
        }
    }
}

/// The same where each god has a role: only those of one role come to be seen as one, by those who worship both and by peoples who get on. Of the others who are
/// worshipped by the same people it is told how they are related.
fn between_roles(world: &mut World, holders: &BTreeMap<u32, u32>, both: &BTreeMap<(u32, u32), u32>, alike: &mut BTreeMap<(u32, u32), f32>) {
    let shared = |a: u32, b: u32| match both.get(&(a, b)) {
        Some(&n) if n >= FEWEST => Some(n as f32 / holders[&a].min(holders[&b]) as f32).filter(|&x| x >= IN_BOTH),
        _ => None,
    };
    let pairs = roles::pairs(world);
    // Whoever has forgotten one of them has nothing left to compare.
    alike.retain(|k, _| pairs.binary_search(k).is_ok());
    for (a, b) in pairs {
        let part = shared(a, b).unwrap_or(0.0).max(roles::touch(world, a, b));
        if part <= 0.0 || unforgotten(world, a, b) || crate::heresies::rival(world, a, b) {
            continue;
        }
        let warm = warmth(world, a, b);
        if warm < HOSTILE {
            alike.entry((a, b)).and_modify(|x| *x -= 2.0 * GROW_APART);
            continue;
        }
        let (x, y) = (&world.faiths[a as usize - 1], &world.faiths[b as usize - 1]);
        let namesakes = levant::god(world, a).is_some_and(|god| levant::god(world, b) == Some(god));
        // What a god is for says more about who it is than how those who worship it think one should live.
        let like = (1.0 - quarrel(&x.tenets, &y.tenets)).max(0.0) * if namesakes { NAMESAKES } else { 1.0 };
        *alike.entry((a, b)).or_default() += GROW_ALIKE * part * like * (0.5 + warm.max(0.0)).min(1.0) - TOLD_APART * roles::told_apart(world, a, b);
    }
    for &(a, b) in both.keys() {
        if let Some(part) = shared(a, b).filter(|_| !roles::same_role(world, a, b)) {
            roles::tell(world, a, b, part);
        }
    }
}

/// For each god, what part of its worship is among peoples where it has a priest, a monument or a temple of its own.
fn kept_up(world: &World) -> BTreeMap<u32, f32> {
    let mut sums: BTreeMap<u32, [f32; 2]> = Default::default();
    for t in &world.tribes {
        for (god, w) in of_people(t) {
            let w = w * t.members.len() as f32;
            let sum = sums.entry(god).or_default();
            (sum[0], sum[1]) = (sum[0] + w, sum[1] + if attended(world, t, god) { w } else { 0.0 });
        }
    }
    sums.into_iter().map(|(god, [all, kept])| (god, kept / all.max(1e-6))).collect()
}

/// Whether a god has a priest, a raised monument or a temple among a people.
pub(crate) fn attended(world: &World, t: &Tribe, god: u32) -> bool {
    let priest = t.members.iter().map(|&m| world.sim(m)).any(|s| s.alive && s.faith == god && specialists::is_priest(s));
    priest || shrine(world, t, god)
}

fn shrine(world: &World, t: &Tribe, god: u32) -> bool {
    t.cells.iter().any(|&c| world.land.monument[c].is_some_and(|m| m.raised && m.faith == god)) || publicworks::gathers(world, t.id, god) > 0.0
}

/// How well the peoples who worship two gods get on: one that has both is at peace with itself.
fn warmth(world: &World, a: u32, b: u32) -> f32 {
    let of = |god: u32| world.tribes.iter().filter(move |t| theirs(t, god));
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for x in of(a) {
        for y in of(b) {
            if x.id == y.id {
                (sum, n) = (sum + 0.5, n + 1.0);
            } else if world.relations.contains_key(&(x.id.min(y.id), x.id.max(y.id))) {
                (sum, n) = (sum + world.relation(x.id, y.id), n + 1.0);
            }
        }
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

/// Two gods are one from now on. The one with more devotion keeps its number, and all that was the other's is its own.
pub(crate) fn merge(world: &mut World, a: u32, b: u32) {
    // Devotion to each, and how strictly what it forbids is kept, over everyone alive.
    let mut weigh = [[0.0f32; 2]; 2];
    for t in &world.tribes {
        for s in world.tribe_population(t).filter(|s| s.is_adult()) {
            for (sums, god) in weigh.iter_mut().zip([a, b]) {
                let w = share(s, god);
                (sums[0], sums[1]) = (sums[0] + w, sums[1] + w * t.customs[TABOO]);
            }
        }
    }
    let (into, from, [large, small]) = if weigh[1][0] > weigh[0][0] { (b, a, [weigh[1], weigh[0]]) } else { (a, b, weigh) };
    let by = |id: u32, god: u32| world.tribes.iter().find(|t| t.id == id).map_or_else(|| told(world, god), |t| told_by(world, t, god));
    let (back, same) = (breaks(world, a, b).chain(breaks(world, b, a)).next().is_some(), roles::same_role(world, a, b));
    // Those who had one of them as their first, and who it is that knows it by its other name.
    let peoples = |god: u32| -> Vec<u32> { world.tribes.iter().filter(|t| t.outcast.is_none() && theirs(t, god)).map(|t| t.id).collect() };
    let (ours, others) = (peoples(into), peoples(from));
    let most = |god: u32, but: Option<u32>| {
        let devotion = |t: &Tribe| held(t, god) * t.members.len() as f32;
        world.tribes.iter().filter(|t| t.outcast.is_none() && Some(t.id) != but && held(t, god) > 0.0).max_by(|x, y| devotion(x).total_cmp(&devotion(y)).then(y.id.cmp(&x.id))).map(|t| t.id)
    };
    let one = most(into, None).unwrap_or(world.faiths[into as usize - 1].tribe);
    let other = most(from, Some(one)).filter(|_| others.iter().any(|t| *t != one));
    let calls = other.unwrap_or(world.faiths[from as usize - 1].tribe);

    let names = if roles::on(world) { (by(one, into), by(calls, from)) } else { (told(world, into), told(world, from)) };
    let (old, month) = (world.faiths[from as usize - 1].clone(), world.month);
    let faith = &mut world.faiths[into as usize - 1];
    let part = small[0] / (small[0] + large[0]).max(1e-6);
    for (ours, theirs) in faith.tenets.iter_mut().zip(old.tenets) {
        *ours = match (*ours, theirs) {
            (Some(x), Some(y)) => Some(x + part * (y - x)),
            (None, Some(y)) if small[0] >= HEARD * large[0] => Some(y),
            (x, _) => x,
        };
    }
    if small[1] > large[1] {
        faith.taboo = old.taboo;
    }
    faith.known.iter_mut().zip(old.known).for_each(|(x, y)| *x += y);
    faith.scripture = [faith.scripture, old.scripture].into_iter().flatten().min();
    faith.also.push((from, calls));
    faith.also.extend(old.also);
    world.faiths[from as usize - 1].merged = Some((into, month));
    rename(world, from, into);

    let warms = if roles::on(world) {
        let tally = &mut world.stats.roles;
        if back { tally.returned += 1 } else if same { tally.same += 1 } else { tally.cross += 1 }
        // One of many gods in common.
        let most = world.tribes.iter().map(|t| t.pantheon.len()).max().unwrap_or(1).max(1);
        ONE_FAITH / most as f32
    } else {
        ONE_FAITH
    };
    for &x in &ours {
        for &y in others.iter().filter(|&&y| y != x && !(ours.contains(&y) && y < x && others.contains(&x))) {
            world.shift_relation(x, y, warms);
        }
    }
    world.stats.pantheon.mergers += 1;
    let rank = if world.stats.pantheon.mergers == 1 { 3 } else if roles::on(world) && back { 1 } else { 2 };
    let who = other.map_or_else(|| format!("The {}", people(one)), |o| format!("The {} and the {}", people(one), people(o)));
    let text = format!("{who} came to see {} and {} as one and the same. They share their priests, temples and feasts now, and it {}{}", names.0, names.1, belief::rule(world, into), if roles::on(world) && other.is_some() { ". Each goes on calling it by its own name" } else { "" });
    world.chronicle(ChronicleKind::Tribe, rank, one, text);
}

/// Everything that is the faith `from`'s becomes `into`'s, wherever it is written down for later use. The dead keep what they believed.
fn rename(world: &mut World, from: u32, into: u32) {
    let most = beside_one(world);
    let new = |god: &mut u32| if *god == from { *god = into };
    for s in world.sims.iter_mut().filter(|s| s.alive) {
        if let Some(vow) = &mut s.vow {
            new(&mut vow.god);
        }
        if share(s, from) == 0.0 {
            continue;
        }
        let mut all: Vec<(u32, f32)> = Vec::new();
        for (mut god, w) in gods(s) {
            new(&mut god);
            match all.iter_mut().find(|g| g.0 == god) {
                Some(g) => g.1 += w,
                None => all.push((god, w)),
            }
        }
        new(&mut s.faith);
        // The two together may well be more than whoever was first.
        let priest = specialists::is_priest(s);
        arrange(s, &mut all, priest, most);
    }
    let rewrite = |t: &mut Tribe| {
        let new = |god: &mut u32| if *god == from { *god = into };
        new(&mut t.faith);
        new(&mut t.rite_faith);
        if let Some(at) = t.gods.iter().position(|g| g.0 == from) {
            let (_, w) = t.gods.remove(at);
            match t.gods.iter_mut().find(|g| g.0 == into) {
                Some(g) => g.1 += w,
                None => t.gods.push((into, w)),
            }
            t.gods.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        }
    };
    world.tribes.iter_mut().for_each(rewrite);
    world.new_tribes.iter_mut().for_each(rewrite);
    rewrite(&mut world.tribe);
    world.land.monument.iter_mut().flatten().for_each(|m| new(&mut m.faith));
    world.land.sacred.iter_mut().flatten().for_each(new);
    publicworks::renamed(world, from, into);
    crate::missions::renamed(world, from, into);
    if crate::heresies::on(world) {
        crate::heresies::renamed(world, from, into);
    }
    roles::renamed(world, from, into);
    for ((god, by), until) in std::mem::take(&mut world.holy_wrath) {
        let god = if god == from { into } else { god };
        let kept = world.holy_wrath.entry((god, by)).or_insert(until);
        *kept = until.max(*kept);
    }
    // What was between the other and a third is forgotten: they are looked at with new eyes.
    world.pantheon.alike.retain(|&(x, y), _| x != from && y != from);
}

// ---- Names ----

/// Where gods have no names, a faith is that of whoever first held it, `who` naming a people.
fn plain(world: &World, faith: u32, who: impl Fn(u32) -> String) -> String {
    let Some(f) = faith.checked_sub(1).and_then(|k| world.faiths.get(k as usize)) else { return "no god".into() };
    let what = roles::plainly(world, faith).unwrap_or_else(|| "the faith".into());
    // That of a land beyond the sea is known as such, whoever saw it first (see `missions`).
    if let Some(realm) = f.land.and_then(|r| world.offmap.realms.get(r)) {
        return format!("{what} of {}", levant::the(world, &realm.name));
    }
    let sisters = world.faiths.iter().any(|x| x.id != f.id && x.tribe == f.tribe && x.land.is_none() && (!roles::on(world) || roles::same_role(world, x.id, f.id)));
    let since = if sisters { format!(" since year {}", f.founded / 12 + 1) } else { String::new() };
    format!("{what} of the {}{since}", who(f.tribe))
}

/// A faith by its name, `own` if gods have any, with the names of what became one with it.
fn called(world: &World, faith: u32, who: impl Fn(u32) -> String, own: Option<String>) -> String {
    let mut name = own.unwrap_or_else(|| plain(world, faith, &who));
    let Some(f) = faith.checked_sub(1).and_then(|k| world.faiths.get(k as usize)) else { return name };
    let mut known: Vec<&str> = levant::god(world, faith).into_iter().collect();
    let mut tribes = vec![f.tribe];
    let mut also = Vec::new();
    for &(old, tribe) in &f.also {
        match levant::god(world, old) {
            Some(god) if !known.contains(&god) => {
                known.push(god);
                also.push(format!("the {}{} {god}", who(tribe), if also.is_empty() { " call" } else { "" }));
            }
            None if !tribes.contains(&tribe) => {
                tribes.push(tribe);
                also.push(format!("the {}", who(tribe)));
            }
            _ => {}
        }
    }
    let gods = levant::god(world, faith).is_some();
    match &also[..] {
        [] => {}
        [a] => name += &format!(", {} {a}", if gods { "whom" } else { "which is also that of" }),
        [a, b] => name += &format!(", {} {a} and {b}", if gods { "whom" } else { "which is also that of" }),
        [a, b, ..] if gods => name += &format!(", whom {a}, {b} and others by yet other names"),
        [a, b, ..] => name += &format!(", which is also that of {a}, {b} and others"),
    }
    name
}

/// A faith as the chronicle names it: by its own name, as its people would.
pub(crate) fn told(world: &World, faith: u32) -> String {
    crate::heresies::told(world, faith).or_else(|| levant::told(world, faith)).unwrap_or_else(|| plain(world, faith, people))
}

/// The same as a people calls it, which may know it by another name than most.
pub(crate) fn told_by(world: &World, t: &Tribe, faith: u32) -> String {
    told(world, roles::called(t, faith))
}

/// The bare name of a god among a people, where it has one.
fn called_here(world: &World, t: &Tribe, god: u32) -> String {
    levant::god(world, roles::called(t, god)).map_or_else(|| told_by(world, t, god), String::from)
}

/// A faith as the report and the page name it.
pub(crate) fn name(world: &World, faith: u32) -> String {
    let who = |t: u32| world.lineage.iter().find(|b| b.id == t).map_or_else(|| "outcasts".to_string(), |b| b.name.clone());
    called(world, faith, who, crate::heresies::name(world, faith).or_else(|| levant::cult_name(world, faith)))
}

// ---- For those who look on ----

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.pantheon;
    let now = standing(world);
    Year { taken_up: t.taken_up.iter().sum(), dropped: t.dropped.iter().sum(), mergers: t.mergers, leaned: t.leaned, ..now }
}

/// Whom everyone worships as it stands. It can be asked without many gods too.
pub fn standing(world: &World) -> Year {
    let (mut n, mut several, mut all, mut within) = (0u32, 0u32, 0usize, 0.0f32);
    let mut faiths: BTreeMap<u32, u32> = Default::default();
    let counts: Vec<Vec<(u32, f32)>> = world.tribes.iter().map(|t| counted(world, &t.members)).collect();
    let of = |list: &[(u32, f32)], god: u32| list.iter().find(|g| g.0 == god).map_or(0.0, |g| g.1);
    for (t, theirs) in world.tribes.iter().zip(&counts) {
        for s in world.tribe_population(t).filter(|s| s.is_adult() && s.faith != NO_FAITH) {
            let k = gods(s).count();
            (n, several, all) = (n + 1, several + (k > 1) as u32, all + k);
            within += gods(s).map(|(god, w)| w.min(of(theirs, god))).sum::<f32>();
            *faiths.entry(s.faith).or_default() += 1;
        }
    }
    let (mut pairs, mut between) = (0u32, 0.0f32);
    for (k, x) in counts.iter().enumerate().filter(|x| !x.1.is_empty()) {
        for y in counts[k + 1..].iter().filter(|y| !y.is_empty()) {
            pairs += 1;
            between += x.iter().map(|&(god, w)| w.min(of(y, god))).sum::<f32>();
        }
    }
    let strict: Vec<u32> = faiths.iter().filter(|f| jealous(world, *f.0)).map(|f| *f.1).collect();
    let each = n.max(1) as f32;
    Year {
        several: several as f32 / each,
        gods: all as f32 / each,
        within: within / each,
        between: between / pairs.max(1) as f32,
        faiths: faiths.len() as u32,
        jealous: strict.len() as u32,
        jealous_people: strict.iter().sum(),
        ..Year::default()
    }
}

pub(crate) const CSV_HEAD: &str = ",several_gods,gods_each,gods_within,gods_between,gods_taken_up,gods_dropped,cults_merged,jealous_faiths,jealous_people,leaned_on_by_jealous,leaned_on_for_jealous,leaned_on_by_others";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [by, against, others] = self.leaned;
        format!(
            ",{:.3},{:.2},{:.3},{:.3},{},{},{},{},{},{by},{against},{others}",
            self.several, self.gods, self.within, self.between, self.taken_up, self.dropped, self.mergers, self.jealous, self.jealous_people
        )
    }
}

fn some(n: u32, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// The report's line.
pub(crate) fn line(world: &World) -> Option<String> {
    if !on(world) {
        return None;
    }
    let (now, t) = (standing(world), &world.stats.pantheon);
    let causes: Vec<String> = TOLD.iter().zip(t.taken_up).filter(|c| c.1 > 0).map(|(why, n)| format!("{n} {why}")).collect();
    let from = if causes.is_empty() { String::new() } else { format!(" ({})", causes.join(", ")) };
    let [neglect, unanswered, crowded, renounced] = t.dropped;
    let [by, against, others] = t.leaned;
    Some(format!(
        "Gods: {:.0}% of the grown-ups worship more than one, {:.1} each on average; people share {:.0}% of their devotion with their own people, and peoples {:.0}% with each other. \
         {} were taken up{from}, {neglect} dropped for neglect, {unanswered} for prayers unanswered, {crowded} for others and {renounced} for good; another came first {} times. \
         {} prayers were answered and {} were not, with {:.0} food offered. {} into others. {}, {} of them held by {} people now; \
         their chiefs leaned on {by}, others on {against} of their people and on {others} more. {} joined a faith that others had founded before them",
        100.0 * now.several,
        now.gods,
        100.0 * now.within,
        100.0 * now.between,
        t.taken_up.iter().sum::<u32>(),
        t.outgrown,
        t.answered,
        t.unanswered,
        t.offered,
        some(t.mergers, "cult was merged", "cults were merged"),
        some(t.jealous, "jealous faith arose", "jealous faiths arose"),
        now.jealous,
        now.jealous_people,
        some(t.joined, "would-be prophet", "would-be prophets")
    ))
}

/// Someone's or a people's gods for the page, as `[faith, share]`, the first or the most worshipped first. Whatever few cling to is left out.
pub(crate) fn shares_shown(gods: impl Iterator<Item = (u32, f32)>) -> String {
    list(gods.filter(|g| g.1 >= 0.01), |(god, w)| format!("[{god},{w:.2}]"))
}

/// All faiths there have been, for the page, the oldest first. `now` is what it was merged into in the end, if it was, `also` the faiths that
/// went into it, each as `[faith, tribe that knows it by that name]`, and `known` how far it is
/// known for rain, health, births and wars, in parts of one. `land` is the realm beyond the sea whose god it is, if any (see `missions`).
pub(crate) fn shown(world: &World) -> String {
    if !on(world) {
        return String::new();
    }
    let first: BTreeMap<u32, u32> = world.population().filter(|s| s.is_adult()).fold(Default::default(), |mut n, s| {
        *n.entry(s.faith).or_default() += 1;
        n
    });
    let lands = crate::missions::on(world);
    let all = list(&world.faiths, |f| {
        let land = f.land.and_then(|r| world.offmap.realms.get(r)).map(|r| text(&r.name));
        let land = if lands { format!(",\"land\":{}", or_null(land)) } else { String::new() };
        format!(
            "{{\"id\":{},\"name\":{},\"god\":{},\"tribe\":{},\"founded\":{},\"from\":{},\"jealous\":{},\"taboo\":{},\"now\":{},\"merged\":{},\"also\":{},\"known\":{},\"first_of\":{}{land}{}}}",
            f.id,
            text(&name(world, f.id)),
            or_null(levant::god(world, f.id).map(text)),
            f.tribe,
            f.founded,
            or_null(f.from.map(|x| x.to_string())),
            f.jealous,
            text(f.taboo.name()),
            or_null(f.merged.map(|_| now(world, f.id).to_string())),
            or_null(f.merged.map(|m| m.1.to_string())),
            list(&f.also, |(god, tribe)| format!("[{god},{tribe}]")),
            list(renown(world, f.id), |x| format!("{x:.2}")),
            first.get(&f.id).copied().unwrap_or(0),
            roles::shown(world, f.id)
        )
    });
    format!(",\"faiths\":{all}")
}

/// What else a people worships beside the faith it goes by, for the report.
pub(crate) fn beside(world: &World, t: &Tribe) -> String {
    if roles::on(world) {
        return roles::listed(world, t);
    }
    let all: Vec<String> = of_people(t).filter(|g| on(world) && g.0 != t.faith && g.1 >= 0.05).map(|(god, w)| format!("{} ({:.0}%)", name(world, god), 100.0 * w)).collect();
    if all.is_empty() { String::new() } else { format!("; also worships {}", all.join("; ")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belief::Monument;
    use crate::specialists::Role;
    use crate::{culture::FAITH, world::Config};

    /// Founding tribes of fed adults, every one of the first faith, which teaches nothing, with two more faiths known of.
    fn world(tribes: u32, people: u32) -> World {
        let cfg = Config { grid: 6, founding_tribes: tribes, farming_tribes: 0, starting_population: people, years: 0, belief: true, many_gods: true, ..Config::flat() };
        let mut w = World::new(cfg, 6);
        while w.faiths.len() < 3 {
            belief::found(&mut w, 0, Default::default(), None);
        }
        for f in &mut w.faiths {
            (f.taboo, f.tenets, f.jealous, f.known) = (Taboo::BigGame, Default::default(), false, [20.0; 4]);
        }
        for id in 0..w.sims.len() as SimId {
            let s = w.sim_mut(id);
            (s.starvation, s.age, s.faith, s.others, s.store) = (-1.0, 300, 1, Others::default(), 6.0);
            s.norms[FAITH] = 1.0;
            s.traits.set(Trait::Tradition, 50.0);
        }
        for t in &mut w.tribes {
            (t.faith, t.gods, t.customs[FAITH]) = (1, Vec::new(), 1.0);
        }
        w
    }

    fn give(w: &mut World, id: SimId, first: u32, others: &[(u32, f32)]) {
        let s = w.sim_mut(id);
        (s.faith, s.others) = (first, Others::default());
        s.others.0.iter_mut().zip(others).for_each(|(place, g)| *place = *g);
    }

    fn sum(s: &Sim) -> f32 {
        gods(s).map(|g| g.1).sum()
    }

    /// Everything anyone alive holds adds up, and is about a faith there is.
    fn sound(w: &World) {
        let there = |god: u32| god as usize <= w.faiths.len() && god > 0 && w.faiths[god as usize - 1].merged.is_none();
        for s in w.population().filter(|s| s.faith != NO_FAITH) {
            assert!((sum(s) - 1.0).abs() < 1e-4, "{:?} {:?}", s.faith, s.others);
            let held: Vec<(u32, f32)> = gods(s).collect();
            assert!(held.len() <= 1 + MOST && held.iter().all(|g| there(g.0) && g.1 > 0.0), "{held:?}");
            assert!((1..held.len()).all(|k| held[..k].iter().all(|g| g.0 != held[k].0)), "{held:?}");
            assert!(held.len() == 1 || held.iter().all(|g| !jealous(w, g.0)), "{held:?}");
            assert!(s.vow.is_none_or(|v| there(v.god)));
        }
        for t in &w.tribes {
            assert!(t.faith == NO_FAITH || there(t.faith));
            assert!(t.gods.iter().all(|g| there(g.0)) && (t.gods.is_empty() || (t.gods.iter().map(|g| g.1).sum::<f32>() - 1.0).abs() < 1e-3));
        }
        assert!(w.land.monument.iter().flatten().all(|m| there(m.faith)) && w.land.sacred.iter().flatten().all(|&f| there(f)));
        assert!(w.public_works.all.iter().all(|x| x.faith == NO_FAITH || there(x.faith)));
        assert!(w.holy_wrath.keys().all(|k| there(k.0)));
    }

    #[test]
    fn shares_are_all_or_nothing_for_those_with_one_god_and_overlap_by_the_smaller() {
        let mut w = world(1, 6);
        assert_eq!((share(w.sim(0), 1), share(w.sim(0), 2), overlap(w.sim(0), w.sim(1))), (1.0, 0.0, 1.0));
        give(&mut w, 1, 2, &[]);
        assert_eq!(overlap(w.sim(0), w.sim(1)), 0.0);
        give(&mut w, 0, 1, &[(2, 0.3)]);
        give(&mut w, 1, 2, &[(1, 0.25), (3, 0.25)]);
        assert!((overlap(w.sim(0), w.sim(1)) - 0.55).abs() < 1e-6);
        assert!((share(w.sim(1), 2) - 0.5).abs() < 1e-6 && share(w.sim(1), NO_FAITH) == 0.0);
        w.tribes[0].gods = counted(&w, &w.tribes[0].members);
        let all: f32 = w.tribes[0].gods.iter().map(|g| g.1).sum();
        assert!((all - 1.0).abs() < 1e-5 && w.tribes[0].gods[0].0 == 1);
    }

    #[test]
    fn who_takes_up_a_god_has_it_beside_theirs_until_it_outgrows_the_first() {
        let mut w = world(1, 6);
        assert!(!turn(&mut w, 0, 2, Cause::Trade));
        assert!((share(w.sim(0), 2) - TAKES_UP).abs() < 1e-5 && w.sim(0).faith == 1);
        assert_eq!(w.stats.pantheon.taken_up[Cause::Trade as usize], 1);
        let turned = (0..9).any(|_| turn(&mut w, 0, 2, Cause::Trade));
        assert!(turned && w.sim(0).faith == 2 && share(w.sim(0), 1) > 0.0);
        assert_eq!((w.stats.pantheon.taken_up[Cause::Trade as usize], w.stats.pantheon.outgrown), (1, 1));
        // A priest keeps to the god they serve.
        w.sim_mut(1).role = Some(Role::Priest);
        (0..20).for_each(|_| _ = turn(&mut w, 1, 3, Cause::Neighbours));
        assert!(w.sim(1).faith == 1 && share(w.sim(1), 1) >= PRIESTLY - 1e-4, "{:?}", w.sim(1).others);
        sound(&w);
    }

    #[test]
    fn nobody_has_more_than_a_few_gods() {
        let mut w = world(1, 6);
        for _ in 0..4 {
            belief::found(&mut w, 0, Default::default(), None);
        }
        for god in 2..=7 {
            w.faiths[god as usize - 1].jealous = false;
            turn(&mut w, 0, god, Cause::Priest);
            sound(&w);
        }
        assert_eq!(gods(w.sim(0)).count(), 1 + FEW);
        assert!(w.stats.pantheon.dropped[Lost::Crowded as usize] > 0);
    }

    #[test]
    fn devotion_goes_to_gods_who_are_served_and_those_nobody_serves_are_dropped() {
        let mut w = world(1, 6);
        give(&mut w, 0, 1, &[(2, 0.3), (3, 0.2)]);
        for _ in 0..12 * 60 {
            drift(&mut w, 0, &[(1, 0.6), (2, 0.6)]);
            sound(&w);
        }
        assert_eq!(share(w.sim(0), 3), 0.0);
        assert!((share(w.sim(0), 1) - 0.5).abs() < 0.1, "{:?}", w.sim(0).others);
        assert_eq!(w.stats.pantheon.dropped[Lost::Neglect as usize], 1);
    }

    #[test]
    fn a_god_who_helps_gains_and_one_who_does_not_loses() {
        let mut w = world(1, 40);
        w.activate(0);
        let ask = |god: u32| Some(Vow { god, trouble: Trouble::Drought, since: 0 });
        for id in [0, 1] {
            give(&mut w, id, 1, &[(2, 0.3)]);
            w.sim_mut(id).vow = ask(2);
        }
        w.sim_mut(2).vow = ask(3);
        w.month = PATIENCE;
        let mut thanked = Default::default();
        // For one the drought goes on, and for the others it is over.
        pray(&mut w, 0, true, &mut thanked);
        pray(&mut w, 1, false, &mut thanked);
        pray(&mut w, 2, false, &mut thanked);
        assert!(share(w.sim(0), 2) < 0.3 && share(w.sim(1), 2) > 0.3 && share(w.sim(2), 3) > 0.0);
        assert!(w.sim(0).vow.is_some_and(|v| v.since == PATIENCE) && w.sim(1).vow.is_none());
        assert_eq!((w.stats.pantheon.answered, w.stats.pantheon.unanswered), (2, 1));
        assert_eq!((thanked[&2], thanked[&3]), ([1, 0], [1, 1]));
        assert!(w.faiths[2].known[0] > w.faiths[2].known[1]);
        // Where many thank the same god, it is told.
        let before = w.chronicle.len();
        give_thanks(&mut w, BTreeMap::from([(3, [20, 20])]));
        assert!(w.chronicle.len() == before + 1 && w.chronicle[before].text.contains("never worshipped before"));
    }

    #[test]
    fn people_ask_the_god_who_is_known_for_what_they_need() {
        let mut w = world(1, 6);
        (w.faiths[0].known, w.faiths[1].known) = ([20.0, 0.0, 0.0, 0.0], [0.0, 0.0, 20.0, 0.0]);
        w.activate(0);
        give(&mut w, 0, 1, &[(2, 0.4)]);
        let mut second = |what: usize| (0..400).filter(|_| asks(&mut w, 0, what, &[], None) == Some(2)).count();
        assert!(second(2) > 300 && second(0) < 100);
    }

    #[test]
    fn nothing_offered_is_lost_or_doubled() {
        let mut w = world(1, 6);
        w.activate(0);
        w.sim_mut(1).role = Some(Role::Priest);
        let held = |w: &World| (0..6).map(|id| w.sim(id).store as f64).sum::<f64>();
        let before = held(&w);
        offer(&mut w, 0, 1);
        offer(&mut w, 2, 3);
        let t = &w.stats.pantheon;
        assert!(t.offered > 0.0 && t.to_priests > 0.0 && t.to_priests < t.offered);
        assert!((before - held(&w) - (t.offered - t.to_priests)).abs() < 1e-5);
    }

    #[test]
    fn a_taboo_is_kept_by_the_share_of_the_god_who_asks_it() {
        assert_eq!((heed(0.0), heed(0.2), heed(1.0)), (0.0, 0.0, 1.0));
        assert!(heed(0.5) > 0.3 && heed(0.5) < 0.7);
        let mut w = world(1, 6);
        w.faiths[1].taboo = Taboo::Plants;
        give(&mut w, 0, 1, &[(2, 0.4), (3, 0.1)]);
        assert!((forbidden(&w, w.sim(0), Taboo::BigGame) - 0.6).abs() < 1e-5 && (forbidden(&w, w.sim(0), Taboo::Plants) - 0.4).abs() < 1e-5);
    }

    #[test]
    fn a_child_gets_the_gods_of_both_parents_but_never_a_jealous_one_beside_others() {
        let mut w = world(1, 6);
        give(&mut w, 0, 1, &[(2, 0.3)]);
        give(&mut w, 1, 3, &[]);
        let born = |w: &World, faith: u32| passed_on(w, &[w.sim(0), w.sim(1)], faith, |_| 1.0);
        let all: Vec<(u32, f32)> = gods_of(1, born(&w, 1)).collect();
        assert!(all.len() == 3 && (all.iter().map(|g| g.1).sum::<f32>() - 1.0).abs() < 1e-5, "{all:?}");
        w.faiths[2].jealous = true;
        assert_eq!(born(&w, 3), Others::default());
        assert!(gods_of(1, born(&w, 1)).all(|g| g.0 != 3));
        w.cfg.many_gods = false;
        assert_eq!(born(&w, 1), Others::default());
    }

    #[test]
    fn a_jealous_faith_is_held_alone_and_minded_more() {
        let mut w = world(1, 12);
        w.faiths[1].jealous = true;
        give(&mut w, 0, 1, &[(3, 0.4)]);
        while !turn(&mut w, 0, 2, Cause::Spouse) {
            assert_eq!(gods(w.sim(0)).count(), 2);
        }
        assert_eq!((share(w.sim(0), 2), gods(w.sim(0)).count()), (1.0, 1));
        sound(&w);
        give(&mut w, 1, 3, &[]);
        // One with other gods is nearly let be by a chief of many, but not by a jealous one, nor is the jealous one by them.
        let (strict, one, other) = (w.sim(0), w.sim(1), w.sim(2));
        assert_eq!((minds(&w, strict, one), minds(&w, one, strict), minds(&w, one, other)), (1.0, 1.0, TOLERATES));
        assert!(estranged(&w, strict, one) > estranged(&w, one, other) && estranged(&w, one, one) == 0.0);
        assert!(resents(&w, one, 2, Some(strict)) > resents(&w, one, 1, Some(other)));
    }

    #[test]
    fn two_gods_of_the_same_people_become_one_unless_they_teach_other_things_or_are_enemies() {
        let years = |change: &dyn Fn(&mut World)| {
            let mut w = world(2, 40);
            for id in 0..w.sims.len() as SimId {
                give(&mut w, id, 1 + id % 2, &[(2 - id % 2, 0.4)]);
            }
            for k in 0..2 {
                w.tribes[k].gods = counted(&w, &w.tribes[k].members);
            }
            change(&mut w);
            for year in 1..200 {
                w.month = 12 * year;
                month(&mut w);
                if w.stats.pantheon.mergers > 0 {
                    return Some(year);
                }
            }
            None
        };
        let plain = years(&|_| {});
        assert!(plain.is_some_and(|y| y > 5), "{plain:?}");
        let teach = |a: f32, b: f32| move |w: &mut World| (w.faiths[0].tenets[FAITH], w.faiths[1].tenets[FAITH]) = (Some(a), Some(b));
        assert_eq!(years(&teach(0.1, 0.9)), None);
        assert!(years(&teach(0.5, 0.5)) < plain);
        assert_eq!(years(&|w| w.faiths[0].jealous = true), None);
        assert_eq!(years(&|w| (w.faiths[0].known, w.faiths[1].known) = ([9.0, 0.0, 0.0, 0.0], [0.0, 9.0, 0.0, 0.0])), None);
        // Peoples who hate each other tell their gods apart.
        let enemies = |w: &mut World| {
            let (a, b) = (w.tribes[0].id, w.tribes[1].id);
            (w.tribes[0].gods, w.tribes[1].gods) = (vec![(1, 0.9), (2, 0.1)], vec![(2, 0.9), (1, 0.1)]);
            let now = w.relation(a, b);
            w.shift_relation(a, b, -0.9 - now);
        };
        assert_eq!(years(&enemies), None);
    }

    #[test]
    fn a_merger_leaves_nothing_behind_and_the_old_number_leads_to_the_new() {
        let mut w = world(2, 40);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        for id in w.tribes[1].members.clone() {
            give(&mut w, id, 2, &[(1, 0.2), (3, 0.2)]);
        }
        let few = w.tribes[1].members.clone();
        few[..5].iter().for_each(|&id| give(&mut w, id, 3, &[]));
        w.tribes[1].faith = 2;
        (w.faiths[0].taboo, w.faiths[1].taboo) = (Taboo::BigGame, Taboo::Plants);
        (w.tribes[0].customs[TABOO], w.tribes[1].customs[TABOO]) = (0.1, 0.9);
        (w.faiths[0].tenets[FAITH], w.faiths[1].tenets[FAITH]) = (Some(0.2), Some(0.6));
        w.faiths[1].scripture = Some(5);
        w.land.monument[3] = Some(Monument { faith: 2, progress: 1.0, raised: true });
        w.land.sacred[4] = Some(2);
        w.holy_wrath.insert((2, a), 50);
        w.sim_mut(0).vow = Some(Vow { god: 2, trouble: Trouble::Sickness, since: 0 });
        w.pantheon.alike.insert((2, 3), 0.5);
        for k in 0..2 {
            w.tribes[k].gods = counted(&w, &w.tribes[k].members);
        }
        let dead = w.tribes[1].members[9];
        w.sim_mut(dead).alive = false;
        w.tribes[1].members.retain(|&m| m != dead);
        let before = w.relation(a, b);
        merge(&mut w, 1, 2);
        let (kept, gone) = (now(&w, 2).min(now(&w, 1)), if now(&w, 1) == 1 { 2 } else { 1 });
        assert_eq!((now(&w, 1), now(&w, 2)), (kept, kept));
        assert!(w.faiths[gone as usize - 1].merged.is_some() && w.faiths[kept as usize - 1].also.iter().any(|x| x.0 == gone));
        sound(&w);
        assert_eq!(gods(w.sim(dead)).count(), 3);
        let f = &w.faiths[kept as usize - 1];
        assert!(f.taboo == Taboo::Plants && f.scripture == Some(5) && f.tenets[FAITH].is_some_and(|x| x > 0.2 && x < 0.6));
        assert!(w.relation(a, b) > before && w.pantheon.alike.is_empty());
        assert!(w.chronicle.iter().any(|e| e.text.contains("one and the same")));
        // And that one may become another in turn.
        merge(&mut w, kept, 3);
        assert_eq!((now(&w, 1), now(&w, 2)), (now(&w, 3), now(&w, 3)));
        sound(&w);
        assert!(name(&w, now(&w, 3)).starts_with("the faith of the "));
    }

    /// Two gods that a people of 40 all worship, of whom `change` makes something, and how far they have grown alike after some years.
    fn alike_after(years: u32, change: impl Fn(&mut World)) -> f32 {
        let mut w = world(1, 40);
        for id in 0..w.sims.len() as SimId {
            give(&mut w, id, 1 + id % 2, &[(2 - id % 2, 0.4)]);
        }
        w.tribes[0].gods = counted(&w, &w.tribes[0].members);
        change(&mut w);
        for year in 1..=years {
            w.month = 12 * year;
            month(&mut w);
        }
        w.pantheon.alike.get(&(1, 2)).copied().unwrap_or(0.0)
    }

    #[test]
    fn priests_and_shrines_keep_two_gods_apart() {
        let plain = alike_after(5, |_| {});
        let shrine = |w: &mut World| {
            let c = w.tribes[0].cells[0];
            w.land.monument[c] = Some(Monument { faith: 1, progress: 1.0, raised: true });
        };
        let one = alike_after(5, shrine);
        let both = alike_after(5, |w| {
            shrine(w);
            w.sim_mut(1).role = Some(Role::Priest);
            assert_eq!(kept_up(w), BTreeMap::from([(1, 1.0), (2, 1.0)]));
        });
        assert!(plain > one && one > both, "{plain} {one} {both}");
    }

    #[test]
    fn a_quarrel_lasts_as_long_as_those_who_had_it() {
        let breaks = |w: &mut World| {
            w.faiths[1].from = Some(1);
            w.pantheon.broke.insert(2, vec![0, 1]);
        };
        assert_eq!(alike_after(40, breaks), 0.0);
        let died = alike_after(5, |w| {
            breaks(w);
            for id in [0, 1] {
                w.sim_mut(id).alive = false;
                w.tribes[0].members.retain(|&m| m != id);
            }
        });
        assert!(died > 0.0);
        // It goes for what either has become one with since.
        let by_way_of_another = |w: &mut World| {
            w.faiths[1].from = Some(3);
            w.faiths[2].merged = Some((1, 0));
            w.pantheon.broke.insert(2, vec![5]);
            assert!(broke_with(w, 2, 1) && !broke_with(w, 1, 2));
        };
        assert_eq!(alike_after(5, by_way_of_another), 0.0);
    }

    #[test]
    fn a_break_is_remembered_by_all_who_went_along() {
        let mut w = world(1, 12);
        for id in [3, 4] {
            give(&mut w, id, 2, &[]);
        }
        broke(&mut w, 2);
        assert_eq!(w.pantheon.broke[&2], [3, 4]);
    }

    #[test]
    fn two_faiths_of_one_god_are_seen_as_one_sooner() {
        let named = |same: bool| {
            let mut w = World::new(Config { years: 0, pantheons: false, ..Config::default() }, 4);
            w.faiths.iter_mut().for_each(|f| (f.tenets, f.jealous, f.known, f.from) = (Default::default(), false, [20.0; 4], None));
            if same {
                w.faiths[1].cult = w.faiths[0].cult;
            }
            for id in 0..w.sims.len() as SimId {
                give(&mut w, id, 1, &[(2, 0.4)]);
            }
            for k in 0..w.tribes.len() {
                w.tribes[k].gods = counted(&w, &w.tribes[k].members);
            }
            w.month = 12;
            month(&mut w);
            w.pantheon.alike[&(1, 2)]
        };
        assert!(named(true) > 1.5 * named(false));
    }

    #[test]
    fn those_who_allow_no_other_god_keep_each_other_to_theirs_and_help_each_other() {
        let mut w = world(1, 12);
        for id in 0..4 {
            give(&mut w, id, 2, &[]);
        }
        for id in 0..12 {
            (w.sim_mut(id).patron, w.sim_mut(id).partner) = (None, None);
            w.sim_mut(id).wives.clear();
            w.sim_mut(id).traits.set(Trait::Generosity, 20.0);
            w.sim_mut(id).norms[FAITH] = 0.5;
        }
        let (alone, kin) = (w.sim(1).clone(), social::generosity_chance(w.sim(0), w.sim(1)));
        w.sim_mut(1).patron = Some(0);
        assert_eq!((kept_to(&w, w.sim(1)), helps(&w, w.sim(0), w.sim(1))), (1.0, kin), "it takes a jealous one");
        w.faiths[1].jealous = true;
        assert!(kept_to(&w, w.sim(1)) < 1.0 && kept_to(&w, &alone) == 1.0);
        assert!(helps(&w, w.sim(0), w.sim(1)) >= 0.5 && helps(&w, w.sim(0), w.sim(1)) > kin);
        assert_eq!(helps(&w, w.sim(0), w.sim(5)), social::generosity_chance(w.sim(0), w.sim(5)));
    }

    #[test]
    fn those_who_come_back_over_the_sea_have_all_the_gods_their_people_took_along() {
        let mut w = world(1, 6);
        give(&mut w, 0, 1, &[(2, 0.4)]);
        give(&mut w, 1, 3, &[]);
        let along = gods_among(&w, &[0, 1]);
        assert_eq!(along.len(), 3);
        // Two of them became one while they were away.
        w.faiths[1].merged = Some((1, 0));
        let gods = brought(&w, &along);
        assert!(gods.len() == 2 && gods[0].0 == 1 && (gods[0].1 - 0.5).abs() < 1e-5, "{gods:?}");
        bring_up(&mut w, 5, &gods);
        assert!((share(w.sim(5), 1) - 0.5).abs() < 1e-5 && (share(w.sim(5), 3) - 0.5).abs() < 1e-5);
        w.faiths[0].jealous = true;
        assert_eq!(brought(&w, &along).len(), 1);
        w.cfg.many_gods = false;
        assert!(gods_among(&w, &[0, 1]).is_empty());
    }

    #[test]
    fn a_god_is_asked_before_the_battle_and_thanked_after_it() {
        let mut w = world(1, 30);
        let before = w.sim(0).store;
        let asked = before_battle(&mut w, 0);
        assert_eq!((asked, w.stats.pantheon.prayers, w.stats.pantheon.answered), (Some(1), 1, 0));
        assert!(w.sim(0).store < before);
        w.sim_mut(0).alive = false;
        let party: Vec<SimId> = (1..20).collect();
        party.iter().for_each(|&id| give(&mut w, id, 2, &[(1, 0.2)]));
        fought(&mut w, asked, &party, true);
        assert!(w.stats.pantheon.answered > 0 && party.iter().any(|&id| share(w.sim(id), 1) > 0.2));
        assert_eq!(before_battle(&mut w, 0), None, "the dead ask for nothing");
    }

    #[test]
    fn gods_with_names_are_told_by_all_of_them() {
        let mut w = World::new(Config { years: 0, ..Config::default() }, 4);
        let names: Vec<&str> = (1..=w.faiths.len() as u32).filter_map(|f| levant::god(&w, f)).collect();
        let other = names.iter().position(|n| *n != names[0]).expect("another god") as u32 + 1;
        w.faiths.iter_mut().for_each(|f| f.jealous = false);
        merge(&mut w, 1, other);
        let told = name(&w, now(&w, 1));
        assert!(told.contains(names[0]) && told.contains(names[other as usize - 1]) && told.contains(", whom the "), "{told}");
        assert!(shown(&w).contains(&format!("\"name\":{}", text(&told))));
    }

    #[test]
    fn worlds_stay_sound_and_the_switch_draws_nothing() {
        let run = |many_gods: bool| {
            let cfg = Config { grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 3, farming_tribes: 2, tech_pace: 2.0, years: 50, many_gods, ..Config::default() };
            let mut w = World::new(cfg, 5);
            w.run_while(|w| {
                sound(w);
                true
            });
            w
        };
        let (with, without) = (run(true), run(false));
        assert!(with.stats.pantheon.prayers > 0 && with.population().any(|s| gods(s).count() > 1));
        assert!(without.sims.iter().all(|s| s.others == Others::default() && s.vow.is_none()) && without.tribes.iter().all(|t| t.gods.is_empty()));
        assert_eq!(without.pantheon_rng, World::new(Config { years: 0, ..without.cfg.clone() }, 5).pantheon_rng);
        assert_eq!((line(&without), shown(&without)), (None, String::new()));
    }

    #[test]
    fn a_failed_vow_does_not_penalize_that_god_for_an_unrelated_trouble() {
        let mut w = world(2, 10);
        w.cfg.pantheons = true;
        w.cfg.levant = true;
        let id = w.tribes[0].members[0];
        let child = w.tribes[0].members[1];
        let god = w.tribes[0].faith;
        let tid = w.tribes[0].id;
        let rival = belief::found(&mut w, tid, [0.5; culture::COUNT], None);
        for g in [god, rival] {
            w.faiths[g as usize - 1].role = Some(roles::Held { office: roles::Office { main: roles::Role::Storm, second: None, she: false }, thanks: [0.0; roles::ROLES] });
        }
        w.tribes[0].pantheon = vec![
            roles::Known { god, called: god, from: None, since: 0, last: 0 },
            roles::Known { god: rival, called: rival, from: None, since: 0, last: 0 },
        ];
        bring_up(&mut w, id, &[(god, 0.5), (rival, 0.5)]);
        w.sim_mut(id).norms[FAITH] = 1.0;
        w.sim_mut(child).alive = false;
        w.sim_mut(child).age = 0;
        w.activate(0);
        let (mut asked_god, mut asked_rival) = (0u32, 0u32);
        for step in 0..300 {
            w.month = PATIENCE + step;
            bring_up(&mut w, id, &[(god, 0.5), (rival, 0.5)]);
            w.sim_mut(id).carrying = None;
            w.sim_mut(id).vow = Some(Vow { god, trouble: Trouble::Birth(child), since: step });
            pray(&mut w, id, true, &mut BTreeMap::new());
            if let Some(v) = w.sim(id).vow
                && v.trouble == Trouble::Drought
            {
                if v.god == god { asked_god += 1 } else if v.god == rival { asked_rival += 1 }
            }
        }
        assert!(asked_god > 0 && asked_rival > 0 && asked_god * 2 > asked_rival, "failed birth vow skewed drought prayers: {asked_god} vs {asked_rival}");
    }

    #[test]
    fn a_pending_wrong_vow_does_not_block_drought_sickness_or_birth_prayers() {
        let mut w = world(2, 10);
        w.cfg.pantheons = true;
        w.cfg.crime = true;
        let id = w.tribes[0].members[0];
        let foe = w.tribes[0].members[1];
        crate::violence::resent(&mut w, id, foe, 0.8, crate::violence::Cause::Robbed);
        let god = w.tribes[0].faith;
        roles::begins(&mut w, god);
        w.tribes[0].pantheon = vec![roles::Known { god, called: god, from: None, since: 0, last: 0 }];
        w.sim_mut(id).norms[FAITH] = 1.0;
        w.activate(0);
        w.month = 5;
        let before_unanswered = w.stats.pantheon.unanswered;
        for (dry, sick, birth) in [(true, false, false), (false, true, false), (false, false, true)] {
            let child = w.tribe.members[1];
            w.sim_mut(child).age = ages::BIRTH - 1;
            w.sim_mut(child).alive = true;
            w.sim_mut(id).carrying = birth.then_some(child);
            w.sim_mut(id).sick = sick.then_some(0);
            let mut replaced = false;
            for _ in 0..40 {
                w.sim_mut(id).vow = Some(Vow { god, trouble: Trouble::Wrong, since: w.month });
                pray(&mut w, id, dry, &mut BTreeMap::new());
                if w.sim(id).vow.is_some_and(|v| v.trouble != Trouble::Wrong) {
                    replaced = true;
                    break;
                }
            }
            assert!(replaced, "pending Wrong vow blocked ({dry}, {sick}, {birth})");
        }
        assert_eq!(w.stats.pantheon.unanswered, before_unanswered, "setting aside a Wrong vow is not a failed prayer");
    }
}
