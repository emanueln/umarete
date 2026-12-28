//! Forms of rule, and what peoples swear to each other.
//!
//! A people that has grown big enough, and has a chief, comes to be **ruled in a way of its own**.
//! Which way it is comes of who counts for something in it:
//!
//! - **a kingship** where people look up to their betters, and one family has held the seat for
//!   some time. The eldest child follows, and if they are too young someone minds the seat;
//! - **a council** of the heads of the noble houses, or of the camps where there are not yet two
//!   houses (see `polities`), who choose one of themselves every few years;
//! - **merchants**, whose houses choose one of their masters for a short term, with a voice for
//!   everyone in a house by the coin they have. They ask small tolls and would rather trade than fight;
//! - **a temple**, whose priests put the most devout of them over everybody for life;
//! - **a league** of camps among people who think little of rank. Every free grown-up has a voice.
//!
//! Where people serve for a term, someone else takes the seat without a fight when it is up,
//! unless whoever sits in it won't go and has the strength to stay. When someone takes the seat by
//! force who had no claim to it, there is an end to any of these but a kingship. What may follow
//! instead of a chief, after either, is told in `polities`.
//!
//! In camps far from their own, rulers have **governors**: kin, if they can. A governor collects for
//! the ruler and keeps some of it, and sees to it that the ruler's word counts there. One with
//! ambition and little loyalty may go their own way with the whole province.
//!
//! Between peoples there are, besides the treaties of `letters`:
//!
//! - **royal marriages** between grown children or siblings of rulers, which keep the peace as
//!   long as both live;
//! - **hostages**: grown kin of a chief who pays tribute, at the court of whoever is paid. Those
//!   who break with their overlord put them at risk;
//! - **leagues** of peoples who fear the same neighbour and come to each other's defence.
//!
//! What temples, rulers and houses have against each other weighs on all of this (see
//! `temple_politics`).
//!
//! With `--no-statecraft` there are only chiefs, tribute and treaties, as before. Rolls are on
//! `World::statecraft_rng`.

use crate::publicworks;
use crate::reputation;
use crate::belief;
use crate::camp::{self, NO_CAMP};
use crate::civil::{self, Spark};
use crate::culture;
use crate::genes::Trait;
use crate::guards;
use crate::guilds;
use crate::heirs;
use crate::intertribal;
use crate::marriage;
use crate::nobility;
use crate::pantheon;
use crate::polities;
use crate::politics::{self, ElectionMethod};
use crate::sim::{DeathCause, Sim, SimId};
use crate::social::{self, Factions};
use crate::specialists;
use crate::temple_politics;
use crate::tribute::{self, Allies};
use crate::vice;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::BTreeSet;

/// Free grown people it takes to be ruled in any of these ways, the share of that below which
/// it is all forgotten again, and the months that takes, or that nothing is put by for a chief.
const STATE: usize = 40;
const FORGOTTEN: f32 = 0.6;
const FADES: u16 = 36;
/// How much has to speak for a way of ruling, how much more than for the one there is, and the
/// monthly chance that it comes to that.
const FIT: f32 = 0.6;
const BETTER: f32 = 0.2;
const COMES_ABOUT: f64 = 1.0 / 48.0;
/// Years that the first of a council, of merchants and of a league serve.
const TERMS: [u32; 3] = [6, 3, 4];
/// Chance that someone with everything it takes won't go when their term is up.
const WONT_GO: f64 = 0.5;
/// Ambition from which anyone thinks of it, where a seat may be fought over (see `civil`).
const TEMPTED: f32 = 30.0;
/// What a voter would sooner have than a new face, for each term someone has served.
const TIRED_OF: f32 = 0.15;
/// People who follow someone, for them to have a claim to lead a league.
const FOLLOWED: usize = 5;
/// How often people try to take a seat that comes round anyway, and one that is holy.
const COMES_ROUND: f64 = 0.5;
const HOLY: f64 = 0.5;

/// Grown people in a camp, and steps from the ruler's, for it to have a governor; the monthly
/// chance that one is sent.
pub(crate) const PROVINCE: usize = 10;
const FAR: usize = 2;
const SENT: f64 = 1.0 / 12.0;
/// Months of food people are left with, the share of the rest that a governor collects each month,
/// and the most of that which a grasping one keeps.
const LEFT: f32 = 2.0;
const COLLECTS: f32 = 0.02;
const SKIMS: f32 = 0.5;
/// How much of the defiance of a camp a loyal governor leaves, and of the will to leave the people.
const IN_HAND: f32 = 0.35;
const HELD: f32 = 0.6;
/// Monthly chance that the least loyal and most ambitious governor of a strong province leaves with it,
/// and what is left of that among kin.
const REVOLT: f64 = 0.04;
const KIN: f64 = 0.35;

/// Monthly chance that two rulers who get on marry two of theirs to each other, and how much better they get on for it.
const MATCH: f64 = 0.06;
const WED: f32 = 0.2;
/// Relation below which nobody thinks of it.
const ON_TERMS: f32 = -0.1;
/// What is left of the will to attack in-laws, those one is in league with, and an overlord who has one's child.
const IN_LAWS: f64 = 0.35;
const SWORN: f64 = 0.1;
const AT_COURT: f32 = 0.3;
/// Monthly chance that an overlord asks for a hostage, years they stay, and what it does between the peoples.
const ASKED: f64 = 0.02;
const YEARS: u32 = 10;
const BACK: f32 = 0.1;
/// Harshness from which a hostage pays for what their people did, and what that does.
const HARSH: f32 = 0.55;
const KILLED: f32 = 0.4;

/// Monthly chance that two peoples who fear the same neighbour swear to stand together, or that another one joins them.
const LEAGUE: f64 = 0.02;
const FRIENDS: f32 = 0.15;
const HOSTILE: f32 = -0.05;
/// How much bigger than each of them that neighbour has to be, most who join, and years a league outlives its reason.
const FEARED: f32 = 1.15;
const MOST: usize = 6;
const OUTLIVES: u32 = 20;
/// Relation at which someone leaves a league.
const FALLEN_OUT: f32 = -0.15;

/// How a people is ruled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Regime {
    /// By a chief, whoever that is.
    #[default]
    Chiefs,
    Kingship,
    Council,
    Merchants,
    Temple,
    League,
}

impl Regime {
    pub const ALL: [Regime; 6] = [Regime::Chiefs, Regime::Kingship, Regime::Council, Regime::Merchants, Regime::Temple, Regime::League];

    pub fn name(self) -> &'static str {
        match self {
            Regime::Chiefs => "chiefs",
            Regime::Kingship => "kingship",
            Regime::Council => "council of nobles",
            Regime::Merchants => "merchant republic",
            Regime::Temple => "temple",
            Regime::League => "league of camps",
        }
    }

    fn term(self) -> Option<u32> {
        match self {
            Regime::Council => Some(TERMS[0] * 12),
            Regime::Merchants => Some(TERMS[1] * 12),
            Regime::League => Some(TERMS[2] * 12),
            _ => None,
        }
    }
}

/// Someone who runs a camp for the ruler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Governor {
    pub who: SimId,
    pub cell: usize,
    pub since: u32,
}

/// How a people is ruled, and who minds what for whom.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub regime: Regime,
    pub since: u32,
    /// Rulers of one blood in a row before this one.
    pub line: u16,
    /// Terms in a row that this one has served.
    pub terms: u16,
    /// The month the present term is up.
    pub until: Option<u32>,
    /// The child whose seat the ruler minds.
    pub minds: Option<SimId>,
    pub governors: Vec<Governor>,
    /// Months in a row that there have been too few of them, or too little put by.
    pub lean: u16,
    /// Set for a moment when someone gets the seat as the custom has it.
    pub(crate) chosen: bool,
}

/// What ties two peoples together by way of two of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    Marriage,
    /// The first of `Tie::who` is at the court of the second of `Tie::between`.
    Hostage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tie {
    pub kind: Bond,
    pub between: [u32; 2],
    pub who: [SimId; 2],
    pub since: u32,
}

/// Peoples who have sworn to defend each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Alliance {
    pub members: Vec<u32>,
    pub against: u32,
    pub since: u32,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Times a people came to be ruled in each way, and tribe-months of it.
    pub begun: [u32; 6],
    pub months: [u32; 6],
    /// Rulers chosen by custom, of them those who had another term, and children who came into their own.
    pub chosen: u32,
    pub again: u32,
    pub of_age: u32,
    /// Those who wouldn't give a child its seat, or go when their term was up, and ways of ruling ended by force.
    pub usurped: u32,
    pub stayed: u32,
    pub overthrown: u32,
    /// Ways of ruling that were forgotten because there were too few people, or too little put by.
    pub faded: u32,
    pub governors: u32,
    pub collected: f64,
    pub skimmed: f64,
    pub revolts: u32,
    pub marriages: u32,
    pub hostages: u32,
    pub returned: u32,
    pub killed: u32,
    pub leagues: u32,
    pub joined: u32,
    pub dissolved: u32,
    /// Battles in which someone came to help because of a league, and how many did.
    pub defended: u32,
    pub helpers: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.statecraft
}

// ---- Who rules, and how ----

/// Whether someone could sit in the seat of the active tribe.
fn free(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribe.members.contains(&id)
}

