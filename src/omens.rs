//! Omens and oracles: asking the gods before acting.
//!
//! **When.** Before a war or a raid (a chief's or a captain's), a move of camp, the sowing, and when someone takes the seat, whoever decides may
//! ask what the gods think of it, the more readily the more devout they are: a war or a sowing is worth asking
//! about more often than a move. What they get is the gods' to give, a draw: good, bad, or nothing much. Where a
//! people keeps a year of feasts, a deed done in its own month (a war in the month of war, the sowing in the
//! month of sowing, a ruler seated on the day of the god at its head) is luckier, and anything done in the month
//! of the dead less so.
//!
//! **Who reads it.** An oracle shrine near enough, if there is one; else a priest of the people's gods; else
//! whoever asks reads the signs themselves, from the flight of birds or the liver of a goat. An oracle's word
//! counts for most, a priest's for more than one's own. Whoever goes to an oracle brings a gift, which goes into
//! the temple's chest.
//!
//! **What they do with it.** A bad omen may put the deed off: a war is called off for now, a camp stays put this
//! month, the sowing waits for the next. Whether it does goes with how devout whoever decides is, how far the
//! word counts, and how little they care for getting on. A war gone into after a bad omen goes into with less
//! heart, and one after a good omen with more, among a devout people. A ruler seated with a good sign is held
//! the more to have the right to it, and one seated with a bad one the less (see `legitimacy`), and is looked up
//! to or down on for it.
//!
//! **Oracle shrines.** Every answer a priest gives at a temple of the people's faith makes that temple better
//! known, and the more when people come from elsewhere to ask; it is forgotten again over the years. Once known
//! well enough it is an oracle, which leaders from all around go to. A rich ruler who cares more for what they
//! want than for the gods may pay the priests there for a good answer; if that comes out, the oracle loses much
//! of its name.
//!
//! Draws from `World::omens_rng`. `--no-omens` turns it off.

use crate::belief::NO_FAITH;
use crate::calendar::{self, Feast};
use crate::camp;
use crate::culture::FAITH;
use crate::farm;
use crate::genes::Trait;
use crate::household;
use crate::maths::Maths;
use crate::pantheon;
use crate::publicworks::Kind;
use crate::sim::SimId;
use crate::specialists;
use crate::temple_politics;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

// ---- Asking ----

/// Chance that someone as devout as can be asks before a war, a move, the sowing and a ruler's accession; what
/// someone of no devotion at all asks next to them.
const ASKS: [f32; Deed::COUNT] = [0.95, 0.15, 0.7, 0.8];
const UNBELIEVER: f32 = 0.3;
/// Chance that the gods give a good and a bad answer, and what a deed's own month adds to the one and the month
/// of the dead to the other.
const GOOD: f32 = 0.35;
const BAD: f32 = 0.25;
const LUCKY: f32 = 0.15;
/// How far the word of an oracle, a priest and one's own reading counts.
const AUTHORITY: [f32; 3] = [1.0, 0.85, 0.6];

// ---- What comes of it ----

/// Chance that someone as devout as can be, who wants nothing for themselves, heeds a bad omen from an oracle
/// before each deed. Nobody like that would go to war against it.
const HEED: [f32; Deed::COUNT] = [1.0, 0.8, 0.8, 0.8];
/// How much more heart a people as devout as can be has after a good omen from an oracle, and how much less
/// after a bad one they went ahead against.
const HEART: f32 = 0.1;
const DOUBT: f32 = 0.08;
/// What a good or bad sign at an accession does to how far the ruler's right is held, and to their standing.
const SIGN: f32 = 0.08;
const SIGN_STANDING: f32 = 1.0;

// ---- Shrines ----

/// How well a temple comes to be known for an answer given there by a priest as devout as can be, and for one
/// given to someone from elsewhere; what is left of that after a month; and how well known it must be to count
/// as an oracle.
const RENOWN: f32 = 0.3;
const FROM_AFAR: f32 = 0.3;
const RENOWN_KEPT: f32 = 0.99;
const ORACLE: f32 = 1.2;
/// Steps of the land within which people go to an oracle.
const PILGRIMAGE: usize = 6;
/// Share of their household's food someone who goes to an oracle brings, and the most.
const GIFT: f32 = 0.05;
const MOST_GIFT: f32 = 3.0;
/// Chance that a ruler as ambitious and lukewarm as can be buys a good answer, what it costs, how many times
/// that they must have to, the chance it comes out, and the share of its name an oracle keeps when it does.
const BRIBES: f32 = 0.5;
const BRIBE: f32 = 8.0;
const MEANS: f32 = 3.0;
const FOUND_OUT: f32 = 0.3;
const SHAMED: f32 = 0.4;

