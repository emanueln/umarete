//! Generals: who leads a host, and how well.
//!
//! Numbers, bronze and horses decide most battles (see `intertribal::battle`), but two hosts
//! of the same size do not fight alike. One is led onto the high ground, waits for the
//! others to tire, keeps its line together and knows when to pull back; the other is not.
//!
//! **The art.** Leading a host is learned in the field. Each battle teaches whoever led a
//! side, more if it was a big one, and a beaten leader learns nearly as much as a victor. A
//! quick mind learns faster and reads the ground better from the first day. What is not used
//! rusts, and old age takes it in the end. Captains and officers who fight under a better
//! leader pick some of it up from them.
//!
//! **Who leads.** A ruler on the field gives the command to whoever they trust most to win:
//! themself, kin, a favourite who owes them everything, or the most tried leader they have.
//! What they weigh is how able each one is (a clever ruler sees ability more clearly), how
//! far they trust them, and how far they fear them: an ambitious general with victories to
//! their name and no tie to the ruler is a rival with a host at their back. An ambitious
//! ruler would rather lead themself; an old one would rather not. Without a ruler on the
//! field, whoever is most tried leads.
//!
//! **In battle** the better-led side fights up to `EDGE` harder, and a beaten host under a
//! good leader gets away with fewer dead. The rest is numbers and arms.
//!
//! **Renown.** A victory brings its leader prestige, more against a bigger host, and in time
//! a name (the Victorious, the Fox). A ruler's general who is famous, ambitious and not
//! bound to them by loyalty or kinship, or one passed over who bears a grudge for it, may go
//! for the seat (see `civil`), sooner with a standing army they command (see `armies`). Those
//! who fought under someone follow them in a war over the seat as if sworn to them, the more so
//! the more victories they were led to, and remember the most famous leader they had.
//!
//! Rolls are on `World::generals_rng`. `--no-generals` turns it off.

use crate::armies;
use crate::civil::{self, Spark};
use crate::epithets::{self, Epithet};
use crate::genes::Trait;
use crate::hosts;
use crate::sim::SimId;
use crate::social;
use crate::violence::{self, Cause};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

/// How much harder a host led by a perfect master fights than one led by someone who knows
/// nothing of war, and how much a quick mind is worth before any battle.
const EDGE: f32 = 0.3;
const TALENT: f32 = 0.2;
/// Share of the beaten who would have fallen that a perfect master gets away.
const RETREAT: f64 = 0.3;
/// Share of what is left to learn that one battle of `FULL` fighters or more teaches whoever led a
/// side, as a share of what a victory teaches a defeat does, and the least a skirmish teaches.
const LEARN: f32 = 0.08;
const FULL: f32 = 40.0;
const SKIRMISH: f32 = 0.2;
const DEFEAT: f32 = 0.8;
/// What a captain under someone else learns of what the leader does, what they pick up from a
/// better leader, and how many of them learn in a battle.
const UNDER: f32 = 0.3;
const TAUGHT: f32 = 0.1;
const SUBS: usize = 6;
/// How much better one side has to be led for it to count, and the prestige of a victory.
const UNEVEN: f32 = 0.1;
const GLORY: f32 = 1.5;
/// Years without a battle after which the art rusts, by this share a year, and the age from which
/// years take it whatever one does.
const IDLE: u32 = 5;
const RUST: f32 = 0.05;
const OLD: u32 = 660;
/// What a ruler weighs: ability, trust, fear, the glory of leading in person, and keeping who leads
/// already; and from what age a ruler would rather stay behind the line, by this much a year.
const ABLE: f32 = 1.0;
const TRUST: f32 = 0.5;
const FEAR: f32 = 0.8;
const GLORY_SELF: f32 = 0.5;
const STAY: f32 = 0.1;
const ELDER: u32 = 540;
const STIFF: f32 = 0.03;
/// Monthly chance that a general as famous, ambitious and disloyal as can be goes for the seat, and
/// how much more with a standing army behind them. Fewer victories than this, and nobody follows them.
const RISE: f64 = 0.05;
const ARMY_BEHIND: f64 = 2.0;
const FAMOUS: u16 = 2;
/// How hard a general who won battles takes it to be passed over, and how much harder for each
/// victory, up to six.
const SLIGHT: f32 = 0.2;
const SLIGHT_EACH: f32 = 0.1;