fn grown(world: &World) -> usize {
    world.tribe.members.iter().filter(|&&id| { let s = world.sim(id); s.alive && s.is_adult() && !s.is_bound(world.month) }).count()
}

/// Heads of the noble houses of the active tribe.
pub(crate) fn nobles(world: &World) -> Vec<SimId> {
    let any = polities::on(world);
    let ours = |h: &&nobility::NobleHouse| h.ended.is_none() && h.tribe == world.tribe.id && h.members.len() > 1 && (any || crate::peerage::has_a_say(world, h)) && free(world, h.head);
    world.noble_houses.iter().filter(ours).map(|h| h.head).collect()
}

/// Who may sit in a council: the heads of the noble houses, and where there are not yet two of
/// them, those who speak for the camps of settled people under a chief.
fn peers(world: &World) -> Vec<SimId> {
    let mut heads = nobles(world);
    heads.sort_unstable();
    heads.dedup();
    if heads.len() < 2 && polities::camp_heads_sit(world) {
        heads.extend(elders(world));
        heads.sort_unstable();
        heads.dedup();
    }
    heads
}

/// Its merchant houses, by their place in `World::guilds`.
pub(crate) fn houses(world: &World) -> Vec<u32> {
    guilds::houses(world).into_iter().filter(|&g| { let h = &world.guilds[g as usize]; h.tribe == world.tribe.id && free(world, h.master) }).collect()
}

/// Who would share the rule between them, were it a council's or the merchants'.
pub(crate) fn seats(world: &World, regime: Regime) -> Vec<SimId> {
    let mut who = match regime {
        Regime::Council => nobles(world),
        Regime::Merchants => houses(world).into_iter().map(|g| world.guilds[g as usize].master).collect(),
        _ => Vec::new(),
    };
    who.sort_unstable();
    who.dedup();
    who
}

fn priests(world: &World) -> Vec<SimId> {
    let faith = world.tribe.faith;
    if !world.cfg.belief || faith == belief::NO_FAITH {
        return Vec::new();
    }
    world.tribe.members.iter().copied().filter(|&id| free(world, id) && specialists::is_priest(world.sim(id)) && pantheon::theirs(&world.tribe, world.sim(id).faith)).collect()
}

/// Those who speak for a camp of some size.
fn elders(world: &World) -> Vec<SimId> {
    let camps = camp::camps(world).into_iter().filter(|(cell, m)| *cell != NO_CAMP && m.len() >= PROVINCE);
    camps.filter_map(|(_, m)| camp::head_of(world, &m)).filter(|&id| free(world, id)).collect()
}

/// How much speaks for each way of ruling the active tribe, 0 to about 1.
pub(crate) fn leanings(world: &World) -> [f32; 6] {
    let t = &world.tribe;
    let (rank, faith) = (t.customs[culture::HIERARCHY], t.customs[culture::FAITH]);
    let few = |n: usize, most: usize| n.min(most) as f32;
    let custom = |m: ElectionMethod| if t.election == m { 0.1 } else { 0.0 };
    let chief = t.chief.filter(|&c| world.sim(c).alive);
    let (nobles, houses, camps) = (nobles(world).len(), houses(world).len(), elders(world).len());
    let new = polities::on(world);
    let peers = if new { peers(world).len() } else { nobles };
    // A priest who holds to their house does the temple no good.
    let priests = priests(world).into_iter().filter(|&p| temple_politics::wholehearted(world, p)).count();
    let line = t.state.line.min(3) as f32;
    let devout = chief.is_some_and(|c| belief::called(world.sim(c)) && pantheon::theirs(t, world.sim(c).faith) && temple_politics::wholehearted(world, c));
    // A dynasty and a custom of following by birth are much the same thing, and count once.
    let born = if new { (0.12 * line).max(custom(ElectionMethod::Hereditary)) } else { 0.12 * line + custom(ElectionMethod::Hereditary) };
    let kingship = 0.2 + 0.45 * rank + born - polities::against_crown(world) * few(nobles, 3) + crate::peerage::one_hand(world) + crate::crowns::need(world, grown(world)) + polities::crown(world, devout);
    // Houses and camp heads count for a council sooner, and more of them count for less each.
    let (least, each) = match (new, nobles >= 2) {
        (false, _) => (0.1, 0.09),
        (true, true) => (0.24, 0.07),
        (true, false) => (0.18, 0.07),
    };
    let council = if peers < 2 { 0.0 } else { least + 0.45 * rank + each * few(peers, 4) - 0.05 * line + custom(ElectionMethod::Elder) + publicworks::meet(world, t.id) + polities::law(world) };
    let rich = chief.is_some_and(|c| guilds::patrician(world, c));
    let merchants = if houses == 0 { 0.0 } else { 0.52 + 0.13 * few(houses, 3) + if rich { 0.25 } else { 0.0 } - 0.15 * rank + publicworks::meet(world, t.id) + polities::law(world) + polities::coin(world) };
    // Priests with no great temple or records to rule by are at a loss.
    let unfounded = if polities::founded(world) { 0.0 } else { 0.15 };
    let temple = if priests == 0 { 0.0 } else { 0.4 * faith + 0.2 * belief::strength(world, t).min(1.0) + 0.05 * few(priests, 3) + if devout { 0.1 } else { 0.0 } + publicworks::holy(world, t.id) - unfounded };
    let league = if camps < 2 { 0.0 } else { 0.65 * (1.0 - rank) + 0.06 * few(camps, 4) + 0.1 * (1.0 - t.customs[culture::HARSHNESS]) + custom(ElectionMethod::Vote) + polities::banded(world) };
    let mut all = [0.0, kingship, council, merchants, temple.max(0.0), league];
    for (x, by) in all.iter_mut().zip(temple_politics::sway(world)) {
        // What nothing speaks for, a quarrel doesn't bring about.
        if *x > 0.0 {
            *x += by;
        }
    }
    all
}

/// The way of ruling that comes about in the active tribe, if any does.
fn turns_to(world: &World) -> Option<Regime> {
    let all = leanings(world);
    let now = world.tribe.state.regime;
    let kept = all[now as usize] + if now == Regime::Chiefs { 0.0 } else { BETTER };
    let best = Regime::ALL.into_iter().fold(Regime::Chiefs, |a, b| if all[b as usize] > all[a as usize] { b } else { a });
    (best != now && all[best as usize] >= FIT.max(kept)).then_some(best)
}

/// The month of the active tribe, before anyone thinks about who should lead it.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() {
        return;
    }
    let n = grown(world);
    let lean = !world.tribe.chiefdom || (n as f32) < FORGOTTEN * STATE as f32;
    world.tribe.state.lean = if lean { world.tribe.state.lean.saturating_add(1) } else { 0 };
    if world.tribe.state.regime != Regime::Chiefs && world.tribe.state.lean >= FADES {
        world.stats.statecraft.faded += 1;
        let (id, was) = (world.tribe.id, world.tribe.state.regime);
        world.tribe.state = State { line: world.tribe.state.line, ..State::default() };
        world.chronicle(ChronicleKind::Leadership, 2, id, format!("The {} were too few, or had too little put by, to go on being ruled {}", people(id), by(world, was)));
    }
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else { return };
    if world.tribe.chiefdom {
        temple_politics::tribe_month(world, chief);
        crate::legitimacy::month(world, chief);
        crate::alliances::month(world, chief);
    } else {
        temple_politics::lapse(world);
        crate::legitimacy::lapse(world);
        crate::alliances::lapse(world);
    }
    // How they are ruled, and for how long, waits until a war over who does is over (see `civil`).
    let at_war = world.tribe.civil_war.is_some();
    if !at_war && world.tribe.chiefdom && n >= STATE && let Some(new) = turns_to(world) && world.statecraft_rng.gen_bool(COMES_ABOUT) {
        begin(world, new, chief);
    }
    world.stats.statecraft.months[world.tribe.state.regime as usize] += 1;
    grows_up(world, chief);
    if !at_war && world.tribe.state.until.is_some_and(|m| world.month >= m) {
        term_up(world);
    }
    govern(world);
}

fn by(world: &World, r: Regime) -> &'static str {
    match r {
        Regime::Chiefs => "by whoever is chief",
        Regime::Kingship => "by kings",
        Regime::Council if !polities::on(world) || nobles(world).len() >= 2 => "by a council of nobles",
        Regime::Council => "by a council of camp heads",
        Regime::Merchants => "by the masters of its merchant houses",
        Regime::Temple => "by its priests",
        Regime::League => "by a council of all its camps",
    }
}

/// The active tribe is ruled this way from now on.
pub(crate) fn install(world: &mut World, new: Regime) {
    let state = &mut world.tribe.state;
    (state.regime, state.since, state.terms, state.minds) = (new, world.month, 0, None);
    state.until = new.term().map(|t| world.month + t);
    world.stats.statecraft.begun[new as usize] += 1;
}

