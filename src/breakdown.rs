//! Breakdown of order: years when nobody's word carries.
//!
//! A seat that falls empty is mostly filled again within the month, by an heir, by the people's
//! custom, or by whoever claims it. But where the people is large, nobody's claim is clear and two
//! or more heads of houses, captains or governors each have a following close to the other's,
//! nobody gives way to anybody. Bad times make it likelier: a war lost, a famine, a rising of the
//! commons that killed or humbled the ruler. Then **nobody holds the seat**.
//!
//! **While it lasts.** The strongmen are whoever has people of their own behind them, and they
//! hold the camps where those people live. They raid one another: whoever wins carries off what
//! they find in the beaten one's camp, and some of the beaten one's followers go over to them.
//! Nobody collects dues or tolls, nobody pays the scribes, and the records go out of date. The
//! hungry and the frightened go to live among a people that has a ruler, or take to the hills,
//! where some turn to the roads.
//!
//! **How order comes back.** One strongman wins out: once most grown people follow them, or
//! nobody else is left with a following, they take the seat and a new line begins. A ruler next
//! door much stronger takes the people in. Where priests or elders rule, or there is a temple,
//! they may put a ruler back on the seat in the people's own way. After years of it rivals may go
//! off with their people, each a people of their own, for good. After thirty years the strongest
//! takes the seat whoever is left.
//!
//! Rolls are on `World::breakdown_rng`. `--no-breakdown` turns it off.

use crate::camp;
use crate::culture;
use crate::intertribal;
use crate::network::Network;
use crate::politics;
use crate::sim::SimId;
use crate::social::{self, Factions};
use crate::specialists;
use crate::statecraft::Regime;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Grown people a people needs before its seat is worth fighting over, and the grown people in a
/// following that make its head a strongman.
const PEOPLE: usize = 40;
const FOLLOWING: usize = 4;
/// How close in strength the second strongman has to come to the first for neither to give way.
const CLOSE: f32 = 0.4;
/// Chance that an empty seat is left empty when the two are as strong as each other and nobody's
/// claim is clear, how much each crisis adds, and how much less likely with an heir.
const BREAKS: f64 = 0.15;
const HEIR: f64 = 0.25;
/// Share of the grown who are hungry for a famine, and months for which a rising that won counts.
const HUNGRY: f32 = 0.4;
const LATELY: u32 = 24;
/// Share of grown people behind one strongman with which they win out, and years after which the
/// strongest takes it anyway.
const WINS: f32 = 0.5;
const LONGEST: u32 = 30;
/// Monthly chance of a raid between strongmen; the chance that someone who could turns out for one,
/// and stands to defend their camp; the share of food carried off and most for each raider; and the
/// chance that a follower of the beaten goes over to the winner, and more if the beaten fell.
const RAIDS: f64 = 0.15;
const TURNS_OUT: f64 = 0.7;
const STANDS: f64 = 0.8;
const LOOT: f32 = 0.3;
const EACH: f32 = 2.0;
const GOES_OVER: f64 = 0.3;
const LEADERLESS: f64 = 0.7;
/// Monthly chance that priests or elders put a ruler back, once the strife has gone on for five
/// years; less where there are only priests, and not at all in the first year.
const RESTORES: f64 = 0.03;
const PRIESTS: f64 = 0.4;
/// Years after which rivals go their own way, and the monthly chance of it.
const APART: u32 = 8;
const PARTS: f64 = 0.02;
/// Monthly chance that a ruler next door twice as strong takes the people in, and how much stronger
/// they must be.
const TAKES_IN: f64 = 0.02;
const STRONGER: f32 = 2.0;
/// Monthly chance that a household flees, as hungry as can be, and the most that go in a month.
const FLEES: f64 = 0.04;
const FLIGHT: usize = 3;

/// What brought it on, besides an empty seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Heirless,
    War,
    Famine,
    Rising,
}

pub const CAUSES: usize = 4;
const CAUSE_NAMES: [&str; CAUSES] = ["no clear heir", "a lost war", "famine", "a rising"];

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// A strongman won out and took the seat.
    Strongman,
    /// A ruler next door took them in.
    Neighbour,
    /// Priests or elders put a ruler back.
    Restored,
    /// Rivals went their own way.
    Split,
    /// Nobody was left to fight over it, the seat was filled some other way, or the people was gone.
    Faded,
}

pub const ENDS: usize = 5;