/// What someone knows of leading a host and has done with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leader {
    /// 0 to 1.
    pub skill: f32,
    /// Battles led, won, and won against a bigger host.
    pub led: u16,
    pub won: u16,
    pub upsets: u16,
    /// Month of the last battle they fought in as a leader.
    pub last: u32,
    /// Whether they ever led for another ruler, and have since come to a seat of their own.
    pub served: bool,
    pub seated: bool,
}

/// Everyone who has led a host, and whom each ruler has given the command to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Generals {
    pub leaders: BTreeMap<SimId, Leader>,
    /// By tribe id: the general and the ruler who gave them the command.
    pub appointed: BTreeMap<u32, (SimId, SimId)>,
    /// The most famous leader of their own people each fighter has fought under.
    pub under: BTreeMap<SimId, SimId>,
    /// What the chronicle is to tell of at the end of the month.
    notes: Vec<(u32, u8, String)>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Commands a ruler gave: to themself, to kin, to a favourite, to the most tried.
    pub commands: [u32; 4],
    /// Battles fought, those where one side was better led, and those of them it won, and won
    /// with fewer.
    pub battles: u32,
    pub uneven: u32,
    pub better_won: u32,
    pub upsets: u32,
    /// Captains who learned from a better leader, and generals who won battles and were passed over.
    pub taught: u32,
    pub dismissed: u32,
    /// Generals who made up their mind to go for their ruler's seat, those who found enough behind
    /// them to go to war for it, and who came to a seat of their own.
    pub dared: u32,
    pub rose: u32,
    pub seated: u32,
    /// The most anyone has known of the art, who, and their battles and victories then.
    pub best: f32,
    pub best_by: Option<SimId>,
    pub best_record: (u16, u16),
}

const KINDS: [&str; 4] = ["themselves", "kin", "favourites", "the most tried"];

pub(crate) fn on(world: &World) -> bool {
    world.cfg.generals
}

/// What someone has learned of leading a host.
pub(crate) fn known(world: &World, id: SimId) -> f32 {
    world.generals.leaders.get(&id).map_or(0.0, |l| l.skill)
}

/// How well someone leads a host now: what they have learned, and their wits.
pub(crate) fn art(world: &World, id: SimId) -> f32 {
    let wits = world.sim(id).t(Trait::Intelligence) / 100.0 - 0.5;
    (known(world, id) + TALENT * wits).clamp(0.0, 1.0)
}

/// How far someone who fought under `leader` would follow them against anyone, next to one sworn
/// to them: more the more victories they led them to.
pub(crate) fn follows(world: &World, id: SimId, leader: SimId) -> f32 {
    if world.generals.under.get(&id) != Some(&leader) {
        return 0.0;
    }
    let won = world.generals.leaders.get(&leader).map_or(0, |l| l.won) as f32;
    let follows = 0.5 + 0.5 * won / (won + 4.0);
    if crate::honors::triumphed(world, leader) { (follows + crate::honors::DEVOTED).min(1.0) } else { follows }
}

/// How much harder a host fights for being led by `by`.
pub(crate) fn lead(world: &World, by: Option<SimId>) -> f32 {
    by.map_or(1.0, |id| 1.0 + EDGE * art(world, id))
}

/// Share of the beaten who fall, next to an unled host, when `by` leads them away.
pub(crate) fn retreat(world: &World, by: Option<SimId>) -> f64 {
    by.map_or(1.0, |id| 1.0 - RETREAT * art(world, id) as f64)
}

// ---- Who leads ----

/// Who leads each side onto the field.
pub(crate) fn take_field(world: &mut World, sides: [&[SimId]; 2]) -> [Option<SimId>; 2] {
    [commander(world, sides[0]), commander(world, sides[1])]
}