fn begin(world: &mut World, new: Regime, chief: SimId) {
    let (id, was) = (world.tribe.id, world.tribe.state.regime);
    let first = world.stats.statecraft.begun[new as usize] == 0;
    install(world, new);
    let who = person(chief);
    let them = people(id);
    let text = match new {
        Regime::Kingship => format!("{who} had themself made {} of the {them}, to be followed by their children", crown(world.sim(chief))),
        Regime::Council if polities::on(world) && nobles(world).len() < 2 => format!("Those who speak for the camps of the {them} agreed to rule them together, with one of them at the head for {} years at a time, {who} for now", TERMS[0]),
        Regime::Council => format!("The heads of the noble houses of the {them} agreed to rule them together, with one of them at the head for {} years at a time, {who} for now", TERMS[0]),
        Regime::Merchants => format!("The merchant houses of the {them} took the rule into their own hands: their masters choose one of themselves every {} years, and began with {who}", TERMS[1]),
        Regime::Temple => format!("The priests of the {them} rule them now, and {who} in their name"),
        Regime::League => format!("The camps of the {them} swore to settle everything together. Every free voice counts, and {who} leads them for {} years", TERMS[2]),
        Regime::Chiefs => return,
    };
    let after = if was == Regime::Chiefs { String::new() } else { format!(". Until then they were ruled {}", by(world, was)) };
    let tail = if first { ". It was the first time that anyone was ruled like that" } else { "" };
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, id, format!("{text}{after}{tail}"));
}

fn crown(s: &Sim) -> &'static str {
    if s.is_female() { "queen" } else { "king" }
}

/// What the ruler of a people is called.
pub fn title(world: &World, regime: Regime, id: SimId) -> &'static str {
    match regime {
        Regime::Chiefs => "chief",
        Regime::Kingship => crown(world.sim(id)),
        Regime::Council => "first of the council",
        Regime::Merchants => "first of the merchants",
        Regime::Temple => if world.sim(id).is_female() { "high priestess" } else { "high priest" },
        Regime::League => "speaker of the league",
    }
}

/// Whoever minded the seat for a child gives it up, or doesn't.
fn grows_up(world: &mut World, chief: SimId) {
    let Some(child) = world.tribe.state.minds else { return };
    if !world.sim(child).alive || child == chief || !world.tribe.members.contains(&child) {
        world.tribe.state.minds = None;
        return;
    }
    if !free(world, child) {
        return;
    }
    world.tribe.state.minds = None;
    let id = world.tribe.id;
    let c = world.sim(chief);
    let clings = (0.2 + 0.6 * c.t(Trait::Ambition) / 100.0 - 0.4 * c.t(Trait::Loyalty) / 100.0).clamp(0.05, 0.9) as f64;
    if world.statecraft_rng.gen_bool(clings) {
        world.stats.statecraft.usurped += 1;
        world.sim_mut(child).grievance += 0.6;
        world.chronicle(ChronicleKind::Leadership, 3, id, format!("{}, who minded the seat of the {} for {}, would not give it up when {} was grown", person(chief), people(id), person(child), person(child)));
        crate::epithets::consider(world, chief, crate::epithets::Epithet::Usurper);
        return;
    }
    world.stats.statecraft.of_age += 1;
    hand_over(world, child);
}

/// Someone else takes the seat without a fight.
pub(crate) fn hand_over(world: &mut World, to: SimId) {
    politics::end_reign(world);
    world.tribe.state.chosen = true;
    politics::install_chief(world, to);
    world.tribe.state.chosen = false;
}

/// Everyone who has a voice names whom they would sooner have; ties go to who comes first.
/// The least backed drops out until one has more than all others.
fn elect(world: &World, pool: &[SimId], voters: &[(SimId, usize)]) -> Option<SimId> {
    let (sits, terms) = (world.tribe.last_chief, world.tribe.state.terms as f32);
    let view = |v: SimId| -> Vec<f32> {
        let like = |&c: &SimId| heirs::liking(world, world.sim(v), world.sim(c)) - if Some(c) == sits && c != v { TIRED_OF * terms } else { 0.0 };
        pool.iter().map(like).collect()
    };
    let views: Vec<Vec<f32>> = voters.iter().map(|&(v, _)| view(v)).collect();
    let weight: Vec<usize> = voters.iter().map(|v| v.1).collect();
    heirs::most_backed(&views, &weight, pool.len()).map(|(won, ..)| pool[won])
}

/// Whether enough people follow someone for them to have a claim of their own.
fn followed(world: &World, id: SimId) -> bool {
    world.tribe.members.iter().filter(|&&m| world.sim(m).alive && world.sim(m).patron == Some(id)).count() >= FOLLOWED
}

/// Whether someone could have had the seat of the active tribe by custom, had it been given to them.
fn has_a_claim(world: &World, id: SimId) -> bool {
    match world.tribe.state.regime {
        Regime::Chiefs | Regime::Kingship => true,
        Regime::Council => {
            let noble = world.noble_houses.iter().any(|h| h.ended.is_none() && h.tribe == world.tribe.id && h.members.contains(&id));
            // Where camp heads sit, one has to be followed: a chief heads their own camp anyway.
            noble || polities::on(world) && nobles(world).len() < 2 && polities::camp_heads_sit(world) && followed(world, id)
        }
        Regime::Merchants => houses(world).iter().any(|&g| world.guilds[g as usize].members.contains(&id)),
        Regime::Temple => priests(world).contains(&id) || belief::called(world.sim(id)) && pantheon::theirs(&world.tribe, world.sim(id).faith),
        // Who speaks for a camp anyway. (A chief always does, so that says nothing.)
        Regime::League => followed(world, id),
    }
}

/// Whom the custom of the active tribe puts into its seat, if it has one and there is anyone.
pub(crate) fn named(world: &World) -> Option<SimId> {
    named_after(world, None)
}

/// The same once this ruler is out of the running, who may still sit in it and have a voice.
pub(crate) fn named_after(world: &World, gone: Option<SimId>) -> Option<SimId> {
    let stays = |c: &SimId| Some(*c) != gone;
    let once = |mut v: Vec<SimId>| { v.sort_unstable(); v.dedup(); v };
    match world.tribe.state.regime {
        Regime::Chiefs => None,
        Regime::Kingship => {
            let last = world.sim(world.tribe.last_chief?);
            let eldest = |ids: &mut dyn Iterator<Item = SimId>| ids.filter(|&c| free(world, c) && stays(&c)).max_by_key(|&c| (crate::descent::first(world, world.sim(c)), world.sim(c).age, std::cmp::Reverse(c)));
            // Someone with too bad a name has to stand back for the next, if there is one.
            let decent = guards::on(world).then(|| eldest(&mut last.children.iter().copied().filter(|&c| !guards::unfit(world, c)))).flatten();
            let kin = |c: &SimId| *c != last.id && social::close_kin(world.sim(*c), last);
            let child = decent.or_else(|| eldest(&mut last.children.iter().copied()));
            // Where the seat goes through sons, a brother or nephew comes before a daughter (see `descent`).
            match child {
                Some(c) if crate::descent::sons_first(world) && world.sim(c).is_female() => eldest(&mut world.tribe.members.iter().copied().filter(kin).filter(|&k| !world.sim(k).is_female())).or(child),
                Some(c) => Some(c),
                None => eldest(&mut world.tribe.members.iter().copied().filter(kin)),
            }
        }
        Regime::Council => {
            let heads = once(peers(world));
            let pool: Vec<SimId> = heads.iter().copied().filter(stays).collect();
            elect(world, &pool, &heads.iter().map(|&h| (h, 1)).collect::<Vec<_>>())
        }
        Regime::Merchants => {
            let houses = houses(world);
            let pool = once(houses.iter().map(|&g| world.guilds[g as usize].master).filter(stays).collect());
            let voters = once(houses.iter().flat_map(|&g| world.guilds[g as usize].members.iter().copied()).filter(|&m| free(world, m)).collect());
            elect(world, &pool, &voters.into_iter().map(|v| (v, 1 + world.sim(v).coin.max(0.0) as usize)).collect::<Vec<_>>())
        }
        Regime::Temple => priests(world).into_iter().filter(stays).max_by(|&a, &b| belief::calling(world.sim(a)).total_cmp(&belief::calling(world.sim(b))).then(b.cmp(&a))),
        Regime::League => {
            let pool = once(elders(world).into_iter().chain(world.tribe.chief).filter(stays).collect());
            let voters: Vec<(SimId, usize)> = world.tribe.members.iter().copied().filter(|&m| free(world, m)).map(|m| (m, 1)).collect();
            elect(world, &pool, &voters)
        }
    }
}

/// The seat of the active tribe is empty. Whoever custom names takes it, without a fight. `heir`
/// has the dead ruler's following. Returns whether anyone did, and whether that changed who follows whom.
pub(crate) fn fill(world: &mut World, f: &Factions, heir: Option<SimId>) -> Option<bool> {
    if !on(world) || world.tribe.state.regime == Regime::Chiefs {
        return None;
    }
    let child = (world.tribe.state.regime == Regime::Kingship).then(|| minor(world)).flatten();
    let mut won = named(world)?;
    // Kin only mind the seat for a child who has a better right to it.
    let last = world.tribe.last_chief;
    let mut own = last.is_some_and(|l| world.sim(l).children.contains(&won));
    // Where sons come first, a grown daughter only minds the seat for a young brother. A mother minds
    // it before anyone else (see `descent`).
    if child.is_some_and(|c| own && crate::descent::first(world, world.sim(c)) > crate::descent::first(world, world.sim(won))) {
        own = false;
    }
    if let Some(m) = child.filter(|_| !own).and_then(|c| crate::descent::mother(world, c)) {
        won = m;
        crate::descent::minds(world);
    }
    world.tribe.state.minds = child.filter(|_| !own);
    guards::passed_over(world, won);
    let mut changed = heir.is_some_and(|h| h != won && heirs::seat(world, f, h, won));
    world.tribe.state.chosen = true;
    changed |= politics::install_chief(world, won);
    world.tribe.state.chosen = false;
    if let Some(c) = world.tribe.state.minds {
        let id = world.tribe.id;
        world.chronicle(ChronicleKind::Leadership, 2, id, format!("{} minds the seat of the {} until {} is grown", person(won), people(id), person(c)));
    }
    Some(changed)
}

