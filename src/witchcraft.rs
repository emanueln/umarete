//! Witchcraft: blame for bad luck.
//!
//! **Misfortune.** A child dies, or a grown man or woman wastes away of a sickness, or dies in childbirth; a
//! harvest fails; a herd dies off. Nobody in these ages thinks that such things just happen. Somebody wished it
//! on them. A month later, the grieving look about them for whoever it could have been.
//!
//! **Suspicion.** It falls where there was ill will already: on whoever held a grudge against the family or was
//! held one, the more if there is blood between them; on those who came from elsewhere, captives and slaves and
//! those of other gods; on the old; and on those with a bad name. Anyone might have done it, a little. Nobody
//! thinks it of their own close kin, nor of the chief. How readily they say it out loud goes with how devout the
//! people is, and with the times: when many die at once, or people go hungry, fear feeds on itself, and every
//! accusation makes the next one likelier, so that hard years bring waves of them. A jealous faith, which holds
//! that whoever serves other powers serves evil, makes it likelier still; a written law, which asks what can be
//! shown, less likely.
//!
//! **A hearing.** Where the ruler keeps judges and the law is written down, a judge hears it, and most often
//! throws it out. Otherwise a priest of the people's gods hears it, or else the chief. Whoever hears it may calm
//! it, with a rite or a ruling, and be looked up to for it, the more readily the more generous they are; a priest
//! of a jealous faith is slower to, and quicker to rule against the accused. Or they may rule that the accused
//! must go. Or, if they hold a grudge of their own and care more for getting on than for others, they may turn
//! the blame on their own enemy, who is then driven out: that wins them a little standing, and the hatred of the
//! enemy's kin.
//!
//! **What the family does.** If nobody settles it, the accused may pay the family something to have peace. If
//! not, the grieving may kill the accused, the likelier the harsher their people, the hungrier they are, and the
//! stronger they are next to the accused's kin, and much less likely under a written law. Or they drive the
//! accused out of the people, who goes looking for another to take them in (see `intertribal::exile`). Or they
//! only hold it against them. A killing is mourned like any other: the accused's kin hold it against the killer,
//! and may take revenge, and a feud may come of it (see `violence`, `avengers`). Whoever heard it and could not
//! stop a killing loses standing. Whoever was accused has a worse name for it, and is suspected sooner next time.
//!
//! Draws from `World::witchcraft_rng`. `--no-witchcraft` turns it off.

use crate::camp;
use crate::courts;
use crate::culture;
use crate::genes::Trait;
use crate::household;
use crate::pantheon;
use crate::reputation;
use crate::sim::{DeathCause, SimId, ages};
use crate::social;
use crate::specialists;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, person};
use rand::Rng;
use std::collections::BTreeMap;

// ---- Misfortune ----

/// Size of a crop next to an average one under which a harvest has failed, and the share of a herd lost in a
/// month from which it has died off.
const FAILED: f32 = 0.5;
const DIE_OFF: f32 = 0.15;
/// Months after which a misfortune nobody looked into is let be.
const FORGOTTEN: u32 = 3;

// ---- Fear ----

/// Share of a people's fear left after a month, and of what it takes as the usual run of misfortune.
const FEAR_KEPT: f32 = 0.85;
const USUAL_KEPT: f32 = 0.97;
/// Fear for each time the usual run of misfortune in a month, over the usual; the least run counted as usual,
/// in misfortunes to each grown-up in a month; fear for each accusation, and the most fear there can be.
const SHOCK: f32 = 0.5;
const LEAST_USUAL: f32 = 0.002;
const SPREADS: f32 = 0.3;
const MOST_FEAR: f32 = 3.0;
/// How many times as likely an accusation is among a people all of whom are hungry.
const HUNGER: f32 = 1.0;

// ---- Suspicion ----

/// Chance that the grieving accuse anyone at all where someone is as suspect as can be, people are as devout as
/// can be and nothing is feared.
const ACCUSE: f32 = 0.08;
/// What anyone counts for as a suspect, and what is added for a grudge on either side (the more for blood
/// between them), for someone from elsewhere, for the old, and for a bad name.
const ANYONE: f32 = 0.1;
const GRUDGE: f32 = 1.0;
const FEUD: f32 = 0.5;
const OUTSIDER: f32 = 0.5;
const OLD: f32 = 0.6;
const ILL_NAME: f32 = 0.8;
/// How many times as likely an accusation is under a jealous faith, and under a written law.
const JEALOUS: f32 = 1.3;
const WRITTEN: f32 = 0.6;
/// What an accusation adds to a bad name.
const WHISPERS: f32 = 0.15;
const SPOKEN: f32 = 0.1;

// ---- A hearing ----

/// Chance that a judge, a priest or a chief of middling generosity calms it.
const CALM: [f32; 3] = [0.8, 0.45, 0.4];
/// How much less readily a priest of a jealous faith calms it, and how many times as readily they rule
/// against the accused.
const NAMES_WITCHES: f32 = 0.5;
/// Chance that whoever heard it and did not calm it sends the accused away.
const RULES_EXILE: f32 = 0.3;
/// Chance that someone as ambitious and ungenerous as can be, with as heavy a grudge as can be, turns the blame
/// on whoever they hold it against.
const STEER: f32 = 0.4;
/// Standing for calming it, for naming an enemy, and lost when it ends in a killing all the same.
const CALMED: f32 = 0.5;
const STEERED: f32 = 0.3;
const SHAMED: f32 = 0.5;