/// A side's ruler gives the command, or their general leads, or whoever is most tried.
fn commander(world: &mut World, side: &[SimId]) -> Option<SimId> {
    let &first = side.first()?;
    let tribe = world.sim(first).tribe;
    let chief = hosts::people(world, tribe).and_then(|t| t.chief).filter(|&c| world.sim(c).alive);
    if let Some(ruler) = chief.filter(|c| side.contains(c)) {
        return Some(appoint(world, tribe, ruler, side));
    }
    // Where citizens choose their officers, one of them who is there leads (see `citizens`).
    if let Some(m) = crate::citizens::magistrate(world, tribe, side) {
        return Some(m);
    }
    // The marshal's place is with the host when the ruler's is not (see `honors`).
    if let Some(m) = crate::honors::holder(world, tribe, crate::honors::Post::Marshal).filter(|m| side.contains(m)) {
        return Some(m);
    }
    if let Some(&(general, by)) = world.generals.appointed.get(&tribe)
        && Some(by) == chief
        && world.sim(general).alive
        && side.contains(&general)
    {
        return Some(general);
    }
    let alive = side.iter().copied().filter(|&id| world.sim(id).alive);
    alive.map(|id| (art(world, id), id)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1)
}

/// Whether someone could be given the command by `ruler`: they have led before, or are close to
/// the ruler, or lead others already.
fn could_lead(world: &World, tribe: u32, ruler: SimId, id: SimId) -> bool {
    let (s, r) = (world.sim(id), world.sim(ruler));
    let close = social::close_kin(s, r) || s.patron == Some(ruler) || s.retainer_of == Some(ruler);
    s.alive
        && s.is_adult()
        && s.tribe == tribe
        && !s.is_bound(world.month)
        && (close || world.generals.leaders.contains_key(&id) || warbands::led_by(world, id).is_some() || armies::officer(world, tribe, id))
}

/// How far `ruler` trusts someone with a host.
pub(crate) fn trust(world: &World, ruler: SimId, id: SimId) -> f32 {
    let (s, r) = (world.sim(id), world.sim(ruler));
    let mut tie: f32 = 0.0;
    if social::close_kin(s, r) {
        tie = 0.3 + 0.6 * social::kin_bias(r);
    }
    if s.patron == Some(ruler) || s.retainer_of == Some(ruler) {
        tie = tie.max(0.5);
    }
    if warbands::led_by(world, ruler).is_some() && warbands::comrades(world, id, ruler) {
        tie = tie.max(0.3);
    }
    tie + 0.4 * s.t(Trait::Loyalty) / 100.0
}

/// How far `ruler` fears what someone could do with a host and a name.
pub(crate) fn fear(world: &World, ruler: SimId, id: SimId) -> f32 {
    let (s, r) = (world.sim(id), world.sim(ruler));
    let won = world.generals.leaders.get(&id).map_or(0, |l| l.won) as f32;
    let fame = won / (won + 4.0);
    let kin = if social::close_kin(s, r) { 1.0 - 0.5 * social::kin_bias(r) } else { 1.0 };
    s.t(Trait::Ambition) / 100.0 * (fame + 0.5 * art(world, id)) * (1.0 - 0.6 * s.t(Trait::Loyalty) / 100.0) * kin
}

/// What `ruler` thinks of giving someone the command.
fn worth(world: &World, ruler: SimId, id: SimId) -> f32 {
    let r = world.sim(ruler);
    let able = ABLE * (0.5 + r.t(Trait::Intelligence) / 100.0) * art(world, id);
    if id == ruler {
        let years = r.age.saturating_sub(ELDER) as f32 / 12.0;
        return able + GLORY_SELF * (0.3 + 0.7 * r.t(Trait::Ambition) / 100.0) - STIFF * years;
    }
    let worth = able + TRUST * trust(world, ruler, id) - FEAR * fear(world, ruler, id);
    if crate::honors::holder(world, r.tribe, crate::honors::Post::Marshal) == Some(id) { worth + crate::honors::MARSHAL } else { worth }
}

