//! Risings of the commons: many who have had enough of those above them, all at once.
//!
//! **What weighs on them.** Hunger, what the ruler takes, rents to a lord, debts, and a beating
//! from the ruler's justice. All of it adds to what a commoner holds against those above them
//! (their grievance, see `network`), and some of it weighs every month it goes on: an empty belly,
//! plots that are somebody else's, months of food owed. A free grown commoner with enough of it
//! is aggrieved.
//!
//! **How it starts.** Where most commoners of a camp are aggrieved, they talk. It wants someone to
//! go first: an aggrieved commoner with people who follow them, or a grudge against a lord. And it
//! wants a spark: a year of hunger, a hated lord, a new ruler who asks a great deal, or someone
//! who preaches that the last shall be first. It needs someone to rise against: a ruler, nobles or
//! landlords.
//!
//! **How it spreads.** From camp to camp nearby, sooner where most are aggrieved and where many
//! live together and talk. Every aggrieved commoner of a camp may join, the bold and the angry
//! sooner, and some drift home again each month.
//!
//! **How it ends.** The ruler, or the greatest lord where there is no ruler, weighs it up: a
//! generous one who fears it buys it off, striking off what the rebels owe and lowering the
//! ruler's dues for some years; a harsh or proud one sends their fighters, the nobles, their
//! retainers and soldiers, and whoever else stands by them. Or the rebels march first. Whoever is
//! beaten in the fight loses it. Rebels who win kill lords or drive them off, keep the plots they
//! rented and owe nothing; a ruler who lives through it grants what they ask, and one who dies may
//! leave the seat to whoever led them. Put down, the leader and some of the others may be put to
//! death after, and the kin of the dead do not forget it. A people that saw that stays quiet for a
//! while. If nothing comes of it, they go home.
//!
//! Rolls are on `World::peasants_rng`. `--no-peasant-revolts` turns it off.

use crate::culture::{self, HARSHNESS};
use crate::genes::Trait;
use crate::intertribal;
use crate::nobility;
use crate::politics;
use crate::sim::{DeathCause, Sim, SimId};
use crate::specialists;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use rand::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// What weighs on a commoner, next to their grievance (counted up to `HELD`): hunger, a month of
/// what they would be fed taken by the ruler, rented plots, half a year of food owed, a beating.
const HELD: f32 = 3.0;
const HUNGER: f32 = 1.0;
const TAKEN: f32 = 1.0;
const RENT: f32 = 0.4;
/// What having no land weighs on a farmer where it is wanted most (see `agrarian`).
const LANDLESS: f32 = 0.55;
const DEBT: f32 = 0.8;
const DEBT_MONTHS: f32 = 6.0;
const BEATEN: f32 = 0.6;
/// What makes someone aggrieved enough to rise.
const AGGRIEVED: f32 = 1.0;
/// Commoners a camp needs before anything starts, the share of them who must be aggrieved, the
/// fewest who take part, and the fewest who keep it going.
const CAMP: usize = 6;
const MOST: f32 = 0.35;
const FEWEST: usize = 4;
const LAST: usize = 3;
/// Monthly chance that a camp where all are aggrieved rises, how much likelier a spark makes it, and
/// a ruler who is new, absent, or just lost a war.
const RISES: f64 = 0.008;
const SPARKED: f64 = 6.0;
const WEAK: f64 = 1.5;
/// Share of the commoners of a camp hungry to make a famine, grudges against one lord it takes to
/// hate them, the share of what can be taken that a new ruler asks to be resented, and how long
/// they count as new; and the faith, grievance and ambition of someone who preaches against the great.
const FAMINE: f32 = 0.4;
const HATED: usize = 3;
const GRUDGE: f32 = 0.3;
const ASKS: f32 = 0.6;
const NEW: u32 = 24;
const PREACHES: f32 = 0.9;
const PREACHER: f32 = 2.0;
const HEARD: f32 = 60.0;
/// Chance that an aggrieved commoner joins, for as angry as can be, and that one with nothing
/// left to be aggrieved about drifts home in a month.
const JOINS: f64 = 0.7;
const DRIFTS: f64 = 0.1;
/// Monthly chance that it spreads to a camp this many steps off where all are aggrieved, and the
/// grown people in a camp at which it is twice as talkative.
const SPREADS: f64 = 0.25;
const NEAR: usize = 2;
const TALK: f32 = 40.0;
/// Monthly chance that a ruler as generous as can be, faced with as many as they have, gives way;
/// that one as harsh as can be strikes; and that rebels as strong as the other side march.
const YIELDS: f64 = 0.1;
const STRIKES: f64 = 0.12;
const MARCHES: f64 = 0.1;
/// Chance that someone sworn to the lords turns out, someone who follows the one it is against, and
/// someone else content.
const SWORN: f64 = 0.9;
const FOLLOWS: f64 = 0.6;
const CONTENT: f64 = 0.25;
/// What a cause of their own adds to rebels' strength.
const ZEAL: f32 = 1.2;
/// Months after which nothing coming of it, they go home.
const LONGEST: u32 = 24;
/// Chance that a lord whom rebels beat is killed, and a ruler, as harsh as can be; and the most lords
/// who pay for it in one rising.
const LORD_DIES: f64 = 0.35;
const RULER_DIES: f64 = 0.4;
const LORDS: usize = 12;
/// How ambitious a leader has to be to take an empty seat.
const WANTS_IT: f32 = 50.0;
/// Chance that one put down is put to death after, and its leader, under the harshest lord.
const PUT_TO_DEATH: f64 = 0.25;
const LEADER_HANGS: f64 = 0.9;
/// Years a people that saw a rising put down stays quiet under the harshest lord, at most.
const COWED: u32 = 15;
/// Share of the ruler's dues remitted when they give way or are beaten, and for how long; and the
/// months of sharing alike that go with it.
const REMIT: f32 = 0.5;
const REMITTED: u32 = 10 * 12;
const SHARES: u32 = 24;
/// Share of their grievance rebels let go when they get their way.
const EASED: f32 = 0.6;
/// What a grudge over one killed weighs.
const MOURNED: f32 = 0.6;
/// Months a rising that won is remembered for, at most (see `breakdown`).
const WON: u32 = 10 * 12;

/// What set it off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spark {
    Famine,
    Lord,
    Due,
    Preacher,
    Nothing,
}

pub const SPARKS: usize = 5;
const SPARK_NAMES: [&str; SPARKS] = ["famine", "a hated lord", "a new due", "a preacher", "nothing in particular"];

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    PutDown,
    BoughtOff,
    Won,
    Faded,
}

pub const ENDS: usize = 4;