// ---- What the family does ----

/// Chance that the accused, as generous as can be, pays for peace, and what they pay.
const COMPENSATE: f32 = 0.4;
const PAYMENT: f32 = 2.0;
/// Chance that the grieving kill the accused, among a people of middling harshness, as strong as them and not
/// hungry; what is left of it under a written law; and the chance that they drive the accused out if not.
const KILL: f32 = 0.35;
const LAW_RESTRAINS: f32 = 0.3;
const DRIVE: f32 = 0.35;
/// Grudge of the grieving against the accused when they do neither, and of the accused and their kin against
/// whoever drove them out.
const SUSPECTED: f32 = 0.4;
const WRONGED: f32 = 0.3;

/// What befell someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Blow {
    /// A grown-up died of a sickness or in childbirth.
    Sickness,
    /// A child died.
    Child,
    Harvest,
    Herd,
}

impl Blow {
    pub const COUNT: usize = 4;
}

/// Something that befell someone of a people, that may yet be blamed on someone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Misfortune {
    pub tribe: u32,
    /// Who grieves, or whose crop or herd it was.
    pub kin: SimId,
    pub blow: Blow,
    /// Who died, if anyone.
    pub lost: Option<SimId>,
    pub month: u32,
}

/// How a people feels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    pub fear: f32,
    /// Misfortunes to each grown-up in a month, as many as of late.
    pub usual: f32,
    /// Accusations this year, and which year that is.
    pub year: u32,
    pub this_year: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Misfortunes not yet looked into, in the order they befell.
    pub pending: Vec<Misfortune>,
    /// By people.
    pub moods: BTreeMap<u32, Mood>,
}

/// Who hears an accusation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hearer {
    Judge,
    Priest,
    Chief,
}

/// What suspicion fell on someone for, most of all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Grudge,
    Outsider,
    Old,
    IllName,
    Nothing,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Misfortunes, and accusations after them, by what befell.
    pub misfortunes: [u32; Blow::COUNT],
    pub accused: [u32; Blow::COUNT],
    /// Accusations against those with a grudge, from elsewhere, old, with a bad name, or none of it.
    pub why: [u32; 5],
    /// Accusations heard by a judge, a priest and a chief, and calmed by each and by a payment.
    pub heard: [u32; 3],
    pub calmed: [u32; 4],
    /// Blame turned on an enemy by whoever heard it.
    pub steered: u32,
    /// Accused driven out, by a ruling and by the family, killed, and only held it against.
    pub ruled_out: u32,
    pub driven_out: u32,
    pub killed: u32,
    pub suspected: u32,
    /// Standing won and lost by those who heard them.
    pub won: f64,
    pub lost: f64,
    /// The most accusations among one people in a year, which year and which people.
    pub wave: (u32, u32, u32),
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.witchcraft && world.cfg.crime
}

// ---- Misfortune ----

fn befell(world: &mut World, kin: SimId, blow: Blow, lost: Option<SimId>) {
    let (tribe, month) = (world.tribe.id, world.month);
    world.witchcraft.pending.push(Misfortune { tribe, kin, blow, lost, month });
    world.stats.witchcraft.misfortunes[blow as usize] += 1;
}

/// Some of the active tribe have died. Those who died of a sickness, in childbirth or as children leave someone
/// to grieve: a parent for a child; a husband or wife, else a grown child, else a parent, for a grown-up.
pub(crate) fn mourned(world: &mut World, dead: &[SimId]) {
    if !on(world) {
        return;
    }
    for &id in dead {
        let s = world.sim(id);
        let child = !s.is_adult();
        let grievous = matches!(s.death, Some(DeathCause::Sickness | DeathCause::Epidemic | DeathCause::Childbirth))
            || child && matches!(s.death, Some(DeathCause::PoorFood | DeathCause::ChildhoodStarvation));
        if !s.is_born() || !grievous {
            continue;
        }
        let near = |&k: &SimId| { let x = world.sim(k); x.alive && x.is_adult() && x.tribe == world.tribe.id };
        let kin = if child {
            [s.mother, s.father].into_iter().flatten().find(near)
        } else {
            s.partner.into_iter().chain(s.children.iter().copied()).chain(s.mother).chain(s.father).find(near)
        };
        if let Some(kin) = kin {
            befell(world, kin, if child { Blow::Child } else { Blow::Sickness }, Some(id));
        }
    }
}

/// A household of the active tribe brought in its harvest, `growth` the size of an average one.
pub(crate) fn reaped(world: &mut World, head: SimId, growth: f32) {
    if on(world) && growth < FAILED {
        befell(world, head, Blow::Harvest, None);
    }
}

