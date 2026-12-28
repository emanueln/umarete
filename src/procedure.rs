//! Procedure: how a case is decided, by oaths before the gods, oath-helpers, ordeals and witnesses,
//! and the altar where the accused may find sanctuary.
//!
//! Before, a judge weighed what there was to show and who was close to whom, and rolled the
//! verdict. With procedure, a case heard by anybody but the victim goes the way its people's custom
//! says such things go:
//!
//! - **Witnesses.** Where someone saw it, or caught them at it, what they say counts for more the
//!   more the people goes by what was seen, and more again under a written law. Where rank counts,
//!   a ruler's or a noble's word weighs more than a commoner's, and a slave's hardly at all against
//!   the free. What was seen leaves less room for oaths.
//! - **Oaths.** The accused may be put to the oath, and swear before the gods that they did not do
//!   it. The innocent swear. The guilty swear falsely unless they fear the gods too much, and one
//!   who won't swear as good as owns it. A judge believes an oath the more, the more the people fear
//!   the gods. A false oath may come out, and that costs a name more than a debt never paid.
//! - **Oath-helpers.** Kin, clients, friends, sworn comrades and those of one's house swear beside
//!   the accused that they are to be believed, and the accuser's swear for them. Whoever has more
//!   behind them wins more often, whatever the truth.
//! - **Ordeals.** Where custom allows, someone with no one to swear for them, or a slave, who may
//!   not swear, goes to the ordeal: hot iron or the water. What comes of it is chance, and it may
//!   leave them hurt for months. The guilty who fear the gods may own it first.
//! - **Sanctuary.** Someone who fears what they face may run to the altar of the people's gods.
//!   The priest may shelter them, the more readily the more devout they are and where a temple
//!   stands; then they give back what they took and are not judged, and the ruler holds it against
//!   the temple (see `temple_politics`).
//!
//! **Custom.** Each people keeps its own mix of these, which drifts: toward oaths and ordeals the
//! more it fears the gods, toward helpers the more it holds together, and toward witnesses once its
//! law is written; away from oaths each time one is found false, and from ordeals each time one
//! hurts someone of standing. A people that breaks away takes its parent's ways with it.
//!
//! Rolls are on `World::procedure_rng`. `--no-procedure` turns it off.

use crate::belief;
use crate::courts::{Bench, Seat};
use crate::culture;
use crate::genes::Trait;
use crate::pantheon;
use crate::publicworks;
use crate::reputation;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use crate::writing;
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

// ---- The custom ----

/// How far a people's custom moves toward what its ways favour in a year, and how far it may
/// wander either way.
const PULL: f32 = 0.08;
const WANDER: f32 = 0.04;
/// What one false oath found out takes off how far a people goes by oaths, and one ordeal that
/// hurts someone of the highest rank off how far it goes by ordeals.
const SHAKEN: f32 = 0.01;
const SOURED: f32 = 0.02;

// ---- Witnesses ----

/// How far what a witness says moves a doubtful case toward a conviction, where a people goes by
/// witnesses as far as can be under a written law; how far rank tips it, where rank is everything;
/// and how much of the room for oaths and helpers it takes away, among a people that thinks little
/// of witnesses, and more among one that goes by them.
const SEEN: f32 = 0.5;
const RANK: f32 = 0.6;
const TRUMPS: f32 = 0.45;
const MORE_TRUMPS: f32 = 0.35;
/// What a free person's word counts for, and what rank adds to it. A slave's counts for nothing.
const FREE_WORD: f32 = 0.35;
const RANK_WORD: f32 = 0.65;

// ---- Oaths ----

/// How far a guilty person as devout as can be dreads swearing falsely, and how far one who won't
/// swear has owned it.
const DREAD: f32 = 0.6;
const OWNED: f32 = 0.7;
/// How far an oath takes the chance of a conviction down, where the people fears the gods as much
/// as can be.
const OATH: f32 = 0.5;
/// Chance that a false oath comes out, what it costs the name of whoever swore it, and what is
/// added to their infamy out of what is left. A debt never paid costs a name 0.25 (see `reputation`).
const FOUND_OUT: f64 = 0.25;
const FORSWORN: f32 = 0.35;
const INFAMY: f32 = 0.3;

// ---- Oath-helpers ----

/// How readily clients, friends, sworn comrades and those of one's house swear for someone, next to
/// how loyal they are; kin swear for their kin preference.
const CLIENT: f32 = 0.6;
const FRIEND: f32 = 0.4;
const SWORN: f32 = 0.6;
const HOUSE: f32 = 0.3;
/// Most who swear on a side, those it takes for an oath to stand without an ordeal, and how many
/// on neither side the count is weighed against.
const MOST: usize = 12;
const NEEDED: usize = 2;
const EVEN: f32 = 2.0;
/// How far having everybody on one's side takes the chance of a conviction down, or up.
const BACKED: f32 = 0.6;

