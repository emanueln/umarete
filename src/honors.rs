//! Honors: who sits at court beside a ruler, and what a people gives those who did well by it.
//!
//! **The court.** One person can hear only so much. The ruler of a people that is more than a chief's
//! following looks for four others: a steward for the stores and dues, a marshal for the host, a
//! high judge and somebody to keep what is written. They weigh how able each one is, how far they
//! trust them and how far they fear them, as they do with a general (see `generals`), and where birth
//! counts, how well born they are. Officers live off the ruler's stores. One who goes unpaid too
//! long goes home. What they are called depends on how the people is ruled.
//!
//! **What they are good for.** With able officers a court hears more of the quarrels and petitions
//! that come in from afar (see `realms`). An able steward sees that more of the dues from the provinces
//! arrive, and a grasping one helps themself. The marshal leads the host where the ruler is not with it. The high judge
//! goes by the law. All of them stand by whoever made them, more or less, when it comes to blows.
//!
//! **What they cost.** There are fewer seats than people who want one. The ambitious who are passed
//! over hold it against whoever sits there, and those put out of office, against the ruler.
//!
//! **Triumphs.** Whoever wins a great battle or conquers a people may ask to come home in triumph.
//! Where citizens meet or a council rules it is theirs to give; elsewhere the ruler's. They
//! weigh what was won against what a loved general might do next. A triumph costs the
//! ruler a feast; the town forgets some of what it holds against them, and those who marched love their general the more.
//! A general who is refused does not forget it, and may go for the seat the sooner (see `generals`).
//!
//! **Honors for life.** Where citizens meet, one old magistrate or victor at a time is held for the
//! first of them; elsewhere a ruler may raise somebody who served them long. People listen to them
//! when they choose who is to lead. Where birth counts, the child of someone who had a triumph has
//! something of it too.
//!
//! Rolls are on `World::honors_rng`. `--no-honors` turns it off.

use crate::culture::HIERARCHY;
use crate::epithets::{self, Epithet};
use crate::generals;
use crate::genes::Trait;
use crate::sim::SimId;
use crate::statecraft::Regime;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::{household, specialists, warbands, writing};
use rand::Rng;
use std::collections::BTreeMap;

/// Grown people from which a ruler keeps a court.
const COURT: usize = 60;
/// What a ruler weighs next to ability: trust, birth where it counts, fear, and keeping who sits there
/// already; and the least ability anyone is taken on for.
const TRUST: f32 = 0.5;
const BIRTH: f32 = 0.3;
const FEAR: f32 = 0.6;
const STAY: f32 = 0.15;
const LEAST: f32 = 0.3;
/// Months of food an officer is paid a month, what the ruler keeps back for their own table, how many
/// months one waits for it, and the prestige of the post.
const PAY: f32 = 0.3;
const TABLE: f32 = 2.0;
const PATIENT: u32 = 6;
const LOOKED_UP_TO: f32 = 0.04;
/// How much more a court hears for the ablest steward, marshal, high judge and keeper of what is written.
const HEARS: [f32; POSTS] = [0.10, 0.05, 0.15, 0.20];
/// Share of the dues lost on the road that the ablest steward saves, and share of what arrives that the
/// most grasping one keeps.
const SAVES: f32 = 0.3;
const SKIMS: f32 = 0.15;
/// How much more a ruler trusts their marshal with a host, and how far officers stand by the ruler, next to
/// someone sworn to them.
pub(crate) const MARSHAL: f32 = 0.2;
const STANDS_BY: f32 = 0.7;
/// How hard the most ambitious take it to be passed over and to be put out of office.
const PASSED_OVER: f32 = 0.35;
const PUT_OUT: f32 = 0.5;
/// Fewest foes for a triumph over a people that was conquered, and in a battle alone; the foes that are as
/// many as can count; and the months before the same general can ask again.
const CONQUERED: u32 = 8;
const GREAT: u32 = 25;
const HOST: f32 = 60.0;
const AGAIN: u32 = 60;
/// How ready a ruler is to give a triumph, and what a great victory, trust, fear, and their own ambition do to it.
const READY: f32 = 0.35;
const VICTORY: f32 = 0.4;
const TRUSTED: f32 = 0.4;
const FEARED: f32 = 0.9;
const ENVY: f32 = 0.2;
/// The prestige of a triumph, share of the ruler's stores the feast takes at most and food for each guest, and
/// share of their grievance the town and the host let go.
const GLORY: f32 = 3.0;
const FEAST: f32 = 0.15;
const PLATE: f32 = 0.1;
const TOWN: f32 = 0.15;
const HOME: f32 = 0.25;
/// How hard it is to be refused one, at the least and for the most ambitious; what the host makes of it; and
/// months a played ruler can leave it unanswered.
const REFUSED: f32 = 0.2;
const REFUSED_MORE: f32 = 0.4;
const HOST_MINDS: f32 = 0.05;
const WAITS: u32 = 3;
/// How much closer those who marched with a general hold to one who had a triumph.
pub(crate) const DEVOTED: f32 = 0.15;
/// Age and prestige from which someone may be held for the first of their people, years in office at court
/// that count for as much as two as a magistrate, and the yearly chance.
const OLD: u32 = 45 * 12;
const KNOWN: f32 = 10.0;
const LONG: u32 = 5 * 12;
const RAISED: f64 = 0.25;
/// How much a people's custom has to hold with birth for honors to pass to a child.
const BY_BLOOD: f32 = 0.5;
/// How much sooner people would have someone lead them for each honor.
const LIKED: [f32; 3] = [0.15, 0.15, 0.07];
const OFFICE: f32 = 0.05;