/// Commoners risen together.
#[derive(Clone, Debug, PartialEq)]
pub struct Rising {
    pub tribe: u32,
    pub leader: SimId,
    pub since: u32,
    pub spark: Spark,
    /// Parcels of the camps that have risen, sorted.
    pub camps: Vec<usize>,
    /// Sorted by id.
    pub rebels: Vec<SimId>,
    /// Most rebels at once.
    pub peak: u32,
}

/// What stays after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Books {
    /// Tribes whose ruler remits part of the dues, until when.
    pub remitted: BTreeMap<u32, u32>,
    /// Peoples that saw a rising put down, until when they keep quiet.
    pub cowed: BTreeMap<u32, u32>,
    /// Peoples whose commons won a rising, and when (see `breakdown`).
    pub won: BTreeMap<u32, u32>,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Risings begun, by what set them off.
    pub started: u32,
    pub sparks: [u32; SPARKS],
    /// Camps they spread to past the first, the most camps and rebels in one.
    pub spread: u32,
    pub widest: u32,
    pub largest: u32,
    /// How they ended, as `End`.
    pub ends: [u32; ENDS],
    /// Battles, those killed in them, and those put to death after.
    pub battles: u32,
    pub fallen: u32,
    pub executed: u32,
    /// Lords killed and driven off, rulers killed (in the fighting or after it), those killed after
    /// it, and leaders who took the seat.
    pub lords_killed: u32,
    pub lords_driven: u32,
    pub rulers_killed: u32,
    pub rulers_after: u32,
    pub seized: u32,
    /// Months of food struck off, plots rebels kept, and rulers who lowered their dues.
    pub forgiven: f64,
    pub plots: u32,
    pub remissions: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.peasant_revolts
}

/// Whether the commons of a people won a rising in the last `months`.
pub(crate) fn won_lately(world: &World, tribe: u32, months: u32) -> bool {
    world.peasants.won.get(&tribe).is_some_and(|&when| world.month < when + months)
}

/// Share of the usual dues the ruler of the active tribe asks.
pub(crate) fn asked(world: &World) -> Option<f32> {
    let until = *world.peasants.remitted.get(&world.tribe.id)?;
    (world.month < until).then_some(1.0 - REMIT)
}

// ---- What weighs on them ----

/// What weighs on everyone this month that isn't kept on the person: debts and rents.
struct Ledger {
    owed: BTreeMap<SimId, f32>,
    /// How much of the harvest each tenant's hardest lord asks, next to the usual.
    tenants: BTreeMap<SimId, f32>,
    landlords: BTreeSet<SimId>,
}

impl Ledger {
    fn new(world: &World) -> Self {
        let mut owed: BTreeMap<SimId, f32> = BTreeMap::new();
        for (&id, loans) in &world.food_loans {
            *owed.entry(id).or_default() += loans.values().sum::<f32>();
        }
        for t in &world.tabs {
            *owed.entry(t.debtor).or_default() += t.owed;
        }
        for n in world.credit.notes.iter().filter(|n| n.house.is_none()) {
            *owed.entry(n.debtor).or_default() += n.owed;
        }
        let mut tenants: BTreeMap<SimId, f32> = BTreeMap::new();
        for l in &world.leases {
            let asks = crate::agrarian::rent_share(world, l.lord) / crate::tenants::SHARE;
            let hardest = tenants.entry(l.tenant).or_insert(asks);
            *hardest = hardest.max(asks);
        }
        let landlords = world.leases.iter().map(|l| l.lord).collect();
        Ledger { owed, tenants, landlords }
    }

    fn owes(&self, s: &Sim) -> f32 {
        s.debt.max(0.0) + self.owed.get(&s.id).copied().unwrap_or(0.0)
    }
}

/// Whether someone of `tribe` is a free, grown commoner: nobody's lord, soldier or retainer.
fn commoner(world: &World, tribe: &Tribe, ledger: &Ledger, s: &Sim) -> bool {
    s.alive
        && s.is_adult()
        && s.bond.is_none()
        && !s.is_bound(world.month)
        && tribe.chief != Some(s.id)
        && s.retainer_of.is_none()
        && !specialists::is_fighter(s)
        && !nobility::noble(world, s.id)
        && !ledger.landlords.contains(&s.id)
        && !crate::guilds::patrician(world, s.id)
        && !crate::kidnap::held(world, s.id)
}

/// How much weighs on a commoner.
fn anger(world: &World, ledger: &Ledger, s: &Sim) -> f32 {
    let owed = ledger.owes(s);
    let debt = if owed > 0.0 { (owed / (DEBT_MONTHS * crate::food::need(world, s.id).max(0.1))).min(1.0) } else { 0.0 };
    s.grievance.clamp(0.0, HELD)
        + HUNGER * s.starvation.clamp(0.0, 1.0)
        + TAKEN * s.taken.clamp(0.0, 1.0)
        + ledger.tenants.get(&s.id).map_or(0.0, |asks| RENT * asks)
        + DEBT * debt
        + if s.beaten_until > world.month { BEATEN } else { 0.0 }
        + LANDLESS * crate::agrarian::wants_land(world, s)
}

/// Whether someone is one whom commoners would rise against: the ruler, a noble, a landlord.
fn lordly(world: &World, tribe: &Tribe, ledger: &Ledger, id: SimId) -> bool {
    tribe.chief == Some(id) || nobility::noble(world, id) || ledger.landlords.contains(&id)
}

/// The commoners of tribe `t`, by the parcel they camp on, each with what weighs on them.
fn by_camp(world: &World, t: usize, ledger: &Ledger) -> BTreeMap<usize, Vec<(SimId, f32)>> {
    let tribe = &world.tribes[t];
    let mut camps: BTreeMap<usize, Vec<(SimId, f32)>> = BTreeMap::new();
    for &id in &tribe.members {
        let s = world.sim(id);
        if commoner(world, tribe, ledger, s) {
            camps.entry(s.camp).or_default().push((id, anger(world, ledger, s)));
        }
    }
    camps
}

fn aggrieved(camp: &[(SimId, f32)]) -> impl Iterator<Item = &(SimId, f32)> {
    camp.iter().filter(|x| x.1 >= AGGRIEVED)
}

// ---- A month ----

/// A month of every rising, and of camps that might rise. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    let month = world.month;
    world.peasants.remitted.retain(|_, until| *until > month);
    world.peasants.cowed.retain(|_, until| *until > month);
    world.peasants.won.retain(|_, when| *when + WON > month);
    let ledger = Ledger::new(world);
    for r in std::mem::take(&mut world.risings) {
        if let Some(r) = go_on(world, r, &ledger) {
            world.risings.push(r);
        }
    }
    let ledger = Ledger::new(world);
    for t in 0..world.tribes.len() {
        stir(world, t, &ledger);
    }
}