/// A household of the active tribe lost so much of its herd this month.
pub(crate) fn herd_lost(world: &mut World, head: SimId, share: f32) {
    if on(world) && share >= DIE_OFF {
        befell(world, head, Blow::Herd, None);
    }
}

// ---- A people's month ----

/// Once a month in the active tribe: the grieving look for whom to blame.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let (tribe, month) = (world.tribe.id, world.month);
    if month.is_multiple_of(12) {
        let tribes: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
        world.witchcraft.moods.retain(|t, _| *t == tribe || tribes.contains(t));
    }
    let mut ours = Vec::new();
    world.witchcraft.pending.retain(|m| {
        if m.tribe == tribe {
            ours.push(*m);
        }
        m.tribe != tribe && month.saturating_sub(m.month) <= FORGOTTEN
    });
    let mut adults: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    if adults.is_empty() {
        return;
    }
    adults.sort_unstable();
    let n = adults.len() as f32;
    let hungry = adults.iter().filter(|&&id| world.sim(id).starvation > 0.0).count() as f32 / n;
    let mut mood = world.witchcraft.moods.get(&tribe).copied().unwrap_or_default();
    // A run of misfortune beyond the usual frightens people.
    let rate = ours.len() as f32 / n;
    let usual = mood.usual.max(LEAST_USUAL);
    mood.fear = (mood.fear * FEAR_KEPT + SHOCK * (rate - usual).max(0.0) / usual).min(MOST_FEAR);
    mood.usual = mood.usual * USUAL_KEPT + rate * (1.0 - USUAL_KEPT);
    if mood.year != month / 12 {
        (mood.year, mood.this_year) = (month / 12, 0);
    }
    for m in ours {
        let times = (1.0 + mood.fear) * (1.0 + HUNGER * hungry);
        if look_for_blame(world, &adults, m, times) {
            mood.fear = (mood.fear + SPREADS).min(MOST_FEAR);
            mood.this_year += 1;
            let wave = &mut world.stats.witchcraft.wave;
            if mood.this_year > wave.0 {
                *wave = (mood.this_year, mood.year, tribe);
            }
        }
    }
    world.witchcraft.moods.insert(tribe, mood);
}

/// Whether someone of the active tribe is not quite one of its own: carried off from elsewhere, held, or of other gods.
fn outsider(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    let t = &world.tribe;
    s.captured_from.is_some() || s.bond.is_some() || s.faith != crate::belief::NO_FAITH && t.faith != crate::belief::NO_FAITH && !pantheon::theirs(t, s.faith)
}

/// How far the grieving `family` (in order) suspect someone, and what for most of all.
fn suspicion(world: &World, family: &[SimId], id: SimId) -> (f32, Why) {
    let s = world.sim(id);
    let weigh = |g: &violence::Grudge| g.weight * if g.feud.is_some() { 1.0 + FEUD } else { 1.0 };
    let theirs = family.iter().flat_map(|&f| world.sim(f).grudges.iter()).filter(|g| g.against == id).map(weigh);
    let grudge = s.grudges.iter().filter(|g| family.binary_search(&g.against).is_ok()).map(weigh).chain(theirs).fold(0.0f32, f32::max);
    let old = (s.age.saturating_sub(ages::SENESCENCE) as f32 / (ages::DECLINE_END - ages::SENESCENCE) as f32).min(1.0);
    let name = if reputation::on(world) { (-reputation::name(world, world.tribe.id, id)).max(0.0) } else { 0.0 };
    let ill = (s.infamy + name).min(1.0);
    let parts = [(GRUDGE * grudge.min(1.0 + FEUD), Why::Grudge), (OUTSIDER * outsider(world, id) as u8 as f32, Why::Outsider), (OLD * old, Why::Old), (ILL_NAME * ill, Why::IllName)];
    let most = parts.iter().copied().fold((0.0f32, Why::Nothing), |a, b| if b.0 > a.0 { b } else { a });
    (ANYONE + parts.iter().map(|p| p.0).sum::<f32>(), if most.0 >= ANYONE { most.1 } else { Why::Nothing })
}

