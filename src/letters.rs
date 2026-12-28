//! What becomes of a people that writes things down: libraries, scripture, treaties, a count of
//! heads, debts struck off, and a history of its own.
//!
//! **Libraries.** Where a scribe lives in a village or town, what the masters of the learned crafts
//! know gets written down, one craft at a time. Apprentices learn sooner with it, and people who read get
//! ideas. When the last master dies, somebody who can read may find out again how it was
//! done. Raiders who write carry the scrolls off, and others burn them.
//!
//! **Scripture.** A priest who can write puts down what the faith teaches. Its people are harder
//! to win over and hold to it more, their traders tell of it wherever they do business, and whoever
//! breaks with it quarrels over what the words mean, and has a book to show too.
//!
//! **Treaties.** Two chiefs who have somebody to write it down swear peace. It holds when both are dead,
//! keeps relations from cooling, and halves tolls. Whoever breaks it is trusted
//! by nobody else who has sworn one. A tributary with a written pact owes its overlord whether there is a
//! chief to owe or not.
//!
//! **The count.** Clerks (see `civic`) count people, slaves and fields every ten years,
//! and thieves at court are found out sooner. **Debts struck off.** A chief who comes to rule under
//! written law may begin by forgiving what everybody owes. **Annals.** Records kept
//! for a generation become a history. People remember whose kin has led them, and
//! those who read hold on to their own tongue.
//!
//! Everything here draws from `World::letters_rng`.

use crate::reputation;
use crate::arms;
use crate::belief;
use crate::bondage::{self, Kind};
use crate::camp::NO_CAMP;
use crate::culture;
use crate::genes::Trait;
use crate::interest;
use crate::pantheon;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::specialists;
use crate::tech::{self, Knowledge, Tech};
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::writing;
use rand::Rng;

/// Records from which there is anything to put in a library, and below which mice and damp
/// get at it; and the monthly chance that it is lost then.
const TO_KEEP: f32 = 0.4;
const NEGLECTED: f32 = 0.1;
const MICE: f64 = 0.01;
/// Monthly chance that scribes start one, and that they write down another craft.
const FOUNDED: f64 = 0.02;
const COPIED: f64 = 0.08;
/// Monthly chance that someone who reads finds out how a lost craft is done.
const REVIVED: f64 = 0.03;
/// How much sooner apprentices learn what is in the library, and how much more ideas people
/// get where there is one, with everything in it there could be.
const BY_THE_BOOK: f64 = 1.3;
const WELL_READ: f64 = 0.3;
/// Chance that raiders who can't read burn the scrolls, if they are as fierce as can be,
/// and that those who can carry them off.
const BURNED: f64 = 0.6;
const CARRIED_OFF: f64 = 0.7;

/// Monthly chance that a priest or scribe writes down a faith's teaching.
const SCRIPTURE: f64 = 0.015;
/// How readily people leave a faith with a book next to others, how much more it shapes them, and
/// the chance that a devout trader wins over someone they deal with.
const HELD_FAST: f32 = 0.5;
const READ_OUT: f32 = 1.4;
const ON_THE_ROAD: f32 = 0.03;

/// How two peoples must get on to swear a peace, the monthly chance that they do when they get on as well
/// as can be, and records it takes.
const TO_SWEAR: f32 = 0.05;
const SWORN: f32 = 0.05;
const TO_SIGN: f32 = 0.3;
/// What is left of the will to attack, the least relations cool down to, what is left of tolls,
/// and how much breaking it costs, with those it was sworn to and with everyone who has sworn one.
const KEPT: f64 = 0.25;
const NO_COOLER: f32 = 0.15;
const TREATY_TOLL: f32 = 0.5;
const BROKEN: f32 = 0.3;
const FAITHLESS: f32 = 0.1;

/// Months between counts, and how much sooner thieves at court are found out after one.
const COUNT_EVERY: u32 = 120;
const ACCOUNTS: f32 = 1.5;
/// How long after coming to rule a chief may strike off debts, the monthly chance of the most generous, and
/// people owing something for it to be worth the trouble.
const NEW_RULE: u32 = 36;
const STRUCK_OFF: f32 = 0.05;
const OWING: usize = 4;
/// What those who are owed hold against the chief for each month of food, and the most.
const CHEATED: f32 = 0.03;
const MOST_CHEATED: f32 = 0.4;

/// Months of records that make a history, and how much of it people see in the kin of
/// those who led them.
const GENERATION: u32 = 240;
const OLD_BLOOD: f32 = 0.2;
/// How readily those who read give up their tongue next to others.
const READS_OWN: f32 = 0.5;

/// What has been written down in one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Library {
    pub cell: usize,
    /// Whose it is, and since when it has been there.
    pub tribe: u32,
    pub since: u32,
    /// The crafts described in it.
    pub holds: Knowledge,
}

