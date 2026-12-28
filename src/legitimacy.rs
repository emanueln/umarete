//! The right to rule: how far a people holds that whoever sits in the seat ought to.
//!
//! **Held, not had.** Every ruler starts with what the way they came to the seat gives them. The
//! child of a ruler the people took to begins with much of what the parent had; someone the custom
//! chose, with a fair share; whoever followed one who was dead or gone, with less; and whoever took
//! the seat from someone living, with hardly any. From then on it goes the way the years go.
//!
//! **What makes it grow.** Time on the seat, and a line that has held it for generations. Where
//! people believe, what the priests say counts most: a ruler they have declared chosen by the gods,
//! or come down from them, one they have blessed, and a people with temples standing. Rites at the
//! temple and gifts to it help, the more so among the devout.
//!
//! **What wears it away.** Hunger, land lost to a neighbour, a broken oath, and a temple that has been
//! taxed or has put the ruler out. It falls faster than it grows.
//!
//! **The priests make it.** A ruler who is little thought of may court them: bring the temple a gift
//! and ask to be declared chosen. Worldly priests are swayed by the gift, devout ones by the ruler's
//! own faith. A usurper with the temple behind them can come to be accepted within a generation. The
//! priests may take their word back: when they put a ruler out, they say the gods have turned away,
//! and may name someone with a claim in the ruler's place.
//!
//! **Scribes and poets help.** Where annals have been kept for a generation and there is a scribe,
//! or where the ruler keeps a poet, a ruler of no line may be written or sung into an older one, that
//! of somebody who ruled long before, and their children inherit it.
//!
//! **What it does.** The less a ruler's right is held, the more often the ambitious try for the seat,
//! the fewer it takes to turn them out, the more people side against them when it comes to blows and
//! the less their kin are wanted when they die. None of it decides anything by itself.
//!
//! Rolls are on `World::legitimacy_rng`. `--no-legitimacy` turns it off.

use crate::bards;
use crate::belief;
use crate::culture;
use crate::genes::Trait;
use crate::household;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::specialists::Role;
use crate::statecraft::Regime;
use crate::temple_politics;
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::BTreeSet;

/// What a ruler starts with: the child or close kin of the last, besides a share of what the last
/// had; one the custom chose; one who followed someone dead or gone; and one who took the seat from
/// someone living.
const BY_BLOOD: f32 = 0.2;
const INHERITS: f32 = 0.6;
const CHOSEN: f32 = 0.45;
const FOLLOWED: f32 = 0.35;
const TOOK: f32 = 0.12;
/// Where it settles for a ruler with nothing for or against them; what twenty years on the seat
/// add, and four generations of one line; what the priests' word, their blessing and three temples
/// add among people as devout as can be; what it costs to be put out of the temple, and to have taxed
/// it; the share of grown people who go short in any lean month, and what it costs when everyone does.
const BASE: f32 = 0.45;
const YEARS: f32 = 0.15;
const LONG: f32 = 20.0;
const LINE: f32 = 0.2;
const GENERATIONS: f32 = 4.0;
const HALLOWED: f32 = 0.2;
const BLESSED: f32 = 0.1;
const TEMPLES: f32 = 0.05;
const BANNED: f32 = 0.35;
const TAXED: f32 = 0.1;
const LEAN: f32 = 0.1;
const HUNGER: f32 = 0.45;
/// The share of the way it goes each month, up and down.
const GROWS: f32 = 1.0 / 60.0;
const WANES: f32 = 1.0 / 24.0;
/// What land lost to a neighbour takes off, what land won adds, and what a broken oath takes off.
const DEFEAT: f32 = 0.05;
const VICTORY: f32 = 0.02;
const FORSWORN: f32 = 0.06;

