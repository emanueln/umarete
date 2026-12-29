//! Peoples at war with themselves, those who say the seat is theirs, and what becomes of whoever
//! loses it.
//!
//! **It comes to blows** where two people want one seat and each has enough behind them. It may
//! begin when someone won't go when their term is up and whoever was to follow takes up arms; when
//! most have risen against a ruler who would sooner fight with those left to them than go; when a
//! passed-over heir means to have the seat instead of leaving over it; when some would leave a large
//! people whose ruler won't have it (see `breakaway`); or when someone who had it
//! once, or should have had it, comes back for it. Whoever has nobody goes quietly, as ever.
//!
//! **A side is made of people.** Everyone asks themselves whom they follow, whose kin they are, who
//! feeds them, who is their captain and whom they would rather have, and looks at what the head of
//! their own network does. Many stay at home. As the months go by some change over to whoever looks
//! like winning, with those who follow them. When the two sides meet, they fight with what they have,
//! on foot, on horses and in chariots, and those who fall are dead for good, whoever leads them too.
//!
//! **It ends** when a leader falls or is taken, when hardly anybody is left on one side, or when both
//! have had enough and the weaker goes off as a people of their own.
//!
//! **Claims.** Those who were put out of a seat, and a chief's child who was passed over, don't forget
//! it for thirty years. At home they wait for their chance. Abroad they look for a host who bears those
//! at home ill will, or lead people of their own.
//!
//! **The beaten.** Whoever wins a seat may have the last one put to death: the harsh, the proud, the
//! mean and those with a score to settle sooner than others.
//!
//! Rolls are on `World::civil_rng`. `--no-civil-war` turns it all off.

use crate::camp::NO_CAMP;
use crate::crime;
use crate::culture;
use crate::farm;
use crate::genes::Trait;
use crate::guards;
use crate::heirs;
use crate::herds;
use crate::intertribal;
use crate::letters;
use crate::maths;
use crate::politics::{self, ElectionMethod};
use crate::sim::{DeathCause, Sim, SimId};
use crate::social::{self, Factions};
use crate::specialists;
use crate::statecraft::{self, Regime};
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Fewest besides its leader who make a side.
pub(crate) const LEAST: usize = 5;
/// What someone's bond with a leader who feeds them for fighting, and with one they are married to, is
/// worth; what following one or being sworn to one is, for the disloyal, and what loyalty adds.
const FED: f32 = 0.9;
const FOLLOWS: f32 = 0.3;
const LOYAL: f32 = 0.6;
/// How much it counts whom someone would rather have, what they have to complain of under the ruler, and
/// what the head of their network does.
const RATHER: f32 = 0.5;
const COMPLAINS: f32 = 0.15;
const AS_THEIR_HEAD: f32 = 0.5;
/// How much an old right to the seat counts for anybody, and how much more for those who have had
/// enough of whoever sits there.
const RIGHT: f32 = 0.1;
const BETTER_DAYS: f32 = 0.4;
/// Less of a leaning than this, and someone stays at home.
const AVERSE: f32 = 0.1;

/// Share of the other side's strength below which nobody takes up arms, and how much more leaves only
/// their own nerve to ask.
const HOPE: f32 = 0.35;
const EVEN: f32 = 0.55;
/// How ready the least ambitious are.
const MEEK: f32 = 0.25;

/// Monthly chance that the two sides meet, that one of a side turns up, and that someone in the field
/// falls where the sides are even; how much more of the beaten do.
const MEET: f64 = 0.35;
const TURNS_UP: f64 = 0.8;
const FALLS: f32 = 0.05;
const ROUTED: f32 = 2.0;
/// How much more a leader is gone for once their side is beaten, and the chance that one who lives is taken.
const HUNTED: f32 = 4.0;
const TAKEN: f64 = 0.2;
/// Share of the winners' strength below which the beaten give up.
const BROKEN: f32 = 0.3;
/// Monthly chance that the least loyal go over to a side twice as strong.
const WAVERS: f32 = 0.12;
/// Months after which people have had enough of it, and the monthly chance that it ends then.
const LONG: u32 = 9;
const ENOUGH: f64 = 0.15;
/// Grown people who make a people of their own, and who have to be left.
const PARTS: usize = 10;
/// Months after a war in which nobody follows anybody into another, and how the two peoples stand
/// that came of one.
const TIRED: u32 = 60;
const BITTER: f32 = -0.4;
/// Months for which a ruler who has lost some of the people is known to be beaten.
const BEATEN: u32 = 24;

/// Years a claim is remembered, and what one is worth of someone who had the seat, of someone passed
/// over, and of someone who tried.
const REMEMBERED: f32 = 30.0;
const HAD_IT: f32 = 1.0;
const PASSED_OVER: f32 = 0.6;
const TRIED: f32 = 0.5;
/// Monthly chance that someone with the best of claims, and all the ambition, sees to it.
const COMES_BACK: f32 = 0.08;
/// How ready a host is to help who has nothing against those at home, how much more so for bad blood,
/// what is left of it where there is a treaty, how many they send at most, and what it does.
const HELPS: f32 = 0.08;
const ILL_WILL: f32 = 1.2;
const SWORN: f32 = 0.2;
const SENT: usize = 30;
const MEDDLED: f32 = -0.25;
const GRATEFUL: f32 = 0.5;

/// What makes a winner put the beaten to death: harsh ways, pride, meanness and a grudge, and how much
/// of all that it takes before anybody does. What is left of it for someone who gave way.
const HARSH: f32 = 0.35;
const PROUD: f32 = 0.3;
const MEAN: f32 = 0.25;
const SCORE: f32 = 0.5;
const SCRUPLE: f32 = 0.25;
const YIELDED: f32 = 0.3;
/// Chance that whoever loses a fight for a seat dies of it.
const MORTAL: f64 = 0.4;
/// How much of what watches over a ruler, and of what comes after, plotters see beforehand, and how
/// much of what a guarded ruler costs on top those ask who would do it for pay.
const SEEN: f32 = 0.25;
const FEARED: f32 = 0.35;
const CHEAPER: f32 = 0.4;

/// What a war within a people began over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spark {
    /// Someone would not go when their term was up.
    Term,
    /// Most rose against the ruler, who fought.
    Rising,
    /// Somebody else thought the seat should be theirs.
    Succession,
    /// Someone with an old claim came back for it.
    Claim,
    /// Some would have left a large people, and the ruler wouldn't have it (see `breakaway`).
    Parting,
}

pub const SPARKS: usize = 5;
const SPARK_NAMES: [&str; SPARKS] = ["terms nobody would end", "risings", "successions", "old claims", "some wanting to leave"];

/// A people at war with itself.
#[derive(Clone, Debug, PartialEq)]
pub struct CivilWar {
    pub spark: Spark,
    pub ruler: SimId,
    pub rival: SimId,
    pub since: u32,
    /// Who stands with the ruler and with the rival, the two of them included.
    pub sides: [Vec<SimId>; 2],
    /// The people some of the rival's side came from, if a host sent them.
    pub host: Option<u32>,
    pub battles: u32,
    pub fallen: u32,
    /// How the people was ruled before, or when the rival had the seat.
    pub was: Regime,
    /// The province that rose, if it was one.
    pub province: Option<String>,
}

/// Someone who says a seat is theirs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claimant {
    pub who: SimId,
    /// The people whose seat it is.
    pub to: u32,
    pub since: u32,
    pub weight: f32,
    /// How that people was ruled when they had it.
    pub was: Regime,
}

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub begun: [u32; SPARKS],
    pub months: u32,
    pub battles: u32,
    /// Everybody who fell in them or was put to death after, and rulers and rivals among them.
    pub deaths: u32,
    pub leaders: u32,
    pub changed_sides: u32,
    /// Wars after which the rival had the seat, the ruler kept it, and the people parted.
    pub won: u32,
    pub held: u32,
    pub parted: u32,
    /// Those that came to nothing, and rivals who had the seat without a war because nobody stood by the ruler.
    pub petered: u32,
    pub abandoned: u32,
    /// Claimants who came back for a seat, with a host's people or from abroad with their own, and who got it.
    pub counter_coups: u32,
    pub from_abroad: u32,
    pub restored: u32,
    /// Rulers and rivals put to death by whoever beat them, in a war or out of one.
    pub executed: u32,
}

pub fn on(world: &World) -> bool {
    world.cfg.civil_war
}

// ---- Who stands with whom ----

/// Whether someone of the active tribe could lead a side.
pub(crate) fn ready(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive && s.is_adult() && !s.is_bound(world.month) && world.tribe.members.contains(&id)
}