/// A peace sworn and written down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Treaty {
    pub between: [u32; 2],
    pub since: u32,
    pub sworn_by: [SimId; 2],
    /// Whether both of them are dead, and it holds all the same.
    pub outlived: bool,
}

/// What a people keeps written of itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Annals {
    /// Months its records have been kept without a break.
    pub kept: u32,
    /// When it was last counted, and how many there were.
    pub counted: Option<(u32, u32)>,
    /// The chief who last struck off debts, so nobody does it twice.
    pub forgave: Option<SimId>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Libraries started, crafts written down, crafts read up again after they were lost, and
    /// libraries burned, carried off and rotted away.
    pub libraries: u32,
    pub copied: u32,
    pub revived: u32,
    pub burned: u32,
    pub looted: u32,
    pub rotted: u32,
    /// Faiths with a book, and people won over by traders.
    pub scriptures: u32,
    pub on_the_road: u32,
    /// Treaties sworn, broken, and that outlived both who swore them.
    pub treaties: u32,
    pub broken: u32,
    pub outlived: u32,
    pub counts: u32,
    /// Times debts were struck off, and how much.
    pub jubilees: u32,
    pub forgiven: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.letters && world.cfg.writing
}

/// The library of a tribe that it has for its own, the fullest if there are more.
fn library<'a>(world: &'a World, tribe: &Tribe) -> Option<&'a Library> {
    world.libraries.iter().filter(|l| l.tribe == tribe.id).max_by_key(|l| (l.holds.count_ones(), std::cmp::Reverse(l.cell)))
}

/// What the learned crafts are that can be written down.
fn learned(world: &World) -> Knowledge {
    Tech::ALL.into_iter().filter(|t| t.is_learned() && (!t.is_arms() || arms::on(world))).fold(0, |k, t| k | tech::with(&[t]))
}

/// What is known among the grown-ups of a tribe.
fn known(world: &World, tribe: &Tribe) -> Knowledge {
    world.tribe_population(tribe).filter(|s| s.alive && s.is_adult()).fold(0, |k, s| k | s.knows)
}

/// A month in the active tribe.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() {
        return;
    }
    let records = writing::strength(world);
    let annals = &mut world.tribe.annals;
    annals.kept = if records >= TO_KEEP { annals.kept + 1 } else { annals.kept.saturating_sub(3) };
    let scribe = world.tribe.members.iter().copied().find(|&id| {
        let s = world.sim(id);
        s.alive && s.is_adult() && specialists::is_scribe(s) && writing::literate(s)
    });
    keep_library(world, scribe, records);
    write_scripture(world, records);
    count(world);
    strike_off(world);
}

// ---- Libraries ----

fn keep_library(world: &mut World, scribe: Option<SimId>, records: f32) {
    let id = world.tribe.id;
    let Some(l) = world.libraries.iter().position(|l| l.tribe == id) else {
        if let Some(scribe) = scribe.filter(|_| records >= TO_KEEP) {
            let cell = world.sim(scribe).camp;
            if cell != NO_CAMP && urban::tier(world, cell) >= Tier::Village && known(world, &world.tribe) & learned(world) != 0 && world.letters_rng.gen_bool(FOUNDED) {
                found(world, cell);
            }
        }
        return;
    };
    if records < NEGLECTED {
        if world.letters_rng.gen_bool(MICE) {
            world.libraries.remove(l);
            world.stats.letters.rotted += 1;
            world.chronicle(ChronicleKind::Tribe, 1, id, format!("The scrolls of the {} rotted, with nobody left to read them", people(id)));
        }
        return;
    }
    let (holds, knows) = (world.libraries[l].holds, known(world, &world.tribe));
    let missing: Vec<Tech> = Tech::ALL.into_iter().filter(|t| t.is_learned() && tech::knows(knows, *t) && !tech::knows(holds, *t)).collect();
    if scribe.is_some() && !missing.is_empty() && world.letters_rng.gen_bool(COPIED) {
        let t = missing[crate::maths::pick(&mut world.letters_rng, missing.len())];
        world.libraries[l].holds |= tech::with(&[t]);
        world.stats.letters.copied += 1;
    }
    let lost: Vec<Tech> = Tech::ALL.into_iter().filter(|t| tech::knows(holds, *t) && !tech::knows(knows, *t)).collect();
    if !lost.is_empty() && world.letters_rng.gen_bool(REVIVED) {
        read_up(world, &lost);
    }
}

fn found(world: &mut World, cell: usize) {
    let id = world.tribe.id;
    world.libraries.push(Library { cell, tribe: id, since: world.month, holds: 0 });
    world.stats.letters.libraries += 1;
    let first = world.stats.letters.libraries == 1;
    let tail = if first { ", the first anywhere" } else { "" };
    world.chronicle(ChronicleKind::Discovery, if first { 3 } else { 1 }, id, format!("Scribes of the {} began to write down what their masters knew, and keep it in a library{tail}", people(id)));
}