/// Monthly chance that a ruler as little thought of and as ambitious as can be courts the priests,
/// years before they try again, the share of what they can spare they bring and the most; how far the
/// priests would go along at best, and what their word adds at once.
const COURTS: f64 = 1.0 / 12.0;
const AGAIN: u32 = 5 * 12;
const GIFT: f32 = 0.3;
const OFFERING: f32 = 6.0;
const YES: f32 = 0.7;
const PROCLAIMED: f32 = 0.1;
/// Monthly chance that a ruler as little thought of and as devout as can be holds a rite at the
/// temple, what it costs, and what it adds among people as devout as can be.
const RITES: f64 = 1.0 / 12.0;
const RITE: f32 = 1.5;
const RITE_GAIN: f32 = 0.03;
/// Monthly chance that a ruler of no line is written or sung into an older one, the years since the
/// one they are written into ruled, and the generations it gives them.
const FORGES: f64 = 1.0 / 120.0;
const OLD: u32 = 30 * 12;
const CLAIMED: u16 = 3;
/// Held above which nobody bothers with any of that.
const CONTENT: f32 = 0.6;

/// How much more often anyone tries for the seat, for each part of a right held less than half, and
/// how many more it takes to turn a ruler out for each part held more; how much more people lean to
/// a ruler held in full right in a war for the seat, how much more those who believe lean to someone
/// the priests have named, and how much readier such a one is to come for it; how much more people
/// want the kin of a dead ruler held in full right.
const DOUBT: f64 = 0.8;
const TURN: f32 = 0.12;
const SIDE: f32 = 0.2;
const PRETENDER: f32 = 0.15;
const BOLD: f64 = 1.5;
const BLOOD: f32 = 0.3;

/// How a people holds the right of its ruler.
#[derive(Clone, Debug, PartialEq)]
pub struct Right {
    pub ruler: SimId,
    /// How far the right is held, 0 to 1.
    pub held: f32,
    pub since: u32,
    /// The priests have declared the ruler chosen by the gods.
    pub hallowed: bool,
    /// Generations of an older line that annals or songs give the ruler.
    pub claimed: u16,
    /// When the ruler last courted the priests.
    pub courted: Option<u32>,
    /// Whom the priests have named in the ruler's place.
    pub pretender: Option<SimId>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Rulers seated by blood, chosen by custom, after someone dead or gone, and who took the seat.
    pub seated: [u32; 4],
    /// Rulers who courted the priests, those declared chosen, and those who had the word taken back,
    /// with someone named in their place.
    pub courted: u32,
    pub proclaimed: u32,
    pub withdrawn: u32,
    pub pretenders: u32,
    pub rites: u32,
    pub offered: f64,
    /// Rulers written or sung into an older line.
    pub forged: u32,
    pub defeats: u32,
    pub victories: u32,
    pub oaths: u32,
    /// Ruler-months in which more than a quarter went hungry.
    pub hungry: u32,
    /// Rulers who lost the seat to someone living, and to death, and what they held when they did.
    pub ousted: u32,
    pub ousted_held: f64,
    pub died: u32,
    pub died_held: f64,
}

pub fn on(world: &World) -> bool {
    world.cfg.legitimacy && world.cfg.statecraft
}

/// How the active tribe holds the right of its ruler, if it has one.
fn right(world: &World) -> Option<&Right> {
    let chief = world.tribe.chief?;
    world.rights.get(&world.tribe.id).filter(|r| r.ruler == chief)
}

/// How far the active tribe holds the right of its ruler.
pub(crate) fn held(world: &World) -> Option<f32> {
    if on(world) { right(world).map(|r| r.held) } else { None }
}

/// How much more often anyone tries for the seat of the active tribe.
pub(crate) fn doubt(world: &World) -> f64 {
    held(world).map_or(1.0, |h| 1.0 + DOUBT * (0.5 - h as f64))
}

/// The share of grown people who have to be against the ruler of the active tribe to turn them out.
pub(crate) fn most(world: &World, usual: f32) -> f32 {
    held(world).map_or(usual, |h| usual + TURN * (h - 0.5))
}

/// How much more someone leans to `rival` against `ruler` in a war for the seat of the active tribe.
pub(crate) fn lean(world: &World, s: &Sim, ruler: SimId, rival: SimId) -> f32 {
    let Some(r) = right(world).filter(|r| on(world) && r.ruler == ruler) else { return 0.0 };
    let named = if r.pretender == Some(rival) { PRETENDER * s.norms[culture::FAITH] } else { 0.0 };
    SIDE * (0.5 - r.held) + named
}