/// What someone asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    War,
    Move,
    Sowing,
    Succession,
}

impl Deed {
    pub const COUNT: usize = 4;

    /// The feast in whose month it is luckiest.
    fn feast(self) -> Feast {
        match self {
            Deed::War => Feast::War,
            Deed::Move => Feast::Hunt,
            Deed::Sowing => Feast::Sowing,
            Deed::Succession => Feast::Own,
        }
    }
}

/// What the gods said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Omen {
    Good,
    Bad,
    Nothing,
}

/// Who read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reader {
    Oracle(usize),
    Priest,
    Own,
}

impl Reader {
    fn rank(self) -> usize {
        match self {
            Reader::Oracle(_) => 0,
            Reader::Priest => 1,
            Reader::Own => 2,
        }
    }
}

/// A temple known for its answers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shrine {
    pub tribe: u32,
    pub since: u32,
    pub renown: f32,
    /// When its renown was last reckoned.
    pub last: u32,
    /// Answers given there, of them to people from elsewhere, gifts brought and the food in them, answers bought,
    /// and of them those that came out.
    pub answers: u32,
    pub from_afar: u32,
    pub gifts: u32,
    pub given: f32,
    pub bought: u32,
    pub found_out: u32,
    /// Whether it has been an oracle.
    pub oracle: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// By the parcel of the temple.
    pub shrines: BTreeMap<usize, Shrine>,
    /// How much heart those each leader takes to war go with this month, and which month that is.
    pub heart: BTreeMap<SimId, (u32, f32)>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Omens asked for, good and bad, and bad ones heeded, before each deed.
    pub asked: [u32; Deed::COUNT],
    pub good: [u32; Deed::COUNT],
    pub bad: [u32; Deed::COUNT],
    pub heeded: [u32; Deed::COUNT],
    /// Read by an oracle, a priest and whoever asked.
    pub read_by: [u32; 3],
    /// Wars gone into with more heart, and with less.
    pub heartened: u32,
    pub disheartened: u32,
    /// Temples that came to be oracles, gifts brought to oracles and the food in them, answers bought and found out.
    pub oracles: u32,
    pub gifts: u32,
    pub given: f64,
    pub bought: u32,
    pub found_out: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.omens && world.cfg.belief
}

// ---- Shrines ----

/// Whether a standing temple is at a parcel, and whose.
fn temple_at(world: &World, cell: usize) -> Option<u32> {
    world.public_works.all.iter().find(|w| w.kind == Kind::Temple && w.cell == cell && w.done.is_some() && w.state >= 0.5).map(|w| w.tribe)
}

/// How well known a shrine is now.
fn renown(world: &World, s: &Shrine) -> f32 {
    s.renown * RENOWN_KEPT.to_the(world.month.saturating_sub(s.last) as f32)
}

/// The best known oracle near enough to someone's camp, if any.
fn oracle_near(world: &World, id: SimId) -> Option<usize> {
    let at = world.sim(id).camp;
    if at == camp::NO_CAMP {
        return None;
    }
    let near = |(&c, s): (&usize, &Shrine)| renown(world, s) >= ORACLE && camp::distance(world, at, c) <= PILGRIMAGE && temple_at(world, c).is_some();
    world.omens.shrines.iter().filter(|&x| near(x)).max_by(|a, b| renown(world, a.1).total_cmp(&renown(world, b.1)).then(b.0.cmp(a.0))).map(|(&c, _)| c)
}

/// An answer was given at the temple at `cell`, to someone of `tribe`, by a seer of so much standing in the faith.
fn known_for(world: &mut World, cell: usize, tribe: u32, seer: f32) {
    let month = world.month;
    let Some(owner) = temple_at(world, cell) else { return };
    let afar = tribe != owner;
    let now = world.omens.shrines.get(&cell).map_or(0.0, |s| renown(world, s));
    let s = world.omens.shrines.entry(cell).or_insert_with(|| Shrine { tribe: owner, since: month, ..Shrine::default() });
    (s.renown, s.last, s.answers) = (now + if afar { FROM_AFAR } else { RENOWN * seer }, month, s.answers + 1);
    s.from_afar += afar as u32;
    if s.renown >= ORACLE && !s.oracle {
        s.oracle = true;
        world.stats.omens.oracles += 1;
        let first = world.stats.omens.oracles == 1;
        let text = format!("The temple of the {} came to be known far and wide for its answers: an oracle", people(owner));
        world.chronicle(ChronicleKind::Tribe, 1 + first as u8, owner, text);
    }
}