/// A people without anybody whose word carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Breakdown {
    pub tribe: u32,
    pub since: u32,
    pub cause: Cause,
    /// The strongmen as of last month, strongest first.
    pub strongmen: Vec<SimId>,
    /// What records the people kept when it began.
    pub records: f32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Breakdowns begun, by what brought them on, and how they ended (as `End`).
    pub started: u32,
    pub causes: [u32; CAUSES],
    pub ends: [u32; ENDS],
    /// Months peoples went without anybody whose word carried, months of those that ended, and the longest.
    pub months: u32,
    pub ended_months: u32,
    pub longest: u32,
    /// Raids between strongmen, those killed in them, food carried off, and followers won over.
    pub raids: u32,
    pub fallen: u32,
    pub loot: f64,
    pub went_over: u32,
    /// People who fled to another people, and to the hills.
    pub fled: u32,
    pub wild: u32,
    /// Records lost between the start and the end of the strife, all peoples together.
    pub records: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.breakdown
}

/// Whether the active tribe is in the middle of one.
pub(crate) fn lawless(world: &World, tribe: u32) -> bool {
    world.breakdowns.iter().any(|b| b.tribe == tribe)
}

/// The strongmen of the active tribe: heads with nobody above them and a following, strongest first,
/// each with their strength, their place in `f` and how many follow them.
fn strongmen(f: &Factions, networks: &[Network]) -> Vec<(f32, usize, usize)> {
    let mut strong: Vec<(f32, usize, usize)> = networks.iter().filter(|n| n.boss.is_none() && n.size >= FOLLOWING).map(|n| (n.strength, n.head, n.size)).collect();
    strong.sort_by(|a, b| b.0.total_cmp(&a.0).then(f.adults[a.1].cmp(&f.adults[b.1])));
    strong
}

/// The active tribe's seat is empty and its chiefdom stands. Returns `None` if the seat should be
/// filled as usual, and otherwise whether anybody's place changed.
pub(crate) fn holds(world: &mut World, f: &Factions, networks: &[Network]) -> Option<bool> {
    if !on(world) {
        return None;
    }
    let id = world.tribe.id;
    match world.breakdowns.iter().position(|b| b.tribe == id) {
        Some(i) => strife(world, f, networks, i),
        None => begins(world, f, networks).then_some(false),
    }
}

/// Whether the empty seat of the active tribe is left empty.
fn begins(world: &mut World, f: &Factions, networks: &[Network]) -> bool {
    let tribe = &world.tribe;
    if tribe.outcast.is_some() || tribe.civil_war.is_some() || f.len() < PEOPLE {
        return false;
    }
    let strong = strongmen(f, networks);
    if strong.len() < 2 {
        return false;
    }
    // Nobody gives way to anybody, and nobody has most of the people behind them already.
    let rivalry = strong[1].0 / strong[0].0.max(0.001);
    if rivalry < CLOSE || strong[0].2 as f32 >= WINS * f.len() as f32 {
        return false;
    }
    let heir = tribe.seat_heir.is_some_and(|h| world.sim(h).alive);
    let war = world.month < tribe.realm.beaten_until;
    let hungry = f.adults.iter().filter(|&&a| world.sim(a).starvation > 0.0).count() as f32 >= HUNGRY * f.len() as f32;
    let rising = crate::peasants::won_lately(world, tribe.id, LATELY);
    let crises = war as u32 + hungry as u32 + rising as u32;
    if heir && crises == 0 {
        return false;
    }
    let chance = BREAKS * rivalry as f64 * (1 + crises) as f64 * if heir { HEIR } else { 1.0 };
    if !world.breakdown_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        return false;
    }
    let cause = if rising {
        Cause::Rising
    } else if war {
        Cause::War
    } else if hungry {
        Cause::Famine
    } else {
        Cause::Heirless
    };
    let strongmen: Vec<SimId> = strong.iter().map(|x| f.adults[x.1]).collect();
    let (id, last) = (world.tribe.id, world.tribe.last_chief);
    world.breakdowns.push(Breakdown { tribe: id, since: world.month, cause, strongmen: strongmen.clone(), records: world.tribe.records });
    world.stats.breakdown.started += 1;
    world.stats.breakdown.causes[cause as usize] += 1;
    let who = match last {
        Some(l) => person(l),
        None => "the last ruler".to_string(),
    };
    let when = match cause {
        Cause::Heirless => format!("With nobody to follow {who} whom all would heed"),
        Cause::War => format!("Beaten in war, and with nobody to follow {who} whom all would heed"),
        Cause::Famine => format!("In the hungry years, with nobody to follow {who} whom all would heed"),
        Cause::Rising => format!("After the commons rose, with nobody to follow {who} whom all would heed"),
    };
    let rivals = if strongmen.len() == 2 { format!("{} and {}", person(strongmen[0]), person(strongmen[1])) } else { format!("{}, {} and {} others", person(strongmen[0]), person(strongmen[1]), strongmen.len() - 2) };
    let text = format!("{when}, the {} fell into strife: {rivals} each held what they could", people(id));
    world.chronicle(ChronicleKind::Leadership, 3, id, text);
    true
}