pub const POSTS: usize = 4;

/// A seat at court.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Post {
    Steward,
    Marshal,
    Judge,
    Scribe,
}

impl Post {
    pub const ALL: [Post; POSTS] = [Post::Steward, Post::Marshal, Post::Judge, Post::Scribe];

    /// What whoever sits there is called under this kind of rule.
    pub fn title(self, regime: Regime) -> &'static str {
        match (self, regime) {
            (Post::Steward, Regime::Council | Regime::League) => "treasurer",
            (Post::Steward, Regime::Merchants) => "keeper of the purse",
            (Post::Steward, Regime::Temple) => "keeper of the temple stores",
            (Post::Steward, _) => "steward",
            (Post::Marshal, Regime::Council | Regime::Merchants) => "captain-general",
            (Post::Marshal, Regime::Temple) => "captain of the temple host",
            (Post::Marshal, Regime::League) => "general of the league",
            (Post::Marshal, _) => "marshal",
            (Post::Judge, Regime::Temple) => "judge of the holy law",
            (Post::Judge, _) => "high judge",
            (Post::Scribe, Regime::Kingship) => "chancellor",
            (Post::Scribe, Regime::Temple) => "keeper of the scrolls",
            (Post::Scribe, _) => "first scribe",
        }
    }
}

/// Whoever sits in a seat, since when, and how able they are, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Officer {
    pub who: SimId,
    pub since: u32,
    pub able: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Court {
    /// The ruler who chose them.
    pub by: SimId,
    pub seats: [Option<Officer>; POSTS],
    /// Months in a row they weren't paid.
    pub unpaid: u32,
}

/// What someone was given for life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Award {
    /// They came home in triumph.
    Triumph,
    /// The first of the citizens, or of those who served a ruler.
    First,
    /// Their mother or father had a triumph.
    Inherited,
}

/// A victory somebody may want a triumph for.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub tribe: u32,
    pub general: SimId,
    pub foes: u32,
    /// The people conquered, if one was.
    pub over: Option<String>,
    pub month: u32,
    /// What a ruler who is played has said to it (see `living`).
    pub word: Option<bool>,
}

impl Claim {
    fn worthy(&self) -> bool {
        self.foes >= if self.over.is_some() { CONQUERED } else { GREAT }
    }

    /// How great it was, 0 to 1.
    fn size(&self) -> f32 {
        0.5 * (self.foes as f32 / HOST).min(1.0) + if self.over.is_some() { 0.5 } else { 0.0 }
    }

    fn over(&self) -> String {
        self.over.as_ref().map_or_else(|| "after a great battle".to_string(), |n| format!("over the {n}"))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub courts: BTreeMap<u32, Court>,
    pub awards: BTreeMap<SimId, Vec<(Award, u32)>>,
    /// When a general last had an answer.
    pub answered: BTreeMap<SimId, u32>,
    /// This month's victories.
    pub won: Vec<Claim>,
    /// What waits for the word of a ruler who is played (see `living`).
    pub asked: Vec<Claim>,
    /// Those a ruler who is played would have held for the first of their people.
    pub named: Vec<SimId>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub appointed: [u32; POSTS],
    /// Officers put out by their ruler or a new one, and who left unpaid.
    pub put_out: u32,
    pub unpaid: u32,
    pub passed_over: u32,
    /// Triumphs given, to rulers themselves among them, and refused.
    pub triumphs: u32,
    pub own: u32,
    pub refused: u32,
    pub firsts: u32,
    pub inherited: u32,
    /// Food officers were paid, and that a grasping steward kept.
    pub pay: f64,
    pub skimmed: f64,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.honors && world.cfg.statecraft && world.cfg.specialists
}

// ---- What others ask ----

fn seat(world: &World, tribe: u32, post: Post) -> Option<&Officer> {
    world.honors.courts.get(&tribe)?.seats[post as usize].as_ref()
}

/// Who holds a post among a people, if anyone does.
pub(crate) fn holder(world: &World, tribe: u32, post: Post) -> Option<SimId> {
    seat(world, tribe, post).map(|o| o.who).filter(|&id| world.sim(id).alive && world.sim(id).tribe == tribe)
}

fn office(world: &World, id: SimId) -> Option<Post> {
    let tribe = world.sim(id).tribe;
    Post::ALL.into_iter().find(|&p| holder(world, tribe, p) == Some(id))
}

fn has(world: &World, id: SimId, award: Award) -> bool {
    world.honors.awards.get(&id).is_some_and(|a| a.iter().any(|x| x.0 == award))
}

pub(crate) fn triumphed(world: &World, id: SimId) -> bool {
    has(world, id, Award::Triumph)
}

/// How many more quarrels and petitions the court of a people hears for its officers.
pub(crate) fn hears(world: &World, t: &Tribe) -> f32 {
    let Some(court) = world.honors.courts.get(&t.id) else { return 1.0 };
    1.0 + court.seats.iter().zip(HEARS).filter_map(|(s, h)| s.map(|o| h * o.able)).sum::<f32>()
}

/// How much of the dues of the active tribe's provinces arrive, with a steward to see to it.
pub(crate) fn arrives(world: &World, word: f32) -> f32 {
    match seat(world, world.tribe.id, Post::Steward) {
        Some(o) => word + SAVES * o.able * (1.0 - word),
        None => word,
    }
}

/// The steward of the active tribe takes their own share of what arrived. Returns what is left for the ruler.
pub(crate) fn skimmed(world: &mut World, food: f32) -> f32 {
    let Some(who) = holder(world, world.tribe.id, Post::Steward) else { return food };
    let s = world.sim(who);
    let grasping = ((s.t(Trait::Ambition) - s.t(Trait::Generosity)) / 100.0).max(0.0) * (1.0 - s.t(Trait::Loyalty) / 100.0);
    let kept = SKIMS * grasping * food;
    if kept > 0.0 {
        household::put(world, who, kept);
        world.stats.honors.skimmed += kept as f64;
    }
    food - kept
}

/// How far an officer stands by the ruler who made them, next to someone sworn to them.
pub(crate) fn stands_by(world: &World, id: SimId, ruler: SimId) -> f32 {
    let made = world.honors.courts.get(&world.sim(id).tribe).is_some_and(|c| c.by == ruler && c.seats.iter().flatten().any(|o| o.who == id));
    if made { STANDS_BY } else { 0.0 }
}

/// How much sooner people would have someone lead them for the honors they have.
pub(crate) fn regard(world: &World, id: SimId) -> f32 {
    let given: f32 = world.honors.awards.get(&id).map_or(0.0, |a| a.iter().map(|x| LIKED[x.0 as usize]).sum());
    given + if office(world, id).is_some() { OFFICE } else { 0.0 }
}

/// What the first of a people is called.
fn first(world: &World, t: &Tribe) -> &'static str {
    if sits(world, t.id) {
        return "first citizen";
    }
    match t.state.regime {
        Regime::Kingship => "companion of the crown",
        Regime::Temple => "friend of the temple",
        _ => "elder of the people",
    }
}