// ---- Asking ----

/// How devout someone is, 0 to 1.
fn devotion(world: &World, id: SimId) -> f32 {
    world.sim(id).norms[FAITH].clamp(0.0, 1.0)
}

/// A priest of the active tribe's gods, the most devout, other than `not`.
fn priest(world: &World, not: SimId) -> Option<SimId> {
    let t = &world.tribe;
    let serves = |&&p: &&SimId| { let s = world.sim(p); p != not && s.alive && s.is_adult() && specialists::is_priest(s) && pantheon::theirs(t, s.faith) && !s.is_bound(world.month) };
    t.members.iter().filter(serves).copied().max_by(|&a, &b| devotion(world, a).total_cmp(&devotion(world, b)).then(b.cmp(&a)))
}

/// Whether the active tribe keeps a feast this month, and which.
fn feast_now(world: &World) -> Option<Feast> {
    let t = &world.tribe;
    if !calendar::on(world, t.faith) {
        return None;
    }
    let feast = Feast::ALL[farm::local_month(world) as usize];
    t.calendar.iter().any(|k| k.feast == feast).then_some(feast)
}

/// Someone of the active tribe may ask the gods about a deed. What they were told, and by whom.
fn ask(world: &mut World, id: SimId, deed: Deed) -> Option<(Omen, Reader)> {
    if !on(world) || world.tribe.faith == NO_FAITH || world.sim(id).faith == NO_FAITH {
        return None;
    }
    let faith = devotion(world, id);
    let asks = ASKS[deed as usize] * (UNBELIEVER + (1.0 - UNBELIEVER) * faith);
    if !world.omens_rng.gen_bool(asks.clamp(0.0, 1.0) as f64) {
        return None;
    }
    let tribe = world.tribe.id;
    let reader = match oracle_near(world, id) {
        Some(c) => Reader::Oracle(c),
        None if priest(world, id).is_some() => Reader::Priest,
        None => Reader::Own,
    };
    let t = &mut world.stats.omens;
    t.asked[deed as usize] += 1;
    t.read_by[reader.rank()] += 1;
    let first = t.asked.iter().sum::<u32>() == 1;
    // An answer given at a temple of their own makes it known.
    match reader {
        Reader::Oracle(c) => {
            known_for(world, c, tribe, 1.0);
            bring_gift(world, id, c);
        }
        Reader::Priest => {
            if let (Some(&i), Some(p)) = (temple_politics::temples(world).first(), priest(world, id)) {
                let (cell, seer) = (world.public_works.all[i].cell, devotion(world, p));
                known_for(world, cell, tribe, seer);
            }
        }
        Reader::Own => {}
    }
    let feast = feast_now(world);
    let lucky = if feast == Some(deed.feast()) { LUCKY } else { 0.0 };
    let unlucky = if feast == Some(Feast::Dead) { LUCKY } else { 0.0 };
    let bought = matches!(reader, Reader::Oracle(_)) && world.tribe.chief == Some(id) && buys(world, id, reader);
    let x: f32 = world.omens_rng.r#gen();
    let omen = match () {
        _ if bought => Omen::Good,
        _ if x < GOOD + lucky => Omen::Good,
        _ if x > 1.0 - BAD - unlucky => Omen::Bad,
        _ => Omen::Nothing,
    };
    // Unless a god that somebody plays has something to say to them.
    let omen = match crate::godhood::sign(world, tribe) {
        Some(good) => if good { Omen::Good } else { Omen::Bad },
        None => omen,
    };
    let t = &mut world.stats.omens;
    match omen {
        Omen::Good => t.good[deed as usize] += 1,
        Omen::Bad => t.bad[deed as usize] += 1,
        Omen::Nothing => {}
    }
    if first {
        let how = match reader {
            Reader::Oracle(_) => "went to an oracle".to_string(),
            Reader::Priest => "asked a priest to read the signs".to_string(),
            Reader::Own => "read the signs".to_string(),
        };
        let what = match deed {
            Deed::War => "before going to war",
            Deed::Move => "before moving camp",
            Deed::Sowing => "before the sowing",
            Deed::Succession => "on taking the seat",
        };
        let text = format!("{} of the {} {how} {what}, the first anyone did", person(id), people(tribe));
        world.chronicle(ChronicleKind::Tribe, 2, tribe, text);
    }
    Some((omen, reader))
}