/// Somebody who reads tries to find out how a craft was done that nobody knows any more: the
/// cleverest of those who know what it builds on.
fn read_up(world: &mut World, lost: &[Tech]) {
    let id = world.tribe.id;
    for &t in lost {
        let able = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && !s.is_bound(world.month) && writing::literate(s) && tech::can_learn(s.knows, t));
        let Some(reader) = able.max_by(|a, b| a.t(Trait::Intelligence).total_cmp(&b.t(Trait::Intelligence)).then(b.id.cmp(&a.id))).map(|s| s.id) else { continue };
        world.learn(reader, tech::with(&[t]));
        world.sim_mut(reader).prestige += 2.0;
        world.stats.letters.revived += 1;
        world.chronicle(ChronicleKind::Discovery, 2, id, format!("{} found out from the old scrolls of the {} how {} was done, which nobody alive could tell them", person(reader), people(id), t.name()));
        return;
    }
}

/// How much sooner apprentices in the active tribe learn a craft.
pub(crate) fn by_the_book(world: &World, t: Tech) -> f64 {
    if world.libraries.iter().any(|l| l.tribe == world.tribe.id && tech::knows(l.holds, t)) { BY_THE_BOOK } else { 1.0 }
}

/// How much more ideas people have who camp by a library.
pub(crate) fn well_read(world: &World, cell: usize) -> f64 {
    world.libraries.iter().filter(|l| l.cell == cell && l.tribe == world.tribe.id).map(|l| 1.0 + WELL_READ * l.holds.count_ones() as f64 / learned(world).count_ones() as f64).fold(1.0, f64::max)
}

/// Raiders of tribe `a` have the run of a camp of tribe `b`'s. What becomes of any scrolls
/// there, to end a sentence with. Land that is lost goes the same way.
pub(crate) fn sacked(world: &mut World, a: usize, b: usize, cell: usize, party: &[SimId]) -> String {
    let (winners, losers) = (world.tribes[a].id, world.tribes[b].id);
    let Some(l) = world.libraries.iter().position(|l| l.cell == cell && l.tribe == losers) else { return String::new() };
    let reads = party.iter().any(|&id| world.sim(id).alive && writing::literate(world.sim(id))) || world.tribes[a].records >= TO_KEEP;
    if reads && world.letters_rng.gen_bool(CARRIED_OFF) {
        let holds = world.libraries.remove(l).holds;
        world.stats.letters.looted += 1;
        let home = party.first().map(|&id| world.sim(id).camp).filter(|&c| c != NO_CAMP).unwrap_or(cell);
        if let Some(own) = world.libraries.iter_mut().find(|l| l.tribe == winners) {
            own.holds |= holds;
        } else {
            world.libraries.push(Library { cell: home, tribe: winners, since: world.month, holds });
        }
        return format!(". They took the scrolls of the {} with them", people(losers));
    }
    let fierce = world.tribes[a].customs[culture::FEROCITY] as f64;
    if world.letters_rng.gen_bool((BURNED * fierce).clamp(0.0, 1.0)) {
        world.libraries.remove(l);
        world.stats.letters.burned += 1;
        return format!(". The library of the {} burned", people(losers));
    }
    String::new()
}

// ---- Scripture ----

fn book(world: &World, faith: u32) -> bool {
    world.cfg.letters && faith != belief::NO_FAITH && world.faiths.get(faith as usize - 1).is_some_and(|f| f.scripture.is_some())
}

/// Someone who serves the faith of the active tribe writes down what it teaches.
fn write_scripture(world: &mut World, records: f32) {
    let faith = world.tribe.faith;
    if !world.cfg.belief || faith == belief::NO_FAITH || records < TO_KEEP || book(world, faith) {
        return;
    }
    let serves = |s: &&Sim| s.alive && s.is_adult() && s.faith == faith && writing::literate(s) && (specialists::is_priest(s) || specialists::is_scribe(s));
    let Some(author) = world.tribe_population(&world.tribe).filter(serves).max_by(|a, b| belief::calling(a).total_cmp(&belief::calling(b)).then(b.id.cmp(&a.id))).map(|s| s.id) else { return };
    if !world.letters_rng.gen_bool(SCRIPTURE) {
        return;
    }
    world.faiths[faith as usize - 1].scripture = Some(world.month);
    world.sim_mut(author).prestige += 3.0;
    world.stats.letters.scriptures += 1;
    let first = world.stats.letters.scriptures == 1;
    let taught = belief::describe_tenets(&world.faiths[faith as usize - 1]);
    let tail = if first { ", the first scripture anywhere" } else { "" };
    let id = world.tribe.id;
    world.chronicle(ChronicleKind::Tribe, if first { 3 } else { 2 }, id, format!("{} wrote down the faith of the {}{tail}. It teaches {taught}", person(author), people(id)));
}