/// What someone is called for an office they hold or an honor they were given, the greatest first.
pub(crate) fn title(world: &World, id: SimId) -> Option<&'static str> {
    if !on(world) || !world.sim(id).alive {
        return None;
    }
    let t = world.tribe_around(id);
    let regime = t.state.regime;
    if let Some(p) = office(world, id) {
        return Some(p.title(regime));
    }
    if world.citizens.bodies.get(&t.id).is_some_and(|b| b.sitting && b.magistrates.contains(&id)) {
        return Some("magistrate");
    }
    if t.state.governors.iter().any(|g| g.who == id) || t.realm.provinces.iter().any(|p| p.governor == Some(id)) {
        return Some("governor");
    }
    if world.generals.appointed.get(&t.id).is_some_and(|a| a.0 == id && Some(a.1) == t.chief) {
        return Some("general");
    }
    if crate::armies::commander_of(world, t.id) == Some(id) {
        return Some("commander of the army");
    }
    if crate::courts::sits(world, t.id, id) {
        return Some("judge");
    }
    has(world, id, Award::First).then(|| first(world, t))
}

/// What there is to say of someone's honors, each to follow "She".
pub(crate) fn told(world: &World, id: SimId) -> Vec<(&'static str, u32)> {
    let say = |a: Award| match a {
        Award::Triumph => "came home in triumph",
        Award::First => "was raised above the others for life",
        Award::Inherited => "came into the name of someone who had a triumph",
    };
    world.honors.awards.get(&id).into_iter().flatten().map(|&(a, m)| (say(a), m)).collect()
}

// ---- The court ----

/// How able someone is for a post, 0 to 1.
fn able(world: &World, id: SimId, post: Post) -> f32 {
    let s = world.sim(id);
    let wits = s.t(Trait::Intelligence) / 100.0;
    let reads = writing::literate(s) as u8 as f32;
    match post {
        Post::Steward => 0.7 * wits + 0.3 * reads,
        Post::Marshal => {
            let leads = warbands::led_by(world, id).is_some() || crate::armies::officer(world, s.tribe, id);
            generals::art(world, id) + if leads { 0.3 } else { 0.0 }
        }
        Post::Judge => 0.4 * wits + 0.2 * reads + if crate::courts::sits(world, s.tribe, id) { 0.3 } else { 0.0 } + if s.age >= OLD { 0.1 } else { 0.0 },
        Post::Scribe if reads > 0.0 => 0.7 * writing::learning(s) + if specialists::is_scribe(s) { 0.3 } else { 0.0 },
        Post::Scribe => 0.0,
    }
    .clamp(0.0, 1.0)
}

/// Whether someone of the active tribe could sit at court.
fn free(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && s.bond.is_none() && !s.is_bound(world.month) && s.tribe == world.tribe.id && world.tribe.chief != Some(id)
}

/// Once a month in the active tribe: officers are paid, and once a year, or when somebody new has the
/// seat, the ruler looks at who sits there.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let id = world.tribe.id;
    let t = &world.tribe;
    if t.outcast.is_some() || !t.chiefdom || t.state.regime == Regime::Chiefs {
        world.honors.courts.remove(&id);
        return;
    }
    // While nobody has the seat, those at court wait for whoever comes next.
    let Some(ruler) = t.chief.filter(|&c| world.sim(c).alive) else { return };
    let mut court = world.honors.courts.remove(&id).unwrap_or(Court { by: ruler, seats: [None; POSTS], unpaid: 0 });
    for s in &mut court.seats {
        *s = s.filter(|o| free(world, o.who));
    }
    pay(world, ruler, &mut court);
    let new = court.by != ruler;
    if new || world.month % 12 == id % 12 {
        court = review(world, ruler, court);
    }
    if court.seats.iter().any(Option::is_some) {
        world.honors.courts.insert(id, court);
    }
}