fn years(months: u32) -> String {
    match months / 12 {
        0 => "less than a year".to_string(),
        1 => "a year".to_string(),
        n => format!("{n} years"),
    }
}

/// A breakdown is over.
fn over(world: &mut World, b: &Breakdown, how: End, records: f32) {
    let months = world.month.saturating_sub(b.since);
    let t = &mut world.stats.breakdown;
    t.ends[how as usize] += 1;
    t.ended_months += months;
    t.longest = t.longest.max(months);
    t.records += (b.records - records).max(0.0) as f64;
}

/// A month of strife in the active tribe.
fn strife(world: &mut World, f: &Factions, networks: &[Network], i: usize) -> Option<bool> {
    let months = world.month.saturating_sub(world.breakdowns[i].since);
    let id = world.tribe.id;
    world.stats.breakdown.months += 1;
    let strong = strongmen(f, networks);
    world.breakdowns[i].strongmen = strong.iter().map(|x| f.adults[x.1]).collect();
    let Some(&(_, head, size)) = strong.first() else {
        // Nobody has a following any more: the seat is filled as custom says.
        let b = world.breakdowns.remove(i);
        over(world, &b, End::Faded, world.tribe.records);
        let text = format!("After {} of strife nobody among the {} had a following left to fight with, and the seat was filled again", years(months), people(id));
        world.chronicle(ChronicleKind::Leadership, 2, id, text);
        return None;
    };
    // One wins out.
    if strong.len() == 1 || size as f32 >= WINS * f.len() as f32 || months >= LONGEST * 12 {
        let who = f.adults[head];
        politics::take_seat(world, f, head);
        if world.tribe.chief == Some(who) {
            let b = world.breakdowns.remove(i);
            over(world, &b, End::Strongman, world.tribe.records);
            let text = format!("{} won out over the other strongmen of the {} after {} of strife, took the seat and began a new line", person(who), people(id), years(months));
            world.chronicle(ChronicleKind::Leadership, 3, id, text);
            return Some(true);
        }
    }
    // Priests or elders put a ruler back.
    let regime = world.tribe.state.regime;
    let elders = matches!(regime, Regime::Temple | Regime::Council | Regime::League | Regime::Merchants);
    let priests = world.tribe.members.iter().any(|&m| world.sim(m).alive && specialists::is_priest(world.sim(m)));
    if months >= 12 && (elders || priests) {
        let chance = RESTORES * (months as f64 / 60.0).min(1.0) * if elders { 1.0 } else { PRIESTS };
        if world.breakdown_rng.gen_bool(chance.clamp(0.0, 1.0)) {
            let b = world.breakdowns.remove(i);
            over(world, &b, End::Restored, world.tribe.records);
            let by = match regime {
                Regime::Council | Regime::League => "the elders",
                Regime::Merchants => "the merchants",
                _ => "the priests",
            };
            let text = format!("After {} of strife {by} of the {} put a ruler back on the seat", years(months), people(id));
            world.chronicle(ChronicleKind::Leadership, 3, id, text);
            return None;
        }
    }
    // Rivals go their own way.
    if months >= APART * 12 && strong.len() >= 2 && world.breakdown_rng.gen_bool(PARTS) {
        let rival = strong[1].1;
        let (leave, stay) = social::split_adult_counts(world, f, &[rival]);
        if leave >= politics::MIN_SPLIT_ADULTS && stay >= politics::MIN_SPLIT_ADULTS {
            let who = f.adults[rival];
            social::split(world, f, &[rival]);
            let text = format!("After {} of strife {} went off with those who followed them, and the {} were never one people again", years(months), person(who), people(id));
            world.chronicle(ChronicleKind::Leadership, 3, id, text);
            if strong.len() == 2 {
                let b = world.breakdowns.remove(i);
                over(world, &b, End::Split, world.tribe.records);
            }
            return Some(true);
        }
    }
    if strong.len() >= 2 && world.breakdown_rng.gen_bool(RAIDS) {
        raid(world, f, &strong);
        return Some(true);
    }
    Some(false)
}