/// Someone who went to an oracle brings the temple a gift.
fn bring_gift(world: &mut World, id: SimId, cell: usize) {
    let holder = household::owner(world, id);
    let gift = (GIFT * world.sim(holder).store).min(MOST_GIFT);
    if gift <= 0.0 {
        return;
    }
    let Some(w) = world.public_works.all.iter_mut().find(|w| w.kind == Kind::Temple && w.cell == cell && w.done.is_some()) else { return };
    w.food += gift;
    world.sim_mut(holder).store -= gift;
    if let Some(s) = world.omens.shrines.get_mut(&cell) {
        (s.gifts, s.given) = (s.gifts + 1, s.given + gift);
    }
    let t = &mut world.stats.omens;
    (t.gifts, t.given) = (t.gifts + 1, t.given + gift as f64);
}

/// A rich ruler who cares more for what they want than for the gods may pay the priests of an oracle for a good
/// answer. Whether they did. If it comes out, the oracle loses much of its name.
fn buys(world: &mut World, id: SimId, reader: Reader) -> bool {
    let Reader::Oracle(cell) = reader else { return false };
    let holder = household::owner(world, id);
    let grasping = world.sim(id).t(Trait::Ambition) / 100.0 * (1.0 - devotion(world, id));
    if world.sim(holder).store < MEANS * BRIBE || !world.omens_rng.gen_bool((BRIBES * grasping).clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.sim_mut(holder).store -= BRIBE;
    if let Some(w) = world.public_works.all.iter_mut().find(|w| w.kind == Kind::Temple && w.cell == cell && w.done.is_some()) {
        w.food += BRIBE;
    }
    world.stats.omens.bought += 1;
    let found = world.omens_rng.gen_bool(FOUND_OUT as f64);
    let now = world.omens.shrines.get(&cell).map(|s| renown(world, s));
    let month = world.month;
    if let (Some(s), Some(now)) = (world.omens.shrines.get_mut(&cell), now) {
        s.bought += 1;
        if found {
            (s.renown, s.last, s.found_out) = (now * SHAMED, month, s.found_out + 1);
        }
    }
    if found {
        world.stats.omens.found_out += 1;
        let owner = temple_at(world, cell).unwrap_or(world.tribe.id);
        let text = format!("It came out that {} of the {} had paid the priests of the oracle of the {} for the answer they wanted", person(id), people(world.tribe.id), people(owner));
        world.chronicle(ChronicleKind::Tribe, 2, owner, text);
    }
    true
}

/// Whether whoever decides heeds a bad omen read by `reader`.
fn heeds(world: &mut World, id: SimId, deed: Deed, reader: Reader) -> bool {
    let wants = world.sim(id).t(Trait::Ambition) / 100.0;
    let heed = HEED[deed as usize] * devotion(world, id) * (1.0 - 0.5 * wants) * AUTHORITY[reader.rank()];
    world.omens_rng.gen_bool(heed.clamp(0.0, 1.0) as f64)
}

// ---- Deeds ----

/// Someone of the active tribe, its chief or a captain, has settled on a war or a raid. Whether a bad omen calls it off; otherwise how much heart
/// those they lead go into it with is kept for the battle.
pub(crate) fn before_war(world: &mut World, leader: SimId) -> bool {
    let Some((omen, reader)) = ask(world, leader, Deed::War) else { return false };
    let devout = world.tribe.customs[FAITH].clamp(0.0, 1.0);
    let heart = match omen {
        Omen::Bad if heeds(world, leader, Deed::War, reader) => {
            world.stats.omens.heeded[Deed::War as usize] += 1;
            let tribe = world.tribe.id;
            crate::godhood::heeded(world, 1, || format!("{} called off a war of the {}, for the signs you sent", person(leader), people(tribe)));
            if matches!(reader, Reader::Oracle(_)) {
                let what = if world.tribe.chief == Some(leader) { "war" } else { "raid" };
                let text = format!("{} called off a {what} of the {}: the oracle had said no", person(leader), people(world.tribe.id));
                world.chronicle(ChronicleKind::War, 1, world.tribe.id, text);
            }
            return true;
        }
        Omen::Bad => {
            world.stats.omens.disheartened += 1;
            let tribe = world.tribe.id;
            crate::godhood::heeded(world, -1, || format!("{} led the {} to war against your signs", person(leader), people(tribe)));
            1.0 - DOUBT * devout
        }
        Omen::Good => {
            world.stats.omens.heartened += 1;
            let tribe = world.tribe.id;
            crate::godhood::heeded(world, 0, || format!("{} led the {} to war, sure that you were with them", person(leader), people(tribe)));
            1.0 + HEART * devout * AUTHORITY[reader.rank()]
        }
        Omen::Nothing => return false,
    };
    let month = world.month;
    world.omens.heart.retain(|_, (m, _)| *m == month);
    world.omens.heart.insert(leader, (month, heart));
    false
}

/// How much heart those someone leads go into a battle with this month, next to none at all.
pub(crate) fn heart(world: &World, leader: SimId) -> f32 {
    if !on(world) {
        return 1.0;
    }
    world.omens.heart.get(&leader).filter(|(m, _)| *m == world.month).map_or(1.0, |&(_, h)| h)
}

/// A camp of the active tribe, led by `head`, means to move. Whether a bad omen keeps it where it is this month.
pub(crate) fn stays(world: &mut World, head: SimId) -> bool {
    let Some((Omen::Bad, reader)) = ask(world, head, Deed::Move) else { return false };
    let stays = heeds(world, head, Deed::Move, reader);
    world.stats.omens.heeded[Deed::Move as usize] += stays as u32;
    stays
}

/// The active tribe would sow this month. Whether a bad omen read for its chief, or its most devout head if it
/// has none, makes it wait for the next.
pub(crate) fn waits_to_sow(world: &mut World) -> bool {
    if !on(world) {
        return false;
    }
    let farms = |id: &SimId| !world.sim(*id).fields.is_empty();
    if !world.tribe.members.iter().any(farms) {
        return false;
    }
    let chief = world.tribe.chief.filter(|&c| world.sim(c).alive && world.sim(c).is_adult());
    let devoutest = || {
        let heads = world.tribe.members.iter().copied().filter(|&id| farms(&id) && world.sim(id).alive && world.sim(id).is_adult());
        heads.max_by(|&a, &b| devotion(world, a).total_cmp(&devotion(world, b)).then(b.cmp(&a)))
    };
    let Some(who) = chief.or_else(devoutest) else { return false };
    let Some((Omen::Bad, reader)) = ask(world, who, Deed::Sowing) else { return false };
    let waits = heeds(world, who, Deed::Sowing, reader);
    world.stats.omens.heeded[Deed::Sowing as usize] += waits as u32;
    waits
}

/// Someone has taken the seat of the active tribe: the signs are read for them.
pub(crate) fn seated(world: &mut World, id: SimId) {
    let Some((omen, reader)) = ask(world, id, Deed::Succession) else { return };
    let by = match omen {
        Omen::Good => 1.0,
        Omen::Bad => -1.0,
        Omen::Nothing => return,
    };
    let weight = AUTHORITY[reader.rank()] * world.tribe.customs[FAITH].clamp(0.0, 1.0);
    let tribe = world.tribe.id;
    crate::godhood::heeded(world, by as i8, || format!("{} took the seat of the {} under {} signs from you", person(id), people(tribe), if by > 0.0 { "good" } else { "dark" }));
    crate::legitimacy::sign(world, by * SIGN * weight);
    world.sim_mut(id).prestige += by * SIGN_STANDING * weight;
    if matches!(reader, Reader::Oracle(_)) {
        let said = if by > 0.0 { "that the gods were with them" } else { "that the gods had turned their faces away" };
        let text = format!("When {} took the seat of the {}, the oracle said {said}", person(id), people(world.tribe.id));
        world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub asked: u32,
    pub bad: u32,
    pub heeded: u32,
    pub oracles: u32,
    pub given: f64,
}

pub(crate) const CSV_HEAD: &str = ",omens_read,bad_omens,plans_put_off,oracle_shrines,oracle_gifts";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{:.1}", self.asked, self.bad, self.heeded, self.oracles, self.given)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.omens;
    Year { asked: t.asked.iter().sum(), bad: t.bad.iter().sum(), heeded: t.heeded.iter().sum(), oracles: t.oracles, given: t.given }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.omens;
    let [war, moves, sowing, seats] = t.asked;
    let [oracle, priest, own] = t.read_by;
    let [w_off, m_off, s_off, _] = t.heeded;
    let [_, _, _, signs] = t.good;
    let [_, _, _, frowns] = t.bad;
    let standing = world.omens.shrines.iter().filter(|&(&c, s)| renown(world, s) >= ORACLE && temple_at(world, c).is_some()).count();
    let best = world.omens.shrines.values().map(|s| renown(world, s)).fold(0.0f32, f32::max);
    format!(
        "Omens: {} asked for (before {war} wars, {moves} moves, {sowing} sowings and at {seats} accessions), {oracle} read by oracles, {priest} by priests and {own} by whoever asked; {} good and {} bad; {w_off} wars called off, {m_off} moves and {s_off} sowings put off; {} wars gone into with more heart and {} with less; {signs} rulers given a good sign at their accession and {frowns} a bad one; answers given at {} temples, the best known of them now at {best:.2}; {} temples became oracles, {standing} known as such now, brought {} gifts of {:.0} food; {} answers bought, {} of them found out",
        t.asked.iter().sum::<u32>(),
        t.good.iter().sum::<u32>(),
        t.bad.iter().sum::<u32>(),
        t.heartened,
        t.disheartened,
        world.omens.shrines.len(),
        t.oracles,
        t.gifts,
        t.given,
        t.bought,
        t.found_out
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&c, s) in &world.omens.shrines {
        [c as u32, s.tribe, s.since, s.renown.to_bits(), s.last, s.answers, s.from_afar, s.gifts, s.given.to_bits(), s.bought, s.found_out, s.oracle as u32].into_iter().for_each(&mut mix);
    }
    for (&id, &(m, h)) in &world.omens.heart {
        [id, m, h.to_bits()].into_iter().for_each(&mut mix);
    }
    let draws = world.omens_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialists::Role;
    use crate::world::Config;

    /// One people of `n` grown-ups of middling traits, all of one faith and as devout as can be, in one camp, under
    /// `m[0]`, with a priest `m[5]`; omens on or off.
    fn people_of(n: u32, on: bool, seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, belief: true, omens: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.omens_rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        let (id, customs) = (w.tribe.id, w.tribe.customs);
        let god = crate::belief::found(&mut w, id, customs, None);
        for &p in &m {
            for t in Trait::ALL {
                w.sim_mut(p).traits.set(t, 50.0);
            }
            let s = w.sim_mut(p);
            (s.age, s.partner, s.camp, s.patron, s.store, s.faith) = (30 * 12, None, 0, None, 20.0, god);
            s.norms[FAITH] = 1.0;
        }
        w.tribe.faith = god;
        w.tribe.customs[FAITH] = 1.0;
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        w.sim_mut(m[5]).role = Some(Role::Priest);
        (w, m)
    }

    #[test]
    fn a_devout_leader_asks_before_a_war_and_may_call_it_off() {
        let (mut w, m) = people_of(8, true, 1);
        let called_off = (0..300).filter(|_| before_war(&mut w, m[0])).count() as u32;
        let t = w.stats.omens.clone();
        assert!(t.asked[Deed::War as usize] > 100, "{t:?}");
        assert_eq!(t.read_by, [0, t.asked[0], 0], "a priest read every one");
        assert!(called_off > 0 && called_off == t.heeded[0] && called_off <= t.bad[0], "{t:?}");
        assert!(t.good[0] > t.bad[0], "{t:?}");
    }

    #[test]
    fn a_good_omen_puts_heart_into_a_war_for_that_month() {
        let (mut w, m) = people_of(8, true, 2);
        for _ in 0..100 {
            if !before_war(&mut w, m[0]) && heart(&w, m[0]) > 1.0 {
                break;
            }
        }
        assert!(heart(&w, m[0]) > 1.0 && heart(&w, m[0]) <= 1.0 + HEART);
        assert_eq!(heart(&w, m[1]), 1.0, "it was not told to anybody else");
        w.month += 1;
        assert_eq!(heart(&w, m[0]), 1.0);
    }

    #[test]
    fn a_temple_known_for_its_answers_becomes_an_oracle_that_takes_gifts() {
        let (mut w, m) = people_of(8, true, 3);
        let tribe = w.tribe.id;
        let god = w.tribe.faith;
        let i = crate::publicworks::temple(&mut w, god, 0, m[1]);
        for _ in 0..3 {
            known_for(&mut w, 0, tribe, 1.0);
        }
        assert!(!w.omens.shrines[&0].oracle);
        for _ in 0..3 {
            known_for(&mut w, 0, tribe, 1.0);
        }
        assert!(w.omens.shrines[&0].oracle && w.stats.omens.oracles == 1);
        assert_eq!(oracle_near(&w, m[0]), Some(0));
        let before = w.sim(household::owner(&w, m[0])).store;
        for _ in 0..30 {
            before_war(&mut w, m[0]);
        }
        let t = w.stats.omens.clone();
        assert!(t.read_by[0] > 0 && t.read_by[1] == 0, "{t:?}");
        assert_eq!(t.gifts, t.read_by[0]);
        assert!(w.public_works.all[i].food > 0.0 && w.sim(household::owner(&w, m[0])).store < before);
        assert!((w.public_works.all[i].food as f64 - t.given).abs() < 1e-3);
        // Forgotten as the years go by.
        let now = renown(&w, &w.omens.shrines[&0]);
        w.month += 240;
        assert!(renown(&w, &w.omens.shrines[&0]) < 0.2 * now);
    }

    #[test]
    fn a_grasping_ruler_buys_good_answers_and_may_shame_the_oracle() {
        let (mut w, m) = people_of(8, true, 4);
        let tribe = w.tribe.id;
        let god = w.tribe.faith;
        crate::publicworks::temple(&mut w, god, 0, m[1]);
        for _ in 0..20 {
            known_for(&mut w, 0, tribe, 1.0);
        }
        let s = w.sim_mut(m[0]);
        s.traits.set(Trait::Ambition, 100.0);
        (s.store, s.norms[FAITH]) = (1000.0, 0.2);
        for _ in 0..300 {
            before_war(&mut w, m[0]);
        }
        let t = w.stats.omens.clone();
        assert!(t.bought > 0 && t.found_out > 0 && t.found_out <= t.bought, "{t:?}");
        assert!(t.good[0] >= t.bought);
        assert_eq!(w.omens.shrines[&0].found_out, t.found_out);
        assert!(w.chronicle.iter().any(|e| e.text.contains("paid the priests of the oracle")));
    }

    #[test]
    fn a_bad_omen_makes_the_sowing_wait_and_a_sign_marks_a_new_ruler() {
        let (mut w, m) = people_of(8, true, 5);
        w.sim_mut(m[2]).fields.push(farm::Field { cell: 0, plots: 1, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() });
        let waited = (0..300).filter(|_| waits_to_sow(&mut w)).count() as u32;
        let t = w.stats.omens.clone();
        assert!(waited > 0 && waited == t.heeded[Deed::Sowing as usize], "{t:?}");
        let before = w.sim(m[0]).prestige;
        for _ in 0..50 {
            seated(&mut w, m[0]);
        }
        let t = w.stats.omens.clone();
        assert!(t.good[Deed::Succession as usize] > 0 && t.bad[Deed::Succession as usize] > 0, "{t:?}");
        let by = (t.good[3] as f32 - t.bad[3] as f32) * SIGN_STANDING * AUTHORITY[1];
        assert!((w.sim(m[0]).prestige - before - by).abs() < 1e-3);
    }

    #[test]
    fn switched_off_nobody_asks_and_nothing_is_drawn() {
        let (mut w, m) = people_of(8, false, 6);
        w.sim_mut(m[2]).fields.push(farm::Field { cell: 0, plots: 1, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() });
        for _ in 0..100 {
            assert!(!before_war(&mut w, m[0]) && !stays(&mut w, m[1]) && !waits_to_sow(&mut w));
            seated(&mut w, m[0]);
        }
        assert_eq!(heart(&w, m[0]), 1.0);
        assert_eq!(w.omens_rng.get_word_pos(), 0);
        assert_eq!(w.stats.omens, Tally::default());
        assert!(w.omens.shrines.is_empty());
    }
}