fn pay(world: &mut World, ruler: SimId, court: &mut Court) {
    let officers: Vec<SimId> = court.seats.iter().flatten().map(|o| o.who).collect();
    if officers.is_empty() {
        return;
    }
    let store = household::owner(world, ruler);
    let due = PAY * officers.len() as f32;
    if world.sim(store).store - TABLE < due {
        court.unpaid += 1;
        if court.unpaid >= PATIENT {
            // The least loyal is the first to go home.
            let gone = court.seats.iter().enumerate().filter_map(|(i, o)| o.map(|o| (world.sim(o.who).t(Trait::Loyalty), i))).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            court.seats[gone] = None;
            world.stats.honors.unpaid += 1;
        }
        return;
    }
    court.unpaid = 0;
    world.holdings_mut(store).store -= due;
    world.stats.honors.pay += due as f64;
    for id in officers {
        household::put(world, id, PAY);
        world.holdings_mut(id).prestige += LOOKED_UP_TO;
    }
}

/// The ruler of the active tribe looks for the best they can find for each seat.
fn review(world: &mut World, ruler: SimId, old: Court) -> Court {
    let tribe = world.tribe.id;
    let who: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| free(world, m)).collect();
    let mut court = Court { by: ruler, seats: [None; POSTS], unpaid: old.unpaid };
    if who.len() < COURT {
        return court;
    }
    let birth = BIRTH * world.tribe.customs[HIERARCHY];
    let sharp = 0.5 + world.sim(ruler).t(Trait::Intelligence) / 100.0;
    let own: Vec<f32> = who.iter().map(|&id| TRUST * generals::trust(world, ruler, id) - FEAR * generals::fear(world, ruler, id) + birth * world.sim(id).rank).collect();
    let mut taken: Vec<SimId> = Vec::new();
    for post in Post::ALL {
        let held = old.seats[post as usize];
        let mut best: Option<(f32, SimId, f32)> = None;
        let mut rival: Option<(f32, SimId)> = None;
        for (&id, own) in who.iter().zip(&own) {
            let able = able(world, id, post);
            // Whoever is played is not made to serve (see `living`).
            if able < LEAST || taken.contains(&id) || crate::living::is(world, id) && held.is_none_or(|o| o.who != id) {
                continue;
            }
            let stays = held.is_some_and(|o| o.who == id && old.by == ruler);
            let score = able * sharp + own + if stays { STAY } else { 0.0 };
            // What everyone thinks they are worth, the ruler's fear of them left out.
            let hopes = able * world.sim(id).t(Trait::Ambition) / 100.0;
            if world.sim(id).t(Trait::Ambition) > 60.0 && rival.is_none_or(|r| hopes > r.0) {
                rival = Some((hopes, id));
            }
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, id, able));
            }
        }
        let best = best.filter(|b| b.0 > 0.0);
        if let Some(o) = held.filter(|o| best.is_none_or(|b| b.1 != o.who) && !taken.contains(&o.who)) {
            world.stats.honors.put_out += 1;
            let sting = PUT_OUT * world.sim(o.who).t(Trait::Ambition) / 100.0;
            violence::resent(world, o.who, ruler, sting, Cause::PutOut);
        }
        let Some((_, id, able)) = best else { continue };
        taken.push(id);
        let stays = held.filter(|o| o.who == id);
        court.seats[post as usize] = Some(Officer { who: id, since: stays.map_or(world.month, |o| o.since), able });
        if stays.is_some() {
            continue;
        }
        world.stats.honors.appointed[post as usize] += 1;
        let title = post.title(world.tribe.state.regime);
        world.chronicle(ChronicleKind::Leadership, 1, tribe, format!("{} made {} {title} of the {}", person(ruler), person(id), people(tribe)));
        if let Some((hopes, r)) = rival.filter(|r| r.1 != id) && world.honors_rng.gen_bool(hopes.clamp(0.0, 1.0) as f64) {
            world.stats.honors.passed_over += 1;
            violence::resent(world, r, id, PASSED_OVER * world.sim(r).t(Trait::Ambition) / 100.0, Cause::PassedOver);
        }
    }
    court
}

// ---- Triumphs ----

/// `general` led `ours` of their people against `foes` of another and won.
pub(crate) fn won(world: &mut World, general: SimId, foes: u32) {
    if on(world) {
        let claim = Claim { tribe: world.sim(general).tribe, general, foes, over: None, month: world.month, word: None };
        world.honors.won.push(claim);
    }
}

/// The host of a people that just won its battle has conquered another.
pub(crate) fn conquered(world: &mut World, tribe: u32, name: &str) {
    if let Some(c) = world.honors.won.iter_mut().rev().find(|c| c.tribe == tribe) {
        c.over = Some(name.to_string());
    }
}

/// Whether the citizens of a people meet.
fn sits(world: &World, tribe: u32) -> bool {
    crate::citizens::on(world) && world.citizens.bodies.get(&tribe).is_some_and(|b| b.sitting)
}

/// Whether it is for the citizens or a council to say, rather than for the ruler alone.
fn together(world: &World, t: &Tribe) -> bool {
    sits(world, t.id) || matches!(t.state.regime, Regime::Council | Regime::Merchants | Regime::League)
}