/// Someone grieves, or lost their harvest or herd. They may accuse someone of the active tribe, as likely as
/// `times` the usual. Whether they did.
fn look_for_blame(world: &mut World, adults: &[SimId], m: Misfortune, times: f32) -> bool {
    let kin = m.kin;
    let s = world.sim(kin);
    if crate::living::is(world, kin) || !s.alive || s.is_bound(world.month) || adults.binary_search(&kin).is_err() {
        return false;
    }
    let mut family = social::kin_of(world, kin);
    family.push(kin);
    family.sort_unstable();
    family.dedup();
    let chief = world.tribe.chief;
    let mut suspects: Vec<(SimId, f32, Why)> = Vec::new();
    for &c in adults {
        // Whoever was killed or sent away over an earlier misfortune is past suspecting.
        if !world.sim(c).alive || world.exiles.iter().any(|x| x.0 == c) || family.binary_search(&c).is_ok() || Some(c) == chief || social::close_kin(world.sim(kin), world.sim(c)) || !camp::within_reach(world, kin, c) {
            continue;
        }
        let (w, why) = suspicion(world, &family, c);
        suspects.push((c, w, why));
    }
    let Some(best) = suspects.iter().map(|x| x.1).reduce(f32::max) else { return false };
    let t = &world.tribe;
    let mut chance = ACCUSE * times * best.min(1.0) * (0.5 + 0.5 * t.customs[culture::FAITH]);
    if pantheon::jealous(world, t.faith) {
        chance *= JEALOUS;
    }
    if t.arts.law.is_some() {
        chance *= WRITTEN;
    }
    if !world.witchcraft_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    let total: f32 = suspects.iter().map(|x| x.1).sum();
    let mut x = world.witchcraft_rng.gen_range(0.0..total);
    let &(accused, _, why) = suspects.iter().find(|s| { x -= s.1; x < 0.0 }).unwrap_or(&suspects[suspects.len() - 1]);
    let w = &mut world.stats.witchcraft;
    w.accused[m.blow as usize] += 1;
    w.why[why as usize] += 1;
    let first = w.accused.iter().sum::<u32>() == 1;
    // Whatever comes of it, people remember who was accused.
    let a = world.sim_mut(accused);
    a.infamy += WHISPERS * (1.0 - a.infamy);
    reputation::spoken_of(world, world.tribe.id, accused, None, -SPOKEN);
    if first {
        let text = format!("{} blamed {} for {}, saying it was witchcraft", person(kin), person(accused), what(world, &m));
        world.chronicle(ChronicleKind::Tribe, 2, world.tribe.id, text);
    }
    hear(world, adults, &family, m, accused);
    true
}

/// What befell them, as the end of "blamed X for".
fn what(world: &World, m: &Misfortune) -> String {
    match (m.blow, m.lost) {
        (Blow::Harvest, _) => "a failed harvest".to_string(),
        (Blow::Herd, _) => "the death of their herd".to_string(),
        (_, Some(d)) => match violence::relation(world, m.kin, d) {
            Some(r) => format!("the death of {r} {}", person(d)),
            None => format!("the death of {}", person(d)),
        },
        (_, None) => "a death".to_string(),
    }
}

/// The most devout priest of the active tribe's gods, other than those given.
fn priest(world: &World, adults: &[SimId], not: &[SimId]) -> Option<SimId> {
    let t = &world.tribe;
    if t.faith == crate::belief::NO_FAITH {
        return None;
    }
    let serves = |&&p: &&SimId| { let s = world.sim(p); specialists::is_priest(s) && pantheon::theirs(t, s.faith) && !s.is_bound(world.month) && !not.contains(&p) };
    let devotion = |p: SimId| world.sim(p).norms[culture::FAITH];
    adults.iter().filter(serves).copied().max_by(|&a, &b| devotion(a).total_cmp(&devotion(b)).then(b.cmp(&a)))
}

/// Whom someone who hears an accusation holds the heaviest grudge against, among the grown-ups of the active tribe
/// who are not of the family nor their own kin, and how heavy it is.
fn enemy(world: &World, adults: &[SimId], family: &[SimId], who: SimId) -> Option<(SimId, f32)> {
    let s = world.sim(who);
    let open = |g: &&violence::Grudge| {
        let f = world.sim(g.against);
        f.alive && adults.binary_search(&g.against).is_ok() && family.binary_search(&g.against).is_err() && world.tribe.chief != Some(g.against) && !social::close_kin(s, f)
    };
    s.grudges.iter().filter(open).max_by(|a, b| a.weight.total_cmp(&b.weight).then(b.against.cmp(&a.against))).map(|g| (g.against, g.weight))
}

fn generous(world: &World, id: SimId) -> f32 {
    world.sim(id).t(Trait::Generosity) / 100.0
}