/// How much readier someone with a claim to the seat of the active tribe is to come for it.
pub(crate) fn bold(world: &World, who: SimId) -> f64 {
    if right(world).is_some_and(|r| on(world) && r.pretender == Some(who)) { BOLD } else { 1.0 }
}

/// How much more the leaders of the active tribe want `c` to follow `last`, who is dead: kin of a
/// ruler held in full right more, of one held in none less.
pub(crate) fn blood(world: &World, last: Option<SimId>, c: SimId) -> f32 {
    let Some(last) = last.filter(|&l| on(world) && l != c) else { return 0.0 };
    let Some(r) = world.rights.get(&world.tribe.id).filter(|r| r.ruler == last) else { return 0.0 };
    if social::close_kin(world.sim(c), world.sim(last)) { BLOOD * (r.held - 0.5) } else { 0.0 }
}

/// Someone has the seat of the active tribe after `before`.
pub(crate) fn seated(world: &mut World, id: SimId, before: Option<SimId>) {
    if !on(world) {
        return;
    }
    let tribe = world.tribe.id;
    let last = world.rights.remove(&tribe).filter(|r| Some(r.ruler) == before && r.ruler != id);
    let kin = before.is_some_and(|b| b != id && social::close_kin(world.sim(id), world.sim(b)));
    let alive = before.is_some_and(|b| b != id && world.sim(b).alive);
    let (held, kind) = match &last {
        Some(r) if kin => (BY_BLOOD + INHERITS * r.held, 0),
        _ if world.tribe.state.chosen => (CHOSEN, 1),
        _ if alive => (TOOK, 3),
        _ => (FOLLOWED, 2),
    };
    if let Some(r) = &last {
        let t = &mut world.stats.legitimacy;
        if alive {
            (t.ousted, t.ousted_held) = (t.ousted + 1, t.ousted_held + r.held as f64);
        } else {
            (t.died, t.died_held) = (t.died + 1, t.died_held + r.held as f64);
        }
    }
    world.stats.legitimacy.seated[kind] += 1;
    // A line keeps what was written of it, and the gods' favour, as long as the priests do not take it back.
    let (hallowed, claimed) = match &last {
        Some(r) if kin => (r.hallowed, r.claimed),
        _ => (false, 0),
    };
    let hallowed = hallowed || world.tribe.state.regime == Regime::Temple;
    world.rights.insert(tribe, Right { ruler: id, held, since: world.month, hallowed, claimed, courted: None, pretender: None });
}

/// The gods gave a sign for the ruler of the active tribe, good or bad: how far their right is held moves by `by`
/// (see `omens`).
pub(crate) fn sign(world: &mut World, by: f32) {
    if !on(world) {
        return;
    }
    let chief = world.tribe.chief;
    if let Some(r) = world.rights.get_mut(&world.tribe.id).filter(|r| Some(r.ruler) == chief) {
        r.held = (r.held + by).clamp(0.0, 1.0);
    }
}

/// Where there is no chiefdom there is no seat to hold a right to.
pub(crate) fn lapse(world: &mut World) {
    if on(world) {
        world.rights.remove(&world.tribe.id);
    }
}

/// Tribe `loser` has lost land to `winner`. All tribes are in their places.
pub(crate) fn lost(world: &mut World, winner: usize, loser: usize) {
    if !on(world) {
        return;
    }
    for (t, by) in [(loser, -DEFEAT), (winner, VICTORY)] {
        let Some(tribe) = world.tribes.get(t) else { continue };
        let (id, chief) = (tribe.id, tribe.chief);
        if let Some(r) = world.rights.get_mut(&id).filter(|r| Some(r.ruler) == chief) {
            r.held = (r.held + by).clamp(0.0, 1.0);
            if by < 0.0 {
                world.stats.legitimacy.defeats += 1;
            } else {
                world.stats.legitimacy.victories += 1;
            }
        }
    }
}

/// The people with this id broke its word.
pub(crate) fn forsworn(world: &mut World, tribe: u32) {
    if !on(world) {
        return;
    }
    let chief = world.tribe_index(tribe).and_then(|t| world.tribes[t].chief).or(world.tribe.chief.filter(|_| world.tribe.id == tribe));
    if let Some(r) = world.rights.get_mut(&tribe).filter(|r| Some(r.ruler) == chief) {
        r.held = (r.held - FORSWORN).max(0.0);
        world.stats.legitimacy.oaths += 1;
    }
}