/// What ties someone to a leader who isn't the same as `other`, 0 to 1.
fn bond(world: &World, s: &Sim, leader: SimId, other: SimId) -> f32 {
    let l = world.sim(leader);
    let sworn = FOLLOWS + LOYAL * s.t(Trait::Loyalty) / 100.0;
    let mut tie: f32 = 0.0;
    if s.partner == Some(leader) || l.partner == Some(s.id) || s.retainer_of == Some(leader) && specialists::is_fighter(s) {
        tie = FED;
    }
    // Soldiers kept all year round side with whoever pays them, while they are paid (see `armies`).
    if world.tribe.chief == Some(leader) && crate::armies::on_guard(world, s.id, leader) {
        tie = FED;
    }
    if social::close_kin(s, l) {
        tie = tie.max(0.25 + 0.7 * social::kin_bias(s));
    }
    // Whichever of the two is nearer above them.
    if social::patrons_of(world, s.id).find(|&p| p == leader || p == other) == Some(leader) {
        tie = tie.max(sworn);
    }
    if warbands::led_by(world, leader).is_some() && warbands::comrades(world, s.id, leader) {
        tie = tie.max(sworn);
    }
    // Those who fought under someone follow them (see `generals`).
    if crate::generals::on(world) {
        tie = tie.max(sworn * crate::generals::follows(world, s.id, leader));
    }
    // Officers stand by whoever gave them their place (see `honors`).
    if crate::honors::on(world) {
        tie = tie.max(sworn * crate::honors::stands_by(world, s.id, leader));
    }
    tie
}

/// How far someone leans to `rival`, up to 1, or to `ruler`, down to -1, for reasons of their own.
fn own_mind(world: &World, id: SimId, ruler: SimId, rival: SimId) -> f32 {
    let s = world.sim(id);
    let ties = bond(world, s, rival, ruler) - bond(world, s, ruler, rival);
    let rather = heirs::liking(world, s, world.sim(rival)) - heirs::liking(world, s, world.sim(ruler));
    let tribe = world.tribe.id;
    let right = world.claimants.iter().find(|c| c.who == rival && c.to == tribe).map_or(0.0, |c| holds(world, c));
    let right = right * (RIGHT + BETTER_DAYS * s.grievance.clamp(0.0, 1.0));
    let lean = ties + RATHER * rather + COMPLAINS * s.grievance.clamp(0.0, 2.0) + right;
    // A ruler whose right is little held, or whom the priests have disowned for someone else (see `legitimacy`).
    let lean = lean + crate::legitimacy::lean(world, s, ruler, rival);
    // Those in a bargain with the ruler, or against them (see `alliances`).
    let lean = lean + crate::alliances::lean(world, s, ruler);
    // The poor and the great lean to whoever stands for them (see `latifundia`).
    let lean = if crate::latifundia::on(world) { lean + crate::latifundia::side(world, id, ruler, rival) } else { lean };
    lean.clamp(-1.0, 1.0)
}

/// The same with a look at what the head of their network does.
fn leans(world: &World, id: SimId, ruler: SimId, rival: SimId) -> f32 {
    let own = own_mind(world, id, ruler, rival);
    let head = world.sim(id).patron.filter(|&p| p != ruler && p != rival && world.sim(p).alive);
    let theirs = head.map_or(0.0, |p| own_mind(world, p, ruler, rival));
    let all = own + AS_THEIR_HEAD * world.sim(id).t(Trait::Loyalty) / 100.0 * theirs;
    if all.abs() < AVERSE { 0.0 } else { all.clamp(-1.0, 1.0) }
}

/// Everyone who may take a side.
fn grown(world: &World, but: [SimId; 2]) -> Vec<SimId> {
    world.tribe.members.iter().copied().filter(|&x| !but.contains(&x) && !crate::living::is(world, x) && ready(world, x)).collect()
}

/// What the two sides could be expected to bring, the ruler's first.
fn reckon(world: &World, ruler: SimId, rival: SimId) -> [f32; 2] {
    let division = world.tribe.customs[culture::DIVISION];
    let mut own = [world.sim(ruler).combat_power(world), world.sim(rival).combat_power(world)];
    for x in grown(world, [ruler, rival]) {
        let to = leans(world, x, ruler, rival);
        if to != 0.0 && !world.sim(x).sits_out {
            own[(to > 0.0) as usize] += to.abs() * social::fighting_power(world, world.sim(x), division);
        }
    }
    own
}

/// How ready someone is to fight for a seat, with this much behind them against that much.
fn nerve(s: &Sim, own: f32, against: f32) -> f64 {
    let hope = ((own / against.max(1.0) - HOPE) / EVEN).clamp(0.0, 1.0);
    (hope * (MEEK + (1.0 - MEEK) * s.t(Trait::Ambition) / 100.0)) as f64
}

/// Whether enough people have an end of war behind them to follow anybody into another.
pub(crate) fn rested(world: &World) -> bool {
    on(world) && world.tribe.civil_war.is_none() && world.tribe.outcast.is_none() && world.month >= world.tribe.war_weary
}

// ---- How it begins ----

/// Someone who should have followed `ruler` when their term was up, or who won't follow them at all,
/// takes up arms, or doesn't.
pub(crate) fn takes_up_arms(world: &mut World, spark: Spark, ruler: SimId, rival: SimId, was: Regime) -> bool {
    if crate::living::is(world, rival) || !rested(world) || !ready(world, ruler) || !ready(world, rival) {
        return false;
    }
    let [against, own] = reckon(world, ruler, rival);
    let chance = nerve(world.sim(rival), own, against);
    if !world.civil_rng.gen_bool(chance) {
        return false;
    }
    let sides = take_sides(world, ruler, rival);
    ignite(world, (spark, was), sides, None) != Outcome::TooWeak
}

/// Most of the active tribe stand behind `head` against its ruler, who may fight with whoever is left.
pub(crate) fn stands_firm(world: &mut World, ruler: SimId, head: SimId) -> bool {
    if !rested(world) || !ready(world, ruler) || !ready(world, head) {
        return false;
    }
    let [own, against] = reckon(world, ruler, head);
    let chance = nerve(world.sim(ruler), own, against);
    let was = world.tribe.state.regime;
    if !world.civil_rng.gen_bool(chance) {
        return false;
    }
    let sides = take_sides(world, ruler, head);
    // One who is left with nobody is turned out like any other (see `crowns::risings`).
    sides.iter().all(|s| s.len() > LEAST) && ignite(world, (Spark::Rising, was), sides, None) == Outcome::War
}

/// What came of someone taking up arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    War,
    /// Hardly anybody came along, and nothing came of it.
    TooWeak,
    /// Hardly anybody stood by the ruler, and the rival has the seat.
    Abandoned,
}

/// Everybody in the active tribe who won't stay at home stands with one or the other. Each leads their side.
pub(crate) fn take_sides(world: &mut World, ruler: SimId, rival: SimId) -> [Vec<SimId>; 2] {
    let mut sides = [vec![ruler], vec![rival]];
    for x in grown(world, [ruler, rival]) {
        let to = leans(world, x, ruler, rival);
        if to != 0.0 && world.civil_rng.gen_bool(to.abs() as f64) {
            sides[(to > 0.0) as usize].push(x);
        }
    }
    sides
}

/// The two sides, their leaders first, go to war in the active tribe, if there are enough of each.
pub(crate) fn ignite(world: &mut World, (spark, was): (Spark, Regime), sides: [Vec<SimId>; 2], host: Option<u32>) -> Outcome {
    let (ruler, rival) = (sides[0][0], sides[1][0]);
    if sides[1].len() <= LEAST {
        return Outcome::TooWeak;
    }
    if world.sim(rival).patron.is_some() {
        social::change_patron(world, rival, None);
    }
    let id = world.tribe.id;
    let (n, m) = (sides[0].len(), sides[1].len());
    let (a, b, them) = (person(ruler), person(rival), people(id));
    let war = CivilWar { spark, ruler, rival, since: world.month, sides, host, battles: 0, fallen: 0, was, province: None };
    if n <= LEAST {
        let taken = world.civil_rng.gen_bool(TAKEN);
        let (_, end) = settle(world, &war, true, taken);
        world.stats.civil.abandoned += 1;
        world.chronicle(ChronicleKind::Leadership, 3, id, format!("{b} came for the seat of the {them} with {m} grown people. Hardly anybody would stand by {a}, who {end}"));
        world.tribe.replaced = None;
        return Outcome::Abandoned;
    }
    let why = match spark {
        Spark::Term => format!("{b}, who was to have the seat of the {them} next, took up arms against {a}, who would not leave it"),
        Spark::Rising => format!("The {them} rose against {a} behind {b}, but {a} would not go without a fight"),
        Spark::Succession => format!("{b} would not have {a} over the {them}, and meant to take the seat by force"),
        Spark::Claim => match host {
            Some(h) if h != id => format!("{b} came back with people of the {} to take the seat of the {them} from {a}", people(h)),
            _ => format!("{b}, who had never given up their claim, called on the {them} to put them in the seat of {a}"),
        },
        Spark::Parting => format!("{b} meant to lead people away from the {them}, and {a} would not let them go"),
    };
    world.chronicle(ChronicleKind::War, 3, id, format!("{why}. {m} grown people took the side of {b} and {n} that of {a}"));
    world.stats.civil.begun[spark as usize] += 1;
    world.tribe.civil_war = Some(war);
    Outcome::War
}