/// Whether tribe `t` has anyone above the commons: a ruler, nobles or landlords.
fn has_lords(world: &World, t: usize, ledger: &Ledger) -> bool {
    let tribe = &world.tribes[t];
    tribe.chief.is_some_and(|c| world.sim(c).alive) || tribe.members.iter().any(|&m| world.sim(m).alive && lordly(world, tribe, ledger, m))
}

/// What sets a camp off, if anything.
fn spark(world: &World, t: usize, ledger: &Ledger, camp: &[(SimId, f32)]) -> (Spark, Option<SimId>) {
    let tribe = &world.tribes[t];
    let mut hated: BTreeMap<SimId, usize> = BTreeMap::new();
    for &(id, _) in camp {
        for g in world.sim(id).grudges.iter().filter(|g| g.weight >= GRUDGE) {
            if world.sim(g.against).alive && lordly(world, tribe, ledger, g.against) {
                *hated.entry(g.against).or_default() += 1;
            }
        }
    }
    if let Some((&lord, _)) = hated.iter().filter(|x| *x.1 >= HATED).max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) {
        return (Spark::Lord, Some(lord));
    }
    let preacher = camp.iter().map(|x| world.sim(x.0)).find(|s| s.norms[culture::FAITH] >= PREACHES && s.grievance >= PREACHER && s.t(Trait::Ambition) >= HEARD);
    if let Some(p) = preacher {
        return (Spark::Preacher, Some(p.id));
    }
    if let Some(c) = tribe.chief.filter(|&c| world.sim(c).alive && world.month < tribe.chief_since + NEW)
        && politics::tribute_rate(world, c) >= ASKS * politics::MAX_TRIBUTE
    {
        return (Spark::Due, Some(c));
    }
    let hungry = camp.iter().filter(|x| world.sim(x.0).starvation > 0.0).count();
    if hungry as f32 >= FAMINE * camp.len() as f32 {
        return (Spark::Famine, None);
    }
    (Spark::Nothing, None)
}

/// Whether a ruler is weak just now: none, new, or beaten in war.
fn weak(world: &World, tribe: &Tribe) -> bool {
    tribe.chief.is_none_or(|c| !world.sim(c).alive) || world.month < tribe.chief_since + NEW || world.month < tribe.realm.beaten_until
}

/// Whom others follow, and how many.
fn following(world: &World, t: usize) -> BTreeMap<SimId, u32> {
    let mut f: BTreeMap<SimId, u32> = BTreeMap::new();
    for &m in &world.tribes[t].members {
        let s = world.sim(m);
        if let Some(p) = s.patron.filter(|_| s.alive && s.is_adult()) {
            *f.entry(p).or_default() += 1;
        }
    }
    f
}

/// Whoever goes first among the aggrieved: someone with people who follow them or a grudge against a lord.
fn first(world: &World, t: usize, ledger: &Ledger, angry: &[(SimId, f32)]) -> Option<SimId> {
    let follow = following(world, t);
    let tribe = &world.tribes[t];
    let grudge = |s: &Sim| s.grudges.iter().any(|g| g.weight >= GRUDGE && lordly(world, tribe, ledger, g.against));
    let worth = |&(id, a): &(SimId, f32)| {
        let s = world.sim(id);
        let n = follow.get(&id).copied().unwrap_or(0);
        (!crate::living::is(world, id) && (n > 0 || grudge(s))).then(|| a * (1.0 + n as f32) * (0.5 + s.t(Trait::Ambition) / 100.0))
    };
    angry.iter().filter_map(|x| worth(x).map(|w| (w, x.0))).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1)
}

/// Those of the aggrieved who join.
fn join(world: &mut World, angry: &[(SimId, f32)], rebels: &mut Vec<SimId>) {
    for &(id, a) in angry {
        if crate::living::is(world, id) || rebels.binary_search(&id).is_ok() {
            continue;
        }
        let s = world.sim(id);
        let bold = 0.5 + 0.5 * s.t(Trait::Ambition) / 100.0 - 0.3 * s.t(Trait::Loyalty) / 100.0;
        let chance = JOINS * (a / (2.0 * AGGRIEVED)).min(1.0) as f64 * bold.clamp(0.1, 1.0) as f64;
        if world.peasants_rng.gen_bool(chance.clamp(0.0, 1.0)) {
            let at = rebels.partition_point(|&x| x < id);
            rebels.insert(at, id);
        }
    }
}

/// The camps of tribe `t` may rise, one rising in a people at a time.
fn stir(world: &mut World, t: usize, ledger: &Ledger) {
    let tribe = &world.tribes[t];
    if tribe.outcast.is_some() || tribe.civil_war.is_some() || world.peasants.cowed.contains_key(&tribe.id) || world.risings.iter().any(|r| r.tribe == tribe.id) || !has_lords(world, t, ledger) {
        return;
    }
    let weak = if weak(world, tribe) { WEAK } else { 1.0 };
    for (camp, people) in by_camp(world, t, ledger) {
        if people.len() < CAMP {
            continue;
        }
        let angry: Vec<(SimId, f32)> = aggrieved(&people).copied().collect();
        let share = angry.len() as f32 / people.len() as f32;
        if angry.len() < FEWEST || share < MOST {
            continue;
        }
        let (spark, by) = spark(world, t, ledger, &people);
        let sparked = if spark == Spark::Nothing { 1.0 } else { SPARKED };
        if !world.peasants_rng.gen_bool((RISES * (share * share) as f64 * sparked * weak).clamp(0.0, 1.0)) {
            continue;
        }
        let Some(leader) = first(world, t, ledger, &angry) else { continue };
        let mut rebels = vec![leader];
        join(world, &angry, &mut rebels);
        if rebels.len() < FEWEST {
            continue;
        }
        begin(world, t, Rising { tribe: world.tribes[t].id, leader, since: world.month, spark, camps: vec![camp], peak: rebels.len() as u32, rebels }, by);
        return;
    }
}