/// `ruler` gives the command of a side to whoever they think best of.
fn appoint(world: &mut World, tribe: u32, ruler: SimId, side: &[SimId]) -> SimId {
    let before = world.generals.appointed.get(&tribe).copied();
    let mut best = (worth(world, ruler, ruler) + if before == Some((ruler, ruler)) { STAY } else { 0.0 }, ruler);
    let mut ablest = (art(world, ruler), ruler);
    for &id in side {
        if id == ruler || !could_lead(world, tribe, ruler, id) {
            continue;
        }
        let score = worth(world, ruler, id) + if before == Some((id, ruler)) { STAY } else { 0.0 };
        if score > best.0 || score == best.0 && id < best.1 {
            best = (score, id);
        }
        let a = art(world, id);
        if a > ablest.0 || a == ablest.0 && id < ablest.1 {
            ablest = (a, id);
        }
    }
    let general = best.1;
    if before == Some((general, ruler)) {
        return general;
    }
    world.generals.appointed.insert(tribe, (general, ruler));
    // One who won battles for this ruler and is passed over does not forget it.
    if let Some((old, by)) = before.filter(|&(old, by)| by == ruler && old != ruler && world.sim(old).alive) {
        let won = world.generals.leaders.get(&old).map_or(0, |l| l.won);
        if won > 0 {
            let sting = (SLIGHT + SLIGHT_EACH * won.min(6) as f32) * (0.5 + world.sim(old).t(Trait::Ambition) / 100.0);
            violence::resent(world, old, by, sting, Cause::Dismissed);
            world.stats.generals.dismissed += 1;
        }
    }
    let (s, r) = (world.sim(general), world.sim(ruler));
    let kind = if general == ruler {
        0
    } else if social::close_kin(s, r) {
        1
    } else if general == ablest.1 {
        3
    } else {
        2
    };
    world.stats.generals.commands[kind] += 1;
    if general != ruler {
        world.generals.leaders.entry(general).or_default().served = true;
        let led = world.generals.leaders.get(&general).map_or(0, |l| l.won);
        let why = match kind {
            1 => " of their own blood".to_string(),
            3 if led > 0 => format!(", who had won {led} battle{}", if led == 1 { "" } else { "s" }),
            3 => ", the ablest they had".to_string(),
            _ => ", whom they trusted".to_string(),
        };
        let text = format!("{} gave command of the host of the {} to {}{why}", person(ruler), people(tribe), person(general));
        world.generals.notes.push((tribe, 1, text));
    }
    general
}

// ---- What a battle teaches ----

/// The battle is over: whoever led learns from it, and the victor is talked of. `first_won` is
/// whether the first side won.
pub(crate) fn fought(world: &mut World, led: [Option<SimId>; 2], sides: [&[SimId]; 2], first_won: bool) {
    let winner = (!first_won) as usize;
    let n = [sides[0].len(), sides[1].len()];
    let arts = led.map(|c| c.map_or(0.0, |id| art(world, id)));
    let t = &mut world.stats.generals;
    t.battles += 1;
    if (arts[0] - arts[1]).abs() >= UNEVEN {
        t.uneven += 1;
        let better = (arts[1] > arts[0]) as usize;
        if better == winner {
            t.better_won += 1;
            t.upsets += (n[winner] < n[1 - winner]) as u32;
        }
    }
    let size = ((n[0] + n[1]) as f32 / FULL).clamp(SKIRMISH, 1.0);
    let between_peoples = match led {
        [Some(a), Some(b)] => world.sim(a).tribe != world.sim(b).tribe,
        _ => false,
    };
    for k in 0..2 {
        let Some(id) = led[k].filter(|&id| world.sim(id).alive) else { continue };
        let won = k == winner;
        let upset = won && n[k] < n[1 - k];
        let lesson = LEARN * size * (0.5 + world.sim(id).t(Trait::Intelligence) / 100.0) * if won { 1.0 } else { DEFEAT };
        let month = world.month;
        let l = world.generals.leaders.entry(id).or_default();
        l.skill += lesson.min(1.0) * (1.0 - l.skill);
        l.led = l.led.saturating_add(1);
        l.won = l.won.saturating_add(won as u16);
        l.upsets = l.upsets.saturating_add(upset as u16);
        l.last = month;
        let l = *l;
        let t = &mut world.stats.generals;
        if l.skill > t.best {
            (t.best, t.best_by, t.best_record) = (l.skill, Some(id), (l.led, l.won));
        }
        teach(world, id, sides[k], lesson);
        // Each remembers the most famous leader they have fought under.
        let tribe = world.sim(id).tribe;
        for &x in sides[k] {
            if x == id || !world.sim(x).alive || world.sim(x).tribe != tribe {
                continue;
            }
            let before = world.generals.under.get(&x).filter(|&&by| world.sim(by).alive).and_then(|by| world.generals.leaders.get(by)).map_or(0, |b| b.won);
            if l.won >= before {
                world.generals.under.insert(x, id);
            }
        }
        if !won {
            continue;
        }
        let odds = (n[1 - k] as f32 / n[k].max(1) as f32).clamp(0.5, 3.0);
        world.sim_mut(id).prestige += GLORY * odds;
        if !between_peoples {
            continue;
        }
        crate::honors::won(world, id, n[1 - k] as u32);
        if l.won >= 5 {
            epithets::consider(world, id, Epithet::Victorious);
        }
        if l.upsets >= 2 {
            epithets::consider(world, id, Epithet::Fox);
        }
        if upset && l.won >= 3 && n[1 - k] >= 10 {
            let tribe = world.sim(id).tribe;
            let text = format!("{} led {} of the {} against a host of {} and won", person(id), n[k], people(tribe), n[1 - k]);
            world.generals.notes.push((tribe, 2, text));
        }
    }
}