// ---- Claims ----

/// Someone says from now on that the seat of a people is theirs.
fn lay_claim(world: &mut World, who: SimId, to: u32, weight: f32, was: Regime) {
    if let Some(k) = world.claimants.iter().position(|c| c.who == who && c.to == to) {
        if weight >= holds(world, &world.claimants[k]) {
            let c = &mut world.claimants[k];
            (c.weight, c.since, c.was) = (weight, world.month, was);
        }
        return;
    }
    let since = world.month;
    world.claimants.push(Claimant { who, to, since, weight, was });
}

/// What is left of a claim.
fn holds(world: &World, c: &Claimant) -> f32 {
    c.weight * (1.0 - (world.month - c.since) as f32 / (12.0 * REMEMBERED)).max(0.0)
}

/// Someone else has the seat of the active tribe after `before`. Those who think it theirs remember it.
pub(crate) fn seated(world: &mut World, id: SimId, before: Option<SimId>) {
    if !on(world) {
        return;
    }
    let tribe = world.tribe.id;
    world.claimants.retain(|c| c.who != id || c.to != tribe);
    let Some(last) = before.filter(|&b| b != id) else { return };
    let was = world.tribe.ruled_as;
    if world.sim(last).alive {
        // Those who handed it over, or whose time was up, had their turn.
        if !world.tribe.state.chosen {
            lay_claim(world, last, tribe, HAD_IT, was);
        }
        return;
    }
    let by_birth = world.tribe.election == ElectionMethod::Hereditary || world.tribe.state.regime == Regime::Kingship;
    if by_birth && world.sim(last).died + 3 >= world.month {
        let child = |&c: &SimId| c != id && ready(world, c) && !guards::unfit(world, c);
        let eldest = world.sim(last).children.iter().copied().filter(child).max_by_key(|&c| (world.sim(c).age, std::cmp::Reverse(c)));
        // Whoever comes after an elder brother or sister has nothing to say.
        let first = |c: SimId| !world.sim(last).children.contains(&id) || world.sim(c).age > world.sim(id).age;
        if let Some(c) = eldest.filter(|&c| first(c)) {
            lay_claim(world, c, tribe, PASSED_OVER, was);
        }
    }
}

/// A ruler of the active tribe has gone into exile.
pub(crate) fn exiled(world: &mut World, ruler: SimId) {
    if on(world) {
        let (tribe, was) = (world.tribe.id, world.tribe.ruled_as);
        lay_claim(world, ruler, tribe, HAD_IT, was);
    }
}

/// How likely someone is to act on a claim this month, before they look at who would come.
fn restless(world: &World, c: &Claimant) -> f64 {
    if crate::living::is(world, c.who) { return 0.0; }
    let s = world.sim(c.who);
    let drive = (0.2 + 0.8 * s.t(Trait::Ambition) / 100.0) * (1.0 + 0.5 * s.grievance.clamp(0.0, 1.0));
    ((COMES_BACK * holds(world, c) * drive) as f64 * crate::legitimacy::bold(world, c.who)).clamp(0.0, 1.0)
}

/// Those who live in the active tribe and have a claim to its seat may call on it.
fn at_home(world: &mut World) {
    let Some(ruler) = world.tribe.chief.filter(|&c| rested(world) && world.sim(c).alive) else { return };
    let tribe = world.tribe.id;
    let here: Vec<Claimant> = world.claimants.iter().copied().filter(|c| c.to == tribe && c.who != ruler && ready(world, c.who)).collect();
    for c in here {
        let chance = restless(world, &c);
        if world.civil_rng.gen_bool(chance) && takes_up_arms(world, Spark::Claim, ruler, c.who, c.was) {
            world.stats.civil.counter_coups += 1;
            return;
        }
    }
}

/// How ready tribe `h` is to help `who` to the seat of tribe `t`.
fn helps(world: &World, h: usize, t: usize, who: SimId) -> f32 {
    let (host, home) = (&world.tribes[h], &world.tribes[t]);
    if host.chief == Some(who) || host.outcast.is_some() {
        return 1.0;
    }
    let Some(chief) = host.chief.filter(|&c| world.sim(c).alive) else { return 0.0 };
    let ours = if social::close_kin(world.sim(chief), world.sim(who)) { social::kin_bias(world.sim(chief)) } else { 0.0 };
    let bold = 0.5 + world.sim(chief).t(Trait::Ambition) / 100.0;
    let willing = (HELPS + ILL_WILL * (-world.relation(host.id, home.id)).max(0.0) + 0.5 * ours) * bold;
    let bound = letters::sworn(world, host.id, home.id).is_some() || statecraft::allied(world, host.id, home.id) || statecraft::wed(world, host.id, home.id);
    (willing * if bound { SWORN } else { 1.0 }).clamp(0.0, 1.0)
}

/// Those tribe `h` can send along, the strongest first.
fn sends(world: &World, h: usize, household: &[SimId]) -> Vec<SimId> {
    let host = &world.tribes[h];
    let division = host.customs[culture::DIVISION];
    let fighting = |x: SimId| world.tribes.iter().filter_map(|t| t.civil_war.as_ref()).any(|w| w.sides.iter().any(|s| s.contains(&x)));
    let could = |&x: &SimId| {
        let s = world.sim(x);
        s.alive && s.is_adult() && !s.sits_out && !s.is_bound(world.month) && host.chief != Some(x) && !household.contains(&x) && !fighting(x) && social::fighting_power(world, s, division) > 0.0
    };
    let mut able: Vec<(SimId, f32)> = host.members.iter().copied().filter(could).map(|x| (x, social::fighting_power(world, world.sim(x), division))).collect();
    able.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    // Nobody leaves their own camps bare for it.
    able.truncate((able.len() / 2).min(SENT));
    able.into_iter().map(|x| x.0).collect()
}

/// Between two months: those who live among another people may come home for a seat, with whoever
/// their hosts lend them, or with their own if they lead them.
pub(crate) fn abroad(world: &mut World) {
    if !on(world) {
        return;
    }
    let all = std::mem::take(&mut world.claimants);
    let stands = |c: &Claimant| holds(world, c) > 0.0 && world.sim(c.who).alive && world.tribe_index(c.to).is_some_and(|t| !world.tribes[t].members.is_empty() && world.tribes[t].chief != Some(c.who));
    world.claimants = all.into_iter().filter(stands).collect();
    for c in world.claimants.clone() {
        let (Some(t), Some(h)) = (world.tribe_index(c.to), world.tribe_index(world.sim(c.who).tribe)) else { continue };
        if h == t || !world.tribes[h].members.contains(&c.who) || world.sim(c.who).is_bound(world.month) || !world.sim(c.who).is_adult() {
            continue;
        }
        let chance = restless(world, &c);
        if !world.civil_rng.gen_bool(chance) {
            continue;
        }
        let near = world.tribes[h].outcast.is_some() && world.can_reach(h, t) || world.neighbouring_tribes(&world.tribes[t].cells, c.to).contains(&world.tribes[h].id);
        let willing = if near { helps(world, h, t, c.who) } else { 0.0 };
        if willing > 0.0 && world.civil_rng.gen_bool(willing as f64) {
            comes_home(world, &c, h, t);
        }
    }
}

/// Someone at tribe `h` sets out for the seat of tribe `t`, if it looks as if it could be done.
fn comes_home(world: &mut World, c: &Claimant, h: usize, t: usize) {
    let Some(ruler) = world.tribes[t].chief.filter(|&r| world.sim(r).alive) else { return };
    let household = intertribal::household(world, h, c.who);
    let sent = sends(world, h, &household);
    let division = world.tribes[h].customs[culture::DIVISION];
    let brings = sent.iter().map(|&x| social::fighting_power(world, world.sim(x), division)).sum::<f32>();
    world.activate(t);
    let can = rested(world) && world.tribe.members.contains(&ruler) && !world.sim(ruler).is_bound(world.month);
    let [against, own] = if can { reckon(world, ruler, c.who) } else { [1.0, 0.0] };
    world.activate(t);
    let chance = nerve(world.sim(c.who), own + brings, against);
    if !can || !world.civil_rng.gen_bool(chance) {
        return;
    }
    world.activate(t);
    let mut sides = take_sides(world, ruler, c.who);
    world.activate(t);
    sides[1].extend(household.iter().copied().filter(|&x| x != c.who && world.sim(x).alive && world.sim(x).is_adult() && !world.sim(x).is_bound(world.month)));
    sides[1].extend(sent);
    // Nobody leaves home for it with too few.
    if sides[1].len() <= LEAST {
        return;
    }
    // Nobody sits in two seats.
    if world.tribes[h].chief == Some(c.who) {
        world.activate(h);
        politics::end_reign(world);
        world.activate(h);
    }
    let host = world.tribes[h].id;
    farm::leave_behind(world, h, &household);
    intertribal::move_household(world, h, t, &household, c.who);
    for &x in &household {
        world.sim_mut(x).tribe = c.to;
    }
    world.activate(t);
    if ignite(world, (Spark::Claim, c.was), sides, Some(host)) != Outcome::TooWeak {
        world.stats.civil.counter_coups += 1;
        world.stats.civil.from_abroad += 1;
    }
    world.activate(t);
    if world.tribes[h].outcast.is_none() {
        world.shift_relation(host, c.to, MEDDLED);
    }
}