/// Once a month in the active tribe, which has `chief`, after the temple has had its month.
pub(crate) fn month(world: &mut World, chief: SimId) {
    if !on(world) {
        return;
    }
    if world.month.is_multiple_of(12) {
        let live: BTreeSet<u32> = world.tribes.iter().map(|t| t.id).chain([world.tribe.id]).collect();
        world.rights.retain(|t, _| live.contains(t));
    }
    if right(world).is_none() {
        seated(world, chief, None);
    }
    let hungry = hungry(world);
    if hungry > 0.25 {
        world.stats.legitimacy.hungry += 1;
    }
    let aim = aim(world, hungry);
    let tribe = world.tribe.id;
    if let Some(r) = world.rights.get_mut(&tribe) {
        let rate = if aim > r.held { GROWS } else { WANES };
        r.held += (aim - r.held) * rate;
    }
    if world.cfg.belief {
        turned_away(world, chief);
        if !crate::living::is(world, chief) {
            court(world, chief);
            rite(world, chief);
        }
    }
    if !crate::living::is(world, chief) { forge(world, chief); }
}

/// The share of grown people of the active tribe who are going short.
fn hungry(world: &World) -> f32 {
    let (mut n, mut short) = (0, 0);
    for &id in world.tribe.members.iter() {
        let s = world.sim(id);
        if s.alive && s.is_adult() {
            n += 1;
            short += (s.starvation > 0.0) as u32;
        }
    }
    short as f32 / n.max(1) as f32
}

/// Where the right of the ruler of the active tribe settles, as things are.
fn aim(world: &World, hungry: f32) -> f32 {
    let Some(r) = right(world) else { return BASE };
    let devotion = world.tribe.customs[culture::FAITH];
    let years = (world.month - r.since) as f32 / 12.0;
    let line = (world.tribe.state.line + r.claimed) as f32;
    let clergy = &world.tribe.clergy;
    let blessed = clergy.blessed == Some(r.ruler);
    let banned = clergy.banned.is_some_and(|b| b.0 == r.ruler);
    let temples = if world.cfg.belief { temple_politics::temples(world).len() } else { 0 };
    let for_it = HALLOWED * r.hallowed as u8 as f32 + BLESSED * blessed as u8 as f32 + TEMPLES * (temples.min(3) as f32 / 3.0);
    let against = BANNED * banned as u8 as f32 + TAXED * clergy.taxed as u8 as f32;
    let aim = BASE + YEARS * (years / LONG).min(1.0) + LINE * (line / GENERATIONS).min(1.0) + devotion * (for_it - against) - HUNGER * (hungry - LEAN).max(0.0);
    aim.clamp(0.05, 0.95)
}

/// Priests who put the ruler out say that the gods have turned away, and may name someone with a
/// claim in the ruler's place.
fn turned_away(world: &mut World, chief: SimId) {
    let tribe = world.tribe.id;
    let banned = world.tribe.clergy.banned.is_some_and(|b| b.0 == chief);
    let Some(r) = world.rights.get(&tribe) else { return };
    if !banned {
        if r.pretender.is_some() {
            world.rights.get_mut(&tribe).expect("just read").pretender = None;
        }
        return;
    }
    if !r.hallowed && r.pretender.is_some() {
        return;
    }
    let was = r.hallowed;
    let ready = |id: SimId| { let s = world.sim(id); s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribe.members.contains(&id) };
    let named = world.claimants.iter().filter(|c| c.to == tribe && c.who != chief && ready(c.who)).max_by(|a, b| a.weight.total_cmp(&b.weight).then(b.who.cmp(&a.who))).map(|c| c.who);
    // The ban itself has been told already; there is more to say only of a word taken back or a name given.
    if !was && named.is_none() {
        return;
    }
    let r = world.rights.get_mut(&tribe).expect("just read");
    r.hallowed = false;
    if r.pretender.is_none() {
        r.pretender = named;
    }
    let (who, them) = (person(chief), people(tribe));
    let text = match named.filter(|_| r.pretender == named) {
        Some(p) => {
            world.stats.legitimacy.pretenders += 1;
            format!("The priests of the {them} said that the gods had turned their faces from {who}, and that {} should rule in their place", person(p))
        }
        None => format!("The priests of the {them} said that the gods had turned their faces from {who}"),
    };
    if was {
        world.stats.legitimacy.withdrawn += 1;
    }
    world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
}