fn begin(world: &mut World, t: usize, r: Rising, by: Option<SimId>) {
    let tally = &mut world.stats.peasants;
    tally.started += 1;
    tally.sparks[r.spark as usize] += 1;
    tally.largest = tally.largest.max(r.rebels.len() as u32);
    tally.widest = tally.widest.max(1);
    let first = if tally.started == 1 { ", the first rising of the commons anyone remembered" } else { "" };
    let against = match world.tribes[t].chief.filter(|&c| world.sim(c).alive) {
        Some(c) => person(c),
        None => "their lords".to_string(),
    };
    let why = match (r.spark, by) {
        (Spark::Famine, _) => " in a year of hunger".to_string(),
        (Spark::Lord, Some(l)) => format!(", having had enough of {}", person(l)),
        (Spark::Due, Some(c)) => format!(", over all that {} asked of them", person(c)),
        (Spark::Preacher, Some(p)) if p != r.leader => format!(", stirred by the preaching of {}", person(p)),
        (Spark::Preacher, _) => ", preaching that the last shall be first".to_string(),
        _ => String::new(),
    };
    let text = format!("{} called on the commons of the {} to rise against {against}{why}, and {} rose with them{first}", person(r.leader), people(r.tribe), r.rebels.len() - 1);
    world.chronicle(ChronicleKind::Leadership, 2, r.tribe, text);
    world.risings.push(r);
}

// ---- While it lasts ----

/// Whoever the others would follow into a fight.
fn boldest(world: &World, rebels: &[SimId]) -> Option<SimId> {
    let bold = |id: SimId| world.sim(id).combat_power(world) * (0.5 + world.sim(id).t(Trait::Ambition) / 100.0);
    rebels.iter().copied().max_by(|&a, &b| bold(a).total_cmp(&bold(b)).then(b.cmp(&a)))
}

/// Whom it is against: the ruler, or the noble with the most people behind them, or the greatest landlord.
fn master(world: &World, t: usize, ledger: &Ledger) -> Option<SimId> {
    let tribe = &world.tribes[t];
    if let Some(c) = tribe.chief.filter(|&c| world.sim(c).alive) {
        return Some(c);
    }
    let follow = following(world, t);
    tribe.members.iter().copied().filter(|&m| world.sim(m).alive && world.sim(m).is_adult() && lordly(world, tribe, ledger, m) && !world.sim(m).is_bound(world.month)).max_by_key(|&m| (follow.get(&m).copied().unwrap_or(0), std::cmp::Reverse(m)))
}

fn harsh(world: &World, t: usize, id: SimId) -> f32 {
    (0.5 * world.sim(id).norms[HARSHNESS] + 0.5 * world.tribes[t].customs[HARSHNESS]).clamp(0.0, 1.0)
}

/// Whether someone is sworn to stand by the lords: one of them, or a fighter, retainer or soldier.
fn sworn(world: &World, t: usize, ledger: &Ledger, s: &Sim) -> bool {
    let tribe = &world.tribes[t];
    lordly(world, tribe, ledger, s.id) || specialists::is_fighter(s) || s.retainer_of.is_some() || crate::armies::soldier(world, tribe.id, s.id)
}

/// Who could fight for the lords, each with the chance that they do.
fn loyal(world: &World, t: usize, ledger: &Ledger, rebels: &[SimId], master: SimId) -> Vec<(SimId, f64)> {
    let tribe = &world.tribes[t];
    let division = tribe.customs[culture::DIVISION];
    let mut out = Vec::new();
    for &m in &tribe.members {
        let s = world.sim(m);
        if !s.alive || !s.is_adult() || s.is_bound(world.month) || !specialists::goes_to_war(s) || rebels.binary_search(&m).is_ok() || crate::kidnap::held(world, m) {
            continue;
        }
        let chance = if sworn(world, t, ledger, s) {
            SWORN
        } else if commoner(world, tribe, ledger, s) && anger(world, ledger, s) >= AGGRIEVED {
            0.0
        } else if crate::social::leader_of(world, m) == master {
            FOLLOWS * culture::fights(s, division) as f64
        } else {
            CONTENT * culture::fights(s, division) as f64
        };
        if chance > 0.0 {
            out.push((m, chance));
        }
    }
    out
}

fn power(world: &World, who: impl Iterator<Item = (SimId, f64)>) -> f32 {
    who.map(|(id, share)| world.sim(id).combat_power(world) * share as f32).sum()
}

/// A month of a rising. Returns it if it goes on.
fn go_on(world: &mut World, mut r: Rising, ledger: &Ledger) -> Option<Rising> {
    let t = world.tribe_index(r.tribe)?;
    let tribe = &world.tribes[t];
    let members: BTreeSet<SimId> = tribe.members.iter().copied().collect();
    let month = world.month;
    r.rebels.retain(|&id| {
        let s = world.sim(id);
        s.alive && members.contains(&id) && !s.is_bound(month) && s.bond.is_none() && tribe.chief != Some(id)
    });
    // Those who are fed and let be drift home.
    let mut kept = Vec::with_capacity(r.rebels.len());
    for id in std::mem::take(&mut r.rebels) {
        let calm = (1.0 - anger(world, ledger, world.sim(id)) / AGGRIEVED).clamp(0.0, 1.0) as f64;
        if id == r.leader || calm <= 0.0 || !world.peasants_rng.gen_bool(DRIFTS * calm) {
            kept.push(id);
        }
    }
    r.rebels = kept;
    if r.rebels.binary_search(&r.leader).is_err() {
        match boldest(world, &r.rebels) {
            Some(b) => r.leader = b,
            None => {
                end(world, &r, End::Faded, "came to nothing, for nobody was left to lead it");
                return None;
            }
        }
    }
    if r.rebels.len() < LAST || month >= r.since + LONGEST {
        end(world, &r, End::Faded, "came to nothing, and those in it went home");
        return None;
    }
    spread(world, t, ledger, &mut r);
    let Some(master) = master(world, t, ledger) else {
        won(world, t, ledger, r, None, false);
        return None;
    };
    let them = loyal(world, t, ledger, &r.rebels, master);
    let theirs = power(world, them.iter().copied()).max(1.0);
    let ours = ZEAL * power(world, r.rebels.iter().map(|&id| (id, 1.0)));
    let odds = (ours / theirs) as f64;
    let m = world.sim(master);
    let (generous, proud) = (m.t(Trait::Generosity) / 100.0, m.t(Trait::Ambition) / 100.0);
    let harsh = harsh(world, t, master);
    let is_ruler = world.tribes[t].chief == Some(master);
    // A ruler who fears them, and is generous, gives way sooner than see blood shed.
    let gives = YIELDS * (generous * (1.0 - harsh) * (1.0 - 0.5 * proud)) as f64 * odds.min(2.0);
    if world.peasants_rng.gen_bool(gives.clamp(0.0, 1.0)) {
        bought_off(world, t, r, master, is_ruler);
        return None;
    }
    let hits = STRIKES * (0.3 + 0.4 * harsh + 0.3 * proud) as f64 * (1.0 / (1.0 + odds));
    let marches = MARCHES * (odds / (1.0 + odds)) * (0.5 + world.sim(r.leader).t(Trait::Ambition) as f64 / 100.0);
    let fight = if world.peasants_rng.gen_bool(hits.clamp(0.0, 1.0)) {
        Some(false)
    } else if world.peasants_rng.gen_bool(marches.clamp(0.0, 1.0)) {
        Some(true)
    } else {
        None
    };
    let Some(rebels_attack) = fight else { return Some(r) };
    let mut against = Vec::new();
    for (id, chance) in them {
        if id == master || world.peasants_rng.gen_bool(chance) {
            against.push(id);
        }
    }
    battle(world, t, ledger, r, master, against, rebels_attack);
    None
}