// ---- How it goes ----

/// The month of the active tribe: its war goes on, or somebody with an old claim begins one.
pub(crate) fn month(world: &mut World) {
    if !on(world) {
        return;
    }
    // Most months there is none, and nothing about the tribe changes for looking.
    if world.tribe.civil_war.is_none() {
        at_home(world);
    } else if let Some(war) = world.tribe.civil_war.take() {
        wage(world, war);
    }
}

/// Those who are still there to stand with either side.
fn tidy(world: &World, war: &mut CivilWar) {
    let here: std::collections::BTreeSet<SimId> = world.tribe.members.iter().copied().collect();
    let host = war.host;
    for (k, side) in war.sides.iter_mut().enumerate() {
        side.retain(|&x| {
            let s = world.sim(x);
            s.alive && s.is_adult() && !s.is_bound(world.month) && (here.contains(&x) || k == 1 && host == Some(s.tribe))
        });
    }
}

/// What a side can bring to a fight.
fn strength(world: &World, side: &[SimId], ground: Option<usize>) -> f32 {
    let (division, on) = (world.tribe.customs[culture::DIVISION], herds::ground(world, ground));
    let mounts = herds::mounts(world, side);
    let worth = |(&x, &m): (&SimId, &herds::Mount)| social::fighting_power(world, world.sim(x), division) * warbands::formation_bonus(world, x, side) * herds::charge(m, on);
    side.iter().zip(&mounts).map(worth).sum()
}

/// How much of the ruler's strength counts where the war is fought: less where those who would leave live far off.
fn carries(world: &World, war: &CivilWar) -> f32 {
    if war.spark == Spark::Parting { crate::breakaway::within_reach(world, war.rival) } else { 1.0 }
}

fn wage(world: &mut World, mut war: CivilWar) {
    let living = world.tribe.chief.filter(|&c| world.sim(c).alive);
    match living {
        // The ruler died of something else, or nobody lives under a chief any more.
        None => {
            if !world.sim(war.ruler).alive && ready(world, war.rival) {
                world.tribe.seat_heir = None;
                conclude(world, war, true, false);
            } else {
                let why = if world.sim(war.ruler).alive { "nobody had a seat to fight over any more" } else { "there was nobody left to fight for" };
                peters_out(world, &war, why);
            }
            return;
        }
        Some(c) if c == war.rival => {
            world.stats.civil.won += 1;
            world.stats.breakaway.taken += (war.spark == Spark::Parting) as u32;
            world.stats.civil.restored += (war.spark == Spark::Claim) as u32;
            let id = world.tribe.id;
            let text = format!("The war among the {} was over after {}, for {} had come to the seat another way. {} had fallen in it", people(id), lasted(world, &war), person(war.rival), count(war.fallen));
            world.chronicle(ChronicleKind::War, 3, id, text);
            return over(world);
        }
        Some(c) if c != war.ruler => {
            // Whoever sits there now has the last one's war to fight.
            war.sides.iter_mut().for_each(|s| s.retain(|&x| x != c));
            war.sides[0].push(c);
            war.ruler = c;
        }
        _ => {}
    }
    world.stats.civil.months += 1;
    tidy(world, &mut war);
    if !war.sides[1].contains(&war.rival) {
        return conclude(world, war, false, false);
    }
    if !war.sides[0].contains(&war.ruler) {
        war.sides[0].push(war.ruler);
    }
    waver(world, &mut war);
    if let Some(k) = war.sides.iter().position(|s| s.len() <= LEAST) {
        let taken = world.civil_rng.gen_bool(TAKEN);
        return conclude(world, war, k == 0, taken);
    }
    // Those who live far off are harder to get at.
    let meet = MEET * carries(world, &war) as f64;
    if world.civil_rng.gen_bool(meet) {
        let end = battle(world, &mut war);
        let (ruler, rival) = (world.sim(war.ruler).alive, world.sim(war.rival).alive);
        match (ruler, rival, end) {
            // Nobody is left to fight for. The seat goes as it does when a ruler dies.
            (false, false, _) => return peters_out(world, &war, "there was nobody left to fight for"),
            (false, true, _) => return conclude(world, war, true, false),
            (true, false, _) => return conclude(world, war, false, false),
            (true, true, Some((won, taken))) => return conclude(world, war, won, taken),
            _ => {}
        }
    }
    if world.month >= war.since + LONG && world.civil_rng.gen_bool(ENOUGH) {
        return had_enough(world, war);
    }
    world.tribe.civil_war = Some(war);
}

/// Some go over to whoever looks like winning, and take along those who follow them.
fn waver(world: &mut World, war: &mut CivilWar) {
    let seat = Some(world.sim(war.ruler).camp).filter(|&c| c != NO_CAMP);
    let own = [strength(world, &war.sides[0], seat) * carries(world, war), strength(world, &war.sides[1], seat)];
    let weaker = (own[1] < own[0]) as usize;
    let odds = own[1 - weaker] / own[weaker].max(1.0) - 1.0;
    let (from, to) = if weaker == 0 { (war.ruler, war.rival) } else { (war.rival, war.ruler) };
    let mut gone: Vec<SimId> = Vec::new();
    for &x in &war.sides[weaker] {
        let s = world.sim(x);
        if x == from || s.tribe != world.tribe.id || gone.contains(&x) {
            continue;
        }
        let chance = WAVERS * odds.clamp(0.0, 1.5) * (1.0 - bond(world, s, from, to));
        if chance <= 0.0 || !world.civil_rng.gen_bool(chance.min(1.0) as f64) {
            continue;
        }
        gone.push(x);
        for &y in &war.sides[weaker] {
            let loyal = world.sim(y).t(Trait::Loyalty) / 100.0;
            if y != from && !gone.contains(&y) && world.sim(y).patron == Some(x) && world.civil_rng.gen_bool(loyal as f64) {
                gone.push(y);
            }
        }
    }
    war.sides[weaker].retain(|x| !gone.contains(x));
    world.stats.civil.changed_sides += gone.len() as u32;
    war.sides[1 - weaker].extend(gone);
}

/// The two sides meet. Whether that settled it: who won, and whether whoever led the others was taken.
fn battle(world: &mut World, war: &mut CivilWar) -> Option<(bool, bool)> {
    let leaders = [war.ruler, war.rival];
    let field: [Vec<SimId>; 2] = std::array::from_fn(|k| {
        let side = &war.sides[k];
        side.iter().copied().filter(|&x| !world.sim(x).sits_out && (x == leaders[k] || world.civil_rng.gen_bool(TURNS_UP))).collect()
    });
    if field.iter().any(|f| f.is_empty()) {
        return None;
    }
    let seat = Some(world.sim(war.ruler).camp).filter(|&c| c != NO_CAMP);
    let mut own = [(strength(world, &field[0], seat) * carries(world, war)).max(1.0), strength(world, &field[1], seat).max(1.0)];
    // Who leads each side, and how well (see `generals`).
    let led = if crate::generals::on(world) { Some(crate::generals::take_field(world, [&field[0], &field[1]])) } else { None };
    if let Some(led) = led {
        own = [own[0] * crate::generals::lead(world, led[0]), own[1] * crate::generals::lead(world, led[1])];
    }
    // Those who look for the hall of the brave fight the harder (see `afterlife`).
    let brave = [crate::afterlife::brave(world, &field[0]), crate::afterlife::brave(world, &field[1])];
    if crate::afterlife::on(world) {
        own = [own[0] * brave[0], own[1] * brave[1]];
    }
    let won = world.civil_rng.gen_bool((own[1] * own[1] / (own[0] * own[0] + own[1] * own[1])) as f64);
    crate::afterlife::fought(world, brave, !won);
    let lost = !won as usize;
    let mark = world.chronicle.len();
    let mut fell = [0u32; 2];
    for k in 0..2 {
        let beaten = if k == lost { ROUTED * led.map_or(1.0, |c| crate::generals::retreat(world, c[k]) as f32) } else { 1.0 };
        let risk = FALLS * (own[1 - k] / own[k]).clamp(0.5, 2.0) * beaten;
        for &x in &field[k] {
            let sought = if x == leaders[k] && k == lost { HUNTED } else { 1.0 };
            let dies = (risk * sought) as f64 * warbands::cover(world, x, &field[k]);
            if world.civil_rng.gen_bool(dies.min(0.9)) {
                // Those who have fallen themselves strike nobody down.
                let foes: Vec<SimId> = field[1 - k].iter().copied().filter(|&y| world.sim(y).alive).collect();
                let by = if foes.is_empty() { None } else { Some(foes[maths::pick(&mut world.civil_rng, foes.len())]) };
                world.kill_by(x, DeathCause::Challenge, by, None);
                fell[k] += 1;
            } else if world.civil_rng.gen_bool(risk.min(1.0) as f64) {
                world.sim_mut(x).beaten_until = world.month + 1 + crime::BEATEN_MONTHS;
            }
        }
    }
    if let Some(led) = led {
        crate::generals::fought(world, led, [&field[0], &field[1]], !won);
    }
    warbands::after_battle(world, &field[1], &field[0], won);
    let dead = fell[0] + fell[1];
    war.battles += 1;
    war.fallen += dead;
    let killed: Vec<SimId> = leaders.into_iter().filter(|&x| !world.sim(x).alive).collect();
    let t = &mut world.stats.civil;
    t.battles += 1;
    t.deaths += dead;
    t.leaders += killed.len() as u32;
    let id = world.tribe.id;
    let (a, b) = (person(leaders[1 - lost]), person(leaders[lost]));
    let end = match killed.as_slice() {
        [] => String::new(),
        [x] => format!(", {} among them", person(*x)),
        _ => ", both leaders among them".to_string(),
    };
    let cost = match dead {
        0 => "nobody fell".to_string(),
        1 => format!("one of them fell{}", if let [x] = killed.as_slice() { format!(": {}", person(*x)) } else { String::new() }),
        n => format!("{n} fell{end}"),
    };
    let text = format!("The {} fought each other over who should rule them. {} stood with {a}, who won, and {} with {b}; {cost}", people(id), field[1 - lost].len(), field[lost].len());
    world.chronicle_battle(mark, ChronicleKind::War, 2, id, text, None);
    if world.civil_rng.gen_bool(TAKEN) {
        return Some((won, true));
    }
    tidy(world, war);
    let left = [strength(world, &war.sides[0], seat) * carries(world, war), strength(world, &war.sides[1], seat)];
    (left[lost] < BROKEN * left[1 - lost]).then_some((won, false))
}