/// The end of a month: those who won a great victory ask for a triumph. All tribes must be in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    for claim in std::mem::take(&mut world.honors.asked) {
        let still = world.tribe_index(claim.tribe).and_then(|t| world.tribes[t].chief).is_some_and(|c| crate::living::is(world, c));
        if let Some(word) = claim.word.filter(|_| still) {
            settle(world, claim, word);
        } else if still && world.month < claim.month + WAITS {
            world.honors.asked.push(claim);
        } else {
            settle(world, claim, false);
        }
    }
    for id in std::mem::take(&mut world.honors.named) {
        if let Some(t) = world.tribe_index(world.sim(id).tribe).filter(|&t| may_be_first(world, &world.tribes[t], id).is_ok()) {
            raise(world, t, id);
        }
    }
    let mut claims = std::mem::take(&mut world.honors.won);
    // The greatest victory of the month speaks for whoever won several.
    claims.sort_by(|a, b| b.size().total_cmp(&a.size()).then(a.general.cmp(&b.general)));
    for c in claims {
        if !c.worthy() || world.honors.answered.get(&c.general).is_some_and(|&m| world.month < m + AGAIN) || world.honors.asked.iter().any(|a| a.general == c.general) {
            continue;
        }
        let Some(t) = world.tribe_index(c.tribe).map(|t| &world.tribes[t]) else { continue };
        let Some(ruler) = t.chief.filter(|&r| t.chiefdom && t.outcast.is_none() && world.sim(r).alive) else { continue };
        if !world.sim(c.general).alive || world.sim(c.general).tribe != c.tribe {
            continue;
        }
        if crate::living::is(world, ruler) && !together(world, t) {
            world.honors.asked.push(c);
            continue;
        }
        let p = grants(world, ruler, &c);
        let yes = world.honors_rng.gen_bool(p);
        settle(world, c, yes);
    }
}

/// Those of a people who wait for the word of a ruler who is played.
pub(crate) fn waiting(world: &World, tribe: u32) -> impl Iterator<Item = &Claim> {
    world.honors.asked.iter().filter(move |c| c.tribe == tribe)
}

/// The ruler who is played has said yes or no. It is done at the end of the month.
pub(crate) fn answer(world: &mut World, general: SimId, yes: bool) {
    if let Some(c) = world.honors.asked.iter_mut().find(|c| c.general == general) {
        c.word = Some(yes);
    }
}

/// How likely `ruler`, or those who rule with them, are to give a general their triumph.
fn grants(world: &World, ruler: SimId, c: &Claim) -> f64 {
    let ambition = world.sim(ruler).t(Trait::Ambition) / 100.0;
    if c.general == ruler {
        return (READY + 0.6 * ambition).min(1.0) as f64;
    }
    let t = &world.tribes[world.tribe_index(c.tribe).unwrap()];
    let fear = FEARED * generals::fear(world, ruler, c.general);
    // Many who rule together care less whose friend it is, and envy nobody in particular.
    let own = if together(world, t) { 0.1 } else { TRUSTED * generals::trust(world, ruler, c.general) - ENVY * ambition };
    (READY + VICTORY * c.size() + own - fear).clamp(0.05, 0.95) as f64
}

/// Those of a people who marched under a general and are alive.
fn marched(world: &World, c: &Claim) -> Vec<SimId> {
    let under = world.generals.under.iter().filter(|x| *x.1 == c.general).map(|x| *x.0);
    under.filter(|&x| world.sim(x).alive && world.sim(x).tribe == c.tribe).collect()
}

/// A general has their answer.
fn settle(world: &mut World, c: Claim, yes: bool) {
    let Some(t) = world.tribe_index(c.tribe) else { return };
    let Some(ruler) = world.tribes[t].chief.filter(|&r| world.sim(r).alive) else { return };
    let general = c.general;
    if !world.sim(general).alive || world.sim(general).tribe != c.tribe {
        return;
    }
    let (month, own, many) = (world.month, general == ruler, together(world, &world.tribes[t]));
    world.honors.answered.insert(general, month);
    let host = marched(world, &c);
    if !yes {
        // Rulers who think better of their own triumph wrong nobody.
        if own {
            return;
        }
        world.stats.honors.refused += 1;
        let afraid = generals::fear(world, ruler, general) > 0.3;
        let sting = REFUSED + REFUSED_MORE * world.sim(general).t(Trait::Ambition) / 100.0;
        violence::resent(world, general, ruler, sting, Cause::NoTriumph);
        for x in host {
            world.holdings_mut(x).grievance += HOST_MINDS;
        }
        let who = if many { format!("Those who rule the {}", people(c.tribe)) } else { person(ruler) };
        let why = if afraid { ", for fear of what they might ask for next" } else { "" };
        world.chronicle(ChronicleKind::Leadership, 2, c.tribe, format!("{who} would not let {} come home in triumph {}{why}", person(general), c.over()));
        return;
    }
    world.stats.honors.triumphs += 1;
    world.stats.honors.own += own as u32;
    if !triumphed(world, general) {
        world.honors.awards.entry(general).or_default().push((Award::Triumph, month));
    }
    // The feast is on the ruler: half of it goes home with the host and half with the general.
    let store = household::owner(world, ruler);
    let feast = (FEAST * (world.sim(store).store - TABLE).max(0.0)).min(PLATE * (host.len() + 1) as f32);
    world.holdings_mut(store).store -= feast;
    if host.is_empty() {
        household::put(world, general, feast);
    } else {
        household::put(world, general, 0.5 * feast);
        for &x in &host {
            household::put(world, x, 0.5 * feast / host.len() as f32);
        }
    }
    world.holdings_mut(general).prestige += GLORY * (1.0 + c.size());
    let home = world.sim(ruler).camp;
    for x in world.tribes[t].members.clone() {
        if world.sim(x).alive && world.sim(x).camp == home {
            world.holdings_mut(x).grievance *= 1.0 - TOWN;
        }
    }
    for x in host {
        world.holdings_mut(x).grievance *= 1.0 - HOME;
    }
    if let Some(g) = world.holdings_mut(general).grudges.iter_mut().find(|g| g.against == ruler) {
        g.weight *= 0.5;
    }
    epithets::consider(world, general, Epithet::Victorious);
    let text = if many && !own {
        format!("The {} gave {} a triumph {}", people(c.tribe), person(general), c.over())
    } else {
        format!("{} came home to the {} in triumph {}, the spoils in front and the host behind", person(general), people(c.tribe), c.over())
    };
    world.chronicle(ChronicleKind::Leadership, 3, c.tribe, text);
}