/// The eldest child of the last ruler who is too young to rule.
fn minor(world: &World) -> Option<SimId> {
    let last = world.sim(world.tribe.last_chief?);
    let young = |&c: &SimId| { let s = world.sim(c); s.alive && s.is_born() && !s.is_adult() && world.tribe.members.contains(&c) };
    last.children.iter().copied().filter(young).max_by_key(|&c| (crate::descent::first(world, world.sim(c)), world.sim(c).age, std::cmp::Reverse(c)))
}

pub(crate) fn term_up(world: &mut World) {
    let Some(term) = world.tribe.state.regime.term() else {
        world.tribe.state.until = None;
        return;
    };
    let Some(chief) = world.tribe.chief else { return };
    world.tribe.state.terms += 1;
    world.tribe.state.until = Some(world.month + term);
    let won = named(world).unwrap_or(chief);
    if won == chief {
        world.stats.statecraft.again += 1;
        return;
    }
    let id = world.tribe.id;
    let c = world.sim(chief);
    let nerve = ((c.t(Trait::Ambition) - 50.0) / 50.0).clamp(0.0, 1.0) as f64 * (1.0 - 0.7 * c.t(Trait::Loyalty) as f64 / 100.0);
    // The less ambitious think of it too where they know that others have fought for a seat.
    let nerve = if civil::on(world) { ((c.t(Trait::Ambition) - TEMPTED) / (100.0 - TEMPTED)).clamp(0.0, 1.0) as f64 * (1.0 - 0.7 * c.t(Trait::Loyalty) as f64 / 100.0) } else { nerve };
    let f = Factions::build(world);
    let strength = |id: SimId| f.pos_of(id).map_or(0.0, |i| f.expected[i]);
    let enough = if civil::on(world) { 1.0 } else { 2.0 };
    let backed = (strength(chief) / strength(won).max(1.0) / enough).clamp(0.0, 1.0) as f64;
    f.release(world);
    if world.statecraft_rng.gen_bool(WONT_GO * nerve * backed) {
        world.stats.statecraft.stayed += 1;
        let was = world.tribe.state.regime;
        world.sim_mut(won).grievance += 0.5;
        if polities::crowns_themself(world) {
            polities::kept_on(world, chief, won, was);
            civil::takes_up_arms(world, Spark::Term, chief, won, was);
            return;
        }
        let state = &mut world.tribe.state;
        (state.regime, state.since, state.until, state.terms) = (Regime::Chiefs, world.month, None, 0);
        world.chronicle(ChronicleKind::Leadership, 3, id, format!("{} would not go when their years as {} of the {} were up and {} was to follow. From then on there was no more talk of ruling {}", person(chief), title(world, was, chief), people(id), person(won), by(world, was)));
        civil::takes_up_arms(world, Spark::Term, chief, won, was);
        return;
    }
    hand_over(world, won);
}

/// Someone new has the seat of the active tribe after `before`. Returns how to tell of it, if custom gave it to them.
pub(crate) fn seated(world: &mut World, id: SimId, before: Option<SimId>) -> Option<String> {
    if !on(world) {
        return None;
    }
    let tribe = world.tribe.id;
    let kin = before.is_some_and(|b| social::close_kin(world.sim(id), world.sim(b)));
    let regime = world.tribe.state.regime;
    let claim = has_a_claim(world, id);
    let state = &mut world.tribe.state;
    state.line = if kin { state.line.saturating_add(1) } else { 0 };
    state.terms = 0;
    state.until = regime.term().map(|t| world.month + t);
    if state.chosen {
        world.stats.statecraft.chosen += 1;
        let (who, them) = (person(id), people(tribe));
        let gone = before.map_or(String::new(), |b| format!(" after {}", person(b)));
        return Some(match regime {
            Regime::Council => format!("The council of the {them} chose {who} to head it{gone}"),
            Regime::Merchants => format!("The merchant houses of the {them} chose {who} as the first among them{gone}"),
            Regime::Temple => format!("{who} became {} of the {them}{gone}", title(world, regime, id)),
            Regime::League => format!("The camps of the {them} chose {who} to speak for them{gone}"),
            Regime::Kingship | Regime::Chiefs => format!("{who} became {} of the {them}{gone}", title(world, regime, id)),
        });
    }
    state.minds = None;
    if !claim {
        (state.regime, state.since, state.until) = (Regime::Chiefs, world.month, None);
        world.stats.statecraft.overthrown += 1;
        world.chronicle(ChronicleKind::Leadership, 3, tribe, format!("{} took power among the {}, and it was over with being ruled {}", person(id), people(tribe), by(world, regime)));
        if polities::on(world) {
            world.tribe.ended = Some(regime);
        }
    }
    None
}

/// How often anyone tries to take the seat of the active tribe, next to one that is only a chief's.
pub(crate) fn awe(world: &World) -> f64 {
    temple_politics::doubt(world) * crate::legitimacy::doubt(world) * crate::alliances::steady(world) * match world.tribe.state.regime {
        _ if !on(world) => 1.0,
        Regime::Chiefs => 1.0,
        Regime::Kingship | Regime::Temple => HOLY,
        Regime::Council | Regime::Merchants | Regime::League => COMES_ROUND,
    }
}

/// What the ruler of the active tribe asks of everybody, next to a chief.
pub(crate) fn dues(world: &World) -> f32 {
    match world.tribe.state.regime {
        _ if !on(world) => 1.0,
        Regime::Chiefs | Regime::Council => 1.0,
        Regime::Kingship => 1.2,
        Regime::Temple => 1.1,
        Regime::Merchants => 0.7,
        Regime::League => 0.6,
    }
}

/// What is asked of strangers on the roads of a people, likewise.
pub(crate) fn toll(world: &World, t: usize, of: u32) -> f32 {
    if !on(world) {
        return 1.0;
    }
    let tribe = &world.tribes[t];
    let rate = match tribe.state.regime {
        Regime::Kingship => 1.25,
        Regime::Merchants => 0.5,
        Regime::League => 0.75,
        _ => 1.0,
    };
    rate * if wed(world, tribe.id, of) || allied(world, tribe.id, of) { 0.5 } else { 1.0 }
}

/// How much sooner two peoples come to a deal where merchants rule.
pub(crate) fn commerce(world: &World, a: usize, b: usize) -> f64 {
    if on(world) && [a, b].iter().any(|&t| world.tribes[t].state.regime == Regime::Merchants) { 1.3 } else { 1.0 }
}

/// How readily tribe `a` goes to war with `b` for the way it is ruled, and for what ties them together.
/// Both have to be in their places.
pub(crate) fn war(world: &World, a: usize, b: usize) -> f64 {
    if !on(world) {
        return 1.0;
    }
    let x_at = a;
    let (x, y) = (&world.tribes[a], &world.tribes[b]);
    let (a, b) = (x.id, y.id);
    let bent = match x.state.regime {
        Regime::Chiefs => 1.0,
        Regime::Kingship => 1.2,
        Regime::Council => 0.9,
        Regime::Merchants => 0.6,
        // The less of their gods they share, the more so.
        Regime::Temple => match pantheon::between(world, x, y) as f64 {
            1.0 => 0.6,
            shared => 1.3 - 0.7 * shared,
        },
        Regime::League => 0.6,
    };
    bent * if wed(world, a, b) { IN_LAWS } else { 1.0 } * if allied(world, a, b) { SWORN } else { 1.0 } * crate::alliances::blessed(world, x_at)
}

// ---- Provinces ----

/// Camps of the active tribe that are far enough from the ruler's to need someone there.
fn provinces(world: &World, chief: SimId) -> Vec<(usize, Vec<SimId>)> {
    let seat = world.tribe.realm.seat.unwrap_or(world.sim(chief).camp);
    if seat == NO_CAMP || !world.cfg.camps {
        return Vec::new();
    }
    let big = |m: &[SimId]| m.iter().filter(|&&id| world.sim(id).is_adult()).count() >= PROVINCE;
    camp::camps(world).into_iter().filter(|(c, m)| *c != NO_CAMP && *c != seat && big(m) && camp::distance(world, seat, *c) >= FAR && !world.tribe.realm.provinces.iter().any(|p| p.cells.contains(c))).collect()
}

/// The governor of the camp someone of the active tribe lives in.
pub(crate) fn governor_of(world: &World, id: SimId) -> Option<SimId> {
    let cell = world.sim(id).camp;
    world.tribe.state.governors.iter().find(|g| g.cell == cell).map(|g| g.who).filter(|&g| world.sim(g).alive)
}

/// How far a camp sets the ruler's word aside, next to one with no governor.
pub(crate) fn defiance(world: &World, id: SimId) -> f32 {
    if !on(world) {
        return 1.0;
    }
    governor_of(world, id).map_or(1.0, |g| 1.0 - (1.0 - IN_HAND) * world.sim(g).t(Trait::Loyalty) / 100.0)
}