/// How readily someone leaves their faith, next to one with no book.
pub(crate) fn held_fast(world: &World, s: &Sim) -> f32 {
    if book(world, s.faith) { HELD_FAST } else { 1.0 }
}

/// How much more a faith shapes those who hold it for its book.
pub(crate) fn read_out(world: &World, faith: u32) -> f32 {
    if book(world, faith) { READ_OUT } else { 1.0 }
}

/// `prophet` broke with the faith `old` for the faith `new`. If the old one had a book and they can read
/// it, the new one has its own from the start. Returns how to tell of it.
pub(crate) fn schism(world: &mut World, prophet: SimId, old: u32, new: u32) -> &'static str {
    if !on(world) || !book(world, old) || !writing::literate(world.sim(prophet)) {
        return "";
    }
    world.faiths[new as usize - 1].scripture = Some(world.month);
    world.stats.letters.scriptures += 1;
    " over what its scripture means"
}

/// Traders come face to face with those they deal with, and the devout tell of what is in their
/// book.
pub(crate) fn on_the_road(world: &mut World, carriers: &[SimId], host: SimId) {
    if !on(world) || !world.cfg.belief || !world.sim(host).alive || specialists::is_priest(world.sim(host)) {
        return;
    }
    for &c in carriers {
        let (s, h) = (world.sim(c), world.sim(host));
        let faith = s.faith;
        if !s.alive || pantheon::share(h, faith) >= 0.5 || !book(world, faith) {
            continue;
        }
        let chance = ON_THE_ROAD * s.norms[culture::FAITH] * held_fast(world, h) * (1.5 - h.t(Trait::Tradition) / 100.0) * pantheon::kept_to(world, h);
        if world.letters_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            world.stats.letters.on_the_road += pantheon::turn(world, host, faith, pantheon::Cause::Trade) as u32;
            return;
        }
    }
}

// ---- Treaties ----

fn between(t: &Treaty, a: u32, b: u32) -> bool {
    t.between == [a.min(b), a.max(b)]
}

pub(crate) fn sworn(world: &World, a: u32, b: u32) -> Option<&Treaty> {
    world.treaties.iter().find(|t| between(t, a, b))
}

/// What is left of the will to attack those one has sworn peace with.
pub(crate) fn peace(world: &World, a: u32, b: u32) -> f64 {
    if sworn(world, a, b).is_some() { KEPT } else { 1.0 }
}

/// What a chief leaves of the toll for people of a tribe the peace was sworn with.
pub(crate) fn toll(world: &World, a: u32, b: u32) -> f32 {
    if sworn(world, a, b).is_some() { TREATY_TOLL } else { 1.0 }
}

/// Whether a tributary's pact is written down on both sides, and binds it with no chief to pay.
pub(crate) fn pact(world: &World, a: usize, b: usize) -> bool {
    on(world) && [a, b].iter().all(|&t| world.tribes[t].records >= TO_SIGN)
}

/// Tribe `a` marches on tribe `b`. If they had sworn peace, that is the end of it. Returns how to tell of it.
pub(crate) fn breach(world: &mut World, a: usize, b: usize) -> String {
    let (id, them) = (world.tribes[a].id, world.tribes[b].id);
    let Some(i) = world.treaties.iter().position(|t| between(t, id, them)) else { return String::new() };
    let t = world.treaties.remove(i);
    world.stats.letters.broken += 1;
    world.shift_relation(id, them, -BROKEN);
    reputation::broke_its_word(world, id);
    crate::legitimacy::forsworn(world, id);
    // Word gets round among all who go by such things.
    let others: Vec<u32> = world.treaties.iter().flat_map(|t| t.between).filter(|&x| x != id && x != them).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for x in others {
        world.shift_relation(id, x, -FAITHLESS);
    }
    format!(". It broke the peace that {} and {} had sworn {}", person(t.sworn_by[0]), person(t.sworn_by[1]), ago(world.month - t.since))
}

fn ago(months: u32) -> String {
    match months / 12 {
        0 => "that same year".into(),
        1 => "a year before".into(),
        n => format!("{n} years before"),
    }
}