// ---- Honors for life ----

/// The living first of a people.
fn first_of(world: &World, tribe: u32) -> Option<SimId> {
    world.honors.awards.keys().copied().find(|&id| world.sim(id).alive && world.sim(id).tribe == tribe && has(world, id, Award::First))
}

/// Whether someone may be held for the first of their people, by the ruler's word or without it.
pub(crate) fn may_be_first(world: &World, t: &Tribe, id: SimId) -> Result<(), &'static str> {
    let s = world.sim(id);
    if !s.alive || s.tribe != t.id || !s.is_adult() || s.is_bound(world.month) || t.chief == Some(id) {
        return Err("choose another free grown person of your people");
    }
    if first_of(world, t.id).is_some() {
        return Err("someone living has that honor already");
    }
    let served = world.citizens.served.get(&id).is_some_and(|&n| n >= 2);
    let officer = world.honors.courts.get(&t.id).is_some_and(|c| c.seats.iter().flatten().any(|o| o.who == id && world.month >= o.since + LONG));
    if s.age < OLD || s.prestige < KNOWN || !(served || officer || triumphed(world, id)) {
        return Err("they have not done enough for it, or are too young");
    }
    Ok(())
}

fn raise(world: &mut World, t: usize, id: SimId) {
    let what = first(world, &world.tribes[t]);
    let tribe = world.tribes[t].id;
    let month = world.month;
    world.honors.awards.entry(id).or_default().push((Award::First, month));
    world.stats.honors.firsts += 1;
    let s = world.holdings_mut(id);
    s.prestige += GLORY;
    s.grievance *= 0.5;
    world.chronicle(ChronicleKind::Leadership, 2, tribe, format!("{} was held from then on for the {what} of the {}", person(id), people(tribe)));
}

/// Once a year: honors of the dead pass on or are forgotten, and peoples choose who is first among them.
pub(crate) fn year(world: &mut World) {
    if !on(world) {
        return;
    }
    let dead: Vec<SimId> = world.honors.awards.keys().copied().filter(|&id| !world.sim(id).alive).collect();
    for id in dead {
        let had = triumphed(world, id);
        world.honors.awards.remove(&id);
        let Some(t) = world.tribe_index(world.sim(id).tribe).filter(|_| had) else { continue };
        if world.tribes[t].customs[HIERARCHY] < BY_BLOOD {
            continue;
        }
        let children = world.sim(id).children.iter().map(|&c| world.sim(c));
        let heir = children.filter(|c| c.alive && c.is_adult() && c.tribe == world.tribes[t].id).max_by_key(|c| (c.age, std::cmp::Reverse(c.id))).map(|c| c.id);
        if let Some(h) = heir.filter(|&h| !has(world, h, Award::Inherited)) {
            world.honors.awards.entry(h).or_default().push((Award::Inherited, world.month));
            world.stats.honors.inherited += 1;
        }
    }
    let month = world.month;
    let mut answered = std::mem::take(&mut world.honors.answered);
    answered.retain(|&id, &mut m| world.sim(id).alive && month < m + AGAIN);
    world.honors.answered = answered;
    let there: Vec<u32> = world.tribes.iter().map(|t| t.id).collect();
    world.honors.courts.retain(|t, _| there.contains(t));
    for t in 0..world.tribes.len() {
        let tribe = &world.tribes[t];
        let citizens = sits(world, tribe.id);
        let ruler = tribe.chief.filter(|&c| world.sim(c).alive && tribe.chiefdom && tribe.state.regime != Regime::Chiefs);
        // A ruler who is played says it themself.
        if !citizens && ruler.is_none_or(|r| crate::living::is(world, r)) || first_of(world, tribe.id).is_some() {
            continue;
        }
        let fit = tribe.members.iter().copied().filter(|&m| may_be_first(world, tribe, m).is_ok());
        let Some(best) = fit.max_by(|&a, &b| world.sim(a).prestige.total_cmp(&world.sim(b).prestige).then(b.cmp(&a))) else { continue };
        if world.honors_rng.gen_bool(RAISED) {
            raise(world, t, best);
        }
    }
}

// ---- Reports ----

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub courts: u32,
    pub officers: u32,
    pub triumphs: u32,
    pub refused: u32,
    pub honored: u32,
}

pub(crate) const CSV_HEAD: &str = ",courts_kept,court_officers,triumphs,triumphs_refused,honored_living";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{}", self.courts, self.officers, self.triumphs, self.refused, self.honored)
    }
}