/// What is left of the will of a faction to leave the active tribe.
pub(crate) fn held(world: &World) -> f32 {
    if !on(world) || world.tribe.state.governors.is_empty() { 1.0 } else { HELD }
}

fn govern(world: &mut World) {
    let Some(chief) = world.tribe.chief.filter(|&c| world.sim(c).alive) else {
        return;
    };
    let provinces = if world.tribe.state.regime == Regime::Chiefs || !world.tribe.chiefdom { Vec::new() } else { provinces(world, chief) };
    let mut keeps = std::mem::take(&mut world.tribe.state.governors);
    keeps.retain(|g| g.who != chief && free(world, g.who) && world.sim(g.who).camp == g.cell && provinces.iter().any(|p| p.0 == g.cell));
    world.tribe.state.governors = keeps;
    for (cell, there) in provinces {
        let Some(g) = world.tribe.state.governors.iter().copied().find(|g| g.cell == cell) else {
            if world.statecraft_rng.gen_bool(SENT) {
                appoint(world, chief, cell, &there);
            }
            continue;
        };
        crate::peerage::grant(world, chief, g, 1);
        collect(world, chief, g.who, &there);
        goes_their_own_way(world, chief, g, &there);
    }
}

/// The ruler puts someone in charge of a camp: kin and the loyal first, and best of all someone who lives there.
fn appoint(world: &mut World, chief: SimId, cell: usize, there: &[SimId]) {
    let heir = crate::peerage::heir(world, chief, &[cell]);
    let taken = |id: SimId| world.tribe.state.governors.iter().any(|g| g.who == id);
    let c = world.sim(chief);
    let fits = |id: SimId| {
        let s = world.sim(id);
        let kin = if social::close_kin(s, c) { 0.6 } else { 0.0 };
        let near = if there.contains(&id) { 0.5 } else { 0.0 };
        kin + near + s.t(Trait::Loyalty) / 100.0 + 0.3 * s.t(Trait::Intelligence) / 100.0 + 0.3 * s.rank + crate::gentry::fit(world, id)
    };
    let mut pool: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| id != chief && free(world, id) && !taken(id) && world.sim(id).carrying.is_none()).collect();
    pool.retain(|&id| there.contains(&id) || world.sim(id).camp == c.camp && social::close_kin(world.sim(id), c));
    let Some(who) = heir.or_else(|| pool.into_iter().max_by(|&a, &b| fits(a).total_cmp(&fits(b)).then(b.cmp(&a)))) else { return };
    let sent = !there.contains(&who);
    if sent {
        // With their family.
        let spouses = marriage::spouses(world.sim(who));
        let home = world.sim(who).camp;
        let goes = |id: &SimId| {
            let s = world.sim(*id);
            s.alive && s.camp == home && *id != chief && (*id == who || spouses.contains(id) || !s.is_adult() && s.is_born() && (s.mother == Some(who) || s.father == Some(who)))
        };
        let family: Vec<SimId> = world.tribe.members.iter().copied().filter(goes).collect();
        for id in family {
            world.sim_mut(id).camp = cell;
        }
    }
    world.tribe.state.governors.push(Governor { who, cell, since: world.month });
    world.stats.statecraft.governors += 1;
    let id = world.tribe.id;
    let how = if sent { "sent" } else { "put" };
    let relation = if social::close_kin(world.sim(who), world.sim(chief)) { ", their kin," } else { "" };
    let text = format!("{}, {} of the {}, {how} {}{relation} to govern a camp of {} people", person(chief), title(world, world.tribe.state.regime, chief), people(id), person(who), there.len());
    world.chronicle(ChronicleKind::Leadership, 1, id, text);
}

pub(crate) fn collect(world: &mut World, chief: SimId, governor: SimId, there: &[SimId]) {
    let rate = COLLECTS * dues(world);
    let mut sum = 0.0;
    for &id in there {
        if temple_politics::exempt(world, id) || crate::alliances::exempt(world, id) {
            continue;
        }
        let s = world.sim_mut(id);
        let over = s.store - LEFT;
        if id != governor && s.is_adult() && over > 0.0 {
            s.store -= rate * over;
            sum += rate * over;
        }
    }
    let kept = sum * SKIMS * (1.0 - world.sim(governor).t(Trait::Generosity) / 100.0);
    crate::household::put(world, governor, kept);
    crate::household::put(world, chief, sum - kept);
    world.stats.statecraft.collected += sum as f64;
    world.stats.statecraft.skimmed += kept as f64;
}

fn goes_their_own_way(world: &mut World, chief: SimId, g: Governor, there: &[SimId]) {
    if !world.cfg.crime || crate::living::is(world, g.who) || there.contains(&chief) {
        return;
    }
    let strength = |world: &World, camp: &[SimId]| camp.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).map(|s| s.combat_power(world)).sum::<f32>();
    let seat = world.tribe.realm.seat.unwrap_or(world.sim(chief).camp);
    let home: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).is_born() && world.sim(id).camp == seat).collect();
    let (s, c) = (world.sim(g.who), world.sim(chief));
    let drive = ((s.t(Trait::Ambition) - 50.0) / 50.0).max(0.0) as f64 * (1.0 - s.t(Trait::Loyalty) as f64 / 100.0) * (1.0 + s.grievance as f64);
    let drive = crate::peerage::resentment(world, g.who, drive);
    let odds = (strength(world, there) / strength(world, &home).max(1.0)).min(1.5) as f64;
    let kin = if social::close_kin(s, c) { KIN } else { 1.0 };
    if !world.statecraft_rng.gen_bool((REVOLT * drive * odds * kin).clamp(0.0, 1.0)) {
        return;
    }
    world.stats.statecraft.revolts += 1;
    world.tribe.breakaway.push(g.who);
    world.tribe.state.governors.retain(|x| x.who != g.who);
    let id = world.tribe.id;
    let text = format!("{}, who had governed a camp of the {} for {}, sent the collectors of {} home and took no more orders", person(g.who), people(id), years(world.month - g.since), person(chief));
    world.chronicle(ChronicleKind::Leadership, 3, id, text);
    crate::peerage::rise_with(world, g.who);
}

fn years(months: u32) -> String {
    match months / 12 {
        0 => "less than a year".into(),
        1 => "a year".into(),
        n => format!("{n} years"),
    }
}

// ---- Between peoples ----

pub(crate) fn wed(world: &World, a: u32, b: u32) -> bool {
    world.ties.iter().any(|t| t.kind == Bond::Marriage && (t.between == [a, b] || t.between == [b, a]))
}

pub(crate) fn allied(world: &World, a: u32, b: u32) -> bool {
    world.alliances.iter().any(|l| l.members.contains(&a) && l.members.contains(&b))
}

pub(crate) fn hostage(world: &World, of: u32, at: u32) -> Option<SimId> {
    world.ties.iter().find(|t| t.kind == Bond::Hostage && t.between == [of, at]).map(|t| t.who[0])
}

/// How far a people that pays tribute dares to cross its overlord with one of theirs at their court.
pub(crate) fn caution(world: &World, id: u32, lord: u32) -> f32 {
    if on(world) && hostage(world, id, lord).is_some() { AT_COURT } else { 1.0 }
}

/// Kin of a people's ruler, and the ruler, who could marry for its sake or go abroad: grown up, free and single.
pub(crate) fn eligible(world: &World, t: usize, married: bool) -> Vec<SimId> {
    let tribe = &world.tribes[t];
    let Some(chief) = tribe.chief.filter(|&c| world.sim(c).alive) else { return Vec::new() };
    let c = world.sim(chief);
    let would = |&id: &SimId| {
        let s = world.sim(id);
        let kin = id == chief || s.mother == Some(chief) || s.father == Some(chief) || c.mother.is_some() && s.mother == c.mother || c.father.is_some() && s.father == c.father;
        kin && s.alive && s.is_adult() && vice::of_age(s) && !s.is_bound(world.month) && s.carrying.is_none() && !tribe.state.governors.iter().any(|g| g.who == id) && (married || s.partner.is_none() && !s.is_grieving(world.month))
    };
    tribe.members.iter().copied().filter(would).collect()
}

/// Once a month between peoples, all of them in their places.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    keep_ties(world);
    for a in 0..world.tribes.len() {
        if world.tribes[a].outcast.is_some() || world.tribes[a].chief.is_none() {
            continue;
        }
        for b in intertribal::neighbours_of(world, a) {
            if world.tribes[b].outcast.is_some() || world.tribes[b].chief.is_none() {
                continue;
            }
            if world.tribes[a].id < world.tribes[b].id {
                match_up(world, a, b);
            }
            if world.tribes[a].pays_to.is_some_and(|p| p.to == world.tribes[b].id) {
                ask_for_hostage(world, a, b);
            }
        }
    }
    leagues(world);
}