/// Chiefs who get on, and have somebody to write it down, swear peace; and it ends with either people.
/// All tribes are in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    // The scrolls of a people that is gone fall to whoever holds the land they lie on, if they can read them.
    let mut kept: Vec<Library> = Vec::new();
    for mut l in std::mem::take(&mut world.libraries) {
        if world.tribe_index(l.tribe).is_none_or(|t| world.tribes[t].members.is_empty()) {
            l.tribe = world.land.owner[l.cell];
            if world.tribe_index(l.tribe).is_none_or(|t| world.tribes[t].records < TO_SIGN) {
                world.stats.letters.rotted += 1;
                continue;
            }
        }
        match kept.iter_mut().find(|k| k.tribe == l.tribe) {
            Some(own) => own.holds |= l.holds,
            None => kept.push(l),
        }
    }
    world.libraries = kept;
    let lives = |id: u32| world.tribe_index(id).is_some_and(|t| !world.tribes[t].members.is_empty());
    let mut standing: Vec<Treaty> = world.treaties.iter().copied().filter(|t| t.between.iter().all(|&id| lives(id))).collect();
    let mut outlived = 0;
    for t in standing.iter_mut().filter(|t| !t.outlived && t.sworn_by.iter().all(|&c| !world.sim(c).alive)) {
        t.outlived = true;
        outlived += 1;
    }
    world.stats.letters.outlived += outlived;
    world.treaties = standing;
    let writes = |world: &World, t: usize| {
        let tribe = &world.tribes[t];
        tribe.outcast.is_none() && tribe.records >= TO_SIGN && tribe.chief.is_some_and(|c| world.sim(c).alive)
    };
    for a in 0..world.tribes.len() {
        if !writes(world, a) {
            continue;
        }
        let id = world.tribes[a].id;
        for b in crate::intertribal::neighbours_of(world, a) {
            let them = world.tribes[b].id;
            if them <= id || !writes(world, b) || sworn(world, id, them).is_some() {
                continue;
            }
            if !peace_odds(world, id, them).is_some_and(|p| world.letters_rng.gen_bool(p)) {
                continue;
            }
            swear(world, a, b);
        }
    }
}

pub(crate) fn peace_odds(world: &World, id: u32, them: u32) -> Option<f64> {
    let relation = world.relation(id, them);
    (relation >= TO_SWEAR).then(|| (SWORN * relation * reputation::good_faith(world, id, them)).clamp(0.0, 1.0) as f64)
}

fn swear(world: &mut World, a: usize, b: usize) {
    if !crate::living::foreign_offer(world, a, b, None) { sign(world, a, b); }
}

pub(crate) fn sign(world: &mut World, a: usize, b: usize) {
    let ids = [world.tribes[a].id, world.tribes[b].id];
    let chiefs = [a, b].map(|t| world.tribes[t].chief.expect("both have one"));
    world.treaties.push(Treaty { between: ids, since: world.month, sworn_by: chiefs, outlived: false });
    world.shift_relation(ids[0], ids[1], 0.1);
    world.stats.letters.treaties += 1;
    let first = world.stats.letters.treaties == 1;
    let tail = if first { ", the first treaty anywhere" } else { "" };
    let text = format!("{} of the {} and {} of the {} swore peace and had it written down{tail}", person(chiefs[0]), people(ids[0]), person(chiefs[1]), people(ids[1]));
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, ids[0], text);
}

/// Relations between those who have sworn peace don't cool down any further than this.
pub(crate) fn hold_warm(world: &mut World) {
    for t in world.treaties.clone() {
        let [a, b] = t.between;
        let r = world.relation(a, b);
        if (0.0..NO_COOLER).contains(&r) {
            world.shift_relation(a, b, NO_COOLER - r);
        }
    }
}

// ---- Ruling by the book ----

/// Clerks count the active tribe.
fn count(world: &mut World) {
    let last = world.tribe.annals.counted;
    if !world.tribe.arts.clerks || last.is_some_and(|(at, _)| world.month < at + COUNT_EVERY) {
        return;
    }
    let (n, slaves) = world.tribe_population(&world.tribe).filter(|s| s.alive).fold((0u32, 0u32), |(n, b), s| (n + 1, b + bondage::is_slave(s) as u32));
    let (titled, not) = writing::estate(world, &world.tribe);
    world.tribe.annals.counted = Some((world.month, n));
    world.stats.letters.counts += 1;
    let since = match last {
        Some((_, before)) if before > n => format!(", {} fewer than the last time", before - n),
        Some((_, before)) if n > before => format!(", {} more than the last time", n - before),
        _ => String::new(),
    };
    let owned = if slaves > 0 { format!(", {slaves} of them slaves") } else { String::new() };
    let id = world.tribe.id;
    world.chronicle(ChronicleKind::Tribe, if last.is_none() { 2 } else { 1 }, id, format!("Clerks counted the {}: {n} people{owned}, and {} plots under the plow{since}", people(id), titled + not));
}

/// How much sooner thieves at the court of the active tribe are found out.
pub(crate) fn accounts(world: &World) -> f32 {
    if world.tribe.annals.counted.is_some_and(|(at, _)| world.month < at + 2 * COUNT_EVERY) { ACCOUNTS } else { 1.0 }
}