pub(crate) fn year_row(world: &World) -> Year {
    let h = &world.honors;
    Year {
        courts: h.courts.len() as u32,
        officers: h.courts.values().map(|c| c.seats.iter().flatten().count() as u32).sum(),
        triumphs: world.stats.honors.triumphs,
        refused: world.stats.honors.refused,
        honored: h.awards.keys().filter(|&&id| world.sim(id).alive).count() as u32,
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.honors;
    let y = year_row(world);
    let [stewards, marshals, judges, scribes] = t.appointed;
    format!(
        "Honors: {} courts with {} officers now; {stewards} stewards, {marshals} marshals, {judges} high judges and {scribes} keepers of what is written were made, {} put out and {} left unpaid, for {:.0} food in pay and {:.0} a steward kept; {} took it ill to be passed over; {} triumphs, {} of them rulers' own, and {} refused; {} people were held for the first of theirs, and {} came into a triumph by birth",
        y.courts, y.officers, t.put_out, t.unpaid, t.pay, t.skimmed, t.passed_over, t.triumphs, t.own, t.refused, t.firsts, t.inherited
    )
}

/// A line for the live view (see `live::notes`), or nothing.
pub(crate) fn shown(world: &World) -> String {
    let y = year_row(world);
    if !on(world) || y.courts + y.honored == 0 {
        return String::new();
    }
    format!("Honors. {} at court with {} rulers, and {} who were honored for life; {} triumphs so far.", y.officers, y.courts, y.honored, y.triumphs)
}

/// The officers of every people, as `(tribe, what they are called, who, since)`.
pub(crate) fn officers(world: &World) -> Vec<(u32, &'static str, SimId, u32)> {
    let mut all = Vec::new();
    for (&t, c) in &world.honors.courts {
        let Some(i) = world.tribe_index(t) else { continue };
        let regime = world.tribes[i].state.regime;
        all.extend(Post::ALL.into_iter().filter_map(|p| c.seats[p as usize].filter(|o| world.sim(o.who).alive).map(|o| (t, p.title(regime), o.who, o.since))));
    }
    all
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    let h = &world.honors;
    for (&t, c) in &h.courts {
        [t, c.by, c.unpaid].into_iter().for_each(&mut mix);
        for (i, o) in c.seats.iter().enumerate().filter_map(|(i, o)| o.map(|o| (i, o))) {
            [i as u32, o.who, o.since, o.able.to_bits()].into_iter().for_each(&mut mix);
        }
    }
    for (&id, a) in &h.awards {
        a.iter().for_each(|&(a, m)| [id, a as u32, m].into_iter().for_each(&mut mix));
    }
    for (&id, &m) in &h.answered {
        [id, m].into_iter().for_each(&mut mix);
    }
    for c in h.won.iter().chain(&h.asked) {
        [c.tribe, c.general, c.foes, c.month, c.word.map_or(0, |w| 1 + w as u32)].into_iter().for_each(&mut mix);
    }
    h.named.iter().for_each(|&id| mix(id));
    let draws = world.honors_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    /// A kingdom of `n` grown-ups, all alike, with a rich ruler who is the first of them.
    fn kingdom(n: u32, on: bool) -> (World, Vec<SimId>) {
        let cfg = Config { founding_tribes: 1, starting_population: n, honors: on, statecraft: true, specialists: true, generals: true, crime: true, writing: true, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            (s.age, s.mother, s.father, s.partner, s.patron, s.knows) = (30 * 12, None, None, None, None, 0);
            for t in Trait::ALL {
                s.traits.set(t, 50.0);
            }
        }
        (w.tribe.chief, w.tribe.chiefdom, w.tribe.state.regime) = (Some(m[0]), true, Regime::Kingship);
        w.sim_mut(m[0]).store = 100.0;
        w.tribes[0] = (*w.tribe).clone();
        w.month = w.tribe.id % 12 + 120;
        (w, m)
    }

    fn claim(w: &World, general: SimId, over: bool) -> Claim {
        Claim { tribe: w.tribe.id, general, foes: 30, over: over.then(|| "Neighbours".into()), month: w.month, word: None }
    }

    #[test]
    fn a_ruler_of_many_keeps_a_court_and_it_hears_more() {
        let (mut w, m) = kingdom(80, true);
        w.sim_mut(m[1]).traits.set(Trait::Intelligence, 100.0);
        // Two who can write: one of them is judge.
        for id in [m[2], m[4]] {
            w.sim_mut(id).knows = crate::tech::with(&[crate::tech::Tech::Writing]);
        }
        w.sim_mut(m[3]).traits.set(Trait::Ambition, 100.0);
        tribe_month(&mut w);
        let t = w.tribe.id;
        assert_eq!((holder(&w, t, Post::Steward), holder(&w, t, Post::Judge), holder(&w, t, Post::Scribe)), (Some(m[1]), Some(m[2]), Some(m[4])));
        assert!(hears(&w, &w.tribe) > 1.0 && arrives(&w, 0.5) > 0.5);
        let steward = holder(&w, t, Post::Steward).unwrap();
        assert_eq!(title(&w, steward), Some("steward"));
        assert_eq!(stands_by(&w, steward, m[0]), STANDS_BY);
        assert!(regard(&w, steward) > 0.0);
        // They live off the ruler.
        let (store, own) = (w.sim(m[0]).store, w.sim(steward).store);
        w.month += 1;
        tribe_month(&mut w);
        assert!(w.sim(m[0]).store < store && w.sim(steward).store > own);
        // A ruler with nothing to give is left alone in the end.
        w.sim_mut(m[0]).store = 0.0;
        for _ in 0..60 {
            w.month += 1;
            if w.month % 12 != t % 12 { tribe_month(&mut w); }
        }
        assert!(w.honors.courts.is_empty() && hears(&w, &w.tribe) == 1.0);
        assert!(w.stats.honors.unpaid > 0);
    }

    #[test]
    fn the_court_waits_for_the_next_ruler_who_chooses_again() {
        let (mut w, m) = kingdom(80, true);
        w.sim_mut(m[1]).traits.set(Trait::Intelligence, 100.0);
        tribe_month(&mut w);
        let t = w.tribe.id;
        let since = w.honors.courts[&t].seats[0].unwrap().since;
        w.month += 1;
        w.tribe.chief = None;
        tribe_month(&mut w);
        assert_eq!(holder(&w, t, Post::Steward), Some(m[1]));
        w.tribe.chief = Some(m[2]);
        w.month += 1;
        tribe_month(&mut w);
        assert_eq!((w.honors.courts[&t].by, w.honors.courts[&t].seats[0].map(|o| (o.who, o.since))), (m[2], Some((m[1], since))));
        assert_eq!(w.stats.honors.appointed[0], 1);
        // Among equals nobody keeps a court.
        w.tribe.state.regime = Regime::Chiefs;
        tribe_month(&mut w);
        assert!(w.honors.courts.is_empty());
    }

    #[test]
    fn whoever_is_put_out_of_office_or_passed_over_minds() {
        let (mut w, m) = kingdom(80, true);
        w.sim_mut(m[1]).traits.set(Trait::Intelligence, 70.0);
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 80.0);
        tribe_month(&mut w);
        assert_eq!(holder(&w, w.tribe.id, Post::Steward), Some(m[1]));
        // Someone far abler and more trusted comes along.
        w.sim_mut(m[2]).traits.set(Trait::Intelligence, 100.0);
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.month += 12;
        tribe_month(&mut w);
        assert_eq!(holder(&w, w.tribe.id, Post::Steward), Some(m[2]));
        assert!(w.stats.honors.put_out > 0 || holder(&w, w.tribe.id, Post::Judge) == Some(m[1]));
        assert!(w.sim(m[1]).grudges.iter().any(|g| g.against == m[0] && matches!(g.cause, Cause::PutOut)));
    }

    #[test]
    fn a_triumph_is_loved_and_a_refusal_remembered() {
        for yes in [true, false] {
            let (mut w, m) = kingdom(30, true);
            let (ruler, general, soldier) = (m[0], m[1], m[2]);
            w.generals.under.insert(soldier, general);
            for &id in &m { w.sim_mut(id).grievance = 1.0; }
            let (glory, store) = (w.sim(general).prestige, w.sim(ruler).store);
            let c = claim(&w, general, true);
            settle(&mut w, c, yes);
            assert_eq!(triumphed(&w, general), yes);
            assert_eq!(w.sim(general).prestige > glory, yes);
            assert_eq!(w.sim(ruler).store < store, yes);
            assert_eq!(w.sim(soldier).grievance < 1.0, yes);
            assert_eq!(w.sim(general).grudges.iter().any(|g| g.against == ruler && matches!(g.cause, Cause::NoTriumph)), !yes);
            assert_eq!((w.stats.honors.triumphs, w.stats.honors.refused), (yes as u32, !yes as u32));
            assert_eq!(regard(&w, general) > 0.0, yes);
        }
    }

    #[test]
    fn rulers_fear_a_famous_and_grasping_general() {
        let (mut w, m) = kingdom(30, true);
        let c = claim(&w, m[1], true);
        let plain = grants(&w, m[0], &c);
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
        w.generals.leaders.insert(m[1], generals::Leader { skill: 0.8, won: 12, ..Default::default() });
        assert!(grants(&w, m[0], &c) < plain - 0.2);
        assert!(grants(&w, m[0], &claim(&w, m[0], true)) > plain, "their own is another matter");
    }

    #[test]
    fn small_wins_and_the_same_general_soon_again_ask_nothing() {
        let (mut w, m) = kingdom(30, true);
        won(&mut w, m[1], 5);
        let t = w.tribe.id;
        conquered(&mut w, t, "Few");
        month(&mut w);
        assert!(w.honors.answered.is_empty() && w.honors.won.is_empty());
        won(&mut w, m[1], 40);
        month(&mut w);
        assert_eq!(w.stats.honors.triumphs + w.stats.honors.refused, 1);
        won(&mut w, m[1], 40);
        month(&mut w);
        assert_eq!(w.stats.honors.triumphs + w.stats.honors.refused, 1);
    }

    #[test]
    fn one_at_a_time_is_first_and_a_triumph_passes_to_a_child_where_birth_counts() {
        let (mut w, m) = kingdom(30, true);
        let (victor, other, child) = (m[1], m[2], m[3]);
        for id in [victor, other] {
            w.sim_mut(id).age = OLD;
            w.sim_mut(id).prestige = 20.0;
            w.honors.awards.insert(id, vec![(Award::Triumph, 0)]);
        }
        w.tribes[0].customs[HIERARCHY] = 0.9;
        for _ in 0..60 { year(&mut w); }
        assert_eq!(w.stats.honors.firsts, 1);
        assert_eq!(title(&w, first_of(&w, w.tribes[0].id).unwrap()), Some("companion of the crown"));
        w.sim_mut(victor).children = vec![child];
        w.sim_mut(victor).alive = false;
        year(&mut w);
        assert!(has(&w, child, Award::Inherited) && !triumphed(&w, victor));
    }

    #[test]
    fn switched_off_nothing_is_kept_or_drawn() {
        let (mut w, m) = kingdom(80, false);
        tribe_month(&mut w);
        won(&mut w, m[1], 50);
        month(&mut w);
        year(&mut w);
        assert!(w.honors == State::default() && w.stats.honors == Tally::default());
        assert_eq!((title(&w, m[1]), regard(&w, m[1]), hears(&w, &w.tribe), arrives(&w, 0.4)), (None, 0.0, 1.0, 0.4));
        assert_eq!(w.honors_rng.get_word_pos(), 0);
    }
}