/// Ties end with those they rest on.
fn keep_ties(world: &mut World) {
    let lives_in = |world: &World, id: SimId| world.tribes.iter().position(|t| world.sim(id).alive && t.members.contains(&id));
    for tie in std::mem::take(&mut world.ties) {
        let [a, b] = tie.between;
        let (Some(from), Some(to)) = (world.tribe_index(a), world.tribe_index(b)) else { continue };
        if world.tribes[from].members.is_empty() || world.tribes[to].members.is_empty() {
            continue;
        }
        match tie.kind {
            Bond::Marriage => {
                let [x, y] = tie.who;
                if world.sim(x).alive && world.sim(y).alive && marriage::married(world.sim(x), y) {
                    world.ties.push(tie);
                }
            }
            Bond::Hostage => {
                let id = tie.who[0];
                if lives_in(world, id) != Some(to) {
                    continue;
                }
                let pays = world.tribes[from].pays_to.is_some_and(|p| p.to == b);
                if pays && world.month < tie.since + YEARS * 12 {
                    world.ties.push(tie);
                } else if world.can_reach(to, from) {
                    go_home(world, id, to, from, tie.since);
                }
            }
        }
    }
}

fn go_home(world: &mut World, id: SimId, at: usize, home: usize, since: u32) {
    let (a, b) = (world.tribes[home].id, world.tribes[at].id);
    let household: Vec<SimId> = intertribal::household(world, at, id).into_iter().filter(|&x| x == id || !world.sim(x).is_adult() || marriage::married(world.sim(id), x) && !world.sim(x).is_bound(world.month)).collect();
    let Some(chief) = world.tribes[home].chief.filter(|&c| world.sim(c).alive && c != id) else { return };
    let camp = world.sim(chief).camp;
    intertribal::move_household(world, at, home, &household, chief);
    for x in household {
        world.sim_mut(x).camp = camp;
    }
    world.shift_relation(a, b, BACK);
    world.stats.statecraft.returned += 1;
    world.chronicle(ChronicleKind::Leadership, 2, a, format!("{} came home to the {} after {} as a hostage among the {}", person(id), people(a), years(world.month - since), people(b)));
}

/// Someone goes to live among another people for the sake of both.
fn go_to(world: &mut World, id: SimId, from: usize, to: usize, host: SimId) {
    intertribal::move_sim(world, from, to, id);
    let camp = world.sim(host).camp;
    let s = world.sim_mut(id);
    (s.camp, s.patron) = (camp, Some(host));
}

/// Rulers who get on marry two of theirs to each other.
pub(crate) fn match_odds(relation: f32) -> Option<f64> {
    (relation >= ON_TERMS).then(|| (MATCH * (0.5 + relation.max(0.0)) as f64).min(1.0))
}

pub(crate) fn pair(world: &World, chiefs: [SimId; 2], x: SimId, y: SimId) -> bool {
    let (s, t) = (world.sim(x), world.sim(y));
    s.is_female() != t.is_female() && !social::close_kin(s, t) && s.age.abs_diff(t.age) <= 20 * 12 && !(chiefs.contains(&x) && chiefs.contains(&y))
}

fn match_up(world: &mut World, a: usize, b: usize) {
    let ids = [world.tribes[a].id, world.tribes[b].id];
    let relation = world.relation(ids[0], ids[1]);
    if wed(world, ids[0], ids[1]) || !match_odds(relation).is_some_and(|p| world.statecraft_rng.gen_bool(p)) {
        return;
    }
    let (ours, theirs) = (eligible(world, a, false), eligible(world, b, false));
    let chiefs = [a, b].map(|t| world.tribes[t].chief.expect("both have one"));
    let mut pairs: Vec<(SimId, SimId)> = Vec::new();
    for &x in &ours {
        for &y in &theirs {
            if [x, y].iter().all(|&c| chiefs.contains(&c) || !crate::living::is(world, c)) && pair(world, chiefs, x, y) {
                pairs.push((x, y));
            }
        }
    }
    let Some(&(x, y)) = pairs.choose(&mut world.statecraft_rng) else { return };
    if !crate::living::foreign_offer(world, a, b, Some((x, y))) { join_houses(world, a, b, x, y); }
}

pub(crate) fn leaves(world: &World, chiefs: [SimId; 2], x: SimId, y: SimId) -> bool {
    !chiefs.contains(&x) && (chiefs.contains(&y) || world.sim(x).is_female())
}

pub(crate) fn join_houses(world: &mut World, a: usize, b: usize, x: SimId, y: SimId) {
    let ids = [world.tribes[a].id, world.tribes[b].id];
    let chiefs = [a, b].map(|t| world.tribes[t].chief.expect("both have one"));
    // A ruler stays where they are. Otherwise the bride goes to the groom's.
    let x_goes = leaves(world, chiefs, x, y);
    if x_goes { go_to(world, x, a, b, y) } else { go_to(world, y, b, a, x) }
    let (man, woman) = if world.sim(x).is_female() { (y, x) } else { (x, y) };
    marriage::marry(world, man, woman);
    world.ties.push(Tie { kind: Bond::Marriage, between: ids, who: [x, y], since: world.month });
    world.shift_relation(ids[0], ids[1], WED);
    world.stats.statecraft.marriages += 1;
    let first = world.stats.statecraft.marriages == 1;
    let of = |world: &World, id: SimId, k: usize| {
        let (chief, s) = (chiefs[k], world.sim(id));
        let (regime, them) = (world.tribes[[a, b][k]].state.regime, people(ids[k]));
        let title = title(world, regime, chief);
        if id == chief {
            format!("{}, {title} of the {them}", person(id))
        } else if s.mother == Some(chief) || s.father == Some(chief) {
            format!("{}, {} of {}, {title} of the {them}", person(id), if s.is_female() { "daughter" } else { "son" }, person(chief))
        } else {
            format!("{}, {} of {}, {title} of the {them}", person(id), if s.is_female() { "sister" } else { "brother" }, person(chief))
        }
    };
    let text = format!("{} married {}, to keep the peace between them", of(world, x, 0), of(world, y, 1));
    world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, ids[0], text);
}

/// The overlord `l` of tribe `b` wants one of its ruler's kin at court.
fn ask_for_hostage(world: &mut World, b: usize, l: usize) {
    let (id, lord) = (world.tribes[b].id, world.tribes[l].id);
    if hostage(world, id, lord).is_some() || !world.can_reach(b, l) || !world.statecraft_rng.gen_bool(ASKED) {
        return;
    }
    let (Some(chief), Some(host)) = (world.tribes[b].chief, world.tribes[l].chief) else { return };
    let pool: Vec<SimId> = eligible(world, b, false).into_iter().filter(|&x| x != chief).collect();
    let Some(&who) = pool.choose(&mut world.statecraft_rng) else { return };
    go_to(world, who, b, l, host);
    world.ties.push(Tie { kind: Bond::Hostage, between: [id, lord], who: [who, host], since: world.month });
    world.stats.statecraft.hostages += 1;
    let text = format!("{} of the {} had to send {} to {} of the {}, as a pledge that they would go on paying", person(chief), people(id), person(who), person(host), people(lord));
    world.chronicle(ChronicleKind::Leadership, 2, id, text);
}

pub(crate) fn threatens(world: &World, l: usize, chief: SimId) -> bool {
    0.5 * (world.tribes[l].customs[culture::HARSHNESS] + world.sim(chief).norms[culture::HARSHNESS]) + 0.2 * (0.5 - world.sim(chief).t(Trait::Generosity) / 100.0) >= HARSH
}

/// Tribe `id` has openly broken with its overlord, who may have one of theirs.
pub(crate) fn forfeit(world: &mut World, id: u32, lord: u32) {
    let Some(who) = hostage(world, id, lord).filter(|_| on(world)) else { return };
    let since = world.ties.iter().find(|t| t.kind == Bond::Hostage && t.who[0] == who).map_or(world.month, |t| t.since);
    world.ties.retain(|t| t.kind != Bond::Hostage || t.who[0] != who);
    let (Some(l), Some(b)) = (world.tribe_index(lord), world.tribe_index(id)) else { return };
    let Some(chief) = world.tribes[l].chief.filter(|&c| world.sim(c).alive) else { return };
    if !world.sim(who).alive || !world.tribes[l].members.contains(&who) {
        return;
    }
    if threatens(world, l, chief) && world.statecraft_rng.gen_bool(0.6) {
        world.stats.statecraft.killed += 1;
        world.kill_by(who, DeathCause::Punishment, Some(chief), Some("as a hostage".into()));
        world.shift_relation(id, lord, -KILLED);
        let text = format!("{} of the {} had {} put to death, whom the {} had given as a hostage, because they broke with them", person(chief), people(lord), person(who), people(id));
        world.chronicle(ChronicleKind::Leadership, 3, lord, text);
    } else if world.can_reach(l, b) {
        go_home(world, who, l, b, since);
    }
}

// ---- Leagues ----

fn size(world: &World, t: usize) -> f32 {
    world.tribe_population(&world.tribes[t]).filter(|s| s.is_adult()).count() as f32
}

/// Whether tribe `t` has reason to fear `foe`.
fn fears(world: &World, t: usize, foe: usize) -> bool {
    world.relation(world.tribes[t].id, world.tribes[foe].id) <= HOSTILE && size(world, foe) >= FEARED * size(world, t)
}

fn listed(ids: &[u32]) -> String {
    let names: Vec<String> = ids.iter().map(|&t| people(t)).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and the {last}", rest.join(", the ")),
        _ => names.concat(),
    }
}