// ---- How it ends ----

/// Nobody in the active tribe wants more of it for a while.
fn over(world: &mut World) {
    world.tribe.war_weary = world.month + TIRED;
    // Whoever would not have the new ruler has had their say.
    world.tribe.replaced = None;
}

/// There is nothing left to win for either side.
fn peters_out(world: &mut World, war: &CivilWar, why: &str) {
    world.stats.civil.petered += 1;
    let id = world.tribe.id;
    let text = format!("The war among the {} came to nothing after {}: {why}. {} had fallen in it", people(id), lasted(world, war), count(war.fallen));
    world.chronicle(ChronicleKind::War, 3, id, text);
    over(world);
}

/// How likely `victor` is to have someone they beat put to death.
fn merciless(world: &World, victor: SimId, beaten: SimId, yielded: bool) -> f32 {
    let (v, b) = (world.sim(victor), world.sim(beaten));
    let score = v.grudges.iter().filter(|g| g.against == beaten).map(|g| g.weight).fold(0.0, f32::max);
    let temper = HARSH * world.tribe.customs[culture::HARSHNESS] + PROUD * v.t(Trait::Ambition) / 100.0 + MEAN * (1.0 - v.t(Trait::Generosity) / 100.0) + SCORE * score;
    let kin = if social::close_kin(v, b) { 1.0 - social::kin_bias(v) } else { 1.0 };
    ((temper - SCRUPLE).max(0.0) * kin * if yielded { YIELDED } else { 1.0 }).min(1.0)
}

/// Whoever won the seat of the active tribe, or kept it, has the one they beat put to death, or doesn't.
/// This comes before the old reign is counted as over.
pub(crate) fn puts_to_death(world: &mut World, victor: SimId, beaten: SimId, yielded: bool) -> bool {
    if !on(world) || !world.sim(victor).alive || !world.sim(beaten).alive {
        return false;
    }
    let chance = merciless(world, victor, beaten, yielded);
    if !world.civil_rng.gen_bool(chance as f64) {
        return false;
    }
    // Whoever beat them may yet have nobody who follows, so it says nothing of the seat being theirs.
    let sat = world.tribe.chief == Some(beaten);
    world.kill_by(beaten, DeathCause::Punishment, Some(victor), None);
    let id = world.tribe.id;
    let who = if sat { "who had held" } else { "who had wanted" };
    if let Some(e) = world.chronicle.last_mut() {
        (e.rank, e.text) = (2, format!("{} had {}, {who} the seat of the {}, put to death", person(victor), person(beaten), people(id)));
    }
    world.stats.civil.executed += 1;
    true
}

/// Chance that whoever loses a fight dies of it: more over a seat than over a following.
pub(crate) fn deadly(world: &World, for_seat: bool, usual: f64) -> f64 {
    if on(world) && for_seat { MORTAL } else { usual }
}

/// One side has won the war.
fn conclude(world: &mut World, war: CivilWar, rival_won: bool, taken: bool) {
    let id = world.tribe.id;
    if war.spark == Spark::Parting {
        if rival_won {
            // They only wanted to go, unless they could have it all.
            let seat = crate::breakaway::wants_seat(world, war.rival, &war.sides[1]);
            if !world.civil_rng.gen_bool(seat as f64) && parts(world, &war, true) {
                return over(world);
            }
            world.stats.breakaway.taken += 1;
        } else {
            world.stats.breakaway.held += 1;
            if let Some(name) = &war.province {
                crate::realms::beaten_down(world, name);
            }
        }
    }
    let (winner, loser) = if rival_won { (war.rival, war.ruler) } else { (war.ruler, war.rival) };
    let (executed, end) = settle(world, &war, rival_won, taken);
    if executed {
        world.stats.civil.deaths += 1;
        world.stats.civil.leaders += 1;
    }
    let tally = &mut world.stats.civil;
    *if rival_won { &mut tally.won } else { &mut tally.held } += 1;
    let got = if rival_won { "had the seat" } else if war.spark == Spark::Parting { "kept the people together" } else { "kept the seat" };
    let text = format!("The war among the {} was over after {}. {} {got}, and {} {end}. {} had fallen in it", people(id), lasted(world, &war), person(winner), person(loser), count(war.fallen + executed as u32));
    world.chronicle(ChronicleKind::War, 3, id, text);
    over(world);
}

/// Who sits in the seat of the active tribe from now on, and what becomes of the other. `taken` is whether
/// the winner has them in their hands. Whether they were put to death, and how to tell of them.
fn settle(world: &mut World, war: &CivilWar, rival_won: bool, taken: bool) -> (bool, &'static str) {
    let id = world.tribe.id;
    let (winner, loser) = if rival_won { (war.rival, war.ruler) } else { (war.ruler, war.rival) };
    let here = world.sim(loser).alive && world.tribe.members.contains(&loser);
    let executed = here && taken && puts_to_death(world, winner, loser, false);
    // Whoever is held by somebody can't just go.
    let flees = here && !executed && !world.sim(loser).is_bound(world.month) && world.civil_rng.gen_bool(0.6);
    if rival_won {
        // What the war was fought for.
        let held_to = war.spark == Spark::Term && war.was != Regime::Chiefs && statecraft::on(world);
        let crowned = war.spark == Spark::Claim && war.was == Regime::Kingship && statecraft::on(world) && world.tribe.chiefdom;
        let before = world.tribe.state.regime;
        politics::end_reign(world);
        if (held_to || crowned) && before != war.was {
            statecraft::install(world, war.was);
        }
        world.tribe.state.chosen = held_to;
        politics::install_chief(world, winner);
        world.tribe.state.chosen = false;
        if war.spark == Spark::Rising && before == Regime::Kingship && crate::polities::on(world) {
            world.tribe.ended = Some(before);
        }
        world.stats.civil.restored += (war.spark == Spark::Claim) as u32;
        if let Some(h) = war.host.filter(|&h| h != id && world.tribe_index(h).is_some_and(|h| world.tribes[h].outcast.is_none())) {
            world.shift_relation(h, id, GRATEFUL);
        }
    }
    if here && !executed {
        if flees {
            if rival_won { guards::into_exile(world, loser) } else { world.exiles.push((loser, id)) }
        }
        if !rival_won && !flees {
            politics::forgive_challenger(world, loser);
            world.claimants.retain(|c| c.who != loser || c.to != id);
        } else {
            lay_claim(world, loser, id, if rival_won { HAD_IT } else { TRIED }, war.was);
        }
    }
    (executed, if executed { "was put to death" } else if !world.sim(loser).alive { "was dead" } else if flees { "fled the land" } else if here { "had to live with it" } else { "was gone" })
}

fn count(n: u32) -> String {
    match n {
        0 => "Nobody".into(),
        1 => "One".into(),
        n => n.to_string(),
    }
}