// ---- Ordeals ----

/// Chance that the guilty who are as devout as can be own it before the ordeal; that the ordeal
/// goes against someone; that it hurts them; and the months they are hurt for.
const OWNS_UP: f32 = 0.4;
const FAILS: f64 = 0.5;
const HURT: f64 = 0.3;
const SEARED: u32 = 3;
/// Prestige a priest earns for overseeing one.
const OVERSEES: f32 = 0.03;

// ---- Sanctuary ----

/// How hard a sentence someone must fear before they would run to the altar, and the chance that
/// someone who knows they did it runs, where they fear the worst; how much less readily the
/// innocent do.
const FEARED: f32 = 0.35;
const FLEES: f32 = 0.15;
const INNOCENT: f32 = 0.4;
/// How readily a priest shelters someone with only an altar and no temple standing.
const ALTAR: f32 = 0.5;
/// What each one sheltered adds to what the ruler holds against the temple, more for blood, and
/// what is left of that after a month.
const STRAIN: f32 = 0.08;
const BLOOD_STRAIN: f32 = 0.08;
const STRAIN_FADES: f32 = 0.985;
/// What the sheltered give the priest.
const OFFERING: f32 = 0.5;

/// How far a people goes by each way of deciding a case, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Custom {
    pub oath: f32,
    pub helpers: f32,
    pub ordeal: f32,
    pub witness: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Each people's custom.
    pub customs: BTreeMap<u32, Custom>,
    /// What each people's ruler holds against its temple for those it sheltered.
    pub strain: BTreeMap<u32, f32>,
    /// Peoples that have put someone to the ordeal, or sheltered someone, at least once.
    tried: BTreeSet<u32>,
    sheltered: BTreeSet<u32>,
}

/// How a case was decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    Plain,
    Oath,
    Ordeal,
}

/// What the procedure made of a case: the chance of a conviction, or the verdict itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Heard {
    pub p: f32,
    pub decided: Option<bool>,
    how: How,
}

impl Heard {
    pub(crate) fn plain(p: f32) -> Self {
        Heard { p, decided: None, how: How::Plain }
    }
}

/// A case before someone other than the victim.
pub(crate) struct Case<'a> {
    pub judge: SimId,
    pub seat: Option<&'a Seat>,
    pub accused: SimId,
    pub victim: SimId,
    pub culprit: SimId,
    /// Whoever saw it, if anyone speaks to it.
    pub witness: Option<SimId>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Cases decided plainly, on an oath and by an ordeal, and of them those decided rightly.
    pub cases: [u32; 3],
    pub right: [u32; 3],
    /// Witnesses weighed, and of them slaves, and witnesses of higher standing than the accused.
    pub witnessed: u32,
    pub slaves: u32,
    pub above: u32,
    /// Oaths sworn, of them falsely, false oaths found out, and the guilty who would not swear.
    pub oaths: u32,
    pub false_oaths: u32,
    pub found_out: u32,
    pub refused: u32,
    /// Helpers who swore for the accused and for the accuser.
    pub for_accused: u32,
    pub for_accuser: u32,
    /// Ordeals, those who owned it first, failed, failed though innocent, and were hurt.
    pub ordeals: u32,
    pub owned: u32,
    pub failed: u32,
    pub innocent_failed: u32,
    pub hurt: u32,
    /// Those who ran to the altar, were sheltered and were turned away.
    pub fled: u32,
    pub sheltered: u32,
    pub turned_away: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.procedure
}

fn devotion(s: &Sim) -> f32 {
    s.norms[culture::FAITH].clamp(0.0, 1.0)
}

fn gods(world: &World) -> bool {
    world.cfg.belief && world.tribe.faith != belief::NO_FAITH
}

/// What the active tribe's ways favour.
fn leaning(world: &World) -> Custom {
    let t = &world.tribe;
    let gods = if gods(world) { 1.0 } else { 0.0 };
    let faith = t.customs[culture::FAITH].clamp(0.0, 1.0);
    let law = if t.arts.law.is_some() { 1.0 } else { 0.0 };
    let records = writing::strength(world).clamp(0.0, 1.0);
    Custom {
        oath: gods * (0.2 + 0.7 * faith) * (1.0 - 0.3 * law),
        helpers: (0.3 + 0.5 * t.cohesion.clamp(0.0, 1.0)) * (1.0 - 0.5 * law),
        ordeal: gods * 0.6 * faith * (1.0 - 0.7 * law) * (1.0 - 0.3 * records),
        witness: 0.2 + 0.5 * law + 0.3 * records,
    }
}