fn leagues(world: &mut World) {
    let lives = |world: &World, id: u32| world.tribe_index(id).filter(|&t| !world.tribes[t].members.is_empty());
    let mut kept = Vec::new();
    for mut l in std::mem::take(&mut world.alliances) {
        let sworn = l.members.clone();
        l.members.retain(|&m| lives(world, m).is_some());
        // Whoever has fallen out with another, or pays whom they swore against, leaves.
        let all = l.members.clone();
        l.members.retain(|&m| {
            let worst = all.iter().filter(|&&o| o != m).map(|&o| world.relation(m, o)).fold(1.0f32, f32::min);
            let bound = lives(world, m).is_some_and(|t| world.tribes[t].pays_to.is_some_and(|p| p.to == l.against));
            worst > FALLEN_OUT && !bound
        });
        let reason = lives(world, l.against).is_some() || world.month < l.since + OUTLIVES * 12;
        if l.members.len() < 2 || !reason {
            world.stats.statecraft.dissolved += 1;
            // There may be nobody left of any of them.
            let all = if all.is_empty() { sworn } else { all };
            world.chronicle(ChronicleKind::Leadership, 1, all[0], format!("The league of the {} came to an end after {}", listed(&all), years(world.month - l.since)));
            continue;
        }
        kept.push(l);
    }
    world.alliances = kept;
    let could = |world: &World, t: usize| {
        let x = &world.tribes[t];
        x.outcast.is_none() && x.chief.is_some() && x.pays_to.is_none() && !x.members.is_empty() && !world.alliances.iter().any(|l| l.members.contains(&x.id))
    };
    for a in 0..world.tribes.len() {
        if !could(world, a) {
            continue;
        }
        let id = world.tribes[a].id;
        let near = intertribal::neighbours_of(world, a);
        let Some(&foe) = near.iter().filter(|&&x| world.tribes[x].outcast.is_none() && fears(world, a, x)).max_by(|&&x, &&y| size(world, x).total_cmp(&size(world, y)).then(y.cmp(&x))) else { continue };
        let against = world.tribes[foe].id;
        let friend = |world: &World, m: u32| m != against && world.relation(id, m) >= FRIENDS;
        // One there is already, or somebody else who is afraid.
        let join = world.alliances.iter().position(|l| l.against == against && l.members.len() < MOST && l.members.iter().all(|&m| friend(world, m)));
        if let Some(l) = join {
            if world.statecraft_rng.gen_bool(LEAGUE) {
                let before = listed(&world.alliances[l].members);
                world.alliances[l].members.push(id);
                world.stats.statecraft.joined += 1;
                world.chronicle(ChronicleKind::Leadership, 2, id, format!("The {} joined the league of the {before} against the {}", people(id), people(against)));
            }
            continue;
        }
        let Some(&b) = near.iter().find(|&&b| b != foe && could(world, b) && friend(world, world.tribes[b].id) && fears(world, b, foe)) else { continue };
        if !world.statecraft_rng.gen_bool(LEAGUE) {
            continue;
        }
        let them = world.tribes[b].id;
        world.alliances.push(Alliance { members: vec![id, them], against, since: world.month });
        world.stats.statecraft.leagues += 1;
        let first = world.stats.statecraft.leagues == 1;
        let chiefs = [a, b].map(|t| world.tribes[t].chief.expect("both have one"));
        let text = format!("{} of the {} and {} of the {} swore to stand together against the {}", person(chiefs[0]), people(id), person(chiefs[1]), people(them), people(against));
        world.chronicle(ChronicleKind::Leadership, if first { 3 } else { 2 }, id, text);
    }
}

/// Those who have sworn to come to the help of tribe `b` against `foe`.
fn sworn_to(world: &World, foe: u32, b: usize) -> Vec<usize> {
    if !on(world) {
        return Vec::new();
    }
    let id = world.tribes[b].id;
    let Some(l) = world.alliances.iter().find(|l| l.members.contains(&id) && !l.members.contains(&foe)) else { return Vec::new() };
    l.members.iter().filter(|&&m| m != id).filter_map(|&m| world.tribe_index(m)).filter(|&t| world.tribes[t].chief.is_some()).collect()
}

/// Fighting strength they can be expected to add. Safe to ask while `foe` is the active tribe.
pub(crate) fn help(world: &World, foe: u32, b: usize) -> f32 {
    sworn_to(world, foe, b).into_iter().map(|t| tribute::could_send(world, t, b)).sum()
}

/// Those who come, to a fight at a parcel.
#[cfg(test)]
pub(crate) fn defenders(world: &mut World, foe: u32, b: usize, at: usize) -> Vec<Allies> {
    defenders_excluding(world, foe, b, at, None)
}

/// Those who come, skipping fighters already counted on another side or under another duty.
pub(crate) fn defenders_excluding(world: &mut World, foe: u32, b: usize, at: usize, mut seen: Option<&mut BTreeSet<SimId>>) -> Vec<Allies> {
    let mut allies = Vec::new();
    for t in sworn_to(world, foe, b) {
        let mut fighters = tribute::come(world, t, at);
        if let Some(seen) = seen.as_deref_mut() {
            fighters.retain(|&id| seen.insert(id));
        }
        if fighters.is_empty() {
            continue;
        }
        let tribe = world.tribes[t].id;
        world.stats.statecraft.helpers += fighters.len() as u32;
        world.shift_relation(tribe, foe, -0.05);
        world.shift_relation(tribe, world.tribes[b].id, 0.05);
        allies.push(Allies { tribe, fighters });
    }
    world.stats.statecraft.defended += !allies.is_empty() as u32;
    allies
}

/// Tribe `a` marches on `b`. If they were in league, that is over. Returns how to tell of it.
pub(crate) fn breach(world: &mut World, a: usize, b: usize) -> String {
    let (id, them) = (world.tribes[a].id, world.tribes[b].id);
    if !on(world) || !allied(world, id, them) {
        return String::new();
    }
    for l in &mut world.alliances {
        if l.members.contains(&them) {
            l.members.retain(|&m| m != id);
        }
    }
    for m in world.alliances.iter().filter(|l| l.members.contains(&them)).flat_map(|l| l.members.clone()).collect::<Vec<_>>() {
        world.shift_relation(id, m, -0.3);
    }
    reputation::broke_its_word(world, id);
    crate::legitimacy::forsworn(world, id);
    ". They had sworn to stand together".into()
}