fn lasted(world: &World, war: &CivilWar) -> String {
    match world.month - war.since {
        0 | 1 => "a month".into(),
        n if n < 24 => format!("{n} months"),
        n => format!("{} years", n / 12),
    }
}

/// Neither side could end it. The rival goes off with theirs, or whoever is weaker gives in.
fn had_enough(world: &mut World, war: CivilWar) {
    if parts(world, &war, false) {
        return over(world);
    }
    let seat = Some(world.sim(war.ruler).camp).filter(|&c| c != NO_CAMP);
    let won = strength(world, &war.sides[1], seat) > strength(world, &war.sides[0], seat) * carries(world, &war);
    conclude(world, war, won, false);
}

/// The rival goes off with theirs, if they are enough and leave enough behind. `won` is whether they had beaten the ruler.
fn parts(world: &mut World, war: &CivilWar, won: bool) -> bool {
    let id = world.tribe.id;
    let tell = |world: &World, leave: usize| {
        let (a, b) = (person(war.ruler), person(war.rival));
        let ruler = world.sim(war.ruler);
        if won && !ruler.alive && ruler.death != Some(DeathCause::Challenge) {
            // Nobody won it. The ruler died in bed, or of a knife.
            format!("{a} was dead, and after {} of war there was nobody to stop {b}, who led {leave} grown people away from the {}. {} had fallen in it", lasted(world, war), people(id), count(war.fallen))
        } else if won {
            format!("After {} of war {b} had beaten {a} and led {leave} grown people away from the {}. {} had fallen in it", lasted(world, war), people(id), count(war.fallen))
        } else {
            format!("After {} of war neither {a} nor {b} could rule all of the {}, and {b} led {leave} grown people away. {} had fallen in it", lasted(world, war), people(id), count(war.fallen))
        }
    };
    let new = world.next_tribe_id;
    if let Some(name) = &war.province && world.sim(war.rival).alive && crate::realms::goes_home(world, name) {
        let leave = world.new_tribes.last().map_or(0, |t| t.members.iter().filter(|&&x| world.sim(x).is_adult()).count());
        let text = tell(world, leave);
        world.chronicle(ChronicleKind::War, 3, id, text);
        parted(world, war, id, new);
        return true;
    }
    // Those who stood with the rival go with them now, whoever they followed.
    let theirs: Vec<SimId> = war.sides[1].iter().copied().filter(|&x| x != war.rival && world.tribe.members.contains(&x)).collect();
    let mut before: Vec<(SimId, Option<SimId>)> = theirs.iter().map(|&x| (x, world.sim(x).patron)).collect();
    for &x in &theirs {
        world.sim_mut(x).patron = Some(war.rival);
    }
    // And those who stood with the ruler stay, though they followed somebody who goes. Whoever follows
    // another of them stays with that one.
    let loyal: Vec<SimId> = war.sides[0].iter().copied().filter(|&x| world.tribe.members.contains(&x)).collect();
    for &x in &loyal {
        let patron = world.sim(x).patron;
        if patron.is_some_and(|p| !loyal.contains(&p)) && social::patrons_of(world, x).any(|p| p == war.rival) {
            before.push((x, patron));
            world.sim_mut(x).patron = None;
        }
    }
    let f = Factions::build(world);
    let at = f.pos_of(war.rival);
    let (leave, stay) = at.map_or((0, 0), |i| social::split_adult_counts(world, &f, &[i]));
    if let Some(i) = at.filter(|_| leave >= PARTS && stay >= PARTS) {
        let text = tell(world, leave);
        world.chronicle(ChronicleKind::War, 3, id, text);
        social::split(world, &f, &[i]);
        f.release(world);
        parted(world, war, id, new);
        return true;
    }
    f.release(world);
    for (x, patron) in before {
        world.sim_mut(x).patron = patron;
    }
    false
}

/// How it is between two peoples who were one, and those who led them.
fn parted(world: &mut World, war: &CivilWar, id: u32, new: u32) {
    world.stats.civil.parted += 1;
    world.relations.insert((id.min(new), id.max(new)), BITTER);
    if war.spark == Spark::Parting {
        world.stats.breakaway.parted += 1;
        world.tribe.realm.beaten_until = world.month + BEATEN;
    } else {
        lay_claim(world, war.rival, id, TRIED, war.was);
    }
}

// ---- Plots and pride ----

/// What plotters who would go for a ruler in secret make of the guards and of what comes after. They
/// see some of it, and the rest when they are there.
pub(crate) fn misjudged(world: &World, ward: guards::Ward, outcry: f32) -> (guards::Ward, f32) {
    if on(world) { (guards::Ward { kept_off: SEEN * ward.kept_off, tasted: SEEN * ward.tasted }, FEARED * outcry) } else { (ward, outcry) }
}

/// What is left of what a killer asks on top for a guarded ruler.
pub(crate) fn cheaper(world: &World) -> f32 {
    if on(world) { CHEAPER } else { 1.0 }
}