/// Those of a strongman's following, by their place in `f`.
fn following(f: &Factions, head: usize) -> Vec<SimId> {
    (0..f.len()).filter(|&i| f.root[i] as usize == head).map(|i| f.adults[i]).collect()
}

/// One strongman falls on the camp of the nearest other.
fn raid(world: &mut World, f: &Factions, strong: &[(f32, usize, usize)]) {
    let a = crate::maths::pick(&mut world.breakdown_rng, strong.len().min(4));
    let attacker = f.adults[strong[a].1];
    if crate::living::is(world, attacker) { return; }
    let home = world.sim(attacker).camp;
    // Where nobody keeps a camp, all are as near as each other.
    let apart = |at: usize| if home == camp::NO_CAMP || at == camp::NO_CAMP { 0 } else { camp::distance(world, home, at) };
    let Some(b) = (0..strong.len()).filter(|&j| j != a).min_by_key(|&j| (apart(world.sim(f.adults[strong[j].1]).camp), f.adults[strong[j].1])) else { return };
    let defender = f.adults[strong[b].1];
    let at = world.sim(defender).camp;
    let division = world.tribe.customs[culture::DIVISION];
    let can = |world: &World, id: SimId| {
        let s = world.sim(id);
        s.alive && !s.is_bound(world.month) && specialists::goes_to_war(s) && culture::fights(s, division) > 0.0
    };
    let mut men = Vec::new();
    for id in following(f, strong[a].1) {
        if can(world, id) && (id == attacker || world.breakdown_rng.gen_bool(TURNS_OUT)) {
            men.push(id);
        }
    }
    // Nobody comes along, and there is no raid.
    if men.is_empty() {
        return;
    }
    let theirs = following(f, strong[b].1);
    let mut against = Vec::new();
    for &id in &theirs {
        if can(world, id) && world.sim(id).camp == at && (id == defender || world.breakdown_rng.gen_bool(STANDS)) {
            against.push(id);
        }
    }
    let fierce = world.tribe.customs[culture::FEROCITY];
    let fort = camp::fort(world, at);
    let mark = world.chronicle.len();
    let before: Vec<SimId> = men.iter().chain(&against).copied().collect();
    let won = intertribal::battle(world, &men, &against, (fierce, fierce), (1.0, 1.0), (fort, 1.0, Some(at)), ("in the years of strife", None));
    let fell = before.iter().filter(|&&id| !world.sim(id).alive).count() as u32;
    let id = world.tribe.id;
    world.stats.breakdown.raids += 1;
    world.stats.breakdown.fallen += fell;
    if !won || !world.sim(attacker).alive {
        let text = format!("{} fell on the camp of {} in the years of strife among the {}, and was beaten off", person(attacker), person(defender), people(id));
        world.chronicle_battle(mark, ChronicleKind::War, 1, id, text, None);
        return;
    }
    let victims: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).camp == at && theirs.contains(&m)).collect();
    let loot = intertribal::carry_off(world, &victims, attacker, &men, LOOT, EACH, None);
    world.stats.breakdown.loot += loot as f64;
    // Some of those who followed the beaten go over to whoever beat them.
    let gone = !world.sim(defender).alive;
    let mut over = 0;
    if let Some(p) = f.pos_of(defender) {
        for &c in f.clients(p) {
            let client = f.adults[c as usize];
            if world.sim(client).alive && world.breakdown_rng.gen_bool(if gone { LEADERLESS } else { GOES_OVER }) {
                social::change_patron(world, client, Some(attacker));
                over += 1;
            }
        }
    }
    world.stats.breakdown.went_over += over;
    let end = match (gone, over) {
        (true, _) => format!(", killed {} and took {over} of their people for their own", person(defender)),
        (false, 0) => String::new(),
        (false, 1) => ", and one of their people went over to them".to_string(),
        (false, n) => format!(", and {n} of their people went over to them"),
    };
    let text = format!("{} fell on the camp of {} in the years of strife among the {}, carried off {loot:.0} months of food{end}", person(attacker), person(defender), people(id));
    world.chronicle_battle(mark, ChronicleKind::War, 1, id, text, None);
}