/// Captains and officers who fought under `by` learn some of what they did, and more from a
/// better leader than themselves.
fn teach(world: &mut World, by: SimId, side: &[SimId], lesson: f32) {
    let tribe = world.sim(by).tribe;
    let master = art(world, by);
    let under: Vec<SimId> = side
        .iter()
        .copied()
        .filter(|&id| id != by && world.sim(id).alive && world.sim(id).tribe == tribe && (warbands::led_by(world, id).is_some() || armies::officer(world, tribe, id)))
        .take(SUBS)
        .collect();
    for id in under {
        let l = world.generals.leaders.entry(id).or_default();
        let shown = TAUGHT * (master - l.skill).max(0.0);
        l.skill += (UNDER * lesson + shown).min(1.0) * (1.0 - l.skill);
        world.stats.generals.taught += (shown > 0.01) as u32;
    }
}

// ---- Over time ----

/// The end of a month: the chronicle hears of commands given and battles won.
pub(crate) fn month(world: &mut World) {
    for (tribe, rank, text) in std::mem::take(&mut world.generals.notes) {
        world.chronicle(ChronicleKind::War, rank, tribe, text);
    }
}

/// Once a year: the dead are forgotten, the idle and the old lose what they knew, and those
/// who led for another ruler and now have a seat of their own are counted.
pub(crate) fn year(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    let mut leaders = std::mem::take(&mut world.generals.leaders);
    leaders.retain(|&id, l| {
        let s = world.sim(id);
        if !s.alive {
            return false;
        }
        if month.saturating_sub(l.last) >= IDLE * 12 {
            l.skill *= 1.0 - RUST;
        }
        if s.age >= OLD {
            l.skill *= 1.0 - RUST;
        }
        true
    });
    let seats: Vec<SimId> = world.tribes.iter().filter(|t| t.outcast.is_none()).filter_map(|t| t.chief).collect();
    for c in seats {
        if let Some(l) = leaders.get_mut(&c).filter(|l| l.served && !l.seated) {
            l.seated = true;
            world.stats.generals.seated += 1;
        }
    }
    world.generals.leaders = leaders;
    let mut under = std::mem::take(&mut world.generals.under);
    under.retain(|&x, &mut by| world.sim(x).alive && world.sim(by).alive);
    world.generals.under = under;
    let tribes: Vec<u32> = world.generals.appointed.keys().copied().collect();
    for t in tribes {
        let gone = world.tribe_index(t).is_none_or(|i| world.tribes[i].chief != world.generals.appointed.get(&t).map(|a| a.1));
        if gone {
            world.generals.appointed.remove(&t);
        }
    }
}