/// What the ruler of the active tribe can spare, after keeping by what they need.
fn spare(world: &World, chief: SimId) -> f32 {
    let holder = household::owner(world, chief);
    (world.sim(holder).store - temple_politics::keeps(world, holder)).max(0.0)
}

/// A ruler little thought of may bring the priests a gift and ask to be declared chosen.
fn court(world: &mut World, chief: SimId) {
    let tribe = world.tribe.id;
    let Some(r) = world.rights.get(&tribe) else { return };
    let clergy = &world.tribe.clergy;
    let lately = r.courted.is_some_and(|m| world.month < m + AGAIN);
    if r.hallowed || lately || r.held >= CONTENT || clergy.taxed || clergy.banned.is_some() || world.tribe.state.regime == Regime::Temple {
        return;
    }
    let priests = temple_politics::priests(world);
    if priests.is_empty() || priests.contains(&chief) {
        return;
    }
    let need = 1.0 - r.held / CONTENT;
    let c = world.sim(chief);
    let (ambition, faith) = (c.t(Trait::Ambition) / 100.0, c.norms[culture::FAITH]);
    if !world.legitimacy_rng.gen_bool((COURTS * (need * (0.3 + 0.7 * ambition)) as f64).clamp(0.0, 1.0)) {
        return;
    }
    let gift = (GIFT * spare(world, chief)).min(OFFERING);
    if gift <= 0.0 {
        return;
    }
    temple_politics::offer(world, chief, &priests, gift, 0.0);
    world.rights.get_mut(&tribe).expect("just read").courted = Some(world.month);
    let t = &mut world.stats.legitimacy;
    (t.courted, t.offered) = (t.courted + 1, t.offered + gift as f64);
    // Worldly priests are swayed by the gift, devout ones by the ruler's own faith.
    let calling = priests.iter().map(|&p| belief::calling(world.sim(p))).sum::<f32>() / priests.len() as f32;
    let yes = YES * ((1.0 - calling) * (gift / OFFERING) + calling * faith);
    if !world.legitimacy_rng.gen_bool(yes.clamp(0.0, 1.0) as f64) {
        return;
    }
    let r = world.rights.get_mut(&tribe).expect("just read");
    r.hallowed = true;
    r.held = (r.held + PROCLAIMED).min(1.0);
    let line = world.tribe.state.line + r.claimed;
    world.stats.legitimacy.proclaimed += 1;
    let (who, them) = (person(chief), people(tribe));
    let text = if line >= CLAIMED {
        format!("The priests of the {them} declared that the line of {who} came down from the gods")
    } else if world.stats.legitimacy.proclaimed == 1 {
        format!("{who} brought the priests of the {them} {gift:.0} months of food, and they declared that the gods had chosen {who} to rule")
    } else {
        format!("The priests of the {them} declared that {who} ruled by the will of the gods")
    };
    let first = world.stats.legitimacy.proclaimed == 1;
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, tribe, text);
}

/// A ruler holds a rite at the temple, the likelier the less they are thought of and the more devout.
fn rite(world: &mut World, chief: SimId) {
    let tribe = world.tribe.id;
    let Some(r) = world.rights.get(&tribe) else { return };
    if world.tribe.clergy.banned.is_some() || r.held >= CONTENT || world.tribe.state.regime == Regime::Temple {
        return;
    }
    let faith = world.sim(chief).norms[culture::FAITH];
    let want = (1.0 - r.held / CONTENT) * (0.3 + 0.7 * faith);
    if !world.legitimacy_rng.gen_bool((RITES * want as f64).clamp(0.0, 1.0)) {
        return;
    }
    let priests = temple_politics::priests(world);
    let cost = RITE.min(spare(world, chief));
    if priests.is_empty() || priests.contains(&chief) || temple_politics::temples(world).is_empty() || cost < RITE / 2.0 {
        return;
    }
    temple_politics::offer(world, chief, &priests, cost, 0.0);
    let gain = RITE_GAIN * world.tribe.customs[culture::FAITH];
    let r = world.rights.get_mut(&tribe).expect("just read");
    r.held = (r.held + gain).min(1.0);
    let t = &mut world.stats.legitimacy;
    (t.rites, t.offered) = (t.rites + 1, t.offered + cost as f64);
    if t.rites == 1 {
        world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} held a great rite at the temple of the {}, and gave it {cost:.0} months of food", person(chief), people(tribe)));
    }
}