/// How many peoples are ruled in each way now.
pub(crate) fn count(world: &World) -> [u32; 6] {
    let mut n = [0; 6];
    for t in world.tribes.iter().filter(|t| t.outcast.is_none() && t.chief.is_some()) {
        n[t.state.regime as usize] += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    /// Two peoples of grown, unrelated and single people who stay where they are. The first is the active one.
    fn world(n: u32, seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let cfg = Config { statecraft: true, tributaries: true, camps: true, breakups: true, challenges: true, crime: true, founding_tribes: 2, starting_population: 2 * n, grid: 12, ..Config::bare() };
        let mut w = World::new(cfg, seed);
        for t in 0..2 {
            let (m, home) = (w.tribes[t].members.clone(), w.tribes[t].cells[0]);
            for (k, &id) in m.iter().enumerate() {
                let s = w.sim_mut(id);
                (s.age, s.partner, s.wives, s.camp, s.patron, s.store) = (ages::ADULT + 80 + k as u32, None, Vec::new(), home, None, 10.0);
                for x in Trait::ALL {
                    s.traits.set(x, 50.0);
                }
            }
            (w.tribes[t].chief, w.tribes[t].last_chief, w.tribes[t].chiefdom, w.tribes[t].surplus) = (Some(m[0]), Some(m[0]), true, 10.0);
        }
        let (a, b) = (w.tribes[0].members.clone(), w.tribes[1].members.clone());
        w.activate(0);
        (w, a, b)
    }

    fn told(w: &World, what: &str) -> bool {
        w.chronicle.iter().any(|e| e.text.contains(what))
    }

    fn child(w: &mut World, of: SimId, id: SimId) {
        w.sim_mut(id).mother = Some(of);
        w.sim_mut(of).children.push(id);
    }

    #[test]
    fn whoever_is_played_does_not_send_the_collectors_home() {
        let (mut w, m, _) = world(60, 4);
        let g = Governor { who: m[40], cell: 8, since: 0 };
        w.sim_mut(g.who).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(g.who).traits.set(Trait::Loyalty, 0.0);
        crate::living::play_here(&mut w, g.who);
        let before = w.statecraft_rng.get_word_pos();
        goes_their_own_way(&mut w, m[0], g, &m[40..]);
        assert_eq!(w.statecraft_rng.get_word_pos(), before);
    }

    #[test]
    fn a_way_of_ruling_comes_of_who_counts_and_only_where_there_are_many() {
        let (mut w, m, _) = world(60, 1);
        assert_eq!(turns_to(&w), None, "nobody stands out");
        (w.tribe.customs[culture::HIERARCHY], w.tribe.state.line, w.tribe.election) = (0.8, 3, ElectionMethod::Hereditary);
        assert_eq!(turns_to(&w), Some(Regime::Kingship));
        for _ in 0..1000 {
            tribe_month(&mut w);
        }
        assert_eq!(w.tribe.state.regime, Regime::Kingship);
        assert!(told(&w, "had themself made"));
        // Among equals with several camps it is a league instead.
        let far = w.tribe.cells.last().copied().unwrap();
        m[30..].iter().for_each(|&id| w.sim_mut(id).camp = far);
        (w.tribe.customs[culture::HIERARCHY], w.tribe.state.line, w.tribe.election) = (0.05, 0, ElectionMethod::Vote);
        w.tribe.customs[culture::HARSHNESS] = 0.1;
        assert_eq!(turns_to(&w), Some(Regime::League));
        // Too few of them left.
        m[10..].iter().for_each(|&id| w.sim_mut(id).alive = false);
        (0..FADES).for_each(|_| tribe_month(&mut w));
        assert_eq!(w.tribe.state.regime, Regime::Chiefs);
        w.cfg.statecraft = false;
        assert!(dues(&w) == 1.0 && awe(&w) == 1.0 && held(&w) == 1.0 && defiance(&w, m[1]) == 1.0);
    }

    #[test]
    fn the_eldest_child_follows_and_kin_mind_the_seat_for_one_too_young() {
        let (mut w, m, _) = world(20, 2);
        w.tribe.state.regime = Regime::Kingship;
        for id in [m[3], m[4]] {
            child(&mut w, m[0], id);
        }
        w.sim_mut(m[0]).alive = false;
        politics::end_reign(&mut w);
        let seat = |w: &mut World, heir| {
            let f = Factions::build(w);
            let done = fill(w, &f, heir);
            f.release(w);
            done
        };
        assert!(seat(&mut w, Some(m[9])).is_some());
        assert_eq!((w.tribe.chief, w.tribe.state.line), (Some(m[4]), 1), "the elder of the two");
        assert!(told(&w, "became king of") || told(&w, "became queen of"));
        // They leave a small child, and a sibling.
        let small = m[7];
        child(&mut w, m[4], small);
        w.sim_mut(small).age = 60;
        w.sim_mut(m[4]).alive = false;
        politics::end_reign(&mut w);
        seat(&mut w, None);
        assert_eq!((w.tribe.chief, w.tribe.state.minds), (Some(m[3]), Some(small)));
        (w.sim_mut(m[3]).traits).set(Trait::Loyalty, 100.0);
        w.sim_mut(m[3]).traits.set(Trait::Ambition, 0.0);
        tribe_month(&mut w);
        assert_eq!(w.tribe.chief, Some(m[3]), "not yet");
        w.sim_mut(small).age = ages::ADULT;
        tribe_month(&mut w);
        assert_eq!(w.tribe.chief == Some(small), w.stats.statecraft.of_age == 1);
        assert_eq!(w.stats.statecraft.of_age + w.stats.statecraft.usurped, 1);
    }

    #[test]
    fn terms_come_to_an_end_and_so_does_a_league_when_someone_takes_power() {
        let (mut w, m, _) = world(60, 3);
        let far = w.tribe.cells.last().copied().unwrap();
        m[30..].iter().for_each(|&id| w.sim_mut(id).camp = far);
        begin(&mut w, Regime::League, m[0]);
        assert_eq!(w.tribe.state.until, Some(w.month + TERMS[2] * 12));
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..12 {
            w.month += TERMS[2] * 12;
            term_up(&mut w);
            seen.insert(w.tribe.chief.expect("there is always one"));
        }
        let t = &w.stats.statecraft;
        assert!(seen.len() > 1 && t.chosen + t.again == 12, "{seen:?} {t:?}");
        assert_eq!(w.tribe.state.regime, Regime::League);
        let taker = m.iter().copied().find(|&x| w.tribe.chief != Some(x)).unwrap();
        politics::end_reign(&mut w);
        politics::install_chief(&mut w, taker);
        assert!(w.tribe.state.regime == Regime::Chiefs && w.stats.statecraft.overthrown == 1);
    }

    #[test]
    fn governors_collect_and_some_go_their_own_way() {
        let (mut w, m, _) = world(60, 4);
        w.tribe.state.regime = Regime::Kingship;
        let home = w.sim(m[0]).camp;
        let far = (0..w.land.owner.len()).find(|&c| (3..6).contains(&camp::distance(&w, home, c))).unwrap();
        m[40..].iter().for_each(|&id| w.sim_mut(id).camp = far);
        for _ in 0..200 {
            govern(&mut w);
        }
        let g = w.tribe.state.governors[0];
        assert!(g.cell == far && w.sim(g.who).camp == far && w.tribe.state.governors.len() == 1);
        assert!(w.stats.statecraft.collected > 0.0 && w.sim(m[0]).store > 10.0 && w.sim(g.who).store > 10.0);
        assert!(defiance(&w, m[50]) < 1.0 && defiance(&w, m[1]) == 1.0 && held(&w) == HELD);
        assert_eq!(w.stats.statecraft.revolts, 0, "nobody of middling ambition does");
        w.sim_mut(g.who).traits.set(Trait::Ambition, 100.0);
        w.sim_mut(g.who).traits.set(Trait::Loyalty, 0.0);
        for _ in 0..2000 {
            if w.stats.statecraft.revolts == 0 {
                govern(&mut w);
            }
        }
        assert_eq!(w.tribe.breakaway, vec![g.who]);
    }

    /// Both in their places, next to each other.
    fn abroad(seed: u64) -> (World, Vec<SimId>, Vec<SimId>) {
        let (mut w, a, b) = world(20, seed);
        w.activate(0);
        (w, a, b)
    }

    #[test]
    fn royal_marriages_keep_the_peace_as_long_as_both_live() {
        let (mut w, a, b) = abroad(5);
        for k in 1..6 {
            child(&mut w, a[0], a[k]);
            child(&mut w, b[0], b[k]);
        }
        for _ in 0..3000 {
            match_up(&mut w, 0, 1);
        }
        assert_eq!(w.stats.statecraft.marriages, 1);
        let [x, y] = w.ties[0].who;
        let ids = w.ties[0].between;
        assert!(marriage::married(w.sim(x), y) && w.sim(x).camp == w.sim(y).camp && vice::of_age(w.sim(x)) && vice::of_age(w.sim(y)));
        assert!((0..2).any(|t| [x, y].iter().all(|i| w.tribes[t].members.contains(i))), "they live together");
        assert!(w.relation(ids[0], ids[1]) > 0.0 && war(&w, 0, 1) == IN_LAWS);
        w.sim_mut(x).alive = false;
        keep_ties(&mut w);
        assert!(w.ties.is_empty() && war(&w, 0, 1) == 1.0);
    }

    #[test]
    fn a_hostage_pays_for_a_broken_promise_or_goes_home() {
        let (mut killed, mut home) = (0, 0);
        for seed in 0..30 {
            let (mut w, a, b) = abroad(seed);
            child(&mut w, b[0], b[1]);
            let (lord, id) = (w.tribes[0].id, w.tribes[1].id);
            w.tribes[1].pays_to = Some(tribute::Bond { to: lord, since: 0, paid: 0.0 });
            for _ in 0..2000 {
                ask_for_hostage(&mut w, 1, 0);
            }
            assert!(w.tribes[0].members.contains(&b[1]) && w.stats.statecraft.hostages == 1);
            assert_eq!(caution(&w, id, lord), AT_COURT);
            if seed % 2 == 0 {
                w.tribes[0].customs[culture::HARSHNESS] = 1.0;
                w.sim_mut(a[0]).norms[culture::HARSHNESS] = 1.0;
                w.tribes[1].pays_to = None;
                forfeit(&mut w, id, lord);
            } else {
                w.month += YEARS * 12;
                keep_ties(&mut w);
            }
            assert!(w.ties.is_empty());
            killed += w.stats.statecraft.killed;
            home += w.tribes[1].members.contains(&b[1]) as u32;
        }
        assert!(killed > 3 && home >= 15 && killed + home == 30, "{killed} {home}");
    }

    #[test]
    fn peoples_in_league_help_each_other_and_dont_fight() {
        let (mut w, ..) = abroad(6);
        let (x, y) = (w.tribes[0].id, w.tribes[1].id);
        // Close enough to be there in time.
        let near = w.sim(w.tribes[0].members[0]).camp;
        w.tribes[1].members.clone().into_iter().for_each(|id| w.sim_mut(id).camp = near);
        w.alliances.push(Alliance { members: vec![x, y], against: 999, since: w.month });
        assert!(help(&w, 999, 0) > 0.0 && help(&w, y, 0) == 0.0);
        assert_eq!(war(&w, 0, 1), SWORN);
        let at = w.sim(w.tribes[0].members[0]).camp;
        let came = defenders(&mut w, 999, 0, at);
        assert!(came.len() == 1 && came[0].tribe == y && !came[0].fighters.is_empty());
        assert!(!breach(&mut w, 1, 0).is_empty() && !allied(&w, x, y) && w.relation(x, y) < 0.0);
        leagues(&mut w);
        assert!(w.alliances.is_empty() && w.stats.statecraft.dissolved == 1);
    }

    #[test]
    fn a_league_ends_when_all_who_swore_to_it_are_gone() {
        let (mut w, a, b) = world(10, 3);
        w.activate(0);
        let ids = [w.tribes[0].id, w.tribes[1].id];
        w.alliances = vec![Alliance { members: ids.to_vec(), against: 99, since: 0 }];
        a.iter().chain(&b).for_each(|&m| w.sim_mut(m).alive = false);
        w.tribes.iter_mut().for_each(|t| t.members.clear());
        leagues(&mut w);
        assert!(w.alliances.is_empty() && told(&w, "came to an end"));
    }
}