/// The active tribe's custom, or what its ways favour if it has none yet.
fn custom(world: &World) -> Custom {
    world.procedure.customs.get(&world.tribe.id).copied().unwrap_or_else(|| leaning(world))
}

// ---- A people's month ----

/// Once a month in the active tribe: what the ruler holds against the temple wears off, and once a
/// year the custom drifts.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let id = world.tribe.id;
    if world.month.is_multiple_of(12) {
        let tribes: Vec<u32> = world.tribes.iter().map(|t| t.id).chain([id]).collect();
        world.procedure.customs.retain(|t, _| tribes.contains(t));
        world.procedure.strain.retain(|t, _| tribes.contains(t));
    }
    if let Some(s) = world.procedure.strain.get_mut(&id) {
        *s *= STRAIN_FADES;
        if *s < 0.01 {
            world.procedure.strain.remove(&id);
        }
    }
    let to = leaning(world);
    let known = world.procedure.customs.contains_key(&id);
    if known && !world.month.is_multiple_of(12) {
        return;
    }
    let rng = &mut world.procedure_rng;
    let mut wander = |x: f32, to: f32, pull: f32| (x + (to - x) * pull + rng.gen_range(-WANDER..=WANDER)).clamp(0.0, 1.0);
    // A people's first custom is what its ways favour, give or take.
    let (c, pull) = match world.procedure.customs.get(&id) {
        Some(&c) => (c, PULL),
        None => (to, 0.0),
    };
    let c = Custom { oath: wander(c.oath, to.oath, pull), helpers: wander(c.helpers, to.helpers, pull), ordeal: wander(c.ordeal, to.ordeal, pull), witness: wander(c.witness, to.witness, pull) };
    world.procedure.customs.insert(id, c);
}

/// A people that broke away from another goes by its ways.
pub(crate) fn inherit(world: &mut World, parent: u32, child: u32) {
    if !on(world) {
        return;
    }
    if let Some(&c) = world.procedure.customs.get(&parent) {
        world.procedure.customs.insert(child, c);
    }
}

/// What the active tribe's ruler holds against its temple for those it sheltered, 0 to 1.
pub(crate) fn harboured(world: &World) -> f32 {
    if !on(world) {
        return 0.0;
    }
    world.procedure.strain.get(&world.tribe.id).copied().unwrap_or(0.0).min(1.0)
}

// ---- Sanctuary ----

fn temple_stands(world: &World) -> bool {
    let t = &world.tribe;
    world.public_works.all.iter().any(|w| w.kind == publicworks::Kind::Temple && w.tribe == t.id && w.done.is_some() && pantheon::theirs(t, w.faith))
}