/// Where annals are kept and there is a scribe, or where the ruler keeps a poet, a ruler of no line
/// may be written or sung into an older one.
fn forge(world: &mut World, chief: SimId) {
    let tribe = world.tribe.id;
    let Some(r) = world.rights.get(&tribe) else { return };
    if world.tribe.state.line > 0 || r.claimed > 0 || r.held >= CONTENT {
        return;
    }
    let scribe = || {
        let reads = |&&id: &&SimId| { let s = world.sim(id); s.alive && s.is_adult() && s.role == Some(Role::Scribe) && writing::literate(s) };
        crate::letters::annals_kept(world).then(|| world.tribe.members.iter().find(reads).copied()).flatten()
    };
    let poet = bards::court_poet(world, chief);
    let Some((by, writes)) = scribe().map(|s| (s, true)).or(poet.map(|p| (p, false))) else { return };
    if !world.legitimacy_rng.gen_bool(FORGES * (1.0 - r.held / CONTENT) as f64) {
        return;
    }
    let kin = |id: SimId| id == chief || social::close_kin(world.sim(id), world.sim(chief));
    let old = world.reigns.iter().find(|x| x.0 == tribe && x.1 != chief && world.month >= x.2 + OLD && !world.sim(x.1).alive && !kin(x.1)).map(|x| (x.1, x.2));
    let Some((forebear, from)) = old else { return };
    world.rights.get_mut(&tribe).expect("just read").claimed = CLAIMED;
    world.stats.legitimacy.forged += 1;
    let (who, them, ago) = (person(chief), people(tribe), (world.month - from) / 12);
    let text = if writes {
        format!("{} wrote in the annals of the {them} that {who} came of the line of {}, who had ruled them {ago} years before", person(by), person(forebear))
    } else {
        format!("{}, poet at the court of {who}, sang that {who} came of the blood of {}, who had ruled the {them} {ago} years before", person(by), person(forebear))
    };
    let first = world.stats.legitimacy.forged == 1;
    world.chronicle(ChronicleKind::Leadership, if first { 2 } else { 1 }, tribe, text);
}

// ---- Reports ----

/// Rulers of every people now, and how far their right is held.
fn now(world: &World) -> Vec<(u32, f32, bool)> {
    let tribes = world.tribes.iter().chain(std::iter::once(&*world.tribe));
    tribes.filter(|t| t.outcast.is_none()).filter_map(|t| world.rights.get(&t.id).filter(|r| t.chief == Some(r.ruler)).map(|r| (t.id, r.held, r.hallowed))).collect()
}

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub rulers: u32,
    pub mean: f64,
    pub low: u32,
    pub hallowed: u32,
    pub proclaimed: u32,
    pub withdrawn: u32,
    pub forged: u32,
    pub rites: u32,
}