/// The rising reaches camps nearby where many are aggrieved.
fn spread(world: &mut World, t: usize, ledger: &Ledger, r: &mut Rising) {
    let camps = by_camp(world, t, ledger);
    for (camp, people) in camps {
        if r.camps.binary_search(&camp).is_ok() || people.len() < CAMP / 2 || !r.camps.iter().any(|&c| crate::camp::distance(world, c, camp) <= NEAR) {
            continue;
        }
        let angry: Vec<(SimId, f32)> = aggrieved(&people).copied().collect();
        let share = angry.len() as f32 / people.len() as f32;
        if angry.is_empty() {
            continue;
        }
        let talk = (1.0 + people.len() as f32 / TALK).min(2.0);
        if !world.peasants_rng.gen_bool((SPREADS * (share * talk) as f64).clamp(0.0, 1.0)) {
            continue;
        }
        let at = r.camps.partition_point(|&c| c < camp);
        r.camps.insert(at, camp);
        join(world, &angry, &mut r.rebels);
        world.stats.peasants.spread += 1;
    }
    let tally = &mut world.stats.peasants;
    r.peak = r.peak.max(r.rebels.len() as u32);
    tally.largest = tally.largest.max(r.peak);
    tally.widest = tally.widest.max(r.camps.len() as u32);
}

fn end(world: &mut World, r: &Rising, how: End, text: &str) {
    world.stats.peasants.ends[how as usize] += 1;
    if how == End::Faded {
        let text = format!("The rising of {} among the {} {text}", person(r.leader), people(r.tribe));
        world.chronicle(ChronicleKind::Leadership, 1, r.tribe, text);
    }
}

/// The kin of someone killed hold it against whoever killed them.
fn mourn(world: &mut World, dead: SimId, against: SimId) {
    let s = world.sim(dead);
    let kin: Vec<SimId> = s.partner.into_iter().chain(s.children.iter().copied()).chain(s.mother).chain(s.father).filter(|&k| world.sim(k).alive && world.sim(k).is_adult()).collect();
    for k in kin {
        violence::resent(world, k, against, MOURNED, Cause::Killed(dead));
    }
}

// ---- How it ends ----

fn battle(world: &mut World, t: usize, ledger: &Ledger, r: Rising, master: SimId, against: Vec<SimId>, rebels_attack: bool) {
    let rebels: Vec<SimId> = r.rebels.iter().copied().filter(|&id| !world.sim(id).sits_out).collect();
    let fierce = world.tribes[t].customs[culture::FEROCITY];
    let mark = world.chronicle.len();
    let before: Vec<SimId> = rebels.iter().chain(&against).copied().filter(|&id| world.sim(id).alive).collect();
    let rebels_won = if rebels_attack {
        let at = world.sim(master).camp;
        let fort = crate::camp::fort(world, at);
        intertribal::battle(world, &rebels, &against, (fierce, fierce), (ZEAL, 1.0), (fort, 1.0, Some(at)), ("in a rising of the commons", None))
    } else {
        let at = world.sim(r.leader).camp;
        !intertribal::battle(world, &against, &rebels, (fierce, fierce), (1.0, ZEAL), (0.0, 1.0, Some(at)), ("putting down a rising of the commons", None))
    };
    let fell: Vec<SimId> = before.into_iter().filter(|&id| !world.sim(id).alive).collect();
    world.stats.peasants.battles += 1;
    world.stats.peasants.fallen += fell.len() as u32;
    for &d in &fell {
        if r.rebels.binary_search(&d).is_ok() {
            mourn(world, d, master);
        }
    }
    if rebels_won {
        won(world, t, ledger, r, Some((master, mark)), true);
    } else {
        put_down(world, t, r, master, mark, fell.len());
    }
}

/// The lords had the better of it, and the rebels pay for it.
fn put_down(world: &mut World, t: usize, mut r: Rising, master: SimId, mark: usize, fell: usize) {
    let harsh = harsh(world, t, master);
    let month = world.month;
    r.rebels.retain(|&id| world.sim(id).alive);
    let mut dead = 0;
    let fell_leading = !world.sim(r.leader).alive;
    for &id in &r.rebels {
        let chance = if id == r.leader { LEADER_HANGS * harsh as f64 } else { PUT_TO_DEATH * (harsh * harsh) as f64 };
        if world.peasants_rng.gen_bool(chance.clamp(0.0, 1.0)) {
            world.kill_by(id, DeathCause::Punishment, Some(master), Some("for rising against their lords".into()));
            mourn(world, id, master);
            dead += 1;
        } else {
            let s = world.sim_mut(id);
            s.beaten_until = s.beaten_until.max(month + 1 + crate::crime::BEATEN_MONTHS);
            violence::resent(world, id, master, 0.3, Cause::Beaten);
        }
    }
    let quiet = month + 12 * (1 + (COWED as f32 * harsh) as u32);
    world.peasants.cowed.insert(r.tribe, quiet);
    world.stats.peasants.executed += dead;
    world.stats.peasants.ends[End::PutDown as usize] += 1;
    let hanged = !fell_leading && !world.sim(r.leader).alive;
    let others = dead - hanged as u32;
    let after = match (hanged, others) {
        (false, 0) => String::new(),
        (false, 1) => ", and one was put to death after".to_string(),
        (false, n) => format!(", and {n} were put to death after"),
        (true, 0) => format!(", and {} was put to death after", person(r.leader)),
        (true, 1) => format!(", and {} was put to death after with another", person(r.leader)),
        (true, n) => format!(", and {} was put to death after with {n} others", person(r.leader)),
    };
    let fighting = match (fell, fell_leading) {
        (0, _) => "nobody fell in the fighting".to_string(),
        (1, true) => format!("{} fell in the fighting", person(r.leader)),
        (n, true) => format!("{n} fell in the fighting, {} among them", person(r.leader)),
        (1, false) => "one fell in the fighting".to_string(),
        (n, false) => format!("{n} fell in the fighting"),
    };
    let text = format!("{} put down the rising of {} among the {}: {fighting}{after}", person(master), person(r.leader), people(r.tribe));
    world.chronicle_battle(mark, ChronicleKind::Leadership, 2, r.tribe, text, None);
}