/// Someone accused who fears a sentence this hard, `dread`, may run to the altar, and the priest
/// may shelter them. Returns whether they were sheltered, and so are not judged.
pub(crate) fn sanctuary(world: &mut World, accused: SimId, victim: SimId, culprit: SimId, (dread, blood): (f32, bool), what: &str) -> bool {
    if !on(world) || !gods(world) || dread < FEARED {
        return false;
    }
    let a = world.sim(accused);
    if !a.alive || a.tribe != world.tribe.id {
        return false;
    }
    let knows = if accused == culprit { 1.0 } else { INNOCENT };
    let runs = FLEES * dread.min(1.0) * knows * (0.5 + 0.5 * devotion(a));
    if !world.procedure_rng.gen_bool(runs.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let faith = world.tribe.faith;
    let party = |p: SimId| p == accused || p == victim || social::close_kin(world.sim(p), world.sim(victim));
    let Some(priest) = belief::priest_of(world, &world.tribe, faith).filter(|&p| !party(p)) else { return false };
    world.stats.procedure.fled += 1;
    let tribe = world.tribe.id;
    let strain = harboured(world);
    let stands = temple_stands(world);
    let shelters = (0.3 + 0.7 * devotion(world.sim(priest))) * (1.0 - strain) * if stands { 1.0 } else { ALTAR };
    if !world.procedure_rng.gen_bool(shelters.clamp(0.0, 1.0) as f64) {
        world.stats.procedure.turned_away += 1;
        return false;
    }
    world.stats.procedure.sheltered += 1;
    *world.procedure.strain.entry(tribe).or_insert(0.0) += STRAIN + if blood { BLOOD_STRAIN } else { 0.0 };
    crate::crime::pay_at_home(world, accused, priest, OFFERING);
    let first = world.procedure.sheltered.insert(tribe);
    if blood || first {
        let place = if stands { "the temple" } else { "the altar" };
        let text = format!("{} ran to {place} of the {} gods, and {} would not give them up to be judged for {what}", person(accused), people(tribe), person(priest));
        world.chronicle(if blood { ChronicleKind::Blood } else { ChronicleKind::Leadership }, 1, tribe, text);
    }
    true
}

// ---- The hearing ----

/// How far the bench on a seat goes by oaths, helpers and ordeals. Priests by oaths and ordeals,
/// elders by those who stand behind someone, and a judge who goes by the law by little but what was seen.
fn bench(seat: Option<&Seat>) -> (f32, f32, f32) {
    match seat {
        Some(s) if s.bench == Bench::Temple => (1.3, 1.0, 1.5),
        Some(s) if s.bench == Bench::Elders => (1.0, 1.3, 1.0),
        Some(s) if s.bench == Bench::Crown && s.trained => (0.5, 0.5, 0.3),
        _ => (1.0, 1.0, 1.0),
    }
}

/// What someone's word counts for: a slave's nothing, a free person's more the higher their rank.
fn word(world: &World, id: SimId) -> f32 {
    let s = world.sim(id);
    if s.is_bound(world.month) || s.bond.is_some() { 0.0 } else { FREE_WORD + RANK_WORD * s.rank.clamp(0.0, 1.0) }
}

/// A case goes the way the people's custom has such things go. `p` is the chance of a conviction
/// as the judge sees it.
pub(crate) fn hear(world: &mut World, case: &Case, p: f32) -> Heard {
    if !on(world) || case.judge == case.victim {
        return Heard::plain(p);
    }
    let c = custom(world);
    let t = &world.tribe;
    let (rank, faith) = (t.customs[culture::HIERARCHY].clamp(0.0, 1.0), t.customs[culture::FAITH].clamp(0.0, 1.0));
    let law = if t.arts.law.is_some() { 1.0 } else { 0.0 };
    let (by_oath, by_helpers, by_ordeal) = bench(case.seat);
    let mut p = p;
    // What was seen.
    let mut room = 1.0;
    if let Some(w) = case.witness.filter(|&w| w != case.accused && world.sim(w).alive) {
        let weight = c.witness * (0.5 + 0.5 * law);
        p += (1.0 - p) * SEEN * weight;
        let gap = word(world, w) - word(world, case.accused);
        let tip = RANK * rank * gap;
        p = if tip >= 0.0 { p + (1.0 - p) * tip } else { p * (1.0 + tip) };
        room = 1.0 - TRUMPS - MORE_TRUMPS * weight;
        let slave = word(world, w) == 0.0;
        let s = &mut world.stats.procedure;
        s.witnessed += 1;
        s.slaves += slave as u32;
        s.above += (gap > 0.0) as u32;
    }
    if !gods(world) || !world.procedure_rng.gen_bool((c.oath * by_oath * room).clamp(0.0, 1.0) as f64) {
        return Heard::plain(p.clamp(0.0, 1.0));
    }
    // The accused is put to the oath. A slave may not swear.
    let guilty = case.accused == case.culprit;
    if word(world, case.accused) == 0.0 {
        return if world.procedure_rng.gen_bool((c.ordeal * by_ordeal).clamp(0.0, 1.0) as f64) { ordeal(world, case) } else { Heard::plain(p.clamp(0.0, 1.0)) };
    }
    if guilty && world.procedure_rng.gen_bool((DREAD * devotion(world.sim(case.accused))) as f64) {
        world.stats.procedure.refused += 1;
        return Heard::plain((p + (1.0 - p) * OWNED).clamp(0.0, 1.0));
    }
    let ours = helpers(world, case.accused, case.victim);
    let theirs = helpers(world, case.victim, case.accused);
    if ours.len() < NEEDED && world.procedure_rng.gen_bool((c.ordeal * by_ordeal).clamp(0.0, 1.0) as f64) {
        return ordeal(world, case);
    }
    let s = &mut world.stats.procedure;
    s.oaths += 1;
    s.false_oaths += guilty as u32;
    s.for_accused += ours.len() as u32;
    s.for_accuser += theirs.len() as u32;
    p *= 1.0 - OATH * (0.5 + 0.5 * faith) * (c.oath * by_oath).min(1.0) * room;
    let (n, m) = (ours.len() as f32, theirs.len() as f32);
    let lean = BACKED * (c.helpers * by_helpers).min(1.0) * room * (n - m) / (n + m + EVEN);
    p = if lean >= 0.0 { p * (1.0 - lean) } else { p + (1.0 - p) * -lean };
    if guilty && world.procedure_rng.gen_bool(FOUND_OUT) {
        forsworn(world, case.accused, &ours);
    }
    Heard { p: p.clamp(0.0, 1.0), decided: None, how: How::Oath }
}

/// Those who would swear beside `x` against `other`: kin by their kin preference, and clients,
/// friends, sworn comrades and those of their house by their loyalty. Nobody swears against their own kin.
fn helpers(world: &mut World, x: SimId, other: SimId) -> Vec<SimId> {
    let s = world.sim(x);
    if !s.alive {
        return Vec::new();
    }
    let month = world.month;
    let would: Vec<(SimId, f32)> = world.tribe.members.iter().copied().filter_map(|m| {
        let h = world.sim(m);
        if m == x || m == other || !h.alive || !h.is_adult() || h.is_bound(month) || h.bond.is_some() || social::close_kin(h, world.sim(other)) {
            return None;
        }
        let loyal = h.t(Trait::Loyalty) / 100.0;
        let mut w: f32 = if social::close_kin(h, s) { social::kin_bias(h) } else { 0.0 };
        if h.patron == Some(x) {
            w = w.max(CLIENT * loyal);
        }
        if h.gift_partners.iter().any(|g| g.partner == x) {
            w = w.max(FRIEND * loyal);
        }
        if h.noble_house.is_some() && h.noble_house == s.noble_house {
            w = w.max(HOUSE * loyal);
        }
        if warbands::comrades(world, m, x) {
            w = w.max(SWORN * loyal);
        }
        (w > 0.0).then_some((m, w))
    }).collect();
    let mut sworn = Vec::new();
    for (m, w) in would {
        if world.procedure_rng.gen_bool(w.clamp(0.0, 1.0) as f64) {
            sworn.push(m);
            if sworn.len() == MOST {
                break;
            }
        }
    }
    sworn
}

/// A false oath came out. It costs whoever swore it more than a debt never paid, and those who
/// swore beside them some of that; and the people trusts oaths a little less.
fn forsworn(world: &mut World, id: SimId, helpers: &[SimId]) {
    world.stats.procedure.found_out += 1;
    let s = world.sim_mut(id);
    s.infamy += INFAMY * (1.0 - s.infamy);
    reputation::forsworn(world, id, FORSWORN);
    for &h in helpers {
        reputation::forsworn(world, h, FORSWORN * 0.3);
    }
    if let Some(c) = world.procedure.customs.get_mut(&world.tribe.id) {
        c.oath = (c.oath - SHAKEN).max(0.0);
    }
}

/// The case goes to the ordeal, whose verdict is chance, unless the guilty own it first.
fn ordeal(world: &mut World, case: &Case) -> Heard {
    let guilty = case.accused == case.culprit;
    world.stats.procedure.ordeals += 1;
    let decided = |g: bool| Heard { p: if g { 1.0 } else { 0.0 }, decided: Some(g), how: How::Ordeal };
    if guilty && world.procedure_rng.gen_bool((OWNS_UP * devotion(world.sim(case.accused))) as f64) {
        world.stats.procedure.owned += 1;
        return decided(true);
    }
    let failed = world.procedure_rng.gen_bool(FAILS);
    let hurt = world.procedure_rng.gen_bool(HURT);
    let tribe = world.tribe.id;
    let s = &mut world.stats.procedure;
    s.failed += failed as u32;
    s.innocent_failed += (failed && !guilty) as u32;
    s.hurt += hurt as u32;
    if hurt {
        let month = world.month;
        let a = world.sim_mut(case.accused);
        a.beaten_until = a.beaten_until.max(month + 1 + SEARED);
        let rank = a.rank.clamp(0.0, 1.0);
        if let Some(c) = world.procedure.customs.get_mut(&tribe) {
            c.ordeal = (c.ordeal - SOURED * rank).max(0.0);
        }
    }
    let priest = belief::priest_of(world, &world.tribe, world.tribe.faith);
    if let Some(p) = priest.filter(|&p| p != case.accused && p != case.victim) {
        world.sim_mut(p).prestige += OVERSEES;
    }
    if world.procedure.tried.insert(tribe) {
        let how = if failed { "and it went against them" } else { "and they came through it" };
        let text = format!("{} put {} to the ordeal before the gods of the {}, {how}", person(case.judge), person(case.accused), people(tribe));
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
    decided(failed)
}

/// Whether a case decided this way was decided rightly.
pub(crate) fn judged(world: &mut World, heard: &Heard, right: bool) {
    if !on(world) {
        return;
    }
    let k = heard.how as usize;
    world.stats.procedure.cases[k] += 1;
    world.stats.procedure.right[k] += right as u32;
}

// ---- Telling of it ----

fn pct(a: u32, b: u32) -> f32 {
    100.0 * a as f32 / b.max(1) as f32
}

/// The custom of the peoples there are, on average.
fn mean(world: &World) -> Custom {
    let n = world.procedure.customs.len().max(1) as f32;
    let sum = |f: fn(&Custom) -> f32| world.procedure.customs.values().map(f).sum::<f32>() / n;
    Custom { oath: sum(|c| c.oath), helpers: sum(|c| c.helpers), ordeal: sum(|c| c.ordeal), witness: sum(|c| c.witness) }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.procedure;
    let [plain, oath, ordeal] = t.cases;
    let m = mean(world);
    format!(
        "Procedure: {} cases decided plainly, {} on an oath and {} by an ordeal, rightly in {:.0}%, {:.0}% and {:.0}% of them; {} witnesses weighed ({} slaves, {} of higher standing than the accused); {} oaths sworn, {} falsely and {} of those found out, and {} of the guilty would not swear; {:.1} helpers swore for the accused and {:.1} for the accuser on average; {} ordeals, {} owned it first, {} failed ({} of them innocent), {} hurt; {} ran to the altar, {} sheltered and {} turned away; customs now go by oaths {:.2}, helpers {:.2}, ordeals {:.2} and witnesses {:.2}",
        plain, oath, ordeal, pct(t.right[0], plain), pct(t.right[1], oath), pct(t.right[2], ordeal), t.witnessed, t.slaves, t.above,
        t.oaths, t.false_oaths, t.found_out, t.refused, t.for_accused as f32 / t.oaths.max(1) as f32, t.for_accuser as f32 / t.oaths.max(1) as f32,
        t.ordeals, t.owned, t.failed, t.innocent_failed, t.hurt, t.fled, t.sheltered, t.turned_away, m.oath, m.helpers, m.ordeal, m.witness
    )
}

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub oaths: u32,
    pub found_out: u32,
    pub ordeals: u32,
    pub hurt: u32,
    pub sheltered: u32,
    pub custom: [f32; 4],
}

pub(crate) const CSV_HEAD: &str = ",proc_oaths,proc_forsworn,proc_ordeals,proc_ordeal_hurt,proc_sheltered,proc_by_oath,proc_by_helpers,proc_by_ordeal,proc_by_witness";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let [a, b, c, d] = self.custom;
        format!(",{},{},{},{},{},{a:.3},{b:.3},{c:.3},{d:.3}", self.oaths, self.found_out, self.ordeals, self.hurt, self.sheltered)
    }
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.procedure;
    let m = mean(world);
    Year { oaths: t.oaths, found_out: t.found_out, ordeals: t.ordeals, hurt: t.hurt, sheltered: t.sheltered, custom: [m.oath, m.helpers, m.ordeal, m.witness] }
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&t, c) in &world.procedure.customs {
        [t, c.oath.to_bits(), c.helpers.to_bits(), c.ordeal.to_bits(), c.witness.to_bits()].into_iter().for_each(&mut mix);
    }
    for (&t, s) in &world.procedure.strain {
        [t, s.to_bits()].into_iter().for_each(&mut mix);
    }
    let draws = world.procedure_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialists::Role;
    use crate::world::Config;

    /// Grown people of middling traits, all in one camp and each their own head, among a people
    /// with gods of its own.
    fn world(people: u32) -> (World, Vec<SimId>) {
        let cfg = Config { procedure: true, crime: true, belief: true, specialists: true, reputation: true, capacity: 300.0, starting_population: people, spoilage: 0.0, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
            let s = w.sim_mut(id);
            (s.age, s.camp, s.patron, s.faith, s.rank, s.partner, s.mother, s.father) = (30 * 12, 0, None, 1, 0.0, None, None, None);
            s.norms[culture::FAITH] = 0.5;
        }
        w.tribe.faith = 1;
        w.tribe.customs[culture::FAITH] = 0.8;
        (w, m)
    }

    fn case(judge: SimId, accused: SimId, victim: SimId, culprit: SimId, witness: Option<SimId>) -> Case<'static> {
        Case { judge, seat: None, accused, victim, culprit, witness }
    }

    fn set(w: &mut World, c: Custom) {
        w.procedure.customs.insert(w.tribe.id, c);
    }

    #[test]
    fn without_procedure_nothing_is_drawn() {
        let (mut w, m) = world(8);
        w.cfg.procedure = false;
        tribe_month(&mut w);
        assert!(w.procedure.customs.is_empty());
        let heard = hear(&mut w, &case(m[0], m[1], m[2], m[1], Some(m[3])), 0.37);
        assert_eq!(heard, Heard::plain(0.37));
        assert!(!sanctuary(&mut w, m[1], m[2], m[1], (1.0, true), "murder"));
        assert_eq!(harboured(&w), 0.0);
        assert_eq!(w.procedure_rng.get_word_pos(), 0);
    }

    #[test]
    fn the_devout_dread_to_swear_falsely() {
        let (mut w, m) = world(8);
        set(&mut w, Custom { oath: 1.0, helpers: 0.0, ordeal: 0.0, witness: 0.0 });
        let refusals = |w: &mut World, devotion: f32| {
            w.sim_mut(m[1]).norms[culture::FAITH] = devotion;
            let before = w.stats.procedure.refused;
            for _ in 0..400 {
                hear(w, &case(m[0], m[1], m[2], m[1], None), 0.5);
            }
            w.stats.procedure.refused - before
        };
        let (devout, lukewarm) = (refusals(&mut w, 1.0), refusals(&mut w, 0.0));
        assert!(devout > 150 && lukewarm == 0, "{devout} {lukewarm}");
        // The innocent always swear, and an oath takes the chance of a conviction down.
        let heard = hear(&mut w, &case(m[0], m[1], m[2], m[3], None), 0.5);
        assert!(heard.how == How::Oath && heard.p < 0.5, "{heard:?}");
    }

    #[test]
    fn whoever_has_more_behind_them_wins_more_often() {
        let (mut w, m) = world(16);
        set(&mut w, Custom { oath: 1.0, helpers: 1.0, ordeal: 0.0, witness: 0.0 });
        let mean = |w: &mut World| (0..200).map(|_| hear(w, &case(m[0], m[1], m[2], m[3], None), 0.6).p).sum::<f32>() / 200.0;
        let alone = mean(&mut w);
        for &x in &m[4..14] {
            let s = w.sim_mut(x);
            s.patron = Some(m[1]);
            s.traits.set(Trait::Loyalty, 100.0);
        }
        let backed = mean(&mut w);
        assert!(backed < alone - 0.05, "{backed} {alone}");
        assert!(w.stats.procedure.for_accused > 1000, "{:?}", w.stats.procedure);
        // And the accuser's people swear for them.
        for &x in &m[4..14] {
            w.sim_mut(x).patron = Some(m[2]);
        }
        assert!(mean(&mut w) > alone + 0.05);
    }

    #[test]
    fn a_nobles_word_outweighs_a_slaves() {
        let (mut w, m) = world(8);
        w.tribe.customs[culture::HIERARCHY] = 1.0;
        set(&mut w, Custom { oath: 0.0, helpers: 0.0, ordeal: 0.0, witness: 1.0 });
        w.sim_mut(m[3]).rank = 1.0;
        w.sim_mut(m[4]).bound_until = w.month + 100;
        let p = |w: &mut World, witness: SimId| hear(w, &case(m[0], m[1], m[2], m[1], Some(witness)), 0.5).p;
        let (noble, commoner, slave) = (p(&mut w, m[3]), p(&mut w, m[5]), p(&mut w, m[4]));
        assert!(noble > commoner && commoner > slave, "{noble} {commoner} {slave}");
        assert!(commoner > 0.5, "what was seen counts");
        assert_eq!(w.stats.procedure.slaves, 1);
        // Under a written law, what was seen counts for more.
        w.tribe.arts.law = Some(crate::civic::Law { since: 0, by: m[0], harsh: 0.5 });
        assert!(p(&mut w, m[5]) > commoner);
    }

    #[test]
    fn those_with_nobody_to_swear_for_them_go_to_the_ordeal() {
        let (mut w, m) = world(8);
        set(&mut w, Custom { oath: 1.0, helpers: 1.0, ordeal: 1.0, witness: 0.0 });
        w.sim_mut(m[1]).norms[culture::FAITH] = 0.0;
        let mut convicted = 0;
        for _ in 0..300 {
            let heard = hear(&mut w, &case(m[0], m[1], m[2], m[3], None), 0.5);
            assert_eq!(heard.how, How::Ordeal);
            convicted += heard.decided.expect("the gods decide") as u32;
        }
        let t = w.stats.procedure;
        assert_eq!(t.ordeals, 300);
        assert!((100..200).contains(&convicted), "chance, whatever the truth: {convicted}");
        assert_eq!(t.innocent_failed, convicted);
        assert!(t.hurt > 50 && w.sim(m[1]).beaten_until > w.month, "{t:?}");
        assert!(w.procedure.customs[&w.tribe.id].ordeal == 1.0, "nobody of standing was hurt");
        w.sim_mut(m[1]).rank = 1.0;
        for _ in 0..30 {
            hear(&mut w, &case(m[0], m[1], m[2], m[3], None), 0.5);
        }
        assert!(w.procedure.customs[&w.tribe.id].ordeal < 1.0, "the great turn against it once it hurts one of them");
    }

    #[test]
    fn a_false_oath_found_out_costs_more_than_a_debt() {
        let (mut w, m) = world(8);
        set(&mut w, Custom { oath: 1.0, helpers: 0.0, ordeal: 0.0, witness: 0.0 });
        w.sim_mut(m[1]).norms[culture::FAITH] = 0.0;
        // Names are kept where people trade.
        (w.cfg.trade, w.cfg.guilds, w.cfg.camps) = (true, true, true);
        while w.stats.procedure.found_out == 0 {
            hear(&mut w, &case(m[0], m[1], m[2], m[1], None), 0.5);
        }
        let tribe = w.tribe.id;
        crate::reputation::defaulted(&mut w, tribe, m[3]);
        assert!(crate::reputation::name(&w, tribe, m[1]) < crate::reputation::name(&w, tribe, m[3]));
        assert!(w.sim(m[1]).infamy > 0.0);
        assert!(w.procedure.customs[&tribe].oath < 1.0, "oaths are trusted less");
    }

    #[test]
    fn a_priest_may_shelter_the_accused_and_the_ruler_minds() {
        let (mut w, m) = world(8);
        w.tribe.chief = Some(m[0]);
        let p = w.sim_mut(m[5]);
        p.role = Some(Role::Priest);
        p.norms[culture::FAITH] = 1.0;
        assert!(!sanctuary(&mut w, m[1], m[2], m[1], (0.2, false), "theft"), "nobody runs from a light sentence");
        let mut sheltered = 0;
        for _ in 0..400 {
            sheltered += sanctuary(&mut w, m[1], m[2], m[1], (1.0, true), "murder") as u32;
        }
        let t = w.stats.procedure;
        assert!(sheltered > 0 && t.sheltered == sheltered && t.fled > sheltered, "{t:?}");
        assert!(harboured(&w) > 0.5);
        let strain = harboured(&w);
        for _ in 0..12 {
            w.month += 1;
            tribe_month(&mut w);
        }
        assert!(harboured(&w) < strain, "it wears off");
        // A priest kin to the victim shelters nobody.
        w.sim_mut(m[5]).mother = Some(m[2]);
        let before = w.stats.procedure.fled;
        for _ in 0..200 {
            assert!(!sanctuary(&mut w, m[1], m[2], m[1], (1.0, true), "murder"));
        }
        assert_eq!(w.stats.procedure.fled, before);
    }

    #[test]
    fn customs_drift_with_a_peoples_ways_and_go_with_those_who_leave() {
        let (mut w, m) = world(8);
        tribe_month(&mut w);
        let first = w.procedure.customs[&w.tribe.id];
        assert!(first.oath > first.witness, "a devout people with no written law goes by oaths: {first:?}");
        w.tribe.arts.law = Some(crate::civic::Law { since: 0, by: m[0], harsh: 0.5 });
        w.tribe.customs[culture::FAITH] = 0.0;
        for _ in 0..12 * 60 {
            w.month += 1;
            tribe_month(&mut w);
        }
        let later = w.procedure.customs[&w.tribe.id];
        assert!(later.witness > first.witness + 0.2 && later.ordeal < first.ordeal, "{first:?} {later:?}");
        let tribe = w.tribe.id;
        inherit(&mut w, tribe, 99);
        assert_eq!(w.procedure.customs[&99], later);
    }

    #[test]
    fn cases_before_the_chief_go_by_custom() {
        let (mut w, m) = world(8);
        w.tribe.chief = Some(m[0]);
        w.tribe.customs[culture::HARSHNESS] = 0.0;
        set(&mut w, Custom { oath: 1.0, helpers: 1.0, ordeal: 1.0, witness: 0.0 });
        for _ in 0..200 {
            w.sim_mut(m[1]).infamy = 0.0;
            crate::crime::denounce(&mut w, m[1], m[2], crate::crime::Deed::Food(0.1));
        }
        let t = w.stats.procedure;
        assert_eq!(t.cases.iter().sum::<u32>(), 200, "{t:?}");
        assert!(t.witnessed == 200 && t.cases[0] > 0 && t.oaths + t.refused + t.ordeals > 0, "{t:?}");
        assert_eq!(t.fled, 0, "nobody runs from a mild people");
        // Among a harsh one some run to the priest, and are not judged.
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        let p = w.sim_mut(m[5]);
        p.role = Some(Role::Priest);
        p.norms[culture::FAITH] = 1.0;
        let convictions = w.stats.convictions;
        for _ in 0..200 {
            let s = w.sim_mut(m[1]);
            (s.infamy, s.beaten_until, s.alive) = (0.0, 0, true);
            crate::crime::denounce(&mut w, m[1], m[2], crate::crime::Deed::Food(0.1));
        }
        let t = w.stats.procedure;
        assert!(t.sheltered > 0, "{t:?}");
        assert_eq!(t.cases.iter().sum::<u32>() + t.sheltered, 400, "the sheltered are not judged: {t:?}");
        assert!(w.stats.convictions - convictions < 200);
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = world(4);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