/// A general who led for the ruler, famous, ambitious and not bound to them, or passed over and
/// bearing a grudge for it, may go to war for the seat. The tribe is the active one.
pub(crate) fn rising(world: &mut World) {
    if !on(world) || !civil::on(world) {
        return;
    }
    let tribe = world.tribe.id;
    let Some(ruler) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    let appointed = world.generals.appointed.get(&tribe).filter(|a| a.1 == ruler).map(|a| a.0);
    let famous: Vec<(SimId, u16)> = world.generals.leaders.iter().filter(|&(&id, l)| id != ruler && l.won >= FAMOUS && (l.served || Some(id) == appointed)).map(|(&id, l)| (id, l.won)).collect();
    for (general, won) in famous {
        let g = world.sim(general);
        if crate::living::is(world, general) || !g.alive || g.tribe != tribe || !g.is_adult() || g.is_bound(world.month) || !world.tribe.members.contains(&general) {
            continue;
        }
        let r = world.sim(ruler);
        let fame = won as f32 / (won as f32 + 4.0);
        let drive = ((g.t(Trait::Ambition) - 50.0) / 50.0).max(0.0);
        let bound = 1.0 - g.t(Trait::Loyalty) / 100.0;
        let kin = if social::close_kin(g, r) { 1.0 - social::kin_bias(g) } else { 1.0 };
        let grudge = g.grudges.iter().find(|x| x.against == ruler).map_or(0.0, |x| x.weight);
        let army = if armies::commander_of(world, tribe) == Some(general) { ARMY_BEHIND } else { 1.0 };
        let chance = RISE * (fame * drive * bound * kin * (1.0 + g.grievance.clamp(0.0, 1.0) + grudge)) as f64 * army;
        if chance <= 0.0 || !world.generals_rng.gen_bool(chance.min(1.0)) {
            continue;
        }
        world.stats.generals.dared += 1;
        let was = world.tribe.state.regime;
        if Some(general) == appointed {
            world.generals.appointed.remove(&tribe);
        }
        if !civil::takes_up_arms(world, Spark::Succession, ruler, general, was) {
            return;
        }
        world.stats.generals.rose += 1;
        let text = if Some(general) == appointed {
            format!("{}, who had led the host of the {} to {won} victories, turned it against {}", person(general), people(tribe), person(ruler))
        } else {
            format!("{}, who had led the {} to {won} victories, rose against {}", person(general), people(tribe), person(ruler))
        };
        world.chronicle(ChronicleKind::War, 3, tribe, text);
        return;
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub able: u32,
    pub commands: u32,
    pub uneven: u32,
    pub better_won: u32,
    pub upsets: u32,
    pub rose: u32,
    pub top: f32,
}

pub(crate) const CSV_HEAD: &str = ",able_generals,commands_given,battles_better_led,better_led_won,won_outnumbered,generals_rose,top_generalship";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{},{:.3}", self.able, self.commands, self.uneven, self.better_won, self.upsets, self.rose, self.top)
    }
}