/// Debts of the rebels and their households are struck off. Returns how much, and holds it against
/// whoever did it in the lenders' minds.
fn strike_off(world: &mut World, t: usize, rebels: &[SimId], by: SimId) -> f32 {
    let mut lost: BTreeMap<SimId, f32> = BTreeMap::new();
    world.activate(t);
    let forgiven = crate::latifundia::strike_off(world, rebels, &mut lost);
    world.activate(t);
    for (lender, loss) in lost {
        if loss > 0.0 && lender != by && world.sim(lender).alive && rebels.binary_search(&lender).is_err() {
            let sore = (loss / 12.0).min(1.0);
            violence::resent(world, lender, by, sore, Cause::Unpaid);
        }
    }
    world.stats.peasants.forgiven += forgiven as f64;
    forgiven
}

/// The ruler lowers their dues for some years, and shares alike for a while.
fn remit(world: &mut World, t: usize) {
    let id = world.tribes[t].id;
    let until = world.month + REMITTED;
    world.peasants.remitted.insert(id, until);
    let tribe = &mut world.tribes[t];
    tribe.concession_until = tribe.concession_until.max(world.month + SHARES);
    world.stats.peasants.remissions += 1;
}

fn eased(world: &mut World, rebels: &[SimId]) {
    for &id in rebels {
        world.sim_mut(id).grievance *= 1.0 - EASED;
    }
}

/// The master gives way sooner than fight.
fn bought_off(world: &mut World, t: usize, r: Rising, master: SimId, is_ruler: bool) {
    let forgiven = strike_off(world, t, &r.rebels, master);
    if is_ruler {
        remit(world, t);
    }
    eased(world, &r.rebels);
    world.sim_mut(r.leader).prestige += 1.0;
    world.stats.peasants.ends[End::BoughtOff as usize] += 1;
    let terms = match (forgiven >= 0.5, is_ruler) {
        (true, true) => format!("striking off {forgiven:.0} months of food the commons owed and lowering their dues for ten years"),
        (true, false) => format!("striking off {forgiven:.0} months of food the commons owed"),
        (false, true) => "lowering their dues for ten years".to_string(),
        (false, false) => "with promises".to_string(),
    };
    let text = format!("{} bought off the rising of {} among the {}, {terms}", person(master), person(r.leader), people(r.tribe));
    world.chronicle(ChronicleKind::Leadership, 2, r.tribe, text);
}