// ---- Between peoples' months ----

/// Peoples in strife may be taken in by a strong neighbour, and lose households to flight. All
/// tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for b in std::mem::take(&mut world.breakdowns) {
        if let Some(b) = goes_on(world, b) {
            world.breakdowns.push(b);
        }
    }
}

fn goes_on(world: &mut World, b: Breakdown) -> Option<Breakdown> {
    let Some(t) = world.tribe_index(b.tribe).filter(|&t| !world.tribes[t].members.is_empty()) else {
        over(world, &b, End::Faded, 0.0);
        return None;
    };
    let records = world.tribes[t].records;
    // Somebody else filled the seat, or the people lives without a ruler again.
    if world.tribes[t].chief.is_some_and(|c| world.sim(c).alive) || !world.tribes[t].chiefdom {
        over(world, &b, End::Faded, records);
        return None;
    }
    if taken_in(world, t, &b) {
        over(world, &b, End::Neighbour, records);
        return None;
    }
    flee(world, t, &b);
    Some(b)
}

/// A ruler next door much stronger takes the people in.
fn taken_in(world: &mut World, t: usize, b: &Breakdown) -> bool {
    let ours = intertribal::defence(world, t).max(1.0);
    let id = world.tribes[t].id;
    let able = |world: &World, n: usize| {
        let them = &world.tribes[n];
        them.outcast.is_none() && them.chief.is_some_and(|c| world.sim(c).alive) && !lawless(world, them.id) && world.relation(id, them.id) > -0.5
    };
    let Some((n, ratio)) = intertribal::neighbours_of(world, t).into_iter().filter(|&n| able(world, n)).map(|n| (n, intertribal::defence(world, n) / ours)).filter(|x| x.1 >= STRONGER).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))) else { return false };
    let chance = TAKES_IN * (ratio / STRONGER).min(2.0) as f64;
    if !world.breakdown_rng.gen_bool(chance.clamp(0.0, 1.0)) {
        return false;
    }
    let Some(chief) = world.tribes[n].chief else { return false };
    let to = world.tribes[n].id;
    crate::realms::province(world, n, t, false);
    crate::tribute::inherit(world, id, to);
    world.tribes[t].pays_to = None;
    intertribal::take_in(world, t, n, chief, true);
    let text = format!("After {} of strife the {} put themselves under {} of the {}", years(world.month.saturating_sub(b.since)), people(id), person(chief), people(to));
    world.chronicle(ChronicleKind::Tribe, 3, to, text);
    true
}