/// An accusation is heard, settled, or acted on.
fn hear(world: &mut World, adults: &[SimId], family: &[SimId], m: Misfortune, accused: SimId) {
    let not: Vec<SimId> = family.iter().copied().chain([accused]).collect();
    let fit = |id: &SimId| !not.contains(id) && adults.binary_search(id).is_ok();
    let jealous = pantheon::jealous(world, world.tribe.faith);
    let judge = courts::judge_of_law(world).filter(fit).map(|j| (Hearer::Judge, j));
    let hearer = judge.or_else(|| priest(world, adults, &not).map(|p| (Hearer::Priest, p))).or_else(|| world.tribe.chief.filter(fit).map(|c| (Hearer::Chief, c)));
    if let Some((kind, h)) = hearer {
        world.stats.witchcraft.heard[kind as usize] += 1;
        // Someone who hears it may turn it on their own enemy.
        let s = world.sim(h);
        let grasping = s.t(Trait::Ambition) / 100.0 * (1.0 - generous(world, h));
        if kind != Hearer::Judge && !crate::living::is(world, h)
            && let Some((foe, weight)) = enemy(world, adults, family, h)
            && world.witchcraft_rng.gen_bool((STEER * grasping * weight).clamp(0.0, 1.0) as f64)
        {
            steer(world, m, h, foe);
            return;
        }
        let cohesion = if kind == Hearer::Chief { world.tribe.cohesion.clamp(0.2, 1.0) } else { 1.0 };
        let zeal = if kind == Hearer::Priest && jealous { NAMES_WITCHES } else { 1.0 };
        let calm = CALM[kind as usize] * (0.5 + generous(world, h)) * cohesion * zeal;
        if crate::crime::hearing::waits(world, h) {
            let story = format!("{} blames {} for {} and calls it witchcraft. Uphold the charge and the accused must leave if free. Otherwise the family may take matters into their own hands.",
                person(m.kin), person(accused), what(world, &m));
            let stands = move |w: &World| [h, accused, m.kin].iter().all(|&i| w.sim(i).alive && w.sim(i).tribe == m.tribe)
                && !w.exiles.iter().any(|x| x.0 == accused);
            let (mut adults, family) = (adults.to_vec(), family.to_vec());
            crate::crime::hearing::plea(world, h, 4, ["Calm the family", "Let the charge stand"], story, stands, move |w, answer| {
                adults.retain(|&id| w.sim(id).alive && w.tribe.members.contains(&id));
                if !rule(w, (kind, h), m, accused, (calm, zeal), answer) { quarrel(w, &adults, &family, m, accused, hearer); }
            });
            return;
        }
        if rule(world, (kind, h), m, accused, (calm, zeal), None) { return; }
    }
    quarrel(world, adults, family, m, accused, hearer);
}

fn rule(world: &mut World, (kind, h): (Hearer, SimId), m: Misfortune, accused: SimId, (calm, zeal): (f32, f32), answer: Option<bool>) -> bool {
    if answer.map_or_else(|| world.witchcraft_rng.gen_bool(calm.clamp(0.0, 1.0) as f64), |stands| !stands) {
        world.sim_mut(h).prestige += CALMED;
        let w = &mut world.stats.witchcraft;
        w.calmed[kind as usize] += 1;
        w.won += CALMED as f64;
        return true;
    }
    if exiled(world, accused) && answer.unwrap_or_else(|| world.witchcraft_rng.gen_bool((RULES_EXILE / zeal).clamp(0.0, 1.0) as f64)) {
        world.stats.witchcraft.ruled_out += 1;
        banish(world, m, accused, Some(h));
        return true;
    }
    false
}

fn quarrel(world: &mut World, adults: &[SimId], family: &[SimId], m: Misfortune, accused: SimId, hearer: Option<(Hearer, SimId)>) {
    // The accused may pay for peace.
    let (payer, payee) = (household::larder(world, accused), household::larder(world, m.kin));
    if payer != payee && world.sim(payer).store >= PAYMENT && world.witchcraft_rng.gen_bool((COMPENSATE * generous(world, accused)).clamp(0.0, 1.0) as f64) {
        world.sim_mut(payer).store -= PAYMENT;
        world.sim_mut(payee).store += PAYMENT;
        world.stats.witchcraft.calmed[3] += 1;
        return;
    }
    // Or the family takes it into its own hands.
    let power = |ids: &mut dyn Iterator<Item = SimId>| ids.map(|id| world.sim(id).combat_power(world)).sum::<f32>();
    let own = power(&mut family.iter().copied().filter(|id| adults.binary_search(id).is_ok()));
    let theirs = power(&mut social::kin_of(world, accused).into_iter().chain([accused]).filter(|id| adults.binary_search(id).is_ok()));
    let nerve = (2.0 * own / (own + theirs).max(1.0)).min(2.0);
    let hunger = world.sim(m.kin).starvation.clamp(0.0, 1.0);
    let law = if world.tribe.arts.law.is_some() { LAW_RESTRAINS } else { 1.0 };
    let kill = KILL * (0.5 + world.tribe.customs[culture::HARSHNESS]) * nerve * (1.0 + hunger) * law * crate::lifetimes::mortal(world) as f32;
    if world.witchcraft_rng.gen_bool(kill.clamp(0.0, 1.0) as f64) {
        let context = format!("blaming them for {}", what(world, &m));
        world.kill_by(accused, DeathCause::Witch, Some(m.kin), Some(context));
        world.stats.witchcraft.killed += 1;
        if let Some((_, h)) = hearer {
            world.sim_mut(h).prestige -= SHAMED;
            world.stats.witchcraft.lost += SHAMED as f64;
        }
        return;
    }
    if exiled(world, accused) && world.witchcraft_rng.gen_bool((DRIVE * nerve.min(1.0)).clamp(0.0, 1.0) as f64) {
        world.stats.witchcraft.driven_out += 1;
        banish(world, m, accused, None);
        return;
    }
    world.stats.witchcraft.suspected += 1;
    for &f in family {
        if adults.binary_search(&f).is_ok() {
            let care = SUSPECTED * if f == m.kin { 1.0 } else { social::kin_bias(world.sim(f)) };
            violence::resent(world, f, accused, care, Cause::Bewitched);
        }
    }
}

/// Whether someone of the active tribe can be sent away from it.
fn exiled(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    world.tribe.chief != Some(id) && !s.is_bound(world.month) && s.bond.is_none() && !world.exiles.iter().any(|x| x.0 == id)
}