pub(crate) fn line(worlds: &[World]) -> String {
    let sum = |f: &dyn Fn(&Tally) -> u32| worlds.iter().map(|w| f(&w.stats.civil)).sum::<u32>();
    let begun: Vec<String> = SPARK_NAMES.iter().enumerate().filter(|&(k, _)| k != Spark::Parting as usize || worlds.iter().any(crate::breakaway::on)).map(|(k, name)| format!("{} over {name}", sum(&|t| t.begun[k]))).collect();
    let all = sum(&|t| t.begun.iter().sum());
    format!(
        "Civil wars: {all} ({}), {:.1} months each on average, with {} battles and {} deaths, {} leaders among them; {} people changed sides. The rival won {}, the ruler held on in {}, {} ended with the people parting and {} came to nothing; {} more had a seat without one, for nobody stood by the ruler. {} came back for a seat they claimed, {} of them from abroad, and {} got it. {} rulers and rivals were put to death by whoever beat them, in a war or out of one",
        begun.join(", "),
        sum(&|t| t.months) as f32 / all.max(1) as f32,
        sum(&|t| t.battles),
        sum(&|t| t.deaths),
        sum(&|t| t.leaders),
        sum(&|t| t.changed_sides),
        sum(&|t| t.won),
        sum(&|t| t.held),
        sum(&|t| t.parted),
        sum(&|t| t.petered),
        sum(&|t| t.abandoned),
        sum(&|t| t.counter_coups),
        sum(&|t| t.from_abroad),
        sum(&|t| t.restored),
        sum(&|t| t.executed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crowns;
    use crate::sim::ages;
    use crate::specialists::Role;
    use crate::world::Config;
    use rand::{RngCore, SeedableRng};

    /// Sixty grown strangers of middling character under a chief, half of whom follow the chief, m[0],
    /// and half m[1].
    fn world(seed: u64) -> (World, Vec<SimId>) {
        two(seed, 1)
    }

    /// The same with this many peoples, of whom the first is active.
    fn two(seed: u64, tribes: u32) -> (World, Vec<SimId>) {
        let cfg = Config { civil_war: true, statecraft: true, crowns: true, guards: true, breakups: true, crime: true, murder: true, founding_tribes: tribes, starting_population: 60, grid: 12, ..Config::bare() };
        let mut w = World::new(cfg, 5);
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.mother, s.father, s.store) = (None, None, ages::ADULT + 100, None, None, 5.0);
            (s.wives, s.children) = (Vec::new(), Vec::new());
            for t in Trait::ALL {
                s.traits.set(t, 60.0);
            }
        }
        let m = w.tribes[0].members.clone();
        let t = &mut w.tribes[0];
        (t.chief, t.last_chief, t.chiefdom, t.surplus) = (Some(m[0]), Some(m[0]), true, 10.0);
        for (k, &id) in m.iter().enumerate().skip(2) {
            w.sim_mut(id).patron = Some(m[k % 2]);
        }
        for id in [m[0], m[1]] {
            w.sim_mut(id).traits.set(Trait::Ambition, 100.0);
        }
        w.civil_rng = SeedableRng::seed_from_u64(seed);
        w.month = 120;
        w.activate(0);
        (w, m)
    }

    fn told(w: &World, what: &str) -> bool {
        w.chronicle.iter().any(|e| e.text.contains(what))
    }

    /// Everybody belongs to one people, once, and no food came from anywhere.
    fn sound(w: &World, food: f32) {
        let mut all: Vec<SimId> = std::iter::once(&*w.tribe).chain(&w.tribes).chain(&w.new_tribes).flat_map(|t| t.members.iter().copied()).collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!((all.len(), n), (w.sims.len(), w.sims.len()));
        assert!((stored(w) - food).abs() < 0.1);
        if let Some(war) = &w.tribe.civil_war {
            assert!(war.sides[0].iter().all(|x| !war.sides[1].contains(x)), "nobody is on both sides");
        }
    }

    fn stored(w: &World) -> f32 {
        w.sims.iter().map(|s| s.store).sum()
    }

    /// Let a war run until it is over. How many months that took.
    fn to_the_end(w: &mut World) -> u32 {
        let (began, food) = (w.month, stored(w));
        while w.tribe.civil_war.is_some() {
            w.month += 1;
            month(w);
            sound(w, food);
            assert!(w.month < began + 600, "it has to end");
        }
        w.month - began
    }

    #[test]
    fn whoever_is_played_takes_no_side_and_makes_no_bid_for_the_seat() {
        let (mut w, m) = world(1);
        crate::living::play_here(&mut w, m[1]);
        assert!(!grown(&w, [m[0], m[2]]).contains(&m[1]));
        let before = w.civil_rng.get_word_pos();
        let was = w.tribe.state.regime;
        assert!(!takes_up_arms(&mut w, Spark::Succession, m[0], m[1], was));
        assert_eq!(w.civil_rng.get_word_pos(), before);
        politics::end_reign(&mut w);
        politics::install_chief(&mut w, m[1]);
        crate::living::play_here(&mut w, m[0]);
        assert_eq!(restless(&w, &w.claimants[0]), 0.0);
    }

    #[test]
    fn whoever_was_to_follow_may_fight_someone_who_will_not_go() {
        let (mut wars, mut long, mut dead, mut won) = (0, 0, 0, 0);
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(m[0]).traits.set(Trait::Loyalty, 0.0);
            statecraft::install(&mut w, Regime::League);
            if !takes_up_arms(&mut w, Spark::Term, m[0], m[1], Regime::League) {
                continue;
            }
            wars += 1;
            w.tribe.state.regime = Regime::Chiefs;
            assert!(told(&w, "who would not leave it") && w.tribe.chief == Some(m[0]));
            long = long.max(to_the_end(&mut w));
            dead += w.stats.civil.deaths;
            if w.stats.civil.won > 0 {
                won += 1;
                assert_eq!((w.tribe.chief, w.tribe.state.regime), (Some(m[1]), Regime::League), "terms are held to again");
            }
            assert!(!rested(&w), "and nobody wants another soon");
        }
        assert!(wars > 20 && long > 3 && dead > 20 && won > 5, "{wars} {long} {dead} {won}");
    }

    #[test]
    fn a_term_refused_by_someone_of_middling_ambition_can_end_in_war() {
        let (mut stayed, mut wars) = (0, 0);
        for seed in 0..200 {
            let (mut w, m) = world(seed);
            w.statecraft_rng = SeedableRng::seed_from_u64(seed);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 48.0);
            w.sim_mut(m[0]).traits.set(Trait::Loyalty, 10.0);
            // Three houses, two of whose heads would have m[1].
            w.sim_mut(m[5]).mother = Some(m[1]);
            w.sim_mut(m[5]).traits.set(Trait::Ambition, 0.0);
            w.sim_mut(m[5]).traits.set(Trait::KinPreference, 100.0);
            for (k, pair) in [[m[0], m[2]], [m[1], m[3]], [m[5], m[7]]].into_iter().enumerate() {
                let tribe = w.tribe.id;
                let house = crate::nobility::NobleHouse { id: k as u32, name: String::new(), founder: pair[0], head: pair[0], tribe, founded: 0, ended: None, members: pair.to_vec(), horses: 0, chariots: 0, chiefs: 0, peak: 2, lands: Vec::new(), slight: 0.0 };
                w.noble_houses.push(house);
            }
            w.cfg.polities = true;
            statecraft::install(&mut w, Regime::Council);
            w.tribe.state.terms = 20;
            statecraft::term_up(&mut w);
            stayed += w.stats.statecraft.stayed;
            wars += w.stats.civil.begun[Spark::Term as usize];
        }
        assert!(stayed > 3 && wars > 3, "{stayed} {wars}");
    }

    #[test]
    fn a_ruler_with_people_left_fights_a_rising() {
        let (mut fought, mut went) = (0, 0);
        for seed in 0..40 {
            let (mut w, m) = world(seed);
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 40.0);
            w.tribe.risen = Some((m[1], 35));
            crowns::risings(&mut w);
            if w.tribe.civil_war.is_some() {
                fought += 1;
                assert_eq!((w.tribe.chief, w.stats.crowns.turned_out), (Some(m[0]), 0));
                to_the_end(&mut w);
            } else {
                went += 1;
                assert_eq!(w.tribe.chief, Some(m[1]));
            }
            // Someone with nobody goes as ever.
            let (mut w, m) = world(seed);
            m[2..].iter().for_each(|&x| w.sim_mut(x).patron = Some(m[1]));
            w.tribe.risen = Some((m[1], 58));
            crowns::risings(&mut w);
            assert!(w.tribe.civil_war.is_none() && w.tribe.chief == Some(m[1]));
        }
        assert!(fought > 10 && went > 3, "{fought} {went}");
    }

    #[test]
    fn a_strong_rival_would_sooner_have_the_seat_than_leave() {
        let mut wars = 0;
        for seed in 0..60 {
            let (mut w, m) = world(seed);
            w.rng = SeedableRng::seed_from_u64(seed);
            w.tribe.cohesion = 0.0;
            w.sim_mut(m[1]).traits.set(Trait::Loyalty, 0.0);
            violence(&mut w, m[1], m[0]);
            let f = Factions::build(&mut w);
            let broke = heirs::walk_out(&mut w, &f, m[0]);
            f.release(&mut w);
            if w.tribe.civil_war.is_some() {
                wars += 1;
                assert!(broke && w.new_tribes.is_empty() && told(&w, "take the seat by force"));
            }
        }
        assert!(wars > 5, "{wars}");
    }

    fn violence(w: &mut World, who: SimId, against: SimId) {
        crate::violence::resent(w, who, against, 1.0, crate::violence::Cause::Beaten);
    }

    #[test]
    fn neither_side_may_have_won_when_they_have_had_enough() {
        let (mut w, m) = world(1);
        let sides = take_sides(&mut w, m[0], m[1]);
        assert_eq!(ignite(&mut w, (Spark::Succession, Regime::Chiefs), sides, None), Outcome::War);
        let mut war = w.tribe.civil_war.take().unwrap();
        // Someone who stood with the ruler follows one of the rival's, and has followers of their own.
        let (head, loyal, below) = (war.sides[1][1], war.sides[0][1], war.sides[0][2]);
        war.sides[0].truncate(12);
        w.sim_mut(loyal).patron = Some(head);
        w.sim_mut(below).patron = Some(loyal);
        let food = stored(&w);
        had_enough(&mut w, war);
        sound(&w, food);
        assert_eq!((w.stats.civil.parted, w.new_tribes.len(), w.tribe.chief), (1, 1, Some(m[0])));
        assert!(w.new_tribes[0].members.contains(&m[1]) && w.relation(w.tribe.id, w.new_tribes[0].id) == BITTER);
        assert!(w.claimants.iter().any(|c| c.who == m[1] && c.to == w.tribe.id), "the claim lingers");
        assert!([loyal, below].iter().all(|x| w.tribe.members.contains(x)) && w.new_tribes[0].members.contains(&head));
        assert_eq!((w.sim(loyal).patron, w.sim(below).patron), (None, Some(loyal)));
        // The bad blood is still there once they have land of their own.
        assert!(!w.cfg.tongues);
        w.activate(0);
        let new = w.new_tribes.pop().unwrap();
        let (a, b) = (w.tribes[0].id, new.id);
        w.settle(new);
        assert_eq!(w.relation(a, b), BITTER);
    }

    #[test]
    fn a_ruler_nobody_stands_by_loses_the_seat_without_a_war() {
        let (mut w, m) = world(1);
        m[2..].iter().for_each(|&x| w.sim_mut(x).patron = Some(m[1]));
        let food = stored(&w);
        let few = [m[0]].into_iter().chain(m[2..4].iter().copied()).collect::<Vec<_>>();
        assert_eq!(ignite(&mut w, (Spark::Claim, Regime::Chiefs), [m[4..14].to_vec(), vec![m[1], m[2]]], None), Outcome::TooWeak);
        assert!(w.tribe.chief == Some(m[0]) && w.tribe.civil_war.is_none());
        assert_eq!(ignite(&mut w, (Spark::Claim, Regime::Chiefs), [few, [&[m[1]], &m[4..14]].concat()], None), Outcome::Abandoned);
        sound(&w, food);
        assert_eq!((w.tribe.chief, w.tribe.civil_war.is_some()), (Some(m[1]), false));
        let t = &w.stats.civil;
        assert_eq!((t.abandoned, t.restored, t.won, t.begun), (1, 1, 0, [0; SPARKS]));
        assert!(told(&w, "Hardly anybody would stand by"));
    }

    #[test]
    fn terms_and_ways_of_ruling_wait_for_the_end_of_a_war() {
        let (mut w, m) = world(1);
        statecraft::install(&mut w, Regime::League);
        w.month = w.tribe.state.until.unwrap();
        // All that people hold with speaks for a king.
        w.tribe.customs[culture::HIERARCHY] = 1.0;
        w.tribe.election = ElectionMethod::Hereditary;
        w.tribe.state.line = 3;
        let sides = take_sides(&mut w, m[0], m[1]);
        assert_eq!(ignite(&mut w, (Spark::Succession, Regime::League), sides, None), Outcome::War);
        for _ in 0..600 {
            statecraft::tribe_month(&mut w);
        }
        assert_eq!((w.tribe.state.regime, w.tribe.state.terms, w.tribe.chief), (Regime::League, 0, Some(m[0])));
        w.tribe.civil_war = None;
        statecraft::tribe_month(&mut w);
        assert!(w.tribe.state.terms > 0 || w.tribe.state.regime != Regime::League || w.tribe.chief != Some(m[0]), "then it goes on");
    }

    #[test]
    fn a_beaten_leader_who_is_held_does_not_flee() {
        let run = |bound: bool| {
            let mut fled = 0;
            for seed in 0..20 {
                let (mut w, m) = world(seed);
                let sides = take_sides(&mut w, m[0], m[1]);
                assert_eq!(ignite(&mut w, (Spark::Succession, Regime::Chiefs), sides, None), Outcome::War);
                let war = w.tribe.civil_war.take().unwrap();
                if bound {
                    w.sim_mut(m[1]).bound_until = w.month + 12;
                }
                conclude(&mut w, war, false, false);
                fled += w.exiles.len();
            }
            fled
        };
        assert_eq!(run(true), 0);
        assert!(run(false) > 5);
    }

    #[test]
    fn a_war_with_nothing_left_to_win_is_told_and_counted() {
        for lapsed in [true, false] {
            let (mut w, m) = world(1);
            let sides = take_sides(&mut w, m[0], m[1]);
            assert_eq!(ignite(&mut w, (Spark::Succession, Regime::Chiefs), sides, None), Outcome::War);
            politics::end_reign(&mut w);
            if !lapsed {
                politics::install_chief(&mut w, m[1]);
            }
            month(&mut w);
            assert!(w.tribe.civil_war.is_none() && !rested(&w));
            assert_eq!((w.stats.civil.petered, w.stats.civil.won), (lapsed as u32, !lapsed as u32));
            assert!(told(&w, if lapsed { "came to nothing" } else { "another way" }));
        }
    }

    #[test]
    fn whoever_lost_a_seat_comes_back_for_it() {
        let (mut wars, mut restored) = (0, 0);
        for seed in 0..40 {
            let (mut w, m) = world(seed);
            politics::end_reign(&mut w);
            politics::install_chief(&mut w, m[1]);
            assert_eq!(w.claimants.iter().map(|c| (c.who, c.to)).collect::<Vec<_>>(), [(m[0], w.tribe.id)]);
            for _ in 0..120 {
                w.month += 1;
                month(&mut w);
                if w.tribe.civil_war.is_some() {
                    break;
                }
            }
            wars += w.stats.civil.counter_coups;
            to_the_end(&mut w);
            if w.stats.civil.restored > 0 {
                restored += 1;
                assert!(w.tribe.chief == Some(m[0]) && w.claimants.iter().all(|c| c.who != m[0]));
            }
        }
        assert!(wars > 20 && restored > 3, "{wars} {restored}");
        // In thirty years nobody remembers.
        let (mut w, m) = world(1);
        lay_claim(&mut w, m[1], 0, HAD_IT, Regime::Chiefs);
        w.month += 12 * REMEMBERED as u32;
        assert_eq!(holds(&w, &w.claimants[0]), 0.0);
    }

    #[test]
    fn an_exile_comes_home_with_the_people_of_a_hostile_neighbour() {
        let (mut wars, mut quiet) = (0, 0);
        for seed in 0..40 {
            for hostile in [true, false] {
                let (mut w, m) = two(seed, 2);
                w.activate(0);
                let (a, b) = (w.tribes[0].id, w.tribes[1].id);
                let host = w.tribes[1].members.clone();
                (w.tribes[1].chief, w.tribes[1].last_chief) = (Some(host[0]), Some(host[0]));
                // They live side by side.
                let beside = w.tribes[0].cells.iter().flat_map(|&c| w.land.neighbours(c)).find(|c| !w.tribes[0].cells.contains(c)).unwrap();
                w.land.owner[beside] = b;
                w.shift_relation(a, b, if hostile { -0.8 } else { 0.8 });
                intertribal::move_household(&mut w, 0, 1, &[m[1]], host[0]);
                w.sim_mut(m[1]).tribe = b;
                lay_claim(&mut w, m[1], a, HAD_IT, Regime::Chiefs);
                let food = stored(&w);
                for _ in 0..24 {
                    w.month += 1;
                    abroad(&mut w);
                }
                sound(&w, food);
                if w.stats.civil.from_abroad == 0 {
                    quiet += !hostile as u32;
                    continue;
                }
                wars += hostile as u32;
                w.activate(0);
                let war = w.tribe.civil_war.clone().unwrap();
                assert!(war.host == Some(b) && war.rival == m[1] && w.tribe.members.contains(&m[1]));
                assert!(war.sides[1].iter().any(|x| host.contains(x)) && told(&w, "came back with people of the"));
                to_the_end(&mut w);
                assert!(host.iter().all(|&x| w.sim(x).tribe == b), "those who came to help go home again");
            }
        }
        assert!(wars > 10 && quiet > 25, "{wars} {quiet}");
    }

    #[test]
    fn the_harsh_put_those_they_beat_to_death() {
        let (mut w, m) = world(1);
        let mild = merciless(&w, m[1], m[0], false);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        w.sim_mut(m[1]).traits.set(Trait::Generosity, 0.0);
        violence(&mut w, m[1], m[0]);
        let harsh = merciless(&w, m[1], m[0], false);
        assert!(harsh > 0.8 && harsh > 2.0 * mild && merciless(&w, m[1], m[0], true) < 0.5 * harsh);
        assert!(puts_to_death(&mut w, m[1], m[0], false) || puts_to_death(&mut w, m[1], m[0], false));
        politics::end_reign(&mut w);
        assert_eq!((w.sim(m[0]).death, w.stats.civil.executed), (Some(DeathCause::Punishment), 1));
        assert_eq!(w.stats.guards.ends[0][guards::End::Killed as usize], 1, "the reign ended in blood");
        politics::install_chief(&mut w, m[1]);
        assert!(w.claimants.is_empty(), "the dead claim nothing");
        // Not one's own child, for those who care for kin.
        w.sim_mut(m[2]).mother = Some(m[1]);
        w.sim_mut(m[1]).traits.set(Trait::KinPreference, 100.0);
        assert_eq!(merciless(&w, m[1], m[2], false), 0.0);
    }

    #[test]
    fn plotters_think_less_of_the_guards_who_stop_them_all_the_same() {
        let run = |civil_war: bool| {
            let (mut tried, mut stopped, mut dead) = (0, 0, 0);
            for seed in 0..40 {
                let (mut w, m) = world(seed);
                w.cfg.civil_war = civil_war;
                w.vice_rng = SeedableRng::seed_from_u64(seed);
                w.tribe.chief_since = 0;
                for &x in &m[4..12] {
                    let s = w.sim_mut(x);
                    (s.role, s.retainer_of, s.patron) = (Some(Role::Fighter), Some(m[0]), Some(m[0]));
                }
                w.sim_mut(m[0]).store = 60.0;
                let s = w.sim_mut(m[1]);
                s.traits.set(Trait::Generosity, 0.0);
                s.traits.set(Trait::Loyalty, 0.0);
                for _ in 0..240 {
                    if w.sim(m[0]).alive && w.sim(m[1]).alive {
                        crate::murder::month(&mut w);
                    }
                }
                tried += w.stats.guards.tried;
                stopped += w.stats.guards.stopped;
                dead += !w.sim(m[0]).alive as u32;
            }
            (tried, stopped, dead)
        };
        let (with, without) = (run(true), run(false));
        assert!(with.0 > without.0 && with.1 > 0 && with.2 > 0, "{with:?} {without:?}");
    }

    #[test]
    fn the_same_seed_gives_the_same_world_and_off_draws_nothing() {
        let run = |civil_war: bool| {
            let cfg = Config { civil_war, grid: 6, across_km: 32.0, capacity: 75.0, founding_tribes: 2, farming_tribes: 2, years: 80, ..Config::default() };
            let mut w = World::new(cfg, 7);
            w.run();
            w
        };
        let (a, b) = (run(true), run(true));
        assert_eq!((a.fingerprint(), &a.stats.civil, &a.claimants), (b.fingerprint(), &b.stats.civil, &b.claimants));
        let off = run(false);
        assert_eq!((&off.stats.civil, off.claimants.len()), (&Tally::default(), 0));
        assert_eq!(off.civil_rng.clone().next_u64(), World::new(off.cfg.clone(), 7).civil_rng.next_u64());
    }
}