/// A new chief may strike off what people of the active tribe owe each other.
fn strike_off(world: &mut World) {
    let Some(chief) = world.tribe.chief else { return };
    if world.tribe.arts.law.is_none() || world.tribe.annals.forgave == Some(chief) || world.month >= world.tribe.chief_since + NEW_RULE {
        return;
    }
    let members = world.tribe.members.clone();
    let owes = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive && id != chief && (s.debt >= 0.5 || s.bond.is_some_and(|b| b.kind == Kind::Debt) || world.tabs.iter().any(|t| t.debtor == id && t.owed >= 0.5) || interest::owed(world, id) >= 0.5)
    };
    let debtors: Vec<SimId> = members.iter().copied().filter(|&id| owes(world, id)).collect();
    if debtors.len() < OWING || !world.letters_rng.gen_bool((STRUCK_OFF * world.sim(chief).t(Trait::Generosity) / 100.0).clamp(0.0, 1.0) as f64) {
        return;
    }
    let (mut forgiven, mut freed) = (0.0f32, 0);
    for &id in &debtors {
        let lender = writing::creditor(world, id);
        let debt = std::mem::take(&mut world.sim_mut(id).debt);
        forgiven += debt;
        if let Some(l) = lender.filter(|&l| l != chief) {
            hold_against(world, l, debt);
        }
        for t in world.tabs.iter().filter(|t| t.debtor == id).copied().collect::<Vec<_>>() {
            forgiven += t.owed;
            hold_against(world, t.keeper, t.owed);
        }
        world.tabs.retain(|t| t.debtor != id);
        for (lender, owed) in interest::strike_off(world, id) {
            forgiven += owed;
            hold_against(world, lender, owed);
        }
        if world.sim(id).bond.is_some_and(|b| b.kind == Kind::Debt) {
            bondage::free(world, id);
            freed += 1;
        }
        let s = world.sim_mut(id);
        s.grievance *= 0.5;
    }
    world.tribe.annals.forgave = Some(chief);
    world.sim_mut(chief).prestige += 2.0;
    world.stats.letters.jubilees += 1;
    world.stats.letters.forgiven += forgiven as f64;
    let id = world.tribe.id;
    let went = match freed {
        0 => String::new(),
        1 => ", and one who had been bound for theirs went free".into(),
        n => format!(", and {n} who had been bound for theirs went free"),
    };
    world.chronicle(ChronicleKind::Leadership, 2, id, format!("{} struck off the debts of {} of the {}, {forgiven:.0} months of food in all{went}", person(chief), debtors.len(), people(id)));
}

fn hold_against(world: &mut World, lender: SimId, lost: f32) {
    if world.sim(lender).alive {
        world.sim_mut(lender).grievance += (CHEATED * lost).min(MOST_CHEATED);
    }
}

/// How much more people of the active tribe want someone to lead them because it is written that
/// their kin always has.
/// Whether the active tribe has kept its records for a generation.
pub(crate) fn annals_kept(world: &World) -> bool {
    on(world) && world.tribe.annals.kept >= GENERATION
}

pub(crate) fn old_blood(world: &World, c: &Sim) -> f32 {
    if !on(world) || world.tribe.annals.kept < GENERATION {
        return 0.0;
    }
    let led = world.tribe.last_chief.or(world.tribe.arts.law.map(|l| l.by));
    if led.is_some_and(|l| l == c.id || social::close_kin(world.sim(l), c)) { OLD_BLOOD } else { 0.0 }
}

/// How readily someone gives up their own tongue for reading in it, or following someone who
/// does.
pub(crate) fn reads_own(world: &World, s: &Sim) -> f32 {
    let reads = |s: &Sim| writing::literate(s);
    if on(world) && (reads(s) || s.patron.is_some_and(|p| world.sim(p).tongue == s.tongue && reads(world.sim(p)))) { READS_OWN } else { 1.0 }
}

/// How things stand, for reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stock {
    /// Libraries, crafts in the fullest, treaties in force, and living faiths with a book.
    pub libraries: u32,
    pub fullest: u32,
    pub treaties: u32,
    pub scriptures: u32,
}

pub fn of_all(world: &World) -> Stock {
    if !on(world) {
        return Stock::default();
    }
    let held: std::collections::BTreeSet<u32> = world.population().map(|s| s.faith).filter(|&f| book(world, f)).collect();
    Stock {
        libraries: world.libraries.len() as u32,
        fullest: world.libraries.iter().map(|l| l.holds.count_ones()).max().unwrap_or(0),
        treaties: world.treaties.len() as u32,
        scriptures: held.len() as u32,
    }
}

/// Where a library is and how many crafts it holds, and whom peace is sworn with since when.
pub(crate) type Shown = (Option<(usize, u32)>, Vec<(u32, u32)>);