/// Whoever heard it turns the blame on an enemy of their own, and has them sent away.
fn steer(world: &mut World, m: Misfortune, h: SimId, foe: SimId) {
    world.sim_mut(h).prestige += STEERED;
    let w = &mut world.stats.witchcraft;
    w.steered += 1;
    w.won += STEERED as f64;
    let a = world.sim_mut(foe);
    a.infamy += WHISPERS * (1.0 - a.infamy);
    for k in social::kin_of(world, foe) {
        violence::resent(world, k, h, WRONGED * social::kin_bias(world.sim(k)), Cause::Judged);
    }
    let text = format!("{} turned the blame for {} on {}, an enemy of theirs", person(h), what(world, &m), person(foe));
    world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
    if exiled(world, foe) {
        world.stats.witchcraft.ruled_out += 1;
        banish(world, m, foe, Some(h));
    } else {
        world.stats.witchcraft.suspected += 1;
        violence::resent(world, m.kin, foe, SUSPECTED, Cause::Bewitched);
    }
}

/// The accused is driven out of the active tribe, by a ruling or by the grieving family.
fn banish(world: &mut World, m: Misfortune, accused: SimId, by: Option<SimId>) {
    world.exiles.push((accused, world.tribe.id));
    let blamed = by.unwrap_or(m.kin);
    violence::resent(world, accused, blamed, WRONGED, Cause::Judged);
    for k in social::kin_of(world, accused) {
        violence::resent(world, k, blamed, WRONGED * social::kin_bias(world.sim(k)), Cause::Judged);
    }
    let how = match by {
        Some(h) => format!("{} ruled that {} must go", person(h), person(accused)),
        None => format!("{} was driven out", person(accused)),
    };
    let text = format!("The kin of {} blamed {} for {}, and {how}", person(m.kin), person(accused), what(world, &m));
    world.chronicle(ChronicleKind::Blood, 1, world.tribe.id, text);
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub misfortunes: u32,
    pub accused: u32,
    pub calmed: u32,
    pub exiled: u32,
    pub killed: u32,
}