/// The rebels had the better of it: lords are killed or driven off, plots kept, debts gone.
fn won(world: &mut World, t: usize, ledger: &Ledger, mut r: Rising, beaten: Option<(SimId, usize)>, fought: bool) {
    r.rebels.retain(|&id| world.sim(id).alive);
    let tribe_id = r.tribe;
    let mark = beaten.map_or(world.chronicle.len(), |b| b.1);
    // The ruler may have fallen in the fighting.
    let ruler = world.tribes[t].chief;
    let set: BTreeSet<SimId> = r.rebels.iter().copied().collect();
    // The lords of the risen camps and of the rebels.
    let theirs: BTreeSet<SimId> = world.leases.iter().filter(|l| set.contains(&l.tenant)).map(|l| l.lord).collect();
    let mut lords: Vec<SimId> = world.tribes[t]
        .members
        .iter()
        .copied()
        .filter(|&m| {
            let s = world.sim(m);
            s.alive && s.is_adult() && Some(m) != ruler && !set.contains(&m) && lordly(world, &world.tribes[t], ledger, m) && (theirs.contains(&m) || r.camps.binary_search(&s.camp).is_ok())
        })
        .collect();
    lords.truncate(LORDS);
    let (mut killed, mut driven) = (0u32, 0u32);
    let leader = r.leader;
    let kept: Vec<SimId> = lords.iter().copied().chain(ruler.filter(|_| fought)).collect();
    let carved = crate::agrarian::carve_up(world, &kept, &r.rebels);
    for lord in lords {
        if world.peasants_rng.gen_bool(LORD_DIES) {
            world.kill_by(lord, DeathCause::Violence, Some(leader), Some("at the hands of risen commoners".into()));
            killed += 1;
        } else if drive_off(world, t, lord) {
            driven += 1;
        }
    }
    // The plots they rented of a lord who is dead or gone are theirs.
    let members: BTreeSet<SimId> = world.tribes[t].members.iter().copied().collect();
    let mut plots = 0;
    let mut leases = std::mem::take(&mut world.leases);
    leases.retain(|l| {
        let gone = set.contains(&l.tenant) && (!world.sim(l.lord).alive || !members.contains(&l.lord));
        plots += if gone { l.plots } else { 0 };
        !gone
    });
    world.leases = leases;
    let forgiven = match ruler.or(beaten.map(|b| b.0)) {
        Some(by) => strike_off(world, t, &r.rebels, by),
        None => 0.0,
    };
    // A ruler who lives through it grants what they ask, or pays for it.
    let mut seat = String::new();
    if let Some(c) = ruler.filter(|_| fought) {
        let fell = !world.sim(c).alive;
        let dies = RULER_DIES * (0.5 + harsh(world, t, leader)) as f64;
        if !fell && world.peasants_rng.gen_bool(dies.clamp(0.0, 1.0)) {
            world.kill_by(c, DeathCause::Violence, Some(leader), Some("at the hands of risen commoners".into()));
            world.stats.peasants.rulers_after += 1;
        }
        let how = if fell { "fell in the fighting" } else { "was killed" };
        if world.sim(c).alive {
            remit(world, t);
            seat = format!("; {} granted all they asked", person(c));
        } else {
            world.stats.peasants.rulers_killed += 1;
            let wants = world.sim(leader).alive && world.sim(leader).t(Trait::Ambition) >= WANTS_IT;
            let seated = wants && {
                world.activate(t);
                let seated = politics::seat_winner(world, leader);
                world.activate(t);
                seated
            };
            world.stats.peasants.seized += seated as u32;
            seat = if seated { format!("; {} {how} and {} took the seat", person(c), person(leader)) } else { format!("; {} {how}", person(c)) };
        }
    }
    // The many had their way, and think less of blood.
    let k = &mut world.tribes[t].customs[culture::HIERARCHY];
    *k = (*k - 0.03).max(0.0);
    eased(world, &r.rebels);
    if world.sim(leader).alive {
        let s = world.sim_mut(leader);
        s.prestige += 2.0;
    }
    world.peasants.won.insert(tribe_id, world.month);
    let tally = &mut world.stats.peasants;
    tally.ends[End::Won as usize] += 1;
    (tally.lords_killed, tally.lords_driven, tally.plots) = (tally.lords_killed + killed, tally.lords_driven + driven, tally.plots + plots);
    let beat = match beaten {
        Some((m, _)) => format!(" beat those {} sent against them", person(m)),
        None => " found nobody left to stand against them".to_string(),
    };
    let mut parts = Vec::new();
    match killed {
        0 => {}
        1 => parts.push("one lord was killed".to_string()),
        n => parts.push(format!("{n} lords were killed")),
    }
    match driven {
        0 => {}
        1 => parts.push("one driven off".to_string()),
        n => parts.push(format!("{n} driven off")),
    }
    if plots > 0 {
        parts.push(format!("{plots} plots kept by those who worked them"));
    }
    if carved > 0 {
        parts.push(format!("{carved} plots of the lords' own shared out"));
    }
    if forgiven >= 0.5 {
        parts.push(format!("{forgiven:.0} months of food owed struck off"));
    }
    let gained = match parts.len() {
        0 => " and had their way".to_string(),
        1 => format!(": {}", parts[0]),
        n => format!(": {} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    };
    let text = format!("The commons of the {} under {}{beat}{gained}{seat}", people(tribe_id), person(leader));
    world.chronicle_battle(mark, ChronicleKind::Leadership, 3, tribe_id, text, None);
}

/// A lord beaten by rebels takes their household to a people nearby, if any will have them.
fn drive_off(world: &mut World, t: usize, lord: SimId) -> bool {
    let near = intertribal::neighbours_of(world, t);
    let Some(&b) = near.iter().find(|&&b| world.tribes[b].outcast.is_none()) else {
        let s = world.sim_mut(lord);
        (s.rank, s.prestige) = (s.rank * 0.5, s.prestige * 0.5);
        return false;
    };
    let Some(sponsor) = intertribal::find_sponsor(world, b) else { return false };
    let household = intertribal::household(world, t, lord);
    let to = world.tribes[b].id;
    crate::farm::leave_behind(world, t, &household);
    intertribal::resettle_household(world, t, b, &household, sponsor);
    for &m in &household {
        world.sim_mut(m).tribe = to;
    }
    true
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub started: u32,
    pub risings: u32,
    pub rebels: u32,
    pub put_down: u32,
    pub bought_off: u32,
    pub won: u32,
    pub faded: u32,
    pub deaths: u32,
}

pub(crate) const CSV_HEAD: &str = ",risings_started,risings_now,rebels_now,risings_put_down,risings_bought_off,risings_won,risings_faded,rising_deaths";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{},{},{}", self.started, self.risings, self.rebels, self.put_down, self.bought_off, self.won, self.faded, self.deaths)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let t = &world.stats.peasants;
    Year {
        started: t.started,
        risings: world.risings.len() as u32,
        rebels: world.risings.iter().map(|r| r.rebels.len() as u32).sum(),
        put_down: t.ends[End::PutDown as usize],
        bought_off: t.ends[End::BoughtOff as usize],
        won: t.ends[End::Won as usize],
        faded: t.ends[End::Faded as usize],
        deaths: t.fallen + t.executed + t.lords_killed + t.rulers_after,
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.peasants;
    let sparks: Vec<String> = SPARK_NAMES.iter().zip(t.sparks).map(|(n, k)| format!("{k} {n}")).collect();
    format!(
        "Peasant risings: {} began (set off by {}), {} going on now; they spread to {} more camps, at most {} camps and {} rebels in one. Ended: {} put down, {} bought off, {} won, {} came to nothing. {} battles with {} fallen, {} put to death after; {} lords killed and {} driven off, {} rulers killed and {} leaders took the seat; {:.0} months of food owed struck off, {} plots kept, dues lowered {} times",
        t.started, sparks.join(", "), world.risings.len(), t.spread, t.widest, t.largest, t.ends[0], t.ends[1], t.ends[2], t.ends[3], t.battles, t.fallen, t.executed, t.lords_killed, t.lords_driven, t.rulers_killed, t.seized, t.forgiven, t.plots, t.remissions
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    if !on(world) || world.risings.is_empty() {
        return String::new();
    }
    let rebels: usize = world.risings.iter().map(|r| r.rebels.len()).sum();
    format!("Risings of the commons. {} going on, with {rebels} rebels.", world.risings.len())
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for r in &world.risings {
        [r.tribe, r.leader, r.since, r.spark as u32, r.camps.len() as u32, r.rebels.len() as u32, r.peak].into_iter().for_each(&mut mix);
        r.camps.iter().for_each(|&c| mix(c as u32));
        r.rebels.iter().for_each(|&id| mix(id));
    }
    for (&t, &until) in &world.peasants.remitted {
        mix(t);
        mix(until);
    }
    for (&t, &until) in &world.peasants.cowed {
        mix(t);
        mix(until);
    }
    let draws = world.peasants_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Sex, ages};
    use crate::world::Config;

    /// One people of forty grown men under a chief, the commons going hungry under them, a few of
    /// them following one of their own.
    fn people_of(seed: u64, grievance: f32) -> (World, Vec<SimId>) {
        let cfg = Config { peasant_revolts: true, crime: true, starting_population: 40, ..Config::bare() };
        let mut w = World::new(cfg, 6);
        w.peasants_rng = rand::SeedableRng::seed_from_u64(seed);
        let m = w.tribes[0].members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner, s.patron, s.sex) = (ages::ADULT + 24, None, None, None, None, Sex::Male);
            (s.wives, s.children) = (Vec::new(), Vec::new());
            (s.grievance, s.starvation) = (grievance, if grievance > 0.0 { 0.5 } else { -0.5 });
            s.traits.set(Trait::Ambition, 60.0);
        }
        for &id in &m[2..6] {
            w.sim_mut(id).patron = Some(m[1]);
        }
        let chief = m[0];
        w.tribes[0].chief = Some(chief);
        w.tribes[0].chief_since = 0;
        w.month = 600;
        let s = w.sim_mut(chief);
        (s.grievance, s.starvation) = (0.0, -0.5);
        (w, m)
    }

    fn raise(w: &mut World) {
        for _ in 0..5000 {
            let ledger = Ledger::new(w);
            stir(w, 0, &ledger);
            if !w.risings.is_empty() {
                return;
            }
        }
        panic!("nobody rose");
    }

    /// Runs the rising to its end, at most ten years.
    fn run(w: &mut World) {
        for _ in 0..120 {
            month(w);
            if w.risings.is_empty() {
                return;
            }
        }
        panic!("it never ended");
    }

    #[test]
    fn whoever_is_played_does_not_lead_or_join_a_peasant_rising() {
        let (mut w, m) = people_of(1, 1.0);
        let angry = [(m[1], 2.0)];
        let ledger = Ledger::new(&w);
        assert_eq!(first(&w, 0, &ledger, &angry), Some(m[1]));
        crate::living::act(&mut w, crate::god::Act::Live(Some(m[1]))).unwrap();
        assert_eq!(first(&w, 0, &ledger, &angry), None);
        let mut rebels = Vec::new();
        for _ in 0..50 { join(&mut w, &angry, &mut rebels); }
        assert!(rebels.is_empty());
    }

    #[test]
    fn the_hungry_and_aggrieved_rise_and_the_content_do_not() {
        let (mut w, m) = people_of(1, 0.0);
        for _ in 0..2000 {
            month(&mut w);
        }
        assert!(w.risings.is_empty() && w.stats.peasants.started == 0);
        let (mut w, m2) = people_of(1, 2.0);
        assert_eq!(m, m2);
        raise(&mut w);
        let r = &w.risings[0];
        assert!(r.rebels.len() >= FEWEST && r.rebels.contains(&r.leader) && !r.rebels.contains(&m[0]));
        assert_eq!(r.leader, m[1], "whoever has a following goes first");
        assert!(w.chronicle.iter().any(|e| e.text.contains("to rise against")));
        assert_eq!(w.stats.peasants.sparks[Spark::Famine as usize], 1, "they are hungry");
    }

    #[test]
    fn nobody_rises_with_nobody_above_them_and_it_takes_no_draws_when_off() {
        let (mut w, _) = people_of(2, 2.0);
        w.tribes[0].chief = None;
        for _ in 0..2000 {
            month(&mut w);
        }
        assert_eq!(w.stats.peasants.started, 0);
        let (mut w, _) = people_of(2, 2.0);
        w.cfg.peasant_revolts = false;
        let before = w.peasants_rng.get_word_pos();
        for _ in 0..100 {
            month(&mut w);
        }
        assert_eq!(w.peasants_rng.get_word_pos(), before);
        assert!(w.risings.is_empty());
    }

    #[test]
    fn a_generous_ruler_buys_it_off_and_asks_less_for_years() {
        let mut bought = 0;
        for seed in 0..20 {
            let (mut w, m) = people_of(seed, 2.0);
            let s = w.sim_mut(m[0]);
            s.traits.set(Trait::Generosity, 100.0);
            s.traits.set(Trait::Ambition, 0.0);
            s.norms[HARSHNESS] = 0.0;
            w.tribes[0].customs[HARSHNESS] = 0.0;
            w.sim_mut(m[3]).debt = 5.0;
            raise(&mut w);
            run(&mut w);
            if w.stats.peasants.ends[End::BoughtOff as usize] == 1 {
                bought += 1;
                w.activate(0);
                assert_eq!(asked(&w), Some(1.0 - REMIT));
                let less = nobility::tribute_asked(&w);
                w.month += REMITTED;
                assert_eq!(asked(&w), None);
                assert!(nobility::tribute_asked(&w) > less);
                w.activate(0);
                assert!(w.tribes[0].concession_until > 600);
                assert!(w.stats.peasants.forgiven >= 0.0);
            }
        }
        assert!(bought >= 5, "{bought}");
    }

    #[test]
    fn a_harsh_ruler_with_fighters_puts_it_down_and_the_camp_keeps_quiet() {
        let mut ends = [0u32; ENDS];
        let mut executed = 0;
        for seed in 0..20 {
            let (mut w, m) = people_of(seed, 2.0);
            let s = w.sim_mut(m[0]);
            s.traits.set(Trait::Generosity, 0.0);
            s.norms[HARSHNESS] = 1.0;
            w.tribes[0].customs[HARSHNESS] = 1.0;
            // Twelve fighters in the chief's pay, armed and content.
            for &id in &m[28..40] {
                let s = w.sim_mut(id);
                (s.role, s.retainer_of, s.grievance, s.starvation) = (Some(specialists::Role::Fighter), Some(m[0]), 0.0, -0.5);
                s.skills[crate::skills::FIGHTING] = 1.0;
            }
            raise(&mut w);
            run(&mut w);
            for (e, n) in ends.iter_mut().zip(w.stats.peasants.ends) {
                *e += n;
            }
            executed += w.stats.peasants.executed;
            if w.stats.peasants.ends[End::PutDown as usize] == 1 {
                assert!(!w.peasants.cowed.is_empty());
                let ledger = Ledger::new(&w);
                for _ in 0..500 {
                    stir(&mut w, 0, &ledger);
                }
                assert!(w.risings.is_empty(), "the camp is cowed");
            }
        }
        assert!(ends[End::PutDown as usize] >= 5 && executed > 0, "{ends:?} {executed}");
    }

    #[test]
    fn rebels_who_win_keep_the_plots_they_rented() {
        let mut won = 0;
        for seed in 0..30 {
            let (mut w, m) = people_of(seed, 2.0);
            // No ruler, only a landlord whom they pay rent.
            w.tribes[0].chief = None;
            let lord = m[0];
            for &id in &m[1..12] {
                w.leases.push(crate::tenants::Lease { tenant: id, lord, plots: 2 });
            }
            raise(&mut w);
            run(&mut w);
            if w.stats.peasants.ends[End::Won as usize] == 1 {
                won += 1;
                let t = &w.stats.peasants;
                assert!(t.lords_killed + t.lords_driven <= 1);
                if !w.sim(lord).alive {
                    assert!(t.plots > 0, "the plots of a dead lord are theirs");
                }
            }
        }
        assert!(won > 0, "{won}");
    }

    #[test]
    fn csv_rows_are_as_long_as_the_header() {
        for on in [true, false] {
            let (mut w, _) = people_of(1, 0.0);
            w.cfg.peasant_revolts = on;
            w.record_year();
            let mut out = Vec::new();
            crate::report::write_csv(std::slice::from_ref(&w), &mut out).unwrap();
            let text = String::from_utf8(out).unwrap();
            let mut lines = text.lines();
            let head = lines.next().unwrap();
            assert_eq!(head.contains(",risings_started,"), on);
            assert!(lines.all(|l| l.split(',').count() == head.split(',').count()), "{on}");
        }
        let (w, _) = people_of(1, 0.0);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