pub(crate) const CSV_HEAD: &str = ",right_rulers,right_held_mean,right_held_low,right_hallowed,right_proclaimed,right_withdrawn,right_forged,right_rites";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{:.3},{},{},{},{},{},{}", self.rulers, self.mean, self.low, self.hallowed, self.proclaimed, self.withdrawn, self.forged, self.rites)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let now = now(world);
    let t = &world.stats.legitimacy;
    Year {
        rulers: now.len() as u32,
        mean: now.iter().map(|x| x.1 as f64).sum::<f64>() / now.len().max(1) as f64,
        low: now.iter().filter(|x| x.1 < 0.3).count() as u32,
        hallowed: now.iter().filter(|x| x.2).count() as u32,
        proclaimed: t.proclaimed,
        withdrawn: t.withdrawn,
        forged: t.forged,
        rites: t.rites,
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.legitimacy;
    let now = now(world);
    let mean = now.iter().map(|x| x.1).sum::<f32>() / now.len().max(1) as f32;
    let avg = |sum: f64, n: u32| sum / n.max(1) as f64;
    format!(
        "Right to rule: {} rulers seated by blood, {} chosen by custom, {} after someone dead or gone and {} who took the seat; {} courted the priests with {:.0} food all told, {} were declared chosen by the gods, {} had that word taken back and {} saw someone named in their place; {} rites held; {} written or sung into an older line; {} defeats, {} broken oaths and {} hungry ruler-months told against them. Rulers turned out by someone living held {:.2} on average, against {:.2} for those who died in the seat; {} rulers now, holding {:.2} on average, {} of them hallowed",
        t.seated[0], t.seated[1], t.seated[2], t.seated[3], t.courted, t.offered, t.proclaimed, t.withdrawn, t.pretenders, t.rites, t.forged, t.defeats, t.oaths, t.hungry,
        avg(t.ousted_held, t.ousted), avg(t.died_held, t.died), now.len(), mean, now.iter().filter(|x| x.2).count()
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) {
        return String::new();
    }
    let now = now(world);
    if now.is_empty() {
        return String::new();
    }
    let mean = now.iter().map(|x| x.1).sum::<f32>() / now.len() as f32;
    format!("Right to rule. {} rulers, holding {:.2} on average; {} declared chosen by the gods.", now.len(), mean, now.iter().filter(|x| x.2).count())
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&t, r) in &world.rights {
        [t, r.ruler, r.held.to_bits(), r.since, r.hallowed as u32, r.claimed as u32, r.courted.unwrap_or(u32::MAX), r.pretender.unwrap_or(u32::MAX)].into_iter().for_each(&mut mix);
    }
    let draws = world.legitimacy_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    /// One devout people under a chief, with two priests and a full store.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { statecraft: true, belief: true, specialists: true, hierarchy: true, legitimacy: true, founding_tribes: 1, starting_population: 40, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        w.legitimacy_rng = rand::SeedableRng::seed_from_u64(seed);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.partner, s.wives, s.faith, s.store, s.coin, s.mother, s.father) = (ages::ADULT + 80, None, Vec::new(), 1, 10.0, 0.0, None, None);
            s.children.clear();
            s.norms[culture::FAITH] = 0.8;
            for x in Trait::ALL {
                s.traits.set(x, 50.0);
            }
        }
        w.tribes[0].faith = 1;
        w.tribes[0].customs[culture::FAITH] = 0.9;
        w.tribes[0].chiefdom = true;
        for &p in &m[1..3] {
            w.sim_mut(p).role = Some(Role::Priest);
        }
        w.activate(0);
        (w, m)
    }

    fn seat(w: &mut World, id: SimId) {
        crate::politics::end_reign(w);
        crate::politics::install_chief(w, id);
    }

    #[test]
    fn whoever_is_played_does_not_buy_a_blessing() {
        let (mut w, m) = world(1);
        seat(&mut w, m[0]);
        seat(&mut w, m[5]);
        crate::living::play_here(&mut w, m[5]);
        for _ in 0..240 {
            w.month += 1;
            w.rights.get_mut(&w.tribe.id).unwrap().held = TOOK;
            month(&mut w, m[5]);
        }
        assert_eq!(w.stats.legitimacy.courted, 0);
    }

    #[test]
    fn the_way_to_the_seat_sets_where_a_right_begins() {
        let (mut w, m) = world(1);
        seat(&mut w, m[0]);
        assert_eq!(w.rights[&w.tribe.id].held, FOLLOWED);
        // Whoever takes it from someone living has hardly any.
        seat(&mut w, m[5]);
        assert_eq!(w.rights[&w.tribe.id].held, TOOK);
        assert_eq!(w.stats.legitimacy.ousted, 1);
        // A child of a ruler well thought of starts with much of it.
        w.rights.get_mut(&w.tribe.id).unwrap().held = 0.9;
        (w.sim_mut(m[6]).mother, w.sim_mut(m[5]).children) = (Some(m[5]), vec![m[6]]);
        w.sim_mut(m[5]).alive = false;
        seat(&mut w, m[6]);
        assert!((w.rights[&w.tribe.id].held - (BY_BLOOD + INHERITS * 0.9)).abs() < 1e-6);
        assert_eq!(w.stats.legitimacy.seated, [1, 0, 1, 1]);
    }

    #[test]
    fn it_grows_with_years_and_the_gods_and_falls_with_hunger() {
        let (mut w, m) = world(2);
        seat(&mut w, m[0]);
        w.rights.get_mut(&w.tribe.id).unwrap().hallowed = true;
        for _ in 0..240 {
            w.month += 1;
            month(&mut w, m[0]);
        }
        let high = w.rights[&w.tribe.id].held;
        assert!(high > 0.55, "{high}");
        for &id in &m {
            w.sim_mut(id).starvation = 0.5;
        }
        for _ in 0..36 {
            w.month += 1;
            month(&mut w, m[0]);
        }
        assert!(w.rights[&w.tribe.id].held < high - 0.15, "{}", w.rights[&w.tribe.id].held);
        assert!(w.stats.legitimacy.hungry >= 36);
    }

    #[test]
    fn worldly_priests_declare_a_usurper_chosen_for_a_gift() {
        let (mut proclaimed, mut courted) = (0, 0);
        for seed in 0..20 {
            let (mut w, m) = world(seed);
            seat(&mut w, m[0]);
            seat(&mut w, m[5]);
            for &p in &m[1..3] {
                w.sim_mut(p).norms[culture::FAITH] = 0.0;
            }
            // A usurper nobody takes to.
            for _ in 0..240 {
                w.month += 1;
                if !w.rights[&w.tribe.id].hallowed {
                    w.rights.get_mut(&w.tribe.id).unwrap().held = TOOK;
                }
                month(&mut w, m[5]);
            }
            proclaimed += w.rights[&w.tribe.id].hallowed as u32;
            courted += w.stats.legitimacy.courted;
        }
        assert!(proclaimed >= 10 && courted >= 20, "{proclaimed} {courted}");
    }

    #[test]
    fn the_priests_take_their_word_back_and_name_a_claimant() {
        let (mut w, m) = world(3);
        seat(&mut w, m[0]);
        w.rights.get_mut(&w.tribe.id).unwrap().hallowed = true;
        let tribe = w.tribe.id;
        w.claimants.push(crate::civil::Claimant { who: m[7], to: tribe, since: 0, weight: 1.0, was: Regime::Chiefs });
        w.tribe.clergy.banned = Some((m[0], 0));
        w.month += 1;
        month(&mut w, m[0]);
        let r = &w.rights[&tribe];
        assert!(!r.hallowed && r.pretender == Some(m[7]));
        assert_eq!((w.stats.legitimacy.withdrawn, w.stats.legitimacy.pretenders), (1, 1));
        let s = w.sim(m[9]).clone();
        assert!(lean(&w, &s, m[0], m[7]) > lean(&w, &s, m[0], m[8]));
        assert_eq!(bold(&w, m[7]), BOLD);
    }

    #[test]
    fn the_priests_say_it_once_when_they_have_nobody_to_name() {
        let (mut w, m) = world(3);
        seat(&mut w, m[0]);
        w.rights.get_mut(&w.tribe.id).unwrap().hallowed = true;
        w.tribe.clergy.banned = Some((m[0], 0));
        for _ in 0..24 {
            w.month += 1;
            month(&mut w, m[0]);
        }
        assert_eq!(w.chronicle.iter().filter(|e| e.text.contains("turned their faces")).count(), 1);
        assert_eq!(w.stats.legitimacy.withdrawn, 1);
    }

    #[test]
    fn a_ruler_little_thought_of_is_tried_more_often() {
        let (mut w, m) = world(4);
        seat(&mut w, m[0]);
        w.rights.get_mut(&w.tribe.id).unwrap().held = 0.1;
        let low = doubt(&w);
        w.rights.get_mut(&w.tribe.id).unwrap().held = 0.9;
        assert!(low > 1.2 && doubt(&w) < 0.8);
        assert!(most(&w, 0.5) > 0.5);
        w.cfg.legitimacy = false;
        assert_eq!((doubt(&w), most(&w, 0.5)), (1.0, 0.5));
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = world(1);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