/// A tribe's library and its treaties, for the live view: where it stands and how many crafts are
/// in it, and whom it has sworn peace with and since when.
pub(crate) fn shown(world: &World, tribe: &Tribe) -> Shown {
    let peace = world.treaties.iter().filter(|t| t.between.contains(&tribe.id)).map(|t| (t.between[(t.between[0] == tribe.id) as usize], t.since)).collect();
    (library(world, tribe).map(|l| (l.cell, l.holds.count_ones())), peace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genes::Trait;
    use crate::specialists::Role;
    use crate::tabs::Tab;
    use crate::world::Config;

    /// Two peoples who keep records, each with a chief and a scribe who can read, and the scribe a mason too. The first is the active one.
    fn world() -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config {
            letters: true,
            civic: true,
            advanced_tech: true,
            writing: true,
            belief: true,
            trade: true,
            terrain: true,
            camps: true,
            urbanisation: true,
            founding_tribes: 2,
            ..Config::bare()
        };
        let mut w = World::new(cfg, 4);
        for t in 0..2 {
            let (m, home) = (w.tribes[t].members.clone(), w.tribes[t].cells[0]);
            for &id in &m {
                let s = w.sim_mut(id);
                (s.knows, s.faith, s.camp) = (0, belief::NO_FAITH, home);
            }
            w.land.tier[home] = Tier::Town;
            (w.tribes[t].chief, w.tribes[t].records, w.tribes[t].chiefdom, w.tribes[t].faith) = (Some(m[0]), 1.0, true, belief::NO_FAITH);
            let s = w.sim_mut(m[1]);
            (s.knows, s.role, s.age) = (tech::with(&[Tech::Writing, Tech::Masonry]), Some(Role::Scribe), 400);
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.activate(0);
        (w, a, b)
    }

    fn until(w: &mut World, step: fn(&mut World), done: impl Fn(&World) -> bool) {
        for _ in 0..20_000 {
            if done(w) {
                return;
            }
            w.month += 1;
            step(w);
        }
        panic!("it never came to that");
    }

    #[test]
    fn a_craft_nobody_knows_any_more_can_be_read_up_and_nothing_is_written_without_the_switch() {
        let (mut w, a, _) = world();
        w.cfg.letters = false;
        for _ in 0..500 {
            tribe_month(&mut w);
        }
        assert!(w.libraries.is_empty() && w.tribe.annals == Annals::default());
        w.cfg.letters = true;
        until(&mut w, tribe_month, |w| w.libraries.first().is_some_and(|l| tech::knows(l.holds, Tech::Masonry)));
        assert!((by_the_book(&w, Tech::Masonry), by_the_book(&w, Tech::Physic)) == (BY_THE_BOOK, 1.0));
        assert!(well_read(&w, w.libraries[0].cell) > 1.0 && well_read(&w, usize::MAX) == 1.0);
        // The only mason dies. Someone who reads, and knows what a mason has to know before, finds out again.
        w.sim_mut(a[1]).alive = false;
        let before = (0..64).map(|k| 1 << k).filter(|&k: &Knowledge| k != tech::with(&[Tech::Masonry])).fold(0, |x, k| x | k);
        w.sim_mut(a[2]).age = 400;
        w.sim_mut(a[2]).knows = before & Tech::ALL.into_iter().fold(0, |k, t| k | tech::with(&[t]));
        until(&mut w, tribe_month, |w| tech::knows(w.sim(a[2]).knows, Tech::Masonry));
        assert_eq!(w.stats.letters.revived, 1);
        // With nobody to look after them the scrolls rot.
        w.tribe.records = 0.0;
        until(&mut w, tribe_month, |w| w.libraries.is_empty());
        assert_eq!(w.stats.letters.rotted, 1);
    }

    #[test]
    fn raiders_who_read_carry_scrolls_off_and_others_burn_them() {
        let (mut w, a, b) = world();
        w.activate(0);
        let (cell, theirs) = (w.sim(b[0]).camp, w.tribes[1].id);
        let holds = tech::with(&[Tech::Masonry]);
        let lay = |w: &mut World| w.libraries = vec![Library { cell, tribe: theirs, since: 0, holds }];
        lay(&mut w);
        assert_eq!(sacked(&mut w, 0, 1, cell + 1, &a[2..5]), "", "nothing there");
        while w.stats.letters.looted == 0 {
            lay(&mut w);
            sacked(&mut w, 0, 1, cell, &a[2..5]);
        }
        assert_eq!(w.libraries.iter().map(|l| (l.tribe, l.holds)).collect::<Vec<_>>(), [(w.tribes[0].id, holds)]);
        (w.tribes[0].records, w.tribes[0].customs[culture::FEROCITY], w.stats.letters.looted, w.stats.letters.burned) = (0.0, 1.0, 0, 0);
        while w.stats.letters.burned == 0 {
            lay(&mut w);
            sacked(&mut w, 0, 1, cell, &a[2..5]);
        }
        assert!(w.libraries.is_empty() && w.stats.letters.looted == 0);
    }

    #[test]
    fn a_faith_with_a_book_holds_people_and_whoever_breaks_with_it_has_one_too() {
        let (mut w, a, b) = world();
        let (id, customs) = (w.tribe.id, w.tribe.customs);
        let faith = belief::found(&mut w, id, customs, None);
        assert_eq!((held_fast(&w, w.sim(a[1])), read_out(&w, faith)), (1.0, 1.0));
        w.tribe.faith = faith;
        w.sim_mut(a[1]).faith = faith;
        until(&mut w, tribe_month, |w| book(w, faith));
        assert!(w.chronicle.last().unwrap().text.contains("the first scripture anywhere"));
        assert_eq!((held_fast(&w, w.sim(a[1])), read_out(&w, faith)), (HELD_FAST, READ_OUT));
        // Traders tell of it.
        w.sim_mut(a[1]).norms[culture::FAITH] = 1.0;
        while w.stats.letters.on_the_road == 0 {
            on_the_road(&mut w, &a[1..2], b[2]);
        }
        assert_eq!(w.sim(b[2]).faith, faith);
        let new = belief::found(&mut w, id, customs, Some(faith));
        assert_eq!(schism(&mut w, a[2], faith, new), "", "they can't read it");
        assert!(!schism(&mut w, a[1], faith, new).is_empty() && book(&w, new));
    }

    #[test]
    fn a_sworn_peace_outlives_the_chiefs_and_costs_whoever_breaks_it() {
        let (mut w, a, b) = world();
        w.activate(0);
        swear(&mut w, 0, 1);
        let ids = [w.tribes[0].id, w.tribes[1].id];
        assert_eq!((peace(&w, ids[1], ids[0]), toll(&w, ids[0], ids[1]), peace(&w, ids[0], 99)), (KEPT, TREATY_TOLL, 1.0));
        let r = w.relation(ids[0], ids[1]);
        w.shift_relation(ids[0], ids[1], 0.01 - r);
        hold_warm(&mut w);
        assert!((w.relation(ids[0], ids[1]) - NO_COOLER).abs() < 1e-5);
        for id in [a[0], b[0]] {
            w.sim_mut(id).alive = false;
        }
        month(&mut w);
        assert!(w.treaties.len() == 1 && w.treaties[0].outlived && w.stats.letters.outlived == 1);
        assert!(pact(&w, 0, 1), "both keep records");
        let before = w.relation(ids[0], ids[1]);
        assert!(breach(&mut w, 0, 1).contains("broke the peace"));
        assert!(w.treaties.is_empty() && w.relation(ids[0], ids[1]) < before - 0.2);
        assert_eq!(breach(&mut w, 0, 1), "");
    }

    #[test]
    fn a_new_chief_strikes_off_debts_once_and_clerks_count_every_ten_years() {
        let (mut w, a, _) = world();
        w.tribe.arts.clerks = true;
        count(&mut w);
        assert_eq!((w.tribe.annals.counted, accounts(&w)), (Some((w.month, a.len() as u32)), ACCOUNTS));
        count(&mut w);
        assert_eq!(w.stats.letters.counts, 1);
        w.tribe.chief_since = w.month;
        w.sim_mut(a[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(a[5]).grievance = 0.0;
        for &d in &a[1..5] {
            w.sim_mut(d).debt = 0.0;
            w.tabs.push(Tab { debtor: d, keeper: a[5], owed: 2.0, since: 0, word: None });
        }
        for _ in 0..500 {
            strike_off(&mut w);
        }
        assert_eq!((w.stats.letters.jubilees, w.tabs.len()), (0, 4), "there is no written law");
        w.tribe.arts.law = Some(crate::civic::Law { since: 0, by: a[0], harsh: 0.5 });
        while w.stats.letters.jubilees == 0 {
            strike_off(&mut w);
        }
        assert!(w.tabs.is_empty() && w.stats.letters.forgiven == 8.0 && w.sim(a[5]).grievance > 0.0);
        assert_eq!(w.tribe.annals.forgave, Some(a[0]));
    }

    #[test]
    fn what_is_written_of_the_chiefs_speaks_for_their_kin_and_reading_for_the_tongue() {
        let (mut w, a, _) = world();
        w.tribe.last_chief = Some(a[0]);
        assert_eq!(old_blood(&w, w.sim(a[0])), 0.0);
        w.tribe.annals.kept = GENERATION;
        assert_eq!(old_blood(&w, w.sim(a[0])), OLD_BLOOD);
        assert_eq!((reads_own(&w, w.sim(a[1])), reads_own(&w, w.sim(a[2]))), (READS_OWN, 1.0));
    }
}