/// The hungry and frightened go to a people that has a ruler, or take to the hills.
fn flee(world: &mut World, t: usize, b: &Breakdown) {
    let month = world.month;
    let heads: Vec<SimId> = world.tribes[t]
        .members
        .iter()
        .copied()
        .filter(|&m| {
            let s = world.sim(m);
            s.alive && s.is_adult() && s.patron.is_none() && !s.is_bound(month) && s.bond.is_none() && !b.strongmen.contains(&m)
        })
        .collect();
    let mut gone = 0;
    for head in heads {
        if gone >= FLIGHT || !world.tribes[t].members.contains(&head) {
            break;
        }
        let hunger = world.sim(head).starvation.clamp(0.0, 1.0) as f64;
        if !world.breakdown_rng.gen_bool(FLEES * (0.25 + 0.75 * hunger)) {
            continue;
        }
        let household = intertribal::household(world, t, head);
        let haven = intertribal::neighbours_of(world, t).into_iter().find(|&n| {
            let them = &world.tribes[n];
            them.outcast.is_none() && them.chief.is_some_and(|c| world.sim(c).alive) && !lawless(world, them.id)
        });
        let sponsor = haven.and_then(|n| intertribal::find_sponsor(world, n).map(|s| (n, s)));
        let (from, n) = (world.tribes[t].id, household.len() as u32);
        match sponsor {
            Some((h, sponsor)) => {
                let to = world.tribes[h].id;
                crate::farm::leave_behind(world, t, &household);
                intertribal::resettle_household(world, t, h, &household, sponsor);
                for &m in &household {
                    world.sim_mut(m).tribe = to;
                }
                world.stats.breakdown.fled += n;
                let text = format!("{} fled the strife among the {} and went to live among the {}", person(head), people(from), people(to));
                world.chronicle(ChronicleKind::Tribe, 1, to, text);
            }
            None if world.cfg.outcasts && hunger > 0.0 => {
                crate::outcasts::take_to_the_wild(world, t, &household);
                world.stats.breakdown.wild += n;
            }
            None => continue,
        }
        gone += 1;
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub started: u32,
    pub now: u32,
    pub months: u32,
    pub raids: u32,
    pub fled: u32,
    pub ended: u32,
}

pub(crate) const CSV_HEAD: &str = ",breakdowns_started,breakdowns_now,breakdown_months,strongman_raids,fled_strife,breakdowns_ended";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{}", self.started, self.now, self.months, self.raids, self.fled, self.ended)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.breakdown;
    Year { started: t.started, now: world.breakdowns.len() as u32, months: t.months, raids: t.raids, fled: t.fled + t.wild, ended: t.ends.iter().sum() }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.breakdown;
    let causes: Vec<String> = CAUSE_NAMES.iter().zip(t.causes).map(|(n, k)| format!("{k} {n}")).collect();
    let ended: u32 = t.ends.iter().sum();
    let mean = t.ended_months as f32 / 12.0 / ended.max(1) as f32;
    format!(
        "Breakdowns of order: {} began (after {}), {} going on now; {:.1} years each on average, {:.1} at most, {} people-years in all. Ended: {} a strongman won out, {} taken in by a neighbour, {} priests or elders restored a ruler, {} split for good, {} died down. {} raids between strongmen with {} fallen, {:.0} months of food carried off, {} followers won over; {} fled to other peoples and {} to the hills; {:.2} of records lost",
        t.started, causes.join(", "), world.breakdowns.len(), mean, t.longest as f32 / 12.0, t.months / 12, t.ends[0], t.ends[1], t.ends[2], t.ends[3], t.ends[4], t.raids, t.fallen, t.loot, t.went_over, t.fled, t.wild, t.records
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.breakdowns.is_empty() {
        return String::new();
    }
    let raids = world.stats.breakdown.raids;
    format!("Years of strife. Nobody's word carries among {} people(s); {raids} raids between strongmen so far.", world.breakdowns.len())
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for b in &world.breakdowns {
        [b.tribe, b.since, b.cause as u32, b.records.to_bits(), b.strongmen.len() as u32].into_iter().for_each(&mut mix);
        b.strongmen.iter().for_each(|&id| mix(id));
    }
    for (&t, &when) in &world.peasants.won {
        mix(t);
        mix(when);
    }
    let draws = world.breakdown_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network;
    use crate::sim::{Sex, ages};
    use crate::world::Config;

    /// A people of fifty grown men whose chief is gone, two rivals each with twelve following them,
    /// hungry, and nobody's claim clear.
    fn people_of(seed: u64) -> (World, Vec<SimId>) {
        let cfg = Config { breakdown: true, crime: true, starting_population: 50, ..Config::bare() };
        let mut w = World::new(cfg, 6);
        w.breakdown_rng = rand::SeedableRng::seed_from_u64(seed);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner, s.patron, s.sex) = (ages::ADULT + 24, None, None, None, None, Sex::Male);
            (s.wives, s.children, s.starvation) = (Vec::new(), Vec::new(), 0.5);
        }
        for (k, &id) in m.iter().enumerate().skip(2).take(24) {
            w.sim_mut(id).patron = Some(m[k % 2]);
        }
        let t = &mut w.tribes[0];
        (t.chief, t.chiefdom, t.seat_heir, t.last_chief) = (None, true, None, None);
        w.month = 600;
        w.activate(0);
        (w, m)
    }

    /// A month of the seat of the active tribe.
    fn seat(w: &mut World) -> Option<bool> {
        let f = Factions::build(w);
        let n = network::networks(w, &f);
        let out = holds(w, &f, &n);
        f.release(w);
        out
    }

    fn fall(w: &mut World) {
        for _ in 0..500 {
            seat(w);
            if !w.breakdowns.is_empty() {
                return;
            }
        }
        panic!("it never broke down");
    }

    #[test]
    fn whoever_is_played_does_not_raid_a_rival_camp() {
        let (mut w, m) = people_of(1);
        let f = Factions::build(&mut w);
        let strong = strongmen(&f, &network::networks(&w, &f));
        let a = crate::maths::pick(&mut w.breakdown_rng.clone(), strong.len().min(4));
        let head = f.adults[strong[a].1];
        assert!(m[..2].contains(&head));
        crate::living::play_here(&mut w, head);
        raid(&mut w, &f, &strong);
        assert_eq!(w.stats.breakdown.raids, 0);
        f.release(&mut w);
    }

    #[test]
    fn an_empty_seat_between_close_rivals_in_hard_times_stays_empty() {
        let (mut w, m) = people_of(1);
        fall(&mut w);
        let b = &w.breakdowns[0];
        assert_eq!((b.cause, b.strongmen.len()), (Cause::Famine, 2));
        assert!(b.strongmen.contains(&m[0]) && b.strongmen.contains(&m[1]));
        assert!(w.chronicle.iter().any(|e| e.text.contains("fell into strife")));
        assert!(seat(&mut w).is_some(), "nobody fills the seat");
        assert!(w.tribe.chief.is_none() || w.breakdowns.is_empty());
    }

    #[test]
    fn with_an_heir_in_good_times_or_one_strong_head_the_seat_is_filled() {
        let (mut w, m) = people_of(2);
        w.tribe.seat_heir = Some(m[40]);
        for &id in &m {
            w.sim_mut(id).starvation = -0.5;
        }
        let before = w.breakdown_rng.get_word_pos();
        for _ in 0..200 {
            assert_eq!(seat(&mut w), None);
        }
        assert_eq!(w.breakdown_rng.get_word_pos(), before, "not so much as a chance");
        // One head with everybody behind them.
        let (mut w, m) = people_of(2);
        for &id in &m[2..26] {
            w.sim_mut(id).patron = Some(m[0]);
        }
        for _ in 0..200 {
            assert_eq!(seat(&mut w), None);
        }
        // And nothing at all when switched off.
        let (mut w, _) = people_of(2);
        w.cfg.breakdown = false;
        let before = w.breakdown_rng.get_word_pos();
        for _ in 0..200 {
            assert_eq!(seat(&mut w), None);
        }
        assert_eq!(w.breakdown_rng.get_word_pos(), before);
    }

    /// Runs the strife to its end, thirty years at most, and returns how it ended.
    fn run(w: &mut World) -> [u32; ENDS] {
        for _ in 0..(LONGEST * 12 + 1) {
            w.month += 1;
            seat(w);
            if w.breakdowns.is_empty() {
                return w.stats.breakdown.ends;
            }
        }
        panic!("it never ends");
    }

    #[test]
    fn strongmen_raid_each_other_until_one_wins_out() {
        let mut won = 0;
        for seed in 0..12 {
            let (mut w, m) = people_of(seed);
            fall(&mut w);
            let ends = run(&mut w);
            assert!(w.stats.breakdown.months > 0 && w.stats.breakdown.raids > 0);
            if ends[End::Strongman as usize] == 1 {
                won += 1;
                assert!(w.tribe.chief.is_some_and(|c| m[..26].contains(&c)), "a strongman sits there");
            }
        }
        assert!(won >= 9, "{won}");
    }

    #[test]
    fn elders_put_a_ruler_back_where_nobody_can_win() {
        let mut restored = 0;
        for seed in 0..6 {
            let (mut w, m) = people_of(seed);
            w.tribe.state.regime = Regime::Council;
            fall(&mut w);
            // Nobody is fit to fight.
            for &id in &m {
                w.sim_mut(id).sits_out = true;
            }
            let ends = run(&mut w);
            restored += ends[End::Restored as usize];
            assert_eq!(w.stats.breakdown.went_over, 0);
        }
        assert!(restored >= 5, "{restored}");
    }

    #[test]
    fn csv_rows_are_as_long_as_the_header() {
        for on in [true, false] {
            let (mut w, _) = people_of(1);
            w.activate(0);
            w.cfg.breakdown = on;
            w.record_year();
            let mut out = Vec::new();
            crate::report::write_csv(std::slice::from_ref(&w), &mut out).unwrap();
            let text = String::from_utf8(out).unwrap();
            let mut lines = text.lines();
            let head = lines.next().unwrap();
            assert_eq!(head.contains(",breakdowns_started,"), on);
            assert!(lines.all(|l| l.split(',').count() == head.split(',').count()), "{on}");
        }
        let (w, _) = people_of(1);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