pub(crate) const CSV_HEAD: &str = ",misfortunes,witch_accusations,witch_calmed,witches_exiled,witches_killed";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{}", self.misfortunes, self.accused, self.calmed, self.exiled, self.killed)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.witchcraft;
    Year {
        misfortunes: t.misfortunes.iter().sum(),
        accused: t.accused.iter().sum(),
        calmed: t.calmed.iter().sum(),
        exiled: t.ruled_out + t.driven_out,
        killed: t.killed,
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.witchcraft;
    let [sick, child, harvest, herd] = t.misfortunes;
    let [a_sick, a_child, a_harvest, a_herd] = t.accused;
    let [grudge, outsider, old, ill, none] = t.why;
    let [by_judge, by_priest, by_chief] = t.heard;
    let [c_judge, c_priest, c_chief, paid] = t.calmed;
    let wave = if t.wave.0 > 0 { format!("; at most {} among one people in a year, in year {}", t.wave.0, t.wave.1) } else { String::new() };
    format!(
        "Witchcraft: {} accusations after {} misfortunes ({a_sick} of {sick} grown-ups' deaths of sickness, {a_child} of {child} children's deaths, {a_harvest} of {harvest} failed harvests, {a_herd} of {herd} herds that died off), against {grudge} with a grudge, {outsider} from elsewhere, {old} old, {ill} with a bad name and {none} others; {by_judge} heard by judges ({c_judge} thrown out), {by_priest} by priests ({c_priest} calmed), {by_chief} by chiefs ({c_chief} calmed), {} turned on an enemy of whoever heard it; {paid} settled by a payment; {} ruled out and {} driven out by the grieving, {} killed, {} only held against them; {:.0} standing won and {:.0} lost by those who heard them{wave}",
        t.accused.iter().sum::<u32>(),
        t.misfortunes.iter().sum::<u32>(),
        t.steered,
        t.ruled_out,
        t.driven_out,
        t.killed,
        t.suspected,
        t.won,
        t.lost
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for m in &world.witchcraft.pending {
        [m.tribe, m.kin, m.blow as u32, m.lost.unwrap_or(u32::MAX), m.month].into_iter().for_each(&mut mix);
    }
    for (&t, m) in &world.witchcraft.moods {
        [t, m.fear.to_bits(), m.usual.to_bits(), m.year, m.this_year].into_iter().for_each(&mut mix);
    }
    let draws = world.witchcraft_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// One people of `n` grown-ups of middling traits, all in one camp, with witchcraft on or off.
    fn people_of(n: u32, on: bool, seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, crime: true, witchcraft: on, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        w.witchcraft_rng = rand::SeedableRng::seed_from_u64(seed);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        for &p in &m {
            for t in Trait::ALL {
                w.sim_mut(p).traits.set(t, 50.0);
            }
            let s = w.sim_mut(p);
            (s.age, s.partner, s.mother, s.father, s.camp, s.starvation, s.patron, s.store, s.infamy) = (30 * 12, None, None, None, 0, 0.0, None, 5.0, 0.0);
            s.children.clear();
            s.grudges.clear();
        }
        w.tribe.chief = None;
        (w, m)
    }

    /// `m[1]` is the mother of `m[2]`, a small child who dies of a sickness.
    fn a_child_dies(w: &mut World, m: &[SimId]) {
        w.sim_mut(m[2]).age = 4 * 12;
        w.sim_mut(m[2]).mother = Some(m[1]);
        w.sim_mut(m[1]).children.push(m[2]);
        w.kill(m[2], DeathCause::Sickness);
        mourned(w, &[m[2]]);
    }

    #[test]
    fn the_chief_can_dismiss_an_accusation_of_witchcraft() {
        use crate::living::{self, Deed::*};
        let (mut w, m) = people_of(12, true, 5);
        w.tribe.chief = Some(m[0]);
        living::play_here(&mut w, m[0]);
        let loss = Misfortune { tribe: w.tribe.id, kin: m[1], blow: Blow::Harvest, lost: None, month: w.month };
        hear(&mut w, &m, &[m[1]], loss, m[3]);
        assert_eq!(w.stats.witchcraft.calmed, [0; 4]);
        w.activate(0);
        living::offered(&w, Acquit(1));
        living::act(&mut w, crate::god::Act::Do(Acquit(1))).unwrap();
        assert_eq!(w.stats.witchcraft.calmed[Hearer::Chief as usize], 1);
    }

    #[test]
    fn whoever_is_played_neither_accuses_nor_turns_blame_on_an_enemy() {
        let (mut w, m) = people_of(12, true, 5);
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).grudges.push(violence::Grudge { against: m[7], weight: 1.0, cause: Cause::Eclipsed, feud: None });
        w.sim_mut(m[1]).grudges.push(violence::Grudge { against: m[3], weight: 1.0, cause: Cause::Robbed, feud: None });
        w.tribe.customs[culture::FAITH] = 1.0;
        crate::living::play_here(&mut w, m[1]);
        hard_times(&mut w, &m, 300);
        assert_eq!(w.stats.witchcraft.accused.iter().sum::<u32>(), 0);
        crate::living::play_here(&mut w, m[0]);
        hard_times(&mut w, &m, 300);
        assert_eq!(w.stats.witchcraft.steered, 0);
    }

    #[test]
    fn a_child_lost_to_a_sickness_leaves_a_mother_to_grieve() {
        let (mut w, m) = people_of(6, true, 1);
        a_child_dies(&mut w, &m);
        assert_eq!(w.witchcraft.pending.len(), 1);
        let p = w.witchcraft.pending[0];
        assert_eq!((p.kin, p.blow, p.lost), (m[1], Blow::Child, Some(m[2])));
        // Nobody blames anyone for a death of old age, nor for a harvest that came in well.
        w.kill(m[3], DeathCause::OldAge);
        mourned(&mut w, &[m[3]]);
        reaped(&mut w, m[4], 0.9);
        herd_lost(&mut w, m[4], 0.05);
        assert_eq!(w.witchcraft.pending.len(), 1);
        reaped(&mut w, m[4], 0.2);
        herd_lost(&mut w, m[5], 0.5);
        assert_eq!(w.witchcraft.pending.iter().map(|p| p.blow).collect::<Vec<_>>(), vec![Blow::Child, Blow::Harvest, Blow::Herd]);
        assert_eq!(w.stats.witchcraft.misfortunes, [0, 1, 1, 1]);
    }

    #[test]
    fn suspicion_falls_on_enemies_strangers_the_old_and_the_ill_named() {
        let (mut w, m) = people_of(8, true, 2);
        let family = vec![m[1]];
        let plain = suspicion(&w, &family, m[2]).0;
        assert_eq!(suspicion(&w, &family, m[2]).1, Why::Nothing);
        w.sim_mut(m[1]).grudges.push(violence::Grudge { against: m[3], weight: 0.8, cause: Cause::Robbed, feud: None });
        w.sim_mut(m[4]).age = 65 * 12;
        w.sim_mut(m[5]).captured_from = Some((m[0], 0));
        w.sim_mut(m[6]).infamy = 0.7;
        for (who, why) in [(m[3], Why::Grudge), (m[4], Why::Old), (m[5], Why::Outsider), (m[6], Why::IllName)] {
            let (weight, found) = suspicion(&w, &family, who);
            assert!(weight > 3.0 * plain, "{why:?}: {weight} against {plain}");
            assert_eq!(found, why);
        }
        // A grudge in a feud weighs more.
        let before = suspicion(&w, &family, m[3]).0;
        w.sim_mut(m[1]).grudges[0].feud = Some((0, 0));
        assert!(suspicion(&w, &family, m[3]).0 > before);
    }

    /// Many misfortunes befall `m[1]`, with the people as frightened as can be.
    fn hard_times(w: &mut World, m: &[SimId], months: u32) {
        let mut adults: Vec<SimId> = m.to_vec();
        adults.sort_unstable();
        for _ in 0..months {
            let misfortune = Misfortune { tribe: w.tribe.id, kin: m[1], blow: Blow::Harvest, lost: None, month: w.month };
            look_for_blame(w, &adults, misfortune, 1.0 + MOST_FEAR);
            // Whoever was driven out or killed is gone before the next.
            w.exiles.clear();
            for &p in m {
                let s = w.sim_mut(p);
                if !s.alive {
                    (s.alive, s.death) = (true, None);
                }
            }
        }
    }

    #[test]
    fn every_accusation_ends_somehow() {
        let (mut w, m) = people_of(12, true, 3);
        w.tribe.customs[culture::FAITH] = 1.0;
        w.sim_mut(m[1]).grudges.push(violence::Grudge { against: m[3], weight: 1.0, cause: Cause::Robbed, feud: None });
        hard_times(&mut w, &m, 300);
        let t = w.stats.witchcraft.clone();
        let accused: u32 = t.accused.iter().sum();
        assert!(accused > 20, "{t:?}");
        assert_eq!(accused, t.calmed.iter().sum::<u32>() + t.ruled_out + t.driven_out + t.killed + t.suspected, "{t:?}");
        assert!(t.killed > 0 && t.driven_out > 0, "with nobody to hear it, the family acts: {t:?}");
        assert_eq!(t.heard, [0, 0, 0], "nobody heard any of it");
        assert!(t.why[Why::Grudge as usize] > accused / 4, "the one they had a grudge against first of all: {t:?}");
        assert_eq!(w.stats.deaths[DeathCause::Witch as usize], t.killed);
        assert!(w.sim(m[3]).infamy > 0.0);
    }

    #[test]
    fn a_generous_chief_calms_it_and_is_looked_up_to() {
        let (mut w, m) = people_of(12, true, 4);
        w.tribe.chief = Some(m[0]);
        w.tribe.cohesion = 1.0;
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 100.0);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 0.0);
        let before = w.sim(m[0]).prestige;
        hard_times(&mut w, &m, 300);
        let t = w.stats.witchcraft.clone();
        let accused: u32 = t.accused.iter().sum();
        assert_eq!(t.heard[Hearer::Chief as usize], accused);
        assert!(t.calmed[Hearer::Chief as usize] > accused / 2, "{t:?}");
        assert!(w.sim(m[0]).prestige > before);
        assert_eq!(t.steered, 0, "a chief who wants nothing for themselves turns it on nobody");
    }

    #[test]
    fn a_grasping_chief_turns_the_blame_on_an_enemy() {
        let (mut w, m) = people_of(12, true, 5);
        w.tribe.chief = Some(m[0]);
        w.sim_mut(m[0]).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[0]).grudges.push(violence::Grudge { against: m[7], weight: 1.0, cause: Cause::Eclipsed, feud: None });
        w.sim_mut(m[1]).grudges.push(violence::Grudge { against: m[3], weight: 1.0, cause: Cause::Robbed, feud: None });
        w.tribe.customs[culture::FAITH] = 1.0;
        hard_times(&mut w, &m, 300);
        let t = w.stats.witchcraft.clone();
        assert!(t.steered > 0, "{t:?}");
        assert!(w.sim(m[7]).infamy > 0.0);
        assert!(w.chronicle.iter().any(|e| e.text.contains("an enemy of theirs")));
    }

    #[test]
    fn whoever_is_killed_as_a_witch_is_mourned_by_their_kin() {
        let (mut w, m) = people_of(6, true, 6);
        w.sim_mut(m[3]).mother = Some(m[4]);
        w.sim_mut(m[4]).children.push(m[3]);
        w.kill_by(m[3], DeathCause::Witch, Some(m[1]), Some("blaming them for a failed harvest".to_string()));
        assert!(w.sim(m[4]).grudges.iter().any(|g| g.against == m[1] && g.cause == Cause::Killed(m[3])), "a mother who would avenge her son");
        assert!(w.chronicle.iter().any(|e| e.text.contains("as a witch")));
    }

    #[test]
    fn a_run_of_deaths_frightens_people() {
        let (mut w, m) = people_of(20, true, 7);
        w.month = 1;
        tribe_month(&mut w);
        let calm = w.witchcraft.moods[&w.tribe.id].fear;
        for &p in &m[10..16] {
            befell(&mut w, p, Blow::Sickness, None);
        }
        tribe_month(&mut w);
        assert!(w.witchcraft.moods[&w.tribe.id].fear > calm + 1.0);
        assert!(w.witchcraft.pending.is_empty(), "every misfortune was looked into");
    }

    #[test]
    fn switched_off_nothing_is_recorded_and_nothing_drawn() {
        let (mut w, m) = people_of(8, false, 8);
        a_child_dies(&mut w, &m);
        reaped(&mut w, m[4], 0.0);
        herd_lost(&mut w, m[4], 1.0);
        tribe_month(&mut w);
        assert!(w.witchcraft.pending.is_empty() && w.witchcraft.moods.is_empty());
        assert_eq!(w.witchcraft_rng.get_word_pos(), 0);
        assert_eq!(w.stats.witchcraft, Tally::default());
    }
}