pub(crate) fn year_row(world: &World) -> Year {
    let t = &world.stats.generals;
    let living = world.generals.leaders.values();
    Year {
        able: living.clone().filter(|l| l.skill >= 0.5).count() as u32,
        commands: t.commands.iter().sum(),
        uneven: t.uneven,
        better_won: t.better_won,
        upsets: t.upsets,
        rose: t.rose,
        top: living.map(|l| l.skill).fold(0.0, f32::max),
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.generals;
    let given = KINDS.iter().zip(t.commands).map(|(k, n)| format!("{n} to {k}")).collect::<Vec<_>>().join(", ");
    let able = world.generals.leaders.values().filter(|l| l.skill >= 0.5).count();
    let best = match t.best_by {
        Some(id) => format!("; the best was {} at {:.2}, after {} battles and {} won", world.sim(id).name, t.best, t.best_record.0, t.best_record.1),
        None => String::new(),
    };
    format!(
        "Generals: {} commands given ({given}), {} passed over who had won; {} battles, {} with one side better led, which won {} of them, {} against more; {} lessons taught; {} living who know the art well (0.5 or more){best}; {} generals made up their mind to go for their ruler's seat and {} found enough behind them to go to war for it, {} came to a seat of their own",
        t.commands.iter().sum::<u32>(), t.dismissed, t.battles, t.uneven, t.better_won, t.upsets, t.taught, able, t.dared, t.rose, t.seated
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.generals.leaders.is_empty() {
        return String::new();
    }
    let able = world.generals.leaders.values().filter(|l| l.skill >= 0.5).count();
    format!("Generals. {} have led a host, {able} of them well.", world.generals.leaders.len())
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&id, l) in &world.generals.leaders {
        [id, l.skill.to_bits(), l.led as u32, l.won as u32, l.upsets as u32, l.last].into_iter().for_each(&mut mix);
    }
    for (&t, &(g, r)) in &world.generals.appointed {
        [t, g, r].into_iter().for_each(&mut mix);
    }
    for (&x, &by) in &world.generals.under {
        [x, by].into_iter().for_each(&mut mix);
    }
    let draws = world.generals_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;
    use rand::SeedableRng;

    /// A people of `n` grown-ups, all alike, under a chief who is the first of them.
    fn people_of(n: u32, on: bool) -> (World, Vec<SimId>) {
        let cfg = Config { generals: on, starting_population: n, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let ids = w.tribe.members.clone();
        for &id in &ids {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner, s.patron) = (ages::ADULT + 60, None, None, None, None);
            for t in [Trait::Strength, Trait::Dexterity, Trait::Constitution, Trait::Intelligence, Trait::Ambition, Trait::Loyalty, Trait::KinPreference] {
                s.traits.set(t, 50.0);
            }
        }
        (w, ids)
    }

    use crate::sim::ages;

    fn wins(on: bool, master: Option<usize>) -> u32 {
        (0..300u64)
            .map(|seed| {
                let (mut w, ids) = people_of(16, on);
                w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
                if let Some(k) = master {
                    w.generals.leaders.insert(ids[8 * k], Leader { skill: 1.0, ..Default::default() });
                }
                crate::intertribal::battle(&mut w, &ids[..8], &ids[8..], (0.5, 0.5), (1.0, 1.0), (0.0, 1.0, None), ("in battle", None)) as u32
            })
            .sum()
    }

    #[test]
    fn whoever_is_played_does_not_turn_the_host_against_the_ruler() {
        let (mut w, ids) = people_of(10, true);
        w.cfg.civil_war = true;
        let (ruler, general) = (ids[0], ids[1]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(ruler), true);
        w.generals.appointed.insert(w.tribe.id, (general, ruler));
        w.generals.leaders.insert(general, Leader { skill: 0.5, led: 9, won: 8, ..Default::default() });
        w.sim_mut(general).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(general).traits.set(Trait::Loyalty, 0.0);
        crate::living::play_here(&mut w, general);
        let before = w.generals_rng.get_word_pos();
        rising(&mut w);
        assert_eq!(w.generals_rng.get_word_pos(), before);
    }

    #[test]
    fn the_better_led_side_wins_more_often_but_numbers_still_count() {
        let (off, ours, theirs) = (wins(false, None), wins(true, Some(0)), wins(true, Some(1)));
        assert!(ours > off + 15 && theirs + 15 < off, "{off} {ours} {theirs}");
        assert_eq!(wins(true, None), off, "nobody better led, nothing changes");
        // A master fights harder by a bounded share; twice the numbers is still more.
        let (w, ids) = people_of(4, true);
        let mut w = w;
        w.generals.leaders.insert(ids[0], Leader { skill: 1.0, ..Default::default() });
        assert!((lead(&w, Some(ids[0])) - (1.0 + EDGE)).abs() < 1e-6 && 1.0 + EDGE < 2.0);
        assert_eq!(lead(&w, Some(ids[1])), 1.0);
        assert!(retreat(&w, Some(ids[0])) < 1.0 && retreat(&w, None) == 1.0);
    }

    #[test]
    fn whoever_leads_learns_the_victor_most_and_captains_from_a_master() {
        let (mut w, ids) = people_of(12, true);
        w.generals.leaders.insert(ids[0], Leader { skill: 0.9, ..Default::default() });
        let captain = ids[1];
        w.cfg.warbands = true;
        let band = warbands::form(&mut w, captain, &ids[2..4]);
        assert!(warbands::led_by(&w, captain) == Some(band));
        fought(&mut w, [Some(ids[0]), Some(ids[6])], [&ids[..6], &ids[6..]], true);
        let (master, beaten, taught) = (known(&w, ids[0]), known(&w, ids[6]), known(&w, captain));
        assert!(master > 0.9 && beaten > 0.0 && taught > beaten, "{master} {beaten} {taught}");
        assert_eq!(w.generals.leaders[&ids[0]].won, 1);
        assert_eq!(w.generals.leaders[&ids[6]].won, 0);
        assert!(w.sim(ids[0]).prestige > w.sim(ids[6]).prestige);
        let t = &w.stats.generals;
        assert_eq!((t.battles, t.uneven, t.better_won, t.taught), (1, 1, 1, 1));
    }

    #[test]
    fn a_ruler_gives_the_command_to_whoever_they_trust_to_win() {
        let (mut w, ids) = people_of(10, true);
        let (ruler, tried) = (ids[0], ids[1]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(ruler), true);
        // An unambitious old ruler, and a tried and loyal captain.
        w.sim_mut(ruler).age = ages::DECLINE_END;
        w.sim_mut(ruler).traits.set(Trait::Ambition, 10.0);
        w.generals.leaders.insert(tried, Leader { skill: 0.7, led: 6, won: 4, ..Default::default() });
        w.sim_mut(tried).traits.set(Trait::Loyalty, 90.0);
        assert_eq!(take_field(&mut w, [&ids[..5], &ids[5..]])[0], Some(tried));
        assert_eq!(w.stats.generals.commands, [0, 0, 0, 1]);
        assert!(w.generals.leaders[&tried].served);
        // The same general, grasping and famous, is a rival: the ruler would rather go themself.
        w.sim_mut(tried).traits.set(Trait::Loyalty, 0.0);
        w.sim_mut(tried).traits.set(Trait::Ambition, 100.0);
        w.generals.leaders.get_mut(&tried).unwrap().won = 30;
        w.sim_mut(ruler).age = ages::ADULT + 120;
        w.sim_mut(ruler).traits.set(Trait::Ambition, 60.0);
        assert_eq!(take_field(&mut w, [&ids[..5], &ids[5..]])[0], Some(ruler));
        assert_eq!(w.stats.generals.dismissed, 1, "and they were passed over after their victories");
        // Without the ruler on the field, the most tried leads.
        assert_eq!(take_field(&mut w, [&ids[1..5], &ids[5..]])[0], Some(tried));
        month(&mut w);
        assert!(w.chronicle.iter().any(|e| e.text.contains("gave command")));
    }

    #[test]
    fn the_dead_are_forgotten_and_the_idle_and_old_rust() {
        let (mut w, ids) = people_of(4, true);
        w.month = 12 * 40;
        for &id in &ids[..3] {
            w.generals.leaders.insert(id, Leader { skill: 0.6, last: w.month, ..Default::default() });
        }
        w.generals.leaders.get_mut(&ids[1]).unwrap().last = 0;
        w.sim_mut(ids[2]).alive = false;
        w.tribes[0] = (*w.tribe).clone();
        year(&mut w);
        assert_eq!(known(&w, ids[0]), 0.6);
        assert!(known(&w, ids[1]) < 0.6);
        assert!(!w.generals.leaders.contains_key(&ids[2]));
    }

    #[test]
    fn only_a_famous_grasping_general_thinks_of_the_seat() {
        let (mut w, ids) = people_of(10, true);
        w.cfg.civil_war = true;
        let (ruler, general) = (ids[0], ids[1]);
        (w.tribe.chief, w.tribe.chiefdom) = (Some(ruler), true);
        w.generals.appointed.insert(w.tribe.id, (general, ruler));
        w.generals.leaders.insert(general, Leader { skill: 0.5, led: 9, won: 8, ..Default::default() });
        for (ambition, loyalty, weighed) in [(100.0, 100.0, false), (50.0, 0.0, false), (100.0, 0.0, true)] {
            w.sim_mut(general).traits.set(Trait::Ambition, ambition);
            w.sim_mut(general).traits.set(Trait::Loyalty, loyalty);
            let before = w.generals_rng.get_word_pos();
            rising(&mut w);
            assert_eq!(w.generals_rng.get_word_pos() > before, weighed, "{ambition} {loyalty}");
            w.generals.appointed.insert(w.tribe.id, (general, ruler));
        }
        // One who led for a ruler and has a seat of their own now is counted once.
        w.generals.leaders.get_mut(&general).unwrap().served = true;
        w.tribe.chief = Some(general);
        w.tribes[0] = (*w.tribe).clone();
        year(&mut w);
        year(&mut w);
        assert_eq!(w.stats.generals.seated, 1);
    }

    #[test]
    fn switched_off_nothing_is_kept_or_drawn() {
        let (mut w, ids) = people_of(10, false);
        w.tribe.chief = Some(ids[0]);
        crate::intertribal::battle(&mut w, &ids[..5], &ids[5..], (0.5, 0.5), (1.0, 1.0), (0.0, 1.0, None), ("in battle", None));
        rising(&mut w);
        year(&mut w);
        assert!(w.generals == Generals::default() && w.stats.generals == Tally::default());
        assert_eq!(w.generals_rng.get_word_pos(), 0);
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = people_of(4, true);
        assert_eq!(CSV_HEAD.split(',').count(), year_row(&w).csv().split(',').count());
    }
}
